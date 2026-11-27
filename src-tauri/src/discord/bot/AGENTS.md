# Discord Bot Lifecycle & Handlers (`src-tauri/src/discord/bot/`)

## Purpose

Serenity 0.12 gateway bot manager, Discord gateway/interaction event handler, and cached/HTTP guild and voice-member projection helpers.

## Ownership

- Owns `mod.rs`, `handler.rs`, `helpers.rs`.

## Local Contracts

- `DiscordManager` (`mod.rs`): coordinates live Serenity client (`http`, `cache`, `songbird`, `shard_manager`) mutually exclusively with `DemoTaskHandle` (connecting a bot stops demo; enabling demo shuts down live shards).
- Songbird decoder is configured for `DecodeMode::Decode(DecodeConfig::new(Channels::Mono, SampleRate::Hz48000))`.
- Gateway intents are strictly non-privileged: `GatewayIntents::GUILDS | GatewayIntents::GUILD_VOICE_STATES`.
- `BotHandler` (`handler.rs`):
  - `ready`: marks status `Ready`, builds invite URL with permissions bitmask `271584256` (`ViewChannel | SendMessages | EmbedLinks | Connect | ManageRoles`), emits `discord:status` and `discord:guilds`.
  - `guild_create`: emits updated `discord:guilds`.
  - `voice_state_update`: filters to connected guild, refreshes non-bot members in connected voice channel via `helpers::collect_voice_members`, syncs recorder sources, and emits `discord:voice_users`, `tracks:updated`, `discord:guilds`.
  - `interaction_create`: handles `dubcast:claim:<role_id>` and `dubcast:release:<role_id>` button clicks, mutates and saves `config.roles`, refreshes recorder roles, emits `roles:updated` + `tracks:updated`, edits the Discord role board message in place, and sends an ephemeral confirmation.
- `helpers.rs`: `guild_to_info` extracts sorted voice/stage channels (with occupancy), text channels, and non-`@everyone` roles; `collect_voice_members` resolves voice-channel users from Serenity cache with HTTP fallback and excludes bot accounts.

## Work Guidance

- Do not add privileged gateway intents (`GUILD_MEMBERS`, `MESSAGE_CONTENT`, `GUILD_PRESENCES`) unless explicitly required and documented; member details fall back to HTTP lookup.

## Verification

## Child DOX Index

- None — all files in this folder are owned directly here.
