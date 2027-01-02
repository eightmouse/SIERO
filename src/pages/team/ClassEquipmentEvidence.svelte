<script lang="ts">
  import type { ClassEquipmentDecision, ClassEquipmentOpeningAssessment } from "../../lib/personal";

  let { decision }: { decision: ClassEquipmentDecision } = $props();
  const opening = $derived(decision.opening);
  const WITHHELD: Record<Extract<ClassEquipmentOpeningAssessment, { status: "withheld" }>["reason"], string> = {
    class_not_confirmed: "The opening requires Wizard Origin.",
    needs_normal_plan: "This opening check requires the Normal Attack strategy.",
    action_unknown: "The opening does not specify a main character normal attack.",
    no_normal_attack: "The main character does not make a normal attack in the stated opening.",
    target_unverified: "The opening needs a single confirmed raid target.",
    crest_unknown: "The opening does not specify the main character’s Crest state at the trigger.",
    crest_element_mismatch: "The stated Crest element does not match the main character’s element.",
    invalid_crest_count: "The stated Crest count is outside the supported range.",
    below_crest_threshold: "The main character has no Crest of their element at the trigger.",
  };
  const element = (value: string) => value[0].toUpperCase() + value.slice(1);
</script>

<h3>{decision.equipped?.name}</h3>
{#if opening?.status === "counted"}
  <p><b>Stated opening</b> · {opening.hits} {element(opening.element)} hits to one raid foe · {opening.charge_bar_cost}% charge bar cost.</p>
  <p>The stated opening meets the action, target and same-element Crest conditions. These hits are excluded from ranking and raid requirement totals.</p>
{:else if opening?.status === "withheld"}
  <p><b>Opening effect not counted.</b> {WITHHELD[opening.reason]}</p>
{:else}
  <p>SIERO has no supported effect to count for this familiar.</p>
{/if}
