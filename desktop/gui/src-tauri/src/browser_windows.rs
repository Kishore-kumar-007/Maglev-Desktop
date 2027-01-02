//! Native Windows WebView2 isolated browser host (`windows-browser-exp` feature gate).
//!
//! Remote pages run inside a dedicated non-modal Win32 top-level HWND hosting raw
//! `ICoreWebView2Controller` instances backed by a dedicated `ICoreWebView2Environment`,
//! a unique temporary User Data Folder (`%TEMP%\maglev-wv2-<pid>-<nonce>`), and mandatory
//! InPrivate controller options. Zero Wry, zero Tauri IPC, zero host objects, zero web
//! messaging, zero automatic cookie/header forwarding, and fail-closed isolation everywhere.
//!
//! Default builds keep `windows-browser-exp` disabled until physical Windows 10/11 runtime
//! isolation checks pass every gate in `docs/desktop/BROWSER.md`.

use super::filters::{compile_network_rules, is_host_excepted, NetworkRuleSet};
use super::input::{classify_input, url_has_sensitive_query, InputAction, SearchEngine};
use super::provenance::{DownloadProvenance, ProvenanceVerdict};
use super::sites::Sites;
use super::{check_webview2_env_vars, review_banner_text, sanitize_title, web, UNSAFE_WEBVIEW2_ENV_VARS};
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{mpsc, Once},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, Manager, WebviewWindow};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use std::result::Result;
use windows::{
    core::{w, BOOL, HSTRING, Interface, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            Com::{CoInitializeEx, COINIT_APARTMENTTHREADED},
            LibraryLoader::GetModuleHandleW,
            SystemServices::{SS_ENDELLIPSIS, SS_LEFT},
        },
        UI::{
            Controls::*,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::*,
            Shell::{
                DefSubclassProc, RemoveWindowSubclass, SetCurrentProcessExplicitAppUserModelID,
                SetWindowSubclass, ShellExecuteW,
            },
            WindowsAndMessaging::*,
        },
    },
};

const MAX_TABS: usize = 3;
const MAX_CLOSED_HISTORY: usize = 10;
const MIN_WV2_VERSION: (u32, u32, u32, u32) = (1, 0, 1210, 39);
/// Default numeric resource ID embedded by `tauri-build`; confirm on compiled PE in CI.
const ICON_RES_ID: usize = 1;

const WM_MAGLEV_CMD: u32 = WM_APP + 0x41;

const CMD_RETURN: usize = 101;
const CMD_NEW_TAB: usize = 102;
const CMD_CLOSE_TAB: usize = 103;
const CMD_REOPEN: usize = 104;
const CMD_BACK: usize = 105;
const CMD_FORWARD: usize = 106;
const CMD_RELOAD: usize = 107;
const CMD_STOP: usize = 108;
const CMD_GO: usize = 109;
const CMD_EXT: usize = 110;
const CMD_SITES: usize = 111;
const CMD_GRAB: usize = 112;
const CMD_REVIEW_SEND: usize = 113;
const CMD_REVIEW_DISMISS: usize = 114;
const CMD_FOCUS_ADDR: usize = 115;
const CMD_NEXT_TAB: usize = 116;
const CMD_FILES: usize = 118;
const CMD_PREV_TAB: usize = 117;
const CMD_TAB_BASE: usize = 200; // 200..202 select tab
const CMD_TAB_CLOSE_BASE: usize = 220; // 220..222 close tab

const ID_ADDR: usize = 301;
const SUBCLASS_ADDR: usize = 1;
const SUBCLASS_TAB_BASE: usize = 10;

// Sites dialog control IDs
const SITES_LB_MARKS: isize = 401;
const SITES_EDIT_URL: isize = 402;
const SITES_BTN_ADD: isize = 403;
const SITES_BTN_UPD: isize = 404;
const SITES_BTN_REM: isize = 405;
const SITES_BTN_OPEN: isize = 406;
const SITES_CHK_REMEMBER: isize = 407;
const SITES_BTN_CLEAR_HIST: isize = 408;
const SITES_CB_ENGINE: isize = 409;
const SITES_EDIT_CUSTOM: isize = 410;
const SITES_BTN_SAVE_SEARCH: isize = 411;
const SITES_CHK_BLOCK: isize = 412;
const SITES_EDIT_EXC: isize = 413;
const SITES_EDIT_RULES: isize = 414;
const SITES_BTN_APPLY_BLOCK: isize = 415;
const SITES_BTN_TOGGLE_SITE: isize = 416;
const SITES_CHK_NO_IMAGES: isize = 417;
const SITES_CHK_NO_JS: isize = 418;
const SITES_LBL_MSG: isize = 419;
const SITES_BTN_CLOSE: isize = 420;

const CLASS_BROWSER: PCWSTR = w!("MaglevDesktopBrowser");
const CLASS_TAB_HOST: PCWSTR = w!("MaglevDesktopBrowserTab");
const CLASS_SITES: PCWSTR = w!("MaglevDesktopBrowserSites");

static REGISTER_CLASSES: Once = Once::new();

thread_local! {
    static ACTIVE: RefCell<Option<Rc<BrowserWindow>>> = RefCell::new(None);
}

#[derive(Default)]
struct TabTokens {
    nav_starting: i64,
    new_window: i64,
    permission: i64,
    script_dialog: i64,
    basic_auth: i64,
    cert_error: i64,
    ext_uri: i64,
    screen_capture: i64,
    download_starting: i64,
    web_res_requested: i64,
    web_res_response: i64,
    title_changed: i64,
    content_loading: i64,
    nav_completed: i64,
    process_failed: i64,
    accel_key: i64,
}

struct TabState {
    hwnd: HWND,
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    tokens: RefCell<TabTokens>,
    files: RefCell<super::discovery::ResourceStore>,
    requests: RefCell<Vec<windows::core::IUnknown>>,
    provenance: RefCell<DownloadProvenance>,
    title: RefCell<String>,
    url: RefCell<String>,
    pending_review_url: RefCell<Option<String>>,
    loading: Cell<bool>,
    block_images: Cell<bool>,
    disable_js: Cell<bool>,
    next_nav_id: Cell<u64>,
    status_text: RefCell<String>,
}

impl TabState {
    fn revoke_all(&self) {
        let t = std::mem::take(&mut *self.tokens.borrow_mut());
        unsafe {
            let w = &self.webview;
            if t.nav_starting != 0 { let _ = w.remove_NavigationStarting(t.nav_starting); }
            if t.new_window != 0 { let _ = w.remove_NewWindowRequested(t.new_window); }
            if t.permission != 0 { let _ = w.remove_PermissionRequested(t.permission); }
            if t.script_dialog != 0 { let _ = w.remove_ScriptDialogOpening(t.script_dialog); }
            if t.title_changed != 0 { let _ = w.remove_DocumentTitleChanged(t.title_changed); }
            if t.content_loading != 0 { let _ = w.remove_ContentLoading(t.content_loading); }
            if t.nav_completed != 0 { let _ = w.remove_NavigationCompleted(t.nav_completed); }
            if t.process_failed != 0 { let _ = w.remove_ProcessFailed(t.process_failed); }
            if t.web_res_requested != 0 { let _ = w.remove_WebResourceRequested(t.web_res_requested); }
            if let Ok(w2) = w.cast::<ICoreWebView2_2>() {
                if t.web_res_response != 0 { let _ = w2.remove_WebResourceResponseReceived(t.web_res_response); }
            }
            if let Ok(w4) = w.cast::<ICoreWebView2_4>() {
                if t.download_starting != 0 { let _ = w4.remove_DownloadStarting(t.download_starting); }
            }
            if let Ok(w10) = w.cast::<ICoreWebView2_10>() {
                if t.basic_auth != 0 { let _ = w10.remove_BasicAuthenticationRequested(t.basic_auth); }
            }
            if let Ok(w14) = w.cast::<ICoreWebView2_14>() {
                if t.cert_error != 0 { let _ = w14.remove_ServerCertificateErrorDetected(t.cert_error); }
            }
            if let Ok(w18) = w.cast::<ICoreWebView2_18>() {
                if t.ext_uri != 0 { let _ = w18.remove_LaunchingExternalUriScheme(t.ext_uri); }
            }
            if let Ok(w27) = w.cast::<ICoreWebView2_27>() {
                if t.screen_capture != 0 { let _ = w27.remove_ScreenCaptureStarting(t.screen_capture); }
            }
            if t.accel_key != 0 {
                let _ = self.controller.remove_AcceleratorKeyPressed(t.accel_key);
            }
            let _ = w.Stop();
            match self.controller.Close() {
                Ok(()) => stage("controller_closed"),
                Err(e) => record("close_failed", e.code().0),
            }
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
        self.provenance.borrow_mut().clear();
    }
}

struct Controls {
    btn_return: HWND,
    btn_new: HWND,
    btn_close: HWND,
    btn_reopen: HWND,
    lbl_hint: HWND,
    tab_btns: [HWND; MAX_TABS],
    tab_close_btns: [HWND; MAX_TABS],
    btn_back: HWND,
    btn_fwd: HWND,
    btn_reload: HWND,
    btn_stop: HWND,
    edit_addr: HWND,
    btn_go: HWND,
    btn_ext: HWND,
    btn_sites: HWND,
    btn_files: HWND,
    btn_grab: HWND,
    lbl_review: HWND,
    btn_review_send: HWND,
    btn_review_dismiss: HWND,
    lbl_origin: HWND,
    lbl_status: HWND,
    tooltip: HWND,
}

struct BrowserWindow {
    hwnd: HWND,
    parent_hwnd: HWND,
    host: WebviewWindow,
    env: RefCell<Option<ICoreWebView2Environment>>,
    udf_dir: PathBuf,
    controls: RefCell<Option<Controls>>,
    sites: Option<Rc<Sites>>,
    filter_enabled: Cell<bool>,
    filter_exceptions: RefCell<Vec<String>>,
    filter_rules: RefCell<Option<Rc<NetworkRuleSet>>>,
    filter_status: RefCell<String>,
    tabs: RefCell<Vec<Rc<TabState>>>,
    active_tab: Cell<usize>,
    closed_urls: RefCell<Vec<String>>,
    closing: Cell<bool>,
}

fn scale(dpi: i32, px: i32) -> i32 {
    (px * dpi.max(96)) / 96
}

fn check_safe_env() -> Result<(), String> {
    let entries: Vec<(&str, bool)> = UNSAFE_WEBVIEW2_ENV_VARS
        .iter()
        .map(|&v| (v, std::env::var_os(v).is_some()))
        .collect();
    check_webview2_env_vars(&entries)
}

fn parse_wv2_version(s: &str) -> Option<(u32, u32, u32, u32)> {
    let mut parts = s.split_whitespace().next()?.split('.');
    Some((
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ))
}

fn ensure_runtime_version() -> Result<(), String> {
    let mut version_pwstr = PWSTR::null();
    unsafe {
        GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version_pwstr)
            .inspect_err(|e| record("runtime_error", e.code().0)).map_err(|_| "Microsoft Edge WebView2 Runtime (Evergreen) is required for isolated browsing")?;
    }
    let version = take_pwstr(version_pwstr);
    let parsed = parse_wv2_version(&version)
        .ok_or("Could not parse installed WebView2 Runtime version")?;
    if parsed < MIN_WV2_VERSION {
        return Err("WebView2 Runtime 1.0.1210.39 or newer is required for InPrivate isolation".into());
    }
    Ok(())
}

fn create_temp_udf() -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = base.join(format!("maglev-wv2-{}-{nonce:x}", std::process::id()));
    std::fs::create_dir(&dir)
        .map_err(|e| format!("Cannot create temporary browser profile: {e}"))?;
    Ok(dir)
}

fn remove_temp_udf_best_effort(dir: &Path) {
    let is_ours = dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("maglev-wv2-"));
    if !is_ours {
        return;
    }
    let mut failure = E_FAIL.0;
    for _ in 0..5 {
        let result = std::fs::remove_dir_all(dir);
        if result.is_ok() || matches!(dir.try_exists(), Ok(false)) {
            stage("profile_removed");
            return;
        }
        if let Some(code) = result.err().and_then(|e| e.raw_os_error()) {
            failure = windows::core::HRESULT::from_win32(code as u32).0;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    record("profile_pending", failure);
}

use super::trace::{stage, record};
thread_local! {
    static OPENING: Cell<bool> = const { Cell::new(false) };
    static CANCEL: Cell<bool> = const { Cell::new(false) };
}

// The window and both completion callbacks belong to this STA. Keep dispatching
// messages even while waiting, but never block indefinitely in GetMessage.
fn pump<T>(rx: mpsc::Receiver<windows::core::Result<T>>, timeout: &'static str) -> Result<T,String> {
    let start = std::time::Instant::now();
    loop {
        if CANCEL.get() {
            record("cancelled", E_ABORT.0);
            return Err("Browser closed during startup".into());
        }
        match rx.try_recv() {
            Ok(result) => return result.map_err(|e| format!("WebView2 callback failed ({:?})", e.code())),
            Err(mpsc::TryRecvError::Disconnected) => return Err("WebView2 callback disconnected".into()),
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if start.elapsed() >= Duration::from_secs(25) {
            record(timeout, 0x800705b4u32 as i32);
            return Err(format!("{timeout}. Check Evergreen Runtime and retry."));
        }
        unsafe {
            let mut msg = MSG::default();
            if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    PostQuitMessage(msg.wParam.0 as i32);
                    return Err("Application exiting".into());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            } else if MsgWaitForMultipleObjectsEx(None, 50, QS_ALLINPUT, MWMO_INPUTAVAILABLE) == WAIT_FAILED {
                record("pump_failed", windows::core::Error::from_thread().code().0);
                return Err("Browser message dispatch failed".into());
            }
        }
    }
}

fn create_isolated_env(udf_dir: &Path) -> Result<ICoreWebView2Environment, String> {
    let (tx, rx) = mpsc::channel();
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_are_browser_extensions_enabled(false);
        stage("environment_requested");
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(udf_dir.as_os_str()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
                move |hr, env| {
                    let res = (|| {
                        hr?;
                        env.ok_or_else(|| windows::core::Error::from(E_POINTER))
                    })();
                    record("environment_callback", res.as_ref().err().map_or(0, |e| e.code().0));
                    tx.send(res)
                        .map_err(|_| windows::core::Error::from(E_UNEXPECTED))
                },
            )),
        )
        .inspect_err(|e| record("request_failed", e.code().0)).map_err(|e| format!("WebView2 environment failed: {e}"))?;
    }
    pump(rx, "environment_timeout")
}

fn create_inprivate_controller(
    tab_hwnd: HWND,
    env: &ICoreWebView2Environment,
) -> Result<ICoreWebView2Controller, String> {
    // FAIL CLOSED: never fall back to non-private CreateCoreWebView2Controller.
    let env10: ICoreWebView2Environment10 = env
        .cast()
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "WebView2 Runtime lacks ICoreWebView2Environment10 InPrivate support")?;
    let opts = unsafe { env10.CreateCoreWebView2ControllerOptions() }
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot create WebView2 controller options")?;
    unsafe {
        opts.SetIsInPrivateModeEnabled(true)
            .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot enable InPrivate mode")?;
        opts.SetProfileName(&HSTRING::from("maglev-ephemeral"))
            .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot set isolated profile name")?;
    }
    let (tx, rx) = mpsc::channel();
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |hr, ctrl| {
            let res = (|| {
                hr?;
                ctrl.ok_or_else(|| windows::core::Error::from(E_POINTER))
            })();
            record("controller_callback", res.as_ref().err().map_or(0, |e| e.code().0));
            if let Err(mpsc::SendError(Ok(late))) = tx.send(res) {
                unsafe { let _ = late.Close(); }
            }
            Ok(())
        },
    ));
    unsafe {
        stage("controller_requested");
        env10
            .CreateCoreWebView2ControllerWithOptions(tab_hwnd, &opts, &handler)
            .inspect_err(|e| record("request_failed", e.code().0)).map_err(|e| format!("Cannot create InPrivate WebView2 controller ({:?})", e.code()))?;
    }
    pump(rx, "controller_timeout")
}

fn get_window_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied as usize])
    }
}

fn set_window_text(hwnd: HWND, text: &str) {
    let wide = HSTRING::from(text);
    unsafe {
        let _ = SetWindowTextW(hwnd, &wide);
    }
}

fn resource_context_to_adblock(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
        "document"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET {
        "stylesheet"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
        "image"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA {
        "media"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT {
        "font"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        "script"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        || ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
    {
        "xmlhttprequest"
    } else {
        "other"
    }
}

impl BrowserWindow {
    fn reload_filters(&self, enabled: bool, exceptions: Vec<String>, custom: Vec<String>) {
        self.filter_enabled.set(enabled);
        self.filter_exceptions.replace(exceptions);
        if !enabled {
            self.filter_rules.replace(None);
            self.filter_status.replace("Content blocking off".into());
            return;
        }
        let set = compile_network_rules(true, &custom);
        let stats = set.stats.clone();
        if stats.compiled == 0 {
            self.filter_rules.replace(None);
            self.filter_status
                .replace(format!("No active rules ({} skipped)", stats.skipped));
        } else {
            self.filter_rules.replace(Some(Rc::new(set)));
            self.filter_status.replace(format!(
                "Blocking: {} network rules ({} skipped)",
                stats.compiled, stats.skipped
            ));
        }
    }

    fn current_tab(&self) -> Option<Rc<TabState>> {
        let tabs = self.tabs.borrow();
        tabs.get(self.active_tab.get()).cloned()
    }

    fn is_active_tab(&self, tab: &TabState) -> bool {
        self.current_tab().is_some_and(|c| c.hwnd == tab.hwnd)
    }

    fn set_status(&self, tab: &TabState, msg: &str) {
        tab.status_text.replace(msg.to_string());
        if self.is_active_tab(tab) {
            if let Some(c) = self.controls.borrow().as_ref() {
                set_window_text(c.lbl_status, msg);
            }
        }
    }

    fn update_ui(&self) {
        let tabs = self.tabs.borrow();
        let active = self.active_tab.get().min(tabs.len().saturating_sub(1));
        self.active_tab.set(active);
        let can_reopen = !self.closed_urls.borrow().is_empty() && tabs.len() < MAX_TABS;
        if let Some(c) = self.controls.borrow().as_ref() {
            unsafe {
                let _ = EnableWindow(c.btn_new, tabs.len() < MAX_TABS);
                let _ = EnableWindow(c.btn_reopen, can_reopen);
                for i in 0..MAX_TABS {
                    if let Some(t) = tabs.get(i) {
                        let raw = t.title.borrow();
                        let label = if raw.is_empty() {
                            "New tab".to_string()
                        } else {
                            raw.clone()
                        };
                        let prefix = if t.loading.get() {
                            "… "
                        } else if i == active {
                            "• "
                        } else {
                            ""
                        };
                        set_window_text(c.tab_btns[i], &format!("{prefix}{label}"));
                        let _ = ShowWindow(c.tab_btns[i], SW_SHOW);
                        let _ = ShowWindow(c.tab_close_btns[i], SW_SHOW);
                    } else {
                        let _ = ShowWindow(c.tab_btns[i], SW_HIDE);
                        let _ = ShowWindow(c.tab_close_btns[i], SW_HIDE);
                    }
                }
                if let Some(cur) = tabs.get(active) {
                    let mut back = BOOL::default();
                    let mut fwd = BOOL::default();
                    let _ = cur.webview.CanGoBack(&mut back);
                    let _ = cur.webview.CanGoForward(&mut fwd);
                    let _ = EnableWindow(c.btn_back, back.as_bool());
                    let _ = EnableWindow(c.btn_fwd, fwd.as_bool());
                    let u = cur.url.borrow();
                    if let Some(parsed) = web(&u) {
                        set_window_text(c.lbl_origin, &parsed.origin().ascii_serialization());
                    } else {
                        set_window_text(c.lbl_origin, "");
                    }
                    set_window_text(c.lbl_status, &cur.status_text.borrow());
                    if let Some(pending) = cur.pending_review_url.borrow().as_deref() {
                        if let Some(text) = review_banner_text(pending) {
                            set_window_text(c.lbl_review, &text);
                        }
                    }
                }
            }
        }
        drop(tabs);
        self.layout();
    }

    fn layout(&self) {
        let mut rc = RECT::default();
        unsafe {
            if GetClientRect(self.hwnd, &mut rc).is_err() {
                return;
            }
        }
        let dpi = unsafe { GetDpiForWindow(self.hwnd) as i32 }.max(96);
        let cw = (rc.right - rc.left).max(0);
        let ch = (rc.bottom - rc.top).max(0);
        let pad = scale(dpi, 4);
        let h_top = scale(dpi, 30);
        let h_tabs = scale(dpi, 26);
        let h_nav = scale(dpi, 30);
        let has_review = self
            .current_tab()
            .is_some_and(|t| t.pending_review_url.borrow().is_some());
        let h_rev = if has_review { scale(dpi, 30) } else { 0 };
        let h_foot = scale(dpi, 22);

        if let Some(c) = self.controls.borrow().as_ref() {
            unsafe {
                let mut x = pad;
                let y0 = pad;
                for (hwnd, w) in [
                    (c.btn_return, scale(dpi, 126)),
                    (c.btn_new, scale(dpi, 82)),
                    (c.btn_close, scale(dpi, 78)),
                    (c.btn_reopen, scale(dpi, 68)),
                ] {
                    let _ = MoveWindow(hwnd, x, y0, w, h_top - pad, true);
                    x += w + pad;
                }
                let _ = MoveWindow(c.lbl_hint, x + pad, y0 + scale(dpi, 5), (cw - x - pad * 2).max(0), h_top - pad * 2, true);

                let y1 = y0 + h_top;
                let tabs_n = self.tabs.borrow().len().max(1);
                let close_w = scale(dpi, 24);
                let slot_w = ((cw - pad * (MAX_TABS as i32 + 1)) / tabs_n.max(1) as i32)
                    .min(scale(dpi, 260))
                    .max(scale(dpi, 96));
                let mut tx = pad;
                for i in 0..MAX_TABS {
                    let _ = MoveWindow(c.tab_btns[i], tx, y1, (slot_w - close_w).max(40), h_tabs - pad, true);
                    let _ = MoveWindow(c.tab_close_btns[i], tx + (slot_w - close_w).max(40), y1, close_w, h_tabs - pad, true);
                    tx += slot_w + pad;
                }

                let y2 = y1 + h_tabs;
                let left_btns = [
                    (c.btn_back, scale(dpi, 48)),
                    (c.btn_fwd, scale(dpi, 60)),
                    (c.btn_reload, scale(dpi, 58)),
                    (c.btn_stop, scale(dpi, 46)),
                ];
                let right_btns = [
                    (c.btn_go, scale(dpi, 36)),
                    (c.btn_ext, scale(dpi, 62)),
                    (c.btn_sites, scale(dpi, 48)),
                    (c.btn_files, scale(dpi, 52)),
                    (c.btn_grab, scale(dpi, 84)),
                ];
                let mut lx = pad;
                for (hwnd, w) in left_btns {
                    let _ = MoveWindow(hwnd, lx, y2, w, h_nav - pad, true);
                    lx += w + pad;
                }
                let right_total: i32 = right_btns.iter().map(|(_, w)| *w + pad).sum();
                let addr_w = (cw - lx - right_total - pad).max(80);
                let _ = MoveWindow(c.edit_addr, lx, y2 + 1, addr_w, h_nav - pad - 2, true);
                let mut rx = lx + addr_w + pad;
                for (hwnd, w) in right_btns {
                    let _ = MoveWindow(hwnd, rx, y2, w, h_nav - pad, true);
                    rx += w + pad;
                }

                let y3 = y2 + h_nav;
                if has_review {
                    let b1_w = scale(dpi, 128);
                    let b2_w = scale(dpi, 70);
                    let lw = (cw - b1_w - b2_w - pad * 4).max(40);
                    let _ = MoveWindow(c.lbl_review, pad, y3 + scale(dpi, 5), lw, h_rev - pad * 2, true);
                    let _ = MoveWindow(c.btn_review_send, pad * 2 + lw, y3, b1_w, h_rev - pad, true);
                    let _ = MoveWindow(c.btn_review_dismiss, pad * 3 + lw + b1_w, y3, b2_w, h_rev - pad, true);
                    let _ = ShowWindow(c.lbl_review, SW_SHOW);
                    let _ = ShowWindow(c.btn_review_send, SW_SHOW);
                    let _ = ShowWindow(c.btn_review_dismiss, SW_SHOW);
                } else {
                    let _ = ShowWindow(c.lbl_review, SW_HIDE);
                    let _ = ShowWindow(c.btn_review_send, SW_HIDE);
                    let _ = ShowWindow(c.btn_review_dismiss, SW_HIDE);
                }

                let y_web = y3 + h_rev;
                let h_web = (ch - y_web - h_foot).max(0);
                let y_foot = y_web + h_web;
                let origin_w = scale(dpi, 220).min(cw / 3);
                let _ = MoveWindow(c.lbl_origin, pad, y_foot + scale(dpi, 3), origin_w, h_foot - scale(dpi, 4), true);
                let _ = MoveWindow(c.lbl_status, pad * 2 + origin_w, y_foot + scale(dpi, 3), (cw - origin_w - pad * 3).max(0), h_foot - scale(dpi, 4), true);

                let active = self.active_tab.get();
                for (i, t) in self.tabs.borrow().iter().enumerate() {
                    let _ = MoveWindow(t.hwnd, 0, y_web, cw, h_web, true);
                    let _ = t.controller.SetBounds(RECT {
                        left: 0,
                        top: 0,
                        right: cw,
                        bottom: h_web,
                    });
                    let _ = t.controller.SetIsVisible(i == active);
                    if i == active {
                        let _ = t.controller.NotifyParentWindowPositionChanged();
                    }
                }
            }
        }
    }

    fn show_review_banner(&self, tab: &TabState, url: String) {
        if tab.pending_review_url.borrow().is_some() {
            return;
        }
        if let Some(text) = review_banner_text(&url) {
            tab.pending_review_url.replace(Some(url));
            self.set_status(tab, "Awaiting review");
            if self.is_active_tab(tab) {
                if let Some(c) = self.controls.borrow().as_ref() {
                    set_window_text(c.lbl_review, &text);
                }
                self.layout();
            }
        }
    }

    fn emit_review_and_focus_main(&self) {
        let Some(tab) = self.current_tab() else {
            return;
        };
        let Some(url) = tab.pending_review_url.borrow().clone() else {
            return;
        };
        if self.host.emit_to("main", "browser-candidate", &url).is_ok() {
            tab.pending_review_url.take();
            self.set_status(&tab, "Sent to Maglev");
            self.layout();
            focus_parent(self.parent_hwnd);
        } else {
            self.set_status(&tab, "Handoff failed");
        }
    }

    fn navigate_from_addr(&self) {
        let Some(tab) = self.current_tab() else {
            return;
        };
        let raw = {
            let ctrl = self.controls.borrow();
            let Some(c) = ctrl.as_ref() else { return };
            get_window_text(c.edit_addr)
        };
        let (engine, custom) = self
            .sites
            .as_ref()
            .map(|s| s.search_config())
            .unwrap_or((SearchEngine::DuckDuckGo, String::new()));
        let custom_opt = (!custom.is_empty()).then_some(custom.as_str());
        match classify_input(&raw, engine, custom_opt) {
            InputAction::Navigate(u) => {
                self.set_status(&tab, "");
                unsafe {
                    stage("navigation_requested");
                let _ = tab.webview.Navigate(&HSTRING::from(u.as_str())).inspect_err(|e| record("navigate_error",e.code().0));
                    let _ = tab.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
            }
            InputAction::Search { engine, url } => {
                self.set_status(&tab, &format!("Searching via {}", engine.label()));
                unsafe {
                    let _ = tab.webview.Navigate(&HSTRING::from(url.as_str()));
                    let _ = tab.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
            }
            InputAction::Magnet(uri) => {
                self.set_status(&tab, "Magnet ready for review");
                self.show_review_banner(&tab, uri);
            }
            InputAction::Refuse(msg) => {
                self.set_status(&tab, msg);
            }
        }
    }

    fn select_tab(&self, idx: usize) {
        let len = self.tabs.borrow().len();
        if idx >= len {
            return;
        }
        self.active_tab.set(idx);
        if let (Some(tab), Some(c)) = (self.current_tab(), self.controls.borrow().as_ref()) {
            let u = tab.url.borrow().clone();
            set_window_text(c.edit_addr, &u);
            unsafe {
                let _ = tab.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
        self.update_ui();
    }

    fn push_closed(&self, url: &str) {
        if self.closing.get()
            || url.len() > 2048
            || web(url).is_none()
            || url_has_sensitive_query(url)
        {
            return;
        }
        let mut stack = self.closed_urls.borrow_mut();
        stack.push(url.to_string());
        if stack.len() > MAX_CLOSED_HISTORY {
            let drop_n = stack.len() - MAX_CLOSED_HISTORY;
            stack.drain(0..drop_n);
        }
    }

    fn close_tab(&self, idx: usize) {
        let count = self.tabs.borrow().len();
        if count <= 1 {
            if !self.closing.replace(true) {
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
            return;
        }
        if idx >= count {
            return;
        }
        let removed = self.tabs.borrow_mut().remove(idx);
        let u = removed.url.borrow().clone();
        self.push_closed(&u);
        removed.revoke_all();
        drop(removed);
        let new_count = self.tabs.borrow().len();
        if self.active_tab.get() >= new_count {
            self.active_tab.set(new_count.saturating_sub(1));
        }
        self.select_tab(self.active_tab.get());
    }

    fn open_tab(self: &Rc<Self>, initial_url: Option<&str>) -> Result<(), String> {
        if self.tabs.borrow().len() >= MAX_TABS {
            return Ok(());
        }
        let env = self
            .env
            .borrow()
            .clone()
            .ok_or("Browser environment unavailable")?;
        let hinst = unsafe { GetModuleHandleW(None) }.map_err(|e| e.to_string())?;
        let tab_hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS_TAB_HOST,
                w!(""),
                WS_CHILD | WS_CLIPCHILDREN,
                0,
                0,
                100,
                100,
                Some(self.hwnd),
                None,
                Some(hinst.into()),
                None,
            )
        }
        .inspect_err(|e| record("request_failed", e.code().0)).map_err(|e| format!("Cannot create browser tab host: {e}"))?;

        stage("tab_hwnd_created");
        let controller = match create_inprivate_controller(tab_hwnd, &env) {
            Ok(c) => c,
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(tab_hwnd);
                }
                return Err(e);
            }
        };
        let webview = match unsafe { controller.CoreWebView2() } {
            Ok(w) => w,
            Err(e) => {
                unsafe {
                    let _ = controller.Close();
                    let _ = DestroyWindow(tab_hwnd);
                }
                return Err(format!("Cannot access CoreWebView2: {e}"));
            }
        };

        let tab = Rc::new(TabState {
            hwnd: tab_hwnd,
            controller,
            webview,
            tokens: RefCell::new(TabTokens::default()),
            files: RefCell::new(super::discovery::ResourceStore::new()),
            requests: RefCell::new(Vec::new()),
            provenance: RefCell::new(DownloadProvenance::default()),
            title: RefCell::new("New tab".into()),
            url: RefCell::new(String::new()),
            pending_review_url: RefCell::new(None),
            loading: Cell::new(false),
            block_images: Cell::new(false),
            disable_js: Cell::new(false),
            next_nav_id: Cell::new(0),
            status_text: RefCell::new(self.filter_status.borrow().clone()),
        });

        stage("isolation_configuring");
        if let Err(e) = harden_and_wire_tab(&tab, self, &env) {
            tab.revoke_all();
            return Err(e);
        }

        stage("handlers_ready");
        let idx = {
            let mut list = self.tabs.borrow_mut();
            list.push(tab.clone());
            list.len() - 1
        };
        self.active_tab.set(idx);
        self.update_ui();

        if let Some(u) = initial_url.and_then(web) {
            unsafe {
                let _ = tab.webview.Navigate(&HSTRING::from(u.as_str()));
            }
        } else if let Some(c) = self.controls.borrow().as_ref() {
            set_window_text(c.edit_addr, "");
            unsafe {
                let _ = SetFocus(Some(c.edit_addr));
            }
        }
        Ok(())
    }

    fn reopen_closed(self: &Rc<Self>) {
        if self.tabs.borrow().len() >= MAX_TABS {
            return;
        }
        let Some(url) = self.closed_urls.borrow_mut().pop() else {
            return;
        };
        if let Err(e) = self.open_tab(Some(&url)) {
            if let Some(cur) = self.current_tab() {
                self.set_status(&cur, &e);
            }
        }
    }

    // The menu pumps messages. Never hold a RefCell guard across it or trust a stale ID.
    fn files_menu(&self) {
        let Some(t) = self.current_tab() else { return };
        let generation = t.files.borrow().generation();
        let items = t.files.borrow().views(&Default::default());
        if items.is_empty() {
            self.set_status(&t, "No eligible matched GET responses on this page");
            return;
        }
        let choice = unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let _ = AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(format!("Clear {} files", items.len())));
            for (idx, item) in items.iter().enumerate() {
                let label = format!("{}  {}  {}  {}", item.kind.label(), item.name.chars().take(48).collect::<String>(),
                    super::discovery::format_size(item.size), item.host);
                let label: String = label.chars().filter(|c| !c.is_control()).collect();
                let _ = AppendMenuW(menu, MF_STRING, idx+2, &HSTRING::from(label.replace('&', "&&")));
            }
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let action = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, pt.x, pt.y, None, self.hwnd, None);
            let _ = DestroyMenu(menu);
            action.0 as usize
        };
        if choice == 0 || !self.is_active_tab(&t) || t.files.borrow().generation()!=generation { return; }
        if choice == 1 {
            t.requests.borrow_mut().clear();
            t.files.borrow_mut().reset_navigation();
        } else if let Some(item) = items.get(choice-2) {
            let url = t.files.borrow().resolve_url(item.id);
            if let Some(url) = url { self.show_review_banner(&t, url); }
        }
    }

    fn handle_cmd(self: &Rc<Self>, cmd: usize) {
        match cmd {
            CMD_RETURN => focus_parent(self.parent_hwnd),
            CMD_NEW_TAB => {
                if let Err(e) = self.open_tab(None) {
                    if let Some(cur) = self.current_tab() {
                        self.set_status(&cur, &e);
                    }
                }
            }
            CMD_CLOSE_TAB => self.close_tab(self.active_tab.get()),
            CMD_REOPEN => self.reopen_closed(),
            CMD_BACK => {
                if let Some(t) = self.current_tab() {
                    unsafe { let _ = t.webview.GoBack(); }
                }
            }
            CMD_FORWARD => {
                if let Some(t) = self.current_tab() {
                    unsafe { let _ = t.webview.GoForward(); }
                }
            }
            CMD_RELOAD => {
                if let Some(t) = self.current_tab() {
                    unsafe { let _ = t.webview.Reload(); }
                }
            }
            CMD_STOP => {
                if let Some(t) = self.current_tab() {
                    unsafe { let _ = t.webview.Stop(); }
                }
            }
            CMD_GO => self.navigate_from_addr(),
            CMD_EXT => {
                if let Some(t) = self.current_tab() {
                    let u = t.url.borrow().clone();
                    if let Err(e) = open_external(self.hwnd, &u) {
                        self.set_status(&t, e);
                    }
                }
            }
            CMD_FILES => self.files_menu(),
            CMD_SITES => open_sites_dialog(self),
            CMD_GRAB => {
                if let Some(t) = self.current_tab() {
                    let u = t.url.borrow().clone();
                    self.show_review_banner(&t, u);
                }
            }
            CMD_REVIEW_SEND => self.emit_review_and_focus_main(),
            CMD_REVIEW_DISMISS => {
                if let Some(t) = self.current_tab() {
                    t.pending_review_url.take();
                    self.set_status(&t, "");
                    self.layout();
                }
            }
            CMD_FOCUS_ADDR => {
                if let Some(c) = self.controls.borrow().as_ref() {
                    unsafe {
                        let _ = SetFocus(Some(c.edit_addr));
                        let _ = SendMessageW(c.edit_addr, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                    }
                }
            }
            CMD_NEXT_TAB => {
                let n = self.tabs.borrow().len();
                if n > 1 {
                    self.select_tab((self.active_tab.get() + 1) % n);
                }
            }
            CMD_PREV_TAB => {
                let n = self.tabs.borrow().len();
                if n > 1 {
                    self.select_tab((self.active_tab.get() + n - 1) % n);
                }
            }
            x if (CMD_TAB_BASE..CMD_TAB_BASE + MAX_TABS).contains(&x) => {
                self.select_tab(x - CMD_TAB_BASE);
            }
            x if (CMD_TAB_CLOSE_BASE..CMD_TAB_CLOSE_BASE + MAX_TABS).contains(&x) => {
                self.close_tab(x - CMD_TAB_CLOSE_BASE);
            }
            _ => {}
        }
    }
}

fn focus_parent(parent: HWND) {
    unsafe {
        if IsWindow(Some(parent)).as_bool() {
            let _ = ShowWindow(parent, SW_RESTORE);
            let _ = SetForegroundWindow(parent);
        }
    }
}

fn open_external(hwnd: HWND, uri: &str) -> Result<(), &'static str> {
    let Some(u) = web(uri) else {
        return Err("Unsupported external URL");
    };
    let wide = HSTRING::from(u.as_str());
    let res = unsafe {
        ShellExecuteW(
            Some(hwnd),
            w!("open"),
            &wide,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if res.0 as isize > 32 {
        Ok(())
    } else {
        Err("Could not open external browser")
    }
}

fn apply_window_icon_and_id(hwnd: HWND) {
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(w!("org.maglev.desktop"));
        if let Ok(hinst) = GetModuleHandleW(None) {
            if let Ok(icon) = LoadImageW(
                Some(hinst.into()),
                PCWSTR(ICON_RES_ID as *const u16),
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE | LR_SHARED,
            ) {
                let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(icon.0 as isize)));
                let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(icon.0 as isize)));
            }
        }
    }
}

/// Apply strict zero-IPC settings and install ALL mandatory deny handlers BEFORE first Navigate().
fn harden_and_wire_tab(
    tab: &Rc<TabState>,
    win: &Rc<BrowserWindow>,
    env: &ICoreWebView2Environment,
) -> Result<(), String> {
    let wv = &tab.webview;
    unsafe {
        let settings = wv.Settings().inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot read WebView2 settings")?;
        settings.SetIsStatusBarEnabled(false).inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Settings failed")?;
        settings.SetAreDefaultContextMenusEnabled(false).inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Settings failed")?;
        settings.SetAreDevToolsEnabled(false).inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Settings failed")?;
        settings.SetAreHostObjectsAllowed(false).inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Settings failed")?;
        settings.SetIsWebMessageEnabled(false).inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Settings failed")?;
        settings.SetAreDefaultScriptDialogsEnabled(false).inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Settings failed")?;
        if let Ok(s3) = settings.cast::<ICoreWebView2Settings3>() {
            let _ = s3.SetAreBrowserAcceleratorKeysEnabled(false);
        }
        if let Ok(s4) = settings.cast::<ICoreWebView2Settings4>() {
            let _ = s4.SetIsGeneralAutofillEnabled(false);
            let _ = s4.SetIsPasswordAutosaveEnabled(false);
        }
        if let Ok(ctrl4) = tab.controller.cast::<ICoreWebView2Controller4>() {
            let _ = ctrl4.SetAllowExternalDrop(false);
        }

        stage("register_handlers");
        let mut tokens = tab.tokens.borrow_mut();

        // 1. Default-deny ALL permission kinds (including unknown future kinds).
        wv.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                }
                Ok(())
            })),
            &mut tokens.permission,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install PermissionRequested handler")?;

        // 2. Block popups / window.open synchronously.
        wv.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut tokens.new_window,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install NewWindowRequested handler")?;

        // 3. Suppress JS dialogs (alert/confirm/prompt/beforeunload).
        wv.add_ScriptDialogOpening(
            &ScriptDialogOpeningEventHandler::create(Box::new(|_, _| Ok(()))),
            &mut tokens.script_dialog,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install ScriptDialogOpening handler")?;

        // 4. Cancel HTTP authentication prompts (Basic/Digest/NTLM/Proxy).
        let w10: ICoreWebView2_10 = wv
            .cast()
            .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "WebView2 Runtime lacks ICoreWebView2_10")?;
        w10.add_BasicAuthenticationRequested(
            &BasicAuthenticationRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut tokens.basic_auth,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install BasicAuthenticationRequested handler")?;

        // 5. Preserve TLS verification — fail closed on certificate errors.
        let w14: ICoreWebView2_14 = wv
            .cast()
            .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "WebView2 Runtime lacks ICoreWebView2_14")?;
        w14.add_ServerCertificateErrorDetected(
            &ServerCertificateErrorDetectedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)?;
                }
                Ok(())
            })),
            &mut tokens.cert_error,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install ServerCertificateErrorDetected handler")?;

        // 6. Block external OS protocol launches when runtime supports _18.
        if let Ok(w18) = wv.cast::<ICoreWebView2_18>() {
            let _ = w18.add_LaunchingExternalUriScheme(
                &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetCancel(true)?;
                    }
                    Ok(())
                })),
                &mut tokens.ext_uri,
            );
        }

        // 7. Defense-in-depth screen capture denial when runtime supports _27.
        if let Ok(w27) = wv.cast::<ICoreWebView2_27>() {
            let _ = w27.add_ScreenCaptureStarting(
                &ScreenCaptureStartingEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetCancel(true)?;
                    }
                    Ok(())
                })),
                &mut tokens.screen_capture,
            );
        }

        // 8. Scheme allowlist on NavigationStarting + navigation provenance tracking.
        let tab_nav = Rc::downgrade(tab);
        let win_nav = Rc::downgrade(win);
        wv.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                let (Some(args), Some(t), Some(w)) = (args, tab_nav.upgrade(), win_nav.upgrade()) else {
                    return Ok(());
                };
                if t.pending_review_url.take().is_some() {
                    w.layout();
                }
                let mut uri_p = PWSTR::null();
                args.Uri(&mut uri_p)?;
                let uri = take_pwstr(uri_p);
                let mut redirected = BOOL::default();
                let _ = args.IsRedirected(&mut redirected);
                if web(&uri).is_some() {
                    let nav_id = if redirected.as_bool() {
                        t.next_nav_id.get()
                    } else {
                        let next = t.next_nav_id.get().wrapping_add(1);
                        t.next_nav_id.set(next);
                        next
                    };
                    t.requests.borrow_mut().clear();
                    t.files.borrow_mut().reset_navigation();
                    t.provenance.borrow_mut().on_navigation_starting(
                        nav_id,
                        &uri,
                        redirected.as_bool(),
                        Instant::now(),
                    );
                    return Ok(());
                }
                args.SetCancel(true)?;
                if uri.starts_with("magnet:?") && crate::Desktop::magnet_hash(&uri).is_ok() {
                    w.set_status(&t, "Magnet ready for review");
                    w.show_review_banner(&t, uri);
                } else {
                    w.set_status(&t, "Unsupported address or protocol");
                }
                Ok(())
            })),
            &mut tokens.nav_starting,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install NavigationStarting handler")?;

        // 9. Network content filtering (adblock-rust) + per-tab image block + request provenance.
        let filter_all = HSTRING::from("*");
        if let Ok(w22) = wv.cast::<ICoreWebView2_22>() {
            w22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                &filter_all,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
            )
            .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install resource filter")?;
        } else {
            wv.AddWebResourceRequestedFilter(&filter_all, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
                .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install resource filter")?;
        }
        let tab_req = Rc::downgrade(tab);
        let win_req = Rc::downgrade(win);
        let env_req = env.clone();
        wv.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let (Some(args), Some(t), Some(w)) = (args, tab_req.upgrade(), win_req.upgrade()) else {
                    return Ok(());
                };
                let req = args.Request()?;
                let mut uri_p = PWSTR::null();
                req.Uri(&mut uri_p)?;
                let uri = take_pwstr(uri_p);
                let mut meth_p = PWSTR::null();
                req.Method(&mut meth_p)?;
                let method = take_pwstr(meth_p);
                let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER;
                let _ = args.ResourceContext(&mut ctx);
                let is_doc_ctx = ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT;
                // Fail closed when WebView2 returns a distinct response-side request.
                // Never pair responses by URL alone or collect request headers.
                if method == "GET" && uri.len() <= 8192 && t.requests.borrow().len() < 128 {
                    if let Ok(key) = req.cast::<windows::core::IUnknown>() {
                        let mut files = t.files.borrow_mut();
                        let generation = files.generation();
                        files.on_request_started(generation, key.as_raw() as u64, &uri, Some(&method));
                        t.requests.borrow_mut().push(key);
                    }
                }
                t.provenance.borrow_mut().on_request_started(
                    &uri,
                    &method,
                    is_doc_ctx,
                    is_doc_ctx,
                    Instant::now(),
                );
                if t.block_images.get() && ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
                    if let Ok(resp) = env_req.CreateWebResourceResponse(None, 403, &HSTRING::from("Blocked"), &HSTRING::from("")) {
                        let _ = args.SetResponse(&resp);
                    }
                    return Ok(());
                }
                if !is_doc_ctx && w.filter_enabled.get() {
                    let source = t.url.borrow().clone();
                    let excepted = is_host_excepted(&source, &w.filter_exceptions.borrow());
                    if !excepted {
                        let blocked = w.filter_rules.borrow().as_ref().is_some_and(|rules| {
                            rules.should_block(&uri, &source, resource_context_to_adblock(ctx), &method)
                        });
                        if blocked {
                            if let Ok(resp) = env_req.CreateWebResourceResponse(None, 403, &HSTRING::from("Blocked"), &HSTRING::from("")) {
                                let _ = args.SetResponse(&resp);
                            }
                        }
                    }
                }
                Ok(())
            })),
            &mut tokens.web_res_requested,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install WebResourceRequested handler")?;

        // 10. Response provenance (no Cookie or Authorization headers read or stored).
        let tab_resp = Rc::downgrade(tab);
        let w2: ICoreWebView2_2 = wv
            .cast()
            .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "WebView2 Runtime lacks ICoreWebView2_2")?;
        w2.add_WebResourceResponseReceived(
            &WebResourceResponseReceivedEventHandler::create(Box::new(move |_, args| {
                let (Some(args), Some(t)) = (args, tab_resp.upgrade()) else {
                    return Ok(());
                };
                let req = args.Request()?;
                let mut uri_p = PWSTR::null();
                req.Uri(&mut uri_p)?;
                let uri = take_pwstr(uri_p);
                let mut meth_p = PWSTR::null();
                req.Method(&mut meth_p)?;
                let method = take_pwstr(meth_p);
                let Ok(resp) = args.Response() else { return Ok(()) };
                let mut status = 0i32;
                let _ = resp.StatusCode(&mut status);
                let (disp, loc) = match resp.Headers() {
                    Ok(h) => {
                        let d = {
                            let mut p = PWSTR::null();
                            h.GetHeader(w!("Content-Disposition"), &mut p)
                                .ok()
                                .map(|_| take_pwstr(p))
                        };
                        let l = {
                            let mut p = PWSTR::null();
                            h.GetHeader(w!("Location"), &mut p)
                                .ok()
                                .map(|_| take_pwstr(p))
                        };
                        (d, l)
                    }
                    Err(_) => (None, None),
                };
                if let Ok(key) = req.cast::<windows::core::IUnknown>() {
                    let index = t.requests.borrow().iter().position(|k| k.as_raw()==key.as_raw());
                    if let Some(index) = index {
                        t.requests.borrow_mut().swap_remove(index);
                        let header = |name: PCWSTR| {
                            let mut p = PWSTR::null();
                            resp.Headers().ok()?.GetHeader(name, &mut p).ok()?;
                            Some(take_pwstr(p))
                        };
                        let mime = header(w!("Content-Type"));
                        let size = header(w!("Content-Length")).and_then(|s| s.parse::<u64>().ok());
                        let mut files = t.files.borrow_mut();
                        let generation = files.generation();
                        let id = key.as_raw() as u64;
                        if method == "GET" {
                            files.on_response(generation, id, &uri, status.max(0) as u32, mime.as_deref(), size, disp.as_deref());
                        }
                        files.on_request_done(id);
                    }
                }
                t.provenance.borrow_mut().on_response_received(
                    &uri,
                    &method,
                    status.max(0) as u16,
                    disp.as_deref(),
                    loc.as_deref(),
                    Instant::now(),
                );
                Ok(())
            })),
            &mut tokens.web_res_response,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install WebResourceResponseReceived handler")?;

        // 11. DownloadStarting: ALWAYS cancel & suppress Edge UI; only offer review on verified GET doc.
        let tab_dl = Rc::downgrade(tab);
        let win_dl = Rc::downgrade(win);
        let w4: ICoreWebView2_4 = wv
            .cast()
            .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "WebView2 Runtime lacks ICoreWebView2_4")?;
        w4.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                args.SetCancel(true)?;
                args.SetHandled(true)?;
                let (Some(t), Some(w)) = (tab_dl.upgrade(), win_dl.upgrade()) else {
                    return Ok(());
                };
                let op = args.DownloadOperation()?;
                let mut uri_p = PWSTR::null();
                op.Uri(&mut uri_p)?;
                let uri = take_pwstr(uri_p);
                let mut disp_p = PWSTR::null();
                let op_disp = op.ContentDisposition(&mut disp_p).ok().map(|_| take_pwstr(disp_p));
                match t.provenance.borrow_mut().consume_for_download(
                    &uri,
                    op_disp.as_deref(),
                    Instant::now(),
                ) {
                    ProvenanceVerdict::OfferReview(u) => w.show_review_banner(&t, u),
                    ProvenanceVerdict::Refuse(msg) => w.set_status(&t, msg),
                }
                Ok(())
            })),
            &mut tokens.download_starting,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install DownloadStarting handler")?;

        // 12. Title, loading, completion, crash recovery.
        let tab_title = Rc::downgrade(tab);
        let win_title = Rc::downgrade(win);
        wv.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |webview, _| {
                let (Some(wv), Some(t), Some(w)) = (webview, tab_title.upgrade(), win_title.upgrade()) else {
                    return Ok(());
                };
                let mut p = PWSTR::null();
                wv.DocumentTitle(&mut p)?;
                let clean = sanitize_title(&take_pwstr(p));
                t.title.replace(if clean.is_empty() { "New tab".into() } else { clean });
                w.update_ui();
                Ok(())
            })),
            &mut tokens.title_changed,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install DocumentTitleChanged handler")?;

        let tab_load = Rc::downgrade(tab);
        let win_load = Rc::downgrade(win);
        wv.add_ContentLoading(
            &ContentLoadingEventHandler::create(Box::new(move |webview, _| {
                let (Some(wv), Some(t), Some(w)) = (webview, tab_load.upgrade(), win_load.upgrade()) else {
                    return Ok(());
                };
                t.loading.set(true);
                let mut p = PWSTR::null();
                if wv.Source(&mut p).is_ok() {
                    let s = take_pwstr(p);
                    if web(&s).is_some() {
                        t.url.replace(s.clone());
                        if w.is_active_tab(&t) {
                            if let Some(c) = w.controls.borrow().as_ref() {
                                set_window_text(c.edit_addr, &s);
                            }
                        }
                    }
                }
                w.set_status(&t, "Loading…");
                w.update_ui();
                Ok(())
            })),
            &mut tokens.content_loading,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install ContentLoading handler")?;

        let tab_done = Rc::downgrade(tab);
        let win_done = Rc::downgrade(win);
        wv.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |webview, args| {
                let mut ok = BOOL(0);
                if args.is_some_and(|a| a.IsSuccess(&mut ok).is_ok()) && ok.as_bool() {
                    stage("navigation_ok");
                } else {
                    record("navigation_failed", E_FAIL.0);
                }
                let (Some(wv), Some(t), Some(w)) = (webview, tab_done.upgrade(), win_done.upgrade()) else {
                    return Ok(());
                };
                t.loading.set(false);
                let mut p = PWSTR::null();
                if wv.Source(&mut p).is_ok() {
                    let s = take_pwstr(p);
                    if web(&s).is_some() {
                        t.url.replace(s.clone());
                        if let Some(sites) = w.sites.as_ref() {
                            if sites.record_visit(&s).is_err() {
                                w.set_status(&t, "Could not save site history");
                            }
                        }
                        if w.is_active_tab(&t) {
                            if let Some(c) = w.controls.borrow().as_ref() {
                                set_window_text(c.edit_addr, &s);
                            }
                        }
                    }
                }
                let cur_status = t.status_text.borrow().clone();
                if cur_status == "Loading…" || cur_status.starts_with("Searching via ") {
                    let excepted = w
                        .sites
                        .as_ref()
                        .is_some_and(|s| s.is_excepted(&t.url.borrow()));
                    if excepted {
                        w.set_status(&t, "Blocking off for this site");
                    } else {
                        w.set_status(&t, &w.filter_status.borrow());
                    }
                }
                t.provenance.borrow_mut().on_navigation_finished(t.next_nav_id.get());
                w.update_ui();
                Ok(())
            })),
            &mut tokens.nav_completed,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install NavigationCompleted handler")?;

        let tab_pf = Rc::downgrade(tab);
        let win_pf = Rc::downgrade(win);
        wv.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                if let (Some(t), Some(w)) = (tab_pf.upgrade(), win_pf.upgrade()) {
                    t.loading.set(false);
                    t.provenance.borrow_mut().clear();
                    w.set_status(&t, "Browser process failed — close or reopen this tab");
                    w.update_ui();
                }
                Ok(())
            })),
            &mut tokens.process_failed,
        )
        .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install ProcessFailed handler")?;

        // 13. Accelerator keys from inside WebView2 posted safely out of the COM callback stack.
        let win_hwnd = win.hwnd;
        tab.controller
            .add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                    args.KeyEventKind(&mut kind)?;
                    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                        && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                    {
                        return Ok(());
                    }
                    let mut vk = 0u32;
                    args.VirtualKey(&mut vk)?;
                    if let Some(cmd) = match_shortcut(vk) {
                        args.SetHandled(true)?;
                        let _ = PostMessageW(Some(win_hwnd), WM_MAGLEV_CMD, WPARAM(cmd), LPARAM(0));
                    }
                    Ok(())
                })),
                &mut tokens.accel_key,
            )
            .inspect_err(|e| record("api_error", e.code().0)).map_err(|_| "Cannot install AcceleratorKeyPressed handler")?;
    }
    Ok(())
}

fn match_shortcut(vk: u32) -> Option<usize> {
    let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 };
    let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) < 0 };
    let alt = unsafe { GetKeyState(VK_MENU.0 as i32) < 0 };
    if ctrl {
        match vk {
            0x4C /* L */ => Some(CMD_FOCUS_ADDR),
            0x54 /* T */ if shift => Some(CMD_REOPEN),
            0x54 /* T */ => Some(CMD_NEW_TAB),
            0x57 /* W */ => Some(CMD_CLOSE_TAB),
            0x52 /* R */ => Some(CMD_RELOAD),
            x if x == VK_TAB.0 as u32 && shift => Some(CMD_PREV_TAB),
            x if x == VK_TAB.0 as u32 => Some(CMD_NEXT_TAB),
            x if x == VK_OEM_COMMA.0 as u32 => Some(CMD_SITES),
            _ => None,
        }
    } else if alt {
        match vk {
            x if x == VK_LEFT.0 as u32 => Some(CMD_BACK),
            x if x == VK_RIGHT.0 as u32 => Some(CMD_FORWARD),
            _ => None,
        }
    } else if vk == VK_ESCAPE.0 as u32 {
        Some(CMD_STOP)
    } else {
        None
    }
}

unsafe extern "system" fn addr_subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    ref_data: usize,
) -> LRESULT {
    let browser_hwnd = HWND(ref_data as *mut core::ffi::c_void);
    if msg == WM_KEYDOWN {
        let vk = wparam.0 as u32;
        if vk == VK_RETURN.0 as u32 {
            let _ = PostMessageW(Some(browser_hwnd), WM_MAGLEV_CMD, WPARAM(CMD_GO), LPARAM(0));
            return LRESULT(0);
        }
        if let Some(cmd) = match_shortcut(vk) {
            let _ = PostMessageW(Some(browser_hwnd), WM_MAGLEV_CMD, WPARAM(cmd), LPARAM(0));
            return LRESULT(0);
        }
    } else if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(addr_subclass), SUBCLASS_ADDR);
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn tab_btn_subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid: usize,
    ref_data: usize,
) -> LRESULT {
    let browser_hwnd = HWND(ref_data as *mut core::ffi::c_void);
    if msg == WM_MBUTTONUP {
        let idx = uid - SUBCLASS_TAB_BASE;
        let _ = PostMessageW(
            Some(browser_hwnd),
            WM_MAGLEV_CMD,
            WPARAM(CMD_TAB_CLOSE_BASE + idx),
            LPARAM(0),
        );
        return LRESULT(0);
    } else if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(tab_btn_subclass), uid);
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

fn create_ctrl(
    class: PCWSTR,
    text: &str,
    style: WINDOW_STYLE,
    ex_style: WINDOW_EX_STYLE,
    parent: HWND,
    id: usize,
    font: HFONT,
    hinst: HINSTANCE,
) -> Result<HWND, String> {
    let wide = HSTRING::from(text);
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class,
            &wide,
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            40,
            24,
            Some(parent),
            Some(HMENU(id as *mut core::ffi::c_void)),
            Some(hinst),
            None,
        )
    }
    .inspect_err(|e| record("control_error", e.code().0)).map_err(|e| format!("Cannot create control: {e}"))?;
    unsafe {
        let _ = SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
    }
    Ok(hwnd)
}

fn build_controls(win_hwnd: HWND, hinst: HINSTANCE) -> Result<Controls, String> {
    let font = unsafe { HFONT(GetStockObject(DEFAULT_GUI_FONT).0) };
    let btn = |label: &str, id: usize| {
        create_ctrl(w!("BUTTON"), label, WINDOW_STYLE(BS_PUSHBUTTON as u32) | WS_TABSTOP, WINDOW_EX_STYLE(0), win_hwnd, id, font, hinst)
    };
    let lbl = |text: &str| {
        create_ctrl(w!("STATIC"), text, WINDOW_STYLE(SS_LEFT.0 | SS_ENDELLIPSIS.0), WINDOW_EX_STYLE(0), win_hwnd, 0, font, hinst)
    };
    let edit_addr = create_ctrl(
        w!("EDIT"),
        "",
        WINDOW_STYLE(ES_AUTOHSCROLL as u32) | WS_TABSTOP | WS_BORDER,
        WINDOW_EX_STYLE(0),
        win_hwnd,
        ID_ADDR,
        font,
        hinst,
    )?;
    unsafe {
        let cue = HSTRING::from("Search or enter web address");
        let _ = SendMessageW(edit_addr, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(cue.as_ptr() as isize)));
        let _ = SetWindowSubclass(edit_addr, Some(addr_subclass), SUBCLASS_ADDR, win_hwnd.0 as usize);
    }
    let tab_btns = [
        btn("New tab", CMD_TAB_BASE)?,
        btn("New tab", CMD_TAB_BASE + 1)?,
        btn("New tab", CMD_TAB_BASE + 2)?,
    ];
    let tab_close_btns = [
        btn("×", CMD_TAB_CLOSE_BASE)?,
        btn("×", CMD_TAB_CLOSE_BASE + 1)?,
        btn("×", CMD_TAB_CLOSE_BASE + 2)?,
    ];
    for (i, &tb) in tab_btns.iter().enumerate() {
        unsafe {
            let _ = SetWindowSubclass(tb, Some(tab_btn_subclass), SUBCLASS_TAB_BASE + i, win_hwnd.0 as usize);
        }
    }
    let tooltip = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST,
            TOOLTIPS_CLASSW,
            PCWSTR::null(),
            WS_POPUP | WINDOW_STYLE(TTS_NOPREFIX | TTS_ALWAYSTIP),
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            Some(win_hwnd),
            None,
            Some(hinst),
            None,
        )
        .unwrap_or_default()
    };
    Ok(Controls {
        btn_return: btn("Return to Maglev", CMD_RETURN)?,
        btn_new: btn("+ New tab", CMD_NEW_TAB)?,
        btn_close: btn("Close tab", CMD_CLOSE_TAB)?,
        btn_reopen: btn("Reopen", CMD_REOPEN)?,
        lbl_hint: lbl("Temporary session · Closing Browser clears session")?,
        tab_btns,
        tab_close_btns,
        btn_back: btn("Back", CMD_BACK)?,
        btn_fwd: btn("Forward", CMD_FORWARD)?,
        btn_reload: btn("Reload", CMD_RELOAD)?,
        btn_stop: btn("Stop", CMD_STOP)?,
        edit_addr,
        btn_go: btn("Go", CMD_GO)?,
        btn_ext: btn("External", CMD_EXT)?,
        btn_sites: btn("Sites", CMD_SITES)?,
        btn_files: btn("Files", CMD_FILES)?,
        btn_grab: btn("LinkGrabber", CMD_GRAB)?,
        lbl_review: lbl("")?,
        btn_review_send: btn("Review in Maglev", CMD_REVIEW_SEND)?,
        btn_review_dismiss: btn("Dismiss", CMD_REVIEW_DISMISS)?,
        lbl_origin: lbl("")?,
        lbl_status: lbl("")?,
        tooltip,
    })
}

struct SitesDialogState {
    win: Rc<BrowserWindow>,
    sites: Rc<Sites>,
    tab: Option<Rc<TabState>>,
    closed: Cell<bool>,
}

fn open_sites_dialog(win: &Rc<BrowserWindow>) {
    let Some(sites) = win.sites.clone() else {
        if let Some(t) = win.current_tab() {
            win.set_status(&t, "Site library unavailable");
        }
        return;
    };
    let Ok(hinst) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let hinst: HINSTANCE = hinst.into();
    let dpi = unsafe { GetDpiForWindow(win.hwnd) as i32 }.max(96);
    let w_px = scale(dpi, 560);
    let h_px = scale(dpi, 520);
    let dlg_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            CLASS_SITES,
            w!("Browser preferences and sites"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            w_px,
            h_px,
            Some(win.hwnd),
            None,
            Some(hinst),
            None,
        )
    };
    let Ok(dlg) = dlg_hwnd else { return };
    apply_window_icon_and_id(dlg);
    let ds = Rc::new(SitesDialogState {
        win: win.clone(),
        sites: sites.clone(),
        tab: win.current_tab(),
        closed: Cell::new(false),
    });
    let raw = Rc::into_raw(ds.clone());
    unsafe {
        SetWindowLongPtrW(dlg, GWLP_USERDATA, raw as isize);
    }
    let font = unsafe { HFONT(GetStockObject(DEFAULT_GUI_FONT).0) };
    let place = |class: PCWSTR, text: &str, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE, id: isize, x: i32, y: i32, w_: i32, h_: i32| {
        if let Ok(c) = create_ctrl(class, text, style, ex, dlg, id as usize, font, hinst) {
            unsafe {
                let _ = MoveWindow(c, scale(dpi, x), scale(dpi, y), scale(dpi, w_), scale(dpi, h_), true);
            }
            Some(c)
        } else {
            None
        }
    };
    let _ = place(w!("STATIC"), "Bookmarks save paths locally. Query and fragment are removed.", WINDOW_STYLE(SS_LEFT.0), WINDOW_EX_STYLE(0), 0, 12, 10, 520, 18);
    let lb_marks = place(w!("LISTBOX"), "", WINDOW_STYLE(LBS_NOTIFY as u32) | WS_VSCROLL | WS_BORDER, WINDOW_EX_STYLE(0), SITES_LB_MARKS, 12, 32, 520, 74);
    let edit_url = place(w!("EDIT"), "", WINDOW_STYLE(ES_AUTOHSCROLL as u32) | WS_BORDER, WINDOW_EX_STYLE(0), SITES_EDIT_URL, 12, 112, 520, 24);
    let _ = place(w!("BUTTON"), "Add", WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), SITES_BTN_ADD, 12, 142, 70, 24);
    let _ = place(w!("BUTTON"), "Update", WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), SITES_BTN_UPD, 88, 142, 70, 24);
    let _ = place(w!("BUTTON"), "Remove", WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), SITES_BTN_REM, 164, 142, 70, 24);
    let _ = place(w!("BUTTON"), "Open", WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), SITES_BTN_OPEN, 240, 142, 70, 24);
    let chk_rem = place(w!("BUTTON"), "Remember last 50 site origins on disk", WINDOW_STYLE(BS_AUTOCHECKBOX as u32), WINDOW_EX_STYLE(0), SITES_CHK_REMEMBER, 12, 174, 320, 22);
    let _ = place(w!("BUTTON"), "Clear history", WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), SITES_BTN_CLEAR_HIST, 390, 172, 142, 24);
    let _ = place(w!("STATIC"), "Search engine (suggestions stay off):", WINDOW_STYLE(SS_LEFT.0), WINDOW_EX_STYLE(0), 0, 12, 204, 520, 18);
    let cb_eng = place(w!("COMBOBOX"), "", WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL, WINDOW_EX_STYLE(0), SITES_CB_ENGINE, 12, 224, 140, 140);
    let edit_custom = place(w!("EDIT"), "", WINDOW_STYLE(ES_AUTOHSCROLL as u32) | WS_BORDER, WINDOW_EX_STYLE(0), SITES_EDIT_CUSTOM, 158, 224, 276, 24);
    let _ = place(w!("BUTTON"), "Save search", WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), SITES_BTN_SAVE_SEARCH, 440, 224, 92, 24);
    let chk_blk = place(w!("BUTTON"), "Enable network content blocking (adblock-rust)", WINDOW_STYLE(BS_AUTOCHECKBOX as u32), WINDOW_EX_STYLE(0), SITES_CHK_BLOCK, 12, 258, 520, 22);
    let edit_exc = place(w!("EDIT"), "", WINDOW_STYLE(ES_AUTOHSCROLL as u32) | WS_BORDER, WINDOW_EX_STYLE(0), SITES_EDIT_EXC, 12, 284, 520, 24);
    let _ = place(w!("STATIC"), "Custom rules (one per line; max 500; cosmetic/invalid skipped):", WINDOW_STYLE(SS_LEFT.0), WINDOW_EX_STYLE(0), 0, 12, 312, 520, 18);
    let edit_rules = place(w!("EDIT"), "", WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32) | WS_VSCROLL | WS_BORDER, WINDOW_EX_STYLE(0), SITES_EDIT_RULES, 12, 332, 520, 62);
    let _ = place(w!("BUTTON"), "Apply blocking", WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), SITES_BTN_APPLY_BLOCK, 12, 400, 120, 24);
    let _ = place(w!("BUTTON"), "Toggle current site", WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), SITES_BTN_TOGGLE_SITE, 138, 400, 140, 24);
    let chk_img = place(w!("BUTTON"), "Block images (this tab)", WINDOW_STYLE(BS_AUTOCHECKBOX as u32), WINDOW_EX_STYLE(0), SITES_CHK_NO_IMAGES, 12, 432, 180, 22);
    let chk_js = place(w!("BUTTON"), "Disable JS (this tab)", WINDOW_STYLE(BS_AUTOCHECKBOX as u32), WINDOW_EX_STYLE(0), SITES_CHK_NO_JS, 200, 432, 180, 22);
    let _ = place(w!("STATIC"), "", WINDOW_STYLE(SS_LEFT.0 | SS_ENDELLIPSIS.0), WINDOW_EX_STYLE(0), SITES_LBL_MSG, 12, 456, 420, 20);
    let _ = place(w!("BUTTON"), "Close", WINDOW_STYLE(BS_PUSHBUTTON as u32), WINDOW_EX_STYLE(0), SITES_BTN_CLOSE, 444, 454, 88, 24);

    if let Some(cb) = cb_eng {
        for eng in SearchEngine::ALL {
            let wlabel = HSTRING::from(eng.label());
            unsafe {
                let _ = SendMessageW(cb, CB_ADDSTRING, Some(WPARAM(0)), Some(LPARAM(wlabel.as_ptr() as isize)));
            }
        }
    }
    if let (Some(eu), Some(tab)) = (edit_url, ds.tab.as_ref()) {
        if let Some(clean) = super::sites::clean_bookmark(&tab.url.borrow()) {
            set_window_text(eu, &clean);
        }
    }
    if let Some(tab) = ds.tab.as_ref() {
        if let Some(h) = chk_img {
            unsafe { let _ = SendMessageW(h, BM_SETCHECK, Some(WPARAM(if tab.block_images.get() { BST_CHECKED.0 as usize } else { BST_UNCHECKED.0 as usize })), Some(LPARAM(0))); }
        }
        if let Some(h) = chk_js {
            unsafe { let _ = SendMessageW(h, BM_SETCHECK, Some(WPARAM(if tab.disable_js.get() { BST_CHECKED.0 as usize } else { BST_UNCHECKED.0 as usize })), Some(LPARAM(0))); }
        }
    }
    sites_refresh(dlg, &sites, lb_marks, chk_rem, cb_eng, edit_custom, chk_blk, edit_exc, edit_rules);

    // Disable only the Browser window (never `main`!) while its own Sites dialog is open.
    unsafe {
        let _ = EnableWindow(win.hwnd, false);
        let mut msg = MSG::default();
        while !ds.closed.get() && IsWindow(Some(dlg)).as_bool() && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if !IsDialogMessageW(dlg, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let _ = EnableWindow(win.hwnd, true);
        if IsWindow(Some(win.hwnd)).as_bool() {
            let _ = SetForegroundWindow(win.hwnd);
        }
        if IsWindow(Some(dlg)).as_bool() {
            let _ = DestroyWindow(dlg);
        }
        SetWindowLongPtrW(dlg, GWLP_USERDATA, 0);
        drop(Rc::from_raw(raw));
    }
}

#[allow(clippy::too_many_arguments)]
fn sites_refresh(
    _dlg: HWND,
    sites: &Sites,
    lb_marks: Option<HWND>,
    chk_rem: Option<HWND>,
    cb_eng: Option<HWND>,
    edit_custom: Option<HWND>,
    chk_blk: Option<HWND>,
    edit_exc: Option<HWND>,
    edit_rules: Option<HWND>,
) {
    let data = sites.snapshot();
    if let Some(lb) = lb_marks {
        unsafe {
            let _ = SendMessageW(lb, LB_RESETCONTENT, Some(WPARAM(0)), Some(LPARAM(0)));
            for m in &data.bookmarks {
                let ws = HSTRING::from(m.as_str());
                let _ = SendMessageW(lb, LB_ADDSTRING, Some(WPARAM(0)), Some(LPARAM(ws.as_ptr() as isize)));
            }
        }
    }
    if let Some(h) = chk_rem {
        unsafe {
            let _ = SendMessageW(h, BM_SETCHECK, Some(WPARAM(if data.remember { BST_CHECKED.0 as usize } else { BST_UNCHECKED.0 as usize })), Some(LPARAM(0)));
        }
    }
    if let Some(cb) = cb_eng {
        let idx = SearchEngine::ALL.iter().position(|e| *e == data.search_engine).unwrap_or(0);
        unsafe {
            let _ = SendMessageW(cb, CB_SETCURSEL, Some(WPARAM(idx)), Some(LPARAM(0)));
        }
    }
    if let Some(h) = edit_custom { set_window_text(h, &data.custom_search); }
    if let Some(h) = chk_blk {
        unsafe {
            let _ = SendMessageW(h, BM_SETCHECK, Some(WPARAM(if data.block_enabled { BST_CHECKED.0 as usize } else { BST_UNCHECKED.0 as usize })), Some(LPARAM(0)));
        }
    }
    if let Some(h) = edit_exc { set_window_text(h, &data.block_exceptions.join(", ")); }
    if let Some(h) = edit_rules { set_window_text(h, &data.custom_rules.join("\r\n")); }
}

unsafe extern "system" fn sites_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SitesDialogState;
    if msg == WM_CLOSE {
        if !ptr.is_null() {
            (*ptr).closed.set(true);
        }
        return LRESULT(0);
    }
    if msg == WM_COMMAND && !ptr.is_null() {
        let ds = &*ptr;
        let id = (wparam.0 & 0xFFFF) as isize;
        let code = (wparam.0 >> 16) as u32;
        let ctrl = |cid: isize| GetDlgItem(Some(hwnd), cid as i32).ok();
        let set_msg = |t: &str| {
            if let Some(m) = ctrl(SITES_LBL_MSG) {
                set_window_text(m, t);
            }
        };
        if id == SITES_BTN_CLOSE {
            ds.closed.set(true);
            return LRESULT(0);
        }
        if id == SITES_LB_MARKS && code == LBN_SELCHANGE {
            if let (Some(lb), Some(eu)) = (ctrl(SITES_LB_MARKS), ctrl(SITES_EDIT_URL)) {
                let sel = SendMessageW(lb, LB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0;
                if sel >= 0 {
                    if let Some(url) = ds.sites.snapshot().bookmarks.get(sel as usize) {
                        set_window_text(eu, url);
                    }
                }
            }
            return LRESULT(0);
        }
        if id == SITES_CHK_NO_IMAGES || id == SITES_CHK_NO_JS {
            if let (Some(c), Some(tab)) = (ctrl(id), ds.tab.as_ref()) {
                let checked = SendMessageW(c, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0))).0 == BST_CHECKED.0 as isize;
                if id == SITES_CHK_NO_IMAGES {
                    tab.block_images.set(checked);
                } else {
                    tab.disable_js.set(checked);
                    if let Ok(settings) = tab.webview.Settings() {
                        let _ = settings.SetIsScriptEnabled(!checked);
                    }
                }
                set_msg("Applied to this tab · Reload to take effect");
            }
            return LRESULT(0);
        }
        let lb = ctrl(SITES_LB_MARKS);
        let eu = ctrl(SITES_EDIT_URL);
        let chk_rem = ctrl(SITES_CHK_REMEMBER);
        let cb_eng = ctrl(SITES_CB_ENGINE);
        let edit_custom = ctrl(SITES_EDIT_CUSTOM);
        let chk_blk = ctrl(SITES_CHK_BLOCK);
        let edit_exc = ctrl(SITES_EDIT_EXC);
        let edit_rules = ctrl(SITES_EDIT_RULES);
        let sel_idx = lb
            .map(|h| SendMessageW(h, LB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0)
            .filter(|&i| i >= 0)
            .map(|i| i as usize);
        let mut filter_changed = false;
        let res: Result<(), &'static str> = match id {
            SITES_BTN_ADD => ds.sites.add_bookmark(&eu.map(get_window_text).unwrap_or_default()),
            SITES_BTN_UPD => match sel_idx {
                Some(i) => ds.sites.update_bookmark(i, &eu.map(get_window_text).unwrap_or_default()),
                None => Err("Select a bookmark first"),
            },
            SITES_BTN_REM => match sel_idx {
                Some(i) => ds.sites.remove_bookmark(i),
                None => Err("Select a bookmark first"),
            },
            SITES_BTN_OPEN => {
                let raw = eu.map(get_window_text).unwrap_or_default();
                if let (Some(u), Some(tab)) = (web(&raw), ds.tab.as_ref()) {
                    let _ = tab.webview.Navigate(&HSTRING::from(u.as_str()));
                    ds.closed.set(true);
                    return LRESULT(0);
                }
                Err("Select or enter a valid web address")
            }
            SITES_BTN_CLEAR_HIST => ds.sites.clear_history(),
            SITES_CHK_REMEMBER => {
                let on = chk_rem
                    .is_some_and(|h| SendMessageW(h, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0))).0 == BST_CHECKED.0 as isize);
                ds.sites.set_remember(on)
            }
            SITES_BTN_SAVE_SEARCH => {
                let idx = cb_eng
                    .map(|h| SendMessageW(h, CB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0)
                    .unwrap_or(0) as usize;
                let eng = SearchEngine::ALL.get(idx).copied().unwrap_or_default();
                ds.sites.set_search(eng, &edit_custom.map(get_window_text).unwrap_or_default())
            }
            SITES_BTN_APPLY_BLOCK => {
                let on = chk_blk
                    .is_some_and(|h| SendMessageW(h, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0))).0 == BST_CHECKED.0 as isize);
                filter_changed = true;
                ds.sites.set_filter_prefs(
                    on,
                    &edit_exc.map(get_window_text).unwrap_or_default(),
                    &edit_rules.map(get_window_text).unwrap_or_default(),
                )
            }
            SITES_BTN_TOGGLE_SITE => {
                let cur_url = ds.tab.as_ref().map(|t| t.url.borrow().clone()).unwrap_or_default();
                filter_changed = true;
                ds.sites.toggle_site_exception(&cur_url).map(|_| ())
            }
            _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
        };
        match res {
            Ok(()) => {
                sites_refresh(hwnd, &ds.sites, lb, chk_rem, cb_eng, edit_custom, chk_blk, edit_exc, edit_rules);
                set_msg(if filter_changed {
                    "Saved locally · Reload page to apply filter"
                } else {
                    "Saved locally"
                });
            }
            Err(e) => set_msg(e),
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn browser_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            if let Some(win) = ACTIVE.with(|a| a.borrow().clone()).filter(|w| w.hwnd == hwnd) {
                win.layout();
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            if lparam.0 != 0 {
                let suggested = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            if let Some(win) = ACTIVE.with(|a| a.borrow().clone()).filter(|w| w.hwnd == hwnd) {
                win.layout();
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            if !OPENING.get() { if let Some(win) = ACTIVE.with(|a| a.borrow().clone()).filter(|w| w.hwnd == hwnd) {
                win.handle_cmd(cmd);
            }}
            LRESULT(0)
        }
        WM_MAGLEV_CMD => {
            if !OPENING.get() { if let Some(win) = ACTIVE.with(|a| a.borrow().clone()).filter(|w| w.hwnd == hwnd) {
                win.handle_cmd(wparam.0);
            }}
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Some(win) = ACTIVE.with(|a| a.borrow().clone()).filter(|w| w.hwnd == hwnd) {
                if !win.closing.replace(true) {
                    let _ = DestroyWindow(hwnd);
                }
                return LRESULT(0);
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            if let Some(win) = ACTIVE.with(|a| a.borrow().clone()).filter(|w| w.hwnd == hwnd) {
                teardown(&win);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn tab_host_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn ensure_window_classes(hinst: HINSTANCE) {
    REGISTER_CLASSES.call_once(|| unsafe {
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let bg = HBRUSH((COLOR_BTNFACE.0 + 1) as *mut core::ffi::c_void);
        for (class, proc_fn) in [
            (CLASS_BROWSER, Some(browser_wndproc as unsafe extern "system" fn(_, _, _, _) -> _)),
            (CLASS_TAB_HOST, Some(tab_host_wndproc as unsafe extern "system" fn(_, _, _, _) -> _)),
            (CLASS_SITES, Some(sites_wndproc as unsafe extern "system" fn(_, _, _, _) -> _)),
        ] {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: proc_fn,
                hInstance: hinst,
                hCursor: cursor,
                hbrBackground: bg,
                lpszClassName: class,
                ..Default::default()
            };
            if RegisterClassExW(&wc) == 0 {
                record("class_error", windows::core::Error::from_thread().code().0);
            } else {
                stage("class_registered");
            }
        }
    });
}

pub(super) fn close_if_open() {
    CANCEL.set(true);
    if let Some(win) = ACTIVE.with(|a| a.borrow().clone()) {
        if !win.closing.replace(true) {
            unsafe {
                let _ = DestroyWindow(win.hwnd);
            }
        }
    }
}

// Keep a synchronization-only handle to this WebView's browser process before
// releasing COM. No PID polling or termination. The STA must continue dispatching.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

static CLEANUPS: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> =
    std::sync::Mutex::new(Vec::new());

fn browser_process(win: &BrowserWindow) -> Option<OwnedHandle> {
    let tabs = win.tabs.borrow();
    let tab = tabs.first()?;
    let mut pid = 0;
    unsafe {
        tab.webview.BrowserProcessId(&mut pid)
            .inspect_err(|e| record("process_query_failed", e.code().0)).ok()?;
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, false, pid)
            .inspect_err(|e| record("process_open_failed", e.code().0)).ok()?;
        Some(OwnedHandle::from_raw_handle(handle.0))
    }
}

fn cleanup_after_close(dir: PathBuf, process: Option<OwnedHandle>) {
    let mut jobs = CLEANUPS.lock().unwrap();
    jobs.retain(|job| !job.is_finished());
    jobs.push(std::thread::spawn(move || {
        if let Some(process) = process {
            stage("waiting_for_browser_exit");
            let status = unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), 8000) };
            if status == WAIT_TIMEOUT {
                record("browser_exit_timeout", 0x800705b4u32 as i32);
                return;
            }
            if status != WAIT_OBJECT_0 {
                record("browser_wait_failed", windows::core::Error::from_thread().code().0);
                return;
            }
            stage("browser_exited");
        }
        remove_temp_udf_best_effort(&dir);
    }));
}

pub(crate) async fn drain_profiles() {
    let jobs = std::mem::take(&mut *CLEANUPS.lock().unwrap());
    if !jobs.is_empty() {
        let _ = tauri::async_runtime::spawn_blocking(move || {
            for job in jobs {
                let _ = job.join();
            }
        }).await;
    }
}

fn teardown(win: &BrowserWindow) {
    stage("shutdown");
    CANCEL.set(true);
    win.closing.set(true);
    win.closed_urls.borrow_mut().clear();
    let process = browser_process(win);
    for tab in win.tabs.borrow_mut().drain(..) {
        tab.revoke_all();
    }
    if let Some(c) = win.controls.borrow_mut().take() {
        unsafe {
            if IsWindow(Some(c.tooltip)).as_bool() {
                let _ = DestroyWindow(c.tooltip);
            }
        }
    }
    win.env.replace(None);
    ACTIVE.with(|a| {
        a.borrow_mut().take();
    });
    cleanup_after_close(win.udf_dir.clone(), process);
    focus_parent(win.parent_hwnd);
}

pub(super) fn open(host: WebviewWindow) -> Result<(), String> {
    if OPENING.replace(true) { return Err("Startup already in progress".into()); }
    CANCEL.set(false);
    stage("ui_dispatch");
    let result = start(host);
    if result.is_err() { record("open_failed", E_FAIL.0); }
    if result.is_err() && !CANCEL.get() && super::trace::probe().is_none() {
        let msg = format!("Check WebView2 Evergreen and profile access. Last stage: {}. See wv2-{}.jsonl if diagnostics are enabled.", super::trace::last(), std::process::id());
        unsafe { let _ = MessageBoxW(None, &HSTRING::from(msg), w!("Maglev browser startup failed"), MB_ICONERROR); }
    }
    OPENING.set(false);
    result
}

fn start(host: WebviewWindow) -> Result<(), String> {
    if let Some(existing) = ACTIVE.with(|a| a.borrow().clone()) {
        unsafe {
            let _ = ShowWindow(existing.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(existing.hwnd);
        }
        return Ok(());
    }
    stage("environment_policy");
    check_safe_env()?;
    stage("runtime_discovery");
    ensure_runtime_version()?;
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    record("com_sta", hr.0);
    if hr.is_err() {
        return Err("WebView2 requires a single-threaded COM apartment (STA)".into());
    }
    // Tauri owns this existing STA. Balance our additional COM reference.
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) { unsafe { windows::Win32::System::Com::CoUninitialize() } }
    }
    let _apartment = Apartment;
    let parent_hwnd = host
        .hwnd()
        .map_err(|_| "No application window")?;
    let parent_hwnd = HWND(parent_hwnd.0);
    let hinst: HINSTANCE = unsafe { GetModuleHandleW(None) }
        .map_err(|e| e.to_string())?
        .into();
    ensure_window_classes(hinst);

    stage("profile_prepare");
    let udf_dir = create_temp_udf()?;
    stage("profile_ready");
    let env = match create_isolated_env(&udf_dir) {
        Ok(e) => e,
        Err(e) => {
            remove_temp_udf_best_effort(&udf_dir);
            return Err(e);
        }
    };

    let mut parent_rc = RECT::default();
    let (w, h) = unsafe {
        if GetWindowRect(parent_hwnd, &mut parent_rc).is_ok() {
            ((parent_rc.right - parent_rc.left).max(960), (parent_rc.bottom - parent_rc.top).max(600))
        } else {
            (1200, 690)
        }
    };

    // Non-modal independent top-level window (never disables `main`).
    let hwnd = match unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS_BROWSER,
            w!("Maglev Desktop · Browser"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            w,
            h,
            None,
            None,
            Some(hinst),
            None,
        )
    } {
        Ok(h) => h,
        Err(e) => {
            record("hwnd_error", e.code().0);
            drop(env);
            remove_temp_udf_best_effort(&udf_dir);
            return Err(format!("Cannot create browser window: {e}"));
        }
    };
    stage("hwnd_created");
    apply_window_icon_and_id(hwnd);

    let controls = match build_controls(hwnd, hinst) {
        Ok(c) => c,
        Err(e) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            drop(env);
            remove_temp_udf_best_effort(&udf_dir);
            return Err(e);
        }
    };

    let sites = host
        .path()
        .app_config_dir()
        .ok()
        .and_then(|p| Sites::load(p.join("sites.json")));

    let win = Rc::new(BrowserWindow {
        hwnd,
        parent_hwnd,
        host,
        env: RefCell::new(Some(env)),
        udf_dir,
        controls: RefCell::new(Some(controls)),
        sites: sites.clone(),
        filter_enabled: Cell::new(true),
        filter_exceptions: RefCell::new(Vec::new()),
        filter_rules: RefCell::new(None),
        filter_status: RefCell::new(String::new()),
        tabs: RefCell::new(Vec::new()),
        active_tab: Cell::new(0),
        closed_urls: RefCell::new(Vec::new()),
        closing: Cell::new(false),
    });

    if let Some(s) = sites.as_ref() {
        let w_cb = Rc::downgrade(&win);
        s.set_on_filter_change(Box::new(move |enabled, exc, rules| {
            if let Some(w) = w_cb.upgrade() {
                w.reload_filters(enabled, exc, rules);
            }
        }));
        let (enabled, exc, rules) = s.filter_config();
        win.reload_filters(enabled, exc, rules);
    } else {
        win.reload_filters(true, vec![], vec![]);
    }

    ACTIVE.with(|a| {
        a.borrow_mut().replace(win.clone());
    });

    if let Err(e) = win.open_tab(super::trace::probe().as_deref()) {
        if win.closing.get() { return Err(e); }
        record("startup_failed", E_FAIL.0);
        teardown(&win);
        CANCEL.set(false);
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return Err(e);
    }

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    win.layout();
    stage("visible");
    Ok(())
}
