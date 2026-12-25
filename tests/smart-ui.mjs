import { build } from "vite";
import { chromium } from "playwright";
import { execFileSync } from "node:child_process";
import { resolve, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import assert from "node:assert/strict";
const profile = mkdtempSync(join(tmpdir(), "questhud-schedule-"));
try {
  const db = new DatabaseSync(join(profile, "questhud.sqlite"));
  db.exec(
    "CREATE TABLE records(k TEXT PRIMARY KEY,body TEXT);CREATE TABLE events(rev INTEGER);",
  );
  db.prepare("INSERT INTO records VALUES(?,?)").run(
    "t:a",
    JSON.stringify({ title: "Demo", estimate: 45, due: "2020-01-01" }),
  );
  db.close();
  const ask = (q) =>
    JSON.parse(
      execFileSync(
        resolve(
          process.env.CARGO_TARGET_DIR || "src-tauri/target",
          "debug/questhud-next.exe",
        ),
        ["--questhud-json"],
        {
          input: JSON.stringify(q),
          env: { ...process.env, QUESTHUD_TEST_PROFILE: profile },
        },
      ),
    );
  const { days, today } = ask({ cmd: "view" });
  const bundle = await build({
    build: {
      write: false,
      lib: { entry: "tests/smart-entry.js", formats: ["es"] },
    },
  });
  const browser = await chromium.launch({
    executablePath: process.env.QUESTHUD_TEST_CHROMIUM || undefined,
  });
  try {
    const p = await browser.newPage();
    p.setDefaultTimeout(12000);
    p.on("pageerror", console.error);
    await p.route("http://localhost/**", (r) =>
      r.fulfill({ contentType: "text/html", body: "<body></body>" }),
    );
    await p.goto("http://localhost/");
    await p.exposeFunction("testQuery", (q) => {
      assert.ok(["view", "suggest"].includes(q.cmd));
      return ask(q);
    });
    await p.evaluate((d) => (window.day = d), today);
    await p.addScriptTag({ type: "module", content: bundle[0].output[0].code });
    await p.getByLabel("Select Demo").check();
    await p.getByText("Smart schedule", { exact: true }).click();
    await p.getByLabel("Skip Fri").uncheck();
    await p.getByText("Recalculate", { exact: true }).click();
    await p.getByLabel("Limit " + days[1].day).fill("90");
    await p.getByText("Recalculate", { exact: true }).click();
    assert.equal(
      await p.getByLabel("Minutes", { exact: true }).inputValue(),
      "45",
    );
    await p.getByLabel("Strategy").selectOption("deadline");
    await p.getByLabel("Minimum part").fill("15");
    for (const d of days.slice(1, 3))
      await p.getByLabel("Limit " + d.day).fill("50");
    await p.getByText("Recalculate", { exact: true }).click();
    await p.getByText(/Part 2\/2/).waitFor();
    await p
      .getByLabel(/Move Demo/)
      .first()
      .uncheck();
    assert.equal(
      await p
        .getByLabel(/Move Demo/)
        .last()
        .isChecked(),
      false,
    );
    await p.getByLabel("Fill blank days").fill("240");
    await p.getByText("Fill & recalculate").click();
    await p.getByText("Apply 1 moves").waitFor();
    assert.equal(await p.getByText("Apply 1 moves").isEnabled(), true);
    console.log("Smart preview, splits, grouped selection, bulk fill PASS");
  } finally {
    await browser.close();
  }
} finally {
  rmSync(profile, { recursive: true, force: true });
}
