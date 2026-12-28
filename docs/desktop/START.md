# Phase 0 • instructions for the first local Codex session

Work through MD-001 to MD-006 in order. Implement and test the foundation in this session. Continue independent tasks when a check is blocked. Stop before feature development. Leave MD-007 for a real second agent.

1. Verify the Git root, origin owner and fork name, branch, HEAD, nested instructions, local changes and free space. Capture the baseline SHA before the first desktop commit. Inspect existing branches. Use a local feature/desktop-foundation branch from the cloned HEAD if safe. Never switch away from unfinished work. Check the applied documentation diff, then commit only the new desktop docs and the desktop addition to AGENTS.md.
2. Read the relevant handbook pages listed in AGENTS.md. Inventory Rust, Cargo, installed targets, toolchain pins, manifests, lockfiles, CI and vendored patches. Record actual versions, base SHA and desktop constraints in UPSTREAM.md. Verify origin and add the documented upstream remote only if absent. Preserve any unexpected existing remote.
3. Create repeatable checks under scripts/desktop. Run the baseline in QA.md before modifying Rust. Record the first concrete failure and classify it. Keep platform fixes for a focused follow-up task. Prepare a Windows PowerShell check for a native Windows runner. Never publish a workflow to run it. If Windows is unavailable, mark it pending.
4. Implement and test the backup procedure in RELEASE.md. Use disposable fixtures first. Configure the actual backup location via local Git config. A missing external mount must fail safely. If mounted and safe, verify a baseline backup of the committed foundation using a unique checkpoint ID. Do not invent a release version.
5. Add concise project skills under .agents/skills for maglev-resume, maglev-handoff, maglev-test and maglev-backup. Each SKILL.md needs a name, description, preconditions, commands and evidence to record. Call the same scripts from both agents. Document direct commands for clients without skill discovery.
6. Validate scripts, inspect the final diff and update TASKS, QA and HANDOFF. Leave one safe action for AG to run independently, such as rerunning a fixture restore and comparing the restored SHA. Stop writing before AG takes over. Report branch, local commits, tests, backup evidence, blockers and the next command. No remote writes.

Read [scope](PROJECT.md), [architecture](ARCHITECTURE.md), [roadmap](ROADMAP.md) and [decisions](DECISIONS.md) as needed. Record reproducible failures in [bugs](BUGS.md) and user-visible changes in [changelog](CHANGELOG.md).

## Everyday operation after setup

Codex and Antigravity share the same checkout, one writer at a time. Read .agents/skills/maglev-{resume,handoff,test,backup,ci}/SKILL.md directly if discovery is unavailable. All commands run from the Git root.

| Task | Direct commands |
|---|---|
| Resume | `scripts/desktop/workspace.sh`, `git diff`, `git diff --cached`. Inspect untracked files before claiming the task. |
| Handoff | Update TASKS, QA and HANDOFF with exact next command. Run `scripts/desktop/workspace.sh` and stop writing. |
| Linux core | `scripts/desktop/check.sh` |
| Hosted Windows and Linux | `scripts/desktop/ci.py list`, then [CI.md](CI.md) for SHA checks and logs from Arch |
| Recovery drill | `scripts/desktop/test-backup.py` |
| Backup | Follow [RELEASE.md](RELEASE.md) for create, verify and isolated restore. |

The upstream ignore rule covers docs. Existing tracked files update normally. Explicitly add only reviewed new desktop pages with `git add -f docs/desktop/NAME.md`.
