import type { CatalogItem, Modifier } from "./inventory";

/**
 * The equipment families the Inventory can filter by, in the words players use, with the catalog
 * `series` that belong to each. Only series that Data Engineering has verified are listed. A
 * family says nothing about what the skills boost, and an item without a listed series isn't
 * claimed to have no family: it is found under OTHER.
 */
export interface Family { name: string; series: string[] }

export const FAMILIES: Record<"weapon" | "summon", Family[]> = {
  weapon: [
    { name: "Dark Opus", series: ["dark opus"] },
    { name: "Omega", series: ["omega", "omega rebirth"] },
    { name: "Odium", series: ["odious"] },
    { name: "Seraphic", series: ["seraphic"] },
    { name: "Ultima", series: ["ultima"] },
    { name: "Celestial", series: ["celestial"] },
    { name: "Draconic", series: ["draconic", "draconicprovenance"] },
    // Sold for the drops of the Versusia raid.
    { name: "Versusia (Destroyer)", series: ["destroyer"] },
    { name: "Grand", series: ["grand"] },
    { name: "Bahamut", series: ["bahamut"] },
    { name: "Revenant", series: ["revenant"] },
    { name: "Class Champion", series: ["ccw"] },
    { name: "Xeno", series: ["xeno"] },
  ],
  summon: [
    { name: "Providence", series: ["providence"] },
    { name: "Primal / Optimus", series: ["optimus"] },
    { name: "Demi Optimus", series: ["demi optimus"] },
    { name: "Omega", series: ["omega"] },
    { name: "Archangel", series: ["archangel"] },
    { name: "Arcarum", series: ["arcarum"] },
    { name: "Six Dragons", series: ["six dragons"] },
  ],
};

/** Everything outside the listed families, including items whose family isn't recorded. */
export const OTHER = "Other";

export function familyOf(item: CatalogItem): string[] {
  if (item.kind === "character") return [];
  const series = item.series?.toLowerCase();
  const found = FAMILIES[item.kind].filter((f) => series && f.series.includes(series)).map((f) => f.name);
  return found.length ? found : [OTHER];
}

/** The choices to show. None while no family is listed. */
export const families = (kind: "weapon" | "summon") => (FAMILIES[kind].length ? [...FAMILIES[kind].map((f) => f.name), OTHER] : []);

const MODIFIERS: Record<Modifier, string> = { normal: "Normal / Primal", omega: "Omega", ex: "EX", odious: "Taboo / Odium" };

/** A weapon with a skill whose modifier isn't known. It may have more than the ones listed. */
export const UNKNOWN = "Not fully known";
export const modifiers = [...Object.values(MODIFIERS), UNKNOWN];

/** What the weapon has or can be given, and whether that is everything. */
export function modifiersOf(item: CatalogItem): string[] {
  const m = item.modifiers;
  if (!m) return [];
  return [...[...m.has, ...m.can_have].map((g) => MODIFIERS[g]), ...(m.complete ? [] : [UNKNOWN])];
}
