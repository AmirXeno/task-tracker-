# QuestHUD for Codex

Requires Windows, Python 3.10+ and a trusted build of QuestHUD Next 0.3.0 or later with local protocol 1. No pip dependencies. The client never connects to a server. Data returned to your assistant may contain private titles and notes.

From the root of this checkout in PowerShell, install into an unused directory.

```powershell
$skills = Join-Path $HOME ".codex/skills"
New-Item -ItemType Directory -Force $skills | Out-Null
if (Test-Path "$skills/questhud") { throw "Review the installed skill before replacing it" }
Copy-Item -Recurse skills/questhud "$skills/questhud"
python -X utf8 "$skills/questhud/scripts/questhud.py" agenda --days 2
```

With a custom Codex home use its skills folder instead. Start a new chat and ask “Use $questhud to list tomorrow's work.” The client discovers a running QuestHUD-Next process. When closed, set QUESTHUD_EXE to the full executable path. If discovery fails, verify the path and product version before retrying.

[Supported edits and sample payloads](references/edits.md) cover offline creation, updates and transfers. Keep request files and results outside source control. The desktop must be closed before an apply call. If the operation is ambiguous, inspect the schedule and preserve the original operation ID. The client requires an explicit --confirm for writes.
