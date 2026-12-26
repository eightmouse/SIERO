/**
 * Drawbacks of weapons that the numbers of a team leave out, in the words every screen uses. Which weapons have one and
 * why it isn't counted comes from the engine. A drawback the engine does count, such as less max HP, is in the totals and
 * isn't listed here.
 */
import type { Generated, ProvenTeam } from "./api";

/** The weapon counts and its drawback doesn't, or the boost that comes with a drawback is left out. */
export type Drawback = "copy_drawback_not_stated" | "cost_not_evaluated";
export interface Uncounted { code: Drawback; /** Each weapon once. */ names: string[] }

const NOTICE: Record<string, Drawback> = { copy_drawback_not_stated: "copy_drawback_not_stated", weapon_cost_not_evaluated: "cost_not_evaluated" };
const list = new Intl.ListFormat("en-US", { type: "conjunction" });

/** What a generated team leaves out. */
export function ofBuild(build: Generated): Uncounted[] {
  return (build.evaluation?.notices ?? []).flatMap((n) => {
    const code = NOTICE[n.code];
    const names = n.subjects.flatMap((s) => (s.kind === "weapon" && s.position !== null ? [build.selections.weapons[s.position]?.name ?? ""] : [])).filter(Boolean);
    return code && names.length ? [{ code, names: [...new Set(names)] }] : [];
  });
}
/** What a Proven team leaves out. A weapon the player swapped away no longer counts. */
export function ofProven(team: ProvenTeam): Uncounted[] {
  return (team.drawbacks ?? []).flatMap(({ code, weapons }) => {
    const names = team.weapons.flatMap((w) => (w.how !== "Open" && weapons.includes(w.id) ? [w.name] : []));
    return names.length ? [{ code, names: [...new Set(names)] }] : [];
  });
}

/** One sentence for all weapons it is about. */
export const words = ({ code, names }: Uncounted) => code === "copy_drawback_not_stated"
  ? `The drawback of ${list.format(names)} differs from copy to copy. SIERO doesn't know which one it is, so it isn't counted.`
  : `Some boosts from ${list.format(names)} aren't counted, because SIERO can't rate their downside.`;

/** The same next to the piece itself, and what that means for a comparison. */
export const ABOUT: Record<Drawback, string> = {
  copy_drawback_not_stated: "Its drawback differs from copy to copy. SIERO doesn't know which one it is and leaves it out, so this weapon may be worth less than it looks here.",
  cost_not_evaluated: "One of its boosts has a downside SIERO can't rate and isn't counted, so this weapon may be worth more or less than it looks here.",
};
export const about = (codes: Drawback[]) => codes.map((code) => ABOUT[code]);
