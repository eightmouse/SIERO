<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    variant?: "primary" | "secondary" | "ghost";
    disabled?: boolean;
    soon?: string;
    onclick?: () => void;
    children: Snippet;
  }

  let { variant = "secondary", disabled = false, soon, onclick, children }: Props = $props();
</script>

<button class="btn {variant}" disabled={disabled || !!soon} {onclick} title={soon ? `Arrives in ${soon}` : undefined}>
  {@render children()}
  {#if soon}<span class="soon">{soon}</span>{/if}
</button>

<style>
  .btn {
    height: 32px;
    display: inline-flex;
    align-items: center;
    gap: var(--sp-2);
    padding: 0 var(--sp-4);
    border-radius: var(--r-sm);
    font-size: var(--fs-caption);
    font-weight: 550;
    white-space: nowrap;
    transition:
      background var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out),
      opacity var(--dur-fast) var(--ease-out);
  }
  .btn:active:not(:disabled) {
    transform: scale(0.98);
  }

  .primary {
    background: var(--accent);
    color: #0b0d12;
  }
  .primary:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 88%, white);
  }

  .secondary {
    background: var(--surface-2);
    border: 1px solid var(--border-1);
    color: var(--text-1);
  }
  .secondary:hover:not(:disabled) {
    background: var(--surface-3);
    border-color: var(--border-2);
  }

  .ghost {
    color: var(--text-2);
    padding: 0 var(--sp-3);
  }
  .ghost:hover:not(:disabled) {
    background: var(--surface-1);
    color: var(--text-1);
  }

  .btn:disabled {
    opacity: 0.55;
  }

  .soon {
    font-size: 10px;
    font-weight: 600;
    padding: 1px 5px;
    border-radius: var(--r-xs);
    background: var(--surface-2);
    color: var(--text-3);
  }
  .primary .soon {
    background: rgba(0, 0, 0, 0.15);
    color: rgba(0, 0, 0, 0.6);
  }
</style>
