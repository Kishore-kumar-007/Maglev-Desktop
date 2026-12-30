// Linux-only native controls. WebKit never receives the library or its path.
use super::web;
use gtk::{prelude::*, Dialog, ResponseType as R};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, path::PathBuf, rc::Rc};
use webkit2gtk::{LoadEvent, SettingsExt, WebView, WebViewExt};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Library {
    bookmarks: Vec<String>,
    remember: bool,
    recent: Vec<String>,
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

pub(super) struct Sites {
    path: PathBuf,
    data: RefCell<Library>,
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
            || data.bookmarks.iter().any(|s| clean(s).as_ref() != Some(s))
            || data
                .recent
                .iter()
                .any(|s| web(s).is_none_or(|u| u.origin().ascii_serialization() != *s))
        {
            return None;
        }
        Some(Rc::new(Self {
            path,
            data: RefCell::new(data),
        }))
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
        d.set_default_size(580, -1);
        let area = d.content_area();
        area.set_spacing(6);
        area.set_border_width(10);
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
        let settings = WebViewExt::settings(v).unwrap();
        for (label, read, write) in [
            (
                "Block automatic images",
                SettingsExt::is_auto_load_images as fn(&webkit2gtk::Settings) -> bool,
                SettingsExt::set_auto_load_images as fn(&webkit2gtk::Settings, bool),
            ),
            (
                "Disable JavaScript",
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
        area.add(&gtk::Label::new(Some(
            "Content controls apply to this tab. Reload to apply to the current page.",
        )));
        area.add(&message);
        for (row, name, id) in [
            (&actions, "Add", 1),
            (&actions, "Update", 2),
            (&actions, "Remove", 3),
            (&actions, "Open address", 4),
            (&history, "Open site", 5),
            (&history, "Clear history", 6),
            (&history, "Apply preference", 7),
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
        };
        refresh(&self.data.borrow());
        let list = recent.clone();
        let store = &self.data;
        // Keep search state local to this dialog.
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
            let data = self.data.borrow();
            items.replace(data.recent.clone());
            refresh(&data);
            message.set_text("Saved locally");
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
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("sites.json");
    let sites = Sites::load(path.clone()).unwrap();
    let mut data = Library {
        remember: true,
        ..Default::default()
    };
    let raw = "https://example.org/a?token=sensitive#frag";
    data.visit(raw);
    data.bookmarks.push(clean(raw).unwrap());
    sites.save(data).unwrap();
    let restored = Sites::load(path.clone()).unwrap();
    assert_eq!(restored.data.borrow().recent, ["https://example.org"]);
    assert_eq!(restored.data.borrow().bookmarks, ["https://example.org/a"]);
    restored.save(Library::default()).unwrap();
    assert!(Sites::load(path.clone())
        .unwrap()
        .data
        .borrow()
        .recent
        .is_empty());
    std::fs::write(&path, b"broken").unwrap();
    assert!(Sites::load(path.clone()).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), b"broken");
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
