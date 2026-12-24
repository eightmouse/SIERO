import type { CatalogItem } from "./inventory";

/**
 * The equipment families the Inventory can filter by, in the words players use, with the catalog
 * `series` that belong to each. Only series that Data Engineering has verified are listed. A
 * family says nothing about what the skills boost, and an item without a listed series isn't
 * claimed to have no family: it is found under OTHER.
 */
export interface Family { name: string; series: string[] }

export const FAMILIES: Record<"weapon" | "summon", Family[]> = {
  weapon: [],
  summon: [],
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
