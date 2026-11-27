use serenity::cache::Cache;
use serenity::http::Http;
use serenity::model::channel::ChannelType;
use serenity::model::guild::Guild;
use serenity::model::id::{ChannelId, GuildId, UserId};

use crate::discord::{ChannelInfo, DiscordRoleInfo, GuildInfo, VoiceMember};

pub(super) fn guild_to_info(guild: &Guild) -> GuildInfo {
    let mut voice_channels = Vec::new();
    let mut text_channels = Vec::new();

    for (cid, ch) in &guild.channels {
        match ch.kind {
            ChannelType::Voice | ChannelType::Stage => {
                let count = guild
                    .voice_states
                    .values()
                    .filter(|vs| vs.channel_id == Some(*cid))
                    .count();
                voice_channels.push(ChannelInfo {
                    id: cid.get().to_string(),
                    name: ch.name.clone(),
                    kind: if ch.kind == ChannelType::Stage {
                        "stage".to_string()
                    } else {
                        "voice".to_string()
                    },
                    user_count: count,
                });
            }
            ChannelType::Text => {
                text_channels.push(ChannelInfo {
                    id: cid.get().to_string(),
                    name: ch.name.clone(),
                    kind: "text".to_string(),
                    user_count: 0,
                });
            }
            _ => {}
        }
    }
    voice_channels.sort_by(|a, b| a.name.cmp(&b.name));
    text_channels.sort_by(|a, b| a.name.cmp(&b.name));

    let mut roles: Vec<DiscordRoleInfo> = guild
        .roles
        .iter()
        .filter(|(rid, _)| rid.get() != guild.id.get())
        .map(|(rid, r)| DiscordRoleInfo {
            id: rid.get().to_string(),
            name: r.name.clone(),
            color: format!("#{:06x}", r.colour.0),
            managed: r.managed,
        })
        .collect();
    roles.sort_by(|a, b| a.name.cmp(&b.name));

    GuildInfo {
        id: guild.id.get().to_string(),
        name: guild.name.clone(),
        voice_channels,
        text_channels,
        roles,
    }
}

pub(super) async fn collect_voice_members(
    cache: &Cache,
    http: &Http,
    guild_id: GuildId,
    channel_id: ChannelId,
) -> Vec<VoiceMember> {
    let mut user_ids: Vec<(UserId, bool, bool)> = Vec::new();
    if let Some(guild) = cache.guild(guild_id) {
        for vs in guild.voice_states.values() {
            if vs.channel_id == Some(channel_id) {
                user_ids.push((vs.user_id, vs.self_mute, vs.self_deaf));
            }
        }
    }

    let mut members = Vec::new();
    for (uid, self_mute, self_deaf) in user_ids {
        let cached_member = cache
            .guild(guild_id)
            .and_then(|g| g.members.get(&uid).cloned());

        let (is_bot, username, display_name, avatar_url) = if let Some(m) = cached_member {
            (
                m.user.bot,
                m.user.name.clone(),
                m.display_name().to_string(),
                m.user.avatar_url(),
            )
        } else if let Ok(m) = guild_id.member(http, uid).await {
            (
                m.user.bot,
                m.user.name.clone(),
                m.display_name().to_string(),
                m.user.avatar_url(),
            )
        } else {
            continue;
        };

        if is_bot {
            continue;
        }
        members.push(VoiceMember {
            user_id: uid.get().to_string(),
            username,
            display_name,
            avatar_url,
            self_mute,
            self_deaf,
            is_demo: false,
        });
    }

    members.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    members
}
