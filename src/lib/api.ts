import { invoke, isTauri } from "@tauri-apps/api/core";

export interface Status {
  pack_version: string | null;
  pack_built_at: string | null;
  weapons: number;
  summons: number;
  characters: number;
  owned_weapons: number;
  owned_summons: number;
  owned_characters: number;
}

export type Material = "mica" | "acrylic" | "vibrancy" | "none";

/** True inside the desktop app; false in a plain browser preview. */
export const inApp = isTauri();

const EMPTY_STATUS: Status = {
  pack_version: null,
  pack_built_at: null,
  weapons: 0,
  summons: 0,
  characters: 0,
  owned_weapons: 0,
  owned_summons: 0,
  owned_characters: 0,
};

export async function getStatus(): Promise<Status> {
  if (!inApp) return EMPTY_STATUS;
  return invoke<Status>("status");
}

export async function getMaterial(): Promise<Material> {
  if (!inApp) return "none";
  return invoke<Material>("window_material");
}

export interface Raid {
  id: string;
  name: string;
  category: string;
  level: number | null;
  element: string | null;
  hp: number | null;
  image: string | null;
}

/** Every raid in the data pack. In a browser preview, a local export stands in. */
export async function getRaids(): Promise<Raid[]> {
  if (inApp) return invoke<Raid[]>("raids");
  try {
    return await (await fetch("/design/raids.json")).json();
  } catch {
    return [];
  }
}
