"""Compact QuestHUD JSON client. Python 3.10+ and a trusted local QuestHUD 0.3+."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys


def locate(path):
    if path:
        return Path(path).resolve(strict=True)
    found = subprocess.check_output(
        ["powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
         'Get-Process QuestHUD-Next -ErrorAction SilentlyContinue | '
         'Select-Object -ExpandProperty Path -Unique; exit 0'],
        text=True).strip().splitlines()
    if len(found) != 1:
        raise ValueError("Set QUESTHUD_EXE to the trusted QuestHUD-Next.exe path.")
    return Path(found[0]).resolve(strict=True)


def call(exe, payload):
    if os.name == "nt":
        version = subprocess.check_output([
            "powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
            '(Get-Item -LiteralPath $env:QH_CHECK).VersionInfo.ProductVersion'],
            env={**os.environ, "QH_CHECK": str(exe)}, text=True).strip()
        if not version or tuple(map(int, version.split(".")[:2])) < (0, 3):
            raise ValueError("QuestHUD 0.3+ required. No edits made.")
    run = subprocess.run([str(exe), "--questhud-json"],
                         input=json.dumps(payload).encode(), capture_output=True,
                         timeout=30, check=True)
    result = json.loads(run.stdout)
    if result.get("protocol") != 1 or "error" in result:
        raise ValueError(result.get("error", "Unsupported protocol"))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cmd", choices=["agenda", "capacity", "projects", "routines",
                        "tasks", "detail", "unfinished", "suggest", "preview", "apply"])
    parser.add_argument("--exe", default=os.environ.get("QUESTHUD_EXE"))
    parser.add_argument("--days", type=int, default=1, choices=range(1, 91), metavar="N")
    parser.add_argument("--offset", type=int, default=0)
    parser.add_argument("--limit", type=int, default=20)
    parser.add_argument("--match", default="")
    parser.add_argument("--id")
    parser.add_argument("--routine", action="store_true")
    parser.add_argument("--full", action="store_true")
    parser.add_argument("--input", type=Path)
    parser.add_argument("--confirm", action="store_true")
    args = parser.parse_args()
    if args.cmd == "apply" and not args.confirm:
        parser.error("Apply needs --confirm after a preview.")
    if args.cmd in ("preview", "apply", "suggest") and not args.input:
        parser.error("Supply --input with the JSON payload.")
    payload = json.loads(args.input.read_text(encoding="utf-8-sig")) if args.input else {}
    payload.update(cmd=args.cmd, days=args.days, id=args.id, routine=args.routine)
    exe = locate(args.exe)
    if args.cmd == "apply":
        verified = call(exe, {**payload, "cmd": "preview"})
        if verified.get("alreadyApplied"):
            print(json.dumps(verified))
            return
    result = call(exe, payload)
    if "items" in result:
        items = [i for i in result["items"] if args.match.casefold() in
                 i["title"].casefold() and (args.routine or not i.get("routine"))]
        result["total"] = len(items)
        items = items[args.offset:args.offset+args.limit]
        if not args.full:
            items = [{k: v for k, v in i.items() if v not in (None, "", False)
                      and k not in ("slots", "history")} for i in items]
        result["items"] = items
    if "days" in result and not args.full:
        for day in result["days"]:
            day["tasks"] = [[x["title"], x["minutes"], x["done"]] for x in day["tasks"]]
    print(json.dumps(result, ensure_ascii=False, separators=(",", ":")))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    try:
        main()
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
