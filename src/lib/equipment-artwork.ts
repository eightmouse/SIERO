import type { Copy, Kind, Progression } from "./inventory";

type Subject = { kind: Kind; id: string; element?: string; series?: string | null; max_uncap?: number; gone?: boolean };

type ArtworkRule = {
  kind: "weapon" | "summon";
  id: string;
  element: string;
  when: Partial<Pick<Progression, "uncap" | "transcendence" | "level">>;
  file: string;
};

// Verified, identity-specific display renditions. Files are supplied only by private staging.
const STAGE_ART: readonly ArtworkRule[] = [
  { kind: "summon", id: "2040028000", element: "water", when: { uncap: 4 }, file: "stage_summon_b_2040028000_02.png" },
  { kind: "summon", id: "2040028000", element: "water", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_summon_b_2040028000_04.png" },
  { kind: "summon", id: "2040034000", element: "fire", when: { uncap: 4 }, file: "stage_summon_b_2040034000_02.png" },
  { kind: "summon", id: "2040034000", element: "fire", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_summon_b_2040034000_04.png" },
  { kind: "summon", id: "2040056000", element: "light", when: { uncap: 5, transcendence: "none" }, file: "stage_summon_b_2040056000_02.png" },
  { kind: "summon", id: "2040056000", element: "light", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_summon_b_2040056000_04.png" },
  { kind: "summon", id: "2040453000", element: "light", when: { uncap: 5 }, file: "stage_summon_b_2040453000_02.png" },
  { kind: "weapon", id: "1040017000", element: "light", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040017000_03.png" },
  { kind: "weapon", id: "1040017100", element: "light", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040017100_03.png" },
  { kind: "weapon", id: "1040212500", element: "wind", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040212500_03.png" },
  { kind: "weapon", id: "1040212600", element: "wind", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040212600_03.png" },
  { kind: "weapon", id: "1040310600", element: "fire", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040310600_03.png" },
  { kind: "weapon", id: "1040310700", element: "fire", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040310700_03.png" },
  { kind: "weapon", id: "1040415000", element: "water", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040415000_03.png" },
  { kind: "weapon", id: "1040415100", element: "water", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040415100_03.png" },
  { kind: "weapon", id: "1040809400", element: "earth", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040809400_03.png" },
  { kind: "weapon", id: "1040809500", element: "earth", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040809500_03.png" },
  { kind: "weapon", id: "1040911000", element: "dark", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040911000_03.png" },
  { kind: "weapon", id: "1040911100", element: "dark", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_weapon_b_1040911100_03.png" },
];

export function registeredArtworkCopy(
  kind: Kind, id: string, uid: string | number | null | undefined, copies: readonly Copy[],
): Copy | undefined {
  if (uid == null || (typeof uid === "number" && !Number.isSafeInteger(uid))) return;
  return copies.find((copy) => copy.kind === kind && copy.item_id === id && copy.uid === String(uid));
}

export function equipmentArtwork(item: Subject, copy?: Copy): { file: string | null; basis: "catalog" | "exact" | "neutral" } {
  const { kind, id, series, max_uncap: maxUncap } = item;
  const neutral = { file: null, basis: "neutral" } as const;
  if (kind === "character" || !id || item.gone) return neutral;
  const variants = STAGE_ART.filter((rule) => rule.kind === kind && rule.id === id);
  if (variants.length) {
    if (!copy?.in_catalog || copy.kind !== kind || copy.item_id !== id) return neutral;
    const exact = variants.find((rule) => rule.element === item.element &&
      (Object.keys(rule.when) as (keyof ArtworkRule["when"])[]).every((field) =>
        !copy.unverified.includes(field) && copy.progression[field] === rule.when[field]));
    return exact ? { file: exact.file, basis: "exact" } : neutral;
  }
  // With no catalog row, we cannot distinguish a generic portrait from a stage-sensitive one.
  if (maxUncap === undefined || maxUncap >= 6 || series === "ultima") return neutral;
  return { file: `${kind === "weapon" ? "weapon" : "summon"}_b_${id}.png`, basis: "catalog" };
}
