<script lang="ts">
  /**
   * Inventory: the whole catalog, with what the player registered on top. Clicking an item that
   * isn't registered registers it; clicking a registered one only opens it.
   */
  import { tick, untrack } from "svelte";
  import { importAvailable, type Kind, type Previous, type Rarity } from "../lib/inventory";
  import { addPictures, imports, reading, unanswered } from "../lib/import.svelte";
  import { addCopy, allItems, canEdit, copiesOf, keyOf, loadInventory, offerOf, owned, possible, storageText, undoRemoval, type Failure, type Item } from "../lib/owned.svelte";
  import { families, familyOf, modifiers, modifiersOf } from "../lib/families";
  import { ELEMENTS } from "../lib/profile.svelte";
  import { lacksSkills, loadChoices } from "../lib/account.svelte";
  import { ui } from "../lib/state.svelte";
  import { art } from "../lib/art";
  import ElementMark from "../lib/components/ElementMark.svelte";
  import ScrollRail from "../lib/components/ScrollRail.svelte";
  import Account from "../lib/components/inventory/Account.svelte";
  import AccountNotice from "../lib/components/inventory/AccountNotice.svelte";
  import Import from "../lib/components/inventory/Import.svelte";
  import ItemPanel from "../lib/components/inventory/ItemPanel.svelte";
  import Picture from "../lib/components/inventory/Picture.svelte";
  import SkillsNotice from "../lib/components/inventory/SkillsNotice.svelte";
  import Stars from "../lib/components/inventory/Stars.svelte";

  const KINDS: [Kind, string][] = [["character", "Characters"], ["weapon", "Weapons"], ["summon", "Summons"]];
  const RARITIES: Rarity[] = ["SSR", "SR", "R"];
  const HELD = [["all", "All"], ["yes", "Owned"], ["no", "Not Owned"]] as const;
  const TYPES = ["Sabre", "Dagger", "Spear", "Axe", "Staff", "Gun", "Melee", "Bow", "Harp", "Katana"];
  const RACES = ["Human", "Erune", "Draph", "Harvin", "Primal", "Other"];
  /** The extra filters, and which kind each belongs to. */
  type More = "family" | "modifier" | "race" | "specialty" | "type" | "max";
  const NONE = (): Record<More, string[]> => ({ family: [], modifier: [], race: [], specialty: [], type: [], max: [] });
  const MORE: { key: More; label: string; kinds: Kind[]; values: string[]; note?: string }[] = [
    { key: "family", label: "Weapon family", kinds: ["weapon"], values: families("weapon"), note: "Other includes items without a recorded family." },
    { key: "modifier", label: "Skill modifier", kinds: ["weapon"], values: modifiers, note: "Known skills only, including ones you can choose." },
    { key: "family", label: "Summon family", kinds: ["summon"], values: families("summon"), note: "Other includes items without a recorded family." },
    { key: "specialty", label: "Specialty", kinds: ["character"], values: TYPES },
    { key: "race", label: "Race", kinds: ["character"], values: RACES },
    { key: "type", label: "Weapon type", kinds: ["weapon"], values: TYPES },
    { key: "max", label: "Highest in the game", kinds: ["character", "weapon", "summon"], values: ["3", "4", "5", "6"], note: "What the item can reach, not your copy." },
  ];

  let kind = $state<Kind>("character");
  let query = $state("");
  let elements = $state<string[]>([]), rarities = $state<Rarity[]>([]);
  let held = $state<"all" | "yes" | "no">("all");
  let more = $state(NONE());
  let moreOpen = $state(false);
  let filterButton = $state<HTMLButtonElement>(), pop = $state<HTMLDivElement>();
  let picked = $state<string | null>(null);

  const shownMore = $derived(MORE.filter((m) => m.kinds.includes(kind) && m.values.length > 0));
  const moreCount = $derived(shownMore.reduce((n, m) => n + more[m.key].length, 0));
  const filtered = $derived(!!query.trim() || elements.length > 0 || rarities.length > 0 || held !== "all" || moreCount > 0 || ui.lacking);
  const flip = <T,>(list: T[], v: T) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);
  function reset() { query = ""; elements = []; rarities = []; held = "all"; more = NONE(); ui.lacking = false; }
  // Asked for here, after an import or from a team. Other filters could hide some of them.
  $effect(() => { if (ui.lacking) untrack(() => { query = ""; elements = []; rarities = []; held = "all"; more = NONE(); moreOpen = importing = false; kind = "weapon"; }); });

  const plain = (s: string) => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  /** One-off races are listed under Other. */
  const raceOf = (r: string) => RACES.find((x) => x.toLowerCase() === r.toLowerCase()) ?? "Other";
  const top = (i: Item) => [`${Math.max(3, i.max_uncap)}`];
  const has = (chosen: string[], values: string[]) => !chosen.length || values.some((v) => chosen.some((c) => c.toLowerCase() === v.toLowerCase()));

  const list = $derived.by(() => {
    const words = plain(query).split(/\s+/).filter(Boolean);
    return allItems().filter((i) => {
      if (i.kind !== kind) return false;
      if (words.length) { const text = plain(`${i.name} ${i.title ?? ""}`); if (!words.every((w) => text.includes(w))) return false; }
      // The open one stays in view after its last skill was chosen.
      if (ui.lacking && keyOf(i.kind, i.id) !== picked && !copiesOf(i).some(lacksSkills)) return false;
      if (elements.length && !elements.includes(i.element)) return false;
      if (rarities.length && (i.gone || !rarities.includes(i.rarity))) return false;
      // The open item stays in view when registering or removing it changes which side it is on.
      if (held !== "all" && owned.copies && keyOf(i.kind, i.id) !== picked && (copiesOf(i).length > 0) !== (held === "yes")) return false;
      if (kind === "character") return has(more.specialty, i.specialty) && has(more.race, i.race.map(raceOf)) && has(more.max, top(i));
      if (!has(more.family, familyOf(i))) return false;
      if (!has(more.modifier, modifiersOf(i))) return false;
      if (kind === "weapon") return has(more.type, i.weapon_type ? [i.weapon_type] : []) && has(more.max, top(i));
      return has(more.max, top(i));
    });
  });
  const item = $derived(allItems().find((i) => keyOf(i.kind, i.id) === picked) ?? null);
  const count = $derived.by(() => {
    if (!owned.copies) return null;
    const n = { character: 0, weapon: 0, summon: 0 };
    for (const rows of Object.values(owned.copies)) for (const c of rows) n[c.kind]++;
    return n;
  });
  /** Names that repeat with nothing else to tell them apart get their ID in the tooltip. */
  const twins = $derived.by(() => {
    const n = new Map<string, number>(), key = (i: Item) => `${i.kind}|${i.name}|${i.title}|${i.element}|${i.rarity}`;
    for (const i of allItems()) n.set(key(i), (n.get(key(i)) ?? 0) + 1);
    return (i: Item) => (n.get(key(i)) ?? 0) > 1;
  });

  // Only the rows near the view are on the page: laying out almost 3,000 tiles made scrolling stutter.
  const COLUMNS = 8, SPARE = 4, PAD = 14;
  let scroller = $state<HTMLDivElement>();
  let rowHeight = $state(131), view = $state(500), firstRow = $state(0);
  const rows = $derived(Math.ceil(list.length / COLUMNS));
  const fromRow = $derived(Math.max(0, Math.min(firstRow, rows - 1) - SPARE));
  const toRow = $derived(Math.min(rows, firstRow + Math.ceil(view / rowHeight) + 1 + SPARE));
  const from = $derived(fromRow * COLUMNS), shown = $derived(list.slice(from, toRow * COLUMNS));
  $effect(() => {
    kind; query; elements; rarities; held; more; ui.lacking;
    untrack(() => { firstRow = 0; if (scroller) scroller.scrollTop = 0; });
  });
  // Every tile of a category has the same height.
  $effect(() => {
    kind; const any = shown.length > 0;
    tick().then(() => { const tile = any && scroller?.querySelector<HTMLElement>(".tile"); if (tile && tile.offsetHeight) rowHeight = tile.offsetHeight + PAD; });
  });
  function scrolled() {
    if (!scroller) return;
    firstRow = Math.max(0, Math.floor((scroller.scrollTop - PAD) / rowHeight));
    // A focused tile that scrolls far away leaves the page: the list keeps the focus for it.
    const at = tileAt();
    if (at >= 0 && (at < from || at >= from + shown.length)) scroller.focus({ preventScroll: true });
  }
  /** Which entry has the focus, or -1. */
  const tileAt = () => { const el = document.activeElement as HTMLElement | null; return el?.classList.contains("tile") && scroller?.contains(el) ? Number(el.dataset.at) : -1; };
  async function focusAt(i: number) {
    if (!scroller) return;
    const top = PAD + Math.floor(i / COLUMNS) * rowHeight, below = top + rowHeight - scroller.clientHeight;
    if (scroller.scrollTop > top - PAD) scroller.scrollTop = top - PAD;
    else if (scroller.scrollTop < below) scroller.scrollTop = below;
    firstRow = Math.max(0, Math.floor((scroller.scrollTop - PAD) / rowHeight));
    await tick();
    scroller.querySelector<HTMLElement>(`[data-at="${i}"]`)?.focus({ preventScroll: true });
  }
  $effect(() => { if (ui.screen === "collection") untrack(() => { loadInventory(); loadChoices(); }); });

  // Importing screenshots. It stays as it is while the player looks at something else.
  let canRead = $state(false), importing = $state(false), dragging = $state(false);
  $effect(() => { if (owned.ready) importAvailable().then((yes) => (canRead = yes), () => (canRead = false)); });
  const canImport = $derived(canRead && canEdit());
  function startImport() { ui.account = false; moreOpen = false; importing = true; }
  $effect(() => { if (ui.account) importing = false; });
  const toCheck = $derived(imports.pictures.length && !importing ? unanswered() : 0);
  const isFiles = (e: DragEvent) => !!e.dataTransfer?.types.includes("Files");
  let still: ReturnType<typeof setTimeout> | undefined;
  /** A file dropped outside an input would otherwise open in place of SIERO. */
  function over(e: DragEvent) {
    if (!isFiles(e)) return;
    e.preventDefault();
    const here = ui.screen === "collection" && canImport;
    e.dataTransfer!.dropEffect = here ? "copy" : "none";
    dragging = here;
    clearTimeout(still);
    still = setTimeout(() => (dragging = false), 250);
  }
  function drop(e: DragEvent) {
    if (!isFiles(e)) return;
    e.preventDefault();
    dragging = false;
    if (ui.screen !== "collection" || !canImport || !e.dataTransfer!.files.length) return;
    startImport();
    addPictures([...e.dataTransfer!.files]);
  }

  // registering
  let busy = $state(false);
  let offer = $state<{ uid: string; previous: Previous } | null>(null);
  let failed = $state<Failure | null>(null);
  async function register(i: Item) {
    if (busy) return;
    busy = true;
    const { ok, failure } = await addCopy(i);
    busy = false;
    if (picked !== keyOf(i.kind, i.id)) return;
    failed = failure ?? null;
    offer = ok ? offerOf(i, ok) : null;
  }
  function press(i: Item) {
    const key = keyOf(i.kind, i.id), same = picked === key;
    if (!same) { offer = null; failed = null; }
    picked = key;
    if (!copiesOf(i).length && canEdit() && !i.gone) register(i);
    else if (same) tick().then(() => side?.querySelector<HTMLElement>(".copy button, .body button")?.focus());
  }

  // One Tab stop for the grid; arrow keys move inside it.
  let side = $state<HTMLElement>();
  const stop = $derived(shown.some((i) => keyOf(i.kind, i.id) === picked) ? picked : (() => { const i = list[Math.min(firstRow * COLUMNS, list.length - 1)]; return i ? keyOf(i.kind, i.id) : null; })());
  function arrows(e: KeyboardEvent) {
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: COLUMNS, ArrowUp: -COLUMNS, Home: -Infinity, End: Infinity }[e.key];
    const here = tileAt(), at = here >= 0 ? here : document.activeElement === scroller ? firstRow * COLUMNS : -1;
    if (step === undefined || at < 0 || !list.length) return;
    e.preventDefault();
    focusAt(Math.max(0, Math.min(list.length - 1, at + step)));
  }
  function escape(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    if (moreOpen) { if (pop?.contains(document.activeElement)) filterButton?.focus(); moreOpen = false; }
    else if (side?.contains(document.activeElement)) toItem();
  }

  // The undo message waits while it is pointed at or focused.
  let undoing = $state(false), hold = $state(false), undoFailed = $state("");
  const last = $derived(owned.removed[owned.removed.length - 1]);
  $effect(() => {
    if (!last || hold || undoing) return;
    const timer = setTimeout(dismiss, 10000);
    return () => clearTimeout(timer);
  });
  let bar = $state<HTMLDivElement>();
  // Removing takes its own button away: the keyboard goes on at Undo, and back to the item after it.
  $effect(() => { if (last && bar) untrack(() => { if (!bar!.contains(document.activeElement)) bar!.querySelector<HTMLElement>(".btn")?.focus({ preventScroll: true }); }); });
  async function toItem() {
    await tick();
    const i = list.findIndex((x) => keyOf(x.kind, x.id) === picked);
    if (i >= 0) focusAt(i); else side?.querySelector<HTMLElement>("button")?.focus();
  }
  function dismiss() {
    const inside = bar?.contains(document.activeElement);
    owned.removed = []; undoFailed = ""; hold = false;
    if (inside) toItem();
  }
  async function undo() {
    if (undoing || !last) return;
    undoing = true;
    const { ok, failure } = await undoRemoval();
    undoing = false;
    undoFailed = failure?.text ?? "";
    if (ok) { hold = false; kind = ok.kind; picked = keyOf(ok.kind, ok.item_id); offer = null; failed = null; toItem(); }
    else if (failure && !failure.retry) { picked = picked ?? null; failed = failure; toItem(); }
  }

  function label(i: Item) {
    const n = copiesOf(i).length;
    const mine = !owned.copies ? "" : !n ? ", not owned" : i.kind === "character" ? ", owned" : `, ${n} owned`;
    return `${i.name}${i.title ? `, ${i.title}` : ""}, ${i.gone ? "" : `${i.rarity} `}${i.element}${mine}`;
  }
</script>

<svelte:window ondragover={over} ondrop={drop} onclick={() => (moreOpen = false)} onkeydown={(e) => ui.screen === "collection" && escape(e)} />

<section class="screen" class:on={ui.screen === "collection"}>
  <div class="head">
    <div><h2 class="ptitle">Inventory</h2><p>{importing ? "What I recognized is selected. Nothing is registered until you save." : ui.account ? "Optional: say which classes and skills you have." : owned.copies || !owned.ready ? "Click what you own to register it." : "You can browse, but nothing can be registered right now."}{ui.account || importing ? "" : " SIERO builds your teams from what is registered here."}</p></div>
    <div class="kinds" role="group" aria-label="Category">
      {#each KINDS as [k, text]}
        <button class="chip" class:on={!ui.account && !importing && kind === k} aria-pressed={!ui.account && !importing && kind === k} onclick={() => { ui.account = importing = false; if (k !== "weapon") ui.lacking = false; if (kind !== k) { kind = k; moreOpen = false; more.family = more.modifier = []; } }}>{text}{#if count}<small>{count[k].toLocaleString("en-US")}</small>{/if}</button>
      {/each}
      <button class="chip" class:on={ui.account} aria-pressed={ui.account} onclick={() => { ui.account = true; moreOpen = false; }}>Account</button>
      {#if canImport}<button class="chip" class:on={importing} aria-pressed={importing} onclick={startImport}>Import screenshots{#if toCheck}<small>{toCheck}</small>{:else if !importing && reading()}<small>…</small>{/if}</button>{/if}
    </div>
  </div>

  {#if ui.account}
    <Account />
  {:else if importing}
    <Import onclose={() => (importing = false)} />
  {:else}
  <div class="panel shelf">
    <div class="tools">
      <label class="find"><span aria-hidden="true">⌕</span><input bind:value={query} placeholder="Search {KINDS.find(([k]) => k === kind)![1].toLowerCase()} by name…" aria-label="Search by name" />
        {#if query}<button aria-label="Clear the search" onclick={() => (query = "")}>×</button>{/if}</label>
      <div class="set" role="group" aria-label="Element">
        {#each ELEMENTS as e}<button class="el" class:on={elements.includes(e)} aria-pressed={elements.includes(e)} aria-label={e[0].toUpperCase() + e.slice(1)} onclick={() => (elements = flip(elements, e))}><ElementMark el={e} size={20} dim={elements.length > 0 && !elements.includes(e)} /></button>{/each}
      </div>
      <div class="set seg" role="group" aria-label="Rarity">
        {#each RARITIES as r}<button class:on={rarities.includes(r)} aria-pressed={rarities.includes(r)} onclick={() => (rarities = flip(rarities, r))}>{r}</button>{/each}
      </div>
      <div class="set seg" role="group" aria-label="Ownership">
        {#each HELD as [v, text]}<button class:on={held === v} aria-pressed={held === v} disabled={!owned.copies && v !== "all"} onclick={() => (held = v)}>{text}</button>{/each}
      </div>
      <button class="filter" bind:this={filterButton} class:on={moreCount > 0} aria-label={moreCount ? `Filters, ${moreCount} active` : "Filters"} title="Filters" aria-expanded={moreOpen} aria-controls="more-filters" onclick={(e) => { e.stopPropagation(); moreOpen = !moreOpen; }}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M1.8 2.5h12.4L9.6 8.2v4.1l-3.2 1.9v-6z" /></svg>{#if moreCount}<i aria-hidden="true">{moreCount}</i>{/if}</button>
      {#if moreOpen}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
        <div class="pop card" id="more-filters" bind:this={pop} role="group" aria-label="Filters" onclick={(e) => e.stopPropagation()}>
          {#each shownMore as m}
            <div class="grp" role="group" aria-label={m.label}><b>{m.label}</b>{#if m.note}<small>{m.note}</small>{/if}
              <div>{#each m.values as v}<button class:on={more[m.key].includes(v)} aria-pressed={more[m.key].includes(v)} onclick={() => (more[m.key] = flip(more[m.key], v))}>{m.key !== "max" ? v : v === "6" ? "Transcendence" : v === "3" ? "Up to 3★" : `${v}★`}</button>{/each}</div></div>
          {/each}
          <button class="clear" aria-disabled={!moreCount} onclick={() => (more = NONE())}>Clear these filters</button>
        </div>
      {/if}
    </div>
    {#if owned.storage && owned.storage.state !== "ready"}<div class="state" role="status">{storageText(owned.storage)}</div>{/if}
    <AccountNotice />
    <SkillsNotice on={ui.lacking} toggle={() => (ui.lacking = !ui.lacking)} />
    <div class="lwrap">
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="grid" class:unread={!owned.copies} bind:this={scroller} bind:clientHeight={view} tabindex="-1" onscroll={scrolled} onkeydown={arrows}>
        <div class="rows" style:padding-top="{PAD + fromRow * rowHeight}px" style:padding-bottom="{18 + (rows - toRow) * rowHeight}px">
        {#each shown as i, n (keyOf(i.kind, i.id))}
          {@const key = keyOf(i.kind, i.id)}
          {@const copies = copiesOf(i)}
          {@const p = copies[0] && (i.gone ? copies[0].progression : possible(i, copies[0].progression))}
          <button class="tile {i.kind}" class:mine={copies.length > 0} class:sel={picked === key} data-at={from + n} tabindex={stop === key ? 0 : -1} aria-label={label(i)} data-tip={i.gone ? undefined : `${i.kind}:${i.id}`} data-tip-id={twins(i) ? i.id : undefined}
            style:--c={i.element && i.element !== "any" ? `var(--${i.element})` : "var(--gold)"} onclick={() => press(i)}>
            <span class="pic"><Picture item={i} copy={copies.length === 1 ? copies[0] : undefined} catalogCard />
              {#if i.element && i.element !== "any"}<span class="em"><ElementMark el={i.element} size={16} /></span>{/if}
              {#if !i.gone}<em class="rar">{i.rarity}</em>{/if}
              {#if copies.length > 1}<em class="many">×{copies.length}</em>{/if}
            </span>
            <span class="nm">{i.name}</span>
            <!-- What matters most about the item right now: the player's own values, else its version. -->
            {#if copies.some(lacksSkills)}<small class="lack">Choose skills</small>
            {:else if copies.length > 1}<small>{copies.length} copies</small>
            {:else if i.gone}<small>Not in game data</small>
            {:else if p && p.uncap !== null && i.kind !== "character"}<small><Stars kind={i.kind} uncap={p.uncap} max={i.max_uncap} transcendence={p.transcendence} size={11} /></small>
            {:else}<small>{i.title ?? (i.weapon_type ? i.weapon_type[0].toUpperCase() + i.weapon_type.slice(1) : "")}</small>{/if}
          </button>
        {:else}
          <div class="none">
            {#if owned.failed}<b>The Inventory could not be loaded.</b><button class="btn" onclick={loadInventory}>Try again</button>
            {:else if !owned.ready}<b>Loading…</b>
            {:else if held === "yes" && count && !count[kind]}<b>Nothing registered here yet.</b><button class="btn" onclick={reset}>Show everything</button>
            {:else}<b>Nothing matches.</b><button class="btn" onclick={reset}>Clear search and filters</button>{/if}
          </div>
        {/each}
        </div>
      </div>
      <ScrollRail target={scroller} right={3} />
    </div>
    <div class="foot"><span>{list.length.toLocaleString("en-US")} shown</span>{#if filtered}<button onclick={reset}>Clear search and filters</button>{/if}</div>
  </div>

  <aside class="panel side" bind:this={side} aria-label="Selected item">
    {#if item}
      {#key picked}<ItemPanel {item} {busy} bind:offer bind:failed onregister={() => register(item)} />{/key}
    {:else}
      <div class="hello"><img src={art("siero_chibi.png")} alt="" />
        {#if owned.copies || !owned.ready}<b>Pick something you own.</b><p>One click registers it. For weapons and summons, add each copy you have. Its uncap is optional.</p>
        {:else}<b>I can't read your Inventory.</b><p>You can still look around.</p>{/if}
      </div>
    {/if}
  </aside>
  {/if}

  {#if dragging}<div class="drop" aria-hidden="true"><b>Drop your screenshots</b></div>{/if}

  {#if last && !importing}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="undo card" bind:this={bar} onpointerenter={() => (hold = true)} onpointerleave={() => (hold = false)} onfocusin={(e) => (hold = (e.target as HTMLElement).matches(":focus-visible"))} onfocusout={() => (hold = false)}>
      <span role="status">{undoFailed || `Removed ${last.name}.`}{owned.removed.length > 1 && !undoFailed ? ` ${owned.removed.length} removals can be undone.` : ""}</span>
      <button class="btn dark" aria-disabled={undoing} onclick={undo}>{undoFailed ? "Try again" : "Undo"}</button>
      <button class="x" aria-label="Dismiss" onclick={dismiss}>×</button>
    </div>
  {/if}
</section>

<style>
  .head { position: absolute; left: 40px; right: 40px; top: 20px; display: flex; align-items: flex-end; }
  .head h2 { font-size: 30px; font-weight: 850; letter-spacing: -.03em; }
  .head p { color: var(--ink-2); margin-top: 3px; font-weight: 550; }
  .kinds { margin: 0 0 9px auto; display: flex; gap: 6px; }
  .chip { display: flex; align-items: center; gap: 7px; white-space: nowrap; padding: 8px 15px; border-radius: 999px; font-weight: 750; background: var(--card); border: 1px solid var(--edge); color: var(--ink-2); transition: .25s; box-shadow: inset 0 1px 0 var(--hi), 0 3px 10px var(--shadow); }
  .chip small { font-size: 10.5px; font-weight: 750; opacity: .85; font-variant-numeric: tabular-nums; }
  .chip:not(.on):hover { color: var(--ink); border-color: color-mix(in srgb, var(--gold) 70%, var(--edge)); }
  .chip.on, .seg button.on, .grp button.on { background: var(--btn); color: var(--btn-ink); border-color: var(--btn-edge); text-shadow: 0 1px 0 var(--btn-edge); }

  .shelf { left: 40px; top: 92px; width: 884px; bottom: 24px; display: flex; flex-direction: column; }
  .tools { position: relative; z-index: 4; flex: none; display: flex; align-items: center; gap: 10px; padding: 12px 18px; border-bottom: 1px solid var(--edge-2); }
  .find { flex: 1; min-width: 0; display: flex; align-items: center; gap: 7px; height: 32px; padding: 0 12px; border-radius: 999px; background: var(--card-2); border: 1px solid var(--edge-2); color: var(--ink-3); }
  .find:focus-within { border-color: var(--gold); box-shadow: 0 0 0 2px #e0ad4a44; }
  .find input { flex: 1; min-width: 0; font: inherit; font-weight: 650; color: var(--ink); background: none; border: 0; outline: none; } .find input::placeholder { color: var(--ink-3); opacity: 1; }
  .find button { font-size: 15px; line-height: 1; padding: 2px 4px; color: var(--ink-2); }
  .set { display: flex; }
  .el { padding: 3px; border-radius: 50%; border: 1.5px solid transparent; } .el.on { border-color: var(--gold); }
  .seg { padding: 2px; gap: 2px; border-radius: 10px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .seg button { height: 26px; padding: 0 9px; border-radius: 8px; border: 1px solid transparent; font-size: 11px; font-weight: 750; color: var(--ink-2); white-space: nowrap; }
  .seg button:enabled:not(.on):hover { color: var(--ink); background: var(--card); } .seg button:disabled { opacity: .4; cursor: default; }
  .filter { position: relative; flex: none; width: 34px; height: 32px; display: grid; place-items: center; border-radius: 10px; color: var(--ink-2); background: var(--card-2); border: 1px solid var(--edge-2); }
  .filter:hover, .filter.on { border-color: var(--gold); color: var(--ink); }
  .filter svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linejoin: round; } .filter.on svg { fill: var(--gold); }
  .filter i { position: absolute; right: -6px; top: -6px; min-width: 17px; height: 17px; display: grid; place-items: center; border-radius: 9px; font-style: normal; font-size: 10px; font-weight: 850; color: #4a2f04; background: linear-gradient(180deg, var(--gold-2), var(--gold)); }
  .pop { position: absolute; right: 18px; top: 50px; width: 372px; padding: 14px 16px; background: var(--overlay); box-shadow: 0 18px 44px #0005, inset 0 1px 0 var(--hi); display: grid; gap: 13px; max-height: 500px; overflow-y: auto; }
  .clear { justify-self: end; font-size: 11px; font-weight: 750; color: var(--ink-2); text-decoration: underline; text-underline-offset: 3px; } .clear[aria-disabled="true"] { opacity: .4; text-decoration: none; cursor: default; } .clear[aria-disabled="false"]:hover { color: var(--ink); }
  .grp b { font-size: 11px; font-weight: 850; } .grp small { margin-left: 7px; font-size: 10.5px; font-weight: 600; color: var(--ink-3); }
  .grp div { display: flex; flex-wrap: wrap; gap: 5px; margin-top: 6px; }
  .grp button { padding: 5px 10px; border-radius: 8px; font-size: 11px; font-weight: 700; color: var(--ink-2); background: var(--card-2); border: 1px solid var(--edge-2); } .grp button:not(.on):hover { border-color: var(--gold); color: var(--ink); }
  .state { flex: none; padding: 8px 20px; font-weight: 650; line-height: 1.4; background: color-mix(in srgb, var(--warn) 18%, transparent); box-shadow: inset 3px 0 0 var(--warn); }

  .lwrap { position: relative; flex: 1; min-height: 0; }
  .grid { position: absolute; inset: 0; overflow-y: auto; scrollbar-width: none; overflow-anchor: none; outline: none; }
  .rows { padding: 14px 20px 18px; display: grid; grid-template-columns: repeat(8, 1fr); gap: 14px 11px; align-content: start; }
  .tile { position: relative; min-width: 0; text-align: left; }
  .pic { position: relative; display: block; height: 84px; border-radius: 12px; overflow: hidden; border: 2px solid var(--edge); box-shadow: 0 4px 10px var(--shadow); background: radial-gradient(75% 90% at 50% 60%, color-mix(in srgb, var(--c) 26%, transparent), transparent 80%), var(--tile); transition: border-color .2s, box-shadow .2s; }
  .character .pic { height: 104px; }
  .em { position: absolute; left: 4px; bottom: 4px; line-height: 0; }
  em { font-style: normal; font-weight: 850; }
  .rar { position: absolute; right: 4px; top: 4px; padding: 1px 5px; border-radius: 5px; font-size: 9px; color: #fff; background: #1b2747b8; }
  .many { position: absolute; right: 4px; bottom: 4px; padding: 1px 6px; border-radius: 6px; font-size: 11px; color: #4a2f04; background: linear-gradient(180deg, var(--gold-2), var(--gold)); }
  .nm { display: block; margin-top: 5px; font-size: 11px; font-weight: 750; line-height: 1.25; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tile small.lack { font-weight: 800; color: var(--ink); background: color-mix(in srgb, var(--gold) 30%, transparent); border-radius: 5px; }
  .tile small { display: block; height: 14px; font-size: 10px; font-weight: 650; line-height: 14px; color: var(--ink-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* Not registered: grey and faint, words still readable. Registered: full colour in a gold frame. */
  .grid:not(.unread) .tile:not(.mine) .pic > :global(:first-child) { filter: grayscale(1); opacity: .42; }
  .grid:not(.unread) .tile:not(.mine) .pic { background: var(--card-2); box-shadow: none; }
  .grid:not(.unread) .tile:not(.mine) .em { opacity: .75; }
  .grid:not(.unread) .tile:not(.mine) .nm { color: var(--ink-2); font-weight: 650; }
  .mine .pic { border-color: var(--gold); box-shadow: 0 0 0 1px #e0ad4a66, 0 4px 10px var(--shadow); }
  .tile:hover .pic { border-color: var(--gold-2); box-shadow: 0 0 0 2px #e0ad4a66, 0 6px 14px var(--shadow); }
  .tile.sel .pic { border-color: #fff; box-shadow: 0 0 0 2px var(--gold), 0 0 14px #e0ad4a99; }
  .none { grid-column: 1 / -1; display: grid; justify-items: center; gap: 12px; padding-top: 120px; font-size: 13px; }
  .foot { flex: none; display: flex; align-items: center; gap: 14px; height: 34px; padding: 0 20px; border-top: 1px solid var(--edge-2); font-size: 11px; font-weight: 650; color: var(--ink-2); }
  .foot button { font-weight: 750; text-decoration: underline; color: var(--accent-text); }

  .side { right: 40px; top: 92px; width: 296px; bottom: 24px; border-radius: 24px; overflow: hidden; display: flex; flex-direction: column; }
  .hello { margin: auto; padding: 0 28px 20px; display: grid; justify-items: center; gap: 7px; text-align: center; } .hello img { width: 104px; filter: drop-shadow(0 8px 10px #0004); }
  .hello b { font-size: 14px; font-weight: 850; } .hello p { font-weight: 550; line-height: 1.5; color: var(--ink-2); }

  .drop { position: absolute; inset: 76px 28px 14px; z-index: 50; display: grid; place-items: center; border-radius: 26px; border: 3px dashed var(--gold); background: var(--overlay); opacity: .94; pointer-events: none; } .drop b { font-size: 22px; font-weight: 850; }
  .undo { position: absolute; left: 482px; bottom: 44px; transform: translateX(-50%); z-index: 40; display: flex; align-items: center; gap: 12px; max-width: 620px; padding: 8px 8px 8px 18px; border-radius: 18px; font-weight: 700; background: var(--overlay); border-color: color-mix(in srgb, var(--gold) 55%, var(--edge)); box-shadow: 0 16px 40px #0005, inset 0 1px 0 var(--hi); animation: up .25s var(--ease); }
  .undo .btn { padding: 7px 16px; } .undo .x { width: 26px; height: 26px; font-size: 16px; color: var(--ink-2); }
  @keyframes up { from { opacity: 0; transform: translate(-50%, 10px); } }
  button:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  @media (prefers-reduced-motion: reduce) { .undo { animation: none; } }
</style>
