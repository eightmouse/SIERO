/**
 * What the player said about their account: classes and class skills they have or don't have, sub
 * aura slots and the skills of single weapons. One versioned object on this computer, apart from
 * the Inventory, so a backup can take it as it is. All of it is optional.
 *
 * Whatever isn't stated is unknown. SIERO may still use it, and then says that it isn't confirmed.
 */
import type { Copy } from "./inventory";
import { untrack } from "svelte";
import { teamChoices, type Choices, type Personal, type Wish } from "./personal";
import type { Plan } from "./api";

export const ACCOUNT_KEY = "siero.account";
const VERSION = 1;

export interface SwordSkills { uid: string; /** A restored backup can use a uid again. */ item_id: string; skills: Record<string, string> }
export interface Account {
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
const texts = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []);
/** A record from a newer SIERO is left alone: not read, and never written over. */
let newer = false;
function read(): Record<string, unknown> {
  try {
    const found = JSON.parse(localStorage.getItem(ACCOUNT_KEY) ?? "{}");
    if (!found || typeof found !== "object") return {};
    if ((found.version ?? VERSION) > VERSION) { newer = true; return {}; }
    return found;
  } catch {
    return {};
  }
}
function loadAccount(): Account {
  const a = read(), locked = (a.locked ?? {}) as Partial<Account["locked"]>;
  return {
    version: VERSION, classes: texts(a.classes), skills: texts(a.skills),
    locked: { classes: texts(locked.classes), skills: texts(locked.skills) },
    sub_aura_slots: typeof a.sub_aura_slots === "boolean" ? a.sub_aura_slots : null,
    weapon_skills: (Array.isArray(a.weapon_skills) ? a.weapon_skills : []).filter((w): w is SwordSkills =>
      typeof w?.uid === "string" && typeof w.item_id === "string" && !!w.skills && typeof w.skills === "object"),
  };
}
export const account = $state<Account>(loadAccount());
/** `ok` is false when the last change couldn't be written, so it only lasts for this session. */
export const saved = $state({ ok: !newer, newer });

export function saveAccount() {
  if (newer) return;
  try { localStorage.setItem(ACCOUNT_KEY, JSON.stringify(account)); saved.ok = true; } catch { saved.ok = false; }
}

// ---- what can be stated ----

export const choices = $state({ data: null as Choices | null, loading: false, failed: false });
let loadingChoices: Promise<void> | null = null;
/** Whoever asks during a load waits for that same one. */
export const loadChoices = () => (loadingChoices ??= readChoices().finally(() => (loadingChoices = null)));
async function readChoices() {
  if (untrack(() => choices.data)) return;
  choices.loading = true;
  choices.failed = false;
  try { choices.data = await teamChoices(); } catch { choices.failed = true; }
  choices.loading = false;
}
export const className = (id: string) => choices.data?.classes.find((c) => c.id === id)?.name ?? id;

type Which = "classes" | "skills";
export type Unlock = "unlocked" | "locked" | null;
export const unlockOf = (which: Which, id: string): Unlock => (account[which].includes(id) ? "unlocked" : account.locked[which].includes(id) ? "locked" : null);
export function setUnlock(which: Which, ids: string[], to: Unlock) {
  const rest = (list: string[]) => list.filter((x) => !ids.includes(x));
  account[which] = [...rest(account[which]), ...(to === "unlocked" ? ids : [])];
  account.locked[which] = [...rest(account.locked[which]), ...(to === "locked" ? ids : [])];
  saveAccount();
}
/** Not said, have it, don't have it, not said. */
export const nextUnlock = (which: Which, id: string) => setUnlock(which, [id], ({ unlocked: "locked", locked: null, none: "unlocked" } as const)[unlockOf(which, id) ?? "none"]);

export interface Unconfirmed { which: Which; id: string; name: string }
/** The class and skills a team uses that the player hasn't said they have. */
export function unconfirmed(personal: Personal | null): Unconfirmed[] {
  const job = personal?.request.jobs[0], open = personal?.unconfirmed;
  if (!job || !open) return [];
  const options = new Set(choices.data?.classes.find((c) => c.id === job.id)?.options);
  const skill = (s: string) => choices.data?.skills.find((k) => k.key === s || (k.name === s && options.has(k.key)));
  return [
    ...(open.class ? [{ which: "classes" as const, id: job.id, name: className(job.id) }] : []),
    ...open.skills.map((s) => ({ which: "skills" as const, id: skill(s)?.key ?? s, name: skill(s)?.name ?? s })),
  ].filter((u) => unlockOf(u.which, u.id) !== "unlocked");
}

export function setSlots(open: boolean | null) { account.sub_aura_slots = open; saveAccount(); }

// ---- the skills of one weapon copy ----

const isFor = (copy: Copy) => (w: SwordSkills) => w.uid === copy.uid && w.item_id === copy.item_id;
export const skillsOf = (copy: Copy): Record<string, string> => account.weapon_skills.find(isFor(copy))?.skills ?? {};
export function setWeaponSkill(copy: Copy, slot: number, key: string | null) {
  const skills = { ...skillsOf(copy) };
  if (key) skills[slot] = key; else delete skills[slot];
  const rest = account.weapon_skills.filter((w) => w.uid !== copy.uid);
  account.weapon_skills = Object.keys(skills).length ? [...rest, { uid: copy.uid, item_id: copy.item_id, skills }] : rest;
  saveAccount();
}

// ---- the request ----

/** Everything a team is asked with. Class, skills and the friend's summon are the engine's to choose. It leaves out
 *  weapon skills whose copy is another item now, and says so. */
export function wishFor(raid: string, plan: Plan): Wish {
  const known = (which: Which) => ({ unlocked: [...account[which]].sort(), locked: [...account.locked[which]].sort() });
  const said = [account.classes, account.skills, account.locked.classes, account.locked.skills].some((l) => l.length);
  return {
    raid, plan, progression: "current",
    available: said ? { known: { classes: known("classes"), skills: known("skills") } } : {},
    sub_aura_slots: account.sub_aura_slots === true,
    weapon_skills: Object.fromEntries(account.weapon_skills.map((w) => [w.uid, { item_id: w.item_id, skills: { ...w.skills } }])),
  };
}
