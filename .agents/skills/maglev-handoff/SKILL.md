---
name: maglev-handoff
description: Leave a reproducible Maglev Desktop checkpoint when stopping work or switching writers.
---

As sole writer, stop editing source and account for running jobs. Run `scripts/desktop/workspace.sh` at the root. Update docs/desktop/TASKS.md, QA.md and HANDOFF.md with paths, tested SHA, commands, exits, failures, skipped platforms, backup ID and one exact next command. Review staged and unstaged diffs, commit only coherent owned changes when authorized, then rerun the script. Release the writer role. Never push automatically.
