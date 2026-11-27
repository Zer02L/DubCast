mod engine;
mod injected;
mod rules;
#[cfg(test)]
mod tests;
mod webkit;

use std::collections::VecDeque;

use adblock::engine::Engine;
use adblock::request::Request;
use chrono::Local;
use url::Url;
use uuid::Uuid;

use crate::state::{AdblockBlockedEvent, AdblockConfig, AdblockSnapshot};
use self::engine::{build_engine, categorize_url, extract_domain_from_adblock_rule};
use self::rules::{
    ANIME_AD_SCRIPT_DOMAINS, BANNER_DOMAINS, MAX_BLOCKED_LOGS, POPUP_DOMAINS, RU_ANIME_DOMAINS,
    TRACKER_DOMAINS, VIDEO_AD_DOMAINS,
};

pub struct AdblockState {
    pub config: AdblockConfig,
    pub engine: Engine,
    pub blocked_total: u64,
    pub blocked_popups: u64,
    pub recent_logs: VecDeque<AdblockBlockedEvent>,
}

impl AdblockState {
    pub fn new(config: &AdblockConfig) -> Self {
        let engine = build_engine(config);
        Self {
            config: config.clone(),
            engine,
            blocked_total: 0,
            blocked_popups: 0,
            recent_logs: VecDeque::with_capacity(MAX_BLOCKED_LOGS),
        }
    }

    pub fn update_config(&mut self, config: AdblockConfig) {
        self.engine = build_engine(&config);
        self.config = config;
    }

    pub fn clear_logs(&mut self) {
        self.recent_logs.clear();
    }

    pub fn snapshot(&self) -> AdblockSnapshot {
        AdblockSnapshot {
            config: self.config.clone(),
            blocked_total: self.blocked_total,
            blocked_popups: self.blocked_popups,
            recent_logs: self.recent_logs.iter().cloned().collect(),
        }
    }

    pub fn is_whitelisted_url(&self, raw_url: &str) -> bool {
        let Ok(parsed) = Url::parse(raw_url) else {
            return false;
        };
        let Some(host) = parsed.host_str() else {
            return false;
        };
        let host_low = host.to_ascii_lowercase();
        self.config.whitelist_domains.iter().any(|d| {
            let clean = d.trim().trim_start_matches('.').to_ascii_lowercase();
            !clean.is_empty()
                && (host_low == clean
                    || host_low
                        .strip_suffix(&clean)
                        .is_some_and(|prefix| prefix.ends_with('.')))
        })
    }

    pub fn check_url(
        &mut self,
        url: &str,
        source_url: &str,
        request_type: &str,
        is_popup: bool,
    ) -> Option<AdblockBlockedEvent> {
        if !self.config.enabled {
            return None;
        }
        if let Ok(parsed) = Url::parse(url) {
            if matches!(parsed.scheme(), "about" | "data" | "blob" | "javascript") {
                return None;
            }
            if matches!(parsed.host_str(), Some("127.0.0.1") | Some("localhost")) {
                return None;
            }
        }
        if self.is_whitelisted_url(source_url) || self.is_whitelisted_url(url) {
            return None;
        }

        let source_for_req = if source_url.is_empty() { url } else { source_url };
        let matched = match Request::new(url, source_for_req, request_type, "GET") {
            Ok(req) => self.engine.check_network_request(&req).should_block(),
            Err(_) => false,
        };

        if !matched {
            return None;
        }

        let category = categorize_url(url, is_popup).to_string();
        let kind = if is_popup { "popup" } else { "network" }.to_string();
        let event = AdblockBlockedEvent {
            id: Uuid::new_v4().to_string(),
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            url: url.chars().take(140).collect(),
            category,
            kind,
        };

        self.blocked_total = self.blocked_total.saturating_add(1);
        if is_popup {
            self.blocked_popups = self.blocked_popups.saturating_add(1);
        }
        if self.recent_logs.len() >= MAX_BLOCKED_LOGS {
            self.recent_logs.pop_back();
        }
        self.recent_logs.push_front(event.clone());
        Some(event)
    }

    /// Record a block performed by the page-side injected script (WebKit
    /// content filters and `window.open` hooks do not go through `check_url`).
    pub fn record_external_block(&mut self, url: &str, kind: &str, category: &str) {
        if !self.config.enabled || url.is_empty() || self.is_whitelisted_url(url) {
            return;
        }
        let event = AdblockBlockedEvent {
            id: Uuid::new_v4().to_string(),
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            url: url.chars().take(140).collect(),
            category: if category.is_empty() {
                categorize_url(url, false).to_string()
            } else {
                category.to_string()
            },
            kind: kind.to_string(),
        };
        self.blocked_total = self.blocked_total.saturating_add(1);
        if kind == "popup" {
            self.blocked_popups = self.blocked_popups.saturating_add(1);
        }
        if self.recent_logs.len() >= MAX_BLOCKED_LOGS {
            self.recent_logs.pop_back();
        }
        self.recent_logs.push_front(event);
    }

    pub fn active_domain_substrings(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(128);
        if self.config.video_ads {
            out.extend(VIDEO_AD_DOMAINS.iter().map(|s| (*s).to_string()));
        }
        if self.config.popups {
            out.extend(POPUP_DOMAINS.iter().map(|s| (*s).to_string()));
        }
        if self.config.banners {
            out.extend(BANNER_DOMAINS.iter().map(|s| (*s).to_string()));
            out.extend(ANIME_AD_SCRIPT_DOMAINS.iter().map(|s| (*s).to_string()));
        }
        if self.config.trackers {
            out.extend(TRACKER_DOMAINS.iter().map(|s| (*s).to_string()));
        }
        if self.config.ru_anime_ads {
            out.extend(RU_ANIME_DOMAINS.iter().map(|s| (*s).to_string()));
        }
        for line in self.config.custom_rules.lines() {
            if let Some(domain) = extract_domain_from_adblock_rule(line) {
                out.push(domain);
            }
        }
        out.sort();
        out.dedup();
        out
    }

}
