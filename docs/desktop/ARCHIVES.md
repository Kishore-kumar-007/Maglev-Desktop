# Desktop Archive Extraction Architecture (MD-032)

## 1. Goals and Boundaries

Provide desktop-only, framework-independent archive extraction inside `desktop/engine/archives/` (gated behind `maglev-core`'s `desktop-cli` feature so **Android builds gain zero dependencies and remain unchanged**).

- **Default off:** Automatic extraction is disabled by default for all existing and new installations.
- **Independent lifecycle:** A successful download whose extraction fails, cancels, or needs a password **remains a completed download**.
- **Never execute or delete:** Never auto-run extracted files and never auto-delete source archives.
- **No silent external CLI dependency:** Do not require `unzip`, `7z`, or `unrar` installed on the user's machine.
- **Concurrency:** At most **1** active extraction worker at a time (conservative for 8 GB RAM laptops) running on a blocking worker thread outside the GUI thread.

## 2. Format & Crate Evaluation

| Format | Current status | Crate / Mechanism | License & Notes |
|---|---|---|---|
| **ZIP (Stored + Deflate, Zip64)** | **Implemented** | Pure-Rust parser reusing already-locked `flate2 = 1.1.11` (`miniz_oxide = 0.9.1`) and `crc32fast = 1.5.5` | MIT/Apache-2.0; zero new crates or Cargo fetches; full safety control over paths, ratios, Zip64, CRC-32, cancellation, and staging |
| **ZIP (encrypted: ZipCrypto / AES)** | Detected (`password_required` / unsupported) | Header flag bit 0 detection; decryption deferred until a vetted crypto path is wired without persisting plaintext passwords | Prevents silent failure or corrupt output |
| **Multipart ZIP (`.zip.001`, `.zip.002`, …)** | Pattern detection (`waiting_for_parts` / honest unsupported) | Recognizes numbered volume sets and waits for sequential parts without extracting prematurely | Spanning/split assembly requires volume validation before opening EOCD |
| **TAR / TAR.GZ / TGZ** | Streaming regular files and folders | tar 0.4.47 and flate2. TAR.XZ deferred |
| **7z (`.7z`, `.7z.001`, …)** | Pattern detection + honest `unsupported` | Evaluate `sevenz-rust2` (Apache-2.0, pure Rust) in a later phase | Avoids native C/C++ bundling; multipart detection implemented |
| **RAR (`.rar`, `.part01.rar`, …)** | Pattern detection + honest `unsupported` | Redistribution review outstanding; do **not** vendor proprietary `unrar` | Users receive a clear unsupported-format notice; archive preserved |

## 3. Extraction State Machine (9 States)

Persisted atomically in `<state_dir>/archives.json` (private mode `0o600` on Unix; bounded reads; never stores passwords).

1. `waiting_for_download` — Job is still downloading or verifying checksums; extraction will not begin.
2. `waiting_for_parts` — Recognized multipart member completed, waiting for missing sequential volume(s).
3. `ready` — Archive is complete (and verified if checksum requested) and eligible to extract.
4. `extracting` — Blocking worker actively unpacking into a sibling hidden staging directory (`.maglev-extract-<id>`).
5. `password_required` — Archive entry has encryption flag set; requires user-supplied password (kept in memory only, never logged or saved).
6. `completed` — Format checks passed, safely promoted into destination without overwriting unrelated files, staging removed.
7. `failed` — Corrupted archive, CRC mismatch, safety guard rejection, unsupported method, or I/O/disk-space failure (source archive preserved).
8. `cancelled` — User cancelled mid-extraction; staging directory cleaned up without touching unrelated destination files.
9. `interrupted` — Process shut down or crashed while `extracting`; marked `interrupted` on restart so user can retry safely without losing the archive or destination files.

## 4. Safety Protections (Enforced Before Every Write)

- Reject absolute paths, drive prefixes, `..` traversal, empty names, backslashes in Unix components, control characters, trailing spaces/dots, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM0-9`, `LPT0-9`, superscript digits).
- Reject symlinks, hard links, FIFOs, and special Unix mode entries (`(external_attrs >> 16) & 0o170000` must be `0`, regular `0o100000`, or dir `0o040000`).
- Reject duplicate normalized (case-insensitive) output paths inside the same archive.
- Enforce bounded archive limits:
  - Max entry count: `10_000` files/directories
  - Max single entry uncompressed size: `4 GiB`
  - Max total extracted bytes: `16 GiB`
  - Max compression ratio (zip-bomb guard, checked on declared AND actual streamed bytes, plus hard cap at declared `uncompressed_size`): `200:1` for entries `>= 1 MiB` (note: extremely repetitive >= 1 MiB logs or sparse payloads compressing beyond 200:1 are intentionally rejected to protect 8 GB laptops)
  - Free-space check via existing `free_space()` helper (reserve margin preserved)
- No recursive extraction (nested `.zip` files remain ordinary files).
- Stage privately in the destination parent. See MD-064 below for publication and recovery limits.
- Live UI updates: `ArchiveManager::subscribe()` pushes a `watch` notification on every state transition and throttled (~4 Hz) during active progress ticks so extraction stays live even when downloads are idle.
- Restart safety: both `extracting` and queued `ready` records become `interrupted` on restart so nothing stays stuck silently.
- Password hygiene: never log, never write to `archives.json` (written atomically with mode `0o600` on Unix) or `desktop.json`.
- Custom ZIP reader vs `zip` crate tradeoff: the custom reader covers Stored/Deflate, Zip64, data descriptors, UTF-8 filenames, CRC-32, cancellation, and staging with zero new crates (reusing locked `flate2` and `crc32fast`), keeping Android's dependency graph unchanged and offline Cargo builds reproducible. Tradeoff: legacy non-UTF-8 CP437 filenames, ZipCrypto/AES decryption, BZip2/Zstd/LZMA methods, and multi-disk spanning are rejected rather than supported. Re-evaluate adopting the `zip` crate (with default features off, pure-Rust backends) when encrypted ZIP decryption or non-UTF-8 legacy archives become required.

## 5. Destination Policies

- `subfolder` (default): extract into `<parent>/<sanitized_archive_stem>/` (creates a collision-safe folder if needed).
- `beside`: extract entries directly into `<archive_parent>/` (still refuses overwriting any existing file).
- `custom`: extract into user-configured absolute directory (must be outside `state_dir`).
- Manual extraction requires a completed job and successful verification when requested.

## 6. Multipart Detection Rules

Conservative filename pattern recognition (`archive.part01.rar`, `archive.7z.001`, `archive.zip.001`, case-insensitive):
- Identifies stem, volume index (1-based), total digits width, and family (`rar`, `7z`, `zip`).
- Filename match alone **never** proves archive completeness: if earlier/later volumes are absent or still downloading, state remains `waiting_for_parts` (and deduplication ensures the set triggers extraction at most once).
- For Slice 1, multipart `.rar`/`.7z`/`.zip.001` sets stay honest: `waiting_for_parts` while incomplete, then clear `unsupported` message once all matching parts finish (since multi-volume EOCD spanning and 7z/RAR decoders are not yet bundled).

## MD-064 · Desktop reader review

- [tar-rs](https://github.com/composefs/tar-rs) 0.4.47 uses MIT or Apache-2.0 and brings filetime 0.2.30. Disable xattrs and keep both behind desktop-cli. This version is beyond the [PAX size fix](https://rustsec.org/advisories/RUSTSEC-2026-0068.html). Use raw iteration, never unpack. Accept UTF-8 regular files and directories, bounded local PAX path and ignorable timestamps/ownership. Reject size overrides, sparse files, links, devices, GNU extensions and unknown metadata. Require two end blocks. TAR header checksums do not authenticate payloads. Use expected SHA-256 for integrity.
- [flate2](https://docs.rs/flate2/latest/flate2/read/struct.MultiGzDecoder.html) already supplies streaming gzip. Read through EOF for trailer checks. Count headers and bound the expanded stream by 200 times source length with a 1 MiB allowance for small inputs and an absolute 16 GiB plus 32 MiB framing ceiling. Stream payloads in 64 KiB chunks with cancellation between reads. Progress totals are unknown until completion. No new native runtime is needed. MSVC execution of the additions remains pending.
- [zip](https://docs.rs/zip/latest/zip/) is an MIT candidate for encrypted entries. Before changing the parser compare entry limits before directory allocation, authentication at EOF, wrong-password handling and feature-selected crypto dependencies against the current fixtures. No password is accepted today.
- [sevenz-rust2](https://docs.rs/sevenz-rust2/latest/sevenz_rust2/) succeeds the unmaintained sevenz-rust. [RustSec 2026-0624](https://rustsec.org/advisories/RUSTSEC-2026-0624.html) requires 0.21.1 or later for its extraction fix. For this and [lzma-rust2](https://docs.rs/lzma-rust2/latest/lzma_rust2/) review Apache terms, cap dictionaries and solid-block memory before allocation and prove cancellation inside long decodes. Pure Rust reduces cross-platform linking work. Password and multi-volume support still require independent fixtures.
- [libarchive](https://github.com/libarchive/libarchive) offers streaming and broad format coverage. Native MSVC packaging, codec-dependent licenses, security updates and library version drift make it a separate decision. RAR stays detection-only. Before distributing any UnRAR component review its specific license and redistribution conditions. A future explicit user-installed tool could stream through a restricted adapter after version checks, with no shell, password arguments, automatic install or direct destination writes. No legal clearance or exhaustive advisory audit is claimed.
- One worker serializes publication. A new folder uses an atomic no-replace move on Linux or Windows. Existing directories use pinned parents and per-file no-replace operations. Rollback checks file identity before unlinking. Empty directories can remain. A hostile concurrent replacement during the final identity check and unlink is outside this guarantee. Interrupted merges may need manual review. Never reclaim stale staging by filename alone. Space checks cannot reserve disk space against other processes.

## MD-065 · Package policy

The persisted catalog defaults old groups to inherited automatic extraction and destination. An explicit manual request ignores automatic and wait flags, uses the package destination override if present and otherwise uses global settings. Automatic work is evaluated on download snapshot changes. Only finished jobs with successful verification when requested are eligible. Wait-all also requires every current member to satisfy that rule. Add all members before starting when a group must be processed together. A new member cannot retroactively hold a running extraction. Changes to settings do not immediately replay history.

Package destination uses the stored folder, even when logical membership changes without moving files. Beside, custom, inherited and archive-subfolder are separate choices. Options are copied at enqueue. Existing records are keyed by job ID and suppress automatic retries after moves, renames, failure or interruption. Manual retry may encounter already published files. Preservation, no overwrite and no recursion remain mandatory. Missing volumes do not trigger automatic assembly. A detect-only record may require manual retry to refresh.

## MD-066 · Recovery Hardening, Stale Staging & Encrypted-ZIP Evaluation

- **Fail-closed extraction history (`archives.json`):** `ArchiveManager::open` inspects `archives.json` with `symlink_metadata`, rejects symlinks/directories/non-regular paths, bounds reads via `take(MAX_STATE_BYTES + 1)` (`4 MiB`), caps records at `MAX_HISTORY_RECORDS = 10_000`, validates non-empty matching `job_id` keys and `message <= 1,024` bytes, and refuses to overwrite or enqueue new extractions while `history_issue()` is set (preserving damaged bytes for manual review and surfacing `extraction_error` in `Inspector → Extraction`). `persist_map` rejects oversized serialized output before touching disk and propagates write errors so `start_extract` rolls back in-memory state if `state_dir` is read-only.
- **Interrupted promotion & rollback (`publish.rs`, `tar_stream.rs`):** On the non-Linux `hard_link` + `remove_file` fallback, if unlinking `src` fails after linking `dst`, `dst` is unlinked only after verifying matching file identity so no orphaned partial promotion remains. `tar_stream.rs` uses checked padding/offset arithmetic (`checked_next_multiple_of` + `checked_add`). Multi-file merges into existing directories roll back files promoted in the same run on collision or cancellation without touching pre-existing unrelated files.
- **Stale staging ownership:** `ExtractRecord` persists an optional `staging_dir` basename (`#[serde(default)]`, backward compatible) while staging is active and clears it after move/cleanup. On restart after shutdown or crash, `Interrupted` messages name the retained private staging folder for manual review. Maglev **never** auto-deletes stale staging directories by filename alone, and `remove_staging` refuses symlinks.
- **Password-protected ZIP evaluation (deferred — no crypto crate added offline):**
  - **ZipCrypto (PKWARE traditional):** cryptographically broken and weak against known-plaintext attacks; offers no authenticated tag beyond a 1-byte/CRC check. Avoid recommending it as secure encryption.
  - **WinZip AES (AE-1 / AE-2, method 99):** uses PBKDF2-HMAC-SHA1 + AES-CTR + HMAC-SHA1-80 authentication verified at EOF. Supporting it requires either adopting `zip` (MIT, default features off, pure-Rust `aes-crypto` feature, careful audit of entry-count limits *before* central-directory allocation, EOF MAC enforcement, wrong-password retry state, and Cargo lock/offline fetch) or adding `aes`/`hmac`/`pbkdf2`/`sha1` directly.
  - **Required ephemeral UX contract before enabling decryption:** keep password strictly in memory (`Zeroizing<String>`), never write to `archives.json`/`desktop.json`/logs/CLI args, clear immediately after the worker finishes or fails, bound wrong-password attempts, require authentication verification before promotion (never expose unauthenticated partial plaintext on disk!), and keep `PasswordRequired` honest until those tests pass on real fixtures. Because offline Cargo builds cannot fetch new crates without explicit dependency review, decryption stays deferred in MD-066.

## MD-067 · Bounded Multipart Manifest Foundation

`validate_multipart_set(path)` scans at most `MAX_DIR_SCAN = 20_000` entries, enforces non-symlink regular files, non-zero sizes, unique sequential volume numbers (`1..=10_000`), aggregate size `<= 16 GiB`, `spanned-zip` final `.zip` presence, and a canonical deduplication key (`<family>:<lowercase-stem>`). Filename and size validation never authenticate payload integrity; multi-volume decoding (`zip.001` concatenation, `7z`, `XZ`, `RAR`) remains disabled until reader memory/dictionary ceilings and licensing review complete.
