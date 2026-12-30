/**
 * Player-facing names and icons for the evaluator's grid statistics.
 *
 * Each entry lists the exact labels it stands for: the generated Details rows
 * (`composition/report.rs`) and the Proven Teams summary (`compare.rs`). A label maps
 * here only when the meanings agree; anything else keeps its own label and the
 * neutral icon. Nothing is calculated here.
 */

/** Visual families: offense, hit count, HP, defense, damage caps, everything else. */
export type StatFamily = "atk" | "hits" | "hp" | "def" | "cap" | "other";

export interface StatKind {
  id: string;
  /** Short label in the familiar in-game style. */
  short: string;
  family: StatFamily;
  /** Engine and Proven labels this stands for. */
  labels: string[];
  /** How the value is qualified: an estimate, an upper bound or an expected value. */
  qualifier?: "≈" | "≤";
  /** Takes a whole line: its label names several things. */
  wide?: boolean;
  /** Rates that include a base every character has: at the base, the build adds nothing. */
  base?: number;
  /** The engine's total leaves out rules of the game, so it isn't shown as an established value. */
  incomplete?: { generated: string; proven: string };
}

const capNote = (also: string) => `SIERO adds up weapon skills and summon auras, but doesn't apply the game's limit on DMG cap from weapon skills. It leaves out ${also}character skills, overskills and penetration, so the real value can be lower or higher.`;

export const STAT_KINDS: StatKind[] = [
  { id: "atk", short: "Normal ATK", family: "atk", labels: ["Normal ATK"] },
  { id: "omega", short: "Ω ATK", family: "atk", labels: ["Omega ATK", "Ω ATK"] },
  { id: "ex", short: "EX ATK", family: "atk", labels: ["EX ATK"] },
  { id: "odious", short: "Od ATK", family: "atk", labels: ["Odious ATK"] },
  { id: "elemental", short: "Elemental ATK", family: "atk", labels: ["Elemental ATK", "Elemental"] },
  { id: "stamina", short: "Stamina", family: "atk", labels: ["Stamina"] },
  { id: "enmity", short: "Enmity", family: "atk", labels: ["Enmity (estimate)"], qualifier: "≈" },
  { id: "crit", short: "Critical", family: "atk", labels: ["Expected critical bonus", "Critical"], qualifier: "≈" },
  { id: "da", short: "DA rate", family: "hits", labels: ["Double attack rate incl. base", "Double attack"], base: 6.5 },
  { id: "ta", short: "TA rate", family: "hits", labels: ["Triple attack rate incl. base", "Triple attack"], base: 3 },
  { id: "hp", short: "HP", family: "hp", labels: ["Max HP modifier", "HP"] },
  { id: "maxhp", short: "Flat max HP per ally", family: "hp", labels: ["Flat max HP per ally"] },
  { id: "defign", short: "DEF ignored", family: "def", labels: ["DEF ignored"] },
  { id: "cap", short: "DMG cap", family: "cap", labels: ["Damage cap (estimate)", "DMG cap"], qualifier: "≈",
    incomplete: { generated: capNote(""), proven: capNote("sub summons, ") } },
  { id: "amplify", short: "DMG amplified", family: "cap", labels: ["Amplification", "Amplify"] },
  { id: "echo", short: "Bonus DMG", family: "cap", labels: ["Bonus damage (upper bound)", "Echo"], qualifier: "≤" },
  { id: "supp", short: "Supplemental DMG", family: "cap", wide: true, labels: ["Supplemental damage", "Supplemental"] },
  { id: "equip", short: "Equip. ATK", family: "other", labels: ["Equipment ATK"] },
];

/**
 * Modifiers reported per piece that no grid total includes, so they would otherwise be
 * lost: the chain burst cap and a sub aura's bonus with elemental superiority.
 * Their conditions say who receives them.
 */
const SEPARATE: [RegExp, StatKind][] = [
  [/ · chain cap$/, { id: "cap", short: "Chain burst DMG cap", family: "cap", labels: [] }],
  [/^Sub · .+ · advantage$/, { id: "elemental", short: "Superior element DMG", family: "atk", wide: true, labels: [] }],
];

/** ATK for characters of some races, "Medusiana Floatie · primal normal atk". No grid total has it. */
const RACE = /^.+ · ((?:human|geonoid|erune|levleath|draph|grokkle|harvin|wolvir|primal|other)(?:\/[a-z]+)*) (normal|omega|ex|odious) atk$/;
const TYPE: Record<string, string> = { normal: "Normal", omega: "Ω", ex: "EX", odious: "Od" };
function raceKind(label: string): StatKind | undefined {
  const [, races, type] = label.match(RACE) ?? [];
  if (!races) return undefined;
  const names = races.split("/").map((r) => r[0].toUpperCase() + r.slice(1)).join("/");
  return { id: "atk", short: `${names} ${TYPE[type]} ATK`, family: "atk", wide: true, labels: [] };
}

/** What only users of one weapon type get, "Cosmic Sword #1 SL15 · sabre atk". No grid total has it. */
const SPECIALTY = /^.+ · (sabre|dagger|spear|axe|staff|gun|melee|bow|harp|katana) (atk|hp|ex atk|elemental atk)$/;
const GAINS: Record<string, [string, string, "atk" | "hp"]> = { atk: ["atk", "ATK", "atk"], hp: ["hp", "HP", "hp"], "ex atk": ["ex", "EX ATK", "atk"], "elemental atk": ["elemental", "Elemental ATK", "atk"] };
function specialtyKind(label: string): StatKind | undefined {
  const [, type, gain] = label.match(SPECIALTY) ?? [];
  if (!type) return undefined;
  const [id, words, family] = GAINS[gain];
  return { id, short: `${type[0].toUpperCase()}${type.slice(1)} ${words}`, family, wide: gain.includes(" "), labels: [] };
}

const byLabel = new Map(STAT_KINDS.flatMap((k) => k.labels.map((l) => [l, k] as const)));

/** The registered kind for an engine or Proven label, if the meanings agree. */
export const kindOf = (label: string): StatKind | undefined =>
  byLabel.get(label) ?? SEPARATE.find(([pattern]) => pattern.test(label))?.[1] ?? raceKind(label) ?? specialtyKind(label);

/**
 * Whether this modifier counts for the build. Zero (or a bare base rate) means nothing was
 * counted at full HP: the skill may be absent, switched off or, like enmity, not apply at
 * full HP. The engine does not say which. Null means it was not evaluated, which is not the
 * same. Proven values arrive as rounded text ("+0%", "6%").
 */
export function isActive(value: number | string | null, kind?: StatKind): boolean {
  if (value === null) return true;
  const n = typeof value === "number" ? value : /^[+≈≤]?\d[\d,.]*%?$/.test(value) ? parseFloat(value.replace(/[+≈≤,]/g, "")) : NaN;
  if (Number.isNaN(n)) return true;
  const inactive = kind?.base ?? 0;
  return typeof value === "number" ? Math.abs(n - inactive) >= 0.005 : n !== Math.trunc(inactive);
}

/** A reported contributor to an element's weapon skill enhancement. */
export interface Contributor { group: "normal" | "omega"; from: string; value: number; condition: string;
  /** Reaches only some of the group's weapon skills, such as one series. */ limited: boolean }

/** The order sources are listed in. */
export const SOURCES = ["Main summon", "Support summon", "Sub summon", "Weapons", "Characters", "Sub ally", "Raid"];

/** Auras of summons, weapons, the raid's weapon skill boost and passives of characters, as reported.
 *  They are never added up here: the total comes from the engine. */
export function contributor(row: { label: string; value: number | string | null; condition?: string | null }): Contributor | undefined {
  if (typeof row.value !== "number" || !isActive(row.value)) return undefined;
  const condition = row.condition ?? "", value = row.value;
  const weapon = row.label.match(/^(Normal|Omega) (?:skill )?boost from (weapons|characters)$/);
  if (weapon) return { group: weapon[1].toLowerCase() as Contributor["group"], from: weapon[2] === "weapons" ? "Weapons" : "Characters", value, condition, limited: weapon[2] === "characters" };
  const aura = row.label.match(/^(Main|Support) · .+ · (normal|omega) weapon skill boost$/);
  if (aura) return { group: aura[2] as Contributor["group"], from: aura[1] === "Main" ? "Main summon" : "Support summon", value, condition, limited: false };
  const sub = row.label.match(/^Sub · .+ · (normal|omega) weapon skills$/);
  if (sub) return { group: sub[1] as Contributor["group"], from: "Sub summon", value, condition, limited: false };
  if (row.label === "Encounter boost") return { group: "omega", from: "Raid", value, condition, limited: true };
  if (row.label === "Reserve boost") return { group: "omega", from: "Sub ally", value, condition, limited: true };
  return undefined;
}

/** Display order of the boost grid. */
export const ORDER = STAT_KINDS.map((k) => k.id);
