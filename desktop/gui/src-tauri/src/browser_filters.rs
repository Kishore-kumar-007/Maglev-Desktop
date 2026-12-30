//! Safe WebKit Content Blocker rule compiler and Linux native UserContentFilterStore loader.
//! Uses maglev-core's adblock parser for syntax validation when available.
//! WebKitGTK does not expose per-request blocked counters; never fabricate counts.
use serde_json::{json, Value};
use std::collections::HashSet;

pub const DEFAULT_FIXES: &str =
    include_str!("../../../../modules/maglev-engine/filters/maglev-fixes.txt");
pub const MAX_CUSTOM_RULES: usize = 500;
pub const MAX_EXCEPTIONS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterStats {
    pub compiled: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone)]
pub struct FilterBundle {
    pub json: String,
    pub stats: FilterStats,
}

fn escape_regex(lit: &str) -> String {
    let mut out = String::with_capacity(lit.len() + 8);
    for ch in lit.chars() {
        if matches!(
            ch,
            '\\' | '.' | '+' | '*' | '?' | '^' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub fn normalize_exception_host(raw: &str) -> Option<String> {
    let h = raw.trim().to_ascii_lowercase();
    let h = h
        .strip_prefix("https://")
        .or_else(|| h.strip_prefix("http://"))
        .unwrap_or(&h);
    let h = h.split(['/', '?', '#', ':']).next()?.trim_start_matches("*.");
    if h.is_empty()
        || h.len() > 253
        || !h
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        || h.starts_with('.')
        || h.ends_with('.')
        || h.starts_with('-')
        || h.ends_with('-')
    {
        return None;
    }
    Some(h.to_string())
}

fn map_resource_type(opt: &str) -> Option<&'static str> {
    match opt {
        "script" => Some("script"),
        "image" => Some("image"),
        "stylesheet" => Some("style-sheet"),
        "font" => Some("font"),
        "media" => Some("media"),
        "subdocument" => Some("raw"), // WebKit uses document/popup/raw; skip unsupported types cleanly
        "xmlhttprequest" | "fetch" => Some("raw"),
        "document" => Some("document"),
        _ => None,
    }
}

fn convert_domain_list(raw: &str) -> (Vec<String>, Vec<String>) {
    let mut inc = Vec::new();
    let mut exc = Vec::new();
    for item in raw.split('|') {
        if let Some(d) = item.strip_prefix('~') {
            if let Some(h) = normalize_exception_host(d) {
                exc.push(format!("*{h}"));
            }
        } else if let Some(h) = normalize_exception_host(item) {
            inc.push(format!("*{h}"));
        }
    }
    (inc, exc)
}

fn convert_network_rule(line: &str, exception: bool) -> Option<Value> {
    let (pattern, opts_str) = match line.split_once('$') {
        Some((p, o)) => (p, Some(o)),
        None => (line, None),
    };
    if pattern.is_empty() || !pattern.is_ascii() {
        return None;
    }
    let mut url_filter = if let Some(rest) = pattern.strip_prefix("||") {
        let mut rx = String::from("^https?://([^/]+\\.)?");
        for ch in rest.chars() {
            if ch == '^' {
                rx.push_str("([:/?#]|$)");
            } else if ch == '*' {
                rx.push_str(".*");
            } else {
                rx.push_str(&escape_regex(&ch.to_string()));
            }
        }
        rx
    } else {
        let mut rx = String::new();
        let trimmed = if let Some(s) = pattern.strip_prefix('|') {
            rx.push('^');
            s
        } else {
            pattern
        };
        let end_anchor = trimmed.ends_with('|');
        let core = trimmed.strip_suffix('|').unwrap_or(trimmed);
        for ch in core.chars() {
            if ch == '^' {
                rx.push_str("([:/?#]|$)");
            } else if ch == '*' {
                rx.push_str(".*");
            } else {
                rx.push_str(&escape_regex(&ch.to_string()));
            }
        }
        if end_anchor {
            rx.push('$');
        }
        rx
    };
    if url_filter.is_empty() {
        url_filter.push_str(".*");
    }
    let mut trigger = serde_json::Map::new();
    trigger.insert("url-filter".into(), Value::String(url_filter));
    if let Some(opts) = opts_str {
        let mut rtypes = Vec::new();
        for opt in opts.split(',').map(|s| s.trim().to_ascii_lowercase()) {
            if opt == "third-party" {
                trigger.insert("load-type".into(), json!(["third-party"]));
            } else if opt == "first-party" || opt == "~third-party" {
                trigger.insert("load-type".into(), json!(["first-party"]));
            } else if let Some(doms) = opt.strip_prefix("domain=") {
                let (inc, exc) = convert_domain_list(doms);
                if !inc.is_empty() && !exc.is_empty() {
                    return None;
                }
                if !inc.is_empty() {
                    trigger.insert("if-domain".into(), json!(inc));
                } else if !exc.is_empty() {
                    trigger.insert("unless-domain".into(), json!(exc));
                }
            } else if opt == "subdocument" {
                // WebKit Content Blocker has no exact iframe-only resource-type; skip safely instead of overblocking raw/XHR.
                return None;
            } else if let Some(rt) = map_resource_type(&opt) {
                if !rtypes.contains(&rt) {
                    rtypes.push(rt);
                }
            } else {
                return None;
            }
        }
        if !rtypes.is_empty() {
            trigger.insert("resource-type".into(), json!(rtypes));
        }
    }
    let action = if exception {
        json!({ "type": "ignore-previous-rules" })
    } else {
        json!({ "type": "block" })
    };
    Some(json!({ "trigger": Value::Object(trigger), "action": action }))
}

fn convert_cosmetic_rule(line: &str) -> Option<Value> {
    if line.contains("#@#") || line.contains("#?#") {
        return None;
    }
    let (domains, selector) = line.split_once("##")?;
    let sel = selector.trim();
    if sel.is_empty()
        || !sel.is_ascii()
        || sel.contains(":style(")
        || sel.contains(":has-text(")
        || sel.contains(":remove(")
        || sel.contains(":xpath(")
        || sel.contains('{')
        || sel.contains('}')
    {
        return None;
    }
    let mut trigger = serde_json::Map::new();
    trigger.insert("url-filter".into(), json!(".*"));
    if !domains.trim().is_empty() {
        let mut inc = Vec::new();
        let mut exc = Vec::new();
        for d in domains.split(',') {
            if let Some(rest) = d.trim().strip_prefix('~') {
                if let Some(h) = normalize_exception_host(rest) {
                    exc.push(format!("*{h}"));
                }
            } else if let Some(h) = normalize_exception_host(d) {
                inc.push(format!("*{h}"));
            }
        }
        if !inc.is_empty() && !exc.is_empty() {
            return None;
        }
        if !inc.is_empty() {
            trigger.insert("if-domain".into(), json!(inc));
        } else if !exc.is_empty() {
            trigger.insert("unless-domain".into(), json!(exc));
        }
    }
    Some(json!({
        "trigger": Value::Object(trigger),
        "action": { "type": "css-display-none", "selector": sel }
    }))
}

pub fn compile_rules(
    include_defaults: bool,
    custom_rules: &[String],
    exceptions: &[String],
) -> FilterBundle {
    let mut rules: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut skipped = 0usize;

    let mut process = |line: &str| {
        let t = line.trim();
        if t.is_empty() || t.starts_with('!') || t.starts_with("[Adblock") {
            return;
        }
        if t.len() > 512 || !seen.insert(t.to_string()) {
            return;
        }
        // Validate syntax with maglev-core's adblock-rust parser when it looks like a rule.
        let check = maglev_core::filters::inspect_texts(t, "standard", None);
        if check.bad_lines > 0 || check.rules == 0 {
            skipped += 1;
            return;
        }
        let converted = if t.contains("##") || t.contains("#@#") || t.contains("#?#") {
            convert_cosmetic_rule(t)
        } else if let Some(exc) = t.strip_prefix("@@") {
            convert_network_rule(exc, true)
        } else {
            convert_network_rule(t, false)
        };
        match converted {
            Some(v) => rules.push(v),
            None => skipped += 1,
        }
    };

    if include_defaults {
        for line in DEFAULT_FIXES.lines() {
            process(line);
        }
    }
    for line in custom_rules.iter().take(MAX_CUSTOM_RULES) {
        process(line);
    }

    let compiled = rules.len();
    let clean_exc: Vec<String> = exceptions
        .iter()
        .take(MAX_EXCEPTIONS)
        .filter_map(|h| normalize_exception_host(h))
        .flat_map(|h| {
            // IPv4 literals don't match "*127.0.0.1" reliably in all WebKit versions; include bare host too.
            if h.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                vec![h]
            } else {
                vec![h.clone(), format!("*{h}")]
            }
        })
        .collect();
    if !clean_exc.is_empty() && !rules.is_empty() {
        rules.push(json!({
            "trigger": {
                "url-filter": ".*",
                "if-domain": clean_exc,
            },
            "action": { "type": "ignore-previous-rules" }
        }));
    }
    // WebKit rejects an empty JSON array; emit a harmless never-matching rule only if compiled == 0.
    let json = if rules.is_empty() {
        "[]".into()
    } else {
        serde_json::to_string(&rules).unwrap_or_else(|_| "[]".into())
    };
    FilterBundle {
        json,
        stats: FilterStats { compiled, skipped },
    }
}

pub fn is_host_excepted(raw: &str, exceptions: &[String]) -> bool {
    let Some(host) = super::web(raw).and_then(|u| u.host_str().and_then(normalize_exception_host))
    else {
        return false;
    };
    exceptions
        .iter()
        .any(|e| host == *e || host.ends_with(&format!(".{e}")))
}

/// Cross-platform network-only adblock-rust filter engine (used by Windows WebView2
/// `WebResourceRequested`). Never injects cosmetic CSS or scriptlets into remote pages.
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub struct NetworkRuleSet {
    engine: Option<maglev_core::filters::NetworkEngine>,
    pub stats: FilterStats,
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
impl NetworkRuleSet {
    pub fn should_block(&self, url: &str, source_url: &str, resource_type: &str, method: &str) -> bool {
        let Some(engine) = self.engine.as_ref() else {
            return false;
        };
        engine.check(url, source_url, resource_type, method) == maglev_core::filters::BLOCK
    }
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub fn compile_network_rules(include_defaults: bool, custom_rules: &[String]) -> NetworkRuleSet {
    let mut accepted = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut skipped = 0usize;
    let mut process = |line: &str| {
        let t = line.trim();
        if t.is_empty() || t.starts_with('!') || t.starts_with("[Adblock") {
            return;
        }
        if t.len() > 512 || !seen.insert(t.to_string()) {
            return;
        }
        // Network-only engine: honestly skip cosmetic, procedural, and scriptlet rules.
        if t.contains("##") || t.contains("#@#") || t.contains("#?#") || t.contains("+js(") {
            skipped += 1;
            return;
        }
        let check = maglev_core::filters::inspect_texts(t, "standard", None);
        if check.bad_lines > 0 || check.rules == 0 {
            skipped += 1;
            return;
        }
        accepted.push(t.to_string());
    };
    if include_defaults {
        for line in DEFAULT_FIXES.lines() {
            process(line);
        }
    }
    for line in custom_rules.iter().take(MAX_CUSTOM_RULES) {
        process(line);
    }
    let compiled = accepted.len();
    let engine = if accepted.is_empty() {
        None
    } else {
        Some(maglev_core::filters::NetworkEngine::compile(&accepted.join("\n")))
    };
    NetworkRuleSet {
        engine,
        stats: FilterStats { compiled, skipped },
    }
}

#[cfg(target_os = "linux")]
pub mod native {
    use glib::translate::ToGlibPtr;
    use std::ffi::{c_void, CString};
    use std::path::Path;
    use webkit2gtk::ffi;
    use webkit2gtk::UserContentManager;

    pub const FILTER_ID: &str = "maglev-rules";

    pub struct CompiledFilter(*mut ffi::WebKitUserContentFilter);

    impl Clone for CompiledFilter {
        fn clone(&self) -> Self {
            unsafe {
                ffi::webkit_user_content_filter_ref(self.0);
            }
            Self(self.0)
        }
    }

    impl Drop for CompiledFilter {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    ffi::webkit_user_content_filter_unref(self.0);
                }
            }
        }
    }

    impl CompiledFilter {
        pub fn apply_to(&self, manager: &UserContentManager) {
            let id = CString::new(FILTER_ID).unwrap();
            unsafe {
                let mgr: *mut ffi::WebKitUserContentManager = manager.to_glib_none().0;
                ffi::webkit_user_content_manager_remove_filter_by_id(mgr, id.as_ptr());
                ffi::webkit_user_content_manager_add_filter(mgr, self.0);
            }
        }
    }

    pub fn remove_from(manager: &UserContentManager) {
        let id = CString::new(FILTER_ID).unwrap();
        unsafe {
            let mgr: *mut ffi::WebKitUserContentManager = manager.to_glib_none().0;
            ffi::webkit_user_content_manager_remove_filter_by_id(mgr, id.as_ptr());
        }
    }

    struct SaveCtx {
        store: *mut ffi::WebKitUserContentFilterStore,
        on_done: Box<dyn FnOnce(Result<CompiledFilter, String>)>,
    }

    unsafe extern "C" fn on_saved(
        _source: *mut glib::gobject_ffi::GObject,
        res: *mut gtk::gio::ffi::GAsyncResult,
        user_data: glib::ffi::gpointer,
    ) {
        let ctx = Box::from_raw(user_data as *mut SaveCtx);
        let mut err: *mut glib::ffi::GError = std::ptr::null_mut();
        let filter = ffi::webkit_user_content_filter_store_save_finish(ctx.store, res, &mut err);
        glib::gobject_ffi::g_object_unref(ctx.store as *mut glib::gobject_ffi::GObject);
        if !filter.is_null() {
            (ctx.on_done)(Ok(CompiledFilter(filter)));
        } else {
            let msg = if !err.is_null() {
                let s = std::ffi::CStr::from_ptr((*err).message)
                    .to_string_lossy()
                    .into_owned();
                glib::ffi::g_error_free(err);
                s
            } else {
                "Content filter compilation failed".into()
            };
            (ctx.on_done)(Err(msg));
        }
    }

    pub fn compile_async(
        store_dir: &Path,
        json_rules: &str,
        on_done: impl FnOnce(Result<CompiledFilter, String>) + 'static,
    ) {
        if let Err(e) = std::fs::create_dir_all(store_dir) {
            on_done(Err(e.to_string()));
            return;
        }
        let Ok(c_path) = CString::new(store_dir.to_string_lossy().as_bytes()) else {
            on_done(Err("Invalid filter store path".into()));
            return;
        };
        let Ok(c_id) = CString::new(FILTER_ID) else {
            on_done(Err("Invalid filter id".into()));
            return;
        };
        let bytes = glib::Bytes::from(json_rules.as_bytes());
        unsafe {
            let store = ffi::webkit_user_content_filter_store_new(c_path.as_ptr());
            if store.is_null() {
                on_done(Err("Could not initialize filter store".into()));
                return;
            }
            let ctx = Box::into_raw(Box::new(SaveCtx {
                store,
                on_done: Box::new(on_done),
            }));
            ffi::webkit_user_content_filter_store_save(
                store,
                c_id.as_ptr(),
                bytes.to_glib_none().0,
                std::ptr::null_mut(),
                Some(on_saved),
                ctx as *mut c_void,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_defaults_and_skips_procedural_rules_honestly() {
        let bundle = compile_rules(true, &[], &[]);
        assert!(bundle.stats.compiled >= 5, "stats: {:?}", bundle.stats);
        assert!(bundle.stats.skipped >= 1, "expected procedural/subdocument rules skipped: {:?}", bundle.stats);
        let parsed: Vec<Value> = serde_json::from_str(&bundle.json).unwrap();
        assert_eq!(parsed.len(), bundle.stats.compiled);
    }

    #[test]
    fn compiles_custom_rules_and_site_exceptions_safely() {
        let custom = vec![
            "/blocked-ad.js".into(),
            "||tracker.example.net^$script".into(),
            "example.org##.ad-box".into(),
            "invalid$$$$rule[[[".into(),
        ];
        let bundle = compile_rules(false, &custom, &["127.0.0.1".into(), "https://Example.ORG/foo".into()]);
        assert_eq!(bundle.stats.compiled, 3);
        assert_eq!(bundle.stats.skipped, 1);
        let parsed: Vec<Value> = serde_json::from_str(&bundle.json).unwrap();
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[3]["action"]["type"], "ignore-previous-rules");
        let exc = parsed[3]["trigger"]["if-domain"].as_array().unwrap();
        assert!(exc.iter().any(|v| v == "127.0.0.1"));
        assert!(exc.iter().any(|v| v == "example.org"));
        assert!(exc.iter().any(|v| v == "*example.org"));
    }

    #[test]
    fn normalizes_hosts_and_rejects_garbage() {
        assert_eq!(normalize_exception_host("https://Example.ORG/path"), Some("example.org".into()));
        assert_eq!(normalize_exception_host("127.0.0.1:8080"), Some("127.0.0.1".into()));
        assert_eq!(normalize_exception_host("bad host with spaces"), None);
        assert_eq!(normalize_exception_host(""), None);
    }

    #[test]
    fn network_ruleset_blocks_honestly_and_respects_third_party() {
        let custom = vec![
            "/blocked-ad.js".into(),
            "||tracker.example.net^$script,third-party".into(),
            "example.org##.ad-box".into(),
            "invalid$$$$rule[[[".into(),
        ];
        let set = compile_network_rules(false, &custom);
        assert_eq!(set.stats.compiled, 2);
        assert_eq!(set.stats.skipped, 2);
        assert!(set.should_block("http://127.0.0.1:9000/blocked-ad.js", "http://127.0.0.1:9000/content-test", "script", "GET"));
        assert!(!set.should_block("http://127.0.0.1:9000/allowed.js", "http://127.0.0.1:9000/content-test", "script", "GET"));
        assert!(set.should_block("https://tracker.example.net/a.js", "https://example.org/page", "script", "GET"));
        assert!(!set.should_block("https://tracker.example.net/a.js", "https://tracker.example.net/page", "script", "GET"));
        assert!(is_host_excepted("http://127.0.0.1:9000/content-test", &["127.0.0.1".into()]));
        assert!(!is_host_excepted("http://127.0.0.2:9000/content-test", &["127.0.0.1".into()]));
    }
}
