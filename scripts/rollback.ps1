[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Previous,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$Sha256,
    [string]$Target = (Join-Path $PSScriptRoot '..\artifacts\QuestHUD-Next.exe'),
    [switch]$CheckOnly
)
$ErrorActionPreference = 'Stop'
$source = Get-Item -LiteralPath $Previous
$current = Get-Item -LiteralPath $Target
if ($source.Extension -ne '.exe' -or $current.Name -ne 'QuestHUD-Next.exe' -or
    $source.FullName -eq $current.FullName -or $current.LinkType -or $source.LinkType) {
    throw 'Select distinct regular portable QuestHUD executables.'
}
if ((Get-FileHash -LiteralPath $source.FullName -Algorithm SHA256).Hash -ne $Sha256) {
    throw 'Previous build does not match the trusted checksum.'
}
$oldHash = (Get-FileHash -LiteralPath $current.FullName).Hash
if ($CheckOnly) {
    Write-Output "Verified previous build. Current SHA256 $oldHash. No changes made."
    return
}
if (Get-Process -Name 'QuestHUD-Next' -ErrorAction SilentlyContinue) {
    throw 'Use Pause timers and quit before rollback.'
}
$stem = Join-Path $current.DirectoryName ("QuestHUD-Next-" + [guid]::NewGuid().ToString('N'))
$backup = "$stem.exe"
$stage = "$stem.tmp"
[IO.File]::Copy($source.FullName, $stage)
if ((Get-FileHash -LiteralPath $stage).Hash -ne $Sha256 -or
    (Get-FileHash -LiteralPath $current.FullName).Hash -ne $oldHash) {
    throw 'Build changed while staging. No replacement made.'
}
[IO.File]::Replace($stage, $current.FullName, $backup)
try {
    if ((Get-FileHash -LiteralPath $current.FullName).Hash -ne $Sha256) {
        throw 'Verification after replacement failed.'
    }
} catch {
    if ((Get-FileHash -LiteralPath $backup).Hash -eq $oldHash) {
        [IO.File]::Replace($backup, $current.FullName, "$stem.failed")
    }
    throw
}
Write-Output "Verified rollback. Displaced build saved at $backup with SHA256 $oldHash."
