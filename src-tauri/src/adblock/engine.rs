use adblock::engine::Engine;
use adblock::lists::{FilterSet, ParseOptions};

use crate::state::AdblockConfig;
use super::rules::{
    ANIME_AD_SCRIPT_RULES, BANNER_RULES, POPUP_DOMAINS, POPUP_RULES, RU_ANIME_DOMAINS,
    RU_ANIME_AD_RULES, TRACKER_DOMAINS, TRACKER_RULES, VIDEO_AD_RULES,
};

pub(super) fn build_engine(config: &AdblockConfig) -> Engine {
    let mut filter_set = FilterSet::new(false);
    if !config.enabled {
        return Engine::new_with_filter_set(filter_set);
    }

    let mut rules: Vec<String> = Vec::new();
    if config.video_ads {
        rules.extend(VIDEO_AD_RULES.iter().map(|s| (*s).to_string()));
    }
    if config.popups {
        rules.extend(POPUP_RULES.iter().map(|s| (*s).to_string()));
    }
    if config.banners {
        rules.extend(BANNER_RULES.iter().map(|s| (*s).to_string()));
        rules.extend(ANIME_AD_SCRIPT_RULES.iter().map(|s| (*s).to_string()));
    }
    if config.trackers {
        rules.extend(TRACKER_RULES.iter().map(|s| (*s).to_string()));
    }
    if config.ru_anime_ads {
        rules.extend(RU_ANIME_AD_RULES.iter().map(|s| (*s).to_string()));
    }
    for line in config.custom_rules.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() && !trimmed.starts_with('!') {
            rules.push(trimmed.to_string());
        }
    }

    filter_set.add_filter_list(rules.join("\n"), ParseOptions::default());
    Engine::new_with_filter_set(filter_set)
}

pub(super) fn categorize_url(url: &str, is_popup: bool) -> &'static str {
    if is_popup {
        return "Попап / редирект";
    }
    let low = url.to_ascii_lowercase();
    if low.contains("vast")
        || low.contains("vpaid")
        || low.contains("preroll")
        || low.contains("imasdk")
        || low.contains("doubleclick")
        || low.contains("videoroll")
    {
        "Видеореклама"
    } else if POPUP_DOMAINS.iter().any(|d| low.contains(d)) {
        "Попап-сеть"
    } else if TRACKER_DOMAINS.iter().any(|d| low.contains(d)) {
        "Трекер"
    } else if RU_ANIME_DOMAINS.iter().any(|d| low.contains(d)) || low.contains("bet") || low.contains("casino") {
        "Аниме-реклама / казино"
    } else {
        "Баннер / реклама"
    }
}

pub(super) fn extract_domain_from_adblock_rule(rule: &str) -> Option<String> {
    let t = rule.trim();
    if t.is_empty() || t.starts_with('!') || t.starts_with("@@") {
        return None;
    }
    let body = t.strip_prefix("||")?;
    let host: String = body
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    if host.contains('.') && host.len() >= 4 {
        Some(host.to_ascii_lowercase())
    } else {
        None
    }
}

pub(super) fn escape_webkit_regex(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        if matches!(ch, '.' | '+' | '*' | '?' | '^' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

