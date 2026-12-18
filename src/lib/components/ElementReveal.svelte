<script lang="ts">
  import { onMount } from "svelte";
  import { ui } from "../state.svelte";
  import { duration, isElement, paintReveal, switchAt } from "../reveal";

  let { element }: { element: string } = $props();
  let canvas: HTMLCanvasElement;

  onMount(() => {
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const finish = () => {
      if (ui.reveal !== element) return;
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
        paintReveal(ctx, element, t >= switchAt && ui.screen !== "team" ? switchAt : t);
      } catch {
        // A disabled or lost graphics context must never strand a ready result.
        return finish();
      }
      if (t >= switchAt && ui.screen !== "team") ui.screen = "team";
      frame = requestAnimationFrame(draw);
    };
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

<canvas bind:this={canvas} data-element={element} width="1280" height="668" aria-hidden="true"></canvas>

<style>
  canvas { position: absolute; inset: 52px 0 0; z-index: 18; pointer-events: none; }
</style>
