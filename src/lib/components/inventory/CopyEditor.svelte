<script lang="ts">
  /**
   * What the player says about one weapon or summon copy: its uncap, transcendence stage or skill level.
   * Saying nothing is a state of its own, drawn apart from a confirmed one: what SIERO assumes
   * for it is the engine's business and is never saved. Skill level is saved when confirmed.
   */
  import { tick } from "svelte";
  import type { Copy, Progression, Transcendence } from "../../inventory";
  import { possible, saveCopy, state as stateOf, type Failure, type Item } from "../../owned.svelte";

  let { item, copy, onremove, removing = false }: { item: Item; copy: Copy; onremove: () => void; removing?: boolean } = $props();

  type Choice = { uncap: number | null; transcendence: Transcendence | null };
  const stored = $derived<Choice>(possible(item, copy.progression));
  const lost = $derived(!item.gone && (stored.uncap !== copy.progression.uncap || stored.transcendence !== copy.progression.transcendence));
  const old = $derived(copy.unverified.includes("uncap") || copy.unverified.includes("transcendence"));
  /** What was chosen but isn't saved yet, or couldn't be. */
  let asked = $state<Choice | null>(null);
  const now = $derived(asked ?? stored);
  let phase = $state<"" | "saving" | "saved">("");
  let failed = $state<Failure | null>(null);
  let root = $state<HTMLDivElement>();
  let running = false, again = false;
  let skillOpen = $state(false);
  let skillMode = $state<"unknown" | "number" | "sp">("unknown");
  let skillNumber = $state<number | undefined>();
  let skillSaving = $state(false);
  let skillFailure = $state<Failure | null>(null);
  let skillButton = $state<HTMLButtonElement>();
  let skillField = $state<HTMLSelectElement>();
  const skillValue = $derived(copy.progression.skill_level);
  const skillLabel = $derived(skillValue === "sp" ? "SP" : (skillValue ?? "Not specified"));
  const skillValid = $derived(skillMode !== "number" ||
    (typeof skillNumber === "number" && Number.isInteger(skillNumber) && skillNumber >= 1 && skillNumber <= 50));

  async function editSkill() {
    skillMode = skillValue === null ? "unknown" : skillValue === "sp" ? "sp" : "number";
    skillNumber = typeof skillValue === "number" ? skillValue : undefined;
    skillFailure = null;
    skillOpen = true;
    await tick();
    skillField?.focus();
  }

  async function closeSkill() {
    skillOpen = false;
    await tick();
    skillButton?.focus();
  }

  async function saveSkill(event: SubmitEvent) {
    event.preventDefault();
    if (running || skillSaving || removing || !skillValid) return;
    let value: Progression["skill_level"] = null;
    if (skillMode === "sp") value = "sp";
    else if (skillMode === "number" && skillNumber !== undefined) value = skillNumber;
    skillSaving = true;
    skillFailure = null;
    try {
      const result = await saveCopy(item, copy, { skill_level: value });
      skillFailure = result.failure ?? null;
    } finally {
      skillSaving = false;
    }
    if (!skillFailure) {
      phase = "saved";
      await closeSkill();
    }
  }

  const top = $derived(Math.min(5, item.max_uncap)), stages = $derived(item.max_uncap >= 6);
  const is = (c: Choice) => now.uncap === c.uncap && (now.transcendence === c.transcendence || (now.transcendence === "none" && c.transcendence === null));
  // Five stars on an item that can go further is a statement about both.
  const stars = (n: number): Choice => ({ uncap: n, transcendence: n === 5 && stages ? "none" : null });

  /** One save at a time per copy. The latest choice made meanwhile goes out afterwards. */
  async function save(choice: Choice) {
    if (skillSaving || removing) return;
    asked = choice;
    if (running) { again = true; return; }
    running = true;
    phase = "saving";
    let result;
    do {
      again = false;
      result = await saveCopy(item, copy, { ...asked });
    } while (again && !result.failure);
    running = false;
    failed = result.failure ?? null;
    phase = failed ? "" : "saved";
    if (!failed?.retry) asked = null;
    // A button that disappears when used hands the keyboard on to the chosen state.
    await tick();
    if (!root?.contains(document.activeElement) && document.activeElement === document.body) root?.querySelector<HTMLElement>("button.on, .remove")?.focus();
  }
</script>

{#snippet option(choice: Choice, text: string, long: string, star = false)}
  <button class="opt" class:on={is(choice)} aria-pressed={is(choice)} aria-label={long} title={long} disabled={skillSaving || removing} onclick={() => save(choice)}>{text}{#if star}<i>★</i>{/if}</button>
{/snippet}

<div class="edit" bind:this={root}>
  {#if item.gone}
    <p class="msg">This item isn't in the current game data. Your copy is kept, but it can't be edited.</p>
  {:else}
    <button class="open" class:on={now.uncap === null} aria-pressed={now.uncap === null} disabled={skillSaving || removing} onclick={() => save({ uncap: null, transcendence: null })}>Not specified</button>
    <div class="row" role="group" aria-label="Uncap">
      <span class="lb">Uncap</span>
      <div class="opts">{#each Array(top + 1) as _, n}{@render option(stars(n), `${n}`, `${n === 1 ? "1 star" : `${n} stars`}${n === 5 && stages ? ", not transcended" : ""}`, true)}{/each}</div>
    </div>
    {#if stages}
      <div class="row" role="group" aria-label="Transcendence stage">
        <span class="lb">Transcendence stage</span>
        <div class="opts">{#each [1, 2, 3, 4, 5] as const as n}{@render option({ uncap: 5, transcendence: n }, `${n}`, `Transcendence stage ${n}`)}{/each}{@render option({ uncap: 5, transcendence: "started" }, "Started", "Started, stage not known")}</div>
      </div>
    {/if}
    {#if lost}<p class="msg">What was recorded isn't possible for this item. Pick a state above to replace it.</p>
    {:else if old && !asked}
      <div class="msg old"><b>{stateOf(item, stored)}</b> isn't confirmed. Is it right?<button class="again" onclick={() => save({ ...stored })}>Yes, confirm</button></div>
    {/if}
  {/if}
  {#if item.kind === "weapon" && !item.gone}
    <div class="skill">
      <div class="skill-summary">
        <span><b>Skill level</b> · {skillLabel}{#if skillValue !== null && copy.unverified.includes("skill_level")} (not confirmed){/if}</span>
        <button class="again" aria-expanded={skillOpen} bind:this={skillButton} disabled={skillSaving || removing}
          onclick={skillOpen ? closeSkill : editSkill}>{skillOpen ? "Cancel" : "Edit"}</button>
      </div>
      {#if skillOpen}
        <form class="skill-form" onsubmit={saveSkill}>
          <select aria-label="Skill level state" bind:this={skillField} bind:value={skillMode} disabled={skillSaving}>
            <option value="unknown">Not specified</option>
            <option value="number">Number</option>
            <option value="sp">SP</option>
          </select>
          {#if skillMode === "number"}
            <input type="number" min="1" max="50" step="1" required aria-label="Skill level number" bind:value={skillNumber} disabled={skillSaving} />
          {/if}
          <button class="again" disabled={phase === "saving" || skillSaving || removing || !skillValid}>Save</button>
        </form>
        {#if skillFailure}<p class="msg bad" role="alert">{skillFailure.text}</p>{/if}
      {/if}
    </div>
  {/if}
  {#if failed}
    <div class="msg bad" role="alert" {@attach (el) => el.scrollIntoView({ block: "nearest" })}>{failed.text}{#if failed.retry && asked}<button class="again" onclick={() => save(asked!)}>Try again</button>{/if}</div>
  {/if}
  <div class="foot">
    <span class="state" aria-live="polite">{phase === "saving" || skillSaving ? "Saving…" : phase === "saved" ? "✓ Saved" : ""}</span>
    <button class="remove" disabled={removing || skillSaving || phase === "saving"} onclick={onremove}>Remove this copy</button>
  </div>
</div>

<style>
  .edit { display: flex; flex-direction: column; gap: 10px; padding: 8px 0 2px; }
  /* Nothing said is a dashed gold note; a confirmed state is a solid blue button. */
  .open { align-self: flex-start; height: 28px; padding: 0 12px; border-radius: 8px; font-size: 11px; font-weight: 750; font-style: italic; color: var(--ink-2); border: 1.5px dashed var(--edge-2); transition: background .2s, border-color .2s; }
  .open.on { color: var(--ink); border-color: var(--gold); background: color-mix(in srgb, var(--gold) 13%, transparent); }
  .open:hover { border-color: var(--gold); color: var(--ink); }
  .lb { display: block; margin-bottom: 5px; font-size: 10.5px; font-weight: 800; color: var(--ink-2); }
  .opts { display: flex; flex-wrap: wrap; gap: 4px; }
  .opt { height: 28px; min-width: 32px; padding: 0 6px; border-radius: 8px; font-size: 11px; font-weight: 750; font-variant-numeric: tabular-nums; color: var(--ink-2); background: var(--card-2); border: 1px solid var(--edge-2); box-shadow: inset 0 1px 0 var(--hi); transition: background .2s, border-color .2s; }
  .opt i { font-style: normal; font-size: 9px; margin-left: 1px; }
  .opt:not(.on):hover { border-color: var(--gold); color: var(--ink); }
  .opt.on { background: var(--btn); color: var(--btn-ink); border-color: var(--btn-edge); text-shadow: 0 1px 0 var(--btn-edge); }
  .msg { font-size: 11px; font-weight: 600; line-height: 1.4; color: var(--ink-2); }
  .msg.old { padding: 7px 9px; border-radius: 9px; background: color-mix(in srgb, var(--gold) 15%, transparent); }
  .msg.bad { padding: 7px 9px; border-radius: 9px; color: var(--ink); background: color-mix(in srgb, var(--warn) 18%, transparent); box-shadow: inset 3px 0 0 var(--warn); }
  .again { margin-left: 6px; font-weight: 800; text-decoration: underline; color: var(--accent-text); }
  .skill { display: grid; gap: 6px; padding: 7px 0; border-top: 1px solid var(--edge-2); }
  .skill-summary, .skill-form { display: flex; align-items: center; gap: 6px; font-size: 11px; color: var(--ink-2); }
  .skill-summary .again { margin-left: auto; }
  .skill-form select, .skill-form input { padding: 4px 6px; border: 1px solid var(--edge-2); border-radius: 6px; background: var(--card-2); color: var(--ink); font: inherit; }
  .skill-form input { width: 52px; }
  .skill button:disabled { opacity: .55; }
  .foot { display: flex; align-items: center; min-height: 26px; }
  .state { font-size: 11px; font-weight: 700; color: var(--ink-2); }
  .remove { margin-left: auto; padding: 5px 10px; border-radius: 8px; font-size: 11px; font-weight: 700; color: var(--ink-2); border: 1px solid var(--edge-2); }
  .remove:hover { color: var(--ink); border-color: var(--warn); }
  button:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
</style>
