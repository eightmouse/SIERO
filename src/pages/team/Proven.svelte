<script lang="ts">
  /*
   * Proven teams: the raid's wiki teams (each one a clear somebody recorded), adapted
   * to the collection. Every piece is either the wiki's own pick, a replacement with
   * the reason it was chosen, or an open slot. Until collection import exists, the
   * collection is a sample mid-level account.
   */
  import { art } from "../../lib/art";
  import { portrait } from "../../lib/fit";
  import { ui } from "../../lib/state.svelte";
  import { provenTeams, type ProvenTeam, type ProvenSlot } from "../../lib/api";
  import { raidById } from "../../lib/raids.svelte";
  import ElementMark from "../../lib/components/ElementMark.svelte";

  let teams: ProvenTeam[] = $state([]);
  let loading = $state(false);
  let pick = $state(0);
  let focus: { kind: string; slot: ProvenSlot } | null = $state(null);

  $effect(() => {
    const raid = ui.pick;
    loading = true;
    provenTeams(raid).then((t) => {
      if (ui.pick !== raid) return;
      teams = t;
      pick = 0;
      focus = null;
      loading = false;
    });
  });

  const team = $derived(teams[pick]);
  const boss = $derived(raidById(ui.pick));
  // the first replacement explains itself until another piece is picked
  const shown = $derived(focus ?? (team ? firstSwap(team) : null));

  function firstSwap(t: ProvenTeam): { kind: string; slot: ProvenSlot } | null {
    for (const [kind, list] of [["Character", t.slots], ["Weapon", t.weapons], ["Summon", t.summons]] as const) {
      const s = list.find((x) => x.how !== "Kept");
      if (s) return { kind, slot: s };
    }
    return null;
  }

  const SETUP: Record<string, string> = { fa: "Full auto", noca: "CA off", caoff: "CA off", hideca: "CA hidden", blue: "Speed", guard: "Guard", refresh: "Refresh", manual: "Manual", host: "Host" };
  const setupLabels = (tags: string[]) => [...new Set(tags.map((t) => SETUP[t.split("=")[0]] ?? null).filter(Boolean))] as string[];
  const NEED: Record<string, string> = {
    cleanse: "Cleanse", veil: "Veil", debuff_res: "Debuff res. up", dispel_guard: "Dispel protection", dispel: "Dispel",
    heal: "Heal", regen: "Regen", shield: "Shield", damage_cut: "DMG cut", dodge: "Dodge", cover: "Cover", def_buff: "DEF up",
    delay: "Delay", def_down: "DEF down", atk_down: "ATK down", multiattack_down: "DA/TA down", debuff_res_down: "Debuff res. down",
    atk_buff: "ATK up", multiattack_buff: "DA/TA up", echo_buff: "Echo", cap_buff: "DMG cap up", ca_buff: "C.A. up",
    charge_bar: "Charge bar", charge_gain: "Charge gain", supplemental: "Supplemental", amplify: "Amplify", crit_buff: "Crit up",
    double_strike: "Double strike", cooldown: "Cooldowns", ca_reactivation: "C.A. reactivation", drain: "Drain", armored: "Armored",
  };
  const need = (a: string) => NEED[a.split("/")[0]] ?? a.split("/")[0].replace(/_/g, " ");
  const kept = (l: ProvenSlot[]) => l.filter((s) => s.how === "Kept").length;
  const nameOf = (s: ProvenSlot) => (s.how === "Open" ? s.wiki : s.name);
  const turns = (r: string) => r.split("\n--\n").map((t) => t.split("\n"));
</script>

<div class="tabpane" class:on={ui.teamTab === 3}>
  {#if loading}
    <div class="empty"><p>Reading the wiki's teams…</p></div>
  {:else if !team}
    <div class="empty panel">
      <b>No recorded teams for {boss?.name ?? "this raid"} yet</b>
      <p>Proven teams start from clears the wiki has on record. This raid has none, so SIERO falls back to building from damage maths.</p>
    </div>
  {:else}
    <!-- left: the teams to choose from -->
    <div class="list">
      <span class="eye">Proven teams · your collection</span>
      {#each teams as t, i}
        <button class="opt" class:on={i === pick} onclick={() => { pick = i; focus = null; }}>
          <span class="ot"><ElementMark el={t.element} size={16} /><b>{t.title || t.class}</b></span>
          <span class="chips">{#each setupLabels(t.setup) as l}<em>{l}</em>{/each}</span>
          <span class="meta">
            <span><i>{kept(t.slots)}/{t.slots.length}</i> characters yours</span>
            <span><i>{kept(t.weapons)}/{t.weapons.length}</i> weapons</span>
            <span>{#if t.covered.length + t.missing.length}<i>{t.covered.length}/{t.covered.length + t.missing.length}</i> raid needs{:else}no special raid needs{/if}</span>
          </span>
        </button>
      {/each}
      <p class="note">Each one is a clear recorded on the wiki, changed only where your collection differs. Collection: sample mid-level account (import comes later).</p>
    </div>

    <!-- middle: the team -->
    <div class="panel board">
      <div class="pnh"><b>{team.class}</b><span>{team.mc_skills.join(" · ")}</span></div>
      <div class="sect"><span class="lbl">Party</span>
        <div class="party">
          {#each team.slots as s, i}
            <button class="pc {s.how}" class:sel={shown?.slot === s} onclick={() => (focus = { kind: "Character", slot: s })} title={nameOf(s)}>
              <span class="fr">
                {#if s.how !== "Open"}<span class="un"><img src={art(`npc_t_${s.id}.png`)} alt="" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} use:portrait={{ zoom: 1, lift: .05, key: s.id }} /></span>{/if}
                <b class="nm">{nameOf(s)}</b>
              </span>
              <em class="badge">{s.how === "Kept" ? "Yours" : s.how === "Swapped" ? "Swap" : "Open"}</em>
              {#if i >= 3}<span class="back">Back</span>{/if}
            </button>
          {/each}
        </div>
      </div>
      <div class="sect"><span class="lbl">Grid</span>
        <div class="grid">
          {#each team.weapons as s, i}
            <button class="wt {s.how}" class:main={i === 0} class:sel={shown?.slot === s} onclick={() => (focus = { kind: "Weapon", slot: s })} title={nameOf(s)}>
              {#if s.how !== "Open"}<img src={art(`weapon_b_${s.id}.png`)} alt="" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} />{/if}
              <i class="dot"></i>
            </button>
          {/each}
        </div>
      </div>
      <div class="sect"><span class="lbl">Summons</span>
        <div class="sums">
          {#each team.summons as s, i}
            <button class="sm {s.how}" class:sel={shown?.slot === s} onclick={() => (focus = { kind: "Summon", slot: s })} title={nameOf(s)}>
              {#if s.how !== "Open"}<img src={art(`summon_b_${s.id}.png`)} alt="" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} />{/if}
              <i class="dot"></i>{#if i === 1}<span class="fs">Friend</span>{/if}
            </button>
          {/each}
        </div>
      </div>
    </div>

    <!-- right: why, what the raid needs, the wiki's notes -->
    <div class="side">
      <div class="panel why">
        <div class="pnh"><b>Why this piece</b><span>{shown?.kind ?? ""}</span></div>
        <div class="pnb">
          {#if !shown}
            <p class="all">You own every piece of this team as the wiki ran it.</p>
          {:else if shown.slot.how === "Kept"}
            <p><b>{shown.slot.name}</b> is the wiki's own pick, and you own it.</p>
          {:else if shown.slot.how === "Swapped"}
            <p class="sw"><span class="was">{shown.slot.wiki}</span><span class="arrow">→</span><b>{shown.slot.name}</b></p>
            <p class="reason">{shown.slot.why.charAt(0).toUpperCase() + shown.slot.why.slice(1)}.</p>
          {:else}
            <p><b>{shown.slot.wiki}</b>: nothing you own fits this slot.</p>
          {/if}
        </div>
      </div>
      <div class="panel needs">
        <div class="pnh"><b>What this raid needs</b><span>from its wiki teams</span></div>
        <div class="pnb">
          {#if team.covered.length + team.missing.length === 0}
            <p class="all">Nothing beyond what any team brings: damage decides this one.</p>
          {:else}
            <div class="nchips">
              {#each team.covered as a}<span class="ok">✓ {need(a)}</span>{/each}
              {#each team.missing as a}<span class="no">✕ {need(a)}</span>{/each}
            </div>
          {/if}
        </div>
      </div>
      <div class="panel notes">
        <div class="pnh"><b>Wiki notes</b><span>{team.rotation ? "and rotation" : ""}</span></div>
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
</style>
