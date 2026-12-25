<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import {
    model,
    read,
    list,
    send,
    shift,
    duration,
    type Row,
  } from "./model.svelte";
  let {
    today,
    query = $bindable(),
    edit,
  }: {
    today: string;
    query: string;
    edit: (key: string, t: Row) => void;
  } = $props();
  const names: Record<string, string> = {
    overdue: "Overdue",
    partial: "Partial",
    notDone: "Not done",
    skipped: "Skipped",
    unreviewed: "Unreviewed",
    planned: "Rescheduled",
    done: "Done",
  };
  let data = $state<Row>({ items: [], days: [] }),
    loading = $state(true),
    error = $state(""),
    notice = $state("");
  let project = $state(""),
    from = $state(""),
    to = $state(""),
    routines = $state(false),
    states = $state<string[]>([]),
    chosen = $state<string[]>([]);
  const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  const defaults = {
    strategy: "balanced",
    horizon: 7,
    utilization: 80,
    reduction: 25,
    maxMajor: 3,
    minimum: 30,
    warn: 3,
    split: true,
    rest: [5],
    reduced: [0, 2, 4],
    fallback: 30,
  };
  const key = "questhud.schedule.v2";
  function preferences(): typeof defaults {
    try {
      return { ...defaults, ...JSON.parse(localStorage.getItem(key) || "{}") };
    } catch {
      return defaults;
    }
  }
  const initial = preferences();
  let prefs = $state(initial);
  let fallback = $state(initial.fallback),
    rest = $state<number[]>([...initial.rest]),
    bulkLimit = $state<number | undefined>(),
    planned = $state<Row[]>([]),
    fingerprint = $state(""),
    limits = $state<Record<string, number>>({});
  let mode = $state(""),
    draft = $state<Row[]>([]),
    excluded = $state<Row[]>([]),
    revision = $state(-1),
    busy = $state(false),
    destination = $state("");
  const request = (options: Row) => invoke<Row>("unfinished_view", { options });
  $effect(() => {
    const rev = model.rev,
      day = today;
    let current = true;
    loading = true;
    request({ cmd: "view" })
      .then((x) => {
        if (current) {
          data = x;
          error = "";
        }
      })
      .catch((e) => {
        if (current) error = String(e);
      })
      .finally(() => {
        if (current) loading = false;
      });
    return () => {
      current = false;
    };
  });
  function reset() {
    chosen = [];
    mode = "";
    error = "";
    notice = "";
  }
  $effect(() => {
    [query, project, from, to, routines, states.join(","), today];
    reset();
  });
  function inRange(d: string) {
    return !!d && (!from || d >= from) && (!to || d <= to);
  }
  function matches(x: Row) {
    if (
      (x.routine && !routines) ||
      (project && x.project !== project) ||
      !x.title.toLowerCase().includes(query.toLowerCase())
    )
      return false;
    const has = (k: string) => !states.length || states.includes(k);
    return (
      (x.overdue && inRange(x.due) && has("overdue")) ||
      (x.next && inRange(x.next) && has("planned")) ||
      Object.entries(x.history).some(([d, v]) => inRange(d) && has(String(v)))
    );
  }
  let filtered = $derived((data.items as Row[]).filter(matches));
  let picked = $derived(filtered.filter((x) => chosen.includes(x.id)));
  const movable = (x: Row) => !x.routine && !x.timer;
  const remaining = (x: Row) => (x.estimated ? fallback : x.minutes);
  const find = (id: string) => data.items.find((x: Row) => x.id === id);
  function preview(manual: boolean) {
    if (!picked.length || busy) return;
    revision = data.rev;
    error = "";
    notice = "";
    destination = shift(today, 1);
    excluded = [];
    draft = [];
    mode = manual ? "Manual" : "Smart";
    if (manual) {
      draft = picked.flatMap((x) => {
        const slots = x.slots.length ? x.slots : [null];
        return slots.map((a: Row | null) => ({
          id: x.id,
          source: a?.day || "",
          sources: a ? [a.key] : [],
          day: destination,
          minutes: a && a.day >= today && a.minutes ? a.minutes : remaining(x),
          enabled: !a || (!x.next && slots.length === 1),
        }));
      });
    } else void suggest();
  }
  function settings() {
    return {
      ...$state.snapshot(prefs),
      fallback,
      rest: $state.snapshot(rest),
      limits: $state.snapshot(limits),
    };
  }
  function toggle(m: Row, checked: boolean) {
    for (const x of draft)
      if (x === m || (mode === "Smart" && x.id === m.id)) x.enabled = checked;
  }
  async function suggest() {
    const input = settings();
    error = "";
    if (
      [
        input.horizon,
        input.utilization,
        input.reduction,
        input.minimum,
        input.maxMajor,
        input.warn,
        input.fallback,
        ...Object.values(input.limits).filter((x) => x != null),
      ].some((x) => !Number.isInteger(x)) ||
      Object.values(input.limits).some((x) => x < 0 || x > 1440)
    ) {
      error = "Enter whole numbers and limits between 0 and 1440 minutes.";
      return;
    }
    busy = true;
    error = "";
    try {
      const r = await request({
        cmd: "suggest",
        ids: picked.map((x) => x.id),
        ...input,
      });
      if (r.rev !== revision || r.today !== today)
        throw Error("State changed. Cancel and preview again.");
      planned = r.days;
      fingerprint = JSON.stringify(input);
      try {
        const { limits: temporary, ...stored } = input;
        localStorage.setItem(key, JSON.stringify(stored));
      } catch {
        notice = "Preferences could not be saved on this device.";
      }
      draft = r.proposal.moves.map((x: Row) => ({ ...x, enabled: true }));
      excluded = r.proposal.excluded;
    } catch (e) {
      draft = [];
      fingerprint = "";
      error = String(e);
    } finally {
      busy = false;
    }
  }
  let selected = $derived(draft.filter((m) => m.enabled));
  function change(d: string) {
    return selected.reduce(
      (sum, m) =>
        sum +
        (m.day === d ? Number(m.minutes) : 0) -
        (find(m.id)
          ?.slots.filter((a: Row) => a.day === d && m.sources.includes(a.key))
          .reduce((a: number, b: Row) => a + Number(b.minutes), 0) ?? 0),
      0,
    );
  }
  function conflict() {
    if (!mode) return "";
    if (revision !== model.rev || data.rev !== revision)
      return "Plan changed. Cancel and preview again.";
    if (mode === "Smart" && JSON.stringify(settings()) !== fingerprint)
      return "Settings changed. Recalculate before applying.";
    if (selected.length > 500) return "Apply up to 500 moves at once.";
    const targets = new Set<string>();
    for (const m of selected) {
      if (
        !m.day ||
        m.day < today ||
        !Number.isInteger(m.minutes) ||
        m.minutes < 1 ||
        m.minutes > 1440
      )
        return "Choose today or later and 1–1440 minutes.";
      const key = m.id + "|" + m.day;
      if (
        targets.has(key) ||
        find(m.id)?.slots.some((a: Row) => a.day === m.day)
      )
        return "Destination occupied. Choose a different day.";
      targets.add(key);
      if (mode === "Smart") {
        const d = planned.find((d: Row) => d.day === m.day);
        if (
          m.parts > 1 &&
          selected
            .filter((x) => x.id === m.id)
            .reduce((n, x) => n + Number(x.minutes), 0) !==
            remaining(find(m.id))
        )
          return "Split parts must add up to the remaining estimate.";
        if (
          d &&
          d.major +
            selected.filter(
              (x) => x.day === m.day && (x.major || x.minutes >= 60),
            ).length >
            prefs.maxMajor
        )
          return "Major task limit exceeded.";
        if (!d || d.off || rest.includes(d.dow) || change(d.day) > d.budget)
          return "Check days off and available minutes. Recalculate to try again.";
      }
    }
    return "";
  }
  async function commit() {
    if (conflict() || !selected.length || busy) return;
    busy = true;
    const moves = selected.map(({ id, sources, day, minutes }) => ({
      id,
      sources,
      day,
      minutes,
    }));
    try {
      const saved = await invoke<string>("archive", { kind: "backup" });
      if (!saved) throw Error("Backup failed. No changes applied.");
      if (await send({ type: "transfer", today, moves }, revision)) {
        reset();
        notice = moves.length + " scheduled. Check Planning for the new dates.";
      } else error = model.error;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="queue">
  {#if mode}
    <div class="inline wrap">
      <h2 class="grow">{mode} preview</h2>
      <button disabled={busy} onclick={() => (mode = "")}>Cancel</button>
    </div>
    {#if mode === "Smart"}
      <fieldset disabled={busy} class="preferences">
        <legend>Smart Schedule v2</legend>
        <div class="choices">
          <label>
            Strategy<select bind:value={prefs.strategy}>
              <option value="balanced">Balanced</option>
              <option value="asap">ASAP</option>
              <option value="deadline">Deadline-driven</option>
            </select>
          </label>
          <label>
            Days incl. today<input
              type="number"
              min="1"
              max="90"
              bind:value={prefs.horizon}
            />
          </label>
          <label>
            Use capacity (%)<input
              type="number"
              min="1"
              max="100"
              bind:value={prefs.utilization}
            />
          </label>
          <label>
            Major tasks / day<input
              type="number"
              min="1"
              max="50"
              bind:value={prefs.maxMajor}
            />
          </label>
          <label>
            Reduce by (%)<input
              type="number"
              min="0"
              max="100"
              bind:value={prefs.reduction}
            />
          </label>
          <label>
            Warn after moves<input
              type="number"
              min="1"
              max="100"
              bind:value={prefs.warn}
            />
          </label>
          <label>
            Minimum part (min)<input
              type="number"
              min="1"
              max="1440"
              bind:value={prefs.minimum}
            />
          </label>
          <label>
            <input type="checkbox" bind:checked={prefs.split} /> Split if needed
          </label>
        </div>
        <small>
          {prefs.strategy === "balanced"
            ? "Prefer the lowest projected load."
            : prefs.strategy === "deadline"
              ? "Earliest deadlines first."
              : "Priority first, then earliest fit."} Reserve {100 -
            prefs.utilization}% for interruptions. Major tasks require at least
          60 minutes. Splits move together.
        </small>
        <div class="inline wrap">
          <b>Days off</b>
          {#each weekdays as day, i}<label>
              <input type="checkbox" bind:group={rest} value={i} /> Skip {day}
            </label>{/each}
        </div>
        <div class="inline wrap">
          <b>Reduced</b>
          {#each weekdays as day, i}<label>
              <input type="checkbox" bind:group={prefs.reduced} value={i} />
              {day}
            </label>{/each}
        </div>
        <small>
          Temporary limits are total minutes before buffers. Blank days stay
          free. Today is capped at the time left until your tracking day ends.
        </small>
        {#if planned.some((d) => d.capacity == null && !d.off && !rest.includes(d.dow))}
          <div class="inline wrap">
            <label>
              Fill blank days (minutes)
              <input
                type="number"
                min="0"
                max="1440"
                placeholder="Total"
                bind:value={bulkLimit}
              />
            </label>
            <button
              disabled={bulkLimit == null ||
                !Number.isInteger(bulkLimit) ||
                bulkLimit < 0 ||
                bulkLimit > 1440}
              onclick={() => {
                for (const d of planned)
                  if (
                    d.capacity == null &&
                    !d.off &&
                    !rest.includes(d.dow) &&
                    limits[d.day] == null
                  )
                    limits[d.day] = Number(bulkLimit);
                void suggest();
              }}
            >
              Fill &amp; recalculate
            </button>
          </div>
          {#if !planned.some((d) => d.budget > 0)}
            <p class="notice">
              No room yet. Enter total daily limits above existing bookings plus
              the reserve, or choose more days. For recurring limits, set
              weekday capacity in Settings.
            </p>
          {/if}
        {/if}
      </fieldset>
      <div class="loads">
        {#each planned as d}
          <div class:off={d.off || rest.includes(d.dow)}>
            <small>{weekdays[d.dow]} · {d.day}</small>
            <strong>{d.booked} → {d.booked + change(d.day)} min</strong>
            {#if d.off || rest.includes(d.dow)}Free day{:else}
              <small>Room {d.budget} min · {d.major} major booked</small>
              {#if d.capacity != null}Limit {d.capacity}{:else}
                <input
                  aria-label={"Limit " + d.day}
                  type="number"
                  placeholder="Limit"
                  min="0"
                  max="1440"
                  bind:value={limits[d.day]}
                />
              {/if}
            {/if}
          </div>
        {/each}
      </div>
      <button disabled={busy} onclick={suggest}>Recalculate</button>
    {:else}
      <div class="inline wrap">
        Select individual appointments. Unchecked dates stay unchanged.
        <input
          aria-label="Bulk destination"
          type="date"
          min={today}
          bind:value={destination}
        />
        <button
          onclick={() => {
            for (const m of selected) m.day = destination;
          }}
        >
          Set selected dates
        </button>
      </div>
    {/if}
    {#if mode === "Manual"}
      <div class="loads">
        {#each data.days.filter( (d: Row) => selected.some((m) => m.day === d.day || m.source === d.day) ) as d}
          <div>
            <small>{d.day}</small><strong>
              {d.booked} → {d.booked + change(d.day)} min
            </strong>
            {#if d.off}Day off{:else if d.capacity != null && d.booked + change(d.day) > d.capacity}Over
              capacity{/if}
          </div>
        {/each}
      </div>
      {#if selected.some((m) => m.day > shift(today, 7))}<small>
          Capacity preview covers the next seven days only.
        </small>{/if}
    {/if}
    {#each draft as m}
      {@const item = find(m.id)}
      <div class="move">
        <input
          type="checkbox"
          aria-label={"Move " + item?.title + " " + m.source}
          checked={m.enabled}
          onchange={(e) => toggle(m, e.currentTarget.checked)}
        />
        <div>
          <b dir="auto">{item?.title}</b><small>
            {item?.slots
              .filter((a: Row) => m.sources.includes(a.key))
              .map((a: Row) => a.day + " · " + a.minutes + "m")
              .join(", ") || "No appointment"}
            {item?.estimated ? " · Estimated" : ""}
            {#if m.why}
              <span class="why">
                {m.parts > 1
                  ? "Part " + m.part + "/" + m.parts + " · "
                  : ""}{m.why}
              </span>
              {#if item?.due}<span class:late={m.day > item.due}>
                  Due {item.due}{m.day > item.due ? " · Late" : ""}
                </span>{/if}
              {#if m.warning}<strong class="late">
                  · Postponed on {item?.postponements} days. Check scope.
                </strong>{/if}
            {/if}
          </small>
        </div>
        <input
          aria-label="New date"
          type="date"
          min={today}
          bind:value={m.day}
        />
        <input
          aria-label="Minutes"
          type="number"
          min="1"
          max="1440"
          bind:value={m.minutes}
        />
      </div>
    {/each}
    {#each excluded as x}<p dir="auto">
        {find(x.id)?.title} · {x.reason}
      </p>{/each}
    {#if conflict()}<p class="notice">{conflict()}</p>{/if}
    <div class="inline wrap">
      <button
        class="primary"
        disabled={!!conflict() || busy || !selected.length}
        onclick={commit}
      >
        Apply {selected.length} moves
      </button><b>
        {selected.reduce((a, m) => a + Number(m.minutes || 0), 0)} min
      </b>
    </div>
  {:else}
    <div class="inline wrap">
      <select aria-label="Unfinished project" bind:value={project}>
        <option value="">
          All projects
        </option>{#each list("project") as p}<option value={p.id}>
            {p.title}
          </option>{/each}
      </select>
      <label>From <input type="date" bind:value={from} /></label><label>
        Through <input type="date" bind:value={to} />
      </label>
      <label class="inline">
        <input type="checkbox" bind:checked={routines} /> Show routines
      </label>
      <button
        onclick={() => {
          project = from = to = "";
          routines = false;
          states = [];
          query = "";
        }}
      >
        Reset filters
      </button>
    </div>
    <div class="inline wrap">
      {#each Object.entries(names).filter(([k]) => k !== "done") as [k, label]}<button
          aria-pressed={states.includes(k)}
          class:primary={states.includes(k)}
          onclick={() =>
            (states = states.includes(k)
              ? states.filter((v) => v !== k)
              : [...states, k])}
        >
          {label}
        </button>{/each}
    </div>
    <div class="inline wrap toolbar">
      <button
        onclick={() =>
          (chosen = chosen.length
            ? []
            : filtered.filter(movable).map((x) => x.id))}
      >
        {chosen.length ? "Clear selection" : "Select all"}
      </button>
      <strong class="grow">
        {picked.length} / {filtered.length} · {duration(
          picked.reduce((n, x) => n + Number(remaining(x) || 0), 0),
        )}
      </strong>
      <label>
        Fallback (min) <input
          type="number"
          bind:value={fallback}
          min="1"
          max="1440"
        />
      </label>
      <button
        disabled={loading ||
          !picked.length ||
          !fallback ||
          fallback < 1 ||
          fallback > 1440}
        onclick={() => preview(true)}
      >
        Move dates
      </button>
      <button
        class="primary"
        disabled={loading ||
          !picked.length ||
          !fallback ||
          fallback < 1 ||
          fallback > 1440}
        onclick={() => preview(false)}
      >
        Smart schedule
      </button>
    </div>
    {#if loading}<p>Checking schedule…</p>{:else if !filtered.length}<p>
        No unfinished tasks match these filters.
      </p>{/if}
    {#each filtered as x (x.id)}
      <div class="entry">
        <input
          aria-label={"Select " + x.title}
          type="checkbox"
          disabled={!movable(x)}
          value={x.id}
          bind:group={chosen}
        />
        <div>
          <b dir="auto">{x.title}</b><small>
            {read("project:" + x.project).title || "No project"} · {x.priority ||
              "Normal"}
            {x.overdue ? " · Overdue " + x.due : ""}
            {#if x.postponements >= prefs.warn}<strong class="late">
                · Postponed on {x.postponements} days
              </strong>{/if}
          </small>
        </div>
        <div>
          {names[x.latest] || "Unreviewed"}<small>
            {x.next ? "Next " + x.next : x.reason || "No next date"}
          </small>
        </div>
        <div>
          {remaining(x)} min<small>
            {x.estimated ? "Estimated" : x.logged + " min logged"}
          </small>
        </div>
        <button onclick={() => edit("t", { ...read("t:" + x.id), id: x.id })}>
          Edit
        </button>
        <button
          disabled={model.busy}
          onclick={() => send({ type: "finish", id: x.id })}
        >
          Complete
        </button>
        <details>
          <summary>History &amp; checklist</summary>
          {#each Object.entries(x.history) as [d, k]}<p>
              {d} · {names[String(k)]}
            </p>{/each}
          {#each x.slots as a}<p>Scheduled {a.day} · {a.minutes} min</p>{/each}
          {#each read("t:" + x.id).checklist || [] as step}<p dir="auto">
              {step.done ? "✓" : "○"}
              {step.title || step.text}
            </p>{/each}
          <small>{x.logged} minutes logged · {x.slots.length} scheduled</small>
        </details>
      </div>{/each}
  {/if}
  {#if notice}<p role="status">{notice}</p>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
</section>

<style>
  .preferences {
    min-width: 0;
    border: 1px solid #8886;
    border-radius: 12px;
    display: grid;
    gap: 12px;
    padding: 16px;
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(138px, 1fr));
    gap: 12px;
  }
  .choices label {
    display: grid;
    align-content: start;
    gap: 6px;
    font-size: 0.9em;
  }
  .why {
    display: block;
    margin: 5px 0;
  }
  .late {
    color: var(--danger, #db7951);
    font-weight: 600;
  }

  .queue {
    grid-template-columns: minmax(0, 1fr);
    display: grid;
    gap: 12px;
    min-width: 0;
  }
  .queue small {
    display: block;
    margin-top: 4px;
    overflow-wrap: anywhere;
  }
  .queue input[type="number"] {
    width: 85px;
  }
  .queue input[type="date"] {
    width: 148px;
  }
  .entry,
  .move {
    display: grid;
    align-items: center;
    gap: 10px;
    padding: 14px 6px;
    border-bottom: 1px solid #8885;
    grid-template-columns: auto minmax(140px, 1fr) 150px 100px auto auto;
  }
  .entry details {
    grid-column: 2/-1;
  }
  .entry b,
  .move b {
    overflow-wrap: anywhere;
  }
  .move {
    grid-template-columns: auto minmax(140px, 1fr) auto auto;
  }
  .loads {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(125px, 1fr));
    gap: 7px;
  }
  .loads > div {
    border: 1px solid #8885;
    border-radius: 10px;
    padding: 9px;
    display: grid;
    gap: 6px;
  }
  .loads .off {
    opacity: 0.6;
  }
  .toolbar {
    padding: 10px 0;
    border-block: 1px solid #8885;
  }
  .queue {
    container-type: inline-size;
  }
  @container (max-width:720px) {
    .entry,
    .move {
      grid-template-columns: auto minmax(0, 1fr);
    }
    .entry > :nth-child(n + 3),
    .move > :nth-child(n + 3) {
      grid-column: 2;
    }
  }
</style>
