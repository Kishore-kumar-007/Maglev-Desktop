#[path = "sites.rs"]
mod sites;
use tauri::Manager;
// Remote pages are raw GTK widgets. Never attach Wry, Tauri scripts or a message handler.
use super::web;
use gtk::{prelude::*, Button, Label, Notebook, Orientation::*, Window};
use std::{cell::RefCell, rc::Rc};
use tauri::{Emitter, WebviewWindow};
use webkit2gtk::SettingsExt;
use webkit2gtk::*;

fn button(row: &gtk::Box, name: &str, click: impl Fn() + 'static) -> Button {
    let b = Button::with_label(name);
    b.connect_clicked(move |_| click());
    row.pack_start(&b, false, false, 0);
    b
}

pub(super) fn open(host: WebviewWindow) -> Result<(), String> {
    thread_local! {static ACTIVE: RefCell<glib::WeakRef<Window>> = RefCell::new(glib::WeakRef::new());}
    if let Some(win) = ACTIVE.with(|a| a.borrow().upgrade()) {
        win.present();
        return Ok(());
    }
    let parent = host.gtk_window().map_err(|_| "No application window")?;
    if std::env::var_os("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUSLY").is_some() {
        return Err("Browser requires WebKit sandboxing".into());
    }
    let context = WebContext::new_ephemeral();
    context.set_sandbox_enabled(true);
    if !context.is_ephemeral() || !context.is_sandbox_enabled() {
        return Err("Isolated browsing unavailable".into());
    }
    context.connect_download_started(|_, d| d.cancel());
    let win = Window::new(gtk::WindowType::Toplevel);
    ACTIVE.with(|a| a.borrow_mut().set(Some(&win)));
    win.set_transient_for(Some(&parent));
    win.set_destroy_with_parent(true);
    win.set_modal(true);
    win.set_title("Maglev Desktop · Browser");
    let (w, h) = parent.size();
    win.set_default_size(w, h);
    let root = gtk::Box::new(Vertical, 2);
    let top = gtk::Box::new(Horizontal, 4);
    let tabs = Notebook::new();
    tabs.set_scrollable(true);
    root.pack_start(&top, false, false, 0);
    root.pack_start(&tabs, true, true, 0);
    win.add(&root);
    let weak = win.downgrade();
    button(&top, "Return to Maglev", move || {
        if let Some(w) = weak.upgrade() {
            w.close();
        }
    });
    let weak = win.downgrade();
    let pages = tabs.clone();
    let sites = host
        .path()
        .app_config_dir()
        .ok()
        .and_then(|p| sites::Sites::load(p.join("sites.json")));
    let add = button(&top, "+ New tab", move || {
        if pages.n_pages() < 3 {
            if let Some(w) = weak.upgrade() {
                tab(&pages, &context, &w, host.clone(), sites.as_ref());
            }
        }
    });
    let pages = tabs.clone();
    let weak = win.downgrade();
    let close = button(&top, "Close tab", move || {
        if pages.n_pages() > 1 {
            pages.remove_page(None);
        } else if let Some(w) = weak.upgrade() {
            w.close();
        }
    });
    let b = add.downgrade();
    tabs.connect_page_added(move |t, _, _| {
        if let Some(b) = b.upgrade() {
            b.set_sensitive(t.n_pages() < 3)
        }
    });
    let b = add.downgrade();
    tabs.connect_page_removed(move |_, _, _| {
        if let Some(b) = b.upgrade() {
            b.set_sensitive(true)
        }
    });
    top.add(&Label::new(Some(
        "Temporary session · Returning closes all tabs",
    )));
    let pages = tabs.downgrade();
    let new = add.downgrade();
    let remove = close.downgrade();
    win.connect_key_press_event(move |_, e| {
        if e.state().contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            use gtk::gdk::keys::constants as keys;
            match e.keyval() {
                keys::t => {
                    if let Some(b) = new.upgrade() {
                        b.emit_clicked()
                    }
                }
                keys::w => {
                    if let Some(b) = remove.upgrade() {
                        b.emit_clicked()
                    }
                }
                keys::Tab => {
                    if let Some(p) = pages.upgrade() {
                        p.set_current_page(Some((p.current_page().unwrap_or(0) + 1) % p.n_pages()))
                    }
                }
                _ => return glib::Propagation::Proceed,
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.show_all();
    add.emit_clicked();
    win.present();
    Ok(())
}

fn tab(
    tabs: &Notebook,
    context: &WebContext,
    window: &Window,
    host: WebviewWindow,
    sites: Option<&Rc<sites::Sites>>,
) {
    let page = gtk::Box::new(Vertical, 2);
    let bar = gtk::Box::new(Horizontal, 3);
    let addr = gtk::Entry::new();
    addr.set_placeholder_text(Some("Enter an HTTP or HTTPS address"));
    addr.set_max_length(8192);
    let view = WebView::with_context(context);
    let settings = WebViewExt::settings(&view).unwrap();
    settings.set_javascript_can_access_clipboard(false);
    settings.set_javascript_can_open_windows_automatically(false);
    settings.set_enable_developer_extras(false);
    settings.set_enable_fullscreen(false);
    settings.set_allow_file_access_from_file_urls(false);
    settings.set_allow_universal_access_from_file_urls(false);
    settings.set_enable_media_stream(false);
    settings.set_enable_webrtc(false);
    view.connect_create(|_, _| None);
    view.connect_context_menu(|_, _, _, _| true);
    view.connect_authenticate(|_, r| {
        r.cancel();
        true
    });
    view.connect_permission_request(|_, p| {
        p.deny();
        true
    });
    view.connect_run_file_chooser(|_, c| {
        c.cancel();
        true
    });
    view.connect_script_dialog(|_, _| true);
    view.drag_dest_unset();

    let status = Label::new(None);
    let origin = Label::new(None);
    origin.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let title = Label::new(Some("New tab"));
    title.set_width_chars(21);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let v = view.clone();
    let back = button(&bar, "Back", move || v.go_back());
    let v = view.clone();
    let forward = button(&bar, "Forward", move || v.go_forward());
    back.set_sensitive(false);
    forward.set_sensitive(false);
    let v = view.clone();
    button(&bar, "Reload", move || v.reload());
    let v = view.clone();
    button(&bar, "Stop", move || v.stop_loading());
    bar.pack_start(&addr, true, true, 0);
    let v = view.downgrade();
    let s = status.clone();
    addr.connect_activate(move |entry| {
        let raw = entry.text();
        let raw = raw.trim();
        let text = if raw.contains("://") {
            raw.to_string()
        } else {
            format!("https://{raw}")
        };
        if let (Some(v), Some(u)) = (v.upgrade(), web(&text)) {
            s.set_text("");
            v.load_uri(u.as_str());
            v.grab_focus();
        } else {
            s.set_text("Enter a valid web address without credentials")
        }
    });
    let a = addr.clone();
    button(&bar, "Go", move || a.emit_activate());
    let w = window.downgrade();
    let v = view.clone();
    let s = status.clone();
    button(&bar, "External", move || {
        if let Some(url) = v.uri().and_then(|x| web(&x)) {
            if gtk::show_uri_on_window(w.upgrade().as_ref(), url.as_str(), 0).is_err() {
                s.set_text("Could not open external browser")
            }
        }
    });

    let library = sites.map(|s| s.attach(&bar, window, &view, &status).downgrade());
    if library.is_none() {
        status.set_text("Site library unavailable")
    }
    let review = gtk::Box::new(Horizontal, 4);
    let pending = Rc::new(RefCell::new(None::<String>));
    let candidate = Label::new(None);
    candidate.set_ellipsize(gtk::pango::EllipsizeMode::End);
    review.pack_start(&candidate, true, true, 4);
    let w = window.downgrade();
    let p = pending.clone();
    let s = status.clone();
    button(&review, "Review in Maglev", move || {
        if let Some(url) = p.borrow().as_ref() {
            if host.emit_to("main", "browser-candidate", url).is_ok() {
                if let Some(window) = w.upgrade() {
                    window.close();
                }
            } else {
                s.set_text("Handoff failed")
            }
        }
    });
    let r = review.downgrade();
    let notice = status.clone();
    let p = pending.clone();
    button(&review, "Dismiss", move || {
        p.take();
        notice.set_text("");
        if let Some(row) = r.upgrade() {
            row.hide()
        }
    });
    let prompt = review.clone();
    let offer = Rc::new(move |url: String| {
        if pending.borrow().is_some() {
            return;
        }
        let target = if let Some(u) = web(&url) {
            u.origin().ascii_serialization()
        } else if url.starts_with("magnet:?")
            && url.len() <= 8192
            && !url.chars().any(char::is_control)
        {
            "Magnet link".into()
        } else {
            return;
        };
        candidate.set_text(&format!(
            "{target} · URL only, no cookies · Review closes all tabs"
        ));
        pending.replace(Some(url));
        review.show_all();
    });
    let v = view.clone();
    let send = offer.clone();
    button(&bar, "LinkGrabber", move || {
        if let Some(url) = v.uri() {
            send(url.to_string())
        }
    });

    let s = status.clone();
    view.connect_decide_policy(move |_, d, kind| {
        if kind != PolicyDecisionType::NewWindowAction {
            if let Some(n) = d.downcast_ref::<NavigationPolicyDecision>() {
                if let Some(uri) = n
                    .navigation_action()
                    .and_then(|a| a.request())
                    .and_then(|r| r.uri())
                {
                    if web(&uri).is_some() {
                        return false;
                    }
                    if uri.starts_with("magnet:?") && crate::Desktop::magnet_hash(&uri).is_ok() {
                        offer(uri.to_string())
                    } else {
                        s.set_text("Unsupported address or protocol")
                    }
                }
            } else if let Some(r) = d.downcast_ref::<ResponsePolicyDecision>() {
                if let (Some(req), Some(res)) = (r.request(), r.response()) {
                    if let Some(url) = req.uri().and_then(|u| web(&u)) {
                        let attachment = res
                            .http_headers()
                            .and_then(|h| h.one("Content-Disposition"))
                            .is_some_and(|h| {
                                h.trim_start()
                                    .to_ascii_lowercase()
                                    .starts_with("attachment")
                            });
                        if !attachment
                            && r.is_mime_type_supported()
                            && !url.path().to_ascii_lowercase().ends_with(".torrent")
                        {
                            return false;
                        }
                        if req.http_method().as_deref() == Some("GET")
                            && r.is_main_frame_main_resource()
                        {
                            offer(url.to_string())
                        } else {
                            s.set_text("Cannot transfer embedded or POST downloads")
                        }
                    }
                }
            }
        }
        d.ignore();
        true
    });
    let a = addr.clone();
    let o = origin.clone();
    view.connect_uri_notify(move |v| {
        if let Some(u) = v.uri().and_then(|x| web(&x)) {
            a.set_text(u.as_str());
            o.set_text(&u.origin().ascii_serialization());
        }
    });
    let l = title.clone();
    view.connect_title_notify(move |v| {
        let text: String = v
            .title()
            .unwrap_or_default()
            .chars()
            .filter(|c| {
                !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            .take(60)
            .collect();
        l.set_text(&format!("Web · {text}"));
    });
    let s = status.clone();
    let b = back.downgrade();
    let f = forward.downgrade();
    view.connect_load_changed(move |v, event| {
        if let Some(b) = b.upgrade() {
            b.set_sensitive(v.can_go_back())
        }
        if let Some(f) = f.upgrade() {
            f.set_sensitive(v.can_go_forward())
        }
        if event == LoadEvent::Started {
            s.set_text("Loading…")
        }
        if event == LoadEvent::Finished && s.text() == "Loading…" {
            s.set_text("")
        }
    });
    let s = status.clone();
    let offered = prompt.downgrade();
    view.connect_load_failed(move |_, _, _, _| {
        if offered.upgrade().is_some_and(|p| p.is_visible()) {
            s.set_text("Awaiting review")
        } else if s.text() == "Loading…" || s.text().is_empty() {
            s.set_text("Navigation stopped or failed");
        }
        true
    });
    let foot = gtk::Box::new(Horizontal, 8);
    foot.add(&origin);
    foot.add(&status);
    page.pack_start(&bar, false, false, 0);
    // The offer closure owns the review widget.
    page.pack_start(&prompt, false, false, 0);
    page.pack_start(&view, true, true, 0);
    page.pack_start(&foot, false, false, 0);
    page.show_all();
    prompt.hide();
    title.show();
    let index = tabs.append_page(&page, Some(&title));
    tabs.set_current_page(Some(index));
    // Disconnect each tab's accelerator when removed. Only the mapped page may handle keys.
    let a = addr.downgrade();
    let v = view.downgrade();
    let key = window.connect_key_press_event(move |_, e| {
        use gtk::gdk::{keys::constants as key, ModifierType as M};
        let Some(v) = v.upgrade().filter(|v| v.is_mapped()) else {
            return glib::Propagation::Proceed;
        };
        match e.keyval() {
            key::comma if e.state().contains(M::CONTROL_MASK) => {
                if let Some(b) = library.as_ref().and_then(|b| b.upgrade()) {
                    b.emit_clicked()
                }
            }
            key::l if e.state().contains(M::CONTROL_MASK) => {
                if let Some(a) = a.upgrade() {
                    a.grab_focus();
                    a.select_region(0, -1)
                }
            }
            key::r if e.state().contains(M::CONTROL_MASK) => v.reload(),
            key::Left if e.state().contains(M::MOD1_MASK) => v.go_back(),
            key::Right if e.state().contains(M::MOD1_MASK) => v.go_forward(),
            key::Escape => v.stop_loading(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    let w = window.downgrade();
    let id = RefCell::new(Some(key));
    page.connect_destroy(move |_| {
        if let (Some(w), Some(id)) = (w.upgrade(), id.take()) {
            w.disconnect(id)
        }
    });
    addr.grab_focus();
}
