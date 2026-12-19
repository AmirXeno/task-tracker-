import test from "node:test";
import assert from "node:assert/strict";
import { forecast, historicalHabit } from "../src/planning.ts";
test("active lists retain today's habit and independent obligations, not old routine copies", () => {
  const rows = [
    { habit: true, occurrence: "2026-01-02" },
    { habit: true, occurrence: "2026-01-03" },
    { legacyOccurrence: true, fromRecurring: 1 },
    { habit: false, occurrence: "2026-01-02" },
    {},
  ];
  assert.deepEqual(
    rows.map((t) => historicalHabit(t, "2026-01-03")),
    [true, false, true, false, false],
  );
  assert.equal(historicalHabit(rows[1], "2026-01-04"), true);
});
test("forecast respects time off, existing occurrences, pending tasks and capacity", () => {
  const r = { state: "active", start: "2026-01-01", minutes: 30 };
  const loads = forecast(
    ["2026-01-02", "2026-01-03", "2026-01-04"],
    "2026-01-01",
    [
      { ...r, id: "x", repeat: "selected", days: [6, 0] },
      { ...r, id: "y", policy: "after" },
      { ...r, id: "z", policy: "consolidate" },
    ],
    [{ routine: "x", occurrence: "2026-01-03" }, { routine: "z" }],
    [{ start: "2026-01-02", end: "2026-01-02" }],
    [{ day: "2026-01-03", minutes: 20 }],
    { availability: [2] },
  );
  assert.deepEqual(
    loads.map((x) => [x.total, x.capacity]),
    [
      [0, 0],
      [50, null],
      [30, 120],
    ],
  );
});
