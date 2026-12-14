<script lang="ts">
  import { tick } from "svelte";
  import { art } from "../art";
  import { ui, go, type Screen } from "../state.svelte";
  import { raids, loadRaids, groupLabel, raidThumb } from "../raids.svelte";

  type Hit = { kind: "screen"; label: string; screen: Screen } | { kind: "raid"; label: string; id: string; sub: string; image: string | null };
  const SCREENS: [Screen, string][] = [["home", "Home"], ["fights", "Fights"], ["team", "Team"], ["collection", "Collection"]];

  let query = $state("");
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();

  const hits = $derived.by((): Hit[] => {
    const q = query.trim().toLowerCase();
    const screens: Hit[] = SCREENS.filter(([, l]) => !q || l.toLowerCase().includes(q)).map(([screen, label]) => ({ kind: "screen", label, screen }));
    const fights: Hit[] = raids.list
      .filter((r) => q && (r.name.toLowerCase().includes(q) || r.category.toLowerCase().includes(q)))
      .slice(0, 7)
      .map((r) => ({ kind: "raid", label: r.name.replace(/ \((Impossible|Hard)\)$/, ""), id: r.id, sub: `${groupLabel(r.category)}${r.level ? ` · Lv ${r.level}` : ""}`, image: r.image ? raidThumb(r) : null }));
    return [...fights, ...screens];
  });

  $effect(() => {
    if (ui.searchOpen) {
      loadRaids();
      query = "";
      active = 0;
      tick().then(() => input?.focus());
    }
  });
  $effect(() => { query; active = 0; });

  function choose(h: Hit | undefined) {
    if (!h) return;
    if (h.kind === "raid") { ui.pick = h.id; go("fights"); } else { go(h.screen); }
    ui.searchOpen = false;
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") ui.searchOpen = false;
    else if (e.key === "ArrowDown") { active = Math.min(hits.length - 1, active + 1); e.preventDefault(); }
    else if (e.key === "ArrowUp") { active = Math.max(0, active - 1); e.preventDefault(); }
    else if (e.key === "Enter") choose(hits[active]);
  }
</script>

{#if ui.searchOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={() => (ui.searchOpen = false)}>
    <div class="box card" onclick={(e) => e.stopPropagation()}>
      <div class="field">⌕<input bind:this={input} bind:value={query} onkeydown={onkey} placeholder="Find a fight or a screen…" /><kbd>Esc</kbd></div>
      <div class="list">
        {#each hits as h, i}
          <button class="hit" class:on={i === active} onmouseenter={() => (active = i)} onclick={() => choose(h)}>
            {#if h.kind === "raid"}
              <span class="th">{#if h.image}<img src={art(h.image)} alt="" />{/if}</span>
              <span class="tx"><b>{h.label}</b><small>{h.sub}</small></span><em>Fight</em>
            {:else}
              <span class="ic">◆</span><span class="tx"><b>{h.label}</b></span><em>Screen</em>
            {/if}
          </button>
        {:else}
          <p class="none">Nothing matches "{query}".</p>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .veil { position: absolute; inset: 0; z-index: 60; background: #0a14228c; backdrop-filter: blur(3px); display: grid; justify-items: center; align-items: start; padding-top: 90px; animation: in .2s ease; }
  @keyframes in { from { opacity: 0; } }
  .box { width: 560px; padding: 10px; background: var(--overlay); box-shadow: 0 30px 70px #0007, inset 0 1px 0 var(--hi); }
  .field { display: flex; align-items: center; gap: 10px; padding: 6px 10px 10px; border-bottom: 1px solid var(--edge-2); font-size: 18px; color: var(--ink-3); }
  .field input { flex: 1; font: inherit; font-size: 16px; font-weight: 600; color: var(--ink); background: none; border: 0; outline: none; }
  kbd { font: inherit; font-size: 10px; font-weight: 700; padding: 2px 6px; border-radius: 6px; background: var(--card-2); color: var(--ink-3); }
  .list { max-height: 420px; overflow-y: auto; padding-top: 6px; }
  .hit { width: 100%; display: flex; align-items: center; gap: 12px; padding: 7px 10px; border-radius: 12px; text-align: left; }
  .hit.on { background: var(--card-2); box-shadow: inset 3px 0 0 var(--gold); }
  .th { position: relative; width: 70px; height: 38px; flex: none; border-radius: 8px; overflow: hidden; border: 2px solid var(--edge); }
  .th img { position: absolute; width: 92px; left: -18px; top: -3px; }
  .ic { width: 70px; text-align: center; color: var(--gold); }
  .tx { flex: 1; } .tx b { display: block; font-weight: 800; } .tx small { color: var(--ink-2); font-weight: 600; }
  em { font-style: normal; font-size: 10px; font-weight: 800; letter-spacing: .1em; text-transform: uppercase; color: var(--ink-3); }
  .none { padding: 14px; color: var(--ink-2); }
</style>
