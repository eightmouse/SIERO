/**
 * The team every Team tab shows: the picked raid's proven teams (wiki clears adapted
 * to the collection), which one is chosen, and the player's own swaps on top of it.
 * Raids without recorded teams have none, and the tabs say so.
 */
import { provenTeams, teamNeeds, type Alt, type ProvenSlot, type ProvenTeam } from "./api";
import { ui } from "./state.svelte";

export type Kind = "slots" | "weapons" | "summons";
let revision = 0;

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
    const raid = ui.pick;
    if (raid === current.raid) return;
    current.raid = raid;
    current.teams = [];
    choose(0);
    current.loading = true;
    current.error = "";
    provenTeams(raid).then((t) => {
      if (ui.pick !== raid) return;
      current.teams = t;
      choose(0);
      current.loading = false;
    }).catch((e) => {
      if (ui.pick !== raid) return;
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
export function team(): ProvenTeam | undefined {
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
  const key = `${kind}:${i}`;
  if (alt) current.overrides[key] = alt;
  else delete current.overrides[key];
  if (kind !== "slots") return;
  const request = ++revision;
  current.needs = null;
  const t = team();
  if (!t) return;
  const ids = t.slots.map((s) => (s.how === "Open" ? "" : s.id)).filter(Boolean);
  if (!Object.keys(current.overrides).some(k => k.startsWith("slots:"))) return;
  const result = await teamNeeds(current.raid, ids, t.mc_skills);
  if (revision === request) current.needs = result;
}
