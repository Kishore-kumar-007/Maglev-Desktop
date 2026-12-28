# Current handoff

Codex writing on feature/desktop-engine-stabilization from verified HDD desktop-v0.0.1-alpha (5b04f25ba). See QA and TASKS for prior results. Windows native pending. MD-008 deferred.

MD-011 active. MD-010 test-only startup guard in engine.rs under parallel verification. Audit Windows dependencies, positional I/O, volume and move semantics. Run target check and targeted storage tests.
MD-015 in parallel with MD-011 source review. Restore npm v3 lock dependencies without lifecycle scripts and rerun engine checks.
MD-012 baseline cargo tree -i jni confirms 0.21.1 directly under core without defaults. After MD-011 make optional and verify both graphs.
MD-010 relay fixed. MD-015 Node checks restored. MD-017 release startup in the affected fixture, then run both affected tests. MD-011 cross-check hit E0463.
