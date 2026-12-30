# desktop-dev · MD-052 complete · writer released

Local code a6ab26fb9912da27fa072eb6401c6427b833404c verified by external checkpoint-a6ab26fb9. This documentation receipt follows that checkpoint. Published 209c976ca remains unchanged. GUI 0.4.0-dev.1, qualified desktop-v0.3.0-alpha. No publication authorization.

Changes cover HTTP checksum and dispatch, engine foreign-file fixture, desktop adapter failures and torrent staging, CLI output and desktop docs. See QA.md for evidence. Core initially failed D-007, repeat 1,273 passed. Desktop 1,296, CLI 5 plus acceptance and default JNI check passed. D-004 still requires hard links. D-005 and D-006 remain open. No new Windows verification.

Next MD-053. Claim writer after checking status. From native/maglev-core run cargo test --offline --locked -j 2 --no-default-features many_expiries_on_a_working_address_never_drop_the_split. Compare parallel reproduction and instrument expiry lane order and held-byte accounting per BUGS.md. Keep retry limits and assertions. Defer MD-047 WebView2 until separately authorized.
