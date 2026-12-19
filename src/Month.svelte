<script lang="ts">
  import { read, list, shift, tracking, type Row } from "./model.svelte";
  import { dow } from "./planning";
  let {
    selected,
    choose,
    plans,
    tasks,
    today,
    dueDays,
  }: {
    selected: string;
    choose: (d: string) => void;
    plans: Row[];
    tasks: Row[];
    today: string;
    dueDays: string[];
  } = $props();
  let first = $derived(selected.slice(0, 7) + "-01"),
    start = $derived(
      shift(
        first,
        -((dow(first) - (read("prefs:general").weekStart ?? 1) + 7) % 7),
      ),
    );
  let days = $derived(Array.from({ length: 42 }, (_, i) => shift(start, i)));
  let legacy = $derived(
    list("completion")
      .filter((c) => !c.task)
      .map((c) => c.day || tracking(c.at, read("prefs:general").boundary ?? 4)),
  );
  let off = $derived(list("off").filter((x) => !x.removed));
</script>

<div class="inline">
  <button onclick={() => choose(shift(first, -1))}>Previous month</button><b>
    {new Date(first + "T12:00:00").toLocaleDateString(undefined, {
      month: "long",
      year: "numeric",
    })}
  </b><button onclick={() => choose(shift(first, 32).slice(0, 7) + "-01")}>
    Next month
  </button>
</div>
<div class="month">
  {#each days.slice(0, 7) as d}<small>
      {new Date(d + "T12:00:00").toLocaleDateString(undefined, {
        weekday: "short",
      })}
    </small>{/each}
  {#each days as d}
    {@const count = plans.filter((a) => a.day === d).length}
    {@const done =
      tasks.filter((t) => t.doneDay === d).length +
      legacy.filter((x) => x === d).length}
    {@const status = read("review:" + d).status}
    <button
      class:primary={d === selected}
      class:muted={d.slice(0, 7) !== selected.slice(0, 7)}
      aria-label={d}
      aria-pressed={selected === d}
      onclick={() => choose(d)}
    >
      <b>{Number(d.slice(-2))}{d === today ? " •" : ""}</b>
      <small>{count || done ? count + " plan · " + done + " done" : ""}</small>
      <small>
        {off.some((o) => o.start <= d && o.end >= d)
          ? "Off"
          : dueDays.includes(d)
            ? "Review due"
            : status === "submitted"
              ? "Reviewed"
              : status === "skipped"
                ? "Skipped"
                : ""}
      </small>
    </button>
  {/each}
</div>

<style>
  .month {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 4px;
    margin: 12px 0;
  }
  .month button {
    display: flex;
    flex-direction: column;
    align-items: start;
    min-height: 62px;
    padding: 5px;
    white-space: normal;
  }
  .month small {
    font-size: 11px;
    color: inherit;
  }
  .muted {
    opacity: 0.55;
  }
</style>
