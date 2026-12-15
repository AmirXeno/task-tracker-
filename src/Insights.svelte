<script lang="ts">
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
  import { totals } from "./report";
  import { onDestroy } from "svelte";
  let {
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
    timer: ReturnType<typeof setTimeout>,
    status = $state("");
  let selected = $derived(day || today),
    boundary = $derived(read("prefs:general").boundary ?? 4),
    first = $derived(
      page === "Analytics" ? from || shift(today, -13) : selected,
    ),
    last = $derived(page === "Analytics" ? to || today : selected);
  let entries = $derived([
    ...list("s"),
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
  let logs = $derived(
    entries.filter(
      (e) =>
        (!filter && !category) ||
        ids.has(e.task) ||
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
    list("a").filter((a) => !a.removed || a.day < a.rescheduledOn),
  );
  let scheduled = $derived(
    filtered.filter((t) =>
      historical.some((a) => a.task === t.id && a.day === selected),
    ),
  );
  function persist(submit = false) {
    if (!loaded) return;
    clearTimeout(timer);
    const d = loaded;
    const data = $state.snapshot(review);
    if (submit) data.status = "submitted";
    return put("review:" + d, data).then((ok) => {
      if (loaded === d) {
        status = ok ? (submit ? "Submitted" : "Saved") : "Save failed";
        if (ok && submit) review.status = "submitted";
      }
    });
  }
  function changed() {
    status = "Saving…";
    clearTimeout(timer);
    timer = setTimeout(() => persist(), 350);
  }
  onDestroy(() => {
    if (status === "Saving…") void persist();
  });
  $effect(() => {
    if (loaded !== selected) {
      if (status === "Saving…") void persist();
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
  <div class="inline wrap">
    <button onclick={() => (day = shift(selected, -1))}>←</button><input
      type="date"
      aria-label="Tracking day"
      value={selected}
      onchange={(e) => (day = e.currentTarget.value)}
    /><button onclick={() => (day = shift(selected, 1))}>→</button><button
      onclick={() => (day = today)}
    >
      Today
    </button>{#if off}<small>Day off</small>{/if}
    {#if selected === today}<button onclick={() => send({ type: "baseline" })}>
        {base.plan ? "Update plan baseline" : "Start day"}
      </button>{/if}
  </div>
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
          (t) => t.project === p.id && !t.archived,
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
            </small>{:else if t.done && t.doneDay > selected}<small>
              Completed {t.doneDay}
            </small>{:else if page === "Review" && review.outcomes}<select
              aria-label={"Outcome " + t.title}
              value={review.outcomes[t.id] || ""}
              onchange={(e) => {
                review.outcomes[t.id] = e.currentTarget.value;
                changed();
              }}
            >
              <option value="">Outcome</option><option value="partial">
                Partial
              </option><option value="notDone">Not done</option><option
                value="skipped"
              >
                Skipped
              </option>
            </select>{/if}
        </article>{:else}<p>No scheduled work.</p>{/each}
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
            dir="auto"
            rows="5"
            bind:value={review.note}
            oninput={changed}></textarea>
        </label>
        <label>
          Reminder for {shift(selected, 1)}<textarea
            dir="auto"
            rows="3"
            bind:value={review.nextDayNote}
            oninput={changed}></textarea>
        </label>
        <div class="inline wrap">
          <button class="primary" onclick={() => persist(true)}>
            Finish review
          </button><button onclick={() => persist()}>Save</button><small>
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
