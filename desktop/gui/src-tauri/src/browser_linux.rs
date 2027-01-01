#[path = "sites.rs"]
mod sites;
use tauri::Manager;
// Remote pages are raw GTK widgets. Never attach Wry, Tauri scripts or a message handler.
use super::discovery::{format_size, ResourceFilter, ResourceKind, ResourceSort, ResourceStore};
use super::filters::{
    compile_rules,
    native::{compile_async, remove_from, CompiledFilter},
};
use super::input::{classify_input, url_has_sensitive_query, InputAction, SearchEngine};
use super::{classify_response, review_banner_text, sanitize_title, web, ResponseAction};
use gtk::{
    prelude::*, Button, CheckButton, ComboBoxText, EventBox, Image, Label, Notebook,
    Orientation::*, Popover, ScrolledWindow, Spinner, Window,
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};
use tauri::{Emitter, WebviewWindow};
use webkit2gtk::SettingsExt;
use webkit2gtk::*;

const MAX_TABS: u32 = 3;
const MAX_CLOSED_HISTORY: usize = 10;

thread_local! {
    static ACTIVE: RefCell<glib::WeakRef<Window>> = RefCell::new(glib::WeakRef::new());
}

pub(super) fn close_if_open() {
    if let Some(win) = ACTIVE.with(|a| a.borrow().upgrade()) {
        win.close();
    }
}

fn button(row: &gtk::Box, name: &str, click: impl Fn() + 'static) -> Button {
    let b = Button::with_label(name);
    b.connect_clicked(move |_| click());
    row.pack_start(&b, false, false, 0);
    b
}

struct BrowserState {
    window: Window,
    parent: gtk::ApplicationWindow,
    host: WebviewWindow,
    context: WebContext,
    tabs: Notebook,
    sites: Option<Rc<super::sites::Sites>>,
    filter_dir: Option<PathBuf>,
    compiled_filter: RefCell<Option<CompiledFilter>>,
    managers: RefCell<Vec<glib::WeakRef<UserContentManager>>>,
    filter_status: RefCell<String>,
    closed_urls: RefCell<Vec<String>>,
    reopen_btn: RefCell<Option<glib::WeakRef<Button>>>,
    closing_win: Cell<bool>,
    parent_destroyed: Cell<bool>,
    parent_destroy_id: RefCell<Option<glib::SignalHandlerId>>,
}

impl BrowserState {
    fn apply_filter_to_all(&self, filter: Option<&CompiledFilter>) {
        self.managers.borrow_mut().retain(|w| {
            let Some(m) = w.upgrade() else {
                return false;
            };
            if let Some(f) = filter {
                f.apply_to(&m);
            } else {
                remove_from(&m);
            }
            true
        });
    }

    fn reload_filters(self: &Rc<Self>, enabled: bool, exceptions: Vec<String>, custom: Vec<String>) {
        if !enabled {
            self.compiled_filter.replace(None);
            self.apply_filter_to_all(None);
            self.filter_status.replace("Content blocking off".into());
            return;
        }
        let Some(dir) = self.filter_dir.clone() else {
            self.filter_status.replace("Content filter store unavailable".into());
            return;
        };
        let bundle = compile_rules(true, &custom, &exceptions);
        if bundle.stats.compiled == 0 {
            self.compiled_filter.replace(None);
            self.apply_filter_to_all(None);
            self.filter_status
                .replace(format!("No active rules ({} skipped)", bundle.stats.skipped));
            return;
        }
        let stats = bundle.stats;
        let state = Rc::downgrade(self);
        compile_async(&dir, &bundle.json, move |res| {
            let Some(st) = state.upgrade() else { return };
            match res {
                Ok(filter) => {
                    st.apply_filter_to_all(Some(&filter));
                    st.compiled_filter.replace(Some(filter));
                    st.filter_status.replace(format!(
                        "Blocking: {} rules ({} skipped)",
                        stats.compiled, stats.skipped
                    ));
                }
                Err(_) => {
                    st.compiled_filter.replace(None);
                    st.apply_filter_to_all(None);
                    st.filter_status.replace("Content filter failed to load".into());
                }
            }
        });
    }

    fn close_page(&self, page: &gtk::Box) {
        let Some(idx) = self.tabs.page_num(page) else {
            return;
        };
        let count = self.tabs.n_pages();
        if count <= 1 {
            self.window.close();
            return;
        }
        // Capture current tab URL before removal so Reopen updates immediately.
        if let Some(view) = page.children().into_iter().find_map(|w| w.downcast::<WebView>().ok()) {
            if let Some(u) = view.uri() {
                self.push_closed(&u);
            }
        }
        let current = self.tabs.current_page();
        let was_current = current == Some(idx);
        self.tabs.remove_page(Some(idx));
        let new_count = self.tabs.n_pages();
        if was_current && new_count > 0 {
            self.tabs.set_current_page(Some(idx.min(new_count - 1)));
        }
        if let Some(rb) = self.reopen_btn.borrow().as_ref().and_then(|w| w.upgrade()) {
            rb.set_sensitive(!self.closed_urls.borrow().is_empty() && new_count < MAX_TABS);
        }
    }

    fn push_closed(&self, url: &str) {
        if self.closing_win.get() || url.len() > 2048 || web(url).is_none() || url_has_sensitive_query(url) {
            return;
        }
        let mut stack = self.closed_urls.borrow_mut();
        stack.push(url.to_string());
        if stack.len() > MAX_CLOSED_HISTORY {
            let drop_n = stack.len() - MAX_CLOSED_HISTORY;
            stack.drain(0..drop_n);
        }
    }

    fn reopen_closed(self: &Rc<Self>) {
        if self.tabs.n_pages() >= MAX_TABS {
            return;
        }
        let Some(url) = self.closed_urls.borrow_mut().pop() else {
            return;
        };
        tab(self, Some(&url));
    }
}

pub(super) fn open(host: WebviewWindow) -> Result<(), String> {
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

    // Non-modal independent top-level window so users can manage downloads while browsing.
    let win = Window::new(gtk::WindowType::Toplevel);
    ACTIVE.with(|a| a.borrow_mut().set(Some(&win)));
    win.set_title("Maglev Desktop · Browser");
    win.set_icon_name(Some("org.maglev.desktop"));
    let (w, h) = parent.size();
    win.set_default_size(w, h);

    let root = gtk::Box::new(Vertical, 2);
    let top = gtk::Box::new(Horizontal, 4);
    let tabs = Notebook::new();
    tabs.set_scrollable(true);
    root.pack_start(&top, false, false, 0);
    root.pack_start(&tabs, true, true, 0);
    win.add(&root);

    let sites = host
        .path()
        .app_config_dir()
        .ok()
        .and_then(|p| super::sites::Sites::load(p.join("sites.json")));
    let filter_dir = sites
        .as_ref()
        .and_then(|s| s.config_dir())
        .or_else(|| host.path().app_config_dir().ok())
        .map(|d| d.join("content-filters"));

    let weak_win = win.downgrade();
    let parent_destroyed = Rc::new(Cell::new(false));
    let pd_flag = parent_destroyed.clone();
    let parent_destroy_id = parent.connect_destroy(move |_| {
        pd_flag.set(true);
        if let Some(w) = weak_win.upgrade() {
            w.close();
        }
    });

    let state = Rc::new(BrowserState {
        window: win.clone(),
        parent: parent.clone(),
        host,
        context,
        tabs: tabs.clone(),
        sites: sites.clone(),
        filter_dir,
        compiled_filter: RefCell::new(None),
        managers: RefCell::new(Vec::new()),
        filter_status: RefCell::new(String::new()),
        closed_urls: RefCell::new(Vec::new()),
        reopen_btn: RefCell::new(None),
        closing_win: Cell::new(false),
        parent_destroyed: Cell::new(false),
        parent_destroy_id: RefCell::new(Some(parent_destroy_id)),
    });
    // Mirror parent destruction flag into BrowserState so destroy cleanup avoids disconnected signals.
    let st_pd = Rc::downgrade(&state);
    let _ = parent_destroyed;
    let pd_id = parent.connect_destroy(move |_| {
        if let Some(st) = st_pd.upgrade() {
            st.parent_destroyed.set(true);
            st.parent_destroy_id.take();
        }
    });

    if let Some(s) = sites.as_ref() {
        let st_cb = Rc::downgrade(&state);
        s.set_on_filter_change(Box::new(move |enabled, exc, rules| {
            if let Some(st) = st_cb.upgrade() {
                st.reload_filters(enabled, exc, rules);
            }
        }));
        let (enabled, exc, rules) = s.filter_config();
        state.reload_filters(enabled, exc, rules);
    } else {
        state.reload_filters(true, vec![], vec![]);
    }

    let st_focus = state.parent.downgrade();
    button(&top, "Return to Maglev", move || {
        if let Some(p) = st_focus.upgrade() {
            p.deiconify();
            p.present();
        }
    });
    let st_new = state.clone();
    let add = button(&top, "+ New tab", move || {
        if st_new.tabs.n_pages() < MAX_TABS {
            tab(&st_new, None);
        }
    });
    let st_close = state.clone();
    let close_cur = button(&top, "Close tab", move || {
        if let Some(idx) = st_close.tabs.current_page() {
            if let Some(w) = st_close.tabs.nth_page(Some(idx)) {
                if let Ok(page) = w.downcast::<gtk::Box>() {
                    st_close.close_page(&page);
                    return;
                }
            }
        }
        st_close.window.close();
    });
    let st_reopen = state.clone();
    let reopen = button(&top, "Reopen", move || {
        st_reopen.reopen_closed();
    });
    reopen.set_tooltip_text(Some("Reopen last closed tab (Ctrl+Shift+T)"));
    reopen.set_sensitive(false);
    state.reopen_btn.replace(Some(reopen.downgrade()));

    let b = add.downgrade();
    tabs.connect_page_added(move |t, _, _| {
        if let Some(b) = b.upgrade() {
            b.set_sensitive(t.n_pages() < MAX_TABS);
        }
    });
    let b = add.downgrade();
    let r_btn = reopen.downgrade();
    let st_rem = Rc::downgrade(&state);
    tabs.connect_page_removed(move |t, _, _| {
        if let Some(b) = b.upgrade() {
            b.set_sensitive(t.n_pages() < MAX_TABS);
        }
        if let (Some(rb), Some(st)) = (r_btn.upgrade(), st_rem.upgrade()) {
            rb.set_sensitive(!st.closed_urls.borrow().is_empty() && t.n_pages() < MAX_TABS);
        }
    });
    let hint = Label::new(Some("Temporary session · Closing Browser clears session"));
    hint.set_ellipsize(gtk::pango::EllipsizeMode::End);
    top.pack_start(&hint, true, true, 4);

    // Also update reopen button sensitivity when a tab is added (may hit MAX_TABS).
    let r_add = reopen.downgrade();
    let st_add = Rc::downgrade(&state);
    tabs.connect_page_added(move |t, _, _| {
        if let (Some(rb), Some(st)) = (r_add.upgrade(), st_add.upgrade()) {
            rb.set_sensitive(!st.closed_urls.borrow().is_empty() && t.n_pages() < MAX_TABS);
        }
    });
    let st_del = Rc::downgrade(&state);
    win.connect_delete_event(move |_, _| {
        if let Some(st) = st_del.upgrade() {
            st.closing_win.set(true);
        }
        glib::Propagation::Proceed
    });
    let st_destroy = Rc::downgrade(&state);
    let pd_id_cell = RefCell::new(Some(pd_id));
    win.connect_destroy(move |_| {
        if let Some(st) = st_destroy.upgrade() {
            st.closing_win.set(true);
            st.closed_urls.borrow_mut().clear();
            st.managers.borrow_mut().clear();
            st.compiled_filter.replace(None);
            if !st.parent_destroyed.get() {
                if let Some(id) = st.parent_destroy_id.take() {
                    st.parent.disconnect(id);
                }
                if let Some(id) = pd_id_cell.take() {
                    st.parent.disconnect(id);
                }
                st.parent.deiconify();
                st.parent.present();
            }
        }
    });

    let st_keys = state.clone();
    let new_btn = add.downgrade();
    let close_btn = close_cur.downgrade();
    let reopen_btn = reopen.downgrade();
    win.connect_key_press_event(move |_, e| {
        let mods = e.state();
        if mods.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            use gtk::gdk::keys::constants as keys;
            let shift = mods.contains(gtk::gdk::ModifierType::SHIFT_MASK);
            match e.keyval() {
                keys::t | keys::T if shift => {
                    if let Some(b) = reopen_btn.upgrade() {
                        b.emit_clicked();
                    }
                }
                keys::t => {
                    if let Some(b) = new_btn.upgrade() {
                        b.emit_clicked();
                    }
                }
                keys::w => {
                    if let Some(b) = close_btn.upgrade() {
                        b.emit_clicked();
                    }
                }
                keys::ISO_Left_Tab => {
                    let n = st_keys.tabs.n_pages();
                    if n > 1 {
                        let cur = st_keys.tabs.current_page().unwrap_or(0);
                        st_keys.tabs.set_current_page(Some((cur + n - 1) % n));
                    }
                }
                keys::Tab => {
                    let n = st_keys.tabs.n_pages();
                    if n > 1 {
                        let cur = st_keys.tabs.current_page().unwrap_or(0);
                        st_keys.tabs.set_current_page(Some((cur + 1) % n));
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

fn tab(state: &Rc<BrowserState>, initial_url: Option<&str>) {
    let page = gtk::Box::new(Vertical, 2);
    let bar = gtk::Box::new(Horizontal, 3);
    let addr = gtk::Entry::new();
    addr.set_placeholder_text(Some("Search or enter web address"));
    addr.set_max_length(8192);

    let manager = UserContentManager::new();
    if let Some(f) = state.compiled_filter.borrow().as_ref() {
        f.apply_to(&manager);
    }
    state.managers.borrow_mut().push(manager.downgrade());

    let view = WebView::builder()
        .web_context(&state.context)
        .user_content_manager(&manager)
        .build();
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

    // Tab header: spinner + optional sandboxed favicon + ellipsized title w/ tooltip + visible close button + middle-click close.
    let header_box = gtk::Box::new(Horizontal, 4);
    let spinner = Spinner::new();
    spinner.set_no_show_all(true);
    let favicon = Image::new();
    favicon.set_no_show_all(true);
    let title = Label::new(Some("New tab"));
    title.set_width_chars(18);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.set_tooltip_text(Some("New tab"));
    let close_tab_btn = Button::with_label("×");
    close_tab_btn.set_relief(gtk::ReliefStyle::None);
    close_tab_btn.set_tooltip_text(Some("Close tab (Ctrl+W)"));
    close_tab_btn.set_can_focus(false);
    header_box.pack_start(&spinner, false, false, 0);
    header_box.pack_start(&favicon, false, false, 0);
    header_box.pack_start(&title, true, true, 0);
    header_box.pack_start(&close_tab_btn, false, false, 0);

    let header_ev = EventBox::new();
    header_ev.set_visible_window(false);
    header_ev.add(&header_box);
    header_ev.show_all();
    spinner.hide();
    favicon.hide();

    let st_btn = state.clone();
    let page_weak = page.downgrade();
    close_tab_btn.connect_clicked(move |_| {
        if let Some(p) = page_weak.upgrade() {
            st_btn.close_page(&p);
        }
    });
    let st_mid = state.clone();
    let page_weak = page.downgrade();
    header_ev.connect_button_release_event(move |_, e| {
        if e.button() == 2 {
            if let Some(p) = page_weak.upgrade() {
                st_mid.close_page(&p);
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });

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

    let review = gtk::Box::new(Horizontal, 4);
    let pending = Rc::new(RefCell::new(None::<String>));
    let candidate = Label::new(None);
    candidate.set_ellipsize(gtk::pango::EllipsizeMode::End);
    review.pack_start(&candidate, true, true, 4);
    let p = pending.clone();
    let r_hide = review.downgrade();
    let s = status.clone();
    let host_emit = state.host.clone();
    let parent_focus = state.parent.downgrade();
    button(&review, "Review in Maglev", move || {
        let Some(url) = p.borrow().clone() else {
            return;
        };
        if host_emit.emit_to("main", "browser-candidate", &url).is_ok() {
            p.take();
            if let Some(row) = r_hide.upgrade() {
                row.hide();
            }
            s.set_text("Sent to Maglev");
            if let Some(parent) = parent_focus.upgrade() {
                parent.deiconify();
                parent.present();
            }
        } else {
            s.set_text("Handoff failed")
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
    let active_offer = pending.clone();
    let active_row = review.downgrade();
    let offer = Rc::new(move |url: String| {
        if pending.borrow().is_some() {
            return;
        }
        let Some(text) = review_banner_text(&url) else {
            return;
        };
        candidate.set_text(&text);
        pending.replace(Some(url));
        review.show_all();
    });

    // Unified address & search activation.
    let v = view.downgrade();
    let s = status.clone();
    let sites_search = state.sites.clone();
    let offer_addr = offer.clone();
    addr.connect_activate(move |entry| {
        let raw = entry.text();
        let (engine, custom) = sites_search
            .as_ref()
            .map(|st| st.search_config())
            .unwrap_or((SearchEngine::DuckDuckGo, String::new()));
        let custom_opt = if custom.is_empty() {
            None
        } else {
            Some(custom.as_str())
        };
        match classify_input(&raw, engine, custom_opt) {
            InputAction::Navigate(u) => {
                if let Some(v) = v.upgrade() {
                    s.set_text("");
                    v.load_uri(u.as_str());
                    v.grab_focus();
                }
            }
            InputAction::Search { engine, url } => {
                if let Some(v) = v.upgrade() {
                    s.set_text(&format!("Searching via {}", engine.label()));
                    v.load_uri(url.as_str());
                    v.grab_focus();
                }
            }
            InputAction::Magnet(uri) => {
                s.set_text("Magnet ready for review");
                offer_addr(uri);
            }
            InputAction::Refuse(msg) => {
                s.set_text(msg);
            }
        }
    });
    let a = addr.clone();
    button(&bar, "Go", move || a.emit_activate());
    let w = state.window.downgrade();
    let v = view.clone();
    let s = status.clone();
    button(&bar, "External", move || {
        if let Some(url) = v.uri().and_then(|x| web(&x)) {
            if gtk::show_uri_on_window(w.upgrade().as_ref(), url.as_str(), 0).is_err() {
                s.set_text("Could not open external browser")
            }
        }
    });

    let library = state
        .sites
        .as_ref()
        .map(|s| sites::attach(s, &bar, &state.window, &view, &status).downgrade());
    if library.is_none() {
        status.set_text("Site library unavailable")
    }
    let v = view.clone();
    let send = offer.clone();
    button(&bar, "LinkGrabber", move || {
        if let Some(url) = v.uri() {
            send(url.to_string())
        }
    });

    // Bounded tab-local resource discovery (opaque IDs only in trusted GTK chrome).
    let discovered = Rc::new(RefCell::new(ResourceStore::new()));
    let req_seq = Rc::new(Cell::new(0u64));
    let files_btn = Button::with_label("Files");
    files_btn.set_tooltip_text(Some("Discovered downloadable resources on this tab (no auto-downloads or probing)"));
    bar.pack_start(&files_btn, false, false, 0);

    let files_pop = Popover::new(Some(&files_btn));
    files_pop.set_modal(true);
    let pop_root = gtk::Box::new(Vertical, 4);
    pop_root.set_margin_top(6);
    pop_root.set_margin_bottom(6);
    pop_root.set_margin_start(6);
    pop_root.set_margin_end(6);
    pop_root.set_size_request(600, 340);

    let filter_row = gtk::Box::new(Horizontal, 4);
    let kind_cb = ComboBoxText::new();
    kind_cb.append(Some("all"), "All types");
    kind_cb.set_active_id(Some("all"));
    let ext_cb = ComboBoxText::new();
    ext_cb.append(Some(""), "All ext");
    ext_cb.set_active_id(Some(""));
    let sort_cb = ComboBoxText::new();
    sort_cb.append(Some("newest"), "Newest");
    sort_cb.append(Some("name"), "Name");
    sort_cb.append(Some("size"), "Size");
    sort_cb.append(Some("kind"), "Type");
    sort_cb.set_active_id(Some("newest"));
    let hide_small = CheckButton::with_label("Hide below (kB)");
    hide_small.set_tooltip_text(Some("Hides known sizes below the chosen threshold. Unknown sizes stay visible."));
    filter_row.pack_start(&kind_cb, false, false, 0);
    filter_row.pack_start(&ext_cb, false, false, 0);
    filter_row.pack_start(&sort_cb, false, false, 0);
    filter_row.pack_start(&hide_small, false, false, 0);

    let action_row = gtk::Box::new(Horizontal, 4);
    let files_summary = Label::new(Some("0 observed · URLs kept in memory only"));
    files_summary.set_xalign(0.0);
    files_summary.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let scan_btn = Button::with_label("Refresh list");
    scan_btn.set_tooltip_text(Some("Refresh current observations without replaying network traffic"));
    let clear_btn = Button::with_label("Clear");
    action_row.pack_start(&files_summary, true, true, 0);
    action_row.pack_start(&scan_btn, false, false, 0);
    action_row.pack_start(&clear_btn, false, false, 0);

    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Filter filename or host"));
    let minimum = gtk::SpinButton::with_range(1., 1_000_000., 10.);
    minimum.set_value(100.);
    minimum.set_tooltip_text(Some("Minimum size in decimal kB when hiding small files"));
    filter_row.pack_start(&minimum, false, false, 0);
    let tools = gtk::Box::new(Horizontal, 4);
    let select = Button::with_label("All shown");
    let none = Button::with_label("None");
    let inspect = Button::with_label("Get Info");
    let stage = Button::with_label("Send to LinkGrabber");
    stage.set_tooltip_text(Some("Stage selected links and check availability. Review downloads and packages in LinkGrabber."));
    let remove = Button::with_label("Dismiss");
    remove.set_tooltip_text(Some("Forget selected observations only"));
    for b in [&select, &none, &inspect, &stage, &remove] {
        tools.pack_start(b, false, false, 0);
    }
    let feedback = Label::new(None);
    feedback.set_ellipsize(gtk::pango::EllipsizeMode::End);
    feedback.set_xalign(0.);
    let selected = Rc::new(RefCell::new(std::collections::HashSet::<u64>::new()));
    let visible = Rc::new(RefCell::new(Vec::<super::discovery::ResourceView>::new()));
    let in_flight = Rc::new(RefCell::new(None::<tokio::task::AbortHandle>));
    let cancel_info = {
        let job = in_flight.clone();
        let btn = inspect.downgrade();
        let msg = feedback.downgrade();
        Rc::new(move || {
            if let Some(task) = job.borrow_mut().take() {
                task.abort();
            }
            if let Some(b) = btn.upgrade() { b.set_label("Get Info"); }
            if let Some(m) = msg.upgrade() { m.set_text(""); m.set_tooltip_text(None); }
        })
    };
    let summarize = {
        let ids = selected.clone();
        let rows = visible.clone();
        let label = files_summary.downgrade();
        let buttons = (stage.downgrade(), inspect.downgrade(), remove.downgrade());
        Rc::new(move || {
            let rows = rows.borrow();
            let ids = ids.borrow();
            let mut bytes = 0u128;
            let mut unknown = 0;
            let mut eligible = 0;
            for r in rows.iter().filter(|r| ids.contains(&r.id)) {
                if let Some(n) = r.size { bytes += n as u128; } else { unknown += 1; }
                if !matches!(r.kind, ResourceKind::Manifest | ResourceKind::Torrent) { eligible += 1; }
            }
            if let Some(b) = buttons.0.upgrade() { b.set_sensitive(eligible > 0); }
            if let Some(b) = buttons.1.upgrade() { b.set_sensitive(ids.len() == 1 && eligible == 1); }
            if let Some(b) = buttons.2.upgrade() { b.set_sensitive(!ids.is_empty()); }
            if let Some(l) = label.upgrade() {
                l.set_text(&format!("{} shown · {} selected · {bytes} B + {unknown} unknown", rows.len(), ids.len()));
            }
        })
    };
    pop_root.pack_start(&search, false, false, 0);
    pop_root.pack_start(&tools, false, false, 0);
    pop_root.pack_start(&feedback, false, false, 0);
    let search_r = search.downgrade();
    let minimum_r = minimum.downgrade();
    let rows_r = visible.clone();
    let ids_r = selected.clone();
    let summary_r = summarize.clone();
    let cancel_r = cancel_info.clone();
    let list_box = gtk::Box::new(Vertical, 2);
    let scroller = ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.add(&list_box);

    pop_root.pack_start(&filter_row, false, false, 0);
    pop_root.pack_start(&action_row, false, false, 0);
    pop_root.pack_start(&scroller, true, true, 0);
    pop_root.show_all();
    files_pop.add(&pop_root);

    let disc_render = discovered.clone();
    let fb_render = files_btn.downgrade();
    let lb_render = list_box.downgrade();

    let kind_r = kind_cb.downgrade();
    let ext_r = ext_cb.downgrade();
    let sort_r = sort_cb.downgrade();
    let small_r = hide_small.downgrade();
    let offer_file = offer.clone();
    let pop_close = files_pop.downgrade();
    let status_file = status.clone();
    let ext_syncing = Rc::new(Cell::new(false));
    let sync_flag = ext_syncing.clone();
    let render_files: Rc<dyn Fn()> = Rc::new(move || {
        let store = disc_render.borrow();
        let total = store.count();
        if let Some(fb) = fb_render.upgrade() { fb.set_tooltip_text(Some(&format!("{} bytes of discovery metadata", store.retained_bytes()))); }
        if let Some(fb) = fb_render.upgrade() {
            if total == 0 {
                fb.set_label("Files");
            } else {
                fb.set_label(&format!("Files ({total})"));
            }
        }
        let Some(lb) = lb_render.upgrade() else {
            return;
        };
        if let (Some(ecb), false) = (ext_r.upgrade(), sync_flag.get()) {
            let prev = ecb.active_id().map(|g| g.to_string()).unwrap_or_default();
            sync_flag.set(true);
            ecb.remove_all();
            ecb.append(Some(""), "All ext");
            for x in store.extensions() {
                ecb.append(Some(&x), &format!(".{x}"));
            }
            if !ecb.set_active_id(Some(prev.as_str())) {
                ecb.set_active_id(Some(""));
            }
            sync_flag.set(false);
        }
        let kind = kind_r.upgrade().and_then(|cb| {
            let previous = cb.active_id();
            sync_flag.set(true);
            cb.remove_all();
            cb.append(Some("all"), &format!("All ({total})"));
            let mut current = None;
            for k in [ResourceKind::Audio, ResourceKind::Video, ResourceKind::Image,
                ResourceKind::Archive, ResourceKind::Document, ResourceKind::Torrent,
                ResourceKind::Manifest, ResourceKind::File] {
                let count = store.count_kind(k);
                if count != 0 {
                    cb.append(Some(k.label()), &format!("{} ({count})", k.label()));
                    if previous.as_deref() == Some(k.label()) { current = Some(k); }
                }
            }
            cb.set_active_id(Some(current.map(ResourceKind::label).unwrap_or("all")));
            sync_flag.set(false);
            current
        });
        let ext = ext_r
            .upgrade()
            .and_then(|c| c.active_id())
            .map(|g| g.to_string())
            .filter(|s| !s.is_empty());
        let sort = sort_r.upgrade().and_then(|c| c.active_id()).map(|id| match id.as_str() {
            "name" => ResourceSort::Name,
            "size" => ResourceSort::SizeDesc,
            "kind" => ResourceSort::Kind,
            _ => ResourceSort::Newest,
        });
        let filter = ResourceFilter {
            kind,
            ext,
            search: search_r.upgrade().map(|e| e.text().trim().to_lowercase()).unwrap_or_default(),
            minimum: minimum_r.upgrade().map(|v| v.value_as_int() as u64 * 1000),
            hide_small: small_r.upgrade().is_some_and(|c| c.is_active()),
            sort,
        };
        let items = store.views(&filter);
        for child in lb.children() {
            lb.remove(&child);
        }
        let shown: std::collections::HashSet<_> = items.iter().map(|r| r.id).collect();
        ids_r.borrow_mut().retain(|id| shown.contains(id));
        *rows_r.borrow_mut() = items.clone();
        summary_r();
        if items.is_empty() {
            let empty = Label::new(Some(if total == 0 {
                "No downloadable resources observed on this tab."
            } else {
                "No resources match the current filter."
            }));
            empty.set_margin_top(12);
            lb.pack_start(&empty, false, false, 0);
        } else {
            for it in items {
                let row = gtk::Box::new(Horizontal, 6);
                let check = CheckButton::new();
                check.set_active(ids_r.borrow().contains(&it.id));
                let ids = ids_r.clone();
                let update = summary_r.clone();
                let cancel = cancel_r.clone();
                let key = it.id;
                check.connect_toggled(move |b| {
                    cancel();
                    if b.is_active() { ids.borrow_mut().insert(key); } else { ids.borrow_mut().remove(&key); }
                    update();
                });
                row.pack_start(&check, false, false, 0);
                let name = Label::new(Some(&it.name));
                name.set_xalign(0.0);
                name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
                name.set_tooltip_text(Some(&format!("{} · {}", it.name, it.host)));
                let meta = Label::new(Some(&format!(
                    "{} · {} · {}",
                    it.kind.label(),
                    it.host,
                    format_size(it.size)
                )));
                meta.set_max_width_chars(32);
                meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
                let rev = Button::with_label("Review");
                rev.set_tooltip_text(Some("Send URL only (no cookies) to Maglev review banner"));
                let d_click = disc_render.clone();
                let o_click = offer_file.clone();
                let p_click = pop_close.clone();
                let s_click = status_file.clone();
                let oid = it.id;
                rev.connect_clicked(move |_| {
                    if let Some(url) = d_click.borrow().resolve_url(oid) {
                        o_click(url);
                        if let Some(p) = p_click.upgrade() {
                            p.popdown();
                        }
                    } else {
                        s_click.set_text("Resource no longer available; refresh page");
                    }
                });
                row.pack_start(&name, true, true, 0);
                row.pack_start(&meta, false, false, 0);
                row.pack_start(&rev, false, false, 0);
                lb.pack_start(&row, false, false, 0);
            }
        }
        lb.show_all();
    });

    for (button, all, dismiss) in [(&select,true,false),(&none,false,false),(&remove,false,true)] {
        let rows = visible.clone();
        let ids = selected.clone();
        let store = discovered.clone();
        let render = render_files.clone();
        let cancel = cancel_info.clone();
        button.connect_clicked(move |_| {
            cancel();
            if dismiss {
                for id in ids.borrow().iter() { store.borrow_mut().remove(*id); }
            }
            ids.borrow_mut().clear();
            if all { ids.borrow_mut().extend(rows.borrow().iter().map(|r| r.id)); }
            render();
        });
    }
    let redraw = render_files.clone();
    search.connect_search_changed(move |_| redraw());
    let redraw = render_files.clone();
    minimum.connect_value_changed(move |_| redraw());
    for (button, info) in [(&stage,false),(&inspect,true)] {
        let host = state.host.clone();
        let store = discovered.clone();
        let rows = visible.clone();
        let ids = selected.clone();
        let msg = feedback.downgrade();
        let cancel = cancel_info.clone();
        let running = in_flight.clone();
        let summarize = summarize.clone();
        button.connect_clicked(move |button| {
            let Some(label) = msg.upgrade() else { return; };
            let pending = running.borrow().is_some();
            cancel();
            if info && pending { label.set_text("Inspection cancelled"); return; }
            let links: Vec<_> = rows.borrow().iter()
                .filter(|row| ids.borrow().contains(&row.id))
                .filter(|row| !matches!(row.kind, ResourceKind::Manifest | ResourceKind::Torrent))
                .filter_map(|row| store.borrow().resolve_url(row.id)).collect();
            let skipped = ids.borrow().len() - links.len();
            if links.is_empty() || (info && links.len()!=1) { return; }
            let app = host.clone();
            let task = tauri::async_runtime::spawn(async move {
                let h = app.state::<crate::Host>();
                let guard = h.session.lock().await;
                let Some(session) = guard.as_ref() else { return "Session closed".to_string(); };
                if info {
                    let grab = session.grabber.clone();
                    drop(guard);
                    return grab.inspect_resource(&links[0]).await.unwrap_or_else(|_| "Unable to verify".into());
                }
                let existing = session.engine.existing_urls();
                let mut dup = 0;
                let fresh: Vec<_> = links.into_iter().filter(|url| {
                    if existing.contains(url) { dup+=1; false } else { true }
                }).collect();
                match session.grabber.add_links(&fresh.join("\n"), None, session.settings.prefs.folder.clone().into(), &existing) {
                    Ok(r) => format!("{} staged · {} duplicates · {} need review", r.added_ids.len(), dup+r.duplicate_staging, skipped+r.rejected.len()),
                    Err(_) => "Could not stage links. Check LinkGrabber.".into(),
                }
            });
            if info {
                button.set_label("Cancel");
                label.set_text("Checking…");
            } else {
                label.set_text("Staging…");
                button.set_sensitive(false);
            }
            let abort = task.inner().abort_handle();
            let task_id = abort.id();
            *running.borrow_mut() = Some(abort);
            let current = running.clone();
            let btn = button.downgrade();
            let msg = msg.clone();
            let refresh = summarize.clone();
            glib::MainContext::default().spawn_local(async move {
                let result = task.await;
                if !current.borrow().as_ref().is_some_and(|a| a.id()==task_id) { return; }
                current.borrow_mut().take();
                if info { if let Some(b) = btn.upgrade() { b.set_label("Get Info"); } }
                if let Some(m) = msg.upgrade() {
                    let text = result.unwrap_or_else(|_| "Operation interrupted".into());
                    m.set_text(&text);
                    m.set_tooltip_text(Some(&text));
                }
                refresh();
            });
        });
    }
    let pop_toggle = files_pop.downgrade();
    let rf_btn = render_files.clone();
    files_btn.connect_clicked(move |_| {
        rf_btn();
        if let Some(p) = pop_toggle.upgrade() {
            p.popup();
        }
    });
    let rf_k = render_files.clone();
    let sync_k = ext_syncing.clone();
    kind_cb.connect_changed(move |_| {
        if !sync_k.get() { rf_k(); }
    });
    let rf_e = render_files.clone();
    let sync_e = ext_syncing;
    ext_cb.connect_changed(move |_| {
        if !sync_e.get() {
            rf_e();
        }
    });
    let rf_s = render_files.clone();
    sort_cb.connect_changed(move |_| rf_s());
    let rf_h = render_files.clone();
    hide_small.connect_toggled(move |_| rf_h());
    let rf_ref = render_files.clone();
    scan_btn.connect_clicked(move |_| rf_ref());
    let cancel_clr = cancel_info.clone();
    let d_clr = discovered.clone();
    let rf_clr = render_files.clone();
    clear_btn.connect_clicked(move |_| {
        cancel_clr();
        d_clr.borrow_mut().reset_navigation();
        rf_clr();
    });

    // Attach native WebKit resource observers BEFORE navigation.
    let d_res = discovered.clone();
    let seq_res = req_seq;
    let rf_res = render_files.clone();
    let active_panel = files_pop.downgrade();
    let fb_count = files_btn.downgrade();
    view.connect_resource_load_started(move |_, resource, request| {
        let req_id = seq_res.get().wrapping_add(1).max(1);
        seq_res.set(req_id);
        let gen = d_res.borrow().generation();
        let uri = request.uri().map(|g| g.to_string()).unwrap_or_default();
        let method = request.http_method().map(|g| g.to_string());
        d_res
            .borrow_mut()
            .on_request_started(gen, req_id, &uri, method.as_deref());

        let d_redir = d_res.clone();
        // WebKit sends NULL for the initial response. The generated 3.1.0
        // trampoline assumes a non-null URIResponse and aborts debug builds.
        resource.connect_local("sent-request", false, move |args| {
            let Some(response) = args.get(2).and_then(|v| v.get::<Option<URIResponse>>().ok()) else {
                d_redir.borrow_mut().on_request_done(req_id);
                return None;
            };
            response?;
            let req = args.get(1)?.get::<URIRequest>().ok()?;
            let next_u = req.uri().unwrap_or_default();
            let next_m = req.http_method();
            d_redir.borrow_mut().on_redirect(gen, req_id, &next_u, next_m.as_deref());
            None
        });

        let d_resp = d_res.clone();
        let fb_r = fb_count.clone();
        let rf_r = rf_res.clone();
        let panel = active_panel.clone();
        resource.connect_response_notify(move |res| {
            let Some(resp) = res.response() else {
                return;
            };
            let status_code = resp.status_code();
            let uri = resp
                .uri()
                .or_else(|| res.uri())
                .map(|g| g.to_string())
                .unwrap_or_default();
            let mime = resp.mime_type().map(|g| g.to_string());
            let headers = resp.http_headers();
            let disp = headers
                .as_ref()
                .and_then(|h| h.one("Content-Disposition"))
                .map(|g| g.to_string());
            // Keep unknown Content-Length strictly distinct from 0.
            let len_hdr = headers
                .as_ref()
                .and_then(|h| h.one("Content-Length"))
                .and_then(|g| g.trim().parse::<u64>().ok());
            let size = len_hdr.or_else(|| {
                let raw = resp.content_length();
                (raw > 0).then_some(raw)
            });
            let added = d_resp.borrow_mut().on_response(
                gen,
                req_id,
                &uri,
                status_code,
                mime.as_deref(),
                size,
                disp.as_deref(),
            );
            if added {
                let count = d_resp.borrow().count();
                if let Some(fb) = fb_r.upgrade() {
                    fb.set_label(&format!("Files ({count})"));
                }
                if count <= 50 && panel.upgrade().is_some_and(|p| p.is_visible()) {
                    rf_r();
                }
            }
        });

        let d_fin = d_res.clone();
        resource.connect_finished(move |_| {
            d_fin.borrow_mut().on_request_done(req_id);
        });
        let d_fail = d_res.clone();
        resource.connect_failed(move |_, _| {
            d_fail.borrow_mut().on_request_done(req_id);
        });
    });

    let s = status.clone();
    let owner = Rc::downgrade(state);
    view.connect_decide_policy(move |_, d, kind| {
        if kind == PolicyDecisionType::NewWindowAction {
            d.ignore();
            if let Some(action) = d.downcast_ref::<NavigationPolicyDecision>()
                .and_then(|n| n.navigation_action())
            {
                if action.is_user_gesture() && action.navigation_type() == NavigationType::LinkClicked {
                    if let Some(uri) = action.request().and_then(|r| r.uri()).filter(|u| web(u).is_some()) {
                        let weak = owner.clone();
                        glib::idle_add_local_once(move || {
                            if let Some(st) = weak.upgrade().filter(|st| st.tabs.n_pages() < MAX_TABS) {
                                tab(&st, Some(uri.as_str()));
                            }
                        });
                    }
                }
            }
            return true;
        }
        if kind != PolicyDecisionType::NewWindowAction {
            if let Some(n) = d.downcast_ref::<NavigationPolicyDecision>() {
                active_offer.take();
                if let Some(row) = active_row.upgrade() {
                    row.hide();
                }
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
                        let disposition = res
                            .http_headers()
                            .and_then(|h| h.one("Content-Disposition"))
                            .map(|s| s.to_string());
                        match classify_response(
                            &url,
                            req.http_method().as_deref(),
                            r.is_main_frame_main_resource(),
                            r.is_mime_type_supported(),
                            disposition.as_deref(),
                        ) {
                            ResponseAction::Allow => return false,
                            ResponseAction::OfferReview => offer(url.to_string()),
                            ResponseAction::RefuseUnsupported => {
                                s.set_text("Cannot transfer embedded or POST downloads")
                            }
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
        let text = sanitize_title(v.title().as_deref().unwrap_or(""));
        let display = if text.is_empty() {
            "New tab".to_string()
        } else {
            format!("Web · {text}")
        };
        l.set_text(&display);
        l.set_tooltip_text(Some(&display));
    });
    let fav_img = favicon.clone();
    view.connect_favicon_notify(move |v| {
        if let Some(surface) = v.favicon() {
            fav_img.set_from_surface(Some(&surface));
            fav_img.show();
        } else {
            fav_img.hide();
        }
    });
    let s = status.clone();
    let b = back.downgrade();
    let f = forward.downgrade();
    let sp = spinner.clone();
    let filter_note = state.clone();
    let cancel_nav = cancel_info.clone();
    let d_nav = discovered.clone();
    let rf_nav = render_files.clone();
    view.connect_load_changed(move |v, event| {
        if let Some(b) = b.upgrade() {
            b.set_sensitive(v.can_go_back())
        }
        if let Some(f) = f.upgrade() {
            f.set_sensitive(v.can_go_forward())
        }
        if event == LoadEvent::Started {
            cancel_nav();
        d_nav.borrow_mut().reset_navigation();
            rf_nav();
            sp.show();
            sp.start();
            s.set_text("Loading…")
        }
        if event == LoadEvent::Finished {
            sp.stop();
            sp.hide();
            if s.text() == "Loading…" || s.text().starts_with("Searching via ") {
                let excepted = filter_note
                    .sites
                    .as_ref()
                    .zip(v.uri())
                    .is_some_and(|(sites, uri)| sites.is_excepted(&uri));
                if excepted {
                    s.set_text("Blocking off for this site");
                } else {
                    s.set_text(&filter_note.filter_status.borrow());
                }
            }
        }
    });
    let s = status.clone();
    let sp = spinner.clone();
    let offered = prompt.downgrade();
    view.connect_load_failed(move |_, _, _, _| {
        sp.stop();
        sp.hide();
        if offered.upgrade().is_some_and(|p| p.is_visible()) {
            s.set_text("Awaiting review")
        } else if s.text() == "Loading…" || s.text().is_empty() || s.text().starts_with("Searching via ") {
            s.set_text("Navigation stopped or failed");
        }
        true
    });

    let foot = gtk::Box::new(Horizontal, 8);
    foot.pack_start(&origin, false, false, 0);
    foot.pack_start(&status, true, true, 0);
    status.set_xalign(0.0);
    status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    page.pack_start(&bar, false, false, 0);
    page.pack_start(&prompt, false, false, 0);
    page.pack_start(&view, true, true, 0);
    page.pack_start(&foot, false, false, 0);
    page.show_all();
    prompt.hide();

    let index = state.tabs.append_page(&page, Some(&header_ev));
    state.tabs.set_current_page(Some(index));

    // Disconnect each tab's accelerator and release references when removed.
    let a = addr.downgrade();
    let v = view.downgrade();
    let key = state.window.connect_key_press_event(move |_, e| {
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
    let st_drop = Rc::downgrade(state);
    let view_drop = view.downgrade();
    let cancel_drop = cancel_info.clone();
    let d_drop = discovered.clone();
    let id = RefCell::new(Some(key));
    page.connect_destroy(move |_| {
        cancel_drop();
        d_drop.borrow_mut().reset_navigation();
        if let Some(v) = view_drop.upgrade() {
            v.stop_loading();
        }
        if let Some(st) = st_drop.upgrade() {
            if let Some(id) = id.take() {
                st.window.disconnect(id);
            }
            st.managers.borrow_mut().retain(|w| w.upgrade().is_some());
        }
    });

    if let Some(url) = initial_url.and_then(web) {
        addr.set_text(url.as_str());
        view.load_uri(url.as_str());
        view.grab_focus();
    } else {
        addr.grab_focus();
    }
}
