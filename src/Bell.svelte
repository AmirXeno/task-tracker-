<script lang="ts">
  import { win } from "./model.svelte";
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") void win("later");
  }}
/>
<main data-theme="Orbit">
  <small>QUESTHUD · REMINDER</small>
  <h2>Time to check your board</h2>
  <button class="primary" onclick={() => win("open")}>Open board</button>
  <button onclick={() => win("later")}>Snooze 10 min</button>
  <button onclick={() => win("dismiss")}>Dismiss</button>
</main>

<style>
  main {
    padding: 24px;
    color: #f5f4ff;
    background: #19192b;
    height: 100vh;
  }
  small {
    color: #c4b2ff;
    letter-spacing: 2px;
  }
  h2 {
    margin: 12px 0 24px;
  }
  button {
    display: inline-flex;
    font-size: 13px;
    background: #35334c;
    color: white;
    padding: 10px;
    border-radius: 8px;
  }
  button.primary {
    background: #c4b2ff;
    color: #19192b;
  }
</style>
