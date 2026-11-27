use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, Url};
use uuid::Uuid;

use crate::state::{AppState, BrowserTab};

pub async fn open_tab_with_url(app: &AppHandle, state: &AppState, raw_url: &str) -> Result<(), String> {
    let target = if raw_url.trim().is_empty() {
        state.bridge.read().await.start_url()
    } else {
        normalize_url(raw_url)
    };
    let parsed: Url = target
        .parse()
        .map_err(|e| format!("Некорректный URL: {e}"))?;

    let is_start = parsed.path() == "/start" && parsed.host_str() == Some("127.0.0.1");
    let is_local = parsed.path().starts_with("/local-player/") && parsed.host_str() == Some("127.0.0.1");
    let title = if is_start {
        "Старт — DubCast".to_string()
    } else {
        title_from_url(&target)
    };

    let tab_id = format!("tab-{}", Uuid::new_v4().simple());
    let tab = BrowserTab {
        id: tab_id.clone(),
        title,
        url: parsed.to_string(),
        is_local_video: is_local,
        is_start_page: is_start,
    };

    {
        let mut tabs = state.tabs.write().await;
        tabs.push(tab);
        *state.active_tab_id.write().await = tab_id;
    }

    let snap = state.tabs_snapshot().await;
    let _ = app.emit("browser:tabs_updated", &snap);

    if let Some(wv) = app.get_webview("browser") {
        let _ = wv.navigate(parsed);
    }
    Ok(())
}

pub async fn switch_tab(app: &AppHandle, state: &AppState, tab_id: &str) -> Result<(), String> {
    let url_str = {
        let tabs = state.tabs.read().await;
        tabs.iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.url.clone())
            .ok_or_else(|| "Вкладка не найдена".to_string())?
    };
    *state.active_tab_id.write().await = tab_id.to_string();
    let snap = state.tabs_snapshot().await;
    let _ = app.emit("browser:tabs_updated", &snap);

    if let Ok(parsed) = url_str.parse::<Url>() {
        if let Some(wv) = app.get_webview("browser") {
            let _ = wv.navigate(parsed);
        }
    }
    Ok(())
}

pub async fn close_tab(app: &AppHandle, state: &AppState, tab_id: &str) -> Result<(), String> {
    let next_url: Option<String>;
    {
        let mut tabs = state.tabs.write().await;
        if tabs.len() <= 1 {
            // Reset last tab to start page instead of closing all tabs
            let start_url = state.bridge.read().await.start_url();
            if let Some(only) = tabs.first_mut() {
                only.title = "Старт — DubCast".to_string();
                only.url = start_url.clone();
                only.is_local_video = false;
                only.is_start_page = true;
                *state.active_tab_id.write().await = only.id.clone();
            }
            next_url = Some(start_url);
        } else {
            let pos = tabs.iter().position(|t| t.id == tab_id);
            tabs.retain(|t| t.id != tab_id);
            let active = state.active_tab_id.read().await.clone();
            if active == tab_id {
                let idx = pos.unwrap_or(0).min(tabs.len().saturating_sub(1));
                let next = &tabs[idx];
                *state.active_tab_id.write().await = next.id.clone();
                next_url = Some(next.url.clone());
            } else {
                next_url = None;
            }
        }
    }
    state.history_back.write().await.remove(tab_id);
    state.history_forward.write().await.remove(tab_id);

    let snap = state.tabs_snapshot().await;
    let _ = app.emit("browser:tabs_updated", &snap);

    if let Some(url_str) = next_url {
        if let Ok(parsed) = url_str.parse::<Url>() {
            if let Some(wv) = app.get_webview("browser") {
                let _ = wv.navigate(parsed);
            }
        }
    }
    Ok(())
}

pub async fn go_back(app: &AppHandle, state: &AppState) {
    let active_id = state.active_tab_id.read().await.clone();
    let current = state.current_tab_url().await;
    let prev = {
        let mut back = state.history_back.write().await;
        back.get_mut(&active_id).and_then(|v| v.pop())
    };
    if let Some(prev_url) = prev {
        if !current.is_empty() {
            state
                .history_forward
                .write()
                .await
                .entry(active_id.clone())
                .or_default()
                .push(current);
        }
        update_active_tab_meta(state, &prev_url).await;
        let _ = app.emit("browser:tabs_updated", &state.tabs_snapshot().await);
        if let Ok(parsed) = prev_url.parse::<Url>() {
            if let Some(wv) = app.get_webview("browser") {
                let _ = wv.navigate(parsed);
            }
        }
    }
}

pub async fn go_forward(app: &AppHandle, state: &AppState) {
    let active_id = state.active_tab_id.read().await.clone();
    let current = state.current_tab_url().await;
    let next = {
        let mut fwd = state.history_forward.write().await;
        fwd.get_mut(&active_id).and_then(|v| v.pop())
    };
    if let Some(next_url) = next {
        if !current.is_empty() {
            state
                .history_back
                .write()
                .await
                .entry(active_id.clone())
                .or_default()
                .push(current);
        }
        update_active_tab_meta(state, &next_url).await;
        let _ = app.emit("browser:tabs_updated", &state.tabs_snapshot().await);
        if let Ok(parsed) = next_url.parse::<Url>() {
            if let Some(wv) = app.get_webview("browser") {
                let _ = wv.navigate(parsed);
            }
        }
    }
}

pub fn reload_browser(app: &AppHandle) {
    if let Some(wv) = app.get_webview("browser") {
        let _ = wv.reload();
    }
}

pub async fn open_local_video_file(app: &AppHandle, state: &AppState, path_str: &str) -> Result<(), String> {
    let path = PathBuf::from(path_str);
    if !path.is_file() {
        return Err("Выбранный видеофайл не существует".to_string());
    }
    let id = Uuid::new_v4().simple().to_string();
    state.local_videos.write().await.insert(id.clone(), path);
    let url = state.bridge.read().await.local_player_url(&id);
    open_tab_with_url(app, state, &url).await
}

pub(super) async fn record_navigation(app: &AppHandle, state: &AppState, next_url: &str, explicit: bool) {
    let active_id = state.active_tab_id.read().await.clone();
    let prev_url = state.current_tab_url().await;
    if !prev_url.is_empty() && prev_url != next_url {
        let mut back = state.history_back.write().await;
        let stack = back.entry(active_id.clone()).or_default();
        if stack.last().map(String::as_str) != Some(prev_url.as_str()) {
            stack.push(prev_url);
        }
        if explicit {
            state.history_forward.write().await.remove(&active_id);
        }
    }
    update_active_tab_meta(state, next_url).await;
    let _ = app.emit("browser:tabs_updated", &state.tabs_snapshot().await);
}

async fn update_active_tab_meta(state: &AppState, url_str: &str) {
    let active_id = state.active_tab_id.read().await.clone();
    let is_start = url_str.contains("/start?token=") && url_str.contains("127.0.0.1");
    let is_local = url_str.contains("/local-player/") && url_str.contains("127.0.0.1");
    let title = if is_start {
        "Старт — DubCast".to_string()
    } else if is_local {
        "Локальное видео".to_string()
    } else {
        title_from_url(url_str)
    };
    let mut tabs = state.tabs.write().await;
    if let Some(tab) = tabs.iter_mut().find(|t| t.id == active_id) {
        tab.url = url_str.to_string();
        tab.title = title;
        tab.is_start_page = is_start;
        tab.is_local_video = is_local;
    }
}

pub(super) fn normalize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

fn title_from_url(url_str: &str) -> String {
    Url::parse(url_str)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "Вкладка".to_string())
}

