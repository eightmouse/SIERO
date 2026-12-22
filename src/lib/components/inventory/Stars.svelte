<script lang="ts">
  /**
   * Uncap stars like the game's: gold for the first ones, blue for the later uncaps, violet for
   * transcendence, hollow for a star the item can still reach. Only for a known uncap: an
   * unknown one is written out, because hollow stars would read as zero.
   */
  import type { Kind, Transcendence } from "../../inventory";
  let { kind, uncap, max, transcendence = null, size = 12 }: { kind: Kind; uncap: number; max: number; transcendence?: Transcendence | null; size?: number } = $props();
  const base = $derived(kind === "character" ? 4 : 3);
  const lit = $derived(transcendence !== null && transcendence !== "none");
  const label = $derived(`${uncap} of ${Math.min(max, 5)} stars${lit ? ", transcended" : ""}`);
</script>

<span class="stars" role="img" aria-label={label} style:font-size="{size}px">
  {#each Array(Math.min(max, 5)) as _, i}<i class:on={i < uncap} class:blue={i >= base}>★</i>{/each}{#if max >= 6}<i class="violet" class:on={lit}>★</i>{/if}
</span>

<style>
  .stars { display: inline-flex; line-height: 1; letter-spacing: 0; }
  i { font-style: normal; color: transparent; -webkit-text-stroke: 1px var(--ink-3); }
  i.on { color: #e9b63f; -webkit-text-stroke: 1px #8a5c10; paint-order: stroke fill; }
  i.blue { -webkit-text-stroke-color: #3b7fb8; } i.blue.on { color: #6fd0ff; -webkit-text-stroke-color: #1c5c92; }
  i.violet { -webkit-text-stroke-color: #7c62d8; } i.violet.on { color: #b39bff; -webkit-text-stroke-color: #4d36a6; }
</style>
