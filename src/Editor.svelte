<script lang="ts">
  import { win, list, read, send, model, type Row } from "./model.svelte";
  let {
    deleting,
    draft,
    source,
    save,
    today,
    boardList,
    close,
  }: {
    deleting: boolean;
    draft: Row;
    source: string;
    save: (v: Row) => Promise<void>;
    today: string;
    boardList: Row[];
    close: () => void;
  } = $props();
  let v = $state<Row>({}),
    cols = $state(""),
    checklist = $state(""),
    when = $state(""),
    manual = $state(15),
    form: HTMLFormElement;
  $effect(() => {
    const data = structuredClone($state.snapshot(draft));
    v = data;
    cols = data.columns?.join(", ") || "";
    checklist = (data.checklist || [])
      .map((c: Row) => (c.done ? "[x] " : "") + (c.title || c.text))
      .join("\n");
    when = today;
    if (source === "prefs") {
      v = {
        availability: Array(7).fill(null),
        boundary: 4,
        reviewTime: "23:00",
        reviewEnabled: true,
        reviewEvery: 30,
        notifications: true,
        mode: "stopwatch",
        minutes: 30,
        focus: 25,
        short: 5,
        long: 15,
        cycles: 4,
        captureKey: "n",
        todayKey: "t",
        ...data,
        boardReminder: {
          enabled: false,
          time: "09:00",
          mode: "daily",
          days: [0, 1, 2, 3, 4, 5, 6],
          ...data.boardReminder,
        },
      };
    }
  });
  let exists = $derived(!!read(source + ":" + v.id).title);
  async function submit() {
    let data = { ...v };
    if (source === "board") {
      data.columns = [
        ...new Set(
          cols
            .split(",")
            .map((s) => s.trim())
            .filter(Boolean),
        ),
      ];
      if (
        list("t").some(
          (t) =>
            t.board === v.id &&
            !t.removed &&
            !t.done &&
            !data.columns.slice(0, -1).includes(t.column),
        )
      ) {
        model.error = "Move existing cards out of removed columns first.";
        return;
      }
    }
    if (source === "t") {
      data.checklist = checklist
        .split("\n")
        .filter(Boolean)
        .map((s) => ({
          title: s.replace(/^\[x\] /, ""),
          done: s.startsWith("[x] "),
        }));
      if (!data.created) data.created = Date.now();
      if (!exists) data.inbox = false;
    }
    if (source === "off" && !data.end) data.end = data.start;
    if (source === "off" && data.end < data.start) {
      model.error = "Choose a valid date range";
      return;
    }
    if (source === "prefs" && data.boardReminder?.enabled) {
      const r = data.boardReminder;
      if (
        !r.days.length ||
        (r.mode === "daily"
          ? !r.time
          : !r.intervalMinutes ||
            !!r.windowStart !== !!r.windowEnd ||
            (r.windowStart && r.windowStart === r.windowEnd))
      ) {
        model.error = "Check board reminder days and times.";
        return;
      }
      if (JSON.stringify(r) !== JSON.stringify(draft.boardReminder))
        r.anchor = Date.now();
    }
    await save(data);
  }
</script>

{#snippet relation(group: string, label: string)}
  <label>
    {label}<select bind:value={v[group]}>
      <option value="">
        None
      </option>{#each list(group).filter((x) => (!x.archived || x.id === v[group]) && (group !== "milestone" || !v.project || x.project === v.project)) as item}<option
          value={item.id}
        >
          {item.title}
        </option>{/each}
    </select>
  </label>
{/snippet}
{#snippet number(key: string, name: string, min = 1, max = 1440)}
  <label>{name}<input type="number" {min} {max} bind:value={v[key]} /></label>
{/snippet}
<svelte:window
  onkeydown={(e) => {
    if (!deleting && e.key === "Enter" && !e.isComposing) {
      if (e.ctrlKey) {
        e.preventDefault();
        form.requestSubmit();
      } else if (e.target instanceof HTMLInputElement) e.preventDefault();
    }
  }}
/>
<form
  bind:this={form}
  onsubmit={(e) => {
    e.preventDefault();
    void submit();
  }}
>
  {#if source !== "prefs"}<label>
      Title<input required dir="auto" bind:value={v.title} />
    </label>{/if}
  {#if source === "t"}
    <label>Notes<textarea dir="auto" bind:value={v.notes}></textarea></label>
    <div class="grid">
      <label>
        Board<select
          bind:value={v.board}
          onchange={(e) => {
            v.column = boardList.find(
              (b) => b.id === e.currentTarget.value,
            )?.columns[0];
            v.inbox = false;
          }}
        >
          {#each boardList as b}<option value={b.id}>{b.title}</option>{/each}
        </select>
      </label>
      <label>
        Column<select bind:value={v.column} onchange={() => (v.inbox = false)}>
          {#each (boardList.find((b) => b.id === v.board)?.columns || []).slice(0, -1) as col}<option>
              {col}
            </option>{/each}
        </select>
      </label>
      <label>
        Priority<select bind:value={v.priority}>
          <option>High</option><option>Normal</option><option>Low</option>
        </select>
      </label>
      {@render number("estimate", "Estimate (min)", 0, 100000)}
      <label>Deadline<input type="date" bind:value={v.due} /></label><label>
        Reminder<input type="datetime-local" bind:value={v.reminder} />
      </label>
      {@render relation("project", "Project")}{@render relation(
        "milestone",
        "Milestone",
      )}{@render relation("category", "Category")}
      <label>
        Timer<select bind:value={v.mode}>
          <option value="">Default</option><option value="stopwatch">
            Stopwatch
          </option><option value="countdown">Countdown</option><option
            value="pomodoro"
          >
            Pomodoro
          </option>
        </select>
      </label>
      <div class="inline wrap">
        Countdown {#each [15, 25, 30, 45, 60, 90, 120, 180] as m}<button
            type="button"
            onclick={() => {
              v.mode = "countdown";
              v.minutes = m;
            }}
          >
            {m}m
          </button>{/each}
      </div>
      {#if v.mode === "countdown"}{@render number(
          "minutes",
          "Countdown minutes",
        )}{/if}
    </div>
    <label>
      Checklist · one per line, [x] for done<textarea
        dir="auto"
        bind:value={checklist}></textarea>
    </label>
    <div class="inline wrap">
      <label>
        <input type="checkbox" bind:checked={v.inbox} /> Inbox
      </label><label>
        <input type="checkbox" bind:checked={v.pinned} /> Pin
      </label><label>
        <input type="checkbox" bind:checked={v.archived} /> Archive
      </label>
    </div>
    {#if exists}
      <details>
        <summary>Schedule and log time</summary>
        <div class="grid">
          <label>Day<input type="date" bind:value={when} /></label><label>
            Minutes<input
              type="number"
              min="1"
              max="1440"
              bind:value={manual}
            />
          </label>
        </div>
        <div class="inline wrap">
          {#if !v.done}<button
              type="button"
              onclick={async () => {
                if (
                  await send({
                    type: "plan",
                    id: v.id,
                    day: when,
                    minutes: manual,
                  })
                )
                  close();
              }}
            >
              Schedule
            </button>
            <button
              type="button"
              onclick={async () => {
                if (
                  manual > 0 &&
                  (await send({
                    type: "allocate",
                    id: v.id,
                    day: when,
                    minutes: manual,
                  }))
                )
                  close();
              }}
            >
              Add or update only this day
            </button>
            {#each list("a").filter((a) => a.task === v.id && !a.removed && !a.routine) as a}
              <button
                type="button"
                onclick={async () => {
                  if (
                    await send({
                      type: "allocate",
                      id: v.id,
                      day: a.day,
                      minutes: 0,
                    })
                  )
                    close();
                }}
              >
                Remove {a.day} · {a.minutes}m
              </button>
            {/each}
            <button
              type="button"
              onclick={async () => {
                if (await send({ type: "plan", id: v.id, day: "", minutes: 0 }))
                  close();
              }}
            >
              Clear schedule
            </button>{/if}
          <button
            type="button"
            onclick={async () => {
              if (
                await send({
                  type: "log",
                  id: v.id,
                  day: when,
                  minutes: manual,
                })
              )
                close();
            }}
          >
            Log work
          </button>
        </div>
      </details>{/if}
  {:else if source === "board"}<label>
      Columns · the final column completes tasks<input
        required
        bind:value={cols}
      />
    </label>
  {:else if source === "routine"}
    <label>
      Type<select bind:value={v.policy}>
        <option value="habit">Routine · reset each date</option><option
          value="consolidate"
        >
          Task · consolidate missed dates
        </option><option value="independent">
          Task · separate obligations
        </option><option value="after">Task · repeat after completion</option>
      </select>
    </label>
    {#if v.policy !== "after"}<label>
        Repeat<select bind:value={v.repeat}>
          <option value="daily">Daily</option><option value="weekdays">
            Monday to Friday
          </option><option value="interval">Every N days</option><option
            value="weekly"
          >
            Weekly
          </option><option value="selected">Selected days</option>
        </select>
      </label>{/if}
    {#if v.policy === "after" || v.repeat === "interval"}{@render number(
        "every",
        "Every (days)",
        1,
        36500,
      )}
    {:else if v.repeat === "weekly"}<label>
        Weekday<select bind:value={v.weekday}>
          {#each ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"] as name, i}<option
              value={i}
            >
              {name}
            </option>{/each}
        </select>
      </label>
    {:else if v.repeat === "selected"}<div class="inline wrap">
        {#each ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as name, i}<label>
            <input
              type="checkbox"
              checked={v.days?.includes(i)}
              onchange={(e) =>
                (v.days = e.currentTarget.checked
                  ? [...(v.days || []), i]
                  : v.days.filter((x: number) => x !== i))}
            />{name}
          </label>{/each}
      </div>{/if}
    {@render number("minutes", "Planned minutes")}{@render relation(
      "project",
      "Project",
    )}{@render relation("category", "Category")}
  {:else if source === "prefs"}
    {#if v.boardReminder}
      <label>
        Week starts on<select
          value={v.weekStart ?? 1}
          onchange={(e) => (v.weekStart = Number(e.currentTarget.value))}
        >
          {#each ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"] as name, i}<option
              value={i}
            >
              {name}
            </option>{/each}
        </select>
      </label>
      <button type="button" onclick={() => win("preview")}>
        Preview board reminder
      </button>
      <div class="grid">
        {@render number("boundary", "Day starts at (hour)", 0, 12)}
        <label>
          Default timer<select bind:value={v.mode}>
            <option value="stopwatch">Stopwatch</option><option
              value="countdown"
            >
              Countdown
            </option><option value="pomodoro">Pomodoro</option>
          </select>
        </label>
        {@render number("minutes", "Countdown (min)")}{@render number(
          "focus",
          "Focus (min)",
          1,
          180,
        )}{@render number("short", "Short break (min)", 1, 120)}{@render number(
          "long",
          "Long break (min)",
          1,
          120,
        )}{@render number("cycles", "Focus intervals per cycle", 1, 20)}
        <label>
          Review time<input type="time" bind:value={v.reviewTime} />
        </label>
        {@render number("reviewEvery", "Repeat review reminder (min)", 1, 1440)}
        <label>
          <input type="checkbox" bind:checked={v.notifications} /> Local notifications
        </label><label>
          <input type="checkbox" bind:checked={v.reviewEnabled} /> Review reminder
        </label>
        <label>
          <input type="checkbox" bind:checked={v.boardReminder.enabled} /> Board reminder
        </label>
        <label>
          Board schedule<select bind:value={v.boardReminder.mode}>
            <option value="daily">Fixed time</option><option value="interval">
              Interval
            </option>
          </select>
        </label>
        {#if v.boardReminder.mode === "daily"}<label>
            Board time<input type="time" bind:value={v.boardReminder.time} />
          </label>
        {:else}<label>
            Interval in minutes<input
              type="number"
              min="15"
              max="1440"
              bind:value={v.boardReminder.intervalMinutes}
            />
          </label>
          <label>
            From<input type="time" bind:value={v.boardReminder.windowStart} />
          </label><label>
            Until<input type="time" bind:value={v.boardReminder.windowEnd} />
          </label>{/if}
        {#each ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as day, i}
          <label>
            <input
              type="checkbox"
              checked={v.boardReminder.days.includes(i)}
              onchange={(e) =>
                (v.boardReminder.days = e.currentTarget.checked
                  ? [...v.boardReminder.days, i]
                  : v.boardReminder.days.filter((n: number) => n !== i))}
            />{day} alerts
          </label>
          <label>
            {day} capacity (hours)<input
              type="number"
              min="0"
              max="24"
              step="0.25"
              bind:value={v.availability[i]}
            />
          </label>
        {/each}
        <label>
          <input type="checkbox" bind:checked={v.disableKeys} /> Disable task shortcuts
        </label>
        <label>
          Capture key<input maxlength="1" bind:value={v.captureKey} />
        </label><label>
          Today key<input maxlength="1" bind:value={v.todayKey} />
        </label>
      </div>
      <p>Ctrl+K commands · / search · Space timer · Ctrl+Enter save</p>{/if}
  {:else if source === "project"}{@render relation(
      "goal",
      "Goal",
    )}{@render relation("period", "Planning period")}
  {:else if source === "goal"}{@render relation("period", "Planning period")}
  {:else if source === "milestone" || source === "workspace"}{@render relation(
      "project",
      "Project",
    )}{/if}
  {#if ["off", "routine", "period"].includes(source)}<div class="grid">
      <label>
        From<input type="date" required bind:value={v.start} />
      </label><label>
        Through<input
          type="date"
          required={source === "period"}
          bind:value={v.end}
        />
      </label>
    </div>{/if}
  {#if ["goal", "project", "milestone"].includes(source)}<label>
      <input type="checkbox" bind:checked={v.achieved} /> Achieved
    </label><label>
      Description<textarea dir="auto" bind:value={v.description}></textarea>
    </label>{/if}
  <div class="inline actions">
    <button type="button" onclick={close}>Cancel</button><button
      type="submit"
      class="primary"
      disabled={model.busy}
    >
      Save
    </button>
  </div>
</form>
