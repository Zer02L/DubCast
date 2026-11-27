use crate::adblock::AdblockState;
use super::engine::escape_webkit_regex;
use super::rules::{ANIME_AD_PATH_RULES, ANIME_SITE_HOSTS};

impl AdblockState {
    pub fn build_webkit_content_blocker_json(&self) -> String {
        if !self.config.enabled {
            return "[]".to_string();
        }
        let domains = self.active_domain_substrings();
        let mut rules: Vec<serde_json::Value> = Vec::new();

        let unless: Vec<String> = self
            .config
            .whitelist_domains
            .iter()
            .filter_map(|d| {
                let clean = d.trim().trim_start_matches('.');
                if clean.is_empty() {
                    None
                } else {
                    Some(format!("*{clean}"))
                }
            })
            .collect();

        for dom in &domains {
            let escaped = escape_webkit_regex(dom);
            // WebKit's content-blocker `url-filter` is a restricted regex: it
            // has no alternation (`|`) and no end anchor (`$`). Follow WebKit's
            // own recommended domain pattern instead (a `[:/]` boundary covers
            // both the path and an explicit port).
            let mut trigger = serde_json::json!({
                "url-filter": format!("^https?://+([^:/]+\\.)?{escaped}[:/]"),
                "load-type": ["third-party"]
            });
            if !unless.is_empty() {
                trigger["unless-domain"] = serde_json::json!(unless);
            }
            rules.push(serde_json::json!({
                "trigger": trigger,
                "action": { "type": "block" }
            }));
        }

        if self.config.video_ads {
            // One rule per pattern: WebKit's url-filter does not support `|`,
            // so the old alternation made the whole filter list fail to compile.
            for pat in [
                r"vast\.xml",
                r"vpaid.*\.js",
                r"preroll.*\.mp4",
                r"midroll.*\.mp4",
                r"imasdk\.googleapis\.com",
            ] {
                let mut trigger = serde_json::json!({ "url-filter": pat });
                if !unless.is_empty() {
                    trigger["unless-domain"] = serde_json::json!(unless.clone());
                }
                rules.push(serde_json::json!({
                    "trigger": trigger,
                    "action": { "type": "block" }
                }));
            }
        }

        // AnimeGO serves a chunk of its ads from its own domain. A plain
        // domain rule cannot catch them because WebKit treats those requests
        // as first-party, so scope path rules to anime sites explicitly.
        if self.config.enabled && (self.config.banners || self.config.video_ads) {
            let if_domains: Vec<String> = ANIME_SITE_HOSTS
                .iter()
                .map(|d| format!("*{d}"))
                .collect();
            for pat in ANIME_AD_PATH_RULES {
                let mut trigger = serde_json::json!({
                    "url-filter": *pat,
                    "if-domain": if_domains.clone(),
                });
                if !unless.is_empty() {
                    trigger["unless-domain"] = serde_json::json!(unless.clone());
                }
                rules.push(serde_json::json!({
                    "trigger": trigger,
                    "action": { "type": "block" }
                }));
            }
        }

        serde_json::to_string(&rules).unwrap_or_else(|_| "[]".to_string())
    }
}
