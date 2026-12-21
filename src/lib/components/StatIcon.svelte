<script lang="ts">
  /**
   * SIERO's stat badge: a slanted gem plate (the same cut as the equipment tiles) in the
   * colour of its family, with a white glyph. Families: offense, hit count, HP, defense,
   * damage caps, other.
   */
  import type { StatFamily } from "../stats";
  let { id, family, size = 22 }: { id: string; family: StatFamily; size?: number } = $props();

  // 16 x 16 glyphs, drawn for SIERO. Strokes use currentColor.
  const GLYPH: Record<string, string> = {
    atk: '<path d="M3 13 12 4M10 3h3v3M4.5 9.5l2 2M3 13l1.5-1.5"/>',
    omega: '<text x="8" y="12.2">Ω</text>',
    ex: '<text x="8" y="11.6" class="sm">EX</text>',
    odious: '<text x="8" y="11.6" class="sm">Od</text>',
    elemental: '<path d="M8 2.5 12.5 8 8 13.5 3.5 8z"/><path d="M8 5.5 10 8 8 10.5 6 8z" class="f"/>',
    stamina: '<path d="M3 12.5h10M4.5 10V8M8 10V5.5M11.5 10V3.5"/>',
    enmity: '<path d="M8 13 3.2 8.2a2.7 2.7 0 0 1 3.8-3.8L8 5.4l1-1a2.7 2.7 0 0 1 3.8 3.8z"/><path d="M8.6 5.2 7.2 8l2 1.2-1 2.6"/>',
    crit: '<path d="M8 2v3.2M8 10.8V14M2 8h3.2M10.8 8H14M4 4l2 2M10 10l2 2M12 4l-2 2M6 10l-2 2"/>',
    da: '<path d="M4 4.5 7.5 8 4 11.5M8.5 4.5 12 8l-3.5 3.5"/>',
    ta: '<path d="M2.5 4.5 5.5 8l-3 3.5M6.5 4.5 9.5 8l-3 3.5M10.5 4.5l3 3.5-3 3.5"/>',
    hp: '<path d="M8 13.2 3.2 8.4a2.8 2.8 0 0 1 4-4L8 5.2l.8-.8a2.8 2.8 0 0 1 4 4z" class="f"/>',
    defign: '<path d="M8 2.5 12.5 4v3.5c0 3-2 4.8-4.5 6-2.5-1.2-4.5-3-4.5-6V4z"/><path d="M4 12 12 4"/>',
    cap: '<path d="M3 4h10M8 13V6.5M5.5 9 8 6.5 10.5 9"/>',
    amplify: '<path d="M3 11.5 6 8.5l2.5 2.5L13 6.5"/><path d="M10 6.5h3v3"/>',
    echo: '<circle cx="6.5" cy="8" r="3.2"/><circle cx="9.5" cy="8" r="3.2"/>',
    supp: '<circle cx="8" cy="8" r="5"/><path d="M8 5.5v5M5.5 8h5"/>',
    boostn: '<path d="M4.5 13 12 5.5M9 5h3.5v3.5"/><path d="M3 6.5V3h3.5"/>',
    boosto: '<text x="7" y="12.2" class="sm">Ω</text><path d="M11 6.5V3M9.5 4.5 11 3l1.5 1.5"/>',
    encounter: '<circle cx="8" cy="8" r="5"/><circle cx="8" cy="8" r="1.8" class="f"/>',
    reserve: '<path d="M3 12.5h10M4 10l2-5 2 3.5L10 4l2 6"/>',
    equip: '<path d="M8 2.5v8M5.5 10.5h5M8 10.5V13.5M6.5 13.5h3"/>',
    dmg: '<path d="M3 13 9.5 6.5M8 5l3-3 3 3-3 3M2.5 9.5l4 4"/>',
    foe: '<path d="M3 13 9.5 6.5M8 5l3-3 3 3-3 3"/><circle cx="4.5" cy="4.5" r="2" class="f"/>',
    maxhp: '<path d="M8 13.2 3.2 8.4a2.8 2.8 0 0 1 4-4L8 5.2l.8-.8a2.8 2.8 0 0 1 4 4z"/><path d="M8 7v3.5M6.3 8.8h3.4"/>',
    other: '<circle cx="8" cy="8" r="2.2" class="f"/>',
  };
</script>

<span class="si {family}" style:--s="{size}px" aria-hidden="true">
  <svg viewBox="0 0 16 16">{@html GLYPH[id] ?? GLYPH.other}</svg>
</span>

<style>
  .si { --k: calc(var(--s) * .22); position: relative; display: inline-grid; place-items: center; flex: none; width: calc(var(--s) * 1.3); height: var(--s);
    clip-path: polygon(var(--k) 0, 100% 0, calc(100% - var(--k)) 100%, 0 100%); color: #fff;
    background: linear-gradient(180deg, #ffffff40, transparent 48%), linear-gradient(160deg, var(--a), var(--b)); }
  .si::after { content: ""; position: absolute; inset: 0; clip-path: inherit; box-shadow: inset 0 0 0 1px #ffffff55; pointer-events: none; }
  .si svg { width: calc(var(--s) * .74); height: calc(var(--s) * .74); fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round;
    filter: drop-shadow(0 1px 0 #0005); }
  .si svg :global(.f) { fill: currentColor; stroke: none; }
  .si svg :global(text) { fill: currentColor; stroke: none; font: 900 11px/1 "Inter Variable", "Segoe UI", sans-serif; text-anchor: middle; }
  .si svg :global(text.sm) { font-size: 7.5px; letter-spacing: -.02em; }
  .atk { --a: #ff8a5c; --b: #c8321f; }
  .hits { --a: #ffc066; --b: #d9731c; }
  .hp { --a: #6ee39a; --b: #1f9653; }
  .def { --a: #77b8ff; --b: #2b62c4; }
  .cap { --a: #ffe08a; --b: #b98417; }
  .other { --a: #b9a3ff; --b: #6045c4; }
</style>
