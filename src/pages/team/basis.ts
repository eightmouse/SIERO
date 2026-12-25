import type { Personal, Registered } from "../../lib/personal";
import { uncounted, unusable, type Place } from "../../lib/personal";

type Used = Extract<Registered, { outcome: "selected" }>;
const rests = (c: Used) => c.standing !== "confirmed" && c.standing !== "lowered";
/** What a team's header says about its Inventory answer, and the pieces behind it. */
export function summary(p: Personal) {
  const used = p.copies.filter((c): c is Used => c.outcome === "selected");
  return {
    assumed: used.filter((c) => rests(c)),
    /** Transcended copies, counted below what they are. That is no assumption about the player. */
    lowered: used.filter((c) => c.standing === "lowered"),
    /** Copies with something recorded that the team doesn't count. */
    partly: used.filter((c) => uncounted(c)),
    early: p.copies.filter((c) => c.outcome === "not_shortlisted").length,
    unusable: p.copies.filter((c) => unusable(c)).length,
  };
}
/** Whether the piece at this place of the team rests on assumed progression. */
export const isAssumed = (p: Personal | null, kind: Used["kind"], position: number) =>
  !!p?.copies.some((c) => c.outcome === "selected" && c.kind === kind && c.position === position && rests(c));
/** How many places of a kind stay open. */
export const openOf = (p: Personal | null, kind: Place) => p?.open_places.find((o) => o.kind === kind)?.count ?? 0;
