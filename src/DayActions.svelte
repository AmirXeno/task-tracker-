<script lang="ts">
  import { list, send } from "./model.svelte";
  let {
    day,
    today,
    range = false,
  }: { day: string; today: string; range?: boolean } = $props();
  let start = $state(""),
    end = $state(""),
    id = $state("");
</script>

<div class="inline wrap">
  {#if range}
    <label>
      Clear time off from<input
        type="date"
        value={start || day}
        onchange={(e) => (start = e.currentTarget.value)}
      />
    </label>
    <label>
      Through<input
        type="date"
        value={end || start || day}
        onchange={(e) => (end = e.currentTarget.value)}
      />
    </label>
    <button
      disabled={(end || start || day) < (start || day)}
      onclick={() =>
        send({
          type: "clearOff",
          start: start || day,
          end: end || start || day,
        })}
    >
      Clear range
    </button>
  {:else}
    {#if list("off").some((o) => !o.removed && o.start <= day && day <= o.end)}<button
        onclick={() => send({ type: "clearOff", start: day, end: day })}
      >
        Clear time off · {day}
      </button>{/if}
    {#if day <= today}<select aria-label="Routine to add" bind:value={id}>
        <option value="">
          Choose routine
        </option>{#each list("routine").filter((r) => r.state !== "archived") as r}<option
            value={r.id}
          >
            {r.title}
          </option>{/each}
      </select>
      <button
        disabled={!id}
        onclick={() => send({ type: "occurrence", day, id })}
      >
        Add on {day}
      </button>{/if}
  {/if}
</div>
