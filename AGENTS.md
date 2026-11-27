# DOX framework

- DOX is highly performant AGENTS.md hierarchy installed here
- Agent must follow DOX instructions across any edits

## Core Contract

- AGENTS.md files are binding work contracts for their subtrees
- Work products, source materials, instructions, records, assets, and durable docs must stay understandable from the nearest applicable AGENTS.md plus every parent AGENTS.md above it

## Read Before Editing

1. Read the root AGENTS.md
2. Identify every file or folder you expect to touch
3. Walk from the repository root to each target path
4. Read every AGENTS.md found along each route
5. If a parent AGENTS.md lists a child AGENTS.md whose scope contains the path, read that child and continue from there
6. Use the nearest AGENTS.md as the local contract and parent docs for repo-wide rules
7. If docs conflict, the closer doc controls local work details, but no child doc may weaken DOX

Do not rely on memory. Re-read the applicable DOX chain in the current session before editing.

## Update After Editing

Every meaningful change requires a DOX pass before the task is done.

Update the closest owning AGENTS.md when a change affects:

- purpose, scope, ownership, or responsibilities
- durable structure, contracts, workflows, or operating rules
- required inputs, outputs, permissions, constraints, side effects, or artifacts
- user preferences about behavior, communication, process, organization, or quality
- AGENTS.md creation, deletion, move, rename, or index contents

Update parent docs when parent-level structure, ownership, workflow, or child index changes. Update child docs when parent changes alter local rules. Remove stale or contradictory text immediately. Small edits that do not change behavior or contracts may leave docs unchanged, but the DOX pass still must happen.

## Hierarchy

- Root AGENTS.md is the DOX rail: project-wide instructions, global preferences, durable workflow rules, and the top-level Child DOX Index
- Child AGENTS.md files own domain-specific instructions and their own Child DOX Index
- Each parent explains what its direct children cover and what stays owned by the parent
- The closer a doc is to the work, the more specific and practical it must be

## Child Doc Shape

- Create a child AGENTS.md when a folder becomes a durable boundary with its own purpose, rules, responsibilities, workflow, materials, or quality standards
- Work Guidance must reflect the current standards of the project or user instructions; if there are no specific standards or instructions yet, leave it empty
- Verification must reflect an existing check; if no verification framework exists yet, leave it empty and update it when one exists

Default section order:
- Purpose
- Ownership
- Local Contracts
- Work Guidance
- Verification
- Child DOX Index

## Style

- Keep docs concise, current, and operational
- Document stable contracts, not diary entries
- Put broad rules in parent docs and concrete details in child docs
- Prefer direct bullets with explicit names
- Do not duplicate rules across many files unless each scope needs a local version
- Delete stale notes instead of explaining history
- Trim obvious statements, repeated rules, misplaced detail, and warnings for risks that no longer exist

## Closeout

1. Re-check changed paths against the DOX chain
2. Update nearest owning docs and any affected parents or children
3. Refresh every affected Child DOX Index
4. Remove stale or contradictory text
5. Run existing verification when relevant
6. Report any docs intentionally left unchanged and why

## User Preferences

When the user requests a durable behavior change, record it here or in the relevant child AGENTS.md

## Project Contracts

- **Architecture**: DubCast is a Tauri v2 desktop app (Vue 3 + TypeScript + Tailwind CSS v4 frontend; Rust backend crate `dubcast_lib`) combining an ad-blocked anime browser with Discord multitrack voice recording and DAW export.
- **Nix & Cargo build layout**: `.cargo/config.toml` redirects Cargo artifacts to `../dubcast-target` so `nix develop path:.` never copies gigabytes into `/nix/store`. Do not move `target-dir` back inside the repo. Linux native dependencies (WebKit2GTK 4.1, GTK3, GStreamer, PipeWire, ALSA, libopus, `pkg-config`, `ffmpeg`) and GTK/GSettings schemas (`XDG_DATA_DIRS`, required for `tauri-plugin-dialog` GTK file dialogs) come from `flake.nix`; use `Makefile` targets (`make dev`, `make build`, `make test`, `make shell`, `make clean`).
- **Multi-webview isolation**: The `main` window hosts three child webviews: `topbar`, `studio`, and `browser`. `src-tauri/capabilities/default.json` grants Tauri IPC strictly to `topbar` and `studio`. `browser` loads untrusted external URLs and must stay isolated from Tauri IPC, communicating only over the token-authenticated loopback HTTP bridge (`127.0.0.1:<port>`).
- **Cross-boundary IPC contract**: Rust structs serialize as `camelCase` (`snake_case` enums; `TrackSource` tagged by `kind`) and must stay 1:1 across `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` (`invoke_handler`), `src/types/dubcast.ts`, and `src/api/tauri.ts`.
- **Locale**: User-facing UI copy and user-visible backend error strings are in Russian (`<html lang="ru">`).
- **Root ownership**: Root owns `AGENTS.md`, `Makefile`, `flake.nix`, `flake.lock`, `.cargo/config.toml`, `package.json`, `pnpm-lock.yaml`, `tsconfig.json`, `vite.config.ts`, `index.html`, `.gitignore`.
- **Repo verification**: `pnpm typecheck`, `pnpm build`, and `make test` (`nix develop path:. --command cargo test --manifest-path src-tauri/Cargo.toml`).

## Child DOX Index

- `src/AGENTS.md` — Vue 3 + TypeScript frontend (`topbar` and `studio` webviews, IPC client, shared types, Web Audio audition engine, design tokens).
- `src-tauri/AGENTS.md` — Tauri v2 backend, security capabilities, packaging, Rust runtime core, and native subsystems.
