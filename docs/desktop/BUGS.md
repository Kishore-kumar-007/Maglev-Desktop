# Desktop audit defects

## D-001 · Corrected · Linux Rust host tests

At desktop-v0.0.1-alpha (engine unchanged from 7148be44b), run `scripts/desktop/check.sh`. Both parallel library runs failed at src/boost_torrent.rs:401. The loopback peer request was refused and uploaded bytes remained zero. After the four-second observation window the snapshot showed live_mobile Some(0), expected Some(1). No evidence of uploaded data.

The exact test passed alone. The counter tracks live connections in vendor/librqbit/src/torrent_state/live/peers/stats/mod.rs. The test can leave the read loop early on socket close or error.

MD-010 diagnosis confirmed test interference. MaglevEngine::new reset the global Boost count and installed its runtime while relay fixtures owned boost::test_lock(). A relay spawned on a short-lived engine runtime lost its tasks and live ticket on teardown. Guard both startup writes in test builds only. The fixture still exercises the same drop counter, zero upload and live peer assertions. See QA for reruns.

## D-002 · Corrected fixture · MD-017

Parallel run two after the Boost guard failed at engine/tests.rs:470. The foreign-file test expected no pause but retained the startup hold, so a governance tick could legitimately assign it. Release STARTUP_HOLD in this fixture as a real caller does. No production change. Both affected tests passed together.

## D-003 · Open platform verification gap · MD-018

No hosted native Windows run exists yet. Archive the actual run SHA, MSVC diagnostics and test counts before closing. Exercise locked files, local crash recovery and same-volume hard links on the runner. Track Windows 10 power loss, removable media and real multi-drive behavior separately. Checked downloads on filesystems without hard links currently retain the part and report a permission error. Do not fall back to overwriting a destination.
