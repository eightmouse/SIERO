<script lang="ts">
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";

  import TitleBar from "./lib/components/TitleBar.svelte";
  import Rail from "./lib/components/Rail.svelte";
  import CommandPalette from "./lib/components/CommandPalette.svelte";
  import Home from "./pages/Home.svelte";
  import Collection from "./pages/Collection.svelte";
  import Build from "./pages/Build.svelte";
  import Saved from "./pages/Saved.svelte";

  import { ui } from "./lib/state.svelte";
  import { getStatus, getMaterial, type Status } from "./lib/api";

  let status = $state<Status | null>(null);

  // Theme hooks live on <html> so every token can react to them.
  $effect(() => {
    const root = document.documentElement;
    if (ui.element) root.dataset.element = ui.element;
    else delete root.dataset.element;
  });

  onMount(async () => {
    document.documentElement.dataset.material = await getMaterial().catch(() => "none");
    status = await getStatus().catch(() => null);
  });

  function onkeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      ui.paletteOpen = !ui.paletteOpen;
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="shell">
  <TitleBar />
  <div class="body">
    <Rail />
    <main>
      {#key ui.page}
        <div class="page" in:fly={{ y: 8, duration: 220, easing: cubicOut }}>
          {#if ui.page === "home"}
            <Home {status} />
          {:else if ui.page === "collection"}
            <Collection />
          {:else if ui.page === "build"}
            <Build />
          {:else if ui.page === "saved"}
            <Saved />
          {/if}
        </div>
      {/key}
    </main>
  </div>
</div>

{#if ui.paletteOpen}
  <CommandPalette />
{/if}

<style>
  .shell {
    height: 100%;
    display: flex;
    flex-direction: column;
  }

  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    margin: 0 var(--sp-2) var(--sp-2) 0;
    border-radius: var(--r-xl);
    background: rgba(255, 255, 255, 0.025);
    border: 1px solid var(--border-1);
    box-shadow: var(--highlight);
  }

  .page {
    padding: var(--sp-8) var(--sp-10) var(--sp-10);
  }
</style>
