import type { Need, NeedsCoverage } from "./encounter";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type { CODES } from "./presentation";
import type { InventoryStorage } from "./inventory";
import type { Drawback } from "./drawbacks";

export interface Status {
  pack_version: string | null;
  pack_built_at: string | null;
  weapons: number;
  summons: number;
  characters: number;
  /** Registered copies. null when the Inventory storage cannot be read. */
  owned_weapons: number | null;
  owned_summons: number | null;
  owned_characters: number | null;
  storage: InventoryStorage;
}

export type Material = "mica" | "acrylic" | "vibrancy" | "none";

/** True inside the desktop app; false in a plain browser preview. */
export const inApp = isTauri();

export type Plan = "auto" | "charge" | "normal";
type Selection = { id: string; name: string; copy_uid?: number };
export type DisplaySlot = ProvenSlot | (Selection & { how: "Generated" });
export interface Profile { advice: string; plans: Plan[]; inventory_label?: string }
export interface SetupStat {
  group: string;
  label: string;
  value: number | null;
  unit: "" | "%" | "hits" | "damage" | "activations" | "use" | "buff" | "skills" | "families" | "removals" | "applications";
  condition: string | null;
}
export type Evidence =
  | { kind: "encounter" | "strategy" | "synergy" | "equipment"; message: string }
  | { kind: "skill"; actor_id: string; actor: string; source: string; skill: string; effects: string[] }
  | { kind: "summon"; id: string; slot: number; message: string };
export interface Reference { hp: number; elemental_advantage: boolean; charge_attacks: boolean }
export interface Generated {
  inventory_label?: string;
  raid_id: string;
  element: string;
  strategy: string;
  class_id: string;
  class: string;
  skills: string[];
  selections: { characters: Selection[]; weapons: Selection[]; summons: Selection[] };
  evidence: Evidence[];
  details: SetupStat[];
  limits: string[];
  /** What the numbers stand for, and `limits` as codes in the same order. See evaluation.contract.ts. */
  evaluation?: {
    reference: Reference;
    notices: { code: keyof typeof CODES.NoticeCode; subjects: { kind: string; position: number | null }[]; value: number | null }[];
    /** What the raid asks for or does. `clause` is the game's or the review's wording. */
    checks: { kind: string; clause: string | null; state?: string }[];
    /** What the raid asks for and when, with the skills that fit. Older engines have neither. */
    needs?: Need[];
    needs_coverage?: NeedsCoverage;
    effects: {
      domain?: string | null; status?: string; reason: string | null; stated?: { value: number } | null;
      conditions?: { kind: string; subject?: string | null }[];
      source: { kind: string; name?: string | null; ability: string | null; position: number | null };
    }[];
    domains?: { domain: string; total: number | null }[];
  } | null;
  evaluated: number;
}

export const encounterProfiles = () => invoke<Record<string, Profile>>("encounter_profiles");
export const buildTeam = (raid: string, plan: Plan) => invoke<Generated>("build_team", { raid, plan });

const EMPTY_STATUS: Status = {
  pack_version: null,
  pack_built_at: null,
  weapons: 0,
  summons: 0,
  characters: 0,
  owned_weapons: null,
  owned_summons: null,
  owned_characters: null,
  storage: { state: "unavailable", reason: "The Inventory needs the desktop app." },
};

export async function getStatus(): Promise<Status> {
  if (!inApp) return EMPTY_STATUS;
  return invoke<Status>("status");
}

export async function getMaterial(): Promise<Material> {
  if (!inApp) return "none";
  return invoke<Material>("window_material");
}

export interface Raid {
  id: string;
  name: string;
  category: string;
  level: number | null;
  element: string | null;
  hp: number | null;
  image: string | null;
  host_cost?: string | null;
  join_cost?: string | null;
  unlock?: string | null;
  players?: number | null;
  blue_pct?: string | null;
  blue_honors?: number | null;
  /** How the values above are known, where that is more than "recorded". */
  states?: RaidStates;
}

/** Every raid in the data pack. In a browser preview, a local export stands in. */
export async function getRaids(): Promise<Raid[]> {
  if (inApp) return invoke<Raid[]>("raids");
  try {
    return await (await fetch("/design/raids.json")).json();
  } catch {
    return [];
  }
}

/** What the data pack knows about one raid value beyond the value itself. */
export interface FieldState {
  /** The checked page gives no figure. That page and snapshot only, never "none required". */
  unpublished?: boolean;
  /** Sources that disagree, each with its own value. */
  conflict?: { value: string | number; source: string; observed_at: string | null }[];
  /** Worked out from a formula rather than stated. */
  derived?: string;
}
export interface RaidStates {
  host_cost?: FieldState; join_cost?: FieldState; players?: FieldState; blue_pct?: FieldState; blue_honors?: FieldState;
  /** A separate "should be enough" figure. Never a substitute for the minimum. */
  honors_rec?: number;
}
/** A private review build says so. Absent in standard builds. */
export interface Review {
  label: string; branch: string; commit: string; data: string; art: string;
}
export const getReview = () => (inApp ? invoke<Review | null>("review").catch(() => null) : Promise.resolve(null));

/** A skill the equipped weapons list for this element, whose condition the full-HP totals don't meet. */
export interface ConditionalSkill { weapon: string; skill: string; unlock_level: number }
export const enmitySkills = (weapons: string[], element: string): Promise<ConditionalSkill[]> =>
  inApp ? invoke<ConditionalSkill[]>("enmity_skills", { weapons, element }).catch(() => []) : Promise.resolve([]);

export const REPO = "https://github.com/eightmouse/SIERO";
export const KOFI = "https://ko-fi.com/eightmouse";

/** Opens one of SIERO's own pages in the default browser. */
export async function openLink(url: string): Promise<void> {
  if (inApp) await invoke("open_link", { url });
  else window.open(url, "_blank", "noopener");
}

/**
 * A pre-filled GitHub bug report. Only technical details are filled in
 * (app and data pack version, system, screen); never anything personal.
 */
export function bugReportUrl(info: { app: string; pack: string | null; screen: string }): string {
  const system = typeof navigator !== "undefined" ? (navigator.userAgent.match(/\(([^)]+)\)/)?.[1] ?? "") : "";
  const q = new URLSearchParams({
    template: "bug_report.yml",
    version: `SIERO ${info.app} · data pack ${info.pack ?? "none"}`,
    system,
    screen: info.screen,
  });
  return `${REPO}/issues/new?${q}`;
}

export type ItemKind = "weapon" | "summon" | "character";
export interface ItemInfo {
  kind: ItemKind; id: string; name: string; element: string | null;
  detail: string | null; rarity: string | null; obtain: string | null;
}

const itemCache = new Map<string, Promise<ItemInfo | null>>();
let previewItems: Promise<Record<string, ItemInfo>> | null = null;

/** Name, element, type and where to get one item (cached). */
export function itemInfo(kind: ItemKind, id: string): Promise<ItemInfo | null> {
  const key = `${kind}:${id}`;
  let p = itemCache.get(key);
  if (!p) {
    p = inApp
      ? invoke<ItemInfo | null>("item_info", { kind, id }).catch(() => null)
      : (previewItems ??= fetch("/design/items.json").then((r) => r.json()).catch(() => ({}))).then((all) => all[key] ?? null);
    itemCache.set(key, p);
  }
  return p;
}

/** One slot of a proven team: the recorded piece, a stand-in from the engine's test inventory (with why), or open.
 *  None of them says what the player owns. */
export type ProvenSlot =
  | { how: "Kept"; id: string; name: string }
  | { how: "Swapped"; wiki: string; id: string; name: string; why: string; confidence: number }
  | { how: "Open"; wiki: string };

/** A wiki team for the raid, adapted to the collection. */
export interface ProvenTeam {
  title: string;
  element: string;
  setup: string[];
  class: string;
  mc_skills: string[];
  slots: ProvenSlot[];
  weapons: ProvenSlot[];
  summons: ProvenSlot[];
  covered: string[];
  missing: string[];
  wiki_covered: number;
  comments: string;
  rotation: string;
  score: number;
  /** Only orders teams that work equally well. It rests on assumed stats, so no screen shows it. */
  damage: number | null;
  /** character id -> [job in a few words, works from the back row] */
  roles: Record<string, [string, boolean]>;
  /** other good owned options per party, grid and summon slot (same order), best first */
  slot_options: Alt[][];
  weapon_options: Alt[][];
  summon_options: Alt[][];
  /** set when the raid has no team of its own: the raid this one was built for */
  built_for: string | null;
  /** each weapon's and summon's own element, by id */
  elements: Record<string, string>;
  /** what the grid adds up to: [group, label, value, fill 0-100] */
  grid_stats: [string, string, string, number][];
  /** weapons of the team and of its options with a drawback the numbers leave out, by id */
  drawbacks?: { code: Drawback; weapons: string[] }[];
  /** each party character's kit lines behind their job, by id */
  kit: Record<string, string[]>;
}

export interface Alt { id: string; name: string; why: string }

/** The raid's needs a party covers and misses, rechecked after a swap (app only). */
export async function teamNeeds(raid: string, characters: string[], mcSkills: string[]): Promise<[string[], string[]] | null> {
  if (!inApp) return null;
  return invoke<[string[], string[]]>("team_needs", { raid, characters, mcSkills }).catch(() => null);
}

let previewProven: Promise<Record<string, ProvenTeam[]>> | null = null;

/** The raid's wiki teams adapted to the collection (the sample one for now), best first. */
export async function provenTeams(raid: string): Promise<ProvenTeam[]> {
  if (inApp) return invoke<ProvenTeam[]>("proven_teams", { raid }); // errors reach the screen
  previewProven ??= fetch("/design/proven.json").then((r) => r.json()).catch(() => ({}));
  return (await previewProven)[raid] ?? [];
}

export interface CatalogEntry { id: string; name: string; title: string | null; element: string }
export interface Catalog { characters: CatalogEntry[]; summons: CatalogEntry[] }

/** Every SSR character and summon (for the favourites pickers). */
export async function getCatalog(): Promise<Catalog> {
  if (inApp) return invoke<Catalog>("catalog").catch(() => ({ characters: [], summons: [] }));
  try {
    return await (await fetch("/design/catalog.json")).json();
  } catch {
    return { characters: [], summons: [] };
  }
}
