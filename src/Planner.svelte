<script lang="ts">
  import {
    read,
    list,
    shift,
    duration,
    send,
    type Row,
    type Task,
  } from "./model.svelte";
  import { forecast, dow } from "./planning";
  let { tasks, plans, today }: { tasks: Task[]; plans: Row[]; today: string } =
    $props();
  let offset = $state(0),
    search = $state(""),
    only = $state(false);
  let prefs = $derived(read("prefs:general")),
    first = $derived(
      shift(
        today,
        7 * offset - ((dow(today) - (prefs.weekStart ?? 1) + 7) % 7),
      ),
    );
  let days = $derived(Array.from({ length: 7 }, (_, i) => shift(first, i)));
  let loads = $derived(
    forecast(days, today, list("routine"), tasks, list("off"), plans, prefs),
  );
  let cells = $derived(new Map(plans.map((a) => [a.day + ":" + a.task, a])));
  function belongs(t: Task, group: string, id: string) {
    let project = read("project:" + t.project);
    return (
      t[group] === id ||
      (group === "goal" && project.goal === id) ||
      (group === "period" &&
        (project.period === id ||
          read("goal:" + (project.goal || t.goal)).period === id))
    );
  }
</script>

<h2>Weekly plan</h2>
<div class="inline wrap">
  <button onclick={() => offset--}>Previous week</button><button
    onclick={() => (offset = 0)}
  >
    This week
  </button><button onclick={() => offset++}>Next week</button><b>
    {first} – {days[6]}
  </b>
</div>
<p>
  Enter minutes to allocate work. Clear a cell to remove it. Totals include
  upcoming routines.
</p>
<div class="inline wrap">
  <input type="search" placeholder="Find task" bind:value={search} /><label>
    <input type="checkbox" bind:checked={only} />Scheduled only
  </label>
</div>
<div class="matrix">
  <table>
    <thead>
      <tr>
        <th>Task</th>{#each loads as l}<th
            class:over={l.capacity !== null && l.total > l.capacity}
            title={l.extra.map((r) => r.title).join(", ")}
          >
            {new Date(l.day + "T12:00:00").toLocaleDateString(undefined, {
              weekday: "short",
              day: "numeric",
            })}<br />{duration(l.total)}{l.capacity === null
              ? ""
              : " / " + duration(l.capacity)}
            <small>
              {l.holiday
                ? "Time off"
                : l.projected
                  ? "incl. " + duration(l.projected) + " routine"
                  : ""}
            </small>
          </th>{/each}
      </tr>
    </thead>
    <tbody>
      {#each tasks.filter((t) => !t.archived && !t.done && t.title
            .toLowerCase()
            .includes(search.toLowerCase()) && (!only || days.some( (d) => cells.has(d + ":" + t.id) ))) as t (t.id)}
        <tr>
          <td dir="auto">{t.title}</td>{#each days as d (d)}{@const a =
              cells.get(d + ":" + t.id)}
            <td>
              <input
                aria-label={t.title + " " + d + " minutes"}
                type="number"
                min="0"
                max="1440"
                placeholder="–"
                value={a?.minutes ?? ""}
                disabled={a?.routine === true}
                onchange={async (e) => {
                  const el = e.currentTarget;
                  const minutes = Number(el.value);
                  if (
                    !el.checkValidity() ||
                    !Number.isInteger(minutes) ||
                    (!minutes && !a) ||
                    !(await send({
                      type: "allocate",
                      id: t.id,
                      day: d,
                      minutes,
                    }))
                  )
                    el.value = String(a?.minutes ?? "");
                }}
              />
            </td>{/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
<details>
  <summary>Planning progress</summary>
  {#each ["period", "goal", "project", "milestone"] as group}{#each list(group).filter((x) => !x.archived) as x}
      {@const members = tasks.filter(
        (t) => !t.archived && belongs(t, group, x.id),
      )}
      <div class="pair">
        {group} · {x.title}<span>
          {members.filter((t) => t.done).length}/{members.length} done · {duration(
            members
              .filter((t) => !t.done)
              .reduce((n, t) => n + (t.estimate || 0), 0),
          )} remaining estimate
        </span>
      </div>
    {/each}{/each}
</details>

<style>
  .matrix {
    overflow: auto;
    max-height: 52vh;
  }
  table {
    width: 100%;
    font-size: 12px;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--p);
    z-index: 1;
  }
  th,
  td {
    padding: 4px;
  }
  td:first-child {
    min-width: 130px;
  }
  td input {
    width: 100%;
    min-width: 65px;
  }
  small {
    display: block;
  }
  .over {
    color: #e48454;
  }
</style>
