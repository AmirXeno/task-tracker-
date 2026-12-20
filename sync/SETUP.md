# Set up the QuestHUD Next sync server

**Optional preview for Windows x64, version 0.1.0.** Single-PC use works offline with no server. For multiple PCs the included backend consists of Supabase Auth, a Postgres table and the Supabase Data API. The Rust client performs encryption, conflict handling and polling. No custom web service, local port, VM, DNS record or Python runtime is required. This version accepts hosted Supabase project references only.

## 1. Prepare an isolated backend

1. Sign in at [Supabase Dashboard](https://supabase.com/dashboard). Create a dedicated project in a **Free** organization. Check [billing and quotas](https://supabase.com/docs/guides/platform/billing-on-supabase) and access from both PCs. Stop if payment or an upgrade is required. Inactivity or exhausted quotas can interrupt sync.
2. Choose a reachable region. Store the database password separately. QuestHUD never asks for that password. Wait for the database to finish provisioning.
3. In Authentication → Users, use Add user → Create new user. Create a dedicated email/password account with a unique password. Confirm the email or use auto-confirm for the account you control. Enable the Email provider. Disable public signups in [Auth settings](https://supabase.com/docs/guides/auth/general-configuration) once the account exists. Use this same **app account** on both PCs. Your dashboard login is separate.
4. Under project settings, check that the [Data API](https://supabase.com/docs/guides/api/securing-your-api) is enabled and exposes the public schema. Leave row-level security enabled. No Realtime channel or Storage bucket is needed.
5. Open SQL Editor → New query. Copy the full contents of [supabase.sql](supabase.sql) and run once. This creates public.questhud_vault with one row per owner, an 8 MiB ciphertext limit and [row-level security](https://supabase.com/docs/guides/database/postgres/row-level-security). If the table exists, inspect it instead of dropping it.
6. In a new query run [verify.sql](verify.sql) **before the first connection**. It requires an empty table and a confirmed user. Expect “Passed. Probe rolled back.” It simulates owner and alternate identities, checks grants, exercises a stale update and rolls the probe back. If it fails, run ROLLBACK and resolve the error before connecting. Do not disable RLS.
7. From Connect or Settings → General record the 20-character project reference from https://PROJECTREF.supabase.co. From Settings → [API Keys](https://supabase.com/docs/guides/getting-started/api-keys) copy the publishable key beginning with sb_publishable_. Do not use a secret key, service role, database connection string or legacy anon JWT.

## 2. Test first, then pair

Use separate disposable Windows user profiles for synthetic tests. Credentials are scoped to a Windows account. Generate a separate vault key for production. Use a different confirmed Auth account for real data if you used the first account for test tasks.

| QuestHUD field | Value |
|---|---|
| Project reference | Only the 20-character reference, without scheme or suffix |
| Publishable key | The project's sb_publishable_ key |
| Email and account password | The confirmed Supabase Auth user's credentials |
| Recovery key | Generate on PC A once. Enter that exact key on PC B |

1. On PC A use Settings → Create backup and verify a restorable copy. Open Settings → Encrypted sync → Connect a Supabase account. Enter the project, key and email. Generate the recovery key, save it in a protected offline location and compare the saved value. Enter the account password last. Confirm the backup and free plan, then select Connect and sync. **This uploads the encrypted profile immediately.**
2. Expect Up to date. In SQL Editor run the query below. Check for a positive version and nonzero byte count. The dashboard administrator can see metadata. Do not paste credentials or recovery keys into SQL or GitHub.
3. On PC B use a fresh profile. Back it up. Use the same project, account and saved recovery key. Choose Connect and sync. Do not generate a second key or independently import the old JSON. Device preferences and running timers remain local.
4. Add a synthetic task on A. Press Sync now on A, then B, or allow two minutes per device. Complete it on B and sync B then A. Confirm the update on A. Take both offline, edit different fields and reconnect. Repeat with conflicting titles and inspect Settings for saved alternatives. Confirm your preferred copy before resolving. Check for duplicate tasks and compare session totals.
5. Only after these checks pair the real profiles. Use your already imported PC as the first source. Keep a second local backup.

~~~sql
select version, octet_length(ciphertext) as encrypted_bytes
from public.questhud_vault;
~~~

## 3. Troubleshoot and recover

| Symptom | Action |
|---|---|
| Authentication or 401 | Check the project, publishable key, confirmed Auth user and password. Re-enter the password after generating a key. |
| 403 or missing table | Check Data API exposure, grants and policies. Verify the table is in the intended project. |
| Key mismatch | Stop and retrieve the original recovery key. Never generate a replacement for an existing vault. |
| Pending or version conflict | Keep local data. Check provider status and quota, then retry. Compare Settings conflicts before editing further. |
| Version rollback or size limit | Disconnect both PCs, back up both and reconcile offline. Never delete the table to clear an error. |

Disconnect removes the saved credential on that PC. It does not erase the server. For lost devices revoke provider sessions, rotate credentials and follow [key rotation and recovery](README.md). Local databases and backups are plaintext. Keep them protected. Live cloud pairing has not been validated in this build.
