// Everything the engine can report needs an entry in src/lib/presentation.ts.
//   node scripts/check-presentation.mjs [--decided] [responses.json ...]
// Response files hold app results as { name: { Ok: result } }, like the ones check_p44 writes.
// With --decided, entries that are still pending fail too.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import contract from "../src/lib/evaluation.contract.ts";
import { CODES, FIELDS, LABELS, NAMED_LABELS } from "../src/lib/presentation.ts";
import { ABOUT } from "../src/lib/drawbacks.ts";
import { refusalWords, WORDED as PERSONAL } from "../src/lib/personal.ts";
import { contributor, kindOf } from "../src/lib/stats.ts";
import { worded } from "../src/lib/words.ts";

const args = process.argv.slice(2);
const files = args.filter((a) => a !== "--decided");
const problems = new Set();

function same(what, engine, listed) {
  for (const x of engine) if (!listed.includes(x)) problems.add(`No disposition for the ${what} "${x}"`);
  for (const x of listed) if (!engine.includes(x)) problems.add(`The engine has no ${what} "${x}"`);
}
same("field", contract.fields, Object.keys(FIELDS));
same("label", contract.labels, Object.keys(LABELS));
same("group", Object.keys(contract.codes), Object.keys(CODES));
for (const [name, codes] of Object.entries(contract.codes)) same(name, codes, Object.keys(CODES[name] ?? {}));

// A reply about the player's Inventory has its own codes and words.
const WORDED = { ...PERSONAL, Drawback: ABOUT };
for (const [name, words] of Object.entries(WORDED)) same(`Inventory ${name}`, contract.personal[name], Object.keys(words));
/** Read by the interface, but without a table of words. Refusal is checked below. A new group has to be put in one of the two. */
const READ = ["Basis", "ClassGap", "Field", "Lending", "Open", "Origin", "Outcome", "Place", "Refusal", "SkillGap", "Standing", "Unlock", "Unusable"];
same("Inventory group", Object.keys(contract.personal), [...Object.keys(WORDED), ...READ]);
for (const code of contract.personal.Refusal) {
  const { title } = refusalWords({ [code]: code === "too_few" ? { kind: "weapon", usable: 0, needed: 1 } : [] }, "a raid");
  if (title === "No team") problems.add(`No words for the refusal "${code}"`);
}

/** The disposition of a label has to agree with what Details really does with it. */
function checkLabel(label) {
  const shown = LABELS[label] ?? NAMED_LABELS.find(([pattern]) => pattern.test(label))?.[1];
  if (!shown) return problems.add(`No disposition for the label "${label}"`);
  const stat = kindOf(label)?.id ?? (contributor({ label, value: 1 }) && "boost");
  if (shown.stat !== stat) problems.add(`Details shows "${label}" as ${stat ?? "nothing"}, and its disposition says ${shown.stat ?? "otherwise"}`);
}
[...contract.labels, ...contract.named_labels].forEach(checkLabel);

/** Which codes a field of the evaluation uses. */
const ENUMS = {
  "effects[].status": "Status", "effects[].reason": "Reason", "effects[].domain": "Domain", "effects[].credit": "Credit",
  "effects[].timing": "Timing", "effects[].certainty": "Certainty", "effects[].influence": "Influence",
  "effects[].detail.kind": "DetailKind",
  "effects[].source.kind": "SourceKind", "effects[].stated.unit": "Unit",
  "effects[].recipients.kind": "RecipientKind", "effects[].recipients.members[].kind": "SourceKind",
  "effects[].conditions[].kind": "ConditionKind", "effects[].conditions[].state": "ConditionState",
  "effects[].conditions[].operator": "Operator", "effects[].conditions[].unit": "Unit",
  "domains[].domain": "Domain", "domains[].unit": "Unit", "domains[].certainty": "Certainty", "domains[].influence": "Influence",
  "domains[].coverage": "Coverage", "domains[].reason": "Reason",
  "assets[].kind": "SourceKind", "assets[].coverage": "Coverage", "assets[].gaps[]": "AssetGap", "assets[].standing": "Standing",
  "checks[].kind": "CheckKind", "checks[].unit": "Unit", "checks[].state": "CheckState",
  "needs_coverage": "NeedsCoverage", "needs[].fit": "NeedFit", "needs[].combine": "Combine", "needs[].within": "Within", "needs[].limits[]": "NeedLimit",
  "needs[].triggers[].kind": "TriggerKind", "needs[].goals[].kind": "GoalKind", "needs[].goals[].unit": "Unit",
  "needs[].answers[].source.kind": "SourceKind", "needs[].answers[].unit": "Unit", "needs[].answers[].limits[]": "AnswerLimit",
  "needs[].answers[].conditions[].kind": "NeedConditionKind",
  "notices[].code": "NoticeCode", "notices[].subjects[].kind": "SourceKind",
  "reference.moment": "Moment", "coverage": "Coverage", "outside[]": "Outside",
};
for (const field of Object.keys(ENUMS)) assert(contract.fields.includes(`evaluation.${field}`), field);

function walk(value, at) {
  if (Array.isArray(value)) return value.forEach((v) => walk(v, `${at}[]`));
  if (value && typeof value === "object") return Object.entries(value).forEach(([k, v]) => walk(v, at ? `${at}.${k}` : k));
  // A missing object, such as `stated`, has no fields to list.
  if (value === null && contract.fields.some((f) => f.startsWith(`${at}.`))) return;
  if (!contract.fields.includes(at)) problems.add(`The contract doesn't list the field ${at}`);
  const name = at.startsWith("evaluation.") && ENUMS[at.slice("evaluation.".length)];
  if (name && value !== null && !contract.codes[name].includes(value)) problems.add(`The contract doesn't list ${name}.${value}`);
}
/** What isn't evaluated never looks like a zero. */
function checkEvaluation(evaluation, limits) {
  if (evaluation.version !== contract.version) problems.add(`Version ${evaluation.version} isn't the contract's ${contract.version}`);
  if (evaluation.notices.length !== limits.length) problems.add("A limitation has no notice");
  for (const e of evaluation.effects) {
    const named = [e.detail && [e.detail.kind, e.detail.value], ...e.conditions.map((c) => [c.kind, c.subject])].filter((n) => n?.[1]);
    for (const [kind, value] of named) {
      if (contract.values[kind] && !contract.values[kind].includes(value)) problems.add(`The contract doesn't list the ${kind} "${value}"`);
    }
    const open = e.status === "unsupported" || e.status === "unevaluated";
    if (open && (e.counted !== null || !e.reason)) problems.add(`${e.status} with a number or without a reason`);
    if (e.status === "inactive" && (!e.reason || (e.counted !== 0 && e.reason !== "not_unlocked"))) problems.add("inactive without a zero or a reason");
    const is = (state) => e.conditions.some((c) => c.state === state);
    if (e.status === "active" && (is("not_met") || is("unverified"))) problems.add("active with a condition that isn't met");
    if (e.status === "conditional" && !(is("not_met") || is("unverified") || is("assumed"))) problems.add("conditional without a condition");
  }
  for (const d of evaluation.domains) {
    const own = evaluation.effects.filter((e) => e.domain === d.domain);
    if (d.total !== null && d.base === 0 && own.length && own.every((e) => e.counted === null)) problems.add(`${d.domain} has a total that no effect supports`);
    if (d.total === null && (!d.reason || d.certainty !== "unverified")) problems.add(`${d.domain} has no total and no reason, or claims certainty`);
  }
}
let results = 0;
for (const file of files) {
  for (const { Ok: result } of Object.values(JSON.parse(readFileSync(file, "utf8")))) {
    if (!result) continue;
    results += 1;
    walk(result, "");
    result.details.forEach((d) => checkLabel(d.label));
    // The sentence about one configured copy lists its skill names.
    for (const { kind, message } of result.evidence) if (kind !== "skill" && !worded(message) && !/ #\d+ SL\d+: /.test(message)) problems.add(`No words for the sentence "${message}"`);
    if (result.evaluation) checkEvaluation(result.evaluation, result.limits);
  }
}
assert(!files.length || results > 0, "The given files hold no results");
const everything = [FIELDS, LABELS, ...Object.values(CODES)].flatMap(Object.values).concat(NAMED_LABELS.map(([, d]) => d));
const pending = everything.filter((d) => d === "pending").length;
const planned = everything.filter((d) => d.planned).length;
for (const [group, codes] of Object.entries(CODES)) for (const [code, d] of Object.entries(codes)) {
  if (d !== "pending" && !d.hidden && !d.words) problems.add(`${group}.${code} has a place and no words`);
}
if (args.includes("--decided") && pending) problems.add(`${pending} entries are still pending`);
assert.equal(problems.size, 0, [...problems].join("\n"));
console.log(`Every field, code and label has a disposition. ${pending} are pending, ${planned} not on a screen yet. ${results} results checked.`);
