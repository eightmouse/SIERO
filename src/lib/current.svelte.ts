/**
 * Generated results and editable wiki references have separate lifetimes.
 *
 * A generated result belongs to exactly one encounter and strategy. It is shown only while
 * that pair is selected; any other selection shows the unbuilt state until the player builds.
 * Answers stay in a session cache, so returning to a pair that was already built shows that
 * same answer again. One from the player's Inventory also remembers what it was asked with, and
 * is marked as outdated when the Inventory, the account or the choices have changed since.
 */
import { untrack } from "svelte";
import { buildTeam, inApp, provenTeams, teamNeeds, type Alt, type DisplaySlot, type Generated, type Plan, type ProvenSlot, type ProvenTeam } from "./api";
import { ui, go } from "./state.svelte";
import { encounters, review } from "./raids.svelte";
import { allItems, copiesOf, loadInventory, owned } from "./owned.svelte";
import type { Copy } from "./inventory";
import { choices, classEquipment, loadChoices, setUnlock, setWeaponSkill, skillsOf, unconfirmed, wishFor, type Unconfirmed } from "./account.svelte";
import { inventoryTeam, type ClassEquipmentChoice, type Personal, type Refusal, type Support } from "./personal";

export type Source = "inventory" | "sample";
/** Identity of a generated result: the encounter, the strategy and the pieces it was built from. */
const keyOf = (raid: string, plan: Plan, source = sourceNow()) => `${raid}\u0000${plan}\u0000${source}`;
/** An answer to a question about the player's Inventory: a team, or a refusal. */
interface Kept { result: Generated | null; refusal: Refusal | null; personal: Personal | null; asked: string }
const built = new Map<string, Kept>();

export const builder = $state({
  result: null as Generated | null, decline: "", pending: false, showActivity: false,
  /** Why the Inventory gives no team. Set instead of `result`. */
  refusal: null as Refusal | null,
  /** What only holds for this Inventory. null for a sample team. */
  personal: null as Personal | null,
  /** What an Inventory answer was asked with, and the Inventory it was asked about. */
  asked: "",
  /** The player's own switch, in a review build only. */
  source: null as Source | null,
  /** In the app, Party, Grid and Reasoning present the builder (its result, or the unbuilt
   *  state); false while the player looks at a proven team they chose. The browser preview
   *  keeps its sample design. */
  show: inApp,
  plan: "auto" as Plan,
  /** The encounter and strategy the result, decline or pending build belongs to. */
  for: "",
});
let requestId = 0;
let pendingScreen: "raids" | "think" | "team" = "raids";

/** Private review builds can also build from the sample collection. The standard SIERO never does,
 *  and the engine refuses it there as well. */
export const sampleAllowed = () => !!review.info || pinned();
/** The pinned qualification data has its own test inventory and an empty Inventory. */
const pinned = () => Object.values(encounters.profiles).some((p) => !!p.inventory_label);
export function sourceNow(): Source {
  if (!sampleAllowed()) return "inventory";
  return builder.source ?? (pinned() ? "sample" : "inventory");
}

/** True when the builder's result or decline belongs to the current raid and strategy. */
export const isCurrent = () => builder.for === keyOf(ui.pick, builder.plan);

/** The friend's summon the player has instead of the recommended one, by raid. Only for this session. */
const borrowed = $state<Record<string, Support>>({});
export const hasBorrowed = () => !!borrowed[ui.pick];
/** Builds again around another friend's summon, or around SIERO's own pick with null. */
export function borrow(support: Support | null) {
  if (support) borrowed[ui.pick] = { id: support.id, uncap: support.uncap };
  else delete borrowed[ui.pick];
  return generate(ui.pick);
}
const equipmentByRaid = $state<Record<string, ClassEquipmentChoice>>({});
export const equipmentChoiceFor = (raid: string) => equipmentByRaid[raid];
export function chooseEquipment(raid: string, choice: ClassEquipmentChoice) {
  if (!builder.pending && !ui.reveal) equipmentByRaid[raid] = choice;
}
const wish = (raid: string, plan: Plan) => ({
  ...wishFor(raid, plan), support: borrowed[raid] && { ...borrowed[raid] },
  class_equipment: equipmentChoiceFor(raid),
});
const question = (raid: string, plan: Plan) => {
  const request = wish(raid, plan);
  const ownership = request.class_equipment?.mode === "specific"
    ? classEquipment.ownership[request.class_equipment.id] ?? null
    : request.class_equipment?.mode === "automatic"
      ? Object.entries(classEquipment.ownership).sort(([a], [b]) => a.localeCompare(b)) : null;
  return JSON.stringify([owned.edits, request, ownership]);
};
/** The Inventory, the account or the choices changed after this answer. */
export const isOutdated = () => !!builder.asked && isCurrent() && builder.asked !== question(ui.pick, builder.plan);

export async function generate(raid: string) {
  if (builder.pending || ui.reveal) return;
  ui.pick = raid;
  if (!inApp) return go("think");
  const request = ++requestId;
  const plan = builder.plan, source = sourceNow();
  const key = keyOf(raid, plan, source);
  const stillAsked = () => request === requestId && raid === ui.pick && plan === builder.plan && source === sourceNow();
  // Built from Team's unbuilt state: the transition plays in place.
  pendingScreen = ui.screen === "team" ? "team" : "raids";
  builder.pending = true;
  put(null);
  builder.for = key;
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
    const kept = source === "sample" ? { result: await buildTeam(raid, plan), refusal: null, personal: null, asked: "" } : await ask(raid, plan);
    if (!stillAsked()) return;
    if (kept.result && kept.result.raid_id !== raid) throw new Error("The raid changed. Build again.");
    built.set(key, kept);
    put(kept);
  } catch (e) {
    if (!stillAsked()) return;
    built.delete(key);
    builder.decline = e instanceof Error ? e.message : String(e);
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

function put(kept: Kept | null) {
  builder.result = kept?.result ?? null;
  builder.refusal = kept?.refusal ?? null;
  builder.personal = kept?.personal ?? null;
  builder.asked = kept?.asked ?? "";
  builder.decline = "";
}

/** Asks for a team from the registered Inventory. Nothing else is ever tried in its place. */
async function ask(raid: string, plan: Plan): Promise<Kept> {
  await Promise.all([loadInventory(), loadChoices()]);
  if (!owned.copies) throw new Error("Your Inventory can't be opened, so SIERO can't build a team from it.");
  // Without it, the class and skills of a team have no names.
  if (!choices.data) throw new Error("The class list couldn't be loaded, so SIERO can't build a team right now. Try again.");
  const asked = question(raid, plan);
  const { team, refusal, personal } = await inventoryTeam(wish(raid, plan));
  return { result: team, refusal, personal, asked };
}

/** The player has these. The team already uses them, so it stays as it is. */
export async function haveUnlocks(all: Unconfirmed[]) {
  const wasCurrent = !isOutdated(), kept = built.get(builder.for);
  const settle = () => { if (wasCurrent && kept && built.get(builder.for) === kept) builder.asked = kept.asked = question(ui.pick, builder.plan); };
  const saving = all.map((u) => setUnlock(u.which, [u.id], "unlocked"));
  settle();
  // An answer that couldn't be saved is taken back. The team doesn't depend on it either way.
  if ((await Promise.all(saving)).includes(false)) settle();
}
/** A weapon of the team whose skills SIERO picked, because the player hasn't said which it has. */
export interface OpenSkills { copy: Copy; position: number; name: string; skills: { slot: number; key: string; name: string }[] }
export function openSkills(): OpenSkills[] {
  return (builder.personal?.copies ?? []).flatMap((c) => {
    if (c.outcome !== "selected" || c.kind !== "weapon") return [];
    const copy = copiesOf({ kind: c.kind, id: c.item_id }).find((o) => o.uid === c.uid);
    if (!copy) return [];
    const said = skillsOf(copy);
    const skills = (c.weapon_skills ?? []).flatMap((s) => (s.basis === "assumed" && s.key && said[s.slot] !== s.key ? [{ slot: s.slot, key: s.key, name: s.name ?? "Unknown skill" }] : []));
    return skills.length ? [{ copy, position: c.position, name: allItems().find((i) => i.kind === c.kind && i.id === c.item_id)?.name ?? "Unknown weapon", skills }] : [];
  });
}
/** The weapon has exactly these skills in the game. The team already counts them, so it stays as it is. */
export async function haveSkills(all: OpenSkills[]) {
  const wasCurrent = !isOutdated(), kept = built.get(builder.for);
  const settle = () => { if (wasCurrent && kept && built.get(builder.for) === kept) builder.asked = kept.asked = question(ui.pick, builder.plan); };
  const saving = all.flatMap((w) => w.skills.map((s) => setWeaponSkill(w.copy, s.slot, s.key)));
  settle();
  if ((await Promise.all(saving)).includes(false)) settle();
}
/** The player doesn't have it, so SIERO looks for another team. */
export async function lackUnlock(u: Unconfirmed): Promise<boolean> {
  if (!(await setUnlock(u.which, [u.id], "locked"))) return false;
  void generate(ui.pick);
  return true;
}
export const openUnlocks = () => unconfirmed(builder.personal);

/** Stops a build in flight (its answer is ignored when it arrives). */
function cancel() {
  requestId++;
  builder.pending = builder.showActivity = false;
}

/** Shows the session's result for this raid and strategy, or the unbuilt state. */
function select(raid: string, plan: Plan) {
  const key = keyOf(raid, plan);
  if (builder.for === key) return;
  if (builder.pending) cancel();
  const kept = built.get(key) ?? null;
  put(kept);
  builder.for = kept ? key : "";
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
      cancel();
      builder.for = "";
      untrack(() => select(ui.pick, builder.plan));
      if (!inApp) builder.show = false;
    }
  });
  // A strategy change keeps the raid's proven teams but never its other strategy's result.
  $effect(() => {
    const raid = ui.pick, plan = builder.plan;
    sourceNow();
    untrack(() => select(raid, plan));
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
    untrack(() => select(raid, builder.plan));
    builder.show = inApp;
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

/** The generated result for the current raid and strategy, when the builder is showing. */
export function generated() {
  // A new result appears only once the elemental transition covers the window.
  if (ui.reveal && !ui.covered) return null;
  return builder.show && builder.result?.raid_id === ui.pick && isCurrent() ? builder.result : null;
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

/** Pieces of a recorded team that are still the recorded ones. The others are stand-ins or open. */
export function asRecorded(t: ProvenTeam) {
  const all = [...t.slots, ...t.weapons, ...t.summons];
  return { kept: all.filter((s) => s.how === "Kept").length, total: all.length };
}

/** The pieces on screen as Inventory items. The second summon is a friend's. */
export const piecesOf = (t: ProvenTeam) => ([["character", t.slots], ["weapon", t.weapons], ["summon", t.summons.filter((_, i) => i !== 1)]] as const)
  .flatMap(([kind, list]) => list.flatMap((s) => (s.how === "Open" ? [] : [{ kind, id: s.id }])));

/** Why a recorded team has no grid totals. The engine doesn't say, so only what the team itself shows is stated as the cause. */
export function gridGap(t: ProvenTeam): string {
  if (Object.keys(current.overrides).length) return "SIERO doesn't evaluate this grid again after a swap.";
  if (t.built_for) return `This team was recorded for ${t.built_for}, so SIERO doesn't evaluate its grid for this raid.`;
  if (t.weapons.length < 10) return "Fewer than ten weapons are recorded, so SIERO can't evaluate this grid.";
  if (t.weapons.some((s) => s.how === "Open")) return "A weapon slot is open, so SIERO can't evaluate this grid.";
  if (t.summons.length < 2 || t.summons.slice(0, 2).some((s) => s.how === "Open")) return "The main or friend's summon is open, so SIERO can't evaluate this grid.";
  return "SIERO can't evaluate this grid yet, most often because of the main or friend's aura.";
}

/** The engine's reason for a stand-in. Its stand-ins come from a test inventory, not from the player's. */
export const because = (why: string) => why.replace("the wiki's own pick", "as recorded").replace(/wiki teams/g, "recorded teams")
  .replace("the closest owned option", "the closest option in the test inventory").replace(/^./, (c) => c.toUpperCase());
