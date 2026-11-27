# Studio Panels (`src/components/`)

## Purpose

Focused UI panels rendered inside `StudioView.vue`.

## Ownership

- Owns `TracksPanel.vue`, `DiscordRolesPanel.vue`, `TakesPanel.vue`, `AdblockBrowserPanel.vue`, `TransportDock.vue`, `TheaterRail.vue`.

## Local Contracts

- Panels receive authoritative state via props from `StudioView.vue` and mutate backend state via `api.*` (relying on backend events to flow updated state back); they do not open their own Tauri event listeners.
- `TransportDock.vue`: persistent sticky footer across all studio tabs holding the collapsible local mic device selector/toggle, live cue marker input, video sync controls (`-5s`/`Play`/`+5s`, `0.75×`–`1.5×` speed cycle, `Duck` using `project.duckVolume`), and multitrack REC transport (`Запись`, `Пауза`/`Продолжить`, `Метка`, `Стоп`).
- `TracksPanel.vue`: 3-step onboarding checklist when no tracks exist, compact per-track Arm/Mute/Gain/Role selector with role-colored left accent and VU meter (`data-hot` > -12 dB, `data-clip` > -2 dB), and live cue markers list (clicking seeks browser video when `videoTimeSec` is present). Role reassignment clears any prior role held by the actor (`userId`, `actorId`, or `"local:mic"`).
- `DiscordRolesPanel.vue`: collapses bot/demo/channel setup into a compact Active Room summary banner once connected (expandable on demand), while always exposing voice member chips, voice role CRUD (resolving `--role-*` CSS vars to hex for Discord sync), Discord role sync report, and interactive role board posting.
- `TakesPanel.vue`: adaptive layout (2-column master-detail in `wide` mode, stacked in `split`), multitrack audition powered by `useTakePlayback`, mini-DAW timeline ruler with clickable cue flags, synchronized vertical playhead and marker lines overlaid across all SVG waveforms (`roleColor` bars), cue marker `Кадр` button seeking browser video to `videoTimeSec`, two-step safe take deletion (3s auto-reset), and WAV mixdown / Reaper `.rpp` / Audacity `.lof` / folder opener actions.
- `AdblockBrowserPanel.vue`: active-site AdBlock status card with 1-click host whitelist toggle and 2-column category filters, anime bookmarks list + local video picker via `@tauri-apps/plugin-dialog`, and collapsible advanced drawer for whitelist CRUD, custom filter rules editor, and live blocked log.
- `TheaterRail.vue`: `56px` vertical rail shown in `theater` layout with expand trigger, REC toggle, Pause/Resume toggle while recording/paused, recording cue marker button, and speaker activity pips with signal-level bar and role dot.

## Work Guidance

- Sync local form drafts from incoming props via `watch(..., { deep: true })` when backend updates arrive.
- Surface command errors inline in the panel rather than failing silently.

## Verification

- `pnpm typecheck`

## Child DOX Index

- None — all files in this folder are owned directly here.
