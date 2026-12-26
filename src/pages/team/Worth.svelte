<script lang="ts">
  /** Why a piece is in the team, by what happens when only this piece changes. */
  import { assumption, below, uncounted, SKILL_BASIS } from "../../lib/personal";
  import { about } from "../../lib/drawbacks";
  import { changed, comparedWith, othersOf, totalsOf, upgradeWords, verdict, without, type Alternative, type Worth } from "../../lib/worth";
  let { worth, kind, label = "" }: { worth: Worth; kind: "weapon" | "summon"; /** Which of several copies. */ label?: string } = $props();
  /** What the alternative was counted with, where that isn't simply the player's copy as it is. */
  const notes = (a: Alternative) => [...about(a.drawbacks ?? []), a.change?.decided_by === "plan_support" && a.result === "weaker" && "With it, the weapons and summons no longer support this strategy.", assumption(a) && `Assumed: ${assumption(a)}`, below(a) && `Counts at ${below(a)}`,
    ...(a.weapon_skills ?? []).filter((s) => s.basis === "assumed" && s.name).map((s) => `Skill ${s.slot}: ${s.name} (${SKILL_BASIS.assumed})`),
    uncounted(a) && `Not counted: ${uncounted(a)}`].filter((x) => !!x) as string[];
</script>

{#snippet totals(c: Alternative["change"])}
  <ul class="totals">{#each totalsOf(c) as t}<li><span>{t.name}</span><b>{t.from} → {t.to}</b></li>{/each}</ul>
{/snippet}

<section>
  <b class="lbl">Why it's here{label && ` · ${label}`}</b>
  <p>{without(worth, kind)}</p>
  {#each about(worth.drawbacks ?? []) as note}<p class="left">{note}</p>{/each}
  {#if worth.without?.change?.totals.length}<details><summary>What changes without it</summary>{@render totals(worth.without.change)}</details>{/if}
  {#if worth.upgrade}<p>{upgradeWords(worth.upgrade)}</p>{/if}
  <b class="lbl">{worth.required ? "Only if it didn't have to stay" : `Other ${kind}s of yours`}</b>
  {#if worth.required && othersOf(worth).length}<p class="quiet">You can't use these as long as this {kind} has to stay.</p>{/if}
  {#each othersOf(worth) as a (a.uid)}
    <details><summary><span class="name">{a.name}</span><em class:up={a.result === "stronger"}>{verdict(worth, a)}</em><small>{[a.result === "other_strategy" && a.strategy, changed(a.change), a.drawbacks?.length && "drawback not counted"].filter(Boolean).join(" · ")}</small></summary>
      {#each notes(a) as note}<p class="quiet">{note}</p>{/each}
      {@render totals(a.change)}
    </details>
  {/each}
  <p class="quiet">{comparedWith(worth, kind)}{#if worth.without || othersOf(worth).length}{" The ATK estimate doesn't count damage caps."}{/if}</p>
</section>

<style>
  .lbl { display: block; margin: 7px 0 3px; font-size: 9.5px; font-weight: 850; letter-spacing: .12em; text-transform: uppercase; color: var(--accent-text); }
  .quiet { color: var(--ink-2); }
  .left { margin-top: 4px; padding-left: 8px; border-left: 2px solid var(--gold); }
  details { border-bottom: 1px solid var(--edge-2); }
  summary { display: grid; grid-template-columns: 10px 1fr auto; column-gap: 4px; padding: 4px 0; cursor: pointer; font-weight: 650; list-style: none; }
  summary::before { content: "›"; font-weight: 900; color: var(--gold); transition: rotate .2s; } details[open] summary::before { rotate: 90deg; }
  summary:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; border-radius: 4px; }
  .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 750; }
  em { font-style: normal; font-size: 10.5px; font-weight: 800; color: var(--ink-2); } em.up { color: var(--accent-text); }
  small { grid-column: 2 / -1; font-size: 11px; color: var(--ink-2); font-variant-numeric: tabular-nums; }
  .totals { list-style: none; margin: 2px 0 6px; padding: 0 0 0 14px; font-size: 11px; } .totals li { display: flex; gap: 8px; }
  .totals b { margin-left: auto; font-weight: 750; font-variant-numeric: tabular-nums; } .totals span { color: var(--ink-2); }
  details > .quiet { padding-left: 14px; font-size: 11px; }
</style>
