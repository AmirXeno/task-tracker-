import assert from "node:assert/strict";
export async function checkUnfinished(p, widget, nav, restart) {
  if (!restart) {
    await p.getByText("Fusion", { exact: true }).first().click();
    await p.locator("aside").waitFor();
    await p.waitForTimeout(500);
  }
  const invoke = (name, args = {}) =>
    p.evaluate(
      ([n, a]) => window.__TAURI_INTERNALS__.invoke(n, a),
      [name, args],
    );
  const snapshot = () => invoke("load");
  const dispatch = async (action) =>
    invoke("dispatch", {
      request: { op: crypto.randomUUID(), rev: (await snapshot()).rev, action },
    });
  const { today, days } = await invoke("unfinished_view", {
    options: { cmd: "view" },
  });
  const id = "test-open";
  if (!restart) {
    await dispatch({
      type: "put",
      key: "t:" + id,
      value: {
        title: "نمونه • Demo",
        estimate: 75,
        due: "2020-01-01",
        board: "main",
        column: "Ready",
      },
    });
    await dispatch({
      type: "put",
      key: "review:2020-01-01",
      value: { day: "2020-01-01", outcomes: { [id]: "partial" } },
    });
    await dispatch({ type: "log", id, day: today, minutes: 30 });
  }
  await nav("Unfinished Tasks");
  await p.getByText("نمونه • Demo", { exact: true }).first().waitFor();
  await p.getByRole("button", { name: "Partial", exact: true }).click();
  const checkbox = p.getByLabel("Select نمونه • Demo");
  await checkbox.check();
  if (!restart) {
    await p.getByText("Smart schedule", { exact: true }).click();
    await p.getByLabel("Skip Fri").uncheck();
    await p.getByText("Recalculate", { exact: true }).click();
    await p.getByLabel("Limit " + days[1].day).fill("90");
    await p.getByText("Recalculate", { exact: true }).click();
    await p.getByLabel("New date").waitFor();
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
    assert.equal(await p.getByLabel("New date").count(), 2);
    await p
      .getByLabel(/Move نمونه/)
      .first()
      .uncheck();
    assert.equal(
      await p
        .getByLabel(/Move نمونه/)
        .last()
        .isChecked(),
      false,
    );
    await p.getByText("Cancel", { exact: true }).click();
    assert.equal(
      (await snapshot()).rows["a:" + days[1].day + ":" + id],
      undefined,
    );
    await p.getByText("Move dates", { exact: true }).click();
    await p.getByLabel("New date").fill(days[2].day);
    await p.getByText("Apply 1 moves", { exact: true }).click();
    await p
      .getByRole("status")
      .filter({ hasText: "1 scheduled. Check Planning" })
      .waitFor();
  }
  const key = "a:" + days[2].day + ":" + id;
  assert.equal((await snapshot()).rows[key].minutes, 45);
  assert.equal(
    (await widget.evaluate(() => window.__TAURI_INTERNALS__.invoke("load")))
      .rows[key].minutes,
    45,
  );
  await p.getByText("Next " + days[2].day, { exact: true }).waitFor();
  console.log(
    "Unfinished passed",
    restart ? "after restart" : "including cancel and apply",
  );
}
