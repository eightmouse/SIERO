<script lang="ts">
  /** What a team from the player's Inventory rests on: who picked what, what was compared,
   *  which progression was assumed, and which copies SIERO can't use. */
  import { allItems, keyOf, type Item } from "../../lib/owned.svelte";
  import { borrow, builder, generated, hasBorrowed, haveSkills, haveUnlocks, isOutdated, lackUnlock, openSkills, openUnlocks } from "../../lib/current.svelte";
  import { answers, canAnswer, choices, className, lockedText, type Unconfirmed } from "../../lib/account.svelte";
  import { assumption, below, keptOut, LIMITS, openCount, openWords, uncounted, unusable, type Personal, type Registered } from "../../lib/personal";
  import { openAccount, openLacking } from "../../lib/state.svelte";
  import { summary } from "./basis";

  let dialog = $state<HTMLDialogElement>();
  export function open() { dialog?.showModal(); dialog?.querySelector(".inside")?.scrollTo(0, 0); }

  const items = $derived(new Map(allItems().map((i) => [keyOf(i.kind, i.id), i] as [string, Item])));
  const named = (c: Registered) => items.get(keyOf(c.kind, c.item_id))?.name ?? "Unknown item";
  const count = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

  const personal = $derived(builder.personal);
  const job = $derived(personal?.request.jobs[0]);
  const sum = $derived(personal && summary(personal));
  /** The skills of a weapon in the team that SIERO leaves out, by name, with whatever else isn't counted. */
  const unread = (c: Registered) => {
    if (c.outcome !== "selected" || c.kind !== "weapon" || !c.limits.includes("skill_left_out")) return "";
    const known = (c.weapon_skills ?? []).flatMap((s) => (s.basis === "left_out" ? [s.name ?? `skill ${s.slot}`] : []));
    const names = known.length ? known : (generated()?.evaluation?.effects ?? []).filter((e) => e.reason === "nothing_read" && e.source.kind === "weapon" && e.source.position === c.position).map((e) => e.source.ability);
    return names.length ? uncounted(c).replace(LIMITS.skill_left_out, [...new Set(names)].join(" and ")) : "";
  };
  /** What a weapon's skill gives on the first turn only is counted as if it never grew. */
  const grows = (c: Registered) => c.outcome === "selected" && c.kind === "weapon"
    && !!generated()?.evaluation?.effects.some((e) => e.source.kind === "weapon" && e.source.position === c.position && e.conditions?.some((k) => k.kind === "first_turn"));
  /** The pieces that may add more than the team's numbers show, each with what is missing. */
  const partly = $derived((personal?.copies ?? []).flatMap((c) => {
    if (c.outcome !== "selected") return [];
    const text = [unread(c) || uncounted(c), grows(c) && "ATK that grows each turn, counted as on the first turn"].filter(Boolean).join(", ");
    return text ? [{ c, text }] : [];
  }));
  /** Copies SIERO can't use, by reason, the most common one first. */
  const left = $derived.by(() => {
    const by = new Map<string, { fix: boolean; names: Map<string, number>; total: number }>();
    for (const c of personal?.copies ?? []) {
      const why = unusable(c, !!choices.data?.weapon_skills[c.item_id]);
      if (!why) continue;
      const row = by.get(why.text) ?? { fix: why.fix, names: new Map(), total: 0 };
      row.names.set(named(c), (row.names.get(named(c)) ?? 0) + 1);
      row.total++;
      by.set(why.text, row);
    }
    // What the player can settle comes first.
    return [...by].sort((a, b) => +b[1].fix - +a[1].fix || b[1].total - a[1].total);
  });
  /** Usable copies the game doesn't let into this team, by rule. */
  const limited = $derived.by(() => {
    const by = new Map<string, { names: Map<string, number>; total: number }>();
    const inTeam = (uid: string) => { const c = personal?.copies.find((x) => x.kind === "weapon" && x.uid === uid); return c ? named(c) : "another one"; };
    for (const c of personal?.copies ?? []) {
      const why = keptOut(c, inTeam);
      if (!why) continue;
      const row = by.get(why) ?? { names: new Map(), total: 0 };
      row.names.set(named(c), (row.names.get(named(c)) ?? 0) + 1);
      row.total++;
      by.set(why, row);
    }
    return [...by].sort((a, b) => b[1].total - a[1].total);
  });
  /** Weapons that got the UID of one whose skills the player had stated. A removed copy isn't worth a word. */
  const restate = $derived((personal?.copies ?? []).filter((c) => c.kind === "weapon" && personal!.ignored_weapon_skills.includes(c.uid)));
  const names = (m: Map<string, number>) => [...m].map(([n, k]) => (k > 1 ? `${n} ×${k}` : n)).sort((a, b) => a.localeCompare(b)).join(", ");
  const compared = $derived.by(() => {
    const c = personal?.compared;
    if (!c?.packages_searched) return "";
    return `${count(c.packages_searched, "class and skill combination")} of ${c.packages.toLocaleString("en-US")} and ${count(c.supports_searched, "friend's summon", "friends' summons")} of ${c.supports.toLocaleString("en-US")} had a full search.`;
  });
  /** What the comparison leaves open. Without a team there is nothing to do as well as. */
  const covered = $derived.by(() => {
    const c = personal?.compared;
    if (!c) return "";
    if (!c.packages_searched) return "The search didn't start.";
    if (builder.refusal) return c.left_out ? "SIERO didn't try everything, so a working team may still exist."
      : c.packages_searched === c.packages && c.supports_searched === c.supports ? "None of them can give a working team." : "SIERO also checked the rest, and none of them can give a working team.";
    if (c.left_out) return "SIERO didn't try everything, so a better team may exist.";
    return c.packages > 1 && c.supports > 1 ? "No class or friend's summon that could do as well was skipped, but not every pairing of the two was tried."
      : "No class or friend's summon that could do as well was skipped.";
  });
  const asks = $derived(openUnlocks());
  /** Weapons of the team with skills SIERO picked. */
  const picks = $derived(openSkills());
  /** The dialog stays open with the reason if the answer couldn't be saved. */
  const lacks = async (u: Unconfirmed) => { if (await lackUnlock(u)) dialog?.close(); };
</script>

<dialog bind:this={dialog} aria-labelledby="basis-title" onclick={(e) => { if (e.target === dialog) dialog?.close(); }}>
  <div class="paper"><div class="inside">
    <header><h3 id="basis-title">{builder.refusal ? "What SIERO looked at" : "Built from your Inventory"}</h3><button class="x" aria-label="Close" onclick={() => dialog?.close()}>×</button></header>
    {#if personal && sum}
      {#if isOutdated()}<p class="old"><b>Out of date.</b> Your Inventory or account changed after this was worked out.</p>{/if}
      {#if personal.support && job}
        <dl>
          <div><dt>Class</dt><dd><b>{className(job.id)}</b></dd></div>
          <div><dt>Class skills</dt><dd><b>{job.skills.join(", ") || "Only the class's own"}</b></dd></div>
          <div><dt>Borrow from a friend</dt><dd><b>{personal.support.name} {personal.support.uncap}★</b><small>not one of your summons</small></dd></div>
        </dl>
        {#if asks.length}
          <h4>Do you have these?<em>{asks.length}</em></h4>
          <p>The team uses them, but you haven't said that they're unlocked. If you don't have one, SIERO builds another team without it.</p>
          <ul class="ask">{#each asks as u (u.id)}<li><span>{u.name}</span><button disabled={!canAnswer()} onclick={() => haveUnlocks([u])}>I have it</button><button disabled={!canAnswer()} onclick={() => lacks(u)}>I don't</button></li>{/each}</ul>
          {#if lockedText() || answers.failed}<p role="alert"><b>{lockedText() || answers.failed}</b></p>{/if}
        {/if}
        {#if picks.length}
          <h4>Check these weapon skills<em>{picks.length}</em></h4>
          <p>You haven't said which skills these weapons have, so SIERO picked them from the ones it supports. Look at your weapon in the game. If it has other skills, the team needs you to change them, or you can tell SIERO what it has and build again.</p>
          <ul class="ask">{#each picks as w (w.copy.uid)}<li><span class="set"><b>{w.name}</b>{#each w.skills as s (s.slot)}<small>Skill {s.slot}: {s.name}</small>{/each}</span><button disabled={!canAnswer()} onclick={() => haveSkills([w])}>It has these</button><button onclick={() => { dialog?.close(); openLacking(); }}>It has others</button></li>{/each}</ul>
          <p>A weapon can also have a skill with a drawback, like less max HP or no charge bar. The team's HP and charge attacks are only right with the skills listed here.</p>
          {#if !asks.length && (lockedText() || answers.failed)}<p role="alert"><b>{lockedText() || answers.failed}</b></p>{/if}
        {/if}
        <h4>The friend's summon</h4>
        <p>Pick {personal.support.name} {personal.support.uncap}★ as the support summon in the game. At a lower uncap, the team can be weaker. SIERO can't see your support list.{#if personal.support.lending === "not_checked"} It also hasn't checked that the game lets friends set this one as support, so check that first.{/if}
{#if hasBorrowed()}You picked this one. <button class="link" onclick={() => { dialog?.close(); borrow(null); }}>Use SIERO's pick</button>{/if}</p>
        {#if personal.other_supports.length}
          <p>If it isn't there, one of these works with the same class and skills. The other pieces can change. The best one comes first.</p>
          <ul class="ask">{#each personal.other_supports as s (s.id)}<li><span>{s.name} {s.uncap}★</span><button onclick={() => { dialog?.close(); borrow(s); }}>Build with this one</button></li>{/each}</ul>
        {/if}
        {#if personal.same_classes.length}<p>For SIERO, {personal.same_classes.map((c) => className(c.id) + (c.unlock === "not_confirmed" ? " (unlock not confirmed)" : "")).join(", ")} would do just as well here. It can't tell {personal.same_classes.length === 1 ? "it" : "them"} apart from {className(job.id)}.</p>{/if}
      {/if}
      {#if !personal.sub_aura_slots_stated}<p>You haven't said whether your sub aura summon slots are open, so they count as not open. <button class="link" onclick={() => { dialog?.close(); openAccount(); }}>Set it</button></p>{/if}

      {#if personal.open_places.length}
        <h4>Open places<em>{personal.open_places.reduce((n, o) => n + o.count, 0)}</em></h4>
        {#each personal.open_places as o (o.kind)}<p><b>{openCount(o)}.</b> {openWords(o, builder.result?.element ?? "").join(" ")}</p>{/each}
        <p>The team's numbers only count the places SIERO filled.</p>
      {/if}

      {#if limited.length}
        <h4>Kept out by an equip limit<em>{limited.reduce((n, [, row]) => n + row.total, 0).toLocaleString("en-US")}</em></h4>
        {#each limited as [text, row] (text)}
          <details open><summary><span>{text}</span><em>{row.total.toLocaleString("en-US")}</em></summary><p>{names(row.names)}</p></details>
        {/each}
      {/if}

      <h4>How much was compared</h4>
      <p>{compared} {covered}
        {#if sum.early}{count(sum.early, "usable copy", "usable copies")} {sum.early === 1 ? "was" : "were"} set aside early to keep the search short.{/if}</p>

      {#if builder.result}
        <h4>Assumed progression{#if sum.assumed.length}<em>{sum.assumed.length}</em>{/if}</h4>
        {#if sum.assumed.length}
          <p>You haven't confirmed the progression of these pieces, so SIERO assumed the values below. Using a different progression value may change the recommendation or its numbers.</p>
          <ul class="pieces">{#each sum.assumed as c (c.kind + c.uid)}<li><span>{named(c)}</span><small>{assumption(c) || "Not confirmed"}</small></li>{/each}</ul>
        {:else}<p>None. You confirmed every piece this team uses.</p>{/if}
        {#if sum.lowered.length}
          <h4>Counted below what you have<em>{sum.lowered.length}</em></h4>
          <p>SIERO has no values yet for exactly what these copies have, so it counts the closest state below. What they have beyond that isn't in the team's numbers. You don't need to change anything.</p>
          <ul class="pieces">{#each sum.lowered as c (c.kind + c.uid)}<li><span>{named(c)}</span><small>{below(c)}</small></li>{/each}</ul>
        {/if}
        {#if partly.length}
          <h4>Only partly counted<em>{partly.length}</em></h4>
          <p>SIERO doesn't include the following in the team's numbers yet, so these pieces may add more than shown.</p>
          <ul class="pieces">{#each partly as { c, text } (c.kind + c.uid)}<li><span>{named(c)}</span><small>{text}</small></li>{/each}</ul>
        {/if}
      {/if}

      {#if restate.length}<p>The weapon skills recorded for {restate.map(named).join(", ")} belonged to another weapon, so SIERO left them out.</p>{/if}

      <h4>Registered, but not used by SIERO yet{#if sum.unusable}<em>{sum.unusable.toLocaleString("en-US")}</em>{/if}</h4>
      {#each left as [text, row] (text)}
        <details open={row.fix}><summary><span>{text}</span><em>{row.total.toLocaleString("en-US")}</em></summary><p>{names(row.names)}</p></details>
      {:else}<p>None. SIERO can use every copy you've registered.</p>{/each}
    {/if}
  </div></div>
</dialog>

<style>
  dialog { margin: auto; padding: 0; border: 0; background: none; color: var(--ink); max-width: none; max-height: none; } dialog::backdrop { background: #0a142288; }
  .paper { width: min(620px, 90vw); overflow: hidden; border-radius: 20px; border: 1px solid var(--edge); background: var(--overlay); box-shadow: 0 24px 60px #0007; line-height: 1.55; }
  .inside { max-height: 84vh; overflow-y: auto; padding: 22px 26px 24px; scrollbar-width: thin; scrollbar-color: var(--gold) transparent; }
  header { display: flex; align-items: center; } h3 { font-size: 20px; font-weight: 850; letter-spacing: -.02em; }
  .x { margin-left: auto; width: 30px; height: 30px; border-radius: 50%; font-size: 20px; line-height: 1; color: var(--ink-2); } .x:hover { color: var(--ink); background: var(--card-2); }
  h4 { display: flex; align-items: center; gap: 8px; margin: 20px 0 5px; font-size: 13.5px; font-weight: 850; }
  em { font-style: normal; font-size: 11px; font-weight: 800; padding: 1px 8px; border-radius: 999px; background: var(--card-2); border: 1px solid var(--edge-2); font-variant-numeric: tabular-nums; }
  p { font-size: 12.5px; font-weight: 550; color: var(--ink-2); } p + p { margin-top: 8px; }
  .old { margin-top: 10px; padding: 8px 12px; border-radius: 10px; color: var(--ink); background: color-mix(in srgb, var(--warn) 18%, transparent); }
  dl { margin-top: 12px; } dl div { display: grid; grid-template-columns: 150px 1fr; padding: 8px 0; border-bottom: 1px solid var(--edge-2); } dt { font-weight: 600; color: var(--ink-2); } dd { display: flex; gap: 12px; } dd b { font-weight: 800; } dd small { margin-left: auto; flex: none; font-size: 11px; font-weight: 650; color: var(--ink-2); }
  .link { font-weight: 750; color: var(--ink); text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }
  .ask { list-style: none; margin: 8px 0 0; padding: 0; } .ask li { align-items: center; } .ask li span { flex: 1; }
  .ask .set { display: grid; white-space: normal; } .ask .set small { margin: 0; }
  .ask button { padding: 4px 11px; border-radius: 8px; font-size: 11.5px; font-weight: 750; color: var(--ink); background: var(--card-2); border: 1px solid var(--edge); } .ask button:hover { border-color: var(--gold); }
  .pieces { list-style: none; margin: 8px 0 0; padding: 0; columns: 2; column-gap: 22px; } li { display: flex; gap: 8px; break-inside: avoid; padding: 4px 0; font-size: 12px; } li span { min-width: 0; font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } li small { margin-left: auto; flex: none; font-size: 11px; font-weight: 650; color: var(--ink-2); }
  details { border-bottom: 1px solid var(--edge-2); } summary { display: flex; align-items: flex-start; gap: 12px; padding: 8px 0; cursor: pointer; font-size: 12.5px; font-weight: 600; } summary::before { content: "›"; font-weight: 900; color: var(--gold); transition: rotate .2s; } details[open] summary::before { rotate: 90deg; } summary em { margin-left: auto; }
  details p { padding: 0 0 10px 14px; font-size: 12px; }
  .ask button:disabled { opacity: .5; pointer-events: none; }
</style>
