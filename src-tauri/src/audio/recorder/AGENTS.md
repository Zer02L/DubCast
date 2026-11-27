# Multitrack Recorder (`src-tauri/src/audio/recorder/`)

## Purpose

Sample-accurate 20ms multitrack audio recording engine, SSRC-to-track routing, live VU metering, and take manifest/CSV emission.

## Ownership

- Owns `mod.rs`, `dsp.rs`, `wav.rs`, `tests.rs`.

## Local Contracts

- `spawn_pacemaker` ticks every `TICK_MS = 20` ms (`MissedTickBehavior::Skip`), calls `MultitrackRecorder::process_tick()`, emits `audio:levels` every 2 ticks (40ms) when tracks exist, and emits `rec:state` every 10 ticks (200ms) while recording is active.
- **Exact sample-alignment invariant**: Every open `TrackWriterSession` writes exactly `TICK_SAMPLES = 960` mono `i16` samples per active `Recording` tick (silence-filled on missing frame or mid-take disconnect). Late-joining armed tracks open with `pre_pad_ticks * 960` leading zero samples so all WAV stems in a take align at `t = 0`.
- Jitter queues (`pcm_queues`) cap at `MAX_JITTER_TICKS = 8` frames per track and flush on `start_recording_now`.
- Discord voice packets arrive by `ssrc`, resolve via `ssrc_to_user`, downmix via `downmix_stereo_to_mono_960` (handles interleaved stereo 1920 or mono 960), and queue to `discord:{user_id}`.
- Live speaking state holds for 260ms on peak > 160 or `rms_db > -45.0` when not muted (`compute_db` floor `-60.0 dB`).
- Take directory layout: `<recordings_dir>/<project_slug>/take_<NNN>_<YYYYMMDD_HHMMSS>/` containing `NN_<RoleSlug>__<ActorSlug>.wav`, `session.json` (with up to `TARGET_WAVEFORM_POINTS = 160` peaks downsampled from 200ms / 10-tick buckets), and `markers.csv`.
- `sync_sources` preserves existing per-track `armed`/`muted`/`gain_db` and preserves active `local:mic` track; `refresh_roles` updates `DiscordUser` and `DemoActor` tracks (`LocalMic` role lookup happens in `set_local_mic_track` using `"local:mic"`).

## Work Guidance

- Keep `process_tick` fast and synchronous; never await or block on network/UI inside recorder locks.

## Verification

- `nix develop path:. --command cargo test --manifest-path src-tauri/Cargo.toml audio::recorder::` (2 unit tests: `multitrack_keeps_exact_sample_alignment_with_late_joiner`, `downmix_stereo_to_mono_960`).

## Child DOX Index

- None — all files in this folder are owned directly here.
