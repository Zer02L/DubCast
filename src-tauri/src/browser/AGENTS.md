# Browser Window & Tabs (`src-tauri/src/browser/`)

## Purpose

Main multi-webview window layout manager, browser tab/history state machine, navigation/popup adblock interception, and Linux WebKit2GTK content filter FFI.

## Ownership

- Owns `mod.rs`, `linux_layout.rs`, `tabs.rs`, `webkit_filter.rs`.

## Local Contracts

- `setup_browser_window` (`mod.rs`) builds `main` (1440×860, min 980×620) with `topbar` (`index.html?view=topbar`) and `studio` (`index.html?view=studio`), then spawns a 160ms-delayed main-thread task to add `browser` after GTK window realization.
- `compute_bounds` uses `TOPBAR_HEIGHT = 68.0` and logical coordinates (`phys / scale_factor`):
  - `Split`: studio width `min(430, max(240, w - 320))`
  - `Theater`: studio width `56.0`
  - `Wide`: studio width `clamp(w * 0.60, 520, max(520, w - 320))`
  - Browser width: `max(320, w - studio_w)`
- `linux_layout.rs`: on Linux (`#[cfg(target_os = "linux")]`), `wry` ignores `set_bounds` inside Tauri's `default_vbox`, so `apply_linux_layout` reparents the WebKit2GTK widgets into `default_vbox` -> `topbar` (`68px` fixed top slot) + horizontal `gtk::Paned` (`#dubcast-body-paned` with dark 3px separator, `browser` in `pack1`, `studio` in `pack2`) and skips redundant repacks/position updates when unchanged; non-Linux is a no-op stub and uses `wv.set_bounds`. `WindowEvent::Resized` coalesces layout updates over a 32ms debounce window.
- `navigate_browser_to` supports `"dubcast://start"` to navigate the active tab back to `bridge.start_url()` and normalizes external URLs.
- `browser` webview hooks:
  - `.initialization_script(injected_js)` installs the adblock + video telemetry script.
  - `.on_navigation(...)`: checks `adblock.check_url(..., "document", false)` via non-blocking `try_write`; blocks navigation and emits `adblock:event` + `adblock:snapshot` on match, else records navigation asynchronously.
  - `.on_new_window(...)`: checks `adblock.check_url(..., "document", true)` and always returns `NewWindowResponse::Deny` (allowed links open in a new DubCast tab via `open_tab_with_url`).
- `tabs.rs`: logical multi-tab model over a single `browser` webview, with per-tab `history_back`/`history_forward` stacks, `open_local_video_file` registration into `AppState.local_videos`, URL normalization (`https://` default), and last-tab close resetting to the start page. Emits `browser:tabs_updated`.
- Live browser updates: `sync_adblock_to_browser` calls `window.__dubcastSetAdblockConfig(...)` and reapplies the WebKit content filter; `eval_video_control` calls `window.__dubcastVideo.control(action, value)`.
- `webkit_filter.rs`: Linux-only (`#[cfg(target_os = "linux")]`) `webkit2gtk-sys` / `glib` / `gio` FFI compiling and attaching filter `dubcast-adblock` under `<cache_dir>/dubcast/webkit-filters` (`"[]"` calls `remove_all_filters()`), plus `install_web_process_recovery` connecting `web-process-terminated` to deferred `reload()` via `glib::idle_add_local_once` with a per-URL 5-minute/2-crash loop guard rendering a Russian recovery page; non-Linux functions are no-op stubs.

## Work Guidance

- Perform WebView bounds updates and creation on the main thread (`app.run_on_main_thread`).
- Never block on async `RwLock` `.read().await`/`.write().await` inside synchronous `on_navigation` or `on_new_window` callbacks; use `try_read`/`try_write`.
- In `webkit_filter.rs`, keep every `Box::into_raw`/`Box::from_raw`, `g_object_unref`, `webkit_user_content_filter_unref`, and `g_error_free` paired in the async completion callback.

## Verification

- `make test` (includes `browser::tests::compute_bounds_layouts_are_non_overlapping_and_use_68px_topbar` in `mod.rs`)

## Child DOX Index

- None — all files in this folder are owned directly here.
