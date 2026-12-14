<script lang="ts">
  /** An element shown the way the game does: its kanji on the element's colour. */
  const KANJI: Record<string, string> = { fire: "火", water: "水", earth: "土", wind: "風", light: "光", dark: "闇" };
  let { el, size = 16, dim = false }: { el: string; size?: number; dim?: boolean } = $props();
</script>

{#if KANJI[el]}
  <span class="em" class:dim style:--c="var(--{el})" style:--s="{size}px" title={el[0].toUpperCase() + el.slice(1)} lang="ja">{KANJI[el]}</span>
{/if}

<style>
  .em { display: inline-grid; place-items: center; flex: none; width: var(--s); height: var(--s); border-radius: 50%;
    font-size: calc(var(--s) * .62); font-weight: 800; line-height: 1; color: #fff; text-shadow: 0 1px 0 #0004;
    background: radial-gradient(circle at 35% 30%, #ffffff66, transparent 55%), var(--c);
    box-shadow: inset 0 0 0 1px #ffffff55, 0 0 6px color-mix(in srgb, var(--c) 60%, transparent); transition: opacity .2s, filter .2s; }
  .em.dim { opacity: .45; filter: saturate(.6); box-shadow: inset 0 0 0 1px #ffffff55; }
</style>
