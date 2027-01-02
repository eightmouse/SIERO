import { equipmentArtwork, registeredArtworkCopy } from "./equipment-artwork";
import { allItems, copiesOf, possible, state as stateOf } from "./owned.svelte";

export function teamArtwork(kind: "weapon" | "summon", id: string, uid?: number, catalogCard = false) {
  const subject = allItems().find((item) => item.kind === kind && item.id === id);
  const copy = uid === undefined ? undefined : registeredArtworkCopy(kind, id, uid, copiesOf({ kind, id }));
  const picture = equipmentArtwork(subject ?? { kind, id }, copy, catalogCard);
  const stage = subject && copy ? stateOf(subject, possible(subject, copy.progression)) : "";
  const unverified = copy?.unverified.some((field) => field === "uncap" || field === "transcendence");
  return { ...picture, stage: stage && unverified ? stage + " (not confirmed)" : stage };
}
