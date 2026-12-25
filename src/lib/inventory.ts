/** The player's Inventory. The contract is in docs/inventory.md. */
import { invoke } from "@tauri-apps/api/core";
import { inApp } from "./api";
import type { AccountRecord } from "./account-record";

export type Kind = "character" | "weapon" | "summon";
export type Rarity = "R" | "SR" | "SSR";
/** A number is a confirmed stage, 1 to 5. "started" means the stage is unknown. */
export type Transcendence = "none" | "started" | 1 | 2 | 3 | 4 | 5;

export interface CatalogItem {
  kind: Kind;
  id: string;
  name: string;
  /** Characters: tells versions of one character apart. */
  title: string | null;
  rarity: Rarity;
  /** "any" for characters whose element can change. */
  element: string;
  /** What the item can reach, not what a copy has. 6 means it can be transcended. */
  max_uncap: number;
  race: string[];
  specialty: string[];
  weapon_type: string | null;
  series: string | null;
  /** The modifier groups of a weapon's skills. null for characters and summons. */
  modifiers: Modifiers | null;
}

export type Modifier = "normal" | "omega" | "ex" | "odious";

export interface Modifiers {
  has: Modifier[];
  /** Groups only a selectable skill would give. */
  can_have: Modifier[];
  /** false: there may be more groups than listed. An empty `has` means "none" only when true. */
  complete: boolean;
}

/** What was observed about one copy. null is unknown, never 0, "none" or an assumed maximum. */
export interface Progression {
  /** Filled stars, 0 to 5. */
  uncap: number | null;
  transcendence: Transcendence | null;
  level: number | null;
  /** Weapons only; null for the others. */
  skill_level: number | "sp" | null;
  plus: number | null;
}

export type Field = keyof Progression;

export interface Copy {
  kind: Kind;
  /** Unique within its kind. Text, like every revision: a JavaScript number would round a large one. */
  uid: string;
  item_id: string;
  item_name: string | null;
  in_catalog: boolean;
  revision: string;
  /** How the row came to be. Whether a value is confirmed is in `unverified`. */
  source: "manual" | "import" | "v1";
  progression: Progression;
  /** Values nobody confirmed for the copy as it is now: from version 1, or a level from before its uncap changed. */
  unverified: Field[];
}

export interface InventoryStorage {
  state: "ready" | "temporary" | "unavailable" | "newer_database";
  reason: string | null;
}

/** revision and copies are null when the storage cannot be read. */
export interface InventoryList { storage: InventoryStorage; revision: string | null; copies: Copy[] | null }
export interface Previous { uid: string; removed_at: string; progression: Progression; unverified: Field[] }
export interface Added { row: Copy; previous: Previous | null }

/** What a failed command rejects with. */
export type InventoryError =
  | { code: "not_in_catalog" | "not_registerable" | "already_owned" | "newer_database" }
  /** An answer about the account before the old ones were taken over. */
  | { code: "account_not_taken_over" }
  /** The file is still at version 3, which has no place for answers. Copies work, and the next start tries again. */
  | { code: "upgrade_failed"; reason: string }
  | { code: "changed"; rows: Copy[] }
  | { code: "invalid"; field: "ids" | "version" | "unlocked" | "open" | "slot" | "skill" | "kind" | "expected_copies" | "uid" | "revision" | "changes" | Field }
  | { code: "not_saved" | "storage_unavailable"; reason: string };

/** What the player said about their account. `empty`: the answers from before file version 4 weren't taken over yet. */
export interface AccountAnswers { origin: "empty" | "set"; record: AccountRecord }
/** `taken` is false when another window was first. `left_out`: skills of weapons that aren't in the file. */
export interface TakenOver { account: AccountAnswers; taken: boolean; left_out: { uid: string; item_id: string; skills: Record<string, string> }[] }

export const UNKNOWN: Readonly<Progression> = { uncap: null, transcendence: null, level: null, skill_level: null, plus: null };

/** The commands, and what the browser preview's stand-in has to provide. */
export interface InventoryCommands {
  inventoryCatalog(): Promise<CatalogItem[]>;
  inventoryList(): Promise<InventoryList>;
  inventoryAdd(kind: Kind, itemId: string, expectedCopies: number): Promise<Added>;
  /** Saves and confirms the fields sent. One left out keeps its value. null makes a value unknown. */
  inventoryUpdate(kind: Kind, uid: string, revision: string, changes: Partial<Progression>): Promise<Copy>;
  inventoryRemove(kind: Kind, uid: string, revision: string): Promise<Copy>;
  inventoryRestore(kind: Kind, uid: string): Promise<Copy>;
  accountRead(): Promise<AccountAnswers>;
  /** The record from local storage, or null when there is none. */
  accountTakeOver(record: AccountRecord | null): Promise<TakenOver>;
  /** true: has them, false: doesn't, null: not said. */
  accountSetUnlocks(kind: "class" | "skill", ids: string[], unlocked: boolean | null): Promise<AccountAnswers>;
  accountSetSubAuraSlots(open: boolean | null): Promise<AccountAnswers>;
  accountSetWeaponSkill(uid: string, slot: string, skill: string | null): Promise<AccountAnswers>;
}

const app: InventoryCommands = {
  inventoryCatalog: () => invoke("inventory_catalog"),
  inventoryList: () => invoke("inventory_list"),
  inventoryAdd: (kind, itemId, expectedCopies) => invoke("inventory_add", { kind, itemId, expectedCopies }),
  inventoryUpdate: (kind, uid, revision, changes) => invoke("inventory_update", { kind, uid, revision, changes }),
  inventoryRemove: (kind, uid, revision) => invoke("inventory_remove", { kind, uid, revision }),
  inventoryRestore: (kind, uid) => invoke("inventory_restore", { kind, uid }),
  accountRead: () => invoke("account_read"),
  accountTakeOver: (record) => invoke("account_take_over", { record }),
  accountSetUnlocks: (kind, ids, unlocked) => invoke("account_set_unlocks", { kind, ids, unlocked }),
  accountSetSubAuraSlots: (open) => invoke("account_set_sub_aura_slots", { open }),
  accountSetWeaponSkill: (uid, slot, skill) => invoke("account_set_weapon_skill", { uid, slot, skill }),
};

const unavailable: InventoryError = { code: "storage_unavailable", reason: "The Inventory needs the desktop app." };

/** The browser preview has no Rust side. It uses `inventory.mock.ts` in development and nothing in a build. */
async function commands(): Promise<InventoryCommands> {
  if (inApp) return app;
  if (import.meta.env.DEV) {
    const mock = Object.values(import.meta.glob<InventoryCommands>("./inventory.mock.ts"))[0];
    if (mock) return mock();
  }
  throw unavailable;
}

export const inventoryCatalog: InventoryCommands["inventoryCatalog"] = async () => (await commands()).inventoryCatalog();
export const inventoryList: InventoryCommands["inventoryList"] = async () => (await commands()).inventoryList();
export const inventoryAdd: InventoryCommands["inventoryAdd"] = async (...a) => (await commands()).inventoryAdd(...a);
export const inventoryUpdate: InventoryCommands["inventoryUpdate"] = async (...a) => (await commands()).inventoryUpdate(...a);
export const inventoryRemove: InventoryCommands["inventoryRemove"] = async (...a) => (await commands()).inventoryRemove(...a);
export const inventoryRestore: InventoryCommands["inventoryRestore"] = async (...a) => (await commands()).inventoryRestore(...a);
export const accountRead: InventoryCommands["accountRead"] = async (...a) => (await commands()).accountRead(...a);
export const accountTakeOver: InventoryCommands["accountTakeOver"] = async (...a) => (await commands()).accountTakeOver(...a);
export const accountSetUnlocks: InventoryCommands["accountSetUnlocks"] = async (...a) => (await commands()).accountSetUnlocks(...a);
export const accountSetSubAuraSlots: InventoryCommands["accountSetSubAuraSlots"] = async (...a) => (await commands()).accountSetSubAuraSlots(...a);
export const accountSetWeaponSkill: InventoryCommands["accountSetWeaponSkill"] = async (...a) => (await commands()).accountSetWeaponSkill(...a);
