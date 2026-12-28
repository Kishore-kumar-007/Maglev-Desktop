# Local backup and release procedure

Read the backup destination from git config --local --get maglev.backupDir. Keep the path private. Quote paths, including spaces. Verify the expected external filesystem is mounted before creating any directory. Refuse a fallback to the system disk, symlink escapes, unsafe version names, low space or an existing backup. Record pending backups and retry when storage returns.

For each desktop version use an immutable desktop-prefixed tag pointing to the tested commit after reviewing tag workflows. Allow clearly named non-release checkpoints by commit. Never tag an unverified release. Never push automatically.

1. Check for uncommitted changes and report exclusions. Archive the exact commit, never the entire working directory. Check tracked files and reachable history for sensitive material before exporting. Do not include private keys, credentials, user downloads, caches or untracked files.
2. Stage a source archive, self-contained Git bundle of the selected ref and its history, desktop QA and changelog, available approved builds, manifest and SHA256SUMS in a unique temporary directory on the destination. Record commit, ref, date, toolchain and missing artifacts.
3. Verify checksums and bundle, restore into an isolated temporary directory, compare the restored commit and run git fsck. Check source archive contents against the selected tree. Finalize without overwriting an existing version. Never restore over the active clone.
4. Test missing mount, paths with spaces, duplicate versions, deliberate corruption of a disposable copy and successful restore. Keep fixture mode separate from real backups. Never delete older versions automatically.

A Git bundle does not preserve unfinished edits. Keep working changes in place during agent switches. Record the backup ID and verification result before considering a version ready.

## Linux commands

Use Python 3.11+, Git, util-linux and GNU coreutils. Prepare an existing directory directly under the mounted external volume. Check its device identity with lsblk before saving the absolute directory and filesystem UUID as local configuration. Keep both variables out of source control.

```sh
git config --local maglev.backupDir "$BACKUP_DIR"
git config --local maglev.backupUUID "$VOLUME_UUID"
scripts/desktop/test-backup.py
id="checkpoint-$(git rev-parse --short HEAD)"
scripts/desktop/backup.py create "$id"
folder="$(git config --local --get maglev.backupDir)/$id"
scripts/desktop/backup.py verify "$folder"
scripts/desktop/backup.py restore "$folder"
```

For an approved version replace the ID with the existing desktop-v tag at HEAD and repeat `--approved-build FILE` on create for every reviewed package. Only supply public distribution binaries. Inspect manifest.json for omissions before accepting the version. Never reuse an ID. Allow space for history, uncompressed source and builds beyond the 512 MiB preflight floor. Inspect any interrupted .partial-* directory manually.

Create rejects dirty trees and scans reachable history for risky paths and common secret patterns. This is heuristic. Review tracked additions and history before export. Preserve the upstream public CI test keystore and test fixtures. A private secret anywhere in history blocks export, since a complete bundle includes past revisions.

Verify restores into a fresh temporary bare repository, checks fsck and compares regenerated Git archive bytes and QA/changelog. Use the recorded Git version if archive formats differ. Restore retains that isolated bare repository under the system temporary directory and prints its location. Compare `git -C "$RECOVERED" rev-parse HEAD` with the independently recorded SHA. Preserve recovery output on durable storage before reboot. Checksums detect corruption but cannot authenticate an untrusted backup.
