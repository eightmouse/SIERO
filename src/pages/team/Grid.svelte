<script lang="ts">
  // Additional weapon slots: only some raids allow them (the sample raid, Tiamat Omega, doesn't).
  const ADDITIONAL = false;
  import ElementMark from "../../lib/components/ElementMark.svelte";
  import { art } from "../../lib/art";
  import { blade } from "../../lib/fit";
  import { ui, toast } from "../../lib/state.svelte";
  import { MAIN_WEAPON, GRID, GRID_ADDS, SUMMON_GROUPS, weaponArt, summonArt, type Weapon } from "../../lib/sample";
  import { weaponOrder } from "./weaponOrder";
  import { team, current, generated } from "../../lib/current.svelte";
  const build = $derived(generated());
  import type { DisplaySlot } from "../../lib/api";

  const real = $derived(team());
  const tagOf = (s: DisplaySlot) => (build ? "Test" : s.how === "Kept" ? "Yours" : s.how === "Swapped" ? "Swap" : "Open");
  const idOf = (s: DisplaySlot) => (s.how === "Open" ? "" : s.id);
  const nameOf = (s: DisplaySlot) => (s.how === "Open" ? s.wiki : s.name);
  type W = Weapon & { img?: string; swap?: boolean };
  const main = $derived(real && real.weapons[0] ? {
    id: idOf(real.weapons[0]), name: nameOf(real.weapons[0]), img: `weapon_b_${idOf(real.weapons[0])}.png`,
    note: build ? build.class : real.weapons[0].how === "Swapped" ? `for ${real.weapons[0].wiki}` : real.weapons[0].how === "Kept" ? "the wiki's own pick" : "nothing owned fits",
    uncap: 0, maxUncap: 0, sl: 0, element: real.element,
  } : { ...MAIN_WEAPON, img: undefined as string | undefined });
  const order = $derived(weaponOrder(real?.weapons.map(idOf) ?? []));
  const grid: W[] = $derived(real ? order.slice(1).map(slot => {
    const s = real!.weapons[slot];
    return { id: idOf(s), name: nameOf(s), tag: tagOf(s), img: `weapon_b_${idOf(s)}.png`,
      open: s.how === "Open", swap: s.how === "Swapped" };
  }) : GRID);
  const summons = $derived(real ? [
    { label: "Main & support", size: "big" as const, items: real.summons.slice(0, 2).map((s, i) => ({ id: idOf(s), role: i ? "SUPPORT" : "MAIN", name: nameOf(s).replace(" (friend summon)", ""), note: i ? "a friend's summon" : tagOf(s) === "Yours" ? "yours" : tagOf(s).toLowerCase() })) },
    { label: "Sub summons", size: "" as const, items: real.summons.slice(2, 6).map((s) => ({ id: idOf(s), role: "SUB", name: nameOf(s), note: tagOf(s) === "Yours" ? "yours" : tagOf(s).toLowerCase() })) },
    { label: "Extra subs", size: "ex" as const, items: real.summons.slice(6).map((s) => ({ id: idOf(s), role: "EXTRA", name: nameOf(s), note: "" })) },
  ].filter((g) => g.items.length) : SUMMON_GROUPS);
  // for a real team: every piece that differs from the wiki's, and why
  const changes = $derived(real?.reference ? [...real.weapons, ...real.summons].filter((s) => s.how !== "Kept") : []);
  let selection = $state(0);
  $effect(() => { build; selection = 0; });
  const items = $derived(build ? [
    ...order.map((slot, position) => {
      const w = build!.selections.weapons[slot];
      return { ...w, slot, kind: "weapon", role: position ? "Grid " + position : "Main hand", img: `weapon_b_${w.id}.png` };
    }),
    ...build.selections.summons.map((s, slot) => ({ ...s, slot, kind: "summon", role: ["Main", "Support", "Sub 1", "Sub 2", "Sub 3", "Sub 4", "Extra 1", "Extra 2"][slot], img: summonArt(s.id) })),
  ] : []);
  const chosen = $derived(items[selection]);
  const contributions = $derived(build?.evidence.flatMap(e => {
    if (chosen?.kind === "weapon" && e.kind === "equipment") return [e.message];
    if (chosen?.kind === "summon" && e.kind === "summon" && e.slot === chosen.slot && e.id === chosen.id) return [e.message];
    return [];
  }) ?? []);
</script>

{#snippet inspect(i: number)}
  {#if build && items[i]}
    <button class="inspect" data-slot={items[i].slot} aria-label={items[i].role + " · " + items[i].name} aria-pressed={selection === i} onclick={() => selection = i}></button>
  {/if}
{/snippet}

<div class="tabpane" class:on={ui.teamTab === 1} class:left={ui.teamTab > 1}>
  {#if !real && !current.loading && current.raid && current.raid !== "tiamat-impossible"}
    <p class="nosample">{#if current.error}<b>Couldn't build this raid's team:</b> {current.error}. Showing the sample.{:else}<b>No recorded clears for this raid yet.</b> Showing the sample team; building from damage maths comes next.{/if}</p>
  {/if}
  <div class="panel gp" class:extra={ADDITIONAL} class:wide={grid.length > 9}>
    <div class="pnh"><b>Weapon grid</b><span>{build ? build.strategy : real ? "from a recorded clear" : "Omega · katana"}</span></div>
    <div class="gbody">
      <div class="tl wt main" class:chosen={build && selection === 0} data-tip={main.id ? `weapon:${main.id}` : undefined}><div class="fc"><div class="in">
        {@render inspect(0)}
        {#if main.id && main.img}<img class="wflat main" src={art(main.img)} alt="" />{:else if main.id}<img class="wf" src={art(weaponArt(main.id))} alt="" use:blade={{ angle: 64, inset: 22 }} />{/if}
        <span class="tg">MAIN</span><b class="nm">{main.name}<small>{main.note}</small></b>
        {#if main.maxUncap}<span class="stars">{#each Array(main.maxUncap) as _, k}<i class:on={k < main.uncap}>★</i>{/each}</span>{/if}
        <span class="el"><ElementMark el={main.element} size={18} /></span>
        {#if main.sl}<span class="sl">SL {main.sl}</span>{/if}
      </div></div></div>
      <div class="ggrid">
        {#each grid as w, i}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="tl wt" class:chosen={build && selection === i+1} data-tip={w.id ? `weapon:${w.id}` : undefined} class:om={w.omega} class:open={w.open} onclick={() => !real && w.open && toast("Added Heat of the Sun to slot 9")}><div class="fc"><div class="in">
            {@render inspect(i + 1)}
            {#if w.id && w.img}<img class="wflat" src={art(w.img)} alt="" />{:else if w.id}<img class="wf" src={art(weaponArt(w.id))} alt="" use:blade={{ blob: w.blob, inset: 14 }} />{/if}
            <span class="tg" class:add={w.open && !real} class:swap={w.swap}>{w.tag}</span>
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
    {#if build}
      <div class="pnh"><b>Selected equipment</b><span>Choose a slot</span></div>
      <div class="rack">
        {#each ["weapon", "summon"] as kind}
          <div class="eye">{kind === "weapon" ? "Weapons" : "Summons"}</div>
          <div class="strip" class:stones={kind === "summon"}>
            {#each items as item, i}
              {#if item.kind === kind}
                <button data-slot={item.slot} aria-pressed={selection === i} aria-label={item.role + " · " + item.name} data-tip={kind + ":" + item.id} onclick={() => selection = i}>
                  <img src={art(item.img)} alt="" onerror={e => e.currentTarget.setAttribute("hidden","")} />
                  <em aria-hidden="true">{item.name.split(" ").map(word => word[0]).join("").slice(0, 3)}</em>
                  <span>{item.slot === 0 ? "M" : kind === "summon" && item.slot === 1 ? "F" : kind === "weapon" ? i : item.slot}</span>
                </button>
              {/if}
            {/each}
          </div>
        {/each}
        {#key chosen}
          {#if chosen}
            <div class="item" aria-live="polite">
              <strong>{chosen.role} · {chosen.name}{chosen.copy_uid != null ? " #" + chosen.copy_uid : ""}</strong>
              <b>{chosen.kind === "weapon" ? "Grid effects" : "Summon effects"}</b>
              {#each contributions as message}<p>{message}</p>
              {:else}<p>No separate contribution reported.</p>{/each}
            </div>
          {/if}
        {/key}
      </div>
    {:else if real}
      <div class="pnh"><b>What changed from the wiki's grid</b><span>{changes.length ? `${changes.length} piece${changes.length === 1 ? "" : "s"}` : "nothing"}</span></div>
      <div class="pnb chg">
        {#each changes as c}
          <div class="cg">{#if c.how === "Swapped"}<p><span class="was">{c.wiki}</span> → <b>{c.name}</b></p><span>{c.why}</span>{:else if c.how === "Open"}<p><b>{c.wiki}</b></p><span>Nothing you own fits this slot.</span>{/if}</div>
        {:else}<p class="same">You own the whole grid and summons as the wiki ran them.</p>{/each}
      </div>
    {:else}
    <div class="pnh"><b>What the grid adds</b><span>vs. cap</span></div>
    <div class="pnb">
      {#each GRID_ADDS as a}
        <div class="ad"><b class:ok={a.good}>{a.v}</b><div><b>{a.t}</b><span>{a.s}</span></div><span class="gbar thin" class:ok={a.ok} style:--w="{a.fill}%"><i></i></span></div>
      {/each}
      <div class="tip"><i>!</i><span><b>Slot 9 is open:</b> Heat of the Sun (owned) adds about 6%.</span></div>
    </div>
    {/if}
  </div>

  <div class="panel spn">
    <div class="pnh"><b>Summons</b><span>{real ? "main, a friend's support, subs" : "140% Omega aura"}</span></div>
    <div class="srow">
      {#each summons as g, group}
        <div class="grp"><span class="eye">{g.label}</span><div>
          {#each g.items as s, i}
            {@const index = grid.length + 1 + [0, 2, 6][group] + i}
            <div class="tl sm {g.size}" class:chosen={build && selection === index} class:main={s.role === "MAIN"} data-tip="summon:{s.id}"><div class="fc"><div class="in">
              {@render inspect(index)}
              <img src={art(summonArt(s.id))} alt="" /><span class="shd"></span><span class="sheen"></span>
              <span class="sel"><ElementMark el={(real && s.id && real.reference?.elements[s.id]) || real?.element || "fire"} size={g.size === "ex" ? 15 : 17} /></span>
              <span class="lab"><small>{s.role}</small><b>{s.name}</b><span>{s.note}</span></span>
            </div></div></div>
          {/each}
        </div></div>
      {/each}
    </div>
  </div>
</div>

<style>
  .rack { display: flex; flex-direction: column; min-height: 0; padding: 10px 18px 14px; gap: 7px; }
  .strip { display: grid; grid-template-columns: repeat(10, minmax(0,1fr)); gap: 4px; }
  .strip.stones { grid-template-columns: repeat(8, minmax(0,1fr)); margin-bottom: 4px; }
  .strip button { position: relative; height: 46px; border-radius: 6px; border: 1px solid var(--edge-2); overflow: hidden; background: var(--tile); }
  .strip img { width: 100%; height: 100%; object-fit: contain; }
  .stones img { object-fit: cover; object-position: center 20%; }
  .strip em { display: none; }
  .strip :global(img[hidden] + em) { display: block; padding-bottom: 10px; font-size: 11px; font-weight: 900; }
  .strip span { position: absolute; bottom: 0; left: 0; min-width: 14px; font-size: 10px; font-weight: 800; border-radius: 0 5px 0 0; color: white; background: #142240e8; }
  .strip button:hover, .strip button[aria-pressed="true"] { border-color: var(--gold); box-shadow: 0 0 0 1px var(--gold); }
  .strip button[aria-pressed="true"] span { background: var(--gold-2); color: #382919; }
  .inspect { position: absolute; inset: 0; z-index: 4; width: 100%; }
  .tl.chosen > .fc, .tl:focus-within > .fc { background: var(--gold); }
  .tl.chosen, .tl:focus-within { filter: drop-shadow(0 0 6px #e0ad4a99); }
  .item { padding: 10px 12px; background: var(--card-2); border-radius: 12px; overflow-y: auto; overflow-wrap: anywhere; line-height: 1.4; font-size: 13px; }
  .item strong { display: block; font-size: 15px; }
  .item b { display: block; margin-top: 5px; font-size: 11px; color: var(--accent-text); text-transform: uppercase; }

  .gp { left: 40px; top: 0; width: 764px; height: 344px; }
  .gbody { display: flex; gap: 14px; padding: 14px 18px; }
  .gp.extra .gbody { padding: 12px 18px 10px; }
  .ggrid { display: grid; grid-template-columns: repeat(3, 182px); grid-auto-rows: 84px; gap: 10px 6px; }
  /* raids with additional weapon slots: shorter rows make room for the extra strip */
  .gp.extra .ggrid { grid-auto-rows: 74px; gap: 9px 6px; }
  .gp.extra .wt.main { height: 240px; }
  /* raids with extra weapon slots: twelve weapons as three rows of four */
  .gp.wide .ggrid { grid-template-columns: repeat(4, 137px); }
  .gp.wide .nm { font-size: 10px; }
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
  .wt > .fc, .sm > .fc { background: linear-gradient(160deg, #d8d2c4, #bcb5a5 55%, #a29b8b); }
  :global(:root[data-style$="dark"]) .wt:not(.om):not(.main):not(.open) > .fc, :global(:root[data-style$="dark"]) .sm:not(.big) > .fc { background: linear-gradient(160deg, #7a88a8, #3a4868 55%, #222c44); }
  .wt.om > .fc, .wt.main > .fc, .sm.big > .fc { background: linear-gradient(160deg, var(--gold-2), var(--gold) 55%, #9a6a1c); }
  .wt.open > .fc { background: var(--warn); }
  .wt:hover > .fc, .sm:hover > .fc { background: linear-gradient(160deg, #fff8e0, var(--gold-2) 40%, var(--gold)); }
  .wt .in, .sm .in { box-shadow: inset 0 0 0 1px #ffffff59; }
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
  .tg.swap { background: linear-gradient(180deg, #6fb8ff, #2f7fd6); color: #fff; }
  .chg { display: flex; flex-direction: column; gap: 8px; max-height: 268px; overflow-y: auto; }
  .cg p { font-weight: 700; color: var(--ink-2); } .cg b { color: var(--ink); font-weight: 850; }
  .cg .was { text-decoration: line-through; text-decoration-color: #c8432f99; color: var(--ink-3); }
  .cg > span { display: block; margin-top: 1px; font-size: 10.5px; font-weight: 600; color: var(--ink-3); line-height: 1.35; }
  .same { color: var(--ink-3); font-weight: 650; }
  .nosample { position: absolute; left: 50%; top: -2px; transform: translateX(-50%); z-index: 6; padding: 4px 12px; border-radius: 999px; font-size: 10.5px; font-weight: 750;
    color: var(--ink-2); background: var(--card); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--warn) 55%, var(--edge)), 0 4px 12px var(--shadow); white-space: nowrap; }
  .nosample b { color: var(--warn); }
  /* real teams use the game's weapon art as drawn: upright, centred, never rotated */
  .wflat { position: absolute; left: 50%; top: 46%; height: 112%; width: auto; max-width: 70%; object-fit: contain; transform: translate(-50%, -50%); }
  .wflat.main { height: 74%; max-width: 92%; top: 46%; }
</style>
