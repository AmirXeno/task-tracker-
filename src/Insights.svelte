<script lang="ts">
  import { historicalHabit } from "./planning";
  import {
    read,
    list,
    send,
    put,
    shift,
    duration,
    tracking,
    model,
    type Task,
    type Row,
  } from "./model.svelte";
  import Month from "./Month.svelte";
  import DayActions from "./DayActions.svelte";
  import { forecast } from "./planning";
  import { totals } from "./report";
  import TimeEntry from "./TimeEntry.svelte";
  import { onDestroy } from "svelte";
  let {
    dueDays,
    minute,
    reviewDay = $bindable(),
    category,
    page,
    today,
    tasks,
    plans,
    timers,
    inbox,
    filter,
    edit,
  }: {
    dueDays: string[];
    minute: number;
    reviewDay: string;
    category: string;
    page: string;
    today: string;
    tasks: Task[];
    plans: Task[];
    timers: Task[];
    inbox: Task[];
    filter: string;
    edit: (k: string, t: Row) => void;
  } = $props();
  let day = $state(""),
    from = $state(""),
    to = $state(""),
    review = $state<Row>({}),
    loaded = $state(""),
    timer: ReturnType<typeof setTimeout> | undefined,
    status = $state("");
  let selected = $derived((page === "Review" ? reviewDay : day) || today),
    boundary = $derived(read("prefs:general").boundary ?? 4),
    first = $derived(
      page === "Analytics" ? from || shift(today, -13) : selected,
    ),
    last = $derived(page === "Analytics" ? to || today : selected);
  let entries = $derived([
    ...list("s").filter((s) => !s.removed),
    ...timers,
    ...list("completion")
      .filter((c) => c.legacy && c.timeReview !== "pending")
      .map(
        (c) =>
          ({
            ...c,
            day: c.day || tracking(c.at, boundary),
            elapsed: c.ms,
          }) as Task,
      ),
  ]);
  let filtered = $derived(
      tasks.filter(
        (t) =>
          (!filter || t.project === filter) &&
          (!category || t.category === category),
      ),
    ),
    ids = $derived(new Set(filtered.map((t) => t.id)));
  let inRange = (d: string) => d >= first && d <= last;
  function matchesHistory(id: string) {
    const t = read("t:" + id);
    return (
      ids.has(id) ||
      (t.removed &&
        (!filter || t.project === filter) &&
        (!category || t.category === category))
    );
  }
  let logs = $derived(
    entries.filter(
      (e) =>
        (!filter && !category) ||
        matchesHistory(e.task) ||
        (!e.task &&
          (!filter || e.project === filter) &&
          (!category || e.category === category)),
    ),
  );
  function edge(d: string) {
    let dt = new Date(d + "T00:00:00");
    dt.setHours(boundary);
    return dt.getTime();
  }
  const fmt = (ms: number) => duration(Math.round(ms / 60000));
  let report = $derived(
    totals(logs, edge(first), edge(shift(last, 1)), first, last, Date.now()),
  );
  let planned = $derived(
      plans.filter((p) => ids.has(p.task) && inRange(p.day)),
    ),
    done = $derived([
      ...filtered.filter((t) => t.done && inRange(t.doneDay)),
      ...list("completion")
        .filter(
          (c) =>
            !c.task &&
            (!category || c.category === category) &&
            (!filter || c.project === filter) &&
            inRange(c.day || tracking(c.at, boundary)),
        )
        .map((c) => ({ ...c, legacyOnly: true }) as Task),
    ]),
    base = $derived(read("base:" + selected));
  let habits = $derived(
    filtered.filter(
      (t) =>
        t.habit &&
        inRange(t.occurrence) &&
        !t.archived &&
        !list("off").some(
          (o) => o.start <= t.occurrence && o.end >= t.occurrence && !o.removed,
        ),
    ),
  );
  let off = $derived(
    list("off").some(
      (o) => o.start <= selected && o.end >= selected && !o.removed,
    ),
  );
  let historical = $derived(
    list("a").filter(
      (a) => !a.suppressed && (!a.removed || a.day < a.rescheduledOn),
    ),
  );
  let scheduled = $derived(
    filtered.filter(
      (t) =>
        (page !== "Review" || !t.archived) &&
        (t.occurrence === selected ||
          historical.some((a) => a.task === t.id && a.day === selected)),
    ),
  );
  let expanded = $state(false),
    saving = $state(false);
  let clock = $derived(read("prefs:reviewClock"));
  const actual = (t: Row) =>
    t.legacyOnly
      ? t.ms || 0
      : logs
          .filter((l) => l.task === t.id)
          .reduce((n, l) => n + (l.elapsed || 0), 0);
  let overruns = $derived(
    done.filter((t) => t.estimate > 0 && actual(t) > t.estimate * 60000),
  );
  let categories = $derived([
    ...new Set(
      [...filtered, ...logs, ...done].map(
        (x) => x.category || read("t:" + x.task).category || "",
      ),
    ),
  ]);
  let outlook = $derived(
    forecast(
      Array.from({ length: 7 }, (_, i) => shift(today, i + 1)),
      today,
      list("routine").filter(
        (r) =>
          (!filter || r.project === filter) &&
          (!category || r.category === category),
      ),
      filtered,
      list("off"),
      plans.filter((a) => ids.has(a.task)),
      read("prefs:general"),
    ),
  );
  function choose(d: string) {
    if (page === "Review") reviewDay = d;
    else day = d;
  }
  function persist(action = "") {
    if (!loaded) return;
    clearTimeout(timer);
    timer = undefined;
    const d = loaded;
    const data = $state.snapshot(review);
    if (action) data.status = action;
    status = "Saving…";
    if (action === "draft") delete data.submittedAt;
    if (action) saving = true;
    return (
      action === "submitted" || action === "skipped"
        ? send({ type: "review", value: data })
        : put("review:" + d, data)
    ).then((ok) => {
      if (action) saving = false;
      if (loaded === d) {
        if (!timer || action) status = ok ? "Saved" : "Save failed";
        if (ok && action) review = { ...read("review:" + d) };
      }
    });
  }
  function changed() {
    status = "Saving…";
    clearTimeout(timer);
    timer = setTimeout(() => {
      void persist();
    }, 350);
  }
  onDestroy(() => {
    if (timer) void persist();
  });
  $effect(() => {
    if (loaded !== selected) {
      if (timer) void persist();
      loaded = selected;
      review = {
        day: selected,
        status: "draft",
        note: "",
        nextDayNote: "",
        outcomes: {},
        ...read("review:" + selected),
      };
      status = "";
    }
  });
</script>

{#if page === "Analytics"}
  <div class="inline wrap">
    <label>
      From<input
        type="date"
        value={first}
        onchange={(e) => (from = e.currentTarget.value)}
      />
    </label><label>
      Through<input
        type="date"
        value={last}
        onchange={(e) => (to = e.currentTarget.value)}
      />
    </label>{#each [7, 14, 30, 90] as days}<button
        onclick={() => {
          from = shift(today, 1 - days);
          to = today;
        }}
      >
        {days} days
      </button>{/each}
  </div>
{:else}
  {#if page === "Review"}
    <section class="catchup">
      <div class="inline wrap">
        <strong class="grow">
          {dueDays.length
            ? "Pending reviews · " + dueDays.length
            : "All caught up"}
        </strong>
        {#if dueDays.length && read("prefs:general").reviewEnabled !== false}
          {#if clock.snooze && clock.until > minute * 60000}<small>
              Remind at {new Date(clock.until).toLocaleTimeString([], {
                hour: "2-digit",
                minute: "2-digit",
              })}
            </small>{/if}
          <select
            aria-label="Snooze review reminders"
            onchange={(e) => {
              const minutes = Number(e.currentTarget.value);
              e.currentTarget.value = "";
              void put("prefs:reviewClock", {
                snooze: true,
                until: Date.now() + minutes * 60000,
              });
            }}
          >
            <option value="" disabled selected>Snooze reminders</option>
            {#each [15, 30, 60] as m}<option value={m}>{m} min</option>{/each}
          </select>
        {/if}
      </div>
      {#if dueDays.length}
        <div class="inline wrap dates">
          {#each dueDays.slice(0, expanded ? dueDays.length : 5) as d (d)}
            <button
              aria-pressed={selected === d}
              class:primary={selected === d}
              onclick={() => choose(d)}
            >
              {d === today ? "Today" : d}{read("review:" + d).note
                ? " · Draft"
                : ""}
            </button>
          {/each}
          {#if dueDays.length > 5}<button
              onclick={() => (expanded = !expanded)}
            >
              {expanded ? "Show less" : "Show all (" + dueDays.length + ")"}
            </button>{/if}
        </div>
      {/if}
    </section>
  {/if}
  <div class="inline wrap">
    <button onclick={() => choose(shift(selected, -1))}>←</button><input
      type="date"
      aria-label="Tracking day"
      value={selected}
      onchange={(e) => choose(e.currentTarget.value)}
    /><button onclick={() => choose(shift(selected, 1))}>→</button><button
      onclick={() => choose("")}
    >
      Today
    </button>{#if off}<small>Day off</small>{/if}
    {#if page === "Review"}<strong>{review.status}</strong><small>
        All projects
      </small>{/if}
    {#if selected === today}<button onclick={() => send({ type: "baseline" })}>
        {base.plan ? "Update plan baseline" : "Start day"}
      </button>{/if}
  </div>
  {#if read("review:" + shift(selected, -1)).nextDayNote}<p
      class="notice"
      dir="auto"
    >
      Reminder from {shift(selected, -1)} · {read(
        "review:" + shift(selected, -1),
      ).nextDayNote}
    </p>{/if}
{/if}
<div class="metrics">
  {#each [["Completed", done.length], ["Planned", duration(planned.reduce((n, a) => n + a.minutes, 0))], ["Effort", fmt(report.total)], ["Unique timed", fmt(report.unique)]] as m}<div>
      <small>{m[0]}</small>
      <h2>{m[1]}</h2>
    </div>{/each}
</div>
{#if page === "Analytics"}
  <div class="split">
    <div>
      <h2>Work history</h2>
      {#if edge(last) - edge(first) >= 366 * 86400000}<small>
          Chart shows the latest 366 days. Totals cover the full range.
        </small>{/if}
      {#each Array.from( { length: Math.min(366, Math.max(0, Math.round((edge(last) - edge(first)) / 86400000) + 1)) }, (_, i) => shift(last, -i) ).filter((d) => d >= first) as d}
        {@const result = totals(
          logs,
          edge(d),
          edge(shift(d, 1)),
          d,
          d,
          Date.now(),
        )}
        <div class="inline history">
          <small>{d}</small><progress
            max={Math.max(28800000, result.total)}
            value={result.total}
          ></progress><span>{fmt(result.total)}</span>
        </div>
      {/each}
    </div>
    <div class="inspector">
      <h3>Time breakdown</h3>
      <div class="pair">Overlapping work <b>{fmt(report.overlap)}</b></div>
      <div class="pair">Untimed logs <b>{fmt(report.manual)}</b></div>
      <div class="pair">
        Routine consistency <b>
          {habits.filter((t) => t.done).length} / {habits.length}
        </b>
      </div>
      <h3>Plan and actual</h3>

      <div class="pair">
        Estimates for completed tasks <b>
          {duration(done.reduce((sum, t) => sum + Number(t.estimate || 0), 0))}
        </b>
      </div>

      <h3>Project progress</h3>
      {#each list("project").filter((x) => !filter || filter === x.id) as p}
        {@const members = filtered.filter(
          (t) =>
            t.project === p.id && !t.archived && !historicalHabit(t, today),
        )}
        <div class="pair">
          {p.title}<span>
            {members.filter((t) => t.done).length} / {members.length}
          </span>
        </div>
        <progress
          max={members.length || 1}
          value={members.filter((t) => t.done).length}
        ></progress>
      {/each}
      <h3>Goals</h3>
      {#each list("goal") as g}<div class="pair">
          {g.title}<small>{g.achieved ? "Achieved" : "Active"}</small>
        </div>{/each}
    </div>
  </div>
  <h2>Categories · selected range</h2>
  {#each categories as cat}
    {@const scoped = logs.filter(
      (l) => (read("t:" + l.task).category || l.category || "") === cat,
    )}
    <div class="pair">
      {read("category:" + cat).title || "Uncategorized"}<span>
        {done.filter((t) => (t.category || "") === cat).length} done · {fmt(
          totals(
            scoped,
            edge(first),
            edge(shift(last, 1)),
            first,
            last,
            Date.now(),
          ).total,
        )}
      </span>
    </div>
  {/each}
  <h2>Routine outcomes · selected range</h2>
  {#each [...new Set(filtered
        .map((t) => t.routine)
        .filter(Boolean))] as routineId}
    {@const r = {
      id: routineId,
      title:
        read("routine:" + routineId).title ||
        filtered.find((t) => t.routine === routineId)?.title,
    }}
    {@const occurrences = filtered.filter(
      (t) => t.routine === r.id && inRange(t.occurrence),
    )}
    {@const missed = list("miss").filter(
      (m) => m.routine === r.id && ids.has(m.task) && inRange(m.day),
    )}
    {#if occurrences.length || missed.length}<div class="pair">
        {r.title}<span>
          {occurrences.filter((t) => t.done).length} done · {occurrences.filter(
            (t) => !t.done && !t.archived && !historicalHabit(t, today),
          ).length} open · {occurrences.filter(
            (t) => !t.done && !t.archived && historicalHabit(t, today),
          ).length} missed · {occurrences.filter((t) => !t.done && t.archived)
            .length} archived · {missed.length} consolidated
        </span>
      </div>{/if}
  {/each}
  <h2>Upcoming workload · next 7 days</h2>
  {#each outlook as l}<div class="pair">
      {l.day}{l.holiday ? " · Off" : ""}<span>
        {duration(l.booked)} booked + {duration(l.projected)} routines{l.capacity ===
        null
          ? ""
          : " / " + duration(l.capacity) + " capacity"}{l.capacity !== null &&
        l.total > l.capacity
          ? " · Over capacity"
          : ""}
      </span>
    </div>{/each}
  <h2>Over estimate · {overruns.length} completed</h2>
  {#each overruns as t}<div class="pair">
      {t.title}<b>+{fmt(actual(t) - t.estimate * 60000)}</b>
    </div>{/each}
  <h2>Completed tasks · estimated vs actual</h2>
  {#each done as t}<div class="pair">
      {t.title}<span>
        {#if t.legacyOnly}Imported · {t.timeReview === "pending"
            ? "time needs review"
            : fmt(t.ms)}{:else}{duration(t.estimate || 0)} / {fmt(
            logs
              .filter((l) => l.task === t.id)
              .reduce((n, l) => n + (l.elapsed || 0), 0),
          )}{/if}
      </span>
    </div>{/each}
{:else}
  {#if page === "Calendar"}<Month
      {selected}
      {choose}
      plans={historical.filter((a) => ids.has(a.task))}
      tasks={filtered}
      {today}
      {dueDays}
    /><DayActions day={selected} {today} />{/if}
  <div class="split">
    <div>
      <h2>Day plan</h2>
      {#if base.plan}<p>
          Original plan · {base.original.length} tasks · {done.filter(
            (t) => !base.plan.some((p: Row) => p.task === t.id),
          ).length} unplanned completions
        </p>{:else}<small>No baseline recorded</small>{/if}
      {#each scheduled as t}
        <article>
          <button class="grow taskname" onclick={() => edit("t", t)}>
            {t.title}
          </button>
          {#if t.done && t.doneDay === selected}<small>
              Completed
            </small>{:else if t.done}<small>
              Completed {t.doneDay}
            </small>{:else if page === "Review" && review.outcomes && review.status === "draft"}<select
              disabled={saving}
              aria-label={"Outcome " + t.title}
              value={review.outcomes[t.id] || ""}
              onchange={(e) => {
                review.outcomes[t.id] = e.currentTarget.value;
                changed();
              }}
            >
              <option value="">Outcome</option><option value="done">
                Done
              </option><option value="partial"> Partial </option><option
                value="notDone"
              >
                Not done
              </option><option value="skipped"> Skipped </option>
            </select>{:else if review.outcomes?.[t.id]}<small>
              {review.outcomes[t.id] === "notDone"
                ? "Not done"
                : review.outcomes[t.id]}
            </small>{/if}
        </article>{:else}<p>No scheduled work.</p>{/each}
      <h3>Time entries</h3>
      {#each list("s").filter((s) => matchesHistory(s.task) && (s.ranges?.length ? s.ranges.some(([a, b]: number[]) => a < edge(shift(selected, 1)) && b > edge(selected)) : s.day === selected)) as s (selected + s.id)}
        <TimeEntry entry={s} day={selected} />
      {:else}<small>No finished entries for this day.</small>{/each}
      {#each list("completion").filter((c) => c.legacy && (c.day || tracking(c.at, boundary)) === selected) as c (c.id)}
        <TimeEntry entry={c} day={selected} legacy />
      {/each}
      {#if page === "Review"}<h3>Inbox · optional</h3>
        {#each inbox as t}<div class="pair">
            <button onclick={() => edit("t", t)}>{t.title}</button><button
              onclick={() =>
                send({
                  type: "plan",
                  id: t.id,
                  day: shift(today, 1),
                  minutes: t.estimate || 0,
                })}
            >
              Tomorrow
            </button>
          </div>{/each}{/if}
    </div>
    <div class="inspector">
      {#if page === "Review"}
        <label>
          Daily notes<textarea
            disabled={saving}
            dir="auto"
            rows="5"
            bind:value={review.note}
            oninput={changed}></textarea>
        </label>
        <label>
          Reminder for {shift(selected, 1)}<textarea
            disabled={saving}
            dir="auto"
            rows="3"
            bind:value={review.nextDayNote}
            oninput={changed}></textarea>
        </label>
        <div class="inline wrap">
          {#if review.status === "draft"}<button
              disabled={saving || selected > today}
              class="primary"
              onclick={() => persist("submitted")}
            >
              Finish review
            </button><button
              disabled={saving || selected > today}
              onclick={() => persist("skipped")}
            >
              Skip day
            </button>
          {:else}<button disabled={saving} onclick={() => persist("draft")}>
              Reopen review
            </button>{/if}
          <button disabled={saving} onclick={() => persist()}>
            Save
          </button><small>
            {status}
          </small>
        </div>
      {:else}<h3>Review · {review.status || "Draft"}</h3>
        <p dir="auto">{review.note || "No notes"}</p>
        <h3>Next-day reminder</h3>
        <p dir="auto">{review.nextDayNote || "None"}</p>
        <h3>Completed</h3>
        {#each done as t}<p>{t.title}</p>{/each}{/if}
    </div>
  </div>
{/if}

<style>
  .catchup {
    padding: 14px 16px;
    border: 1px solid color-mix(in srgb, currentColor 16%, transparent);
    border-radius: var(--radius);
    margin-bottom: 16px;
    background: var(--p);
  }
  .dates {
    margin-top: 10px;
    max-height: 172px;
    overflow: auto;
  }
  .dates button {
    font-variant-numeric: tabular-nums;
  }
</style>
