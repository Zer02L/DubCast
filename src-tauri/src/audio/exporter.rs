use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};

use crate::audio::{sanitize_slug, TakeMetadata, TrackMixOverride, SAMPLE_RATE};

pub fn list_takes(recordings_dir: &Path) -> Vec<TakeMetadata> {
    if !recordings_dir.exists() {
        return Vec::new();
    }
    let mut takes = Vec::new();
    collect_manifests(recordings_dir, &mut takes);
    takes.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    takes
}

fn collect_manifests(dir: &Path, out: &mut Vec<TakeMetadata>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let manifest = path.join("session.json");
            if manifest.exists() {
                if let Ok(raw) = fs::read_to_string(&manifest) {
                    if let Ok(mut meta) = serde_json::from_str::<TakeMetadata>(&raw) {
                        meta.dir_path = path.to_string_lossy().to_string();
                        out.push(meta);
                    }
                }
            } else {
                collect_manifests(&path, out);
            }
        }
    }
}

pub fn find_take_dir_by_id(recordings_dir: &Path, take_id: &str) -> Option<PathBuf> {
    list_takes(recordings_dir)
        .into_iter()
        .find(|t| t.id == take_id)
        .map(|t| PathBuf::from(t.dir_path))
}

pub fn load_take_by_id(recordings_dir: &Path, take_id: &str) -> Result<TakeMetadata, String> {
    list_takes(recordings_dir)
        .into_iter()
        .find(|t| t.id == take_id)
        .ok_or_else(|| format!("Тейк '{take_id}' не найден"))
}

pub fn delete_take(recordings_dir: &Path, take_id: &str) -> Result<(), String> {
    let take_dir = find_take_dir_by_id(recordings_dir, take_id)
        .ok_or_else(|| format!("Тейк '{take_id}' не найден"))?;
    let canon_root = fs::canonicalize(recordings_dir)
        .map_err(|e| format!("Не найдена папка записей: {e}"))?;
    let canon_take = fs::canonicalize(&take_dir)
        .map_err(|e| format!("Не найдена папка тейка: {e}"))?;
    if !canon_take.starts_with(&canon_root) || canon_take == canon_root {
        return Err("Запрещено удаление вне папки записей".to_string());
    }
    fs::remove_dir_all(&canon_take).map_err(|e| format!("Не удалось удалить тейк: {e}"))
}

pub fn export_mixdown_wav(
    take: &TakeMetadata,
    overrides: &[TrackMixOverride],
) -> Result<String, String> {
    let take_dir = Path::new(&take.dir_path);
    let override_map: HashMap<&str, &TrackMixOverride> = overrides
        .iter()
        .map(|o| (o.track_id.as_str(), o))
        .collect();

    let mut active_stems: Vec<(Vec<i16>, f32)> = Vec::new();
    let mut max_len = 0usize;

    for tr in &take.tracks {
        let ov = override_map.get(tr.track_id.as_str());
        let muted = ov.map(|o| o.muted).unwrap_or(tr.muted);
        if muted {
            continue;
        }
        let gain_db = ov.map(|o| o.gain_db).unwrap_or(tr.gain_db);
        let gain = 10f32.powf(gain_db / 20.0);

        let wav_path = take_dir.join(&tr.file_name);
        let mut reader = WavReader::open(&wav_path)
            .map_err(|e| format!("Не удалось прочитать {}: {e}", tr.file_name))?;
        let samples: Vec<i16> = reader
            .samples::<i16>()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Ошибка декодирования {}: {e}", tr.file_name))?;
        max_len = max_len.max(samples.len());
        active_stems.push((samples, gain));
    }

    if active_stems.is_empty() || max_len == 0 {
        return Err("Нет активных (не замьюченных) дорожек для миксдауна".to_string());
    }

    let out_path = take_dir.join("mixdown.wav");
    let spec = WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(&out_path, spec)
        .map_err(|e| format!("Не удалось создать mixdown.wav: {e}"))?;

    for idx in 0..max_len {
        let mut sum = 0.0f32;
        for (samples, gain) in &active_stems {
            if let Some(&s) = samples.get(idx) {
                sum += (s as f32 / 32768.0) * *gain;
            }
        }
        // Soft limiter to prevent harsh clipping when multiple actors overlap
        let limited = if sum.abs() > 0.92 {
            sum.tanh()
        } else {
            sum
        };
        let pcm = (limited.clamp(-1.0, 1.0) * 32767.0) as i16;
        writer
            .write_sample(pcm)
            .map_err(|e| format!("Ошибка записи mixdown.wav: {e}"))?;
    }

    writer
        .finalize()
        .map_err(|e| format!("Ошибка финализации mixdown.wav: {e}"))?;
    Ok(out_path.to_string_lossy().to_string())
}

pub fn export_reaper_rpp(take: &TakeMetadata) -> Result<String, String> {
    let take_dir = Path::new(&take.dir_path);
    let slug = sanitize_slug(&take.project_title);
    let rpp_name = format!("{}_ep{}_take_{:03}.rpp", slug, sanitize_slug(&take.episode), take.take_number);
    let rpp_path = take_dir.join(rpp_name);

    let mut out = String::new();
    out.push_str("<REAPER_PROJECT 0.1 \"7.0\" 1700000000\n");
    out.push_str("  RIPPLE 0\n");
    out.push_str("  GROUPOVERRIDE 0 0 0\n");
    out.push_str("  SAMPLERATE 48000 0 0\n");
    out.push_str("  TEMPO 120 4 4\n");

    for (idx, marker) in take.markers.iter().enumerate() {
        let safe_label = marker.label.replace('"', "'");
        out.push_str(&format!(
            "  MARKER {} {:.6} \"{}\" 0 0 1 R\n",
            idx + 1,
            marker.rec_time_sec,
            safe_label
        ));
    }

    for tr in &take.tracks {
        let track_label = match &tr.role_name {
            Some(role) => format!("{} — {}", role, tr.actor_name),
            None => tr.actor_name.clone(),
        }
        .replace('"', "'");
        let gain_lin = 10f64.powf(tr.gain_db as f64 / 20.0);
        let mute_flag = if tr.muted { 1 } else { 0 };
        let item_len = if tr.duration_sec > 0.0 {
            tr.duration_sec
        } else {
            take.duration_sec.max(0.1)
        };

        out.push_str("  <TRACK\n");
        out.push_str(&format!("    NAME \"{track_label}\"\n"));
        out.push_str(&format!("    VOLPAN {gain_lin:.6} 0 -1 -1 1\n"));
        out.push_str(&format!("    MUTESOLO {mute_flag} 0 0\n"));
        out.push_str("    IPHASE 0\n");
        out.push_str("    <ITEM\n");
        out.push_str("      POSITION 0\n");
        out.push_str(&format!("      LENGTH {item_len:.6}\n"));
        out.push_str(&format!("      NAME \"{}\"\n", tr.file_name.replace('"', "'")));
        out.push_str("      SOFFS 0\n");
        out.push_str("      PLAYRATE 1 1 0 -1 0 0.0025\n");
        out.push_str("      <SOURCE WAVE\n");
        out.push_str(&format!("        FILE \"{}\"\n", tr.file_name.replace('"', "'")));
        out.push_str("      >\n");
        out.push_str("    >\n");
        out.push_str("  >\n");
    }

    out.push_str(">\n");
    fs::write(&rpp_path, out).map_err(|e| format!("Ошибка записи .rpp: {e}"))?;
    Ok(rpp_path.to_string_lossy().to_string())
}

pub fn export_audacity_lof(take: &TakeMetadata) -> Result<String, String> {
    let take_dir = Path::new(&take.dir_path);
    let slug = sanitize_slug(&take.project_title);
    let lof_name = format!("{}_ep{}_take_{:03}.lof", slug, sanitize_slug(&take.episode), take.take_number);
    let lof_path = take_dir.join(lof_name);

    let mut out = String::new();
    for tr in &take.tracks {
        out.push_str(&format!("file \"{}\" offset 0.0\n", tr.file_name.replace('"', "'")));
    }
    fs::write(&lof_path, out).map_err(|e| format!("Ошибка записи .lof: {e}"))?;
    Ok(lof_path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{CueMarker, RecordedTrackInfo};
    use uuid::Uuid;

    fn write_test_wav(path: &Path, val: i16, count: usize) {
        let spec = WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut w = WavWriter::create(path, spec).unwrap();
        for _ in 0..count {
            w.write_sample(val).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn exports_mixdown_reaper_and_audacity() {
        let dir = std::env::temp_dir().join(format!("dubcast_exp_test_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        write_test_wav(&dir.join("01_Hero__Alex.wav"), 1000, 960);
        write_test_wav(&dir.join("02_Heroine__Maria.wav"), 2000, 960);

        let take = TakeMetadata {
            id: "take_001".into(),
            project_title: "Frieren".into(),
            episode: "01".into(),
            take_number: 1,
            created_at: "2026-11-27T02:00:00Z".into(),
            duration_sec: 0.02,
            sample_rate: SAMPLE_RATE,
            video_url: "https://anilibria.top".into(),
            video_start_sec: Some(0.0),
            dir_path: dir.to_string_lossy().into(),
            tracks: vec![
                RecordedTrackInfo {
                    track_id: "discord:1".into(),
                    file_name: "01_Hero__Alex.wav".into(),
                    actor_name: "Alex".into(),
                    user_id: Some("1".into()),
                    role_id: Some("r1".into()),
                    role_name: Some("Hero".into()),
                    role_color: Some("#22d3ee".into()),
                    gain_db: 0.0,
                    muted: false,
                    sample_count: 960,
                    duration_sec: 0.02,
                    waveform_peaks: vec![0.1, 0.2],
                },
                RecordedTrackInfo {
                    track_id: "discord:2".into(),
                    file_name: "02_Heroine__Maria.wav".into(),
                    actor_name: "Maria".into(),
                    user_id: Some("2".into()),
                    role_id: Some("r2".into()),
                    role_name: Some("Heroine".into()),
                    role_color: Some("#34d399".into()),
                    gain_db: 0.0,
                    muted: false,
                    sample_count: 960,
                    duration_sec: 0.02,
                    waveform_peaks: vec![0.2, 0.3],
                },
            ],
            markers: vec![CueMarker {
                id: "m1".into(),
                rec_time_sec: 0.01,
                video_time_sec: Some(10.5),
                label: "Реплика Фрирен".into(),
            }],
        };

        let mix = export_mixdown_wav(&take, &[]).expect("mixdown");
        let mut r = WavReader::open(&mix).unwrap();
        let samples: Vec<i16> = r.samples::<i16>().map(|s| s.unwrap()).collect();
        assert_eq!(samples.len(), 960);
        assert!((samples[0] - 3000).abs() <= 4);

        let rpp_path = export_reaper_rpp(&take).expect("rpp");
        let rpp_text = fs::read_to_string(rpp_path).unwrap();
        assert!(rpp_text.contains("<REAPER_PROJECT"));
        assert!(rpp_text.contains("01_Hero__Alex.wav"));
        assert!(rpp_text.contains("02_Heroine__Maria.wav"));
        assert!(rpp_text.contains("Реплика Фрирен"));

        let lof_path = export_audacity_lof(&take).expect("lof");
        let lof_text = fs::read_to_string(lof_path).unwrap();
        assert!(lof_text.contains("file \"01_Hero__Alex.wav\" offset 0.0"));
        assert!(lof_text.contains("file \"02_Heroine__Maria.wav\" offset 0.0"));

        let _ = fs::remove_dir_all(&dir);
    }
}
