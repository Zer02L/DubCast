# Discord & Demo Integration (`src-tauri/src/discord/`)

## Purpose

Discord integration domain types, Songbird per-user voice audio reception, Discord server role sync and interactive cast board, and tokenless 3-actor Demo room simulator.

## Ownership

- Owns `mod.rs`, `voice.rs`, `roles.rs`, `demo.rs`.
- Delegates Serenity client/gateway lifecycle and event handling to `bot/AGENTS.md`.

## Local Contracts

- `mod.rs`: shared serde DTOs (`DiscordConnectionPhase`, `DiscordStatus`, `ChannelInfo`, `DiscordRoleInfo`, `GuildInfo`, `VoiceMember`, `RoleSyncReport`).
- `voice.rs`: `join_voice_and_listen` joins via Songbird, clears old SSRCs, explicitly sets `call.deafen(false)` and `call.mute(true)`, and attaches `VoiceReceiverHandler` to `SpeakingStateUpdate` (binds `ssrc -> user_id`), `ClientDisconnect` (cleans user SSRC/queue), and `VoiceTick` (forwards `decoded_voice` PCM to `recorder.push_discord_stereo_by_ssrc`).
- `roles.rs`:
  - `sync_roles_to_discord`: fetches guild roles and non-demo voice members once per sync (avoiding R×M HTTP calls), resolves roles by `discord_role_id` or case-insensitive name, creates missing mentionable roles with `parse_hex_color`, adds/removes roles on members, and collects permission/hierarchy errors in `RoleSyncReport.warnings`.
  - `build_role_board_embed_and_rows` / `post_role_board` / `update_role_board_message`: renders up to 25 role buttons (5 per action row) with `custom_id` `dubcast:claim:<role_id>` or `dubcast:release:<role_id>`.
- `demo.rs`: simulates 3 actors (`demo-alex`, `demo-maria`, `demo-dmitry`) in staggered 800ms windows across a 2.7s cycle, optionally pushing synthesized 48kHz mono 960-sample frames into `demo:<actor_id>` tracks every 20ms; stopped via `tokio::sync::watch` (`DemoTaskHandle`).

## Work Guidance

- Never deafen the Songbird call (`call.deafen(false)` is mandatory or Discord stops sending incoming user voice packets).
- Respect Discord's 25-button / 5-action-row component limit in `roles.rs`.

## Verification

## Child DOX Index

- `bot/AGENTS.md` — `DiscordManager` lifecycle, Serenity `EventHandler`, and guild/voice-member collection helpers.
