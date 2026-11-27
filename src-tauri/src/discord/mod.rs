pub mod bot;
pub mod demo;
pub mod roles;
pub mod voice;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiscordConnectionPhase {
    Disconnected,
    Connecting,
    Ready,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordStatus {
    pub phase: DiscordConnectionPhase,
    pub bot_tag: Option<String>,
    pub bot_id: Option<String>,
    pub invite_url: Option<String>,
    pub connected_guild_id: Option<String>,
    pub connected_channel_id: Option<String>,
    pub connected_channel_name: Option<String>,
    pub demo_mode: bool,
    pub demo_signal: bool,
    pub error: Option<String>,
}

impl Default for DiscordStatus {
    fn default() -> Self {
        Self {
            phase: DiscordConnectionPhase::Disconnected,
            bot_tag: None,
            bot_id: None,
            invite_url: None,
            connected_guild_id: None,
            connected_channel_id: None,
            connected_channel_name: None,
            demo_mode: false,
            demo_signal: false,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelInfo {
    pub id: String,
    pub name: String,
    pub kind: String, // "voice" | "text" | "stage"
    pub user_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordRoleInfo {
    pub id: String,
    pub name: String,
    pub color: String,
    pub managed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuildInfo {
    pub id: String,
    pub name: String,
    pub voice_channels: Vec<ChannelInfo>,
    pub text_channels: Vec<ChannelInfo>,
    pub roles: Vec<DiscordRoleInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceMember {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub is_demo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleSyncReport {
    pub created: usize,
    pub assigned: usize,
    pub removed: usize,
    pub warnings: Vec<String>,
}
