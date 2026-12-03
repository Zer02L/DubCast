use tauri::Webview;

use crate::state::cache_dir;

#[cfg(target_os = "linux")]
pub(super) fn apply_webkit_content_filter(webview: &Webview, json_rules: &str) {
    let rules_owned = json_rules.to_string();
    let filter_dir = cache_dir().join("webkit-filters");
    let _ = std::fs::create_dir_all(&filter_dir);
    let store_path = filter_dir.to_string_lossy().to_string();

    let _ = webview.with_webview(move |platform_wv| {
        use glib::translate::ToGlibPtr;
        use std::ffi::CString;
        use webkit2gtk::{UserContentManager, UserContentManagerExt, WebViewExt};

        let wk_view = platform_wv.inner();
        let Some(ucm) = wk_view.user_content_manager() else {
            return;
        };

        if rules_owned.trim() == "[]" {
            ucm.remove_all_filters();
            return;
        }

        let Ok(c_path) = CString::new(store_path) else {
            return;
        };
        let Ok(c_id) = CString::new("dubcast-adblock") else {
            return;
        };

        struct FilterApplyCtx {
            manager: UserContentManager,
            store: *mut webkit2gtk_sys::WebKitUserContentFilterStore,
            _bytes: glib::Bytes,
        }

        unsafe extern "C" fn on_filter_saved(
            _source: *mut glib::gobject_ffi::GObject,
            res: *mut gio::ffi::GAsyncResult,
            user_data: glib::ffi::gpointer,
        ) {
            if user_data.is_null() {
                return;
            }
            let ctx = Box::from_raw(user_data as *mut FilterApplyCtx);
            let mut err: *mut glib::ffi::GError = std::ptr::null_mut();
            let filter = webkit2gtk_sys::webkit_user_content_filter_store_save_finish(
                ctx.store,
                res,
                &mut err,
            );
            if !filter.is_null() {
                ctx.manager.remove_all_filters();
                webkit2gtk_sys::webkit_user_content_manager_add_filter(
                    ctx.manager.to_glib_none().0,
                    filter,
                );
                webkit2gtk_sys::webkit_user_content_filter_unref(filter);
            } else if !err.is_null() {
                let msg = std::ffi::CStr::from_ptr((*err).message)
                    .to_string_lossy()
                    .to_string();
                eprintln!("[dubcast-webkit-filter] compile error: {msg}");
                glib::ffi::g_error_free(err);
            }
            glib::gobject_ffi::g_object_unref(ctx.store as *mut glib::gobject_ffi::GObject);
        }

        unsafe {
            let store = webkit2gtk_sys::webkit_user_content_filter_store_new(c_path.as_ptr());
            if store.is_null() {
                return;
            }
            let bytes = glib::Bytes::from_owned(rules_owned.into_bytes());
            let bytes_ptr = bytes.to_glib_none().0;
            let ctx = Box::new(FilterApplyCtx {
                manager: ucm,
                store,
                _bytes: bytes,
            });
            let ctx_ptr = Box::into_raw(ctx) as glib::ffi::gpointer;

            webkit2gtk_sys::webkit_user_content_filter_store_save(
                store,
                c_id.as_ptr(),
                bytes_ptr,
                std::ptr::null_mut(),
                Some(on_filter_saved),
                ctx_ptr,
            );
        }
    });
}

#[cfg(not(target_os = "linux"))]
pub(super) fn apply_webkit_content_filter(_webview: &Webview, _json_rules: &str) {}

#[cfg(target_os = "linux")]
fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(target_os = "linux")]
pub(super) fn install_web_process_recovery(webview: &Webview) {
    let _ = webview.with_webview(|platform_wv| {
        use std::cell::RefCell;
        use std::collections::HashMap;
        use std::time::{Duration, Instant};

        use glib::object::ObjectExt;
        use webkit2gtk::{WebProcessTerminationReason, WebViewExt};

        let wk_view = platform_wv.inner();
        // Count crashes per page: a global 30s window let pages that crash
        // more slowly reload forever, while counting every page together could
        // trip the guard on unrelated tabs.
        let crash_counts: RefCell<HashMap<String, (Instant, usize)>> = RefCell::new(HashMap::new());

        wk_view.connect_web_process_terminated(move |wv, reason| {
            if matches!(reason, WebProcessTerminationReason::TerminatedByApi) {
                return;
            }
            eprintln!("[dubcast-browser] WebKitWebProcess terminated: {reason:?}");

            let now = Instant::now();
            let last_uri = wv.uri().map(|u| u.to_string()).unwrap_or_default();
            let recent_crashes = {
                let mut counts = crash_counts.borrow_mut();
                counts.retain(|_, (first, _)| now.duration_since(*first) <= Duration::from_secs(300));
                let entry = counts.entry(last_uri.clone()).or_insert((now, 0));
                entry.1 += 1;
                entry.1
            };

            let weak = wv.downgrade();

            glib::idle_add_local_once(move || {
                let Some(view) = weak.upgrade() else {
                    return;
                };
                if recent_crashes <= 2 {
                    view.reload();
                    return;
                }

                let safe_href = if last_uri.starts_with("http://") || last_uri.starts_with("https://") {
                    escape_html(&last_uri)
                } else {
                    String::new()
                };
                let url_block = if safe_href.is_empty() {
                    String::new()
                } else {
                    format!(r#"<p class="url">{safe_href}</p>"#)
                };
                let action_html = if safe_href.is_empty() {
                    r#"<button class="btn" type="button" onclick="window.history.back()">Назад</button>"#
                        .to_string()
                } else {
                    format!(r#"<a class="btn" href="{safe_href}">Повторить загрузку</a>"#)
                };

                let fallback_html = format!(
                    r#"<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>Сбой вкладки — DubCast</title>
<style>
  :root {{ color-scheme: dark; }}
  body {{
    margin: 0;
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #0b0f14;
    color: #e6edf5;
    font-family: Inter, system-ui, -apple-system, sans-serif;
    padding: 24px;
  }}
  .card {{
    max-width: 480px;
    width: 100%;
    background: #121821;
    border: 1px solid #263142;
    border-radius: 8px;
    padding: 22px 24px;
  }}
  h1 {{ margin: 0 0 8px; font-size: 17px; color: #f87171; }}
  p {{ margin: 0 0 12px; font-size: 13px; line-height: 1.5; color: #8b9bb0; }}
  .url {{
    font-family: ui-monospace, monospace;
    font-size: 12px;
    color: #e6edf5;
    background: #0b0f14;
    border: 1px solid #263142;
    border-radius: 6px;
    padding: 8px 10px;
    word-break: break-all;
  }}
  .btn {{
    display: inline-block;
    margin-top: 6px;
    background: #22d3ee;
    color: #071018;
    border: 0;
    border-radius: 6px;
    padding: 8px 14px;
    font-size: 13px;
    font-weight: 600;
    text-decoration: none;
    cursor: pointer;
  }}
</style>
</head>
<body>
  <div class="card">
    <h1>Процесс браузера аварийно завершился несколько раз подряд</h1>
    <p>Чтобы избежать бесконечной перезагрузки, страница остановлена. Откройте её заново или выберите другой сайт в адресной строке.</p>
    {url_block}
    {action_html}
  </div>
</body>
</html>"#
                );
                view.load_html(&fallback_html, None);
            });
        });
    });
}

#[cfg(not(target_os = "linux"))]
pub(super) fn install_web_process_recovery(_webview: &Webview) {}
