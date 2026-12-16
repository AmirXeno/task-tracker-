import test from "node:test";
import assert from "node:assert/strict";
import { forecast } from "../src/planning.ts";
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
