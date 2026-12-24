# Run from a reviewed checkout in the release user's PowerShell session.
$ErrorActionPreference = 'Stop'
$name = 'QuestHUD signed releases'
$root = Join-Path $HOME '.questhud-release\publisher'
$node = (Get-Command node.exe).Source
$gh = (Get-Command gh.exe).Source
if (!(Test-Path "$HOME\.questhud-release\ed25519.dpapi")) { throw 'Missing release identity' }
$files = @('scripts\publish.mjs','scripts\release-version.mjs','.github\workflows\checks.yml','src-tauri\src\release.pub')
foreach ($file in $files) {
    $target = Join-Path $root $file
    New-Item -ItemType Directory -Force (Split-Path $target) | Out-Null
    Copy-Item (Join-Path "$PSScriptRoot\.." $file) $target
}
$env:QUESTHUD_GH = $gh
& $node "$root\scripts\publish.mjs" --verify
if ($LASTEXITCODE) { throw 'Signer verification failed' }
& $node "$root\scripts\publish.mjs" --preview
if ($LASTEXITCODE) { throw 'GitHub authorization failed' }
$launcher = Join-Path $root 'run.vbs'
@"
Set sh = CreateObject("WScript.Shell")
sh.Environment("PROCESS")("QUESTHUD_GH") = "$gh"
WScript.Quit sh.Run("""$node"" ""$root\scripts\publish.mjs"" --publish", 0, True)
"@ | Set-Content -Encoding Unicode $launcher
$action = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\wscript.exe" -Argument "//B //Nologo ""$launcher""" -WorkingDirectory $root
$trigger = New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(10) -RepetitionInterval (New-TimeSpan -Minutes 10)
$settings = New-ScheduledTaskSettingsSet -StartWhenAvailable -MultipleInstances IgnoreNew -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 25)
$principal = New-ScheduledTaskPrincipal -UserId ([Security.Principal.WindowsIdentity]::GetCurrent().Name) -LogonType Interactive -RunLevel Limited
Register-ScheduledTask -TaskName $name -Action $action -Trigger $trigger -Settings $settings -Principal $principal -Force
Start-ScheduledTask -TaskName $name
