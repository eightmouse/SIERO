/**
 * Svelte actions that make art fill its frame the same way everywhere.
 */

export interface FaceCrop {
  /** Face position as a fraction of the image width and height. */
  fx: number;
  fy: number;
  /** Image width as a multiple of the frame width (higher = closer). */
  z: number;
  /** Where the face should land, as a fraction of the frame height. */
  ay?: number;
}

function whenLoaded(img: HTMLImageElement, run: () => void) {
  if (img.complete && img.naturalWidth) run();
  else img.addEventListener("load", run, { once: true });
}

/** Crops full-body art around the face. */
export function face(img: HTMLImageElement, opts: FaceCrop) {
  const apply = (o: FaceCrop) =>
    whenLoaded(img, () => {
      const frame = img.parentElement!;
      const W = frame.offsetWidth, H = frame.offsetHeight;
      const w = W * o.z, h = (w * img.naturalHeight) / img.naturalWidth;
      img.style.width = `${w}px`;
      img.style.left = `${W * 0.5 - w * o.fx}px`;
      img.style.top = `${H * (o.ay ?? 0.3) - h * o.fy}px`;
    });
  apply(opts);
  return { update: apply };
}

/**
 * Fits a weapon (trimmed to its blade) inside its tile at a fixed angle, so
 * every weapon sits centred with the same margins. `blob` weapons (fists and
 * other non-blades) are simply contained.
 */
export function blade(img: HTMLImageElement, opts: { angle?: number; blob?: boolean } = {}) {
  whenLoaded(img, () => {
    const box = img.parentElement!;
    const W = box.offsetWidth, H = box.offsetHeight, w = img.naturalWidth, h = img.naturalHeight;
    if (opts.blob) {
      const k = Math.min((W * 0.5) / w, (H * 0.82) / h);
      img.style.width = `${w * k}px`;
      img.style.transform = "translate(-50%,-50%)";
      return;
    }
    const a = Math.atan2(h, w), t = ((opts.angle ?? 18) * Math.PI) / 180, D = Math.hypot(w, h);
    const k = Math.min((W * 0.8) / (D * Math.cos(t)), (H * 0.74) / (D * Math.sin(t)));
    img.style.width = `${w * k}px`;
    img.style.transform = `translate(-50%,-50%) rotate(${((t - a) * 180) / Math.PI}deg)`;
  });
}
