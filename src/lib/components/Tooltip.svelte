<script lang="ts">
  /**
   * One tooltip for the whole app. Anything with data-tip="weapon:<id>" (or
   * summon / character) shows what it is and where to get it on hover.
   */
  import { onMount } from "svelte";
  import { itemInfo, type ItemInfo, type ItemKind } from "../api";
  import { ui } from "../state.svelte";
  import ElementMark from "./ElementMark.svelte";

  let info: ItemInfo | null = $state(null);
  let pos = $state({ x: 0, y: 0, below: true });
  let shown = $state(false);
  let el: HTMLDivElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let current: Element | null = null;

  const title = (s: string) => s.replace(/(^|[\s·(-])([a-z])/g, (_, p, c) => p + c.toUpperCase());
  const KIND: Record<ItemKind, string> = { weapon: "Weapon", summon: "Summon", character: "Character" };

  function place(target: Element) {
    const stage = document.querySelector(".stage")!.getBoundingClientRect();
    const r = target.getBoundingClientRect();
    const s = ui.scale || 1;
    const x = (r.left + r.width / 2 - stage.left) / s;
    const top = (r.top - stage.top) / s, bottom = (r.bottom - stage.top) / s;
    const below = top < 300; // near the top: open below the item
    pos = { x: Math.min(1280 - 150, Math.max(150, x)), y: below ? bottom + 10 : top - 10, below };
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
        place(target);
        shown = true;
      }, 380);
    };
    document.addEventListener("mouseover", over);
    document.addEventListener("mousedown", hide);
    document.addEventListener("dragstart", hide);
    return () => {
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
    <p class="kind">{KIND[info.kind]}{info.detail ? ` · ${title(info.detail)}` : ""}</p>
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
