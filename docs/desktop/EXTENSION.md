# Maglev browser extension · developer preview

This optional extension sends selected links to a running Linux Maglev Desktop. It does not replace the integrated browser. Firefox has a disposable-profile smoke test. Chromium-family builds share the popup and use a service worker. Actual Chromium runtime qualification is pending. Windows transport is unavailable.

## Try it in a disposable Linux account

From the checkout root, build the desktop UI and GUI as usual, then run

```sh
cargo build --locked -j 2 --manifest-path desktop/native-host/Cargo.toml
python3 desktop/extension/build.py
host="$PWD/desktop/native-host/target/debug/maglev-native"
python3 desktop/extension/register.py install firefox "$host"
python3 desktop/extension/register.py check firefox "$host"
```

Registration affects the current user across profiles. Use an isolated account or the automated test below. Keep the executable in place. Conflicting manifests are preserved. For developer testing substitute chromium, chrome, brave or edge consistently for firefox. Sandboxed browser packages may lack host access.

1. Launch Maglev. In Settings enable **Allow external browser review**, save and check the listener.
2. In [Firefox temporary extensions](https://extensionworkshop.com/documentation/develop/temporary-installation-in-firefox/) load `desktop/extension/dist/firefox/manifest.json`. For [Chromium developer mode](https://developer.chrome.com/docs/extensions/get-started/tutorial/hello-world) load the unpacked `desktop/extension/dist/chromium` directory.
3. On a regular HTTP page open the popup (Alt+Shift+M where available). Check the connection, inspect links, filter and select. Review hosts carefully. File types are filename hints. Sending saves full URLs including queries in LinkGrabber. Avoid session links and secrets. Select magnets individually for torrent review.
4. In LinkGrabber review and explicitly recheck before starting. Staging performs no probes. Failed or ambiguous delivery warrants checking the list before retrying. Browser downloads remain under browser control.
5. To disconnect, disable the desktop setting, unload the extension and run `python3 desktop/extension/register.py remove firefox "$host"` with the same browser and path. If disconnected unexpectedly, check the running instance, setting, registration, binary permissions and extension ID.

## Boundaries

[Firefox](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_messaging) and [Chromium](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging) launch org.maglev.desktop with distinct manifest allowlists. The host validates caller arguments and native-endian length-prefixed JSON, then forwards a single v1 request over an abstract Linux socket. Both ends check the peer UID. Other same-user software can impersonate a peer. The bridge assumes a trusted OS account. No TCP endpoint, launch operation, arbitrary commands, headers, cookies or filesystem API. Only the existing owner serves requests. [Edge registration](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging) on Windows also needs a separately tested, current-user restricted transport.

Requests carry v, id, op and links. Operations are status (HTTP summary), focus, open, stage and magnet. Limits are 128 KiB per frame, 100 links and 8192 per URL. The listener serializes requests and caches up to 16 successful requests for replay detection. IDs are session-local. Stage deduplication also checks existing records. Review requests do not prove a download started.

The extension uses activeTab and scripting for explicit top-page discovery, [context menus](https://developer.chrome.com/docs/extensions/reference/api/contextMenus) for user actions, storage for preferences and transient review context, and nativeMessaging for delivery. Private browsing is excluded. Scans stop at 25,000 elements or 500 candidates and show at most 100. No background harvesting. Host and extension filters are independent.

[Firefox download items](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/downloads/DownloadItem) and [Chrome downloads](https://developer.chrome.com/docs/extensions/reference/api/downloads) cannot establish safe anonymous GET replay and transactional takeover for every download. Automatic interception stays unavailable. Manual staging does not reproduce POST, blob, DRM or authenticated sessions. [Clipboard access](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Interact_with_the_clipboard) is outside this extension. Keep explicit paste until desktop consent, Wayland availability and sensitive-data handling are tested.

## Verification

```sh
cargo test --locked -j 2 --manifest-path desktop/native-host/Cargo.toml
node --test desktop/extension/tests/shared.test.cjs
desktop/extension/tests/smoke.sh
```

The smoke test requires the debug GUI and host, Firefox, Python, Xvfb, D-Bus, X11 development files, a C compiler, xdotool and screenshot tooling. It prints the disposable fixture location. Inspect screenshots there. Layout-dependent clicks may need revision on other Firefox builds. Before distribution review [Mozilla policies](https://extensionworkshop.com/documentation/publish/add-on-policies/), [Chrome policies](https://developer.chrome.com/docs/webstore/program-policies/) and [Edge submission requirements](https://learn.microsoft.com/en-us/microsoft-edge/extensions/publish/publish-extension), including data disclosures, assigned IDs and host packaging. No store builds are qualified.
