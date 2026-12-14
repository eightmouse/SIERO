<script lang="ts">
  import { art } from "../lib/art";
  import { ui, go } from "../lib/state.svelte";
  import { TIERS, BOSSES, BOSS_ART, BEATS, READY_TEXT, bossThumb, type El } from "../lib/sample";

  const FILTERS: [string, string][] = [["all", "All"], ["fire", "Fire"], ["water", "Water"], ["earth", "Earth"], ["wind", "Wind"], ["light", "Light"], ["dark", "Dark"], ["ready", "Ready for me"]];
  let filter = $state("all");
  const boss = $derived(BOSSES.find((b) => b.key === ui.pick) ?? BOSSES[0]);
  const wide = $derived(BOSS_ART[boss.key]);
  const shown = (el: El, ready: string) => filter === "all" || filter === el || (filter === "ready" && ready === "g");
  const elName = (el: El) => (el === "none" ? "No element" : el[0].toUpperCase() + el.slice(1));
</script>

<section class="screen" class:on={ui.screen === "fights"}>
  <div class="f-head">
    <div><h2>Pick a fight</h2><p>Higher up means harder. The dot shows how ready your collection is.</p></div>
    <div class="chips">
      {#each FILTERS as [key, label]}
        <button class="chip" class:on={filter === key} onclick={() => (filter = key)}>
          {#if key === "ready"}<span class="rd g"></span>{:else if key !== "all"}<i style:background="var(--{key})"></i>{/if}{label}
        </button>
      {/each}
    </div>
  </div>

  <div class="panel tierpanel">
    <div class="pnh"><b>Raids by difficulty</b><span>harder at the top</span></div>
    <div class="tiers">
      {#each TIERS as tier}
        <div class="tier">
          <div class="alt"><b>{tier.lv}</b><span>{tier.name}</span></div>
          <div class="bosses">
            {#each tier.bosses as b}
              <button class="bs" class:sel={b.key === ui.pick} class:off={!shown(b.el, b.ready)} style:--c="var(--{b.el === 'none' ? 'ink-3' : b.el})" onclick={() => (ui.pick = b.key)}>
                <span class="th"><img src={art(bossThumb(b.key))} alt="" /></span>
                <span class="nm"><span class="rd {b.ready}"></span>{b.name}</span>
              </button>
            {/each}
          </div>
        </div>
      {/each}
    </div>
    <div class="legend"><span><span class="rd g"></span>You can clear this well</span><span><span class="rd a"></span>Workable, a few gaps</span><span><span class="rd x"></span>Not yet</span></div>
  </div>

  <aside class="dossier panel">
    <div class="dart">
      {#key boss.key}
        {#if wide}<img class="wide" src={art(wide)} alt="" />{:else}<img class="thumb" src={art(bossThumb(boss.key))} alt="" />{/if}
      {/key}
    </div>
    <div class="dbody">
      <h3>{boss.name}</h3>
      <div class="dmeta">
        <span class="tag">{#if boss.el !== "none"}<i style:background="var(--{boss.el})"></i>{/if}{elName(boss.el)}</span>
        <span class="tag">Lv {boss.lv}</span><span class="tag">Raid</span>
      </div>
      <div class="ready"><b><span class="rd {boss.ready}"></span>{READY_TEXT[boss.ready][0]}</b><p>{READY_TEXT[boss.ready][1]}</p></div>
      <div class="dline"><span>Best element for you</span><b>{BEATS[boss.el]}</b></div>
      <div class="dline"><span>Last team built</span><b>{boss.key === "tiamat" ? "2 days ago" : "never"}</b></div>
      <button class="btn dark big" onclick={() => go("think")}>Build my team →</button>
    </div>
  </aside>
</section>

<style>
  .f-head { position: absolute; left: 40px; right: 40px; top: 20px; display: flex; align-items: flex-end; }
  .f-head h2 { font-size: 30px; font-weight: 850; letter-spacing: -.03em; }
  .f-head p { color: var(--ink-2); margin-top: 3px; font-weight: 550; }
  .chips { margin-left: auto; display: flex; gap: 6px; }
  .chip { display: flex; align-items: center; gap: 6px; padding: 7px 12px; border-radius: 999px; font-weight: 700; background: var(--card-2); border: 1px solid var(--edge-2); color: var(--ink-2); transition: .25s; }
  .chip i { width: 8px; height: 8px; border-radius: 50%; }
  .chip.on { background: var(--btn); color: var(--btn-ink); border-color: transparent; }
  .tierpanel { left: 40px; top: 92px; width: 884px; bottom: 24px; }
  .tiers { padding: 0 20px; }
  .tier { display: flex; align-items: center; height: 108px; }
  .tier + .tier { border-top: 1px solid var(--edge-2); }
  .alt { width: 100px; flex: none; }
  .alt b { display: block; font-size: 22px; font-weight: 850; letter-spacing: -.03em; line-height: 1; }
  .alt span { display: block; margin-top: 4px; color: var(--ink-2); font-weight: 650; font-size: 11px; }
  .bosses { display: flex; gap: 12px; }
  .bs { width: 112px; text-align: left; transition: opacity .35s, transform .35s var(--ease); }
  .th { position: relative; display: block; height: 58px; border-radius: 12px; overflow: hidden; border: 2px solid var(--edge); box-shadow: 0 6px 14px var(--shadow); transition: box-shadow .25s, border-color .25s; }
  .th img { position: absolute; width: 146px; left: -29px; top: -5px; }
  .th::before { content: ""; position: absolute; left: 0; top: 0; bottom: 0; width: 4px; background: var(--c); z-index: 1; }
  .bs:hover { transform: translateY(-3px); }
  .bs.sel .th { border-color: #fff; box-shadow: 0 0 0 2px var(--c), 0 0 18px var(--c); }
  .nm { display: flex; align-items: center; gap: 5px; margin-top: 6px; font-weight: 700; font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .bs.off { opacity: .22; transform: scale(.96); }
  .legend { position: absolute; left: 140px; bottom: 16px; display: flex; gap: 16px; color: var(--ink-2); font-weight: 600; }
  .legend span { display: flex; align-items: center; gap: 6px; }
  .dossier { right: 40px; top: 92px; width: 296px; bottom: 24px; border-radius: 24px; overflow: hidden; display: flex; flex-direction: column; }
  .dart { position: relative; height: 170px; flex: none; overflow: hidden; }
  .dart img { position: absolute; animation: fade .35s ease; }
  .dart img.wide { width: 520px; left: -20px; top: -30px; }
  .dart img.thumb { width: 360px; left: -20px; top: -10px; }
  @keyframes fade { from { opacity: 0; } }
  .dart::after { content: ""; position: absolute; inset: 0; background: linear-gradient(180deg, transparent 50%, var(--panel)); }
  .dbody { padding: 4px 18px 18px; flex: 1; display: flex; flex-direction: column; }
  .dbody h3 { font-size: 22px; font-weight: 850; letter-spacing: -.02em; }
  .dmeta { display: flex; gap: 6px; margin: 6px 0 14px; }
  .ready { padding: 12px; border-radius: 14px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .ready b { display: flex; align-items: center; gap: 7px; font-size: 14px; font-weight: 800; } .ready p { color: var(--ink-2); line-height: 1.45; margin-top: 4px; }
  .dline { display: flex; justify-content: space-between; padding: 8px 2px; border-bottom: 1px solid var(--edge-2); font-weight: 600; color: var(--ink-2); } .dline b { color: var(--ink); }
  .dbody .btn { margin-top: auto; justify-content: center; }
</style>
