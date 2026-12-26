/**
 * What an import of screenshots knows until it is saved: the pictures, the items on them and what
 * the player said about each. Closing the window or leaving the import forgets all of it.
 */
import { importClose, importFields, importRead, type CatalogItem, type ImportError, type ImportPage, type Imported, type Kind, type Reading } from "./inventory";
import { groups, outcome, validTotal, type Entry, type Group, type Outcome, type Sighting } from "./import-plan";
import { keepCorrections } from "./import-feedback";
import { places } from "./import-overlap";
import { choices } from "./account.svelte";
import { allItems, keyOf, owned, saveImport } from "./owned.svelte";

/** "open" still needs the player. */
export type Answer = "open" | "yes" | "skipped";
export interface Found {
  id: number;
  /** That part of the picture, with the stars, level and skill level below the item. null when the window couldn't show it. */
  cut: ImageBitmap | null;
  /** Where it is on the picture, in the picture's own pixels. */
  at: { x: number; y: number; width: number };
  /** The player has to say what it is, or that it's right. Without that it is never saved. All others are selected from the start. */
  asks: "item" | "values" | "sight" | null;
  offers: CatalogItem[];
  raw: unknown;
  context: unknown;
  /** What it was matched with at first. */
  match: CatalogItem | null;
  item: CatalogItem | null;
  fields: Reading | null;
  /** The player doesn't want the values that were read. */
  bare: boolean;
  answer: Answer;
  busy: boolean;
  failed: string;
}
export interface Picture {
  id: string;
  name: string;
  state: "waiting" | "reading" | "read" | "failed";
  outcome: ImportPage["outcome"] | null;
  found: Found[];
  failed: string;
  /** Reading the same picture again can work. */
  retry: boolean;
}

/** The cell given is the item's picture only. In the game's lists its values end at 250 of 280 parts of its width. */
const WITH_VALUES = 250 / 280;
function cutOut(whole: ImageBitmap, c: { x: number; y: number; width: number; height: number }) {
  const x = Math.max(0, Math.round(c.x)), y = Math.max(0, Math.round(c.y));
  const width = Math.min(whole.width - x, Math.round(c.width)), height = Math.min(whole.height - y, Math.round(Math.max(c.height, c.width * WITH_VALUES)));
  if (width <= 0 || height <= 0) return null;
  // Not createImageBitmap(whole, x, y, …): on a picture with an EXIF rotation the web view cuts that from the unturned one.
  const canvas = new OffscreenCanvas(width, height);
  canvas.getContext("2d")?.drawImage(whole, x, y, width, height, 0, 0, width, height);
  return canvas.transferToImageBitmap();
}

export const LARGEST = 32 * 1024 * 1024;
export const imports = $state({
  pictures: [] as Picture[],
  /** What the player typed for the number of copies, by item. */
  typed: {} as Record<string, string>,
  /** Items the player says they own more of than the pictures show. */
  more: {} as Record<string, boolean>,
  /** Whether values from a screenshot replace different registered ones, by what would be replaced. */
  swaps: {} as Record<string, "take" | "keep">,
  /** A picture that was already here, by name. */
  repeated: "",
  saving: false,
  failed: "",
  done: null as { added: number; completed: number; left: number; /** New weapons that can have skills to choose. */ skills: number } | null,
});

/** The files wait outside the state: a screenshot can be large. */
const files = new Map<string, File>();
let next = 0, running = false, session = 0;

const TEXT: Record<ImportError["code"], [string, boolean]> = {
  not_available: ["This SIERO can't read screenshots.", false],
  not_a_picture: ["This isn't a picture SIERO can open. Use PNG, JPEG or WebP.", false],
  too_large: ["This picture is too large. The limit is 32 MB.", false],
  failed: ["Reading this picture failed.", true],
};
const why = (e: unknown): [string, boolean] => TEXT[(e as ImportError | null)?.code ?? "failed"] ?? TEXT.failed;
const itemOf = (kind: Kind, id: string) => allItems().find((i) => i.kind === kind && i.id === id && !i.gone) ?? null;

export async function addPictures(list: Iterable<File>) {
  const mine = session;
  imports.done = null;
  imports.repeated = "";
  for (const file of list) {
    const large = file.size > LARGEST;
    let id = `large-${next++}`;
    if (!large) {
      try {
        id = [...new Uint8Array(await crypto.subtle.digest("SHA-256", await file.arrayBuffer()))].map((b) => b.toString(16).padStart(2, "0")).join("");
      } catch { id = `unread-${next++}`; }
    }
    if (mine !== session) return;
    if (imports.pictures.some((p) => p.id === id)) { imports.repeated = file.name; continue; }
    const [text] = large ? TEXT.too_large : [""];
    imports.pictures.push({ id, name: file.name, state: large ? "failed" : "waiting", outcome: null, found: [], failed: text, retry: false });
    if (!large) files.set(id, file);
  }
  work();
}

/** One picture at a time. */
async function work() {
  if (running) return;
  running = true;
  const mine = session;
  for (let p; mine === session && (p = imports.pictures.find((x) => x.state === "waiting")); ) await read(p, mine);
  if (mine === session) running = false;
}
async function read(p: Picture, mine: number) {
  const file = files.get(p.id)!;
  p.state = "reading";
  try {
    const page = await importRead(new Uint8Array(await file.arrayBuffer()));
    if (mine !== session) return;
    const whole = await createImageBitmap(file).catch(() => null);
    const found: Found[] = [];
    for (const c of page.cells) {
      const offers = c.candidates.map((o) => itemOf(o.kind, o.item_id)).filter((i) => i !== null);
      // An item this catalog doesn't have can't be proposed as the one that was found.
      const first = c.match === "matched" && c.candidates.length ? itemOf(c.candidates[0].kind, c.candidates[0].item_id) : null;
      const cut = whole && cutOut(whole, c);
      const doubt = !!c.fields && Object.values(c.fields.states).includes("conflict");
      const asks = !first ? "item" : doubt ? "values" : !cut ? "sight" : null;
      found.push({ id: next++, cut, at: { x: c.x, y: c.y, width: c.width }, asks, offers, raw: c.raw, context: c.context, match: first, item: first, fields: first ? c.fields : null, bare: false, answer: asks ? "open" : "yes", busy: false, failed: "" });
    }
    whole?.close();
    if (mine !== session) return;
    p.found = found;
    p.outcome = page.outcome;
    p.state = "read";
    files.delete(p.id);
  } catch (e) {
    if (mine !== session) return;
    [p.failed, p.retry] = why(e);
    p.state = "failed";
  }
}
export function readAgain(p: Picture) { p.state = "waiting"; p.failed = ""; work(); }
export function dropPicture(p: Picture) {
  files.delete(p.id);
  imports.pictures = imports.pictures.filter((x) => x.id !== p.id);
}

/** The player says which item it is. What was read is checked again for that item. */
export async function choose(f: Found, item: CatalogItem) {
  if (f.busy) return;
  const mine = session;
  f.busy = true;
  f.failed = "";
  try {
    const fields = await importFields($state.snapshot(f.raw), item.id);
    if (mine !== session) return;
    f.fields = fields;
  } catch {
    if (mine !== session) return;
    f.fields = null;
    f.failed = "Its values couldn't be read.";
  }
  f.item = item;
  f.bare = false;
  f.answer = "yes";
  f.busy = false;
}

export const reading = () => imports.pictures.some((p) => p.state === "waiting" || p.state === "reading");
/** Another item was picked for one of them, and its values are still being checked. */
export const choosing = () => imports.pictures.some((p) => p.found.some((f) => f.busy));
export const unanswered = () => imports.pictures.reduce((n, p) => n + p.found.filter((f) => f.answer === "open").length, 0);

export interface Line {
  group: Group; item: CatalogItem; result: Outcome | null; wrong: boolean;
  /** Set when a registered value would be replaced by another one. It could be misread, so the player decides. */
  swap: string | null;
  /** One of them would go down. Progress is never lost in the game, so one of the two is wrong. */
  lower: boolean;
}
const ORDER = ["none", "started"];
const height = (v: unknown) => (v === "sp" ? Infinity : typeof v === "string" ? ORDER.indexOf(v) : Number(v));
/** What a line saves. Keeping the registered values leaves the whole update out: a level read may not fit the other stars. */
export const entryOf = (l: Line) => (l.swap && imports.swaps[l.swap] !== "take" ? null : l.result?.entry ?? null);
export const undecided = (plan: Line[]) => plan.filter((l) => l.swap && !imports.swaps[l.swap]);
/** One line for each confirmed item: what is saved about it, or what still has to be said. */
export function lines(): Line[] {
  const place = places(imports.pictures.filter((p) => p.found.length).map((p) => ({ id: p.id,
    cells: p.found.map((f) => ({ ...f.at, item: f.item && keyOfItem(f.item), changes: f.fields?.changes ?? {} })) })));
  const seen: Sighting[] = imports.pictures.flatMap((p) => p.found.flatMap((f, n) => {
    if (f.answer !== "yes" || !f.item) return [];
    const { list, spot } = place.get(p.id)![n];
    return [{ picture: list, spot, kind: f.item.kind, item_id: f.item.id, changes: f.bare ? {} : $state.snapshot(f.fields?.changes ?? {}) }];
  }));
  const totals = Object.fromEntries(Object.entries(imports.typed).filter(([, t]) => /^\d+$/.test(t.trim())).map(([key, t]) => [key, Number(t)]));
  return groups(seen, Object.values(owned.copies ?? {}).flat(), totals).map((group) => {
    const typed = imports.typed[group.key]?.trim() ?? "";
    // A number that can't be right is said, not quietly replaced by the one from the pictures.
    const result = outcome(group);
    return { group, item: itemOf(group.kind, group.item_id)!, result, swap: result?.replaces.length ? `${group.key} ${JSON.stringify(result.replaces)}` : null,
      lower: !!result?.replaces.some((x) => height(x.to) < height(x.from)), wrong: typed !== "" && !validTotal(totals[group.key], group.least) };
  });
}

export async function save(entries: Entry[]) {
  if (imports.saving || choosing() || !entries.length) return;
  imports.saving = true;
  imports.failed = "";
  const left = unanswered() + undecided(lines()).length;
  const { ok, failure } = await saveImport($state.snapshot(entries) as Entry[]);
  imports.saving = false;
  if (!ok) { imports.failed = failure!.text; return; }
  finish(ok, left);
}
/** Items the player picked by hand, whether SIERO didn't know them or had them wrong. */
function corrections() {
  return imports.pictures.flatMap((p) => p.found.flatMap((f) => {
    if (f.answer !== "yes" || !f.item || !f.cut || (f.match && keyOfItem(f.match) === keyOfItem(f.item))) return [];
    const id = (i: CatalogItem) => ({ kind: i.kind, item_id: i.id });
    return [{ cut: f.cut, note: $state.snapshot({ picture: p.id, x: f.at.x, y: f.at.y, item: id(f.item), was: f.match && id(f.match), raw: f.raw, context: f.context }) }];
  }));
}
function finish(saved: Imported, left: number) {
  keepCorrections(corrections());
  forget();
  imports.done = { added: saved.added.length, completed: saved.updated.length, left,
    skills: saved.added.filter((c) => c.kind === "weapon" && choices.data?.weapon_skills[c.item_id]?.some((s) => !s.optional)).length };
}

/** Forgets everything and frees the recognizer's memory. What was saved stays. */
export function forget() {
  session++;
  running = false;
  files.clear();
  for (const p of imports.pictures) for (const f of p.found) f.cut?.close();
  Object.assign(imports, { pictures: [], typed: {}, more: {}, swaps: {}, repeated: "", failed: "", done: null });
  importClose().catch(() => { /* It ends with SIERO at the latest. */ });
}

export const keyOfItem = (i: CatalogItem) => keyOf(i.kind, i.id);
