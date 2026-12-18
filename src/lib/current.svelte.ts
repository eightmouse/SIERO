/**
 * Generated results and editable wiki references have separate lifetimes.
 */
import { buildTeam, inApp, provenTeams, teamNeeds, type Alt, type DisplaySlot, type Generated, type Plan, type ProvenSlot, type ProvenTeam } from "./api";
import { ui, go } from "./state.svelte";

export const builder = $state({
  result: null as Generated | null, decline: "", pending: false, showActivity: false, show: false,
  plan: "auto" as Plan,
});
let requestId = 0;
let pendingScreen: "raids" | "think" = "raids";

export async function generate(raid: string) {
  if (builder.pending || ui.reveal) return;
  ui.pick = raid;
  if (!inApp) return go("think");
  const request = ++requestId;
  const plan = builder.plan;
  pendingScreen = "raids";
  builder.pending = true;
  builder.result = null;
  builder.decline = "";
  builder.show = true;
  ui.teamTab = 0;
  // Stop calculation feedback as soon as the engine responds.
  const activity = setTimeout(() => {
    if (request === requestId) builder.showActivity = true;
  }, 200);
  const thinking = setTimeout(() => {
    if (request === requestId && ui.screen === "raids") {
      pendingScreen = "think";
      go("think");
    }
  }, 850);
  try {
    const result = await buildTeam(raid, plan);
    if (request !== requestId || raid !== ui.pick || plan !== builder.plan) return;
    if (result.raid_id !== raid) throw new Error("Encounter changed. Build again.");
    builder.result = result;
  } catch (e) {
    if (request !== requestId || raid !== ui.pick || plan !== builder.plan) return;
    builder.decline = String(e);
  } finally {
    clearTimeout(activity);
    clearTimeout(thinking);
    if (request === requestId) {
      builder.pending = builder.showActivity = false;
      if (raid === ui.pick && plan === builder.plan && ui.screen === pendingScreen) {
        ui.teamTab = 0;
        if (builder.result?.element && !ui.searchOpen && !document.hidden &&
          !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
          ui.reveal = builder.result.element;
        } else go("team");
      }
    }
  }
}

export type Kind = "slots" | "weapons" | "summons";
let revision = 0, referenceRequest = 0;

export const current = $state<{
  raid: string; teams: ProvenTeam[]; pick: number; loading: boolean;
  /** the player's swaps: "slots:2" -> the option they chose */
  overrides: Record<string, Alt>;
  /** the raid's needs rechecked after character swaps (null: not rechecked) */
  needs: [string[], string[]] | null;
  /** why the teams couldn't be built, shown instead of quietly falling back */
  error: string;
}>({ raid: "", teams: [], pick: 0, loading: false, overrides: {}, needs: null, error: "" });

/** Loads the picked raid's teams when the raid changes. */
export function followRaid() {
  $effect(() => {
    if (builder.pending && ui.screen !== pendingScreen) {
      requestId++;
      builder.show = builder.pending = builder.showActivity = false;
    }
  });
  $effect(() => {
    if (ui.reveal && ui.searchOpen) go("team");
    else if (ui.teamTab !== 0) ui.reveal = null;
  });
  $effect(() => {
    const raid = ui.pick;
    if (raid === current.raid) return;
    current.raid = raid;
    ui.reveal = null;
    if (inApp && ui.screen === "think") go("raids");
    requestId++;
    builder.show = builder.pending = builder.showActivity = false;
    builder.result = null;
    builder.decline = "";
    current.teams = [];
    choose(0);
    current.loading = true;
    current.error = "";
    const lookup = ++referenceRequest;
    provenTeams(raid).then((t) => {
      if (lookup !== referenceRequest || ui.pick !== raid) return;
      current.teams = t;
      choose(0);
      current.loading = false;
    }).catch((e) => {
      if (lookup !== referenceRequest || ui.pick !== raid) return;
      current.teams = [];
      current.error = String(e);
      current.loading = false;
    });
  });
}

/** Picks one of the raid's teams (clearing the player's swaps). */
export function choose(i: number) {
  revision++;
  current.pick = i;
  current.overrides = {};
  current.needs = null;
}

/** The chosen team with the player's swaps applied. */
export function referenceTeam(): ProvenTeam | undefined {
  const base = current.teams[current.pick];
  if (!base) return undefined;
  const apply = (kind: Kind, list: ProvenSlot[]) => list.map((s, i): ProvenSlot => {
    const o = current.overrides[`${kind}:${i}`];
    if (!o) return s;
    const wiki = s.how === "Kept" ? s.name : s.wiki;
    return o.why === "the wiki's own pick"
      ? { how: "Kept", id: o.id, name: o.name }
      : { how: "Swapped", wiki, id: o.id, name: o.name, why: `your choice: ${o.why}`, confidence: 0 };
  });
  const t = { ...base, slots: apply("slots", base.slots), weapons: apply("weapons", base.weapons), summons: apply("summons", base.summons) };
  if (Object.keys(current.overrides).length) {
    t.damage = null;
    t.grid_stats = [];
    t.rotation = "";
    t.comments = "";
    if (Object.keys(current.overrides).some(k => k.startsWith("slots:"))) {
      t.covered = [];
      t.missing = [];
    }
  }
  if (current.needs) [t.covered, t.missing] = current.needs;
  return t;
}

// Each base option promises one spare copy. Don't promise the same spare twice.
export function available(kind: Kind, i: number): Alt[] {
  const base = current.teams[current.pick];
  if (!base) return [];
  const list = kind === "slots" ? base.slot_options : kind === "weapons" ? base.weapon_options : base.summon_options;
  return (list[i] ?? []).filter(a => !Object.entries(current.overrides).some(
    ([key, used]) => key !== `${kind}:${i}` && key.startsWith(kind + ":") &&
      (used.id === a.id || (kind === "slots" && used.name === a.name))));
}

export async function swapIn(kind: Kind, i: number, alt: Alt | null) {
  if (alt && !available(kind, i).some(a => a.id === alt.id)) return;
  builder.show = false;
  const key = `${kind}:${i}`;
  if (alt) current.overrides[key] = alt;
  else delete current.overrides[key];
  if (kind !== "slots") return;
  const request = ++revision;
  current.needs = null;
  const t = referenceTeam();
  if (!t) return;
  const ids = t.slots.map((s) => (s.how === "Open" ? "" : s.id)).filter(Boolean);
  if (!Object.keys(current.overrides).some(k => k.startsWith("slots:"))) return;
  const result = await teamNeeds(current.raid, ids, t.mc_skills);
  if (revision === request) current.needs = result;
}

export function generated() {
  return builder.show && builder.result?.raid_id === ui.pick ? builder.result : null;
}

/** Only presentation fields are shared. A generated slot has no wiki original. */
export function team() {
  if (!builder.show) {
    const reference = referenceTeam();
    return reference && { ...reference, reference };
  }
  const b = generated();
  if (!b) return undefined;
  const slot = (item: { id: string; name: string }): DisplaySlot => ({ how: "Generated", ...item });
  return {
    reference: null, element: b.element, class: b.class, mc_skills: b.skills,
    slots: b.selections.characters.map(slot), weapons: b.selections.weapons.map(slot),
    summons: b.selections.summons.map(slot),
  };
}
