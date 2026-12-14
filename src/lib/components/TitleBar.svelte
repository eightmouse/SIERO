<script lang="ts">
  import { onMount } from "svelte";
  import { inApp } from "../api";
  import { art } from "../art";
  import { ui, go, setLook, toast, type Look, type Screen } from "../state.svelte";

  const NAV: [Screen, string][] = [["home", "Home"], ["fights", "Fights"], ["team", "Team"], ["collection", "Collection"]];
  const LOOKS: [Look, string, string][] = [
    ["glass", "Glass", "linear-gradient(135deg,#ffffffaa,#ffffff40)"],
    ["glass-dark", "Dark glass", "linear-gradient(135deg,#0a121dcc,#0a121d80)"],
    ["solid", "Solid", "#eef2f7"],
    ["solid-dark", "Solid dark", "#10171f"],
  ];

  const navIndex = $derived(Math.max(0, NAV.findIndex(([s]) => s === (ui.screen === "think" ? "team" : ui.screen))));
  let lookOpen = $state(false);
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
      unlisten = await w.onResized(async () => (maximized = await w.isMaximized()));
    })();
    return () => unlisten?.();
  });
</script>

<svelte:window onclick={() => (lookOpen = false)} />

<header class="bar" data-tauri-drag-region>
  <button class="home" onclick={() => go("home")}><img src={art("siero_square.jpg")} alt="" />SIERO</button>
  <nav class="nav">
    <span class="pill" style:transform="translateX({96 * navIndex}px)"></span>
    {#each NAV as [screen, label], i}
      <button class:on={i === navIndex} onclick={() => go(screen)}>{label}</button>
    {/each}
  </nav>
  <div class="right" data-tauri-drag-region>
    <button class="search" title="Find a fight or screen (Ctrl K)" onclick={() => (ui.searchOpen = true)}>⌕ <span>Search</span><kbd>Ctrl K</kbd></button>
    <button class="ib" title="Look" onclick={(e) => { e.stopPropagation(); lookOpen = !lookOpen; }}>◐</button>
    <button class="ib" title="Settings" onclick={() => toast("Settings are coming soon")}>⚙</button>
    {#if inApp}
      <div class="wc">
        <button onclick={async () => (await win()).minimize()} aria-label="Minimize">–</button>
        <button onclick={async () => (await win()).toggleMaximize()} aria-label={maximized ? "Restore" : "Maximize"}>{maximized ? "❐" : "▢"}</button>
        <button class="x" onclick={async () => (await win()).close()} aria-label="Close">✕</button>
      </div>
    {/if}
  </div>
</header>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="pop card" class:on={lookOpen} onclick={(e) => e.stopPropagation()}>
  <h5>Window look</h5>
  <div class="sw">
    {#each LOOKS as [look, label, swatch]}
      <button class:on={ui.look === look} onclick={() => setLook(look)}><i style:background={swatch}></i>{label}</button>
    {/each}
  </div>
  <p>Glass looks let your desktop show through. Solid looks don't.</p>
</div>

<style>
  .bar { position: absolute; left: 0; right: 0; top: 0; height: 52px; display: flex; align-items: center; padding-left: 14px; z-index: 20; }
  .home { display: flex; align-items: center; gap: 9px; font-weight: 850; letter-spacing: .26em; font-size: 12.5px; }
  .home img { width: 28px; height: 28px; border-radius: 50%; border: 2px solid #fff; }
  .nav { position: absolute; left: 50%; transform: translateX(-50%); display: flex; padding: 3px; border-radius: 999px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .nav button { position: relative; z-index: 1; width: 96px; padding: 7px 0; border-radius: 999px; font-weight: 700; color: var(--ink-2); transition: color .3s; }
  .nav button.on { color: var(--btn-ink); text-shadow: 0 1px 0 #1f62ad; }
  .pill { position: absolute; top: 3px; left: 3px; width: 96px; height: calc(100% - 6px); border-radius: 999px; background: var(--btn); box-shadow: inset 0 1px 0 #ffffff8c, 0 0 0 1px var(--btn-edge); transition: transform .5s var(--ease); }
  .right { margin-left: auto; height: 100%; display: flex; align-items: center; gap: 4px; }
  .ib { width: 32px; height: 32px; border-radius: 50%; display: grid; place-items: center; font-size: 14px; color: var(--ink-2); }
  .ib:hover { background: var(--card-2); }
  .search { height: 32px; display: flex; align-items: center; gap: 7px; padding: 0 8px 0 12px; margin-right: 4px; border-radius: 999px; font-size: 14px; color: var(--ink-2);
    background: var(--card-2); border: 1px solid var(--edge-2); transition: background .2s; }
  .search:hover { background: var(--card); color: var(--ink); }
  .search span { font-size: 12px; font-weight: 650; }
  .search kbd { font: inherit; font-size: 10px; font-weight: 700; padding: 2px 6px; border-radius: 6px; background: var(--card-2); color: var(--ink-3); }
  .wc { display: flex; height: 100%; margin-left: 6px; }
  .wc button { width: 46px; height: 100%; display: grid; place-items: center; color: var(--ink-2); font-size: 13px; }
  .wc button:hover { background: var(--card-2); color: var(--ink); }
  .wc button.x:hover { background: #c42b1c; color: #fff; }
  .pop { position: absolute; right: 150px; top: 50px; width: 300px; padding: 14px; z-index: 40; background: var(--overlay); opacity: 0; transform: translateY(-6px); pointer-events: none; transition: .3s; }
  .pop.on { opacity: 1; transform: none; pointer-events: auto; }
  .pop h5 { font-size: 12px; font-weight: 800; margin: 2px 0 8px; }
  .pop p { color: var(--ink-2); font-size: 11px; line-height: 1.4; }
  .sw { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; margin-bottom: 10px; }
  .sw button { font-weight: 650; font-size: 10.5px; color: var(--ink-2); }
  .sw i { display: block; height: 44px; border-radius: 10px; margin-bottom: 5px; border: 2px solid var(--edge); }
  .sw .on { color: var(--ink); } .sw .on i { border-color: var(--gold); }
</style>
