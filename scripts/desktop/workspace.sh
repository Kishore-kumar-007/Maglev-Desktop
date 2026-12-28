#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/../.."
git status --short --branch --untracked-files=all
git log -4 --oneline
git diff --stat
git diff --cached --stat
cat docs/desktop/{HANDOFF,TASKS}.md
git diff --check
git diff --cached --check
