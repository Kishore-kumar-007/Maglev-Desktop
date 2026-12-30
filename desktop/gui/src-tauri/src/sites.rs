// Linux GTK3 dialog UI for Browser preferences and sites.
// All JSON persistence, validation, and privacy rules live in cross-platform `browser_sites.rs`.
use super::super::input::SearchEngine;
use super::super::sites::{clean_bookmark, Library, Sites};
use super::web;
use gtk::{prelude::*, Dialog, ResponseType as R};
use std::{cell::RefCell, rc::Rc};
use webkit2gtk::{LoadEvent, SettingsExt, WebView, WebViewExt};

pub(super) fn attach(
    store: &Rc<Sites>,
    bar: &gtk::Box,
    win: &gtk::Window,
    v: &WebView,
    status: &gtk::Label,
) -> gtk::Button {
    let st = store.clone();
    let s = status.clone();
    v.connect_load_changed(move |v, event| {
        if event == LoadEvent::Committed && st.record_visit(v.uri().as_deref().unwrap_or("")).is_err()
        {
            s.set_text("Could not save site history")
        }
    });
    let st = store.clone();
    let parent = win.downgrade();
    let view = v.downgrade();
    super::button(bar, "Sites", move || {
        if let (Some(w), Some(v)) = (parent.upgrade(), view.upgrade()) {
            dialog(&st, &w, &v)
        }
    })
}

fn dialog(store: &Sites, parent: &gtk::Window, v: &WebView) {
    let d = Dialog::with_buttons(
        Some("Browser preferences and sites"),
        Some(parent),
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        &[("Close", R::Close)],
    );
    d.set_default_size(600, 560);
    let scroller = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let area = gtk::Box::new(gtk::Orientation::Vertical, 6);
    area.set_border_width(10);
    scroller.add(&area);
    d.content_area().pack_start(&scroller, true, true, 0);

    let input = gtk::Entry::new();
    input.set_placeholder_text(Some("Bookmark URL"));
    input.set_text(&v.uri().and_then(|x| clean_bookmark(&x)).unwrap_or_default());
    let marks = gtk::ComboBoxText::new();
    let recent = gtk::ComboBoxText::new();
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search recent sites"));
    let remember = gtk::CheckButton::with_label(
        "Remember last 50 site origins on disk (no paths or queries)",
    );
    let message = gtk::Label::new(None);
    message.set_xalign(0.0);
    message.set_line_wrap(true);

    area.add(&gtk::Label::new(Some(
        "Bookmarks save paths locally. Query and fragment are removed.",
    )));
    area.add(&marks);
    area.add(&input);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    area.add(&actions);
    area.add(&remember);
    area.add(&search);
    area.add(&recent);
    let history = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    area.add(&history);

    area.add(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let search_hdr = gtk::Label::new(Some("Address bar search engine (suggestions stay off)"));
    search_hdr.set_xalign(0.0);
    area.add(&search_hdr);
    let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let engine_box = gtk::ComboBoxText::new();
    for eng in SearchEngine::ALL {
        engine_box.append(Some(eng.id()), eng.label());
    }
    let custom_search = gtk::Entry::new();
    custom_search.set_placeholder_text(Some("https://search.example.org/?q={query}"));
    search_row.pack_start(&engine_box, false, false, 0);
    search_row.pack_start(&custom_search, true, true, 0);
    area.add(&search_row);
    let search_actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    area.add(&search_actions);

    area.add(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let block_toggle = gtk::CheckButton::with_label(
        "Enable native content blocking (WebKit does not report block counts)",
    );
    area.add(&block_toggle);
    let exc_entry = gtk::Entry::new();
    exc_entry.set_placeholder_text(Some("Exception hosts, comma-separated (e.g. example.org)"));
    area.add(&exc_entry);
    let rules_hdr = gtk::Label::new(Some("Custom rules (one per line; max 500; unsupported rules skipped)"));
    rules_hdr.set_xalign(0.0);
    area.add(&rules_hdr);
    let rules_view = gtk::TextView::new();
    rules_view.set_wrap_mode(gtk::WrapMode::None);
    let rules_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    rules_scroll.set_min_content_height(68);
    rules_scroll.set_shadow_type(gtk::ShadowType::In);
    rules_scroll.add(&rules_view);
    area.add(&rules_scroll);
    let block_actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    area.add(&block_actions);

    area.add(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let settings = WebViewExt::settings(v).unwrap();
    for (label, read, write) in [
        (
            "Block automatic images (this tab)",
            SettingsExt::is_auto_load_images as fn(&webkit2gtk::Settings) -> bool,
            SettingsExt::set_auto_load_images as fn(&webkit2gtk::Settings, bool),
        ),
        (
            "Disable JavaScript (this tab)",
            SettingsExt::enables_javascript,
            SettingsExt::set_enable_javascript,
        ),
    ] {
        let toggle = gtk::CheckButton::with_label(label);
        toggle.set_active(!read(&settings));
        let options = settings.clone();
        toggle.connect_toggled(move |b| write(&options, !b.is_active()));
        area.add(&toggle);
    }
    area.add(&message);

    for (row, name, id) in [
        (&actions, "Add", 1),
        (&actions, "Update", 2),
        (&actions, "Remove", 3),
        (&actions, "Open address", 4),
        (&history, "Open site", 5),
        (&history, "Clear history", 6),
        (&history, "Apply preference", 7),
        (&search_actions, "Save search", 8),
        (&block_actions, "Apply blocking", 9),
        (&block_actions, "Toggle current site exception", 10),
    ] {
        let dialog = d.downgrade();
        super::button(row, name, move || {
            if let Some(d) = dialog.upgrade() {
                d.response(R::Other(id))
            }
        });
    }
    let entry = input.clone();
    marks.connect_changed(move |m| {
        if let Some(x) = m.active_text() {
            entry.set_text(&x)
        }
    });
    let rules_buf = rules_view.buffer().unwrap();
    let refresh = |data: &Library| {
        marks.remove_all();
        for s in &data.bookmarks {
            marks.append_text(s)
        }
        remember.set_active(data.remember);
        search.set_text("");
        recent.remove_all();
        for s in &data.recent {
            recent.append_text(s)
        }
        engine_box.set_active_id(Some(data.search_engine.id()));
        custom_search.set_text(&data.custom_search);
        block_toggle.set_active(data.block_enabled);
        exc_entry.set_text(&data.block_exceptions.join(", "));
        rules_buf.set_text(&data.custom_rules.join("\n"));
    };
    refresh(&store.snapshot());
    let list = recent.clone();
    let items = Rc::new(RefCell::new(store.snapshot().recent));
    let results = items.clone();
    search.connect_search_changed(move |e| {
        list.remove_all();
        for s in results
            .borrow()
            .iter()
            .filter(|x| x.contains(&e.text().to_lowercase()))
        {
            list.append_text(s)
        }
    });
    d.show_all();
    while let R::Other(id) = d.run() {
        let index = marks.active().map(|x| x as usize);
        let mut filter_changed = false;
        let res: Result<(), &'static str> = match id {
            4 | 5 => {
                let raw = if id == 4 {
                    input.text()
                } else {
                    recent.active_text().unwrap_or_default()
                };
                if let Some(u) = web(&raw) {
                    v.load_uri(u.as_str());
                    break;
                }
                Err("Select or enter a valid web address")
            }
            6 => store.clear_history(),
            7 => store.set_remember(remember.is_active()),
            8 => {
                let eng = engine_box
                    .active_id()
                    .and_then(|s| SearchEngine::from_id(&s))
                    .unwrap_or_default();
                store.set_search(eng, &custom_search.text())
            }
            9 => {
                let text = rules_buf
                    .text(&rules_buf.start_iter(), &rules_buf.end_iter(), false)
                    .unwrap_or_default();
                filter_changed = true;
                store.set_filter_prefs(block_toggle.is_active(), &exc_entry.text(), &text)
            }
            10 => {
                filter_changed = true;
                store
                    .toggle_site_exception(v.uri().as_deref().unwrap_or(""))
                    .map(|_| ())
            }
            1 => store.add_bookmark(&input.text()),
            2 => match index {
                Some(i) => store.update_bookmark(i, &input.text()),
                None => Err("Select a bookmark first"),
            },
            3 => match index {
                Some(i) => store.remove_bookmark(i),
                None => Err("Select a bookmark first"),
            },
            _ => continue,
        };
        if let Err(err) = res {
            message.set_text(err);
            continue;
        }
        let data = store.snapshot();
        items.replace(data.recent.clone());
        refresh(&data);
        message.set_text(if filter_changed {
            "Saved locally · Reload page to apply updated filter"
        } else {
            "Saved locally"
        });
    }
    d.close();
}
