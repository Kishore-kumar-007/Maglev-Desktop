# Desktop audit defects

## D-001 · Open · Linux Rust host tests

At 7148be44b (unchanged engine through 82a32f027), run `scripts/desktop/check.sh`. Both parallel library runs failed at src/boost_torrent.rs:401. The loopback peer request was refused and uploaded bytes remained zero. After the four-second observation window the snapshot showed live_mobile Some(0), expected Some(1). This blocks a green parallel baseline. No evidence of uploaded data.

The exact test passed alone. The counter tracks live connections in vendor/librqbit/src/torrent_state/live/peers/stats/mod.rs. The test can leave the read loop early on socket close or error. Shared relay state and runtime replacement during engine startup (engine.rs, boost_torrent::install) warrant investigation. The causal mechanism remains unconfirmed.

Owner for follow-up is the Rust maintainer. Compare repeated parallel runs with one test thread and trace disconnects before changing assertions. Require repeated passing default runs with the zero-upload and live-peer assertions intact.
