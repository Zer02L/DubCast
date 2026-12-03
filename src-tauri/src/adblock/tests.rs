    use super::*;
    use crate::state::BridgeInfo;

    #[test]
    fn blocks_vast_video_ads_and_popups() {
        let mut state = AdblockState::new(&AdblockConfig::default());
        let ev1 = state.check_url(
            "https://imasdk.googleapis.com/js/sdkloader/ima3.js",
            "https://anilibria.top/release/123",
            "script",
            false,
        );
        assert!(ev1.is_some());

        let ev2 = state.check_url(
            "https://popads.net/pop.js",
            "https://animego.org/anime/one-piece",
            "document",
            true,
        );
        assert!(ev2.is_some());
        assert_eq!(state.blocked_total, 2);
        assert_eq!(state.blocked_popups, 1);
    }

    #[test]
    fn allows_legit_anime_player_urls() {
        let mut state = AdblockState::new(&AdblockConfig::default());
        let ev = state.check_url(
            "https://anilibria.top/release/frieren.html",
            "https://anilibria.top",
            "document",
            false,
        );
        assert!(ev.is_none());
    }

    #[test]
    fn respects_whitelist_domains() {
        let cfg = AdblockConfig {
            whitelist_domains: vec!["animego.org".to_string()],
            ..AdblockConfig::default()
        };
        let mut state = AdblockState::new(&cfg);
        let ev = state.check_url(
            "https://doubleclick.net/pixel.js",
            "https://animego.org/watch/1",
            "script",
            false,
        );
        assert!(ev.is_none());
    }

    #[test]
    fn builds_valid_webkit_json_rules() {
        let state = AdblockState::new(&AdblockConfig::default());
        let json_str = state.build_webkit_content_blocker_json();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).expect("valid JSON");
        let arr = parsed.as_array().expect("JSON array");
        assert!(!arr.is_empty());
        assert!(arr[0].get("trigger").is_some());
        assert!(arr[0].get("action").is_some());
    }

    #[test]
    fn webkit_url_filters_have_no_disjunctions() {
        let state = AdblockState::new(&AdblockConfig::default());
        let json_str = state.build_webkit_content_blocker_json();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).expect("valid JSON");
        let arr = parsed.as_array().expect("JSON array");
        for rule in arr {
            let filter = rule["trigger"]["url-filter"]
                .as_str()
                .expect("every rule has a url-filter");
            assert!(
                !filter.contains('|'),
                "WebKit url-filter cannot contain alternation: {filter}"
            );
            assert!(
                !filter.contains('$'),
                "WebKit url-filter cannot contain an end anchor: {filter}"
            );
        }
    }

    #[test]
    fn blocks_animego_yandex_rtb_bootstrap() {
        let mut state = AdblockState::new(&AdblockConfig::default());
        let ev = state.check_url(
            "https://yandex.ru/ads/system/context.js",
            "https://animego.org/",
            "script",
            false,
        );
        assert!(ev.is_some(), "Yandex.RTB bootstrap must be blocked");

        let safeframe = state.check_url(
            "https://yastatic.net/safeframe/1-1-0/html/container.html",
            "https://animego.org/anime/1",
            "script",
            false,
        );
        assert!(safeframe.is_some(), "Adfox safeframe must be blocked");
    }

    #[test]
    fn webkit_rules_cover_animego_first_party_ads() {
        let state = AdblockState::new(&AdblockConfig::default());
        let json_str = state.build_webkit_content_blocker_json();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).expect("valid JSON");
        let arr = parsed.as_array().expect("JSON array");

        let has_yandex_rule = arr.iter().any(|r| {
            r["trigger"]["url-filter"]
                .as_str()
                .map(|s| s.contains("yandex\\.ru/ads"))
                .unwrap_or(false)
        });
        assert!(has_yandex_rule, "no WebKit rule for yandex.ru/ads");

        let has_first_party_rule = arr.iter().any(|r| {
            r["trigger"].get("if-domain").is_some()
                && r["trigger"]["url-filter"].as_str() == Some("/ads/")
        });
        assert!(has_first_party_rule, "no first-party /ads/ rule");
    }

    #[test]
    fn injected_script_blocks_animego_ads_and_reports_them() {
        let bridge = BridgeInfo {
            port: 17823,
            token: "test-token".to_string(),
        };
        let state = AdblockState::new(&AdblockConfig::default());
        let script = state.build_injected_script(&bridge);
        assert!(script.contains("yandex.ru/ads"));
        assert!(script.contains("/adblock-event?token=test-token"));
        assert!(script.contains("adPaths"));
    }

    #[test]
    fn injected_script_avoids_full_dom_thrashing_and_formats_json_reports() {
        let bridge = BridgeInfo {
            port: 17823,
            token: "test-token".to_string(),
        };
        let state = AdblockState::new(&AdblockConfig::default());
        let script = state.build_injected_script(&bridge);
        assert!(script.contains("WeakSet"));
        assert!(!script.contains("dataset.dubcastAdChecked"));
        assert!(!script.contains("dataset.dubcastChecked"));
        assert!(!script.contains("querySelectorAll('body *')"));
        assert!(!script.contains(".innerText"));
        assert!(script.contains("pendingRoots"));
        assert!(script.contains("JSON.stringify({ url: cleanUrl, kind: cleanKind })"));
    }

    #[test]
    fn injected_script_guards_webkit_view_transition_crash() {
        let bridge = BridgeInfo {
            port: 17823,
            token: "test-token".to_string(),
        };
        let state = AdblockState::new(&AdblockConfig::default());
        let script = state.build_injected_script(&bridge);
        assert!(script.contains("startViewTransition"));
        assert!(script.contains("Object.defineProperty(Document.prototype, 'startViewTransition'"));
        assert!(script.contains("updateCallbackDone"));
    }
