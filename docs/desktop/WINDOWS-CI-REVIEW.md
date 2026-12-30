# Windows CI readiness · MD-042

Candidate code and QA baseline `bffebb4b5f29e258e899b895032ac1340d07eb5b` on desktop-dev, 11 commits above locally tracked origin/desktop-dev a3143eec2. The receipt and this review are documentation only. Before any future authorized publication refresh the remote comparison and review the complete range with `git log --oneline origin/desktop-dev..HEAD` and `git diff --name-status origin/desktop-dev..HEAD`. No remote action authorized.

## Local review

- Both workflows parsed, shell blocks passed bash syntax checks, actions use commit pins and permissions are contents read. Diff check passed. The 11 commits used noreply identities. Targeted scans found no personal home or backup path or GitHub token prefixes in added lines. Review public Apex assets, source, fixtures, test logs and artifact metadata before publication.
- A desktop-dev push including this range matches Desktop Rust and Desktop GUI (desktop and core paths). A documentation-only push in isolation would skip GUI. Manual dispatch depends on default branch registration. Android signing, release tags and main-only Pages are outside this trigger. No release or signing credentials required.
- Both matrices use ubuntu-24.04 and windows-2025 with x86_64-pc-windows-msvc on Windows. Confirm both runs use the exact authorized SHA. Require locked core and desktop suites, five explicit torrent results, CLI acceptance, frontend models and release GUI build. Verify report and binary checksums against build metadata. Fixtures use generated payloads and loopback peers. Do not infer Windows counts from Linux.
- Review Windows handle sharing and release, reparse rejection, file identity after restart, nested path and reserved-name checks, and cleanup after reverse seeding first if Windows fails. D-006 is Unix-only. A passing hosted build leaves interactive WebView2, real NTFS junctions, Windows 10, removable media, power loss and physical cross-volume behavior unqualified.
