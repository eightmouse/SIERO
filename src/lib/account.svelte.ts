/**
 * What the player said about their account: classes and class skills they have or don't have, sub
 * aura slots and the skills of single weapons. It is in the player file, so every Inventory backup holds it. All of it is optional.
 * Local storage has a second copy, see `account-record.ts`.
 *
 * Whatever isn't stated is unknown. SIERO may still use it, and then says that it isn't confirmed.
 */
import { accountRead, accountSetClassEquipment, accountSetSubAuraSlots, accountSetUnlocks, accountSetWeaponSkill, accountTakeOver, type AccountAnswers, type Copy, type InventoryError, type InventoryStorage } from "./inventory";
import { find, mirror, nothingSaid, type AccountRecord, type SwordSkills } from "./account-record";
import { untrack } from "svelte";
import { teamChoices, type Choices, type Personal, type Wish } from "./personal";
import type { Plan } from "./api";

/** Something the player has to know once. It stays until they close it, also after a restart. */
export interface Notice { /** The old answers couldn't be read. */ damaged: boolean; /** Weapons whose skills were left out, by item. */ left_out: string[] }
const NOTICE_KEY = "siero.account.notice";
function readNotice(): Notice | null {
  try { const n = JSON.parse(localStorage.getItem(NOTICE_KEY) ?? "null"); return n && Array.isArray(n.left_out) ? { damaged: !!n.damaged, left_out: n.left_out } : null; } catch { return null; }
}
function tell(notice: Notice | null) {
  answers.notice = notice;
  try { if (notice) localStorage.setItem(NOTICE_KEY, JSON.stringify(notice)); else localStorage.removeItem(NOTICE_KEY); } catch { /* It shows for this session. */ }
}
export const closeNotice = () => tell(null);

const before = find();
/** What the screens show: the saved answers, and the one being saved. */
export const account = $state<AccountRecord>(before.is === "record" ? before.record : nothingSaid());
export const answers = $state({
  /** Answers can be given in `ready`, and in `temporary` until SIERO closes. */
  state: "loading" as "loading" | "ready" | "temporary" | "locked",
  /** Why they can't: the old ones couldn't be taken over, the file couldn't be upgraded, a newer SIERO wrote them, or the player file can't be used. */
  lock: null as "failed" | "upgrade" | "newer" | "storage" | null,
  reason: "",
  /** Why the last answer wasn't saved. */
  failed: "",
  notice: readNotice(),
});
/** Class equipment is SQLite-only. The legacy browser mirror has no such answers. */
export const classEquipment = $state({ ownership: {} as Record<string, boolean> });
export const equipmentOwned = (id: string): boolean | null => classEquipment.ownership[id] ?? null;
export const canAnswer = () => answers.state === "ready" || answers.state === "temporary";

const copy = (r: AccountRecord): AccountRecord => JSON.parse(JSON.stringify(r));
/** The answers as the player file last gave them. */
let stored = nothingSaid();
const show = (r: AccountRecord) => void Object.assign(account, copy(r));
function lock(why: NonNullable<typeof answers.lock>, reason = "") { answers.state = "locked"; answers.lock = why; answers.reason = reason; }

const asError = (e: unknown): InventoryError | null => (e && typeof e === "object" && "code" in e ? (e as InventoryError) : null);
const reasonOf = (e: unknown) => { const error = asError(e), text = error && "reason" in error ? error.reason : ""; return text && !/[.!?]$/.test(text) ? `${text}.` : text; };

/**
 * Reads the answers when the Inventory is opened, and takes over the ones from local storage while the player file has none.
 * It never throws: the Inventory works without them.
 */
export async function readAccount(storage: InventoryStorage) {
  answers.failed = "";
  classEquipment.ownership = {};
  const old = find();
  if (storage.state === "unavailable" || storage.state === "newer_database") {
    if (old.is === "record") show(old.record);
    return lock("storage");
  }
  try {
    let { origin, record, class_equipment } = await accountRead();
    // A test session is gone when SIERO closes, and leaves the real answers alone.
    if (storage.state !== "temporary") {
      let other: "keep" | "drop" = "keep";
      if (origin === "empty") {
        if (old.is === "newer") { show(record); return lock("newer"); }
        if (old.is === "unreadable") throw null;
        const taken = await accountTakeOver(old.is === "record" ? old.record : null);
        record = taken.account.record;
        class_equipment = taken.account.class_equipment;
        if (taken.taken) {
          // What was left out is nowhere else, so the old record is kept beside the new one.
          other = taken.left_out.length ? "keep" : "drop";
          if (old.is === "damaged" || taken.left_out.length) tell({ damaged: old.is === "damaged", left_out: taken.left_out.map((w) => w.item_id) });
        }
      }
      mirror(record, other);
    }
    stored = record;
    classEquipment.ownership = class_equipment ?? {};
    show(stored);
    answers.state = storage.state === "temporary" ? "temporary" : "ready";
    answers.lock = null;
  } catch (e) {
    if (old.is === "record") show(old.record);
    // Only a start tries the upgrade, so there is nothing to try again until then.
    lock(asError(e)?.code === "upgrade_failed" ? "upgrade" : "failed", reasonOf(e));
  }
}

let queue: Promise<unknown> = Promise.resolve(), waiting = 0;
/** Shows an answer at once and saves it. If that fails, the saved answers are back on the screen. Gives whether it was saved. */
function answer(change: () => void, send: () => Promise<AccountAnswers>): Promise<boolean> {
  if (!canAnswer()) return Promise.resolve(false);
  answers.failed = "";
  change();
  waiting++;
  const done = queue.then(send).then(({ record, class_equipment }) => {
    stored = record;
    classEquipment.ownership = class_equipment ?? {};
    if (answers.state === "ready") mirror(stored, "drop");
    return true;
  }, (e) => {
    const code = asError(e)?.code;
    if (code === "storage_unavailable" || code === "newer_database") lock("storage");
    answers.failed = code === "changed" ? "Not saved. This copy changed somewhere else, for example in another SIERO window." : `Not saved. ${reasonOf(e) || "Something went wrong."} Your saved answers are shown.`;
    return false;
  }).finally(() => { if (!--waiting) show(stored); });
  queue = done;
  return done;
}

/** The skills a copy can have. Those that come with transcendence are left out only when it's known not to be transcended. */
export const skillsFor = (copy: Copy) => (choices.data?.weapon_skills[copy.item_id] ?? []).filter((s) =>
  s.unlock_level <= 200 || copy.unverified.includes("transcendence") || copy.progression.transcendence !== "none");
/** The slots of a weapon copy whose skill the player can choose and hasn't. An anklet's slot is never needed. */
export function missingSlots(copy: Copy): number[] {
  // Not stated or in doubt: SIERO assumes the highest stars, so every slot counts.
  const stars = copy.unverified.includes("uncap") ? null : copy.progression.uncap, mine = skillsOf(copy);
  const open = skillsFor(copy).filter((s) => !s.optional && (stars === null || stars >= s.from_uncap) && !mine[s.slot]);
  return [...new Set(open.map((s) => s.slot))];
}
export const lacksSkills = (copy: Copy) => copy.kind === "weapon" && missingSlots(copy).length > 0;

/** Why no answer can be given right now, or "". */
export const lockedText = () => (answers.state !== "locked" ? "" : answers.lock === "newer" ? "These answers were saved by a newer SIERO. Update SIERO to change them."
  : answers.lock === "storage" ? "Your Inventory can't be opened, so your answers can't be changed right now."
  : answers.lock === "upgrade" ? `Your account answers can't be changed right now, because your Inventory file couldn't be updated. ${answers.reason ? `${answers.reason} ` : ""}Your Inventory still works, and SIERO tries again at the next start.`
  : `Your earlier answers couldn't be moved into your Inventory file, so they can't be changed right now. ${answers.reason}`.trim());

/** A weapon was removed or put back. Its skills stay, but only a registered copy's count for a team. */
export function weaponRemoved(uid: string, removed: boolean) {
  if (!stored.weapon_skills.some((w) => w.uid === uid)) return;
  for (const list of [stored.weapon_skills, account.weapon_skills]) for (const w of list) if (w.uid === uid) w.removed = removed;
  if (answers.state === "ready") mirror(stored, "drop");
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
export const setUnlock = (which: Which, ids: string[], to: Unlock) => answer(() => {
  const rest = (list: string[]) => list.filter((x) => !ids.includes(x));
  account[which] = [...rest(account[which]), ...(to === "unlocked" ? ids : [])];
  account.locked[which] = [...rest(account.locked[which]), ...(to === "locked" ? ids : [])];
}, () => accountSetUnlocks(which === "classes" ? "class" : "skill", ids, to && to === "unlocked"));
/** Not said, have it, don't have it, not said. */
export const nextUnlock = (which: Which, id: string) => setUnlock(which, [id], ({ unlocked: "locked", locked: null, none: "unlocked" } as const)[unlockOf(which, id) ?? "none"]);

export interface Unconfirmed { which: Which; id: string; name: string }
/** The class and skills a team uses that the player hasn't said they have. */
export function unconfirmed(personal: Personal | null): Unconfirmed[] {
  const used = personal?.package;
  if (!used) return [];
  return [
    { which: "classes" as const, id: used.class.id, name: className(used.class.id), unlock: used.class.unlock },
    ...used.skills.map((s) => ({ which: "skills" as const, id: s.key, name: s.name, unlock: s.unlock })),
  ].filter((u) => u.unlock === "not_confirmed" && unlockOf(u.which, u.id) !== "unlocked");
}

export const setEquipmentOwned = (id: string, owned: boolean | null) =>
  answer(() => {}, () => accountSetClassEquipment(id, owned));

export const setSlots = (open: boolean | null) => answer(() => { account.sub_aura_slots = open; }, () => accountSetSubAuraSlots(open));

// ---- the skills of one weapon copy ----

const isFor = (copy: Copy) => (w: SwordSkills) => w.uid === copy.uid && w.item_id === copy.item_id;
export const skillsOf = (copy: Copy): Record<string, string> => account.weapon_skills.find(isFor(copy))?.skills ?? {};
export function setWeaponSkill(copy: Copy, slot: number, key: string | null) {
  return answer(() => {
    const skills = { ...skillsOf(copy) };
    if (key) skills[slot] = key; else delete skills[slot];
    const rest = account.weapon_skills.filter((w) => w.uid !== copy.uid);
    account.weapon_skills = Object.keys(skills).length ? [...rest, { uid: copy.uid, item_id: copy.item_id, skills }] : rest;
  }, () => accountSetWeaponSkill(copy.uid, String(slot), key));
}

// ---- the request ----

/** Everything a team is asked with. Class, skills and the friend's summon are the engine's to choose. It leaves out
 *  weapon skills whose copy is another item now, and says so. Skills of removed copies aren't sent. */
export function wishFor(raid: string, plan: Plan): Wish {
  const known = (which: Which) => ({ unlocked: [...account[which]].sort(), locked: [...account.locked[which]].sort() });
  return {
    raid, plan, progression: "current",
    available: { classes: known("classes"), skills: known("skills") },
    sub_aura_slots: account.sub_aura_slots ?? undefined,
    // An answer for a weapon whose skills this catalog doesn't offer stays saved. Sent along, it would refuse the whole team.
    weapon_skills: Object.fromEntries(account.weapon_skills.filter((w) => !w.removed && (!choices.data || choices.data.weapon_skills[w.item_id]?.length)).map((w) => [w.uid, { item_id: w.item_id, skills: { ...w.skills } }])),
  };
}
