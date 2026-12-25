<script lang="ts">
  /** Weapons SIERO leaves out of every team until the player says which skills they have. */
  import { choices, lacksSkills } from "../../account.svelte";
  import { owned } from "../../owned.svelte";
  let { on, toggle }: { on: boolean; toggle: () => void } = $props();
  const n = $derived(choices.data ? (Object.values(owned.copies ?? {}).flat().filter(lacksSkills).length) : 0);
</script>

{#if n || on}
  <div class="lacking" role="status">
    <p>{n === 0 ? "All your weapons have their skills now." : n === 1 ? "SIERO can't use one of your weapons until you choose its skills." : `SIERO can't use ${n} of your weapons until you choose their skills.`}</p>
    <button aria-pressed={on} onclick={toggle}>{on ? "Show everything" : n === 1 ? "Show it" : "Show them"}</button>
  </div>
{/if}

<style>
  .lacking { flex: none; display: flex; align-items: center; gap: 14px; padding: 8px 20px; line-height: 1.4; background: color-mix(in srgb, var(--gold) 14%, transparent); box-shadow: inset 3px 0 0 var(--gold); }
  p { flex: 1; font-weight: 650; } button { flex: none; padding: 5px 12px; border-radius: 8px; font-size: 11.5px; font-weight: 750; color: var(--ink); background: var(--card); border: 1px solid var(--edge); } button:hover { border-color: var(--gold); }
</style>
