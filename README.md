# QuestHUD Next · 0.4.0 for Windows

A local Windows task manager with a main window, independently filtered floating widget and tray. No account is needed. Next is the primary application. It keeps its own profile separate from legacy Python/Qt data. Start with Windows is optional and detects existing shortcuts.

[Set up the optional sync server](sync/SETUP.md) · [Database schema](sync/supabase.sql) · [Access checks](sync/verify.sql)

## Unfinished Tasks

Open **Unfinished Tasks** beside Today. Filter by title, project, date and one or more review outcomes. A match can come from an older review. Each open task appears once with its latest outcome, next date and estimated remaining time. Expand History & checklist to see why it matched. Overdue tasks also appear when they have no scheduled date. The date range applies to the matching review, overdue deadline or next booking. Routine occurrences are hidden by default and cannot be moved in bulk.

**Move dates** lets you select individual appointments. Check the original dates and minutes before applying. Unselected dates and deadlines stay in place. If two entries would land on the same task and day, choose a different date. An occupied destination is never silently overwritten.

**Smart Schedule v2** previews the selected work over 1–90 tracking days (7 including today by default). Balanced favors lighter days by projected utilization. ASAP uses the earliest fitting day in priority order. Deadline-driven handles earliest deadlines first. All modes prefer on-time placement and flag unavoidable lateness. They skip active timers, existing current or future bookings, routines and tasks last marked Skipped or Done.

- Enter total minutes per day or use Fill & recalculate for all blank days in the preview. No limit means no scheduling on that day. Defaults reserve 20%, protect Friday and reduce Sunday, Tuesday and Thursday by 25% before the buffer. Existing bookings and projected routines consume the budget. Today is capped by the minutes left until your tracking day ends.
- A major task has at least 60 minutes remaining. Each part uses one of three default major slots that day. Existing allocations of at least 60 minutes count toward the cap. Change the 30-minute estimate fallback before opening the preview. The warning counts distinct recorded rescheduling days (default 3).
- A whole task is preferred if it fits before the deadline. Otherwise the planner can split across dates with a 30-minute minimum per part. Parts must stay together and sum to the estimate. Unplaceable work stays untouched. Explanations describe the original proposal. Recalculate after changing preferences and use Apply to commit. Preferences stay on this device. Temporary date limits last for the current page only.


Every bulk transfer first creates a local SQLite backup. A changed revision or day invalidates the preview. Cancel and reopen it to use fresh data. The operation commits through the same event log as the desktop and widget. No schema migration is required.

## Local Codex skill

Copy [skills/questhud](skills/questhud) to the Codex skills directory and start a fresh session. See the [skill installation guide](skills/questhud/README.md) for supported operations. The optional JSON client uses a local process with no network listener. Reads work alongside the app. Quit the desktop before applying offline edits.

## Updates

Use **Settings → This computer → Check for updates** to check stable [GitHub releases](https://github.com/AmirXeno/task-tracker-/releases). Checking is manual and optional. Save drafts and pause timers before choosing Install and restart. Windows x64 builds verify the signature, back up SQLite and keep the previous executable. Use a writable folder. Builds before 0.2.0 need one manual upgrade. See [releasing](RELEASING.md) and [recovery](RECOVERY.md).

## Try it safely

1. On Windows x64 with WebView2, run artifacts/QuestHUD-Next.exe. The alternative setup executable includes the offline WebView2 installer. The local builds are unsigned. Compare Get-FileHash with artifacts/SHA256SUMS.txt before moving builds between computers.
2. Choose Fusion, Carbon, Daybook, Orbit, Planner, Board or Focus. Open Customize workspace to mix each layout with a palette and light or dark mode. Try Daybook with Carbon colors. Use Settings to create additional workspaces. The last selected workspace and its layout reopen automatically.
3. For an empty test, enter a title in Inbox and press Enter. To try your own history, import a **copy** before creating any tasks. See [recovery](RECOVERY.md). The installed and direct executables use the same local profile.
4. Schedule a card for Today, change its deadline independently, and place it on one primary board. The last column means complete. Reopen before moving completed cards. Custom boards have editable columns. The built-in board uses fixed columns.
5. Show the widget from the sidebar or tray. Choose its view and filter separately. Closing windows hides them. The tray process owns timers and reminders while signed in. Use Show / unlock widget to reverse click-through. Pause timers and quit ends the process and records window placement. There is no separate Windows service.
6. Starting a task pauses other running timers by default. Choose parallel timing explicitly for overlapping work. Breaks do not count toward effort. A recovered running interval needs attention. Check it before adding any unrecorded time manually.
7. First work captures the daily plan. Review the Inbox when useful, record outcomes, leave a note for tomorrow and reschedule carryover manually. Daily capacity uses weekday hours. The default day starts at 04:00. Board reminders follow wall-clock time.

## Delete and restore tasks and planning items

Open a saved task with ••• and choose Delete task → Move to Trash. The Delete key opens the same confirmation for a selected card when shortcuts are enabled. Cancel keeps your draft. Deletion discards unsaved edits, stops the task timer and keeps recorded time. Deleting a routine occurrence leaves its template and later dates intact.

In Planning, choose Delete next to a goal, period or project, including inside the archived section. Confirm Move to Trash. Linked items remain available. Restoring reconnects unchanged links. A filter for a deleted project falls back to all projects.

In Routines, use Delete → Move to Trash to stop a schedule. Its existing cards, calendar entries, reviews and logged time remain available. Restore within 30 days to return to the previous active, paused or archived state. An active schedule resumes on its next eligible date after restoration. Days spent in Trash are skipped. To remove an existing card too, delete that card separately.

Open Archive → Trash → Restore within 30 days of deletion. Restored tasks keep saved allocations and completion state. Timers stay stopped. If the original column was removed, the card returns to the first column. Regular archived items do not expire.

Cleanup runs at startup and on the next maintenance tick after 30 days. Existing Trash entries use their last update time. Expiry replaces the item with a deletion marker to prevent accidental recreation and keep time references valid. The app cannot restore an expired item from Trash. This is not a secure erase of backups, event history, logged time or previous exports.

## Catch up on reviews

Open Review and choose a pending date, or use Show all for the full list. Today and the widget also link to pending reviews. The queue includes dates with no task activity from your tracking start onward. Days off are excluded. Snooze delays prompts while keeping the queue visible.

Record an outcome for each open scheduled task or routine. Done completes that task on the selected tracking day. Skip day retains notes and leaves tasks unchanged. Reopen review restores draft status and preserves completed work. The Inbox remains optional. Review covers all projects regardless of workspace filters.

Calendar and Review show time entries. Editing a finished timer converts its full duration to manual minutes and keeps its original intervals in history. Open Settings to check flagged imported time. In task details choose Add or update only this day to split effort across dates.

## Planning and history

Daily routines reset at the configured day boundary (04:00 by default). Only today's scheduled occurrence appears in active task lists. QuestHUD skips automatic catch-up for days spent offline. Calendar and Review keep dated history, including unfinished occurrences. Calendar can add a past occurrence explicitly. Archive shows at most one card per routine template, choosing the latest archived occurrence. Independent tasks with matching titles stay separate. Timers, sessions and completed history remain accessible. Choose separate obligations for recurring work that must accumulate across missed dates.

- In Planning, enter minutes in a weekly cell. Clear a regular allocation to remove it. Choose the week start and daily capacity under Settings → Timers, reminders & keys. Open Planning progress for linked totals.
- Calendar shows the month, daily counts and review status. Pick a date to add a routine or clear time off. Use Routines to clear a range across overlapping periods. Restored templates start paused.
- Move open board cards with the up and down arrows. Choose a countdown preset in task details. Save note only keeps timer intervals intact.
- Widget appearance controls zoom and placement. Ctrl+Shift+R resets the focused widget. The tray can recover a hidden or inaccessible widget. Completed and Sessions respect the widget filters.
- Board reminders have their own preview in Settings. A live reminder repeats every ten minutes until opened, dismissed or expired. Snooze hides it for ten minutes. Preview does not schedule another reminder.
- Analytics groups effort by category and shows routine outcomes and overruns for selected dates. The seven-day outlook starts tomorrow and combines allocations with estimated routine minutes. For schedules dependent on completion, only the next unblocked occurrence is projected.

See [the v4 feature audit](FEATURE-PARITY.md) for coverage and manual checks.

## Start with Windows

Open Settings → This computer → Start with Windows. This device-only switch reads the current user's Startup folder on entry and when the main window regains focus. An existing shortcut to this executable counts even if renamed. Enabling reuses it. Disabling removes shortcuts pointing to this executable. A conflicting QuestHUD Next installation or unrelated shortcut with the reserved name requires manual review in shell:startup.

Keep the executable in a stable location. If Windows has separately disabled the entry in Task Manager → Startup apps, enable it there. The switch reports shortcut presence. Verify sign-in after installation.

## Timer notifications

Settings → Timers, reminders & keys → Local notifications controls Windows alerts on this PC. Starts and resumes use the Windows Default sound. Countdown expiry, Pomodoro focus and break endings, manual finishes and completion with an active session use Reminder. Pauses are silent. Closing an already expired session does not repeat the alert.

The toast shows the task title, which may be visible on a locked screen. Check Windows Settings → System → Notifications, app sound permissions, volume and Do not disturb if banners or sounds are missing. The portable app registers its per-user notification display name on first timer alert. The app must remain running in the tray for expiry alerts.


## Keys

Ctrl+K opens commands. N captures. / focuses search. Up and Down select a visible task. E edits, X toggles completion and T schedules for today. Space controls timing outside buttons. Use normal Tab and Enter on buttons. Text inputs and composition are guarded. Settings allows changing capture and Today keys or disabling task shortcuts.

## Build and verification

Use x64 Windows, MSVC C++ build tools and Windows SDK, Rust stable MSVC, Node 26 with npm and WebView2. Run from this directory. Development uses the normal profile unless you specify a test directory. Keep a single instance open.

~~~powershell
npm ci
npm test
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo build --locked --manifest-path src-tauri/Cargo.toml --features custom-protocol
node tests/native.mjs
npm run tauri build -- --bundles nsis
~~~

For hot reload set QUESTHUD_TEST_PROFILE to an empty dedicated absolute directory in the development shell, then run npm run tauri dev. The release executable ignores this override. The packaged installer is under src-tauri/target/release/bundle/nsis. Bundling can require internet access on the build machine.

Rust owns IPC, window lifecycle and reminders in src-tauri/src/main.rs, SQLite and revision history in store.rs, work rules in domain.rs, v4 conversion in migrate.rs and optional encrypted sync in cloud.rs. Svelte uses model.svelte.ts for commands and revision reconciliation. App.svelte hosts both windows. Editor.svelte, Insights.svelte and Sync.svelte handle forms, reports and pairing. See [developer guidance](CLAUDE.md), [sync preview](sync/README.md) and [validation](VALIDATION.md).

## Troubleshooting

If the main window disappears, click the tray icon. For missing windows after a monitor change, quit and move only the two geometry JSON files to a safe location before reopening. On a database or startup error keep the entire profile and check available space, permissions and WebView2. Never reset a profile to repair a failed upgrade. If a change conflicts, keep your draft, compare the latest record and retry. Review Settings for sync failures. If rendering flashes, record the action, scaling, monitor, theme and whether the widget was visible. Keep using the legacy build until the issue is resolved.

## Publishing
GitHub Actions tests, builds, signs and verifies version bumps on main. See [release operations](RELEASING.md#automatic-releases).
