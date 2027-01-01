/**
 * Stand-in for the Inventory commands in the browser preview (npm run dev). Development only:
 * nothing is saved, and it proves layout and wording, not storage.
 *
 * ?inventory=unavailable | newer_database | temporary shows that storage state,
 * ?inventory=failing makes every edit fail, ?inventory=empty starts with nothing registered.
 * ?import=list,too_small answers the pictures of an import in that order, with the made-up answers in
 * scripts/import-examples.json. "failed" and "not_a_picture" fail. ?import=none is a build without the recognizer.
 */
import { UNKNOWN, type Added, type CatalogItem, type Copy, type Field, type InventoryError, type InventoryList, type InventoryStorage, type Kind, type Progression, type AccountAnswers, type Imported, type ImportError, type ImportPage, type Reading, type TakenOver, type WeaponSkillLevelTarget } from "./inventory";
import examples from "../../scripts/import-examples.json";
import type { Entry } from "./import-plan";
import { nothingSaid, type AccountRecord } from "./account-record";

const mode = new URLSearchParams(location.search).get("inventory") ?? "";
const storage: InventoryStorage =
  mode === "unavailable" ? { state: "unavailable", reason: "The file is locked by another program." }
  : mode === "newer_database" ? { state: "newer_database", reason: null }
  : mode === "temporary" ? { state: "temporary", reason: null }
  : { state: "ready", reason: null };

const item = (kind: Kind, id: string, name: string, element: string, max_uncap: number, more: Partial<CatalogItem> = {}): CatalogItem =>
  ({ kind, id, name, element, max_uncap, title: null, rarity: "SSR", race: [], specialty: [], weapon_type: null, series: null, modifiers: kind === "weapon" ? { has: [], can_have: [], complete: false } : null, ...more });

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
type Row = Omit<Copy, "skill_level_policy"> & { removed?: string };
const rows: Row[] = [];
const seed = (kind: Kind, item_id: string, progression: Partial<Progression>, more: Partial<Copy> = {}) =>
  rows.push({ kind, uid: String(next++), item_id, item_name: SAMPLE.find((i) => i.id === item_id)?.name ?? null, in_catalog: true, revision: "1", source: "manual", unverified: [], progression: { ...UNKNOWN, ...progression }, ...more });
if (mode !== "empty") {
  seed("character", "3040028000", { uncap: 5, level: 100 });
  seed("character", "3040050000", { uncap: 4 }, { source: "v1", unverified: ["uncap"] });
  seed("character", "3040012000", {});
  seed("weapon", "1040019500", { uncap: 4, level: 150, skill_level: 15, plus: 99 });
  seed("weapon", "1040019500", { uncap: 3, skill_level: 10 }, { source: "v1", unverified: ["uncap", "skill_level"] });
  seed("weapon", "1040019500", {});
  seed("weapon", "1040009999", { uncap: 3, skill_level: "sp" }, { item_name: "Left the catalog", in_catalog: false });
  // Values an older file can hold although this item can't have them.
  seed("character", "3040643000", { uncap: 5, transcendence: "started", level: 80 }, { source: "v1", unverified: ["uncap", "transcendence", "level"] });
  seed("summon", "2040094000", { uncap: 5, transcendence: 3, level: 230 });
  seed("summon", "2040094000", { uncap: 5, transcendence: "started" }, { source: "v1", unverified: ["uncap", "transcendence"] });
  // An older uid beyond what a number holds exactly.
  seed("summon", "2040094000", {}, { uid: "9007199254740993" });
}

const fail = (error: InventoryError): never => { throw error; };
const wait = () => new Promise((r) => setTimeout(r, 60));
const out = ({ removed: _, ...row }: Row): Copy => ({
  ...row,
  unverified: [...row.unverified],
  progression: { ...row.progression },
  skill_level_policy: row.kind === "weapon" ? { kind: "unknown", reason: "item_not_reviewed" } : null,
});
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
function find(kind: Kind, uid: string, seen: string): Row {
  const row = rows.find((r) => r.kind === kind && r.uid === uid);
  if (!row || row.removed || row.revision !== seen) return fail({ code: "changed", rows: row ? active(kind, row.item_id).map(out) : [] });
  return row;
}

const bump = (row: Row) => { row.revision = String(BigInt(row.revision) + 1n); };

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
  return { storage, revision: read ? String(revision) : null, copies: read ? rows.filter((r) => !r.removed).map(out) : null };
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
  const row: Row = { kind, uid: String(next++), item_id: itemId, item_name: found.name, in_catalog: true, revision: "1", source: "manual", unverified: [], progression: { ...UNKNOWN } };
  rows.push(row);
  revision++;
  return { row: out(row), previous: last ? { uid: last.uid, removed_at: last.removed!, progression: { ...last.progression }, unverified: [...last.unverified] } : null };
}

export async function inventoryUpdate(kind: Kind, uid: string, seen: string, confirmed: Partial<Progression>): Promise<Copy> {
  await open();
  const row = find(kind, uid, seen);
  const p: Progression = { ...row.progression, ...confirmed };
  const found = (await inventoryCatalog()).find((i) => i.kind === kind && i.id === row.item_id);
  if (!found) return fail({ code: "not_in_catalog" });
  validateProgression(p, found);
  writable();
  // A level belongs to the uncap it was recorded at.
  const moved = p.uncap !== row.progression.uncap || p.transcendence !== row.progression.transcendence;
  const stale = moved ? (["level", "skill_level"] as Field[]).filter((field) => p[field] !== null) : [];
  row.unverified = [...new Set([...row.unverified, ...stale])].filter((field) => !(field in confirmed));
  row.progression = p;
  bump(row);
  revision++;
  return out(row);
}

function validateProgression(p: Progression, item: CatalogItem) {
  const bad = (n: unknown, max: number) => n !== null && (!Number.isInteger(n) || (n as number) < 0 || (n as number) > max);
  if (bad(p.uncap, Math.min(5, item.max_uncap))) fail({ code: "invalid", field: "uncap" });
  if (p.transcendence !== null && p.transcendence !== "none" && (p.uncap !== 5 || item.max_uncap < 6)) fail({ code: "invalid", field: "transcendence" });
}

export async function inventoryUpdateWeaponSkillLevels(itemId: string, targets: WeaponSkillLevelTarget[], skillLevel: Progression["skill_level"]): Promise<Copy[]> {
  await open();
  if (!targets.length || new Set(targets.map(({ uid }) => uid)).size !== targets.length) {
    return fail({ code: "invalid", field: "targets" });
  }
  if (typeof skillLevel === "number" && (!Number.isInteger(skillLevel) || skillLevel < 1 || skillLevel > 50)) {
    return fail({ code: "invalid", field: "skill_level" });
  }
  const item = (await inventoryCatalog()).find((i) => i.kind === "weapon" && i.id === itemId);
  if (!item) return fail({ code: "not_in_catalog" });
  const selected = targets.map(({ uid, revision }) => {
    const row = find("weapon", uid, revision);
    if (row.item_id !== itemId) return fail({ code: "invalid", field: "targets" });
    validateProgression({ ...row.progression, skill_level: skillLevel }, item);
    return row;
  });
  writable();
  for (const row of selected) {
    row.progression.skill_level = skillLevel;
    row.unverified = row.unverified.filter((field) => field !== "skill_level");
    bump(row);
  }
  revision++;
  return selected.map(out);
}

export async function inventoryRemove(kind: Kind, uid: string, seen: string): Promise<Copy> {
  await open();
  const row = find(kind, uid, seen);
  writable();
  row.removed = new Date().toISOString();
  bump(row);
  revision++;
  return out(row);
}

export async function inventoryRestore(kind: Kind, uid: string): Promise<Copy> {
  await open();
  const row = rows.find((r) => r.kind === kind && r.uid === uid);
  if (!row?.removed) return fail({ code: "changed", rows: row ? [out(row)] : [] });
  if (kind === "character" && active(kind, row.item_id).length) fail({ code: "already_owned" });
  writable();
  delete row.removed;
  bump(row);
  revision++;
  return out(row);
}

// ---- importing screenshots ----

const answersFor = new URLSearchParams(location.search).get("import") ?? "list,levels_incomplete,only_review,no_items";
const order = answersFor.split(",");
let picture = 0;
const pages = examples as unknown as Record<string, ImportPage> & { fields_after_picking: Reading };
export const importAvailable = async () => answersFor !== "none";
export async function importRead(_: Uint8Array): Promise<ImportPage> {
  await new Promise((r) => setTimeout(r, 700));
  const name = order[picture++ % order.length];
  if (!pages[name]) throw { code: name } as ImportError;
  return structuredClone(pages[name]);
}
export async function importFields(): Promise<Reading> { await wait(); return structuredClone(pages.fields_after_picking); }
export async function importClose() {}
export async function importFeedback() { return true; }
export async function inventoryImport(entries: Entry[]): Promise<Imported> {
  await open();
  for (const e of entries) {
    const now = active(e.kind, e.item_id);
    if (now.length !== e.expected_copies || e.update.some((u) => !now.some((r) => r.uid === u.uid && r.revision === u.revision))) fail({ code: "changed", rows: now.map(out) });
  }
  writable();
  const names = new Map((await inventoryCatalog()).map((i) => [`${i.kind}:${i.id}`, i.name]));
  const added = entries.flatMap((e) => e.add.map((values): Row => ({ kind: e.kind, uid: String(next++), item_id: e.item_id, item_name: names.get(`${e.kind}:${e.item_id}`) ?? null,
    in_catalog: true, revision: "1", source: "import", unverified: [], progression: { ...UNKNOWN, ...values } })));
  rows.push(...added);
  const updated = entries.flatMap((e) => e.update.map((u) => {
    const row = find(e.kind, u.uid, u.revision);
    row.progression = { ...row.progression, ...u.changes };
    row.unverified = row.unverified.filter((field) => !(field in u.changes));
    bump(row);
    return row;
  }));
  revision++;
  return { added: added.map(out), updated: updated.map(out) };
}

// ---- the account answers ----

let answers: AccountAnswers = { origin: storage.state === "temporary" ? "set" : "empty", record: nothingSaid() };
const given = (): AccountAnswers => JSON.parse(JSON.stringify(answers));
/** Like the file: nothing can be said before the old answers were taken over. */
async function say(change: (r: AccountRecord) => void) {
  await open();
  if (answers.origin === "empty") fail({ code: "account_not_taken_over" });
  writable();
  change(answers.record);
  return given();
}
export async function accountRead() { await open(); return given(); }
export async function accountTakeOver(record: AccountRecord | null): Promise<TakenOver> {
  await open();
  writable();
  const taken = answers.origin === "empty";
  if (taken) answers = { origin: "set", record: { ...nothingSaid(), ...record } };
  return { account: given(), taken, left_out: [] };
}
export const accountSetUnlocks = (kind: "class" | "skill", ids: string[], unlocked: boolean | null) => say((r) => {
  const which = kind === "class" ? "classes" : "skills", rest = (l: string[]) => l.filter((x) => !ids.includes(x));
  r[which] = [...rest(r[which]), ...(unlocked === true ? ids : [])].sort();
  r.locked[which] = [...rest(r.locked[which]), ...(unlocked === false ? ids : [])].sort();
});
export const accountSetSubAuraSlots = (open: boolean | null) => say((r) => { r.sub_aura_slots = open; });
export const accountSetWeaponSkill = (uid: string, slot: string, skill: string | null) => say((r) => {
  const row = rows.find((c) => c.kind === "weapon" && c.uid === uid && !c.removed);
  if (!row) return fail({ code: "changed", rows: [] });
  const w = r.weapon_skills.find((x) => x.uid === uid) ?? { uid, item_id: row.item_id, skills: {} as Record<string, string> };
  if (skill) w.skills[slot] = skill; else delete w.skills[slot];
  r.weapon_skills = [...r.weapon_skills.filter((x) => x !== w), ...(Object.keys(w.skills).length ? [w] : [])];
});
