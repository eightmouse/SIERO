<script lang="ts">
  /**
   * The confirmed values of one copy. Each change is saved as it is made. "Not set" means the
   * player hasn't said, and stays apart from 0 and None. A failed save keeps what was entered.
   */
  import { untrack } from "svelte";
  import { LIMITS, type Copy, type Progression, type Transcendence } from "../../inventory";
  import { possible, saveCopy, type Failure, type Item } from "../../owned.svelte";

  let { item, copy, onremove, removing = false }: { item: Item; copy: Copy; onremove: () => void; removing?: boolean } = $props();

  // An item that left the catalog has no known maximum, and can't be edited anyway.
  function start(): Progression { return item.gone ? { ...copy.progression } : possible(item, copy.progression); }
  /** Says which stored values the item can't have. They stay stored until the next change. */
  function dropped(): string {
    const now = start(), was = copy.progression;
    const lost = [now.uncap !== was.uncap ? `${was.uncap}★` : "", now.transcendence !== was.transcendence ? "transcendence" : ""].filter(Boolean).join(" and ");
    return lost ? `This copy had ${lost} from an older version, which this item can't have. Your next change here clears it.` : "";
  }

  let draft = $state<Progression>(untrack(() => start()));
  let phase = $state<"" | "saving" | "saved">("");
  let failed = $state<Failure | null>(null);
  let note = $state(untrack(() => dropped()));
  let running = false, again = false;

  const top = $derived(Math.min(5, item.max_uncap));
  const locked = $derived(!!item.gone);
  const STAGES: [Transcendence | null, string, string][] = [[null, "Not set", "Transcendence not set"], ["none", "None", "Not transcended"], ["started", "Started", "Started, stage not known"],
    [1, "1", "Stage 1"], [2, "2", "Stage 2"], [3, "3", "Stage 3"], [4, "4", "Stage 4"], [5, "5", "Stage 5"]];

  /** One save at a time per copy. Changes made meanwhile go out together afterwards. */
  async function save() {
    if (running) { again = true; return; }
    running = true;
    if (note.startsWith("This copy had")) note = "";
    phase = "saving";
    let result;
    do {
      again = false;
      result = await saveCopy(item, copy, draft);
    } while (again && !result.failure);
    running = false;
    failed = result.failure ?? null;
    phase = failed ? "" : "saved";
    // Nothing was entered twice: when it can't be retried, show what is stored.
    if (failed && !failed.retry) draft = start();
  }

  function setUncap(n: number | null) {
    note = "";
    // Only a 5-star copy can be transcended, so a confirmed stage can't stay on a lower one.
    if (n !== 5 && draft.transcendence !== null && draft.transcendence !== "none") { draft.transcendence = null; note = "Transcendence was cleared, because it needs 5 stars."; }
    draft.uncap = n;
    save();
  }
  function setStage(t: Transcendence | null) { note = ""; draft.transcendence = t; save(); }

  type NumberField = "level" | "skill_level" | "plus";
  let wrong = $state<Partial<Record<NumberField, string>>>({});
  function setNumber(field: NumberField, input: HTMLInputElement) {
    const text = input.value.trim(), low = field === "plus" ? 0 : 1;
    const n = text === "" ? null : Number(text);
    if (n !== null && (!/^\d+$/.test(text) || n < low || n > LIMITS[field])) { wrong[field] = `Use a whole number from ${low} to ${LIMITS[field]}, or leave it empty.`; return; }
    delete wrong[field];
    if (draft[field] === n) return;
    draft[field] = n;
    save();
  }
  const shown = (v: number | "sp" | null) => (v === null || v === "sp" ? "" : String(v));
</script>

{#snippet number(field: NumberField, label: string, off = false)}
  <label class="num" class:bad={wrong[field]}><span>{label}</span>
    <input inputmode="numeric" maxlength="4" value={shown(draft[field])} placeholder={off ? "SP" : "Not set"} disabled={locked || off} aria-invalid={!!wrong[field]}
      onchange={(e) => setNumber(field, e.currentTarget)} /></label>
{/snippet}

<div class="edit">
  {#if locked}
    <p class="msg">This item isn't in the current game data. Your copy and its values are kept, but they can't be edited.</p>
  {:else}
    <div class="row">
      <span class="lb">Uncap</span>
      <div class="opts" role="group" aria-label="Uncap">
        <button class="opt" class:on={draft.uncap === null} aria-pressed={draft.uncap === null} onclick={() => setUncap(null)}>Not set</button>
        {#each Array(top + 1) as _, n}
          <button class="opt n" class:on={draft.uncap === n} aria-pressed={draft.uncap === n} aria-label={n === 1 ? "1 star" : `${n} stars`} onclick={() => setUncap(n)}>{n}<i>★</i></button>
        {/each}
      </div>
    </div>
    {#if item.max_uncap >= 6}
      <div class="row">
        <span class="lb">Transcendence</span>
        <div class="opts" role="group" aria-label="Transcendence">
          {#each STAGES as [value, text, long]}
            <button class="opt" class:n={typeof value === "number"} class:on={draft.transcendence === value} aria-pressed={draft.transcendence === value} aria-label={long} title={long}
              disabled={value !== null && value !== "none" && draft.uncap !== 5} onclick={() => setStage(value)}>{text}</button>
          {/each}
        </div>
        {#if draft.uncap !== 5}<small class="hint">Stages need 5 stars.</small>{/if}
      </div>
    {/if}
    <div class="nums">
      {@render number("level", "Level")}
      {#if item.kind === "weapon"}
        <div class="skill">{@render number("skill_level", "Skill level", draft.skill_level === "sp")}
          <button class="opt sp" class:on={draft.skill_level === "sp"} aria-pressed={draft.skill_level === "sp"} title="The game shows Skill SP on this weapon"
            onclick={() => { delete wrong.skill_level; draft.skill_level = draft.skill_level === "sp" ? null : "sp"; save(); }}>SP</button></div>
      {/if}
      <!-- A character's highest plus mark isn't confirmed yet: a carried-over value is shown, not editable. -->
      {#if item.kind !== "character"}{@render number("plus", "Plus marks")}
      {:else if draft.plus !== null}<div class="num"><span>Plus marks</span><b class="fixed">+{draft.plus}</b></div>{/if}
    </div>
    {#each Object.values(wrong) as text}<p class="msg bad" role="alert">{text}</p>{/each}
    {#if note}<p class="msg">{note}</p>{/if}
  {/if}
  {#if failed}
    <div class="msg bad" role="alert" {@attach (el) => el.scrollIntoView({ block: "nearest" })}>{failed.text}{#if failed.retry}<button class="again" onclick={save}>Try again</button>{/if}</div>
  {/if}
  <div class="foot">
    <span class="state" aria-live="polite">{phase === "saving" ? "Saving…" : phase === "saved" && !Object.keys(wrong).length ? "✓ Saved" : ""}</span>
    <button class="remove" disabled={removing} onclick={onremove}>{item.kind === "character" ? "Remove from Inventory" : "Remove this copy"}</button>
  </div>
</div>

<style>
  .edit { display: flex; flex-direction: column; gap: 11px; padding: 10px 0 2px; }
  .lb, .num > span { display: block; margin-bottom: 5px; font-size: 10.5px; font-weight: 800; color: var(--ink-2); }
  .opts { display: flex; flex-wrap: wrap; gap: 4px; }
  .opt { height: 28px; min-width: 28px; padding: 0 8px; border-radius: 8px; font-size: 11px; font-weight: 750; color: var(--ink-2); background: var(--card-2); border: 1px solid var(--edge-2); box-shadow: inset 0 1px 0 var(--hi); transition: background .2s, border-color .2s; }
  .opt.n { padding: 0 6px; font-variant-numeric: tabular-nums; }
  .opt i { font-style: normal; font-size: 9px; margin-left: 1px; }
  .opt:enabled:not(.on):hover { border-color: var(--gold); color: var(--ink); }
  .opt.on { background: var(--btn); color: var(--btn-ink); border-color: var(--btn-edge); text-shadow: 0 1px 0 var(--btn-edge); }
  .opt:disabled { opacity: .4; cursor: default; }
  .hint { display: block; margin-top: 4px; font-size: 10.5px; font-weight: 600; color: var(--ink-3); }
  .nums { display: flex; gap: 8px; align-items: flex-end; }
  .nums > :global(*) { flex: 1; min-width: 0; }
  .skill { display: flex; gap: 4px; align-items: flex-end; flex: 1.5 !important; }
  .skill .num { flex: 1; min-width: 0; }
  .sp { height: 30px; }
  .num input { width: 100%; height: 30px; padding: 0 9px; border-radius: 8px; font: inherit; font-size: 12px; font-weight: 750; color: var(--ink); background: var(--card-2); border: 1px solid var(--edge-2); outline: none; }
  .num input::placeholder { color: var(--ink-3); font-weight: 600; opacity: 1; font-size: 11px; }
  .num input:focus { border-color: var(--gold); box-shadow: 0 0 0 2px #e0ad4a44; }
  .fixed { display: block; height: 30px; line-height: 30px; font-size: 12px; }
  .num.bad input { border-color: var(--warn); }
  .msg { font-size: 11px; font-weight: 600; line-height: 1.4; color: var(--ink-2); }
  .msg.bad { padding: 7px 9px; border-radius: 9px; color: var(--ink); background: color-mix(in srgb, var(--warn) 18%, transparent); box-shadow: inset 3px 0 0 var(--warn); }
  .again { margin-left: 6px; font-weight: 800; text-decoration: underline; color: var(--accent-text); }
  .foot { display: flex; align-items: center; min-height: 26px; }
  .state { font-size: 11px; font-weight: 700; color: var(--ink-2); }
  .remove { margin-left: auto; padding: 5px 10px; border-radius: 8px; font-size: 11px; font-weight: 700; color: var(--ink-2); border: 1px solid var(--edge-2); }
  .remove:enabled:hover { color: var(--ink); border-color: var(--warn); }
  button:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
</style>
