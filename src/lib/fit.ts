/**
 * Svelte actions that make art fill its frame the same way everywhere.
 */

export interface Portrait {
  /** Image width as a multiple of the frame width. */
  zoom?: number;
  /** How far to lift the image, as a fraction of its own height. */
  lift?: number;
  /** Changes when the image source does, so the fit is redone (e.g. flicking candidates). */
  key?: string;
}

function whenLoaded(img: HTMLImageElement, run: () => void) {
  if (img.complete && img.naturalWidth) run();
  else img.addEventListener("load", run, { once: true });
}

/** First non-transparent row of an image, as a fraction of its height (cached per file). */
const topCache = new Map<string, Promise<number>>();
function visibleTop(src: string): Promise<number> {
  let p = topCache.get(src);
  if (!p) {
    p = new Promise<number>((resolve) => {
      const probe = new Image();
      probe.crossOrigin = "anonymous";
      probe.onload = () => {
        try {
          const w = 40, h = Math.round((probe.naturalHeight / probe.naturalWidth) * w);
          const c = document.createElement("canvas");
          c.width = w; c.height = h;
          const g = c.getContext("2d", { willReadFrequently: true })!;
          g.drawImage(probe, 0, 0, w, h);
          const px = g.getImageData(0, 0, w, h).data;
          for (let y = 0; y < h; y++) {
            for (let x = 0; x < w; x++) if (px[(y * w + x) * 4 + 3] > 24) return resolve(Math.max(0, (y - 1) / h));
          }
          resolve(0);
        } catch {
          resolve(0.045); // art we can't read: the game's portraits usually start about this far down
        }
      };
      probe.onerror = () => resolve(0.045);
      probe.src = src;
    });
    topCache.set(src, p);
  }
  return p;
}

/**
 * Places one of the game's tall portrait crops (Npc_t / Leader_t): fill the
 * width, centre it, and sit the character's head on the frame's top edge (the
 * art carries some empty space above the head, which is skipped).
 */
export function portrait(img: HTMLImageElement, opts: Portrait = {}) {
  let o = opts;
  const apply = () =>
    whenLoaded(img, async () => {
      const source = img.currentSrc || img.src;
      const top = await visibleTop(source);
      const frame = img.parentElement;
      // Changing raids can replace the slot before its art finishes loading.
      if (!frame || source !== (img.currentSrc || img.src) || !img.naturalWidth) return;
      const W = frame.offsetWidth, w = W * (o.zoom ?? 1), h = (w * img.naturalHeight) / img.naturalWidth;
      img.style.width = `${w}px`;
      img.style.left = `${(W - w) / 2}px`;
      img.style.top = `${-h * (top + (o.lift ?? 0))}px`;
    });
  apply();
  return { update: (next: Portrait) => { o = next; apply(); } };
}

/**
 * Fits a weapon (trimmed to its blade) inside its tile at a fixed angle, so
 * every weapon sits centred with the same margins. `blob` weapons (fists and
 * other non-blades) are simply contained.
 */
export function blade(img: HTMLImageElement, opts: { angle?: number; blob?: boolean; inset?: number } = {}) {
  whenLoaded(img, () => {
    const box = img.parentElement;
    if (!box) return;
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
