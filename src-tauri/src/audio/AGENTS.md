# Audio & Export (`src-tauri/src/audio/`)

## Purpose

Audio domain types, shared PCM format constants, local microphone capture, take discovery/deletion, WAV mixdown, and DAW project export.

## Ownership

- Owns `mod.rs`, `exporter.rs`, `local_mic.rs`.
- Delegates real-time multitrack pacing and WAV recording to `recorder/AGENTS.md`.

## Local Contracts

- Master audio format constants (`mod.rs`): `SAMPLE_RATE = 48_000`, `TICK_MS = 20`, `TICK_SAMPLES = 960` (mono 16-bit signed PCM).
- Canonical `TrackSource::track_id()` format: `discord:{user_id}`, `local:mic`, `demo:{actor_id}`. `sanitize_slug` retains alphanumerics + `-`, collapses separators to `_`, truncates to 48 chars, and defaults to `"track"`.
- `local_mic.rs` (`LocalMicManager`): enumerates and captures OS input devices via `cpal` on a dedicated worker thread; downmixes `F32`/`I16`/`U16` to mono, linearly resamples to `48_000` Hz `i16`, buffers up to `MAX_QUEUE_SAMPLES = TICK_SAMPLES * 12` (~240ms), and serves exact 960-sample ticks via `pop_tick_960()` (zero-padded on underrun). `capture_devices` keeps only entries with a valid `default_input_config` (cpal's ALSA backend otherwise lists playback-only/virtual PCM hints), `list_devices` dedupes by name, and `start` prefers the requested/system-default device but falls back to the first working candidate, retrying subsequent candidates if stream build or `play()` fails, then reports the device actually used.
- `exporter.rs`:
  - `list_takes` recursively discovers directories containing `session.json` under `recordings_dir`, patches `dir_path` to the live directory, and sorts newest-first by `created_at`.
  - `delete_take` canonicalizes `recordings_dir` and target take dir and refuses deletion outside or equal to `recordings_dir`.
  - `export_mixdown_wav` sums unmuted stems with `TrackMixOverride` gains (`10^(gain_db/20)`), applies a `tanh` soft limiter above `0.92`, and writes mono 48kHz 16-bit `mixdown.wav`.
  - `export_reaper_rpp` writes REAPER 7.0 `.rpp` with `MARKER` lines, per-track `VOLPAN`/`MUTESOLO`, and `POSITION 0` wave items.
  - `export_audacity_lof` writes Audacity `.lof` with `file "<name>" offset 0.0` per stem.

## Work Guidance

- Maintain path canonicalization bounds on any filesystem deletion or file read rooted in `recordings_dir`.
- Recover poisoned `Mutex` guards (`unwrap_or_else(|e| e.into_inner())`) in audio paths so one thread error does not cascade into panics.

## Verification

- `nix develop path:. --command cargo test --manifest-path src-tauri/Cargo.toml audio::` (runs `audio::exporter::tests` and `audio::recorder::tests`).

## Child DOX Index

- `recorder/AGENTS.md` — 20ms master pacemaker, per-track jitter queues, sample-aligned WAV writer, DSP metering, and waveform peaks.
