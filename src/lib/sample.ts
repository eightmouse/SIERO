/**
 * Sample content for the interface while the team builder is being written.
 * Raid names, levels and elements are real; teams and numbers are illustrative.
 */

export type El = "fire" | "water" | "earth" | "wind" | "light" | "dark" | "none";
export type Ready = "g" | "a" | "x";

export interface Boss { name: string; key: string; el: El; lv: number; ready: Ready }
export interface Tier { lv: string; name: string; bosses: Boss[] }

const b = (name: string, key: string, el: El, lv: number, ready: Ready): Boss => ({ name, key, el, lv, ready });

/** Hardest first, so the list reads top-down like climbing. */
export const TIERS: Tier[] = [
  { lv: "Lv 250+", name: "Endgame", bosses: [
    b("Super Ultimate Bahamut", "super_ultimate_bahamut", "none", 300, "x"), b("Siegfried", "siegfried", "earth", 275, "x"),
    b("Mugen", "mugen", "fire", 275, "a"), b("Beelzebub", "beelzebub", "none", 250, "x"),
    b("Belial", "belial", "none", 250, "a"), b("Dark Rapture Zero", "dark_rapture_zero", "none", 250, "x")] },
  { lv: "Lv 200", name: "Six Dragons", bosses: [
    b("Wilnas", "wilnas", "fire", 200, "a"), b("Wamdus", "wamdus", "water", 200, "a"), b("Galleon", "galleon", "earth", 200, "x"),
    b("Ewiyar", "ewiyar", "wind", 200, "g"), b("Lu Woh", "lu_woh", "light", 200, "x"), b("Fediel", "fediel", "dark", 200, "a")] },
  { lv: "Lv 120", name: "Primal", bosses: [
    b("Shiva", "shiva", "fire", 120, "a"), b("Europa", "europa", "water", 120, "g"), b("Godsworn Alexiel", "godsworn_alexiel", "earth", 120, "a"),
    b("Grimnir", "grimnir", "wind", 120, "g"), b("Metatron", "metatron", "light", 120, "a"), b("Avatar", "avatar", "dark", 120, "g")] },
  { lv: "Lv 100", name: "Omega", bosses: [
    b("Colossus Omega", "colossus", "fire", 100, "g"), b("Leviathan Omega", "leviathan", "water", 100, "g"), b("Yggdrasil Omega", "yggdrasil", "earth", 100, "g"),
    b("Tiamat Omega", "tiamat", "wind", 100, "g"), b("Luminiera Omega", "luminiera", "light", 100, "g"), b("Celeste Omega", "celeste", "dark", 100, "a")] },
];

export const BOSSES = TIERS.flatMap((t) => t.bosses);
export const bossThumb = (key: string) => `battleraid_${key}_impossible.png`;
/** Wide key art, where we have it. */
export const BOSS_ART: Record<string, string> = { "tiamat-impossible": "tiamat_impossible_twitter.jpg" };

/** The element each one beats. */
export const BEATS: Record<El, string> = { fire: "Water", water: "Earth", earth: "Wind", wind: "Fire", light: "Dark", dark: "Light", none: "Your best" };
export const READY_TEXT: Record<Ready, [string, string]> = {
  g: ["You're ready", "Your collection covers this raid well."],
  a: ["Workable", "SIERO can build something, with a couple of gaps it will point out."],
  x: ["Not yet", "You're missing key pieces. SIERO can show what to work toward."],
};

/* ---------- the sample team (Tiamat Omega, Fire) ---------- */

export interface Member { code: string; name: string; role: string; img: string; line?: string; sub?: boolean; id?: string;
  /** Suggested awakening (Attack, Defense, Multiattack). */ awk?: "Attack" | "Defense" | "Multiattack" }

export const PARTY: Member[] = [
  { code: "MC", name: "Kengo", role: "Katana master", img: "t_kengo.png", line: "mc" },
  { code: "C1 · LEAD", name: "Zeta", role: "Attack lead", img: "t_zeta.png", awk: "Attack", id: "3040028000", line: "zeta" },
  { code: "C2", name: "Shiva", role: "Burst + dispel", img: "t_shiva.png", awk: "Multiattack", id: "3040196000", line: "shiva" },
  { code: "C3", name: "Michael", role: "Echo damage", img: "t_michael.png", awk: "Attack", id: "3040440000", line: "michael" },
  { code: "S1", name: "Percival", role: "Backup tank", img: "t_percival.png", awk: "Defense", id: "3040050000", sub: true },
  { code: "S2", name: "Yuel", role: "Revive buffs", img: "t_yuel.png", awk: "Defense", id: "3040006000", sub: true },
];

export const HEADLINE = {
  title: "Fire Omega, with Zeta leading the push",
  text: "Fire hits Wind for extra damage, and you own enough of it. Safe on full auto.",
};

export const NUMBERS = [
  { v: "96", u: "%", t: "Attack cap reached", s: "three Colossus Omega" },
  { v: "+50", u: "%", t: "Element advantage", s: "Fire against Wind" },
  { v: "3", u: "/3", t: "Debuffs covered", s: "Kengo and Shiva" },
  { v: "+6", u: "%", t: "Still on the table", s: "fill grid slot 9", hot: true },
];

export interface Weapon { id: string; name: string; tag: string; omega?: boolean; blob?: boolean; open?: boolean; uncap?: number; maxUncap?: number; sl?: number }
export const MAIN_WEAPON = { id: "1040913400", name: "Higurashi", note: "Illustrious · katana for Kengo", uncap: 4, maxUncap: 4, sl: 15, element: "fire" };
export const GRID: Weapon[] = [
  { id: "1040906400", name: "Ixaba", tag: "Katana ATK", uncap: 4, maxUncap: 5, sl: 15 },
  { id: "1040907500", name: "Ultima Blade", tag: "DMG cap", uncap: 5, maxUncap: 5, sl: 20 },
  { id: "1040904300", name: "Ameno Habakiri", tag: "Crit", uncap: 4, maxUncap: 5, sl: 15 },
  { id: "1040902700", name: "Colossus Blade Ω", tag: "Ω ATK", omega: true, uncap: 5, maxUncap: 5, sl: 20 },
  { id: "1040902700", name: "Colossus Blade Ω", tag: "Ω ATK", omega: true, uncap: 5, maxUncap: 5, sl: 20 },
  { id: "1040902700", name: "Colossus Blade Ω", tag: "Ω ATK", omega: true, uncap: 5, maxUncap: 5, sl: 20 },
  { id: "1040917100", name: "Sennen Goji", tag: "Katana DMG", uncap: 4, maxUncap: 4, sl: 15 },
  { id: "1040612700", name: "Fist of Destruction", tag: "HP", blob: true, uncap: 3, maxUncap: 4, sl: 10 },
  { id: "1040912600", name: "Heat of the Sun", tag: "+ Add", open: true, uncap: 0, maxUncap: 4, sl: 1 },
];
export const weaponArt = (id: string) => `wpn_${id}.png`;

export const GRID_ADDS = [
  { v: "96%", t: "Attack cap", s: "three Colossus Omega do the heavy lifting", fill: 96 },
  { v: "70%", t: "Damage cap", s: "Ultima Blade raises how high hits go", fill: 70 },
  { v: "3/3", t: "Debuffs", s: "covered by Kengo and Shiva", fill: 100, ok: true },
  { v: "OK", t: "HP for full auto", s: "Fist of Destruction keeps you safe", fill: 100, ok: true, good: true },
];

export interface Summon { id: string; role: string; name: string; note: string }
export const SUMMON_GROUPS: { label: string; size: "big" | "" | "ex"; items: Summon[] }[] = [
  { label: "Main & support", size: "big", items: [
    { id: "2040034000", role: "MAIN", name: "Colossus Omega", note: "Omega aura 140%" },
    { id: "2040094000", role: "SUPPORT", name: "Agni", note: "friend's summon" }] },
  { label: "Sub summons", size: "", items: [
    { id: "2040185000", role: "SUB", name: "Shiva", note: "call: burst" },
    { id: "2040306000", role: "SUB", name: "Michael", note: "sub aura" },
    { id: "2040398000", role: "SUB", name: "Wilnas", note: "call: ATK up" },
    { id: "2040125000", role: "SUB", name: "Prometheus", note: "call: debuff" }] },
  { label: "Extra subs", size: "ex", items: [
    { id: "2040338000", role: "EXTRA", name: "Surtr", note: "sub aura only" },
    { id: "2040021000", role: "EXTRA", name: "Athena", note: "sub aura only" }] },
];
export const summonArt = (id: string) => `summon_b_${id}.png`;

/* ---------- reasoning ---------- */

export const NEEDS = [
  { t: "Fire against Wind", s: "whole team" },
  { t: "Remove her ATK up", s: "Shiva" },
  { t: "3 debuffs", s: "Kengo + Shiva" },
  { t: "Survive big specials", s: "close, Yuel helps", warn: true },
];

export interface SlipLine { id: string; k: string; v: string; target: string; na?: boolean }
export const SLIP: SlipLine[] = [
  { id: "mc", k: "CLASS Kengo", v: "katana bonus", target: "mc" },
  { id: "zeta", k: "ZETA", v: "+20% ATK", target: "zeta" },
  { id: "shiva", k: "SHIVA", v: "dispel + burst", target: "shiva" },
  { id: "michael", k: "MICHAEL", v: "+30% echo", target: "michael" },
  { id: "grid", k: "GRID Omega ×3", v: "ATK cap 96%", target: "grid" },
  { id: "sum", k: "SUMMON Colossus Ω", v: "140% Omega", target: "sum" },
  { id: "slot", k: "SLOT 9", v: "open", target: "grid", na: true },
  { id: "michael3", k: "MICHAEL skill 3", v: "not calculated yet", target: "michael", na: true },
];

export const ALT_ART: Record<string, { name: string; img: string }> = {
  percival: { name: "Percival", img: "t_percival.png" },
  yuel: { name: "Yuel", img: "t_yuel.png" },
  metera: { name: "Metera", img: "t_metera.png" },
  wilnas: { name: "Wilnas", img: "t_wilnas.png" },
};

export interface Why {
  why: string;
  name: string;
  brings: [string, string][];
  /** [art key or class name, damage change or "no" when not owned] */
  alts: [string, string][];
  classes?: boolean;
}
export const WHY: Record<string, Why> = {
  mc: { why: "Kengo's katana bonus suits a katana grid. Rage IV and Armor Break cover two of the three debuffs this raid wants.", name: "Kengo",
    brings: [["+20%", "Katana weapon bonus"], ["2/3", "Debuffs he applies"], ["High", "Survivability"]],
    alts: [["Relic Buster", "−6%"], ["Chrysaor", "−11%"], ["Manadiver", "−14%"]], classes: true },
  zeta: { why: "Her team ATK buff stacks with your Omega grid instead of overlapping it. The biggest single boost you own for Fire.", name: "Zeta",
    brings: [["+20%", "Team ATK up"], ["+15%", "Her own damage cap"], ["31%", "Share of team damage"]],
    alts: [["percival", "−9%"], ["metera", "−12%"], ["wilnas", "no"]] },
  shiva: { why: "Tiamat buffs her own attack. Shiva removes it and bursts right after.", name: "Shiva",
    brings: [["Dispel", "Removes her ATK up"], ["+40%", "Burst after the dispel"], ["27%", "Share of team damage"]],
    alts: [["yuel", "−8%"], ["metera", "−11%"], ["wilnas", "no"]] },
  michael: { why: "Echo damage adds an extra hit to every attack, and nothing else in your team gives it.", name: "Michael",
    brings: [["+30%", "Echo damage"], ["?", "Skill 3 not calculated yet"], ["22%", "Share of team damage"]],
    alts: [["percival", "−14%"], ["metera", "−10%"], ["wilnas", "no"]] },
};

/* ---------- home ---------- */

export const COLLECTION_BY_ELEMENT = [
  { el: "fire", name: "Fire", chars: 34, weapons: 120, fill: 92 },
  { el: "water", name: "Water", chars: 21, weapons: 64, fill: 55 },
  { el: "earth", name: "Earth", chars: 18, weapons: 41, fill: 40 },
  { el: "wind", name: "Wind", chars: 25, weapons: 77, fill: 66 },
  { el: "light", name: "Light", chars: 19, weapons: 50, fill: 48 },
  { el: "dark", name: "Dark", chars: 15, weapons: 38, fill: 35 },
];

export const RECENT = [
  { ic: "✓", el: "fire", t: 'Saved "Tiamat farm"', s: "Fire Omega · Zeta lead", when: "2 d" },
  { ic: "⇪", el: "water", t: "Imported 38 screenshots", s: "12 new weapons, 2 new characters", when: "3 d" },
  { ic: "!", el: "warn", t: "Built a team for Wilnas", s: "Works, but 2 key pieces are missing", when: "5 d" },
  { ic: "↻", el: "wind", t: "Data pack updated", s: "Characters and weapons up to date", when: "1 w" },
  { ic: "★", el: "dark", t: "Built a team for Grimnir", s: "Fire · full auto OK", when: "1 w" },
];

/** What the sample build's grid and summons add, as the game's stats screen
 *  would show it. Only stats the build actually has are listed. */
export interface BuildStat { label: string; value: string; from: string; fill: number; group: "Attack" | "Limits" | "Survival" }
export const BUILD_STATS: BuildStat[] = [
  { group: "Attack", label: "Ω ATK", value: "+151%", from: "3× Colossus Blade Ω, boosted by Colossus Omega's 140% aura", fill: 92 },
  { group: "Attack", label: "Normal ATK", value: "+38%", from: "Higurashi, Sennen Goji", fill: 40 },
  { group: "Attack", label: "Element advantage", value: "+50%", from: "Fire against a Wind boss", fill: 50 },
  { group: "Attack", label: "Critical hit", value: "20% · ×1.5", from: "Ameno Habakiri", fill: 30 },
  { group: "Limits", label: "DMG cap", value: "+23%", from: "Ultima Blade (Gauph key), Ixaba", fill: 46 },
  { group: "Limits", label: "Attack cap", value: "96%", from: "How close the grid gets to the normal attack cap", fill: 96 },
  { group: "Survival", label: "HP", value: "+34%", from: "Fist of Destruction, Colossus Blade Ω", fill: 42 },
];
