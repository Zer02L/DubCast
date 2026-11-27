    use std::fs;
    use std::path::Path;

    use super::*;
    use hound::WavReader;

    #[test]
    fn multitrack_keeps_exact_sample_alignment_with_late_joiner() {
        let tmp_dir = std::env::temp_dir().join(format!("dubcast_rec_test_{}", Uuid::new_v4()));
        let rec = MultitrackRecorder::new();

        let roles = vec![
            VoiceRole {
                id: "r1".into(),
                name: "Герой".into(),
                color: "#22d3ee".into(),
                notes: String::new(),
                discord_role_id: None,
                assigned_user_id: Some("u1".into()),
            },
            VoiceRole {
                id: "r2".into(),
                name: "Героиня".into(),
                color: "#34d399".into(),
                notes: String::new(),
                discord_role_id: None,
                assigned_user_id: Some("u2".into()),
            },
        ];

        rec.sync_sources(
            vec![TrackSource::DiscordUser {
                user_id: "u1".into(),
                username: "alex".into(),
                display_name: "Алексей".into(),
                avatar_url: None,
            }],
            &roles,
        );

        let settings = ProjectSettings {
            title: "Test Anime".into(),
            episode: "03".into(),
            recordings_dir: tmp_dir.to_string_lossy().into(),
            ..ProjectSettings::default()
        };

        rec.start_recording_now(&settings, "https://anilibria.top".into(), Some(12.5))
            .expect("start rec");

        // Tick 1 & 2: only u1 speaks
        rec.push_track_mono("discord:u1", vec![1200i16; TICK_SAMPLES]);
        rec.process_tick();
        rec.push_track_mono("discord:u1", vec![1500i16; TICK_SAMPLES]);
        rec.process_tick();

        // Mid-recording: u2 joins voice channel!
        rec.sync_sources(
            vec![
                TrackSource::DiscordUser {
                    user_id: "u1".into(),
                    username: "alex".into(),
                    display_name: "Алексей".into(),
                    avatar_url: None,
                },
                TrackSource::DiscordUser {
                    user_id: "u2".into(),
                    username: "maria".into(),
                    display_name: "Мария".into(),
                    avatar_url: None,
                },
            ],
            &roles,
        );

        // Tick 3: u2 speaks, u1 silent
        rec.push_track_mono("discord:u2", vec![-2400i16; TICK_SAMPLES]);
        rec.process_tick();

        let meta = rec.stop_recording().expect("stop rec");
        assert_eq!(meta.tracks.len(), 2);

        for tr in &meta.tracks {
            assert_eq!(
                tr.sample_count,
                (3 * TICK_SAMPLES) as u64,
                "track {} must align to exact 3 ticks",
                tr.file_name
            );
            let mut reader =
                WavReader::open(Path::new(&meta.dir_path).join(&tr.file_name)).expect("open wav");
            let samples: Vec<i16> = reader.samples::<i16>().map(|s| s.unwrap()).collect();
            assert_eq!(samples.len(), 3 * TICK_SAMPLES);

            if tr.user_id.as_deref() == Some("u2") {
                // First 2 ticks must be pre-padded silence, tick 3 must have -2400
                assert!(samples[..2 * TICK_SAMPLES].iter().all(|&s| s == 0));
                assert_eq!(samples[2 * TICK_SAMPLES], -2400);
            }
        }

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn downmix_stereo_produces_exact_960_mono() {
        let mut stereo = Vec::with_capacity(TICK_SAMPLES * 2);
        for _ in 0..TICK_SAMPLES {
            stereo.push(1000);
            stereo.push(3000);
        }
        let mono = downmix_stereo_to_mono_960(&stereo);
        assert_eq!(mono.len(), TICK_SAMPLES);
        assert!(mono.iter().all(|&s| s == 2000));
    }
