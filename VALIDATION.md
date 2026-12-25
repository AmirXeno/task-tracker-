# Pilot validation · 15 December 2026

## Observed

- Original checkout 2c1f87e. The existing frontend uses HTML, CSS and JavaScript with Python and Qt WebEngine. The old tests passed in isolation, including 58 Node and 48 Python checks. Software-rendering checks did not reproduce a physical whole-window flash. The rewrite changes the renderer and update path together, so no single cause is established.
- The private v4 rehearsal checked two conversions, duplicate import, backup reopen, original bytes, entity counts, session milliseconds and review notes. Source and rehearsal SHA-256 matched after testing. Missing historical routine references were preserved without synthesizing schedules.
- Ten Rust tests passed with the copy supplied. Coverage includes malformed input, stale and duplicate commands, a simulated event insert failure, timer switching, recovery, Pomodoro, recurrence, the 04:00 year boundary, explicit occurrences, vault authentication and edit merging. Two Node report tests passed for clipped intervals, overlap, manual time and countdown limits. Svelte diagnostics reported zero errors and warnings.
- The Windows debug executable using packaged frontend assets passed a synthetic two-window test. It captured and scheduled a task, paused timing, edited a mixed Persian/English title, toggled completion 32 times and compared four unchanged sidebar samples. The last run measured 26 ms p95 click to DOM update. It exercised seven layouts × six palettes × two modes by checking state and dialog visibility. It also checked a backup, completion from the widget, and persistence of a review draft and Daybook with Carbon colors across restart.
- WebView2 logged a window-class unregister warning with error 1412 on test shutdown. Relaunch completed successfully. Track recurrence on packaged builds.

## Outstanding release gates

1. Test the unsigned installer on a clean offline Windows VM. Verify install, upgrade, rollback, real notifications, login behavior and profile recovery. Run a full restore through the file picker. Record build hashes and cutoff revision.
2. Check actual display flicker with the native frame visible, scaling and mixed monitors. Measure cold start, idle CPU, memory, cross-window latency and long histories. DOM timing and sampled pixels cannot prove physical frame stability.
3. Compare imported reports and recurrence with actual working days. Check sleep and resume, alert delivery, days off added after generation and rescheduling of multi-day allocations. The pilot has no automatic reverse migration or post-cutoff replay.
4. Verify the encrypted adapter on two offline PCs with test identities and a qualifying zero-cost project. Include interrupted uploads, revoked sessions, wrong keys, quota exhaustion, independent edits and recovery. No provider was provisioned. No real data was uploaded.
5. Keep the legacy startup unchanged until visible trial acceptance and recovery sign-off.

## Windows startup and timer alerts

- Verified detection against the existing Windows startup shortcut in read-only mode. The isolated desktop test enabled startup, reopened Settings, checked for exactly one link and disabled it. Windows login has not been tested.
- The timer regression covers commit retries, rejected commands, silent automatic pauses, manual finishes, completion, expiry, Pomodoro transitions and muted notifications. Native tests suppress external alerts. Verify banner visibility and audible Default and Reminder sounds on the target Windows account.
- A restart test exposed an early load before database registration. Windows now open after state registration and timer recovery. The repeat run passed including both windows, all 84 appearance states and relaunch.

## Review catch-up and historical corrections

- Compared the ordered pending dates with the legacy planner using a read-only profile. The two sets and ordering matched. The reference test accepts QUESTHUD_REVIEW_REFERENCE_DB and QUESTHUD_EXPECTED_DATES as an ordered JSON array.
- Rust tests cover a new database, missing and draft dates, days off, skip, a 01:00 prompt with a 04:00 boundary, snooze expiry, atomic outcome validation, independent allocations and time correction history.
- The synthetic Windows test selected a missing day, entered a note, skipped, reopened and submitted the review. The suite also checked the startup switch, backup, widget and restart. Actual scheduled notification delivery remains a manual check.

## Audit follow-up smoke checks

The Rust suite reported 20 passes, including overlapping exclusions, restoration, category identity and conflict selection on synthetic v4 merge. Optional external fixtures were not supplied for this run. Three Node tests passed including the workload projection case. Svelte checks and the production frontend build passed. The rollback script was exercised in CheckOnly mode. No live rollback, desktop interaction suite, physical multi-monitor, alert audio or two-device sync test was performed for this follow-up.
## Daily routine rollover

The recurrence tests cover a long offline gap, 04:00 rollover, repeated ticks, independent obligations and time-off restoration. The active-list test distinguishes dated habits, undated legacy copies and independent work. Check that the calendar keeps dated entries and that a paused timer remains accessible across rollover.

## Unfinished Tasks branch

The branch passed five Node tests, the production UI build with zero Svelte diagnostics, and 32 Rust tests. The published release check is deliberately ignored before distribution. The new tests cover selective moves, rejection without partial writes, stale versions, repeated operations, historical filters, rest days, missing capacity, time fallback, offline lock and backup creation.

On Windows the debug build with custom-protocol passed both native.mjs suites. Use node tests/native.mjs --unfinished for a disposable two-window check of review filtering, smart preview, cancellation, manual scheduling, saved minutes and restart. The general suite covered 84 layout, palette and mode combinations. The skill was also exercised on a disposable SQLite profile. Physical multi-monitor/DPI checks, multi-device cloud conflict tests and signed public upgrade testing remain separate release checks.

## Signed releases
The v0.3.0 public download passed check_public_release. The Windows publisher reproduced its signature and completed a scheduled no-op poll. Confirm the next real bump produces a candidate and signed public assets. A live upgrade with restart and profile rollback remains a separate disposable-profile check.
The isolated publisher test uses an ephemeral identity and simulated GitHub responses to verify the complete candidate-to-download path, duplicate suppression and rejection of a fork. It never uses the production key.

## 0.4.0
GitHub-hosted isolated signing replaces the historical local publisher. The scheduler uses existing allocation rows with no schema change. Unit tests cover due-date ordering, buffer and rest limits, splits, repeat warnings, rollback and historical retention. Run both native suites on disposable profiles and check the public signature after publishing. A live-profile upgrade is deliberately separate.

The hosted Windows runner refused WebView2 test connections even with the runtime present. CI uses the isolated Svelte and Rust scheduling test instead. Run npx playwright install chromium --only-shell followed by node tests/smart-ui.mjs after building debug. Full widget and restart verification requires an interactive desktop.

### Release verification, 25 December 2026

[Run 51701591615](https://github.com/AmirXeno/task-tracker-/actions/runs/51701591615) built v0.4.0 from 65f16d5, signed it in the main-only environment, published both assets and compared both downloads. The native public-release test verified the downloaded signature. The hosted Svelte and Rust integration test passed. Both local desktop suites passed on disposable profiles after narrowing the test selector to the status message. The main window and widget agreed after transfer and restart. Both v0.3.0 and v0.4.0 read the same two-part transfer on an isolated database copy with integrity checks passing. No in-place update or live data restore was performed.
