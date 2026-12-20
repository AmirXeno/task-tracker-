<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { version } from "../package.json";

  type Release = { current: string; next: string | null; published: boolean };
  let busy = $state(false);
  let next = $state<string | null>(null);
  let message = $state("");
  let error = $state("");

  async function check(install: string | null = null) {
    if (busy) return;
    busy = true;
    next = null;
    error = "";
    message = install ? "Downloading and verifying… Keep QuestHUD open." : "Checking GitHub…";
    try {
      const result = await invoke<Release>("update", { version: install });
      if (install) {
        message = "Installed. Restarting QuestHUD…";
        return;
      }
      next = result.next;
      message = next
        ? "Save drafts, pause timers and finish breaks first. QuestHUD will back up your data and restart."
        : result.published ? "You're up to date." : "No stable release found on GitHub.";
    } catch (e) {
      message = "";
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="inline wrap">
  <strong>QuestHUD Next v{version}</strong>
  <button disabled={busy} onclick={() => check()}>Check for updates</button>
  <small aria-live="polite">{message}</small>
  {#if next}
    <button class="primary" disabled={busy} onclick={() => check(next)}>Install v{next} and restart</button>
  {/if}
  {#if error}<small role="alert">{error}</small>{/if}
</div>
