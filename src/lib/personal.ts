/**
 * Teams from the player's own Inventory: the two commands, their answers, and the words for
 * every code in them. The contract is in docs/p5-contract.md, "Teams from the registered Inventory".
 * Nothing is worked out here. A code without words shows a plain fallback, never a guess.
 */
import { invoke } from "@tauri-apps/api/core";
import type { Generated, Plan } from "./api";
import type { Field, Kind } from "./inventory";
import type { Decider, Result, Worth } from "./worth";

export interface Support { id: string; uncap: number }
export interface ClassChoice { id: string; name: string; weapons: string[]; own: string[]; /** Keys of the skills it can equip. */ options: string[] }
export interface SkillChoice { key: string; name: string; /** false: it can never change a team. */ counts: boolean }
export interface SupportChoice { id: string; name: string; element: string; uncaps: number[]; lending: Lending }
/** `from_uncap`: the stars from which a copy has this slot. 0 when no limit is known. `optional`: a copy counts without it. */
export interface WeaponSkill { slot: number; from_uncap: number; key: string; upgrade: number; unlock_level: number; name: string; optional: boolean }
export interface ClassEquipmentOption {
  id: string;
  name: string;
  slot: "manatura";
  classes: string[];
  source: string;
  effects: "unsupported" | "partial";
}
type OpeningElement = "fire" | "water" | "earth" | "wind" | "light" | "dark";
export interface ClassEquipmentOpening {
  action?: "mc_normal_attack" | "no_mc_normal_attack";
  target?: "single_raid_foe" | "other";
  crest?: { element: OpeningElement; count: number };
}
export type ClassEquipmentOpeningAssessment =
  | { status: "counted"; hits: number; element: OpeningElement; recipient: "single_raid_foe"; charge_bar_cost: 0 }
  | { status: "withheld"; reason: "class_not_confirmed" | "needs_normal_plan" | "action_unknown" | "no_normal_attack"
      | "target_unverified" | "crest_unknown" | "crest_element_mismatch" | "invalid_crest_count" | "below_crest_threshold" };
export type ClassEquipmentChoice = { mode: "empty" } | { mode: "automatic" } | { mode: "specific"; id: string; opening?: ClassEquipmentOpening };
export type ClassEquipmentOwnership = "owned" | "absent" | "unknown";
export type ClassEquipmentProblem = "unknown_option" | "incompatible_class" | "class_locked" | "no_compatible_class" | "ownership_unknown" | "not_owned";
export interface ClassEquipmentDecision {
  choice: ClassEquipmentChoice;
  equipped: (ClassEquipmentOption & { ownership: "owned" }) | null;
  compatible: { id: string; ownership: ClassEquipmentOwnership }[];
  /** Packet evidence for a stated opening only. It is outside raid checks and ranking. */
  opening?: ClassEquipmentOpeningAssessment;
}
export interface Choices { class_equipment: ClassEquipmentOption[]; classes: ClassChoice[]; skills: SkillChoice[]; supports: SupportChoice[]; weapon_skills: Record<string, WeaponSkill[]> }

export interface Known { unlocked: string[]; locked: string[] }
export type Standing = "confirmed" | "not_confirmed";
/** Whether friends can set the summon as support. SIERO only picks checked ones by itself. */
export type Lending = "checked" | "not_checked";
export interface Lent extends Support { name: string; origin: "borrowed" }
/** Where a team can have an empty place. The sub aura slots are apart from the four sub summons. */
export type Place = Kind | "sub_aura";
/** Places of one kind that stay empty. The four numbers are copies that aren't in the team. For `sub_aura`, `not_supported` also
 *  counts usable summons with a sub aura SIERO can't evaluate. */
export interface OpenPlaces { kind: Place; count: number; why: "nothing_left" | "none_helps"; to_settle: number; not_supported: number; spare: number; /** Usable, but a weapon of the team keeps them out. */ equip_limit: number }
export interface Wish {
  raid: string;
  plan: Plan;
  progression: "current" | "obtainable";
  /** What the player said they have or don't have. Everything else is unknown: it may be used, and is then reported as
   *  not confirmed. */
  available: { classes?: Known; skills?: Known };
  /** Left out: not stated. */
  sub_aura_slots?: boolean;
  class?: string;
  class_equipment?: ClassEquipmentChoice;
  /** By name. They need a class. */
  skills?: string[];
  support?: Support;
  /** By copy, with the item they were stated for. */
  weapon_skills?: Record<string, { item_id: string; skills: Record<string, string> }>;
}

type JobGap = "unknown_class" | "no_class_skills" | "too_many_skills" | { repeated_skill: string } | { not_an_option: string } | { unlock_not_confirmed: string };
type SkillGap = { not_stated: number } | { unknown: number } | { no_values: number };
type Unsupported = "rarity" | "element" | "transcended" | "only_transcended_values" | { series: string } | "selectable_skills" | "unread_skills"
  | "no_readable_skill" | "skill_condition" | "no_attack" | "missing_from_facts" | { stated_skills: SkillGap[] };
type Gap = { unconfirmed: Field } | { no_values_at_uncap: number } | { no_values_at_level: number } | { level_cap_unknown: number }
  | { uncap_unknown_at_level: number } | { no_values_at_skill_level: number };
export type EquipRule = "ultima" | "celestial" | "destroyer" | "bahamut" | "hollowsky" | "opus_draconic" | "provenance_draconic";
interface Kept { rule: EquipRule; uid: string }
type Shortfall = "characters" | "equipment" | "protection" | "plan" | "route" | "search_limit" | "request";
export type Limit = "transcendence_not_supported" | "transcendence_unknown" | "transcendence_left_out" | "anklet_skill_left_out" | "skill_left_out" | "skills_assumed" | "level_not_stated" | "plus_marks_not_modelled" | "awakening_not_modelled" | "extras_not_modelled";
/** `text` is for diagnostics. No screen shows it. */
interface Attempt { class: string; why: Shortfall; text: string }
type Blocker = "uid_out_of_range" | "duplicate_copy" | "missing_from_inventory_catalog" | "missing_from_engine_catalog" | "not_registerable" | "unsupported_catalog_maximum"
  | { conflict: Field } | "incomplete_transcendence" | "unsupported_skill_sp" | { unresolved_weapon_options: number[] };
export type Refusal = "unsupported_encounter" | "no_class_given" | "too_many_classes" | { classes: [string, JobGap[]][] } | "no_support_given" | "unknown_support"
  | { support_unsupported: Unsupported[] } | { support_uncap: number[] } | "support_element" | "support_aura" | "support_not_allowed" | { required_weapon: number } | { weapon_skills: number }
  | { class_equipment: ClassEquipmentProblem }
  | { too_few: { kind: Kind; usable: number; needed: number } } | "no_main_summon" | { no_team: Attempt[] } | { search_limited: Attempt[] };

export interface Setting { value: number; basis: "confirmed" | { assumed: { unverified: number | null } } | { upgrade: { from: number } } | { lowered: { from: number } } }
/** One selectable skill of a weapon in the team. `assumed`: not stated, picked by SIERO from the skills it supports.
 *  `left_out`: on the weapon, but not counted. Its key and name are null when nobody knows which one it is. */
export interface UsedSkill { slot: number; key: string | null; name: string | null; basis: "confirmed" | "assumed" | "left_out" }
export const SKILL_BASIS: Record<UsedSkill["basis"], string> = { confirmed: "yours", assumed: "SIERO's pick", left_out: "not counted" };
export type Fate =
  | { outcome: "selected"; /** Within the team's characters, weapons or summons. */ position: number; standing: "confirmed" | "lowered" | "assumed" | "unresolved" | "upgrade";
      uncap: Setting; level: Setting | null; skill_level: Setting | null; limits: Limit[]; /** Only for weapons with skills to choose. */ weapon_skills?: UsedSkill[]; /** Only for weapons and the player's own summons. */ worth?: Worth }
  | { outcome: "not_chosen" | "not_shortlisted" | "spare_summon" | "other_element"; /** The weapons of the team that keep it out, each once. Missing if none does. */ equip_limit?: Kept[] }
  | { outcome: "no_current_profile"; gaps: Gap[] }
  | { outcome: "unusable"; why: "skills_not_stated" | { unsupported: Unsupported[] } | { contradictory: Field[] } | { withheld: Blocker[] } };
export type Registered = { kind: Kind; uid: string; item_id: string } & Fate;

export interface Personal {
  class_equipment?: ClassEquipmentDecision;
  inventory_revision: string;
  request: { jobs: { id: string; skills: string[] }[]; support: Support | null; sub_aura_slots: boolean };
  /** The summon to borrow. The player doesn't own it, and it may not be in their support list. */
  support: (Lent & { lending: Lending }) | null;
  /** Empty for a full team. */
  open_places: OpenPlaces[];
  /** What else could be borrowed, the best one first. */
  other_supports: Lent[];
  /** The class and skills of the team. "not_confirmed": the player hasn't said that they have it. null without a team. */
  package: { class: { id: string; unlock: Standing }; skills: { key: string; name: string; unlock: Standing }[] } | null;
  sub_aura_slots_stated: boolean;
  compared: { packages: number; packages_searched: number; supports: number; supports_searched: number; left_out: boolean };
  same_classes: { id: string; unlock: Standing }[];
  /** Copies whose stated skills were left out, because the item is another one now, or gone. */
  ignored_weapon_skills: string[];
  refused_classes: { class: string; why: JobGap[] }[];
  copies: Registered[];
}
/** Exactly one of `team` and `refusal` is set. */
export interface Reply { team: Generated | null; refusal: Refusal | null; personal: Personal }

export const teamChoices = () => invoke<Choices>("team_choices");
export const inventoryTeam = (wish: Wish) => invoke<Reply>("inventory_team", { wish });

/** The name of a code, whether it stands alone or carries data. */
export const codeOf = (code: string | object): string => (typeof code === "string" ? code : Object.keys(code)[0] ?? "");
const dataOf = (code: string | object): unknown => (typeof code === "string" ? undefined : Object.values(code)[0]);

// ---- copies SIERO can't use ----

const NOT_JUDGED = "That says nothing about how good it is.";
type Code<T> = T extends string ? T : T extends object ? keyof T & string : never;
/** The first one that applies is shown. `no_readable_skill` comes first, because it stands for the others. */
const UNSUPPORTED: Record<Code<Unsupported>, string> = {
  no_readable_skill: `SIERO can't evaluate any skill of this weapon yet, so it isn't used in teams. ${NOT_JUDGED}`,
  series: `SIERO doesn't support this weapon family yet, so it isn't used in teams. ${NOT_JUDGED}`,
  selectable_skills: `SIERO can't use this weapon's selectable skills yet, so it isn't used in teams. ${NOT_JUDGED}`,
  unread_skills: `SIERO can't evaluate all of this weapon's skills yet, so it isn't used in teams. ${NOT_JUDGED}`,
  skill_condition: `One of this weapon's skills has a condition SIERO can't check yet, so it isn't used in teams. ${NOT_JUDGED}`,
  stated_skills: "The skills you chose for this weapon don't match what SIERO knows about it. Check them in your Inventory.",
  transcended: `SIERO can't use transcended copies of this item yet. ${NOT_JUDGED}`,
  only_transcended_values: `SIERO only has values for the finished transcendence of this item, so it isn't used in teams. ${NOT_JUDGED}`,
  rarity: "SIERO only builds teams from SSR items for now.",
  element: `SIERO can't use an item without one fixed element yet. ${NOT_JUDGED}`,
  no_attack: `SIERO has no ATK value for this item, so it isn't used in teams. ${NOT_JUDGED}`,
  missing_from_facts: `SIERO has no evaluated data for this item yet, so it isn't used in teams. ${NOT_JUDGED}`,
};
const GAPS: Record<Code<Gap>, string> = {
  unconfirmed: "A recorded value of this copy isn't confirmed. Confirm its progression in your Inventory.",
  no_values_at_uncap: "SIERO has no values for this copy's uncap.",
  no_values_at_level: "SIERO has no values for this copy's level.",
  level_cap_unknown: "SIERO needs this copy's level to use it. Add it in your Inventory.",
  uncap_unknown_at_level: "This copy's level is recorded, but its uncap isn't. Add the uncap in your Inventory.",
  no_values_at_skill_level: "SIERO has no values for this copy's skill level.",
};

const MISMATCH = "SIERO can't match this copy to its game data safely, so it leaves it out.";
const BLOCKED: Record<Code<Blocker>, string> = {
  conflict: "This copy's recorded values can't belong together. Check them in your Inventory.",
  incomplete_transcendence: `SIERO can't use a copy whose transcendence isn't finished yet. ${NOT_JUDGED}`,
  unsupported_skill_sp: `SIERO can't use this copy's recorded skill points yet. ${NOT_JUDGED}`,
  unresolved_weapon_options: `SIERO can't use this weapon's selectable skills yet, so it isn't used in teams. ${NOT_JUDGED}`,
  uid_out_of_range: MISMATCH, duplicate_copy: MISMATCH, missing_from_inventory_catalog: MISMATCH,
  missing_from_engine_catalog: MISMATCH, not_registerable: MISMATCH, unsupported_catalog_maximum: MISMATCH,
};

/** Why a copy can't be used, or null if it can. `fix`: something the player can state.
 *  `choosable`: its skills can be chosen in the Inventory. */
export function unusable(copy: Fate, choosable = false): { text: string; fix: boolean } | null {
  if (copy.outcome === "no_current_profile") {
    const code = codeOf(copy.gaps[0] ?? "") as Code<Gap>;
    return { text: GAPS[code] ?? "SIERO can't establish this copy's progression.", fix: code === "unconfirmed" || code === "uncap_unknown_at_level" || code === "level_cap_unknown" };
  }
  if (copy.outcome !== "unusable") return null;
  const ASK = { text: "Say which skills this weapon has. SIERO needs all of them to use it.", fix: true };
  if (copy.why === "skills_not_stated") return ASK;
  if ("unsupported" in copy.why) {
    const only = copy.why.unsupported.length === 1 ? copy.why.unsupported[0] : "";
    if (typeof only === "object" && "stated_skills" in only && only.stated_skills.every((s) => "not_stated" in s)) return ASK;
    const codes = copy.why.unsupported.map(codeOf);
    const first = (Object.keys(UNSUPPORTED) as Code<Unsupported>[]).find((c) => codes.includes(c));
    return { text: first ? UNSUPPORTED[first] : "SIERO can't use this item yet.", fix: first === "stated_skills" };
  }
  if ("contradictory" in copy.why) return { text: BLOCKED.conflict, fix: true };
  // Once they are stated, SIERO also uses a copy whose transcendence is under way.
  if (choosable && copy.why.withheld.some((w) => codeOf(w) === "unresolved_weapon_options")) return ASK;
  const code = codeOf(copy.why.withheld[0] ?? "") as Code<Blocker>;
  return { text: BLOCKED[code] ?? MISMATCH, fix: code === "conflict" };
}

// ---- assumed progression ----

/** Two of them describe the game data, and leave nothing of a copy out. */
export const LIMITS: Record<Limit, string> = {
  transcendence_unknown: "transcendence not specified",
  transcendence_left_out: "what transcendence adds",
  anklet_skill_left_out: "what an anklet adds",
  skill_left_out: "one of its skills",
  skills_assumed: "",
  transcendence_not_supported: "",
  level_not_stated: "",
  plus_marks_not_modelled: "plus marks",
  awakening_not_modelled: "awakening",
  extras_not_modelled: "other recorded bonuses",
};
type Used = Extract<Fate, { outcome: "selected" }>;
/** What a copy was counted with, in a team or in its place. */
type Counted = Pick<Used, "standing" | "uncap" | "level" | "skill_level" | "limits">;
/** What a copy has that its team doesn't count. */
export const uncounted = (copy: Counted): string =>
  (["skill_left_out", "anklet_skill_left_out", "plus_marks_not_modelled", "awakening_not_modelled", "extras_not_modelled"] as const).filter((l) => copy.limits.includes(l)).map((l) => LIMITS[l]).join(", ");
const assumed = (s: Setting | null) => !!s && typeof s.basis === "object" && "assumed" in s.basis;
/** Only values the engine assumed in the evaluated answer. */
export function assumption(copy: Counted): string {
  return [assumed(copy.uncap) && `${copy.uncap.value}★`, assumed(copy.level) && `Lv ${copy.level!.value}`, assumed(copy.skill_level) && `SL ${copy.skill_level!.value}`]
    .filter(Boolean).join(" · ");
}

/** Upgrades retain the observed starting value supplied by the engine. */
export function progressionUpgrade(copy: Counted): string {
  const label = (setting: Setting | null, format: (value: number) => string) =>
    setting && typeof setting.basis === "object" && "upgrade" in setting.basis
      ? `${format(setting.basis.upgrade.from)} → ${format(setting.value)}` : "";
  return [label(copy.uncap, (n) => `${n}★`), label(copy.level, (n) => `Lv ${n}`), label(copy.skill_level, (n) => `SL ${n}`)]
    .filter(Boolean).join(" · ");
}

export const restsOnProgress = (c: Counted) => assumption(c) !== "";
/** What a copy counts at when that is less than it has, or "". SIERO only has values for some states. */
export function below(c: Counted): string {
  const from = (s: Setting | null) => (s && typeof s.basis === "object" && "lowered" in s.basis ? s.basis.lowered.from : null);
  const over = c.limits.includes("transcendence_left_out"), level = from(c.level), skill = from(c.skill_level);
  return [over ? `${c.uncap.value}★` : from(c.uncap) !== null && `${c.uncap.value}★ instead of ${from(c.uncap)}★`, !over && level !== null && `Lv ${c.level!.value} instead of ${level}`,
    skill !== null && `SL ${c.skill_level!.value} instead of ${skill}`].filter(Boolean).join(" · ");
}

// ---- equip limits ----

/** What the game lets into a party once. */
const ONCE: Record<EquipRule, string> = {
  ultima: "Atma or Ultima",
  celestial: "Celestial",
  destroyer: "Destroyer",
  bahamut: "Bahamut",
  hollowsky: "Hollowsky",
  opus_draconic: "Dark Opus or Draconic",
  provenance_draconic: "Draconic or Draconic Provenance",
};
/** Why a usable copy can't join the team, or "" if no limit applies. It is a rule of the game and doesn't say that the copy would have helped.
 *  `named` gives the name of a weapon in the team. */
export function keptOut(copy: Fate, named: (uid: string) => string): string {
  if (!("equip_limit" in copy) || !copy.equip_limit) return "";
  return copy.equip_limit.map((k) => `Only one ${ONCE[k.rule]} weapon fits in a party, and ${named(k.uid)} is already in it.`).join(" ");
}

// ---- open places ----

const ONE: Record<Place, string> = { character: "sub ally", weapon: "weapon", summon: "sub summon", sub_aura: "sub aura" };
/** "2 weapon places are open." */
export const openCount = (o: OpenPlaces) => `${o.count} ${ONE[o.kind]} ${o.kind === "sub_aura" ? "slot" : "place"}${o.count === 1 ? " is" : "s are"} open`;
/** Why the places stay open and what the player can do. Nothing here says that no better piece exists. */
export function openWords(o: OpenPlaces, element: string): string[] {
  const slot = o.kind === "sub_aura", kind: Kind = o.kind === "sub_aura" ? "summon" : o.kind, el = element && element[0].toUpperCase() + element.slice(1);
  // Summons of any element fit, and some weapons. Only characters are all of the raid's element.
  const of = `your ${el && kind === "character" ? `${el} ` : ""}${MANY[kind]}`, left = o.to_settle + o.not_supported + o.spare + o.equip_limit;
  return [
    slot && o.why === "none_helps" ? "SIERO found no other summon of yours with a sub aura it can count for this team." : o.why === "none_helps" ? `SIERO found no other ${kind} of yours that improves this team.` : o.equip_limit ? `Every ${kind} SIERO can use is in the team or kept out by an equip limit.` : left ? `Every ${kind} SIERO can use is already in the team.` : `You haven't registered any other ${el && kind === "character" ? `${el} ` : ""}${kind}${el && kind === "weapon" ? ` SIERO can count for ${el}` : ""}.`,
    o.equip_limit ? `${o.equip_limit} of ${of} can't join because of an equip limit.` : "",
    o.to_settle ? `${o.to_settle} of ${of} ${o.to_settle === 1 ? "needs" : "need"} something from you first. See the list below.` : "",
    o.not_supported ? `SIERO can't evaluate ${slot ? "the sub aura of " : ""}${o.not_supported} of ${of} yet.` : "",
    o.spare ? `${o.spare} ${o.spare === 1 ? "is a further copy" : "are further copies"} of a summon SIERO already looked at.` : "",
    `Fill ${slot ? (o.count === 1 ? "the slot" : "the slots") : o.count === 1 ? "the place" : "the places"} with your own choice in the game.${kind === "weapon" ? " A weapon SIERO can't evaluate may also take something away, such as HP." : ""}`,
  ].filter(Boolean);
}

// ---- no team ----

/** Where the player can do something about it. */
export type Remedy = "classes" | "skills" | "battle" | "inventory" | "raids" | null;
export interface Answer { title: string; text: string; list?: string[]; remedy: Remedy }

const SHORT: Record<Shortfall, string> = {
  characters: "Fewer than three characters bring a skill that counts for this fight.",
  equipment: "No main weapon, grid and summons boost ATK together.",
  protection: "The fight needs protection or healing for the whole party, and none of the characters or classes SIERO can use here brings it.",
  plan: "No team fits the chosen strategy. Another one may work.",
  route: "No team has both a way to attack and what the fight asks for.",
  search_limit: "SIERO stopped looking before it found a team.",
  request: "These choices can't be combined.",
};
const MANY: Record<Kind, string> = { character: "characters", weapon: "weapons", summon: "summons" };

export function refusalWords(code: Refusal, raid: string, empty = false): Answer {
  const data = dataOf(code), reasons = () => [...new Set((data as Attempt[]).map((a) => SHORT[a.why] ?? SHORT.request))];
  switch (codeOf(code) as Code<Refusal>) {
    case "class_equipment": return { title: "Class equipment unavailable", text: "SIERO could not use the requested class equipment with this account and class selection.", remedy: "classes" };
    case "no_class_given": return { title: "No class left to use", text: "Every class SIERO could use here is marked as one you don't have.", remedy: "classes" };
    case "no_support_given": return { title: "No friend's summon to recommend", text: `SIERO can't evaluate any friend's summon for ${raid} yet.`, remedy: "raids" };
    case "support_element": return { title: "No matching friend's summon", text: `This friend's summon doesn't have the element SIERO needs for ${raid}.`, remedy: null };
    case "support_aura": case "support_unsupported": case "unknown_support": return { title: "This friend's summon can't be used yet", text: "SIERO can't evaluate its main aura.", remedy: null };
    case "support_not_allowed": return { title: "This summon can't be a support summon", text: "The game doesn't let friends set it as support. SIERO can pick another one.", remedy: null };
    case "support_uncap": return { title: "This friend's summon needs another uncap", text: `SIERO has values for it at ${(data as number[]).map((n) => `${n}★`).join(", ")} only.`, remedy: null };
    case "classes": return { title: "These class skills can't be used", text: "They are marked as ones you don't have, or the class can't equip them.", remedy: "skills" };
    case "too_many_classes": return { title: "Too many classes at once", text: "Choose one class, or let SIERO pick.", remedy: "battle" };
    case "too_few": {
      if (empty) return { title: "Your Inventory is empty", text: `Register your characters, weapons and summons first. SIERO builds a team for ${raid} from those only.`, remedy: "inventory" };
      const { kind, usable, needed } = data as { kind: Kind; usable: number; needed: number };
      return { title: `Not enough ${MANY[kind]} for this fight`, text: `SIERO needs at least ${needed} ${needed === 1 ? kind : MANY[kind]} of the right element that it can evaluate. Your Inventory has ${usable === 0 ? "none" : usable} so far.${kind === "character" ? " Versions of the same character count once." : ""} Nothing was filled in for you.`, remedy: "inventory" };
    }
    case "no_main_summon": return { title: "No main summon SIERO can use", text: "None of your summons of this element has a main aura that SIERO can evaluate and that boosts ATK.", remedy: "inventory" };
    case "no_team": return { title: "Your Inventory doesn't give a working team yet", text: `Nothing you've registered works for ${raid} yet:`, list: reasons(),
      // Only a chosen strategy gives this reason, never Auto.
      remedy: (data as Attempt[]).every((a) => a.why === "plan") ? "battle" : "inventory" };
    case "search_limited": return { title: "SIERO found no team, but didn't try everything", text: "A working team may still be in your Inventory. This doesn't mean something is missing.", list: reasons(), remedy: "battle" };
    case "weapon_skills": case "required_weapon": return { title: "One of your weapons has changed", text: "Its chosen skills no longer match your Inventory. Check them there.", remedy: "inventory" };
    case "unsupported_encounter": return { title: "Builder not available for this raid", text: `SIERO can't build a team for ${raid} yet.`, remedy: "raids" };
    default: return { title: "No team", text: "SIERO couldn't build a team from this.", remedy: null };
  }
}

/** How the team is with another piece in the place. The rest is in worth.ts. */
export const VERDICT: Record<Result, string> = { no_team: "No working team", other_strategy: "Other strategy", weaker: "Weaker", same: "As good", stronger: "Better here" };

/** What a change of one piece makes better or worse, as the end of a sentence. ATK and HP are told with their numbers. */
export const DIFFERS: Record<Exclude<Decider, "attack" | "hp">, { better: string; worse: string }> = {
  raid_routes: { better: "the team's tools reach more of the raid's goals", worse: "the team's tools reach fewer of the raid's goals" },
  raid_hits: { better: "the team gets closer to the skill hits the raid asks for", worse: "the team stays further from the skill hits the raid asks for" },
  raid_checks: { better: "the team covers more of what the raid checks for", worse: "the team covers less of what the raid checks for" },
  plan_assist: { better: "the characters work together better for this strategy", worse: "the characters work together less well for this strategy" },
  contributors: { better: "more front characters add something this raid or strategy uses", worse: "fewer front characters add something this raid or strategy uses" },
  plan_support: { better: "the weapons and summons support this strategy better", worse: "the weapons and summons no longer support this strategy" },
  protection_and_healing: { better: "the team has both protection and healing", worse: "the team no longer has both protection and healing" },
  plan_depth: { better: "the team has more tools for this strategy", worse: "the team has fewer tools for this strategy" },
  plan_resource: { better: "the team has more of what drives this strategy", worse: "the team has less of what drives this strategy" },
  flat_hp: { better: "each ally gains more flat max HP", worse: "each ally gains less flat max HP" },
};
/** `plan_resource` is something else in each strategy. */
export const RESOURCE: Record<string, { better: string; worse: string }> = {
  "Charge Attack": { better: "there is more charge bar gain", worse: "there is less charge bar gain" },
  "Normal Attack": { better: "attacks split into more hits", worse: "attacks split into fewer hits" },
};

/** Every code with words here, for scripts/check-presentation.mjs. */
export const WORDED = { Unsupported: UNSUPPORTED, Gap: GAPS, Limit: LIMITS, Shortfall: SHORT, Blocker: BLOCKED, EquipRule: ONCE, SkillBasis: SKILL_BASIS, Verdict: VERDICT, Criterion: { ...DIFFERS, attack: "", hp: "" } };
