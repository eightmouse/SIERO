import type { Evidence, Generated } from "../../lib/api";
import { brief as inShort, asks, briefly, fits, front, lacking, more, replaced, type Need } from "../../lib/encounter";
import { CODES } from "../../lib/presentation";
import { aura, effect, say, skillBoost, tool } from "../../lib/words";

/** What a piece brings. The note says why something isn't counted. */
export type Contribution = Evidence & { note?: string };

/** Passives for weapon skills that the engine's sentences leave out: those of front characters, and
 *  any that isn't counted because another one may not add up with it. */
function passives(build: Generated, id: string, name: string, position: number): Contribution[] {
  const front = position < 3;
  const found = (build.evaluation?.effects ?? []).filter((e) => (e.domain === "normal_skill_boost" || e.domain === "omega_skill_boost")
    && e.source.kind === (front ? "character" : "reserve") && e.source.position === position && e.stated);
  return ([["active", null], ["unevaluated", "stacking_not_established"]] as const).flatMap(([status, reason]) => {
    if (status === "active" && !front) return [];
    const own = found.filter((e) => e.status === status && (!reason || e.reason === reason));
    return [...new Set(own.map((e) => e.source.ability))].map((ability): Contribution => {
      const same = own.filter((e) => e.source.ability === ability);
      const families = same.flatMap((e) => e.conditions ?? []).filter((c) => c.kind === "skill_family").flatMap((c) => c.subject?.split("|") ?? []);
      const text = skillBoost(`${same[0].stated!.value}%`, [...new Set(families)]);
      return { kind: "skill", actor_id: id, actor: name, source: "Passive", skill: ability ?? "", effects: [reason ? `Not counted: ${text}` : text],
        note: reason ? "Another ally's passive raises the same weapon skills. SIERO counts the stronger one, because it isn't confirmed that they add up." : undefined };
    });
  });
}
/** The families don't fit on a narrow line. The full text opens below it. */
const short = (text: string) => text.replace(/^(Not counted: )?(\d+%) boost to .+ weapon skills$/, (_, not, n) => `${n} weapon skill boost${not ? ", not counted" : ""}`);

export function preview(item: Evidence) {
  if (item.kind !== "skill") {
    const grid = item.message.match(/Grid at full HP includes (.+)\.$/);
    if (grid) return ["Full HP", grid[1].replace("Omega ATK", "Ω ATK")];
    const main = item.message.match(/^(Main|Support) .+ supplies (\S+) (.+)\.$/);
    if (main) return [main[1], `${aura(main[3])} ${main[2]}`];
    const sub = item.message.match(/^(.+) provides the strongest recognized sub aura for (.+) \((.+)\)\.$/);
    return sub ? [sub[3], sub[1] + " · " + aura(sub[2])] : ["Info", say(item.message)];
  }
  const [first, ...rest] = item.effects;
  if (!first) return ["Skill", item.skill];
  const hits = first.match(/^(\d+) skill hits$/);
  const charge = first.match(/^party charge (\+\d+%)$/);
  const badge = hits ? hits[1] + " hits" : charge ? charge[1] : first.startsWith("party ") ? "All allies" :
    first.includes(" down") ? "Debuff" : "Skill";
  const label = hits ? "Skill DMG" : charge ? "Charge bar, all allies" : effect(first).replace(/, all allies$/, "");
  return [badge, [label, ...rest.map(effect)].join(" · ").replace(/^./, c => c.toUpperCase())];
}

/** A tile under "What this raid needs". `need` is the entry its window opens with. */
export type Tile = { label: string; status: string; message: string; checks?: string[]; need?: number; mark?: "missing" | "warn"; /** Stands for others and says nothing by itself. */ rest?: boolean };

/** Preserve engine order. The complete label and source are available on activation. */
export function brief(item: Evidence) {
  const [badge, full] = preview(item);
  const label = short(full);
  if (label.length <= 38) return [badge, label];
  const parts = label.split(/ · |, /);
  if (parts.length > 1 && parts[0].length <= 23) {
    return [badge, parts[0] + " +" + (parts.length - 1) + " more"];
  }
  return [badge, label.slice(0, 29).trimEnd() + "…"];
}

function warningSummary(warnings: string[]) {
  const lines = [...new Set(warnings)].map(w => {
    if (w.startsWith("One or more slots")) return "Someone adds little here";
    if (w.startsWith("Only personal charge")) return "No charge bar for all allies";
    if (w.startsWith("Normal damage depends")) return "Relies on one triple attacker";
    if (w.startsWith("Equipment search was limited")) return "Not every grid was compared";
    if (w.startsWith("Search limit reached")) return "Not every team was compared";
    if (w.startsWith("SIERO can't evaluate a downside")) return "Some boosts not counted";
    if (w.startsWith("No strong specialized")) return "No strong attack combination";
    return w.length > 29 ? w.slice(0, 28) + "…" : w;
  });
  return lines.length <= 3 ? lines : [...lines.slice(0, 2), "+" + (lines.length - 2) + " more in limitations"];
}

// P3 reports prose. Recognize its known labels only, never infer a successful check.
function requirement(message: string, build: Generated): Tile {
  const check = (label: string, status = "Not checked", ...checks: string[]) => ({ label, status, message: say(message), checks });
  const hit = message.match(/^Hit check (\d+)\./);
  const debuff = message.match(/^Debuff check (\d+)\./);
  if (hit || debuff) {
    const short = hit ? "Listed skill hits alone fall short of the hit check." : "Recognized debuff families fall short of this check.";
    return check(hit ? hit[1] + " hits" : debuff![1] + " debuffs",
      build.limits.includes(short) ? "Not enough in the team" : "In this team", hit ? "skill_hits" : "debuffs");
  }
  if (message.startsWith("Multi-target attacks")) {
    const guard = build.evidence.some(e => e.kind === "skill" &&
      e.effects.some(x => x === "party protection" || x === "party healing"));
    return check("Protection or healing", guard ? "In this team" : "Not checked");
  }
  const brings = message.match(/^Encounter tools include (.+?) \(/);
  if (brings) return check(tool(brings[1]), "In this team", "skill_hits_in_one_turn", "debuffs_in_one_turn", "dispels_in_one_turn",
    "charge_attacks_or_skills_in_one_turn", "normal_or_skill_hits_in_one_turn");
  if (message.startsWith("Skill damage is reduced")) return check("Skill DMG reduced", "While active");
  if (message.includes("The encounter adds")) return check("Weapon skills", "Raid boost");
  return check("Raid condition");
}

/** One line per limitation, in the words of the presentation registry. A code without words there,
 *  or a result without codes, keeps the engine's sentence, so nothing disappears. */
export function limitations(build: Generated) {
  const { characters, weapons, summons } = build.selections;
  const at: Record<string, { name: string }[]> = { character: characters, reserve: characters, weapon: weapons };
  const nameOf = (s: { kind: string; position: number | null }) => s.position === null ? undefined : (at[s.kind] ?? summons)[s.position]?.name;
  return build.limits.map((sentence, i) => {
    const notice = build.evaluation?.notices[i];
    const entry = notice && CODES.NoticeCode[notice.code];
    if (!notice || !entry || entry === "pending" || !("words" in entry)) return say(sentence);
    const names = [...new Set(notice.subjects.map(nameOf).filter(Boolean))].join(", ");
    const text = entry.words.replace("{name}", names || "{name}").replace("{value}", String(notice.value ?? "{value}"));
    return text.includes("{") ? say(sentence) : text;
  });
}

export function appraisal(build: Generated) {
  const skills = build.evidence.filter(e => e.kind === "skill");
  const messages = build.evidence.filter(e => e.kind !== "skill");
  const actors = [{ id: build.class_id, name: build.class }, ...build.selections.characters];
  const rows = actors.map(({ id, name }, index) => {
    const key = index === 0 ? "mc" : index <= 3 ? "c" + (index - 1) : "s" + (index - 1);
    const evidence: Contribution[] = skills.filter(e => e.actor_id === id);
    if (index) evidence.push(...passives(build, id, name, index - 1));
    const first = evidence[0]?.kind === "skill" ? evidence[0].effects[0] : undefined;
    const full = first ? effect(first) : index > 3 ? "Sub ally" : "No skill counted";
    return {
      heading: "What " + name + " brings",
      alternatives: index === 0 ? "Other classes you could use" : "Others you could use for " + name,
      id: key, name, k: index === 0 ? "CLASS " + name : name.toUpperCase(),
      // The line and the piece are narrow. "Self" stays, and the full text opens below the line.
      v: short(full).replace(/, all allies$/, ""), full,
      target: index <= 3 ? key : "", na: false, evidence,
    };
  });
  const equipment = (id: "grid" | "sum", name: string, v: string) => ({
    heading: id === "grid" ? "What the grid brings" : "What summons bring",
    alternatives: id === "grid" ? "Other grids you could use" : "Other summons you could use",
    id, name, k: name.toUpperCase(), v, full: v, target: id, na: false,
    evidence: messages.filter(e => e.kind === (id === "grid" ? "equipment" : "summon")),
  });
  const needs: Tile[] = messages.filter(e => e.kind === "encounter").map(e => requirement(e.message, build));
  // What the raid does and SIERO doesn't evaluate. A raid without a check has nothing else to show here.
  for (const c of build.evaluation?.checks ?? []) if (c.kind === "other_raid_effect" && c.clause) {
    const clause = c.clause[0].toUpperCase() + c.clause.slice(1);
    needs.push({ label: clause, status: "Not checked", message: `${clause}. SIERO doesn't check whether this team can handle it.` });
  }
  const warnings: string[] = [];
  for (const [i, limit] of build.limits.entries()) {
    if (build.evaluation?.notices[i]?.code === "copy_drawback_not_stated") { warnings.unshift("A drawback isn't counted"); continue; }
    const delayed = limit.match(/^(.+) has (\d+) initially unavailable skill/);
    if (delayed) warnings.push(delayed[1] + " · " + delayed[2] + (delayed[2] === "1" ? " skill not counted" : " skills not counted"));
    else if (limit.startsWith("CA check ") || limit.startsWith("CA disabled.")) {
      const target = limit.match(/^CA check (\d+) damage remains unverified\.$/);
      const label = target ? Number(target[1]).toLocaleString("en-US", { notation: "compact", maximumFractionDigits: 3 }) + " C.A. DMG" : "C.A. DMG";
      needs.push({ label, status: limit.startsWith("CA disabled.") ? "Charge attacks off" : "Not checked", message: say(limit), checks: ["charge_attack_damage"] });
    } else if (limit.startsWith("Unsupported timing") || limit.startsWith("Unverified condition")) warnings.push("Raid condition not checked");
    else if (limit.startsWith("Encounter effects outside")) warnings.push("Raid effects not checked");
    else if (!/^(Tool availability only|Only a shortlist|Some candidates lack|No summon calls|Wiki test inventory|Listed skill hits alone|Recognized debuff families)/.test(limit)) warnings.push(limit);
  }
  // What the engine knows with its timing comes first and stands in for the check it links to.
  const known = build.evaluation?.needs ?? [], shown = front(known), rest = more(known, shown);
  const covered = new Set([...replaced(shown)].map((i) => build.evaluation!.checks[i]?.kind));
  // A strategy without charge attacks can't do it at all. The check knows that, the need doesn't.
  const off = (n: Need) => n.check !== null && build.evaluation!.checks[n.check]?.state === "unavailable";
  const timed: Tile[] = shown.map((n) => ({
    label: asks(n), status: [briefly(n), off(n) ? "Charge attacks off" : fits(n)].filter(Boolean).join(" · "),
    message: [inShort(n), off(n) && "Charge attacks are off in this strategy."].filter(Boolean).join(" "), need: known.indexOf(n),
    mark: lacking(n) || off(n) ? "missing" : n.fit === "enough_listed" ? undefined : "warn",
  }));
  const others = needs.filter((t) => !t.checks?.some((c) => covered.has(c)));
  if (rest) others.push({ label: rest.label, status: rest.status, message: "Open it to see what SIERO knows about them.", need: rest.first, mark: "warn", rest: true });
  return {
    rows: [...rows, equipment("grid", "Grid", build.selections.weapons[0].name),
      equipment("sum", "Summons", build.selections.summons[0].name)],
    needs: [...timed, ...others], timed: known, chargeOff: known.flatMap((n, i) => off(n) ? [i] : []), warnings: warningSummary(warnings), plan: messages.filter(e => e.kind === "strategy" || e.kind === "synergy").map(e => ({ kind: e.kind, message: say(e.message) })),
  };
}
