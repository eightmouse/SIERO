<script lang="ts">
  import { fade, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import Search from "@lucide/svelte/icons/search";
  import House from "@lucide/svelte/icons/house";
  import Library from "@lucide/svelte/icons/library";
  import Swords from "@lucide/svelte/icons/swords";
  import Bookmark from "@lucide/svelte/icons/bookmark";
  import Circle from "@lucide/svelte/icons/circle";
  import CircleDashed from "@lucide/svelte/icons/circle-dashed";
  import CornerDownLeft from "@lucide/svelte/icons/corner-down-left";
  import { ui, go, focusElement } from "../state.svelte";
  import { ELEMENTS } from "../elements";

  interface Command {
    id: string;
    label: string;
    group: string;
    icon: typeof House;
    color?: string;
    run: () => void;
  }

  const commands: Command[] = [
    { id: "go-home", label: "Home", group: "Go to", icon: House, run: () => go("home") },
    { id: "go-collection", label: "Collection", group: "Go to", icon: Library, run: () => go("collection") },
    { id: "go-build", label: "Build a team", group: "Go to", icon: Swords, run: () => go("build") },
    { id: "go-saved", label: "Saved teams", group: "Go to", icon: Bookmark, run: () => go("saved") },
    ...ELEMENTS.map((el) => ({
      id: `el-${el.id}`,
      label: `Focus ${el.label}`,
      group: "Element",
      icon: Circle,
      color: el.color,
      run: () => {
        focusElement(el.id);
        ui.paletteOpen = false;
      },
    })),
    {
      id: "el-none",
      label: "Clear element focus",
      group: "Element",
      icon: CircleDashed,
      run: () => {
        focusElement(null);
        ui.paletteOpen = false;
      },
    },
  ];

  let query = $state("");
  let selected = $state(0);
  let input: HTMLInputElement | undefined = $state();

  const results = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return commands;
    return commands.filter((c) => `${c.group} ${c.label}`.toLowerCase().includes(q));
  });

  $effect(() => {
    // Reset the highlight whenever the result list changes.
    results;
    selected = 0;
  });

  $effect(() => {
    input?.focus();
  });

  function close() {
    ui.paletteOpen = false;
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      selected = (selected + 1) % Math.max(results.length, 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      selected = (selected - 1 + results.length) % Math.max(results.length, 1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      results[selected]?.run();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" transition:fade={{ duration: 140 }} onclick={close}>
  <div
    class="palette"
    role="dialog"
    aria-label="Command palette"
    tabindex="-1"
    transition:scale={{ duration: 180, start: 0.97, easing: cubicOut }}
    onclick={(e) => e.stopPropagation()}
    {onkeydown}
  >
    <div class="field">
      <Search size={16} strokeWidth={2} />
      <input bind:this={input} bind:value={query} placeholder="Type a command or search…" spellcheck="false" />
      <kbd>Esc</kbd>
    </div>

    <ul class="list" role="listbox">
      {#each results as cmd, i (cmd.id)}
        {@const Icon = cmd.icon}
        {#if i === 0 || results[i - 1].group !== cmd.group}
          <li class="group" role="presentation">{cmd.group}</li>
        {/if}
        <li role="option" aria-selected={i === selected}>
          <button class="row" class:selected={i === selected} onmouseenter={() => (selected = i)} onclick={cmd.run}>
            <span class="ic" style:color={cmd.color}>
              <Icon size={15} strokeWidth={cmd.color ? 0 : 1.75} fill={cmd.color ? "currentColor" : "none"} />
            </span>
            <span class="lbl">{cmd.label}</span>
            {#if i === selected}<span class="enter"><CornerDownLeft size={13} /></span>{/if}
          </button>
        </li>
      {:else}
        <li class="none">Nothing matches “{query}”.</li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: var(--scrim);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 14vh;
  }

  .palette {
    width: min(560px, calc(100vw - 32px));
    border-radius: var(--r-lg);
    background: var(--overlay);
    backdrop-filter: blur(28px) saturate(140%);
    border: 1px solid var(--border-2);
    box-shadow: var(--shadow-overlay), var(--highlight);
    overflow: hidden;
    outline: none;
  }

  .field {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    padding: 0 var(--sp-4);
    height: 52px;
    color: var(--text-3);
    border-bottom: 1px solid var(--border-1);
  }
  input {
    flex: 1;
    background: none;
    border: 0;
    outline: none;
    font-size: 15px;
    color: var(--text-1);
  }
  input::placeholder {
    color: var(--text-3);
  }
  kbd {
    font-family: inherit;
    font-size: var(--fs-micro);
    padding: 1px 6px;
    border-radius: var(--r-xs);
    background: var(--surface-2);
    color: var(--text-3);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: var(--sp-2);
    max-height: 360px;
    overflow-y: auto;
  }
  .group {
    font-size: var(--fs-micro);
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-4);
    padding: var(--sp-3) var(--sp-3) var(--sp-1);
  }
  .group:first-child {
    padding-top: var(--sp-1);
  }
  .row {
    width: 100%;
    height: 36px;
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    padding: 0 var(--sp-3);
    border-radius: var(--r-sm);
    color: var(--text-2);
    text-align: left;
  }
  .row.selected {
    background: var(--surface-2);
    color: var(--text-1);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 18px;
    color: var(--text-3);
  }
  .lbl {
    flex: 1;
  }
  .enter {
    color: var(--text-3);
    display: grid;
  }
  .none {
    padding: var(--sp-6) var(--sp-3);
    text-align: center;
    color: var(--text-3);
  }
</style>
