# Desktop audit defects

## D-001 · Corrected · Linux Rust host tests

At desktop-v0.0.1-alpha (engine unchanged from 7148be44b), run `scripts/desktop/check.sh`. Both parallel library runs failed at src/boost_torrent.rs:401. The loopback peer request was refused and uploaded bytes remained zero. After the four-second observation window the snapshot showed live_mobile Some(0), expected Some(1). No evidence of uploaded data.

The exact test passed alone. The counter tracks live connections in vendor/librqbit/src/torrent_state/live/peers/stats/mod.rs. The test can leave the read loop early on socket close or error.

MD-010 diagnosis confirmed test interference. MaglevEngine::new reset the global Boost count and installed its runtime while relay fixtures owned boost::test_lock(). A relay spawned on a short-lived engine runtime lost its tasks and live ticket on teardown. Guard both startup writes in test builds only. The fixture still exercises the same drop counter, zero upload and live peer assertions. See QA for reruns.

## D-002 · Corrected fixture · MD-017

Parallel run two after the Boost guard failed at engine/tests.rs:470. The foreign-file test expected no pause but retained the startup hold, so a governance tick could legitimately assign it. Release STARTUP_HOLD in this fixture as a real caller does. No production change. Both affected tests passed together.

## D-003 · Closed hosted verification gap · MD-018

Run 52325358978 passed on Windows Server 2025 MSVC including lock, recovery and hard-link cases. See QA. Actual Windows 10, physical cross-drive and power-loss coverage remain pending.

## D-004 · Open · MD-025 · Verified downloads on exFAT and FAT32

Microsoft's [filesystem comparison](https://learn.microsoft.com/en-us/windows/win32/fileio/filesystem-functionality-comparison) lists no hard links on exFAT or FAT32. A direct checked job can download and hash successfully but fail publication with Permission and retain its part. FAT32 also limits individual file size. Source investigation only. No physical media tests.

Candidate fix requires a persisted publishing state after sync and full hash. Record intended name, length, identity and trusted digest before a same-directory no-replace move. Investigate MoveFileExW without replacement or copy flags on Windows and renameat2(RENAME_NOREPLACE) on supported Linux mounts. Fail closed on unsupported primitives. Do not use takeover.rs's check-then-rename fallback. Do not stream into the visible final name.

On restart, rehash a remaining part before retry. With only a destination, require trustworthy ownership evidence and reverify content before marking complete. Ambiguous identity, both files or changed bytes require reconciliation without removing another file. Test concurrent creators, cancellation, interruption on both sides of the move and actual exFAT/FAT32 mounts before enabling.

## D-005 · Open · GUI memory budget

Debug Linux WebKit on Xvfb exceeded the 150 MB target. Release `maglev-desktop` Phase 2B baseline (`29,546,272` B) on native KDE Wayland measured `256.5 → 248.5 MiB` aggregate PSS idle and `239.0 → 233.5 MiB` PSS during 3 concurrent transfers (`WebKitWebProcess` `124.7–133.8 MiB`).

Phase 2C (`MD-037`) measured the bare empty **WebKitGTK 4.1 (`about:blank`)** floor on native KDE Wayland at **`224.9 MiB` PSS** (`438.3 MiB` RSS, `133.4 MiB` Private_Dirty: host `94.5`, `WebKitNetworkProcess` `32.4`, `WebKitWebProcess` `97.9`), establishing that `150 MiB` PSS is aspirational on Linux WebKitGTK 4.1. Scaling benchmarks across disposable synthetic histories (`0/100/500/1000` jobs):

- Before virtualization (`JSON.stringify` row memo removed, all rows in DOM): `274.8 / 307.1 / 353.3 / 405.5 MiB` PSS (`WebKitWebProcess` climbed `145.0 → 261.1 MiB`).
- After Downloads table viewport windowing + lazy `OnceLock<Client>` in `LinkGrabber`: `277.5 / 300.1 / 301.2 / 314.6 MiB` PSS (**`-90.9 MiB` saved at `1000` jobs**; `WebKitWebProcess` flat at `164.4–166.6 MiB` across `100–1000` jobs, `wk_ready = 0.35–0.41 s`).
- `v0.2.2-alpha` 10-cycle tab-switch (`Ctrl+1/2/3`) + Add-links dialog (`Ctrl+N`/`Esc`) leak probe at `1000` synthetic jobs on Xvfb (measured 2.0 s after closing): `maglev-desktop` dropped `124.9 → 121.2 MiB` (`-3.7 MiB`), `WebKitNetworkProcess` stayed flat `33.1 → 33.0 MiB`, and `WebKitWebProcess` rose `170.0 → 195.2 MiB` (`+25.2 MiB`, total `+21.4 MiB` — likely JSC/WebKit GC or backing-store retention; longer-soak verification pending).

Remains open: `150 MiB` cannot be met on WebKitGTK 4.1 without changing runtimes; Windows WebView2 profiling remains pending. See `QA.md`.

T5 debug Xvfb PSS remains above budget, including on the empty Torrents tab. See QA.md. Measure release builds separately.

## D-006 · Open · Intermittent foreign-file pending record

One Linux parallel desktop-enabled run at T5 failed in engine/tests.rs:472, a_foreign_file_holds_the_torrent_until_a_folder_is_picked. The new folder handle was visible but pending had not cleared within the existing five-second deadline. D-002's startup hold correction was present. Standalone, focused and final parallel runs passed. Root cause unknown. If reproduced, capture the pending error and add_resolved outcome around the metadata update before changing timing or production logic.

MD-042 follow-up at bffebb4b5. In vendor/librqbit/src/session.rs the database publishes a handle before awaiting persistence and starting it. In engine/add.rs run_pending clears pending after add_resolved returns Added or Duplicate. Other errors can leave a pending record with an error. The fixture separately checks handle visibility and pending clearance. There is also a later cleanup window between clearing pending and unlinking the held copy. Neither ordering alone explains the original five-second failure. If it recurs, capture the pending error code, task completion state and time spent in persistence and startup, without logging the source path. No production or timeout change.

MD-046 reran both Linux suites with D-006 passing. Retain instrumentation plan above. D-005 remains open for sustained browser/transfer profiling.

### MD-052 · D-004 remains open

The checked path consumes a file identity and stamp after full SHA-256. Recovery can rehash the retained part and distinguish the same hard link from a foreign file with identical bytes. A move would consume that witness. The record has no durable pre-move ownership proof for a destination-only restart. Neither a matching hash nor a reusable file ID alone proves ownership on removable media. Keep atomic link publication until a platform-specific durable ownership and reconciliation design is tested. FAT32 cannot store a file above 4,294,967,295 bytes even with another promotion primitive.

MD-052 · D-006 remains open. The fixture now observes the registered task through its abort handle without removing or aborting it. Completion follows metadata update and held-copy cleanup. The original five-second deadline and assertions remain. A pending failure now reports elapsed time, completion and error code without paths. Ten focused Linux runs passed. This closes a test observation gap, not the unexplained historical pending timeout.

## D-007 · Hosted verified · MD-053 · Intermittent split fallback after share-link expiry

MD-052 Linux parallel no-default run failed at share_tests.rs:441 in many_expiries_on_a_working_address_never_drop_the_split. The download finished with correct bytes but split_off was true.

MD-053 reproduced the failure on run 2 of 2 with `MAGLEV_TRACE_EXPIRY=1` instrumentation (`#[cfg(test)]`, zero non-test impact) in `segments.rs` and `transfer.rs`. Every single expiry showed `moved=true`, `part_reads=0`, `read_again=false`, and `held` advancing by exactly `1,048,576` B (`0 -> 7,340,032`), ruling out held-byte/flush lag. Root cause: commit `a8c92bc9d` bounded `last_refusal: Option<(u64, u32)>` without clearing it or giving the refused offset priority on the renewed URL, so on single-use addresses (`PartsExpire(1)`), segment `idx=4` (`pos=4,194,304`) lost the sibling race and delivered the first `Expired` four times in a row (`reads=3 >= MAX_PART_READS`), triggering `Outcome::Fallback` and discarding `3 MiB` (`held_now=4,194,304`).

Fix in `segments.rs`: after `SegEnd::Expired`, arm a one-shot lead probe on the next `run_parts` so the previously refused offset requests alone until its response headers arrive (holding sibling Wi-Fi and mobile spawns). A `206` clears `last_refusal`; a `404`/expiry fails alone with `moved=false`, tripping `part_reads` cleanly without starving working offsets. `MAX_PART_READS`, `last_refusal` cap, `part_reads`, `read_again`, and all existing assertions remain intact. Verified by deterministic tests (`a_segment_losing_concurrent_expiry_races_keeps_the_split` failed before fix, passed after; `a_refused_part_beside_a_working_sibling_still_falls_back_within_the_cap` fell back in 3 reads `<= 4`), `14/14` `share_tests`, `10/10` + `5/5` repeats, `1,275/1,275` core, and `1,298/1,298` desktop-cli.

Hosted follow-up (`Desktop Rust` `52819661654` on `a22daa140`): Windows passed, Linux hit a timing race in the new `PartsExpireLosesRaces` fixture (`30 ms` yield fired `404` before sibling flush on busy runner). Widened the fixture yield in `98249297a` (`150 ms` / `400 ms`, no production or assertion changes). Re-verified on both Ubuntu 24.04 (`1,275/1,275`, `1,298/1,298`) and Windows Server 2025 MSVC (`1,260/1,260`, `1,283/1,283`) in `Desktop Rust` `52826033139` (`44c67511a`).

## D-008 · Open · Experimental Windows browser launch

Five Windows 10 sessions on 44c67511a recorded zero A/B requests. No usable browser window was observed. One profile was still present at an exit check. Local startup scheduling and error visibility changes require a fresh Windows build and physical validation. Normal Windows browsing remains disabled. See MD-059.

## D-009 · Open · Windows interaction and recovery

Retest initial bounds, maximize restoration, animation timing, intermittent clipboard access, inspection errors and active torrent restart. Paused offline metadata restoration was observed. This does not establish recovery of an active transfer. See MD-059 and MD-060.

MD-059 · Experimental Windows profile persisted after hosted navigation on 622534f9c. Process-exit cleanup correction `95c940aaa` passed hosted Windows Server 2025 (`52975425484`: `waiting_for_browser_exit` → `browser_exited` → `profile_removed`, `exit: 0`, `profile_remaining: false`). Windows 10 launch, UI and active torrent restart physical retests remain open via R2.

Archive follow-up · An interrupted multi-file merge can leave published files and empty directories. Review the destination before retry. No automatic deletion of stale staging directories. External concurrent replacement during rollback and non-native filesystems still need explicit coverage. Windows validation is deferred. D-004, D-005, D-006, D-008 and D-009 remain open.

### Queue control follow-up
D-004, D-005, D-006, D-008 and D-009 remain open. Linux loopback and Xvfb checks do not qualify Windows. Group controls have no transactional rollback across engines. Large active queues and slow volumes still need timing measurements. A failed job cannot be safely classified as transient from HTTP status alone. No automatic bulk retry policy has been enabled.

### D-010 · Hosted verified · Windows `stopmark` admission during `Verifying`
On Windows Server 2025 MSVC (`Desktop Rust` `53119150391`, `53121187428`, `53122396462`), `stopmark_persists_triggers_stopped_and_clears_safely` failed at `assert!(!out.join("second.bin").exists())` (`1,317/1,318`). `Downloads::active_count()` counts `State::Downloading` only (not `State::Verifying`), and `Event::ProbeOk` (`transfer.rs:53`) did not check `stopmark_id`. Fixed across `ffa3cc39d` (`Downloads::stopmark_holds()`), `36d10a936` (record-lock recheck under `start_lock` + serialized policy changes), and split fixture filenames.

Verified passed on BOTH Ubuntu 24.04 (`1,336/1,336`) and Windows Server 2025 MSVC (`1,320/1,320`) in `Desktop Rust` [`53172575562`](https://github.com/Kishore-kumar-007/Maglev-Desktop/actions/runs/53172575562) at `533691b5267266e47cc3e7f0bde984b864dc73d0` (both `stopmark_persists_triggers_stopped_and_clears_safely` and `stopmark_rechecks_stale_admission_at_commit` passed; both had also passed at `03457bc2f` in `53170857309`). Physical Windows 10 testing remains deferred.

### MD-084..086 verification & review findings

Read-only audit (`520db46fb..dda91cffb`) reported `0 Critical · 0 High · 7 Medium · 7 Low · 5 Info`; live disposable Firefox `162.0.1` and Brave Origin Nightly (`Chrome/160.0.8195.60`) checks confirmed magnet replay-cache omission, stale popup/navigation state, byte-budget mutation, open `TorrentDialog` magnet overwrite, and missing `brave-origin`/`brave-origin-nightly` + `XDG_CONFIG_HOME` paths in `register.py`. All 7 Medium items plus targeted Low items were fixed at `323a8677d` and re-verified on fresh release binaries (see `QA.md`). Non-blocking Low/Info notes remain unchanged: `TorrentDialog` drops a second magnet if mid-resolve (`busy`), `popup.js` origin-only nav check, exact `xt` key parity (`bridge.rs` catches `xt.1`), extension default enabled (`!prefs.disabled`), serial 3s IPC loop, 16-entry in-memory replay cache, and `register.py` parent-dir/symlinked-OS-prefix portability.

Idle release PSS (`D-005`) measured `250.2 MB` disabled vs `254.2 MB` enabled (`+4.0 MB` PSS) on Xvfb. Automatic download interception and clipboard monitoring stay OFF / deferred post-alpha. External browser review requires an already-running Linux desktop; Windows transport and store builds remain unavailable. No change to open defects `D-004`, `D-005`, `D-006`, `D-008`, or `D-009`. `D-010` retains its hosted verified status.
