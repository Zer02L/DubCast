mod handler;
mod helpers;

use std::sync::Arc;

use serenity::cache::Cache;
use serenity::gateway::ShardManager;
use serenity::http::Http;
use serenity::model::id::{ChannelId, GuildId};
use serenity::prelude::{Client, GatewayIntents};
use songbird::driver::{Channels, DecodeConfig, DecodeMode, SampleRate};
use songbird::{Config, SerenityInit, Songbird};
use tauri::{AppHandle, Emitter};
use tokio::sync::{Mutex, RwLock};

use crate::audio::TrackSource;
use crate::discord::demo::{start_demo_room, stop_demo_task, DemoTaskHandle};
use crate::discord::roles::{post_role_board, sync_roles_to_discord};
use crate::discord::voice::{join_voice_and_listen, leave_voice};
use crate::discord::{
    DiscordConnectionPhase, DiscordStatus, GuildInfo, RoleSyncReport, VoiceMember,
};
use crate::state::AppState;
use self::handler::BotHandler;
use self::helpers::{collect_voice_members, guild_to_info};

struct LiveDiscordClient {
    http: Arc<Http>,
    cache: Arc<Cache>,
    songbird: Arc<Songbird>,
    shard_manager: Arc<ShardManager>,
}

pub struct DiscordManager {
    status: RwLock<DiscordStatus>,
    live: Mutex<Option<LiveDiscordClient>>,
    voice_members: RwLock<Vec<VoiceMember>>,
    demo_task: Mutex<Option<DemoTaskHandle>>,
}

impl Default for DiscordManager {
    fn default() -> Self {
        Self::new()
    }
}

impl DiscordManager {
    pub fn new() -> Self {
        Self {
            status: RwLock::new(DiscordStatus::default()),
            live: Mutex::new(None),
            voice_members: RwLock::new(Vec::new()),
            demo_task: Mutex::new(None),
        }
    }

    pub async fn status(&self) -> DiscordStatus {
        self.status.read().await.clone()
    }

    pub async fn voice_members(&self) -> Vec<VoiceMember> {
        self.voice_members.read().await.clone()
    }

    pub async fn connect(
        &self,
        app: AppHandle,
        state: Arc<AppState>,
        token: String,
    ) -> Result<DiscordStatus, String> {
        let trimmed = token.trim().to_string();
        if trimmed.is_empty() {
            return Err("Введите Discord Bot Token".to_string());
        }

        self.disconnect(&app, &state).await;

        {
            let mut st = self.status.write().await;
            st.phase = DiscordConnectionPhase::Connecting;
            st.error = None;
            st.demo_mode = false;
            st.demo_signal = false;
        }
        let _ = app.emit("discord:status", &self.status().await);

        let songbird_cfg = Config::default().decode_mode(DecodeMode::Decode(DecodeConfig::new(
            Channels::Mono,
            SampleRate::Hz48000,
        )));
        let songbird = Songbird::serenity_from_config(songbird_cfg);
        let intents = GatewayIntents::GUILDS | GatewayIntents::GUILD_VOICE_STATES;

        let handler = BotHandler {
            app: app.clone(),
            state: Arc::clone(&state),
        };

        let mut client = Client::builder(&trimmed, intents)
            .event_handler(handler)
            .register_songbird_with(Arc::clone(&songbird))
            .await
            .map_err(|e| format!("Ошибка инициализации Discord клиента: {e}"))?;

        let live = LiveDiscordClient {
            http: Arc::clone(&client.http),
            cache: Arc::clone(&client.cache),
            songbird,
            shard_manager: Arc::clone(&client.shard_manager),
        };
        *self.live.lock().await = Some(live);

        let app_err = app.clone();
        let state_err = Arc::clone(&state);
        tokio::spawn(async move {
            if let Err(err) = client.start().await {
                let mut st = state_err.discord.status.write().await;
                st.phase = DiscordConnectionPhase::Error;
                st.error = Some(format!("Discord соединение разорвано: {err}"));
                let _ = app_err.emit("discord:status", &*st);
            }
        });

        Ok(self.status().await)
    }

    pub async fn disconnect(&self, app: &AppHandle, state: &AppState) -> DiscordStatus {
        stop_demo_task(&self.demo_task).await;

        if let Some(live) = self.live.lock().await.take() {
            if let Some(gid_str) = self.status.read().await.connected_guild_id.as_deref() {
                if let Ok(gid) = gid_str.parse::<u64>() {
                    let _ = leave_voice(&live.songbird, gid).await;
                }
            }
            live.shard_manager.shutdown_all().await;
        }

        state.recorder.clear_ssrcs();
        *self.voice_members.write().await = Vec::new();
        let roles = state.config.read().await.roles.clone();
        let tracks = state.recorder.sync_sources(Vec::new(), &roles);

        let next_status = DiscordStatus::default();
        *self.status.write().await = next_status.clone();

        let _ = app.emit("discord:status", &next_status);
        let _ = app.emit("discord:voice_users", &Vec::<VoiceMember>::new());
        let _ = app.emit("tracks:updated", &tracks);
        next_status
    }

    pub async fn list_guilds(&self) -> Vec<GuildInfo> {
        let guard = self.live.lock().await;
        let Some(live) = guard.as_ref() else {
            return Vec::new();
        };

        let guild_ids = live.cache.guilds();
        let mut out = Vec::with_capacity(guild_ids.len());
        for gid in guild_ids {
            if let Some(guild) = live.cache.guild(gid) {
                out.push(guild_to_info(&guild));
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    pub async fn join_voice(
        &self,
        app: &AppHandle,
        state: &AppState,
        guild_id_str: &str,
        channel_id_str: &str,
    ) -> Result<Vec<VoiceMember>, String> {
        let guild_id = guild_id_str
            .parse::<u64>()
            .map_err(|_| "Некорректный ID сервера Discord".to_string())?;
        let channel_id = channel_id_str
            .parse::<u64>()
            .map_err(|_| "Некорректный ID голосового канала".to_string())?;

        let (songbird, cache, http) = {
            let guard = self.live.lock().await;
            let live = guard
                .as_ref()
                .ok_or_else(|| "Бот не подключён к Discord".to_string())?;
            (
                Arc::clone(&live.songbird),
                Arc::clone(&live.cache),
                Arc::clone(&live.http),
            )
        };

        // Leave previous voice channel if switching
        if let Some(prev_gid) = self.status.read().await.connected_guild_id.as_deref() {
            if let Ok(prev) = prev_gid.parse::<u64>() {
                if prev != guild_id {
                    let _ = leave_voice(&songbird, prev).await;
                }
            }
        }

        join_voice_and_listen(&songbird, guild_id, channel_id, Arc::clone(&state.recorder)).await?;

        let channel_name = cache
            .guild(GuildId::new(guild_id))
            .and_then(|g| g.channels.get(&ChannelId::new(channel_id)).map(|c| c.name.clone()));

        {
            let mut st = self.status.write().await;
            st.connected_guild_id = Some(guild_id_str.to_string());
            st.connected_channel_id = Some(channel_id_str.to_string());
            st.connected_channel_name = channel_name;
            st.error = None;
        }
        let _ = app.emit("discord:status", &self.status().await);

        let members = collect_voice_members(
            &cache,
            &http,
            GuildId::new(guild_id),
            ChannelId::new(channel_id),
        )
        .await;
        self.apply_voice_members(app, state, members.clone()).await;
        Ok(members)
    }

    pub async fn leave_voice_channel(
        &self,
        app: &AppHandle,
        state: &AppState,
    ) -> Result<DiscordStatus, String> {
        let gid_opt = self
            .status
            .read()
            .await
            .connected_guild_id
            .as_deref()
            .and_then(|s| s.parse::<u64>().ok());

        if let Some(gid) = gid_opt {
            if let Some(live) = self.live.lock().await.as_ref() {
                leave_voice(&live.songbird, gid).await?;
            }
        }

        state.recorder.clear_ssrcs();
        *self.voice_members.write().await = Vec::new();
        let roles = state.config.read().await.roles.clone();
        let tracks = state.recorder.sync_sources(Vec::new(), &roles);

        {
            let mut st = self.status.write().await;
            st.connected_guild_id = None;
            st.connected_channel_id = None;
            st.connected_channel_name = None;
        }
        let status = self.status().await;
        let _ = app.emit("discord:status", &status);
        let _ = app.emit("discord:voice_users", &Vec::<VoiceMember>::new());
        let _ = app.emit("tracks:updated", &tracks);
        Ok(status)
    }

    pub async fn toggle_demo(
        &self,
        app: AppHandle,
        state: Arc<AppState>,
        enabled: bool,
        signal: bool,
    ) -> DiscordStatus {
        if enabled {
            if let Some(live) = self.live.lock().await.take() {
                live.shard_manager.shutdown_all().await;
            }
            start_demo_room(app.clone(), Arc::clone(&state), signal, &self.demo_task).await;
            let demo_members = crate::discord::demo::demo_voice_members();
            *self.voice_members.write().await = demo_members;
            let next = DiscordStatus {
                phase: DiscordConnectionPhase::Ready,
                bot_tag: Some("Demo Studio Bot".to_string()),
                bot_id: None,
                invite_url: None,
                connected_guild_id: Some("demo-guild".to_string()),
                connected_channel_id: Some("demo-vc".to_string()),
                connected_channel_name: Some("Тестовый голосовой канал (3 актёра)".to_string()),
                demo_mode: true,
                demo_signal: signal,
                error: None,
            };
            *self.status.write().await = next.clone();
            let _ = app.emit("discord:status", &next);
            next
        } else {
            self.disconnect(&app, &state).await
        }
    }

    pub async fn sync_roles(
        &self,
        app: &AppHandle,
        state: &AppState,
        guild_id_str: &str,
    ) -> Result<RoleSyncReport, String> {
        if self.status.read().await.demo_mode {
            return Ok(RoleSyncReport {
                created: 0,
                assigned: state
                    .config
                    .read()
                    .await
                    .roles
                    .iter()
                    .filter(|r| r.assigned_user_id.is_some())
                    .count(),
                removed: 0,
                warnings: vec![
                    "Активна тестовая комната: роли применены локально на дорожках без отправки в Discord API."
                        .to_string(),
                ],
            });
        }

        let guild_id = guild_id_str
            .parse::<u64>()
            .map_err(|_| "Некорректный ID сервера Discord".to_string())?;
        let http = {
            let guard = self.live.lock().await;
            guard
                .as_ref()
                .map(|l| Arc::clone(&l.http))
                .ok_or_else(|| "Бот не подключён к Discord".to_string())?
        };

        let members = self.voice_members.read().await.clone();
        let mut roles_copy = state.config.read().await.roles.clone();
        let report = sync_roles_to_discord(&http, guild_id, &mut roles_copy, &members).await?;

        {
            let mut cfg = state.config.write().await;
            cfg.roles = roles_copy.clone();
            let _ = cfg.save();
        }

        let _ = app.emit("roles:updated", &roles_copy);
        Ok(report)
    }

    pub async fn post_board(
        &self,
        state: &AppState,
        channel_id_str: &str,
    ) -> Result<(), String> {
        if self.status.read().await.demo_mode {
            return Err("Доска ролей отправляется только при подключении реального Discord-бота".to_string());
        }
        let channel_id = channel_id_str
            .parse::<u64>()
            .map_err(|_| "Некорректный ID текстового канала".to_string())?;
        let http = {
            let guard = self.live.lock().await;
            guard
                .as_ref()
                .map(|l| Arc::clone(&l.http))
                .ok_or_else(|| "Бот не подключён к Discord".to_string())?
        };
        let cfg = state.config.read().await;
        let members = self.voice_members.read().await.clone();
        post_role_board(
            &http,
            channel_id,
            &cfg.project.title,
            &cfg.project.episode,
            &cfg.roles,
            &members,
        )
        .await?;
        Ok(())
    }

    async fn apply_voice_members(
        &self,
        app: &AppHandle,
        state: &AppState,
        members: Vec<VoiceMember>,
    ) {
        *self.voice_members.write().await = members.clone();
        let sources: Vec<TrackSource> = members
            .iter()
            .map(|m| TrackSource::DiscordUser {
                user_id: m.user_id.clone(),
                username: m.username.clone(),
                display_name: m.display_name.clone(),
                avatar_url: m.avatar_url.clone(),
            })
            .collect();

        let roles = state.config.read().await.roles.clone();
        let tracks = state.recorder.sync_sources(sources, &roles);
        let _ = app.emit("discord:voice_users", &members);
        let _ = app.emit("tracks:updated", &tracks);
    }
}
