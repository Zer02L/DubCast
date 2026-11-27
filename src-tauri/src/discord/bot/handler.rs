use std::sync::Arc;

use async_trait::async_trait;
use serenity::builder::{CreateInteractionResponse, CreateInteractionResponseMessage};
use serenity::model::application::Interaction;
use serenity::model::gateway::Ready;
use serenity::model::id::ChannelId;
use serenity::model::guild::Guild;
use serenity::model::voice::VoiceState;
use serenity::prelude::{Context, EventHandler};
use tauri::{AppHandle, Emitter};

use crate::discord::roles::update_role_board_message;
use crate::discord::DiscordConnectionPhase;
use crate::state::AppState;
use super::helpers::collect_voice_members;

pub(super) struct BotHandler {
    pub(super) app: AppHandle,
    pub(super) state: Arc<AppState>,
}

#[async_trait]
impl EventHandler for BotHandler {
    async fn ready(&self, _ctx: Context, ready: Ready) {
        let app_id = ready.user.id.get();
        // ViewChannel | SendMessages | EmbedLinks | Connect | ManageRoles = 271584256
        let invite_url = format!(
            "https://discord.com/oauth2/authorize?client_id={app_id}&permissions=271584256&scope=bot"
        );
        {
            let mut st = self.state.discord.status.write().await;
            st.phase = DiscordConnectionPhase::Ready;
            st.bot_tag = Some(ready.user.tag());
            st.bot_id = Some(app_id.to_string());
            st.invite_url = Some(invite_url);
            st.error = None;
        }
        let status = self.state.discord.status().await;
        let guilds = self.state.discord.list_guilds().await;
        let _ = self.app.emit("discord:status", &status);
        let _ = self.app.emit("discord:guilds", &guilds);
    }

    async fn guild_create(&self, _ctx: Context, _guild: Guild, _is_new: Option<bool>) {
        let guilds = self.state.discord.list_guilds().await;
        let _ = self.app.emit("discord:guilds", &guilds);
    }

    async fn voice_state_update(
        &self,
        ctx: Context,
        _old: Option<VoiceState>,
        new: VoiceState,
    ) {
        let (connected_gid, connected_cid) = {
            let st = self.state.discord.status.read().await;
            (
                st.connected_guild_id.clone(),
                st.connected_channel_id.clone(),
            )
        };
        let (Some(gid_str), Some(cid_str)) = (connected_gid, connected_cid) else {
            return;
        };
        let Some(ev_gid) = new.guild_id else {
            return;
        };
        if ev_gid.get().to_string() != gid_str {
            return;
        }
        let Ok(cid_num) = cid_str.parse::<u64>() else {
            return;
        };

        let members = collect_voice_members(
            &ctx.cache,
            &ctx.http,
            ev_gid,
            ChannelId::new(cid_num),
        )
        .await;
        self.state
            .discord
            .apply_voice_members(&self.app, &self.state, members)
            .await;

        let guilds = self.state.discord.list_guilds().await;
        let _ = self.app.emit("discord:guilds", &guilds);
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let Interaction::Component(component) = interaction else {
            return;
        };

        let custom_id = component.data.custom_id.as_str();
        let (action, role_id) = if let Some(rest) = custom_id.strip_prefix("dubcast:claim:") {
            ("claim", rest)
        } else if let Some(rest) = custom_id.strip_prefix("dubcast:release:") {
            ("release", rest)
        } else {
            return;
        };

        let clicker_id = component.user.id.get().to_string();
        let clicker_name = component
            .member
            .as_ref()
            .and_then(|m| m.nick.clone())
            .or_else(|| component.user.global_name.clone())
            .unwrap_or_else(|| component.user.name.clone());

        let mut reply_text = String::new();
        let mut updated_roles = None;

        {
            let mut cfg = self.state.config.write().await;
            if let Some(role) = cfg.roles.iter_mut().find(|r| r.id == role_id) {
                if action == "claim" {
                    if let Some(ref current) = role.assigned_user_id {
                        if current != &clicker_id {
                            reply_text = format!("Роль **{}** уже занята (<@{current}>).", role.name);
                        } else {
                            reply_text = format!("Вы уже закреплены на роли **{}**.", role.name);
                        }
                    } else {
                        role.assigned_user_id = Some(clicker_id.clone());
                        reply_text = format!("Вы взяли роль **{}** ({clicker_name}).", role.name);
                    }
                } else if role.assigned_user_id.as_deref() == Some(clicker_id.as_str()) {
                    role.assigned_user_id = None;
                    reply_text = format!("Вы освободили роль **{}**.", role.name);
                } else {
                    reply_text = format!("Эту роль может снять только назначенный актёр или режиссёр в DubCast.");
                }
                updated_roles = Some(cfg.roles.clone());
                let _ = cfg.save();
            }
        }

        if let Some(roles) = updated_roles {
            let tracks = self.state.recorder.refresh_roles(&roles);
            let _ = self.app.emit("roles:updated", &roles);
            let _ = self.app.emit("tracks:updated", &tracks);

            let (proj_title, ep) = {
                let cfg = self.state.config.read().await;
                (cfg.project.title.clone(), cfg.project.episode.clone())
            };
            let members = self.state.discord.voice_members().await;
            let _ = update_role_board_message(
                &ctx.http,
                component.channel_id.get(),
                component.message.id.get(),
                &proj_title,
                &ep,
                &roles,
                &members,
            )
            .await;
        }

        let _ = component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(if reply_text.is_empty() {
                            "Роль не найдена в проекте DubCast.".to_string()
                        } else {
                            reply_text
                        })
                        .ephemeral(true),
                ),
            )
            .await;
    }
}

