<script lang="ts">
  /**
   * Details: the grid's numbers in the order players know from the game's weapon skill
   * breakdown. Estimated damage, damage to the weak element, absolute max HP and the total
   * weapon skill enhancement are not calculated yet: their places stay, marked unavailable.
   * Values come only from the evaluator (generated) or the Proven summary; nothing is
   * computed here. Conditions and per-source rows stay one click away.
   */
  import { onMount, type Snippet } from "svelte";
  import StatIcon from "../../lib/components/StatIcon.svelte";
  import ElementMark from "../../lib/components/ElementMark.svelte";
  import { kindOf, ORDER, type StatFamily } from "../../lib/stats";

  export interface Row { group: string; label: string; value: number | string | null; unit?: string; condition?: string | null }
  let { rows, caption, element, generated, sources }: {
    rows: Row[]; caption: string; element: string; generated: boolean; sources?: Snippet;
  } = $props();

  const WEAK: Record<string, string> = { fire: "wind", water: "fire", earth: "water", wind: "earth", light: "dark", dark: "light" };
  const cap = (s: string) => (s ? s[0].toUpperCase() + s.slice(1) : s);
  const foe = $derived(WEAK[element] ?? "");
  const number = new Intl.NumberFormat("en-US", { maximumFractionDigits: 2 });

  type Cell = { key: string; short: string; icon: string; family: StatFamily; text: string; zero: boolean; missing: boolean; condition: string; full: string };
  const cells = $derived.by(() => {
    const out: Cell[] = [];
    for (const row of rows) {
      const kind = kindOf(row.label);
      // Generated rows without a familiar meaning stay in the sources list.
      if (!kind && generated) continue;
      let text: string, zero = false, missing = false;
      if (row.value === null) { text = "—"; missing = true; }
      else if (typeof row.value === "string") text = row.value;
      else {
        zero = row.value === 0;
        const unit = row.unit === "%" ? "%" : row.unit ? ` ${row.unit}` : "";
        text = (zero ? "" : kind?.qualifier ?? "") + number.format(zero ? 0 : row.value) + unit;
      }
      out.push({ key: kind?.id ?? row.label, short: kind?.short ?? row.label, icon: kind?.id ?? "other", family: kind?.family ?? "other",
        text, zero, missing, condition: row.condition ?? "", full: row.label });
    }
    const rank = (c: Cell) => { const i = ORDER.indexOf(c.key); return i < 0 ? ORDER.length : i; };
    return out.sort((a, b) => rank(a) - rank(b));
  });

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
    <div class="hl"><StatIcon id="maxhp" family="hp" size={18} /><span>Max HP</span><b class="na" title="Absolute HP is not calculated yet. The HP boost is below.">—</b></div>
  </div>

  <div class="enh">
    <span class="eh">{#if element}<ElementMark el={element} size={14} />{/if}{cap(element) || "Grid"} weapon skill enhancements</span>
    <div class="ecells" title="The total enhancement from summon auras and weapons is not reported yet. Its sources are listed under Sources and conditions.">
      {#each [["boostn", "Normal"], ["boosto", "Ω"], ["odious", "Od"]] as [icon, name]}
        <span class="ec"><StatIcon id={icon} family="other" size={16} /><i>{name}</i><b class="na">—</b></span>
      {/each}
    </div>
  </div>

  <div class="boosts">
    <span class="eh">Weapon skill boosts</span>
    {#if cells.length}
      <div class="grid">
        {#each cells as c}
          <div class="cell {c.family}" class:zero={c.zero} title={c.full + (c.condition ? ` · Conditional: ${c.condition}` : "") + (c.missing ? " · not calculated" : "")}>
            <StatIcon id={c.icon} family={c.family} size={16} />
            <span class="lb">{c.short}{#if c.condition}<i class="cond" aria-label="conditional">◆</i>{/if}</span>
            <b class:na={c.missing}>{c.text}</b>
          </div>
        {/each}
      </div>
    {:else}
      <p class="empty">Grid details are unavailable for this configuration.</p>
    {/if}
  </div>

  <div class="foot">
    {#if cells.some((c) => c.condition)}<span><i class="cond">◆</i> conditional</span>{/if}
    {#if cells.some((c) => /^[≈≤]/.test(c.text))}<span>≈ estimate · ≤ upper bound</span>{/if}
    <span>— not calculated</span>
  </div>
  {#if sources}
    <details class="src"><summary>Sources and conditions</summary><div class="sbody">{@render sources()}</div></details>
  {/if}
  </div>
</div>

<style>
  .details { position: absolute; right: 478px; top: 62px; z-index: 40; width: 404px; padding: 0 0 6px; overflow: visible; background: var(--overlay); border-radius: 14px;
    box-shadow: 0 24px 60px #0005, inset 0 1px 0 var(--hi); border: 1px solid var(--gold); animation: pop .28s var(--ease); transform-origin: 85% 0; outline: none; }
  .details::before { content: ""; position: absolute; top: -7px; right: 38px; width: 12px; height: 12px; transform: rotate(45deg); background: #2a3d68; border: 1px solid var(--gold); border-right: 0; border-bottom: 0; }
  .details:focus-visible { box-shadow: 0 24px 60px #0005, 0 0 0 2px var(--focus); }
  @keyframes pop { from { opacity: 0; transform: translateY(-6px) scale(.97); } }
  .sh { position: relative; display: flex; align-items: center; gap: 9px; padding: 11px 16px; border-radius: 13px 13px 0 0; color: #f8ecd0;
    background: linear-gradient(180deg, #2a3d68, #16223f); box-shadow: inset 0 -1px 0 var(--gold), inset 0 -3px 0 #16223f, inset 0 -4px 0 #e0ad4a55; }
  .sh svg { width: 14px; height: 14px; fill: var(--gold-2); }
  .sh b { font-size: 14px; font-weight: 850; letter-spacing: .01em; } .sh span { margin-left: auto; font-size: 10px; font-weight: 650; color: #ede5d4; }

  .body { max-height: 590px; overflow-y: auto; scrollbar-width: thin; scrollbar-color: #e0ad4a80 transparent; }
  .hero { padding: 4px 16px 4px; }
  .hl { display: flex; align-items: center; gap: 9px; padding: 4px 0; border-bottom: 1px solid color-mix(in srgb, var(--gold) 28%, transparent); }
  .hl span { font-size: 13px; font-weight: 750; } .hl em { font-style: normal; font-weight: 850; }
  .hl b { margin-left: auto; font-size: 17px; font-weight: 850; font-variant-numeric: tabular-nums; color: var(--accent-text); }
  b.na { color: var(--ink-3); font-weight: 700; }

  .eh { display: flex; align-items: center; justify-content: center; gap: 6px; margin: 2px 0 4px; font-size: 11px; font-weight: 850; letter-spacing: .04em; color: var(--accent-text);
    background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--gold) 22%, transparent) 30%, color-mix(in srgb, var(--gold) 22%, transparent) 70%, transparent); padding: 3px 0; }
  .enh { padding: 4px 16px 2px; }
  .ecells { display: grid; grid-template-columns: repeat(3, 1fr); }
  .ec { display: flex; align-items: center; justify-content: center; gap: 6px; padding: 2px 0; }
  .ec + .ec { box-shadow: -1px 0 0 color-mix(in srgb, var(--gold) 35%, transparent); }
  .ec i { font-style: normal; font-size: 11px; font-weight: 800; color: var(--ink-2); }
  .ec b { font-size: 15px; }

  .boosts { padding: 2px 16px 0; }
  .grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 3px 8px; padding: 6px; border-radius: 10px;
    background: color-mix(in srgb, var(--ink) 5%, transparent); box-shadow: inset 0 0 0 1px var(--edge-2); }
  .cell { display: flex; align-items: center; gap: 5px; min-width: 0; height: 22px; padding: 0 8px 0 2px; border-radius: 7px; background: var(--card-2); }
  .cell .lb { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11.5px; font-weight: 750; }
  .cell b { flex: none; font-size: 12.5px; font-weight: 850; font-variant-numeric: tabular-nums; color: var(--ink); }
  .cell.zero b { color: var(--ink-3); font-weight: 650; }
  .cell.zero :global(.si) { filter: saturate(.25); opacity: .7; }
  .cond { font-style: normal; margin-left: 4px; font-size: 8px; vertical-align: 2px; color: var(--gold-ink); }
  :global(:root[data-style$="dark"]) .cond { color: var(--gold-2); }
  .empty { color: var(--ink-2); padding: 6px 0; }

  .foot { display: flex; flex-wrap: wrap; gap: 4px 12px; padding: 7px 16px 2px; font-size: 10px; font-weight: 650; color: var(--ink-3); }
  .src { margin: 6px 16px 4px; border-top: 1px dashed color-mix(in srgb, var(--gold) 45%, transparent); }
  .src summary { cursor: pointer; padding: 6px 2px 2px; font-size: 12px; font-weight: 800; color: var(--accent-text); }
  .src summary:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  .sbody { max-height: 260px; overflow-y: auto; overflow-wrap: anywhere; padding-right: 4px; }
</style>
