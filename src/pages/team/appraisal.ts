import type { Generated } from "../../lib/api";

/** Match evidence by engine ID. The first effect is a preview, not a selection score. */
export function appraisal(build: Generated) {
  const skills = build.evidence.filter(e => e.kind === "skill");
  const messages = build.evidence.filter(e => e.kind !== "skill");
  const actors = [{ id: build.class_id, name: build.class }, ...build.selections.characters];
  const rows = actors.map(({ id, name }, index) => {
    const key = index === 0 ? "mc" : index <= 3 ? `c${index - 1}` : `s${index - 1}`;
    const evidence = skills.filter(e => e.actor_id === id);
    return {
      id: key, name, k: index === 0 ? `CLASS ${name}` : name.toUpperCase(),
      v: evidence[0]?.effects[0] ?? (index > 3 ? "Reserve" : "No skill evidence"),
      target: index <= 3 ? key : "", na: false, evidence,
    };
  });
  const equipment = (id: "grid" | "sum", name: string, v: string) => ({
    id, name, k: name.toUpperCase(), v, target: id, na: false,
    evidence: messages.filter(e => e.kind === (id === "grid" ? "equipment" : "summon")),
  });
  return {
    rows: [...rows, equipment("grid", "Grid", build.selections.weapons[0].name),
      equipment("sum", "Summons", build.selections.summons[0].name)],
    needs: messages.filter(e => e.kind === "encounter"),
    plan: messages.filter(e => e.kind === "strategy" || e.kind === "synergy"),
  };
}
