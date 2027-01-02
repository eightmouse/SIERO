<script lang="ts">
  import { onMount } from "svelte";
  import { choices, equipmentOwned, loadChoices, unlockOf } from "../account.svelte";
  import { loadInventory } from "../owned.svelte";
  import { builder, chooseEquipment, equipmentChoiceFor } from "../current.svelte";
  import { openAccount, ui } from "../state.svelte";

  let { raid }: { raid: string } = $props();
  onMount(() => { void loadChoices(); void loadInventory(); });

  const options = $derived(choices.data?.class_equipment ?? []);
  const selected = $derived(equipmentChoiceFor(raid));
  const selectedValue = $derived(selected?.mode === "specific" ? "option:" + selected.id : selected?.mode ?? "empty");
  const legal = (option: (typeof options)[number]) => equipmentOwned(option.id) === true &&
    option.classes.some((id) => unlockOf("classes", id) !== "locked");
  const name = (id: string) => choices.data?.classes.find((row) => row.id === id)?.name ?? id;
  function change(event: Event & { currentTarget: HTMLSelectElement }) {
    const value = event.currentTarget.value;
    if (value === "empty" || value === "automatic") chooseEquipment(raid, { mode: value });
    else {
      const option = options.find((row) => "option:" + row.id === value && legal(row));
      if (option) chooseEquipment(raid, { mode: "specific", id: option.id });
    }
  }
</script>

{#if options.length}
  <div class="equipment">
    <label>Class equipment
      <select value={selectedValue} disabled={builder.pending || !!ui.reveal} onchange={change}>
        <option value="empty">Leave slot empty</option>
        <option value="automatic">Let SIERO choose</option>
        {#each options as option (option.id)}
          <option value={"option:" + option.id} disabled={!legal(option)}>{option.name} · {option.classes.map(name).join(", ")}{equipmentOwned(option.id) !== true ? equipmentOwned(option.id) === false ? " (absent)" : " (ownership unknown)" : !legal(option) ? " (class locked)" : ""}</option>
        {/each}
      </select>
    </label>
    <button disabled={builder.pending || !!ui.reveal} onclick={() => openAccount("equipment")}>Manage ownership</button>
  </div>
{/if}

<style>
  .equipment { margin-top: 8px; }
  label { display: grid; gap: 4px; font-size: 12px; font-weight: 750; color: var(--ink-2); }
  select { width: 100%; min-width: 0; min-height: 30px; color: var(--ink); background: var(--card); border: 1px solid var(--edge); padding: 3px 7px; border-radius: 8px; }
  button { margin-top: 5px; font-size: 11px; font-weight: 750; color: var(--accent-text); text-decoration: underline; }
</style>
