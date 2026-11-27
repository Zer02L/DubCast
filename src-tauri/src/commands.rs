use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::audio::exporter;
use crate::audio::local_mic::LocalMicManager;
use crate::audio::{
    AudioInputDevice, CueMarker, LocalMicStatus, RecordingStateSnapshot, RecordingStatus,
    TakeMetadata, TrackMixOverride, TrackState,
};
use crate::browser;
use crate::discord::{DiscordStatus, GuildInfo, RoleSyncReport, VoiceMember};
use crate::state::{
    AdblockConfig, AdblockSnapshot, AppBootstrap, AppState, Bookmark, BrowserTabsSnapshot,
    LayoutMode, ProjectSettings, VoiceRole,
};

#[tauri::command]
pub async fn app_bootstrap(state: State<'_, Arc<AppState>>) -> Result<AppBootstrap, String> {
    let config = state.config.read().await.clone();
    let browser_snap = state.tabs_snapshot().await;
    let layout_mode = *state.layout_mode.read().await;
    let video_state = state.video_state.read().await.clone();
    let adblock = state.adblock.read().await.snapshot();
    let discord = state.discord.status().await;
    let voice_members = state.discord.voice_members().await;
    let tracks = state.recorder.list_tracks();
    let recording = state.recorder.recording_snapshot();
    let takes = exporter::list_takes(&PathBuf::from(&config.project.recordings_dir));
    let bridge = state.bridge.read().await.clone();
    let local_mic = state.recorder.local_mic.status();

    Ok(AppBootstrap {
        config,
        browser: browser_snap,
        layout_mode,
        video_state,
        adblock,
        discord,
        voice_members,
        tracks,
        recording,
        takes,
        bridge,
        local_mic,
    })
}

#[tauri::command]
pub async fn layout_set_mode(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mode: LayoutMode,
) -> Result<LayoutMode, String> {
    *state.layout_mode.write().await = mode;
    browser::apply_layout(&app, &state).await;
    let _ = app.emit("layout:changed", mode);
    Ok(mode)
}

#[tauri::command]
pub async fn browser_tab_new(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    url: Option<String>,
) -> Result<BrowserTabsSnapshot, String> {
    browser::open_tab_with_url(&app, &state, url.as_deref().unwrap_or("")).await?;
    Ok(state.tabs_snapshot().await)
}

#[tauri::command]
pub async fn browser_tab_switch(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: String,
) -> Result<BrowserTabsSnapshot, String> {
    browser::switch_tab(&app, &state, &tab_id).await?;
    Ok(state.tabs_snapshot().await)
}

#[tauri::command]
pub async fn browser_tab_close(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: String,
) -> Result<BrowserTabsSnapshot, String> {
    browser::close_tab(&app, &state, &tab_id).await?;
    Ok(state.tabs_snapshot().await)
}

#[tauri::command]
pub async fn browser_navigate(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    url: String,
) -> Result<BrowserTabsSnapshot, String> {
    browser::navigate_browser_to(&app, &state, &url).await?;
    Ok(state.tabs_snapshot().await)
}

#[tauri::command]
pub async fn browser_back(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    browser::go_back(&app, &state).await;
    Ok(())
}

#[tauri::command]
pub async fn browser_forward(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    browser::go_forward(&app, &state).await;
    Ok(())
}

#[tauri::command]
pub async fn browser_reload(app: AppHandle) -> Result<(), String> {
    browser::reload_browser(&app);
    Ok(())
}

#[tauri::command]
pub async fn browser_open_local_video(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<BrowserTabsSnapshot, String> {
    browser::open_local_video_file(&app, &state, &path).await?;
    Ok(state.tabs_snapshot().await)
}

#[tauri::command]
pub async fn browser_video_control(
    app: AppHandle,
    action: String,
    value: Option<f64>,
) -> Result<(), String> {
    browser::eval_video_control(&app, &action, value);
    Ok(())
}

#[tauri::command]
pub async fn bookmarks_save(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    bookmarks: Vec<Bookmark>,
) -> Result<Vec<Bookmark>, String> {
    {
        let mut cfg = state.config.write().await;
        cfg.bookmarks = bookmarks.clone();
        cfg.save()?;
    }
    let _ = app.emit("bookmarks:updated", &bookmarks);
    Ok(bookmarks)
}

#[tauri::command]
pub async fn adblock_get_state(state: State<'_, Arc<AppState>>) -> Result<AdblockSnapshot, String> {
    Ok(state.adblock.read().await.snapshot())
}

#[tauri::command]
pub async fn adblock_update_config(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    config: AdblockConfig,
) -> Result<AdblockSnapshot, String> {
    let snap = {
        let mut ab = state.adblock.write().await;
        ab.update_config(config.clone());
        ab.snapshot()
    };
    {
        let mut cfg = state.config.write().await;
        cfg.adblock = config;
        cfg.save()?;
    }
    browser::sync_adblock_to_browser(&app, &state).await;
    let _ = app.emit("adblock:snapshot", &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn adblock_toggle_whitelist(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    domain: String,
) -> Result<AdblockSnapshot, String> {
    let clean = domain.trim().trim_start_matches('.').to_ascii_lowercase();
    if clean.is_empty() {
        return Err("Укажите домен для белого списка".to_string());
    }
    let mut cfg_ab = state.adblock.read().await.config.clone();
    if let Some(pos) = cfg_ab
        .whitelist_domains
        .iter()
        .position(|d| d.eq_ignore_ascii_case(&clean))
    {
        cfg_ab.whitelist_domains.remove(pos);
    } else {
        cfg_ab.whitelist_domains.push(clean);
    }
    adblock_update_config(app, state, cfg_ab).await
}

#[tauri::command]
pub async fn adblock_clear_log(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<AdblockSnapshot, String> {
    let snap = {
        let mut ab = state.adblock.write().await;
        ab.clear_logs();
        ab.snapshot()
    };
    let _ = app.emit("adblock:snapshot", &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn discord_connect(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    token: String,
    remember_token: bool,
) -> Result<DiscordStatus, String> {
    {
        let mut cfg = state.config.write().await;
        cfg.discord.remember_token = remember_token;
        cfg.discord.token = if remember_token {
            token.trim().to_string()
        } else {
            String::new()
        };
        cfg.save()?;
    }
    state
        .discord
        .connect(app, Arc::clone(&state), token)
        .await
}

#[tauri::command]
pub async fn discord_disconnect(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<DiscordStatus, String> {
    Ok(state.discord.disconnect(&app, &state).await)
}

#[tauri::command]
pub async fn discord_list_guilds(state: State<'_, Arc<AppState>>) -> Result<Vec<GuildInfo>, String> {
    Ok(state.discord.list_guilds().await)
}

#[tauri::command]
pub async fn discord_join_voice(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    guild_id: String,
    channel_id: String,
) -> Result<Vec<VoiceMember>, String> {
    {
        let mut cfg = state.config.write().await;
        cfg.discord.last_guild_id = Some(guild_id.clone());
        cfg.discord.last_voice_channel_id = Some(channel_id.clone());
        let _ = cfg.save();
    }
    state
        .discord
        .join_voice(&app, &state, &guild_id, &channel_id)
        .await
}

#[tauri::command]
pub async fn discord_leave_voice(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<DiscordStatus, String> {
    state.discord.leave_voice_channel(&app, &state).await
}

#[tauri::command]
pub async fn discord_sync_roles(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    guild_id: String,
) -> Result<RoleSyncReport, String> {
    state.discord.sync_roles(&app, &state, &guild_id).await
}

#[tauri::command]
pub async fn discord_post_role_board(
    state: State<'_, Arc<AppState>>,
    channel_id: String,
) -> Result<(), String> {
    {
        let mut cfg = state.config.write().await;
        cfg.discord.last_text_channel_id = Some(channel_id.clone());
        let _ = cfg.save();
    }
    state.discord.post_board(&state, &channel_id).await
}

#[tauri::command]
pub async fn demo_room_toggle(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    enabled: bool,
    signal: bool,
) -> Result<DiscordStatus, String> {
    Ok(state
        .discord
        .toggle_demo(app, Arc::clone(&state), enabled, signal)
        .await)
}

#[tauri::command]
pub async fn roles_upsert(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mut role: VoiceRole,
) -> Result<Vec<VoiceRole>, String> {
    if role.name.trim().is_empty() {
        return Err("Название роли не может быть пустым".to_string());
    }
    if role.id.trim().is_empty() {
        role.id = format!("role-{}", Uuid::new_v4().simple());
    }
    let roles = {
        let mut cfg = state.config.write().await;
        if let Some(existing) = cfg.roles.iter_mut().find(|r| r.id == role.id) {
            *existing = role;
        } else {
            cfg.roles.push(role);
        }
        cfg.save()?;
        cfg.roles.clone()
    };
    let tracks = state.recorder.refresh_roles(&roles);
    let _ = app.emit("roles:updated", &roles);
    let _ = app.emit("tracks:updated", &tracks);
    Ok(roles)
}

#[tauri::command]
pub async fn roles_delete(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    role_id: String,
) -> Result<Vec<VoiceRole>, String> {
    let roles = {
        let mut cfg = state.config.write().await;
        cfg.roles.retain(|r| r.id != role_id);
        cfg.save()?;
        cfg.roles.clone()
    };
    let tracks = state.recorder.refresh_roles(&roles);
    let _ = app.emit("roles:updated", &roles);
    let _ = app.emit("tracks:updated", &tracks);
    Ok(roles)
}

#[tauri::command]
pub async fn roles_assign(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    role_id: String,
    user_id: Option<String>,
) -> Result<Vec<VoiceRole>, String> {
    let roles = {
        let mut cfg = state.config.write().await;
        let target = cfg
            .roles
            .iter_mut()
            .find(|r| r.id == role_id)
            .ok_or_else(|| "Роль не найдена".to_string())?;
        target.assigned_user_id = user_id.filter(|s| !s.trim().is_empty());
        cfg.save()?;
        cfg.roles.clone()
    };
    let tracks = state.recorder.refresh_roles(&roles);
    let _ = app.emit("roles:updated", &roles);
    let _ = app.emit("tracks:updated", &tracks);
    Ok(roles)
}

#[tauri::command]
pub async fn project_update_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    settings: ProjectSettings,
) -> Result<ProjectSettings, String> {
    {
        let mut cfg = state.config.write().await;
        cfg.project = settings.clone();
        cfg.save()?;
    }
    let takes = exporter::list_takes(&PathBuf::from(&settings.recordings_dir));
    let _ = app.emit("project:updated", &settings);
    let _ = app.emit("takes:updated", &takes);
    Ok(settings)
}

#[tauri::command]
pub async fn tracks_list(state: State<'_, Arc<AppState>>) -> Result<Vec<TrackState>, String> {
    Ok(state.recorder.list_tracks())
}

#[tauri::command]
pub async fn tracks_update_control(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    track_id: String,
    armed: Option<bool>,
    muted: Option<bool>,
    gain_db: Option<f32>,
) -> Result<Vec<TrackState>, String> {
    let tracks = state
        .recorder
        .update_track_control(&track_id, armed, muted, gain_db)
        .ok_or_else(|| "Дорожка не найдена".to_string())?;
    let _ = app.emit("tracks:updated", &tracks);
    Ok(tracks)
}

#[tauri::command]
pub async fn local_mic_list_devices() -> Result<Vec<AudioInputDevice>, String> {
    Ok(LocalMicManager::list_devices())
}

#[tauri::command]
pub async fn local_mic_toggle(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    enabled: bool,
    device_name: Option<String>,
) -> Result<LocalMicStatus, String> {
    let status = if enabled {
        state.recorder.local_mic.start(device_name)?
    } else {
        state.recorder.local_mic.stop()
    };
    let roles = state.config.read().await.roles.clone();
    let tracks = state
        .recorder
        .set_local_mic_track(status.active, status.device_name.clone(), &roles);
    let _ = app.emit("local_mic:status", &status);
    let _ = app.emit("tracks:updated", &tracks);
    Ok(status)
}

#[tauri::command]
pub async fn rec_start(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<RecordingStateSnapshot, String> {
    state.recorder.begin_countdown()?;
    let armed_count = state.recorder.list_tracks().iter().filter(|t| t.armed).count();
    if armed_count == 0 {
        return Err("Включите (Arm) хотя бы одну дорожку перед записью".to_string());
    }

    let settings = state.config.read().await.project.clone();
    if settings.countdown_secs > 0 {
        for rem in (1..=settings.countdown_secs).rev() {
            let snap = RecordingStateSnapshot {
                status: RecordingStatus::Countdown,
                countdown_remaining: rem,
                elapsed_sec: 0.0,
                active_take_dir: None,
                active_track_count: armed_count,
                markers: Vec::new(),
            };
            let _ = app.emit("rec:state", &snap);
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }

    let video_url = state.current_tab_url().await;
    let video_start_sec = {
        let vs = state.video_state.read().await;
        if vs.has_video {
            Some(vs.current_time)
        } else {
            None
        }
    };

    if settings.duck_video_on_rec {
        browser::eval_video_control(&app, "duck_on", Some(settings.duck_volume as f64));
    }
    if settings.auto_play_on_rec {
        browser::eval_video_control(&app, "play", None);
    }

    let snap = state
        .recorder
        .start_recording_now(&settings, video_url, video_start_sec)?;
    let _ = app.emit("rec:state", &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn rec_pause(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<RecordingStateSnapshot, String> {
    let snap = state.recorder.pause_recording()?;
    let _ = app.emit("rec:state", &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn rec_resume(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<RecordingStateSnapshot, String> {
    let snap = state.recorder.resume_recording()?;
    let _ = app.emit("rec:state", &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn rec_stop(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Option<TakeMetadata>, String> {
    let settings = state.config.read().await.project.clone();
    if settings.duck_video_on_rec {
        browser::eval_video_control(&app, "duck_off", None);
    }

    let meta = state.recorder.stop_recording()?;
    let idle = state.recorder.recording_snapshot();
    let takes = exporter::list_takes(&PathBuf::from(&settings.recordings_dir));
    let _ = app.emit("rec:state", &idle);
    let _ = app.emit("takes:updated", &takes);
    Ok(Some(meta))
}

#[tauri::command]
pub async fn rec_add_marker(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    label: Option<String>,
) -> Result<CueMarker, String> {
    let video_time = {
        let vs = state.video_state.read().await;
        if vs.has_video {
            Some(vs.current_time)
        } else {
            None
        }
    };
    let marker = state
        .recorder
        .add_marker(label.unwrap_or_default(), video_time)?;
    let _ = app.emit("rec:state", &state.recorder.recording_snapshot());
    Ok(marker)
}

#[tauri::command]
pub async fn takes_list(state: State<'_, Arc<AppState>>) -> Result<Vec<TakeMetadata>, String> {
    let dir = state.recordings_dir_path().await;
    Ok(exporter::list_takes(&dir))
}

#[tauri::command]
pub async fn takes_delete(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    take_id: String,
) -> Result<Vec<TakeMetadata>, String> {
    let dir = state.recordings_dir_path().await;
    exporter::delete_take(&dir, &take_id)?;
    let takes = exporter::list_takes(&dir);
    let _ = app.emit("takes:updated", &takes);
    Ok(takes)
}

#[tauri::command]
pub async fn takes_export_mixdown(
    state: State<'_, Arc<AppState>>,
    take_id: String,
    overrides: Vec<TrackMixOverride>,
) -> Result<String, String> {
    let dir = state.recordings_dir_path().await;
    let take = exporter::load_take_by_id(&dir, &take_id)?;
    exporter::export_mixdown_wav(&take, &overrides)
}

#[tauri::command]
pub async fn takes_export_reaper(
    state: State<'_, Arc<AppState>>,
    take_id: String,
) -> Result<String, String> {
    let dir = state.recordings_dir_path().await;
    let take = exporter::load_take_by_id(&dir, &take_id)?;
    exporter::export_reaper_rpp(&take)
}

#[tauri::command]
pub async fn takes_export_audacity(
    state: State<'_, Arc<AppState>>,
    take_id: String,
) -> Result<String, String> {
    let dir = state.recordings_dir_path().await;
    let take = exporter::load_take_by_id(&dir, &take_id)?;
    exporter::export_audacity_lof(&take)
}

#[tauri::command]
pub async fn takes_open_folder(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    take_id: Option<String>,
) -> Result<(), String> {
    let dir = state.recordings_dir_path().await;
    let target = if let Some(id) = take_id {
        exporter::find_take_dir_by_id(&dir, &id).unwrap_or(dir)
    } else {
        dir
    };
    std::fs::create_dir_all(&target).map_err(|e| format!("Не удалось открыть папку: {e}"))?;
    app.opener()
        .open_path(target.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| format!("Ошибка открытия проводника: {e}"))
}
