/**
 * What the player corrected by hand, kept on this computer to improve the recognizer.
 * See docs/screenshot-import.md. Nothing waits for it, and nothing says when it fails.
 */
import { importFeedback, type Kind } from "./inventory";

export interface Correction {
  /** Checksum of the whole screenshot, which is not kept itself. */
  picture: string;
  x: number; y: number;
  item: { kind: Kind; item_id: string };
  /** What SIERO had taken it for. null when it didn't know. */
  was: { kind: Kind; item_id: string } | null;
  raw: unknown;
  context: unknown;
}

/** The length of the note in four bytes, lowest first, the note, then the cut-out. */
export function pack(note: Correction, png: Uint8Array): Uint8Array {
  const text = new TextEncoder().encode(JSON.stringify(note));
  const out = new Uint8Array(4 + text.length + png.length);
  new DataView(out.buffer).setUint32(0, text.length, true);
  out.set(text, 4);
  out.set(png, 4 + text.length);
  return out;
}

/** The cut-outs are drawn at once, because the import closes them next. */
export function keepCorrections(list: { note: Correction; cut: ImageBitmap }[]) {
  const drawn = list.flatMap(({ note, cut }) => {
    try {
      const canvas = new OffscreenCanvas(cut.width, cut.height);
      canvas.getContext("2d")!.drawImage(cut, 0, 0);
      return [{ note, canvas }];
    } catch { return []; }
  });
  (async () => {
    for (const { note, canvas } of drawn) {
      try {
        const png = await canvas.convertToBlob({ type: "image/png" });
        await importFeedback(pack(note, new Uint8Array(await png.arrayBuffer())));
      } catch { /* The import is saved either way. */ }
    }
  })();
}
