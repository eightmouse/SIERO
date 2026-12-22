/** The player's Inventory. The contract is in docs/inventory.md. */
import { invoke } from "@tauri-apps/api/core";
import { inApp } from "./api";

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
}

/** What the player confirmed about one copy. null is unknown, never 0 or "none". */
export interface Progression {
  /** Filled stars, 0 to 5. */
  uncap: number | null;
  transcendence: Transcendence | null;
  level: number | null;
  /** Weapons only; null for the others. */
  skill_level: number | "sp" | null;
  plus: number | null;
}

export interface Copy {
  kind: Kind;
  /** Unique within its kind. */
  uid: number;
  item_id: string;
  item_name: string | null;
  in_catalog: boolean;
  revision: number;
  source: "manual" | "import" | "v1";
  progression: Progression;
}

export interface InventoryStorage {
  state: "ready" | "temporary" | "unavailable" | "newer_database";
  reason: string | null;
}

/** revision and copies are null when the storage cannot be read. */
export interface InventoryList { storage: InventoryStorage; revision: number | null; copies: Copy[] | null }
export interface Previous { uid: number; removed_at: string; progression: Progression }
export interface Added { row: Copy; previous: Previous | null }

/** What a failed command rejects with. */
export type InventoryError =
  | { code: "not_in_catalog" | "not_registerable" | "already_owned" | "newer_database" }
  | { code: "changed"; rows: Copy[] }
  | { code: "invalid"; field: "kind" | "expected_copies" | keyof Progression }
  | { code: "not_saved" | "storage_unavailable"; reason: string };

/** Typing checks, not documented game maximums. */
export const LIMITS = { level: 300, skill_level: 50, plus: 999 } as const;

export const UNKNOWN: Readonly<Progression> = { uncap: null, transcendence: null, level: null, skill_level: null, plus: null };

/** The commands, and what the browser preview's stand-in has to provide. */
export interface InventoryCommands {
  inventoryCatalog(): Promise<CatalogItem[]>;
  inventoryList(): Promise<InventoryList>;
  inventoryAdd(kind: Kind, itemId: string, expectedCopies: number): Promise<Added>;
  inventoryUpdate(kind: Kind, uid: number, revision: number, progression: Progression): Promise<Copy>;
  inventoryRemove(kind: Kind, uid: number, revision: number): Promise<Copy>;
  inventoryRestore(kind: Kind, uid: number): Promise<Copy>;
}

const app: InventoryCommands = {
  inventoryCatalog: () => invoke("inventory_catalog"),
  inventoryList: () => invoke("inventory_list"),
  inventoryAdd: (kind, itemId, expectedCopies) => invoke("inventory_add", { kind, itemId, expectedCopies }),
  inventoryUpdate: (kind, uid, revision, progression) => invoke("inventory_update", { kind, uid, revision, progression }),
  inventoryRemove: (kind, uid, revision) => invoke("inventory_remove", { kind, uid, revision }),
  inventoryRestore: (kind, uid) => invoke("inventory_restore", { kind, uid }),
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
