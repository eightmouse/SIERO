import type { Personal, Registered } from "../../lib/personal";
import { uncounted, unusable } from "../../lib/personal";

type Used = Extract<Registered, { outcome: "selected" }>;
/** What a team's header says about its Inventory answer, and the pieces behind it. */
export function summary(p: Personal) {
  const used = p.copies.filter((c): c is Used => c.outcome === "selected");
  return {
    assumed: used.filter((c) => c.standing !== "confirmed"),
    /** Copies with something recorded that the team doesn't count. */
    partly: used.filter((c) => uncounted(c)),
    early: p.copies.filter((c) => c.outcome === "not_shortlisted").length,
    unusable: p.copies.filter((c) => unusable(c)).length,
  };
}
/** Whether the piece at this place of the team rests on assumed progression. */
export const isAssumed = (p: Personal | null, kind: Used["kind"], position: number) =>
  !!p?.copies.some((c) => c.outcome === "selected" && c.kind === kind && c.position === position && c.standing !== "confirmed");
