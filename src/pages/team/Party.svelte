<script lang="ts">
  import { art } from "../../lib/art";
  import { portrait } from "../../lib/fit";
  import { ui, toast, go } from "../../lib/state.svelte";
  import { ofBuild } from "../../lib/drawbacks";
  import { PARTY, HEADLINE, NUMBERS } from "../../lib/sample";
  import { asRecorded, builder, team, current, generated, haveUnlocks, lackUnlock, openUnlocks } from "../../lib/current.svelte";
  import { answers, canAnswer, lockedText } from "../../lib/account.svelte";
  const build = $derived(generated());
  const classEquipment = $derived(build ? builder.personal?.class_equipment : undefined);

  import { isAssumed, openOf } from "./basis";

  let { more }: { /** Opens what the team rests on. */ more: () => void } = $props();

  type M = (typeof PARTY)[number] & { /** Nobody is in this place. */ open?: boolean };
  const KANJI: Record<string, string> = { fire: "火", water: "水", earth: "土", wind: "風", light: "光", dark: "闇" };
  const SETUP: Record<string, string> = { fa: "full auto", noca: "CA off", caoff: "CA off", blue: "speed", guard: "guard on", manual: "manual" };
  const cap = (x: string) => (x ? x[0].toUpperCase() + x.slice(1) : x);
  const real = $derived(team());
  const el = $derived(real?.element || "fire");
  /** Its progression isn't confirmed in the Inventory. The place under SUBS already says what a sub ally is. */
  const assumed = (i: number) => !!build && isAssumed(builder.personal, "character", i);
  const asks = $derived(build ? openUnlocks() : []), lent = $derived(build && builder.personal?.support);
  /** The names when they fit on one line. Otherwise in short: "I'm missing one" lists them all. */
  const asking = $derived.by(() => {
    const names = asks.map((u) => u.name).join(", "), job = asks.find((u) => u.which === "classes"), skills = asks.length - (job ? 1 : 0);
    return names.length <= 34 || !skills ? names : `${job ? job.name + " and " : ""}${skills} skill${skills === 1 ? "" : "s"}`;
  });
  const party: M[] = $derived(real ? [
    { code: "MC", line: build ? "mc" : undefined, name: real.class || "MC", role: build && asks.some((u) => u.which === "classes") ? "Unlock not confirmed" : real.mc_skills.slice(0, 2).join(" · ") || "Class", img: `class_${(real.class || "").toLowerCase().replace(/ /g, "_")}.png` } as M,
    ...real.slots.map((s, i): M => {
      const id = s.how === "Open" ? "" : s.id;
      const [job, back] = real.reference?.roles[id] ?? [build ? (i < 3 ? "Front line" : "Sub ally") : "", false];
      const swapped = s.how === "Swapped" ? ` · for ${s.wiki}` : s.how === "Open" ? " · nothing fits" : "";
      return { line: build ? (i < 3 ? `c${i}` : `s${i}`) : undefined, code: i < 3 ? `C${i + 1}` : `S${i - 2}`, name: s.how === "Open" ? s.wiki : s.name, role: (assumed(i) && i >= 3 ? "Assumed" : job || (i < 3 ? "Front line" : "Sub ally")) + (back && i >= 3 ? " · sub ally" : "") + swapped + (assumed(i) && i < 3 ? " · assumed" : ""),
        img: id ? `npc_t_${id}.png` : "", id: id || undefined, sub: i >= 3 } as M;
    }),
    ...Array.from({ length: build ? openOf(builder.personal, "character") : 0 }, (_, i): M => ({ code: `S${real.slots.length - 2 + i}`, name: "Open", role: "Your choice", img: "", sub: true, open: true }) as M),
  ] : PARTY);
  const reference = $derived(real?.reference);
  const headline = $derived(build ? {
    title: `${cap(el)} ${build.class} · ${build.strategy}`,
    text: build.skills.join(" · "),
  } : reference ? {
    title: `${cap(el)} ${reference.class}, based on a recorded team`,
    text: reference.built_for
      ? `Reference from ${reference.built_for}. Suitability for this fight is unverified.`
      : `${reference.title ? reference.title + ", " : ""}${[...new Set(reference.setup.map((t) => SETUP[t]).filter(Boolean))].join(", ") || "setup not recorded"}, ${asRecorded(reference).kept === asRecorded(reference).total ? "as recorded" : "with stand-ins from a test inventory"}.`,
  } : HEADLINE);
  const vacant = (kind: "weapon" | "summon") => { const n = openOf(builder.personal, kind); return n ? `${n} place${n === 1 ? "" : "s"} open` : ""; };
  const numbers = $derived(build ? [
    { v: String(build.selections.characters.length), u: "", t: "Characters", s: `3 active · ${build.selections.characters.length - 3} sub all${build.selections.characters.length === 4 ? "y" : "ies"}` },
    { v: String(build.selections.weapons.length), u: "", t: "Weapons", s: vacant("weapon") || "including main hand" },
    { v: String(build.selections.summons.length), u: "", t: "Summons", s: vacant("summon") || "including friend support" },
    { v: String(build.limits.length), u: "", t: "Limitations", s: ofBuild(build).some((d) => d.code === "copy_drawback_not_stated") ? "a drawback isn't counted" : "see Reasoning", hot: true },
  ] : reference ? [
    { v: `${reference.slots.filter((s) => s.how === "Kept").length}`, u: `/${reference.slots.length}`, t: "Characters", s: "as recorded" },
    { v: `${reference.weapons.filter((s) => s.how === "Kept").length}`, u: `/${reference.weapons.length}`, t: "Weapons", s: "as recorded" },
    { v: reference.covered.length + reference.missing.length ? `${reference.covered.length}` : "–", u: reference.covered.length + reference.missing.length ? `/${reference.covered.length + reference.missing.length}` : "", t: "Reference traits", s: reference.missing.length ? "see Proven teams" : reference.covered.length ? "all present" : "coverage unknown", hot: reference.missing.length > 0 },
    { v: "—", u: "", t: "Estimated DMG", s: "not calculated yet" },
  ] : NUMBERS);

  const active = $derived(ui.screen === "team" && ui.teamTab === 0);
  let shown = $state(false);
  // Replay the lineup's entrance each time the party comes into view.
  $effect(() => {
    if (!active) { shown = false; return; }
    if (build) { shown = true; return; }
    const t = setTimeout(() => (shown = true), 80);
    return () => clearTimeout(t);
  });
  const mains = $derived(party.filter((m) => !m.sub)), subs = $derived(party.filter((m) => m.sub));
  const why = (line?: string) => { if (line) { ui.whyLine = line; ui.teamTab = 2; } };
</script>

{#snippet slot(m: M, i: number)}
  <!-- The frame is slanted; the text sits above it untransformed, so it stays sharp. -->
  <button class="pcard" class:reveal={!!build && active} style:--order={i} data-tip={m.id ? `character:${m.id}` : undefined} class:s={m.sub} class:vacant={m.open} class:in={shown} style:transition-delay="{i * 70}ms" onclick={() => (m.open ? more() : why(m.line))}>
    <span class="frame">
      <span class="ph">{#if m.img}<img class="face" src={art(m.img)} alt="" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} use:portrait={{ zoom: m.sub ? .86 : .8, key: m.img }} />{/if}</span>
      <span class="sh"></span><span class="edge"></span><span class="trim"></span><span class="sweep"></span>
    </span>
    <span class="gem" title={cap(el)}></span>
    <span class="code">{m.code}</span>
    {#if m.line}<span class="whyq">?</span>{/if}
    <span class="cap"><b>{m.name}</b><span class="tags"><span>{m.role}</span>{#if m.awk}<em class="awk" title="Suggested awakening: {m.awk}"><svg viewBox="0 0 16 16" aria-hidden="true">{#if m.awk === "Attack"}<path d="M3 13 11 5M9 3h4v4M4.5 9.5l2 2" />{:else if m.awk === "Defense"}<path d="M8 2 13 4v4c0 3-2.2 5-5 6-2.8-1-5-3-5-6V4z" />{:else}<path d="M3 4l4 4-4 4M9 4l4 4-4 4" />{/if}</svg>{m.awk}</em>{/if}</span></span>
  </button>
{/snippet}

<div class="tabpane" class:on={ui.teamTab === 0} class:left={ui.teamTab > 0} style:--elc="var(--{el})">
  {#if !real && !current.loading && current.raid && current.raid !== "tiamat-impossible"}
    <p class="nosample">{#if current.error}<b>Couldn't build this raid's team:</b> {current.error}. Showing the sample.{:else}<b>No recorded clears for this raid yet.</b> Showing the sample team; building from damage maths comes next.{/if}</p>
  {/if}
  <div class="verdict"><h2 class="ptitle">{headline.title}</h2><p>{headline.text}<button onclick={() => (ui.teamTab = real && !build ? 3 : 2)}>{real && !build ? "See what changed" : "Read the reasoning"}</button></p>
    {#if classEquipment?.equipped}<p>Manatura · <b>{classEquipment.equipped.name}</b></p>
    {:else if classEquipment?.choice.mode === "automatic"}<p>Manatura slot empty · SIERO found no evaluated advantage.</p>{/if}
  </div>
  <div class="acts">
    {#if build}
    <button class="btn dark" onclick={() => go("raids")}>Change strategy</button>
    {:else if reference}
    <button class="btn dark" onclick={() => toast("Saving teams isn't available yet")}>Save team</button>
    <button class="btn" onclick={() => toast("Share codes are coming soon")}>Share code</button>
    <button class="btn" onclick={() => (ui.teamTab = 3)}>Another option ↻</button>
    {:else}
    <button class="btn dark" onclick={() => toast('✓ Saved as "Tiamat farm"')}>Save team</button>
    <button class="btn" onclick={() => toast("Share codes are coming soon")}>Share code</button>
    <button class="btn" onclick={() => toast("More options are coming with the builder")}>Another option ↻</button>
    {/if}
  </div>
  {#if lent}
    <div class="before card" role="group" aria-label="Before you play">
      <p><span>Borrow from a friend</span><b class="full">{lent.name}&nbsp;{lent.uncap}★</b>{#if builder.personal?.other_supports.length}<button onclick={more}>Not there?</button>{/if}</p>
      {#if lent.lending === "not_checked"}<p><span>Check in the game that a friend can set it as support.</span></p>{/if}
      {#if asks.length}
        <p class="asks"><span>Unlocked?</span><b class="full" title={asks.map((u) => u.name).join(", ")}>{asking}</b></p>
        {#if canAnswer()}<div><button class="yes" onclick={() => haveUnlocks(asks)}>{asks.length === 1 ? "I have it" : "I have them all"}</button><button onclick={() => (asks.length === 1 ? lackUnlock(asks[0]) : more())}>{asks.length === 1 ? "I don't" : "I'm missing one"}</button></div>{/if}
        {#if lockedText() || answers.failed}<p><b class="full" role="alert">{lockedText() || answers.failed}</b></p>{/if}
      {/if}
    </div>
  {/if}
  <div class="spot" aria-hidden="true"></div>
  <div class="mark" aria-hidden="true" lang="ja">{KANJI[el] ?? "火"}</div>
  <div class="lineup">
    {#each mains as m, i}{@render slot(m, i)}{/each}
    <div class="subsl"><span>SUBS</span><div>{#each subs as m, i}{@render slot(m, mains.length + i)}{/each}</div></div>
  </div>
  <div class="nums card">
    {#each numbers as n}
      <div class="num"><b class:hot={n.hot}>{n.v}<small>{n.u}</small></b><div><b>{n.t}</b><span>{n.s}</span></div></div>
    {/each}
  </div>
</div>

<style>
  .verdict { position: absolute; left: 40px; top: 6px; }
  :global([data-style^="glass"]) .verdict { background: var(--panel); padding: 8px 18px; border-radius: 16px; max-width: 860px; }
  .verdict h2 { font-size: 28px; font-weight: 850; letter-spacing: -.03em; }
  .verdict p { color: var(--ink-2); font-size: 13px; margin-top: 3px; font-weight: 550; }
  .verdict button { margin-left: 8px; font-weight: 750; color: var(--ink); border-bottom: 2px solid var(--gold); }
  .acts { position: absolute; right: 40px; top: 14px; display: flex; gap: 8px; }
  .before { position: absolute; right: 40px; top: 60px; width: 340px; z-index: 3; padding: 9px 14px; font-size: 12px; }
  .before p { display: flex; align-items: baseline; gap: 8px; } .before p + p { margin-top: 4px; } .before span { flex: none; color: var(--ink-2); font-weight: 600; } .before b { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 800; }
  .before .full { white-space: normal; line-height: 1.3; }
  .before p button { margin-left: auto; flex: none; font-weight: 750; border-bottom: 2px solid var(--gold); }
  .before div { display: flex; gap: 6px; margin-top: 7px; } .before div button { padding: 4px 11px; border-radius: 8px; font-size: 11.5px; font-weight: 750; background: var(--card-2); border: 1px solid var(--edge); } .before div button:hover { border-color: var(--gold); }
  .before .yes { color: var(--btn-ink); background: var(--btn); border-color: var(--btn-edge); }
  .lineup { position: absolute; left: 0; right: 0; top: 112px; display: flex; justify-content: center; align-items: flex-end; gap: 8px; }
  /* --k: how far the slant shifts the top/bottom edges (height/2 × tan 10°) */
  .pcard { --k: 33px; position: relative; display: block; width: 172px; height: 372px; flex: none; text-align: left;
    opacity: 0; translate: 0 30px; transition: translate .7s var(--ease), opacity .5s; }
  .pcard.reveal { transition: none; }
  @media (prefers-reduced-motion: no-preference) {
    .pcard.reveal { animation: deal .52s var(--ease) calc(var(--order) * 55ms) backwards; }
    .pcard.reveal .sweep { animation: polish .7s ease-out calc(110ms + var(--order) * 55ms); }
  }
  @keyframes deal {
    from { opacity: .14; translate: 38px 28px; scale: .96; }
    72% { opacity: 1; translate: -2px -3px; }
    to { translate: 0 0; scale: 1; }
  }
  @keyframes polish { from { transform: translateX(-120%); } to { transform: translateX(120%); } }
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
  .mark { position: absolute; left: 50%; top: 118px; transform: translateX(-50%); font-size: 380px; font-weight: 900; line-height: 1; pointer-events: none;
    color: var(--elc, var(--fire)); opacity: .07; filter: blur(.5px); }
  .spot { position: absolute; left: 50%; top: 98px; width: 980px; height: 420px; transform: translateX(-50%); pointer-events: none;
    background: radial-gradient(50% 55% at 50% 55%, color-mix(in srgb, var(--elc, var(--fire)) 16%, transparent), transparent 70%); }
  .pcard.vacant .frame { background: repeating-linear-gradient(135deg, #e0ad4a1f 0 8px, transparent 8px 16px), var(--tile); } .pcard.vacant .sh { opacity: .75; }
  .ph { position: absolute; top: 0; bottom: 0; left: -34px; right: -34px; transform: skewX(10deg); }
  .ph img { transition: transform .7s var(--ease); }
  .pcard:hover .ph img { transform: scale(1.05); }
  .sh { position: absolute; inset: 0; background: linear-gradient(180deg, transparent 50%, #0a1422b8 78%, #0a1422f2); }
  .edge { position: absolute; left: 0; top: 0; bottom: 0; width: 5px; background: linear-gradient(180deg, color-mix(in srgb, var(--elc, var(--fire)) 50%, #fff), var(--elc, var(--fire))); }
  /* inner gold hairline and corner diamonds */
  .trim { position: absolute; inset: 6px; border-radius: 9px; border: 1px solid #f6d27e8c; pointer-events: none; }
  .trim::before, .trim::after { content: ""; position: absolute; width: 7px; height: 7px; background: var(--gold-2); transform: rotate(45deg); box-shadow: 0 0 6px #e0ad4a; }
  .trim::before { top: -4px; left: 50%; margin-left: -3.5px; }
  .trim::after { bottom: -4px; left: 50%; margin-left: -3.5px; }
  .sweep { position: absolute; inset: 0; background: linear-gradient(105deg, transparent 35%, #ffffff55 48%, transparent 60%); transform: translateX(-120%); }
  .pcard:hover .sweep { transform: translateX(120%); transition: transform .9s ease; }
  /* element gem and slot code, placed along the slanted top edge */
  /* the frame is skewed about its centre, so its top edge's midpoint sits --k to the right */
  .gem { position: absolute; top: -9px; left: calc(50% + var(--k)); width: 18px; height: 18px; margin-left: -9px; transform: rotate(45deg); border-radius: 4px; z-index: 2;
    background: radial-gradient(circle at 35% 30%, #fff, var(--elc, var(--fire)) 60%, color-mix(in srgb, var(--elc, var(--fire)) 70%, #000)); border: 2px solid var(--gold-2);
    box-shadow: 0 0 12px color-mix(in srgb, var(--elc, var(--fire)) 80%, transparent), 0 2px 4px #0005; }
  .code { position: absolute; top: 14px; left: calc(var(--k) + 12px); z-index: 2; font-size: 10px; font-weight: 850; letter-spacing: .12em; color: #fff;
    padding: 3px 8px; border-radius: 5px; background: #0a1422a6; border: 1px solid var(--gold-2); box-shadow: 0 2px 6px #0004; }
  .whyq { position: absolute; right: calc(12px - var(--k)); top: 12px; z-index: 2; width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center;
    background: linear-gradient(180deg, var(--gold-2), var(--gold)); color: #4a3006; font-weight: 850; opacity: 0; transition: .25s; box-shadow: 0 2px 6px #0005; }
  .pcard:hover .whyq { opacity: 1; }
  /* caption: not transformed, nudged to follow the slant at the bottom */
  /* centred on the card: the frame is slanted, so its middle near the bottom sits ~0.8 × k to the left */
  .cap { position: absolute; left: calc(10px - var(--k) * .8); right: calc(10px + var(--k) * .8); bottom: 18px; z-index: 2; color: #fff; text-align: center; text-shadow: 0 2px 8px #000a; }
  /* role, then the awakening chip on its own line: the same layout on every card */
  .tags { display: flex; flex-direction: column; align-items: center; gap: 4px; margin-top: 6px; }
  .tags > span { display: inline-block; padding: 2px 9px; border-radius: 999px; font-size: 10.5px; font-weight: 700; text-shadow: none; background: #0a1422a6; border: 1px solid #f6d27e99; }
  .awk { display: inline-flex; align-items: center; gap: 3px; padding: 2px 7px 2px 5px; border-radius: 999px; font-style: normal; font-size: 9.5px; font-weight: 800; text-shadow: none;
    color: #5a3a06; background: linear-gradient(180deg, var(--gold-2), var(--gold)); box-shadow: inset 0 1px 0 #fff8; }
  .awk svg { width: 11px; height: 11px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .cap b { display: block; font-size: 21px; font-weight: 850; letter-spacing: -.02em; line-height: 1.1; }

  .pcard.s .cap b { font-size: 16px; }
  .subsl { display: flex; flex-direction: column; align-items: center; gap: 8px; margin-left: 22px; }
  .subsl > span { font-size: 10px; font-weight: 850; letter-spacing: .24em; color: var(--ink-3); }
  .subsl > div { display: flex; gap: 8px; }
  .nums { position: absolute; left: 50%; transform: translateX(-50%); bottom: 26px; display: flex; padding: 12px 8px; }
  .nums::before { content: ""; position: absolute; left: 24px; right: 24px; top: -1px; height: 2px; border-radius: 2px; background: linear-gradient(90deg, transparent, var(--gold), transparent); }
  .num { display: flex; align-items: center; gap: 10px; padding: 0 24px; white-space: nowrap; }
  .num + .num { border-left: 1px solid var(--edge-2); }
  .num > b { font-size: 30px; font-weight: 850; letter-spacing: -.04em; line-height: 1; } .num > b small { font-size: 16px; } .num > b.hot { color: var(--accent-text); }
  .num div b { display: block; font-size: 12px; font-weight: 800; } .num div span { color: var(--ink-2); font-size: 10.5px; font-weight: 550; }
  .nosample { position: absolute; left: 50%; top: -2px; transform: translateX(-50%); z-index: 6; padding: 4px 12px; border-radius: 999px; font-size: 10.5px; font-weight: 750;
    color: var(--ink-2); background: var(--card); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--warn) 55%, var(--edge)), 0 4px 12px var(--shadow); white-space: nowrap; }
  .nosample b { color: var(--warn); }
</style>
