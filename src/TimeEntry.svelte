<script lang="ts">
  import { read, send, duration, type Row } from "./model.svelte";
  let {
    entry,
    day,
    legacy = false,
  }: { entry: Row; day: string; legacy?: boolean } = $props();
  let open = $state(false),
    minutes = $state(0),
    target = $state(""),
    note = $state("");
  let amount = $derived(legacy ? entry.ms : entry.elapsed);
  function start() {
    minutes = Math.round(amount / 60000);
    target = entry.day || day;
    note = entry.note || "";
    open = true;
  }
  async function apply(op: string) {
    if (
      await send({
        type: "correct",
        key: (legacy ? "completion:" : "s:") + entry.id,
        op,
        day: target || day,
        minutes: op === "edit" ? minutes : 0,
        note,
      })
    )
      open = false;
  }
</script>

<div class="entry">
  <div class="inline wrap">
    <span class="grow" dir="auto">
      {entry.title || read("t:" + entry.task).title}
    </span>
    <small>
      {entry.removed ? "Removed" : duration(Math.round(amount / 60000))}
    </small>
    {#if entry.removed}<button onclick={() => apply("restore")}>Restore</button>
    {:else}<button onclick={start}>
        {legacy ? "Check time" : "Edit time"}
      </button>{/if}
  </div>
  {#if entry.note}<p dir="auto">{entry.note}</p>{/if}
  {#if open}
    {#if !legacy && entry.ranges?.length}<p>
        Saving replaces the entire timer with a manual entry on the chosen date.
        Its original intervals stay in history.
      </p>{/if}
    {#if legacy}<p>
        Original duration · {duration(
          Math.round((entry.originalMs ?? entry.ms) / 60000),
        )}
      </p>{/if}
    <div class="inline wrap">
      {#if !legacy}<label>
          Date<input type="date" bind:value={target} />
        </label>{/if}
      <label>
        Minutes<input
          type="number"
          min="0"
          max={legacy ? 1000000 : 1440}
          bind:value={minutes}
        />
      </label>
      <label>Note<input dir="auto" bind:value={note} /></label>
      <button onclick={() => apply("note")}>Save note only</button>
      <button
        disabled={!Number.isInteger(minutes) || minutes < 0}
        onclick={() => apply("edit")}
      >
        Save correction
      </button>
      {#if legacy}<button onclick={() => apply("accept")}>
          Accept original
        </button>{:else}<button onclick={() => apply("remove")}>
          Remove entry
        </button>{/if}
      <button onclick={() => (open = false)}>Cancel</button>
    </div>
  {/if}
</div>

<style>
  .entry {
    padding: 10px 0;
    border-bottom: 1px solid var(--p);
  }
  input {
    max-width: 160px;
  }
</style>
