/**
 * What the engine found when it changed one piece of the finished team: the words for `worth` in a selected copy.
 * The contract is in docs/p5-contract.md. Nothing is worked out here, and nothing here is about damage: `attack` is the
 * change of the ATK estimate SIERO ranks by. Only one piece was changed each time, so nothing here speaks for a new team.
 */
import type { EquipRule, Fate, Limit, Setting, UsedSkill } from "./personal";
import { CODES } from "./presentation";

export type Result = "no_team" | "other_strategy" | "weaker" | "same" | "stronger";
/** What settled the result. `plan_support`: whether the equipment supports the strategy, which comes before ATK. */
export type Decider = "plan_support" | "attack" | "hp" | "party";
export interface Change {
  /** Percent. Null if it can't be compared with the team's, as with another strategy. */
  attack: number | null;
  /** Percentage points of the HP boost. */
  hp: number | null;
  decided_by: Decider | null;
  totals: { domain: keyof typeof CODES.Domain; unit: keyof typeof CODES.Unit; from: number; to: number }[];
}
export interface Judged { result: Result; /** Only for another strategy. */ strategy?: string | null; change: Change | null }
export interface Alternative extends Judged {
  uid: string; item_id: string; name: string; standing: Extract<Fate, { outcome: "selected" }>["standing"];
  uncap: Setting; level: Setting | null; skill_level: Setting | null; limits: Limit[]; weapon_skills?: UsedSkill[];
}
export interface State { uncap: number; level: number | null; skill_level: number | null }
export interface Upgrade {
  /** true: the team counts the copy above what it is. false: it counts it as it is, and `to` is the highest state SIERO supports. */
  counted: boolean; from: State; to: State;
  /** Null when SIERO has no values for the state it would compare with. */
  result: Result | null; strategy?: string | null; change: Change | null; /** Why there are no values. */ gaps: unknown[];
}
export interface Worth {
  /** The team with the place left empty. Null for the main weapon and the main summon, which a team can't be without. */
  without: Judged | null;
  /** Up to three other items of the player's, the best one first. */
  alternatives: Alternative[];
  /** Every other item SIERO can use there. */
  compared: number;
  /** Other items an equip limit keeps out. */
  kept_out: number;
  equip_limit: { rule: EquipRule; uid: string }[];
  upgrade: Upgrade | null;
}

const number = new Intl.NumberFormat("en-US", { maximumFractionDigits: 1 });
const signed = new Intl.NumberFormat("en-US", { maximumFractionDigits: 1, signDisplay: "exceptZero" });
const points = (n: number) => `${number.format(Math.abs(n))} ${Math.abs(n) === 1 ? "point" : "points"}`;

/** "ATK -0.8% · HP boost -9.8 points". What stays the same isn't listed. */
export function changed(c: Change | null): string {
  if (!c) return "";
  return [c.attack && `ATK ${signed.format(c.attack)}%`, c.hp && `HP boost ${signed.format(c.hp)} ${Math.abs(c.hp) === 1 ? "point" : "points"}`].filter(Boolean).join(" · ");
}

/** What a change of one piece does to the team, as the end of a sentence that starts with that change. */
export function outcome(j: { result: Result | null; strategy?: string | null; change: Change | null }): string {
  const c = j.change, atk = c?.attack ?? 0, hp = c?.hp ?? 0;
  const also = hp ? ` The HP boost ${hp < 0 ? "falls" : "rises"} by ${points(hp)}.` : "";
  switch (j.result) {
    case "no_team": return "SIERO finds no working team.";
    case "other_strategy": return j.strategy ? `the team would fit ${j.strategy} instead of its own strategy.` : "the team would fit another strategy.";
    case "same": return `SIERO rates the team the same.${also}`;
    case "weaker": case "stronger": {
      const worse = j.result === "weaker";
      if (c?.decided_by === "plan_support") return `the weapons and summons ${worse ? "no longer support" : "support"} this strategy${worse ? "" : " better"}.${atk ? ` The ATK estimate ${atk < 0 ? "falls" : "rises"} by ${number.format(Math.abs(atk))}%.` : ""}${also}`;
      if (c?.decided_by === "hp" && hp) return `the HP boost ${hp < 0 ? "falls" : "rises"} by ${points(hp)}, and the ATK estimate stays the same.`;
      if (c?.decided_by === "attack" && atk) return `the ATK estimate ${atk < 0 ? "falls" : "rises"} by ${number.format(Math.abs(atk))}%.${also}`;
      return `SIERO rates the team ${worse ? "lower" : "higher"}.`;
    }
    default: return "";
  }
}

/** The team without the piece. */
export function without(w: Worth, kind: "weapon" | "summon"): string {
  return w.without ? `Without it, ${outcome(w.without)}` : `Every team needs a main ${kind}, so SIERO only compared it with others.`;
}

/** How much was compared for the place. It never says that nothing better exists. */
export function comparedWith(w: Worth, kind: "weapon" | "summon"): string {
  const n = w.alternatives.length;
  // Fewer than three are listed only when the rest gives no team.
  const more = !n ? " SIERO finds no working team with any of them." : n >= w.compared ? "" : n < 3 ? ` SIERO finds no working team with the ${w.compared - n === 1 ? "other one" : `other ${w.compared - n}`}.` : ` These are the best ${n}.`;
  const kept = w.kept_out ? `${w.kept_out} ${w.compared ? "more " : ""}${w.kept_out === 1 ? "is" : "are"} kept out by an equip limit.` : "";
  if (w.compared) return `Compared with ${w.compared} other ${w.compared === 1 ? kind : `${kind}s`} of yours.${more}${kept ? ` ${kept}` : ""}`;
  return kept ? `None of your other ${kind}s can go here. ${kept}` : `You have no other ${kind} that SIERO can use here.`;
}

/** Only what differs from the other state. */
const state = (s: State, than: State) => [s.uncap !== than.uncap && `${s.uncap}★`, s.level !== than.level && s.level !== null && `Lv ${s.level}`,
  s.skill_level !== than.skill_level && s.skill_level !== null && `SL ${s.skill_level}`].filter(Boolean).join(" · ");
/** What an upgrade changes for this team. */
export function upgradeWords(u: Upgrade): string {
  if (u.counted) {
    const now = `The team counts this copy at ${state(u.to, u.from)}. Yours is at ${state(u.from, u.to)}.`;
    if (!u.result) return `${now} SIERO has no values for it as it is now.`;
    return u.result === "same" ? `${now} The team is as good with it as it is.` : `${now} As it is now, ${outcome(u)}`;
  }
  const at = `At ${state(u.to, u.from)} instead of ${state(u.from, u.to)}`;
  return u.result ? `${at}, ${outcome(u)}` : `${at}, SIERO can't say what changes, because it has no values for that.`;
}

/** The totals that change, by the names of Details. */
export const totalsOf = (c: Change | null) => (c?.totals ?? []).map((t) => {
  const words = CODES.Domain[t.domain], name = typeof words === "object" && "words" in words && words.words ? words.words.replace("{specialty}", "Specialty").replace("{race}", "Race") : "Another effect";
  // The total of the damage cap leaves out rules of the game. Details explains it.
  const partly = t.domain === "damage_cap" ? " (incomplete)" : "";
  const u = CODES.Unit[t.unit], unit = t.unit === "percent" ? "%" : typeof u === "object" && "words" in u && u.words ? ` ${u.words}` : "";
  return { name: name + partly, from: `${number.format(t.from)}${unit}`, to: `${number.format(t.to)}${unit}` };
});
