# Optional encrypted sync preview

Keep sync disabled during the pilot. The adapter targets a dedicated Supabase project. No hosted account, paid plan or key is bundled. Two-device convergence and remote authorization still need live validation with disposable accounts and synthetic data.

## Before pairing

Check actual availability on both networks and [plan limits](https://supabase.com/docs/guides/platform/billing-on-supabase). Use only a free project with no paid upgrades. If a cost, eligibility, quota or access condition is uncertain, stay offline. Verify a local backup. Use one canonical source for initial pairing. Never independently import different copies on two PCs.

1. For a test environment, run supabase.sql once in a dedicated project. Set up a verified test user through the provider. Confirm [row security](https://supabase.com/docs/guides/database/postgres/row-level-security) denies anonymous reads, cross-account reads and cross-account updates. The app expects the 20-character project reference and a publishable key. Never enter an administrative key.
2. On the first device generate a recovery key in Settings. Copy it to an offline password manager, verify the saved value and hide it. Confirm the backup and free plan, then connect. Connecting authorizes immediate encrypted upload. Keep the same key for the same vault.
3. On a fresh second profile use the same credentials and the saved recovery key. Verify on synthetic data that a wrong key fails, empty data cannot erase the vault, both machines converge after concurrent offline changes and conflict alternatives remain reviewable.
4. Sync now retries immediately. The background interval is two minutes. Changes remain in local SQLite across restarts. Every cycle compares shared records against the last acknowledged snapshot. A version precondition guards remote replacements. Compatible field edits merge. Conflicts preserve both variants for review in Settings. Check overlapping completed sessions manually. Live timers, widget choices, device preferences and the source blob stay local. Task reminder times travel with tasks.
5. Disconnect on every PC before restoring or switching accounts. Disconnect removes this device's credential and leaves local and remote data intact. Revoke lost sessions through the provider. A device with an existing key can still read ciphertext it retained. For rotation, reconcile trusted devices offline, back up, revoke old credentials and pair a new isolated vault with a fresh key. Verify restore before decommissioning the old vault. Rotation is manual.

## Trust boundaries and limits

Vault contents use XChaCha20-Poly1305 with random nonces and account ID plus version as authenticated data. The provider handles authentication and can observe account, endpoint, sizes, versions, IP addresses and access times. Windows Credential Manager stores the refresh token and recovery key. A compromised Windows session can access local plaintext. Losing all keys and all local copies can make data irrecoverable.

Each upload replaces a complete encrypted snapshot capped at 8 MiB after encoding. Large histories or repeated conflicts can exceed the cap. A blocked upload leaves local edits on disk. A lower observed server version stops sync for a known device. A fresh device has no prior rollback checkpoint. There is no independent security audit or automatic key rotation. Do not rely on cloud sync as a backup.
