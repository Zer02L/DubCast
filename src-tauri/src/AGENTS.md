# Rust Core Runtime (`src-tauri/src/`)

## Purpose

Core Rust backend runtime: startup orchestration, shared state, config persistence, and the Tauri IPC command surface.

## Ownership

- Owns `main.rs`, `lib.rs`, `state.rs`, `commands.rs`.
- Delegates domain engines to child `AGENTS.md` files under `adblock/`, `audio/`, `bridge/`, `browser/`, and `discord/`.

## Local Contracts

- `main.rs` sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` and defaults `GST_PLUGIN_FEATURE_RANK` (demoting `nvcodec` decoders to `NONE` when unset) on Linux before invoking `dubcast_lib::run()`.
- `lib.rs` startup sequence: load `PersistedConfig` -> initialize `AppState` with a random UUID bridge token -> start loopback Axum bridge (`bridge::start_bridge`) synchronously and patch the initial start tab URL -> spawn 20ms audio pacemaker (`audio::recorder::spawn_pacemaker`) -> build `main` window and child webviews (`browser::setup_browser_window`) -> register all 43 IPC commands in `tauri::generate_handler!`.
- `state.rs` owns `AppState` (`tokio::sync::RwLock` fields + `Arc<MultitrackRecorder>` + `Arc<DiscordManager>`), shared IPC DTOs, `BridgeInfo` URL builders, `cache_dir()`, and `PersistedConfig` atomic JSON persistence at `<config_dir>/dubcast/config.json` (writes `.json.tmp` then renames; clears `discord.token` on save whenever `remember_token == false`).
- `commands.rs` implements all 43 `#[tauri::command]` handlers, returning `Result<T, String>` with Russian user-facing error messages and emitting Tauri events after mutations (`layout:changed`, `bookmarks:updated`, `adblock:snapshot`, `roles:updated`, `tracks:updated`, `project:updated`, `takes:updated`, `local_mic:status`, `rec:state`).
- `rec_start` flow: checks recording idle (`begin_countdown`) and armed tracks > 0 -> emits 1s `Countdown` ticks if `countdown_secs > 0` -> captures active tab URL + video time -> optionally ducks and plays video -> starts multitrack WAV session. `rec_stop` un-ducks video, finalizes WAVs/manifest, and emits `rec:state` + `takes:updated`.

## Work Guidance

- Keep every `#[tauri::command]` registered in `lib.rs` and mirrored in `src/api/tauri.ts` and `src/types/dubcast.ts`.
- Drop `RwLock` guards before awaiting across subsystems or invoking commands that re-acquire locks.

## Verification

- `make test` (`nix develop path:. --command cargo test --manifest-path src-tauri/Cargo.toml`)

## Child DOX Index

- `adblock/AGENTS.md` — Three-layer AdBlock engine (Brave `adblock`, WebKit JSON blocker, injected page script + video sync bridge).
- `audio/AGENTS.md` — Audio constants/DTOs, local mic capture (`cpal`), WAV mixdown & Reaper/Audacity exporters, and multitrack recorder.
- `bridge/AGENTS.md` — Authenticated loopback Axum HTTP bridge serving start/player pages, range-streamed video, WAV stems, and telemetry ingest.
- `browser/AGENTS.md` — Multi-webview window layout, tab/history manager, navigation/popup interception, and Linux WebKit2GTK filter FFI.
- `discord/AGENTS.md` — Discord bot lifecycle, Songbird voice reception, role sync & interactive cast board, and 3-actor Demo room.
