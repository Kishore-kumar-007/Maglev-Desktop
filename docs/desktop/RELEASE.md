# Local backup and release procedure

Read the backup destination from git config --local --get maglev.backupDir. Keep the path private. Quote paths, including spaces. Verify the expected external filesystem is mounted before creating any directory. Refuse a fallback to the system disk, symlink escapes, unsafe version names, low space or an existing backup. Record pending backups and retry when storage returns.

For each desktop version use an immutable desktop-prefixed tag pointing to the tested commit after reviewing tag workflows. Allow clearly named non-release checkpoints by commit. Never tag an unverified release. Never push automatically.

1. Check for uncommitted changes and report exclusions. Archive the exact commit, never the entire working directory. Check tracked files and reachable history for sensitive material before exporting. Do not include private keys, credentials, user downloads, caches or untracked files.
2. Stage a source archive, self-contained Git bundle of the selected ref and its history, desktop QA and changelog, available approved builds, manifest and SHA256SUMS in a unique temporary directory on the destination. Record commit, ref, date, toolchain and missing artifacts.
3. Verify checksums and bundle, restore into an isolated temporary directory, compare the restored commit and run git fsck. Check source archive contents against the selected tree. Finalize without overwriting an existing version. Never restore over the active clone.
4. Test missing mount, paths with spaces, duplicate versions, deliberate corruption of a disposable copy and successful restore. Keep fixture mode separate from real backups. Never delete older versions automatically.

A Git bundle does not preserve unfinished edits. Keep working changes in place during agent switches. Record the backup ID and verification result before considering a version ready.
