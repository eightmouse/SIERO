/**
 * Where everything the engine reports appears, or why it doesn't.
 *
 * `evaluation.contract.ts` lists every field, code and Details label of a result, and the engine
 * writes it. Anything new without an entry here fails `npm run check` and
 * `scripts/check-presentation.mjs`, so nothing reaches a player's build unnoticed. This describes
 * the interface and changes nothing in it. Short labels, icons and qualifiers stay in `stats.ts`.
 * Proven summaries (`grid_stats`) are not part of it. See docs/details-presentation.md.
 */
import type contract from "./evaluation.contract";

type Contract = typeof contract;
type Codes = Contract["codes"];

/**
 * Where it appears, the reason it is left out on purpose, or `pending` while nobody has decided.
 * `stat` is the id of its kind in `stats.ts`, or "boost" for the weapon skill enhancements.
 */
export type Disposition = "team" | "details" | "reasoning" | "pending" | { stat: string } | { hidden: string };

const INTERNAL = { hidden: "For reviews and checks. It means nothing to a player." };
const REPEATED = { hidden: "The same information is shown from another field." };
const IN_TOTAL = { hidden: "Already part of a total in Details." };

export const FIELDS: Record<Contract["fields"][number], Disposition> = {
  "class": "team",
  "class_id": "team",
  "details[].condition": "details",
  "details[].group": "reasoning",
  "details[].label": "details",
  "details[].unit": "details",
  "details[].value": "details",
  "element": "reasoning",
  "encounter_digest": INTERNAL,
  "evaluated": "reasoning",
  "evaluation.assets[].copy_uid": "pending",
  "evaluation.assets[].counts.active": "pending",
  "evaluation.assets[].counts.conditional": "pending",
  "evaluation.assets[].counts.inactive": "pending",
  "evaluation.assets[].counts.unevaluated": "pending",
  "evaluation.assets[].counts.unsupported": "pending",
  "evaluation.assets[].coverage": "pending",
  "evaluation.assets[].gaps[]": "pending",
  "evaluation.assets[].id": "pending",
  "evaluation.assets[].kind": "pending",
  "evaluation.assets[].name": "pending",
  "evaluation.assets[].position": "pending",
  "evaluation.assets[].standing": "pending",
  "evaluation.checks[].available": "pending",
  "evaluation.checks[].clause": "pending",
  "evaluation.checks[].effects[]": "pending",
  "evaluation.checks[].kind": "pending",
  "evaluation.checks[].needed": "pending",
  "evaluation.checks[].required": "pending",
  "evaluation.checks[].state": "pending",
  "evaluation.checks[].unit": "pending",
  "evaluation.counts.active": "pending",
  "evaluation.counts.conditional": "pending",
  "evaluation.counts.inactive": "pending",
  "evaluation.counts.unevaluated": "pending",
  "evaluation.counts.unsupported": "pending",
  "evaluation.coverage": "pending",
  "evaluation.domains[].base": "pending",
  "evaluation.domains[].before_limit": "pending",
  "evaluation.domains[].certainty": "pending",
  "evaluation.domains[].counts.active": "pending",
  "evaluation.domains[].counts.conditional": "pending",
  "evaluation.domains[].counts.inactive": "pending",
  "evaluation.domains[].counts.unevaluated": "pending",
  "evaluation.domains[].counts.unsupported": "pending",
  "evaluation.domains[].coverage": "pending",
  "evaluation.domains[].domain": "pending",
  "evaluation.domains[].influence": "pending",
  "evaluation.domains[].label": "pending",
  "evaluation.domains[].over_limit": "pending",
  "evaluation.domains[].reason": "pending",
  "evaluation.domains[].total": "pending",
  "evaluation.domains[].unit": "pending",
  "evaluation.effects[].certainty": "pending",
  "evaluation.effects[].conditions[].kind": "pending",
  "evaluation.effects[].conditions[].operator": "pending",
  "evaluation.effects[].conditions[].state": "pending",
  "evaluation.effects[].conditions[].subject": "pending",
  "evaluation.effects[].conditions[].threshold": "pending",
  "evaluation.effects[].conditions[].unit": "pending",
  "evaluation.effects[].counted": "pending",
  "evaluation.effects[].credit": "pending",
  "evaluation.effects[].detail.kind": "pending",
  "evaluation.effects[].detail.value": "pending",
  "evaluation.effects[].domain": "pending",
  "evaluation.effects[].id": "pending",
  "evaluation.effects[].influence": "pending",
  "evaluation.effects[].outranked_by[]": "pending",
  "evaluation.effects[].reason": "pending",
  "evaluation.effects[].recipients.kind": "pending",
  "evaluation.effects[].recipients.members[].kind": "pending",
  "evaluation.effects[].recipients.members[].position": "pending",
  "evaluation.effects[].source.ability": "pending",
  "evaluation.effects[].source.id": "pending",
  "evaluation.effects[].source.kind": "pending",
  "evaluation.effects[].source.name": "pending",
  "evaluation.effects[].source.position": "pending",
  "evaluation.effects[].stated.unit": "pending",
  "evaluation.effects[].stated.value": "pending",
  "evaluation.effects[].status": "pending",
  "evaluation.effects[].timing": "pending",
  "evaluation.list_complete": "pending",
  "evaluation.notices[].code": "pending",
  "evaluation.notices[].subjects[].kind": "pending",
  "evaluation.notices[].subjects[].position": "pending",
  "evaluation.notices[].value": "pending",
  "evaluation.outside[]": "pending",
  "evaluation.reference.charge_attacks": "pending",
  "evaluation.reference.elemental_advantage": "pending",
  "evaluation.reference.hp": "pending",
  "evaluation.reference.moment": "pending",
  "evaluation.unassigned": "pending",
  "evaluation.version": INTERNAL,
  "evidence[].actor": "reasoning",
  "evidence[].actor_id": "reasoning",
  "evidence[].effects[]": "reasoning",
  "evidence[].id": "team",
  "evidence[].kind": "reasoning",
  "evidence[].message": "reasoning",
  "evidence[].skill": "reasoning",
  "evidence[].slot": "team",
  "evidence[].source": INTERNAL,
  "front[]": REPEATED,
  "inventory_label": "team",
  "limits[]": "reasoning",
  "priority[]": INTERNAL,
  "raid_id": "reasoning",
  "reasons[]": REPEATED,
  "reserves[]": REPEATED,
  "selections.characters[].copy_uid": INTERNAL,
  "selections.characters[].id": "team",
  "selections.characters[].name": "team",
  "selections.summons[].copy_uid": INTERNAL,
  "selections.summons[].id": "team",
  "selections.summons[].name": "team",
  "selections.weapons[].copy_uid": INTERNAL,
  "selections.weapons[].id": "team",
  "selections.weapons[].name": "team",
  "skills[]": "team",
  "strategy": "team",
  "summons[]": REPEATED,
  "weapons[]": REPEATED,
};

/** Details rows with a fixed label. */
export const LABELS: Record<Contract["labels"][number], Disposition> = {
  "Amplification": { stat: "amplify" },
  "Bonus damage (upper bound)": { stat: "echo" },
  "Buff removal tools": "reasoning",
  "Character ATK": { hidden: "Not calculated. Details keeps a place for damage and shows a dash there." },
  "Character HP": { hidden: "Not calculated. Details keeps a place for max HP and shows a dash there." },
  "DEF ignored": { stat: "defign" },
  "Damage cap (estimate)": { stat: "cap" },
  "Debuff target": "reasoning",
  "Distinct debuff families": "reasoning",
  "Double attack rate incl. base": { stat: "da" },
  "EX ATK": { stat: "ex" },
  "Elemental ATK": { stat: "elemental" },
  "Encounter boost": { stat: "boost" },
  "Enmity (estimate)": { stat: "enmity" },
  "Equipment ATK": { stat: "equip" },
  "Expected critical bonus": { stat: "crit" },
  "Hit target": "reasoning",
  "Listed skill hits": "reasoning",
  "Max HP modifier": { stat: "hp" },
  "Normal ATK": { stat: "atk" },
  "Normal skill boost from weapons": { stat: "boost" },
  "Odious ATK": { stat: "odious" },
  "Omega ATK": { stat: "omega" },
  "Omega skill boost from weapons": { stat: "boost" },
  "Reserve boost": { stat: "boost" },
  "Stamina": { stat: "stamina" },
  "Supplemental damage": { stat: "supp" },
  "Triple attack rate incl. base": { stat: "ta" },
  "Verified actions within window": "reasoning",
  "Window target": "reasoning",
};

/** Rows about one piece, by the shape of their label. The first match counts. */
export const NAMED_LABELS: [RegExp, Disposition][] = [
  [/^(Main|Support) · .+ · (normal|omega) weapon skill boost$/, { stat: "boost" }],
  [/^(Main|Support) · .+$/, IN_TOTAL],
  [/^Sub · .+ · advantage$/, { stat: "elemental" }],
  [/^Sub · .+ · (hp|damage cap)$/, IN_TOTAL],
  [/ #\d+ SL\d+ · sabre atk$/, { stat: "atk" }],
  [/ #\d+ SL\d+ · sabre hp$/, { stat: "hp" }],
  [/ #\d+ SL\d+ · chain cap$/, { stat: "cap" }],
  // Shown for the chosen weapon, in Grid & summons.
  [/ #\d+ SL\d+ · (atk|hp|double attack rate|triple attack rate|critical rate)$/, "team"],
  // Confirmed skill details, with the encounter in Reasoning.
  [/^.+ · .+ · [^·]+$/, "reasoning"],
];

/** What each code of `evaluation` becomes. The names players read are decided together with this. */
export const CODES: { [K in keyof Codes]: Record<Codes[K][number], Disposition> } = {
  AssetGap: {
    class_passives_not_listed: "pending", aura_not_listed: "pending", sub_aura_not_listed: "pending",
    transcendence_not_recorded: "pending", plus_marks_not_evaluated: "pending", awakening_not_evaluated: "pending",
    extras_not_evaluated: "pending",
  },
  Certainty: {
    stated: "pending", estimate: "pending", upper_bound: "pending", unverified: "pending",
  },
  CheckKind: {
    guard: "pending", skill_hits: "pending", debuffs: "pending", charge_attack_damage: "pending",
    skill_damage_reduced: "pending", weapon_skill_boost: "pending", skill_hits_in_one_turn: "pending",
    charge_attacks_or_skills_in_one_turn: "pending", debuffs_in_one_turn: "pending",
    normal_or_skill_hits_in_one_turn: "pending", dispels_in_one_turn: "pending", unread_requirement: "pending",
    other_raid_effect: "pending",
  },
  CheckState: {
    tools_available: "pending", tools_short: "pending", not_evaluated: "pending", unavailable: "pending",
    raid_effect: "pending",
  },
  ConditionKind: {
    triple_attack: "pending", critical_rate: "pending", main_weapon: "pending",
    level: "pending",
    element: "pending", elemental_advantage: "pending", hp: "pending", skill_boost: "pending", weapon_type: "pending",
    skill_family: "pending", same_skill_once: "pending", not_boosted: "pending", specialty: "pending",
    skill_use: "pending", text: "pending",
  },
  ConditionState: {
    met: "pending", not_met: "pending", assumed: "pending", unverified: "pending",
  },
  Coverage: {
    no_known_gaps: "pending", partial: "pending", none: "pending",
  },
  Credit: {
    amount: "pending", presence: "pending", reported: "pending",
  },
  DetailKind: {
    stat: "pending", element: "pending", status: "pending", option: "pending",
  },
  Domain: {
    normal_atk: "pending", omega_atk: "pending", ex_atk: "pending", odious_atk: "pending", elemental_atk: "pending",
    hp: "pending", double_attack_rate: "pending", triple_attack_rate: "pending", critical_rate: "pending",
    critical_damage: "pending", damage_cap: "pending", bonus_damage: "pending", supplemental_damage: "pending",
    damage_amplified: "pending", def_ignored: "pending", normal_skill_boost: "pending", omega_skill_boost: "pending",
    elemental_advantage: "pending", specialty_atk: "pending", specialty_hp: "pending", starting_charge_bar: "pending",
    skill_hits: "pending", dispel: "pending", debuffs: "pending", party_charge_bar: "pending",
    party_charge_attack_damage: "pending", own_charge_attack_damage: "pending", instant_charge: "pending",
    party_multiattack: "pending", guaranteed_triple_attack: "pending", multi_hit_attacks: "pending",
    party_bonus_damage: "pending", own_bonus_damage: "pending", bonus_damage_on_triple_attacks: "pending",
    protection: "pending", party_healing: "pending", charge_attack_damage: "pending",
    charge_attack_damage_cap: "pending", charge_attack_supplemental: "pending", charge_attack_bonus_damage: "pending",
    chain_burst_cap: "pending", skill_damage_cap: "pending", skill_damage_amplified: "pending", healing_cap: "pending",
    defense: "pending", debuff_resistance: "pending", charge_bar_gain: "pending", skill_reuse: "pending",
    odious_skill_boost: "pending", confirmed_detail: "pending", other: "pending",
  },
  Influence: {
    required: "pending", ranking: "pending", none: "pending",
  },
  Moment: {
    whole_kit: "pending",
  },
  NoticeCode: {
    tool_availability_only: "pending", raid_condition_unverified: "pending", raid_condition_not_read: "pending",
    raid_effects_not_evaluated: "pending", skills_delayed: "pending", front_lines_not_all_compared: "pending",
    equipment_not_all_compared: "pending", candidates_left_out: "pending", skill_hits_short: "pending",
    debuffs_short: "pending", charge_attack_damage_unverified: "pending", charge_attack_check_unavailable: "pending",
    limited_utility: "pending", no_party_charge_supplier: "pending", one_triple_attacker: "pending",
    no_attack_pairing: "pending", outside_mechanics: "pending", friend_summon_needed: "pending",
    base_abilities_only: "pending", sub_summons_shortlisted: "pending", no_readable_skill: "pending",
    reserves_shortlisted: "pending", transcendence_not_recorded: "pending", aura_text_unclear: "pending",
    sub_aura_slots_empty: "pending", wiki_test_inventory: "pending", confirmed_test_inventory: "pending",
    stated_with_input: "pending",
  },
  Operator: {
    is: "pending", at_least: "pending", below: "pending",
  },
  Outside: {
    character_atk: "pending", character_hp: "pending", damage_forecast: "pending", enemy_defense: "pending",
    enemy_actions: "pending", summon_calls: "pending", charge_attack_effects: "pending", skill_timing: "pending",
    position: "pending",
  },
  Reason: {
    side_not_published: "pending", stacking_not_evaluated: "pending",
    other_element: "pending", no_elemental_advantage: "pending", skill_boost_too_low: "pending",
    stronger_same_kind: "pending", nothing_to_count: "pending", full_hp: "pending", no_critical_rate: "pending",
    not_main_weapon: "pending", main_character_only: "pending", depends_on_battle: "pending",
    charge_attacks_off: "pending", no_recipient: "pending", not_unlocked: "pending", no_rule: "pending",
    amount_not_evaluated: "pending", front_line_not_counted: "pending", stacking_not_established: "pending",
    same_status_counted_once: "pending", unclear_text: "pending", nothing_read: "pending", unlock_not_proven: "pending",
    ambiguous_source: "pending", delayed_at_start: "pending",
  },
  RecipientKind: {
    element_allies: "pending", party: "pending", own: "pending", named: "pending", foe: "pending", unknown: "pending",
  },
  SourceKind: {
    class: "pending", character: "pending", reserve: "pending", weapon: "pending", main_summon: "pending",
    support_summon: "pending", sub_summon: "pending", encounter: "pending",
  },
  Standing: {
    confirmed: "pending", assumed: "pending", unresolved: "pending", upgrade: "pending",
  },
  Status: {
    active: "pending", inactive: "pending", conditional: "pending", unsupported: "pending", unevaluated: "pending",
  },
  Timing: {
    passive: "pending", skill_use: "pending", battle_start: "pending", unknown: "pending",
  },
  Unit: {
    percent: "pending", percent_per_weapon: "pending", coefficient: "pending", damage: "pending", hits: "pending",
    skills: "pending", statuses: "pending", activations: "pending", uses: "pending", buffs: "pending",
    weapons: "pending", allies: "pending",
  },
};
