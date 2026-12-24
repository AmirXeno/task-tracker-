# Windows x64 releases

Use a trusted checkout of the reviewed main commit on the Windows release machine. Use PowerShell 7, Node, Rust and the Tauri Windows prerequisites. The public verification key ships in the app. The signing key in $HOME\.questhud-release\ed25519.dpapi is protected by the release user's Windows credentials. Never commit or upload it. Keep a protected recovery backup of the release identity and Windows profile. The -Initialize switch is for first setup only. Losing the key requires distributing a new trusted bootstrap binary manually.

1. Before merging, set the same increasing X.Y.Z in package.json, package-lock.json, src-tauri/tauri.conf.json, Cargo.toml and Cargo.lock. Keep the profile identifier unchanged. Check upgrade and rollback on a disposable profile for any schema changes.
2. On the merged commit, run each command below and stop on failure. Sign only the binary built from that commit.

~~~powershell
npm ci
npm test
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo build --locked --manifest-path src-tauri/Cargo.toml --release --features custom-protocol
New-Item -ItemType Directory -Force artifacts | Out-Null
Copy-Item src-tauri/target/release/questhud-next.exe artifacts/QuestHUD-Next.exe
./scripts/sign-release.ps1 -Executable artifacts/QuestHUD-Next.exe
$tag = 'v' + (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
gh release create $tag artifacts/QuestHUD-Next.exe artifacts/QuestHUD-Next.exe.sig --repo AmirXeno/task-tracker- --target (git rev-parse HEAD) --generate-notes --latest
cargo test --locked --manifest-path src-tauri/Cargo.toml check_public_release -- --ignored --nocapture
~~~

If CARGO_TARGET_DIR is set, copy from its release subfolder. Confirm the test prints published=true. Check from an older build in a disposable Windows profile, then verify restart, tasks and a pre-update backup. The detached Ed25519 signature covers the platform, version and executable SHA-256. It is separate from Windows Authenticode. Never reuse a tag or replace published assets. If an update fails, withdraw it and ship a higher fixed version. See [recovery](RECOVERY.md).

## Automatic releases

Merge a PR as AmirXeno into main with a higher stable X.Y.Z in all five files above. Use a merge commit or squash so the version change is visible against the first parent. A rebase where only an intermediate commit bumps the version will not trigger publishing. A plain push without an associated owner-merged PR is ineligible. Review all code and dependencies before merging. Anyone controlling the owner's GitHub account can authorize signed code.

GitHub's read-only Windows job checks versions and runs the normal tests. Only a bump on main builds the custom-protocol executable and stores a candidate for 30 days. The local publisher checks successful push provenance, owner merge, pinned workflow, public key, versions and tag before signing. It downloads data only and never runs the downloaded executable. GitHub hosts the builds and must be trusted for their contents. The Windows signing identity stays on the PC. The publisher uses the existing GitHub CLI credentials for release writes.

### Install and operate

From a trusted checkout on the signing PC with Node, PowerShell, Windows Script Host and authenticated gh, run:

~~~powershell
./scripts/install-publisher.ps1
Get-ScheduledTaskInfo 'QuestHUD signed releases'
Get-Content "$HOME\.questhud-release\publisher\publisher.log" -Tail 10
~~~

Installation verifies the latest public assets against the local identity, copies the reviewed publisher outside the checkout and installs a hidden limited task every ten minutes while signed in. Reinstall after reviewing changes to the workflow or publisher. No local source checkout is pulled automatically. Keep the PC online or allow it to catch up within the retention window. Each poll considers the newest 100 artifacts and publishes at most one eligible version. Use node scripts/publish.mjs --preview to list candidates or --verify to check the latest public signature. Neither writes to GitHub.

### Failures and rollback

Disable-ScheduledTask -TaskName 'QuestHUD signed releases' pauses publishing. Enable-ScheduledTask resumes it. To remove the task, run Unregister-ScheduledTask -TaskName 'QuestHUD signed releases'. Keep the signing identity. Check the log, Actions run, owner, tag, assets and drafts before retrying. An ineligible successful candidate can block later versions. Inspect that artifact and remove it from Actions only if confirmed invalid. If an upload failed or verification failed, check public assets manually. Do not reuse a published version. Use the manual build procedure above for missed builds and see RECOVERY.md for app rollback.
