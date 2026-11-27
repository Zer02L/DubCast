use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};

use crate::audio::{AudioInputDevice, LocalMicStatus, SAMPLE_RATE, TICK_SAMPLES};

const MAX_QUEUE_SAMPLES: usize = TICK_SAMPLES * 12; // ~240ms max buffered audio

pub struct LocalMicManager {
    active: Mutex<bool>,
    device_name: Mutex<Option<String>>,
    error: Mutex<Option<String>>,
    queue: Arc<Mutex<VecDeque<i16>>>,
    stop_flag: Mutex<Option<Arc<AtomicBool>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl Default for LocalMicManager {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalMicManager {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(false),
            device_name: Mutex::new(None),
            error: Mutex::new(None),
            queue: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_QUEUE_SAMPLES))),
            stop_flag: Mutex::new(None),
            worker: Mutex::new(None),
        }
    }

    pub fn list_devices() -> Vec<AudioInputDevice> {
        let host = cpal::default_host();
        let default_name = host
            .default_input_device()
            .and_then(|d| d.name().ok());

        let mut seen = std::collections::HashSet::new();
        capture_devices(&host)
            .into_iter()
            .filter_map(|(device, _)| {
                let name = device.name().ok()?;
                if !seen.insert(name.clone()) {
                    return None;
                }
                let is_default = default_name.as_deref() == Some(name.as_str());
                Some(AudioInputDevice { name, is_default })
            })
            .collect()
    }

    pub fn status(&self) -> LocalMicStatus {
        LocalMicStatus {
            active: *self.active.lock().unwrap_or_else(|e| e.into_inner()),
            device_name: self.device_name.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            error: self.error.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        }
    }

    pub fn start(&self, requested_name: Option<String>) -> Result<LocalMicStatus, String> {
        self.stop();

        let host = cpal::default_host();
        let mut candidates = capture_devices(&host);

        // Prefer an explicitly requested device, otherwise the system default.
        // A broken `default` PCM simply won't be among the candidates, so the
        // next working capture device takes over instead of failing the start.
        let default_name = host.default_input_device().and_then(|d| d.name().ok());
        let preferred = requested_name.clone().or(default_name);
        if let Some(ref target) = preferred {
            if let Some(pos) = candidates
                .iter()
                .position(|(d, _)| d.name().ok().as_deref() == Some(target.as_str()))
            {
                let picked = candidates.remove(pos);
                candidates.insert(0, picked);
            } else if requested_name.is_some() {
                return Err(format!(
                    "Микрофон '{target}' не найден или не поддерживает захват"
                ));
            }
        }

        if candidates.is_empty() {
            return Err("Не найден ни один рабочий микрофон".to_string());
        }

        if let Ok(mut q) = self.queue.lock() {
            q.clear();
        }

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);
        let queue_clone = Arc::clone(&self.queue);
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<String, String>>();

        let handle = std::thread::spawn(move || {
            let err_fn = |err| {
                eprintln!("[dubcast-mic] stream error: {err}");
            };
            let mut last_error: Option<String> = None;

            // Try candidates in order until one actually opens and starts.
            for (device, supported) in candidates {
                let sample_format = supported.sample_format();
                let config: StreamConfig = supported.into();
                let channels = config.channels.max(1) as usize;
                let in_rate = config.sample_rate.0.max(8_000);
                let device_name = device
                    .name()
                    .unwrap_or_else(|_| "микрофон".to_string());

                let push_mono = {
                    let q_ref = Arc::clone(&queue_clone);
                    move |mono_samples: &[f32]| {
                        let resampled = resample_linear_i16(mono_samples, in_rate, SAMPLE_RATE);
                        if let Ok(mut q) = q_ref.lock() {
                            for s in resampled {
                                if q.len() >= MAX_QUEUE_SAMPLES {
                                    q.pop_front();
                                }
                                q.push_back(s);
                            }
                        }
                    }
                };

                let stream_res = match sample_format {
                    SampleFormat::F32 => device.build_input_stream(
                        &config,
                        move |data: &[f32], _| {
                            let mono = downmix_f32(data, channels);
                            push_mono(&mono);
                        },
                        err_fn,
                        None,
                    ),
                    SampleFormat::I16 => device.build_input_stream(
                        &config,
                        move |data: &[i16], _| {
                            let mono = downmix_i16_to_f32(data, channels);
                            push_mono(&mono);
                        },
                        err_fn,
                        None,
                    ),
                    SampleFormat::U16 => device.build_input_stream(
                        &config,
                        move |data: &[u16], _| {
                            let mono = downmix_u16_to_f32(data, channels);
                            push_mono(&mono);
                        },
                        err_fn,
                        None,
                    ),
                    other => {
                        last_error = Some(format!("Неподдерживаемый формат аудио: {other:?}"));
                        continue;
                    }
                };

                let stream = match stream_res {
                    Ok(s) => s,
                    Err(e) => {
                        last_error = Some(format!(
                            "Не удалось открыть поток микрофона '{device_name}': {e}"
                        ));
                        continue;
                    }
                };

                if let Err(e) = stream.play() {
                    last_error = Some(format!(
                        "Не удалось запустить захват микрофона '{device_name}': {e}"
                    ));
                    continue;
                }

                let _ = ready_tx.send(Ok(device_name));
                while !stop_clone.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
                return;
            }

            let _ = ready_tx.send(Err(last_error.unwrap_or_else(|| {
                "Не удалось запустить ни один микрофон".to_string()
            })));
        });

        match ready_rx.recv() {
            Ok(Ok(device_name)) => {
                *self.active.lock().unwrap_or_else(|e| e.into_inner()) = true;
                *self.device_name.lock().unwrap_or_else(|e| e.into_inner()) = Some(device_name);
                *self.error.lock().unwrap_or_else(|e| e.into_inner()) = None;
                *self.stop_flag.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop_flag);
                *self.worker.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
                Ok(self.status())
            }
            Ok(Err(e)) => {
                *self.active.lock().unwrap_or_else(|e| e.into_inner()) = false;
                *self.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(e.clone());
                Err(e)
            }
            Err(_) => Err("Поток микрофона завершился неожиданно".to_string()),
        }
    }

    pub fn stop(&self) -> LocalMicStatus {
        if let Some(flag) = self.stop_flag.lock().unwrap_or_else(|e| e.into_inner()).take() {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(handle) = self.worker.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = handle.join();
        }
        if let Ok(mut q) = self.queue.lock() {
            q.clear();
        }
        *self.active.lock().unwrap_or_else(|e| e.into_inner()) = false;
        *self.device_name.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.error.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.status()
    }

    pub fn pop_tick_960(&self) -> Option<Vec<i16>> {
        if !*self.active.lock().unwrap_or_else(|e| e.into_inner()) {
            return None;
        }
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if q.is_empty() {
            return Some(vec![0i16; TICK_SAMPLES]);
        }
        let take = q.len().min(TICK_SAMPLES);
        let mut frame = Vec::with_capacity(TICK_SAMPLES);
        for _ in 0..take {
            if let Some(s) = q.pop_front() {
                frame.push(s);
            }
        }
        if frame.len() < TICK_SAMPLES {
            frame.resize(TICK_SAMPLES, 0);
        }
        Some(frame)
    }
}

/// Keep only ALSA/cpal devices that expose a real capture configuration.
///
/// cpal's ALSA backend probes every hinted PCM in both directions, so the raw
/// `input_devices()` list also contains playback-only and virtual entries
/// (`dmix`, `surround*`, HDMI outputs). Asking for `default_input_config`
/// discards them before they reach the UI or the stream builder.
fn capture_devices(host: &cpal::Host) -> Vec<(cpal::Device, cpal::SupportedStreamConfig)> {
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };
    devices
        .filter_map(|device| {
            device
                .default_input_config()
                .ok()
                .map(|config| (device, config))
        })
        .collect()
}

fn downmix_f32(data: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return data.to_vec();
    }
    data.chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

fn downmix_i16_to_f32(data: &[i16], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return data.iter().map(|&s| s as f32 / 32768.0).collect();
    }
    data.chunks_exact(channels)
        .map(|frame| {
            let sum: f32 = frame.iter().map(|&s| s as f32 / 32768.0).sum();
            sum / channels as f32
        })
        .collect()
}

fn downmix_u16_to_f32(data: &[u16], channels: usize) -> Vec<f32> {
    let to_f32 = |s: u16| (s as f32 - 32768.0) / 32768.0;
    if channels <= 1 {
        return data.iter().map(|&s| to_f32(s)).collect();
    }
    data.chunks_exact(channels)
        .map(|frame| frame.iter().map(|&s| to_f32(s)).sum::<f32>() / channels as f32)
        .collect()
}

fn resample_linear_i16(mono: &[f32], in_rate: u32, out_rate: u32) -> Vec<i16> {
    if mono.is_empty() {
        return Vec::new();
    }
    if in_rate == out_rate {
        return mono
            .iter()
            .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();
    }
    let ratio = in_rate as f64 / out_rate as f64;
    let out_len = ((mono.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = (pos.floor() as usize).min(mono.len() - 1);
        let frac = (pos - idx as f64) as f32;
        let s0 = mono[idx];
        let s1 = mono[(idx + 1).min(mono.len() - 1)];
        let val = s0 + (s1 - s0) * frac;
        out.push((val.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    out
}
