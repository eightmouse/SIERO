<script lang="ts">
  import { sharedSkillLevelPolicy, skillLevelAllowed } from "../../skill-level-policy";
  import { untrack } from "svelte";
  import type { Copy, Progression } from "../../inventory";
  import { possible, saveWeaponSkillLevels, state as stateOf, type Failure, type Item } from "../../owned.svelte";

  let { item, copies, oncancel, onsaved }: {
    item: Item; copies: Copy[]; oncancel: () => void; onsaved: (count: number) => void;
  } = $props();
  // Freeze the preview and expected revisions together. A refreshed copy must be reviewed again.
  let choices = $state(untrack(() => copies.map((copy, index) => {
    const unverified = copy.unverified.includes("skill_level");
    const level = copy.progression.skill_level;
    return {
      uid: copy.uid, revision: copy.revision, index, level, unverified, policy: copy.skill_level_policy,
      stage: stateOf(item, possible(item, copy.progression)),
      selected: level === null || unverified,
    };
  })));
  let mode = $state<"" | "number" | "sp" | "clear">("");
  let number = $state<number | undefined>();
  let saving = $state(false);
  let failed = $state<Failure | null>(null);
  const selected = $derived(choices.filter((choice) => choice.selected));
  const revisions = $derived(new Map(copies.map((copy) => [copy.uid, copy.revision])));
  const stale = $derived(selected.some(({ uid, revision }) => revisions.get(uid) !== revision));
  const policy = $derived(sharedSkillLevelPolicy(selected.map((choice) => choice.policy)));
  const value = $derived<Progression["skill_level"] | undefined>(
    mode === "number" ? number : mode === "sp" ? "sp" : mode === "clear" ? null : undefined,
  );
  const valid = $derived(value !== undefined && skillLevelAllowed(policy, value));

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (saving || stale || !selected.length || value === undefined || !skillLevelAllowed(policy, value)) return;
    const skillLevel = value;
    const targets = selected.map(({ uid, revision }) => ({ uid, revision }));
    saving = true;
    failed = null;
    try {
      const result = await saveWeaponSkillLevels(item, targets, skillLevel);
      if (result.failure) failed = result.failure;
      else onsaved(result.ok.length);
    } finally {
      saving = false;
    }
  }
</script>

<form class="batch" onsubmit={save}>
  <fieldset disabled={saving}>
    <legend>Which copies should change?</legend>
    <p>Copies with confirmed levels start unselected. Each copy keeps its other progression and skills.</p>
    <div class="choices">
      {#each choices as choice (choice.uid)}
        <label>
          <input type="checkbox" bind:checked={choice.selected} />
          <span><b>Copy {choice.index + 1}</b> · {choice.stage}
            <small>{choice.level === null ? "Skill level not specified" : choice.level === "sp" ? "Skill SP" : "Skill level " + choice.level}{choice.unverified && choice.level !== null ? " (not confirmed)" : ""}</small>
          </span>
        </label>
      {/each}
    </div>
    <div class="value">
      <select aria-label="New skill level state" bind:value={mode}>
        <option value="" disabled>Choose a change</option>
        {#if policy?.kind === "numeric"}<option value="number">Set a number</option>{/if}
        {#if policy?.kind === "sp"}<option value="sp">Set SP</option>{/if}
        <option value="clear">Clear skill level</option>
      </select>
      {#if mode === "number" && policy?.kind === "numeric"}<input type="number" aria-label="New skill level number" bind:value={number} min={policy.min} max={policy.max} step="1" required />{/if}
    </div>
    {#if selected.length && !policy}<p>These copies have no common verified skill level. You can clear their levels together.</p>{/if}
  </fieldset>
  {#if failed || stale}
    <p class="failure" role="alert">{stale ? "The selection changed. Cancel and review the current copies before applying." : failed?.text}</p>
  {/if}
  <div class="actions">
    <button type="button" class="btn" disabled={saving} onclick={oncancel}>Cancel</button>
    <button class="btn dark" disabled={saving || stale || !valid || !selected.length}>{saving ? "Applying…" : `Apply to ${selected.length} ${selected.length === 1 ? "copy" : "copies"}`}</button>
  </div>
</form>

<style>
  .batch { margin: 8px 0 12px; padding: 10px; border: 1px solid var(--edge-2); border-radius: 10px; color: var(--ink-2); font-size: 11px; }
  fieldset { min-width: 0; padding: 0; border: 0; }
  legend { color: var(--ink); font-weight: 850; margin-bottom: 4px; }
  p { line-height: 1.4; }
  .choices { display: grid; gap: 3px; margin: 8px 0; }
  label { display: flex; gap: 7px; align-items: flex-start; padding: 5px; border-radius: 5px; background: var(--card-2); }
  label input { margin-top: 2px; }
  label small { display: block; color: var(--ink-3); }
  .value, .actions { display: flex; gap: 6px; margin-top: 8px; flex-wrap: wrap; }
  .actions { justify-content: flex-end; }
  .value select, .value input { padding: 5px; border: 1px solid var(--edge-2); border-radius: 6px; color: var(--ink); background: var(--card-2); font: inherit; }
  .value input { width: 52px; }
  .actions button { padding: 6px 9px; font-size: 11px; }
  button:disabled { opacity: .55; cursor: default; }
  .failure { margin-top: 6px; color: var(--ink); }
</style>
