<script lang="ts">
  import { onMount } from "svelte";
  import { inApp, openLink, bugReportUrl, REPO, KOFI, type Status } from "../api";
  import pkg from "../../../package.json";
  import { art } from "../art";
  import { ui, go, setLook, setHoverPoses, type Look, type Screen } from "../state.svelte";

  let { status }: { status: Status | null } = $props();
  const APP_VERSION = pkg.version;
  /** Set once a newer release is found on GitHub (checked from 1.0 on, when releases exist). */
  const updateAvailable = false;

  const NAV: [Screen, string][] = [["home", "Home"], ["raids", "Raids"], ["team", "Team"], ["collection", "Collection"]];
  const LOOKS: [Look, string, string][] = [
    ["glass", "Glass", "linear-gradient(135deg,#ffffffaa,#ffffff40)"],
    ["glass-dark", "Dark glass", "linear-gradient(135deg,#0a121dcc,#0a121d80)"],
    ["solid", "Solid", "#eef2f7"],
    ["solid-dark", "Solid dark", "#10171f"],
  ];

  const navIndex = $derived(Math.max(0, NAV.findIndex(([s]) => s === (ui.screen === "think" ? "team" : ui.screen))));
  let open = $state(false);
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

<svelte:window onclick={() => (open = false)} onkeydown={(e) => { if (e.key === "Escape") open = false; }} />

<header class="bar" data-tauri-drag-region>
  <button class="home" onclick={() => go("home")}><img src={art("siero_square.jpg")} alt="" />SIERO</button>
  <nav class="nav">
    <span class="pill" style:transform="translateX({96 * navIndex}px)"></span>
    {#each NAV as [screen, label], i}
      <button class:on={i === navIndex} onclick={() => go(screen)}>{label}</button>
    {/each}
  </nav>
  <div class="right" data-tauri-drag-region>
    <button class="search" title="Find a raid or screen (Ctrl K)" onclick={() => (ui.searchOpen = true)}>⌕ <span>Search</span><kbd>Ctrl K</kbd></button>
    <button class="ib" class:active={open} title="Settings" onclick={(e) => { e.stopPropagation(); open = !open; }}>⚙{#if updateAvailable}<i class="dot"></i>{/if}</button>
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
<div class="pop card" class:on={open} onclick={(e) => e.stopPropagation()}>
  <h5>Look</h5>
  <div class="sw">
    {#each LOOKS as [look, label, swatch]}
      <button class:on={ui.look === look} onclick={() => setLook(look)}><i style:background={swatch}></i>{label}</button>
    {/each}
  </div>
  <p>Glass looks let your desktop show through. Solid looks don't.</p>

  <div class="sec">
    <h5>Effects</h5>
    <label class="tg"><span><b>Character poses on hover</b><small>Portraits switch to the character's other pose.</small></span>
      <input type="checkbox" checked={ui.hoverPoses} onchange={(e) => setHoverPoses(e.currentTarget.checked)} /><i></i></label>
  </div>

  <div class="sec">
    <h5>Data pack</h5>
    {#if status?.pack_version}
      <div class="kv"><span>Version</span><b>{status.pack_version}</b></div>
      <div class="kv"><span>Knows</span><b>{status.characters.toLocaleString("en-US")} characters · {status.weapons.toLocaleString("en-US")} weapons · {status.summons.toLocaleString("en-US")} summons</b></div>
    {:else}
      <p>No data pack loaded (preview mode).</p>
    {/if}
  </div>

  <div class="sec">
    <h5>About SIERO <small>v{APP_VERSION}</small></h5>
    <p>A free, fan-made team builder for Granblue Fantasy. Not affiliated with Cygames. Game data adapted from gbf.wiki (CC BY-NC-SA 4.0).</p>
    <div class="links">
      <button onclick={() => openLink(REPO)}>GitHub</button>
      <button onclick={() => openLink(KOFI)}>Ko-fi</button>
      <button onclick={() => openLink(`${REPO}#license-and-credits`)}>Credits</button>
    </div>
  </div>

  <button class="bug" onclick={() => openLink(bugReportUrl({ app: APP_VERSION, pack: status?.pack_version ?? null, screen: ui.screen }))}>
    <b>Report a bug</b><span>Opens a short form on GitHub. Version and system are filled in for you.</span><em>›</em>
  </button>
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
  .ib { position: relative; }
  .ib:hover, .ib.active { background: var(--card-2); color: var(--ink); }
  .dot { position: absolute; top: 5px; right: 5px; width: 8px; height: 8px; border-radius: 50%; background: #e5484d; box-shadow: 0 0 0 2px var(--overlay); }
  .search { height: 32px; display: flex; align-items: center; gap: 7px; padding: 0 8px 0 12px; margin-right: 4px; border-radius: 999px; font-size: 14px; color: var(--ink-2);
    background: var(--card-2); border: 1px solid var(--edge-2); transition: background .2s; }
  .search:hover { background: var(--card); color: var(--ink); }
  .search span { font-size: 12px; font-weight: 650; }
  .search kbd { font: inherit; font-size: 10px; font-weight: 700; padding: 2px 6px; border-radius: 6px; background: var(--card-2); color: var(--ink-3); }
  .wc { display: flex; height: 100%; margin-left: 6px; }
  .wc button { width: 46px; height: 100%; display: grid; place-items: center; color: var(--ink-2); font-size: 13px; }
  .wc button:hover { background: var(--card-2); color: var(--ink); }
  .wc button.x:hover { background: #c42b1c; color: #fff; }
  .pop { position: absolute; right: 144px; top: 50px; width: 330px; padding: 16px; z-index: 40; background: var(--overlay); opacity: 0; transform: translateY(-6px); pointer-events: none; transition: .3s; }
  .pop.on { opacity: 1; transform: none; pointer-events: auto; }
  .pop h5 { font-size: 12px; font-weight: 800; margin: 2px 0 8px; display: flex; align-items: baseline; gap: 6px; }
  .pop h5 small { font-size: 10px; font-weight: 700; color: var(--ink-3); }
  .sec { margin-top: 14px; padding-top: 12px; border-top: 1px solid var(--edge-2); }
  .kv { display: flex; justify-content: space-between; gap: 10px; font-size: 11px; padding: 2px 0; } .kv span { color: var(--ink-3); font-weight: 650; } .kv b { text-align: right; font-weight: 700; }
  .tg { display: flex; align-items: center; gap: 12px; cursor: pointer; }
  .tg span { flex: 1; } .tg b { display: block; font-size: 11.5px; font-weight: 750; } .tg small { font-size: 10.5px; color: var(--ink-2); }
  .tg input { position: absolute; opacity: 0; pointer-events: none; }
  .tg i { position: relative; width: 34px; height: 20px; flex: none; border-radius: 99px; background: var(--card-2); border: 1px solid var(--edge); transition: background .2s; }
  .tg i::after { content: ""; position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 50%; background: #fff; box-shadow: 0 1px 3px #0004; transition: transform .25s var(--ease); }
  .tg input:checked + i { background: var(--btn); border-color: var(--btn-edge); }
  .tg input:checked + i::after { transform: translateX(14px); }
  .links { display: flex; gap: 6px; margin-top: 9px; }
  .links button { padding: 5px 11px; border-radius: 999px; font-size: 11px; font-weight: 700; background: var(--card-2); border: 1px solid var(--edge-2); }
  .links button:hover { border-color: var(--gold); }
  .bug { margin-top: 14px; width: 100%; display: grid; grid-template-columns: 1fr auto; text-align: left; padding: 10px 12px; border-radius: 12px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .bug:hover { border-color: var(--gold); }
  .bug b { font-size: 12px; font-weight: 800; } .bug span { grid-column: 1; font-size: 10.5px; color: var(--ink-2); line-height: 1.35; }
  .bug em { grid-column: 2; grid-row: 1 / 3; align-self: center; font-style: normal; font-size: 20px; color: var(--gold); }
  .pop p { color: var(--ink-2); font-size: 11px; line-height: 1.4; }
  .sw { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; margin-bottom: 10px; }
  .sw button { font-weight: 650; font-size: 10.5px; color: var(--ink-2); }
  .sw i { display: block; height: 44px; border-radius: 10px; margin-bottom: 5px; border: 2px solid var(--edge); }
  .sw .on { color: var(--ink); } .sw .on i { border-color: var(--gold); }
</style>
