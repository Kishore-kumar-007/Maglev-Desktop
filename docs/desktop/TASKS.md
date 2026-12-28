# Desktop work queue

Use pending, active, blocked or done. Link evidence in QA.md. Separate partial results from completion.

| ID | State | Completion evidence |
|---|---|---|
| MD-001 | Done | Confirm checkout, base commit, branch and scoped docs commit |
| MD-002 | Done | Record toolchain, remotes, CI triggers and dependency audit |
| MD-003 | Done | Baseline measured. Check and serial tests pass. Parallel failure D-001 remains open |
| MD-004 | Done | Script guarded on Linux. Native Windows blocked pending Windows session |
| MD-005 | Done | Fixture and HDD checkpoint-f393b70d6 verified, see QA.md |
| MD-006 | Done | Four shared skills and standalone commands validated |
| MD-007 | Done | Antigravity resumed on feature/desktop-foundation (a51581135) and verified test-backup.py fixture HEAD/restored SHA match (96a013ee7); shared HEAD unchanged, see QA.md |
| MD-008 | Pending | Phase 1 CLI downloads, restarts and verifies a file on both targets |
| MD-009 | Done | Review MD-007, rerun recovery fixture and audit foundation tag triggers |
| MD-010 | Active | Isolate D-001, reproduce and repeat parallel tests |
| MD-011 | Pending | Audit Windows and test portable file operations |
| MD-012 | Pending | Gate JNI, compare Cargo trees and default build |
| MD-013 | Pending | Evaluate session-free HTTP and exercise real driver |
| MD-014 | Pending | Design checksum and recovery contract |
| MD-015 | Pending | Restore lockfile-based Node checks |
| MD-016 | Pending | Regress, review and recover internal alpha |
