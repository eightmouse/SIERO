/**
 * Svelte actions that make art fill its frame the same way everywhere.
 */

export interface Portrait {
  /** Image width as a multiple of the frame width. */
  zoom?: number;
  /** How far to lift the image, as a fraction of its own height. */
  lift?: number;
}

function whenLoaded(img: HTMLImageElement, run: () => void) {
  if (img.complete && img.naturalWidth) run();
  else img.addEventListener("load", run, { once: true });
}

/**
 * Places one of the game's tall portrait crops (Npc_t / Leader_t). Those are
 * already framed the way the game frames characters, so every portrait uses
 * the same rule: fill the width, centre it, anchor to the top.
 */
export function portrait(img: HTMLImageElement, opts: Portrait = {}) {
  const apply = (o: Portrait) =>
    whenLoaded(img, () => {
      const frame = img.parentElement!;
      const W = frame.offsetWidth, w = W * (o.zoom ?? 1), h = (w * img.naturalHeight) / img.naturalWidth;
      img.style.width = `${w}px`;
      img.style.left = `${(W - w) / 2}px`;
      img.style.top = `${-h * (o.lift ?? 0)}px`;
    });
  apply(opts);
  return { update: apply };
}

/**
 * Fits a weapon (trimmed to its blade) inside its tile at a fixed angle, so
 * every weapon sits centred with the same margins. `blob` weapons (fists and
 * other non-blades) are simply contained.
 */
export function blade(img: HTMLImageElement, opts: { angle?: number; blob?: boolean; inset?: number } = {}) {
  whenLoaded(img, () => {
    const box = img.parentElement!;
    // `inset` is the tile's slant: that much of each side is cut off, so it doesn't count as room.
    const W = box.offsetWidth - 2 * (opts.inset ?? 0), H = box.offsetHeight, w = img.naturalWidth, h = img.naturalHeight;
    if (opts.blob) {
      const k = Math.min((W * 0.62) / w, (H * 0.76) / h);
      img.style.width = `${w * k}px`;
      img.style.transform = "translate(-50%,-50%)";
      return;
    }
    const a = Math.atan2(h, w), t = ((opts.angle ?? 18) * Math.PI) / 180, D = Math.hypot(w, h);
    // Same breathing room everywhere: the blade spans at most 78% of the width and 72% of the height.
    const k = Math.min((W * 0.78) / (D * Math.cos(t)), (H * 0.72) / (D * Math.sin(t)));
    img.style.width = `${w * k}px`;
    img.style.transform = `translate(-50%,-50%) rotate(${((t - a) * 180) / Math.PI}deg)`;
  });
}
