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
