<script lang="ts">
  /**
   * An item's picture, or a plate that says there is none. The plate is about the picture only:
   * whether the item is owned is shown by the tile around it.
   */
  import { art } from "../../art";
  import { equipmentArtwork } from "../../equipment-artwork";
  import type { Copy } from "../../inventory";
  import type { Item } from "../../owned.svelte";
  let { item, copy, describe = false, catalogCard = false }: { item: Item; copy?: Copy; describe?: boolean; catalogCard?: boolean } = $props();
  const picture = $derived(item.kind === "character" ? { file: `npc_t_${item.id}.png`, basis: "catalog" } : equipmentArtwork(item, copy, catalogCard));
  const src = $derived(picture.file ? art(picture.file) : "");
  let missing = $state("");
</script>

{#if src && missing !== src && !item.gone}
  {#key src}<img class={item.kind} {src} alt="" loading="lazy" decoding="async" draggable="false" onerror={(event) => (missing = event.currentTarget.getAttribute("src") ?? "")} />{/key}
  {#if picture.basis === "square" || (describe && copy && picture.basis === "catalog")}<small class="generic" title="Catalog artwork. The exact progression appearance is unavailable.">Generic artwork</small>{/if}
{:else}
  <span class="plate"><svg viewBox="0 0 24 24" aria-hidden="true">
    {#if item.kind === "character"}<circle cx="12" cy="8" r="4" /><path d="M4 21c1.5-4.5 4.5-6.5 8-6.5s6.5 2 8 6.5" />
    {:else if item.kind === "weapon"}<path d="M14.5 3.5 20.5 3.5 20.5 9.5 9 21 3 15z" /><path d="M7 13l4 4" />
    {:else}<path d="M12 2.5 20 8l-3 11H7L4 8z" /><path d="M12 2.5 9 8h6zM4 8h16" />{/if}
  </svg><small>{picture.basis === "catalog" ? "No picture" : "No verified art"}</small></span>
{/if}

<style>
  img { position: absolute; left: 0; top: 0; width: 100%; height: 100%; }
  .character { object-fit: cover; object-position: 50% 13%; }
  .weapon { object-fit: contain; padding: 5px; }
  .summon { object-fit: cover; object-position: 50% 22%; }
  .plate { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 3px; color: var(--ink-3);
    background: repeating-linear-gradient(135deg, transparent 0 7px, var(--edge-2) 7px 8px); }
  svg { width: 26px; height: 26px; fill: none; stroke: currentColor; stroke-width: 1.5; stroke-linejoin: round; stroke-linecap: round; }
  .generic { position: absolute; inset: auto 0 0; padding: 3px 1px; text-align: center; line-height: 1.15;
    color: var(--ink); background: var(--card); }
  small { font-size: 9.5px; font-weight: 750; }
</style>
