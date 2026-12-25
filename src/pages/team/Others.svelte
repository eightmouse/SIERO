<script lang="ts">
  /** The other characters for a front place, each with what it changes. SIERO changed only this one character. */
  import { assumption, below, restsOnProgress, VERDICT } from "../../lib/personal";
  import { changed, comparedCharacters, differences, toolWords, type Alternative, type Others } from "../../lib/worth";
  let { others, name, strategy, entry = 0 }: { others: Others; /** Who has the place now. */ name: string; strategy: string; /** The one to show open. */ entry?: number } = $props();
  const upper = (s: string) => s[0].toUpperCase() + s.slice(1);
  const facts = (a: Alternative) => {
    const t = a.tools && toolWords(a.tools), stats = changed(a.change);
    return [["The team gains", t?.gains], ["The team loses", t?.loses], ["In another form", t?.other], ["From weapons and summons", stats],
      ["Counts at", below(a)], ["Assumed", restsOnProgress(a) && assumption(a)]].filter((f): f is [string, string] => !!f[1]);
  };
</script>

<p>{comparedCharacters(others)}</p>
{#each others.alternatives as a, i (a.uid)}
  <details open={i === entry}>
    <summary><b>{VERDICT[a.result]}</b> {a.name}{a.name === name ? " (another version)" : ""}</summary>
    <div>
      {#if a.result === "other_strategy"}<p>With {a.name}, the team would fit {a.strategy ?? "another strategy"} instead of {strategy}.</p>
      {:else if a.result === "same"}<p>SIERO rates the team the same with {a.name}.</p>{/if}
      <ul>{#each differences(a, strategy) as d}<li class:up={d.better}><i aria-label={d.better ? "Better" : "Worse"}>{d.better ? "▲" : "▼"}</i>{upper(d.text)}</li>{/each}</ul>
      <dl>{#each facts(a) as [name, text]}<dt>{name}</dt><dd>{text}</dd>{/each}</dl>
    </div>
  </details>
{/each}
<p class="quiet">SIERO changed only this character. Class, weapons, summons and the other characters stayed. It knows that a character has a tool, not when it is used in the fight, and it doesn't compare the characters' own damage.</p>

<style>
  details { border-top: 1px dashed var(--edge); } details:first-of-type { margin-top: 10px; }
  summary { cursor: pointer; padding: 9px 4px; } summary:hover { background: var(--hi); } summary b { color: var(--accent-text); margin-right: 6px; }
  div { padding: 0 22px 12px; font-size: 13px; } p { margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; } li { display: flex; gap: 8px; }
  li i { flex: none; font-style: normal; font-size: 10px; line-height: 20px; color: var(--warn); } li.up i { color: var(--good); }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 2px 12px; margin: 6px 0 0; } dt { color: var(--ink-2); } dd { margin: 0; font-weight: 650; }
  .quiet { margin-top: 12px; padding-top: 10px; border-top: 1px dashed var(--edge); font-size: 12.5px; color: var(--ink-2); }
</style>
