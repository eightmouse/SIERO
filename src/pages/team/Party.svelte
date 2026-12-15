<script lang="ts">
  import { art } from "../../lib/art";
  import { portrait } from "../../lib/fit";
  import { ui, toast } from "../../lib/state.svelte";
  import { PARTY, HEADLINE, NUMBERS } from "../../lib/sample";

  const active = $derived(ui.screen === "team" && ui.teamTab === 0);
  let shown = $state(false);
  // Replay the lineup's entrance each time the party comes into view.
  $effect(() => {
    if (!active) { shown = false; return; }
    const t = setTimeout(() => (shown = true), 80);
    return () => clearTimeout(t);
  });
  const mains = PARTY.filter((m) => !m.sub), subs = PARTY.filter((m) => m.sub);
  const why = (line?: string) => { if (line) { ui.whyLine = line; ui.teamTab = 2; } };
</script>

{#snippet slot(m: (typeof PARTY)[number], i: number)}
  <!-- The frame is slanted; the text sits above it untransformed, so it stays sharp. -->
  <button class="pcard" data-tip={m.id ? `character:${m.id}` : undefined} class:s={m.sub} class:in={shown} style:transition-delay="{i * 70}ms" onclick={() => why(m.line)}>
    <span class="frame">
      <span class="ph"><img class="face" src={art(m.img)} alt="" use:portrait={{ zoom: m.sub ? .86 : .8 }} /></span>
      <span class="sh"></span><span class="edge"></span><span class="trim"></span><span class="sweep"></span>
    </span>
    <span class="gem" title="Fire"></span>
    <span class="code">{m.code}</span>
    {#if m.line}<span class="whyq">?</span>{/if}
    <span class="cap"><b>{m.name}</b><span>{m.role}</span></span>
  </button>
{/snippet}

<div class="tabpane" class:on={ui.teamTab === 0} class:left={ui.teamTab > 0}>
  <div class="verdict"><h2>{HEADLINE.title}</h2><p>{HEADLINE.text}<button onclick={() => (ui.teamTab = 2)}>Read the reasoning</button></p></div>
  <div class="acts">
    <button class="btn dark" onclick={() => toast('✓ Saved as "Tiamat farm"')}>Save team</button>
    <button class="btn" onclick={() => toast("Share codes are coming soon")}>Share code</button>
    <button class="btn" onclick={() => toast("More options are coming with the builder")}>Another option ↻</button>
  </div>
  <div class="spot" aria-hidden="true"></div>
  <div class="mark" aria-hidden="true" lang="ja">火</div>
  <div class="lineup">
    {#each mains as m, i}{@render slot(m, i)}{/each}
    <div class="subsl"><span>SUBS</span><div>{#each subs as m, i}{@render slot(m, mains.length + i)}{/each}</div></div>
  </div>
  <div class="nums card">
    {#each NUMBERS as n}
      <div class="num"><b class:hot={n.hot}>{n.v}<small>{n.u}</small></b><div><b>{n.t}</b><span>{n.s}</span></div></div>
    {/each}
  </div>
</div>

<style>
  .verdict { position: absolute; left: 40px; top: 6px; }
  .verdict h2 { font-size: 28px; font-weight: 850; letter-spacing: -.03em; }
  .verdict p { color: var(--ink-2); font-size: 13px; margin-top: 3px; font-weight: 550; }
  .verdict button { margin-left: 8px; font-weight: 750; color: var(--ink); border-bottom: 2px solid var(--gold); }
  .acts { position: absolute; right: 40px; top: 14px; display: flex; gap: 8px; }
  .lineup { position: absolute; left: 0; right: 0; top: 84px; display: flex; justify-content: center; align-items: flex-end; gap: 8px; }
  /* --k: how far the slant shifts the top/bottom edges (height/2 × tan 10°) */
  .pcard { --k: 33px; position: relative; display: block; width: 172px; height: 372px; flex: none; text-align: left;
    opacity: 0; translate: 0 30px; transition: translate .7s var(--ease), opacity .5s; }
  .pcard.s { --k: 26px; width: 128px; height: 300px; }
  .pcard.in { opacity: 1; translate: 0 0; }
  /* the frame: a smooth gold ring that follows the look (a white border on a slanted shape
     rendered jagged), drawn with box-shadow on a GPU layer so its edges stay clean */
  .frame { position: absolute; inset: 0; transform: skewX(-10deg) translateZ(0); backface-visibility: hidden; border-radius: 14px; overflow: hidden;
    background: linear-gradient(180deg, #ffe4d6, #e8643f);
    box-shadow: 0 0 0 1.5px var(--ring), 0 0 0 3.5px color-mix(in srgb, var(--ring) 28%, transparent), 0 18px 34px var(--shadow); transition: box-shadow .3s; }
  :global(:root) { --ring: #c9952f; }
  :global(:root[data-style$="dark"]) { --ring: #e8bd62; }
  .pcard:hover .frame { box-shadow: 0 0 0 2px var(--gold-2), 0 0 0 4px #e0ad4a55, 0 0 22px #e0ad4a66, 0 20px 40px var(--shadow); }
  /* where each card stands */
  .pcard::after { content: ""; position: absolute; left: -10%; right: -10%; bottom: -16px; height: 28px; z-index: -1; pointer-events: none;
    background: radial-gradient(50% 50% at 50% 50%, #ffd98a99, #ffd98a26 55%, transparent 75%); }
  /* the party's element, large and faint behind the lineup (as in the game's menus) */
  .mark { position: absolute; left: 50%; top: 40px; transform: translateX(-50%); font-size: 380px; font-weight: 900; line-height: 1; pointer-events: none;
    color: var(--fire); opacity: .07; filter: blur(.5px); }
  .spot { position: absolute; left: 50%; top: 70px; width: 980px; height: 420px; transform: translateX(-50%); pointer-events: none;
    background: radial-gradient(50% 55% at 50% 55%, color-mix(in srgb, var(--fire) 16%, transparent), transparent 70%); }
  .ph { position: absolute; top: 0; bottom: 0; left: -34px; right: -34px; transform: skewX(10deg); }
  .ph img { transition: transform .7s var(--ease); }
  .pcard:hover .ph img { transform: scale(1.05); }
  .sh { position: absolute; inset: 0; background: linear-gradient(180deg, transparent 50%, #0a1422b8 78%, #0a1422f2); }
  .edge { position: absolute; left: 0; top: 0; bottom: 0; width: 5px; background: linear-gradient(180deg, #ffb08a, var(--fire)); }
  /* inner gold hairline and corner diamonds */
  .trim { position: absolute; inset: 6px; border-radius: 9px; border: 1px solid #f6d27e8c; pointer-events: none; }
  .trim::before, .trim::after { content: ""; position: absolute; width: 7px; height: 7px; background: var(--gold-2); transform: rotate(45deg); box-shadow: 0 0 6px #e0ad4a; }
  .trim::before { top: -4px; left: 50%; margin-left: -3.5px; }
  .trim::after { bottom: -4px; left: 50%; margin-left: -3.5px; }
  .sweep { position: absolute; inset: 0; background: linear-gradient(105deg, transparent 35%, #ffffff55 48%, transparent 60%); transform: translateX(-120%); }
  .pcard:hover .sweep { transform: translateX(120%); transition: transform .9s ease; }
  /* element gem and slot code, placed along the slanted top edge */
  .gem { position: absolute; top: -9px; left: calc(50% + var(--k) * .02); width: 18px; height: 18px; margin-left: -9px; transform: rotate(45deg); border-radius: 4px; z-index: 2;
    background: radial-gradient(circle at 35% 30%, #ffe2d2, #ff6a3d 60%, #b8432a); border: 2px solid var(--gold-2); box-shadow: 0 0 12px #ff6a3dcc, 0 2px 4px #0005; }
  .code { position: absolute; top: 14px; left: calc(var(--k) + 12px); z-index: 2; font-size: 10px; font-weight: 850; letter-spacing: .12em; color: #fff;
    padding: 3px 8px; border-radius: 5px; background: #0a1422a6; border: 1px solid var(--gold-2); box-shadow: 0 2px 6px #0004; }
  .whyq { position: absolute; right: calc(12px - var(--k)); top: 12px; z-index: 2; width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center;
    background: linear-gradient(180deg, var(--gold-2), var(--gold)); color: #4a3006; font-weight: 850; opacity: 0; transition: .25s; box-shadow: 0 2px 6px #0005; }
  .pcard:hover .whyq { opacity: 1; }
  /* caption: not transformed, nudged to follow the slant at the bottom */
  .cap { position: absolute; left: calc(20px - var(--k)); right: calc(var(--k) + 6px); bottom: 18px; z-index: 2; color: #fff; text-shadow: 0 2px 8px #000a; }
  .cap b { display: block; font-size: 21px; font-weight: 850; letter-spacing: -.02em; line-height: 1.1; }
  .cap span { display: inline-block; margin-top: 6px; padding: 2px 9px; border-radius: 999px; font-size: 10.5px; font-weight: 700; text-shadow: none;
    background: #0a1422a6; border: 1px solid #f6d27e99; }
  .pcard.s .cap b { font-size: 16px; }
  .subsl { display: flex; flex-direction: column; align-items: center; gap: 8px; margin-left: 22px; }
  .subsl > span { font-size: 10px; font-weight: 850; letter-spacing: .24em; color: var(--ink-3); }
  .subsl > div { display: flex; gap: 8px; }
  .nums { position: absolute; left: 50%; transform: translateX(-50%); bottom: 26px; display: flex; padding: 12px 8px; }
  .nums::before { content: ""; position: absolute; left: 24px; right: 24px; top: -1px; height: 2px; border-radius: 2px; background: linear-gradient(90deg, transparent, var(--gold), transparent); }
  .num { display: flex; align-items: center; gap: 10px; padding: 0 24px; white-space: nowrap; }
  .num + .num { border-left: 1px solid var(--edge-2); }
  .num > b { font-size: 30px; font-weight: 850; letter-spacing: -.04em; line-height: 1; } .num > b small { font-size: 16px; } .num > b.hot { color: var(--warn); }
  .num div b { display: block; font-size: 12px; font-weight: 800; } .num div span { color: var(--ink-2); font-size: 10.5px; font-weight: 550; }
</style>
