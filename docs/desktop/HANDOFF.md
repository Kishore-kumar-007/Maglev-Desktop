# desktop-dev · desktop-v0.3.0-alpha unqualified

Codex MD-042. Published baseline a3143eec2, qualified desktop-v0.2.2-alpha. Local T2 eed112986, T3 08e0c4901, T4 5ffd62864, regression and seeding eff1c624c, final GUI d745cd1ab. The following docs commit records results. Check git status and git log before continuing. No remote writes, releases, tags or other worktrees.

See TORRENTS.md, GUI.md and QA.md. Desktop adapter, vendored storage and recheck, GUI bridge and React workspace, loopback fixture and native CI evidence gate implemented. Linux passed 1272 standalone, 1293 desktop-enabled, 5 CLI units, executable acceptance and 7 frontend models. Native GUI tested on Xvfb. D-004, D-005 and D-006 open. Native Windows, long-running memory, optional discovery controls and post-add file selection remain unqualified.

Next verify the external drive is back. With clean desktop-dev run the commands below from the shared repository. Do not create the destination, use a fallback drive or overwrite a checkpoint. If already present, verify only. Record the verified SHA in QA.md. Last verified external checkpoint-5ffd62864.

```sh
set -e
scripts/desktop/test-backup.py
dir="$(git config --local --get maglev.backupDir)"
findmnt --mountpoint "$(dirname "$dir")"
id="checkpoint-$(git rev-parse --short HEAD)"
if [ ! -e "$dir/$id" ]; then scripts/desktop/backup.py create "$id"; fi
scripts/desktop/backup.py verify "$dir/$id"
```

Then investigate D-006 with parallel locked runs and prepare a separate review for native Windows qualification. No automatic push.
