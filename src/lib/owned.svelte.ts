/** What the interface knows of the player's Inventory: the catalog, the registered copies and the edits. */
import { untrack } from "svelte";
import { inventoryAdd, inventoryCatalog, inventoryImport, inventoryList, inventoryRemove, inventoryRestore, inventoryUpdate, inventoryUpdateWeaponSkillLevels,
  type Added, type CatalogItem, type Copy, type InventoryError, type Field, type Imported, type InventoryStorage, type Kind, type Previous, type Progression, type WeaponSkillLevelTarget } from "./inventory";
import type { Entry } from "./import-plan";
import { readAccount, weaponRemoved } from "./account.svelte";

/** `gone` marks an item that is registered but no longer in the game data. */
export interface Item extends CatalogItem { gone?: boolean }
export interface Removal { copy: Copy; name: string }

export const owned = $state({
  loading: false,
  ready: false,
  /** The game catalog itself could not be read. */
  failed: false,
  storage: null as InventoryStorage | null,
  /** Copies by item, oldest first. null when the storage cannot be read: not the same as owning nothing. */
  copies: null as Record<string, Copy[]> | null,
  /** Goes up with every saved change, so that a team can tell that it was built before one. */
  edits: 0,
  /** Removals that can still be undone, latest last. */
  removed: [] as Removal[],
});
/** Set once per session. Raw: thousands of plain rows need no deep tracking. */
let items = $state.raw<Item[]>([]);
export const allItems = () => items;

export const keyOf = (kind: Kind, id: string) => `${kind}:${id}`;
export const copiesOf = (item: { kind: Kind; id: string }): Copy[] => owned.copies?.[keyOf(item.kind, item.id)] ?? [];
/**
 * How many of these pieces are registered. A piece used twice needs two copies. null while the
 * Inventory can't be read: that says nothing about what the player has.
 */
export function registered(pieces: { kind: Kind; id: string }[]): { have: number; total: number } | null {
  if (!owned.ready || !owned.copies) return null;
  const used: Record<string, number> = {};
  for (const p of pieces) used[keyOf(p.kind, p.id)] = (used[keyOf(p.kind, p.id)] ?? 0) + 1;
  const have = Object.entries(used).reduce((sum, [key, n]) => sum + Math.min(n, owned.copies![key]?.length ?? 0), 0);
  return { have, total: pieces.length };
}
/** Edits are possible: the storage is open, for keeps or for this session only. */
export const canEdit = () => owned.storage?.state === "ready" || owned.storage?.state === "temporary";

/** A uid can be too large for a number. */
const byAge = (a: Copy, b: Copy) => { const x = BigInt(a.uid), y = BigInt(b.uid); return x < y ? -1 : x > y ? 1 : 0; };

function put(kind: Kind, id: string, rows: Copy[]) {
  if (!owned.copies) return;
  owned.edits++;
  const key = keyOf(kind, id);
  if (rows.length) owned.copies[key] = [...rows].sort(byAge);
  else delete owned.copies[key];
}
const putRow = (row: Copy) => put(row.kind, row.item_id, [...copiesOf({ kind: row.kind, id: row.item_id }).filter((c) => c.uid !== row.uid), row]);

let loading: Promise<void> | null = null;
/** Whoever asks during a load waits for that same one. */
export const loadInventory = () => (loading ??= readInventory().finally(() => (loading = null)));
async function readInventory() {
  // Untracked: an effect that loads must not run again because the load failed.
  if (untrack(() => owned.ready)) return;
  owned.loading = true;
  owned.failed = false;
  try {
    const [found, list] = await Promise.all([inventoryCatalog(), inventoryList()]);
    const grouped: Record<string, Copy[]> = {};
    for (const copy of list.copies ?? []) (grouped[keyOf(copy.kind, copy.item_id)] ??= []).push(copy);
    for (const rows of Object.values(grouped)) rows.sort(byAge);
    // A copy outlives the catalog entry it was registered from. Keep it reachable.
    const gone: Item[] = Object.values(grouped).filter((rows) => !rows[0].in_catalog).map(([c]) => ({ kind: c.kind, id: c.item_id, name: c.item_name ?? "Unknown item",
      title: null, rarity: "SSR", element: "", max_uncap: 0, race: [], specialty: [], weapon_type: null, series: null, modifiers: null, gone: true }));
    items = [...gone, ...found];
    owned.copies = list.copies && grouped;
    owned.storage = list.storage;
    // Before anything can be added: a new copy could get the uid of one the old answers are about.
    await readAccount(list.storage);
    owned.ready = true;
  } catch (e) {
    const error = asError(e);
    // The browser preview without a stand-in, or a storage that failed to report itself.
    if (error?.code === "storage_unavailable") owned.storage = { state: "unavailable", reason: error.reason };
    owned.failed = true;
  } finally {
    owned.loading = false;
  }
}

const asError = (e: unknown): InventoryError | null => (e && typeof e === "object" && "code" in e ? (e as InventoryError) : null);
const FIELD: Record<string, string> = { uncap: "uncap", transcendence: "transcendence", level: "level", skill_level: "skill level", plus: "plus marks" };
/** Reasons come from the storage; make sure they end like a sentence. */
const sentence = (s: string) => (s && !/[.!?]$/.test(s) ? `${s}.` : s);

/** A failure in the player's words. `retry` says whether trying the same thing again makes sense. */
export interface Failure { text: string; retry: boolean; field?: string }
function failure(e: unknown, item: { kind: Kind; id: string }): Failure {
  const error = asError(e);
  switch (error?.code) {
    case "changed":
      put(item.kind, item.id, error.rows);
      return { text: "This changed somewhere else, for example in another SIERO window. Showing what is saved now.", retry: false };
    case "invalid": return { text: `That ${FIELD[error.field] ?? "value"} isn't possible for this item. Nothing was saved.`, retry: false, field: error.field };
    case "not_saved": return { text: `Not saved. ${sentence(error.reason)} Nothing was changed.`, retry: true };
    case "already_owned": return { text: "This character is already in your Inventory.", retry: false };
    case "not_in_catalog": return { text: "This item isn't in the current game data, so it can't be edited.", retry: false };
    case "not_registerable": return { text: "This item can't be registered.", retry: false };
    case "storage_unavailable": owned.storage = { state: "unavailable", reason: error.reason }; owned.copies = null; return { text: "Your Inventory can't be opened. Nothing was changed.", retry: false };
    case "newer_database": owned.storage = { state: "newer_database", reason: null }; owned.copies = null; return { text: "Your Inventory needs a newer SIERO. Nothing was changed.", retry: false };
    default: return { text: "Something went wrong and the edit was not confirmed. Restart SIERO to see what is saved.", retry: false };
  }
}

type Result<T> = { ok: T; failure?: undefined } | { ok?: undefined; failure: Failure };
async function run<T>(item: { kind: Kind; id: string }, work: () => Promise<T>): Promise<Result<T>> {
  try { return { ok: await work() }; } catch (e) { return { failure: failure(e, item) }; }
}

/** Registers one copy with everything unknown. `previous` is only an offer. */
export const addCopy = (item: Item): Promise<Result<{ row: Copy; previous: Previous | null }>> => run(item, async () => {
  const added = await inventoryAdd(item.kind, item.id, copiesOf(item).length);
  putRow(added.row);
  // A character is owned once, so its earlier removal has nothing left to undo.
  if (item.kind === "character") owned.removed = owned.removed.filter((r) => r.copy.kind !== "character" || r.copy.item_id !== item.id);
  return added;
});

/** Confirms only the fields given. The others stay as they are stored. */
export const saveCopy = (item: Item, copy: Copy, confirmed: Partial<Progression>): Promise<Result<Copy>> => run(item, async () => {
  const row = await inventoryUpdate(copy.kind, copy.uid, copy.revision, confirmed);
  putRow(row);
  return row;
});

/** Apply all returned rows together, producing one local Inventory change. */
export const saveWeaponSkillLevels = (item: Item, targets: WeaponSkillLevelTarget[], level: Progression["skill_level"]): Promise<Result<Copy[]>> =>
  run(item, async () => {
    const rows = await inventoryUpdateWeaponSkillLevels(item.id, targets, level);
    const updated = new Map(rows.map((row) => [row.uid, row]));
    put(item.kind, item.id, copiesOf(item).map((copy) => updated.get(copy.uid) ?? copy));
    return rows;
  });

export const removeCopy = (item: Item, copy: Copy): Promise<Result<Copy>> => run(item, async () => {
  const row = await inventoryRemove(copy.kind, copy.uid, copy.revision);
  put(item.kind, item.id, copiesOf(item).filter((c) => c.uid !== copy.uid));
  if (copy.kind === "weapon") weaponRemoved(copy.uid, true);
  owned.removed.push({ copy: row, name: item.name });
  return row;
});

/** Saves a confirmed import, all or nothing. If the Inventory changed meanwhile, it is read again first. */
export async function saveImport(entries: Entry[]): Promise<Result<Imported>> {
  try {
    const saved = await inventoryImport(entries);
    const rows = new Map<string, Copy[]>();
    for (const row of [...saved.added, ...saved.updated]) rows.set(keyOf(row.kind, row.item_id), [...(rows.get(keyOf(row.kind, row.item_id)) ?? []), row]);
    for (const [row, ...rest] of rows.values()) {
      const mine = [row, ...rest];
      put(row.kind, row.item_id, [...copiesOf({ kind: row.kind, id: row.item_id }).filter((c) => !mine.some((m) => m.uid === c.uid)), ...mine]);
    }
    return { ok: saved };
  } catch (e) {
    if (asError(e)?.code !== "changed") return { failure: failure(e, entries[0] && { kind: entries[0].kind, id: entries[0].item_id }) };
    try {
      const { copies } = await inventoryList();
      const grouped: Record<string, Copy[]> = {};
      for (const copy of copies ?? []) (grouped[keyOf(copy.kind, copy.item_id)] ??= []).push(copy);
      for (const list of Object.values(grouped)) list.sort(byAge);
      if (copies) { owned.copies = grouped; owned.edits++; }
    } catch { /* The next try is refused again. */ }
    return { failure: { text: "Your Inventory changed meanwhile, so nothing was saved. The list is up to date again: check it and save.", retry: true } };
  }
}

/** Undoes the latest removal: the same copy with the same values. */
export async function undoRemoval(): Promise<Result<Copy>> {
  const last = owned.removed[owned.removed.length - 1];
  const result = await run({ kind: last.copy.kind, id: last.copy.item_id }, async () => {
    const row = await inventoryRestore(last.copy.kind, last.copy.uid);
    putRow(row);
    if (row.kind === "weapon") weaponRemoved(row.uid, false);
    return row;
  });
  // Kept when it can be tried again.
  if (!result.failure?.retry) owned.removed = owned.removed.filter((r) => r.copy.uid !== last.copy.uid || r.copy.kind !== last.copy.kind);
  return result;
}

export const storageText = (s: InventoryStorage | null): string =>
  s?.state === "newer_database" ? "Your Inventory was last opened by a newer SIERO. Update SIERO to use it. The file was left as it is."
  : s?.state === "temporary" ? "Test session: what you register here is gone when SIERO closes."
  : s?.state === "unavailable" ? `Your Inventory can't be opened. ${sentence(s.reason ?? "")} The file was left as it is.`
  : "";

/**
 * The values this item can really have. A file from an older version can hold more stars than
 * the item reaches, or a transcendence it doesn't have: those can't be saved and become unknown.
 */
export function possible(item: Item, p: Progression): Progression {
  const uncap = p.uncap !== null && p.uncap > Math.min(5, item.max_uncap) ? null : p.uncap;
  const started = p.transcendence !== null && p.transcendence !== "none";
  return { ...p, uncap, transcendence: started && (item.max_uncap < 6 || uncap !== 5) ? null : p.transcendence };
}

/** The most this item can reach, in words. A fact about the game, never about a copy. */
export const highest = (item: Item): string => (item.max_uncap >= 6 ? "5★ and transcendence" : `${item.max_uncap}★`);

/** A copy's own state in words. One the player said nothing about names no stars. */
export function state(item: Item, { uncap, transcendence: t }: Pick<Progression, "uncap" | "transcendence">): string {
  if (uncap === null) return item.gone ? "" : "Not specified";
  if (uncap < 5 || (item.max_uncap < 6 && !item.gone)) return `${uncap}★`;
  if (t === null) return item.gone ? "5★" : "5★, transcendence not known";
  return t === "none" ? "5★, not transcended" : t === "started" ? "Transcended, stage not known" : `Transcendence stage ${t}`;
}

/** Stored values this screen doesn't ask for, in words. `open` marks ones nobody confirmed for the copy as it is now. */
export function also(copy: Copy, includeSkillLevel = true): { text: string; open: boolean } | null {
  const { uncap, transcendence, level, skill_level, plus } = copy.progression;
  const parts: [Field, string][] = [["level", level === null ? "" : `Lvl ${level}`], ["skill_level", !includeSkillLevel || skill_level === null ? "" : `Skill ${skill_level === "sp" ? "SP" : skill_level}`], ["plus", plus === null ? "" : `+${plus}`]];
  // A character's uncap isn't asked for either.
  if (copy.kind === "character") parts.unshift(["uncap", uncap === null ? "" : `${uncap}★`], ["transcendence", transcendence === null || transcendence === "none" ? "" : transcendence === "started" ? "Transcended" : `Transcendence stage ${transcendence}`]);
  const there = parts.filter(([, text]) => text);
  return there.length ? { text: there.map(([, text]) => text).join(" · "), open: there.some(([field]) => copy.unverified.includes(field)) } : null;
}

/** The state a copy removed earlier had, to offer for the one just registered. Characters have none to offer. */
export function offerOf(item: Item, { row, previous }: Added): { uid: string; previous: Previous } | null {
  if (!previous || item.kind === "character") return null;
  const progression = possible(item, previous.progression);
  return progression.uncap === null ? null : { uid: row.uid, previous: { ...previous, progression } };
}
