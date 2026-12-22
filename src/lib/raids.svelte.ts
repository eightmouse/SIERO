import { encounterProfiles, getRaids, getReview, inApp, type Plan, type Profile, type Raid, type Review } from "./api";

export type Ready = "g" | "a" | "x";

export const raids = $state({ list: [] as Raid[], loaded: false });

/** Set only in a private review build. */
export const review = $state({ info: null as Review | null });

export async function loadReview() {
  review.info = await getReview();
}

export async function loadRaids() {
  if (raids.loaded) return;
  raids.list = await getRaids().catch(() => []);
  raids.loaded = true;
}

/** The builder's supported encounters (desktop app only), shared by Raids and Team. */
export const encounters = $state({ profiles: {} as Record<string, Profile>, loaded: false, message: "Reading encounter data…" });

export async function loadProfiles() {
  if (!inApp || encounters.loaded) return;
  try {
    encounters.profiles = await encounterProfiles();
    encounters.message = "Encounter analysis unavailable. See Proven teams for recorded setups.";
  } catch (e) {
    encounters.message = String(e);
  }
  encounters.loaded = true;
}

export const PLAN_LABEL: Record<Plan, string> = { auto: "Auto", charge: "Charge Attack", normal: "Normal Attack · CA off" };

export const raidById = (id: string) => raids.list.find((r) => r.id === id);

/** Raids grouped by category, in pack order (everyday raids first). */
export function groups(list: Raid[]) {
  const out: { name: string; level: string; raids: Raid[] }[] = [];
  for (const r of list) {
    let g = out.find((x) => x.name === r.category);
    if (!g) out.push((g = { name: r.category, level: "", raids: [] }));
    g.raids.push(r);
  }
  for (const g of out) {
    const lv = [...new Set(g.raids.map((r) => r.level).filter((l): l is number => l != null))].sort((a, b) => a - b);
    g.level = lv.length ? (lv.length > 1 ? `Lv ${lv[0]}–${lv[lv.length - 1]}` : `Lv ${lv[0]}`) : "";
  }
  return out;
}

/** Friendlier names players use for some groups. */
export const groupLabel = (name: string) =>
  ({ "Omega": "Omega · M1", "Omega II": "Omega II · M2", "Omega III": "Omega III · M3" } as Record<string, string>)[name] ?? name;

/**
 * How ready the collection is. Until the builder reads the real collection this
 * is a stand-in for the sample (a Fire collection): strong against Wind, fine
 * on everyday raids, not yet on endgame.
 */
export function readiness(r: Raid): Ready {
  if (r.element === "wind") return "g";
  if ((r.level ?? 999) <= 150) return "a";
  return "x";
}

/** Thumbnail art file for a raid (art files are stored lower-case). */
export const raidThumb = (r: Raid) => (r.image ?? "").toLowerCase();
