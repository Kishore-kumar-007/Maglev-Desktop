# Known desktop limitations

| Open defect | Impact | What to do |
| --- | --- | --- |
| D-004 | SHA-256 checked HTTP completion uses a hard link. exFAT and FAT32 cannot support that operation. | Choose a destination with hard-link support before starting. Keep recoverable data if promotion fails. Do not disable integrity checks to force completion. |
| D-005 | Linux WebKitGTK memory use exceeds the original idle target on tested systems. | Measure the whole process tree, include idle time, build profile, theme and active transfers. |
| D-006 | A Linux test intermittently saw a torrent folder handle before its pending record cleared. The cause remains unknown. | Preserve the original failure. Record sanitized error codes, pending state and timing. Keep the assertion and deadline intact. |

- File selection is a pre-start decision. Shared pieces can require bytes outside the selection. Removing a torrent keeps data.
- Resolving magnets contacts peers and can expose your IP. Provide a working tracker. DHT and inbound listening are disabled in this baseline. Public swarm behavior is unverified.
- The CLI and GUI cannot write the same state directory concurrently.
- Windows GUI interaction on physical hardware, cross-drive recovery, real disk exhaustion and power-loss recovery remain unqualified.

See [the engineering defect log](BUGS.md) and [reporting guidance](../../CONTRIBUTING.md). Follow [security guidance](../../SECURITY.md) if a failure may disclose or overwrite unrelated data.
