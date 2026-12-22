/**
 * Stand-in for the Inventory commands in the browser preview (npm run dev). Development only:
 * nothing is saved, and it proves layout and wording, not storage.
 *
 * ?inventory=unavailable | newer_database | temporary shows that storage state,
 * ?inventory=failing makes every edit fail, ?inventory=empty starts with nothing registered.
 */
import { LIMITS, UNKNOWN, type Added, type CatalogItem, type Copy, type InventoryError, type InventoryList, type InventoryStorage, type Kind, type Progression } from "./inventory";

const mode = new URLSearchParams(location.search).get("inventory") ?? "";
const storage: InventoryStorage =
  mode === "unavailable" ? { state: "unavailable", reason: "The file is locked by another program." }
  : mode === "newer_database" ? { state: "newer_database", reason: null }
  : mode === "temporary" ? { state: "temporary", reason: null }
  : { state: "ready", reason: null };

const item = (kind: Kind, id: string, name: string, element: string, max_uncap: number, more: Partial<CatalogItem> = {}): CatalogItem =>
  ({ kind, id, name, element, max_uncap, title: null, rarity: "SSR", race: [], specialty: [], weapon_type: null, series: null, ...more });

const SAMPLE: CatalogItem[] = [
  item("character", "3040028000", "Zeta", "fire", 5, { title: "Crimson Piercing Light", race: ["Human"], specialty: ["Spear"] }),
  item("character", "3040012000", "Metera", "wind", 5, { title: "Natural-Born Archer", race: ["Erune"], specialty: ["Bow"] }),
  item("character", "3040643000", "Lyria", "any", 4, { title: "Girl in Unending Blue", race: ["Other"], specialty: ["Staff"] }),
  item("character", "3040000001", "Same name", "earth", 4, { title: "First version", race: ["Human"], specialty: ["Sabre", "Gun"] }),
  item("character", "3040000002", "Same name", "earth", 6, { title: "Second version", race: ["Human", "Draph"], specialty: ["Axe"] }),
  item("character", "3030000001", "No picture", "water", 5, { title: "Preview", rarity: "SR", race: ["Harvin"], specialty: ["Harp"] }),
  item("weapon", "1040019500", "Cosmic Sword", "light", 4, { weapon_type: "sabre" }),
  item("weapon", "1040000001", "A weapon with quite a long name to wrap", "dark", 6, { weapon_type: "katana" }),
  item("weapon", "1020000001", "Plain dagger", "fire", 3, { rarity: "R", weapon_type: "dagger" }),
  item("summon", "2040094000", "Agni", "fire", 6),
  item("summon", "2040000001", "Repeated summon", "dark", 4),
  item("summon", "2040000002", "Repeated summon", "dark", 4),
  item("summon", "2030000001", "One star summon", "wind", 1, { rarity: "SR" }),
];

let catalog: CatalogItem[] | null = null;
let revision = 1, next = 100;
type Row = Copy & { removed?: string };
const rows: Row[] = [];
const seed = (kind: Kind, item_id: string, progression: Partial<Progression>, more: Partial<Copy> = {}) =>
  rows.push({ kind, uid: next++, item_id, item_name: SAMPLE.find((i) => i.id === item_id)?.name ?? null, in_catalog: true, revision: 1, source: "manual", progression: { ...UNKNOWN, ...progression }, ...more });
if (mode !== "empty") {
  seed("character", "3040028000", { uncap: 5, level: 100 });
  seed("character", "3040012000", {});
  seed("weapon", "1040019500", { uncap: 4, level: 150, skill_level: 15, plus: 99 });
  seed("weapon", "1040019500", { uncap: 0, level: 1, skill_level: 1, plus: 0 });
  seed("weapon", "1040019500", {});
  seed("weapon", "1040009999", { uncap: 3, skill_level: "sp" }, { item_name: "Left the catalog", in_catalog: false });
  // Values an older file can hold although this item can't have them.
  seed("character", "3040643000", { uncap: 5, transcendence: "started", level: 80 }, { source: "v1" });
  seed("summon", "2040094000", { uncap: 5, transcendence: 3, level: 230 });
}

const fail = (error: InventoryError): never => { throw error; };
const wait = () => new Promise((r) => setTimeout(r, 60));
const out = ({ removed: _, ...row }: Row): Copy => ({ ...row, progression: { ...row.progression } });
const active = (kind: Kind, id: string) => rows.filter((r) => r.kind === kind && r.item_id === id && !r.removed);
const known = (p: Progression) => Object.values(p).some((v) => v !== null);

async function open() {
  await wait();
  if (storage.state === "unavailable") fail({ code: "storage_unavailable", reason: storage.reason ?? "" });
  if (storage.state === "newer_database") fail({ code: "newer_database" });
}
function writable() {
  if (mode === "failing") fail({ code: "not_saved", reason: "The disk is full." });
}
function find(kind: Kind, uid: number, seen: number): Row {
  const row = rows.find((r) => r.kind === kind && r.uid === uid);
  if (!row || row.removed || row.revision !== seen) return fail({ code: "changed", rows: row ? active(kind, row.item_id).map(out) : [] });
  return row;
}

/** The whole catalog when a local export is served, otherwise the few items above. */
export async function inventoryCatalog(): Promise<CatalogItem[]> {
  if (!catalog) {
    try { catalog = (await (await fetch("/design/inventory-catalog.json")).json()) as CatalogItem[]; } catch { catalog = SAMPLE; }
  }
  return catalog;
}

export async function inventoryList(): Promise<InventoryList> {
  await wait();
  const read = storage.state === "ready" || storage.state === "temporary";
  return { storage, revision: read ? revision : null, copies: read ? rows.filter((r) => !r.removed).map(out) : null };
}

export async function inventoryAdd(kind: Kind, itemId: string, expectedCopies: number): Promise<Added> {
  await open();
  const found = (await inventoryCatalog()).find((i) => i.kind === kind && i.id === itemId);
  if (!found) return fail({ code: "not_in_catalog" });
  const copies = active(kind, itemId);
  if (kind === "character" && copies.length) fail({ code: "already_owned" });
  if (copies.length !== expectedCopies) fail({ code: "changed", rows: copies.map(out) });
  writable();
  const last = rows.filter((r) => r.kind === kind && r.item_id === itemId && r.removed && known(r.progression)).sort((a, b) => (a.removed! < b.removed! ? 1 : -1))[0];
  const row: Row = { kind, uid: next++, item_id: itemId, item_name: found.name, in_catalog: true, revision: 1, source: "manual", progression: { ...UNKNOWN } };
  rows.push(row);
  revision++;
  return { row: out(row), previous: last ? { uid: last.uid, removed_at: last.removed!, progression: { ...last.progression } } : null };
}

export async function inventoryUpdate(kind: Kind, uid: number, seen: number, p: Progression): Promise<Copy> {
  await open();
  const row = find(kind, uid, seen);
  const found = (await inventoryCatalog()).find((i) => i.kind === kind && i.id === row.item_id);
  if (!found) return fail({ code: "not_in_catalog" });
  const bad = (n: unknown, max: number) => n !== null && (!Number.isInteger(n) || (n as number) < 0 || (n as number) > max);
  if (bad(p.uncap, Math.min(5, found.max_uncap))) fail({ code: "invalid", field: "uncap" });
  if (p.transcendence !== null && p.transcendence !== "none" && (p.uncap !== 5 || found.max_uncap < 6)) fail({ code: "invalid", field: "transcendence" });
  if (bad(p.level, LIMITS.level) || p.level === 0) fail({ code: "invalid", field: "level" });
  if (p.skill_level !== "sp" && (bad(p.skill_level, LIMITS.skill_level) || p.skill_level === 0)) fail({ code: "invalid", field: "skill_level" });
  if (bad(p.plus, LIMITS.plus)) fail({ code: "invalid", field: "plus" });
  writable();
  Object.assign(row, { progression: { ...p }, revision: row.revision + 1, source: "manual" });
  revision++;
  return out(row);
}

export async function inventoryRemove(kind: Kind, uid: number, seen: number): Promise<Copy> {
  await open();
  const row = find(kind, uid, seen);
  writable();
  row.removed = new Date().toISOString();
  row.revision++;
  revision++;
  return out(row);
}

export async function inventoryRestore(kind: Kind, uid: number): Promise<Copy> {
  await open();
  const row = rows.find((r) => r.kind === kind && r.uid === uid);
  if (!row?.removed) return fail({ code: "changed", rows: row ? [out(row)] : [] });
  if (kind === "character" && active(kind, row.item_id).length) fail({ code: "already_owned" });
  writable();
  delete row.removed;
  row.revision++;
  revision++;
  return out(row);
}
