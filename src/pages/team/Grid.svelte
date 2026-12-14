<script lang="ts">
  import { art } from "../../lib/art";
  import { blade } from "../../lib/fit";
  import { ui, toast } from "../../lib/state.svelte";
  import { MAIN_WEAPON, GRID, GRID_ADDS, SUMMON_GROUPS, weaponArt, summonArt } from "../../lib/sample";
</script>

<div class="sub" class:on={ui.teamTab === 1} class:left={ui.teamTab > 1}>
  <div class="panel gp">
    <div class="pnh"><b>Weapon grid</b><span>Omega · katana</span></div>
    <div class="gbody">
      <div class="tl wt main"><div class="fc"><div class="in">
        <img class="wf" src={art(weaponArt(MAIN_WEAPON.id))} alt="" use:blade={{ angle: 64, inset: 22 }} />
        <span class="tg">MAIN</span><b class="nm">{MAIN_WEAPON.name}<small>{MAIN_WEAPON.note}</small></b>
      </div></div></div>
      <div class="ggrid">
        {#each GRID as w}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="tl wt" class:om={w.omega} class:open={w.open} onclick={() => w.open && toast("Added Heat of the Sun to slot 9")}><div class="fc"><div class="in">
            <img class="wf" src={art(weaponArt(w.id))} alt="" use:blade={{ blob: w.blob, inset: 14 }} />
            <span class="tg" class:add={w.open}>{w.tag}</span>
            <b class="nm">{w.name}{#if w.open}<em> +6%</em>{/if}</b>
          </div></div></div>
        {/each}
      </div>
    </div>
  </div>

  <div class="panel ap">
    <div class="pnh"><b>What the grid adds</b><span>vs. cap</span></div>
    <div class="pnb">
      {#each GRID_ADDS as a}
        <div class="ad"><b class:ok={a.good}>{a.v}</b><div><b>{a.t}</b><span>{a.s}</span></div><i class:ok={a.ok} style:--v="{a.fill}%"></i></div>
      {/each}
      <div class="tip"><i>!</i><span><b>Slot 9 is open.</b> Heat of the Sun is in your collection and adds about 6% damage.</span></div>
    </div>
  </div>

  <div class="panel spn">
    <div class="pnh"><b>Summons</b><span>140% Omega aura</span></div>
    <div class="srow">
      {#each SUMMON_GROUPS as g}
        <div class="grp"><span class="eye">{g.label}</span><div>
          {#each g.items as s}
            <div class="tl sm {g.size}"><div class="fc"><div class="in">
              <img src={art(summonArt(s.id))} alt="" /><span class="shd"></span>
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
  .ggrid { display: grid; grid-template-columns: repeat(3, 182px); grid-auto-rows: 84px; gap: 10px 6px; }
  .wt { --k: 14px; }
  .wt .in { background: radial-gradient(70% 100% at 50% 55%, #ff6a3d3a, transparent 75%), linear-gradient(160deg, var(--hi), transparent 60%), var(--card-2); }
  .nm { position: absolute; left: 14px; bottom: 7px; font-size: 11px; font-weight: 850; z-index: 1; text-shadow: 0 0 6px var(--panel), 0 0 2px var(--panel); }
  .nm small { display: block; font-size: 10px; font-weight: 650; color: var(--ink-2); }
  .nm em { font-style: normal; color: var(--good); }
  .tg { position: absolute; right: 18px; top: 7px; z-index: 1; padding: 2px 7px; border-radius: 999px; font-size: 9px; font-weight: 850; letter-spacing: .04em; background: var(--btn); color: var(--btn-ink); }
  .wt.om .tg { background: var(--fire); color: #fff; }
  .tg.add { background: var(--good); color: #fff; }
  .wt.main { --k: 22px; width: 148px; height: 272px; flex: none; }
  .wt.main .nm { font-size: 14px; bottom: 12px; right: 24px; }
  .wt.main .tg { right: 26px; top: 10px; }
  .wt.open > .fc { background: var(--warn); }
  .wt.open .in { background: repeating-linear-gradient(135deg, var(--card-2) 0 7px, transparent 7px 14px), var(--panel); }
  .wt.open :global(img) { opacity: .35; filter: grayscale(.5); }
  .ap { left: 818px; right: 40px; top: 0; height: 344px; }
  .ad { display: grid; grid-template-columns: 52px 1fr; column-gap: 12px; align-items: center; padding: 7px 0; border-bottom: 1px solid var(--edge-2); }
  .ad > b { font-size: 18px; font-weight: 850; letter-spacing: -.02em; } .ad > b.ok { color: var(--good); }
  .ad div b { display: block; font-weight: 800; font-size: 12px; } .ad div span { color: var(--ink-2); font-size: 10.5px; font-weight: 550; }
  .ad > i { grid-column: 2; height: 4px; border-radius: 2px; margin-top: 5px; background: linear-gradient(90deg, #3aa2ee var(--v), var(--edge-2) var(--v)); }
  .ad > i.ok { background: linear-gradient(90deg, var(--good) var(--v), var(--edge-2) var(--v)); }
  .tip { display: flex; gap: 10px; margin-top: 10px; padding: 9px 11px; border-radius: 12px; background: var(--card-2); border: 1px solid var(--edge-2); line-height: 1.4; color: var(--ink-2); font-size: 11px; }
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
</style>
