/**
 * What the engine found when it changed one piece of the finished team: the words for `worth` in a selected copy.
 * The contract is in docs/p5-contract.md. Nothing is worked out here, and nothing here is about damage: `attack` is the
 * change of the ATK estimate SIERO ranks by. Only one piece was changed each time, so nothing here speaks for a new team.
 */
import { DIFFERS, RESOURCE, VERDICT, type EquipRule, type Fate, type Limit, type Personal, type Setting, type UsedSkill } from "./personal";
import { CODES } from "./presentation";
import type { Drawback } from "./drawbacks";

type Domain = keyof typeof CODES.Domain;
export type Result = "no_team" | "other_strategy" | "weaker" | "same" | "stronger";
/** What settled the result: the first thing in the ranking that differs. */
export type Decider = "raid_routes" | "raid_hits" | "raid_checks" | "plan_assist" | "contributors" | "plan_support" | "protection_and_healing" | "plan_depth" | "plan_resource" | "attack" | "hp" | "flat_hp";
export interface Change {
  /** Percent. Null if it can't be compared with the team's, as with another strategy. */
  attack: number | null;
  /** Percentage points of the HP boost. */
  hp: number | null;
  decided_by: Decider | null;
  /** Everything besides ATK and HP that gets better or worse, so a weaker alternative can show its advantage. */
  differs: { what: Exclude<Decider, "attack" | "hp">; better: boolean }[];
  totals: { domain: keyof typeof CODES.Domain; unit: keyof typeof CODES.Unit; from: number; to: number }[];
}
export interface Judged { result: Result; /** Only for another strategy. */ strategy?: string | null; change: Change | null }
export interface Alternative extends Judged {
  uid: string; item_id: string; name: string; standing: Extract<Fate, { outcome: "selected" }>["standing"];
  uncap: Setting; level: Setting | null; skill_level: Setting | null; limits: Limit[]; weapon_skills?: UsedSkill[];
  /** Drawbacks the comparison leaves out. With one on either side it is incomplete. */
  drawbacks?: Drawback[];
  /** Only for characters: the tools the team gains and loses. One kind can be in both, as with other debuffs. */
  tools?: { gains: Domain[]; loses: Domain[] };
}
/** For a front character. An empty place isn't judged, and a character's upgrades aren't either. */
export type Others = Pick<Worth, "alternatives" | "compared" | "kept_out">;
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
  /** Drawbacks of this piece that are left out. */
  drawbacks?: Drawback[];
  /** The request keeps this copy in the team. Then no alternative can be used as it is. */
  required?: boolean;
  /** Only for a required copy: what could take its place if it didn't have to stay. */
  if_not_required?: Alternative[];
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
      if (c?.decided_by && c.decided_by !== "attack" && c.decided_by !== "hp") return `${DIFFERS[c.decided_by][worse ? "worse" : "better"]}.`;
      if (c?.decided_by === "hp" && hp) return `the HP boost ${hp < 0 ? "falls" : "rises"} by ${points(hp)}, and the ATK estimate stays the same.`;
      if (c?.decided_by === "attack" && atk) return `the ATK estimate ${atk < 0 ? "falls" : "rises"} by ${number.format(Math.abs(atk))}%.${also}`;
      return `SIERO rates the team ${worse ? "lower" : "higher"}.`;
    }
    default: return "";
  }
}

/** The team without the piece. */
export function without(w: Worth, kind: "weapon" | "summon"): string {
  if (w.required) return w.without ? `It has to stay in the team. Only to compare: without it, ${outcome(w.without)}` : "It has to stay in the team.";
  return w.without ? `Without it, ${outcome(w.without)}` : `Every team needs a main ${kind}, so SIERO only compared it with others.`;
}

/** What was compared with the piece. For a copy that has to stay, none of it can be used as it is. */
export const othersOf = (w: Worth) => (w.required ? w.if_not_required ?? [] : w.alternatives);
/** The verdict on an alternative. It isn't settled while a drawback on either side is left out. */
export const verdict = (w: Worth, a: Alternative) => `${VERDICT[a.result]}${w.drawbacks?.length || a.drawbacks?.length ? ", not settled" : ""}`;

/** How much was compared for the place. It never says that nothing better exists. */
export function comparedWith(w: Worth, kind: "weapon" | "summon"): string {
  const n = othersOf(w).length;
  // Fewer than three are listed only when the rest gives no team.
  const more = !n ? " SIERO finds no working team with any of them." : n >= w.compared ? "" : n < 3 ? ` SIERO finds no working team with the ${w.compared - n === 1 ? "other one" : `other ${w.compared - n}`}.` : ` These are the best ${n}.`;
  const kept = w.kept_out ? `${w.kept_out} ${w.compared ? "more " : ""}${w.kept_out === 1 ? "is" : "are"} kept out by an equip limit.` : "";
  if (w.compared) return `Compared with ${w.compared} other ${w.compared === 1 ? kind : `${kind}s`} of yours.${more}${kept ? ` ${kept}` : ""}`;
  return kept ? `None of your other ${kind}s can go here. ${kept}` : `You have no other ${kind} that SIERO can use here.`;
}

/** What gets better or worse with an alternative, the deciding thing first. */
export const differences = (a: Judged, strategy: string) => (a.change?.differs ?? []).map((d) =>
  ({ better: d.better, text: ((d.what === "plan_resource" && RESOURCE[strategy]) || DIFFERS[d.what])[d.better ? "better" : "worse"] }));

/** The other characters for a front place. Undefined for the reserve, which isn't judged. */
export const othersFor = (p: Personal | null, place: number): Others | undefined =>
  p?.copies.flatMap((c) => (c.outcome === "selected" && c.kind === "character" && c.position === place && c.worth ? [c.worth as Others] : []))[0];

/** How many characters were compared. It never says that nobody better exists. */
export function comparedCharacters(o: Others): string {
  const n = o.alternatives.length, them = (k: number) => `${k} other character${k === 1 ? "" : "s"} of yours`;
  const kept = o.kept_out ? ` ${o.kept_out === 1 ? "One more is another version" : `${o.kept_out} more are other versions`} of a character in the team.` : "";
  if (!o.compared) return `You have no other character that SIERO can use here.${kept}`;
  const rest = o.compared - n;
  return `Compared with ${them(o.compared)}.${!n ? " SIERO finds no working team with any of them." : !rest ? "" : n < 3 ? ` SIERO finds no working team with the other ${rest === 1 ? "one" : rest}.` : ` These are the best ${n}.`}${kept}`;
}

const domain = (d: Domain) => { const words = CODES.Domain[d]; return typeof words === "object" && "words" in words && words.words ? words.words : "Another effect"; };
/** The tools the team gains, loses, or has in another form. */
export function toolWords(t: NonNullable<Alternative["tools"]>) {
  const both = t.gains.filter((d) => t.loses.includes(d)), only = (list: Domain[]) => list.filter((d) => !both.includes(d)).map(domain).join(" · ");
  return { gains: only(t.gains), loses: only(t.loses), other: both.map(domain).join(" · ") };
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
