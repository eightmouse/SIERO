<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title?: string;
    caption?: string;
    span?: number;
    accent?: boolean;
    children: Snippet;
    actions?: Snippet;
  }

  let { title, caption, span = 1, accent = false, children, actions }: Props = $props();
</script>

<section class="card" class:accent style:grid-column="span {span}">
  {#if title || actions}
    <header>
      <div>
        {#if title}<h2>{title}</h2>{/if}
        {#if caption}<p>{caption}</p>{/if}
      </div>
      {#if actions}<div class="actions">{@render actions()}</div>{/if}
    </header>
  {/if}
  {@render children()}
</section>

<style>
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--sp-4);
    padding: var(--sp-5);
    border-radius: var(--r-lg);
    background: var(--surface-1);
    border: 1px solid var(--border-1);
    box-shadow: var(--highlight);
    overflow: hidden;
  }

  .card.accent {
    background:
      radial-gradient(600px 240px at 0% 0%, var(--accent-soft), transparent 70%),
      var(--surface-1);
    border-color: color-mix(in srgb, var(--accent) 22%, var(--border-1));
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: var(--sp-4);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-body);
    font-weight: 600;
    color: var(--text-1);
  }
  p {
    margin: 2px 0 0;
    font-size: var(--fs-caption);
    color: var(--text-3);
  }
</style>
