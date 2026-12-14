<script lang="ts">
  import Bookmark from "@lucide/svelte/icons/bookmark";
  import Swords from "@lucide/svelte/icons/swords";
  import PageHeader from "../lib/components/PageHeader.svelte";
  import EmptyState from "../lib/components/EmptyState.svelte";
  import Button from "../lib/components/Button.svelte";
  import { go } from "../lib/state.svelte";
</script>

<PageHeader title="Saved teams" subtitle="Teams you keep, per fight, with your notes." />

<div class="panel">
  <EmptyState icon={Bookmark} title="No saved teams" text="Teams you save from a build land here, ready to reopen and tweak.">
    {#snippet actions()}
      <Button onclick={() => go("build")}><Swords size={14} /> Build a team</Button>
    {/snippet}
  </EmptyState>
</div>

<style>
  .panel {
    border-radius: var(--r-lg);
    background: var(--surface-1);
    border: 1px dashed var(--border-2);
  }
</style>
