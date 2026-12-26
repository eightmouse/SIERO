/**
 * Turns confirmed items from screenshots into copies to add or complete.
 * The rules are in docs/screenshot-import.md. Nothing here is saved or guessed.
 */
import type { Copy, Field, Kind, Progression } from "./inventory";

export type Changes = Partial<Progression>;

/** One item the player confirmed on one picture. */
export interface Sighting {
  /** The picture it is on. Pictures that continue each other count as one, see import-overlap.ts. */
  picture: string;
  /** Its place there. Two sightings with the same one are the same copy. */
  spot?: string;
  kind: Kind;
  item_id: string;
  /** What was read and confirmed for it. Empty when nothing was. */
  changes: Changes;
}

export interface Entry {
  kind: Kind;
  item_id: string;
  expected_copies: number;
  add: Changes[];
  update: { uid: string; revision: string; changes: Changes }[];
}

/** One item, with everything the screen needs to ask or say about it. */
export interface Group {
  key: string;
  kind: Kind;
  item_id: string;
  sightings: Sighting[];
  /** Active copies of the item now. */
  registered: Copy[];
  /** How many pictures show it that don't continue each other. For saying why the number is asked. */
  pictures: number;
  /** The fewest copies the player can own: what is registered, or what one picture shows. */
  least: number;
  /** Copies owned in total. null: the pictures can't tell, so the player has to enter it. */
  total: number | null;
}

/** What to save for a group, and the registered values it would replace with others. */
export interface Outcome {
  /** null when there is nothing to save. */
  entry: Entry | null;
  replaces: { field: Field; from: Progression[Field]; to: Progression[Field] }[];
}

export const keyOf = (kind: Kind, item_id: string) => `${kind}:${item_id}`;

const FIELDS: Field[] = ["uncap", "transcendence", "level", "skill_level", "plus"];

/** One sighting for each copy. What one picture couldn't show of it, the other may. */
function once(sightings: Sighting[]): Sighting[] {
  const out: Sighting[] = [], at = new Map<string, number>();
  for (const s of sightings) {
    const key = s.spot && `${keyOf(s.kind, s.item_id)} ${s.spot}`;
    const known = key ? at.get(key) : undefined;
    if (known !== undefined) { out[known] = { ...out[known], changes: { ...s.changes, ...out[known].changes } }; continue; }
    if (key) at.set(key, out.length);
    out.push(s);
  }
  return out;
}

/** What the game's list shows never contradicts a registered stage from 1 to 4: it only shows that a transcendence is under way. */
const agrees = (seen: unknown, now: unknown, f: Field) => seen === now || (f === "transcendence" && seen === "started" && typeof now === "number" && now < 5);
const read = (s: Sighting) => FIELDS.filter((f) => s.changes[f] !== undefined && s.changes[f] !== null);
/** Whether the item seen can be this copy. A value nobody registered or confirmed contradicts nothing. */
const canBe = (s: Sighting, c: Copy) => read(s).every((f) => c.progression[f] === null || c.unverified.includes(f) || agrees(s.changes[f], c.progression[f], f));
/** Whether everything read on the item is registered for this copy. */
const isSame = (s: Sighting, c: Copy) => read(s).length > 0 && read(s).every((f) => agrees(s.changes[f], c.progression[f], f));

/** The items left over when each copy takes one of its own. null: they can't all have one. */
function leftOver(seen: Sighting[], copies: Copy[], fits: (s: Sighting, c: Copy) => boolean): Sighting[] | null {
  // Most values first, so that what is left over never claims more than was read.
  const order = [...seen].sort((a, b) => read(b).length - read(a).length);
  const owner = new Map<Sighting, Copy>();
  const take = (c: Copy, tried: Set<Sighting>): boolean => order.some((s) => {
    if (tried.has(s) || !fits(s, c)) return false;
    tried.add(s);
    const other = owner.get(s);
    if (other && !take(other, tried)) return false;
    owner.set(s, c);
    return true;
  });
  return copies.every((c) => take(c, new Set())) ? seen.filter((s) => !owner.has(s)) : null;
}

/** The confirmed items, one group each, in the order they were first seen. `totals` are the player's answers by key. */
export function groups(sightings: Sighting[], copies: Copy[], totals: Record<string, number> = {}): Group[] {
  const found = new Map<string, Sighting[]>();
  for (const s of once(sightings)) {
    const key = keyOf(s.kind, s.item_id);
    const list = found.get(key);
    if (list) list.push(s);
    else found.set(key, [s]);
  }
  return [...found].map(([key, seen]) => {
    const { kind, item_id } = seen[0];
    const registered = copies.filter((c) => c.kind === kind && c.item_id === item_id);
    const perPicture = new Map<string, number>();
    for (const s of seen) perPicture.set(s.picture, (perPicture.get(s.picture) ?? 0) + 1);
    const most = Math.max(...perPicture.values());
    const least = kind === "character" ? 1 : Math.max(registered.length, most);
    let total: number | null = null;
    if (kind === "character") total = 1;
    else if (validTotal(totals[key], least)) total = totals[key];
    // One list shows every copy once. The registered ones can be among them, so this never counts too many. If they
    // can't all be, a copy is missing on the list or its values are wrong, and the player has to say.
    else if (perPicture.size === 1 && (most <= registered.length || leftOver(seen, registered, canBe))) total = least;
    // Even if every item on every list were its own copy, all of them are registered.
    else if (seen.length <= registered.length) total = least;
    return { key, kind, item_id, sightings: seen, registered, pictures: perPicture.size, least, total };
  });
}

/** Whether the player can own this many. Copies are only ever added here. */
export function validTotal(total: number | null | undefined, least: number): total is number {
  return typeof total === "number" && Number.isInteger(total) && total >= least && total <= 999;
}

/** The fields every sighting agrees on. */
function shared(seen: Sighting[]): Changes {
  const out: Record<string, unknown> = {};
  for (const f of FIELDS) {
    const value = seen[0].changes[f];
    if (value !== undefined && value !== null && seen.every((s) => s.changes[f] === value)) out[f] = value;
  }
  // A stage is only known together with the 5 stars it stands on.
  if (out.uncap !== 5) delete out.transcendence;
  return out as Changes;
}

/** null while the number of copies is still open. */
export function outcome(group: Group): Outcome | null {
  const { kind, item_id, sightings, registered, least, total } = group;
  if (total === null) return null;
  const count = total - registered.length;
  const common = shared(sightings);
  const pictures = [...new Set(sightings.map((s) => s.picture))].map((p) => sightings.filter((s) => s.picture === p));
  /** The pictures that show every copy there is. */
  const complete = pictures.filter((p) => p.length === total);
  let values: Changes[];
  // When the picture shows every copy and the registered ones are on it just as they are, the others are the new ones.
  const others = registered.length && complete.length === 1 ? leftOver(complete[0], registered, isSame) : null;
  if (others) values = others.map((s) => s.changes);
  else if (registered.length) values = complete.length ? Array(count).fill(common) : [];
  else if (complete.length === 1) values = complete[0].map((s) => s.changes);
  else if (complete.length) values = Array(count).fill(common);
  else if (pictures.length === 1 || count === sightings.length) values = sightings.map((s) => s.changes);
  else values = Array(least).fill(common);
  const add = Array.from({ length: count }, (_, n): Changes => ({ ...values[n] }));

  const update: Entry["update"] = [];
  const replaces: Outcome["replaces"] = [];
  // Only a single copy is certainly the one on the pictures.
  if (registered.length === 1 && total === 1 && registered[0].in_catalog) {
    const [copy] = registered;
    const now = copy.progression;
    const known = (f: Field) => common[f] !== now[f] && agrees(common[f], now[f], f);
    const changed = FIELDS.filter((f) => common[f] !== undefined && !known(f) && (common[f] !== now[f] || copy.unverified.includes(f)));
    if (changed.length) {
      const changes: Record<string, unknown> = Object.fromEntries(changed.map((f) => [f, common[f]]));
      // The Inventory takes a stage only together with its 5 stars.
      if (changes.transcendence !== undefined) changes.uncap = 5;
      update.push({ uid: copy.uid, revision: copy.revision, changes: changes as Changes });
      for (const f of changed) if (now[f] !== null && now[f] !== common[f]) replaces.push({ field: f, from: now[f], to: common[f]! });
    }
  }
  const entry = add.length || update.length ? { kind, item_id, expected_copies: registered.length, add, update } : null;
  return { entry, replaces };
}
