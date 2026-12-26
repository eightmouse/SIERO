<script lang="ts">
  /** Weapons whose skills the player hasn't chosen yet. SIERO picks some for its teams, and says so there. */
  import { choices, lacksSkills } from "../../account.svelte";
  import { owned } from "../../owned.svelte";
  let { on, toggle }: { on: boolean; toggle: () => void } = $props();
  const n = $derived(choices.data ? (Object.values(owned.copies ?? {}).flat().filter(lacksSkills).length) : 0);
</script>

{#if n || on}
  <div class="lacking" role="status">
    <p>{n === 0 ? "All your weapons have their skills now." : n === 1 ? "You haven't said which skills one of your weapons has. Until you do, SIERO picks supported ones for its teams or leaves them out." : `You haven't said which skills ${n} of your weapons have. Until you do, SIERO picks supported ones for its teams or leaves them out.`}</p>
    <button aria-pressed={on} onclick={toggle}>{on ? "Show everything" : n === 1 ? "Show it" : "Show them"}</button>
  </div>
{/if}

<style>
  .lacking { flex: none; display: flex; align-items: center; gap: 14px; padding: 8px 20px; line-height: 1.4; background: color-mix(in srgb, var(--gold) 14%, transparent); box-shadow: inset 3px 0 0 var(--gold); }
  p { flex: 1; font-weight: 650; } button { flex: none; padding: 5px 12px; border-radius: 8px; font-size: 11.5px; font-weight: 750; color: var(--ink); background: var(--card); border: 1px solid var(--edge); } button:hover { border-color: var(--gold); }
</style>
