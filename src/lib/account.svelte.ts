/**
 * What the player said about their account, and how they last wanted to fight. Two separate
 * records on this computer, apart from the Inventory:
 *  - `account`: unlocked classes and class skills, friends' summons, sub aura slots and the skills
 *    of single weapons. One versioned object, so a backup can take it as it is.
 *  - `battle`: the last class and skills, and the last friend's summon per element. What isn't
 *    set there is SIERO's pick.
 * Whatever isn't stated is unknown and never counts as unlocked.
 */
import type { Copy } from "./inventory";
import { untrack } from "svelte";
import { teamChoices, type Choices, type Support, type SupportChoice, type Wish } from "./personal";
import type { Plan } from "./api";
import { raidById } from "./raids.svelte";
import { BEATS, type El } from "./sample";

export const ACCOUNT_KEY = "siero.account", BATTLE_KEY = "siero.battle";
const VERSION = 1;

export interface SwordSkills { uid: string; /** A restored backup can use a uid again. */ item_id: string; skills: Record<string, string> }
export interface Account {
  version: number;
  classes: string[];
  skills: string[];
  supports: Support[];
  /** null: not stated. */
  sub_aura_slots: boolean | null;
  weapon_skills: SwordSkills[];
}
export interface Battle { version: number; class: string | null; skills: string[]; supports: Record<string, string> }

const texts = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []);
const support = (v: unknown): Support | null => {
  const s = v as Support | null;
  return s && typeof s.id === "string" && Number.isInteger(s.uncap) ? { id: s.id, uncap: s.uncap } : null;
};

/** A record from a newer SIERO is left alone: not read, and never written over. */
const newer = $state({ account: false, battle: false });
function read(key: string, which: "account" | "battle"): Record<string, unknown> {
  try {
    const found = JSON.parse(localStorage.getItem(key) ?? "{}");
    if (!found || typeof found !== "object") return {};
    if ((found.version ?? VERSION) > VERSION) { newer[which] = true; return {}; }
    return found;
  } catch {
    return {};
  }
}
function loadAccount(): Account {
  const a = read(ACCOUNT_KEY, "account");
  return {
    version: VERSION, classes: texts(a.classes), skills: texts(a.skills),
    supports: (Array.isArray(a.supports) ? a.supports : []).map(support).filter((s) => s !== null),
    sub_aura_slots: typeof a.sub_aura_slots === "boolean" ? a.sub_aura_slots : null,
    weapon_skills: (Array.isArray(a.weapon_skills) ? a.weapon_skills : []).filter((w): w is SwordSkills =>
      typeof w?.uid === "string" && typeof w.item_id === "string" && !!w.skills && typeof w.skills === "object"),
  };
}
function loadBattle(): Battle {
  const b = read(BATTLE_KEY, "battle");
  const supports = b.supports && typeof b.supports === "object" ? Object.entries(b.supports).filter(([, id]) => typeof id === "string") : [];
  return { version: VERSION, class: typeof b.class === "string" ? b.class : null, skills: texts(b.skills), supports: Object.fromEntries(supports) };
}

export const account = $state<Account>(loadAccount());
export const battle = $state<Battle>(loadBattle());
/** False when the last change couldn't be written, so it only lasts for this session. */
export const saved = $state({ account: !newer.account, battle: !newer.battle, newer });

function write(key: string, which: "account" | "battle", value: object) {
  if (newer[which]) return;
  try { localStorage.setItem(key, JSON.stringify(value)); saved[which] = true; } catch { saved[which] = false; }
}
export const saveAccount = () => write(ACCOUNT_KEY, "account", account);
export const saveBattle = () => write(BATTLE_KEY, "battle", battle);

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

const flip = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);
export function flipClass(id: string) { account.classes = flip(account.classes, id); saveAccount(); }
export function flipSkill(key: string) { account.skills = flip(account.skills, key); saveAccount(); }
/** Marks or clears a whole group at once. */
export function setAll(which: "classes" | "skills", ids: string[], on: boolean) {
  const rest = account[which].filter((x) => !ids.includes(x));
  account[which] = on ? [...rest, ...ids] : rest;
  saveAccount();
}
export function setSupport(id: string, uncap: number | null) {
  const rest = account.supports.filter((s) => s.id !== id);
  account.supports = uncap === null ? rest : [...rest, { id, uncap }];
  saveAccount();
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

/** The chosen class, if it is still marked as unlocked. */
export const chosenClass = () => (battle.class && account.classes.includes(battle.class) ? battle.class : null);
/** The skills to choose from for a class, by name: marked ones, and those that come with a marked class. */
export function skillsFor(id: string): string[] {
  const data = choices.data, job = data?.classes.find((c) => c.id === id);
  if (!data || !job) return [];
  const own = new Set(data.classes.filter((c) => account.classes.includes(c.id)).flatMap((c) => c.own)), options = new Set(job.options);
  return data.skills.filter((s) => s.counts && options.has(s.key) && (account.skills.includes(s.key) || own.has(s.name))).map((s) => s.name).sort();
}
/** The chosen skills that can still be used. None: SIERO picks. */
export const chosenSkills = () => { const job = chosenClass(), can = job ? skillsFor(job) : []; return battle.skills.filter((n) => can.includes(n)); };

/** The element that a team for this raid has, or "any". */
const elementFor = (raid: string) => { const el = raidById(raid)?.element ?? "any"; return el === "any" ? "any" : BEATS[el as El].toLowerCase(); };
/** The friends' summons the player marked that fit this raid. */
export function supportsFor(raid: string): (SupportChoice & { uncap: number })[] {
  const el = elementFor(raid);
  return account.supports.flatMap((s) => { const known = choices.data?.supports.find((c) => c.id === s.id); return known && (el === "any" || known.element === el) ? [{ ...known, uncap: s.uncap }] : []; })
    .sort((a, b) => a.name.localeCompare(b.name));
}
export function chosenSupport(raid: string): Support | null {
  const id = battle.supports[elementFor(raid)];
  return id && supportsFor(raid).some((s) => s.id === id) ? account.supports.find((s) => s.id === id)! : null;
}
export function chooseClass(id: string | null) { battle.class = id; battle.skills = []; saveBattle(); }
export function flipChosen(name: string) { battle.skills = flip(chosenSkills(), name); saveBattle(); }
export function chooseSupport(raid: string, id: string | null) {
  const el = elementFor(raid);
  if (id) battle.supports[el] = id; else delete battle.supports[el];
  saveBattle();
}

/** Everything a team is asked with. The engine leaves out weapon skills whose copy is another item now, and says so. */
export function wishFor(raid: string, plan: Plan): Wish {
  const support = chosenSupport(raid) ?? undefined;
  return {
    raid, plan, progression: "current",
    available: { classes: [...account.classes].sort(), skills: [...account.skills].sort(), supports: [...account.supports].sort((a, b) => (a.id < b.id ? -1 : 1)).map((s) => ({ ...s })) },
    sub_aura_slots: account.sub_aura_slots === true,
    class: chosenClass() ?? undefined, skills: chosenSkills().length ? chosenSkills() : undefined, support: support && { ...support },
    weapon_skills: Object.fromEntries(account.weapon_skills.map((w) => [w.uid, { item_id: w.item_id, skills: { ...w.skills } }])),
  };
}
