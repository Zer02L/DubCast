use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

use crate::adblock::AdblockState;
use crate::audio::recorder::MultitrackRecorder;
use crate::audio::{LocalMicStatus, RecordingStateSnapshot, TakeMetadata, TrackState};
use crate::discord::bot::DiscordManager;
use crate::discord::{DiscordStatus, VoiceMember};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    Split,
    Theater,
    Wide,
}

impl Default for LayoutMode {
    fn default() -> Self {
        Self::Split
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSettings {
    pub title: String,
    pub episode: String,
    pub recordings_dir: String,
    pub countdown_secs: u32,
    pub auto_play_on_rec: bool,
    pub duck_video_on_rec: bool,
    pub duck_volume: f32,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        let base_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("dubcast")
            .join("recordings");
        Self {
            title: "Anime Dub Project".to_string(),
            episode: "01".to_string(),
            recordings_dir: base_dir.to_string_lossy().to_string(),
            countdown_secs: 3,
            auto_play_on_rec: true,
            duck_video_on_rec: true,
            duck_volume: 0.22,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceRole {
    pub id: String,
    pub name: String,
    pub color: String,
    pub notes: String,
    pub discord_role_id: Option<String>,
    pub assigned_user_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdblockConfig {
    pub enabled: bool,
    pub video_ads: bool,
    pub popups: bool,
    pub banners: bool,
    pub trackers: bool,
    pub ru_anime_ads: bool,
    pub whitelist_domains: Vec<String>,
    pub custom_rules: String,
}

impl Default for AdblockConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            video_ads: true,
            popups: true,
            banners: true,
            trackers: true,
            ru_anime_ads: true,
            whitelist_domains: Vec::new(),
            custom_rules: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    pub url: String,
    pub note: String,
}

fn default_bookmarks() -> Vec<Bookmark> {
    vec![
        Bookmark {
            id: "bm-anilibria".to_string(),
            title: "AniLibria".to_string(),
            url: "https://anilibria.top".to_string(),
            note: "Онлайн-релизы и плеер".to_string(),
        },
        Bookmark {
            id: "bm-animego".to_string(),
            title: "AnimeGO".to_string(),
            url: "https://animego.org".to_string(),
            note: "Каталог с несколькими плеерами".to_string(),
        },
        Bookmark {
            id: "bm-jutsu".to_string(),
            title: "Jut.su".to_string(),
            url: "https://jut.su".to_string(),
            note: "Классический плеер без лишнего".to_string(),
        },
        Bookmark {
            id: "bm-shikimori".to_string(),
            title: "Shikimori".to_string(),
            url: "https://shikimori.one".to_string(),
            note: "Тайминги и база аниме".to_string(),
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiscordSavedConfig {
    pub token: String,
    pub remember_token: bool,
    pub last_guild_id: Option<String>,
    pub last_voice_channel_id: Option<String>,
    pub last_text_channel_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedConfig {
    pub project: ProjectSettings,
    pub roles: Vec<VoiceRole>,
    pub adblock: AdblockConfig,
    pub bookmarks: Vec<Bookmark>,
    pub discord: DiscordSavedConfig,
}

impl Default for PersistedConfig {
    fn default() -> Self {
        Self {
            project: ProjectSettings::default(),
            roles: vec![
                VoiceRole {
                    id: "role-hero".to_string(),
                    name: "Главный герой".to_string(),
                    color: "#22d3ee".to_string(),
                    notes: "Основная мужская партия".to_string(),
                    discord_role_id: None,
                    assigned_user_id: None,
                },
                VoiceRole {
                    id: "role-heroine".to_string(),
                    name: "Героиня".to_string(),
                    color: "#34d399".to_string(),
                    notes: "Основная женская партия".to_string(),
                    discord_role_id: None,
                    assigned_user_id: None,
                },
                VoiceRole {
                    id: "role-narrator".to_string(),
                    name: "Диктор / Массовка".to_string(),
                    color: "#f59e0b".to_string(),
                    notes: "Закадровый текст и второстепенные реплики".to_string(),
                    discord_role_id: None,
                    assigned_user_id: None,
                },
            ],
            adblock: AdblockConfig::default(),
            bookmarks: default_bookmarks(),
            discord: DiscordSavedConfig::default(),
        }
    }
}

impl PersistedConfig {
    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("dubcast")
            .join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<PersistedConfig>(&raw) {
                return parsed;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create config dir failed: {e}"))?;
        }
        let mut to_save = self.clone();
        if !to_save.discord.remember_token {
            to_save.discord.token.clear();
        }
        let json = serde_json::to_string_pretty(&to_save)
            .map_err(|e| format!("serialize config failed: {e}"))?;
        let tmp_path = path.with_extension("json.tmp");
        std::fs::write(&tmp_path, json).map_err(|e| format!("write config tmp failed: {e}"))?;
        std::fs::rename(&tmp_path, &path).map_err(|e| format!("rename config failed: {e}"))?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserTab {
    pub id: String,
    pub title: String,
    pub url: String,
    pub is_local_video: bool,
    pub is_start_page: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VideoState {
    pub has_video: bool,
    pub current_time: f64,
    pub duration: f64,
    pub paused: bool,
    pub playback_rate: f64,
    pub muted: bool,
    pub volume: f64,
    pub page_title: String,
    pub ducked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeInfo {
    pub port: u16,
    pub token: String,
}

impl BridgeInfo {
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn start_url(&self) -> String {
        format!("{}/start?token={}", self.base_url(), self.token)
    }

    pub fn local_player_url(&self, id: &str) -> String {
        format!("{}/local-player/{}?token={}", self.base_url(), id, self.token)
    }

    pub fn local_video_url(&self, id: &str) -> String {
        format!("{}/local-video/{}?token={}", self.base_url(), id, self.token)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdblockBlockedEvent {
    pub id: String,
    pub timestamp: String,
    pub url: String,
    pub category: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdblockSnapshot {
    pub config: AdblockConfig,
    pub blocked_total: u64,
    pub blocked_popups: u64,
    pub recent_logs: Vec<AdblockBlockedEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserTabsSnapshot {
    pub tabs: Vec<BrowserTab>,
    pub active_tab_id: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBootstrap {
    pub config: PersistedConfig,
    pub browser: BrowserTabsSnapshot,
    pub layout_mode: LayoutMode,
    pub video_state: VideoState,
    pub adblock: AdblockSnapshot,
    pub discord: DiscordStatus,
    pub voice_members: Vec<VoiceMember>,
    pub tracks: Vec<TrackState>,
    pub recording: RecordingStateSnapshot,
    pub takes: Vec<TakeMetadata>,
    pub bridge: BridgeInfo,
    pub local_mic: LocalMicStatus,
}

pub struct AppState {
    pub config: RwLock<PersistedConfig>,
    pub layout_mode: RwLock<LayoutMode>,
    pub tabs: RwLock<Vec<BrowserTab>>,
    pub active_tab_id: RwLock<String>,
    pub history_back: RwLock<HashMap<String, Vec<String>>>,
    pub history_forward: RwLock<HashMap<String, Vec<String>>>,
    pub video_state: RwLock<VideoState>,
    pub local_videos: RwLock<HashMap<String, PathBuf>>,
    pub bridge: RwLock<BridgeInfo>,
    pub adblock: Arc<RwLock<AdblockState>>,
    pub recorder: Arc<MultitrackRecorder>,
    pub discord: Arc<DiscordManager>,
}

impl AppState {
    pub fn new(config: PersistedConfig, bridge: BridgeInfo) -> Arc<Self> {
        let adblock = Arc::new(RwLock::new(AdblockState::new(&config.adblock)));
        let recorder = Arc::new(MultitrackRecorder::new());
        let discord = Arc::new(DiscordManager::new());

        let start_tab = BrowserTab {
            id: "tab-1".to_string(),
            title: "Старт — DubCast".to_string(),
            url: bridge.start_url(),
            is_local_video: false,
            is_start_page: true,
        };

        Arc::new(Self {
            config: RwLock::new(config),
            layout_mode: RwLock::new(LayoutMode::Split),
            tabs: RwLock::new(vec![start_tab]),
            active_tab_id: RwLock::new("tab-1".to_string()),
            history_back: RwLock::new(HashMap::new()),
            history_forward: RwLock::new(HashMap::new()),
            video_state: RwLock::new(VideoState::default()),
            local_videos: RwLock::new(HashMap::new()),
            bridge: RwLock::new(bridge),
            adblock,
            recorder,
            discord,
        })
    }

    pub async fn recordings_dir_path(&self) -> PathBuf {
        let cfg = self.config.read().await;
        PathBuf::from(&cfg.project.recordings_dir)
    }

    pub async fn current_tab_url(&self) -> String {
        let active_id = self.active_tab_id.read().await.clone();
        let tabs = self.tabs.read().await;
        tabs.iter()
            .find(|t| t.id == active_id)
            .map(|t| t.url.clone())
            .unwrap_or_default()
    }

    pub async fn tabs_snapshot(&self) -> BrowserTabsSnapshot {
        let active_id = self.active_tab_id.read().await.clone();
        let tabs = self.tabs.read().await.clone();
        let back = self.history_back.read().await;
        let fwd = self.history_forward.read().await;
        let can_go_back = back.get(&active_id).map(|v| !v.is_empty()).unwrap_or(false);
        let can_go_forward = fwd.get(&active_id).map(|v| !v.is_empty()).unwrap_or(false);
        BrowserTabsSnapshot {
            tabs,
            active_tab_id: active_id,
            can_go_back,
            can_go_forward,
        }
    }
}

pub fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("dubcast")
}

pub fn ensure_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("failed to create {}: {e}", path.display()))
}
