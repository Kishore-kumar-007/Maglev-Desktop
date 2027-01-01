# Transfer controls · MD-069–074

The Downloads toolbar acts on **all HTTP jobs**, including filtered and collapsed rows. Use the adjacent arrow for torrent-only or combined operations. These never initialize peers or cancel extraction. Local integrity verification can finish during a network hold.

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

The driver owns dispatch. Queued jobs wait for capacity, resolving and downloading are active, verification checks local bytes and finished records remain in history. A paused record carries a cause such as user, storage or desktop_queue. Failed records require retry or intervention. NeedsLink requires fresh authorization. Cancel removes a record under the existing cancellation policy. Stopmarks (`http-stopmark.json`) persist across restarts, transition admission to `QueueMode::Stopped` when the target completes, and clear on cancel/remove. Time schedules live in `desktop/engine/scheduler.rs` (in-process only, see [SCHEDULER.md](SCHEDULER.md)). There is no separate persistent retry queue.

The desktop owner reads http-queue.json before opening HTTP state. Missing means running for old profiles. Invalid policy blocks opening. The engine persists job reasons in its existing records. In the CLI, maglev queue explicitly releases the hold. Existing resume-all targets manual pauses only when the gate is open. Avoid opening held profiles with older versions that do not understand this policy.

### Selection rules

- Use the package checkbox to include or exclude the entire membership alongside other selected jobs. A partially selected group shows a mixed checkbox. The package context menu always targets that group alone.
- Disable is a durable manual hold for active, queued or paused work. Enable leaves a manual pause until an explicit start. Skip applies only to queued work. Start All or individual start clears the skip, including after restart. Resume All preserves skipped rows. Selected Stop uses a manual hold labelled Stopped. The legacy CLI resume-all explicitly releases manual holds including skips and selected stops, excluding disabled jobs.
- Force start moves eligible rows to the front of the existing persistent queue. Like other moves this rewrites priority ranks. It cannot preempt active transfers, bypass budgets or release a global hold.
- HTTP and live torrent actions run in sequence. A torrent error after HTTP success reports the partial result. A torrent group pause suspends live uploads too. Group resume applies only to unfinished handles held by that command. Group stop requires group Start or an individual start. New explicit torrent starts are independent. Restart, removal, recheck and individual controls invalidate session-only group ownership. Completed seeds always require individual consent.
- Restart with new URL creates a separate standalone job in an existing, empty, different directory. No byte reuse, automatic link recovery, relocation or forwarding of credentials. An expected SHA-256 carries over. Without a checksum the replacement content has no identity guarantee.
- History cleanup confirms a count. It excludes non-completed jobs, unreadable extraction history and non-completed extraction records. The 30-day option requires a known completion time. It preserves files and extraction receipts. A batch is not a transaction across the job and package files.

## Admission and observer contract (MD-076)

The stopmark is a completion barrier, not a fence on queue position. Until verification begins, spare capacity can admit other work. An existing transfer keeps its slot. A competing successful probe or slot offer must recheck the marked record under the same records lock that commits admission. During verification or after success it stays queued, unless a storage condition requires a pause. Verification failure releases the hold without treating the target as finished. The completion tick persists Stopped before disarming the marker. Explicit Start All releases Stopped.

Bounded event notifications are best effort. Progress yields first, but a burst of terminal events can also fill the buffer. A later accepted event reports missed notifications. There may be no such event after shutdown. Observe the independent snapshot channel for reconciliation, including shutting_down. New subscriptions receive the latest published snapshot even after a period without listeners.
