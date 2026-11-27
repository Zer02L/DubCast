use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

use crate::audio::recorder::MultitrackRecorder;
use crate::audio::{TrackSource, TICK_MS, TICK_SAMPLES};
use crate::discord::{DiscordConnectionPhase, DiscordStatus, VoiceMember};
use crate::state::AppState;

struct DemoSpec {
    id: &'static str,
    username: &'static str,
    display_name: &'static str,
    freq_hz: f32,
    phase_offset_ms: u64,
}

const DEMO_ACTORS: &[DemoSpec] = &[
    DemoSpec {
        id: "demo-alex",
        username: "alex_va",
        display_name: "Алексей (Demo)",
        freq_hz: 196.0,
        phase_offset_ms: 0,
    },
    DemoSpec {
        id: "demo-maria",
        username: "maria_va",
        display_name: "Мария (Demo)",
        freq_hz: 293.66,
        phase_offset_ms: 900,
    },
    DemoSpec {
        id: "demo-dmitry",
        username: "dmitry_va",
        display_name: "Дмитрий (Demo)",
        freq_hz: 146.83,
        phase_offset_ms: 1800,
    },
];

pub fn demo_voice_members() -> Vec<VoiceMember> {
    DEMO_ACTORS
        .iter()
        .map(|a| VoiceMember {
            user_id: a.id.to_string(),
            username: a.username.to_string(),
            display_name: a.display_name.to_string(),
            avatar_url: None,
            self_mute: false,
            self_deaf: false,
            is_demo: true,
        })
        .collect()
}

pub fn demo_track_sources() -> Vec<TrackSource> {
    DEMO_ACTORS
        .iter()
        .map(|a| TrackSource::DemoActor {
            actor_id: a.id.to_string(),
            display_name: a.display_name.to_string(),
        })
        .collect()
}

pub struct DemoTaskHandle {
    stop_tx: tokio::sync::watch::Sender<bool>,
}

impl DemoTaskHandle {
    pub fn stop(&self) {
        let _ = self.stop_tx.send(true);
    }
}

pub async fn start_demo_room(
    app: AppHandle,
    state: Arc<AppState>,
    signal_enabled: bool,
    task_slot: &Mutex<Option<DemoTaskHandle>>,
) {
    stop_demo_task(task_slot).await;

    let members = demo_voice_members();
    let roles = state.config.read().await.roles.clone();
    let tracks = state.recorder.sync_sources(demo_track_sources(), &roles);

    let status = DiscordStatus {
        phase: DiscordConnectionPhase::Ready,
        bot_tag: Some("Demo Studio Bot".to_string()),
        bot_id: None,
        invite_url: None,
        connected_guild_id: Some("demo-guild".to_string()),
        connected_channel_id: Some("demo-vc".to_string()),
        connected_channel_name: Some("Тестовый голосовой канал (3 актёра)".to_string()),
        demo_mode: true,
        demo_signal: signal_enabled,
        error: None,
    };

    let _ = app.emit("discord:status", &status);
    let _ = app.emit("discord:voice_users", &members);
    let _ = app.emit("tracks:updated", &tracks);

    if signal_enabled {
        let (stop_tx, mut stop_rx) = tokio::sync::watch::channel(false);
        let recorder: Arc<MultitrackRecorder> = Arc::clone(&state.recorder);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_millis(TICK_MS));
            let mut tick_idx: u64 = 0;
            loop {
                tokio::select! {
                    _ = stop_rx.changed() => {
                        if *stop_rx.borrow() {
                            break;
                        }
                    }
                    _ = ticker.tick() => {
                        tick_idx += 1;
                        let elapsed_ms = tick_idx * TICK_MS;
                        for actor in DEMO_ACTORS {
                            // Each actor speaks in a distinct 800ms window every 2.7s cycle
                            let cycle = (elapsed_ms + actor.phase_offset_ms) % 2700;
                            if cycle < 800 {
                                let frame = synth_voice_frame(actor.freq_hz, tick_idx);
                                recorder.push_track_mono(&format!("demo:{}", actor.id), frame);
                            }
                        }
                    }
                }
            }
        });
        *task_slot.lock().await = Some(DemoTaskHandle { stop_tx });
    }
}

pub async fn stop_demo_task(task_slot: &Mutex<Option<DemoTaskHandle>>) {
    if let Some(handle) = task_slot.lock().await.take() {
        handle.stop();
    }
}

fn synth_voice_frame(freq_hz: f32, tick_idx: u64) -> Vec<i16> {
    let mut out = Vec::with_capacity(TICK_SAMPLES);
    let start_sample = tick_idx as f32 * TICK_SAMPLES as f32;
    for i in 0..TICK_SAMPLES {
        let t = (start_sample + i as f32) / 48_000.0;
        let fundamental = (2.0 * std::f32::consts::PI * freq_hz * t).sin();
        let harmonic = 0.35 * (2.0 * std::f32::consts::PI * freq_hz * 2.0 * t).sin();
        let env = 0.22;
        out.push(((fundamental + harmonic) * env * 32767.0) as i16);
    }
    out
}
