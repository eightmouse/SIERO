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

export interface Goal { kind: Code<"GoalKind">; amount: number | null; times: number | null; status: string | null; /** The type of skill to use. */ skill?: string | null; listed: number | null; reached: boolean | null }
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
  const text = words(CODES.GoalKind[g.kind]).replace("{status}", g.status ?? "A certain debuff").replace(/skills$/, g.skill ? `${g.skill} skills` : "skills");
  const filled = g.amount === null ? upper(text.replace("{amount} ", "")) : count(text.replace("{amount}", number(g.amount)), g.amount);
  return g.times && g.times > 1 ? `${filled}, ${g.times} times` : filled;
}
/** What it asks for: "5 debuffs", "12 hits or 3M skill DMG". A goal SIERO couldn't read keeps its own wording. */
export const asks = (n: Need) => upper(n.goals.map((g) => goal(g, n.clause)).join(words(CODES.Combine[n.combine])) || n.clause || "Raid condition");

const once = (t: Trigger) => words(CODES.TriggerKind[t.kind]).replace(/\{(value|from|to|text)\}/g, (_, k: "value" | "from" | "to" | "text") => String(t[k] ?? "?"));
const lower = (s: string) => s.replace(/^./, (c) => c.toLowerCase());
/** "At 70% and 20% HP, at full charge diamonds" */
function occasions(all: Trigger[]) {
  const hp = [...new Set(all.filter((t) => t.kind === "hp_pct" && t.value !== null).map((t) => `${t.value}%`))];
  const rest = all.filter((t) => t.kind !== "hp_pct").map(once).filter((t) => !t.includes("?"));
  return [...(hp.length ? [`At ${hp.join(" and ")} HP`] : []), ...new Set(rest)].map((t, i) => (i ? lower(t) : t)).join(", ");
}
/** Every occasion. Null if SIERO doesn't know when it comes. */
export const comes = (n: Need) => occasions(n.triggers) || null;
/** For a tile. The icon and the window say the rest. */
export function briefly(n: Need): string | null {
  const hp = n.triggers.filter((t) => t.kind === "hp_pct");
  if (n.triggers.every((t) => t.kind === "standing")) return null;
  return hp.length ? occasions(hp) + (hp.length < n.triggers.length ? ", …" : "") : comes(n);
}
/** The same, phase by phase. Null if there is only one. */
export function phases(n: Need): string | null {
  const all = [...new Set(n.triggers.map((t) => t.phase))];
  return all.length < 2 ? null : all.map((p) => `${p === null ? "Phase not known" : `Phase ${p}`}: ${lower(occasions(n.triggers.filter((t) => t.phase === p)))}`).join(" · ");
}
export const window = (n: Need) => words(CODES.Within[n.within]);
export const fits = (n: Need) => words(CODES.NeedFit[n.fit]);
export const lacking = (n: Need) => n.fit === "short" || n.fit === "none_listed";
/** A known condition on the whole skill, not on a part of it. */
const conditional = (n: Need) => n.answers.some((a) => a.limits.includes("has_condition"));
/** What the skills that count have together, for each goal. */
export const listed = (n: Need) => n.goals.map((g) => `${goal(g, n.clause)}: ${g.listed === null ? "SIERO can't compare this" : `the team lists ${number(g.listed)}${conditional(n) ? " without a condition" : ""}`}`);

/** The team can do something about it, or clearly can't. The others stay behind "more". */
const comparable = (n: Need) => n.fit !== "not_calculated" && n.fit !== "not_read";
/** The needs with a tile of their own, in the order of the raid. If there are too many, those the team lacks stay.
 *  One that a check already shows keeps its tile. */
export function front(needs: Need[], most = 3): Need[] {
  const kept = needs.filter(comparable);
  const chosen = new Set([...kept.filter(lacking), ...kept.filter((n) => !lacking(n))].slice(0, most));
  const shown = needs.filter((n) => chosen.has(n) || n.check !== null), rest = needs.filter((n) => !shown.includes(n));
  // A single one left says more by itself.
  return rest.length === 1 ? needs : shown;
}
/** The checks these needs stand in for. */
export const replaced = (needs: Need[]) => new Set(needs.flatMap((n) => (n.check === null ? [] : [n.check])));
/** The tile for everything that isn't in front. */
export function more(needs: Need[], shown: Need[]) {
  const rest = needs.filter((n) => !shown.includes(n));
  if (!rest.length) return null;
  const damage = rest.every((n) => n.fit === "not_calculated" && n.goals.some((g) => g.kind.includes("damage")));
  const what = damage ? "damage goal" : "raid condition";
  return {
    first: needs.indexOf(rest[0]),
    label: `${rest.length}${shown.length ? " more" : ""} ${what}s`,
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

const tidy = (s: string) => s.replace(/[.:\s]+$/, "");
/** The part SIERO can't evaluate. If the skill counts, the rest of it does. */
function unread(a: Answer): string[] {
  if (!a.limits.includes("conditions_not_read")) return [];
  const texts = a.conditions.flatMap((c) => c.text ?? []);
  const what = texts.length ? `“${tidy(texts[0])}”${texts.length > 1 ? ` and ${texts.length - 1} more` : ""}` : a.counts ? "a part of it" : "it";
  return [`${a.counts ? "SIERO leaves out" : "Not counted: SIERO can't evaluate"} ${what}`];
}

/** What a player has to know about one skill, the most useful first. */
export function facts(a: Answer, needs: Need[]): string[] {
  const has = (l: Answer["limits"][number]) => a.limits.includes(l), say = (l: Answer["limits"][number]) => has(l) ? [words(CODES.AnswerLimit[l])] : [];
  const also = a.also_for.flatMap((key) => needs.filter((n) => n.key === key)).map((n) => [asks(n), lower(comes(n) ?? "")].filter(Boolean).join(" "));
  return [
    ...(has("foe_immune") || a.immune_statuses.length ? [`The foe is immune to ${a.immune_statuses.join(", ") || "it"}`] : []),
    ...(has("one_use") ? [] : a.cooldown === null ? say("cooldown_not_known") : [`Comes back after ${a.cooldown} turn${a.cooldown === 1 ? "" : "s"}`]),
    ...say("one_use"),
    ...(a.ready_in ? [`First ready after ${a.ready_in} turn${a.ready_in === 1 ? "" : "s"}`] : say("delayed_at_start")),
    ...unread(a),
    ...(has("conditions_not_read") ? [] : a.conditions.map((c) => (c.text ? `Condition: ${tidy(c.text)}` : words(CODES.NeedConditionKind[c.kind])))),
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
  if (needed.length === 1) return `Without ${needed[0]}, the rest isn't enough.`;
  if (needed.length) return `Without any one of these, the rest isn't enough: ${needed.join(", ")}.`;
  if (n.spare) return "If any one of these skills isn't ready, the others are still enough.";
  if (n.fit === "none_listed") return "SIERO found no skill for this in the team. That doesn't mean the raid can't be cleared.";
  if (n.fit === "some_listed") return "SIERO can't say whether this is enough.";
  if (n.with_conditions === true) return "It would be enough if the skills with a condition work too.";
  if (n.with_conditions === false) return "Even with the skills that have a condition it wouldn't be enough.";
  return null;
}
/** What SIERO can't tell about this need. What holds for all of them is in `general`. */
export function unknowns(n: Need): string[] {
  const has = (l: Need["limits"][number]) => n.limits.includes(l);
  return [
    ...(n.answers.some((a) => a.counts && a.limits.includes("conditions_not_read")) ? ["SIERO counts only the part of a skill it can evaluate."] : []),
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
  const time = window(n) && ` ${lower(window(n))}`;
  const from = [...new Set(n.answers.filter((a) => a.counts).slice(0, 3).map(who))];
  const body = n.fit === "not_calculated" ? "SIERO doesn't calculate this." : n.fit === "not_read" ? "SIERO can't check this."
    : [`${fits(n)}${from.length ? `: ${from.join(", ")}` : ""}.`, backup(n)].filter(Boolean).join(" ");
  return `${head}${time}. ${body}`;
}
