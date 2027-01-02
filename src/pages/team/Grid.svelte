<script lang="ts">
  // Additional weapon slots: only some raids allow them (the sample raid, Tiamat Omega, doesn't).
  const ADDITIONAL = false;
  import { condition, effect as effectWords, say } from "../../lib/words";
  import ElementMark from "../../lib/components/ElementMark.svelte";
  import { art } from "../../lib/art";
  import { teamArtwork } from "../../lib/team-artwork";
  import { blade } from "../../lib/fit";
  import { ui, toast } from "../../lib/state.svelte";
  import { MAIN_WEAPON, GRID, GRID_ADDS, SUMMON_GROUPS, weaponArt, summonArt, type Weapon } from "../../lib/sample";
  import { skillBoostChecks } from "./skillBoostChecks";
  import { weaponOrder } from "./weaponOrder";
  import { because, builder, team, current, generated, openSkills } from "../../lib/current.svelte";
  const build = $derived(generated());
  import { tick, untrack } from "svelte";
  import { itemInfo, type DisplaySlot } from "../../lib/api";
  import { assumption, below, progressionUpgrade, SKILL_BASIS, type Registered } from "../../lib/personal";

  import { allItems, canEdit, copiesOf } from "../../lib/owned.svelte";
  import SkillLevelEditor from "../../lib/components/inventory/SkillLevelEditor.svelte";
  import Worth from "./Worth.svelte";
  import { ofBuild } from "../../lib/drawbacks";

  const real = $derived(team());
  import { openOf } from "./basis";
  let { more }: { /** Opens what the team rests on. */ more: () => void } = $props();
  type Selected = Extract<Registered, { outcome: "selected" }>;
  // The selected answer owns the evidence even after registered Inventory changes.
  function evaluated(kind: "weapon" | "summon", position: number): Selected | undefined {
    const slot = kind === "weapon" ? build?.selections.weapons[position] : build?.selections.summons[position];
    if (slot?.copy_uid == null) return;
    return builder.personal?.copies.find((copy): copy is Selected =>
      copy.outcome === "selected" && copy.kind === kind && copy.position === position &&
      copy.uid === String(slot.copy_uid) && copy.item_id === slot.id);
  }
  const picks = $derived(build ? openSkills() : []);
  function cue(kind: "weapon" | "summon", position: number) {
    const copy = evaluated(kind, position);
    if (!copy) return "";
    if (copy.weapon_skills?.some((skill) => skill.basis === "assumed")) return "Check skills";
    if (copy.standing === "upgrade" || copy.worth?.upgrade?.counted || progressionUpgrade(copy)) return "Counts upgrade";
    return assumption(copy) ? "Assumed" : "";
  }
  const tagOf = (s: DisplaySlot) => (build ? (builder.personal ? "" : "Test") : s.how === "Kept" ? "Kept" : s.how === "Swapped" ? "Swap" : "Open");
  const idOf = (s: DisplaySlot) => (s.how === "Open" ? "" : s.id);
  const nameOf = (s: DisplaySlot) => (s.how === "Open" ? s.wiki : s.name);
  type W = Weapon & { swap?: boolean; assumed?: boolean; vacant?: boolean };
  function equipment(kind: "weapon" | "summon", id: string, slot: number) {
    const selection = kind === "weapon" ? build?.selections.weapons[slot] : build?.selections.summons[slot];
    return teamArtwork(kind, id, selection?.id === id && !(kind === "summon" && slot === 1) ? selection.copy_uid : undefined, kind === "weapon");
  }
  const main = $derived(real && real.weapons[0] ? {
    id: idOf(real.weapons[0]), name: nameOf(real.weapons[0]),
    note: build ? build.class : real.weapons[0].how === "Swapped" ? `for ${real.weapons[0].wiki}` : real.weapons[0].how === "Kept" ? "as recorded" : "nothing fits",
    uncap: 0, maxUncap: 0, sl: 0, element: real.element,
  } : MAIN_WEAPON);
  const mainArt = $derived(real ? equipment("weapon", main.id, 0) : undefined);
  const order = $derived(weaponOrder(real?.weapons.map(idOf) ?? []));
  /** Places nobody fills. They come after the filled ones and aren't pieces, so nothing can be selected there. */
  const vacant = $derived({ weapon: build ? openOf(builder.personal, "weapon") : 0, summon: build ? openOf(builder.personal, "summon") : 0, sub_aura: build ? openOf(builder.personal, "sub_aura") : 0 });
  const grid: W[] = $derived(real ? [...order.slice(1).map(slot => {
    const s = real!.weapons[slot];
    const label = cue("weapon", slot);
    return { id: idOf(s), name: nameOf(s), tag: label || tagOf(s), assumed: !!label,
      open: s.how === "Open", swap: s.how === "Swapped" };
  }), ...Array.from({ length: vacant.weapon }, (): W => ({ name: "Open", open: true, vacant: true }) as W)] : GRID);
  /** Where the summons start among the pieces. */
  const first = $derived(build ? order.length : grid.length + 1);
  const summons = $derived(real ? [
    { label: "Main & support", size: "big" as const, items: real.summons.slice(0, 2).map((s, i) => ({ id: idOf(s), role: i ? "SUPPORT" : "MAIN", name: nameOf(s).replace(" (friend summon)", ""), note: i ? "a friend's summon" : (cue("summon", 0) || (tagOf(s) === "Kept" ? "as recorded" : tagOf(s))).toLowerCase() })) },
    { label: "Sub summons", size: "" as const, items: [...real.summons.slice(2, 6).map((s, i) => ({ id: idOf(s), role: "SUB", name: nameOf(s), note: (cue("summon", i + 2) || (tagOf(s) === "Kept" ? "as recorded" : tagOf(s))).toLowerCase() })), ...Array.from({ length: vacant.summon }, () => ({ id: "", role: "SUB", name: "Open", note: "your choice" }))] },
    { label: "Extra subs", size: "ex" as const, items: [...real.summons.slice(6).map((s, i) => ({ id: idOf(s), role: "EXTRA", name: nameOf(s), note: cue("summon", i + 6).toLowerCase() })), ...Array.from({ length: vacant.sub_aura }, () => ({ id: "", role: "EXTRA", name: "Open", note: "your choice" }))] },
  ].filter((g) => g.items.length) : SUMMON_GROUPS);
  // for a real team: every piece that differs from the recorded one, and why
  const changes = $derived(real?.reference ? [...real.weapons, ...real.summons].filter((s) => s.how !== "Kept") : []);
  let selection = $state(0);
  $effect(() => { build; selection = 0; pop = null; });
  // The contextual explanation for one Selected equipment entry (the cards keep their
  // acquisition tooltips). Placed below its entry, or above when there is no room.
  let root: HTMLDivElement;
  let popEl = $state<HTMLDivElement>();
  let pop = $state<number | null>(null);
  let popAt = $state({ x: 0, y: 0, above: false });
  /** How far down it can reach. Opened details scroll inside it. */
  let room = $state(0);
  let opener: HTMLElement | null = null;
  $effect(() => { if (ui.teamTab !== 1 || ui.screen !== "team") pop = null; });
  async function openFor(index: number, button: HTMLElement) {
    selection = index;
    if (pop === index) { pop = null; return; }
    pop = index;
    opener = button;
    const s = ui.scale || 1, r = button.getBoundingClientRect(), p = root.getBoundingClientRect();
    const x = Math.min(Math.max((r.left - p.left) / s, 40), 1280 - 40 - 330);
    popAt = { x, y: (r.bottom - p.top) / s + 6, above: false };
    // Measured at its full height first.
    room = Infinity;
    await tick();
    const h = popEl?.offsetHeight ?? 0;
    room = p.height / s - 8;
    if (popAt.y + h <= room) return;
    const top = (r.top - p.top) / s - 6;
    // Without room on either side it stands beside the list, so the entry stays in sight.
    const list = (button.closest(".ap")?.getBoundingClientRect().left ?? r.left) - p.left;
    popAt = top - h >= 0 ? { x, y: top, above: true } : { x: Math.max(40, list / s - 330 - 8), y: Math.max(0, room - h), above: false };
  }
  function closePop(refocus = false) {
    if (pop === null) return;
    pop = null;
    if (refocus) opener?.focus();
  }
  const items = $derived(build ? [
    ...order.map((slot, position) => {
      const w = build!.selections.weapons[slot];
      return { ...w, slot, kind: "weapon" as const, role: position ? "Grid " + position : "Main hand" };
    }),
    ...build.selections.summons.map((s, slot) => ({ ...s, slot, kind: "summon" as const, role: ["Main", "Support", "Sub 1", "Sub 2", "Sub 3", "Sub 4", "Extra 1", "Extra 2"][slot] })),
  ] : []);
  const chosen = $derived(items[selection]);

  // Each piece's own element, never the party's: the proven team's map, else the item record.
  const looked = $state<Record<string, string | null>>({});
  $effect(() => {
    const ids = [...[main.id, ...grid.map((w) => w.id)].map((id) => ["weapon", id] as const),
      ...(real ? summons.flatMap((g) => g.items.map((s) => ["summon", s.id] as const)) : [])].filter((x): x is readonly ["weapon" | "summon", string] => !!x[1]);
    const known = real?.reference?.elements ?? {};
    untrack(() => {
      for (const [kind, id] of ids) {
        if (id in looked || known[id]) continue;
        looked[id] = null;
        itemInfo(kind, id).then((info) => { looked[id] = info?.element ?? null; });
      }
    });
  });
  const elementOf = (id?: string) => (id ? real?.reference?.elements[id] ?? looked[id] ?? "" : "");

  // Selected equipment: repeated weapons grouped by identity, summons by slot.
  type Item = (typeof items)[number];
  const sameGroup = (a: Item | undefined, b: Item | undefined) =>
    !!a && !!b && a.kind === b.kind && (a.kind === "weapon" ? a.id === b.id : a.slot === b.slot);
  const groupsOf = (kind: string) => items.flatMap((item, i) =>
    item.kind === kind && items.findIndex((other) => sameGroup(other, item)) === i
      ? [{ index: i, item, members: items.filter((other) => sameGroup(other, item)) }] : []);
  const weaponGroups = $derived(groupsOf("weapon"));
  const summonGroups = $derived(groupsOf("summon"));
  const chosenGroup = $derived(items.filter((item) => sameGroup(item, chosen)));
  const boostChecks = $derived(chosen?.kind === "weapon"
    ? skillBoostChecks(build?.evaluation, chosenGroup.map((piece) => piece.slot)) : []);
  const isChosen = (i: number) => !!build && sameGroup(items[i], chosen);
  const positions = (members: Item[]) => {
    const grid = members.filter((m) => m.role !== "Main hand").map((m) => +m.role.replace("Grid ", ""));
    const runs = grid.length > 1 && grid.every((n, k) => !k || n === grid[k - 1] + 1) ? [`Grid ${grid[0]}–${grid[grid.length - 1]}`] : grid.map((n) => `Grid ${n}`);
    return [...(members.some((m) => m.role === "Main hand") ? ["Main hand"] : []), ...runs].join(", ");
  };

  /** Only the engine's own evidence for the chosen piece: its main-hand check, each configured
   *  copy's skills (with the values Details reports for that copy), or its summon aura. */
  const explanation = $derived.by(() => {
    if (!build || !chosen) return { shared: [] as string[], copies: [] as { label: string; text: string; values: string[] }[] };
    if (chosen.kind === "summon") {
      return { shared: build.evidence.flatMap((e) => e.kind === "summon" && e.slot === chosen.slot && e.id === chosen.id ? [say(e.message)] : []), copies: [] };
    }
    const messages = build.evidence.flatMap((e) => (e.kind === "equipment" ? [e.message] : []));
    const shared = chosenGroup.some((m) => m.role === "Main hand")
      ? messages.filter((m) => m.includes(` can wield ${chosen.name}.`)).map(say) : [];
    const configured = chosenGroup.flatMap((copy) => {
      if (copy.copy_uid == null) return [];
      const prefix = `${copy.name} #${copy.copy_uid} SL`;
      const message = messages.find((m) => m.startsWith(prefix));
      if (!message) return [];
      const label = message.slice(0, message.indexOf(": "));
      const values = build!.details.filter((row) => row.label.startsWith(label + " · ") && row.value !== null)
        .map((row) => `${effectWords(row.label.slice(label.length + 3))} ${format.format(row.value!)}${row.unit === "%" ? "%" : row.unit ? " " + row.unit : ""}`
          // Bonuses outside the grid totals say who they apply to.
          + (row.condition && !row.condition.endsWith("Already included in the grid.") ? ` (${condition(row.condition).replace(/\.$/, "")})` : ""));
      return [{ label: label.slice(copy.name.length + 1).replace(/ SL(\d+)$/, " · SL $1"), text: message.slice(label.length + 2), values }];
    });
    return { shared, copies: configured };
  });
  /** A summon in one of the four ordinary sub places without a sub aura that counts. The engine lists each one that does. */
  const statsOnly = $derived(!!build && chosen?.kind === "summon" && chosen.slot >= 2 && chosen.slot <= 5 && !explanation.shared.length);
  const editableItem = $derived(chosen?.kind === "weapon" && canEdit()
    ? allItems().find((item) => item.kind === "weapon" && item.id === chosen?.id && !item.gone) : undefined);
  const used = $derived(chosenGroup.flatMap((piece) => {
    const copy = evaluated(piece.kind, piece.slot);
    if (!copy) return [];
    const lower = below(copy), assumed = assumption(copy), upgrade = progressionUpgrade(copy);
    const skill = copy.skill_level;
    const lines = [
      lower && `Counts at ${lower}.${copy.limits.includes("transcendence_left_out") ? " What transcendence adds isn't included." : ""}`,
      assumed && `Assumed progression: ${assumed}.`,
      upgrade && `Counts upgrade: ${upgrade}.`,
      !upgrade && copy.standing === "upgrade" && "The team counts an upgrade for this copy.",
      skill?.basis === "confirmed" && `Evaluated at confirmed SL ${skill.value}.`,
      copy.limits.includes("transcendence_unknown") && "Transcendence was unspecified for this result.",
    ].filter((line): line is string => typeof line === "string" && line.length > 0);
    const registered = editableItem && piece.kind === "weapon"
      ? copiesOf({ kind: "weapon", id: piece.id }).find((row) => row.uid === copy.uid && row.item_id === piece.id && row.in_catalog)
      : undefined;
    return [{ copy, role: piece.role, lines, registered, canCheck: picks.some((entry) => entry.position === piece.slot && entry.copy.uid === copy.uid) }];
  }));
  /** What SIERO found about the copies of the chosen entry. Copies with the same answer share one. */
  const worths = $derived.by(() => {
    if (!build || !chosen) return [];
    const by = new Map<string, { worth: NonNullable<Extract<Registered, { outcome: "selected" }>["worth"]>; members: Item[] }>();
    for (const c of builder.personal?.copies ?? []) {
      if (c.outcome !== "selected" || c.kind !== chosen.kind || !c.worth) continue;
      const member = chosenGroup.find((m) => m.slot === c.position);
      if (!member) continue;
      const key = JSON.stringify(c.worth), row = by.get(key);
      if (row) row.members.push(member); else by.set(key, { worth: c.worth, members: [member] });
    }
    return [...by.values()];
  });
  /** Weapons whose drawback the numbers leave out. */
  const costly = $derived(new Set(build ? ofBuild(build).filter((d) => d.code === "copy_drawback_not_stated").flatMap((d) => d.names) : []));
  /** Whether another piece of the player's would do better in this entry's place. */
  const beaten = (members: Item[]) => (builder.personal?.copies ?? []).some((c) =>
    c.outcome === "selected" && members.some((m) => m.kind === c.kind && m.slot === c.position) && !!c.worth?.alternatives.some((a) => a.result === "stronger"));
  const format = new Intl.NumberFormat("en-US", { maximumFractionDigits: 1 });
</script>

{#snippet equipmentImage(file: string, classes: string)}
  {#key file}
    <img class={classes} src={art(file)} alt="" onerror={(event) => (event.currentTarget.setAttribute("hidden", ""))} />
  {/key}
{/snippet}

{#snippet inspect(i: number)}
  {#if build && items[i]}
    <button class="inspect" data-slot={items[i].slot} aria-label={items[i].role + " · " + items[i].name} aria-pressed={selection === i} onclick={() => { selection = i; pop = null; }}></button>
  {/if}
{/snippet}

<div class="tabpane" class:on={ui.teamTab === 1} class:left={ui.teamTab > 1} bind:this={root}>
  {#if !real && !current.loading && current.raid && current.raid !== "tiamat-impossible"}
    <p class="nosample">{#if current.error}<b>Couldn't build this raid's team:</b> {current.error}. Showing the sample.{:else}<b>No recorded clears for this raid yet.</b> Showing the sample team; building from damage maths comes next.{/if}</p>
  {/if}
  <div class="panel gp" class:extra={ADDITIONAL} class:wide={grid.length > 9}>
    <div class="pnh"><b>Weapon grid</b><span>{#if vacant.weapon + vacant.summon + vacant.sub_aura}<button class="whyopen" aria-haspopup="dialog" onclick={more}>Why are places open?</button>{/if}{build ? build.strategy : real ? "based on a recorded team" : "Omega · katana"}</span></div>
    <div class="gbody">
      <div class="tl wt main" class:chosen={isChosen(0)} class:marked={!!(real ? elementOf(main.id) : main.element)} data-tip={main.id ? `weapon:${main.id}` : undefined}><div class="fc"><div class="in">
        {@render inspect(0)}
        {#if mainArt?.file}{@render equipmentImage(mainArt.file, "wflat main")}{:else if !real && main.id}<img class="wf" src={art(weaponArt(main.id))} alt="" use:blade={{ angle: 64, inset: 22 }} />{/if}
        <span class="tg">MAIN</span><b class="nm">{main.name}<small>{main.note}{mainArt?.basis === "square" ? " · Catalog art" : ""}{cue("weapon", 0) ? " · " + cue("weapon", 0).toLowerCase() : ""}</small></b>
        {#if main.maxUncap}<span class="stars">{#each Array(main.maxUncap) as _, k}<i class:on={k < main.uncap}>★</i>{/each}</span>{/if}
        <span class="el"><ElementMark el={real ? elementOf(main.id) : main.element} size={18} /></span>
        {#if main.sl}<span class="sl">SL {main.sl}</span>{/if}
      </div></div></div>
      <div class="ggrid">
        {#each grid as w, i}
          {@const picture = real && w.id ? equipment("weapon", w.id, order[i + 1]) : undefined}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="tl wt" class:chosen={!w.vacant && isChosen(i + 1)} class:vacant={w.vacant} class:marked={!!elementOf(w.id)} data-tip={w.id ? `weapon:${w.id}` : undefined} class:om={w.omega} class:open={w.open} onclick={() => !real && w.open && toast("Added Heat of the Sun to slot 9")}><div class="fc"><div class="in">
            {#if !w.vacant}{@render inspect(i + 1)}{/if}
            {#if picture?.file}{@render equipmentImage(picture.file, "wflat")}{:else if !real && w.id}<img class="wf" src={art(weaponArt(w.id))} alt="" use:blade={{ blob: w.blob, inset: 14 }} />{/if}
            {#if w.tag}<span class="tg" class:add={w.open && !real} class:swap={w.swap} class:guess={w.assumed}>{w.tag}</span>{/if}
            {#if !w.open && elementOf(w.id)}<span class="el"><ElementMark el={elementOf(w.id)} size={15} /></span>{/if}
            {#if !w.open && w.maxUncap}<span class="stars">{#each Array(w.maxUncap) as _, k}<i class:on={k < (w.uncap ?? 0)}>★</i>{/each}</span>
              <span class="sl">SL {w.sl}</span>{/if}
            <b class="nm">{w.name}{#if w.open && !real}<em> +6%</em>{/if}{#if picture?.basis === "square"}<small>Catalog artwork</small>{/if}</b>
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
      <div class="pnh"><b>Selected equipment</b><span>{order.length} weapon{order.length === 1 ? "" : "s"} · {summonGroups.length} summons</span></div>
      <!-- Seven or more distinct weapons: denser rows, so both lists still fit. Select an entry
           for what it contributes; the cards' hover tooltips say where to get each piece. -->
      <div class="rack" class:dense={weaponGroups.length > 6}>
        <div class="eye"><span>Weapons</span><i>{weaponGroups.length} different</i></div>
        <div class="wlist">
          {#each weaponGroups as g}
            <button aria-pressed={sameGroup(chosen, g.item)} aria-expanded={pop === g.index} aria-controls="equip-pop" aria-haspopup="dialog"
              aria-label="{g.item.name}{g.members.length > 1 ? `, ${g.members.length} copies` : ""}, {positions(g.members)}"
              onclick={(e) => { e.stopPropagation(); openFor(g.index, e.currentTarget); }}>
              {#if elementOf(g.item.id)}<ElementMark el={elementOf(g.item.id)} size={15} />{:else}<i class="noel"></i>{/if}
              <b>{g.item.name}</b>{#if g.members.length > 1}<em>×{g.members.length}</em>{/if}
              {#if beaten(g.members)}<i class="better" title="One of your other weapons would do better here">↑</i>{/if}
              {#if costly.has(g.item.name)}<i class="cost" title="Its drawback isn't counted">!</i>{/if}
              {#if g.members.some((m) => m.role === "Main hand")}<small title="Main hand">M</small>{/if}
            </button>
          {/each}
        </div>
        <div class="eye sep"><span>Summons</span><i>main, friend, subs</i></div>
        <div class="slist">
          {#each summonGroups as g}
            <button aria-pressed={sameGroup(chosen, g.item)} aria-expanded={pop === g.index} aria-controls="equip-pop" aria-haspopup="dialog"
              aria-label="{g.item.role === 'Support' ? 'Friend support' : g.item.role}, {g.item.name}" title={g.item.role + " · " + g.item.name}
              onclick={(e) => { e.stopPropagation(); openFor(g.index, e.currentTarget); }}>
              <small class:lead={g.item.slot < 2}>{g.item.slot === 0 ? "M" : g.item.slot === 1 ? "F" : g.item.role.replace("Sub ", "S").replace("Extra ", "E")}</small><b>{g.item.name}</b>
            </button>
          {/each}
        </div>
        <p class="hint" class:costly={costly.size}>{#if costly.size}<i class="cost">!</i> Its drawback isn't counted.{" "}{/if}Select an entry to see what it contributes to this team.</p>
      </div>
    {:else if real}
      <div class="pnh"><b>What changed from the recorded grid</b><span>{changes.length ? `${changes.length} piece${changes.length === 1 ? "" : "s"}` : "nothing"}</span></div>
      <div class="pnb chg">
        {#each changes as c}
          <div class="cg">{#if c.how === "Swapped"}<p><span class="was">{c.wiki}</span> → <b>{c.name}</b></p><span>{because(c.why)}.</span>{:else if c.how === "Open"}<p><b>{c.wiki}</b></p><span>Nothing in the test inventory fits this slot.</span>{/if}</div>
        {:else}<p class="same">The whole grid and all summons are as recorded.</p>{/each}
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
            {@const index = first + [0, 2, 6][group] + i}
            {@const picture = real && s.id ? equipment("summon", s.id, index - first) : undefined}
            <div class="tl sm {g.size}" class:chosen={!!s.id && isChosen(index)} class:vacant={build && !s.id} class:main={s.role === "MAIN"} data-tip={s.id ? `summon:${s.id}` : undefined}><div class="fc"><div class="in">
              {#if s.id || !build}{@render inspect(index)}{/if}
              {#if picture?.file}{@render equipmentImage(picture.file, "")}{:else if !real && s.id}<img src={art(summonArt(s.id))} alt="" />{/if}<span class="shd"></span><span class="sheen"></span>
              <span class="sel" hidden={!s.id || !!real && !elementOf(s.id)}><ElementMark el={real ? elementOf(s.id) : "fire"} size={g.size === "ex" ? 15 : 17} /></span>
              <span class="lab"><small>{s.role}</small><b>{s.name}</b><span class:guess={s.note === "assumed" || s.note === "counts upgrade"}>{s.note}</span></span>
            </div></div></div>
          {/each}
        </div></div>
      {/each}
    </div>
  </div>
  {#if build && pop !== null && chosen}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div id="equip-pop" class="epop" class:above={popAt.above} role="dialog" tabindex="-1" aria-label="{chosen.name}: contribution" bind:this={popEl}
      style:left="{popAt.x}px" style:top="{popAt.y}px" style:max-height="{Math.min(430, popAt.above ? popAt.y : room - popAt.y)}px" onclick={(e) => e.stopPropagation()}>
      <strong>{chosen.name}{chosenGroup.length > 1 ? ` ×${chosenGroup.length}` : ""}<span>{chosen.kind === "weapon" ? positions(chosenGroup) : chosen.role === "Support" ? "Friend support" : chosen.role}</span></strong>
      {#each chosenGroup as piece (piece.slot)}
        {@const stage = equipment(chosen.kind, piece.id, piece.slot).stage}
        {#if stage}<p class="copy"><b>{piece.role === "Support" ? "Friend support" : piece.role}</b><span> · Registered {stage}</span></p>{/if}
      {/each}
      {#each used as entry (entry.copy.uid)}
        {#each entry.lines as line}<p class="quiet">{#if chosenGroup.length > 1}<b>{entry.role}.</b>{" "}{/if}{line}</p>{/each}
        {#if entry.copy.weapon_skills?.length}
          <b class="lbl">{entry.role} skills in this result</b>
          {#each entry.copy.weapon_skills as skill (skill.slot)}
            <p class="copy"><b>Skill {skill.slot}</b> {skill.name ?? "Not specified"}<span>{" · " + SKILL_BASIS[skill.basis]}</span></p>
          {/each}
          {#if entry.canCheck}<p class="quiet">Your weapon may have other skills. <button class="check" onclick={more}>Check them</button></p>{/if}
        {/if}
        {#if entry.registered && editableItem}
          <b class="lbl">{entry.role} · Inventory now</b>
          <SkillLevelEditor item={editableItem} copy={entry.registered} />
        {/if}
      {/each}
      {#if boostChecks.length}
        <b class="lbl">Weapon skill boost thresholds</b>
        {#each boostChecks as check}
          <p class="copy"><b>{#if chosenGroup.length > 1}{chosenGroup.find((piece) => piece.slot === check.position)?.role}{" · "}{/if}{check.ability ?? "Weapon effect"}</b>
            <span> · {check.status} · Needs {format.format(check.threshold)}% skill boost{check.amount !== null ? ` · ${format.format(check.amount)}% counted` : ""}</span>
          </p>
          {#if check.influence}<p class="quiet">{check.influence}</p>{/if}
        {/each}
      {/if}
      {#each worths as w}<Worth worth={w.worth} kind={chosen.kind === "weapon" ? "weapon" : "summon"} label={worths.length > 1 ? positions(w.members) : ""} />{/each}
      <b class="lbl">Counted in this build</b>
      {#each explanation.shared as message}<p>{message}</p>{/each}
      {#each explanation.copies as copy}
        <p class="copy"><b>{copy.label}</b> {copy.text}{#if copy.values.length}<span>{" · " + copy.values.join(" · ")}</span>{/if}</p>
      {/each}
      {#if chosen.kind === "weapon" && explanation.copies.length && explanation.copies.length < chosenGroup.length}
        <p class="quiet">The other {chosenGroup.length - explanation.copies.length === 1 ? "copy has" : "copies have"} no skill details yet.</p>
      {/if}
      {#if !explanation.shared.length && !explanation.copies.length}
        <p class="quiet">{chosen.kind === "weapon" ? "Nothing listed for this weapon on its own. The totals of the grid are in Details." : statsOnly ? "SIERO counts only its ATK and HP here, whatever its element. Its main aura doesn't work as a sub summon." : "Nothing listed for this summon yet."}</p>
      {/if}
      <p class="why">{worths.length ? "SIERO changed one piece at a time and kept the rest. It didn't check changing several at once." : chosen.role === "Support" ? "SIERO compares whole teams. It doesn't say yet what this summon adds on its own." : "SIERO compares whole teams. Why this piece was chosen isn't reported yet."}</p>
    </div>
  {/if}
</div>


<svelte:window onclick={() => closePop()} onkeydown={(e) => { if (e.key === "Escape") closePop(true); }} />
<style>
  .rack { display: flex; flex-direction: column; min-height: 0; flex: 1; padding: 10px 18px 12px; gap: 6px; }
  .rack > .eye { display: flex; align-items: baseline; gap: 8px; font-size: 10px; }
  .rack > .eye i { margin-left: auto; font-style: normal; font-weight: 700; letter-spacing: .06em; color: var(--ink-3); }
  .rack > .eye.sep { margin-top: 6px; padding-top: 10px; border-top: 1px dashed color-mix(in srgb, var(--gold) 40%, transparent); }
  .wlist { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); grid-auto-rows: 30px; gap: 6px 8px; }
  .slist { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); grid-auto-rows: 28px; gap: 6px 6px; }
  .wt .tg.guess { color: var(--ink); background: var(--card); box-shadow: none; border: 1px dashed var(--gold); }
  .wlist button, .slist button { display: flex; align-items: center; gap: 7px; min-width: 0; padding: 0 9px; border-radius: 8px; text-align: left; font-size: 13px;
    border: 1px solid var(--edge-2); background: var(--card-2); transition: border-color .2s, box-shadow .2s, background .2s; }
  .wlist b, .slist b { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 750; }
  .wlist em { flex: none; font-style: normal; font-weight: 850; color: var(--accent-text); font-variant-numeric: tabular-nums; }
  .wlist small { flex: none; margin-left: auto; min-width: 17px; padding: 1px 4px; border-radius: 4px; text-align: center; font-size: 9px; font-weight: 850;
    color: #382919; background: linear-gradient(180deg, var(--gold-2), var(--gold)); }
  .cost { flex: none; width: 13px; font-style: normal; font-weight: 900; text-align: center; color: var(--gold-ink); }
  :global(:root[data-style$="dark"]) .cost { color: var(--gold-2); }
  .better { flex: none; margin-left: auto; font-style: normal; font-weight: 900; color: var(--accent-text); } .better + small { margin-left: 0; }
  .noel { flex: none; width: 15px; height: 15px; border-radius: 50%; box-shadow: inset 0 0 0 1px var(--edge-2); }
  .slist button { gap: 7px; padding: 0 8px 0 5px; font-size: 12px; }
  .slist small { flex: none; min-width: 19px; padding: 2px 3px; border-radius: 4px; text-align: center; font-size: 9px; font-weight: 850; letter-spacing: .02em;
    color: var(--ink-2); background: color-mix(in srgb, var(--ink) 9%, transparent); }
  .slist small.lead { color: #382919; background: linear-gradient(180deg, var(--gold-2), var(--gold)); }
  .hint { margin-top: auto; font-size: 10.5px; font-weight: 600; color: var(--ink-3); }
  .dense { gap: 4px; padding-top: 8px; }
  .dense > .eye.sep { margin-top: 3px; padding-top: 6px; }
  .dense .wlist { grid-auto-rows: 25px; gap: 4px 8px; }
  .dense .slist { grid-auto-rows: 24px; gap: 4px 6px; }
  .dense .wlist button { font-size: 12px; }
  .dense .hint:not(.costly) { display: none; }
  .wlist button:hover, .slist button:hover, .wlist button[aria-pressed="true"], .slist button[aria-pressed="true"] { border-color: var(--gold); box-shadow: 0 0 0 1px var(--gold); }
  .wlist button[aria-pressed="true"], .slist button[aria-pressed="true"] { background: color-mix(in srgb, var(--gold) 16%, var(--card-2)); }
  .wlist button:focus-visible, .slist button:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  /* the contribution popover: the Details window's navy header line, on the overlay surface */
  .epop { position: absolute; z-index: 45; width: 330px; padding: 10px 13px 11px; border-radius: 12px; background: var(--overlay); border: 1px solid var(--gold);
    box-shadow: 0 18px 44px #0006, inset 0 3px 0 #2a3d68; line-height: 1.42; font-size: 12px; overflow-wrap: anywhere; overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--gold) transparent; animation: epop .18s var(--ease); }
  .epop.above { transform: translateY(-100%); animation-name: epopup; }
  @keyframes epop { from { opacity: 0; transform: translateY(-4px); } }
  @keyframes epopup { from { opacity: 0; transform: translateY(calc(-100% + 4px)); } }
  .epop strong { display: flex; align-items: baseline; gap: 8px; font-size: 13.5px; font-weight: 850; }
  .epop strong span { margin-left: auto; flex: none; font-size: 10px; font-weight: 750; color: var(--ink-3); }
  .epop .lbl { display: block; margin: 6px 0 3px; font-size: 9.5px; font-weight: 850; letter-spacing: .12em; text-transform: uppercase; color: var(--accent-text); }
  .epop p + p { margin-top: 3px; }
  .epop .copy b { color: var(--accent-text); font-weight: 850; }
  .epop .copy span { color: var(--ink-2); font-variant-numeric: tabular-nums; }
  .epop .check { font: inherit; font-weight: 750; color: var(--ink); text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }
  .epop .quiet { color: var(--ink-2); }
  .epop .why { margin-top: 7px; padding-top: 6px; border-top: 1px dashed color-mix(in srgb, var(--gold) 40%, transparent); font-size: 10.5px; color: var(--ink-3); }
  .inspect { position: absolute; inset: 0; z-index: 4; width: 100%; }
  .tl.chosen > .fc, .tl:focus-within > .fc { background: var(--gold); }
  .tl.chosen, .tl:focus-within { filter: drop-shadow(0 0 6px #e0ad4a99); }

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
  /* the element sits on the chip's line, inside the slanted top edge */
  .wt .el { position: absolute; z-index: 1; left: calc(var(--k) + 6px); top: 7px; display: flex; }
  .wt.main .el { left: calc(var(--k) + 8px); top: 9px; }
  .wt.marked .stars { left: calc(var(--k) + 26px); }
  .wt.main.marked .stars { left: calc(var(--k) + 32px); }
  .wt.main .sl { right: 28px; bottom: auto; top: 36px; }
  .wt.main { --k: 22px; width: 148px; height: 272px; flex: none; }
  .wt.main .nm { font-size: 14px; bottom: 12px; right: 24px; }
  .wt.main .tg { right: 26px; top: 10px; }
  .wt.open > .fc { background: var(--warn); }
  .whyopen { margin-right: 10px; font: inherit; font-weight: 750; color: var(--ink); border-bottom: 2px solid var(--gold); }
  .wt.vacant > .fc, .sm.vacant > .fc { background: var(--edge); } .wt.vacant .in, .sm.vacant .in { background: repeating-linear-gradient(135deg, #e0ad4a1f 0 7px, transparent 7px 14px), var(--tile); }
  .sm.vacant .shd, .sm.vacant .sheen { display: none; } .sm.vacant .lab { color: var(--ink); }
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
  .sm.ex .lab span:not(.guess) { display: none; }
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
