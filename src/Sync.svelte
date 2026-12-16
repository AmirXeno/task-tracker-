<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { list, send } from "./model.svelte";
  let project = $state(""),
    publishable = $state(""),
    email = $state(""),
    password = $state(""),
    key = $state(""),
    confirmed = $state(false),
    enabled = $state(false),
    status = $state("Checking…"),
    busy = $state(false),
    reveal = $state(false);
  let conflicts = $derived(list("conflict").filter((c) => !c.resolved));
  async function run(action: string) {
    busy = true;
    try {
      const result = await invoke<string>("cloud", {
        action,
        config:
          action === "connect"
            ? {
                project: project.trim(),
                public: publishable.trim(),
                email: email.trim(),
                password,
                key: key.trim(),
              }
            : {},
      });
      if (action === "generate") {
        key = result;
        reveal = true;
        confirmed = false;
        return;
      }
      status = result;
      if (action === "status") enabled = result === "Enabled";
      if (action === "connect" || action === "disconnect") {
        enabled = action === "connect";
        key = "";
        reveal = false;
        confirmed = false;
      }
    } catch (e) {
      status = String(e);
    } finally {
      password = "";
      busy = false;
    }
  }
  onMount(() => {
    void run("status");
    const stop = listen<string>("sync-status", (e) => (status = e.payload));
    return () => {
      void stop.then((f) => f());
    };
  });
</script>

<h2>Encrypted sync · optional preview</h2>
<p aria-live="polite">{status}</p>
{#if enabled}
  <button disabled={busy} onclick={() => run("sync")}>Sync now</button>
  <button disabled={busy} onclick={() => run("disconnect")}>
    Disconnect this PC
  </button>
{:else}
  <details>
    <summary>Connect a Supabase account</summary>
    <p>
      Use a dedicated free project configured with sync/supabase.sql. Connecting
      merges this profile with the account and uploads encrypted records. Back
      up first. Losing the recovery key can make cloud data unrecoverable.
    </p>
    <fieldset disabled={busy}>
      <label>Project reference<input bind:value={project} /></label>
      <label>Publishable key<input bind:value={publishable} /></label>
      <label>Email<input type="email" bind:value={email} /></label>
      <label>
        Recovery key<input
          type={reveal ? "text" : "password"}
          autocomplete="off"
          bind:value={key}
          oninput={() => (confirmed = false)}
        />
      </label>
      <button onclick={() => run("generate")}>Generate for a new vault</button>
      <button onclick={() => (reveal = !reveal)}>
        {reveal ? "Hide" : "Show"} key
      </button>
      <label>
        Account password<input
          type="password"
          autocomplete="off"
          bind:value={password}
        />
      </label>
      <label>
        <input type="checkbox" bind:checked={confirmed} /> I checked the free plan,
        verified my backup and saved the key offline.
      </label>
      <button
        disabled={!confirmed || !password || !key}
        onclick={() => run("connect")}
      >
        Connect and sync
      </button>
    </fieldset>
  </details>
{/if}
{#each conflicts as c}
  <details>
    <summary>Review conflict · {c.key}</summary>
    <p>
      {c.source === "import" ? "Imported alternative" : "Saved alternative"}
    </p>
    <pre>{JSON.stringify(c.left, null, 2)}</pre>
    <p>
      {c.source === "import" ? "Existing record" : "Cloud version at conflict"}
    </p>
    <pre>{JSON.stringify(c.right, null, 2)}</pre>
    <button onclick={() => send({ type: "resolve", id: c.id, local: true })}>
      Restore alternative
    </button>
    <button onclick={() => send({ type: "resolve", id: c.id, local: false })}>
      Keep current record
    </button>
  </details>
{/each}

<style>
  fieldset {
    display: grid;
    gap: 12px;
    max-width: 560px;
    border: 0;
  }
  label {
    display: grid;
    gap: 5px;
  }
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  summary {
    cursor: pointer;
  }
</style>
