<script lang="ts">
  /** The side panel: what the selected item is, and the copies the player registered. */
  import { tick, untrack } from "svelte";
  import type { Copy, Previous } from "../../inventory";
  import { addCopy, also, canEdit, copiesOf, highest, offerOf, owned, possible, removeCopy, saveCopy, state as stateOf, type Failure, type Item } from "../../owned.svelte";
  import ElementMark from "../ElementMark.svelte";
  import ScrollRail from "../ScrollRail.svelte";
  import GroupSkillEditor from "./GroupSkillEditor.svelte";
  import CopyEditor from "./CopyEditor.svelte";
  import SwordSkills from "./SwordSkills.svelte";
  import Picture from "./Picture.svelte";
  import Stars from "./Stars.svelte";

  /** `offer` is what a copy removed earlier had, for the copy just registered. */
  let { item, offer = $bindable(null), failed = $bindable(null), busy, onregister }: {
    item: Item; offer: { uid: string; previous: Previous } | null; failed: Failure | null; busy: boolean; onregister: () => Promise<void> } = $props();

  const copies = $derived(copiesOf(item));
  let open = $state<string | null>(untrack(() => copies[copies.length - 1]?.uid ?? null));
  const selectedIndex = $derived(item.kind === "character" || item.gone ? -1 : copies.findIndex((copy) => copy.uid === open));
  const selectedCopy = $derived(copies[selectedIndex]);
  const selectedStage = $derived(selectedCopy ? stateOf(item, possible(item, selectedCopy.progression)) : "");
  const stageUnverified = $derived(selectedCopy?.unverified.some((field) => field === "uncap" || field === "transcendence"));
  // The shipped art has no verified stage renditions. Ultima and Atma files can
  // also repeat across elements, so a neutral plate is safer for those copies.
  const pictureMode = $derived(!selectedCopy ? "catalog" : item.series === "ultima" ? "neutral" : "generic");
  let working = $state(false);
  let grouping = $state(false);
  let batchNotice = $state("");
  let groupButton = $state<HTMLButtonElement>();
  let groupHost = $state<HTMLDivElement>();

  async function openGroup() {
    grouping = true;
    batchNotice = "";
    await tick();
    groupHost?.querySelector("input")?.focus();
  }

  async function closeGroup(count?: number) {
    grouping = false;
    if (count !== undefined) batchNotice = `Saved skill level for ${count} ${count === 1 ? "copy" : "copies"}.`;
    await tick();
    groupButton?.focus();
  }
  let body = $state<HTMLDivElement>();
  const cap = (s: string) => s[0].toUpperCase() + s.slice(1);

  // A copy that appears (registered, undone) opens; one that goes leaves the last one open.
  let seen = untrack(() => copies.map((c) => c.uid));
  $effect(() => {
    const now = copies.map((c) => c.uid), fresh = now.find((u) => !seen.includes(u));
    if (fresh !== undefined) { open = fresh; tick().then(() => body?.querySelector(`[data-uid="${fresh}"]`)?.scrollIntoView({ block: "nearest" })); }
    else if (open !== null && !now.includes(open)) open = now[now.length - 1] ?? null;
    seen = now;
  });

  /** When the control just used is gone, the keyboard goes on in the open copy. */
  async function keepFocus() { await tick(); if (document.activeElement === document.body) (body?.querySelector<HTMLElement>(".copy.open button.on") ?? body?.querySelector<HTMLElement>(".copy button, .own button"))?.focus(); }
  async function add() {
    if (working) return;
    working = true;
    failed = null;
    const { ok, failure } = await addCopy(item);
    failed = failure ?? null;
    offer = ok ? offerOf(item, ok) : null;
    working = false;
    keepFocus();
  }
  async function remove(copy: Copy) {
    if (working) return;
    working = true;
    failed = (await removeCopy(item, copy)).failure ?? null;
    working = false;
  }
  async function reuse(copy: Copy, { uncap, transcendence }: Previous["progression"]) {
    failed = (await saveCopy(item, copy, { uncap, transcendence })).failure ?? null;
    if (!failed?.retry) offer = null;
    keepFocus();
  }
</script>

<div class="top" style:--c={item.element && item.element !== "any" ? `var(--${item.element})` : "var(--gold)"}>
  <span class="pic {item.kind}"><Picture {item} mode={pictureMode} /></span>
  <div class="who">
    <h3>{item.name}</h3>
    {#if item.title}<p>{item.title}</p>{/if}
    {#if selectedCopy}
      <p class="stage-caption" aria-live="polite">Copy {selectedIndex + 1} · {selectedStage}{stageUnverified ? " (not confirmed)" : ""}</p>
    {/if}
    <div class="tags">
      {#if !item.gone}<span class="tag">{item.rarity}</span>{/if}
      {#if item.element}<span class="tag">{#if item.element !== "any"}<ElementMark el={item.element} size={13} />{cap(item.element)}{:else}Any element{/if}</span>{/if}
    </div>
  </div>
</div>
<div class="wrap">
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="body" bind:this={body}>
    {#if !item.gone}
      <dl>
        {#if item.weapon_type}<div><dt>Weapon type</dt><dd>{cap(item.weapon_type)}</dd></div>{/if}
        {#if item.specialty.length}<div><dt>Specialty</dt><dd>{item.specialty.map(cap).join(", ")}</dd></div>{/if}
        {#if item.race.length}<div><dt>Race</dt><dd>{item.race.map(cap).join(", ")}</dd></div>{/if}
        <!-- What the game allows. Never the player's own uncap. -->
        <div><dt>Highest in the game</dt><dd>{highest(item)}</dd></div>
      </dl>
    {/if}

    {#if !owned.copies}
      <p class="quiet">Your Inventory can't be read right now, so SIERO can't tell whether you own this.</p>
    {:else if copies.length}
      {#if item.kind === "character"}
        {@const more = also(copies[0])}
        <div class="own"><b>✓ In your Inventory</b><button class="remove" aria-disabled={working} onclick={() => remove(copies[0])}>Remove from Inventory</button></div>
        {#if more}<p class="also">Also recorded: {more.text}{more.open ? " (not confirmed)" : ""}</p>{/if}
      {:else}
      <div class="ch"><b>Your copies · {copies.length}</b>{#if !item.gone}<p>Leave any field <i>Not specified</i> if you’re unsure. See the team’s progression details for values SIERO used.</p>{/if}</div>
      {#if item.kind === "weapon" && !item.gone && copies.length > 1}
        <button class="group-button" bind:this={groupButton} aria-expanded={grouping}
          disabled={!canEdit() || grouping || working} onclick={openGroup}>Edit skill levels together</button>
      {/if}
      <p class="batch-notice" role="status">{batchNotice}</p>
      {#if grouping}
        <div bind:this={groupHost}><GroupSkillEditor {item} {copies} oncancel={() => closeGroup()} onsaved={closeGroup} /></div>
      {:else}
      {#each copies as copy, i (copy.uid)}
        {@const p = item.gone ? copy.progression : possible(item, copy.progression)}
        {@const isOpen = open === copy.uid }
        <div class="copy" class:open={isOpen} data-uid={copy.uid}>
            <button class="line" aria-expanded={isOpen} onclick={() => (open = isOpen ? null : copy.uid)}>
              <b>{i + 1}</b><span>{#if p.uncap !== null && !item.gone}<Stars kind={item.kind} uncap={p.uncap} max={item.max_uncap} transcendence={p.transcendence} />{/if}<small class:guess={p.uncap === null}>{stateOf(item, p)}</small></span><i>{isOpen ? "–" : "+"}</i>
            </button>
          {#if isOpen}
            {#if offer?.uid === copy.uid}
              <div class="offer"><p>A copy you removed earlier was <b>{stateOf(item, offer.previous.progression)}</b>. Is this the same one?</p>
                <div><button class="btn dark" onclick={() => reuse(copy, offer!.previous.progression)}>Yes, use that</button><button class="btn" onclick={() => { offer = null; keepFocus(); }}>No</button></div></div>
            {/if}
            {@const more = also(copy, item.gone)}
            <CopyEditor {item} {copy} removing={working} onremove={() => remove(copy)} />
            {#if item.kind === "weapon"}<SwordSkills {copy} />{/if}
            {#if more}<p class="also">Also recorded: {more.text}{more.open ? " (not confirmed)" : ""}</p>{/if}
          {/if}
        </div>
      {/each}
      {#if !item.gone}<button class="btn add" disabled={!canEdit()} onclick={add}>+ Add another copy</button>{/if}
      {/if}
      {/if}
    {:else}
      <p class="quiet">Not in your Inventory.</p>
      {#if !item.gone}<button class="btn dark add" disabled={!canEdit()} aria-disabled={busy} onclick={() => onregister().then(keepFocus)}>Register it</button>{/if}
    {/if}
    {#if failed}<p class="fail" role="alert">{failed.text}</p>{/if}
  </div>
  <ScrollRail target={body} right={-1} />
</div>

<style>
  .top { flex: none; display: flex; gap: 12px; padding: 16px 16px 12px; background: linear-gradient(180deg, color-mix(in srgb, var(--c) 20%, transparent), transparent); }
  .pic { position: relative; flex: none; width: 84px; height: 84px; border-radius: 14px; overflow: hidden; border: 2px solid var(--edge); background: var(--tile); box-shadow: 0 6px 14px var(--shadow); }
  .who { min-width: 0; }
  h3 { font-size: 16px; font-weight: 850; letter-spacing: -.02em; line-height: 1.15; overflow-wrap: anywhere; text-shadow: var(--heading-depth); }
  .who p { margin-top: 2px; font-size: 11px; font-weight: 650; color: var(--ink-2); }
  .tags { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 7px; }
  .wrap { position: relative; flex: 1; min-height: 0; display: flex; }
  .body { flex: 1; min-width: 0; overflow-y: auto; scrollbar-width: none; padding: 0 16px 16px; }
  dl { padding: 8px 0; border-top: 1px solid var(--edge-2); border-bottom: 1px solid var(--edge-2); }
  dl div { display: flex; justify-content: space-between; gap: 10px; padding: 2.5px 0; font-size: 11px; }
  dt { color: var(--ink-2); font-weight: 600; } dd { font-weight: 750; text-align: right; }
  .own { display: flex; align-items: center; margin-top: 12px; } .own b { font-size: 12px; font-weight: 850; }
  .remove { margin-left: auto; padding: 5px 10px; border-radius: 8px; font-size: 11px; font-weight: 700; color: var(--ink-2); border: 1px solid var(--edge-2); } .remove:hover { color: var(--ink); border-color: var(--warn); }
  .also { margin-top: 8px; font-size: 10.5px; font-weight: 600; line-height: 1.4; color: var(--ink-3); }
  .guess { font-style: italic; }
  .ch { margin: 12px 0 4px; } .ch b { font-size: 12px; font-weight: 850; } .ch p { margin-top: 3px; font-size: 10.5px; font-weight: 550; line-height: 1.4; color: var(--ink-2); }
  .group-button { margin: 4px 0; color: var(--accent-text); font-size: 11px; font-weight: 800; text-decoration: underline; }
  .group-button:disabled { opacity: .55; }
  .batch-notice:not(:empty) { margin: 4px 0; font-size: 11px; color: var(--ink-2); }
  .copy + .copy { border-top: 1px solid var(--edge-2); }
  .line { width: 100%; display: flex; align-items: center; gap: 9px; padding: 8px 0; text-align: left; }
  .line > b { flex: none; width: 20px; height: 20px; display: grid; place-items: center; border-radius: 6px; font-size: 10.5px; font-weight: 850; color: var(--accent-text); background: color-mix(in srgb, var(--gold) 20%, transparent); }
  .line span { flex: 1; min-width: 0; } .line small { display: block; font-size: 11px; font-weight: 650; color: var(--ink-2); }
  .line i { font-style: normal; font-weight: 800; color: var(--ink-3); }
  .line:hover small { color: var(--ink); }
  .copy.open { padding-bottom: 10px; }
  .offer { margin: 4px 0; padding: 9px 11px; border-radius: 12px; background: color-mix(in srgb, var(--gold) 15%, transparent); border: 1px solid color-mix(in srgb, var(--gold) 45%, transparent); }
  .offer p { font-size: 11px; font-weight: 600; line-height: 1.4; } .offer div { display: flex; gap: 6px; margin-top: 7px; } .offer .btn { padding: 6px 12px; font-size: 11px; }
  .btn.add { margin-top: 10px; width: 100%; justify-content: center; } .btn:disabled { opacity: .5; cursor: default; transform: none; }
  .quiet { margin-top: 12px; font-weight: 600; line-height: 1.45; color: var(--ink-2); }
  .fail { margin-top: 10px; padding: 8px 10px; border-radius: 9px; font-size: 11px; font-weight: 600; line-height: 1.4; background: color-mix(in srgb, var(--warn) 18%, transparent); box-shadow: inset 3px 0 0 var(--warn); }
  button:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
</style>
