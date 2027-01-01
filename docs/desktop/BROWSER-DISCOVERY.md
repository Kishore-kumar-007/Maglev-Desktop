# Browser Files · implementation map

Status: **Implemented locally on Linux (MD-078)** — pure bounded `browser_discovery.rs` + floating trusted GTK `Files (N)` popover in `browser_linux.rs` with opaque IDs and URL-only `Review` handoff. Windows remains disabled by default.

Design notes & upstream map (implemented core row set; opt-in `Get Info` probe deferred):

| Upstream reference | Desktop decision |
| --- | --- |
| components/browser/FilesButton.tsx and utils/browser/filesButton.ts | Recreate the compact tab-local count in trusted GTK chrome. Do not overlay remote DOM or import React Native. |
| components/browser/FoundTray.tsx and foundFilter.ts | Reimplement counts, type and extension filters, sorting and small-file suppression. Keep unknown sizes distinct from zero. Android's 500-item bound also needs a byte budget on desktop. |
| components/browser/useFoundSize.ts and FoundDownload.tsx | Reuse the existing desktop review path. Get Info requires an explicit guarded request. Never port cookie or request-header forwarding. |
| utils/browser/mediaHit.ts and components/browser/streamChoice.ts | Retain the distinction between direct resources, manifests and local blobs. Do not port script injection. Suppress segments. Provider extraction is deferred. |
| components/add/SelectionCard.tsx, utils/fileTree.ts and utils/addSpace.ts | Reimplement mixed folder selection and compare selected bytes with destination capacity. Treat unavailable free space as unknown. Rust remains responsible for admission. |

Start in desktop/gui/src-tauri/src/browser_linux.rs at tab creation. Attach native WebKit resource observers before navigation. Associate each request with the tab, navigation generation and observed method. Invalidate on navigation or destruction, reject stale callbacks, and never infer GET from a URL. Use the final response metadata and reject unsafe redirect chains. A scan refreshes the current observations without replaying traffic.

Keep exact URL identity in a bounded in-memory Rust collection. Different query strings can select different bytes. Pass only opaque IDs, sanitized names, host, classification and known metadata to chrome. Resolve the ID again at explicit review. No probe on discovery, persistence, remote IPC or automatic download. Route magnets and torrent files to review. Preserve browser_provenance.rs fail-closed checks. Windows remains disabled by default and needs separate native evidence.

Acceptance needs loopback fixtures for duplicate names, distinct signed queries, late responses, POST, tab close, manifests, unknown lengths and eviction. Verify no hidden requests and no URL secrets in logs.

## MD-081 Linux update

The mapping above describes the initial plan. Linux now observes WebKit resources and retains response-matched GET candidates. The GTK Files panel filters by filename, host, type, extension and minimum known size. All shown selects only filtered rows. Dismiss removes observations only. Refresh list redraws retained observations without replaying traffic. Get Info checks one selected HTTP candidate using LinkGrabber's guarded probe, without browser cookies. Cancel or navigation discards the task. Send to LinkGrabber persists eligible URLs, including query strings, for review and availability checks. Do not stage confidential URLs. Torrent and manifest entries are excluded from bulk HTTP staging. Use LinkGrabber for assignment and start decisions. Direct package creation from Files remains pending.

The WebKit 3.1.0 generated sent-request handler assumes a non-null redirect response on initial requests. Use the nullable dynamic signal handler instead. Recheck debug builds with scripts/desktop/browser/smoke.sh --discovery under Xvfb.
