MD-042 T5 regression running after T4 preferences, recheck and retry. Verify /tmp/t5-* results, theme captures and checkpoint. First combined attempt SIGTERM, no result.
MD-040 functional GUI passed local loopback. MD-041 next verify persisted limits, recheck and seeding controls. Run npm run build in desktop/gui/ui then locked Cargo build in ../src-tauri.
MD-039 20/20 passed. Next MD-040 build Tauri commands and Graphite workspace then test using scripts/desktop/torrent-fixture.py.
Codex active MD-039 at 71493c032. Stage immutable previews in fresh folders then test selection, restore, resolution and safety via desktop:: tests.
# desktop-dev · desktop-v0.3.0-alpha in progress

Codex MD-038 Apex and T1 complete locally. Published baseline origin/desktop-dev a3143eec2, local tag desktop-v0.2.2-alpha. No pushes, releases, new tags or remote runs authorized. Keep private ancestry guards. See QA.md for verified checkpoint-b2c1ba2ef and Linux results. D-004 and D-005 open. No Windows or Android native qualification here.

MD-039 partial T2 in desktop/engine/torrents.rs and tests.rs. Offline inspection, selection accounting and session duplicate query implemented. Run from project root:

```sh
cargo test -j2 --locked --manifest-path native/maglev-core/Cargo.toml --no-default-features --features desktop-cli --lib desktop::
```

Next implement safe paused staging from the exact inspected bytes in a new destination, validating indices again and rejecting conflicts. Test multi-file selection, no overwrite, duplicate races, manual pause on restart, then cancellable magnet metadata using isolated peers. No torrent GUI before backend acceptance. Review TORRENTS.md and vendor MAGLEV_PATCH.md first.
