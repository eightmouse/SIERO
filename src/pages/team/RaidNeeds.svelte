<script lang="ts">
  /** What the raid asks for, one need at a time, with the skills of the team that fit. */
  import { art } from "../../lib/art";
  import { portrait } from "../../lib/fit";
  import { asks, backup, comes, facts, fits, general, gives, lacking, listed, phases, skill, unknowns, window, type Answer, type Need, type NeedsCoverage } from "../../lib/encounter";
  let { needs, coverage, entry = 0, chargeOff = [] }: {
    needs: Need[]; coverage?: NeedsCoverage; entry?: number; chargeOff?: readonly number[];
  } = $props();
  const picture = (a: Answer) => (a.source.kind === "class" ? `class_${(a.source.name ?? "").toLowerCase().replace(/ /g, "_")}.png` : `npc_t_${a.source.id}.png`);
  /** The heading has the occasion already. Only the phases, or that SIERO doesn't know it, add something. */
  const when = (n: Need) => {
    return [comes(n) === null ? "SIERO doesn't know when this comes" : phases(n), window(n), n.answers_to && `Against ${n.answers_to}`].filter(Boolean).join(" · ");
  };
</script>

{#snippet answer(a: Answer, n: Need)}
  <li class:off={!a.counts}>
    <span class="face"><img src={art(picture(a))} alt="" onerror={(e) => e.currentTarget.setAttribute("hidden", "")} use:portrait={{ zoom: 1.1, lift: .09, key: a.source.id }} /></span>
    <div><b>{a.source.name}</b> · {skill(a)}<small>{facts(a, needs).join(" · ")}</small></div>
    <strong>{gives(a, n)}</strong>
  </li>
{/snippet}

{#each needs as n, i (n.key)}
  {@const off = chargeOff.includes(i)}
  <details open={i === entry}>
    <summary><b>{asks(n)}</b> {comes(n) ?? ""}<em class:lacking={off || lacking(n)}>{off ? "Charge attacks off" : fits(n)}</em></summary>
    <div class="need">
      <p>{when(n)}</p>
      {#if off}<p>This strategy has charge attacks turned off.</p>
      {:else if n.fit === "not_calculated"}<p>SIERO doesn't calculate this, so it can't say whether the team reaches it.</p>
      {:else if n.fit === "not_read"}<p>SIERO can't check this condition.</p>
      {:else}
        {#each listed(n) as text}<p>{text}.</p>{/each}
        <ul>{#each n.answers.slice(0, 3) as a}{@render answer(a, n)}{/each}</ul>
        {#if n.answers.length > 3}
          <details class="rest"><summary>{n.answers.length - 3} more</summary><ul>{#each n.answers.slice(3) as a}{@render answer(a, n)}{/each}</ul></details>
        {/if}
        {#if backup(n)}<p class="backup">{backup(n)}</p>{/if}
      {/if}
      {#each unknowns(n) as text}<p class="quiet">{text}</p>{/each}
    </div>
  </details>
{/each}
{#if general(needs, coverage).length}<div class="all">{#each general(needs, coverage) as text}<p class="quiet">{text}</p>{/each}</div>{/if}

<style>
  details + details { border-top: 1px dashed var(--edge); }
  summary { cursor: pointer; padding: 9px 4px; } summary:hover { background: var(--hi); } summary:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; } summary b { color: var(--accent-text); margin-right: 6px; }
  em { float: right; margin-left: 10px; font-style: normal; font-size: 12.5px; font-weight: 700; color: var(--ink-2); } em.lacking { color: var(--warn); }
  .need { padding: 0 8px 12px 22px; font-size: 13px; } p { margin: 0 0 4px; }
  ul { list-style: none; margin: 6px 0; padding: 0; } li { display: flex; gap: 10px; align-items: center; padding: 5px 0; } li + li { border-top: 1px solid var(--edge); }
  li div { flex: 1; min-width: 0; line-height: 1.4; } small { display: block; font-size: 12px; color: var(--ink-2); } strong { flex: none; color: var(--accent-text); }
  li.off .face { opacity: .6; } li.off strong { color: var(--ink-2); }
  .face { position: relative; flex: none; width: 38px; height: 38px; overflow: hidden; border-radius: 9px; background: linear-gradient(180deg, #43557a, #152039); box-shadow: 0 0 0 1px var(--gold); } .face img { position: absolute; }
  .rest { border: 0; } .rest summary { padding: 4px 0; color: var(--accent-text); font-weight: 700; }
  .backup { font-weight: 650; } .quiet { font-size: 12.5px; color: var(--ink-2); }
  .all { margin-top: 10px; padding-top: 10px; border-top: 1px dashed var(--edge); }
</style>
