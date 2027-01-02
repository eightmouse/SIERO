<script lang="ts">
  import { tick } from "svelte";
  import { builder, asRecorded, available, because, generated, gridGap, piecesOf, referenceTeam, team } from "../../lib/current.svelte";
  import { appraisal, brief, limitations, preview, type Tile } from "./appraisal";
  import { raidById } from "../../lib/raids.svelte";
  import { needName } from "../../lib/needs";
  import { general } from "../../lib/encounter";
  import { kindOf } from "../../lib/stats";
  import { condition, effect as effectWords, say } from "../../lib/words";
  import { registered } from "../../lib/owned.svelte";
  import { art } from "../../lib/art";
  import { teamArtwork } from "../../lib/team-artwork";
  import { portrait, blade } from "../../lib/fit";
  import { ui } from "../../lib/state.svelte";
  import { VERDICT } from "../../lib/personal";
  import { othersFor } from "../../lib/worth";
  import Others from "./Others.svelte";
  import RaidNeeds from "./RaidNeeds.svelte";
  import ClassEquipmentEvidence from "./ClassEquipmentEvidence.svelte";
  import { NEEDS, SLIP, WHY, ALT_ART, PARTY, weaponArt, summonArt } from "../../lib/sample";
  import type { DisplaySlot } from "../../lib/api";

  let modal = $state<HTMLDialogElement>();
  let entry = $state(0);
  let section = $state<"limits" | "plan" | "effects" | "others" | "needs" | "class-equipment">("limits");
  let hint = $state<number | null>(null);
  async function openReport(page: typeof section, index = 0) {
    entry = index;
    hint = null;
    section = page;
    await tick();
    if (!modal || !active) return;
    if (!modal.open) modal.showModal();
    const paper = modal.querySelector<HTMLElement>(".paper");
    paper?.scrollTo(0, 0);
    if (page === "needs") {
      const target = paper?.querySelector<HTMLElement>("details[open] > summary");
      (target ?? paper?.querySelector<HTMLElement>("summary") ?? paper)?.focus();
    } else if (page === "effects" || page === "others") {
      paper?.querySelector<HTMLElement>("details[open] summary")?.focus();
    }
  }

  const build = $derived(generated());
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

  let root: HTMLDivElement;
  const pieces = $state<Record<string, HTMLElement>>({});
  const lines = $state<Record<string, HTMLElement>>({});
  let thread = $state("");


  function pick(id: string) {
    ui.whyLine = id;
    if (!build && W[id]) person = id;
  }
  $effect(() => { if (!build && W[ui.whyLine]) person = ui.whyLine; });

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
    ui.scale;
    if (!active) { hint = null; modal?.close(); }
    if (!on || !t) { thread = ""; return; }
    let frame = 0;
    const until = performance.now() + 800;
    const follow = () => { drawThread(id, t); if (performance.now() < until) frame = requestAnimationFrame(follow); };
    tick().then(() => (frame = requestAnimationFrame(follow)));
    return () => cancelAnimationFrame(frame);
  });

  const member = (key: string) => PARTY.find((m) => m.line === key)!;
  /** The slip's value for a piece: what it earned its spot with. */
  const gist = (key: string) => S.find((l) => l.target === key && !l.na)?.v ?? "";
  /** Share of the team's damage an alternative keeps, from its change ("−9%" keeps 91%). */
  const keeps = (delta: string) => Math.max(0, 100 - (parseFloat(delta.replace("−", "")) || 0));
  // The design is fed by the picked raid's real team when there is one, else the sample.
  const report = $derived(build && appraisal(build));
  const equipment = $derived(build && builder.personal?.class_equipment);
  const untimed = $derived(report?.needs.filter((need) => need.need === undefined && !need.rest) ?? []);
  const requirementCount = $derived((report?.timed.length ?? 0) + untimed.length);
  const missing = (need: Tile) => need.mark === "missing" || need.status === "Not enough in the team" || need.status === "Charge attacks off";
  const unverified = (need: Tile) => need.mark === "warn" || need.status === "Not checked";
  const compactNeeds = $derived.by(() => {
    const tiles = report?.needs.filter((need) => !need.rest) ?? [];
    const priorities = [...tiles.filter(missing), ...tiles.filter((need) => !missing(need) && unverified(need)),
      ...tiles.filter((need) => !missing(need) && !unverified(need))];
    return tiles.filter((need) => priorities.slice(0, 3).includes(need));
  });
  const openRequirement = (need: Tile) => openReport("needs", need.need ?? (report?.timed.length ?? 0) + untimed.indexOf(need));
  const selected = $derived(report?.rows.find(r => r.id === ui.whyLine) ?? report?.rows[1]);
  /** The player's other characters for the selected front place. */
  const others = $derived(build && /^c\d$/.test(selected?.id ?? "") ? othersFor(builder.personal, +selected!.id.slice(1)) : undefined);
  // The list can be read once more while the team before it is on its way out.
  const listed = $derived(others?.alternatives ?? []);
  /** Why there is nothing to list for the selected piece. */
  const without = $derived(selected?.id === "grid" || selected?.id === "sum" ? "Each piece has its own under Grid & summons" : others ? (others.compared ? "No working team with your others" : "You have nobody else for this place") : "Alternatives not evaluated");
  const loadout = $derived(team());
  const real = $derived(build ? undefined : referenceTeam());
  const spotlight = (kind: "weapon" | "summon") => {
    const slot = (kind === "weapon" ? loadout?.weapons : loadout?.summons)?.[0];
    if (!slot || slot.how === "Open") return null;
    const selection = (kind === "weapon" ? build?.selections.weapons : build?.selections.summons)?.[0];
    return teamArtwork(kind, slot.id, selection?.id === slot.id ? selection.copy_uid : undefined).file;
  };
  const gridArt = $derived(spotlight("weapon"));
  const mainSummonArt = $derived(loadout ? spotlight("summon") : summonArt("2040034000"));
  const recorded = $derived(real && asRecorded(real));
  const inventory = $derived(real && registered(piecesOf(real)));
  const clean = (l: string[] | undefined) => (l ?? []).filter((x) => !/[{}|]/.test(x));
  const sidOf = (x: DisplaySlot) => (x.how === "Open" ? "" : x.id);
  const nmOf = (x: DisplaySlot) => (x.how === "Open" ? x.wiki : x.name);
  const KEYS = $derived(loadout ? ["mc", ...loadout.slots.slice(0, 3).map((_, i) => `c${i}`)] : ["mc", "zeta", "shiva", "michael"]);
  const S = $derived(report ? report.rows : real ? [
    { id: "mc", k: `CLASS ${real.class}`, v: real.mc_skills[0] ?? "", target: "mc" },
    ...real.slots.map((x, i) => ({ id: i < 3 ? `c${i}` : `s${i}`, k: nmOf(x).toUpperCase(), v: ((real.roles[sidOf(x)] ?? [""])[0] || "Role not read yet") + (i >= 3 ? " · sub" : ""), target: i < 3 ? `c${i}` : "", na: x.how === "Open" })),
    { id: "grid", k: `GRID ${nmOf(real.weapons[0])}`, v: real.grid_stats.length ? "Known effects" : "Not evaluated", target: "grid" },
    { id: "sum", k: `SUMMON ${nmOf(real.summons[0])}`, v: "main", target: "sum" },
    ...real.missing.map((m, i) => ({ id: `miss${i}`, k: `NEED ${needName(m)}`, v: "Not in this team", target: "", na: true })),
  ] : SLIP);
  type WhyT = { why: string; name: string; brings: [string, string][]; alts: [string, string][]; classes?: boolean };
  const W: Record<string, WhyT> = $derived(real ? Object.fromEntries([
    ["mc", { why: `${real.class}${real.mc_skills.length ? ", with " + real.mc_skills.join(", ") : ""}.`, name: real.class, brings: real.mc_skills.slice(0, 3).map((k) => ["Skill", k] as [string, string]), alts: [] }],
    ...real.slots.slice(0, 3).map((x, i) => {
      const id = sidOf(x), job = (real.roles[id] ?? [""])[0];
      return [`c${i}`, {
        why: x.how === "Swapped" ? `In for ${x.wiki}. ${because(x.why)}.` : x.how === "Kept" ? `${x.name}, as recorded.` : "Nothing in the test inventory fits this slot.",
        name: nmOf(x), brings: clean(real.kit[id]).slice(0, 3).map((k) => [job.replace(" DPS", "").replace("Normal attack", "N.A").replace("Charge attack", "C.A") || "Kit", k] as [string, string]),
        alts: available("slots", i).filter(o => o.id !== id).map((o) => [o.id, because(o.why)] as [string, string]),
      }];
    }),
    ["grid", { why: real.grid_stats.length ? `The grid around ${nmOf(real.weapons[0])}. Known effects at pack levels, keys excluded.` : gridGap(real), name: "the grid", brings: real.grid_stats.slice(0, 3).map((g) => [g[2], (kindOf(g[1])?.short ?? g[1]) + (kindOf(g[1])?.incomplete ? " (incomplete)" : "")] as [string, string]), alts: [] }],
    ["sum", { why: `${nmOf(real.summons[0])} as the main summon.`, name: "the summons", brings: [], alts: [] }],
  ]) : WHY);
  const N = $derived(real ? [...real.covered.map((a) => ({ t: needName(a), s: "in this team", warn: false })), ...real.missing.map((a) => ({ t: needName(a), s: "not in this team", warn: true }))] : NEEDS);
  const mem = (key: string): { name: string; img: string; code: string } => {
    if (!loadout) return member(key);
    if (key === "mc") return { name: loadout.class, img: `class_${loadout.class.toLowerCase().replace(/ /g, "_")}.png`, code: "MC" };
    const i = +key.slice(1), x = loadout.slots[i];
    return { name: nmOf(x), img: sidOf(x) ? `npc_t_${sidOf(x)}.png` : "", code: `C${i + 1}` };
  };
  const altArt = (key: string) => (real ? { name: real.slot_options.flat().find((o) => o.id === key)?.name ?? key, img: `npc_t_${key}.png` } : ALT_ART[key]);
  const raidName = $derived(real?.built_for ?? (real ? (real.title || real.class) : "Tiamat Omega"));
  $effect(() => { if (real || build) { person = "c0"; ui.whyLine = "c0"; } });
  const why = $derived(W[ui.whyLine]);
  const detail = $derived(W[person] ?? Object.values(W)[0]);
  const target = $derived(S.find((l) => l.id === ui.whyLine)?.target);

</script>

<svelte:window onkeydown={e => { if (e.key === "Escape") hint = null; }} />

<div class="tabpane" class:on={ui.teamTab === 2} bind:this={root}>
  <div class="slip" class:report={!!build} class:thump={stamp === "down"}>
    <h3>{real ? "RECORDED TEAM" : "TEAM APPRAISAL"}</h3><div class="s2">{real ? raidName : "by Siero · " + (build ? raidById(build.raid_id)?.name : raidName)}</div>
    <div class="hr"></div>
    {#if build}<div class="tot"><span>STRATEGY</span><span>{build.strategy}</span></div>{/if}
    {#each S as l}
      <!-- A sliding tab can enter a stationary pointer after a Party click. -->
      <button class="ln" aria-pressed={ui.whyLine === l.id} onclick={() => pick(l.id)} title={l.k + " · " + l.v} class:on={ui.whyLine === l.id} class:na={l.na} bind:this={lines[l.id]} onmousemove={() => { if (ui.whyLine !== l.id) pick(l.id); }}>
        <span class="k">{l.k}</span><span class="d"></span><span class="v">{l.v}</span>
      </button>
      {#if build && ui.whyLine === l.id && selected}
        {@const first = selected.evidence[0]}
        <div class="whyl">{first?.kind === "skill" ? first.skill + " · " + selected.full : first ? preview(first).join(" · ") : "Nothing counted for this piece yet."}</div>
      {:else if ui.whyLine === l.id}
        <div class="whyl">{why ? why.why : "Hover a character line to see what they bring and what happens if you swap them."}</div>
      {/if}
    {/each}
    <div class="hr"></div>
    {#if build && report}
      <div class="tot"><span>TEAM FIT</span><span>{build.element.toUpperCase()}</span></div>
      <div class="fit">{report.plan.find(e => e.kind === "synergy")?.message ?? report.plan[0]?.message ?? "No synergy reported."}</div>
      <div class="foot">
        <button class="caveats" aria-haspopup="dialog" onclick={() => openReport("limits")}>◆ Appraisal limitations · {build.limits.length} ›</button>
        <div>Timing and clear not checked.</div>
        {#each report.warnings as warning}<div>{warning}</div>{/each}
      </div>
    {:else if real}<div class="tot"><span>RAID NEEDS</span><span>{real.covered.length + real.missing.length ? `${real.covered.length}/${real.covered.length + real.missing.length} in this team` : "Unknown"}</span></div>
    <div class="tot small"><span>pieces as recorded</span><span>{recorded!.kept}/{recorded!.total}</span></div>{:else}<div class="tot"><span>MVP CHANCE</span><span>high</span></div>
    <div class="tot small"><span>vs. your last team</span><span>+18% damage</span></div>{/if}
    <div class="stamp" class:hidden={stamp === "waiting"} class:down={stamp === "down"}><div>{#if real}<small>RECORDED</small>TEAM<small>◆</small>{:else if build}<small>APPRAISED</small>SIERO<small>◆</small>{:else}<small>APPRAISED</small>FULL<br />AUTO<small>OK</small>{/if}</div></div>
  </div>

  <div class="panel rn"><div class="pnh"><b>What this raid needs</b>
    {#if report && requirementCount}
      <button class="all-needs" aria-haspopup="dialog" onclick={() => openReport("needs", -1)}>All requirements ({requirementCount}) ›</button>
    {:else}<span>{build ? "Coverage unverified" : real ? "From its recorded teams" : "Tiamat Omega"}</span>{/if}
  </div>
    {#if report}
      <div class="needs checks">
        {#each compactNeeds as need, i}
          <button class="nd" class:warn={unverified(need)} class:missing={missing(need)} data-kind="encounter"
            aria-describedby={"need-" + i} aria-haspopup="dialog"
            onmouseenter={() => hint = i} onmouseleave={() => hint = null}
            onfocus={() => hint = i} onblur={() => hint = null} onclick={() => openRequirement(need)}>
            <i aria-hidden="true">{missing(need) ? "!" : unverified(need) ? "?" : "◆"}</i>
            <span><b>{need.label}</b><small>{need.status}</small></span>
          </button>
        {:else}No raid conditions reported.{/each}
      </div>
      {#each compactNeeds as need, i}
        <div role="tooltip" id={"need-" + i} hidden={hint !== i}>{need.message}</div>
      {/each}
    {:else}
    <div class="needs" class:listed={real}>
      {#each N as n}<div class="nd" class:warn={n.warn}><i>{n.warn ? "!" : "✓"}</i><div><b>{n.t}</b><span>{n.s}</span></div></div>{:else}<p class="none">SIERO doesn't know this for the recorded team.</p>{/each}
    </div>
    {/if}
  </div>

  <div class="panel rp"><div class="pnh"><b>The pieces</b><span>select a piece or a line</span></div>
    <div class="pieces">
      {#each KEYS as key}
        {@const m = mem(key)}

        <button class="tl pc" class:lit={active && target === key} bind:this={pieces[key]} onclick={() => pick(key)} aria-pressed={target === key} title={m.name}><div class="fc"><div class="in">
          {#if m.img}<img onerror={e => e.currentTarget.setAttribute("hidden","")} class="face" src={art(m.img)} alt="" use:portrait={{ zoom: 1.15, lift: .09, key: m.img }} />{/if}<span>{m.name}<small class="gist">{gist(key)}</small></span>
          <em class="pcode">{m.code.replace(" · LEAD", "")}</em>
        </div></div>{#if m.code.includes("LEAD")}<i class="crown" title="Leads the team"></i>{/if}</button>
      {/each}

      <button class="tl pc wide wpn" class:lit={active && target === "grid"} bind:this={pieces.grid} onclick={() => pick("grid")} aria-pressed={target === "grid"} title="Grid"><div class="fc"><div class="in">
        {#if gridArt}{#key gridArt}<img onerror={e => e.currentTarget.setAttribute("hidden","")} class="wflat" src={art(gridArt)} alt="" />{/key}{:else if !loadout}<img onerror={e => e.currentTarget.setAttribute("hidden","")} class="wf" src={art(weaponArt("1040902700"))} alt="" use:blade={{ inset: 12 }} />{/if}<span>Grid<small class="gist">{gist("grid")}</small></span>
      </div></div></button>

      <button class="tl pc wide" class:lit={active && target === "sum"} bind:this={pieces.sum} onclick={() => pick("sum")} aria-pressed={target === "sum"} title="Summons"><div class="fc"><div class="in">
        {#if mainSummonArt}{#key mainSummonArt}<img onerror={e => e.currentTarget.setAttribute("hidden","")} class="cov" src={art(mainSummonArt)} alt="" />{/key}{/if}<span>Summons<small class="gist">{gist("sum")}</small></span>
      </div></div></button>
    </div>
  </div>

  {#if build && report && selected}
    <div class="panel rb evidence" aria-live="polite">
      <div class="pnh"><b title={selected.name}>{selected.heading}</b></div>
      {#key selected.id}
        {@const entries = selected.evidence}
        {@const showEquipment = selected.id === "mc" && !!equipment?.equipped}
        {@const availableRows = showEquipment ? 2 : 3}
        {@const shown = entries.length > availableRows ? availableRows - 1 : availableRows}
        <div class="reasons">
          {#if showEquipment && equipment?.equipped}
            <button class="br" aria-haspopup="dialog" onclick={() => openReport("class-equipment")}>
              <b>Manatura</b><span>{equipment.equipped.name} · {equipment.opening?.status === "counted" ? "Stated opening" : "Effect not counted"}</span>
            </button>
          {/if}
          {#each entries.slice(0, shown) as item, i}
            {@const [badge, label] = brief(item)}
            <button class="br" aria-haspopup="dialog" onclick={() => openReport("effects", i)}>
              <b>{badge}</b><span>{label}</span>
            </button>
          {:else}{#if !showEquipment}<p>Nothing counted for this piece yet.</p>{/if}{/each}
          {#if entries.length > shown}
            <button class="more" aria-haspopup="dialog" onclick={() => openReport("effects", shown)}>+{entries.length - shown} more contributions ›</button>
          {/if}
        </div>
      {/key}
    </div>
    <div class="panel ra substitutes">
      <div class="pnh"><b>{selected.alternatives}</b></div>
      <div class="alts">
        {#if listed.length}
          {#each listed as a, i (selected.id + a.uid)}
            <button class="tl at" aria-haspopup="dialog" aria-label="{a.name}: {VERDICT[a.result]}" onclick={() => openReport("others", i)}><div class="fc"><div class="in">
              <img class="face" src={art(`npc_t_${a.item_id}.png`)} alt="" onerror={(e) => e.currentTarget.setAttribute("hidden", "")} use:portrait={{ zoom: 1.1, lift: .09, key: a.item_id }} /><span class="sh"></span>
              <span class="cap"><b>{a.name}</b><em class:up={a.result === "stronger"}>{VERDICT[a.result]}</em></span>
            </div></div></button>
          {/each}
        {:else}
          {#each [1,2,3] as card}
            <div class="tl at" aria-hidden="true"><div class="fc"><div class="in"><i>✦</i></div></div></div>
          {/each}
          <span>{without}</span>
        {/if}
      </div>
    </div>
    <button class="panel rj plan" aria-haspopup="dialog" onclick={() => openReport("plan")}>
      <b>How SIERO judged it</b>
      <span class="stack"><i class="a">{build.strategy}</i><i class="b">Raid conditions</i><i class="c">Team fit</i></span>
      <strong>What SIERO looked at ›</strong>
    </button>
    <dialog bind:this={modal} class:requirements={section === "needs"} aria-labelledby="appraisal-heading" closedby="any" onclose={() => section = "limits"}
      onkeydown={e => e.stopPropagation()}>
      <header><h2 id="appraisal-heading">{section === "class-equipment" ? "Class equipment" : section === "effects" ? selected.heading : section === "others" ? selected.alternatives : section === "needs" ? "What this raid needs" : section === "limits" ? "Appraisal limitations" : "How SIERO judged it"}</h2>
        <button aria-label="Close" onclick={() => modal?.close()}>×</button></header>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="paper" role="region" aria-label={section === "needs" ? "Raid requirements" : "Appraisal notes"} tabindex={section === "needs" ? 0 : undefined}>
        {#if section === "class-equipment"}
          {#if equipment?.equipped}<ClassEquipmentEvidence decision={equipment} />{/if}
        {:else if section === "effects"}
          {#each selected.evidence as item, i}
            {@const [badge, label] = preview(item)}
            <details data-kind={item.kind} open={i === entry}>
              <summary><b>{badge}</b> {label}</summary>
              {#if item.kind === "skill"}
                <small>{item.skill} · {item.source}<br />{item.effects.map(effectWords).join(", ")}{#if item.note}<br />{item.note}{/if}</small>
              {:else}<small>{say(item.message)}</small>{/if}
            </details>
          {/each}
        {:else if section === "others"}
          {#if others}<Others {others} name={selected.name} strategy={build.strategy} {entry} />{/if}
        {:else if section === "needs"}
          <p class="requirements-note">{report.timed.length ? "SIERO counts each listed skill once. Timing and readiness in battle are unverified." : "These are checks across the whole team. Timing in battle is unverified."}</p>
          <RaidNeeds needs={report.timed} coverage={build.evaluation?.needs_coverage} chargeOff={report.chargeOff} {entry} />
          {#each untimed as need, i}
            <details class="untimed" open={report.timed.length + i === entry}>
              <summary><b>{need.label}</b> {need.status}</summary>
              <p>{need.message}</p>
            </details>
          {/each}
        {:else}
          <b>{raidById(build.raid_id)?.name} · {build.strategy}</b>
          {#if section === "limits"}
            <ul class="limits">{#each limitations(build) as text}<li>{text}</li>{/each}</ul>
          {:else}
            <p>SIERO looked at these points. It can't show yet how much each one counted.</p>
            <h3>Raid requirements</h3>
            {#each report.needs.filter((n) => !n.rest) as need}<p>{need.message}</p>{/each}
            {#each general([], build.evaluation?.needs_coverage) as text}<p>{text}</p>{/each}
            {#each build.details.filter((d) => d.group === "Encounter") as d}
              <p>{d.label}: <b>{d.value === null ? "not checked" : `${d.value} ${d.unit}`}</b>{d.condition ? `. ${condition(d.condition)}` : ""}</p>
            {/each}
          {/if}
          <h3>Strategy & team fit</h3>
          {#each report.plan as item}<p data-kind={item.kind}>{item.message}</p>{/each}
          <h3>Evaluation</h3>
          <p>{build.class} · {build.skills.join(" · ")}</p>
          <p>{build.evaluated.toLocaleString()} teams evaluated</p>
        {/if}
      </div>
    </dialog>
  {:else}
  <div class="panel rb"><div class="pnh"><b>What {detail.name} brings</b><span>{!real ? "for this raid" : ""}</span></div>
    <div class="pnb">
      {#each detail.brings as [v, t]}<div class="br"><b class:t={v.length > 4 && !v.endsWith("%")} class:pct={v.endsWith("%")}>{#if v.endsWith("%")}{v.slice(0, -1)}<small>%</small>{:else}{v}{/if}</b><span>{t}</span></div>{:else}{#if real}<p class="none">{person === "grid" ? gridGap(real) : person === "sum" ? "SIERO doesn't list what the summons of a recorded team add." : "SIERO can't read what they bring yet."}</p>{/if}{/each}
    </div>
  </div>

  <div class="panel ra"><div class="pnh"><b>{detail.classes ? "Other classes you could use" : real ? `Other options for ${detail.name}` : `If you swap ${detail.name} out`}</b><span>{real ? "test inventory" : "damage change"}</span></div>
    <div class="alts">
      {#each detail.alts as [key, delta] (person + key)}
        {#if detail.classes}
          <div class="tl at"><div class="fc"><div class="in">
            <img class="face" src={art(`class_${key.toLowerCase().replace(/ /g, "_")}.png`)} alt="" use:portrait={{ zoom: 1.1, lift: .09 }} /><span class="sh"></span>
            <span class="kind">Class</span>
            <span class="cap"><b>{key}</b><span class="keep" title="Keeps {keeps(delta)}% of the damage"><i style:width="{keeps(delta)}%"></i></span><em>{delta}</em></span>
          </div></div></div>
        {:else}
          {@const a = altArt(key)}
          <div class="tl at" class:no={delta === "no"}><div class="fc"><div class="in">
            <img class="face" src={art(a.img)} alt="" use:portrait={{ zoom: 1.1, lift: .09, key: a.img }} /><span class="sh"></span>
            {#if delta === "no"}<span class="kind lock">🔒︎ Not owned</span>{/if}
            <span class="cap" title={real ? delta : undefined}><b>{a.name}</b>{#if delta !== "no" && !real}<span class="keep" title="Keeps {keeps(delta)}% of the damage"><i style:width="{keeps(delta)}%"></i></span>{/if}{#if !real}<em>{delta === "no" ? "NOT OWNED" : delta}</em>{/if}</span>
          </div></div></div>
        {/if}
      {:else}{#if real}<p class="none">{person === "grid" || person === "sum" ? "The options for each slot are in Proven teams." : "No other option in the test inventory."}</p>{/if}{/each}
    </div>
  </div>

  {#if real && recorded}
  <div class="panel rj">
    <b>Where it comes from</b>
    <p class="origin">{recorded.kept === recorded.total ? "A recorded team, with every piece as recorded." : `A recorded team. ${recorded.total - recorded.kept} of ${recorded.total} pieces are stand-ins from a test inventory, or open.`}</p>
    {#if inventory}<span class="always" class:part={inventory.have < inventory.total} title="Counts copies, without the friend's summon. Their stars and levels aren't compared.">{inventory.have} of {inventory.total} registered in your Inventory</span>{/if}
  </div>
  {:else}
  <div class="panel rj">
    <b>How SIERO judged it</b>
    <div class="stack"><i class="a" style:width="50%">Damage for MVP · 50%</i><i class="b" style:width="35%">Safety on auto · 35%</i><i class="c" style:width="15%">Cost</i></div>
    <span class="always">✓ Only what you own</span>
  </div>
  {/if}

  {/if}
  <svg class="thread" aria-hidden="true"><path d={thread} /></svg>
</div>

<style>
  .ln { width: calc(100% + 10px); text-align: left; }
  .ln:focus-visible, .pc:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .report .ln { font-size: 12px; }
  .report .k, .report .v { overflow: hidden; text-overflow: ellipsis; max-width: 56%; }
  .report .whyl, .fit { font-size: 12px; overflow-wrap: anywhere; overflow-y: auto; }
  .report .whyl { max-height: 35px; }
  .fit { margin-top: 4px; max-height: 52px; }
  .foot { position: absolute; bottom: 30px; width: 215px; line-height: 16px; font-weight: 700; color: #824023; }
  .caveats { color: #873525; border-block: 1px dashed #82402370; padding: 3px 0; margin-bottom: 4px; }
  .caveats:hover, .caveats:focus-visible { background: #e0ad4a40; outline-offset: -2px; }
  .rn:has([role=tooltip]:not([hidden])) { z-index: 36; overflow: visible; }
  [role=tooltip] { position: absolute; top: 100%; left: 18px; right: 18px; padding: 12px 16px; background: var(--overlay); border: 1px solid var(--gold); border-radius: 12px; box-shadow: 0 6px 14px var(--shadow); font-size: 13px; pointer-events: none; }
  .needs.listed { height: 57px; overflow-y: auto; } .listed .none { grid-column: 1 / -1; }
  .needs.checks { height: 57px; grid-template-columns: repeat(3, minmax(0, 1fr)); grid-template-rows: minmax(0, 1fr); padding-block: 6px; }
  .all-needs { color: var(--accent-text); font-size: 11px; font-weight: 800; padding: 3px 7px; border-radius: 6px; }
  .all-needs:hover, .all-needs:focus-visible { background: var(--hi); }
  .checks .nd span { min-width: 0; }
  .checks small { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font: inherit; }
  .checks .nd { align-items: center; text-align: left; padding: 3px; border-radius: 6px; }
  .checks .nd:hover, .checks .nd:focus-visible { background: var(--hi); }
  .checks .nd b { color: var(--ink); display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
  .checks .nd i { background: #24598d; }
  .checks .nd.warn i { background: #895219; }
  .checks .nd.missing i { background: #ab3424; }
  .evidence .pnh { flex: none; }
  .evidence .pnh b, .substitutes .pnh b { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .reasons { padding: 4px 16px; margin-block: auto; }
  .reasons .br { width: 100%; text-align: left; min-height: 40px; padding-block: 4px; gap: 9px; }
  .reasons .br::after { content: "›"; margin-left: auto; color: var(--accent-text); font-size: 16px; }
  .reasons .br b { font-size: 14px; color: var(--accent-text); }
  .reasons .br span { line-height: 15px; overflow-wrap: anywhere; display: -webkit-box; line-clamp: 2; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .more { width: 100%; color: var(--accent-text); font-weight: 750; padding: 9px; border-top: 1px solid var(--edge); }
  .more:hover, .paper summary:hover { background: var(--hi); }
  .paper details + details { border-top: 1px dashed var(--edge); }
  .paper summary { cursor: pointer; padding: 10px 4px; }
  .paper summary b { color: var(--accent-text); margin-right: 6px; }
  .paper small { display: block; padding: 0 22px 12px; font-size: 13px; color: var(--ink-2); }
  .substitutes .alts { position: relative; }
  .substitutes .at .in { display: grid; place-items: center; background: repeating-linear-gradient(45deg,#ffffff06 0 2px,transparent 2px 7px),radial-gradient(ellipse at top,#43557a,#152039); }
  .substitutes .in i { display: grid; place-items: center; border: 3px double #f4da987a; color: #f4da98; width: 58px; height: 58px; transform: rotate(45deg); margin-bottom: 18px; font-size: 26px; }
  .alts > span { position: absolute; bottom: 24px; left: 45px; right: 45px; padding: 5px; background: #101d37ed; color: #fce6b8; text-align: center; font-weight: 700; border-block: 1px solid #e0ad4a99; }
  .plan .stack { gap: 3px; }
  .plan .stack i { flex: 1; justify-content: center; padding: 0; }
  .plan .stack .a { background: linear-gradient(#226baa,#103b76); }
  .plan .stack .b { background: linear-gradient(#25806e,#115849); }
  .plan .stack .c { background: linear-gradient(#686e88,#343954); }
  .plan strong { color: var(--accent-text); }
  .plan:hover { border-color: var(--gold); }
  dialog { margin: auto; width: min(590px,90vw); color: var(--ink); background: var(--overlay); border-radius: 18px; border: 1px solid var(--gold); box-shadow: 0 24px 70px #0007; }
  dialog::backdrop { background: #06112b88; backdrop-filter: blur(7px); }
  dialog header { display: flex; align-items: center; justify-content: space-between; padding: 12px 20px; color: #ffedc8; background: linear-gradient(#2c4063,#12203c); border-bottom: 2px solid var(--gold); }
  dialog h2 { font-size: 18px; }
  dialog header button { font-size: 22px; width: 32px; border-radius: 50%; }
  dialog header button:hover { background: #ffffff20; }
  .paper { max-height: min(62vh,460px); overflow: auto; padding: 20px 26px; font-size: 14px; line-height: 1.5; user-select: text; overflow-wrap: anywhere; outline-offset: -4px; }
  dialog.requirements { width: min(740px,90vw); }
  .requirements .paper { overflow-y: auto; overflow-x: hidden; overscroll-behavior: contain; }
  .requirements-note { margin: 0 0 12px; color: var(--ink-2); }
  .untimed { border-top: 1px dashed var(--edge); }
  .untimed p { padding: 0 8px 10px 22px; }
  .paper h3 { margin: 16px 0 6px; border-top: 1px dashed var(--edge); padding-top: 10px; font-size: 14px; color: var(--accent-text); }
  .paper p, .paper li { margin-top: 7px; }
  .limits { padding-left: 18px; }
  .limits li::marker { color: var(--accent-text); }
  @media (prefers-reduced-motion: reduce) { .thread path { animation: none; } }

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
  .pc .in > span { text-align: left; }
  .pc.wpn .gist { color: var(--accent-text); }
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
  .substitutes .cap em { background: linear-gradient(180deg, #5b6880, #343f56); } .substitutes .cap em.up { background: linear-gradient(180deg, #2f9a6c, #17694a); }
  .substitutes button.at:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; } .substitutes button.at:hover > .fc { background: var(--gold); }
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
  .always.part { color: var(--ink-2); }
  .origin { flex: 1; min-width: 0; font-size: 12px; line-height: 1.4; color: var(--ink-2); }
  .none { color: var(--ink-2); line-height: 1.5; }
  .always { font-weight: 750; color: var(--good); white-space: nowrap; }
  .wflat { position: absolute; left: 50%; top: 44%; height: 80%; width: auto; max-width: 80%; object-fit: contain; transform: translate(-50%, -50%); }
</style>
