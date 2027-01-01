# HTTP queue controls · MD-069

The Downloads toolbar acts on **all HTTP jobs**, including filtered and collapsed rows. The separate Torrents workspace retains its own controls and seeding policy. Queue actions never initialize peers or cancel extraction. Local integrity verification can finish during a network hold.

| Command | Effect |
| --- | --- |
| Pause All | Persist the hold before draining transfers. New HTTP additions wait without a probe. |
| Resume All | Release a global pause only. The Pause All button changes to Resume All. |
| Stop All | Close admission until Start All. Start on a selection grants only those jobs a session exception. Another Stop All or restart clears exceptions. |
| Start All | Release either hold. The normal priority, storage, host and connection rules still apply. |
| Pause or Stop selection | Both use the existing explicit user pause. Partial data and history remain. This also converts a global hold on the selection to a manual pause. |
| Start selection | Explicitly resume paused jobs. Release Pause All first. |
| Retry selection | Explicit request for failed rows while running. Never triggered by a global action. |

Job actions use unique IDs. A package menu targets its entire current membership, including collapsed or filtered children. Eligibility counts describe the operation at dispatch, not successful completion. Cancel and history removal remain distinct commands.

The driver owns dispatch. Queued jobs wait for capacity, resolving and downloading are active, verification checks local bytes and finished records remain in history. A paused record carries a cause such as user, storage or desktop_queue. Failed records require retry or intervention. NeedsLink requires fresh authorization. Cancel removes a record under the existing cancellation policy. Disabled, skipped, stopmarked and time-scheduled states are not implemented. There is no separate persistent retry queue.

The desktop owner reads http-queue.json before opening HTTP state. Missing means running for old profiles. Invalid policy blocks opening. The engine persists job reasons in its existing records. In the CLI, maglev queue explicitly releases the hold. Existing resume-all targets manual pauses only when the gate is open. Avoid opening held profiles with older versions that do not understand this policy.
