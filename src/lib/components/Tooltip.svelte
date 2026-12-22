<script lang="ts">
  /**
   * One tooltip for the whole app. Anything with data-tip="weapon:<id>" (or
   * summon / character) shows what it is and where to get it on hover.
   */
  import { onMount, tick } from "svelte";
  import { itemInfo, type ItemInfo, type ItemKind } from "../api";
  import { ui } from "../state.svelte";
  import ElementMark from "./ElementMark.svelte";

  let info: ItemInfo | null = $state(null);
  let pos = $state({ x: 0, y: 0, below: true });
  let shown = $state(false);
  /** Only for items whose name repeats with nothing else to tell them apart. */
  let note = $state("");
  let el: HTMLDivElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let current: Element | null = null;

  const title = (s: string) => s.replace(/(^|[\s·(-])([a-z])/g, (_, p, c) => p + c.toUpperCase());
  const KIND: Record<ItemKind, string> = { weapon: "Weapon", summon: "Summon", character: "Character" };

  function place(target: Element) {
    const stage = document.querySelector(".stage")!.getBoundingClientRect();
    const r = target.getBoundingClientRect();
    const s = ui.scale || 1;
    if (!el) return;
    const w = el.offsetWidth * s, h = el.offsetHeight * s, gap = 12 * s, edge = 18 * s;
    const clampX = (x: number) => Math.max(stage.left + edge, Math.min(x, stage.right - edge - w));
    const clampY = (y: number) => Math.max(stage.top + edge, Math.min(y, stage.bottom - edge - h));
    const x = clampX(r.left + (r.width - w) / 2);
    // If the header or summary rules out a vertical placement, stay below portrait faces.
    const y = clampY(r.top + (r.height - h) * (target.matches(".pcard") ? 0.68 : 0.5));
    const above = { x, y: r.top - gap - h };
    const below = { x, y: r.bottom + gap };
    const right = { x: r.right + gap, y }, left = { x: r.left - gap - w, y };
    // Party cards always prefer the same spot: beside the card, at the same height, right
    // first. Other pieces prefer the roomier vertical side. Either changes only to stay visible.
    const party = target.matches(".pcard");
    const choices = party ? [right, left, below, above] : [
      ...(r.top - stage.top < stage.bottom - r.bottom ? [below, above] : [above, below]), right, left,
    ];
    const avoid = [...(target.closest(".screen")?.querySelectorAll(".tabpane.on :is(.nums, .acts, .verdict), .t-head > *") ?? [])]
      .map(node => node.getBoundingClientRect());
    const fits = choices.filter(p => p.x >= stage.left + edge && p.x + w <= stage.right - edge &&
      p.y >= stage.top + edge && p.y + h <= stage.bottom - edge);
    const best = (party ? fits[0] : fits.find(p => avoid.every(a => p.x + w <= a.left || p.x >= a.right ||
      p.y + h <= a.top || p.y >= a.bottom)) ?? fits[0]) ?? choices[0];
    const down = best !== above;
    pos = { x: (clampX(best.x) + w / 2 - stage.left) / s,
      y: (clampY(best.y) + (down ? 0 : h) - stage.top) / s, below: down };
  }

  function hide() {
    clearTimeout(timer);
    shown = false;
    current = null;
  }

  onMount(() => {
    const over = (e: MouseEvent) => {
      const target = (e.target as Element)?.closest?.("[data-tip]");
      if (target === current) return;
      hide();
      if (!target) return;
      current = target;
      const [kind, id] = (target.getAttribute("data-tip") ?? "").split(":") as [ItemKind, string];
      timer = setTimeout(async () => {
        const got = await itemInfo(kind, id);
        if (current !== target || !got) return;
        info = got;
        note = target.getAttribute("data-tip-id") ?? "";
        await tick();
        if (current !== target || !target.isConnected) return;
        place(target);
        shown = true;
      }, 380);
    };
    document.addEventListener("scroll", hide, true);
    document.addEventListener("mouseover", over);
    document.addEventListener("mousedown", hide);
    document.addEventListener("dragstart", hide);
    return () => {
      document.removeEventListener("scroll", hide, true);
      document.removeEventListener("mouseover", over);
      document.removeEventListener("mousedown", hide);
      document.removeEventListener("dragstart", hide);
    };
  });
</script>

{#if info}
  <div class="tip card" class:on={shown} class:below={pos.below} bind:this={el} style:left="{pos.x}px" style:top="{pos.y}px" role="tooltip">
    <div class="hd">
      {#if info.element}<ElementMark el={info.element} size={18} />{/if}
      <b>{info.name}</b>
      {#if info.rarity}<em>{info.rarity}</em>{/if}
    </div>
    <p class="kind">{KIND[info.kind]}{info.detail ? ` · ${title(info.detail)}` : ""}{note ? ` · ID ${note}` : ""}</p>
    <div class="ob">
      <span>Where to get it</span>
      <p>{info.obtain ?? "Not listed yet"}</p>
    </div>
  </div>
{/if}

<style>
  .tip { position: absolute; z-index: 70; width: 280px; padding: 11px 13px 12px; pointer-events: none; background: var(--overlay);
    transform: translate(-50%, -100%) translateY(4px); opacity: 0; transition: opacity .18s ease, transform .18s ease;
    box-shadow: 0 16px 40px #0005, inset 0 1px 0 var(--hi); border-color: color-mix(in srgb, var(--gold) 55%, var(--edge)); }
  .tip.below { transform: translate(-50%, 0) translateY(-4px); }
  .tip.on { opacity: 1; transform: translate(-50%, -100%); }
  .tip.below.on { transform: translate(-50%, 0); }
  .hd { display: flex; align-items: center; gap: 7px; }
  .hd b { font-size: 13px; font-weight: 850; line-height: 1.2; }
  .hd em { margin-left: auto; font-style: normal; font-size: 10px; font-weight: 850; letter-spacing: .06em; padding: 1px 6px; border-radius: 5px;
    color: #5a3a06; background: linear-gradient(180deg, var(--gold-2), var(--gold)); }
  .kind { margin-top: 3px; font-size: 11px; font-weight: 650; color: var(--ink-2); }
  .ob { margin-top: 9px; padding-top: 8px; border-top: 1px solid var(--edge-2); }
  .ob span { font-size: 9.5px; font-weight: 850; letter-spacing: .14em; text-transform: uppercase; color: var(--ink-3); }
  .ob p { margin-top: 3px; font-size: 11.5px; font-weight: 650; line-height: 1.4; color: var(--ink); }
</style>
