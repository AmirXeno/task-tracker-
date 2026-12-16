# QuestHUD v4 to Next feature audit

Compared the v4 README, planner-core.js command handlers, panel.js and HUD workflow at 2c1f87e with Next's Rust commands, Svelte views and desktop tests. This is a source comparison with focused regression tests. It does not certify all combinations of Windows devices, dates or imported histories.

## Restored in this change

| Workflow | Behaviour and verification |
|---|---|
| Catch-up | Pending dates include missing records and drafts from tracking start. Completed, skipped, future and off dates are excluded. Review time uses the tracking boundary. The newest five appear first and Show all exposes the full queue. The sidebar, Today and widget include entry points. Compared the exact ordered queue with v4 using a read-only local history. |
| Daily check-in | Submit validates open scheduled tasks and routine occurrences across projects. Done completes on the selected day. Partial, Not done and Skipped leave a task open. Skip day retains notes. Reopen returns a day to draft without undoing completed tasks. Failed partial submission rolls back. |
| Reminders | Configurable repeat interval, 15/30/60 minute snooze, incoming reminder in history, edit yesterday's reminder from Today. Muting notifications or taking today off silences prompts. Older pending dates remain accessible. The app does not force the window into focus. |
| Time corrections | Calendar and Review support editing, removing and restoring finished entries. Correcting a timer replaces its full span with manual minutes, retaining the original session. Settings lists unverified legacy durations. Calendar can revisit accepted times. |
| Allocations | Add or update only this day preserves allocations on other dates. Remove individual regular allocations from task details. Schedule remains a rescheduling action. |
| Time off | Remove an entire saved period in Routines. Excluded days become eligible for reviews again. |

## Other observed behaviour

Task and board editing, categories, project links, checklists, deadlines, estimates, pause and resume, concurrent timers, expiry, extensions, manual logs, tracking boundaries, overlapping effort totals, recurring schedules, daily notes, availability, backups, startup and the independent tray widget are present. Their detailed controls differ. The timer, migration, startup and desktop checks are described in VALIDATION.md.

## Remaining work by impact

| Priority | Legacy behaviour still missing or partial | Acceptance check |
|---|---|---|
| High | Board alerts use Windows notifications. The old persistent alert window had Open board, ten-minute snooze, dismissal, repeat audio, preview and stale-alert recovery. | Test sign-in, sleep, midnight, overlapping reminders and a dirty editor. |
| High | Clearing part of overlapping time-off ranges, retrospective suppression and restoring eligible routine occurrences are incomplete. Manual routine creation in the UI is limited to today. | Split overlapping ranges, verify historical work and check exactly one eligible occurrence per date. |
| High | Fresh-profile import and full backups exist. Legacy merge, selective conflict handling on import and verified code rollback require separate work. | Restore into a spare profile and reconcile every post-cutover change before switching. |
| Medium | Calendar uses day navigation. Month grid, weekly allocation matrix, upcoming routine capacity forecasts, configurable week start and planning rollups are incomplete. | Compare a week across a month boundary, including holidays and unmaterialized routines. |
| Medium | Widget zoom, dedicated completed/session lenses, monitor placement menu, reset shortcuts and direct category controls differ from v4. | Test recovery after disconnecting a scaled secondary monitor. |
| Medium | Manual ordering within one column, entity archive controls, routine archiving, historical entry notes and session presets need further parity checks or UI work. | Reorder, archive and restore without losing assignments, history or session defaults. |
| Medium | Analytics include effort, overlap and progress. Category breakdowns, projected workload, detailed routine outcomes and estimate overrun reports remain partial. | Compare a fixed data set across ranges and filters. |

RPG rewards, levels and quest terminology were intentionally retired. New workspaces, configurable palettes, Pomodoro and optional encrypted synchronization remain independent of legacy compatibility.
