mod linux_layout;
mod tabs;
mod webkit_filter;

pub use self::tabs::{
    close_tab, go_back, go_forward, open_local_video_file, open_tab_with_url, reload_browser,
    switch_tab,
};

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::webview::{NewWindowResponse, WebviewBuilder};
use tauri::window::WindowBuilder;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, Url, WebviewUrl, WindowEvent};
use crate::state::{AppState, LayoutMode};
use self::tabs::{normalize_url, record_navigation};
use self::webkit_filter::{apply_webkit_content_filter, install_web_process_recovery};

pub const TOPBAR_HEIGHT: f64 = 68.0;

pub fn compute_bounds(layout: LayoutMode, width: f64, height: f64) -> (Rect, Rect, Rect) {
    let w = width.max(640.0);
    let h = height.max(400.0);
    let body_h = (h - TOPBAR_HEIGHT).max(200.0);

    let studio_w = match layout {
        LayoutMode::Split => 430.0_f64.min((w - 320.0).max(240.0)),
        LayoutMode::Theater => 56.0,
        LayoutMode::Wide => (w * 0.60).clamp(520.0, (w - 320.0).max(520.0)),
    };
    let browser_w = (w - studio_w).max(320.0);

    let topbar = Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(w, TOPBAR_HEIGHT).into(),
    };
    let browser = Rect {
        position: LogicalPosition::new(0.0, TOPBAR_HEIGHT).into(),
        size: LogicalSize::new(browser_w, body_h).into(),
    };
    let studio = Rect {
        position: LogicalPosition::new(browser_w, TOPBAR_HEIGHT).into(),
        size: LogicalSize::new(studio_w, body_h).into(),
    };
    (topbar, browser, studio)
}

pub fn setup_browser_window(app: &AppHandle, state: Arc<AppState>) -> Result<(), String> {
    let init_w = 1440.0;
    let init_h = 860.0;
    let layout = state
        .layout_mode
        .try_read()
        .map(|l| *l)
        .unwrap_or(LayoutMode::Split);
    let (topbar_rect, browser_rect, studio_rect) = compute_bounds(layout, init_w, init_h);

    let window = WindowBuilder::new(app, "main")
        .title("DubCast — Браузер для озвучки аниме")
        .inner_size(init_w, init_h)
        .min_inner_size(980.0, 620.0)
        .resizable(true)
        .build()
        .map_err(|e| format!("failed to build main window: {e}"))?;

    window
        .add_child(
            WebviewBuilder::new("topbar", WebviewUrl::App("index.html?view=topbar".into())),
            topbar_rect.position,
            topbar_rect.size,
        )
        .map_err(|e| format!("failed to add topbar webview: {e}"))?;

    window
        .add_child(
            WebviewBuilder::new("studio", WebviewUrl::App("index.html?view=studio".into())),
            studio_rect.position,
            studio_rect.size,
        )
        .map_err(|e| format!("failed to add studio webview: {e}"))?;

    linux_layout::apply_linux_layout(app, topbar_rect, browser_rect, studio_rect);

    let app_resize = app.clone();
    let state_resize = Arc::clone(&state);
    let resize_seq = Arc::new(AtomicU64::new(0));
    window.on_window_event(move |event| {
        if let WindowEvent::Resized(_) = event {
            let seq = resize_seq.fetch_add(1, Ordering::Relaxed) + 1;
            let seq_ref = Arc::clone(&resize_seq);
            let app_c = app_resize.clone();
            let state_c = Arc::clone(&state_resize);
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(32)).await;
                if seq_ref.load(Ordering::Relaxed) == seq {
                    apply_layout(&app_c, &state_c).await;
                }
            });
        }
    });

    // Stagger browser webview creation slightly after GTK realizes the parent window
    let app_spawn = app.clone();
    let state_spawn = Arc::clone(&state);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(160)).await;
        let start_url = state_spawn.bridge.read().await.start_url();
        let bridge_info = state_spawn.bridge.read().await.clone();
        let injected_js = state_spawn
            .adblock
            .read()
            .await
            .build_injected_script(&bridge_info);
        let webkit_json = state_spawn
            .adblock
            .read()
            .await
            .build_webkit_content_blocker_json();

        let app_main = app_spawn.clone();
        let state_main = Arc::clone(&state_spawn);
        let _ = app_spawn.run_on_main_thread(move || {
            if let Err(err) = create_browser_webview(
                &app_main,
                state_main,
                &start_url,
                &injected_js,
                &webkit_json,
            ) {
                eprintln!("[dubcast-browser] create_browser_webview error: {err}");
            }
        });
    });

    Ok(())
}

fn create_browser_webview(
    app: &AppHandle,
    state: Arc<AppState>,
    start_url: &str,
    injected_js: &str,
    webkit_json: &str,
) -> Result<(), String> {
    let Some(window) = app.get_window("main") else {
        return Err("main window missing".to_string());
    };
    let parsed_url: Url = start_url
        .parse()
        .map_err(|e| format!("invalid start url: {e}"))?;

    let scale = window.scale_factor().unwrap_or(1.0);
    let phys = window
        .inner_size()
        .map_err(|e| format!("inner_size failed: {e}"))?;
    let layout = state
        .layout_mode
        .try_read()
        .map(|l| *l)
        .unwrap_or(LayoutMode::Split);
    let (topbar_rect, browser_rect, studio_rect) =
        compute_bounds(layout, phys.width as f64 / scale, phys.height as f64 / scale);

    let app_nav = app.clone();
    let state_nav = Arc::clone(&state);

    let app_win = app.clone();
    let state_win = Arc::clone(&state);

    let builder = WebviewBuilder::new("browser", WebviewUrl::External(parsed_url))
        .initialization_script(injected_js)
        .on_navigation(move |url| {
            let url_str = url.to_string();
            let source_url = state_nav
                .tabs
                .try_read()
                .ok()
                .and_then(|tabs| {
                    let active = state_nav.active_tab_id.try_read().ok()?.clone();
                    tabs.iter().find(|t| t.id == active).map(|t| t.url.clone())
                })
                .unwrap_or_default();

            if let Ok(mut adblock) = state_nav.adblock.try_write() {
                if let Some(ev) = adblock.check_url(&url_str, &source_url, "document", false) {
                    let _ = app_nav.emit("adblock:event", &ev);
                    let _ = app_nav.emit("adblock:snapshot", &adblock.snapshot());
                    return false;
                }
            }

            let app_u = app_nav.clone();
            let state_u = Arc::clone(&state_nav);
            let url_owned = url_str.clone();
            tauri::async_runtime::spawn(async move {
                record_navigation(&app_u, &state_u, &url_owned, false).await;
            });
            true
        })
        .on_new_window(move |url, _features| {
            let url_str = url.to_string();
            let source_url = state_win
                .tabs
                .try_read()
                .ok()
                .and_then(|tabs| {
                    let active = state_win.active_tab_id.try_read().ok()?.clone();
                    tabs.iter().find(|t| t.id == active).map(|t| t.url.clone())
                })
                .unwrap_or_default();

            let blocked_ev = state_win
                .adblock
                .try_write()
                .ok()
                .and_then(|mut ab| ab.check_url(&url_str, &source_url, "document", true));

            if let Some(ev) = blocked_ev {
                let _ = app_win.emit("adblock:event", &ev);
                if let Ok(ab) = state_win.adblock.try_read() {
                    let _ = app_win.emit("adblock:snapshot", &ab.snapshot());
                }
                return NewWindowResponse::Deny;
            }

            // Open allowed links in a new DubCast tab instead of spawning external popups
            let app_t = app_win.clone();
            let state_t = Arc::clone(&state_win);
            let url_owned = url_str;
            tauri::async_runtime::spawn(async move {
                let _ = open_tab_with_url(&app_t, &state_t, &url_owned).await;
            });
            NewWindowResponse::Deny
        });

    let webview = window
        .add_child(builder, browser_rect.position, browser_rect.size)
        .map_err(|e| format!("failed to add browser child webview: {e}"))?;

    apply_webkit_content_filter(&webview, webkit_json);
    install_web_process_recovery(&webview);
    linux_layout::apply_linux_layout(app, topbar_rect, browser_rect, studio_rect);
    Ok(())
}

pub async fn apply_layout(app: &AppHandle, state: &AppState) {
    let Some(window) = app.get_window("main") else {
        return;
    };
    let Ok(phys) = window.inner_size() else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let layout = *state.layout_mode.read().await;
    let (topbar_r, browser_r, studio_r) =
        compute_bounds(layout, phys.width as f64 / scale, phys.height as f64 / scale);

    #[cfg(target_os = "linux")]
    {
        linux_layout::apply_linux_layout(app, topbar_r, browser_r, studio_r);
    }

    #[cfg(not(target_os = "linux"))]
    {
        let app_c = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(wv) = app_c.get_webview("topbar") {
                let _ = wv.set_bounds(topbar_r);
            }
            if let Some(wv) = app_c.get_webview("browser") {
                let _ = wv.set_bounds(browser_r);
            }
            if let Some(wv) = app_c.get_webview("studio") {
                let _ = wv.set_bounds(studio_r);
            }
        });
    }
}

pub async fn sync_adblock_to_browser(app: &AppHandle, state: &AppState) {
    let (cfg_json, webkit_json) = {
        let ab = state.adblock.read().await;
        let cfg = serde_json::json!({
            "enabled": ab.config.enabled,
            "popups": ab.config.popups,
            "banners": ab.config.banners,
            "videoAds": ab.config.video_ads,
            "ruAnimeAds": ab.config.ru_anime_ads,
            "domains": ab.active_domain_substrings(),
            "whitelist": ab.config.whitelist_domains,
        })
        .to_string();
        (cfg, ab.build_webkit_content_blocker_json())
    };

    if let Some(wv) = app.get_webview("browser") {
        let js = format!(
            "if (window.__dubcastSetAdblockConfig) window.__dubcastSetAdblockConfig({cfg_json});"
        );
        let _ = wv.eval(&js);
        apply_webkit_content_filter(&wv, &webkit_json);
    }
}

pub fn eval_video_control(app: &AppHandle, action: &str, value: Option<f64>) {
    if let Some(wv) = app.get_webview("browser") {
        let action_json = serde_json::to_string(action).unwrap_or_else(|_| "\"toggle\"".into());
        let val_js = value
            .map(|v| format!("{v:.4}"))
            .unwrap_or_else(|| "null".to_string());
        let js = format!(
            "if (window.__dubcastVideo) window.__dubcastVideo.control({action_json}, {val_js});"
        );
        let _ = wv.eval(&js);
    }
}

pub async fn navigate_browser_to(app: &AppHandle, state: &AppState, raw_url: &str) -> Result<(), String> {
    let normalized = if raw_url.trim() == "dubcast://start" {
        state.bridge.read().await.start_url()
    } else {
        normalize_url(raw_url)
    };
    let parsed: Url = normalized
        .parse()
        .map_err(|e| format!("Некорректный URL '{normalized}': {e}"))?;

    record_navigation(app, state, parsed.as_str(), true).await;

    if let Some(wv) = app.get_webview("browser") {
        wv.navigate(parsed)
            .map_err(|e| format!("Ошибка перехода: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{compute_bounds, TOPBAR_HEIGHT};
    use crate::state::LayoutMode;
    use tauri::{Position, Size};

    fn unpack_rect(r: tauri::Rect) -> (f64, f64, f64, f64) {
        let (x, y) = match r.position {
            Position::Logical(p) => (p.x, p.y),
            Position::Physical(p) => (p.x as f64, p.y as f64),
        };
        let (w, h) = match r.size {
            Size::Logical(s) => (s.width, s.height),
            Size::Physical(s) => (s.width as f64, s.height as f64),
        };
        (x, y, w, h)
    }

    #[test]
    fn compute_bounds_layouts_are_non_overlapping_and_use_68px_topbar() {
        assert_eq!(TOPBAR_HEIGHT, 68.0);

        for mode in [LayoutMode::Split, LayoutMode::Theater, LayoutMode::Wide] {
            let (tb, br, st) = compute_bounds(mode, 1440.0, 860.0);
            let (tx, ty, tw, th) = unpack_rect(tb);
            let (bx, by, bw, bh) = unpack_rect(br);
            let (sx, sy, sw, sh) = unpack_rect(st);

            assert_eq!((tx, ty, tw, th), (0.0, 0.0, 1440.0, 68.0));
            assert_eq!(bx, 0.0);
            assert_eq!(by, 68.0);
            assert_eq!(sy, 68.0);
            assert_eq!(bh, 860.0 - 68.0);
            assert_eq!(sh, 860.0 - 68.0);
            assert_eq!(sx, bw);
            assert_eq!(bw + sw, 1440.0);

            match mode {
                LayoutMode::Split => assert_eq!(sw, 430.0),
                LayoutMode::Theater => assert_eq!(sw, 56.0),
                LayoutMode::Wide => assert!((sw - 864.0).abs() < f64::EPSILON),
            }
        }
    }
}

