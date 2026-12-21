<script lang="ts">
  import { onMount } from "svelte";
  import { ui } from "../state.svelte";
  import { duration, isElement, paintReveal, switchAt } from "../reveal";

  let { element }: { element: string } = $props();
  let canvas: HTMLCanvasElement;

  // Backing pixels are capped so a large or high-DPI window costs no more than a
  // 1080p frame; the browser scales the canvas up to the window.
  const MAX_PIXELS = 1920 * 1080;
  function fitCanvas() {
    const w = Math.max(1, innerWidth), h = Math.max(1, innerHeight);
    const density = Math.min(devicePixelRatio || 1, Math.sqrt(MAX_PIXELS / (w * h)));
    const bw = Math.max(1, Math.round(w * density)), bh = Math.max(1, Math.round(h * density));
    if (canvas.width !== bw || canvas.height !== bh) {
      canvas.width = bw;
      canvas.height = bh;
    }
  }

  onMount(() => {
    ui.covered = false;
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const finish = () => {
      if (ui.reveal !== element) return;
      ui.covered = true;
      ui.screen = "team";
      ui.reveal = null;
    };
    if (!isElement(element) || motion.matches || document.hidden) return finish();

    let ctx: CanvasRenderingContext2D | null;
    try {
      ctx = canvas.getContext("2d");
    } catch {
      return finish();
    }
    if (!ctx) return finish();

    let frame = 0;
    const start = performance.now();
    const draw = (now: number) => {
      if (ui.reveal !== element) return;
      const t = Math.max(0, (now - start) / duration);
      if (t >= 1) return finish();
      try {
        fitCanvas();
        paintReveal(ctx, element, t >= switchAt && ui.screen !== "team" ? switchAt : t, canvas.width, canvas.height);
      } catch {
        // A disabled or lost graphics context must never strand a ready result.
        return finish();
      }
      // The screens swap only under full coverage, title bar and navigation included.
      if (t >= switchAt) {
        ui.covered = true;
        if (ui.screen !== "team") ui.screen = "team";
      }
      frame = requestAnimationFrame(draw);
    };
    fitCanvas();
    frame = requestAnimationFrame(draw);
    const timeout = setTimeout(finish, duration + 100);
    document.addEventListener("visibilitychange", finish);
    motion.addEventListener("change", finish);
    canvas.addEventListener("contextlost", finish);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timeout);
      document.removeEventListener("visibilitychange", finish);
      motion.removeEventListener("change", finish);
      canvas.removeEventListener("contextlost", finish);
    };
  });
</script>

<!-- Covers the whole window, title bar and window controls included. While it plays, it
     takes the pointer so nothing hidden under the field can be clicked blind. -->
<canvas bind:this={canvas} data-element={element} aria-hidden="true"></canvas>

<style>
  canvas { position: fixed; inset: 0; width: 100vw; height: 100vh; z-index: 1000; pointer-events: auto; cursor: progress; display: block; }
</style>
