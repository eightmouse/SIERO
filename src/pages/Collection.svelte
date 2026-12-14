<script lang="ts">
  import Search from "@lucide/svelte/icons/search";
  import ImageUp from "@lucide/svelte/icons/image-up";
  import Plus from "@lucide/svelte/icons/plus";
  import Library from "@lucide/svelte/icons/library";
  import PageHeader from "../lib/components/PageHeader.svelte";
  import Button from "../lib/components/Button.svelte";
  import ElementPicker from "../lib/components/ElementPicker.svelte";
  import EmptyState from "../lib/components/EmptyState.svelte";
  import type { Element } from "../lib/elements";

  type Kind = "characters" | "weapons" | "summons";
  const kinds: { id: Kind; label: string }[] = [
    { id: "characters", label: "Characters" },
    { id: "weapons", label: "Weapons" },
    { id: "summons", label: "Summons" },
  ];

  let kind = $state<Kind>("weapons");
  let query = $state("");
  let element = $state<Element | null>(null);
</script>

<PageHeader title="Collection" subtitle="Everything you own. SIERO only recommends what is here.">
  {#snippet actions()}
    <Button soon="v0.2"><ImageUp size={14} /> Import screenshots</Button>
    <Button variant="primary" soon="v0.2"><Plus size={14} strokeWidth={2.2} /> Add items</Button>
  {/snippet}
</PageHeader>

<div class="toolbar">
  <div class="segmented" role="tablist">
    {#each kinds as k (k.id)}
      <button role="tab" aria-selected={kind === k.id} class:on={kind === k.id} onclick={() => (kind = k.id)}>
        {k.label}
      </button>
    {/each}
  </div>

  <label class="search">
    <Search size={14} strokeWidth={2} />
    <input bind:value={query} placeholder="Search {kind}…" spellcheck="false" />
  </label>
</div>

<div class="filters">
  <ElementPicker size="sm" value={element} onchange={(e) => (element = e)} />
</div>

<div class="panel">
  <EmptyState
    icon={Library}
    title="No {kind} yet"
    text="Screenshot your in-game lists and SIERO will recognise the items, or add them by hand. Nothing ever touches the game itself."
  />
</div>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    margin-bottom: var(--sp-3);
  }

  .segmented {
    display: inline-flex;
    padding: 3px;
    border-radius: var(--r-md);
    background: var(--surface-1);
    border: 1px solid var(--border-1);
  }
  .segmented button {
    height: 28px;
    padding: 0 var(--sp-4);
    border-radius: var(--r-sm);
    font-size: var(--fs-caption);
    font-weight: 500;
    color: var(--text-2);
    transition: background var(--dur) var(--ease-out), color var(--dur) var(--ease-out);
  }
  .segmented button:hover {
    color: var(--text-1);
  }
  .segmented button.on {
    background: var(--surface-3);
    color: var(--text-1);
    box-shadow: var(--highlight);
  }

  .search {
    flex: 1;
    max-width: 320px;
    height: 36px;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: 0 var(--sp-3);
    border-radius: var(--r-md);
    background: var(--surface-1);
    border: 1px solid var(--border-1);
    color: var(--text-3);
    transition: border-color var(--dur-fast) var(--ease-out);
  }
  .search:focus-within {
    border-color: var(--accent-line);
  }
  .search input {
    flex: 1;
    background: none;
    border: 0;
    outline: none;
    font-size: var(--fs-body);
  }
  .search input::placeholder {
    color: var(--text-3);
  }

  .filters {
    margin-bottom: var(--sp-4);
  }

  .panel {
    border-radius: var(--r-lg);
    background: var(--surface-1);
    border: 1px dashed var(--border-2);
  }
</style>
