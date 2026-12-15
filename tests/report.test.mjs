import test from "node:test";
import assert from "node:assert/strict";
import { totals } from "../src/report.ts";
test("clip parallel intervals to period and separate manual work", () => {
  assert.deepEqual(
    totals(
      [
        {
          ranges: [
            [1, 18],
            [22, 44],
          ],
        },
        { ranges: [[12, 25]] },
        { day: "2026-12-15", elapsed: 9 },
      ],
      10,
      30,
      "2026-12-15",
      "2026-12-15",
      50,
    ),
    { total: 38, unique: 20, manual: 9, overlap: 9 },
  );
});
test("running countdown stops at deadline and excludes outside logs", () => {
  assert.deepEqual(
    totals(
      [
        { since: 15, until: 20, status: "running" },
        { day: "2026-12-14", elapsed: 90 },
      ],
      10,
      30,
      "2026-12-15",
      "2026-12-15",
      50,
    ),
    { total: 5, unique: 5, manual: 0, overlap: 0 },
  );
});
