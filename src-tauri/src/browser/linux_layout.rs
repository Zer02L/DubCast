use tauri::{AppHandle, Rect};

#[cfg(target_os = "linux")]
mod imp {
    use std::sync::Once;

    use gtk::prelude::*;
    use tauri::{AppHandle, Manager, Rect, Size};

    const BODY_PANED_NAME: &str = "dubcast-body-paned";
    static CSS_INIT: Once = Once::new();

    fn rect_logical_size(rect: Rect) -> (i32, i32) {
        match rect.size {
            Size::Logical(s) => (s.width.round() as i32, s.height.round() as i32),
            Size::Physical(s) => (s.width as i32, s.height as i32),
        }
    }

    fn find_root_vbox(widget: &gtk::Widget) -> Option<gtk::Box> {
        widget
            .toplevel()?
            .dynamic_cast::<gtk::Bin>()
            .ok()?
            .child()?
            .dynamic_cast::<gtk::Box>()
            .ok()
    }

    fn install_paned_css() {
        CSS_INIT.call_once(|| {
            if let Some(screen) = gtk::gdk::Screen::default() {
                let provider = gtk::CssProvider::new();
                let css = b"
                    paned#dubcast-body-paned > separator {
                        min-width: 3px;
                        background-color: #232e3f;
                    }
                    paned#dubcast-body-paned > separator:hover {
                        background-color: #22d3ee;
                    }
                ";
                if provider.load_from_data(css).is_ok() {
                    gtk::StyleContext::add_provider_for_screen(
                        &screen,
                        &provider,
                        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                    );
                }
            }
        });
    }

    fn ensure_body_paned(root_vbox: &gtk::Box) -> gtk::Paned {
        for child in root_vbox.children() {
            if child.widget_name().as_str() == BODY_PANED_NAME {
                if let Ok(paned) = child.dynamic_cast::<gtk::Paned>() {
                    return paned;
                }
            }
        }

        install_paned_css();
        let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
        paned.set_widget_name(BODY_PANED_NAME);
        paned.set_wide_handle(false);
        paned.set_hexpand(true);
        paned.set_vexpand(true);
        root_vbox.pack_start(&paned, true, true, 0);
        paned.show();
        paned
    }

    pub(in super::super) fn apply_linux_layout(
        app: &AppHandle,
        topbar_r: Rect,
        browser_r: Rect,
        studio_r: Rect,
    ) {
        let topbar_h = rect_logical_size(topbar_r).1.max(32);
        let browser_w = rect_logical_size(browser_r).0.max(240);
        let studio_w = rect_logical_size(studio_r).0.max(56);
        // Reserve 3px for the GtkPaned separator so `studio` retains its target width.
        let divider_pos = (browser_w - 3).max(240);

        if let Some(wv) = app.get_webview("topbar") {
            let _ = wv.with_webview(move |pwv| {
                let widget: gtk::Widget = pwv.inner().upcast();
                let Some(root_vbox) = find_root_vbox(&widget) else {
                    return;
                };
                let mut changed = false;
                let had_paned = root_vbox
                    .children()
                    .iter()
                    .any(|c| c.widget_name().as_str() == BODY_PANED_NAME);
                if widget.parent().as_ref() != Some(root_vbox.upcast_ref::<gtk::Widget>()) {
                    if let Some(parent) = widget
                        .parent()
                        .and_then(|p| p.dynamic_cast::<gtk::Container>().ok())
                    {
                        parent.remove(&widget);
                    }
                    root_vbox.pack_start(&widget, false, true, 0);
                    changed = true;
                }
                let (expand, fill, pad, pack_type) = root_vbox.query_child_packing(&widget);
                if changed || expand || !fill || pad != 0 || pack_type != gtk::PackType::Start {
                    root_vbox.set_child_packing(&widget, false, true, 0, gtk::PackType::Start);
                    root_vbox.reorder_child(&widget, 0);
                    widget.set_vexpand(false);
                    widget.set_hexpand(true);
                    changed = true;
                }
                let (_, cur_h) = widget.size_request();
                if cur_h != topbar_h {
                    widget.set_size_request(-1, topbar_h);
                    changed = true;
                }

                let paned = ensure_body_paned(&root_vbox);
                if !had_paned || changed {
                    root_vbox.reorder_child(&paned, 1);
                    changed = true;
                }
                if !widget.is_visible() {
                    widget.show();
                    changed = true;
                }
                if changed {
                    root_vbox.queue_resize();
                }
            });
        }

        if let Some(wv) = app.get_webview("browser") {
            let _ = wv.with_webview(move |pwv| {
                let widget: gtk::Widget = pwv.inner().upcast();
                let Some(root_vbox) = find_root_vbox(&widget) else {
                    return;
                };
                let paned = ensure_body_paned(&root_vbox);
                let reparented =
                    widget.parent().as_ref() != Some(paned.upcast_ref::<gtk::Widget>());
                if reparented {
                    if let Some(parent) = widget
                        .parent()
                        .and_then(|p| p.dynamic_cast::<gtk::Container>().ok())
                    {
                        parent.remove(&widget);
                    }
                    paned.pack1(&widget, true, true);
                    widget.set_size_request(240, -1);
                    widget.set_hexpand(true);
                    widget.set_vexpand(true);
                }
                if !widget.is_visible() {
                    widget.show();
                }
                if reparented || paned.position() != divider_pos {
                    paned.set_position(divider_pos);
                    paned.queue_resize();
                }
            });
        }

        if let Some(wv) = app.get_webview("studio") {
            let _ = wv.with_webview(move |pwv| {
                let widget: gtk::Widget = pwv.inner().upcast();
                let Some(root_vbox) = find_root_vbox(&widget) else {
                    return;
                };
                let paned = ensure_body_paned(&root_vbox);
                let reparented =
                    widget.parent().as_ref() != Some(paned.upcast_ref::<gtk::Widget>());
                if reparented {
                    if let Some(parent) = widget
                        .parent()
                        .and_then(|p| p.dynamic_cast::<gtk::Container>().ok())
                    {
                        parent.remove(&widget);
                    }
                    paned.pack2(&widget, false, true);
                    widget.set_hexpand(true);
                    widget.set_vexpand(true);
                }
                let target_w = 56.min(studio_w);
                let (cur_w, _) = widget.size_request();
                if reparented || cur_w != target_w {
                    widget.set_size_request(target_w, -1);
                }
                if !widget.is_visible() {
                    widget.show();
                }
                if reparented || paned.position() != divider_pos {
                    paned.set_position(divider_pos);
                    paned.queue_resize();
                }
            });
        }
    }
}

#[cfg(target_os = "linux")]
pub(super) fn apply_linux_layout(app: &AppHandle, topbar_r: Rect, browser_r: Rect, studio_r: Rect) {
    imp::apply_linux_layout(app, topbar_r, browser_r, studio_r);
}

#[cfg(not(target_os = "linux"))]
pub(super) fn apply_linux_layout(
    _app: &AppHandle,
    _topbar_r: Rect,
    _browser_r: Rect,
    _studio_r: Rect,
) {
}
