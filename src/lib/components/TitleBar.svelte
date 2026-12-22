<script lang="ts">
  import { onMount } from "svelte";
  import { inApp, openLink, bugReportUrl, REPO, KOFI, type Status } from "../api";
  import { review } from "../raids.svelte";
  import pkg from "../../../package.json";
  import { art } from "../art";
  import { ui, go, setLook, setPalette, setHoverPoses, type Look, type Palette, type Screen } from "../state.svelte";

  let { status }: { status: Status | null } = $props();
  const APP_VERSION = pkg.version;
  /** Set once a newer release is found on GitHub (checked from 1.0 on, when releases exist). */
  const updateAvailable = false;

  const NAV: [Screen, string][] = [["home", "Home"], ["raids", "Raids"], ["team", "Team"], ["collection", "Collection"]];
  /** Each look as a tiny preview: window, panel, button, accent. Glass ones sit over a colourful
   *  backdrop so they read as see-through. */
  const LOOKS: { look: Look; label: string; win: string; panel: string; line: string }[] = [
    { look: "glass", label: "Glass", win: "linear-gradient(135deg,#8fb4ff,#f3a6c8 60%,#8de0d4)", panel: "#ffffffb8", line: "#1b274733" },
    { look: "glass-dark", label: "Dark glass", win: "linear-gradient(135deg,#5b3d8f,#c0567e 60%,#2c7f8a)", panel: "#0d1830c4", line: "#ffffff33" },
    { look: "solid", label: "Solid", win: "#e9eef6", panel: "#fffdf8", line: "#1b274726" },
    { look: "solid-dark", label: "Solid dark", win: "#0e1526", panel: "#16233f", line: "#ffffff2e" },
  ];
  /** Accent palettes taken from the game's own screens. */
  const PALETTES: { id: Palette; label: string; note: string; btn: string; gold: string }[] = [
    { id: "sky", label: "Sky", note: "the menus", btn: "linear-gradient(180deg,#6ccfff,#3aa2ee 48%,#2a7fd4)", gold: "#e0ad4a" },
    { id: "battle", label: "Battle", note: "the battle screen", btn: "linear-gradient(180deg,#ffb35c,#f2702e 48%,#d4471c)", gold: "#e0ad4a" },
  ];
  let page = $state<"menu" | "look" | "effects" | "language">("menu");
  const PAGE_TITLE = { look: "Look", effects: "Effects", language: "Language", menu: "" };
  let aboutOpen = $state(false);
  const effectsOn = $derived([ui.hoverPoses].filter(Boolean).length);
  const fmt = (n: number) => n.toLocaleString("en-US");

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

<svelte:window onclick={() => { open = false; page = "menu"; }} onkeydown={(e) => { if (e.key === "Escape") { open = false; aboutOpen = false; page = "menu"; } }} />

<header class="bar" data-tauri-drag-region>
  <button class="home" onclick={() => go("home")}><img src={art("siero_square.jpg")} alt="" />SIERO</button>
  {#if review.info}<span class="rev" title="{review.info.label}&#10;{review.info.branch} at {review.info.commit}&#10;Data: {review.info.data}&#10;Artwork: {review.info.art}">Review</span>{/if}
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
  {#if page === "menu"}
    <h5 class="ttl">Settings</h5>
    <button class="row" onclick={() => (page = "look")}><i class="ic"><svg viewBox="0 0 24 24"><path d="M12 3a9 9 0 1 0 0 18c1.4 0 2-1 2-2s-.8-1.5-.8-2.5S14 15 15.5 15H18a3 3 0 0 0 3-3c0-5-4-9-9-9z" /><circle cx="7.5" cy="11" r="1.2" /><circle cx="10.5" cy="7.2" r="1.2" /><circle cx="15" cy="7.8" r="1.2" /></svg></i><span>Look</span><em>{LOOKS.find((l) => l.look === ui.look)?.label}</em><b>›</b></button>
    <button class="row" onclick={() => (page = "effects")}><i class="ic"><svg viewBox="0 0 24 24"><path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z" /><path d="M18.5 15.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z" /></svg></i><span>Effects</span><em>{effectsOn} on</em><b>›</b></button>
    <button class="row" onclick={() => (page = "language")}><i class="ic"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3c2.6 2.6 3.8 5.6 3.8 9s-1.2 6.4-3.8 9M12 3c-2.6 2.6-3.8 5.6-3.8 9s1.2 6.4 3.8 9" /></svg></i><span>Language</span><em>English</em><b>›</b></button>
    <button class="row" onclick={() => { aboutOpen = true; open = false; }}><i class="ic"><svg viewBox="0 0 24 24"><path d="M12 2.8 21.2 12 12 21.2 2.8 12z" /><path d="M12 10.5v5M12 7.6v.4" /></svg></i><span>About SIERO</span><em>v{APP_VERSION}</em><b>›</b></button>
    <button class="row" onclick={() => openLink(bugReportUrl({ app: APP_VERSION, pack: status?.pack_version ?? null, screen: ui.screen }))}><i class="ic"><svg viewBox="0 0 24 24"><path d="M5 21V4M5 4h11l-2 4 2 4H5" /></svg></i><span>Report a bug</span><em>GitHub</em><b>↗</b></button>
  {:else}
    <button class="back" onclick={() => (page = "menu")}>‹ <span>{PAGE_TITLE[page]}</span></button>
    {#if page === "look"}
      <div class="sw">
        {#each LOOKS as l}
          <button class:on={ui.look === l.look} onclick={() => setLook(l.look)}>
            <span class="pv" style:background={l.win}>
              <span class="pp" style:background={l.panel}><i class="pl" style:background={l.line}></i><i class="pl s" style:background={l.line}></i><i class="pb"></i><i class="pg"></i></span>
            </span>{l.label}</button>
        {/each}
      </div>
      <p class="hint">Glass looks let your desktop show through. Solid looks don't.</p>
      <span class="sub">Colours</span>
      <div class="pals">
        {#each PALETTES as p}
          <button class:on={ui.palette === p.id} onclick={() => setPalette(p.id)}>
            <span class="chip" style:background={p.btn}></span><span class="gem" style:background={p.gold}></span>
            <b>{p.label}</b><small>{p.note}</small>
          </button>
        {/each}
      </div>
    {:else if page === "language"}
      <div class="langs">
        <button class="lang on"><b>English</b><span>Interface and data</span><i>✓</i></button>
        <button class="lang" disabled title="Not supported yet"><b lang="ja">日本語</b><span>Coming later</span></button>
      </div>
    {:else}
      <label class="tg"><span><b>Character poses on hover</b><small>Showcase portraits switch to the character's other pose.</small></span>
        <input type="checkbox" checked={ui.hoverPoses} onchange={(e) => setHoverPoses(e.currentTarget.checked)} /><i></i></label>
    {/if}
  {/if}
</div>

{#if aboutOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={() => (aboutOpen = false)}>
    <div class="about card" onclick={(e) => e.stopPropagation()}>
      <button class="close" aria-label="Close" onclick={() => (aboutOpen = false)}>×</button>
      <div class="ah"><img src={art("siero_square.jpg")} alt="" /><div><b>SIERO</b><span>Version {APP_VERSION}</span></div></div>
      <p>A free, fan-made team builder for Granblue Fantasy. Not affiliated with or endorsed by Cygames. Game data adapted from gbf.wiki (CC BY-NC-SA 4.0); game art belongs to Cygames.</p>
      <div class="pack">
        <span class="eye">Data pack</span>
        {#if status?.pack_version}
          <div class="kv"><span>Version</span><b>{status.pack_version}</b></div>
          {#if review.info}<div class="kv"><span>State</span><b>{review.info.data}</b></div>{/if}
          <div class="kv"><span>Characters</span><b>{fmt(status.characters)}</b></div>
          <div class="kv"><span>Weapons</span><b>{fmt(status.weapons)}</b></div>
          <div class="kv"><span>Summons</span><b>{fmt(status.summons)}</b></div>
        {:else}
          <p class="hint">No data pack loaded (preview mode).</p>
        {/if}
      </div>
      <div class="links">
        <button onclick={() => openLink(REPO)}>GitHub</button>
        <button onclick={() => openLink(KOFI)}>Ko-fi</button>
        <button onclick={() => openLink(`${REPO}#license-and-credits`)}>Credits</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .bar { position: absolute; left: 0; right: 0; top: 0; height: 52px; display: flex; align-items: center; padding: 10px 0 0 14px; z-index: 20; }
  .home { display: flex; align-items: center; gap: 9px; font-weight: 850; letter-spacing: .26em; font-size: 12.5px; }
  .home img { width: 28px; height: 28px; border-radius: 50%; border: 2px solid #fff; }
  /* only in private review builds, which may carry candidate data */
  .rev { margin-left: 12px; padding: 3px 9px; border-radius: 999px; font-size: 10px; font-weight: 850; letter-spacing: .08em; text-transform: uppercase; color: #382919; cursor: help;
    background: linear-gradient(180deg, var(--gold-2), var(--gold)); }
  .nav { position: absolute; left: 50%; transform: translateX(-50%); display: flex; padding: 3px; border-radius: 999px; background: var(--card); border: 1px solid var(--edge-2);
    box-shadow: inset 0 1px 0 var(--hi), 0 4px 14px var(--shadow); }
  .nav button { position: relative; z-index: 1; width: 96px; padding: 7px 0; border-radius: 999px; font-weight: 700; color: var(--ink-2); transition: color .3s; }
  .nav button.on { color: var(--btn-ink); text-shadow: 0 1px 0 var(--btn-edge); }
  .pill { position: absolute; top: 3px; left: 3px; width: 96px; height: calc(100% - 6px); border-radius: 999px; background: var(--btn); box-shadow: inset 0 1px 0 #ffffff8c, 0 0 0 1px var(--btn-edge); transition: transform .5s var(--ease); }
  .right { margin-left: auto; height: 100%; display: flex; align-items: center; gap: 4px; }
  .ib { width: 32px; height: 32px; border-radius: 50%; display: grid; place-items: center; font-size: 14px; color: var(--ink-2); }
  .ib { position: relative; }
  .ib:hover, .ib.active { background: var(--card-2); color: var(--ink); }
  .dot { position: absolute; top: 5px; right: 5px; width: 8px; height: 8px; border-radius: 50%; background: #e5484d; box-shadow: 0 0 0 2px var(--overlay); }
  .search { height: 32px; display: flex; align-items: center; gap: 7px; padding: 0 8px 0 12px; margin-right: 4px; border-radius: 999px; font-size: 14px; color: var(--ink-2);
    background: var(--card); border: 1px solid var(--edge-2); box-shadow: inset 0 1px 0 var(--hi); transition: border-color .2s; }
  .search:hover { border-color: var(--gold); color: var(--ink); }
  .search span { font-size: 12px; font-weight: 650; }
  .search kbd { font: inherit; font-size: 10px; font-weight: 700; padding: 2px 6px; border-radius: 6px; background: var(--card-2); color: var(--ink-3); }
  .wc { display: flex; margin: 0 6px; }
  .wc button { width: 40px; height: 38px; position: relative; isolation: isolate; border-radius: 10px; display: grid; place-items: center; color: var(--ink-2); font-size: 13px; }
  .wc button::before { content: ""; position: absolute; inset: 4px 2px; z-index: -1; border-radius: 9px; transition: background .15s; }
  .wc button:hover { color: var(--ink); }
  .wc button:hover::before { background: color-mix(in srgb, var(--ink) 12%, transparent); }
  .wc button.x:hover { color: #fff; }
  .wc button.x:hover::before { background: #bd3024; }
  .pop { position: absolute; right: 140px; top: 54px; width: 290px; padding: 10px; z-index: 40; background: var(--overlay); opacity: 0; transform: translateY(-6px); pointer-events: none; transition: .3s;
    box-shadow: 0 20px 50px #0004, inset 0 1px 0 var(--hi); }
  .pop.on { opacity: 1; transform: none; pointer-events: auto; }
  .ttl { font-size: 11px; font-weight: 850; letter-spacing: .14em; text-transform: uppercase; color: var(--ink-3); margin: 4px 8px 6px; }
  .row { width: 100%; display: flex; align-items: center; gap: 10px; padding: 9px 8px; border-radius: 10px; text-align: left; transition: background .15s; }
  .row:hover { background: var(--card-2); }
  .row .ic { width: 28px; height: 28px; flex: none; border-radius: 50%; display: grid; place-items: center; color: var(--gold-ink);
    background: color-mix(in srgb, var(--gold) 14%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--gold) 55%, transparent); transition: background .2s; }
  :global(:root[data-style$="dark"]) .row .ic { color: var(--gold-2); }
  .row:hover .ic { background: color-mix(in srgb, var(--gold) 26%, transparent); }
  .row .ic :global(svg) { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
  .langs { display: flex; flex-direction: column; gap: 6px; padding: 0 4px 4px; }
  .lang { display: grid; grid-template-columns: 1fr auto; align-items: center; text-align: left; padding: 9px 12px; border-radius: 10px; border: 1px solid var(--edge-2); background: var(--card-2); }
  .lang b { font-weight: 800; } .lang span { grid-column: 1; font-size: 10.5px; color: var(--ink-3); font-weight: 650; }
  .lang i { grid-row: 1 / 3; grid-column: 2; font-style: normal; color: var(--gold); font-weight: 900; }
  .lang.on { border-color: var(--gold); }
  .lang:disabled { opacity: .45; cursor: not-allowed; }
  .row span { flex: 1; font-weight: 750; }
  .row em { font-style: normal; font-size: 11px; font-weight: 650; color: var(--ink-3); }
  .row b { width: 12px; text-align: center; color: var(--gold); font-size: 15px; }
  .back { display: flex; align-items: center; gap: 6px; padding: 4px 8px 10px; font-size: 16px; color: var(--gold); }
  .back span { font-size: 12px; font-weight: 850; letter-spacing: .12em; text-transform: uppercase; color: var(--ink); }
  .sw { display: grid; grid-template-columns: repeat(2, 1fr); gap: 10px; padding: 0 4px; }
  .sw button { font-weight: 700; font-size: 11px; color: var(--ink-2); text-align: center; }
  .sw .on { color: var(--ink); }
  .pv { position: relative; display: block; height: 64px; margin-bottom: 5px; border-radius: 10px; overflow: hidden; border: 2px solid var(--edge); }
  .sw .on .pv { border-color: var(--gold); box-shadow: 0 0 0 2px #e0ad4a40; }
  .pp { position: absolute; left: 10px; right: 10px; top: 10px; bottom: 10px; border-radius: 6px; backdrop-filter: blur(4px); box-shadow: 0 2px 6px #0002; }
  .pl { position: absolute; left: 8px; top: 9px; width: 55%; height: 4px; border-radius: 2px; } .pl.s { top: 18px; width: 35%; }
  .pb { position: absolute; right: 8px; bottom: 7px; width: 26px; height: 9px; border-radius: 5px; background: var(--btn); }
  .pg { position: absolute; left: 8px; bottom: 8px; width: 6px; height: 6px; transform: rotate(45deg); background: var(--gold); }
  .hint { padding: 10px 8px 4px; color: var(--ink-2); font-size: 11px; line-height: 1.4; }
  .tg { display: flex; align-items: center; gap: 12px; cursor: pointer; }
  .tg span { flex: 1; } .tg b { display: block; font-size: 11.5px; font-weight: 750; } .tg small { font-size: 10.5px; color: var(--ink-2); }
  .tg input { position: absolute; opacity: 0; pointer-events: none; }
  .tg i { position: relative; width: 34px; height: 20px; flex: none; border-radius: 99px; background: var(--card-2); border: 1px solid var(--edge); transition: background .2s; }
  .tg i::after { content: ""; position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 50%; background: #fff; box-shadow: 0 1px 3px #0004; transition: transform .25s var(--ease); }
  .tg input:checked + i { background: var(--btn); border-color: var(--btn-edge); }
  .tg input:checked + i::after { transform: translateX(14px); }
  .tg { padding: 4px 8px 8px; }
  .veil { position: absolute; inset: 0; z-index: 60; background: #0a14228c; backdrop-filter: blur(3px); display: grid; place-items: center; animation: fade .2s ease; }
  @keyframes fade { from { opacity: 0; } }
  .about { position: relative; width: 400px; padding: 22px 24px 20px; background: var(--overlay); box-shadow: 0 30px 70px #0007, inset 0 1px 0 var(--hi);
    border-color: color-mix(in srgb, var(--gold) 55%, var(--edge)); }
  .close { position: absolute; right: 12px; top: 10px; width: 28px; height: 28px; border-radius: 50%; font-size: 18px; color: var(--ink-3); }
  .close:hover { background: var(--card-2); color: var(--ink); }
  .ah { display: flex; align-items: center; gap: 12px; }
  .ah img { width: 46px; height: 46px; border-radius: 50%; border: 2px solid var(--gold-2); }
  .ah b { display: block; font-size: 18px; font-weight: 850; letter-spacing: .2em; } .ah span { color: var(--ink-3); font-weight: 650; font-size: 11px; }
  .about > p { margin-top: 14px; color: var(--ink-2); line-height: 1.5; font-size: 12px; }
  .pack { margin-top: 14px; padding: 12px 14px; border-radius: 12px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .kv { display: flex; justify-content: space-between; padding: 3px 0; font-size: 12px; } .kv span { color: var(--ink-3); font-weight: 650; } .kv b { font-weight: 750; font-variant-numeric: tabular-nums; }
  .links { display: flex; gap: 8px; margin-top: 16px; }
  .links button { padding: 7px 14px; border-radius: 999px; font-size: 12px; font-weight: 750; background: var(--card-2); border: 1px solid var(--edge-2); }
  .links button:hover { border-color: var(--gold); }
  .sub { display: block; margin: 12px 4px 6px; font-size: 9.5px; font-weight: 850; letter-spacing: .14em; text-transform: uppercase; color: var(--ink-3); }
  .pals { display: grid; grid-template-columns: repeat(2, 1fr); gap: 8px; padding: 0 4px; }
  .pals button { display: grid; grid-template-columns: auto auto 1fr; grid-template-rows: auto auto; align-items: center; column-gap: 7px; padding: 8px 10px; border-radius: 12px; text-align: left;
    background: var(--card-2); border: 1px solid var(--edge-2); transition: border-color .2s; }
  .pals button:hover { border-color: var(--gold); }
  .pals button.on { border-color: var(--gold); box-shadow: 0 0 0 2px #e0ad4a40; }
  .pals .chip { grid-row: 1 / 3; width: 26px; height: 16px; border-radius: 999px; box-shadow: inset 0 1px 0 #fff8; }
  .pals .gem { grid-row: 1 / 3; width: 8px; height: 8px; transform: rotate(45deg); border-radius: 2px; }
  .pals b { font-size: 11.5px; font-weight: 800; } .pals small { grid-column: 3; font-size: 9.5px; color: var(--ink-3); font-weight: 650; }
</style>
