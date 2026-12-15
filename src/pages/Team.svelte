<script lang="ts">
  import { art } from "../lib/art";
  import { ui, go } from "../lib/state.svelte";
  import { BOSSES, bossThumb, BUILD_STATS } from "../lib/sample";
  import Party from "./team/Party.svelte";
  import Grid from "./team/Grid.svelte";
  import Reasoning from "./team/Reasoning.svelte";

  const TABS = ["Party", "Grid & summons", "Reasoning"];
  // The sample team is built for Tiamat Omega whichever raid is picked, until the builder lands.
  const boss = BOSSES.find((b) => b.key === "tiamat")!;
  let statsOpen = $state(false);
  const groups = [...new Set(BUILD_STATS.map((s) => s.group))];
</script>

<section class="screen" class:on={ui.screen === "team"}>
  <div class="t-head">
    <span class="tmini"><img src={art(bossThumb(boss.key))} alt="" /></span>
    <div class="who"><b>{boss.name}</b><span>Lv {boss.lv} · Wind <button onclick={() => go("raids")}>Change raid</button></span></div>
    <button class="statsbtn" class:on={statsOpen} onclick={(e) => { e.stopPropagation(); statsOpen = !statsOpen; }}>
      <i>◆</i>Build stats</button>
    <nav class="seg">
      <span class="pill" style:transform="translateX({112 * ui.teamTab}px)"></span>
      {#each TABS as label, i}<button class:on={ui.teamTab === i} onclick={() => (ui.teamTab = i)}>{label}</button>{/each}
    </nav>
  </div>
  {#if statsOpen}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="stats card" onclick={(e) => e.stopPropagation()}>
      <div class="sh"><b>Build stats</b><span>grid and summons</span></div>
      {#each groups as g}
        <div class="sg"><span class="sgl">{g}</span>
          {#each BUILD_STATS.filter((s) => s.group === g) as s}
            <div class="st"><span class="lb">{s.label}</span><b>{s.value}</b><small>{s.from}</small><span class="gbar thin" style:--w="{s.fill}%"><i></i></span></div>
          {/each}
        </div>
      {/each}
    </div>
  {/if}
  <Party />
  <Grid />
  <Reasoning />
</section>

<svelte:window onclick={() => (statsOpen = false)} onkeydown={(e) => { if (e.key === "Escape") statsOpen = false; }} />

<style>
  .statsbtn { margin-left: auto; display: flex; align-items: center; gap: 7px; padding: 7px 14px; border-radius: 999px; font-weight: 750; font-size: 12px;
    background: var(--card); border: 1px solid color-mix(in srgb, var(--gold) 60%, var(--edge)); box-shadow: inset 0 1px 0 var(--hi); transition: border-color .2s, transform .2s; }
  .statsbtn i { font-style: normal; font-size: 10px; color: var(--gold); }
  .statsbtn:hover, .statsbtn.on { border-color: var(--gold); transform: translateY(-1px); }
  .stats { position: absolute; right: 40px; top: 64px; z-index: 30; width: 380px; padding: 14px 16px 10px; background: var(--overlay);
    box-shadow: 0 24px 60px #0005, inset 0 1px 0 var(--hi); border-color: color-mix(in srgb, var(--gold) 55%, var(--edge)); animation: pop .25s var(--ease); }
  @keyframes pop { from { opacity: 0; transform: translateY(-6px); } }
  .sh { display: flex; align-items: baseline; gap: 8px; margin-bottom: 4px; }
  .sh b { font-size: 14px; font-weight: 850; } .sh span { margin-left: auto; font-size: 10px; font-weight: 800; letter-spacing: .12em; text-transform: uppercase; color: var(--ink-3); }
  .sg { padding: 6px 0; } .sg + .sg { border-top: 1px solid var(--edge-2); }
  .sgl { display: block; font-size: 9.5px; font-weight: 850; letter-spacing: .14em; text-transform: uppercase; color: var(--gold); margin: 2px 0 4px; }
  .st { display: grid; grid-template-columns: 1fr auto; column-gap: 10px; padding: 4px 0; }
  .st .lb { font-weight: 750; } .st b { font-weight: 850; font-variant-numeric: tabular-nums; }
  .st small { grid-column: 1 / -1; font-size: 10.5px; color: var(--ink-2); font-weight: 600; }
  .st .gbar { grid-column: 1 / -1; margin-top: 4px; }
  .t-head { position: absolute; left: 40px; right: 40px; top: 18px; display: flex; align-items: center; gap: 12px; }
  .tmini { width: 64px; height: 36px; border-radius: 9px; overflow: hidden; border: 2px solid var(--edge); }
  .tmini img { width: 100%; height: 100%; object-fit: cover; object-position: center 28%; display: block; transform: scale(1.18); }
  .who b { display: block; font-weight: 850; font-size: 15px; letter-spacing: -.01em; }
  .who span { color: var(--ink-2); font-weight: 600; }
  .who button { margin-left: 6px; color: var(--ink); font-weight: 650; text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }
  .seg { position: relative; display: flex; padding: 3px; border-radius: 999px; background: var(--card); border: 1px solid var(--edge-2); box-shadow: inset 0 1px 0 var(--hi), 0 4px 14px var(--shadow); }
  .seg button { position: relative; z-index: 1; width: 112px; padding: 7px 0; border-radius: 999px; font-weight: 700; color: var(--ink-2); transition: color .3s; }
  .seg button.on { color: var(--btn-ink); text-shadow: 0 1px 0 #1f62ad; }
  .pill { position: absolute; top: 3px; left: 3px; width: 112px; height: calc(100% - 6px); border-radius: 999px; background: var(--btn); box-shadow: inset 0 1px 0 #ffffff8c, 0 0 0 1px var(--btn-edge); transition: transform .5s var(--ease); }
  :global(.tabpane) { position: absolute; left: 0; right: 0; top: 70px; bottom: 0; opacity: 0; transform: translateX(24px); pointer-events: none; transition: opacity .4s, transform .55s var(--ease); }
  :global(.tabpane.on) { opacity: 1; transform: none; }
  :global(.screen.on .tabpane.on) { pointer-events: auto; }
  :global(.tabpane.left) { transform: translateX(-24px); }
</style>
