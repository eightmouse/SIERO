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
  { kind: "summon", id: "2040020000", element: "wind", when: { uncap: 4 }, file: "stage_summon_b_2040020000_02.png" },
  { kind: "summon", id: "2040020000", element: "wind", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_summon_b_2040020000_04.png" },
  { kind: "summon", id: "2040027000", element: "earth", when: { uncap: 4 }, file: "stage_summon_b_2040027000_02.png" },
  { kind: "summon", id: "2040027000", element: "earth", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_summon_b_2040027000_04.png" },
  { kind: "summon", id: "2040046000", element: "dark", when: { uncap: 4 }, file: "stage_summon_b_2040046000_02.png" },
  { kind: "summon", id: "2040046000", element: "dark", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_summon_b_2040046000_04.png" },
  { kind: "summon", id: "2040047000", element: "light", when: { uncap: 4 }, file: "stage_summon_b_2040047000_02.png" },
  { kind: "summon", id: "2040047000", element: "light", when: { uncap: 5, transcendence: 5, level: 250 }, file: "stage_summon_b_2040047000_04.png" },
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

// Identity and element for catalog cards. These renditions carry no stage claim.
const SQUARE_IDS: Readonly<Record<string, readonly string[]>> = {
  dark: [
    "1040011800", "1040012400", "1040109600", "1040110200", "1040208700", "1040209300", "1040307700",
    "1040308300", "1040410700", "1040411300", "1040507300", "1040507900", "1040604900", "1040608000",
    "1040608600", "1040706800", "1040707400", "1040806900", "1040807500", "1040907400", "1040908000",
  ],
  earth: [
    "1040011500", "1040012100", "1040109300", "1040109900", "1040208400", "1040209000", "1040307400",
    "1040308000", "1040410400", "1040411000", "1040507000", "1040507600", "1040604600", "1040607700",
    "1040608300", "1040706500", "1040707100", "1040806600", "1040807200", "1040907100", "1040907700",
  ],
  fire: [
    "1040011300", "1040011900", "1040109100", "1040109700", "1040208200", "1040208800", "1040307200",
    "1040307800", "1040410200", "1040410800", "1040506800", "1040507400", "1040604200", "1040607500",
    "1040608100", "1040706300", "1040706900", "1040806400", "1040807000", "1040906900", "1040907500",
  ],
  light: [
    "1040011700", "1040012300", "1040109500", "1040110100", "1040208600", "1040209200", "1040307600",
    "1040308200", "1040410600", "1040411200", "1040507200", "1040507800", "1040604800", "1040607900",
    "1040608500", "1040706700", "1040707300", "1040806800", "1040807400", "1040907300", "1040907900",
  ],
  water: [
    "1040011400", "1040012000", "1040109200", "1040109800", "1040208300", "1040208900", "1040307300",
    "1040307900", "1040410300", "1040410900", "1040506900", "1040507500", "1040604500", "1040607600",
    "1040608200", "1040706400", "1040707000", "1040806500", "1040807100", "1040907000", "1040907600",
  ],
  wind: [
    "1040011600", "1040012200", "1040109400", "1040110000", "1040208500", "1040209100", "1040307500",
    "1040308100", "1040410500", "1040411100", "1040507100", "1040507700", "1040604700", "1040607800",
    "1040608400", "1040706600", "1040707200", "1040806700", "1040807300", "1040907200", "1040907800",
  ],
};

const SQUARE_ELEMENTS = new Map(Object.entries(SQUARE_IDS).flatMap(([element, ids]) => ids.map((id) => [id, element] as const)));

export function registeredArtworkCopy(
  kind: Kind, id: string, uid: string | number | null | undefined, copies: readonly Copy[],
): Copy | undefined {
  if (uid == null || (typeof uid === "number" && !Number.isSafeInteger(uid))) return;
  return copies.find((copy) => copy.kind === kind && copy.item_id === id && copy.uid === String(uid));
}

export function equipmentArtwork(item: Subject, copy?: Copy, catalogCard = false): { file: string | null; basis: "catalog" | "exact" | "square" | "neutral" } {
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
  const squareElement = kind === "weapon" ? SQUARE_ELEMENTS.get(id) : undefined;
  if (squareElement) {
    return catalogCard && maxUncap !== undefined && item.element === squareElement
      ? { file: `weapon_square_${id}.jpg`, basis: "square" } : neutral;
  }
  // With no catalog row, we cannot distinguish a generic portrait from a stage-sensitive one.
  if (maxUncap === undefined || maxUncap >= 6 || series === "ultima") return neutral;
  return { file: `${kind === "weapon" ? "weapon" : "summon"}_b_${id}.png`, basis: "catalog" };
}
