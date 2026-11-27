pub mod exporter;
pub mod local_mic;
pub mod recorder;

use serde::{Deserialize, Serialize};

pub const SAMPLE_RATE: u32 = 48_000;
pub const TICK_MS: u64 = 20;
pub const TICK_SAMPLES: usize = 960; // 48_000 * 20 / 1000

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrackSource {
    DiscordUser {
        user_id: String,
        username: String,
        display_name: String,
        avatar_url: Option<String>,
    },
    LocalMic {
        device_name: String,
    },
    DemoActor {
        actor_id: String,
        display_name: String,
    },
}

impl TrackSource {
    pub fn track_id(&self) -> String {
        match self {
            TrackSource::DiscordUser { user_id, .. } => format!("discord:{user_id}"),
            TrackSource::LocalMic { .. } => "local:mic".to_string(),
            TrackSource::DemoActor { actor_id, .. } => format!("demo:{actor_id}"),
        }
    }

    pub fn actor_name(&self) -> &str {
        match self {
            TrackSource::DiscordUser { display_name, .. } => display_name,
            TrackSource::LocalMic { device_name } => device_name,
            TrackSource::DemoActor { display_name, .. } => display_name,
        }
    }

    pub fn user_id(&self) -> Option<&str> {
        match self {
            TrackSource::DiscordUser { user_id, .. } => Some(user_id),
            TrackSource::DemoActor { actor_id, .. } => Some(actor_id),
            TrackSource::LocalMic { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackState {
    pub id: String,
    pub source: TrackSource,
    pub role_id: Option<String>,
    pub role_name: Option<String>,
    pub role_color: Option<String>,
    pub armed: bool,
    pub muted: bool,
    pub gain_db: f32,
    pub online: bool,
    pub speaking: bool,
    pub rms_db: f32,
    pub peak_db: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackLevelPayload {
    pub track_id: String,
    pub speaking: bool,
    pub rms_db: f32,
    pub peak_db: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecordingStatus {
    Idle,
    Countdown,
    Recording,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CueMarker {
    pub id: String,
    pub rec_time_sec: f64,
    pub video_time_sec: Option<f64>,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStateSnapshot {
    pub status: RecordingStatus,
    pub countdown_remaining: u32,
    pub elapsed_sec: f64,
    pub active_take_dir: Option<String>,
    pub active_track_count: usize,
    pub markers: Vec<CueMarker>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedTrackInfo {
    pub track_id: String,
    pub file_name: String,
    pub actor_name: String,
    pub user_id: Option<String>,
    pub role_id: Option<String>,
    pub role_name: Option<String>,
    pub role_color: Option<String>,
    pub gain_db: f32,
    pub muted: bool,
    pub sample_count: u64,
    pub duration_sec: f64,
    pub waveform_peaks: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeMetadata {
    pub id: String,
    pub project_title: String,
    pub episode: String,
    pub take_number: u32,
    pub created_at: String,
    pub duration_sec: f64,
    pub sample_rate: u32,
    pub video_url: String,
    pub video_start_sec: Option<f64>,
    pub dir_path: String,
    pub tracks: Vec<RecordedTrackInfo>,
    pub markers: Vec<CueMarker>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMixOverride {
    pub track_id: String,
    pub muted: bool,
    pub gain_db: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInputDevice {
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalMicStatus {
    pub active: bool,
    pub device_name: Option<String>,
    pub error: Option<String>,
}

pub fn sanitize_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_sep = false;
    for ch in raw.trim().chars() {
        if ch.is_alphanumeric() || ch == '-' {
            out.push(ch);
            prev_sep = false;
        } else if !prev_sep {
            out.push('_');
            prev_sep = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "track".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}
