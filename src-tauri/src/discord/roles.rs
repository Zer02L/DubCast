use std::collections::HashMap;

use serenity::builder::{
    CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage, EditRole,
};
use serenity::http::Http;
use serenity::model::application::ButtonStyle;
use serenity::model::colour::Colour;
use serenity::model::guild::Member;
use serenity::model::id::{ChannelId, GuildId, RoleId, UserId};

use crate::discord::{RoleSyncReport, VoiceMember};
use crate::state::VoiceRole;

pub fn parse_hex_color(hex: &str) -> u32 {
    let clean = hex.trim().trim_start_matches('#');
    u32::from_str_radix(clean, 16).unwrap_or(0x22d3ee)
}

pub async fn sync_roles_to_discord(
    http: &Http,
    guild_id: u64,
    roles: &mut [VoiceRole],
    voice_members: &[VoiceMember],
) -> Result<RoleSyncReport, String> {
    let g_id = GuildId::new(guild_id);
    let existing_roles = g_id
        .roles(http)
        .await
        .map_err(|e| format!("Не удалось получить роли сервера Discord: {e}"))?;

    let mut report = RoleSyncReport {
        created: 0,
        assigned: 0,
        removed: 0,
        warnings: Vec::new(),
    };

    // Look roles up by name in O(1) instead of scanning the whole map per role.
    let mut roles_by_name: HashMap<String, RoleId> =
        HashMap::with_capacity(existing_roles.len());
    for (rid, role) in existing_roles.iter() {
        // Match the previous `.find()` semantics: first duplicate name wins.
        roles_by_name
            .entry(role.name.to_ascii_lowercase())
            .or_insert(*rid);
    }

    // Fetch every voice member once. The previous implementation re-fetched
    // each member inside the role loop: R roles x M members HTTP requests.
    // Local role lists are kept in sync after successful add/remove calls.
    let member_ids: Vec<u64> = voice_members
        .iter()
        .filter(|m| !m.is_demo)
        .filter_map(|m| m.user_id.parse::<u64>().ok())
        .collect();
    let mut members: HashMap<u64, Member> = HashMap::with_capacity(member_ids.len());
    for &uid in &member_ids {
        if let Ok(member) = g_id.member(http, UserId::new(uid)).await {
            members.insert(uid, member);
        }
    }

    for role in roles.iter_mut() {
        let mut target_role_id: Option<RoleId> = role
            .discord_role_id
            .as_deref()
            .and_then(|s| s.parse::<u64>().ok())
            .map(RoleId::new)
            .filter(|rid| existing_roles.contains_key(rid));

        if target_role_id.is_none() {
            target_role_id = roles_by_name.get(&role.name.to_ascii_lowercase()).copied();
        }

        if target_role_id.is_none() {
            let color_val = Colour::new(parse_hex_color(&role.color));
            match g_id
                .create_role(
                    http,
                    EditRole::new()
                        .name(&role.name)
                        .colour(color_val)
                        .mentionable(true),
                )
                .await
            {
                Ok(created_role) => {
                    target_role_id = Some(created_role.id);
                    role.discord_role_id = Some(created_role.id.get().to_string());
                    report.created += 1;
                }
                Err(err) => {
                    report.warnings.push(format!(
                        "Не удалось создать роль '{}': {} (проверьте право Manage Roles)",
                        role.name, err
                    ));
                    continue;
                }
            }
        } else if let Some(rid) = target_role_id {
            role.discord_role_id = Some(rid.get().to_string());
        }

        let Some(rid) = target_role_id else {
            continue;
        };

        let assigned_uid = role
            .assigned_user_id
            .as_deref()
            .and_then(|s| s.parse::<u64>().ok());

        for (&uid, member) in members.iter_mut() {
            let has_role = member.roles.contains(&rid);
            if Some(uid) == assigned_uid {
                if !has_role {
                    match member.add_role(http, rid).await {
                        Ok(()) => {
                            member.roles.push(rid);
                            report.assigned += 1;
                        }
                        Err(e) => report.warnings.push(format!(
                            "Не удалось выдать роль '{}' пользователю {}: {} (проверьте иерархию ролей бота)",
                            role.name, member.display_name(), e
                        )),
                    }
                }
            } else if has_role {
                match member.remove_role(http, rid).await {
                    Ok(()) => {
                        member.roles.retain(|r| *r != rid);
                        report.removed += 1;
                    }
                    Err(e) => report.warnings.push(format!(
                        "Не удалось снять роль '{}' с {}: {}",
                        role.name, member.display_name(), e
                    )),
                }
            }
        }
    }

    Ok(report)
}

pub fn build_role_board_embed_and_rows(
    project_title: &str,
    episode: &str,
    roles: &[VoiceRole],
    voice_members: &[VoiceMember],
) -> (CreateEmbed, Vec<CreateActionRow>) {
    let member_names: HashMap<&str, &str> = voice_members
        .iter()
        .map(|m| (m.user_id.as_str(), m.display_name.as_str()))
        .collect();

    let mut desc = String::new();
    if roles.is_empty() {
        desc.push_str("Список ролей пуст. Добавьте персонажей в DubCast.");
    } else {
        for role in roles {
            let actor = match role.assigned_user_id.as_deref() {
                Some(uid) => {
                    if let Some(name) = member_names.get(uid) {
                        format!("<@{uid}> ({name})")
                    } else {
                        format!("<@{uid}>")
                    }
                }
                None => "*Свободна*".to_string(),
            };
            let note = if role.notes.trim().is_empty() {
                String::new()
            } else {
                format!(" — {}", role.notes.trim())
            };
            desc.push_str(&format!("• **{}** → {}{}\n", role.name, actor, note));
        }
    }

    let embed = CreateEmbed::new()
        .title(format!("Распределение ролей · {project_title} (Серия {episode})"))
        .description(desc)
        .colour(Colour::new(0x22d3ee));

    let mut rows = Vec::new();
    let mut current_buttons: Vec<CreateButton> = Vec::new();

    for role in roles.iter().take(25) {
        let taken = role.assigned_user_id.is_some();
        let custom_id = if taken {
            format!("dubcast:release:{}", role.id)
        } else {
            format!("dubcast:claim:{}", role.id)
        };
        let label_prefix = if taken { "Снять: " } else { "Взять: " };
        let short_name: String = role.name.chars().take(65).collect();
        let btn = CreateButton::new(custom_id)
            .label(format!("{label_prefix}{short_name}"))
            .style(if taken {
                ButtonStyle::Secondary
            } else {
                ButtonStyle::Primary
            });
        current_buttons.push(btn);
        if current_buttons.len() == 5 {
            rows.push(CreateActionRow::Buttons(std::mem::take(&mut current_buttons)));
        }
    }
    if !current_buttons.is_empty() {
        rows.push(CreateActionRow::Buttons(current_buttons));
    }

    (embed, rows)
}

pub async fn post_role_board(
    http: &Http,
    channel_id: u64,
    project_title: &str,
    episode: &str,
    roles: &[VoiceRole],
    voice_members: &[VoiceMember],
) -> Result<u64, String> {
    let ch = ChannelId::new(channel_id);
    let (embed, rows) =
        build_role_board_embed_and_rows(project_title, episode, roles, voice_members);

    let msg = ch
        .send_message(http, CreateMessage::new().embed(embed).components(rows))
        .await
        .map_err(|e| format!("Не удалось отправить доску ролей в Discord: {e}"))?;

    Ok(msg.id.get())
}

pub async fn update_role_board_message(
    http: &Http,
    channel_id: u64,
    message_id: u64,
    project_title: &str,
    episode: &str,
    roles: &[VoiceRole],
    voice_members: &[VoiceMember],
) -> Result<(), String> {
    let ch = ChannelId::new(channel_id);
    let (embed, rows) =
        build_role_board_embed_and_rows(project_title, episode, roles, voice_members);

    ch.edit_message(
        http,
        serenity::model::id::MessageId::new(message_id),
        EditMessage::new().embed(embed).components(rows),
    )
    .await
    .map_err(|e| format!("Не удалось обновить доску ролей: {e}"))?;
    Ok(())
}
