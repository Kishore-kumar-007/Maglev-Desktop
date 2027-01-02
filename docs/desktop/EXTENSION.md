# Maglev browser extension · developer preview

This optional extension sends selected links to a running Linux Maglev Desktop. It does not replace the integrated browser. Both Firefox (`162.0.1`) and Chromium-family Brave Origin Nightly (`Chrome/160.0.8195.60`, MV3) have disposable-profile runtime verification against release binaries. Windows transport is unavailable.

## Try it in a disposable Linux account

From the checkout root, build the desktop UI and GUI as usual, then run

```sh
cargo build --locked -j 2 --manifest-path desktop/native-host/Cargo.toml
python3 desktop/extension/build.py
host="$PWD/desktop/native-host/target/debug/maglev-native"
python3 desktop/extension/register.py install firefox "$host"
python3 desktop/extension/register.py check firefox "$host"
```

Registration affects the current user across profiles. Use an isolated account or the automated test below. Keep the executable in place. Conflicting or unreadable manifests are preserved. For developer testing substitute `chromium`, `chrome`, `brave`, `brave-origin`, `brave-origin-nightly` or `edge` consistently for `firefox`. Chromium-family registration honors an absolute `XDG_CONFIG_HOME` (falling back to `~/.config` when unset or relative); Firefox uses `~/.mozilla/native-messaging-hosts`. Sandboxed browser packages may lack host access.

1. Launch Maglev. In Settings enable **Allow external browser review**, save and check the listener.
2. In [Firefox temporary extensions](https://extensionworkshop.com/documentation/develop/temporary-installation-in-firefox/) load `desktop/extension/dist/firefox/manifest.json`. For [Chromium developer mode](https://developer.chrome.com/docs/extensions/get-started/tutorial/hello-world) load the unpacked `desktop/extension/dist/chromium` directory.
3. On a regular HTTP page open the popup (Alt+Shift+M where available). Check the connection, inspect links, filter and select. Review hosts carefully. File types are filename hints. Sending saves full URLs including queries in LinkGrabber. Avoid session links and secrets. Select magnets individually for torrent review.
4. In LinkGrabber review and explicitly recheck before starting. Staging performs no probes. Failed or ambiguous delivery warrants checking the list before retrying. Browser downloads remain under browser control.
5. To disconnect, disable the desktop setting, unload the extension and run `python3 desktop/extension/register.py remove firefox "$host"` with the same browser and path. If disconnected unexpectedly, check the running instance, setting, registration, binary permissions and extension ID.

## Boundaries

[Firefox](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_messaging) and [Chromium](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging) launch org.maglev.desktop with distinct manifest allowlists. The host validates caller arguments and native-endian length-prefixed JSON, then forwards a single v1 request over an abstract Linux socket. Both ends check the peer UID. Other same-user software can impersonate a peer. The bridge assumes a trusted OS account. No TCP endpoint, launch operation, arbitrary commands, headers, cookies or filesystem API. Only the existing owner serves requests. [Edge registration](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging) on Windows also needs a separately tested, current-user restricted transport.

Requests carry v, id, op and links. Operations are status (HTTP summary), focus, open, stage and magnet. Limits are 128 KiB per frame, 100 links and 8192 per URL. The listener serializes requests and caches up to 16 `stage` (`"ok"`) or `magnet` (`"review_requested"`) responses for replay and same-`id` conflict detection. IDs are session-local. Stage deduplication also checks existing records. Sending a second magnet while the torrent dialog is idle-open updates the input and drops any previous preview token. Review requests do not prove a download started.

The extension uses activeTab and scripting for explicit top-page discovery, [context menus](https://developer.chrome.com/docs/extensions/reference/api/contextMenus) for user actions, storage for preferences and transient per-nonce review context (`pending:<id>`, swept after 60s), and nativeMessaging for delivery. Click-time `pageUrl`/`origin` capture lets Chromium MV3 `windows.create` popups validate explicit offers without `"tabs"` permission and reject cross-origin navigation changes. Private browsing is excluded. Scans stop at 25,000 elements or 500 eligible candidates, enforce the 128 KiB UTF-8 byte budget without aborting on an oversized URL, and show at most 100. No background harvesting. Host and extension filters are independent.

[Firefox download items](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/downloads/DownloadItem) and [Chrome downloads](https://developer.chrome.com/docs/extensions/reference/api/downloads) cannot establish safe anonymous GET replay and transactional takeover for every download. Automatic interception remains deferred and unavailable for alpha (MD-086). Manual staging does not reproduce POST, blob, DRM or authenticated sessions. [Clipboard access](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Interact_with_the_clipboard) is outside this extension; opt-in desktop clipboard monitoring stays OFF / deferred post-alpha (Wayland unfocused reads require privileged compositor data-control protocols that expose copied secrets). Keep explicit paste until consent, Wayland availability, password-manager exclusion hints, and sensitive-data handling are tested.

## Verification

```sh
cargo test --locked -j 2 --manifest-path desktop/native-host/Cargo.toml
node --test desktop/extension/tests/shared.test.cjs
python3 -m unittest desktop/extension/tests/test_register.py -v
desktop/extension/tests/smoke.sh
```

Disposable-profile release checks passed for context-menu review (`link`, `image`, `selection`, `page`, `Show Maglev Desktop`), single-magnet review handoff with zero peer discovery, replay/conflict detection, uppercase `MAGNET:?` / mixed `xt` parity, large-page caps (`25,000` elements / `100` shown / UTF-8 byte budget), stale/expired/navigated popup cleanup, and Brave Origin Nightly MV3 service-worker lifecycle (see `QA.md`). The smoke test requires the debug GUI and host, Firefox, Python, Xvfb, D-Bus, X11 development files, a C compiler, xdotool and screenshot tooling. It prints the disposable fixture location. Inspect screenshots there. Layout-dependent clicks may need revision on other Firefox builds. Before distribution review [Mozilla policies](https://extensionworkshop.com/documentation/publish/add-on-policies/), [Chrome policies](https://developer.chrome.com/docs/webstore/program-policies/) and [Edge submission requirements](https://learn.microsoft.com/en-us/microsoft-edge/extensions/publish/publish-extension), including data disclosures, assigned IDs and host packaging. No store builds are qualified.
