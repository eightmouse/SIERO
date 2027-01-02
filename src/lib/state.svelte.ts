export type Screen = "home" | "raids" | "think" | "team" | "collection";
export type Look = "glass" | "glass-dark" | "solid" | "solid-dark";
export type Palette = "sky" | "battle";

const LOOK_KEY = "siero.look";
const PALETTE_KEY = "siero.palette";
const SAMPLE_KEY = "siero.sample";
const POSES_KEY = "siero.fx.poses";

function stored<T extends string>(key: string, fallback: T): T {
  try {
    return (localStorage.getItem(key) as T | null) || fallback;
  } catch {
    return fallback;
  }
}

function save(key: string, value: string | null) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    /* storage unavailable: lasts for this session only */
  }
}

export const ui = $state({
  screen: "home" as Screen,
  look: stored<Look>(LOOK_KEY, "glass"),
  /** Accent colours: the game's sky-blue menus, or its orange-red battle screen. */
  palette: stored<Palette>(PALETTE_KEY, "sky"),
  /** Browsing with the sample collection instead of the user's own. */
  sample: stored<string>(SAMPLE_KEY, "") === "1",
  /** Boss picked on the Raids screen (its file key). */
  pick: "tiamat-impossible",
  teamTab: 0,
  reveal: null as string | null,
  /** The elemental transition fully covers the window: the result behind it may now show. */
  covered: false,
  /** Line selected on the reasoning slip. */
  whyLine: "zeta",
  /** The Inventory shows the account setup instead of the items. */
  account: false,
  /** Its page. */
  accountPage: "classes" as "classes" | "skills" | "equipment",
  /** The Inventory shows only the weapons whose skills the player still has to choose. */
  lacking: false,
  /** Current stage scale, for converting screen pixels to stage pixels. */
  scale: 1,
  toast: "",
  searchOpen: false,
  /** A team was just built: Reasoning stamps it the first time it opens. */
  freshBuild: false,
  /** Effects: show a character's other pose when hovering their portrait. */
  hoverPoses: stored<string>(POSES_KEY, "1") === "1",
});

export function go(screen: Screen) {
  ui.reveal = null;
  ui.screen = screen;
}

/** Opens the account setup next to the Inventory. */
export function openAccount(page: typeof ui.accountPage = "classes") {
  ui.account = true;
  ui.accountPage = page;
  go("collection");
}

/** Opens the Inventory at the weapons whose skills are missing. */
export function openLacking() {
  ui.account = false;
  ui.lacking = true;
  go("collection");
}

export function setLook(look: Look) {
  ui.look = look;
  save(LOOK_KEY, look);
  tintWindow(look);
}

export function setPalette(p: Palette) {
  ui.palette = p;
  save(PALETTE_KEY, p);
}

/** Matches the OS blur's tint to the look (desktop app only). */
export async function tintWindow(look: Look) {
  try {
    const { invoke, isTauri } = await import("@tauri-apps/api/core");
    if (isTauri()) await invoke("window_tint", { dark: look.endsWith("dark") });
  } catch {
    /* preview: no OS blur */
  }
}

export function setHoverPoses(on: boolean) {
  ui.hoverPoses = on;
  save(POSES_KEY, on ? "1" : "0");
}

export function useSample(on: boolean) {
  ui.sample = on;
  save(SAMPLE_KEY, on ? "1" : null);
}

let toastTimer: ReturnType<typeof setTimeout> | undefined;
export function toast(message: string) {
  ui.toast = message;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (ui.toast = ""), 2000);
}
