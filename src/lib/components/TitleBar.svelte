<script lang="ts">
  import { onMount } from "svelte";
  import Search from "@lucide/svelte/icons/search";
  import Minus from "@lucide/svelte/icons/minus";
  import Square from "@lucide/svelte/icons/square";
  import Copy from "@lucide/svelte/icons/copy";
  import X from "@lucide/svelte/icons/x";
  import { inApp } from "../api";
  import { ui } from "../state.svelte";

  let maximized = $state(false);

  async function win() {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    return getCurrentWindow();
  }

  onMount(() => {
    if (!inApp) return;
    let unlisten: (() => void) | undefined;
    (async () => {
      const w = await win();
      maximized = await w.isMaximized();
      unlisten = await w.onResized(async () => {
        maximized = await w.isMaximized();
      });
    })();
    return () => unlisten?.();
  });

  const minimize = async () => (await win()).minimize();
  const toggleMaximize = async () => (await win()).toggleMaximize();
  const close = async () => (await win()).close();
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <svg class="mark" viewBox="0 0 24 24" aria-hidden="true">
      <path d="M12 2.5c.7 4.6 2.3 6.2 6.9 6.9-4.6.7-6.2 2.3-6.9 6.9-.7-4.6-2.3-6.2-6.9-6.9 4.6-.7 6.2-2.3 6.9-6.9Z" transform="translate(0 2.6)" />
    </svg>
    <span class="name" data-tauri-drag-region>SIERO</span>
  </div>

  <button class="search" onclick={() => (ui.paletteOpen = true)} aria-label="Open command palette">
    <Search size={14} strokeWidth={2} />
    <span>Search or jump to…</span>
    <kbd>Ctrl K</kbd>
  </button>

  <div class="controls">
    {#if inApp}
      <button class="ctl" onclick={minimize} aria-label="Minimize"><Minus size={15} strokeWidth={1.5} /></button>
      <button class="ctl" onclick={toggleMaximize} aria-label={maximized ? "Restore" : "Maximize"}>
        {#if maximized}<Copy size={12} strokeWidth={1.5} />{:else}<Square size={12} strokeWidth={1.5} />{/if}
      </button>
      <button class="ctl close" onclick={close} aria-label="Close"><X size={16} strokeWidth={1.5} /></button>
    {/if}
  </div>
</header>

<style>
  .titlebar {
    height: var(--titlebar-h);
    display: grid;
    grid-template-columns: 1fr minmax(240px, 420px) 1fr;
    align-items: center;
    padding-left: var(--sp-4);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
  }
  .mark {
    width: 16px;
    height: 16px;
    fill: var(--accent);
    transition: fill var(--dur-slow) var(--ease-out);
  }
  .name {
    font-size: var(--fs-caption);
    font-weight: 600;
    letter-spacing: 0.14em;
    color: var(--text-2);
  }

  .search {
    height: 28px;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: 0 var(--sp-2) 0 var(--sp-3);
    border-radius: var(--r-sm);
    background: var(--surface-1);
    border: 1px solid var(--border-1);
    color: var(--text-3);
    font-size: var(--fs-caption);
    transition: background var(--dur-fast) var(--ease-out), border-color var(--dur-fast) var(--ease-out);
  }
  .search:hover {
    background: var(--surface-2);
    border-color: var(--border-2);
    color: var(--text-2);
  }
  .search span {
    flex: 1;
    text-align: left;
  }
  kbd {
    font-family: inherit;
    font-size: var(--fs-micro);
    color: var(--text-3);
    padding: 1px 6px;
    border-radius: var(--r-xs);
    background: var(--surface-2);
  }

  .controls {
    justify-self: end;
    display: flex;
    height: 100%;
  }
  .ctl {
    width: 46px;
    height: 100%;
    display: grid;
    place-items: center;
    color: var(--text-2);
    transition: background var(--dur-fast) var(--ease-out), color var(--dur-fast) var(--ease-out);
  }
  .ctl:hover {
    background: var(--surface-2);
    color: var(--text-1);
  }
  .ctl.close:hover {
    background: #c42b1c;
    color: white;
  }
</style>
