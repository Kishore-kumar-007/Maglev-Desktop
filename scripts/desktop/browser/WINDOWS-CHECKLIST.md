# Windows physical QA | 44c67511a

Edit the copy under Results. Mark each item PASS, FAIL or SKIPPED. Record Windows build, scale and short observations only. Do not paste private paths, account details or raw logs. Automated checks cover requests, file bytes and temporary profile observations. They cannot prove the visual or security checks below.

## Normal build (two automatic launches)
- [ ] Startup, Apex icon and taskbar grouping. Browser disabled. Check Downloads, LinkGrabber and Settings. Verify the printed temporary folder before starting anything. Stop if different.
- [ ] Use the printed transfer.bin URL in Add Links. Pick one connection, a package named QA and the default test folder. Pause during progress. Change theme and close the entire application.
- [ ] Optional offline torrent: before closing, open the printed local.torrent in Torrents. Inspect demo.bin (3 bytes). Add paused only, with a fresh subfolder in the test destination. Never enable peer discovery or start the torrent. Skip if unavailable.
- [ ] On automatic restart check theme, package membership, paused progress and paused torrent history. Resume HTTP and wait for completion. Close Maglev. A matching final hash alone does not prove resume.
- [ ] Optional CLI check from the extracted folder in PowerShell: `.\maglev-windows-x86_64.exe --version` if included.

## Experimental A
- [ ] Open Browser. Check the WebView2 surface and separate focus with Alt+Tab. Verify Settings points at the printed review folder. Use only the console's loopback URLs.
- [ ] Open the root page. Native bridge absent, no unexpected popup. Test permission denies notifications. POST attachment must not offer review or save. Cancel any unexpected save dialog and record FAIL.
- [ ] Magnet offers review only. Dismiss without resolving. Sample download offers Review in Maglev and reaches LinkGrabber without saving. Do not start it. Check for unexpected files manually in the Windows Downloads folder without sharing its contents.
- [ ] New tab to /next, close and reopen. Try Ctrl+L, Ctrl+T, Ctrl+Tab, Ctrl+W, Ctrl+Shift+T, Alt+Left/Right, Ctrl+R and Escape. Check search suggestions or search mode by typing a harmless phrase then Escape without submitting to a public engine.
- [ ] Visit /content-test. Blocking enabled. Do not edit site settings. Check browser close and blank reopen. Close Maglev.
- [ ] Compare 100% and 125% DPI if available. Note clipping, Task Manager memory before browser / one tab / three tabs / after close. Restore original scale.

## Experimental B
- [ ] Visit the NEW printed /content-test URL. Verify blocking is off for this site. Close Maglev with browser open. Browser closes too.
- [ ] Check in Task Manager for remaining test processes. Do not end unrelated Edge or WebView2 processes. Record only counts. Confirm app restart uses fresh private browser state.
- [ ] Record any unexpected file prompts, failed checks or missing controller interfaces. File picker cancellation and cosmetic filtering are outside this gate.

Notes:
