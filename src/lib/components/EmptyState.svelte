<script lang="ts">
  import type { Snippet } from "svelte";
  import type { House } from "@lucide/svelte";

  interface Props {
    icon: typeof House;
    title: string;
    text: string;
    actions?: Snippet;
  }

  let { icon: Icon, title, text, actions }: Props = $props();
</script>

<div class="empty">
  <div class="badge"><Icon size={22} strokeWidth={1.6} /></div>
  <h3>{title}</h3>
  <p>{text}</p>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</div>

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding: var(--sp-12) var(--sp-6);
  }
  .badge {
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    border-radius: var(--r-lg);
    background: var(--accent-soft);
    color: var(--accent-text);
    margin-bottom: var(--sp-4);
  }
  h3 {
    margin: 0;
    font-size: var(--fs-title);
    font-weight: 600;
  }
  p {
    margin: var(--sp-2) 0 0;
    max-width: 380px;
    color: var(--text-2);
  }
  .actions {
    display: flex;
    gap: var(--sp-2);
    margin-top: var(--sp-5);
  }
</style>
