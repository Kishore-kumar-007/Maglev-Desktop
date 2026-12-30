// Linux-only native controls. WebKit never receives the library or its path.
use super::super::filters::{
    normalize_exception_host, MAX_CUSTOM_RULES, MAX_EXCEPTIONS,
};
use super::super::input::{validate_custom_template, SearchEngine};
use super::web;
use gtk::{prelude::*, Dialog, ResponseType as R};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, path::PathBuf, rc::Rc};
use webkit2gtk::{LoadEvent, SettingsExt, WebView, WebViewExt};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Library {
    bookmarks: Vec<String>,
    remember: bool,
    recent: Vec<String>,
    search_engine: SearchEngine,
    custom_search: String,
    block_enabled: bool,
    block_exceptions: Vec<String>,
    custom_rules: Vec<String>,
}

impl Default for Library {
    fn default() -> Self {
        Self {
            bookmarks: Vec::new(),
            remember: false,
            recent: Vec::new(),
            search_engine: SearchEngine::DuckDuckGo,
            custom_search: String::new(),
            block_enabled: true,
            block_exceptions: Vec::new(),
            custom_rules: Vec::new(),
        }
    }
}

fn clean(raw: &str) -> Option<String> {
    let mut u = web(raw)?;
    u.set_query(None);
    u.set_fragment(None);
    (u.as_str().len() <= 2048).then(|| u.to_string())
}

impl Library {
    fn visit(&mut self, raw: &str) -> bool {
        if !self.remember {
            return false;
        }
        let Some(url) = web(raw) else { return false };
        let origin = url.origin().ascii_serialization();
        if self.recent.first() == Some(&origin) {
            return false;
        }
        self.recent.retain(|s| s != &origin);
        self.recent.insert(0, origin);
        self.recent.truncate(50);
        true
    }
}

pub(super) type FilterChangeCb = Box<dyn Fn(bool, Vec<String>, Vec<String>)>;

pub(super) struct Sites {
    path: PathBuf,
    data: RefCell<Library>,
    on_filter_change: RefCell<Option<FilterChangeCb>>,
}
impl Sites {
    pub(super) fn load(path: PathBuf) -> Option<Rc<Self>> {
        let data: Library = match std::fs::metadata(&path) {
            Ok(m) if m.len() <= 2_000_000 => {
                serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Library::default(),
            _ => return None,
        };
        if data.bookmarks.len() > 200
            || data.recent.len() > 50
            || data.block_exceptions.len() > MAX_EXCEPTIONS
            || data.custom_rules.len() > MAX_CUSTOM_RULES
            || data.custom_search.len() > 1024
            || data.custom_rules.iter().any(|r| r.len() > 512)
            || data.bookmarks.iter().any(|s| clean(s).as_ref() != Some(s))
            || data
                .recent
                .iter()
                .any(|s| web(s).is_none_or(|u| u.origin().ascii_serialization() != *s))
            || data
                .block_exceptions
                .iter()
                .any(|h| normalize_exception_host(h).as_ref() != Some(h))
        {
            return None;
        }
        Some(Rc::new(Self {
            path,
            data: RefCell::new(data),
            on_filter_change: RefCell::new(None),
        }))
    }

    pub(super) fn search_config(&self) -> (SearchEngine, String) {
        let d = self.data.borrow();
        (d.search_engine, d.custom_search.clone())
    }

    pub(super) fn filter_config(&self) -> (bool, Vec<String>, Vec<String>) {
        let d = self.data.borrow();
        (
            d.block_enabled,
            d.block_exceptions.clone(),
            d.custom_rules.clone(),
        )
    }

    pub(super) fn is_excepted(&self, raw: &str) -> bool {
        let Some(host) = web(raw).and_then(|u| u.host_str().and_then(normalize_exception_host)) else {
            return false;
        };
        let d = self.data.borrow();
        if !d.block_enabled {
            return false;
        }
        d.block_exceptions
            .iter()
            .any(|e| host == *e || host.ends_with(&format!(".{e}")))
    }

    pub(super) fn set_on_filter_change(&self, cb: FilterChangeCb) {
        self.on_filter_change.replace(Some(cb));
    }

    pub(super) fn config_dir(&self) -> Option<PathBuf> {
        self.path.parent().map(PathBuf::from)
    }

    fn save(&self, data: Library) -> Result<(), ()> {
        let bytes = serde_json::to_vec(&data).map_err(|_| ())?;
        std::fs::create_dir_all(self.path.parent().ok_or(())?).map_err(|_| ())?;
        gtk::gio::File::for_path(&self.path)
            .replace_contents(
                &bytes,
                None,
                false,
                gtk::gio::FileCreateFlags::PRIVATE | gtk::gio::FileCreateFlags::REPLACE_DESTINATION,
                gtk::gio::Cancellable::NONE,
            )
            .map_err(|_| ())?;
        self.data.replace(data);
        Ok(())
    }

    fn notify_filter(&self) {
        if let Some(cb) = self.on_filter_change.borrow().as_ref() {
            let (enabled, exc, rules) = self.filter_config();
            cb(enabled, exc, rules);
        }
    }

    pub(super) fn attach(
        self: &Rc<Self>,
        bar: &gtk::Box,
        win: &gtk::Window,
        v: &WebView,
        status: &gtk::Label,
    ) -> gtk::Button {
        let store = self.clone();
        let s = status.clone();
        v.connect_load_changed(move |v, event| {
            if event == LoadEvent::Committed {
                let mut data = store.data.borrow().clone();
                if data.visit(v.uri().as_deref().unwrap_or("")) && store.save(data).is_err() {
                    s.set_text("Could not save site history")
                }
            }
        });
        let store = self.clone();
        let parent = win.downgrade();
        let view = v.downgrade();
        super::button(bar, "Sites", move || {
            if let (Some(w), Some(v)) = (parent.upgrade(), view.upgrade()) {
                store.dialog(&w, &v)
            }
        })
    }

    fn dialog(&self, parent: &gtk::Window, v: &WebView) {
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
        input.set_text(&v.uri().and_then(|x| clean(&x)).unwrap_or_default());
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

        // Unified address bar search engine controls.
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

        // Content blocking controls (WebKit UserContentFilterStore).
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
        refresh(&self.data.borrow());
        let list = recent.clone();
        let store = &self.data;
        let items = Rc::new(RefCell::new(store.borrow().recent.clone()));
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
            let mut data = self.data.borrow().clone();
            let index = marks.active().map(|x| x as usize);
            let mut filter_changed = false;
            if id == 4 || id == 5 {
                let raw = if id == 4 {
                    input.text()
                } else {
                    recent.active_text().unwrap_or_default()
                };
                if let Some(u) = web(&raw) {
                    v.load_uri(u.as_str());
                    break;
                }
                message.set_text("Select or enter a valid web address");
                continue;
            }
            if id == 6 {
                data.recent.clear()
            } else if id == 7 {
                data.remember = remember.is_active()
            } else if id == 8 {
                let eng = engine_box
                    .active_id()
                    .and_then(|s| SearchEngine::from_id(&s))
                    .unwrap_or_default();
                let tmpl = custom_search.text().trim().to_string();
                if eng == SearchEngine::Custom || !tmpl.is_empty() {
                    if let Err(err) = validate_custom_template(&tmpl) {
                        message.set_text(err);
                        continue;
                    }
                }
                data.search_engine = eng;
                data.custom_search = tmpl;
            } else if id == 9 {
                let mut excs = Vec::new();
                let mut invalid_exc = false;
                for part in exc_entry.text().split([',', ';', ' ', '\n']) {
                    let t = part.trim();
                    if t.is_empty() {
                        continue;
                    }
                    match normalize_exception_host(t) {
                        Some(h) if !excs.contains(&h) => excs.push(h),
                        Some(_) => {}
                        None => {
                            invalid_exc = true;
                            break;
                        }
                    }
                }
                if invalid_exc || excs.len() > MAX_EXCEPTIONS {
                    message.set_text("Invalid exception host or limit (200) reached");
                    continue;
                }
                let text = rules_buf
                    .text(&rules_buf.start_iter(), &rules_buf.end_iter(), false)
                    .unwrap_or_default();
                let rules: Vec<String> = text
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(str::to_string)
                    .collect();
                if rules.len() > MAX_CUSTOM_RULES || rules.iter().any(|r| r.len() > 512) {
                    message.set_text("Too many custom rules (max 500, 512 chars each)");
                    continue;
                }
                data.block_enabled = block_toggle.is_active();
                data.block_exceptions = excs;
                data.custom_rules = rules;
                filter_changed = true;
            } else if id == 10 {
                let Some(host) = v
                    .uri()
                    .and_then(|u| web(&u))
                    .and_then(|u| u.host_str().and_then(normalize_exception_host))
                else {
                    message.set_text("Open a web page first to toggle a site exception");
                    continue;
                };
                if let Some(pos) = data.block_exceptions.iter().position(|h| h == &host) {
                    data.block_exceptions.remove(pos);
                } else if data.block_exceptions.len() < MAX_EXCEPTIONS {
                    data.block_exceptions.push(host);
                } else {
                    message.set_text("Exception limit reached");
                    continue;
                }
                filter_changed = true;
            } else {
                if id != 1 {
                    let Some(i) = index.filter(|i| *i < data.bookmarks.len()) else {
                        message.set_text("Select a bookmark first");
                        continue;
                    };
                    data.bookmarks.remove(i);
                }
                if id != 3 {
                    let Some(s) = clean(&input.text()) else {
                        message.set_text("Invalid or overly long address");
                        continue;
                    };
                    if data.bookmarks.contains(&s) || data.bookmarks.len() >= 200 {
                        message.set_text("Duplicate bookmark or limit reached");
                        continue;
                    }
                    data.bookmarks.insert(0, s);
                }
            }
            if self.save(data).is_err() {
                message.set_text("Could not save browser preferences");
                continue;
            }
            if filter_changed {
                self.notify_filter();
            }
            let data = self.data.borrow();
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
}

#[test]
fn privacy_defaults() {
    let mut lib = Library::default();
    let raw = "https://example.org/file?secret=123#private";
    assert!(!lib.visit(raw));
    assert_eq!(clean(raw).unwrap(), "https://example.org/file");
    lib.remember = true;
    assert!(lib.visit(raw));
    assert!(!lib.visit(raw));
    assert_eq!(lib.recent, ["https://example.org"]);
    for i in 0..70 {
        assert!(lib.visit(&format!("https://{i}.example.org")))
    }
    assert_eq!(lib.recent.len(), 50);
    assert!(clean("https://a:b@example.org").is_none());
}

#[test]
fn site_file_roundtrip_and_invalid_data() {
    let dir = std::env::temp_dir().join(format!("maglev-sites-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("sites.json");
    let sites = Sites::load(path.clone()).unwrap();
    let mut data = Library {
        remember: true,
        search_engine: SearchEngine::Brave,
        block_enabled: true,
        block_exceptions: vec!["example.org".into()],
        custom_rules: vec!["/blocked-ad.js".into()],
        ..Default::default()
    };
    let raw = "https://example.org/a?token=sensitive#frag";
    data.visit(raw);
    data.bookmarks.push(clean(raw).unwrap());
    sites.save(data).unwrap();
    let restored = Sites::load(path.clone()).unwrap();
    assert_eq!(restored.data.borrow().recent, ["https://example.org"]);
    assert_eq!(restored.data.borrow().bookmarks, ["https://example.org/a"]);
    assert_eq!(restored.search_config().0, SearchEngine::Brave);
    assert_eq!(restored.filter_config().1, vec!["example.org"]);
    assert_eq!(restored.filter_config().2, vec!["/blocked-ad.js"]);
    // Backward compatibility with v0.3.x sites.json lacking search/filter fields.
    std::fs::write(
        &path,
        br#"{"bookmarks":["https://example.org/"],"remember":false,"recent":[]}"#,
    )
    .unwrap();
    let legacy = Sites::load(path.clone()).unwrap();
    assert_eq!(legacy.search_config().0, SearchEngine::DuckDuckGo);
    assert!(legacy.filter_config().0);
    std::fs::write(&path, b"broken").unwrap();
    assert!(Sites::load(path.clone()).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), b"broken");
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
