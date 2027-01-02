# Desktop architecture

## Published 0.3 execution path

The [CLI](../../desktop/cli/main.rs) and [Tauri host](../../desktop/gui/src-tauri/src/main.rs) use the same [Rust adapter](../../desktop/engine/mod.rs), compiled through the desktop-cli feature of maglev-core. The state-directory lock permits one writer. The frontend consumes snapshots and sends explicit commands. It does not manage its own transfer database.

1. **Direct transfers.** Downloads::http_only() keeps torrent networking out of HTTP startup. The core owns requests, segmented I/O, recovery and optional verification. Preserve staging and collision checks across cancellation.
2. **Link collection.** [LinkGrabber](../../desktop/engine/linkgrabber.rs) stores staged candidates and bounded inspection results. Inspection and adding a transfer are distinct user decisions. The catalog groups jobs without moving files.
3. **Torrents.** [The adapter](../../desktop/engine/torrents.rs) lazily initializes vendored librqbit on the existing runtime with independent persistence and shared storage admission. Never construct a second HTTP manager. Local metadata inspection can run offline. Magnet resolution requires network consent. Restore paused and [check ownership](../../desktop/engine/torrents/storage.rs) before creating files.
4. **GUI.** The [React entry](../../desktop/gui/ui/src/main.tsx) renders the trusted interface. Keep throttled snapshots authoritative and drain transfers on shutdown. Android continues to use the original JNI initialization path.

## Browser boundary under development

Remote pages must never run in the privileged application WebView. The experimental Linux browser uses an ephemeral native WebKitGTK context without Tauri registration. A confirmed URL goes to review without cookies or arbitrary headers. Privileged events stay with the trusted UI. Windows requires a separate verified WebView2 environment. See the [design audit](BROWSER.md) and [public support matrix](DEVELOPMENT_STATUS.md).

## Historical implementation notes

The following audits describe earlier revisions. The initial Windows blockers and constructor constraints predate the qualified builds.

## Source audit at 7148be44b

- src/lib.rs exports MaglevEngine and http_dl/mod.rs exports Downloads including the driver. Disabling default jni-bridge removes src/jni.rs exports but jni 0.21 remains unconditional. Android log and mobile Boost have host alternatives. Kotlin owns SAF, service lifetime and retry scheduling. A desktop caller must supply configuration, writable private state, governance and startup release (including target-free initialization).
- Reuse machine.rs and rules.rs via the driver. Tokio and reqwest 0.13 handle HTTP/1.1 with HTTP/2 fallback. driver/segments.rs checks 206 ranges and validators, including loopback tests. Inspect driver.rs slice checks for absent validators before promising safe reuse. Keep maglev-downloads.json private. sidecar.rs stores sanitized URL, size, validator and segment offsets in .maglev-dl.json beside .part. Preserve staged writes and test process death separately from in-process pause. Follow specs/link-downloads and specs/sidecar-flush.
- Disabling JNI still builds torrent, adblock and native LAME dependencies. vendor/librqbit/MAGLEV_PATCH.md includes priority, rate limits, web seeds, tracker, encryption, mobile peers and bitfield persistence changes. Patched librqbit-core parses web seeds and UTF-8 metadata. The local rustls-platform-verifier uses bundled Mozilla roots, so review enterprise trust and LGPL LAME distribution before shipping.
- Windows source blockers include unconditional Unix FileExt and MetadataExt in takeover.rs and FileExt in http_dl/driver/existing_run.rs. Audit engine/tests.rs permissions and symlinks separately. driver.rs has seek_write on Windows (guard zero progress), but non-Unix space_at returns None and same_volume always true. Unknown space may allow writes. Verify volume-aware admission, locked files and no-replace finalization on NTFS. Vendored filesystem support includes Windows branches but the full dependency graph needs native testing.
- Prefer a thin Rust adapter and existing state subject to restart evidence. Defer Tauri 2, React, TypeScript and additional persistence. No engine changes in this audit.

Two concrete integration constraints in driver/manager.rs and driver.rs matter for MD-008. Public Downloads::new requires an Arc<Session> even for direct links. The optional-session builder is module-private. Kotlin supplies retained secret links, so start with stable unsigned URLs and require fresh authorization when needed. parse_options rejects expected_hash as Unsupported. The CLI must independently compare SHA-256 against a trusted digest and avoid exposing a failed file as verified.

## Phase 0.5 storage audit

MD-011 replaces the earlier Windows fallbacks. platform.rs shares positional reads and writes with takeover and HTTP. Windows uses seek_read/seek_write, checked offsets and zero-progress errors. FILETIME preserves timestamp precision. Win32 volume queries use the closest existing folder and volume GUIDs, conservatively grouping unknown volumes. Unknown capacity still follows the engine's permissive policy. Windows final moves use MoveFileExW without replacement. Relocation copies only across devices on Windows. Copy fallback now claims a new target exclusively on all platforms. Same-volume Unix rename behavior stays unchanged.

The public filename sanitizer strips paths and forbidden characters. Windows additionally treats spaced device stems and superscript digits as reserved. Future callers still need directory confinement, case-insensitive collision tests and long-path checks. No resumable cross-volume copy journal exists. Abrupt exit during copy can leave both source and partial destination. Metadata replacement in meta.rs uses staged rename, which may fail on open handles. Test sidecar recovery on NTFS before support claims.

Reviewed vendored librqbit storage/filesystem/{fs,opened_file,sparse}.rs. Windows branches exist, including positional writes without zero-progress handling in the vendor loop. No vendor edits. Audit native LAME C build, TLS roots, Boost's /dev/urandom fallback and Windows path fixtures separately before shipping. Win32 signatures checked against windows-sys 0.61.2 src/Windows/Win32/Storage/FileSystem/mod.rs from the lockfile.

MD-013 uses the existing driver with no session. Start with a dedicated private folder and any required blocking tags, then explicitly call pump after policy setup and govern periodically. Restore reads saved jobs and sidecars during construction. No torrent-wide speed limit is available. Existing signed URL recovery restrictions still apply.

## MD-014 · Expected SHA-256 design (superseded by MD-019)

At design time parse_options rejected expected_hash. transfer.rs finish ignores sync errors and sends HashOk unconditionally for ordinary complete files, including the completed 416 path. machine.rs already defines HashBad and KeepFile. A checksum state name alone proves nothing about bytes on disk.

1. Before implementation extend specs/link-downloads and the persistence contract. Accept a trusted SHA-256 supplied as exactly 64 hex characters. Normalize once, persist algorithm and bytes with the private record before transfer, bind them to the download identity and reject malformed or lost verification requirements. Preserve the no-digest flow. Scope initially covers direct files without media transforms.
2. Funnel normal completion, all segments complete, resumed 416 and restart into one check before final naming. Stop and join writers, check lengths and complete coverage, require sync success. Stream the entire part in order from byte zero through a vetted SHA-256 library on a blocking worker with a bounded buffer. Network-arrival hashing cannot prove previously saved or out-of-order bytes.
3. Serialize completion per job. Pin file identity, prevent concurrent mutation and reject substituted paths or changed metadata before promotion. Only a matching digest and current generation may finalize with a same-volume no-replace move. If copying across volumes, verify the staged destination before publishing. On mismatch retain the private part and evidence, signal HashBad, and require explicit restart or removal. Never expose it as complete. I/O failure is retryable and distinct from mismatch.
4. Check cancellation between chunks and again under the completion lock. Invalidate stale worker generations on retry or removal. Persist interrupted verification, retain valid partial bytes and rehash from zero after restart. Reconcile crashes between promotion and saving the finished state by rechecking identity and digest.
5. Exercise empty and known fixtures, invalid digest, single and split transfer, resumed corruption in an earlier segment, changed validator, completed 416, cancellation, restart, disk errors, destination races and no-digest behavior. Match an independent SHA-256 and verify that failed cases never publish a finished path.

### MD-019 persistence contract

Only HTTP-only direct adds accept expected_hash with alg sha256 and exactly 64 ASCII hex digits. Persist the 32-byte expected_sha256 in the private record before probing. A separate checksum_required marker rejects missing values on load. Existing records default to neither field. Keep the digest through retry and restart. Verifying restarts from byte zero without a new network request. Serialize promotion under the manager lock against pause, shutdown and removal. Keep Android JNI, probe, refresh, stream and conversion behavior unchanged.

From Downloads::http_only use e.g. `{"expected_hash":{"alg":"sha256","hex":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}}` for the three bytes abc. Supply a trusted digest independently of the URL. A private manager directory and download directory under exclusive control are required. The store is trusted local state, not authenticated against malicious edits. Avoid sharing it with older clients that ignore new fields.

The driver checks regular files, syncs, checks known length and hashes positional reads in order using RustCrypto sha2 with a 128 KiB buffer. A Tokio task ID binds the check to the current transfer. Pause or shutdown invalidates it. verify_pending keeps local work independent of URL validity across a pause or publication error. A mismatch retains the part, blocks automatic retry and requires explicit retry from zero or removal. I/O errors use the existing permission error. No expected digest keeps existing naming and completion behavior.

In the locked finish step a successful check must supply a live handle matching the staging path and original size and modification time. Create the final name by a no-replace hard link, save Finished, then unlink the part and sidecar. Replay a crash before save by rehashing the part and accepting only an identical linked destination. Restore cleans matching leftover links after save. A different destination or unsupported hard links fail closed. This does not provide cross-volume publication, protection against hostile concurrent filesystem mutation or guaranteed power-loss durability. Test actual NTFS behavior through MD-018.

## Desktop GUI and packages

One Tauri process owns Desktop. A single watch subscription coalesces updates. Each authoritative snapshot is serialized under the session lock with increasing sequence, and commands and focus refresh use the same ordering. Only the source host is sent. Closing drains the HTTP manager. desktop.json contains preferences and a Rust catalog keyed by stable package IDs with job-ID membership. Legacy jobs remain independent. CLI doesn't need GUI metadata. Moves change membership only.

The desktop-only ArchiveManager owns one blocking worker permit and watch-based progress. Package options live with stable IDs in the existing desktop.json catalog. Archive receipts in archives.json remain separate from HTTP completion. See [archive policies](ARCHIVES.md).

## Transfer controls

[Queue semantics](QUEUE.md) live in desktop/engine/queue.rs. Tauri serializes GUI requests through the session mutex. The adapter serializes each engine operation with shutdown and uses driver governance for admission, then drains worker turns before synchronizing offsets. HTTP holds are durable. Torrent exceptions bind to live handles and expire on process exit. No extra runtime or queue database. Bulk IPC reduces frontend round trips but individual driver updates can still persist separately.

### External browser review

The [extension](EXTENSION.md) is separate from the integrated browser. The popup sends bounded requests through desktop/native-host to the opted-in GUI session in src/bridge.rs. HTTP staging uses the existing LinkGrabber catalog without probing. Magnets use the main window review event. There is no second engine or browser-facing HTTP server. Upstream Maglev attribution and Android initialization are unchanged.
