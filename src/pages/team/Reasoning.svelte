<script lang="ts">
  import { team } from "../../lib/current.svelte";
  import { tick } from "svelte";
  import { art } from "../../lib/art";
  import { portrait, blade } from "../../lib/fit";
  import { ui } from "../../lib/state.svelte";
  import { NEEDS, SLIP, WHY, ALT_ART, PARTY, weaponArt, summonArt } from "../../lib/sample";

  const active = $derived(ui.screen === "team" && ui.teamTab === 2);

  // First visit after a build: SIERO stamps its approval on the slip.
  let stamp = $state<"idle" | "waiting" | "down">("idle");
  $effect(() => {
    if (ui.freshBuild) stamp = "waiting";
  });
  $effect(() => {
    if (!active || stamp !== "waiting") return;
    const t = setTimeout(() => { stamp = "down"; ui.freshBuild = false; }, 650);
    return () => clearTimeout(t);
  });
  /** The character whose details are showing (stays put when a non-character line is hovered). */
  let person = $state("zeta");
  const why = $derived(WHY[ui.whyLine]);
  const detail = $derived(WHY[person]);

  let root: HTMLDivElement;
  const pieces: Record<string, HTMLElement> = {};
  const lines: Record<string, HTMLElement> = {};
  let thread = $state("");

  const target = $derived(SLIP.find((l) => l.id === ui.whyLine)?.target);

  function pick(id: string) {
    ui.whyLine = id;
    if (WHY[id]) person = id;
  }
  $effect(() => { if (WHY[ui.whyLine]) person = ui.whyLine; });

  // Draw the thread from the slip line to its piece. It follows them every frame for a
  // moment after a change, so it keeps up while the pieces and the tab are still moving.
  function drawThread(id: string, t: string) {
    const line = lines[id], piece = pieces[t];
    if (!line || !piece || !root) return;
    const r = root.getBoundingClientRect(), a = line.getBoundingClientRect(), b = piece.getBoundingClientRect(), s = ui.scale;
    const x1 = (a.right - r.left) / s, y1 = (a.top + a.height / 2 - r.top) / s;
    const x2 = (b.left + b.width / 2 - r.left) / s, y2 = (b.top - r.top) / s;
    thread = `M${x1},${y1} C${x1 + 120},${y1} ${x2},${y2 - 120} ${x2},${y2}`;
  }
  $effect(() => {
    const id = ui.whyLine, t = target, on = active;
    if (!on || !t) { thread = ""; return; }
    let frame = 0;
    const until = performance.now() + 800;
    const follow = () => { drawThread(id, t); if (performance.now() < until) frame = requestAnimationFrame(follow); };
    tick().then(() => (frame = requestAnimationFrame(follow)));
    return () => cancelAnimationFrame(frame);
  });

  const member = (key: string) => PARTY.find((m) => m.line === key)!;
  /** The slip's value for a piece: what it earned its spot with. */
  const gist = (key: string) => SLIP.find((l) => l.target === key && !l.na)?.v ?? "";
  /** Share of the team's damage an alternative keeps, from its change ("−9%" keeps 91%). */
  const keeps = (delta: string) => Math.max(0, 100 - (parseFloat(delta.replace("−", "")) || 0));
  // a real team gets its own reasoning; the sample keeps the slip layout
  const real = $derived(team());
  // kit lines without leftover wiki markup
  const clean = (l: string[] | undefined) => (l ?? []).filter((x) => !/[{}|]/.test(x));
</script>

<div class="tabpane" class:on={ui.teamTab === 2} bind:this={root}>
  {#if real}
    <!-- a real team: who does what and why, what the raid needs, what changed -->
    <div class="panel rr">
      <div class="pnh"><b>Who does what</b><span>{real.class}{real.mc_skills.length ? " · " + real.mc_skills.join(", ") : ""}</span></div>
      <div class="pnb rlist">
        {#each real.slots as s, i}
          {@const id = s.how === "Open" ? "" : s.id}
          <div class="rm">
            <span class="rp">{#if id}<img src={art(`npc_t_${id}.png`)} alt="" />{/if}</span>
            <div>
              <b>{s.how === "Open" ? s.wiki : s.name}</b><em>{(real.roles[id] ?? ["", false])[0] || "Pick"}{i >= 3 ? " · back row" : ""}</em>
              {#if s.how === "Swapped"}<span class="rs">In for {s.wiki}: {s.why}.</span>{:else if s.how === "Open"}<span class="rs">Nothing you own fits this slot.</span>{/if}
              {#if clean(real.kit[id]).length}<span class="rk">{clean(real.kit[id]).join(" · ")}</span>{/if}
            </div>
          </div>
        {/each}
      </div>
    </div>
    <div class="panel rq">
      <div class="pnh"><b>What this raid needs</b><span>{real.covered.length}/{real.covered.length + real.missing.length}</span></div>
      <div class="pnb">
        {#if real.covered.length + real.missing.length === 0}<p class="rnone">Nothing special: damage decides this one.</p>{/if}
        <div class="rneeds">{#each real.covered as a}<span class="ok">✓ {a.split("/")[0].replace(/_/g, " ")}</span>{/each}{#each real.missing as a}<span class="no">✕ {a.split("/")[0].replace(/_/g, " ")}</span>{/each}</div>
      </div>
    </div>
    <div class="panel rc">
      <div class="pnh"><b>Grid and summons</b><span>what changed</span></div>
      <div class="pnb rlist">
        {#each [...real.weapons, ...real.summons].filter((x) => x.how !== "Kept") as c}
          <p class="rchg">{#if c.how === "Swapped"}<b>{c.name}</b> in for {c.wiki}<span>{c.why}</span>{:else if c.how === "Open"}<b>{c.wiki}</b><span>nothing owned fits</span>{/if}</p>
        {:else}<p class="rnone">Every weapon and summon as planned.</p>{/each}
      </div>
    </div>
  {:else}
  <div class="slip" class:thump={stamp === "down"}>
    <h3>TEAM APPRAISAL</h3><div class="s2">by Siero · No. 0147 · Tiamat Omega</div>
    <div class="hr"></div>
    {#each SLIP as l}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="ln" class:on={ui.whyLine === l.id} class:na={l.na} bind:this={lines[l.id]} onmouseenter={() => pick(l.id)}>
        <span class="k">{l.k}</span><span class="d"></span><span class="v">{l.v}</span>
      </div>
      {#if ui.whyLine === l.id}
        <div class="whyl">{why ? why.why : "Hover a character line to see what they bring and what happens if you swap them."}</div>
      {/if}
    {/each}
    <div class="hr"></div>
    <div class="tot"><span>MVP CHANCE</span><span>high</span></div>
    <div class="tot small"><span>vs. your last team</span><span>+18% damage</span></div>
    <div class="stamp" class:hidden={stamp === "waiting"} class:down={stamp === "down"}><div><small>APPRAISED</small>FULL<br />AUTO<small>OK</small></div></div>
  </div>

  <div class="panel rn"><div class="pnh"><b>What this raid needs</b><span>Tiamat Omega</span></div>
    <div class="needs">
      {#each NEEDS as n}<div class="nd" class:warn={n.warn}><i>{n.warn ? "!" : "✓"}</i><div><b>{n.t}</b><span>{n.s}</span></div></div>{/each}
    </div>
  </div>

  <div class="panel rp"><div class="pnh"><b>The pieces</b><span>hover a line on the slip</span></div>
    <div class="pieces">
      {#each ["mc", "zeta", "shiva", "michael"] as key}
        {@const m = member(key)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="tl pc" class:lit={active && target === key} bind:this={pieces[key]} onclick={() => pick(key)} title="Why {m.name}?"><div class="fc"><div class="in">
          <img class="face" src={art(m.img)} alt="" use:portrait={{ zoom: 1.15, lift: .09 }} /><span>{m.name}<small class="gist">{gist(key)}</small></span>
          <em class="pcode">{m.code.replace(" · LEAD", "")}</em>
        </div></div>{#if m.code.includes("LEAD")}<i class="crown" title="Leads the team"></i>{/if}</div>
      {/each}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="tl pc wide wpn" class:lit={active && target === "grid"} bind:this={pieces.grid} onclick={() => pick("grid")} title="Why this grid?"><div class="fc"><div class="in">
        <img class="wf" src={art(weaponArt("1040902700"))} alt="" use:blade={{ inset: 12 }} /><span>Grid<small class="gist">{gist("grid")}</small></span>
      </div></div></div>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="tl pc wide" class:lit={active && target === "sum"} bind:this={pieces.sum} onclick={() => pick("sum")} title="Why these summons?"><div class="fc"><div class="in">
        <img class="cov" src={art(summonArt("2040034000"))} alt="" /><span>Summons<small class="gist">{gist("sum")}</small></span>
      </div></div></div>
    </div>
  </div>

  <div class="panel rb"><div class="pnh"><b>What {detail.name} brings</b><span>for this raid</span></div>
    <div class="pnb">
      {#each detail.brings as [v, t]}<div class="br"><b class:t={v.length > 4 && !v.endsWith("%")} class:pct={v.endsWith("%")}>{#if v.endsWith("%")}{v.slice(0, -1)}<small>%</small>{:else}{v}{/if}</b><span>{t}</span></div>{/each}
    </div>
  </div>

  <div class="panel ra"><div class="pnh"><b>{detail.classes ? "Other classes you could use" : `If you swap ${detail.name} out`}</b><span>damage change</span></div>
    <div class="alts">
      {#each detail.alts as [key, delta] (person + key)}
        {#if detail.classes}
          <div class="tl at"><div class="fc"><div class="in">
            <img class="face" src={art(`class_${key.toLowerCase().replace(/ /g, "_")}.png`)} alt="" use:portrait={{ zoom: 1.1, lift: .09 }} /><span class="sh"></span>
            <span class="kind">Class</span>
            <span class="cap"><b>{key}</b><span class="keep" title="Keeps {keeps(delta)}% of the damage"><i style:width="{keeps(delta)}%"></i></span><em>{delta}</em></span>
          </div></div></div>
        {:else}
          {@const a = ALT_ART[key]}
          <div class="tl at" class:no={delta === "no"}><div class="fc"><div class="in">
            <img class="face" src={art(a.img)} alt="" use:portrait={{ zoom: 1.1, lift: .09 }} /><span class="sh"></span>
            {#if delta === "no"}<span class="kind lock">🔒︎ Not owned</span>{/if}
            <span class="cap"><b>{a.name}</b>{#if delta !== "no"}<span class="keep" title="Keeps {keeps(delta)}% of the damage"><i style:width="{keeps(delta)}%"></i></span>{/if}<em>{delta === "no" ? "NOT OWNED" : delta}</em></span>
          </div></div></div>
        {/if}
      {/each}
    </div>
  </div>

  <div class="panel rj">
    <b>How SIERO judged it</b>
    <div class="stack"><i class="a" style:width="50%">Damage for MVP · 50%</i><i class="b" style:width="35%">Safety on auto · 35%</i><i class="c" style:width="15%">Cost</i></div>
    <span class="always">✓ Only what you own</span>
  </div>

  <svg class="thread"><path d={thread} /></svg>
  {/if}
</div>

<style>
  .slip { position: absolute; left: 50px; top: 8px; width: 370px; height: 540px; padding: 26px 26px; transform: rotate(-.6deg); border-radius: 6px;
    background: radial-gradient(120% 80% at 50% 0%, #fffaf0, #f6ecd6); font-family: "Cascadia Mono", Consolas, monospace; font-size: 11.5px; line-height: 1.65; color: #2a2320;
    box-shadow: inset 0 0 0 8px #fbf3e2, inset 0 0 0 9px #d6b874, inset 0 0 0 11px #fbf3e2, inset 0 0 0 12px #e6d3a6, 0 2px 4px #0002, 0 24px 50px #0004; }
  .slip::before { content: "◆"; position: absolute; left: 50%; top: 2px; transform: translateX(-50%); font-size: 10px; color: #c99a3a; background: #fbf3e2; padding: 0 6px; font-family: system-ui; }
  .slip h3 { text-align: center; font-size: 13px; letter-spacing: .24em; color: #5a3f12; } .s2 { text-align: center; font-size: 10.5px; color: #2a232099; }
  .hr { border-top: 1.5px dashed #2a232050; margin: 10px 0; }
  .ln { display: flex; gap: 4px; padding: 1px 5px; margin: 0 -5px; border-radius: 4px; cursor: pointer; white-space: nowrap; }
  .k { font-weight: 700; } .d { flex: 1; overflow: hidden; color: #2a232050; } .d::before { content: "......................................................."; }
  .ln:hover, .ln.on { background: #e0ad4a3d; } .ln.na .v { color: #c8432f; }
  .whyl { margin: 3px 0 4px 8px; padding-left: 8px; border-left: 2px solid #c8432f; font-size: 10.5px; line-height: 1.45; color: #2a2320b0; white-space: normal; }
  .tot { display: flex; justify-content: space-between; font-weight: 800; font-size: 13px; } .tot.small { font-size: 11.5px; font-weight: 700; }
  .stamp { position: absolute; right: 26px; bottom: 26px; width: 92px; height: 92px; border-radius: 50%; border: 3px double #c8432f; color: #c8432f; display: grid; place-items: center; text-align: center;
    font-family: "Inter Variable", sans-serif; font-weight: 850; font-size: 11px; letter-spacing: .1em; line-height: 1.15; transform: rotate(-14deg); opacity: .8; mix-blend-mode: multiply; }
  .stamp small { display: block; font-size: 8px; letter-spacing: .16em; }
  .stamp.hidden { opacity: 0; }
  /* the stamp comes down from above, hits the paper, bounces once and settles */
  .stamp.down { animation: stampdown .62s cubic-bezier(.2, .7, .3, 1) both; }
  .stamp.down::after { content: ""; position: absolute; inset: -6px; border-radius: 50%; border: 2px solid #c8432f; opacity: 0; animation: inkring .7s .3s ease-out; }
  @keyframes stampdown {
    0% { opacity: 0; transform: rotate(-32deg) scale(2.6); }
    45% { opacity: .95; transform: rotate(-12deg) scale(.9); }
    62% { transform: rotate(-15deg) scale(1.05); }
    100% { opacity: .8; transform: rotate(-14deg) scale(1); }
  }
  @keyframes inkring { 0% { opacity: .5; transform: scale(.9); } 100% { opacity: 0; transform: scale(1.45); } }
  :global(.thump) { animation: thump .32s .27s ease-out; }
  @keyframes thump { 0%, 100% { translate: 0 0; } 30% { translate: 0 3px; } 60% { translate: 1px -1px; } }

  .rn { left: 470px; right: 40px; top: 0; height: 104px; }
  .needs { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; padding: 12px 18px; }
  .nd { display: flex; gap: 9px; align-items: flex-start; }
  .nd i { flex: none; width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; font-style: normal; font-size: 11px; font-weight: 900; color: #fff; background: var(--good); }
  .nd.warn i { background: var(--warn); }
  .nd b { display: block; font-weight: 800; font-size: 12px; } .nd span { color: var(--ink-2); font-size: 10.5px; font-weight: 550; }
  .rp { left: 470px; right: 40px; top: 114px; height: 180px; }
  .pieces { display: flex; gap: 2px; padding: 12px 18px; }
  .pc { width: 106px; height: 108px; }
  .pc.wide { width: 140px; }
  .pc .in { background: linear-gradient(180deg, #ffe1d2, #d9603e); }
  .pc.wpn .in { background: radial-gradient(70% 100% at 50% 55%, #ff6a3d40, transparent 75%), var(--tile); }
  .pc img.cov { width: 100%; height: 100%; object-fit: cover; object-position: center 18%; transform: scale(1.25); transform-origin: center 25%; }
  .pc .in > span { position: absolute; left: 0; right: 0; bottom: 0; padding: 14px 14px 6px; font-size: 10.5px; font-weight: 850; color: #fff; background: linear-gradient(180deg, transparent, #0a1422cc); }
  .pc.wpn .in > span { color: var(--ink); background: none; text-shadow: 0 0 6px var(--panel); }
  /* the chosen pieces: a gold rim, their slot, a crown on the lead, and the value that earned the spot */
  .pc > .fc { background: linear-gradient(160deg, var(--gold-2), var(--gold) 55%, #9a6a1c); }
  .pc:hover > .fc, .pc.lit > .fc { background: linear-gradient(160deg, #fff, #ffe9a8 40%, var(--gold-2)); }
  .gist { display: block; margin-top: 1px; font-size: 9px; font-weight: 800; letter-spacing: .02em; color: #ffd98a; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pc.wpn .gist { color: var(--gold-ink); }
  .pcode { position: absolute; left: calc(var(--k) + 6px); top: 6px; z-index: 1; font-style: normal; font-size: 8.5px; font-weight: 850; letter-spacing: .1em; padding: 1px 5px; border-radius: 4px;
    color: #fff; background: #0a1422a6; box-shadow: 0 0 0 1px var(--gold-2); }
  .crown { position: absolute; left: 50%; top: -6px; width: 13px; height: 13px; margin-left: -6.5px; transform: rotate(45deg); border-radius: 3px; z-index: 3;
    background: radial-gradient(circle at 35% 30%, #fff, var(--gold-2) 45%, var(--gold) 85%); border: 1.5px solid #fff; box-shadow: 0 0 10px #ffd98a, 0 0 0 1px #9a6a1c66; }
  .rb { left: 470px; width: 330px; top: 304px; height: 196px; display: flex; flex-direction: column; }
  .rb > .pnb { flex: 1; display: flex; flex-direction: column; justify-content: center; padding-top: 6px; padding-bottom: 10px; }
  .br { position: relative; display: flex; align-items: center; gap: 12px; padding: 7px 8px 7px 16px; border-radius: 10px; transition: background .2s; }
  .br + .br { margin-top: 2px; }
  .br:hover { background: var(--card-2); }
  .br::before { content: ""; position: absolute; left: 3px; top: 50%; width: 6px; height: 6px; margin-top: -3px; transform: rotate(45deg); background: linear-gradient(135deg, var(--gold-2), var(--gold)); }
  /* values sit centred on a soft pill, so "+20%", "2/3" and "High" all line up */
  .br b { width: 72px; flex: none; text-align: center; padding: 3px 0; border-radius: 8px; font-size: 19px; font-weight: 850; letter-spacing: -.02em; font-variant-numeric: tabular-nums;
    background: color-mix(in srgb, var(--gold) 12%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--gold) 30%, transparent); }
  .br b.t { font-size: 13px; letter-spacing: 0; color: var(--warn); }
  /* percentages line up on the % sign: numbers end at the same spot whatever their sign */
  .br b.pct { text-align: right; padding-right: 16px; }
  .br b.pct small { position: absolute; margin-left: 1px; font-size: 13px; font-weight: 800; line-height: 1.9; opacity: .75; }
  .br b { position: relative; }
  .br span { font-weight: 650; color: var(--ink-2); }
  .ra { left: 812px; right: 40px; top: 304px; height: 196px; }
  .alts { display: flex; gap: 4px; padding: 12px 18px; }
  .at { width: 124px; height: 120px; animation: pop .35s var(--ease); }
  @keyframes pop { from { opacity: 0; transform: translateY(6px); } }
  .at .in { background: linear-gradient(180deg, #ffe1d2, #d9603e); }
  /* the alternatives: a silver rim (not picked), what kind they are, and how much damage each keeps */
  .at > .fc { background: linear-gradient(160deg, #d3d8e0, #b4bac6 50%, #8d94a3); }
  .kind { position: absolute; left: calc(var(--k) + 6px); top: 6px; z-index: 1; font-size: 8.5px; font-weight: 850; letter-spacing: .1em; text-transform: uppercase; padding: 1px 5px; border-radius: 4px;
    color: #fff; background: #0a1422a6; box-shadow: 0 0 0 1px #dfe3ea; }
  .kind.lock { letter-spacing: .04em; }
  .keep { display: block; height: 4px; margin: 3px 14px 0 0; border-radius: 2px; background: #ffffff33; overflow: hidden; }
  .keep i { display: block; height: 100%; border-radius: 2px; background: linear-gradient(90deg, #ffe3a6, #e0ad4a); }
  .sh { position: absolute; inset: 0; background: linear-gradient(180deg, transparent 40%, #0a1422d9); }
  .cap { position: absolute; left: 14px; right: 12px; bottom: 7px; color: #fff; }
  .cap b { display: block; font-size: 12px; font-weight: 850; }
  /* the damage change as a corner ribbon, red for a loss */
  .cap em { position: absolute; right: 2px; bottom: 86px; font-style: normal; font-size: 10px; font-weight: 850; padding: 2px 7px; border-radius: 4px;
    color: #fff; background: linear-gradient(180deg, #e2584a, #a8291c); box-shadow: 0 2px 6px #0005, inset 0 1px 0 #fff5; }
  .at.no { filter: grayscale(1) drop-shadow(0 8px 12px var(--shadow)); opacity: .55; }
  .at.no .cap em { background: #4a4f5c; font-size: 9px; letter-spacing: .06em; }
  .rj { left: 470px; right: 40px; top: 510px; height: 62px; display: flex; align-items: center; gap: 16px; padding: 0 18px; }
  .rj > b { font-size: 13px; font-weight: 850; white-space: nowrap; }
  .stack { flex: 1; display: flex; height: 28px; border-radius: 9px; overflow: hidden; }
  /* gilded, like the bars: gold frame with angled ends, two-tone segments */
  .stack { padding: 2px; border-radius: 0 !important; clip-path: polygon(9px 0, 100% 0, calc(100% - 9px) 100%, 0 100%);
    background: linear-gradient(180deg, #f2cd72, #c9952f 55%, #9c6a16); gap: 2px; }
  .stack i:first-child { padding-left: 16px; clip-path: polygon(8px 0, 100% 0, 100% 100%, 0 100%); }
  .stack i:last-child { clip-path: polygon(0 0, 100% 0, calc(100% - 8px) 100%, 0 100%); }
  .stack i { position: relative; display: flex; align-items: center; padding-left: 12px; font-style: normal; font-weight: 750; font-size: 11px; color: #fff; white-space: nowrap; overflow: hidden; text-shadow: 0 1px 1px #0005; }
  .stack i::before { content: ""; position: absolute; left: 0; right: 0; top: 0; height: 42%; pointer-events: none; background: #ffffff55; }
  .stack .a { background: var(--meter); } .stack .b { background: linear-gradient(90deg, #3fcf8e, var(--good)); } .stack .c { background: var(--ink-3); }
  .always { font-weight: 750; color: var(--good); white-space: nowrap; }
  .rr { left: 40px; top: 0; width: 600px; bottom: 24px; display: flex; flex-direction: column; }
  .rq { left: 656px; right: 40px; top: 0; height: 150px; }
  .rc { left: 656px; right: 40px; top: 160px; bottom: 24px; display: flex; flex-direction: column; }
  .rlist { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 8px; }
  .rm { display: flex; gap: 12px; align-items: flex-start; }
  .rp { flex: none; width: 46px; height: 58px; border-radius: 8px; overflow: hidden; background: var(--tile); box-shadow: inset 0 0 0 1.5px var(--gold); }
  .rp img { width: 100%; display: block; }
  .rm b { font-size: 13px; font-weight: 850; } .rm em { margin-left: 8px; font-style: normal; font-size: 10px; font-weight: 800; color: var(--gold-ink); text-transform: uppercase; letter-spacing: .06em; }
  .rs, .rk { display: block; font-size: 11px; font-weight: 600; color: var(--ink-2); line-height: 1.4; margin-top: 2px; }
  .rk { color: var(--ink-3); }
  .rneeds { display: flex; flex-wrap: wrap; gap: 5px; }
  .rneeds span { font-size: 10.5px; font-weight: 750; padding: 2px 8px; border-radius: 999px; text-transform: capitalize; }
  .rneeds .ok { color: #1f7a48; background: color-mix(in srgb, var(--good) 16%, transparent); }
  .rneeds .no { color: #a8291c; background: #e2584a1f; }
  .rchg { font-size: 11.5px; font-weight: 650; color: var(--ink-2); } .rchg b { color: var(--ink); }
  .rchg span { display: block; font-size: 10.5px; color: var(--ink-3); }
  .rnone { color: var(--ink-3); font-weight: 650; }
  .rr .pnh span { max-width: 360px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .rr .pnh b { white-space: nowrap; }
</style>
