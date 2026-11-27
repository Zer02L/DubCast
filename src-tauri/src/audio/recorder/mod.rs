mod dsp;
#[cfg(test)]
mod tests;
mod wav;

pub use self::dsp::downmix_stereo_to_mono_960;

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Local;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

use crate::audio::local_mic::LocalMicManager;
use crate::audio::{
    sanitize_slug, CueMarker, RecordingStateSnapshot, RecordingStatus, TakeMetadata,
    TrackLevelPayload, TrackSource, TrackState, SAMPLE_RATE, TICK_MS, TICK_SAMPLES,
};
use crate::state::{ProjectSettings, VoiceRole};
use self::dsp::{compute_db, next_take_number, write_markers_csv};
use self::wav::TrackWriterSession;

const MAX_JITTER_TICKS: usize = 8;

struct ActiveRecordingSession {
    take_id: String,
    take_dir: PathBuf,
    project_title: String,
    episode: String,
    take_number: u32,
    created_at: String,
    video_url: String,
    video_start_sec: Option<f64>,
    status: RecordingStatus,
    countdown_remaining: u32,
    current_tick: u64,
    markers: Vec<CueMarker>,
    writers: HashMap<String, TrackWriterSession>,
    next_track_index: usize,
}

pub struct MultitrackRecorder {
    tracks: Mutex<Vec<TrackState>>,
    ssrc_to_user: Mutex<HashMap<u32, String>>,
    pcm_queues: Mutex<HashMap<String, VecDeque<Vec<i16>>>>,
    speaking_until: Mutex<HashMap<String, Instant>>,
    session: Mutex<Option<ActiveRecordingSession>>,
    pub local_mic: LocalMicManager,
}

/// Index roles once per sync instead of scanning the whole slice for each track.
fn roles_by_user_id(roles: &[VoiceRole]) -> HashMap<&str, &VoiceRole> {
    let mut index = HashMap::with_capacity(roles.len());
    for role in roles {
        if let Some(uid) = role.assigned_user_id.as_deref() {
            // `.find()` in the old code picked the first match; keep that.
            index.entry(uid).or_insert(role);
        }
    }
    index
}

impl Default for MultitrackRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl MultitrackRecorder {
    pub fn new() -> Self {
        Self {
            tracks: Mutex::new(Vec::new()),
            ssrc_to_user: Mutex::new(HashMap::new()),
            pcm_queues: Mutex::new(HashMap::new()),
            speaking_until: Mutex::new(HashMap::new()),
            session: Mutex::new(None),
            local_mic: LocalMicManager::new(),
        }
    }

    pub fn list_tracks(&self) -> Vec<TrackState> {
        self.tracks.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn sync_sources(&self, new_sources: Vec<TrackSource>, roles: &[VoiceRole]) -> Vec<TrackState> {
        let mut tracks = self.tracks.lock().unwrap_or_else(|e| e.into_inner());
        let old_map: HashMap<String, TrackState> =
            tracks.drain(..).map(|t| (t.id.clone(), t)).collect();
        let roles_by_user = roles_by_user_id(roles);

        let mut next_tracks = Vec::with_capacity(new_sources.len());
        for source in new_sources {
            let id = source.track_id();
            let prev = old_map.get(&id);
            let matched_role = source
                .user_id()
                .and_then(|uid| roles_by_user.get(uid).copied());

            next_tracks.push(TrackState {
                id,
                source,
                role_id: matched_role.map(|r| r.id.clone()),
                role_name: matched_role.map(|r| r.name.clone()),
                role_color: matched_role.map(|r| r.color.clone()),
                armed: prev.map(|p| p.armed).unwrap_or(true),
                muted: prev.map(|p| p.muted).unwrap_or(false),
                gain_db: prev.map(|p| p.gain_db).unwrap_or(0.0),
                online: true,
                speaking: prev.map(|p| p.speaking).unwrap_or(false),
                rms_db: prev.map(|p| p.rms_db).unwrap_or(-60.0),
                peak_db: prev.map(|p| p.peak_db).unwrap_or(-60.0),
            });
        }

        // Preserve local mic track if active
        if self.local_mic.status().active {
            let dev_name = self
                .local_mic
                .status()
                .device_name
                .unwrap_or_else(|| "Локальный микрофон".to_string());
            let mic_src = TrackSource::LocalMic {
                device_name: dev_name,
            };
            let mic_id = mic_src.track_id();
            if !next_tracks.iter().any(|t| t.id == mic_id) {
                let prev = old_map.get(&mic_id);
                next_tracks.push(TrackState {
                    id: mic_id,
                    source: mic_src,
                    role_id: prev.and_then(|p| p.role_id.clone()),
                    role_name: prev.and_then(|p| p.role_name.clone()),
                    role_color: prev.and_then(|p| p.role_color.clone()),
                    armed: prev.map(|p| p.armed).unwrap_or(true),
                    muted: prev.map(|p| p.muted).unwrap_or(false),
                    gain_db: prev.map(|p| p.gain_db).unwrap_or(0.0),
                    online: true,
                    speaking: false,
                    rms_db: -60.0,
                    peak_db: -60.0,
                });
            }
        }

        *tracks = next_tracks.clone();
        next_tracks
    }

    pub fn refresh_roles(&self, roles: &[VoiceRole]) -> Vec<TrackState> {
        let mut tracks = self.tracks.lock().unwrap_or_else(|e| e.into_inner());
        let roles_by_user = roles_by_user_id(roles);
        for t in tracks.iter_mut() {
            let uid = match &t.source {
                TrackSource::DiscordUser { user_id, .. } => user_id.as_str(),
                TrackSource::DemoActor { actor_id, .. } => actor_id.as_str(),
                TrackSource::LocalMic { .. } => continue,
            };
            let role = roles_by_user.get(uid).copied();
            t.role_id = role.map(|r| r.id.clone());
            t.role_name = role.map(|r| r.name.clone());
            t.role_color = role.map(|r| r.color.clone());
        }
        tracks.clone()
    }

    pub fn set_local_mic_track(&self, active: bool, device_name: Option<String>, roles: &[VoiceRole]) -> Vec<TrackState> {
        let mut tracks = self.tracks.lock().unwrap_or_else(|e| e.into_inner());
        tracks.retain(|t| !matches!(t.source, TrackSource::LocalMic { .. }));
        if active {
            let name = device_name.unwrap_or_else(|| "Локальный микрофон".to_string());
            let role = roles_by_user_id(roles).get("local:mic").copied();
            tracks.push(TrackState {
                id: "local:mic".to_string(),
                source: TrackSource::LocalMic { device_name: name },
                role_id: role.map(|r| r.id.clone()),
                role_name: role.map(|r| r.name.clone()),
                role_color: role.map(|r| r.color.clone()),
                armed: true,
                muted: false,
                gain_db: 0.0,
                online: true,
                speaking: false,
                rms_db: -60.0,
                peak_db: -60.0,
            });
        }
        tracks.clone()
    }

    pub fn update_track_control(
        &self,
        track_id: &str,
        armed: Option<bool>,
        muted: Option<bool>,
        gain_db: Option<f32>,
    ) -> Option<Vec<TrackState>> {
        let mut tracks = self.tracks.lock().unwrap_or_else(|e| e.into_inner());
        let target = tracks.iter_mut().find(|t| t.id == track_id)?;
        if let Some(a) = armed {
            target.armed = a;
        }
        if let Some(m) = muted {
            target.muted = m;
        }
        if let Some(g) = gain_db {
            target.gain_db = g.clamp(-18.0, 18.0);
        }
        Some(tracks.clone())
    }

    pub fn bind_ssrc(&self, ssrc: u32, user_id: String) {
        self.ssrc_to_user
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(ssrc, user_id);
    }

    pub fn remove_discord_user(&self, user_id: &str) {
        self.ssrc_to_user
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, uid| uid != user_id);
        let track_id = format!("discord:{user_id}");
        self.pcm_queues
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&track_id);
    }

    pub fn clear_ssrcs(&self) {
        self.ssrc_to_user
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.pcm_queues
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    pub fn push_discord_stereo_by_ssrc(&self, ssrc: u32, stereo_pcm: &[i16]) {
        let user_id = {
            let map = self.ssrc_to_user.lock().unwrap_or_else(|e| e.into_inner());
            map.get(&ssrc).cloned()
        };
        if let Some(uid) = user_id {
            let mono = downmix_stereo_to_mono_960(stereo_pcm);
            self.push_track_mono(&format!("discord:{uid}"), mono);
        }
    }

    pub fn push_track_mono(&self, track_id: &str, mono_960: Vec<i16>) {
        if mono_960.is_empty() {
            return;
        }
        let max_abs = mono_960.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0);
        if max_abs > 160 {
            self.speaking_until
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(track_id.to_string(), Instant::now() + Duration::from_millis(260));
        }

        let mut queues = self.pcm_queues.lock().unwrap_or_else(|e| e.into_inner());
        let q = queues.entry(track_id.to_string()).or_insert_with(VecDeque::new);
        while q.len() >= MAX_JITTER_TICKS {
            q.pop_front();
        }
        q.push_back(mono_960);
    }

    pub fn recording_snapshot(&self) -> RecordingStateSnapshot {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some(s) => RecordingStateSnapshot {
                status: s.status,
                countdown_remaining: s.countdown_remaining,
                elapsed_sec: (s.current_tick * TICK_MS) as f64 / 1000.0,
                active_take_dir: Some(s.take_dir.to_string_lossy().to_string()),
                active_track_count: s.writers.len(),
                markers: s.markers.clone(),
            },
            None => RecordingStateSnapshot {
                status: RecordingStatus::Idle,
                countdown_remaining: 0,
                elapsed_sec: 0.0,
                active_take_dir: None,
                active_track_count: 0,
                markers: Vec::new(),
            },
        }
    }

    pub fn begin_countdown(&self) -> Result<(), String> {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_some() {
            return Err("Запись уже запущена".to_string());
        }
        Ok(())
    }

    pub fn start_recording_now(
        &self,
        settings: &ProjectSettings,
        video_url: String,
        video_start_sec: Option<f64>,
    ) -> Result<RecordingStateSnapshot, String> {
        let tracks_snapshot = self.list_tracks();
        let armed_tracks: Vec<TrackState> =
            tracks_snapshot.into_iter().filter(|t| t.armed).collect();
        if armed_tracks.is_empty() {
            return Err("Нет ни одной включённой (Arm) дорожки для записи".to_string());
        }

        let root = PathBuf::from(&settings.recordings_dir);
        fs::create_dir_all(&root)
            .map_err(|e| format!("Не удалось создать папку записей {}: {e}", root.display()))?;

        let project_slug = sanitize_slug(&settings.title);
        let project_dir = root.join(&project_slug);
        fs::create_dir_all(&project_dir)
            .map_err(|e| format!("Не удалось создать папку проекта: {e}"))?;

        let take_number = next_take_number(&project_dir);
        let stamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
        let take_id = format!("take_{:03}_{}", take_number, stamp);
        let take_dir = project_dir.join(&take_id);
        fs::create_dir_all(&take_dir)
            .map_err(|e| format!("Не удалось создать папку тейка: {e}"))?;

        let mut writers = HashMap::new();
        for (idx, track) in armed_tracks.iter().enumerate() {
            let writer = TrackWriterSession::open(&take_dir, idx, track, 0)?;
            writers.insert(track.id.clone(), writer);
        }

        // Flush stale pre-roll frames so recording starts fresh
        self.pcm_queues
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();

        let session = ActiveRecordingSession {
            take_id,
            take_dir,
            project_title: settings.title.clone(),
            episode: settings.episode.clone(),
            take_number,
            created_at: Local::now().to_rfc3339(),
            video_url,
            video_start_sec,
            status: RecordingStatus::Recording,
            countdown_remaining: 0,
            current_tick: 0,
            markers: Vec::new(),
            writers,
            next_track_index: armed_tracks.len(),
        };

        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session);
        Ok(self.recording_snapshot())
    }

    pub fn pause_recording(&self) -> Result<RecordingStateSnapshot, String> {
        let mut guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let sess = guard
            .as_mut()
            .ok_or_else(|| "Запись не активна".to_string())?;
        if sess.status == RecordingStatus::Recording {
            sess.status = RecordingStatus::Paused;
        }
        drop(guard);
        Ok(self.recording_snapshot())
    }

    pub fn resume_recording(&self) -> Result<RecordingStateSnapshot, String> {
        let mut guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let sess = guard
            .as_mut()
            .ok_or_else(|| "Запись не активна".to_string())?;
        if sess.status == RecordingStatus::Paused {
            sess.status = RecordingStatus::Recording;
        }
        drop(guard);
        Ok(self.recording_snapshot())
    }

    pub fn add_marker(&self, label: String, video_time_sec: Option<f64>) -> Result<CueMarker, String> {
        let mut guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let sess = guard
            .as_mut()
            .ok_or_else(|| "Сначала запустите запись".to_string())?;
        let rec_time_sec = (sess.current_tick * TICK_MS) as f64 / 1000.0;
        let marker = CueMarker {
            id: Uuid::new_v4().to_string(),
            rec_time_sec,
            video_time_sec,
            label: if label.trim().is_empty() {
                format!("Реплика #{}", sess.markers.len() + 1)
            } else {
                label.trim().to_string()
            },
        };
        sess.markers.push(marker.clone());
        Ok(marker)
    }

    pub fn stop_recording(&self) -> Result<TakeMetadata, String> {
        let sess = self
            .session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .ok_or_else(|| "Запись не была запущена".to_string())?;

        let duration_sec = (sess.current_tick * TICK_MS) as f64 / 1000.0;
        let mut recorded_tracks = Vec::with_capacity(sess.writers.len());
        for (_, writer) in sess.writers {
            recorded_tracks.push(writer.finalize()?);
        }
        recorded_tracks.sort_by(|a, b| a.file_name.cmp(&b.file_name));

        let meta = TakeMetadata {
            id: sess.take_id,
            project_title: sess.project_title,
            episode: sess.episode,
            take_number: sess.take_number,
            created_at: sess.created_at,
            duration_sec,
            sample_rate: SAMPLE_RATE,
            video_url: sess.video_url,
            video_start_sec: sess.video_start_sec,
            dir_path: sess.take_dir.to_string_lossy().to_string(),
            tracks: recorded_tracks,
            markers: sess.markers,
        };

        let manifest_path = sess.take_dir.join("session.json");
        let manifest_json = serde_json::to_string_pretty(&meta)
            .map_err(|e| format!("Ошибка сериализации session.json: {e}"))?;
        fs::write(&manifest_path, manifest_json)
            .map_err(|e| format!("Ошибка записи session.json: {e}"))?;

        write_markers_csv(&sess.take_dir.join("markers.csv"), &meta.markers)?;

        Ok(meta)
    }

    /// Processes a single 20ms master audio tick across all tracks and active WAV writers.
    pub fn process_tick(&self) -> Vec<TrackLevelPayload> {
        // Pull local mic 20ms frame if active
        if let Some(mic_frame) = self.local_mic.pop_tick_960() {
            self.push_track_mono("local:mic", mic_frame);
        }

        let track_snapshot = self.list_tracks();
        let mut frames: HashMap<String, Vec<i16>> = HashMap::with_capacity(track_snapshot.len());
        {
            let mut queues = self.pcm_queues.lock().unwrap_or_else(|e| e.into_inner());
            for t in &track_snapshot {
                let frame = queues
                    .get_mut(&t.id)
                    .and_then(|q| q.pop_front())
                    .unwrap_or_else(|| vec![0i16; TICK_SAMPLES]);
                frames.insert(t.id.clone(), frame);
            }
        }

        // Write into active recording session
        {
            let mut sess_guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(sess) = sess_guard.as_mut() {
                if sess.status == RecordingStatus::Recording {
                    let prev_ticks = sess.current_tick;
                    sess.current_tick += 1;

                    // Pre-pad newly joined armed tracks so every stem aligns at t=0
                    for track in &track_snapshot {
                        if track.armed && !sess.writers.contains_key(&track.id) {
                            let idx = sess.next_track_index;
                            if let Ok(writer) = TrackWriterSession::open(
                                &sess.take_dir,
                                idx,
                                track,
                                prev_ticks,
                            ) {
                                sess.writers.insert(track.id.clone(), writer);
                                sess.next_track_index += 1;
                            }
                        }
                    }

                    // Advance every open writer (even if the user disconnected mid-take)
                    for (track_id, writer) in sess.writers.iter_mut() {
                        let silence;
                        let frame = match frames.get(track_id) {
                            Some(f) => f.as_slice(),
                            None => {
                                silence = vec![0i16; TICK_SAMPLES];
                                silence.as_slice()
                            }
                        };
                        if let Err(err) = writer.write_frame(frame) {
                            eprintln!("[dubcast-rec] write_frame error: {err}");
                        }
                    }
                }
            }
        }

        // Compute live levels & speaking badges
        let now = Instant::now();
        let speaking_map = self.speaking_until.lock().unwrap_or_else(|e| e.into_inner());
        let mut tracks_mut = self.tracks.lock().unwrap_or_else(|e| e.into_inner());
        let mut levels = Vec::with_capacity(tracks_mut.len());

        for t in tracks_mut.iter_mut() {
            let frame = frames.get(&t.id);
            let (rms_db, peak_db) = frame
                .map(|f| compute_db(f, t.gain_db, t.muted))
                .unwrap_or((-60.0, -60.0));
            let speaking = !t.muted
                && (rms_db > -45.0
                    || speaking_map
                        .get(&t.id)
                        .map(|until| *until > now)
                        .unwrap_or(false));
            t.rms_db = rms_db;
            t.peak_db = peak_db;
            t.speaking = speaking;
            levels.push(TrackLevelPayload {
                track_id: t.id.clone(),
                speaking,
                rms_db,
                peak_db,
            });
        }

        levels
    }
}

pub fn spawn_pacemaker(app: AppHandle, recorder: Arc<MultitrackRecorder>) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_millis(TICK_MS));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut tick_count: u64 = 0;

        loop {
            ticker.tick().await;
            tick_count = tick_count.wrapping_add(1);
            let levels = recorder.process_tick();

            // Emit VU meters at ~20 Hz (every 2 ticks = 40ms) when tracks exist
            if !levels.is_empty() && tick_count % 2 == 0 {
                let _ = app.emit("audio:levels", &levels);
            }

            // Emit recording clock at 5 Hz while active
            if tick_count % 10 == 0 {
                let snap = recorder.recording_snapshot();
                if snap.status != RecordingStatus::Idle {
                    let _ = app.emit("rec:state", &snap);
                }
            }
        }
    });
}

