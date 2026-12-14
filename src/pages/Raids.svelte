<script lang="ts">
  import ElementMark from "../lib/components/ElementMark.svelte";
  // Raids with no single element: a bar in all six element colours.
  const ANY = "linear-gradient(180deg, var(--fire), var(--water), var(--earth), var(--wind), var(--light), var(--dark))";
  import { onMount } from "svelte";
  import { art } from "../lib/art";
  import { ui, go } from "../lib/state.svelte";
  import { BOSS_ART, BEATS, READY_TEXT, type El } from "../lib/sample";
  import { raids, loadRaids, raidById, groups, groupLabel, readiness, raidThumb } from "../lib/raids.svelte";

  const FILTERS: [string, string][] = [["all", "All"], ["fire", "Fire"], ["water", "Water"], ["earth", "Earth"], ["wind", "Wind"], ["light", "Light"], ["dark", "Dark"], ["ready", "Ready for me"]];
  let filter = $state("all");
  onMount(loadRaids);
  // Bring the picked raid into view (e.g. when it was chosen from search or Home).
  $effect(() => {
    const id = ui.pick, on = ui.screen === "raids", n = raids.list.length;
    if (!on || !n) return;
    const t = setTimeout(() => document.querySelector(`.bs[data-id="${id}"]`)?.scrollIntoView({ block: "nearest", behavior: "smooth" }), 450);
    return () => clearTimeout(t);
  });

  const grouped = $derived(groups(raids.list));
  const boss = $derived(raidById(ui.pick) ?? raids.list[0]);
  const el = $derived(((boss?.element ?? "any") === "any" ? "none" : boss!.element) as El);
  const shown = (e: string | null, ready: string) => filter === "all" || filter === e || (filter === "ready" && ready === "g");
  const elName = (e: El) => (e === "none" ? "Mixed / none" : e[0].toUpperCase() + e.slice(1));
  const hp = (n: number | null) => (n ? (n >= 1e9 ? `${(n / 1e9).toFixed(2)}B` : `${Math.round(n / 1e6)}M`) : "?");
</script>

<section class="screen" class:on={ui.screen === "raids"}>
  <div class="f-head">
    <div><h2>Pick a raid</h2><p>Everyday raids first, endgame further down. The dot shows how ready you are.</p></div>
    <div class="chips">
      {#each FILTERS as [key, label]}
        <button class="chip" class:on={filter === key} onclick={() => (filter = key)}>
          {#if key === "ready"}<span class="rd g"></span>{:else if key !== "all"}<ElementMark el={key} size={15} />{/if}{label}
        </button>
      {/each}
    </div>
  </div>

  <div class="panel tierpanel">
    <div class="pnh"><b>Raids</b><span>{raids.list.length} raids · {grouped.length} groups</span></div>
    <div class="tiers">
      {#each grouped as g}
        <div class="tier">
          <div class="alt"><b>{groupLabel(g.name)}</b><span>{g.level}</span></div>
          <div class="bosses">
            {#each g.raids as r}
              {@const ready = readiness(r)}
              {@const single = r.element && r.element !== "any"}
              <button class="bs" data-id={r.id} class:sel={r.id === ui.pick} class:off={!shown(r.element, ready)} style:--c={single ? `var(--${r.element})` : ANY} title={r.name} onclick={() => (ui.pick = r.id)}>
                <span class="th">{#if r.image}<img src={art(raidThumb(r))} alt="" />{/if}</span>
                <span class="nm"><span class="rd {ready}"></span>{r.name.replace(/ \((Impossible|Hard)\)$/, "")}</span>
              </button>
            {/each}
          </div>
        </div>
      {/each}
    </div>
    <div class="legend"><span><span class="rd g"></span>You can clear this well</span><span><span class="rd a"></span>Workable, a few gaps</span><span><span class="rd x"></span>Not yet</span></div>
  </div>

  {#if boss}
    {@const ready = readiness(boss)}
    <aside class="dossier panel">
      <div class="dart">
        {#key boss.id}
          {#if BOSS_ART[boss.id]}<img class="wide" src={art(BOSS_ART[boss.id])} alt="" />{:else if boss.image}<img class="thumb" src={art(raidThumb(boss))} alt="" />{/if}
        {/key}
      </div>
      <div class="dbody">
        <h3>{boss.name.replace(/ \((Impossible|Hard)\)$/, "")}</h3>
        <div class="dmeta">
          <span class="tag">{#if el !== "none"}<ElementMark {el} size={15} />{/if}{elName(el)}</span>
          {#if boss.level}<span class="tag">Lv {boss.level}</span>{/if}
          <span class="tag">{groupLabel(boss.category)}</span>
        </div>
        <div class="ready"><b><span class="rd {ready}"></span>{READY_TEXT[ready][0]}</b><p>{READY_TEXT[ready][1]}</p></div>
        <div class="dline"><span>Boss HP</span><b>{hp(boss.hp)}</b></div>
        <div class="dline"><span>Best element for you</span><b>{BEATS[el]}</b></div>
        <button class="btn dark big" onclick={() => go("think")}>Build my team →</button>
      </div>
    </aside>
  {/if}
</section>

<style>
  .f-head { position: absolute; left: 40px; right: 40px; top: 20px; display: flex; align-items: flex-end; }
  .f-head h2 { font-size: 30px; font-weight: 850; letter-spacing: -.03em; }
  .f-head p { color: var(--ink-2); margin-top: 3px; font-weight: 550; }
  .chips { margin-left: auto; display: flex; gap: 6px; }
  .chip { display: flex; align-items: center; gap: 6px; white-space: nowrap; padding: 7px 12px; border-radius: 999px; font-weight: 700; background: var(--card-2); border: 1px solid var(--edge-2); color: var(--ink-2); transition: .25s; }
  .chip.on { background: var(--btn); color: var(--btn-ink); border: 1px solid var(--btn-edge); text-shadow: 0 1px 0 #1f62ad; }
  .tierpanel { left: 40px; top: 92px; width: 884px; bottom: 24px; display: flex; flex-direction: column; }
  .tiers { flex: 1; overflow-y: auto; padding: 0 14px 0 20px; margin-right: 6px; scrollbar-width: thin; scrollbar-color: #e0ad4a80 transparent; }
  .tier { display: flex; align-items: center; min-height: 104px; padding: 10px 0; }
  .tier + .tier { border-top: 1px solid var(--edge-2); }
  .alt { width: 104px; flex: none; padding-right: 8px; }
  .alt b { display: block; font-size: 15px; font-weight: 850; letter-spacing: -.01em; line-height: 1.15; }
  .alt span { display: block; margin-top: 4px; color: var(--ink-2); font-weight: 700; font-size: 11px; }
  .bosses { display: flex; flex-wrap: wrap; gap: 10px; }
  .bs { width: 110px; text-align: left; transition: opacity .35s, transform .35s var(--ease); }
  .th { position: relative; display: block; height: 58px; border-radius: 12px; overflow: hidden; border: 2px solid var(--edge); box-shadow: 0 6px 14px var(--shadow); background: var(--card-2); transition: box-shadow .25s, border-color .25s; }
  .th img { position: absolute; width: 146px; left: -29px; top: -5px; }
  .th::before { content: ""; position: absolute; left: 0; top: 0; bottom: 0; width: 4px; background: var(--c); z-index: 1; }
  .bs:hover { transform: translateY(-3px); }
  .bs.sel .th { border-color: #fff; box-shadow: 0 0 0 2px var(--gold), 0 0 16px #e0ad4a99; }
  .nm { display: flex; align-items: center; gap: 5px; margin-top: 6px; font-weight: 700; font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .bs.off { opacity: .22; transform: scale(.96); }
  .legend { display: flex; gap: 16px; padding: 10px 20px 12px 124px; border-top: 1px solid var(--edge-2); color: var(--ink-2); font-weight: 600; }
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
  .dmeta { display: flex; flex-wrap: wrap; gap: 6px; margin: 6px 0 14px; }
  .ready { padding: 12px; border-radius: 14px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .ready b { display: flex; align-items: center; gap: 7px; font-size: 14px; font-weight: 800; } .ready p { color: var(--ink-2); line-height: 1.45; margin-top: 4px; }
  .dline { display: flex; justify-content: space-between; padding: 8px 2px; border-bottom: 1px solid var(--edge-2); font-weight: 600; color: var(--ink-2); } .dline b { color: var(--ink); }
  .dbody .btn { margin-top: auto; justify-content: center; }
</style>
