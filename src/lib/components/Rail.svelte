<script lang="ts">
  import House from "@lucide/svelte/icons/house";
  import Library from "@lucide/svelte/icons/library";
  import Swords from "@lucide/svelte/icons/swords";
  import Bookmark from "@lucide/svelte/icons/bookmark";
  import { ui, go, type Page } from "../state.svelte";

  const items: { page: Page; label: string; icon: typeof House }[] = [
    { page: "home", label: "Home", icon: House },
    { page: "collection", label: "Collection", icon: Library },
    { page: "build", label: "Build", icon: Swords },
    { page: "saved", label: "Saved", icon: Bookmark },
  ];
</script>

<nav class="rail" aria-label="Main">
  {#each items as item (item.page)}
    {@const Icon = item.icon}
    <button
      class="item"
      class:active={ui.page === item.page}
      onclick={() => go(item.page)}
      aria-current={ui.page === item.page ? "page" : undefined}
    >
      <span class="icon"><Icon size={19} strokeWidth={1.75} /></span>
      <span class="label">{item.label}</span>
    </button>
  {/each}
</nav>

<style>
  .rail {
    width: var(--rail-w);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--sp-1);
    padding: var(--sp-2) 0;
  }

  .item {
    width: 56px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: var(--sp-2) 0 6px;
    border-radius: var(--r-md);
    color: var(--text-3);
    transition: color var(--dur-fast) var(--ease-out), background var(--dur-fast) var(--ease-out);
  }
  .item:hover {
    color: var(--text-1);
    background: var(--surface-1);
  }

  .icon {
    width: 40px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: var(--r-full);
    transition: background var(--dur) var(--ease-out), color var(--dur) var(--ease-out);
  }
  .label {
    font-size: 10.5px;
    font-weight: 500;
    letter-spacing: 0.01em;
  }

  .item.active {
    color: var(--text-1);
  }
  .item.active:hover {
    background: none;
  }
  .item.active .icon {
    background: var(--accent-soft);
    color: var(--accent-text);
  }
</style>
