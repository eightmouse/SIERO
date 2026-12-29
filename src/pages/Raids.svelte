<script lang="ts">
  import ElementMark from "../lib/components/ElementMark.svelte";
  // Raids with no single element: a bar in all six element colours.
  /** Long host costs (several items) shown as the first two, with the rest on hover. */
  function shortCost(c: string | null | undefined): { text: string; more: number } {
    const parts = (c ?? "").split(/,\s*/).filter(Boolean);
    return parts.length <= 2 ? { text: parts.join(", "), more: 0 } : { text: parts.slice(0, 2).join(", "), more: parts.length - 2 };
  }
  const ANY = "linear-gradient(180deg, var(--fire), var(--water), var(--earth), var(--wind), var(--light), var(--dark))";
  import { onMount } from "svelte";
  import { art } from "../lib/art";
  import { ui } from "../lib/state.svelte";
  import { inApp, type Raid, type RaidStates } from "../lib/api";
  import ScrollRail from "../lib/components/ScrollRail.svelte";
  import { builder, generate, sampleAllowed, sourceNow, type Source } from "../lib/current.svelte";
  import { choices, loadChoices } from "../lib/account.svelte";
  onMount(() => { if (inApp) void loadChoices(); });
  onMount(loadProfiles);
  const profiles = $derived(encounters.profiles);
  const message = $derived(encounters.message);
  import { BOSS_ART, BEATS, READY_TEXT, type El } from "../lib/sample";
  import { raids, loadRaids, raidById, groups, groupLabel, readiness, raidThumb, encounters, loadProfiles, PLAN_LABEL as planLabel } from "../lib/raids.svelte";

  const FILTERS: [string, string][] = [["all", "All"], ["fire", "Fire"], ["water", "Water"], ["earth", "Earth"], ["wind", "Wind"], ["light", "Light"], ["dark", "Dark"], ["ready", inApp ? "Builder" : "Ready for me"]];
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
  // How far the art header has folded (0 tall, 1 strip), from the details' scroll.
  const FOLD = 56;
  let list = $state<HTMLDivElement>();
  let scroller = $state<HTMLDivElement>();
  let collapse = $state(0);
  /** 1 while more details lie below the fold, easing to 0 at the end. */
  let more = $state(0);
  function measure(scrolled: number, left: number) {
    collapse = Math.min(1, scrolled / FOLD);
    more = Math.min(1, left / 24);
  }
  // Each raid opens at the top.
  $effect(() => { ui.pick; if (scroller) scroller.scrollTop = 0; });

  /** Where and when a disagreeing value was seen, in player terms. */
  const sourceName = (o: { source: string; observed_at: string | null }) =>
    o.source === "pack_snapshot" ? "Earlier snapshot" : o.observed_at
      ? `Page checked ${new Date(o.observed_at).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" })}` : "Checked page";
  /** Joining terms: one line, or one per source when the sources disagree. */
  function joining(r: Raid, st: RaidStates | undefined): { text: string; source?: string }[] {
    const line = (cost: string | number | null | undefined, players: string | number | null | undefined) =>
      [cost, players ? `up to ${players}` : ""].filter(Boolean).join(" · ");
    const cost = st?.join_cost?.conflict, players = st?.players?.conflict;
    if (!cost && !players) return r.join_cost || r.players ? [{ text: line(r.join_cost, r.players) }] : [];
    const all = [...(cost ?? []), ...(players ?? [])];
    return [...new Set(all.map((o) => o.source))].map((source) => ({ source: sourceName(all.find((o) => o.source === source)!),
      text: line(cost ? cost.find((o) => o.source === source)?.value : r.join_cost, players ? players.find((o) => o.source === source)?.value : r.players) }));
  }
  const boss = $derived(raidById(ui.pick) ?? raids.list[0]);
  const profile = $derived(boss && profiles[boss.id]);
  $effect(() => {
    if (profile?.plans.length && !profile.plans.includes(builder.plan)) builder.plan = profile.plans[0];
  });
  const el = $derived(((boss?.element ?? "any") === "any" ? "none" : boss!.element) as El);
  const shown = (e: string | null, ready: string) => filter === "all" || filter === e || (filter === "ready" && ready === "g");
  const elName = (e: El) => (e === "none" ? "Mixed / none" : e[0].toUpperCase() + e.slice(1));
  const hp = (n: number | null) => (n ? (n >= 1e9 ? `${(n / 1e9).toFixed(2)}B` : `${Math.round(n / 1e6)}M`) : "?");
</script>

<section class="screen" class:on={ui.screen === "raids"}>
  <div class="f-head">
    <div><h2 class="ptitle">Pick a raid</h2><p>{inApp ? "Green dots mark the raids SIERO can build a team for." : "Everyday raids first, endgame further down. The dot shows how ready you are."}</p></div>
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
    <div class="lwrap">
    <div class="tiers" bind:this={list}>
      {#each grouped as g}
        <div class="tier">
          <div class="alt"><b>{groupLabel(g.name)}</b><span>{g.level}</span></div>
          <div class="bosses">
            {#each g.raids as r}
              {@const ready = inApp ? (profiles[r.id] ? "g" : "x") : readiness(r)}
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
    <ScrollRail target={list} right={3} />
    </div>
    {#if inApp}
      <div class="legend"><span><span class="rd g"></span>Builder available</span><span><span class="rd x"></span>Not available yet</span></div>
    {:else}
      <div class="legend"><span><span class="rd g"></span>You can clear this well</span><span><span class="rd a"></span>Workable, a few gaps</span><span><span class="rd x"></span>Not yet</span></div>
    {/if}
  </div>

  {#if boss}
    {@const ready = readiness(boss)}
    {@const honors = boss.blue_honors}
    {@const share = boss.blue_pct}
    {@const host = shortCost(boss.host_cost)}
    {@const st = boss.states}
    {@const rec = st?.honors_rec}
    {@const worked = share ? "" : st?.blue_pct?.derived ?? ""}
    {@const join = joining(boss, st)}
    <aside class="dossier panel" style:--c={collapse} style:--more={more}>
      <!-- The art header starts tall and folds to a strip as the details scroll; the build
           button stays pinned below the scrolling details. -->
      <div class="dart">
        {#key boss.id}
          {#if BOSS_ART[boss.id]}<img class="wide" src={art(BOSS_ART[boss.id])} alt="" />
          {:else if boss.image}
            <!-- The raid art is a 180 x 126 banner card: full width, cropped above its difficulty ribbon. -->
            <img class="card" src={art(raidThumb(boss))} alt="" />
          {/if}
        {/key}
      </div>
      {#if boss.unlock}
        <button class="unl" aria-label="How to unlock">?<span class="pop" role="tooltip"><b>How to unlock</b>{boss.unlock}</span></button>
      {/if}
      <div class="dwrap">
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="dscroll" bind:this={scroller} tabindex="0" aria-label="Raid details">
      <div class="dspace" aria-hidden="true"></div>
      <div class="dbody">
        <h3>{boss.name.replace(/ \((Impossible|Hard)\)$/, "")}</h3>
        <div class="dmeta">
          <span class="tag">{#if el !== "none"}<ElementMark {el} size={15} />{/if}{elName(el)}</span>
          {#if boss.level}<span class="tag">Lv {boss.level}</span>{/if}
          <span class="tag">{groupLabel(boss.category)}</span>
        </div>
        {#if inApp}
          <div class="ready"><b>{!profile ? "Builder not available" : sourceNow() === "inventory" ? "From your Inventory" : profile.inventory_label ?? "Test inventory"}</b><p>{profile?.advice.replace("alongside CA or", "alongside charge attacks or").replace("damage skills", "DMG skills") ?? message}</p>
            {#if profile && sampleAllowed()}
              <label>Build from (review build only) <select value={sourceNow()} disabled={builder.pending || !!ui.reveal} onchange={(e) => (builder.source = e.currentTarget.value as Source)}>
                <option value="inventory">Your Inventory</option><option value="sample">Test inventory</option>
              </select></label>
            {/if}
            {#if profile && sourceNow() === "inventory" && choices.data?.full_auto_filter}
              <label class="fa"><input type="checkbox" bind:checked={builder.fullAuto} disabled={builder.pending || !!ui.reveal} />Full Auto filter</label>
              <p>Skip reviewed character skills that may need manual input. Timing and clears are unverified.</p>
            {/if}
            {#if profile?.plans.length}
              <label>Strategy <select bind:value={builder.plan} disabled={builder.pending || !!ui.reveal}>
                {#each profile.plans as plan}<option value={plan}>{planLabel[plan]}</option>{/each}
              </select></label>
            {/if}
          </div>
        {:else}
          <div class="ready"><b><span class="rd {ready}"></span>{READY_TEXT[ready][0]}</b><p>{READY_TEXT[ready][1]}</p></div>
        {/if}
        <div class="dline"><span>Boss HP</span><b>{hp(boss.hp)}</b></div>
        <div class="dline"><span>Element advantage</span><b>{BEATS[el]}</b></div>
        <!-- Chest, hosting and joining details. A missing value reads "not published" when the
             checked source has no figure and "not recorded" when nobody has looked: never
             zero, never "none required". The minimum and the recommended honors are
             independent figures and always named. -->
        <div class="blue" class:unrec={!honors && !share && !rec && !worked} title={honors || share || rec || worked ? "Blue chests drop by chance. The minimum makes one close to guaranteed by boss HP alone; the recommended figure should normally be enough." : undefined}>
          <span class="bi"></span>
          <div>
            {#if honors}
              <b>≈ {honors.toLocaleString("en-US")} honors</b><small>minimum for a near-sure blue chest{share ? ` · ${share} of the fight` : ""}</small>
              {#if rec}<small class="rec"><b>{rec.toLocaleString("en-US")}</b> recommended</small>{/if}
            {:else if rec}
              <b>{rec.toLocaleString("en-US")} honors</b><small>recommended for a blue chest{share ? ` · ${share} of the fight` : worked ? ` · works out to ${worked} of the fight` : ""}</small>
            {:else if share || worked}
              <b>≈ {share || worked} of the fight</b><small>{share ? "for a near-sure blue chest" : "worked out, not stated by the source"} · honors {st?.blue_honors?.unpublished ? "not published" : "not recorded"}</small>
            {:else}
              <b>Blue chest honors</b><small>{st?.blue_honors?.unpublished ? "not published for this raid" : "not recorded for this raid"}</small>
            {/if}
          </div>
        </div>
        <div class="meta">
          <div class="hrow"><span>Host</span>{#if boss.host_cost}<b>{host.text}</b>{:else}<b class="unrec">{st?.host_cost?.unpublished ? "not published" : "not recorded"}</b>{/if}
            {#if host.more && boss.host_cost}<button class="more">+ {host.more} more<span class="pop" role="tooltip"><b>To host</b>{#each boss.host_cost.split(/,\s*/) as part}<i>{part}</i>{/each}</span></button>{/if}</div>
          <div class="join"><span>Join</span><div>
            {#if join.length > 1}<em>Sources disagree</em>{/if}
            {#each join as j}<b>{j.text}{#if j.source}<small>{j.source}</small>{/if}</b>{:else}<b class="unrec">{st?.join_cost?.unpublished ? "not published" : "not recorded"}</b>{/each}
          </div></div>
        </div>
      </div>
      </div>
      <ScrollRail target={scroller} top={160} onmeasure={measure} />
      </div>
      <div class="dfoot">
        <button class="btn dark big" aria-busy={builder.pending} disabled={builder.pending || !!ui.reveal} onclick={() => generate(boss.id)}>{builder.showActivity ? "Building…" : "Build my team →"}</button>
      </div>
    </aside>
  {/if}
</section>

<style>
  .f-head { position: absolute; left: 40px; right: 40px; top: 20px; display: flex; align-items: flex-end; }
  .f-head h2 { font-size: 30px; font-weight: 850; letter-spacing: -.03em; }
  .f-head p { color: var(--ink-2); margin-top: 3px; font-weight: 550; }
  .chips { margin: 0 0 9px auto; display: flex; gap: 6px; }
  .chip { display: flex; align-items: center; gap: 6px; white-space: nowrap; padding: 7px 12px; border-radius: 999px; font-weight: 700; background: var(--card); border: 1px solid var(--edge); color: var(--ink-2); transition: .25s;
    box-shadow: inset 0 1px 0 var(--hi), 0 3px 10px var(--shadow); }
  .chip:not(.on):hover { color: var(--ink); border-color: color-mix(in srgb, var(--gold) 70%, var(--edge)); transform: translateY(-1px); }
  .chip.on { background: var(--btn); color: var(--btn-ink); border: 1px solid var(--btn-edge); text-shadow: 0 1px 0 var(--btn-edge); }
  .tierpanel { left: 40px; top: 92px; width: 884px; bottom: 24px; display: flex; flex-direction: column; }
  .lwrap, .dwrap { position: relative; flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .tiers { flex: 1; min-height: 0; overflow-y: auto; padding: 0 20px; scrollbar-width: none; }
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
  /* Art header: 144px tall at rest (the card's whole subject at panel width), folding by
     FOLD px to an 88px strip as the details scroll. It lies over the top of the scroll area,
     which begins with an equal spacer, so the details meet its lower edge while it folds.
     The art fades to transparent and the details fade out beneath it: no stacked panel
     colour, so no seam along its edge. */
  .dossier { --h: calc(144px - 56px * var(--c)); }
  .dart { position: absolute; left: 0; right: 0; top: 0; z-index: 2; height: var(--h); overflow: hidden; pointer-events: none;
    -webkit-mask: linear-gradient(180deg, #000 calc(100% - 44px), transparent); mask: linear-gradient(180deg, #000 calc(100% - 44px), transparent); }
  .dart img { position: absolute; animation: fade .35s ease; transform: translateY(calc(var(--c) * -56px)); }
  /* source x 3–177 fills the width; y 2–86 (above the ribbon) fills the height. Folded, the
     strip shows the art's middle band, where the subjects' faces sit. */
  .dart img.card { width: calc(100% * 180 / 174); left: calc(-100% * 3 / 174); top: -3px; }
  /* 600 x 300 key art: keep the boss and its rider, leave out the logo and title text */
  .dart img.wide { width: 444px; left: 0; top: -20px; }
  @keyframes fade { from { opacity: 0; } }
  /* faded where it meets the art, and at the bottom while there is more to read */
  .dscroll { position: relative; flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; scrollbar-width: none; outline: none;
    -webkit-mask: linear-gradient(180deg, transparent calc(var(--h) - 18px), #000 calc(var(--h) + 2px), #000 calc(100% - 26px * var(--more)), transparent); mask: linear-gradient(180deg, transparent calc(var(--h) - 18px), #000 calc(var(--h) + 2px), #000 calc(100% - 26px * var(--more)), transparent); }
  .dscroll:focus-visible { box-shadow: inset 0 0 0 2px var(--focus); border-radius: 24px 24px 0 0; }
  .dspace { height: 144px; }
  .dbody { padding: 4px 18px 12px; display: flex; flex-direction: column; }
  .dfoot { flex: none; padding: 10px 18px 18px; box-shadow: 0 -1px 0 var(--edge-2); }
  .dfoot .btn { width: 100%; justify-content: center; }
  .dfoot .btn:active, .dfoot .btn:disabled { transform: scale(.98); box-shadow: inset 0 2px 6px #0003; cursor: progress; }
  .ready label.fa { display: flex; align-items: center; cursor: pointer; }
  .fa input { appearance: auto; width: 15px; height: 15px; }
  .ready label { display: grid; gap: 5px; margin-top: 10px; font-weight: 800; color: var(--ink-2); }
  select { width: 100%; padding: 8px 12px; border: 1px solid var(--gold); border-radius: 10px;
    background: var(--tile); color: var(--ink); font: inherit; font-size: 13px; cursor: pointer;
    box-shadow: inset 0 1px var(--hi), inset 0 0 0 3px var(--edge-2), 0 3px 8px var(--shadow); }
  select:disabled { opacity: .7; cursor: progress; }
  select:enabled:hover, select:open { box-shadow: inset 0 1px var(--hi), 0 0 0 2px #e0ad4a66; }
  select:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  /* Keep the browser's selection, keyboard and light-dismiss behavior. */
  @supports (appearance: base-select) {
    select, select::picker(select) { appearance: base-select; }
    select::picker-icon { content: ""; width: 7px; height: 7px; margin: 2px 2px 0 auto; border: solid var(--accent-text); border-width: 0 2px 2px 0; transform: rotate(45deg); }
    select:open::picker-icon { transform: translateY(3px) rotate(225deg); }
    select::picker(select) { position-area: block-end span-inline-end; position-try-order: normal; position-try-fallbacks: flip-block; margin-block: 4px; padding: 5px; border: 1px solid var(--gold); border-radius: 12px;
      background: var(--overlay); color: var(--ink); box-shadow: inset 0 0 0 2px var(--edge-2), 0 10px 24px #060e253d; }
    option { display: flex; gap: 8px; padding: 9px 10px; border-radius: 7px; cursor: pointer; font-weight: 700; }
    option::checkmark { content: "◆"; color: var(--gold-2); text-shadow: 0 1px 2px #0008; }
    option:checked { color: #fff; background: linear-gradient(#304874, #16223f); box-shadow: inset 0 0 0 1px var(--gold); }
    option:not(:checked):hover { background: color-mix(in srgb, var(--gold) 20%, transparent); }
    option:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  }
  .dbody h3 { font-size: 22px; font-weight: 850; letter-spacing: -.02em; text-shadow: var(--heading-depth); }
  .dmeta { display: flex; flex-wrap: wrap; gap: 6px; margin: 6px 0 14px; }
  .ready { padding: 9px 12px; border-radius: 14px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .ready b { display: flex; align-items: center; gap: 7px; font-size: 14px; font-weight: 800; } .ready p { color: var(--ink-2); line-height: 1.45; margin-top: 4px; }
  .dline { display: flex; justify-content: space-between; padding: 6px 2px; border-bottom: 1px solid var(--edge-2); font-weight: 600; color: var(--ink-2); } .dline b { color: var(--ink); }
  .dbody > .meta, .dbody > .blue { flex: none; }
  .blue { display: flex; align-items: center; gap: 10px; margin-top: 10px; padding: 8px 10px; border-radius: 12px;
    background: color-mix(in srgb, #3d8bff 12%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, #3d8bff 40%, transparent); }
  .blue .bi { width: 22px; height: 18px; flex: none; border-radius: 4px; position: relative;
    background: linear-gradient(180deg, #8cc8ff, #2f7fe0 55%, #1d58b0); box-shadow: inset 0 0 0 1.5px var(--gold-2), 0 2px 4px #1d58b055; }
  .blue .bi::after { content: ""; position: absolute; left: 0; right: 0; top: 6px; height: 2px; background: var(--gold-2); }
  .blue b { display: block; font-weight: 850; font-variant-numeric: tabular-nums; } .blue small { font-size: 10.5px; font-weight: 600; color: var(--ink-2); }
  .blue.unrec { background: var(--card-2); box-shadow: inset 0 0 0 1px var(--edge-2); }
  .blue.unrec .bi { filter: grayscale(1); opacity: .45; }
  .blue.unrec b { color: var(--ink-2); font-weight: 750; }
  .meta b.unrec { color: var(--ink-3); font-style: italic; font-weight: 600; }
  .blue .rec { display: block; margin-top: 2px; } .blue .rec b { display: inline; font-weight: 800; }
  .meta .join { align-items: start; } .meta .join > div { display: grid; grid-template-columns: 1fr; gap: 2px; min-width: 0; }
  .meta .join em { font-style: normal; font-weight: 800; color: var(--accent-text); }
  .meta .join b small { display: block; font-size: 10px; font-weight: 600; color: var(--ink-3); }
  .meta { margin: 10px 0 14px; display: grid; gap: 5px; font-size: 11px; }
  .meta div { display: grid; grid-template-columns: 40px 1fr; gap: 8px; }
  .meta span { color: var(--ink-3); font-weight: 700; } .meta b { font-weight: 650; color: var(--ink-2); line-height: 1.35; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .meta .hrow { grid-template-columns: 40px minmax(0, 1fr) auto; }
  .more { position: relative; font-size: 10.5px; font-weight: 800; color: var(--gold-ink); white-space: nowrap; cursor: help; }
  :global(:root[data-style$="dark"]) .more { color: var(--gold-2); }
  .more .pop { position: absolute; right: 0; bottom: 20px; width: 210px; padding: 9px 11px; border-radius: 12px; z-index: 5; text-align: left; font-size: 11px; font-weight: 650; line-height: 1.45;
    color: var(--ink); background: var(--overlay); box-shadow: 0 12px 30px #0005, 0 0 0 1px color-mix(in srgb, var(--gold) 50%, var(--edge)); opacity: 0; transform: translateY(4px); pointer-events: none; transition: opacity .15s, transform .15s; }
  .more .pop b { display: block; font-size: 9.5px; font-weight: 850; letter-spacing: .14em; text-transform: uppercase; color: var(--gold-ink); margin-bottom: 3px; }
  .more .pop i { display: block; font-style: normal; }
  .more:hover .pop, .more:focus .pop { opacity: 1; transform: none; }
  /* how to unlock: a "?" on the raid art, the condition on hover */
  .unl { position: absolute; right: 10px; top: 10px; z-index: 3; width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; cursor: help;
    font-weight: 900; font-size: 13px; color: #fff; background: radial-gradient(circle at 35% 30%, #2a3a5c, #0d1628); box-shadow: 0 0 0 1.5px var(--gold-2), 0 2px 6px #0006; }
  .unl .pop { position: absolute; right: 0; top: 30px; width: 230px; padding: 9px 11px; border-radius: 12px; font-size: 11px; font-weight: 600; line-height: 1.4; text-align: left;
    color: var(--ink); background: var(--overlay); box-shadow: 0 12px 30px #0005, 0 0 0 1px color-mix(in srgb, var(--gold) 50%, var(--edge)); opacity: 0; transform: translateY(-4px); pointer-events: none; transition: opacity .15s, transform .15s; }
  .unl .pop b { display: block; font-size: 9.5px; font-weight: 850; letter-spacing: .14em; text-transform: uppercase; color: var(--gold-ink); margin-bottom: 3px; }
  .unl:hover .pop, .unl:focus .pop { opacity: 1; transform: none; }
</style>
