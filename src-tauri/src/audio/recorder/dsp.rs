use std::fs;
use std::path::Path;

use crate::audio::CueMarker;
use crate::audio::TICK_SAMPLES;

pub fn downmix_stereo_to_mono_960(stereo: &[i16]) -> Vec<i16> {
    if stereo.is_empty() {
        return vec![0i16; TICK_SAMPLES];
    }
    let mut mono = if stereo.len() >= TICK_SAMPLES * 2 {
        stereo
            .chunks_exact(2)
            .take(TICK_SAMPLES)
            .map(|lr| ((lr[0] as i32 + lr[1] as i32) / 2) as i16)
            .collect::<Vec<_>>()
    } else if stereo.len() == TICK_SAMPLES {
        stereo.to_vec()
    } else {
        stereo
            .chunks_exact(2)
            .map(|lr| ((lr[0] as i32 + lr[1] as i32) / 2) as i16)
            .collect::<Vec<_>>()
    };
    if mono.len() < TICK_SAMPLES {
        mono.resize(TICK_SAMPLES, 0);
    }
    mono
}

pub(super) fn compute_db(samples: &[i16], gain_db: f32, muted: bool) -> (f32, f32) {
    if muted || samples.is_empty() {
        return (-60.0, -60.0);
    }
    let gain = 10f32.powf(gain_db / 20.0);
    let mut sum_sq = 0.0f64;
    let mut peak = 0.0f32;
    for &s in samples {
        let norm = ((s as f32) / 32768.0 * gain).abs();
        sum_sq += (norm as f64) * (norm as f64);
        if norm > peak {
            peak = norm;
        }
    }
    let rms = (sum_sq / samples.len() as f64).sqrt() as f32;
    let to_db = |amp: f32| {
        if amp <= 0.001 {
            -60.0
        } else {
            (20.0 * amp.log10()).clamp(-60.0, 0.0)
        }
    };
    (to_db(rms), to_db(peak))
}

pub(super) fn next_take_number(project_dir: &Path) -> u32 {
    let Ok(entries) = fs::read_dir(project_dir) else {
        return 1;
    };
    let mut max_n = 0u32;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(rest) = name.strip_prefix("take_") {
            if let Some(num_str) = rest.split('_').next() {
                if let Ok(n) = num_str.parse::<u32>() {
                    max_n = max_n.max(n);
                }
            }
        }
    }
    max_n + 1
}

pub(super) fn downsample_peaks(raw: &[f32], target: usize) -> Vec<f32> {
    if raw.is_empty() {
        return vec![0.0; 24];
    }
    if raw.len() <= target {
        return raw.to_vec();
    }
    let mut out = Vec::with_capacity(target);
    for i in 0..target {
        let start = i * raw.len() / target;
        let end = ((i + 1) * raw.len() / target).max(start + 1).min(raw.len());
        let peak = raw[start..end]
            .iter()
            .copied()
            .fold(0.0f32, f32::max);
        out.push(peak);
    }
    out
}

pub(super) fn write_markers_csv(path: &Path, markers: &[CueMarker]) -> Result<(), String> {
    let mut lines = vec!["#,Name,Start,VideoTime".to_string()];
    for (idx, m) in markers.iter().enumerate() {
        let v_time = m
            .video_time_sec
            .map(|t| format!("{t:.3}"))
            .unwrap_or_default();
        let clean_label = m.label.replace(',', " ");
        lines.push(format!(
            "M{},{},{:.3},{}",
            idx + 1,
            clean_label,
            m.rec_time_sec,
            v_time
        ));
    }
    fs::write(path, lines.join("\n"))
        .map_err(|e| format!("Ошибка записи markers.csv: {e}"))
}

