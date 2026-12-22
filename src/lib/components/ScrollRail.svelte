<script lang="ts">
  /**
   * SIERO's scroll control: a gold hairline with a small diamond that marks the position,
   * drawn in the panel's margin so the content keeps its full width. The scroll area keeps
   * its own wheel, touch and keyboard scrolling; the rail adds dragging and jumping.
   */
  import { ui } from "../state.svelte";
  let { target, top = 12, bottom = 12, right = 2, onmeasure }: {
    target: HTMLElement | undefined; top?: number; bottom?: number; right?: number;
    /** Called with the scroll offset and how much is left below, on scroll and resize. */
    onmeasure?: (scrolled: number, left: number) => void;
  } = $props();

  let show = $state(false), at = $state(0), busy = $state(false);
  let rail = $state<HTMLDivElement>();
  let idle: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    const el = target;
    if (!el) return;
    const measure = () => {
      const max = el.scrollHeight - el.clientHeight;
      show = max > 1;
      at = show ? el.scrollTop / max : 0;
      onmeasure?.(el.scrollTop, Math.max(0, max - el.scrollTop));
    };
    const scrolled = () => {
      measure();
      busy = true;
      clearTimeout(idle);
      idle = setTimeout(() => (busy = false), 700);
    };
    measure();
    el.addEventListener("scroll", scrolled, { passive: true });
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    for (const child of el.children) watch.observe(child);
    // Lists filled after mounting: watch their rows too.
    const rows = new MutationObserver(() => { for (const child of el.children) watch.observe(child); measure(); });
    rows.observe(el, { childList: true });
    return () => { el.removeEventListener("scroll", scrolled); watch.disconnect(); rows.disconnect(); clearTimeout(idle); };
  });

  function grab(e: PointerEvent) {
    const el = target;
    if (!el || !rail || e.button) return;
    e.preventDefault();
    const box = rail.getBoundingClientRect(), gem = box.top + box.height * at;
    // Taking hold of the diamond must not move it; pressing elsewhere on the line jumps there.
    const hold = Math.abs(e.clientY - gem) <= 10 * (ui.scale || 1) ? e.clientY - gem : 0;
    const to = (y: number) => (el.scrollTop = ((y - hold - box.top) / box.height) * (el.scrollHeight - el.clientHeight));
    const node = rail;
    node.setPointerCapture(e.pointerId);
    if (!hold) to(e.clientY);
    const move = (m: PointerEvent) => to(m.clientY);
    const done = () => { node.removeEventListener("pointermove", move); node.removeEventListener("lostpointercapture", done); };
    node.addEventListener("pointermove", move);
    node.addEventListener("lostpointercapture", done);
  }
</script>

{#if show}
  <div class="rail" class:busy bind:this={rail} style:top="{top}px" style:bottom="{bottom}px" style:right="{right}px" aria-hidden="true"
    onpointerdown={grab} onwheel={(e) => target?.scrollBy({ top: e.deltaY })}>
    <i class="line" style:--at="{at * 100}%"></i><i class="gem" style:top="{at * 100}%"></i>
  </div>
{/if}

<style>
  .rail { position: absolute; z-index: 3; width: 14px; cursor: pointer; touch-action: none; opacity: .85; transition: opacity .25s; }
  .rail:hover, .rail:active, .rail.busy { opacity: 1; }
  /* the hairline fades out at both ends, like the rules under panel titles; the part above the diamond is lit */
  .line { position: absolute; left: 6.5px; top: -8px; bottom: -8px; width: 1px;
    background: linear-gradient(180deg, var(--gold) var(--at), color-mix(in srgb, var(--gold) 38%, transparent) var(--at));
    -webkit-mask: linear-gradient(180deg, transparent, #000 18px, #000 calc(100% - 18px), transparent); mask: linear-gradient(180deg, transparent, #000 18px, #000 calc(100% - 18px), transparent); }
  .gem { position: absolute; left: 50%; width: 8px; height: 8px; margin: -4px 0 0 -4px; transform: rotate(45deg); border-radius: 2px; cursor: grab;
    background: linear-gradient(135deg, var(--gold-2), var(--gold)); box-shadow: 0 0 0 2px var(--rail-gap, var(--overlay)), 0 0 7px #e0ad4a88; transition: scale .15s; }
  .rail:hover .gem, .rail:active .gem { scale: 1.25; }
  .rail:active .gem { cursor: grabbing; }
  @media (prefers-reduced-motion: reduce) { .rail, .gem { transition: none; } }
</style>
