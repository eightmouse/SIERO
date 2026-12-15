<script lang="ts">
  // Additional weapon slots: only some raids allow them (the sample raid, Tiamat Omega, doesn't).
  const ADDITIONAL = false;
  import ElementMark from "../../lib/components/ElementMark.svelte";
  import { art } from "../../lib/art";
  import { blade } from "../../lib/fit";
  import { ui, toast } from "../../lib/state.svelte";
  import { MAIN_WEAPON, GRID, GRID_ADDS, SUMMON_GROUPS, weaponArt, summonArt } from "../../lib/sample";
</script>

<div class="tabpane" class:on={ui.teamTab === 1} class:left={ui.teamTab > 1}>
  <div class="panel gp" class:extra={ADDITIONAL}>
    <div class="pnh"><b>Weapon grid</b><span>Omega · katana</span></div>
    <div class="gbody">
      <div class="tl wt main" data-tip="weapon:{MAIN_WEAPON.id}"><div class="fc"><div class="in">
        <img class="wf" src={art(weaponArt(MAIN_WEAPON.id))} alt="" use:blade={{ angle: 64, inset: 22 }} />
        <span class="tg">MAIN</span><b class="nm">{MAIN_WEAPON.name}<small>{MAIN_WEAPON.note}</small></b>
        <span class="stars">{#each Array(MAIN_WEAPON.maxUncap) as _, k}<i class:on={k < MAIN_WEAPON.uncap}>★</i>{/each}</span>
        <span class="el"><ElementMark el={MAIN_WEAPON.element} size={18} /></span>
        <span class="sl">SL {MAIN_WEAPON.sl}</span>
      </div></div></div>
      <div class="ggrid">
        {#each GRID as w}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="tl wt" data-tip="weapon:{w.id}" class:om={w.omega} class:open={w.open} onclick={() => w.open && toast("Added Heat of the Sun to slot 9")}><div class="fc"><div class="in">
            <img class="wf" src={art(weaponArt(w.id))} alt="" use:blade={{ blob: w.blob, inset: 14 }} />
            <span class="tg" class:add={w.open}>{w.tag}</span>
            {#if !w.open && w.maxUncap}<span class="stars">{#each Array(w.maxUncap) as _, k}<i class:on={k < (w.uncap ?? 0)}>★</i>{/each}</span>
              <span class="sl">SL {w.sl}</span>{/if}
            <b class="nm">{w.name}{#if w.open}<em> +6%</em>{/if}</b>
          </div></div></div>
        {/each}
      </div>
    </div>
    <!-- Additional weapons: 3 extra slots, only in Replicard Sandbox and some raids -->
    {#if ADDITIONAL}
      <div class="addl">
        <span class="al">Additional</span>
        <div class="aslots">{#each [0, 1, 2] as k}<span class="as"><i>+</i></span>{/each}</div>
        <p>Three extra slots in this raid, for NWF, Militis, Sephira, 5★ Ultima, Draconic Provenance and similar series.</p>
      </div>
    {/if}
  </div>

  <div class="panel ap">
    <div class="pnh"><b>What the grid adds</b><span>vs. cap</span></div>
    <div class="pnb">
      {#each GRID_ADDS as a}
        <div class="ad"><b class:ok={a.good}>{a.v}</b><div><b>{a.t}</b><span>{a.s}</span></div><span class="gbar thin" class:ok={a.ok} style:--w="{a.fill}%"><i></i></span></div>
      {/each}
      <div class="tip"><i>!</i><span><b>Slot 9 is open:</b> Heat of the Sun (owned) adds about 6%.</span></div>
    </div>
  </div>

  <div class="panel spn">
    <div class="pnh"><b>Summons</b><span>140% Omega aura</span></div>
    <div class="srow">
      {#each SUMMON_GROUPS as g}
        <div class="grp"><span class="eye">{g.label}</span><div>
          {#each g.items as s}
            <div class="tl sm {g.size}" class:main={s.role === "MAIN"} data-tip="summon:{s.id}"><div class="fc"><div class="in">
              <img src={art(summonArt(s.id))} alt="" /><span class="shd"></span><span class="sheen"></span>
              <span class="sel"><ElementMark el="fire" size={g.size === "ex" ? 15 : 17} /></span>
              <span class="lab"><small>{s.role}</small><b>{s.name}</b><span>{s.note}</span></span>
            </div></div></div>
          {/each}
        </div></div>
      {/each}
    </div>
  </div>
</div>

<style>
  .gp { left: 40px; top: 0; width: 764px; height: 344px; }
  .gbody { display: flex; gap: 14px; padding: 14px 18px; }
  .gp.extra .gbody { padding: 12px 18px 10px; }
  .ggrid { display: grid; grid-template-columns: repeat(3, 182px); grid-auto-rows: 84px; gap: 10px 6px; }
  /* raids with additional weapon slots: shorter rows make room for the extra strip */
  .gp.extra .ggrid { grid-auto-rows: 74px; gap: 9px 6px; }
  .gp.extra .wt.main { height: 240px; }
  .addl { display: flex; align-items: center; gap: 12px; margin: 0 18px; padding: 6px 12px; border-radius: 10px; background: var(--card-2); box-shadow: 0 0 0 1px var(--gold); }
  .al { font-size: 9.5px; font-weight: 850; letter-spacing: .14em; text-transform: uppercase; color: var(--gold-ink); }
  :global(:root[data-style$="dark"]) .al { color: var(--gold-2); }
  .aslots { display: flex; gap: 6px; }
  .as { width: 46px; height: 22px; display: grid; place-items: center; transform: skewX(-12deg); border-radius: 4px; border: 1.5px dashed var(--edge); color: var(--ink-3); font-size: 12px; }
  .as i { transform: skewX(12deg); font-style: normal; }
  .addl p { flex: 1; font-size: 10.5px; font-weight: 600; color: var(--ink-2); line-height: 1.3; }
  .wt { --k: 14px; }
  /* the outside of each tile: a metal rim (gold on Omega and main picks), studs on the two sharp
     corners, and a fine inner line, like the game's equipment frames */
  .wt > .fc, .sm > .fc { background: linear-gradient(160deg, #ffffff, color-mix(in srgb, var(--edge) 80%, #b8b2a4) 55%, #a8a294); }
  :global(:root[data-style$="dark"]) .wt:not(.om):not(.main):not(.open) > .fc, :global(:root[data-style$="dark"]) .sm:not(.big) > .fc { background: linear-gradient(160deg, #7a88a8, #3a4868 55%, #222c44); }
  .wt.om > .fc, .wt.main > .fc, .sm.big > .fc { background: linear-gradient(160deg, #fff4cf, var(--gold-2) 30%, var(--gold) 60%, #9a6a1c); }
  .wt.open > .fc { background: var(--warn); }
  .wt:hover > .fc, .sm:hover > .fc { background: linear-gradient(160deg, #fff8e0, var(--gold-2) 40%, var(--gold)); }
  .wt .in, .sm .in { box-shadow: inset 0 0 0 1px #ffffff80, inset 0 1px 0 1px #ffffffa0; }
  .wt::before, .wt::after, .sm::before, .sm::after { content: ""; position: absolute; z-index: 2; width: 7px; height: 7px; transform: rotate(45deg); border-radius: 1.5px;
    background: linear-gradient(135deg, #fff6d8, var(--gold) 70%); box-shadow: 0 0 0 1px #9a6a1c66, 0 0 5px #e0ad4a99; pointer-events: none; }
  .wt::before, .sm::before { left: calc(var(--k) - 3px); top: -3px; }
  .wt::after, .sm::after { right: calc(var(--k) - 3px); bottom: -3px; }
  .wt.open::before, .wt.open::after { display: none; }
  .wt .in { background: radial-gradient(70% 100% at 50% 55%, #ff6a3d40, transparent 75%), var(--tile); }
  .nm { position: absolute; left: 14px; bottom: 7px; font-size: 11px; font-weight: 850; z-index: 1; text-shadow: 0 0 6px var(--panel), 0 0 2px var(--panel); }
  .nm small { display: block; font-size: 10px; font-weight: 650; color: var(--ink-2); }
  .nm em { font-style: normal; color: var(--good); }
  .tg { position: absolute; right: 18px; top: 7px; z-index: 1; padding: 2px 7px; border-radius: 999px; font-size: 9px; font-weight: 850; letter-spacing: .04em; background: var(--btn); color: var(--btn-ink); }
  .wt.om .tg { background: var(--fire); color: #fff; }
  .tg.add { background: var(--good); color: #fff; }
  /* uncap stars (top left) and skill level (bottom right), like the game's weapon tiles */
  .stars { position: absolute; left: 20px; top: 8px; z-index: 1; display: flex; gap: 1px; font-size: 10px; line-height: 1; }
  .stars i { font-style: normal; color: #00000026; text-shadow: none; }
  .stars i.on { color: #ffcf4d; text-shadow: 0 0 1px #8a5a00, 0 1px 0 #8a5a00; }
  .sl { position: absolute; right: 22px; bottom: 8px; z-index: 1; font-size: 9px; font-weight: 850; letter-spacing: .04em; padding: 1px 5px; border-radius: 4px;
    color: var(--ink-2); background: color-mix(in srgb, var(--panel) 80%, transparent); box-shadow: 0 0 0 1px var(--edge-2); }
  .wt.main .stars { left: 30px; top: 12px; font-size: 12px; }
  .wt.main .el { position: absolute; left: 30px; top: 30px; z-index: 1; }
  .wt.main .sl { right: 28px; bottom: auto; top: 36px; }
  .wt.main { --k: 22px; width: 148px; height: 272px; flex: none; }
  .wt.main .nm { font-size: 14px; bottom: 12px; right: 24px; }
  .wt.main .tg { right: 26px; top: 10px; }
  .wt.open > .fc { background: var(--warn); }
  .wt.open .in { background: repeating-linear-gradient(135deg, #e0922a26 0 7px, transparent 7px 14px), var(--tile); }
  .wt.open :global(img) { opacity: .35; filter: grayscale(.5); }
  .ap { left: 818px; right: 40px; top: 0; height: 344px; display: flex; flex-direction: column; }
  .ap > .pnb { flex: 1; min-height: 0; display: flex; flex-direction: column; padding-top: 6px; padding-bottom: 12px; }
  .ad { display: grid; grid-template-columns: 52px 1fr; column-gap: 12px; align-items: center; padding: 5px 0; border-bottom: 1px solid var(--edge-2); }
  .ad > b { font-size: 18px; font-weight: 850; letter-spacing: -.02em; } .ad > b.ok { color: var(--good); }
  .ad div b { display: block; font-weight: 800; font-size: 12px; } .ad div span { color: var(--ink-2); font-size: 10.5px; font-weight: 550; }
  .ad > .gbar { grid-column: 2; margin-top: 6px; }
  .ad > .gbar.ok > i { --fill: linear-gradient(90deg, #3fcf8e, var(--good)); }
  .tip { display: flex; align-items: center; gap: 10px; margin-top: auto; padding: 8px 11px; border-radius: 12px; background: var(--card-2); border: 1px solid var(--edge-2); line-height: 1.4; color: var(--ink-2); font-size: 11px; }
  .tip i { flex: none; width: 20px; height: 20px; border-radius: 7px; display: grid; place-items: center; font-style: normal; font-weight: 850; color: #fff; background: var(--warn); } .tip b { color: var(--ink); }
  .spn { left: 40px; right: 40px; top: 356px; height: 222px; }
  .srow { display: flex; gap: 22px; padding: 10px 18px 14px; }
  .grp > .eye { display: block; margin: 0 0 6px 4px; } .grp > div { display: flex; gap: 4px; }
  .grp + .grp { padding-left: 22px; border-left: 1px solid var(--edge-2); }
  .sm { width: 120px; height: 124px; }
  .sm.big { width: 164px; } .sm.ex { width: 104px; }
  .sm .in { background: linear-gradient(180deg, #ffe1d2, #d9603e); }
  .sm img { width: 100%; height: 100%; object-fit: cover; object-position: center 18%; transform: scale(1.25); transform-origin: center 25%; transition: transform .6s var(--ease); }
  .sm:hover img { transform: scale(1.32); }
  .shd { position: absolute; inset: 0; background: linear-gradient(180deg, transparent 42%, #0a1422d9); }
  .lab { position: absolute; left: 14px; right: 14px; bottom: 8px; color: #fff; }
  .lab small { font-size: 9px; font-weight: 850; letter-spacing: .14em; opacity: .8; }
  .lab b { display: block; font-size: 12.5px; font-weight: 850; line-height: 1.15; } .sm.big .lab b { font-size: 15px; }
  .lab span { font-size: 10px; font-weight: 600; opacity: .85; }
  .sm.ex .lab span { display: none; }
  .sm { --k: 12px; }
  /* inside the summons: the element, a glass sheen across the top, and a crown gem on the main summon */
  .sel { position: absolute; left: calc(var(--k) + 8px); top: 7px; z-index: 1; }
  .sheen { position: absolute; inset: 0; background: linear-gradient(115deg, #ffffff40 0, #ffffff10 30%, transparent 31%); pointer-events: none; }
  .sm.main .in::after { content: ""; position: absolute; right: calc(var(--k) + 8px); top: 8px; width: 12px; height: 12px; transform: rotate(45deg); border-radius: 2px;
    background: radial-gradient(circle at 35% 30%, #fff, var(--gold-2) 45%, var(--gold) 80%); box-shadow: 0 0 0 1.5px #fff8, 0 0 8px #ffd98a; }
</style>
