# Webview Root Views (`src/views/`)

## Purpose

Top-level Vue views mounted directly by the two privileged Tauri webviews (`topbar` and `studio`).

## Ownership

- Owns `TopBarView.vue` and `StudioView.vue`.

## Local Contracts

- Views own initial `api.bootstrap()` hydration and all `@tauri-apps/api/event` `listen(...)` subscriptions, collecting every `UnlistenFn` and cleaning them up in `onUnmounted`.
- `TopBarView.vue` (`68px` two-row header matching Rust `TOPBAR_HEIGHT = 68.0`):
  - Row 1 renders the full-flex tab strip with type dots, dismissible inline error banner, clickable session status pill (opens studio `tracks` or `discord` via `studio:open_tab`), and `theater`/`split`/`wide` layout switcher.
  - Row 2 renders nav controls (`back`, `forward`, `reload`, `Home` -> `dubcast://start`), URL bar with inline Bookmark `Star` toggle (preserves `urlFocused` guard; displays `dubcast://local-video` for local video tabs and empty string for start page), Theater-mode compact video HUD, 1-click `Файл` local video picker (`@tauri-apps/plugin-dialog`), and safe AdBlock shield pill (click emits `studio:open_tab` `'adblock'`, `Shift+click` toggles master state). Listens to `browser:tabs_updated`, `browser:video_state`, `adblock:snapshot`, `rec:state`, `layout:changed`, `discord:status`, `tracks:updated`, `bookmarks:updated`, `project:updated`.
- `StudioView.vue`: switches between `TheaterRail` (when `layoutMode === 'theater'`) and the studio shell (`collapsible project header strip` with `duckVolume` slider -> 4-tab nav `tracks`, `discord`, `takes`, `adblock` -> scrollable panel -> persistent `TransportDock` footer). Listens to `layout:changed`, `studio:open_tab` (activates tab and expands out of `theater`), `project:updated`, `roles:updated`, `bookmarks:updated`, `browser:tabs_updated`, `browser:video_state`, `adblock:snapshot`, `discord:status` (auto-fetches `discordListGuilds` when live bot becomes `ready`, clears on `disconnected`), `discord:guilds`, `discord:voice_users`, `tracks:updated`, `audio:levels` (merges live meter readings into `tracks`), `rec:state`, `takes:updated`, `local_mic:status`. Owns studio keyboard shortcuts outside inputs (`M`/`ь` marker while recording, `F9` start/stop REC, `F10` pause/resume).

## Work Guidance

- Keep Tauri event listeners centralized in views; pass reactive state down to `src/components/` via props.
- Keep `TopBarView` header height fixed at `68px` (`h-[68px]`) to match `src-tauri/src/browser/mod.rs` `TOPBAR_HEIGHT`.

## Verification

- `pnpm typecheck`

## Child DOX Index

- None — all files in this folder are owned directly here.
