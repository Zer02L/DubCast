# AdBlock Engine (`src-tauri/src/adblock/`)

## Purpose

Three-layer ad/tracker/popup blocker tailored for anime streaming sites plus the injected browser-to-studio video telemetry and control bridge.

## Ownership

- Owns `mod.rs`, `engine.rs`, `rules.rs`, `injected.rs`, `webkit.rs`, `tests.rs`.

## Local Contracts

- **Layer 1 (`mod.rs`, `engine.rs`, `rules.rs`)**: `AdblockState` wraps `adblock::engine::Engine` built from category rule tables (`VIDEO_AD_RULES`, `POPUP_RULES`, `BANNER_RULES`, `ANIME_AD_SCRIPT_RULES`, `TRACKER_RULES`, `RU_ANIME_AD_RULES`, plus user `custom_rules`). `check_url` never blocks `about:`, `data:`, `blob:`, `javascript:`, `127.0.0.1`, `localhost`, or whitelisted source/target hosts (exact host or subdomain suffix). Logs cap at `MAX_BLOCKED_LOGS = 80` (`VecDeque`, newest first, URL truncated to 140 chars).
- **Layer 2 (`webkit.rs`)**: `build_webkit_content_blocker_json` emits WebKit Content Blocker JSON (`[]` when disabled). Third-party domain rules use `^https?://+([^:/]+\.)?<escaped>[:/]` with `load-type: ["third-party"]`; first-party anime ad paths (`ANIME_AD_PATH_RULES`) are explicitly scoped with `if-domain` to `ANIME_SITE_HOSTS`; whitelisted hosts map to `unless-domain` (`*domain`).
- **Layer 3 (`injected.rs`)**: `build_injected_script(&BridgeInfo)` runs once per document (`window.__dubcastInjected`) to shield `window.open`, block ad `<a href>` clicks, intercept `fetch`/`XMLHttpRequest`, inject cosmetic CSS + 180ms-debounced incremental `MutationObserver` + `WeakSet`-tracked, read/write-batched `AD_NODE_RE` node hiding (preserving `<video>`, video ancestors, and >90% viewport nodes) and transparent full-screen click-hijack overlay removal (`z-index >= 999`, using `textContent` rather than layout-forcing `innerText`), report blocks via deduplicated/rate-limited JSON POSTs to `/adblock-event`, expose `window.__dubcastSetAdblockConfig(next)` and `window.__dubcastVideo.control(action, value)`, and send change-gated primary `<video>` telemetry (in-flight guarded, 400ms poll / 5s heartbeat) via captured native `fetch` to `/video-telemetry`. It also replaces `document.startViewTransition` with a synchronous-callback shim: WebKitGTK 2.54 aborts in `FrameRenderer::graphicsLayerFactory()` when a page calls the native API inside DubCast's reparented multi-webview window.

## Work Guidance

- **WebKit regex constraint**: WebKit `url-filter` forbids regex alternation (`|`) and end anchor (`$`). Emit one rule per pattern and escape domains with `escape_webkit_regex`. Breaking this invalidates the entire compiled WebKit filter list.
- Keep `AD_NODE_RE` token-bounded so legitimate classes like `download`, `badge`, or `fade` are never hidden, and never hide elements containing `<video>`.

## Verification

- `nix develop path:. --command cargo test --manifest-path src-tauri/Cargo.toml adblock::` (8 unit tests in `tests.rs`, including `webkit_url_filters_have_no_disjunctions`).

## Child DOX Index

- None — all files in this folder are owned directly here.
