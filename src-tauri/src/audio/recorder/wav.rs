use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use hound::{SampleFormat, WavSpec, WavWriter};

use crate::audio::{sanitize_slug, RecordedTrackInfo, TrackState, SAMPLE_RATE, TICK_SAMPLES};
use super::dsp::downsample_peaks;

const PEAK_BLOCK_TICKS: u32 = 10; // 200ms per raw peak bucket
const TARGET_WAVEFORM_POINTS: usize = 160;

pub(super) struct TrackWriterSession {
    info: RecordedTrackInfo,
    writer: WavWriter<BufWriter<File>>,
    sample_count: u64,
    raw_peaks: Vec<f32>,
    block_max: i32,
    block_ticks: u32,
}

impl TrackWriterSession {
    pub(super) fn open(
        take_dir: &Path,
        index: usize,
        track: &TrackState,
        pre_pad_ticks: u64,
    ) -> Result<Self, String> {
        let role_slug = track
            .role_name
            .as_deref()
            .map(sanitize_slug)
            .unwrap_or_else(|| "Voice".to_string());
        let actor_slug = sanitize_slug(track.source.actor_name());
        let file_name = format!("{:02}_{}__{}.wav", index + 1, role_slug, actor_slug);
        let file_path = take_dir.join(&file_name);

        let spec = WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut writer = WavWriter::create(&file_path, spec)
            .map_err(|e| format!("Не удалось создать WAV {}: {e}", file_path.display()))?;

        let pre_samples = pre_pad_ticks * TICK_SAMPLES as u64;
        for _ in 0..pre_samples {
            writer
                .write_sample(0i16)
                .map_err(|e| format!("Ошибка записи тишины в WAV: {e}"))?;
        }

        let pre_peak_buckets = (pre_pad_ticks / PEAK_BLOCK_TICKS as u64) as usize;
        let raw_peaks = vec![0.0; pre_peak_buckets];

        let info = RecordedTrackInfo {
            track_id: track.id.clone(),
            file_name,
            actor_name: track.source.actor_name().to_string(),
            user_id: track.source.user_id().map(str::to_string),
            role_id: track.role_id.clone(),
            role_name: track.role_name.clone(),
            role_color: track.role_color.clone(),
            gain_db: track.gain_db,
            muted: track.muted,
            sample_count: pre_samples,
            duration_sec: pre_samples as f64 / SAMPLE_RATE as f64,
            waveform_peaks: Vec::new(),
        };

        Ok(Self {
            info,
            writer,
            sample_count: pre_samples,
            raw_peaks,
            block_max: 0,
            block_ticks: (pre_pad_ticks % PEAK_BLOCK_TICKS as u64) as u32,
        })
    }

    pub(super) fn write_frame(&mut self, samples: &[i16]) -> Result<(), String> {
        for &s in samples {
            self.writer
                .write_sample(s)
                .map_err(|e| format!("Ошибка записи WAV-сэмпла: {e}"))?;
            let abs = (s as i32).abs();
            if abs > self.block_max {
                self.block_max = abs;
            }
        }
        self.sample_count += samples.len() as u64;
        self.block_ticks += 1;
        if self.block_ticks >= PEAK_BLOCK_TICKS {
            self.raw_peaks.push((self.block_max as f32 / 32768.0).min(1.0));
            self.block_max = 0;
            self.block_ticks = 0;
        }
        Ok(())
    }

    pub(super) fn finalize(mut self) -> Result<RecordedTrackInfo, String> {
        if self.block_ticks > 0 {
            self.raw_peaks.push((self.block_max as f32 / 32768.0).min(1.0));
        }
        self.writer
            .finalize()
            .map_err(|e| format!("Ошибка финализации WAV: {e}"))?;
        let mut info = self.info;
        info.sample_count = self.sample_count;
        info.duration_sec = self.sample_count as f64 / SAMPLE_RATE as f64;
        info.waveform_peaks = downsample_peaks(&self.raw_peaks, TARGET_WAVEFORM_POINTS);
        Ok(info)
    }
}

