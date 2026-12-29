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

Debug Linux WebKit on Xvfb exceeded the 150 MB target. Release `maglev-desktop` (`29,546,272` B) profiled on native KDE Wayland measured `256.5 → 248.5 MiB` aggregate PSS (`497.0 → 489.5 MiB` summed RSS, `144.9 → 136.7 MiB` Private_Dirty, `0.0%` CPU) when idle, and `239.0 → 233.5 MiB` PSS (`482.5 → 476.6 MiB` RSS, `120.3 → 116.9 MiB` Private_Dirty, `1.88%` CPU) during 3 active concurrent transfers. `WebKitWebProcess` alone accounts for `124.7–133.8 MiB` PSS. Windows WebView2 profiling and any optimization remain pending; see QA.
