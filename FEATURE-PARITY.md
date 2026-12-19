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

## Audit follow-up

| Workflow | Implemented | Manual checks still useful |
|---|---|---|
| Board reminder | Separate persistent window, open Board, ten-minute snooze and repeat sound, dismissal, preview and stale schedule detection. | Test sign-in, sleep, midnight, the active window and an unsaved editor. |
| Time off | Split all overlapping ranges, suppress untouched automatic occurrences and restore eligible days. Add a past occurrence from Calendar. | Check an edited schedule across a holiday. Automatic restoration uses the current schedule. |
| Recovery | Offline v4 merge with safety backup, per-record alternatives and a verified portable rollback script. | Rehearse on a disposable profile before merging important data. See RECOVERY.md. |
| Planning | Month navigation, editable weekly allocation grid, configurable first weekday, capacity forecast and linked progress. | Compare across month boundaries and a week with time off. |
| Widget | Category filtering, Completed and Sessions, zoom, display choices and reset from tray or keyboard. | Disconnect a scaled secondary display and reset. Tray display choices are populated at launch. |
| Editing | Move open cards within a column, archive and restore planning records and routines, save notes without changing time and select countdown presets. | Check linked archived items in both windows. |
| Analytics | Category effort, seven-day outlook, routine outcomes and overruns for completed work. | Compare filtered dates with exported history. Effort can overlap. Forecasts assume open work stays open. |

RPG rewards, levels and quest terminology were intentionally retired. New workspaces, configurable palettes, Pomodoro and optional encrypted synchronization remain independent of legacy compatibility.
