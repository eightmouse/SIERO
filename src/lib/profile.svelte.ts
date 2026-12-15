/**
 * The player's profile on Home: their name, showcase (MC, favourite characters
 * and summons, background) and profile card details. Kept on this computer only.
 */
import { PARTY, SUMMON_GROUPS } from "./sample";

export interface FavChar { key: string; name: string; img: string; el: string; alt?: string; id?: string }
export interface FavSummon { id: string; name: string }

/** What can be picked as a favourite. The sample collection until import lands. */
export const CHAR_POOL: FavChar[] = [
  ...PARTY.filter((m) => m.code !== "MC").map((m) => ({ key: m.img.replace(/^t_|\.png$/g, ""), name: m.name, img: m.img, el: "fire", alt: m.img.replace(".png", "_b.png"), id: m.id })),
  { key: "metera", name: "Metera", img: "t_metera.png", el: "wind", alt: "t_metera_b.png", id: "3040012000" },
  { key: "wilnas", name: "Wilnas", img: "t_wilnas.png", el: "fire", alt: "t_wilnas_b.png", id: "3040381000" },
];
/** The MC's class look. Only the sample class until classes get portraits. */
export const MC_POOL: FavChar[] = [{ key: "kengo", name: "Kengo", img: "t_kengo.png", el: "fire" }];
export const SUMMON_POOL: FavSummon[] = SUMMON_GROUPS.flatMap((g) => g.items.map((s) => ({ id: s.id, name: s.name })));

/** Showcase backdrops: battle scenes from the game. */
export const BACKGROUNDS: [string, string][] = [
  ["bg_158_a.jpg", "Airship"], ["bg_bg_323.jpg", "Sky at dusk"], ["bg_bg_173.jpg", "Waterfall"], ["bg_event_1075.jpg", "Blue spring"],
  ["bg_common_1694.jpg", "Crystal cave"], ["bg_bg_110.jpg", "Village"], ["bg_bg_39.jpg", "Jungle"], ["bg_bg_48.jpg", "Castle"],
  ["bg_bg_101.jpg", "Ruins"], ["bg_bg_138.jpg", "Hollow"], ["bg_common_588.jpg", "Night forest"], ["bg_event_115.jpg", "Deck"],
];

export const SLOTS = { chars: 4, summons: 6 };
export const ELEMENTS = ["fire", "water", "earth", "wind", "light", "dark"] as const;

const KEY = "siero.profile";
interface Saved {
  name: string; mc: string; chars: string[]; summons: string[]; bg: string;
  playerId: string; rank: string; mains: string[]; crew: string; hideId: boolean; comment: string;
}
const DEFAULT: Saved = {
  name: "Captain", mc: "kengo", chars: ["zeta", "shiva", "michael", "percival"],
  summons: ["2040034000", "2040185000", "2040306000", "2040398000"], bg: "bg_bg_323.jpg",
  playerId: "", rank: "", mains: ["fire"], crew: "", hideId: false, comment: "",
};

function load(): Saved {
  try {
    const saved = { ...DEFAULT, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
    saved.chars = saved.chars.filter((k: string) => CHAR_POOL.some((c) => c.key === k)).slice(0, SLOTS.chars);
    return saved;
  } catch {
    return { ...DEFAULT };
  }
}

export const profile = $state<Saved>(load());

export function saveProfile() {
  localStorage.setItem(KEY, JSON.stringify(profile));
}

/** Moves the item at `from` to `to` (drag to reorder). */
export function move(list: string[], from: number, to: number) {
  if (from === to || from < 0 || to < 0 || from >= list.length) return;
  const [x] = list.splice(from, 1);
  list.splice(Math.min(to, list.length), 0, x);
  saveProfile();
}

export function toggle(list: string[], key: string, max: number) {
  const i = list.indexOf(key);
  if (i >= 0) list.splice(i, 1);
  else if (list.length < max) list.push(key);
  saveProfile();
}

export const charOf = (key: string) => CHAR_POOL.find((c) => c.key === key);
export const mcOf = (key: string) => MC_POOL.find((c) => c.key === key) ?? MC_POOL[0];
export const summonOf = (id: string) => SUMMON_POOL.find((s) => s.id === id);
