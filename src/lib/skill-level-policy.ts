import type { Progression, SkillLevelPolicy } from "./inventory";

export function skillLevelAllowed(policy: SkillLevelPolicy | null, value: Progression["skill_level"]): boolean {
  if (value === null) return true;
  if (policy?.kind === "sp") return value === "sp";
  return policy?.kind === "numeric" && typeof value === "number" && Number.isInteger(value) &&
    value >= policy.min && value <= policy.max;
}

export function sharedSkillLevelPolicy(policies: readonly (SkillLevelPolicy | null)[]): SkillLevelPolicy | null {
  const first = policies[0];
  if (first?.kind === "sp" && policies.every((policy) => policy?.kind === "sp")) return first;
  if (first?.kind !== "numeric") return null;
  let { min, max } = first;
  for (const policy of policies) {
    if (policy?.kind !== "numeric") return null;
    min = Math.max(min, policy.min);
    max = Math.min(max, policy.max);
  }
  return min <= max ? { kind: "numeric", min, max } : null;
}
