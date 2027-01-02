<script lang="ts">
  import { art } from "../lib/art";
  import { inApp, type Reference } from "../lib/api";
  import { ui, go } from "../lib/state.svelte";
  import { BOSSES, bossThumb, BUILD_STATS } from "../lib/sample";
  import Party from "./team/Party.svelte";
  import Grid from "./team/Grid.svelte";
  import Reasoning from "./team/Reasoning.svelte";
  import Proven from "./team/Proven.svelte";
  import Details from "./team/Details.svelte";
  import { ofBuild, ofProven } from "../lib/drawbacks";
  import { raidById, raidThumb, encounters, PLAN_LABEL } from "../lib/raids.svelte";
  import { builder, generate, generated, gridGap, isCurrent, isOutdated, openSkills, referenceTeam, current, sourceNow } from "../lib/current.svelte";
  import { loadInventory } from "../lib/owned.svelte";
  import { openAccount } from "../lib/state.svelte";
  import { refusalWords, type Answer, type Remedy } from "../lib/personal";
  import Basis from "./team/Basis.svelte";
  import { summary } from "./team/basis";
  const build = $derived(generated());
  const reference = $derived(!builder.show || ui.teamTab === 3 ? referenceTeam() : undefined);
  const details = $derived(ui.teamTab === 3 ? undefined : build?.details);
  const boost = (domain: string) => build?.evaluation?.domains?.find((d) => d.domain === domain)?.total;
  const boosts = $derived(details ? { normal: boost("normal_skill_boost"), omega: boost("omega_skill_boost") } : {});

  // A recorded team is compared with the registered Inventory.
  $effect(() => { if (reference && ui.screen === "team") loadInventory(); });

  const TABS = ["Party", "Grid & summons", "Reasoning", "Proven teams"];
  // The design preview uses the original Tiamat team.
  const boss = BOSSES.find((b) => b.key === "tiamat")!;
  let statsOpen = $state(false);
  let statsBtn = $state<HTMLButtonElement>();
  // Only the design preview can use sample numbers.
  const stats = $derived(reference?.grid_stats.map(([group, label, value, fill]) => ({ group, label, value, fill, from: "" })) ?? (builder.show ? [] : BUILD_STATS));
  $effect(() => {
    ui.pick; ui.screen; ui.teamTab; builder.show; builder.result; reference;
    statsOpen = false;
  });
  // Configured copies report their own skills, which can differ from the pack's list.
  const listed = $derived(build && ui.teamTab !== 3
    ? build.selections.weapons.filter((w) => w.copy_uid == null || !build.evidence.some((e) => e.kind === "equipment" && e.message.startsWith(`${w.name} #${w.copy_uid} SL`))).map((w) => w.id)
    : (reference?.weapons ?? []).flatMap((w) => (w.how === "Open" ? [] : [w.id])));
  const picked = $derived(raidById(ui.pick));
  const real = $derived((!!reference || builder.show) && picked);
  // The builder has no answer for this raid and strategy yet: a decline, a build in flight or nothing.
  const declined = $derived(isCurrent() && !!builder.decline);
  const supported = $derived(!!picked && !!encounters.profiles[picked.id]);
  const refused = $derived(isCurrent() && !!builder.refusal);
  const mine = $derived(sourceNow() === "inventory");
  const outdated = $derived(builder.show && ui.teamTab !== 3 && !builder.pending && !ui.reveal && isOutdated());
  let basisDialog = $state<Basis>();
  const fromMine = $derived(build && builder.personal ? summary(builder.personal) : null);
  /** Weapons of the team whose skills SIERO picked. */
  const toCheck = $derived(fromMine && build ? openSkills().length : 0);
  /** Why there is no team: the engine's answer. */
  const answer = $derived.by((): Answer | null => {
    const name = picked?.name ?? "this raid";
    if (refused && builder.refusal) {
      const refusal = builder.refusal;
      if (typeof refusal === "object" && "class_equipment" in refusal) {
        const messages = {
          unknown_option: "This familiar is unavailable in the current catalog.",
          incompatible_class: "The requested class cannot equip this familiar.",
          class_locked: "The compatible class is marked as locked.",
          no_compatible_class: "SIERO could not find an eligible class and main hand for this familiar.",
          ownership_unknown: "Ownership of this familiar is unknown. Mark it as owned to equip it.",
          not_owned: "This familiar is marked absent.",
        };
        return { title: "Class equipment unavailable", text: messages[refusal.class_equipment], remedy: "classes" };
      }
      return refusalWords(refusal, name, !builder.personal?.copies.length);
    }
    return null;
  });
  const REMEDY: Record<Exclude<Remedy, null>, [string, () => void]> = {
    classes: ["Check your classes", () => openAccount("classes")], skills: ["Check your class skills", () => openAccount("skills")],
    battle: ["Change strategy", () => go("raids")], raids: ["Choose another raid", () => go("raids")], inventory: ["Open your Inventory", () => { ui.account = false; go("collection"); }],
  };
  /** "Tiamat Omega (Impossible)" as its name and its difficulty, which goes on the line below. */
  const named = (name: string) => { const m = name.match(/^(.+) \(([^()]+)\)$/); return m ? { name: m[1], grade: m[2] } : { name, grade: "" }; };
  /** What the team takes for granted, for the button that explains it. */
  const open = $derived([fromMine?.assumed.length ? `${fromMine.assumed.length} assumed` : "", toCheck ? `check ${toCheck} ${toCheck === 1 ? "weapon" : "weapons"}` : ""].filter(Boolean).join(" · "));
  const buildHere = () => picked && generate(picked.id);
  /** What the numbers in Details stand for, as the engine reports it. */
  const basis = (r: Reference | undefined) => !r ? "Generated" :
    [`At ${r.hp}% HP`, r.elemental_advantage && "with elemental superiority", !r.charge_attacks && "charge attacks off"].filter(Boolean).join(", ");
</script>

<section class="screen" class:result={builder.show} class:on={ui.screen === "team"}>
  <div class="t-head">
    <div class="encounter">
      {#if real && picked}
        {@const raid = named(picked.name)}
        <span class="tmini"><img src={art(raidThumb(picked))} alt="" /></span>
        <div class="who"><b title={picked.name}>{raid.name}</b><span>{[raid.grade, picked.level ? `Lv ${picked.level}` : "", !picked.element || picked.element === "any" ? "Any element" : picked.element[0].toUpperCase() + picked.element.slice(1)].filter(Boolean).join(" · ")} <button onclick={() => go("raids")}>Change raid</button></span></div>
      {:else}
        <span class="tmini"><img src={art(bossThumb(boss.key))} alt="" /></span>
        <div class="who"><b>{boss.name}</b><span>Lv {boss.lv} · Wind <button onclick={() => go("raids")}>Change raid</button></span></div>
      {/if}
      {#if (builder.result || builder.decline || inApp) && (!builder.show || ui.teamTab === 3)}
        <button class="btn" onclick={() => { builder.show = true; ui.teamTab = 0; }}>{builder.result && isCurrent() ? "Back to build" : "Back to builder"}</button>
      {:else if builder.show}
        {#if fromMine}<button class="inventory mine" class:open={open && !outdated} aria-haspopup="dialog" title={toCheck && !outdated ? "SIERO picked skills you haven't confirmed." : undefined} onclick={() => basisDialog?.open()}>Your Inventory{#if !outdated}<small>{open || "What the team rests on"}</small>{/if}</button>
          <span role="status">{#if outdated}<button class="stale" title="Your Inventory or account changed after this team was built." onclick={buildHere}><b>Out of date</b> Build again</button>{/if}</span>
        {:else}<span class="inventory">{mine ? "Your Inventory" : build?.inventory_label ?? "Test inventory"}</span>{/if}
      {/if}
    </div>
    {#if details || reference || !builder.show}
      <button class="statsbtn" bind:this={statsBtn} aria-label="Details" title="Details" aria-expanded={statsOpen} class:on={statsOpen} onclick={(e) => { e.stopPropagation(); statsOpen = !statsOpen; }}>
        <span aria-hidden="true">i</span></button>
    {/if}
    <nav class="seg">
      <span class="pill" style:transform="translateX({112 * ui.teamTab}px)"></span>
      {#each TABS as label, i}<button class:on={ui.teamTab === i} onclick={() => (ui.teamTab = i)}>{label}</button>{/each}
    </nav>
  </div>
  {#if statsOpen && (details || reference || !builder.show)}
    <Details rows={details ?? stats.map((s) => ({ group: s.group, label: s.label, value: s.value }))} totals={boosts} drawbacks={details && build ? ofBuild(build) : reference ? ofProven(reference) : []} generated={!!details} gap={reference ? gridGap(reference) : ""} weapons={listed} open={details ? builder.personal?.open_places ?? [] : []}
      element={(details ? build?.element : reference?.element) ?? (real ? "" : "fire")}
      caption={details ? basis(build?.evaluation?.reference) : real ? "Proven · pack levels, keys excluded" : "what the grid and summons add up to"} />
  {/if}
  {#if builder.show && !build}
    <div class="tabpane decline" class:on={ui.teamTab !== 3}>
      <div class="panel">
        {#if builder.pending || ui.reveal}
          <h2>Building…</h2>
          <p>Evaluating {picked?.name ?? "this raid"} · {PLAN_LABEL[builder.plan]}.</p>
        {:else if declined}
          <h2>No team this time</h2>
          <p>{builder.decline}</p>
          <button class="btn dark" onclick={() => go("raids")}>Review raid and strategy</button>
          <button class="btn" onclick={() => ui.teamTab = 3}>Proven teams</button>
        {:else if answer}
          {@const remedy = answer.remedy && REMEDY[answer.remedy]}
          <h2>{answer.title}</h2>
          <p>{answer.text}</p>
          {#if answer.list?.length}<ul>{#each answer.list as line}<li>{line}</li>{/each}</ul>{/if}
          {#if outdated}<p class="changed">You've changed something since. SIERO can try again.</p><button class="btn dark" onclick={buildHere}>Build again →</button>{/if}
          {#if builder.refusal && typeof builder.refusal === "object" && "class_equipment" in builder.refusal}
            <button class="btn" class:dark={!outdated} onclick={() => openAccount("equipment")}>Check class equipment</button>
            <button class="btn" onclick={() => go("raids")}>Change class equipment choice</button>
          {:else if remedy}<button class="btn" class:dark={!outdated} onclick={remedy[1]}>{remedy[0]}</button>{/if}
          {#if refused && builder.personal?.copies.length}<button class="btn" aria-haspopup="dialog" onclick={() => basisDialog?.open()}>What SIERO looked at</button>{/if}
          {#if current.teams.length}<button class="btn" onclick={() => ui.teamTab = 3}>Proven teams</button>{/if}
        {:else if !encounters.loaded || supported}
          <h2>No team built yet</h2>
          <p>Nothing has been generated for <b>{picked?.name ?? "this raid"}</b>{supported ? ` with the ${PLAN_LABEL[builder.plan]} strategy` : ""}. {mine ? "SIERO builds it from the characters, weapons and summons in your Inventory." : "Build one from the test inventory. Your own Inventory isn't used for it."}</p>
          <button class="btn dark" disabled={!supported} onclick={buildHere}>Build my team →</button>
          <button class="btn" onclick={() => go("raids")}>Change raid or strategy</button>
          {#if current.teams.length}<button class="btn" onclick={() => ui.teamTab = 3}>Proven teams</button>{/if}
        {:else}
          <h2>Builder not available for this raid</h2>
          <p>The builder doesn't support <b>{picked?.name ?? "this raid"}</b> yet, so no team is generated for it.{current.teams.length ? " Recorded setups are under Proven teams." : ""}</p>
          <button class="btn dark" onclick={() => go("raids")}>Choose another raid</button>
          {#if current.teams.length}<button class="btn" onclick={() => ui.teamTab = 3}>Proven teams</button>{/if}
        {/if}
      </div>
    </div>
  {:else}
    <Party more={() => basisDialog?.open()} />
    <Grid more={() => basisDialog?.open()} />
    {#key build}<Reasoning />{/key}
  {/if}
  <Basis bind:this={basisDialog} />
  <Proven />
</section>

<svelte:window onclick={() => (statsOpen = false)} onkeydown={(e) => { if (e.key === "Escape" && statsOpen) { statsOpen = false; statsBtn?.focus(); } }} />

<style>
  .result.on { transition-delay: 0s; transition-duration: .28s, .4s, .28s; }
  @media (prefers-reduced-motion: reduce) {
    .result, .result.on, .result :global(.tabpane) { transition: none; }
  }
  .decline { display: grid; place-items: center; }
  .decline .panel { position: relative; max-width: 550px; padding: 32px; text-align: center; }
  .decline p { margin: 14px 0 24px; line-height: 1.6; }
  .decline .btn + .btn { margin-left: 8px; }
  .decline .btn:disabled { opacity: .55; cursor: not-allowed; transform: none; }
  /* Details has its own look: a navy, gold-trimmed button and a character-sheet window */
  .statsbtn { flex: none; margin-left: auto; display: flex; align-items: center; justify-content: center; width: 34px; height: 34px; border-radius: 50%; font: bold italic 22px Georgia, serif; color: #f8ecd0;
    background: linear-gradient(180deg, #2a3d68, #16223f); border: 1px solid var(--gold); text-shadow: 0 1px 0 #0008;
    box-shadow: inset 0 1px 0 #ffffff2e, inset 0 0 0 2px #16223f, inset 0 0 0 3px #e0ad4a55, 0 4px 12px var(--shadow); transition: transform .2s, box-shadow .25s; }
  .statsbtn:hover { transform: translateY(-1px); box-shadow: inset 0 1px 0 #ffffff2e, inset 0 0 0 2px #16223f, inset 0 0 0 3px #e0ad4a99, 0 0 14px #e0ad4a66, 0 4px 12px var(--shadow); }
  .statsbtn.on { transform: translateY(1px); background: linear-gradient(180deg, #16223f, #22335a); }
  .inventory { flex: none; font-weight: 700; color: var(--ink-2); }
  /* Same two lines as the raid, set apart by a hairline instead of a box. */
  .mine { position: relative; padding: 3px 24px 3px 15px; text-align: left; line-height: 16px; border-radius: 0 9px 9px 0; color: var(--ink); transition: background .2s; }
  .mine::before { content: ""; position: absolute; left: 0; top: 3px; bottom: 3px; width: 1px; background: linear-gradient(transparent, var(--gold), transparent); }
  .mine::after { content: "›"; position: absolute; right: 9px; top: 50%; translate: 0 -54%; font-size: 17px; font-weight: 800; color: var(--accent-text); }
  .mine:hover { background: var(--card-2); }
  .mine small { display: block; font-size: 11px; font-weight: 650; color: var(--ink-2); }
  .mine.open small { font-weight: 750; color: var(--accent-text); text-decoration: underline dashed 1px var(--gold); text-underline-offset: 3px; }
  .decline ul { display: inline-block; margin: -10px 0 22px; padding-left: 18px; text-align: left; line-height: 1.6; } .decline li::marker { color: var(--gold); } .decline .changed { margin-top: 0; font-weight: 750; }
  .stale { padding: 5px 11px; border-radius: 9px; font-weight: 750; white-space: nowrap; color: var(--ink); background: color-mix(in srgb, var(--warn) 18%, var(--card)); border: 1px solid var(--warn); } .stale:hover { background: color-mix(in srgb, var(--warn) 30%, var(--card)); }
  .stale b { margin-right: 6px; padding-right: 7px; border-right: 1px solid var(--warn); }
  .encounter { display: flex; align-items: center; gap: 12px; min-width: 0; }
  :global([data-style^="glass"]) .encounter { background: var(--panel); padding: 5px 16px 5px 6px; border-radius: 14px; margin: -5px -6px; }
  .seg { flex: none; margin-left: auto; }
  .statsbtn + .seg { margin-left: 0; }
  .t-head { position: absolute; left: 40px; right: 40px; top: 18px; height: 38px; display: flex; align-items: center; gap: 12px; }
  .tmini { flex: none; width: 64px; height: 36px; border-radius: 9px; overflow: hidden; border: 2px solid var(--edge); }
  .tmini img { width: 100%; height: 100%; object-fit: cover; object-position: center 28%; display: block; transform: scale(1.18); }
  .who { min-width: 0; line-height: 17px; white-space: nowrap; }
  .who b { text-shadow: var(--heading-depth); display: block; overflow: hidden; text-overflow: ellipsis; font-weight: 850; font-size: 15px; letter-spacing: -.01em; }
  .who span { color: var(--ink-2); font-weight: 600; }
  .who button { margin-left: 6px; color: var(--ink); font-weight: 650; text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }
  .seg { position: relative; display: flex; padding: 3px; border-radius: 999px; background: var(--card); border: 1px solid var(--edge-2); box-shadow: inset 0 1px 0 var(--hi), 0 4px 14px var(--shadow); }
  .seg button { position: relative; z-index: 1; width: 112px; padding: 7px 0; border-radius: 999px; font-weight: 700; color: var(--ink-2); transition: color .3s; }
  .seg button.on { color: var(--btn-ink); text-shadow: 0 1px 0 var(--btn-edge); }
  .pill { position: absolute; top: 3px; left: 3px; width: 112px; height: calc(100% - 6px); border-radius: 999px; background: var(--btn); box-shadow: inset 0 1px 0 #ffffff8c, 0 0 0 1px var(--btn-edge); transition: transform .5s var(--ease); }
  :global(.tabpane) { position: absolute; left: 0; right: 0; top: 70px; bottom: 0; opacity: 0; transform: translateX(24px); pointer-events: none; transition: opacity .4s, transform .55s var(--ease); }
  :global(.tabpane.on) { opacity: 1; transform: none; }
  :global(.screen.on .tabpane.on) { pointer-events: auto; }
  :global(.tabpane.left) { transform: translateX(-24px); }
</style>
