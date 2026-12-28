import type { Generated } from "../../lib/api";

/** Conditions reported for the selected weapon slots in this build. Influence covers the
 * whole mechanic, so it says nothing about replacing an individual weapon or summon. */
export function skillBoostChecks(evaluation: Generated["evaluation"], positions: readonly number[]) {
  return (evaluation?.effects ?? []).flatMap((effect) => {
    const { source } = effect;
    if (source.kind !== "weapon" || source.position === null || !positions.includes(source.position)) return [];
    return (effect.conditions ?? []).flatMap((condition) => {
      if (condition.kind !== "skill_boost" || !("operator" in condition) || condition.operator !== "at_least" ||
          !("unit" in condition) || condition.unit !== "percent" || !("threshold" in condition) ||
          typeof condition.threshold !== "number" || !Number.isFinite(condition.threshold)) return [];
      const state = "state" in condition ? condition.state : undefined;
      const active = state === "met" && effect.status === "active";
      const status = state === "not_met" ? "Threshold unmet" : active ? "Active" :
        state === "met" ? "Threshold met" : "Threshold unverified";
      const amount = active && effect.stated && "unit" in effect.stated && effect.stated.unit === "percent" &&
        "counted" in effect && typeof effect.counted === "number" && Number.isFinite(effect.counted) ? effect.counted : null;
      const influence = active && "influence" in effect
        ? (effect.influence === "ranking" ? "Removing the whole mechanic changes how SIERO ranks this team."
          : effect.influence === "required" ? "SIERO rejects this team without the whole mechanic." : "")
        : "";
      return [{ position: source.position, ability: source.ability, threshold: condition.threshold, status, amount, influence }];
    });
  });
}
