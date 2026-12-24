# Offline edits

Use a private working folder outside Git. Set QUESTHUD_EXE to the absolute path of the installed binary before exiting. Keep the executable path for reopening. For routine details use detail --routine --id ID.

## Scheduling

Use unfinished --full to see each task's history, next date and slot keys. Filter to the requested dates and scope. Check current workload with capacity --days 8. Use suggest --input options.json for a read-only proposal with this sample shape.

```json
{"ids":["sample"],"fallback":30,"rest":[5],"limits":{"2030-01-03":360}}
```

Sunday is 0. Choose rest days from user preferences. Limits are **total** minutes on days with no configured capacity. Unknown capacity stays unavailable. Exclude active timers, existing current/future bookings, routines and latest Skipped from automated moves. Report exclusions. For a manual move select only the exact requested slots. Never merge existing destinations silently.

## Request files

Read rev and today again with agenda before creating the request. Preview and apply report the revision only. Generate a fresh skill-prefixed UUID for each new request. Substitute real IDs, revision and dates. Use one action per request.

```json
{"request":{"op":"skill-example-1234","rev":42,"action":{"type":"transfer","today":"2030-01-03","moves":[{"id":"sample","sources":["a:2030-01-02:sample"],"day":"2030-01-04","minutes":35}]}}}
```

Use the moves from the reviewed proposal. An overdue item with no appointment has an empty sources array. The original task estimate and deadline stay intact.

```json
{"request":{"op":"skill-example-5678","rev":42,"action":{"type":"taskBatch","today":"2030-01-03","changes":[{"kind":"t","id":"demo-a","create":true,"fields":{"title":"Draft outline","estimate":45},"day":"2030-01-04","minutes":45},{"kind":"routine","id":"demo-b","create":true,"fields":{"title":"Daily notes","minutes":5,"days":[1,2,3,4,5]}}]}}}
```

Use UUIDs for new IDs. To edit, omit create, day and minutes at the change level and pass only the changed fields. Both kinds accept title and project. Tasks also accept priority (High, Normal, Low), estimate and due. Routines accept minutes and days. New routines reset each scheduled date. A template edit leaves existing occurrences intact.

## Apply and verify

1. Run preview --input request.json. Check the precise targets and proposed dates against the authorized scope. Resolve ambiguous selections before writing.
2. Check for active timers and unsaved work. Use Settings → Pause timers and quit for an authorized offline edit. Check the revision again. If changed, reload, reconcile and preview again.
3. Run apply --input request.json --confirm. The executable takes the profile lock, creates a verified SQLite backup and applies one transaction. If the result is uncertain, check the records and reuse the exact same request and operation ID. A changed request needs a new ID.
4. Read detail, agenda or routines to verify the result. Reopen QuestHUD if previously running. Keep backups private. On a failed verification preserve current data and consult RECOVERY.md before any restore.
