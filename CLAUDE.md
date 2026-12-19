# QuestHUD Next developer guidance

This Windows pilot is independent of the legacy application. Follow README.md for build and test commands, RECOVERY.md for profile handling, and sync/README.md for the opt-in adapter.

- Keep domain actions, time accounting, recurrence and import validation in Rust. Only the single owner process writes SQLite. Preserve operation IDs, expected revision checks, transactional history and post-commit broadcasts. Avoid per-second writes and whole-window reloads for normal edits.
- Keep layout and palette separate. Preserve task IDs, input composition, focus, scroll and pending drafts. Test both windows together. Guard device settings, recovery keys and notifications from unintended sharing.
- Never point test runs at a live profile, start an existing user instance through the test harness or commit .private, credentials, backups or generated build trees. Close any running Next instance before native tests. Use only a disposable copy for QUESTHUD_TEST_COPY. Set it before cargo test to run the optional v4 rehearsal. It is skipped without that environment variable.
- Recheck backup restore and rejected migrations before schema changes. Test reconnect on disposable encrypted records before changing sync. Treat release and debug builds separately. The Windows debug smoke test embeds the current dist via custom-protocol.
- Record any manual or hardware checks still open in VALIDATION.md. Keep the original application, live data and startup unchanged until explicitly approved for cutover.
