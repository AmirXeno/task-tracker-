# Migration, cutover and recovery

## Isolated trial

- Keep the existing QuestHUD directory, startup shortcut and v4 JSON intact. Finish or pause active work before taking the final copy. Preserve the file and backups on a second protected volume. Record Get-FileHash for both source and copy. Do not copy an actively changing database as a backup.
- Next stores data in %LOCALAPPDATA%\local.questhud.next\questhud.sqlite. Backups and exports go in the backups subdirectory. These contain private plaintext, including historical records. Keep them out of source control and cloud folders. Restrict access to your Windows account.
- Leave sync disconnected. From a fresh profile choose Settings → Import v4 JSON and select the copy. A safety snapshot is created first. A repeated identical import is idempotent. A different file cannot be layered onto existing task data. Import does not consume the source.
- Conversion retains original bytes and SHA-256, remaps stable relationships, preserves historical rewards only as data and isolates uncertain active intervals. Missing historical routine templates stay missing. Do not create templates based on their IDs. Compare task and completion counts, dates, archived work, manual and segmented times, reviews, recurrence, selected weekdays, board alerts and the day boundary. Record exceptions before trusting reports.
- Choose Create backup and Export history. Save both paths and revision. The history JSON is for comparison and reconciliation. Use the SQLite file for full restore. Protect a second copy off the PC. Backups do not include Credential Manager secrets or geometry.

## Recover or return

1. Stop other clients and disconnect sync before restoring. Save a new backup and history export if possible. Use Pause timers and quit. Confirm the application process ended. If it cannot start, preserve the complete closed profile including WAL and SHM sidecars.
2. Preserve the old directory by renaming it to a unique quarantine name. Never overwrite the only copy. Launch Next to create a fresh profile. Select Settings → Restore SQLite with a trusted, known-good backup. The app checks schema, SQLite integrity and task references, then recovers active timers. Keep the quarantined copy.
3. Compare the recovered state against the cutoff and latest history exports. Check data from both sides of the tracking boundary and the latest review. Reapply later changes manually if necessary. Check again after restarting. Leave sync disconnected until the current remote version has been reconciled.
4. Before new work, rollback means quitting Next and reopening the untouched old launcher start-stable.vbs. After new edits, preserve both profiles, use a compatible Next build first, and reconcile every post-cutoff change. There is no lossless reverse converter. Windows startup must continue to point to the existing launcher until explicit cutover. Legacy recovery.py cannot read Next databases.
5. For a future approved cutover, take a final fresh copy, rehearse again, record the source hash and cutoff revision and choose one writer. Change only the owned startup entry. Test login, tray, offline launch and real reminders. Save the original shortcut for rollback.

## Stop conditions

Stop on mismatched counts or duration, unknown schema, stale backup, lost draft, unintended duplicate recurrence, visible flicker or unreadable data. Keep evidence and recover forward. Never upload an older profile over newer remote work.

## Merge an older export

Use Settings → Create backup and Export history. Disconnect sync and finish overlapping timers. Select Merge v4 JSON with a trusted copy from the same history. A safety snapshot is created before conversion. Import v4 JSON and Restore SQLite still require a fresh profile.

Merge stages the file separately. It adds missing rows, keeps device preferences and records conflicting alternatives under Settings. Choose Keep current record or Restore alternative for each. If the current record changed again, compare manually. Identical files are ignored on repeat. A changed export needs stable IDs. Legacy categories without UIDs use the previous numeric identity when unambiguous. Ambiguous active timers abort the transaction. Compare counts, linked tasks, routine dates and time totals before reconnecting. To undo, use the pre-merge snapshot in a clean profile as described above.

## Verify and roll back a portable Next build

Create a database backup first. Use a known compatible previous executable and its previously recorded SHA256. A digest from an untrusted download is insufficient. Run this from the source checkout, substituting your actual paths and trusted digest.

~~~powershell
./scripts/rollback.ps1 -Previous 'D:\QuestHUD\prior.exe' -Target 'D:\QuestHUD\QuestHUD-Next.exe' -Sha256 $trustedHash -CheckOnly
~~~

After verification, choose Pause timers and quit from the tray. Repeat without -CheckOnly. The script rechecks the digest, replaces only the portable binary and saves the displaced executable beside it. Keep the printed path and checksum to reverse the swap. Restart and check recent history. This does not migrate or replace SQLite or change startup shortcuts. Use a compatible profile snapshot if a newer schema prevents launch.

## In-app update rollback

Quit from the tray. Keep a separate copy of the current profile before rollback. In the application folder, rename the failed executable and copy the matching QuestHUD-Next-previous-*.exe back to the original filename. Use the existing profile for compatible versions. If a schema change prevents opening it, follow the SQLite restore procedure with the matching %LOCALAPPDATA%\local.questhud.next\backups\before-update-*.sqlite file. Restoring a snapshot loses later edits. Retain the newer profile for reconciliation. Never upload these backups to releases.

## Unfinished Tasks and local skill

Bulk moves create snapshot backups and offline skill writes create skill-prefixed backups in the profile backups folder. If a batch result is unclear, inspect the schedule and revision before retrying. Reuse an operation ID only with the exact original payload. A stale revision requires a new preview. The writer.lock file can remain on disk between launches. The operating system releases its lock when the owner exits. Never delete the file to bypass a running process.

For a local upgrade, preserve the current executable and its hash. If startup fails, quit and restore the known-good binary first. Retain the current profile and reconcile newer records before any database restore. Follow the isolated recovery steps above.
