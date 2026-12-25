import { chromium } from "playwright";
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { createServer } from "node:net";
import assert from "node:assert/strict";
import { PNG } from "pngjs";
mkdirSync(".private", { recursive: true });
const dir = mkdtempSync(resolve(".private/native-"));
for (const restart of [false, true]) {
  const server = createServer();
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const port = server.address().port;
  server.close();
  const child = spawn(
    resolve(
      process.env.CARGO_TARGET_DIR || "src-tauri/target",
      "debug/questhud-next.exe",
    ),
    [],
    {
      windowsHide: true,
      env: {
        ...process.env,
        QUESTHUD_TEST_PROFILE: dir,
        WEBVIEW2_USER_DATA_FOLDER: dir + "/web",
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
          "--remote-debugging-port=" + port,
      },
    },
  );
  child.stderr.on("data", (d) => console.log(String(d).slice(-600)));
  let browser, p, widget;
  const errors = [];
  try {
    for (let i = 0; i < 180; i++) {
      if (child.exitCode !== null)
        throw Error("Application exited " + child.exitCode);
      await wait(250);
      try {
        await fetch("http://127.0.0.1:" + port + "/json/version");
        break;
      } catch {}
    }
    browser = await chromium.connectOverCDP("http://127.0.0.1:" + port);
    for (let i = 0; i < 50; i++) {
      const pages = browser.contexts().flatMap((c) => c.pages());
      p = pages.find(
        (p) =>
          p.url().includes("tauri.localhost") &&
          !p.url().includes("widget") &&
          !p.url().includes("bell"),
      );
      widget = pages.find((p) => p.url().includes("widget"));
      if (p && widget) break;
      await wait(250);
    }
    if (!p || !widget)
      throw Error(
        "Missing windows " +
          browser.contexts().flatMap((c) => c.pages().map((p) => p.url())),
      );
    for (let w of [p, widget]) {
      w.setDefaultTimeout(process.env.CI ? 15000 : 5000);
      w.on("pageerror", (e) => {
        errors.push(e.message);
        console.log(e.message);
      });
    }
    const click = async (s) => p.locator(s).first().click();
    const nav = async (name) => click('aside [title="' + name + '"]');
    if (process.argv.includes("--unfinished")) {
      const { checkUnfinished } = await import("./unfinished.mjs");
      await checkUnfinished(p, widget, nav, restart);
      assert.deepEqual(errors, []);
      continue;
    }
    if (restart) {
      await p.locator('[data-layout="Daybook"][data-theme="Carbon"]').waitFor();
      await nav("Review");
      await p.locator("textarea").first().waitFor();
      assert.equal(
        await p.locator("textarea").first().inputValue(),
        "Persian draft سلام",
      );
      console.log("Restart verified Daybook, Carbon and review draft");
      continue;
    }
    await p.getByText("Fusion", { exact: true }).first().click();
    await nav("Show widget");
    await nav("Inbox");
    async function add(t) {
      await p.getByLabel("Task title").fill(t);
      await p.getByLabel("Task title").press("Enter");
      await p.locator("article").filter({ hasText: t }).first().waitFor();
    }
    await add("Tune Grafana alerts");
    await click('[aria-label="Schedule Tune Grafana alerts"]');
    await nav("Today");
    await widget
      .getByText("Tune Grafana alerts", { exact: true })
      .first()
      .waitFor({ state: "attached" });
    await click('[aria-label="Timer Tune Grafana alerts"]');
    await p.getByText("Pause", { exact: true }).first().click();
    await click('[aria-label="Edit Tune Grafana alerts"]');
    await p.locator("dialog input").first().fill("Grafana • بررسی");
    await p.locator("dialog button[type=submit]").click();
    await p.locator("dialog").waitFor({ state: "hidden" });
    await p.locator("article").getByText("Grafana • بررسی").waitFor();
    const delays = [];
    const panel = await p.locator("aside").elementHandle();
    const shot = async () =>
      PNG.sync.read(await p.locator("aside").screenshot());
    const baseline = await shot();
    for (let i = 0; i < 32; i++) {
      const before = performance.now();
      await p.locator("article .check").click();
      await p
        .locator("article" + (i % 2 ? ":not(.done)" : ".done"))
        .first()
        .waitFor();
      delays.push(performance.now() - before);
      assert(await panel.evaluate((el) => el.isConnected));
      if (i % 8 === 7) {
        const s = await shot();
        assert.deepEqual(s.data.equals(baseline.data), true);
      }
    }
    console.log(
      "32 task changes, stable sidebar samples, click-to-DOM p95 ms",
      Math.round(delays.toSorted((a, b) => a - b)[30]),
    );
    await p.screenshot({ path: ".private/desktop.png" });
    for (const view of [
      "Planning",
      "Review",
      "Calendar",
      "Analytics",
      "Routines",
      "Board",
      "Settings",
      "Timers",
      "Today",
    ])
      await nav(view);
    for (const layout of [
      "Daybook",
      "Carbon",
      "Focus",
      "Board",
      "Planner",
      "Orbit",
      "Fusion",
    ]) {
      await click('[title="Customize workspace"]');
      await p.locator("dialog select").first().selectOption(layout);
      await p.locator('[data-layout="' + layout + '"]').waitFor();
      for (const palette of [
        "Orbit",
        "Carbon",
        "Daybook",
        "Planner",
        "Board",
        "Focus",
      ]) {
        await p.locator("dialog select").nth(1).selectOption(palette);
        await p.locator('[data-theme="' + palette + '"]').waitFor();
        for (const mode of ["light", "dark"]) {
          await p.locator("dialog select").nth(2).selectOption(mode);
          await p
            .locator(mode === "light" ? ".app.light" : ".app:not(.light)")
            .waitFor();
          assert(await p.locator("dialog").isVisible());
        }
      }
      await click('[aria-label="Close"]');
    }
    console.log("84 layout, palette and mode states verified");
    await nav("Review");
    const currentDay = await p.getByLabel("Tracking day").inputValue();
    const prior = new Date(currentDay + "T12:00:00Z");
    prior.setUTCDate(prior.getUTCDate() - 2);
    const missed = prior.toISOString().slice(0, 10);
    await p.evaluate(async (trackingStart) => {
      const { invoke } = window.__TAURI_INTERNALS__;
      const { rev } = await invoke("load");
      await invoke("dispatch", {
        request: {
          rev,
          op: crypto.randomUUID(),
          action: {
            type: "put",
            key: "prefs:general",
            value: { trackingStart, notifications: false },
          },
        },
      });
    }, missed);
    const missedButton = p.locator(".dates button").filter({ hasText: missed });
    await missedButton.click();
    assert.equal(await p.getByLabel("Tracking day").inputValue(), missed);
    await p.locator("textarea").first().fill("Catch-up draft");
    await p.getByText("Skip day", { exact: true }).click();
    await missedButton.waitFor({ state: "detached" });
    await p.getByText("Reopen review", { exact: true }).click();
    await missedButton.waitFor();
    assert.equal(
      await p.locator("textarea").first().inputValue(),
      "Catch-up draft",
    );
    await p.getByText("Finish review", { exact: true }).click();
    await missedButton.waitFor({ state: "detached" });
    await p.locator(".body").getByText("Today", { exact: true }).last().click();
    await p.getByLabel("Tracking day").blur();
    await p.getByText("Finish review", { exact: true }).waitFor();
    console.log("Catch-up, skip, reopen, submit and draft retention verified");
    await p.locator("textarea").first().fill("Persian draft سلام");
    await wait(600);
    await nav("Today");
    await nav("Review");
    assert.equal(
      await p.locator("textarea").first().inputValue(),
      "Persian draft سلام",
    );
    await nav("Settings");
    const startup = p.getByRole("switch", { name: "Start with Windows" });
    await p.getByText("Off", { exact: true }).waitFor();
    await startup.click();
    await p.getByText("On · Opens at sign-in").waitFor();
    await nav("Today");
    await nav("Settings");
    await p.getByText("On · Opens at sign-in").waitFor();
    assert.deepEqual(readdirSync(resolve(dir, "startup")), [
      "QuestHUD Next.lnk",
    ]);
    await startup.click();
    await p.getByText("Off", { exact: true }).waitFor();
    assert.deepEqual(readdirSync(resolve(dir, "startup")), []);
    console.log("Startup switch persisted, then removed one isolated shortcut");
    await p.getByText("Create backup", { exact: true }).click();
    await p.locator(".toast").filter({ hasText: ".sqlite" }).waitFor();
    await nav("Today");
    await click('[title="Customize workspace"]');
    await p.locator("dialog select").first().selectOption("Daybook");
    await p.locator('[data-layout="Daybook"]').waitFor();
    await p.locator("dialog select").nth(1).selectOption("Carbon");
    await p.locator('[data-theme="Carbon"]').waitFor();
    await click('[aria-label="Close"]');
    await widget
      .locator('button[aria-label^="Complete Grafana"]')
      .first()
      .click();
    await p.locator('button[aria-label^="Reopen Grafana"]').first().waitFor();
    assert.deepEqual(errors, []);
    console.log("PASS", dir);
  } catch (e) {
    if (p) {
      console.log((await p.locator("body").innerText()).slice(0, 600));
      await p
        .screenshot({ path: ".private/failure.png", timeout: 3000 })
        .catch(() => {});
    }
    throw e;
  } finally {
    if (p)
      await p
        .evaluate(() =>
          window.__TAURI_INTERNALS__.invoke("window_action", {
            action: "quit",
          }),
        )
        .catch(() => {});
    await browser?.close().catch(() => {});
    await wait(800);
    if (child.exitCode === null) child.kill();
  }
}
