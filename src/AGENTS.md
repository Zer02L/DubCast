# Frontend (`src/`)

## Purpose

Vue 3 (`<script setup lang="ts">`) and Tailwind CSS v4 frontend rendering the `topbar` and `studio` webviews inside DubCast's `main` window.

## Ownership

- Owns `main.ts`, `App.vue`, `api/tauri.ts`, `types/dubcast.ts`, `composables/useTakePlayback.ts`, `styles/tokens.css`, `styles/base.css`.
- Delegates webview entry roots to `views/AGENTS.md` and Studio sidebar panels to `components/AGENTS.md`.

## Local Contracts

- `App.vue` selects the mounted webview via URL query string (`?view=topbar` -> `TopBarView`; anything else -> `StudioView`).
- `api/tauri.ts` is the sole Tauri `invoke` wrapper (43 commands) plus shared display helpers (`formatTimecode`, `trackActorName`, `trackKindLabel`).
- `types/dubcast.ts` mirrors every Rust `#[serde(rename_all = "camelCase")]` DTO and `AppBootstrap` payload; keep synchronized on any backend schema change.
- `composables/useTakePlayback.ts` owns the Web Audio `AudioContext`, fetched WAV `AudioBuffer` cache (authenticated via `http://127.0.0.1:<bridge.port>/take-audio/<takeId>/<fileName>?token=<bridge.token>`), live Solo/Mute/Gain graph, `requestAnimationFrame` playhead loop, `buildOverrides` export mapping, and `onUnmounted` teardown.
- `styles/tokens.css` defines the dark-mode CSS custom properties (`--bg-*`, `--border-*`, `--text-*`, `--accent*`, `--rec*`, `--ok*`, `--warn*`, `--role-*`); `styles/base.css` maps them (including `--color-*-soft` surfaces) into Tailwind v4 `@theme` colors and shared `.dc-*` UI primitives (`dc-btn`, `dc-input`, `dc-select`, `dc-textarea`, `dc-mono`, `dc-kbd`, `dc-meter-*`) with `prefers-reduced-motion` support.

## Work Guidance

- TypeScript compiles with `strict: true`, `noUnusedLocals: true`, `noUnusedParameters: true`, `noFallthroughCasesInSwitch: true`, and `@/*` -> `./src/*` path alias (`tsconfig.json`, `vite.config.ts`).
- Use semantic tokens and `.dc-*` classes from `styles/tokens.css` and `styles/base.css` rather than raw hex colors; use `lucide-vue-next` for icons.
- Keep user-facing text and ARIA labels in Russian.

## Verification

- `pnpm typecheck` (`vue-tsc --noEmit`)
- `pnpm build` (`vue-tsc --noEmit && vite build`)

## Child DOX Index

- `views/AGENTS.md` — `TopBarView.vue` and `StudioView.vue` webview roots, bootstrap hydration, and Tauri event subscriptions.
- `components/AGENTS.md` — Studio sidebar panels and persistent dock (`TracksPanel`, `DiscordRolesPanel`, `TakesPanel`, `AdblockBrowserPanel`, `TransportDock`, `TheaterRail`).
