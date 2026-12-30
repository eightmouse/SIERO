<script lang="ts">
  /**
   * Details: this build's numbers, in the order players know from the game's weapon skill
   * breakdown. Only modifiers the build has are listed. Estimated damage, damage to the
   * weak element and absolute max HP matter to every build but are not calculated yet, so
   * their places stay, marked as such. Values come only from the evaluator (generated) or
   * the Proven summary; nothing is computed here. Why each piece is there is Reasoning's job.
   */
  import { onMount } from "svelte";
  import StatIcon from "../../lib/components/StatIcon.svelte";
  import ElementMark from "../../lib/components/ElementMark.svelte";
  import { enmitySkills, type ConditionalSkill } from "../../lib/api";
  import { contributor, isActive, kindOf, ORDER, SOURCES, type StatFamily } from "../../lib/stats";
  import { condition } from "../../lib/words";
  import { openCount, type OpenPlaces } from "../../lib/personal";
  import { words, type Uncounted } from "../../lib/drawbacks";

  export interface Row { group: string; label: string; value: number | string | null; unit?: string; condition?: string | null }
  let { rows, totals = {}, caption, element, generated, gap, weapons, open, drawbacks }: {
    rows: Row[];
    /** The engine's totals of the weapon skill enhancements, where it reports them. */
    totals?: { normal?: number | null; omega?: number | null };
    caption: string; element: string; generated: boolean;
    /** Why a recorded team has no totals. */
    gap: string;
    /** Equipped weapon ids whose skills the pack describes (configured copies report their own). */
    weapons: string[];
    /** Places the team leaves open. */
    open: OpenPlaces[];
    /** Drawbacks the numbers leave out. */
    drawbacks: Uncounted[];
  } = $props();

  const WEAK: Record<string, string> = { fire: "wind", water: "fire", earth: "water", wind: "earth", light: "dark", dark: "light" };
  const cap = (s: string) => (s ? s[0].toUpperCase() + s.slice(1) : s);
  const foe = $derived(WEAK[element] ?? "");
  const number = new Intl.NumberFormat("en-US", { maximumFractionDigits: 1 });

  type Cell = { key: string; order: number; short: string; icon: string; family: StatFamily; text: string; missing: boolean; condition: string; full: string; wide: boolean; incomplete: string };
  const cells = $derived.by(() => {
    const out: Cell[] = [];
    for (const row of rows) {
      const kind = kindOf(row.label);
      // Encounter checks, per-copy skills and auras are explained in Reasoning.
      if ((!kind && generated) || !isActive(row.value, kind)) continue;
      const unit = row.unit === "%" ? "%" : row.unit ? ` ${row.unit}` : "";
      const text = row.value === null ? "—" : typeof row.value === "string" ? row.value : (kind?.qualifier ?? "") + number.format(row.value) + unit;
      out.push({ key: row.label, order: ORDER.indexOf(kind?.id ?? ""), short: kind?.short ?? row.label, icon: kind?.id ?? "other", family: kind?.family ?? "other",
        text, missing: row.value === null, condition: row.condition ? condition(row.condition) : "", full: row.label, wide: !!kind?.wide || (!!kind?.incomplete && row.value !== null), incomplete: row.value === null ? "" : kind?.incomplete?.[generated ? "generated" : "proven"] ?? "" });
    }
    const rank = (c: Cell) => { return c.order < 0 ? ORDER.length : c.order; };
    return out.sort((a, b) => rank(a) - rank(b));
  });

  // What enhances this element's weapon skills, by skill group. A total with a source that reaches only
  // some of the group's skills is the most a skill can get, so it says "up to".
  const enhancements = $derived.by(() => {
    const found = rows.map(contributor).filter((c) => !!c).sort((a, b) => SOURCES.indexOf(a.from) - SOURCES.indexOf(b.from));
    return ([["normal", "Normal skills", "boostn"], ["omega", "Ω skills", "boosto"]] as const)
      .map(([group, name, icon]) => ({ name, icon, total: totals[group], from: found.filter((c) => c.group === group) })).filter((g) => g.from.length);
  });

  // Enmity counts nothing at full HP, so its total alone can't say whether the build has it.
  // The equipped weapons' own records do.
  let enmity = $state<ConditionalSkill[]>([]);
  $effect(() => {
    let live = true;
    enmitySkills(weapons, element).then((found) => { if (live) enmity = found; });
    return () => (live = false);
  });
  const enmityRow = $derived(rows.find((r) => kindOf(r.label)?.id === "enmity"));
  const enmityFrom = $derived([...new Set(enmity.map((e) => e.weapon))].join(", "));
  const enmitySource = $derived(enmity.map((e) => `${e.weapon}: ${e.skill}${e.unlock_level ? ` (from Lv ${e.unlock_level})` : ""}`).join("\n"));

  let root: HTMLDivElement;
  onMount(() => root?.focus({ preventScroll: true }));
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_tabindex -->
<div class="details card" role="dialog" aria-label="Details" tabindex="-1" bind:this={root} onclick={(e) => e.stopPropagation()}>
  <div class="sh"><svg viewBox="0 0 14 14" aria-hidden="true"><rect x="1" y="8" width="3" height="5" rx="1" /><rect x="5.5" y="5" width="3" height="8" rx="1" /><rect x="10" y="1.5" width="3" height="11.5" rx="1" /></svg>
    <b>Details</b><span>{caption}</span></div>
  <div class="body">

  <div class="hero">
    <div class="hl"><StatIcon id="dmg" family="atk" size={18} /><span>Estimated DMG</span><b class="na" title="Not calculated yet">—</b></div>
    <div class="hl"><StatIcon id="foe" family="atk" size={18} /><span>Estimated DMG to {#if foe}<em style:color="var(--{foe})">{cap(foe)}</em>{:else}weak-element{/if} foes</span><b class="na" title="Not calculated yet">—</b></div>
    <div class="hl"><StatIcon id="maxhp" family="hp" size={18} /><span>Max HP</span><b class="na" title="Character max HP is not calculated. Percentage and flat HP contributions are shown separately below.">—</b></div>
  </div>

  {#if enhancements.length}
    <div class="enh">
      <span class="eh">{#if element}<ElementMark el={element} size={14} />{/if}{cap(element) || "Grid"} weapon skill enhancements</span>
      <div class="groups" class:one={enhancements.length === 1}>
        {#each enhancements as g}
          <div class="eg">
            <div class="cell other"><StatIcon id={g.icon} family="other" size={16} /><span class="lb">{g.name}</span>
              {#if g.total != null}{@const some = g.from.some((c) => c.limited)}<b title={some ? "The most a weapon skill can get. Sources marked ◆ reach only some of them." : "All sources together"}>{#if some}<small>up to</small>{" "}{/if}{number.format(g.total)}%</b>{/if}</div>
            <ul>{#each g.from as c}<li title={c.condition ? condition(c.condition) : undefined}><span>{c.from}{#if c.limited}<i class="cond" aria-label="conditional">◆</i>{/if}</span><b>{number.format(c.value)}%</b></li>{/each}</ul>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  {#if open.length}<p class="open">Only the filled places count. {open.map(openCount).join(", ")}.</p>{/if}
  <div class="boosts">
    <span class="eh">Weapon skill boosts</span>
    {#if cells.length || enmity.length}
      <div class="grid">
        {#each cells as c (c.key)}
          <div class="cell {c.family}" class:wide={c.wide} title={c.full + (c.condition ? ` · Conditional: ${c.condition}` : "") + (c.missing ? " · not calculated yet" : "")}>
            <StatIcon id={c.icon} family={c.family} size={16} />
            <span class="lb">{c.short}{#if c.condition}<i class="cond" aria-label="conditional">◆</i>{/if}{#if c.incomplete}{" "}<small>incomplete</small>{/if}</span>
            <b class:na={c.missing}>{c.text}</b>
          </div>
        {/each}
        {#if enmity.length && !(enmityRow && isActive(enmityRow.value))}
          <div class="cell wide" title={enmitySource}>
            <StatIcon id="enmity" family="atk" size={16} />
            <span class="lb">Enmity <small>{enmityFrom}</small></span>
            {#if enmityRow}<b>{enmityRow.value === null ? "—" : "0%"} <small>at full HP</small></b>{:else}<b class="na"><small>not reported</small></b>{/if}
          </div>
        {/if}
      </div>
    {/if}
    {#each drawbacks as d (d.code)}<p class="partly"><b>{d.code === "copy_drawback_not_stated" ? "A drawback isn't counted." : "Some boosts aren't counted."}</b> {words(d)}</p>{/each}
    {#each cells.filter((c) => c.incomplete) as c (c.key)}<p class="partly"><b>{c.short} is incomplete.</b> {c.incomplete}</p>{/each}
    {#if !cells.length}
      <p class="empty">{generated ? "No weapon skill boosts counted at full HP." : gap}</p>
    {/if}
  </div>

  <div class="foot">
    {#if cells.some((c) => c.condition) || enhancements.some((g) => g.from.some((c) => c.limited))}<span><i class="cond">◆</i> conditional</span>{/if}
    {#if cells.some((c) => c.text.startsWith("≈"))}<span>≈ estimate</span>{/if}
    {#if cells.some((c) => c.text.startsWith("≤"))}<span>≤ at most</span>{/if}
    <span>— not calculated yet</span>
  </div>
  </div>
</div>

<style>
  .details { position: absolute; right: 478px; top: 62px; z-index: 40; width: 452px; padding: 0 0 6px; overflow: visible; background: var(--overlay); border-radius: 14px;
    box-shadow: 0 24px 60px #0005, inset 0 1px 0 var(--hi); border: 1px solid var(--gold); animation: pop .28s var(--ease); transform-origin: 85% 0; outline: none; }
  .details::before { content: ""; position: absolute; top: -7px; right: 38px; width: 12px; height: 12px; transform: rotate(45deg); background: #2a3d68; border: 1px solid var(--gold); border-right: 0; border-bottom: 0; }
  .details:focus-visible { box-shadow: 0 24px 60px #0005, 0 0 0 2px var(--focus); }
  @keyframes pop { from { opacity: 0; transform: translateY(-6px) scale(.97); } }
  .sh { position: relative; display: flex; align-items: center; gap: 9px; padding: 11px 16px; border-radius: 13px 13px 0 0; color: #f8ecd0;
    background: linear-gradient(180deg, #2a3d68, #16223f); box-shadow: inset 0 -1px 0 var(--gold), inset 0 -3px 0 #16223f, inset 0 -4px 0 #e0ad4a55; }
  .sh svg { width: 14px; height: 14px; fill: var(--gold-2); }
  .sh b { font-size: 14px; font-weight: 850; letter-spacing: .01em; } .sh span { margin-left: auto; font-size: 10px; font-weight: 650; color: #ede5d4; }

  .body { max-height: 548px; overflow-y: auto; scrollbar-width: thin; scrollbar-color: #e0ad4a80 transparent; }
  .hero { padding: 4px 16px 4px; }
  .hl { display: flex; align-items: center; gap: 9px; padding: 4px 0; border-bottom: 1px solid color-mix(in srgb, var(--gold) 28%, transparent); }
  .hl span { font-size: 13px; font-weight: 750; } .hl em { font-style: normal; font-weight: 850; }
  .hl b { margin-left: auto; font-size: 17px; font-weight: 850; font-variant-numeric: tabular-nums; color: var(--accent-text); }
  b.na { color: var(--ink-3); font-weight: 700; }

  .eh { display: flex; align-items: center; justify-content: center; gap: 6px; margin: 2px 0 4px; font-size: 11px; font-weight: 850; letter-spacing: .04em; color: var(--accent-text);
    background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--gold) 22%, transparent) 30%, color-mix(in srgb, var(--gold) 22%, transparent) 70%, transparent); padding: 3px 0; }
  .enh { padding: 4px 16px 2px; }
  .groups, .grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 3px 8px; padding: 6px; border-radius: 10px;
    background: color-mix(in srgb, var(--ink) 5%, transparent); box-shadow: inset 0 0 0 1px var(--edge-2); }
  .groups.one { grid-template-columns: minmax(0, 1fr); } .groups.one ul { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); column-gap: 8px; }
  .eg ul { margin: 0; padding: 2px 0 0; list-style: none; }
  .eg li { display: flex; align-items: baseline; gap: 5px; height: 18px; padding: 0 8px 0 23px; line-height: 18px; font-size: 11px; font-weight: 650; color: var(--ink-2); }
  .eg li span { flex: 1; min-width: 0; white-space: nowrap; }
  .eg li b { font-size: 12px; font-weight: 750; font-variant-numeric: tabular-nums; color: var(--ink); }

  .boosts { padding: 2px 16px 0; }
  .grid { grid-auto-flow: dense; }
  .cell { display: flex; align-items: center; gap: 5px; min-width: 0; height: 22px; padding: 0 8px 0 2px; border-radius: 7px; background: var(--card-2); }
  .cell .lb { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11.5px; font-weight: 750; }
  .cell b { flex: none; font-size: 12.5px; font-weight: 850; font-variant-numeric: tabular-nums; color: var(--ink); }
  .cell.wide { grid-column: 1 / -1; } .cell small { font-size: 10.5px; font-weight: 650; color: var(--ink-2); }
  .cond { font-style: normal; margin-left: 4px; font-size: 8px; vertical-align: 2px; color: var(--gold-ink); }
  :global(:root[data-style$="dark"]) .cond { color: var(--gold-2); }
  .empty { color: var(--ink-2); padding: 6px 0; }

  .open { padding: 8px 16px 0; font-size: 11.5px; font-weight: 650; color: var(--ink-2); }
  .partly { padding: 6px 4px 0; font-size: 11px; line-height: 1.4; color: var(--ink-2); }
  .foot { display: flex; flex-wrap: wrap; gap: 4px 12px; padding: 7px 16px 2px; font-size: 10px; font-weight: 650; color: var(--ink-3); }
</style>
