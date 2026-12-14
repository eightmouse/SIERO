<script lang="ts">
  import { ELEMENTS, type Element } from "../elements";

  interface Props {
    value: Element | null;
    onchange: (element: Element | null) => void;
    size?: "sm" | "md";
  }

  let { value, onchange, size = "md" }: Props = $props();
</script>

<div class="picker {size}" role="radiogroup" aria-label="Element">
  {#each ELEMENTS as el (el.id)}
    <button
      class="chip"
      class:on={value === el.id}
      style:--c={el.color}
      role="radio"
      aria-checked={value === el.id}
      onclick={() => onchange(value === el.id ? null : el.id)}
    >
      <span class="dot"></span>
      {el.label}
    </button>
  {/each}
</div>

<style>
  .picker {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-2);
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 var(--sp-3) 0 10px;
    border-radius: var(--r-full);
    background: var(--surface-1);
    border: 1px solid var(--border-1);
    color: var(--text-2);
    font-size: var(--fs-caption);
    font-weight: 500;
    transition:
      background var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .sm .chip {
    height: 26px;
    font-size: var(--fs-micro);
  }
  .chip:hover {
    background: var(--surface-2);
    color: var(--text-1);
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--c);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--c) 18%, transparent);
  }

  .chip.on {
    color: var(--text-1);
    background: color-mix(in srgb, var(--c) 16%, transparent);
    border-color: color-mix(in srgb, var(--c) 50%, transparent);
  }
</style>
