/**
 * What a raid asks for and which skills of the team fit, in player words. The engine reports all of it
 * (`evaluation.needs`, see docs/encounter-needs.md). Nothing is added up, compared or worked out here.
 *
 * It says what fits. It never says that a skill will be ready, land or be enough in the fight.
 */
import type contract from "./evaluation.contract";
import { CODES } from "./presentation";

type Codes = (typeof contract)["codes"];
type Code<K extends keyof Codes> = Codes[K][number];

export interface Goal { kind: Code<"GoalKind">; amount: number | null; times: number | null; status: string | null; listed: number | null; reached: boolean | null }
export interface Trigger { kind: Code<"TriggerKind">; value: number | null; from: number | null; to: number | null; phase: number | null; text: string | null }
export interface Answer {
  source: { kind: string; id: string; name: string | null; ability: string | null; position: number | null };
  /** What counts towards the goal. Null isn't zero. */
  amount: number | null;
  unit: Code<"Unit"> | null;
  cooldown: number | null;
  ready_in: number | null;
  conditions: { kind: Code<"NeedConditionKind">; text: string | null }[];
  counts: boolean;
  /** Without it, the rest isn't enough. */
  essential: boolean | null;
  also_for: string[];
  immune_statuses: string[];
  limits: Code<"AnswerLimit">[];
}
export interface Need {
  key: string;
  within: Code<"Within">;
  /** Separate occasions. Empty if SIERO doesn't know when it comes. */
  triggers: Trigger[];
  answers_to: string | null;
  clause: string | null;
  combine: Code<"Combine">;
  goals: Goal[];
  /** The index in `checks` of the same requirement. */
  check: number | null;
  fit: Code<"NeedFit">;
  with_conditions: boolean | null;
  spare: boolean | null;
  answers: Answer[];
  limits: Code<"NeedLimit">[];
}
export type NeedsCoverage = Code<"NeedsCoverage">;

const words = (entry: { place: string; words: string } | { hidden: string } | "pending") => (entry !== "pending" && "words" in entry ? entry.words : "");
const upper = (s: string) => s.replace(/^./, (c) => c.toUpperCase());
const number = (n: number) => (n >= 10_000 ? n.toLocaleString("en-US", { notation: "compact", maximumFractionDigits: 3 }) : n.toLocaleString("en-US"));
/** "1 hits" reads "1 hit". */
const count = (text: string, n: number | null) => (n === 1 ? text.replace(/s( in one hit)?$/, "$1") : text);

function goal(g: Goal, clause: string | null) {
  if (g.kind === "other" && clause) return clause;
  const text = words(CODES.GoalKind[g.kind]).replace("{status}", g.status ?? "A certain debuff");
  const filled = g.amount === null ? upper(text.replace("{amount} ", "")) : count(text.replace("{amount}", number(g.amount)), g.amount);
  return g.times && g.times > 1 ? `${filled}, ${g.times} times` : filled;
}
/** What it asks for: "5 debuffs", "12 hits or 3M skill DMG". A goal SIERO couldn't read keeps its own wording. */
export const asks = (n: Need) => upper(n.goals.map((g) => goal(g, n.clause)).join(words(CODES.Combine[n.combine])) || n.clause || "Raid condition");

const once = (t: Trigger) => words(CODES.TriggerKind[t.kind]).replace(/\{(value|from|to|text)\}/g, (_, k: "value" | "from" | "to" | "text") => String(t[k] ?? "?"));
/** Every occasion. Null if SIERO doesn't know when it comes. */
export function comes(n: Need, phases = false): string | null {
  const all = n.triggers.map((t) => once(t) + (phases && t.phase ? ` (phase ${t.phase})` : "")).filter((t) => !t.includes("?"));
  return all.length ? [...new Set(all)].map((t, i) => (i ? t.replace(/^./, (c) => c.toLowerCase()) : t)).join(", ") : null;
}
export const window = (n: Need) => words(CODES.Within[n.within]);
export const fits = (n: Need) => words(CODES.NeedFit[n.fit]);
export const lacking = (n: Need) => n.fit === "short" || n.fit === "none_listed";
/** What the skills that count have together, for each goal. */
export const listed = (n: Need) => n.goals.map((g) => `${goal(g, n.clause)}: ${g.listed === null ? "SIERO can't compare this" : `the team lists ${number(g.listed)}${n.answers.some((a) => a.conditions.length) ? " without a condition" : ""}`}`);

/** The team can do something about it, or clearly can't. The others stay behind "more". */
const comparable = (n: Need) => n.fit !== "not_calculated" && n.fit !== "not_read";
/** The needs to show first, in the order of the raid. If there are too many, those the team lacks stay. */
export function front(needs: Need[], most = 3): Need[] {
  const kept = needs.filter(comparable);
  const chosen = new Set([...kept.filter(lacking), ...kept.filter((n) => !lacking(n))].slice(0, most));
  return kept.filter((n) => chosen.has(n));
}
/** The checks a need stands in for. A damage check keeps its own tile. */
export const replaced = (needs: Need[]) => new Set(needs.filter(comparable).flatMap((n) => (n.check === null ? [] : [n.check])));
/** The tile for everything that isn't in front. */
export function more(needs: Need[], shown: Need[]) {
  const rest = needs.filter((n) => !shown.includes(n));
  if (!rest.length) return null;
  const damage = rest.every((n) => n.fit === "not_calculated" && n.goals.every((g) => g.kind.includes("damage")));
  const what = damage ? "damage goal" : "raid condition";
  return {
    first: needs.indexOf(rest[0]),
    label: `${rest.length}${shown.length ? " more" : ""} ${what}${rest.length === 1 ? "" : "s"}`,
    status: damage ? "SIERO doesn't calculate damage" : rest.some(lacking) ? words(CODES.NeedFit.short) : rest.some(comparable) ? "Open to see them" : "Not checked",
  };
}

const who = (a: Answer) => (a.source.kind === "class" ? "your MC" : a.source.name ?? "an ally");
export const skill = (a: Answer) => a.source.ability ?? "A skill";
/** What it gives towards the goal. One use of a skill needs no number. */
export function gives(a: Answer, n: Need) {
  if (a.amount === null || !a.unit) return "";
  const what = a.unit !== "skills" ? words(CODES.Unit[a.unit]) : n.goals.some((g) => g.kind === "dispel") ? "dispels" : "";
  return what && count(`${number(a.amount)} ${what}`, a.amount);
}

/** What a player has to know about one skill, the most useful first. */
export function facts(a: Answer, needs: Need[]): string[] {
  const has = (l: Answer["limits"][number]) => a.limits.includes(l), say = (l: Answer["limits"][number]) => has(l) ? [words(CODES.AnswerLimit[l])] : [];
  const also = a.also_for.flatMap((key) => needs.filter((n) => n.key === key)).map((n) => [asks(n), comes(n)?.replace(/^./, (c) => c.toLowerCase())].filter(Boolean).join(" "));
  return [
    ...(has("foe_immune") || a.immune_statuses.length ? [`The foe is immune to ${a.immune_statuses.join(", ") || "it"}`] : []),
    ...(a.cooldown === null ? say("cooldown_not_known") : has("one_use") ? [] : [`Comes back after ${a.cooldown} turn${a.cooldown === 1 ? "" : "s"}`]),
    ...say("one_use"),
    ...(a.ready_in ? [`First ready after ${a.ready_in} turn${a.ready_in === 1 ? "" : "s"}`] : say("delayed_at_start")),
    ...a.conditions.map((c) => (c.text ? `Condition: ${c.text}` : words(CODES.NeedConditionKind[c.kind]))),
    ...say("conditions_not_read"),
    ...(has("linked_cooldown") ? [words(CODES.AnswerLimit.linked_cooldown) + (a.counts ? "" : ", so SIERO counts only one of them")] : []),
    ...say("unlock_not_confirmed"),
    ...(also.length ? [`Also fits: ${also.join("; ")}`] : []),
  ];
}

const COUNTING: Partial<Record<Goal["kind"], string>> = {
  hit_count: "Normal attacks may count as well. SIERO counts skill hits only.",
  debuffs_landed: "SIERO counts the same debuff once, even from two characters.",
};
const IMMUNITY = "SIERO doesn't know whether the foe is immune to some of these debuffs.";

/** Whether there is another way. */
export function backup(n: Need): string | null {
  const needed = n.answers.filter((a) => a.essential).map((a) => `${who(a)}'s ${skill(a)}`);
  if (needed.length) return `Without ${needed.join(" or ")}, the rest isn't enough.`;
  if (n.spare) return "If any one of these skills isn't ready, the others are still enough.";
  if (n.fit === "none_listed") return "SIERO found no skill for this in the team. That doesn't mean the raid can't be cleared.";
  if (!n.answers.some((a) => a.conditions.length)) return null;
  if (n.with_conditions === true) return "It would be enough if the skills with a condition work too.";
  if (n.with_conditions === false) return "Even with the skills that have a condition it wouldn't be enough.";
  return null;
}
/** What SIERO can't tell about this need. What holds for all of them is in `general`. */
export function unknowns(n: Need): string[] {
  const has = (l: Need["limits"][number]) => n.limits.includes(l);
  return [
    ...(has("combination_not_stated") ? [words(CODES.NeedLimit.combination_not_stated)] : []),
    ...(has("counting_not_stated") ? n.goals.flatMap((g) => COUNTING[g.kind] ?? []) : []),
    ...(n.answers.length && has("landing_not_verified") ? [words(CODES.NeedLimit.landing_not_verified)] : []),
    ...(n.answers.some((a) => a.limits.includes("immunity_not_known")) ? [IMMUNITY] : []),
  ];
}
/** Said once under all needs. */
export function general(needs: Need[], coverage: NeedsCoverage | undefined): string[] {
  const assumed = [...new Set(needs.flatMap((n) => n.answers).filter((a) => a.limits.includes("level_assumed")).map(who))];
  return [
    ...(coverage ? [words(CODES.NeedsCoverage[coverage])] : []),
    ...(["timing_not_verified", "other_ways_not_counted"] as const).filter((l) => needs.some((n) => n.answers.length && n.limits.includes(l))).map((l) => words(CODES.NeedLimit[l])),
    ...(assumed.length ? [`Cooldowns count at a level you haven't confirmed for ${assumed.join(", ")}.`] : []),
  ].filter(Boolean);
}
/** One need in one or two sentences, for the hint and the overview. */
export function brief(n: Need): string {
  const head = [comes(n) ?? "", asks(n)].filter(Boolean).join(": ");
  const time = window(n) && ` ${window(n).replace(/^./, (c) => c.toLowerCase())}`;
  const from = [...new Set(n.answers.filter((a) => a.counts).slice(0, 3).map(who))];
  const body = n.fit === "not_calculated" ? "SIERO doesn't calculate this." : n.fit === "not_read" ? "SIERO can't check this."
    : [`${fits(n)}${from.length ? `: ${from.join(", ")}` : ""}.`, backup(n)].filter(Boolean).join(" ");
  return `${head}${time}. ${body}`;
}
