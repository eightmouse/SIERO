<script lang="ts">
  /** How the player wants to fight this raid: class, class skills and friend's summon. Everything
   *  left alone is SIERO's pick, from what the account says is available. */
  import { onMount } from "svelte";
  import { account, chooseClass, chosenClass, chosenSkills, chosenSupport, chooseSupport, choices, className, flipChosen, loadChoices, skillsFor, supportsFor } from "../../lib/account.svelte";
  import { openAccount } from "../../lib/state.svelte";

  let { raid, disabled }: { raid: string; disabled: boolean } = $props();
  onMount(loadChoices);
  const job = $derived(chosenClass()), skills = $derived(chosenSkills()), can = $derived(job ? skillsFor(job) : []);
  const lent = $derived(supportsFor(raid));
  const classes = $derived((choices.data?.classes ?? []).filter((c) => account.classes.includes(c.id)));
</script>

{#if !account.classes.length || !account.supports.length}
  <div class="todo"><p><b>Before the first team:</b> mark {[!account.classes.length && "the classes you've unlocked", !account.supports.length && "the summons your friends offer"].filter(Boolean).join(" and ")}. SIERO never assumes them.</p>
    <button class="btn" onclick={() => openAccount(account.classes.length ? "supports" : "classes")}>Set up your account</button></div>
{:else if choices.data}
  <label>Class <select value={job ?? ""} {disabled} onchange={(e) => chooseClass(e.currentTarget.value || null)}>
    <option value="">Automatic</option>{#each classes as c (c.id)}<option value={c.id}>{className(c.id)}</option>{/each}
  </select></label>
  {#if job && can.length}
    <fieldset {disabled}><legend>Class skills <small>{skills.length ? `${skills.length} of 3` : "Automatic"}</small></legend>
      {#each can as name (name)}{@const on = skills.includes(name)}<button class:on aria-pressed={on} aria-disabled={!on && skills.length === 3} onclick={() => { if (on || skills.length < 3) flipChosen(name); }}>{name}</button>{/each}
      {#if skills.length}<p>Only the skills you pick here are equipped.</p>{/if}
    </fieldset>
  {/if}
  {#if lent.length}
    <label>Friend's summon <select value={chosenSupport(raid)?.id ?? ""} {disabled} onchange={(e) => chooseSupport(raid, e.currentTarget.value || null)}>
      <option value="">Automatic</option>{#each lent as s (s.id)}<option value={s.id}>{s.name} {s.uncap}★</option>{/each}
    </select></label>
  {:else}
    <div class="todo"><p>None of the friends' summons you marked fits this raid's element.</p><button class="btn" onclick={() => openAccount("supports")}>Mark another one</button></div>
  {/if}
{/if}

<style>
  .todo { margin-top: 10px; padding-top: 10px; border-top: 1px solid var(--edge-2); } .todo p { font-size: 12px; font-weight: 600; line-height: 1.45; color: var(--ink-2); } .todo .btn { margin-top: 8px; padding: 7px 14px; }
  fieldset { min-width: 0; margin: 10px 0 0; padding: 0; border: 0; display: flex; flex-wrap: wrap; gap: 5px; } legend { padding: 0 0 5px; font-weight: 800; color: var(--ink-2); } legend small { margin-left: 6px; font-weight: 650; }
  fieldset button { padding: 4px 9px; border-radius: 8px; font-size: 11px; font-weight: 700; color: var(--ink-2); background: var(--card); border: 1px solid var(--edge-2); }
  fieldset button.on { background: var(--btn); color: var(--btn-ink); border-color: var(--btn-edge); } fieldset button[aria-disabled="true"] { opacity: .5; }
  fieldset p { width: 100%; font-size: 11px; font-weight: 600; color: var(--ink-2); }
</style>
