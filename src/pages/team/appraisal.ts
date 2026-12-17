import type { Evidence, Generated } from "../../lib/api";

const labels: Record<string, string> = {
  "party multiattack": "Party multiattack up", "party bonus damage": "Party echoes",
  "personal bonus damage": "Self echoes", "party bonus damage on triple attacks": "Party echoes on TA",
  "buff removal": "Dispel", "party CA boost": "Party C.A. boost", "personal CA boost": "Self C.A. boost",
  "triple attack": "Triple attack", "party protection": "Party protection", "party healing": "Party healing",
  "instant charge": "Instant charge",
};
function effect(text: string) {
  return labels[text] ?? text.replace(/\b(atk|def|da|ta)\b/g, stat => stat.toUpperCase())
    .replace(/^party charge /, "Party charge bar ").replace(/^./, c => c.toUpperCase());
}

export function preview(item: Evidence) {
  if (item.kind !== "skill") {
    const grid = item.message.match(/Grid at full HP includes (.+)\.$/);
    if (grid) return ["Full HP", grid[1]];
    const aura = item.message.match(/^(Main|Support) .+ supplies (.+)\.$/);
    if (aura) return [aura[1], aura[2]];
    const sub = item.message.match(/^(.+) provides the strongest recognized sub aura for (.+) \((.+)\)\.$/);
    return sub ? [sub[3], sub[1] + " · " + sub[2]] : ["Info", item.message];
  }
  const [first, ...rest] = item.effects;
  if (!first) return ["Skill", item.skill];
  const hits = first.match(/^(\d+) skill hits$/);
  const charge = first.match(/^party charge (\+\d+%)$/);
  const badge = hits ? hits[1] + " hits" : charge ? charge[1] : first.startsWith("party ") ? "Party" :
    first.includes(" down") ? "Debuff" : "Skill";
  const label = hits ? "Skill DMG" : charge ? "Party charge bar" : effect(first).replace(/^Party /, "");
  return [badge, [label, ...rest.map(effect)].join(" · ").replace(/^./, c => c.toUpperCase())];
}

/** Preserve engine order. The complete label and source are available on activation. */
export function brief(item: Evidence) {
  const [badge, label] = preview(item);
  if (label.length <= 38) return [badge, label];
  const parts = label.split(/ · |, /);
  if (parts.length > 1 && parts[0].length <= 23) {
    return [badge, parts[0] + " +" + (parts.length - 1) + " more"];
  }
  return [badge, label.slice(0, 29).trimEnd() + "…"];
}

function warningSummary(warnings: string[]) {
  const lines = [...new Set(warnings)].map(w => {
    if (w.startsWith("One or more slots")) return "Limited utility in some slots";
    if (w.startsWith("Only personal charge")) return "No party charge supplier";
    if (w.startsWith("Normal damage depends")) return "Relies on one triple attacker";
    if (w.startsWith("No strong specialized")) return "No strong attack pairing";
    return w.length > 29 ? w.slice(0, 28) + "…" : w;
  });
  return lines.length <= 3 ? lines : [...lines.slice(0, 2), "+" + (lines.length - 2) + " more in limitations"];
}

// P3 reports prose. Recognize its known labels only, never infer a successful check.
function requirement(message: string, build: Generated) {
  const check = (label: string, status = "Unverified") => ({ label, status, message });
  const hit = message.match(/^Hit check (\d+)\./);
  const debuff = message.match(/^Debuff check (\d+)\./);
  if (hit || debuff) {
    const short = hit ? "Listed skill hits alone fall short of the hit check." : "Recognized debuff families fall short of this check.";
    return check(hit ? hit[1] + " hits" : debuff![1] + " debuffs",
      build.limits.includes(short) ? "Tools fall short" : "Tools available");
  }
  if (message.startsWith("Multi-target attacks")) {
    const guard = build.evidence.some(e => e.kind === "skill" &&
      e.effects.some(x => x === "party protection" || x === "party healing"));
    return check("Guard or heal", guard ? "Tools available" : "Unverified");
  }
  const tool = message.match(/^Encounter tools include (.+?) \(/);
  if (tool) return check(effect(tool[1]), "Tools available");
  if (message.startsWith("Skill damage is reduced")) return check("Skill DMG cut", "While active");
  if (message.includes("The encounter adds")) return check("Weapon skills", "Raid boost");
  return check("Raid condition");
}

export function appraisal(build: Generated) {
  const skills = build.evidence.filter(e => e.kind === "skill");
  const messages = build.evidence.filter(e => e.kind !== "skill");
  const actors = [{ id: build.class_id, name: build.class }, ...build.selections.characters];
  const rows = actors.map(({ id, name }, index) => {
    const key = index === 0 ? "mc" : index <= 3 ? "c" + (index - 1) : "s" + (index - 1);
    const evidence = skills.filter(e => e.actor_id === id);
    return {
      heading: "What " + name + " brings",
      alternatives: index === 0 ? "Other classes you could use" : "Others you could use for " + name,
      id: key, name, k: index === 0 ? "CLASS " + name : name.toUpperCase(),
      v: evidence[0]?.effects[0] ? effect(evidence[0].effects[0]) : index > 3 ? "Reserve" : "No skill evidence",
      target: index <= 3 ? key : "", na: false, evidence,
    };
  });
  const equipment = (id: "grid" | "sum", name: string, v: string) => ({
    heading: id === "grid" ? "What the grid brings" : "What summons bring",
    alternatives: id === "grid" ? "Other grids you could use" : "Other summons you could use",
    id, name, k: name.toUpperCase(), v, target: id, na: false,
    evidence: messages.filter(e => e.kind === (id === "grid" ? "equipment" : "summon")),
  });
  const needs = messages.filter(e => e.kind === "encounter").map(e => requirement(e.message, build));
  const warnings: string[] = [];
  for (const limit of build.limits) {
    const delayed = limit.match(/^(.+) has (\d+) initially unavailable skill/);
    if (delayed) warnings.push(delayed[1] + " · " + delayed[2] + (delayed[2] === "1" ? " skill excluded" : " skills excluded"));
    else if (limit.startsWith("CA check ") || limit.startsWith("CA disabled.")) {
      const target = limit.match(/^CA check (\d+) damage remains unverified\.$/);
      const label = target ? Number(target[1]).toLocaleString("en-US", { notation: "compact", maximumFractionDigits: 3 }) + " C.A. DMG" : "C.A. damage";
      needs.push({ label, status: limit.startsWith("CA disabled.") ? "C.A. disabled" : "Unverified", message: limit });
    } else if (limit.startsWith("Unsupported timing") || limit.startsWith("Unverified condition")) warnings.push("Raid condition unverified");
    else if (limit.startsWith("Encounter effects outside")) warnings.push("Some raid effects excluded");
    else if (!/^(Tool availability only|Only a shortlist|Some candidates lack|No summon calls|Wiki test inventory|Listed skill hits alone|Recognized debuff families)/.test(limit)) warnings.push(limit);
  }
  return {
    rows: [...rows, equipment("grid", "Grid", build.selections.weapons[0].name),
      equipment("sum", "Summons", build.selections.summons[0].name)],
    needs, warnings: warningSummary(warnings), plan: messages.filter(e => e.kind === "strategy" || e.kind === "synergy"),
  };
}
