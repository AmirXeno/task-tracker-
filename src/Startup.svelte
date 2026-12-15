<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  let enabled = $state(false);
  let busy = $state(false);
  let error = $state("");
  async function refresh(next: boolean | null = null) {
    if (busy) return;
    busy = true;
    try {
      enabled = await invoke<boolean>("startup", {enabled: next});
      error = "";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  onMount(() => {
    void refresh();
    const check = () => void refresh();
    window.addEventListener("focus", check);
    return () => window.removeEventListener("focus", check);
  });
</script>

<div class="inline wrap">
  <button role="switch" aria-checked={enabled} disabled={busy || !!error}
    aria-label="Start with Windows" onclick={() => refresh(!enabled)}>
    <span class="track"></span>Start with Windows
  </button>
  {#if error}
    <small role="alert">{error}</small><button onclick={() => refresh()}>Retry</button>
  {:else}
    <small aria-live="polite">{busy ? "Checking…" : enabled ? "On · Opens at sign-in" : "Off"}</small>
  {/if}
</div>

<style>
  .track {display:inline-flex;align-items:center;width:34px;height:20px;border-radius:20px;background:#707480;padding:3px;box-sizing:border-box}
  .track::before {content:"";width:14px;height:14px;background:white;border-radius:50%}
  [aria-checked="true"] .track {background:#158056}
  [aria-checked="true"] .track::before {transform:translateX(14px)}
</style>
