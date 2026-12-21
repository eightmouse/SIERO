<script lang="ts">
  import { art } from "../lib/art";
  import { inApp } from "../lib/api";
  import { ui, go } from "../lib/state.svelte";
  import { BOSSES, bossThumb, BUILD_STATS } from "../lib/sample";
  import Party from "./team/Party.svelte";
  import Grid from "./team/Grid.svelte";
  import Reasoning from "./team/Reasoning.svelte";
  import Proven from "./team/Proven.svelte";
  import Details from "./team/Details.svelte";
  import { raidById, raidThumb, encounters, PLAN_LABEL } from "../lib/raids.svelte";
  import { builder, generate, generated, isCurrent, referenceTeam, current } from "../lib/current.svelte";
  const build = $derived(generated());
  const reference = $derived(!builder.show || ui.teamTab === 3 ? referenceTeam() : undefined);
  const details = $derived(ui.teamTab === 3 ? undefined : build?.details);
  const format = new Intl.NumberFormat("en-US", { maximumFractionDigits: 2 });

  const TABS = ["Party", "Grid & summons", "Reasoning", "Proven teams"];
  // The design preview uses the original Tiamat team.
  const boss = BOSSES.find((b) => b.key === "tiamat")!;
  let statsOpen = $state(false);
  let statsBtn = $state<HTMLButtonElement>();
  // Only the design preview can use sample numbers.
  const stats = $derived(reference?.grid_stats.map(([group, label, value, fill]) => ({ group, label, value, fill, from: "" })) ?? (builder.show ? [] : BUILD_STATS));
  const groups = $derived([...new Set((details ?? stats).map((s) => s.group))]);
  $effect(() => {
    ui.pick; ui.screen; ui.teamTab; builder.show; builder.result; reference;
    statsOpen = false;
  });
  const picked = $derived(raidById(ui.pick));
  const real = $derived((!!reference || builder.show) && picked);
  // The builder has no answer for this raid and strategy yet: a decline, a build in flight or nothing.
  const declined = $derived(isCurrent() && !!builder.decline);
  const supported = $derived(!!picked && !!encounters.profiles[picked.id]);
  const buildHere = () => picked && generate(picked.id);
</script>

<section class="screen" class:result={builder.show} class:on={ui.screen === "team"}>
  <div class="t-head">
    <div class="encounter">
      {#if real && picked}
        <span class="tmini"><img src={art(raidThumb(picked))} alt="" /></span>
        <div class="who"><b>{picked.name}</b><span>{picked.level ? `Lv ${picked.level} · ` : ""}{!picked.element || picked.element === "any" ? "Any element" : picked.element[0].toUpperCase() + picked.element.slice(1)} <button onclick={() => go("raids")}>Change raid</button></span></div>
      {:else}
        <span class="tmini"><img src={art(bossThumb(boss.key))} alt="" /></span>
        <div class="who"><b>{boss.name}</b><span>Lv {boss.lv} · Wind <button onclick={() => go("raids")}>Change raid</button></span></div>
      {/if}
      {#if (builder.result || builder.decline || inApp) && (!builder.show || ui.teamTab === 3)}
        <button class="btn" onclick={() => { builder.show = true; ui.teamTab = 0; }}>{builder.result && isCurrent() ? "Back to build" : "Back to builder"}</button>
      {:else if builder.show}
        <span class="inventory">{build?.inventory_label ?? (build ? "Wiki test inventory" : "Test inventory")}</span>
      {/if}
    </div>
    {#if details || reference || !builder.show}
      <button class="statsbtn" bind:this={statsBtn} aria-label="Details" title="Details" aria-expanded={statsOpen} class:on={statsOpen} onclick={(e) => { e.stopPropagation(); statsOpen = !statsOpen; }}>
        <span aria-hidden="true">i</span></button>
    {/if}
    <nav class="seg">
      <span class="pill" style:transform="translateX({112 * ui.teamTab}px)"></span>
      {#each TABS as label, i}<button class:on={ui.teamTab === i} onclick={() => (ui.teamTab = i)}>{label}</button>{/each}
    </nav>
  </div>
  {#if statsOpen && (details || reference || !builder.show)}
    {#snippet sources()}
      {#each groups as group}
        {@const rows = details!.filter(row => row.group === group).sort((a,b) => Number(a.value === null) - Number(b.value === null))}
        {@const shared = rows.every(row => row.condition === rows[0].condition) && rows[0].condition}
        <details class="sg"><summary>{group}</summary>
          {#each rows as row}
            <div class="st"><span class="lb">{row.label}</span>
              <b class:unavailable={row.value === null}>{row.value === null ? "not calculated" : format.format(row.value === 0 ? 0 : row.value) + (row.unit && row.unit !== "%" ? " " : "") + row.unit}</b>
              {#if row.condition && !shared}<small>Conditional · {row.condition}</small>{/if}
            </div>
          {/each}
          {#if shared}<small class="condition">Conditional · {shared}</small>{/if}
        </details>
      {/each}
    {/snippet}
    <Details rows={details ?? stats.map((s) => ({ group: s.group, label: s.label, value: s.value }))} generated={!!details}
      element={(details ? build?.element : reference?.element) ?? (real ? "" : "fire")}
      caption={details ? "Generated · " + (build?.inventory_label ?? "wiki test inventory") : real ? "Proven · pack levels, keys excluded" : "what the grid and summons add up to"}
      sources={details ? sources : undefined} />
  {/if}
  {#if builder.show && !build}
    <div class="tabpane decline" class:on={ui.teamTab !== 3}>
      <div class="panel">
        {#if builder.pending || ui.reveal}
          <h2>Building…</h2>
          <p>Evaluating {picked?.name ?? "this raid"} · {PLAN_LABEL[builder.plan]}.</p>
        {:else if declined}
          <h2>No supported recommendation</h2>
          <p>{builder.decline}</p>
          <button class="btn dark" onclick={() => go("raids")}>Review raid and strategy</button>
          <button class="btn" onclick={() => ui.teamTab = 3}>Proven teams</button>
        {:else if !encounters.loaded || supported}
          <h2>No team built yet</h2>
          <p>Nothing has been generated for <b>{picked?.name ?? "this raid"}</b>{supported ? ` with the ${PLAN_LABEL[builder.plan]} strategy` : ""}. Build to evaluate your inventory for this encounter.</p>
          <button class="btn dark" disabled={!supported} onclick={buildHere}>Build my team →</button>
          <button class="btn" onclick={() => go("raids")}>Change raid or strategy</button>
          {#if current.teams.length}<button class="btn" onclick={() => ui.teamTab = 3}>Proven teams</button>{/if}
        {:else}
          <h2>Builder not available for this raid</h2>
          <p>The builder doesn't support <b>{picked?.name ?? "this encounter"}</b> yet, so no team is generated for it.{current.teams.length ? " Recorded setups are under Proven teams." : ""}</p>
          <button class="btn dark" onclick={() => go("raids")}>Choose another raid</button>
          {#if current.teams.length}<button class="btn" onclick={() => ui.teamTab = 3}>Proven teams</button>{/if}
        {/if}
      </div>
    </div>
  {:else}
    <Party />
    <Grid />
    {#key build}<Reasoning />{/key}
  {/if}
  <Proven />
</section>

<svelte:window onclick={() => (statsOpen = false)} onkeydown={(e) => { if (e.key === "Escape" && statsOpen) { statsOpen = false; statsBtn?.focus(); } }} />

<style>
  .result.on { transition-delay: 0s; transition-duration: .28s, .4s, .28s; }
  @media (prefers-reduced-motion: reduce) {
    .result, .result.on, .result :global(.tabpane) { transition: none; }
  }
  .decline { display: grid; place-items: center; }
  .decline .panel { position: relative; max-width: 550px; padding: 32px; text-align: center; }
  .decline p { margin: 14px 0 24px; line-height: 1.6; }
  .decline .btn + .btn { margin-left: 8px; }
  .decline .btn:disabled { opacity: .55; cursor: not-allowed; transform: none; }
  /* Details has its own look: a navy, gold-trimmed button and a character-sheet window */
  .statsbtn { margin-left: auto; display: flex; align-items: center; justify-content: center; width: 34px; height: 34px; border-radius: 50%; font: bold italic 22px Georgia, serif; color: #f8ecd0;
    background: linear-gradient(180deg, #2a3d68, #16223f); border: 1px solid var(--gold); text-shadow: 0 1px 0 #0008;
    box-shadow: inset 0 1px 0 #ffffff2e, inset 0 0 0 2px #16223f, inset 0 0 0 3px #e0ad4a55, 0 4px 12px var(--shadow); transition: transform .2s, box-shadow .25s; }
  .statsbtn:hover { transform: translateY(-1px); box-shadow: inset 0 1px 0 #ffffff2e, inset 0 0 0 2px #16223f, inset 0 0 0 3px #e0ad4a99, 0 0 14px #e0ad4a66, 0 4px 12px var(--shadow); }
  .statsbtn.on { transform: translateY(1px); background: linear-gradient(180deg, #16223f, #22335a); }
  .inventory { font-weight: 700; color: var(--ink-2); }
  .encounter { display: flex; align-items: center; gap: 12px; }
  :global([data-style^="glass"]) .encounter { background: var(--panel); padding: 5px 16px 5px 6px; border-radius: 14px; margin: -5px -6px; }
  .seg { margin-left: auto; }
  .statsbtn + .seg { margin-left: 0; }
  .sg { padding: 6px 0; } .sg + .sg { border-top: 1px dashed color-mix(in srgb, var(--gold) 45%, transparent); }
  .st { display: grid; grid-template-columns: 1fr auto; column-gap: 10px; padding: 4px 0; }
  .st .lb { font-weight: 750; } .st b { font-size: 14px; font-weight: 850; font-variant-numeric: tabular-nums; color: var(--accent-text); }
  .st b.unavailable { color: var(--ink-2); font-size: 12px; font-weight: 600; }
  .condition { display: block; padding: 5px 0; color: var(--ink-2); font-size: 12px; }
  .sg summary { cursor: pointer; font-size: 13px; font-weight: 800; padding: 4px; color: var(--accent-text); }
  .sg summary:hover { background: var(--card-2); }
  .st small { grid-column: 1 / -1; font-size: 12px; color: var(--ink-2); font-weight: 600; }
  .t-head { position: absolute; left: 40px; right: 40px; top: 18px; display: flex; align-items: center; gap: 12px; }
  .tmini { width: 64px; height: 36px; border-radius: 9px; overflow: hidden; border: 2px solid var(--edge); }
  .tmini img { width: 100%; height: 100%; object-fit: cover; object-position: center 28%; display: block; transform: scale(1.18); }
  .who b { text-shadow: var(--heading-depth); display: block; font-weight: 850; font-size: 15px; letter-spacing: -.01em; }
  .who span { color: var(--ink-2); font-weight: 600; }
  .who button { margin-left: 6px; color: var(--ink); font-weight: 650; text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }
  .seg { position: relative; display: flex; padding: 3px; border-radius: 999px; background: var(--card); border: 1px solid var(--edge-2); box-shadow: inset 0 1px 0 var(--hi), 0 4px 14px var(--shadow); }
  .seg button { position: relative; z-index: 1; width: 112px; padding: 7px 0; border-radius: 999px; font-weight: 700; color: var(--ink-2); transition: color .3s; }
  .seg button.on { color: var(--btn-ink); text-shadow: 0 1px 0 var(--btn-edge); }
  .pill { position: absolute; top: 3px; left: 3px; width: 112px; height: calc(100% - 6px); border-radius: 999px; background: var(--btn); box-shadow: inset 0 1px 0 #ffffff8c, 0 0 0 1px var(--btn-edge); transition: transform .5s var(--ease); }
  :global(.tabpane) { position: absolute; left: 0; right: 0; top: 70px; bottom: 0; opacity: 0; transform: translateX(24px); pointer-events: none; transition: opacity .4s, transform .55s var(--ease); }
  :global(.tabpane.on) { opacity: 1; transform: none; }
  :global(.screen.on .tabpane.on) { pointer-events: auto; }
  :global(.tabpane.left) { transform: translateX(-24px); }
</style>
