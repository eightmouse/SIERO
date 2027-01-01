<script lang="ts">
  import { tick } from "svelte";
  import type { Copy, Progression } from "../../inventory";
  import { saveCopy, type Failure, type Item } from "../../owned.svelte";
  import { skillLevelAllowed } from "../../skill-level-policy";

  let { item, copy, locked = false, open = $bindable(false) }: {
    item: Item; copy: Copy; locked?: boolean; open?: boolean;
  } = $props();

  let mode = $state<"" | "clear" | "number" | "sp">("");
  let number = $state<number>();
  let revision = $state("");
  let saving = $state(false);
  let failed = $state<Failure | null>(null);
  let notice = $state("");
  let button = $state<HTMLButtonElement>();
  let field = $state<HTMLSelectElement>();
  const policy = $derived(copy.skill_level_policy);
  const current = $derived(copy.progression.skill_level);
  const currentLabel = $derived(current === "sp" ? "SP" : current ?? "Not specified");
  const stale = $derived(open && revision !== copy.revision);
  const draft = $derived<Progression["skill_level"] | undefined>(
    mode === "clear" ? null : mode === "sp" ? "sp" : mode === "number" ? number : undefined,
  );
  const valid = $derived(draft !== undefined && skillLevelAllowed(policy, draft));

  async function edit() {
    revision = copy.revision;
    mode = current !== null && skillLevelAllowed(policy, current) ? (current === "sp" ? "sp" : "number") : "";
    number = mode === "number" && typeof current === "number" ? current : undefined;
    failed = null;
    notice = "";
    open = true;
    await tick();
    field?.focus();
  }

  async function close() {
    open = false;
    await tick();
    button?.focus();
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (locked || saving || stale || draft === undefined || !skillLevelAllowed(policy, draft)) return;
    saving = true;
    failed = null;
    try {
      const result = await saveCopy(item, copy, { skill_level: draft });
      failed = result.failure ?? null;
    } finally {
      saving = false;
    }
    if (!failed) {
      notice = "Skill level saved.";
      await close();
    }
  }
</script>

<div class="skill">
  <div class="summary">
    <span><b>Skill level</b> · {currentLabel}{#if current !== null && copy.unverified.includes("skill_level")} (not confirmed){/if}</span>
    <button class="again" aria-expanded={open} bind:this={button} disabled={saving || locked} onclick={open ? close : edit}>{open ? "Cancel" : "Edit level"}</button>
  </div>
  {#if open}
    {#if policy?.kind === "unknown" || policy === null}
      <p>{policy?.kind === "unknown" && policy.reason === "stage_not_confirmed" ? "Confirm the stage before entering a skill level." : "Skill levels for this copy aren’t verified."} You can clear the recorded value.</p>
    {/if}
    <form onsubmit={save}>
      <select aria-label="Skill level state" bind:this={field} bind:value={mode} disabled={saving || stale || locked}>
        <option value="" disabled>Choose a change</option>
        <option value="clear">Clear skill level</option>
        {#if policy?.kind === "numeric"}<option value="number">Set a number</option>{/if}
        {#if policy?.kind === "sp"}<option value="sp">Set SP</option>{/if}
      </select>
      {#if mode === "number" && policy?.kind === "numeric"}
        <input type="number" min={policy.min} max={policy.max} step="1" required aria-label="Skill level number" bind:value={number} disabled={saving || stale || locked} />
      {/if}
      <button class="again" disabled={saving || locked || stale || !valid}>{saving ? "Saving…" : "Save"}</button>
    </form>
    {#if stale || failed}<p role="alert">{stale ? "This copy changed. Reopen the skill level editor to review it." : failed?.text}</p>{/if}
  {/if}
  <span aria-live="polite">{notice}</span>
</div>

<style>
  .skill { border-top: 1px solid var(--edge-2); padding-top: 8px; }
  .summary, form { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .summary { justify-content: space-between; }
  form, p { margin-top: 6px; }
  [type="number"] { width: 64px; }
  select, input { min-height: 28px; border: 1px solid var(--edge); border-radius: 6px; color: var(--ink); background: var(--card); padding: 2px 5px; }
  .again { color: var(--accent-text); padding: 4px 6px; font-weight: 750; }
  .again:focus-visible { outline: 2px solid var(--focus); }
</style>
