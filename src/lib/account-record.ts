/**
 * The second copy of the player's account answers, in local storage. The first one is in the player
 * file. This copy only counts when that file has none yet: before file version 4, or after a backup from then was put back.
 *
 * Nothing here is thrown away unseen: a record that can't be read, or that says something else than the
 * file, is kept under its own key before it is written over.
 */
export interface SwordSkills { uid: string; item_id: string; /** By slot. */ skills: Record<string, string>; /** The copy was removed. Kept for an undo. */ removed?: boolean }
export interface AccountRecord {
  version: number;
  /** Unlocked. */
  classes: string[];
  skills: string[];
  /** Said to be not unlocked, which isn't the same as not said. */
  locked: { classes: string[]; skills: string[] };
  /** null: not stated. */
  sub_aura_slots: boolean | null;
  weapon_skills: SwordSkills[];
}
export const ACCOUNT_KEY = "siero.account";
const KEPT = { damaged: `${ACCOUNT_KEY}.damaged`, replaced: `${ACCOUNT_KEY}.replaced` };
const VERSION = 1;

export const nothingSaid = (): AccountRecord => ({ version: VERSION, classes: [], skills: [], locked: { classes: [], skills: [] }, sub_aura_slots: null, weapon_skills: [] });

export type Found = { is: "missing" } | { is: "record"; record: AccountRecord } | { is: "damaged"; text: string } | { is: "newer" }
  /** Local storage itself doesn't answer. That says nothing about what is in it. */
  | { is: "unreadable" };

const plain = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v);
const texts = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []);

export function parse(text: string | null): Found {
  if (text === null) return { is: "missing" };
  let a: unknown;
  try { a = JSON.parse(text); } catch { return { is: "damaged", text }; }
  if (!plain(a)) return { is: "damaged", text };
  if (typeof a.version === "number" && a.version > VERSION) return { is: "newer" };
  const locked = plain(a.locked) ? a.locked : {};
  return { is: "record", record: {
    version: VERSION, classes: texts(a.classes), skills: texts(a.skills), locked: { classes: texts(locked.classes), skills: texts(locked.skills) },
    sub_aura_slots: typeof a.sub_aura_slots === "boolean" ? a.sub_aura_slots : null,
    weapon_skills: (Array.isArray(a.weapon_skills) ? a.weapon_skills : []).flatMap((w: unknown) => plain(w) && typeof w.uid === "string" && typeof w.item_id === "string" && plain(w.skills)
      ? [{ uid: w.uid, item_id: w.item_id, skills: Object.fromEntries(Object.entries(w.skills).filter((s): s is [string, string] => typeof s[1] === "string")), ...(w.removed === true ? { removed: true } : {}) }] : []),
  } };
}

export function find(): Found {
  try { return parse(localStorage.getItem(ACCOUNT_KEY)); } catch { return { is: "unreadable" }; }
}

/** The answers themselves, whatever the order. Whether a copy was removed is no answer. */
const said = (r: AccountRecord) => JSON.stringify([...[r.classes, r.skills, r.locked.classes, r.locked.skills].map((l) => [...new Set(l)].sort()), r.sub_aura_slots,
  r.weapon_skills.filter((w) => Object.keys(w.skills).length).map((w) => JSON.stringify([w.uid, w.item_id, Object.entries(w.skills).sort(([a], [b]) => (a < b ? -1 : 1))])).sort()]);
export const same = (a: AccountRecord, b: AccountRecord) => said(a) === said(b);

/**
 * Writes the answers of the player file to local storage. `other` says what to do with a record that differs:
 * `keep` it first, or `drop` it because it is only the state before the player's latest answer.
 */
export function mirror(record: AccountRecord, other: "keep" | "drop") {
  const now = find();
  if (now.is === "newer" || now.is === "unreadable") return;
  try {
    if (now.is === "damaged") localStorage.setItem(KEPT.damaged, now.text);
    else if (other === "keep" && now.is === "record" && !same(now.record, record)) localStorage.setItem(KEPT.replaced, JSON.stringify(now.record));
    localStorage.setItem(ACCOUNT_KEY, JSON.stringify(record));
  } catch { /* It is only the second copy, and what is there stays there. */ }
}
