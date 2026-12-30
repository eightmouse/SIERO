<script lang="ts">
  /*
   * Proven teams: the raid's wiki teams (each one a clear somebody recorded), adapted
   * to the engine's test inventory. Every piece is the recorded one, a stand-in with the
   * reason it was chosen, or an open slot. None of that says what the player owns: only
   * the registered Inventory does.
   */
  import { art } from "../../lib/art";
  import { portrait } from "../../lib/fit";
  import { ui } from "../../lib/state.svelte";
  import type { ProvenTeam, ProvenSlot } from "../../lib/api";
  import { available, because, builder, current, choose, referenceTeam as withSwaps, swapIn, type Kind } from "../../lib/current.svelte";
  import { raidById } from "../../lib/raids.svelte";
  import { needName } from "../../lib/needs";
  import { registered } from "../../lib/owned.svelte";
  import { teamArtwork } from "../../lib/team-artwork";
  import ElementMark from "../../lib/components/ElementMark.svelte";
  import { ofProven, words } from "../../lib/drawbacks";

  // the raid's teams and the chosen one are shared with Party and Grid (current.svelte.ts)
  const teams = $derived(current.teams);
  const loading = $derived(current.loading);
  const pick = $derived(current.pick);
  // which piece is selected: its list and position
  let focus: { kind: Kind; i: number } | null = $state(null);
  $effect(() => { current.raid; current.pick; focus = null; });

  // the chosen team with the player's own swaps on top
  const team = $derived(withSwaps());
  const base = $derived(teams[pick]);
  const boss = $derived(raidById(ui.pick));
  const LABEL: Record<Kind, string> = { slots: "Character", weapons: "Weapon", summons: "Summon" };
  // the first replacement explains itself until another piece is picked
  const sel = $derived(focus ?? (team ? firstSwap(team) : null));
  const shown = $derived(sel && team ? { kind: LABEL[sel.kind], slot: team[sel.kind][sel.i] } : null);
  // Whether the piece shown is in the player's own Inventory. A friend's summon is nobody's to own.
  const mine = $derived.by(() => {
    if (!sel || !shown || shown.slot.how === "Open" || (sel.kind === "summons" && sel.i === 1)) return "";
    const kind = ({ slots: "character", weapons: "weapon", summons: "summon" } as const)[sel.kind];
    const found = registered([{ kind, id: shown.slot.id }]);
    return !found ? "" : found.have ? "Registered in your Inventory." : "Not registered in your Inventory.";
  });
  const options = $derived(sel && base ? available(sel.kind, sel.i) : []);
  const swapped = $derived(sel ? !!current.overrides[`${sel.kind}:${sel.i}`] : false);

  function firstSwap(t: ProvenTeam): { kind: Kind; i: number } | null {
    for (const kind of ["slots", "weapons", "summons"] as Kind[]) {
      const i = t[kind].findIndex((x) => x.how !== "Kept");
      if (i >= 0) return { kind, i };
    }
    return null;
  }
  const isSel = (kind: Kind, i: number) => sel?.kind === kind && sel.i === i;

  const SETUP: Record<string, string> = { fa: "Full auto", noca: "CA off", caoff: "CA off", hideca: "CA hidden", blue: "Speed", guard: "Guard", refresh: "Refresh", manual: "Manual", host: "Host" };
  const setupLabels = (tags: string[]) => [...new Set(tags.map((t) => SETUP[t.split("=")[0]] ?? null).filter(Boolean))] as string[];
  const kept = (l: ProvenSlot[]) => l.filter((s) => s.how === "Kept").length;
  const nameOf = (s: ProvenSlot) => (s.how === "Open" ? s.wiki : s.name);
  function recordedArtwork(kind: "weapon" | "summon", slot: ProvenSlot) {
    if (slot.how === "Open") return null;
    return teamArtwork(kind, slot.id).file;
  }
  const turns = (r: string) => r.split("\n--\n").map((t) => t.split("\n"));
</script>

<div class="tabpane" class:on={ui.teamTab === 3}>
  {#if loading}
    <div class="empty"><p>Reading the recorded teams…</p></div>
  {:else if !team}
    <div class="empty panel">
      <b>{current.error ? "Couldn't build this raid's team" : `No recorded teams for ${boss?.name ?? "this raid"} yet`}</b>{#if current.error}<p class="err">{current.error}</p>{/if}
      <p>No reference team is available.</p>
    </div>
  {:else}
    <!-- left: the teams to choose from -->
    <div class="list">
      <span class="eye">Proven teams · test inventory</span>
      {#each teams as t, i}
        <button class="opt" class:on={i === pick} onclick={() => { builder.show = false; choose(i); focus = null; }}>
          <span class="ot"><ElementMark el={t.element} size={16} /><b>{t.title || t.class}</b></span>
          <span class="chips">{#each setupLabels(t.setup) as l}<em>{l}</em>{/each}</span>
          <span class="meta">
            <span><i>{kept(t.slots)}/{t.slots.length}</i> characters as recorded</span>
            <span><i>{kept(t.weapons)}/{t.weapons.length}</i> weapons as recorded</span>
            <span>{#if t.covered.length + t.missing.length}<i>{t.covered.length}/{t.covered.length + t.missing.length}</i> reference traits{:else}coverage unknown{/if}</span>
          </span>
        </button>
      {/each}
      {#if team.built_for}<p class="note borrowed">Reference from <b>{team.built_for}</b>. Suitability for this fight is unverified.</p>{/if}
      <p class="note">Recorded teams, with stand-ins from a test inventory. SIERO doesn't choose them from your Inventory yet.</p>
    </div>

    <!-- middle: the team -->
    <div class="panel board">
      <div class="pnh"><b>{team.class}</b><span>{team.mc_skills.join(" · ")}</span></div>
      <div class="sect"><span class="lbl">Party</span>
        <div class="party">
          {#each team.slots as s, i}
            <button class="pc {s.how}" class:sel={isSel("slots", i)} onclick={() => (focus = { kind: "slots", i })} title={nameOf(s)}>
              <span class="fr">
                {#if s.how !== "Open"}<span class="un"><img src={art(`npc_t_${s.id}.png`)} alt="" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} use:portrait={{ zoom: 1, lift: .05, key: s.id }} /></span>{/if}
                <b class="nm">{nameOf(s)}</b>
              </span>
              <em class="badge">{s.how === "Kept" ? "Kept" : s.how === "Swapped" ? "Swap" : "Open"}</em>
              {#if i >= 3}<span class="back">Back</span>{/if}
            </button>
          {/each}
        </div>
      </div>
      <div class="sect"><span class="lbl">Grid</span>
        <div class="grid">
          {#each team.weapons as s, i}
            {@const file = recordedArtwork("weapon", s)}
            <button class="wt {s.how}" class:main={i === 0} class:sel={isSel("weapons", i)} onclick={() => (focus = { kind: "weapons", i })} title={nameOf(s)}>
              {#if file}{#key file}<img src={art(file)} alt="" onerror={(e) => (e.currentTarget.setAttribute("hidden", ""))} />{/key}{/if}
              <i class="dot"></i>
            </button>
          {/each}
        </div>
        {#each ofProven(team) as d (d.code)}<p class="left">{words(d)}</p>{/each}
      </div>
      <div class="sect"><span class="lbl">Summons</span>
        <div class="sums">
          {#each team.summons as s, i}
            {@const file = recordedArtwork("summon", s)}
            <button class="sm {s.how}" class:sel={isSel("summons", i)} onclick={() => (focus = { kind: "summons", i })} title={nameOf(s)}>
              {#if file}{#key file}<img src={art(file)} alt="" onerror={(e) => (e.currentTarget.setAttribute("hidden", ""))} />{/key}{/if}
              <i class="dot"></i>{#if i === 1}<span class="fs">Friend</span>{/if}
            </button>
          {/each}
        </div>
      </div>
    </div>

    <!-- right: why, what the raid needs, the wiki's notes -->
    <div class="side">
      <div class="panel why">
        <div class="pnh"><b>{shown ? nameOf(shown.slot) : "Why this piece"}</b><span>{shown?.kind ?? ""}</span></div>
        <div class="pnb">
          {#if !shown}
            <p class="all">Every piece is the recorded one.</p>
          {:else if shown.slot.how === "Kept"}
            <p><b>{shown.slot.name}</b> is in the recorded team.</p>
          {:else if shown.slot.how === "Swapped"}
            <p class="sw"><span class="was">{shown.slot.wiki}</span><span class="arrow">→</span><b>{shown.slot.name}</b></p>
            <p class="reason">{because(shown.slot.why)}.</p>
          {:else}
            <p><b>{shown.slot.wiki}</b>: nothing in the test inventory fits this slot.</p>
          {/if}
          {#if mine}<p class="reason">{mine}</p>{/if}
          {#if sel && (options.length || swapped)}
            <!-- the other good options for this slot: swap one in to try it -->
            <span class="olbl">Other options in the test inventory</span>
            <div class="opts">
              {#each options as o}
                <div class="oo"><div><b>{o.name}</b><span>{because(o.why)}</span>{#if sel.kind === "weapons" && team.drawbacks?.some((d) => d.weapons.includes(o.id))}<span>It has a drawback SIERO doesn't count.</span>{/if}</div><button onclick={() => swapIn(sel.kind, sel.i, o)}>Use</button></div>
              {/each}
              {#if swapped}<button class="undo" onclick={() => swapIn(sel.kind, sel.i, null)}>↺ Back to SIERO's pick</button>{/if}
            </div>
          {/if}
        </div>
      </div>
      <div class="panel needs">
        <div class="pnh"><b>What this raid needs</b><span>recorded teams</span></div>
        <div class="pnb">
          {#if team.covered.length + team.missing.length === 0}
            <p class="all">Coverage is unknown for this setup.</p>
          {:else}
            <div class="nchips">
              {#each team.covered as a}<span class="ok">✓ {needName(a)}</span>{/each}
              {#each team.missing as a}<span class="no">✕ {needName(a)}</span>{/each}
            </div>
          {/if}
        </div>
      </div>
      <div class="panel notes">
        <div class="pnh"><b>Notes</b><span>{team.rotation ? "and rotation" : ""}</span></div>
        <div class="pnb scroll">
          {#if team.comments}<p class="cm">{team.comments}</p>{/if}
          {#if team.rotation}
            <ol class="rot">{#each turns(team.rotation) as acts, t}<li><span>Turn {t + 1}</span>{#each acts as a}<em>{a}</em>{/each}</li>{/each}</ol>
          {/if}
          {#if !team.comments && !team.rotation}<p class="all">No notes on this team.</p>{/if}
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .empty { position: absolute; left: 50%; top: 40%; transform: translate(-50%, -50%); width: 480px; padding: 22px 26px; text-align: center; }
  .empty b { font-size: 15px; font-weight: 850; } .empty p { margin-top: 6px; color: var(--ink-2); font-weight: 600; line-height: 1.45; }

  .list { position: absolute; left: 40px; top: 0; width: 230px; bottom: 24px; display: flex; flex-direction: column; gap: 8px; }
  .list .eye { margin: 2px 2px 2px; }
  .opt { display: flex; flex-direction: column; gap: 6px; text-align: left; padding: 11px 13px; border-radius: 14px; background: var(--card); border: 1px solid var(--edge);
    box-shadow: inset 0 1px 0 var(--hi), 0 4px 12px var(--shadow); transition: border-color .2s, transform .2s; }
  .opt:hover { transform: translateY(-1px); border-color: color-mix(in srgb, var(--gold) 60%, var(--edge)); }
  .opt.on { border-color: var(--gold); box-shadow: inset 3px 0 0 var(--gold), 0 6px 16px var(--shadow); }
  .ot { display: flex; align-items: center; gap: 7px; } .ot b { font-size: 13px; font-weight: 850; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; }
  .chips em { font-style: normal; font-size: 9px; font-weight: 850; letter-spacing: .06em; text-transform: uppercase; padding: 1px 6px; border-radius: 5px; color: var(--btn-ink); background: var(--btn); }
  .meta { display: flex; flex-direction: column; gap: 1px; font-size: 10.5px; font-weight: 650; color: var(--ink-2); }
  .meta i { font-style: normal; font-weight: 850; color: var(--ink); font-variant-numeric: tabular-nums; }
  .note { margin-top: auto; font-size: 10.5px; color: var(--ink-3); font-weight: 600; line-height: 1.4; }

  .board { left: 286px; top: 0; width: 560px; bottom: 24px; display: flex; flex-direction: column; }
  .board .pnh span { text-transform: none; letter-spacing: 0; font-size: 11px; font-weight: 700; }
  .sect { padding: 12px 18px 6px; }
  .left { margin-top: 7px; padding-left: 8px; border-left: 2px solid var(--gold); font-size: 11.5px; font-weight: 600; line-height: 1.4; color: var(--ink-2); }
  .lbl { display: block; margin-bottom: 7px; font-size: 9.5px; font-weight: 850; letter-spacing: .16em; text-transform: uppercase; color: var(--ink-2); }

  .party { display: flex; gap: 8px; }
  .pc { position: relative; width: 98px; text-align: left; }
  .pc .fr { position: relative; display: block; height: 176px; overflow: hidden; transform: skewX(-8deg); border-radius: 7px; background: var(--tile);
    border: 1.5px solid var(--edge); box-shadow: 0 6px 14px var(--shadow); transition: box-shadow .2s; }
  .pc .un { position: absolute; inset: 0 -12px; transform: skewX(8deg); }
  .pc .un :global(img) { position: absolute; max-width: none; }
  .pc .nm { position: absolute; left: -10px; right: -10px; bottom: 0; padding: 20px 14px 6px; transform: skewX(8deg); font-size: 11px; font-weight: 850; color: #fff; text-align: center;
    background: linear-gradient(transparent, #0a1422d9 70%); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pc.Kept .fr { border-color: var(--gold); }
  .pc.Swapped .fr { border-color: var(--water); }
  .pc.Open .fr { border: 1.5px dashed var(--edge); background: transparent; box-shadow: none; }
  .pc.Open .nm { background: none; color: var(--ink-3); }
  .pc.sel .fr { box-shadow: 0 0 0 2px var(--gold-2), 0 0 16px #e0ad4a88; }
  .badge { position: absolute; top: 6px; left: 8px; z-index: 1; font-style: normal; font-size: 8.5px; font-weight: 850; letter-spacing: .08em; text-transform: uppercase; padding: 1px 5px; border-radius: 4px; color: #fff; }
  .Kept .badge { background: linear-gradient(180deg, var(--gold-2), var(--gold-ink)); }
  .Swapped .badge { background: linear-gradient(180deg, #6fb8ff, #2f7fd6); }
  .Open .badge { background: #8a8f9c; }
  .back { position: absolute; top: 6px; right: 6px; font-size: 8px; font-weight: 850; letter-spacing: .08em; text-transform: uppercase; padding: 1px 5px; border-radius: 4px; color: #fff; background: #0a1422a6; }

  /* main hand tall on the left; up to 12 more (additional slots included) in two rows */
  .grid { display: grid; grid-template-columns: 1.25fr repeat(6, 1fr); gap: 7px; }
  .wt, .sm { position: relative; height: 58px; border-radius: 8px; overflow: hidden; background: var(--tile); border: 1.5px solid var(--edge); transition: box-shadow .2s, transform .2s; }
  .wt:hover, .sm:hover { transform: translateY(-1px); }
  .wt img { position: absolute; inset: 4px; width: calc(100% - 8px); height: calc(100% - 8px); object-fit: contain; }
  .wt.main { grid-row: span 2; height: auto; }
  .sums { display: grid; grid-template-columns: repeat(8, 1fr); gap: 7px; }
  .sm { height: 64px; }
  .sm img { width: 100%; height: 100%; object-fit: cover; object-position: center 22%; }
  .fs { position: absolute; left: 4px; bottom: 3px; font-size: 8px; font-weight: 850; letter-spacing: .06em; text-transform: uppercase; padding: 0 4px; border-radius: 3px; color: #fff; background: #0a1422a6; }
  .dot { position: absolute; right: 5px; top: 5px; width: 8px; height: 8px; border-radius: 50%; box-shadow: 0 0 0 1.5px #fff; }
  .Kept .dot { background: var(--gold); } .Swapped .dot { background: var(--water); } .Open .dot { background: #8a8f9c; }
  .wt.Kept, .sm.Kept { border-color: color-mix(in srgb, var(--gold) 70%, var(--edge)); }
  .wt.Swapped, .sm.Swapped { border-color: color-mix(in srgb, var(--water) 70%, var(--edge)); }
  .wt.Open, .sm.Open { border-style: dashed; background: transparent; }
  .wt.sel, .sm.sel { box-shadow: 0 0 0 2px var(--gold-2), 0 0 12px #e0ad4a88; }

  .side { position: absolute; left: 860px; right: 40px; top: 0; bottom: 24px; display: flex; flex-direction: column; gap: 10px; }
  .side .panel { position: relative; }
  .side .pnb { padding: 10px 16px 12px; }
  .why .pnb p { line-height: 1.45; font-weight: 600; color: var(--ink-2); }
  .why b { color: var(--ink); font-weight: 850; }
  .sw { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
  .was { text-decoration: line-through; text-decoration-color: #c8432f99; color: var(--ink-3); font-weight: 700; }
  .arrow { color: var(--gold); font-weight: 900; }
  .reason { margin-top: 6px; font-size: 11.5px; }
  .all { color: var(--ink-3) !important; font-size: 11.5px; }
  .nchips { display: flex; flex-wrap: wrap; gap: 5px; }
  .nchips span { font-size: 10.5px; font-weight: 750; padding: 2px 8px; border-radius: 999px; }
  .nchips .ok { color: #1f7a48; background: color-mix(in srgb, var(--good) 16%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--good) 40%, transparent); }
  .nchips .no { color: #a8291c; background: #e2584a1f; box-shadow: inset 0 0 0 1px #e2584a55; }
  :global(:root[data-style$="dark"]) .nchips .ok { color: #7fe0a8; }
  :global(:root[data-style$="dark"]) .nchips .no { color: #ff9b8f; }
  .notes { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .scroll { flex: 1; min-height: 0; overflow: auto; }
  .cm { font-size: 11px; line-height: 1.5; color: var(--ink-2); font-weight: 600; white-space: pre-line; }
  .rot { list-style: none; margin-top: 8px; display: flex; flex-direction: column; gap: 6px; }
  .rot li { display: flex; flex-direction: column; gap: 2px; padding-left: 10px; border-left: 2px solid var(--gold); }
  .rot span { font-size: 9px; font-weight: 850; letter-spacing: .12em; text-transform: uppercase; color: var(--gold-ink); }
  .rot em { font-style: normal; font-size: 11px; font-weight: 650; color: var(--ink); }
  .why .pnb { max-height: 250px; overflow-y: auto; }
  .olbl { display: block; margin: 10px 0 5px; font-size: 9.5px; font-weight: 850; letter-spacing: .14em; text-transform: uppercase; color: var(--ink-3); }
  .opts { display: flex; flex-direction: column; gap: 5px; }
  .oo { display: flex; align-items: center; gap: 8px; padding: 5px 6px 5px 9px; border-radius: 9px; background: var(--card-2); box-shadow: inset 0 0 0 1px var(--edge-2); }
  .oo > div { flex: 1; min-width: 0; }
  .oo b { display: block; font-size: 11.5px; font-weight: 800; }
  .oo span { display: block; font-size: 10px; font-weight: 600; color: var(--ink-3); line-height: 1.3; }
  .oo button { flex: none; padding: 3px 11px; border-radius: 999px; font-size: 10.5px; font-weight: 800; color: var(--btn-ink); background: var(--btn); border: 1px solid var(--btn-edge); }
  .undo { align-self: flex-start; margin-top: 2px; font-size: 10.5px; font-weight: 750; color: var(--ink-2); text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }
  .note.borrowed { margin-top: 4px; color: var(--ink-2); } .note.borrowed b { color: var(--ink); }
</style>
