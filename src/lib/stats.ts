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
}

export const STAT_KINDS: StatKind[] = [
  { id: "atk", short: "Normal ATK", family: "atk", labels: ["Normal ATK"] },
  { id: "omega", short: "Ω ATK", family: "atk", labels: ["Omega ATK", "Ω ATK"] },
  { id: "ex", short: "EX ATK", family: "atk", labels: ["EX ATK"] },
  { id: "odious", short: "Od ATK", family: "atk", labels: ["Odious ATK"] },
  { id: "elemental", short: "Elemental", family: "atk", labels: ["Elemental ATK", "Elemental"] },
  { id: "stamina", short: "Stamina", family: "atk", labels: ["Stamina"] },
  { id: "enmity", short: "Enmity", family: "atk", labels: ["Enmity (estimate)"], qualifier: "≈" },
  { id: "crit", short: "Critical", family: "atk", labels: ["Expected critical bonus", "Critical"], qualifier: "≈" },
  { id: "da", short: "DA rate", family: "hits", labels: ["Double attack rate incl. base", "Double attack"] },
  { id: "ta", short: "TA rate", family: "hits", labels: ["Triple attack rate incl. base", "Triple attack"] },
  { id: "hp", short: "HP", family: "hp", labels: ["Max HP modifier", "HP"] },
  { id: "defign", short: "DEF ignore", family: "def", labels: ["DEF ignored"] },
  { id: "cap", short: "DMG cap", family: "cap", labels: ["Damage cap (estimate)", "DMG cap"], qualifier: "≈" },
  { id: "amplify", short: "Amplify", family: "cap", labels: ["Amplification", "Amplify"] },
  { id: "echo", short: "Echo", family: "cap", labels: ["Bonus damage (upper bound)", "Echo"], qualifier: "≤" },
  { id: "supp", short: "DMG supp.", family: "cap", labels: ["Supplemental damage", "Supplemental"] },
  { id: "boostn", short: "Weapon boost", family: "other", labels: ["Normal skill boost from weapons"] },
  { id: "boosto", short: "Weapon Ω boost", family: "other", labels: ["Omega skill boost from weapons"] },
  { id: "encounter", short: "Encounter", family: "other", labels: ["Encounter boost"] },
  { id: "reserve", short: "Reserve", family: "other", labels: ["Reserve boost"] },
  { id: "equip", short: "Equip. ATK", family: "other", labels: ["Equipment ATK"] },
];

const byLabel = new Map(STAT_KINDS.flatMap((k) => k.labels.map((l) => [l, k] as const)));

/** The registered kind for an engine or Proven label, if the meanings agree. */
export const kindOf = (label: string): StatKind | undefined => byLabel.get(label);

/** Display order of the boost grid. */
export const ORDER = STAT_KINDS.map((k) => k.id);
