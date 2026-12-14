<script lang="ts">
  import { art } from "../lib/art";
  import { ui, go } from "../lib/state.svelte";
  import { BOSSES, bossThumb } from "../lib/sample";
  import Party from "./team/Party.svelte";
  import Grid from "./team/Grid.svelte";
  import Reasoning from "./team/Reasoning.svelte";

  const TABS = ["Party", "Grid & summons", "Reasoning"];
  // The sample team is built for Tiamat Omega whichever fight is picked, until the builder lands.
  const boss = BOSSES.find((b) => b.key === "tiamat")!;
</script>

<section class="screen" class:on={ui.screen === "team"}>
  <div class="t-head">
    <span class="tmini"><img src={art(bossThumb(boss.key))} alt="" /></span>
    <div class="who"><b>{boss.name}</b><span>Lv {boss.lv} · Wind <button onclick={() => go("fights")}>Change fight</button></span></div>
    <span class="sample">Sample team</span>
    <nav class="seg">
      <span class="pill" style:transform="translateX({112 * ui.teamTab}px)"></span>
      {#each TABS as label, i}<button class:on={ui.teamTab === i} onclick={() => (ui.teamTab = i)}>{label}</button>{/each}
    </nav>
  </div>
  <Party />
  <Grid />
  <Reasoning />
</section>

<style>
  .t-head { position: absolute; left: 40px; right: 40px; top: 18px; display: flex; align-items: center; gap: 12px; }
  .tmini { width: 64px; height: 36px; border-radius: 9px; overflow: hidden; border: 2px solid var(--edge); }
  .tmini img { width: 100%; height: 100%; object-fit: cover; object-position: center 28%; display: block; transform: scale(1.18); }
  .who b { display: block; font-weight: 850; font-size: 15px; letter-spacing: -.01em; }
  .who span { color: var(--ink-2); font-weight: 600; }
  .who button { margin-left: 6px; color: var(--ink); font-weight: 650; text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }
  .sample { margin-left: 8px; padding: 3px 9px; border-radius: 999px; font-size: 10px; font-weight: 800; letter-spacing: .1em; text-transform: uppercase; color: var(--warn); border: 1px solid var(--warn); }
  .seg { margin-left: auto; position: relative; display: flex; padding: 3px; border-radius: 999px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .seg button { position: relative; z-index: 1; width: 112px; padding: 7px 0; border-radius: 999px; font-weight: 700; color: var(--ink-2); transition: color .3s; }
  .seg button.on { color: var(--btn-ink); text-shadow: 0 1px 0 #1f62ad; }
  .pill { position: absolute; top: 3px; left: 3px; width: 112px; height: calc(100% - 6px); border-radius: 999px; background: var(--btn); box-shadow: inset 0 1px 0 #ffffff8c, 0 0 0 1px var(--btn-edge); transition: transform .5s var(--ease); }
  :global(.sub) { position: absolute; left: 0; right: 0; top: 70px; bottom: 0; opacity: 0; transform: translateX(24px); pointer-events: none; transition: opacity .4s, transform .55s var(--ease); }
  :global(.sub.on) { opacity: 1; transform: none; }
  :global(.screen.on .sub.on) { pointer-events: auto; }
  :global(.sub.left) { transform: translateX(-24px); }
</style>
