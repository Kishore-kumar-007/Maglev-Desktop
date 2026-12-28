# Desktop audit defects

## D-001 · Corrected · Linux Rust host tests

At 7148be44b (unchanged engine through 82a32f027), run `scripts/desktop/check.sh`. Both parallel library runs failed at src/boost_torrent.rs:401. The loopback peer request was refused and uploaded bytes remained zero. After the four-second observation window the snapshot showed live_mobile Some(0), expected Some(1). This blocks a green parallel baseline. No evidence of uploaded data.

The exact test passed alone. The counter tracks live connections in vendor/librqbit/src/torrent_state/live/peers/stats/mod.rs. The test can leave the read loop early on socket close or error. Shared relay state and runtime replacement during engine startup (engine.rs, boost_torrent::install) warrant investigation. The causal mechanism remains unconfirmed.

Owner for follow-up is the Rust maintainer. Compare repeated parallel runs with one test thread and trace disconnects before changing assertions. Require repeated passing default runs with the zero-upload and live-peer assertions intact.

MD-010 diagnosis confirmed test interference. MaglevEngine::new reset the global Boost count and installed its runtime while relay fixtures owned boost::test_lock(). A relay spawned on a short-lived engine runtime lost its tasks and live ticket on teardown. Guard both startup writes in test builds only. The fixture still exercises the same drop counter, zero upload and live peer assertions. See QA for reruns.

## D-002 · Corrected fixture · MD-017

Parallel run two after the Boost guard failed at engine/tests.rs:470. The foreign-file test expected no pause but retained the startup hold, so a governance tick could legitimately assign it. Release STARTUP_HOLD in this fixture as a real caller does. No production change. Both affected tests passed together.
