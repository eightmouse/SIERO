<script lang="ts">
  /** What a team from the player's Inventory rests on: who picked what, what was compared,
   *  which progression was assumed, and which copies SIERO can't use. */
  import { allItems, keyOf, type Item } from "../../lib/owned.svelte";
  import { builder, isOutdated } from "../../lib/current.svelte";
  import { account, className } from "../../lib/account.svelte";
  import { assumption, uncounted, unusable, type Personal, type Registered } from "../../lib/personal";
  import { openAccount } from "../../lib/state.svelte";
  import { summary } from "./basis";

  let dialog = $state<HTMLDialogElement>();
  export function open() { dialog?.showModal(); dialog?.querySelector(".inside")?.scrollTo(0, 0); }

  const items = $derived(new Map(allItems().map((i) => [keyOf(i.kind, i.id), i] as [string, Item])));
  const named = (c: Registered) => items.get(keyOf(c.kind, c.item_id))?.name ?? "Unknown item";
  const count = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

  const personal = $derived(builder.personal);
  const asked = $derived.by((): { class?: string; skills?: string[]; support?: object } => {
    try { return JSON.parse(builder.asked.slice(builder.asked.indexOf("{"))); } catch { return {}; }
  });
  const job = $derived(personal?.request.jobs[0]);
  const sum = $derived(personal && summary(personal));
  /** Copies SIERO can't use, by reason, the most common one first. */
  const left = $derived.by(() => {
    const by = new Map<string, { fix: boolean; names: Map<string, number>; total: number }>();
    for (const c of personal?.copies ?? []) {
      const why = unusable(c);
      if (!why) continue;
      const row = by.get(why.text) ?? { fix: why.fix, names: new Map(), total: 0 };
      row.names.set(named(c), (row.names.get(named(c)) ?? 0) + 1);
      row.total++;
      by.set(why.text, row);
    }
    // What the player can settle comes first.
    return [...by].sort((a, b) => +b[1].fix - +a[1].fix || b[1].total - a[1].total);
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
  const pickedBy = (chosen: unknown) => (chosen ? "your choice" : "SIERO's pick");
</script>

<dialog bind:this={dialog} aria-labelledby="basis-title" onclick={(e) => { if (e.target === dialog) dialog?.close(); }}>
  <div class="paper"><div class="inside">
    <header><h3 id="basis-title">{builder.refusal ? "What SIERO looked at" : "Built from your Inventory"}</h3><button class="x" aria-label="Close" onclick={() => dialog?.close()}>×</button></header>
    {#if personal && sum}
      {#if isOutdated()}<p class="old"><b>Out of date.</b> Your Inventory, account or choices changed after this was worked out.</p>{/if}
      {#if personal.support && job}
        <dl>
          <div><dt>Class</dt><dd><b>{className(job.id)}</b><small>{pickedBy(asked.class)}</small></dd></div>
          <div><dt>Class skills</dt><dd><b>{job.skills.join(", ") || "Only the class's own"}</b><small>{pickedBy(asked.skills)}</small></dd></div>
          <div><dt>Friend's summon</dt><dd><b>{personal.support.name} {personal.support.uncap}★</b><small>{pickedBy(asked.support)}</small></dd></div>
        </dl>
        {#if personal.same_classes.length}<p>For SIERO, {personal.same_classes.map(className).join(", ")} would do just as well here. It can't tell {personal.same_classes.length === 1 ? "it" : "them"} apart from {className(job.id)}.</p>{/if}
      {/if}
      {#if account.sub_aura_slots === null}<p>You haven't said whether your sub aura summon slots are open, so they count as not open. <button class="link" onclick={() => { dialog?.close(); openAccount(); }}>Set it</button></p>{/if}

      <h4>How much was compared</h4>
      <p>{compared} {covered}
        {#if sum.early}{count(sum.early, "usable copy", "usable copies")} {sum.early === 1 ? "was" : "were"} set aside early to keep the search short.{/if}</p>

      {#if builder.result}
        <h4>Assumed progression{#if sum.assumed.length}<em>{sum.assumed.length}</em>{/if}</h4>
        {#if sum.assumed.length}
          <p>You haven't confirmed the progression of these pieces, so SIERO assumed the values below. If a copy is lower, the team is weaker than shown.</p>
          <ul class="pieces">{#each sum.assumed as c (c.kind + c.uid)}<li><span>{named(c)}</span><small>{assumption(c) || "Not confirmed"}</small></li>{/each}</ul>
        {:else}<p>None. You confirmed every piece this team uses.</p>{/if}
        {#if sum.partly.length}
          <h4>Recorded, but not counted<em>{sum.partly.length}</em></h4>
          <p>These pieces have something SIERO doesn't include in the team's numbers yet.</p>
          <ul class="pieces">{#each sum.partly as c (c.kind + c.uid)}<li><span>{named(c)}</span><small>{uncounted(c)}</small></li>{/each}</ul>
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
  p { font-size: 12.5px; font-weight: 550; color: var(--ink-2); } dl + p, p + p { margin-top: 8px; }
  .old { margin-top: 10px; padding: 8px 12px; border-radius: 10px; color: var(--ink); background: color-mix(in srgb, var(--warn) 18%, transparent); }
  dl { margin-top: 12px; } dl div { display: grid; grid-template-columns: 120px 1fr; padding: 8px 0; border-bottom: 1px solid var(--edge-2); } dt { font-weight: 600; color: var(--ink-2); } dd { display: flex; gap: 12px; } dd b { font-weight: 800; } dd small { margin-left: auto; flex: none; font-size: 11px; font-weight: 650; color: var(--ink-2); }
  .link { font-weight: 750; color: var(--ink); text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }
  .pieces { list-style: none; margin: 8px 0 0; padding: 0; columns: 2; column-gap: 22px; } li { display: flex; gap: 8px; break-inside: avoid; padding: 4px 0; font-size: 12px; } li span { min-width: 0; font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } li small { margin-left: auto; flex: none; font-size: 11px; font-weight: 650; color: var(--ink-2); }
  details { border-bottom: 1px solid var(--edge-2); } summary { display: flex; align-items: flex-start; gap: 12px; padding: 8px 0; cursor: pointer; font-size: 12.5px; font-weight: 600; } summary::before { content: "›"; font-weight: 900; color: var(--gold); transition: rotate .2s; } details[open] summary::before { rotate: 90deg; } summary em { margin-left: auto; }
  details p { padding: 0 0 10px 14px; font-size: 12px; }
</style>
