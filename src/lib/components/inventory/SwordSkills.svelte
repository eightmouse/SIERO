<script lang="ts">
  /** The skills of one weapon copy, for weapons whose skills the player chooses in the game. */
  import { onMount } from "svelte";
  import type { Copy } from "../../inventory";
  import { answers, canAnswer, choices, loadChoices, lockedText, missingSlots, setWeaponSkill, skillsOf } from "../../account.svelte";

  let { copy }: { copy: Copy } = $props();
  onMount(loadChoices);
  const list = $derived(choices.data?.weapon_skills[copy.item_id] ?? []);
  const mine = $derived(skillsOf(copy));
  /** Stated and not in doubt. Otherwise SIERO assumes the highest stars, so every slot stays. */
  const stars = $derived(copy.unverified.includes("uncap") ? null : copy.progression.uncap);
  /** A skill already chosen stays visible, so it can be cleared. */
  const slots = $derived([...new Set(list.filter((s) => stars === null || stars >= s.from_uncap || mine[s.slot]).map((s) => s.slot))].sort((a, b) => a - b));
  /** The game gives this one only with an anklet, so it's never missing. */
  const optional = $derived(slots.filter((slot) => list.some((s) => s.slot === slot && s.optional)));
  const needed = $derived(slots.filter((s) => !optional.includes(s)));
  const missing = $derived(missingSlots(copy).length);
</script>

{#if slots.length}
  <div class="skills"><b>Its skills</b>
    {#each slots as slot}
      <label><span>Skill {slot}</span><select disabled={!canAnswer()} value={mine[slot] ?? ""} onchange={(e) => setWeaponSkill(copy, slot, e.currentTarget.value || null)}>
        <option value="">Not specified</option>
        {#each list.filter((s) => s.slot === slot) as s (s.key)}<option value={s.key}>{s.key === "none" ? `${s.name} (no Gauph Key)` : s.name}</option>{/each}
      </select></label>
    {/each}
    {#if lockedText() || answers.failed}<p role="alert"><b>{lockedText() || answers.failed}</b></p>{/if}
    {#if missing}<p>{needed.length === 1 ? "Choose the skill this copy has. SIERO needs it" : "Choose the skills this copy has. SIERO needs them"} to use it in teams. If one isn't in the list, SIERO can't use it yet.</p>{/if}
    {#if optional.length}<p>Skill {optional.join(" and ")} needs an anklet. Leave it at “Not specified” if this weapon has none.</p>{/if}
  </div>
{/if}

<style>
  .skills { display: grid; gap: 7px; margin-top: 12px; padding-top: 12px; border-top: 1px solid var(--edge-2); }
  .skills > b { font-size: 11px; font-weight: 850; }
  label { display: grid; grid-template-columns: 44px 1fr; align-items: center; gap: 8px; } label span { font-size: 11px; font-weight: 650; color: var(--ink-2); }
  select { min-width: 0; width: 100%; padding: 6px 8px; border-radius: 8px; font: inherit; font-size: 11.5px; font-weight: 700; color: var(--ink); background: var(--card); border: 1px solid var(--edge); }
  p { font-size: 11px; font-weight: 600; line-height: 1.45; color: var(--ink-2); }
  select:disabled { opacity: .5; }
</style>
