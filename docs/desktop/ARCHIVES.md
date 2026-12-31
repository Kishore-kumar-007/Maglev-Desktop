# Desktop Archive Extraction Architecture (MD-032)

## 1. Goals and Boundaries

Provide desktop-only, framework-independent archive extraction inside `desktop/engine/archives/` (gated behind `maglev-core`'s `desktop-cli` feature so **Android builds gain zero dependencies and remain unchanged**).

- **Default off:** Automatic extraction is disabled by default for all existing and new installations.
- **Independent lifecycle:** A successful download whose extraction fails, cancels, or needs a password **remains a completed download**.
- **Never execute or delete:** Never auto-run extracted files and never auto-delete source archives.
- **No silent external CLI dependency:** Do not require `unzip`, `7z`, or `unrar` installed on the user's machine.
- **Concurrency:** At most **1** active extraction worker at a time (conservative for 8 GB RAM laptops) running on a blocking worker thread outside the GUI thread.

## 2. Format & Crate Evaluation

| Format | Status in Slice 1 | Crate / Mechanism | License & Notes |
|---|---|---|---|
| **ZIP (Stored + Deflate, Zip64)** | **Implemented** | Pure-Rust parser reusing already-locked `flate2 = 1.1.11` (`miniz_oxide = 0.9.1`) and `crc32fast = 1.5.5` | MIT/Apache-2.0; zero new crates or Cargo fetches; full safety control over paths, ratios, Zip64, CRC-32, cancellation, and staging |
| **ZIP (encrypted: ZipCrypto / AES)** | Detected (`password_required` / unsupported) | Header flag bit 0 detection; decryption deferred until a vetted crypto path is wired without persisting plaintext passwords | Prevents silent failure or corrupt output |
| **Multipart ZIP (`.zip.001`, `.zip.002`, …)** | Pattern detection (`waiting_for_parts` / honest unsupported) | Recognizes numbered volume sets and waits for sequential parts without extracting prematurely | Spanning/split assembly requires volume validation before opening EOCD |
| **TAR / TAR.GZ / TAR.XZ** | Planned (Slice 2) | `tar` (MIT/Apache-2.0) + locked `flate2` / `liblzma` or pure-Rust `lzma-rs` | Not added in Slice 1 to keep zero new offline crates |
| **7z (`.7z`, `.7z.001`, …)** | Pattern detection + honest `unsupported` | Evaluate `sevenz-rust2` (Apache-2.0, pure Rust) in a later phase | Avoids native C/C++ bundling; multipart detection implemented |
| **RAR (`.rar`, `.part01.rar`, …)** | Pattern detection + honest `unsupported` | UnRAR license is restrictive/non-free (GPL-incompatible with GPL-3.0 desktop); do **not** vendor proprietary `unrar` | Users receive a clear unsupported-format notice; archive preserved |

## 3. Extraction State Machine (9 States)

Persisted atomically in `<state_dir>/archives.json` (private mode `0o600` on Unix; bounded reads; never stores passwords).

1. `waiting_for_download` — Job is still downloading or verifying checksums; extraction will not begin.
2. `waiting_for_parts` — Recognized multipart member completed, waiting for missing sequential volume(s).
3. `ready` — Archive is complete (and verified if checksum requested) and eligible to extract.
4. `extracting` — Blocking worker actively unpacking into a sibling hidden staging directory (`.maglev-extract-<id>`).
5. `password_required` — Archive entry has encryption flag set; requires user-supplied password (kept in memory only, never logged or saved).
6. `completed` — All entries CRC-verified, safely promoted into destination without overwriting unrelated files, staging removed.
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
- Atomic staging: extract into `.maglev-extract-<id>` inside the destination parent, check every final path for collisions (never overwrite unrelated files!), promote with no-replace hard-link or `create_new` copy (removing partial files and rolling back newly created files/folders on failure or cancellation), and clean up staging on failure/cancel/completion.
- Live UI updates: `ArchiveManager::subscribe()` pushes a `watch` notification on every state transition and throttled (~4 Hz) during active progress ticks so extraction stays live even when downloads are idle.
- Restart safety: both `extracting` and queued `ready` records become `interrupted` on restart so nothing stays stuck silently.
- Password hygiene: never log, never write to `archives.json` (written atomically with mode `0o600` on Unix) or `desktop.json`.
- Custom ZIP reader vs `zip` crate tradeoff: the custom reader covers Stored/Deflate, Zip64, data descriptors, UTF-8 filenames, CRC-32, cancellation, and staging with zero new crates (reusing locked `flate2` and `crc32fast`), keeping Android's dependency graph unchanged and offline Cargo builds reproducible. Tradeoff: legacy non-UTF-8 CP437 filenames, ZipCrypto/AES decryption, BZip2/Zstd/LZMA methods, and multi-disk spanning are rejected rather than supported. Re-evaluate adopting the `zip` crate (with default features off, pure-Rust backends) when encrypted ZIP decryption or non-UTF-8 legacy archives become required.

## 5. Destination Policies

- `subfolder` (default): extract into `<parent>/<sanitized_archive_stem>/` (creates a collision-safe folder if needed).
- `beside`: extract entries directly into `<archive_parent>/` (still refuses overwriting any existing file).
- `custom`: extract into user-configured absolute directory (must be outside `state_dir`).
- Per-package and per-job overrides resolve `job -> package -> global` (all `#[serde(default)]`, backward compatible).

## 6. Multipart Detection Rules

Conservative filename pattern recognition (`archive.part01.rar`, `archive.7z.001`, `archive.zip.001`, case-insensitive):
- Identifies stem, volume index (1-based), total digits width, and family (`rar`, `7z`, `zip`).
- Filename match alone **never** proves archive completeness: if earlier/later volumes are absent or still downloading, state remains `waiting_for_parts` (and deduplication ensures the set triggers extraction at most once).
- For Slice 1, multipart `.rar`/`.7z`/`.zip.001` sets stay honest: `waiting_for_parts` while incomplete, then clear `unsupported` message once all matching parts finish (since multi-volume EOCD spanning and 7z/RAR decoders are not yet bundled).
