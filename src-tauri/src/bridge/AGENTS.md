# Local Loopback Bridge (`src-tauri/src/bridge/`)

## Purpose

Authenticated loopback HTTP server (Axum 0.8) bridging the isolated `browser` webview and Web Audio audition player to Rust backend state and local media files.

## Ownership

- Owns `mod.rs`, `media.rs`, `pages.rs`.

## Local Contracts

- Binds strictly to `127.0.0.1:0` (ephemeral loopback port) during startup and updates `AppState.bridge` with the assigned port and per-session UUID `token`.
- Every non-`OPTIONS` route requires `?token=<bridge.token>` verified by `check_token` (403 on mismatch).
- Routes:
  - `GET /start` (`pages.rs`): dark start page showing saved bookmarks, URL launcher, and blocked ad count.
  - `GET /local-player/{id}` (`pages.rs`): HTML5 `<video>` wrapper with Space / Arrow / `[` / `]` hotkeys referencing `/local-video/{id}`.
  - `GET /local-video/{id}` (`media.rs`): streams files registered in `AppState.local_videos` with `HEAD` and HTTP `Range: bytes=...` (`206 Partial Content`, `416 Range Not Satisfiable`) and extension MIME lookup (`mp4`/`m4v`, `webm`, `mkv`, `mov`, `avi`).
  - `GET /take-audio/{take_id}/{filename}` + `OPTIONS` (`media.rs`): CORS-enabled `audio/wav` streaming for `useTakePlayback.ts`; enforces `is_safe_segment` and `tokio::fs::canonicalize` containment under `recordings_dir`.
  - `POST /video-telemetry` + `OPTIONS` (`mod.rs`): parses `VideoState` JSON body, updates `AppState.video_state`, and emits `browser:video_state`.
  - `POST /adblock-event` + `OPTIONS` (`mod.rs`): parses `AdblockEventPayload` JSON body, calls `adblock.record_external_block`, and emits `adblock:snapshot`.

## Work Guidance

- Never bind the bridge to a non-loopback address (`0.0.0.0`) or skip `check_token`.
- Escape every dynamic string inserted into HTML in `pages.rs` with `html_escape`.
- Keep path-traversal guards (`is_safe_segment` + canonical root check) intact on any filesystem route.

## Verification

## Child DOX Index

- None — all files in this folder are owned directly here.
