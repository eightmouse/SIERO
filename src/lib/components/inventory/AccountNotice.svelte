<script lang="ts">
  /** What happened to the player's earlier account answers. It stays until they close it. */
  import { answers, closeNotice } from "../../account.svelte";
  import { allItems, keyOf } from "../../owned.svelte";

  const items = $derived(new Map(allItems().map((i) => [keyOf(i.kind, i.id), i.name])));
  const weapons = $derived([...new Set(answers.notice?.left_out ?? [])].map((id) => items.get(keyOf("weapon", id)) ?? "a weapon SIERO doesn't know").join(", "));
</script>

{#if answers.notice}
  <div class="notice" role="status">
    <p>{#if answers.notice.damaged}Your earlier account answers were damaged and couldn't be read. SIERO kept a copy of them and started without any. {/if}{#if weapons}The skills you chose for {weapons} were left out, because that copy isn't in your Inventory. Choose them again if you still have it.{/if}</p>
    <button onclick={closeNotice}>Got it</button>
  </div>
{/if}

<style>
  .notice { flex: none; display: flex; align-items: center; gap: 14px; padding: 8px 20px; line-height: 1.4; background: color-mix(in srgb, var(--warn) 18%, transparent); box-shadow: inset 3px 0 0 var(--warn); }
  p { flex: 1; font-weight: 650; } button { flex: none; padding: 5px 12px; border-radius: 8px; font-size: 11.5px; font-weight: 750; color: var(--ink); background: var(--card); border: 1px solid var(--edge); } button:hover { border-color: var(--gold); }
</style>
