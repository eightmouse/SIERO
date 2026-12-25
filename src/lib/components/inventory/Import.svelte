<script lang="ts">
  /**
   * Registering from screenshots: the pictures and what is on them on the left, what will be saved
   * on the right. Nothing is registered before the last button on the right.
   */
  import { onMount } from "svelte";
  import { loadChoices } from "../../account.svelte";
  import type { CatalogItem, Field, Progression } from "../../inventory";
  import { addPictures, choose, choosing, dropPicture, entryOf, forget, imports, keyOfItem, lines, readAgain, reading, save, unanswered, undecided, type Found, type Line, type Picture as Shot } from "../../import.svelte";
  import { allItems } from "../../owned.svelte";
  import { openLacking } from "../../state.svelte";
  import ElementMark from "../ElementMark.svelte";
  import ScrollRail from "../ScrollRail.svelte";
  import Picture from "./Picture.svelte";
  import Stars from "./Stars.svelte";
  let { onclose }: { onclose: () => void } = $props();
  onMount(() => { loadChoices(); });

  const SAYS: Partial<Record<NonNullable<Shot["outcome"]>, string>> = {
    levels_incomplete: "Some levels couldn't be read. Those stay “Not specified”.",
    too_small: "The items in this screenshot are very small, so check them carefully. A larger screenshot works better.",
    no_items: "No SSR items here. R and SR items are added by hand.",
    unsupported_screen: "I can't find an item list here. Use screenshots of your character, weapon or summon list.",
  };
  const plan = $derived(lines());
  const entries = $derived(plan.flatMap((l) => entryOf(l) ?? []));
  const open = $derived(unanswered() + undecided(plan).length);
  /** Higher values are what progress looks like, so they can be taken together. Lower ones are always answered one by one. */
  const higher = $derived(undecided(plan).filter((l) => !l.lower));
  const asked = $derived(plan.filter((l) => l.wrong || !l.result).length);
  const busy = $derived(reading()), waiting = $derived(choosing());
  const fresh = $derived(entries.reduce((n, e) => n + e.add.length, 0)), filled = $derived(entries.reduce((n, e) => n + e.update.length, 0));
  /** Where the player has to give a number comes first, and stays there while they type it. So does what would replace a registered value. */
  const last = (l: Line) => (!l.result || (imports.typed[l.group.key] !== undefined && !imports.more[l.group.key]) || l.swap ? 0 : 1);
  const sorted = $derived([...plan].sort((a, b) => last(a) - last(b)));
  /** What needs the player, from all screenshots. An answered one stays where it is. */
  const doubts = $derived(imports.pictures.flatMap((p) => p.found.filter((f) => f.asks)));
  const sure = $derived(imports.pictures.reduce((n, p) => n + p.found.filter((f) => !f.asks).length, 0));
  /** The selected item the player looks at more closely. */
  let looking = $state<number | null>(null);
  const at = $derived(imports.pictures.findIndex((p) => p.state === "reading"));

  let input = $state<HTMLInputElement>(), scroller = $state<HTMLDivElement>(), sums = $state<HTMLDivElement>();
  function picked() { if (input?.files?.length) addPictures([...input.files]); if (input) input.value = ""; }
  let leaving = $state(false);
  function leave() {
    if (!leaving && imports.pictures.some((p) => p.found.length)) { leaving = true; return; }
    leaving = false; forget(); onclose();
  }

  // Finding the item by name, for one cut-out at a time.
  let finding = $state<number | null>(null), query = $state("");
  const plain = (s: string) => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
  const hits = $derived.by(() => {
    const words = plain(query).split(/\s+/).filter(Boolean);
    if (finding === null || !words.length) return [];
    const order = { SSR: 0, SR: 1, R: 2 };
    return allItems().filter((i) => !i.gone && words.every((w) => plain(`${i.name} ${i.title ?? ""}`).includes(w))).sort((a, b) => order[a.rarity] - order[b.rarity]).slice(0, 12);
  });
  function find(f: Found) { finding = finding === f.id ? null : f.id; query = ""; }
  async function take(f: Found, i: CatalogItem) { finding = null; await choose(f, i); }

  const cap = (s: string) => s[0].toUpperCase() + s.slice(1);
  const about = (i: CatalogItem) => [i.title, i.weapon_type && cap(i.weapon_type), cap(i.kind)].filter(Boolean)[0];
  const color = (i: CatalogItem | null) => (i?.element && i.element !== "any" ? `var(--${i.element})` : "var(--gold)");
  const skill = (v: Progression["skill_level"]) => (v === "sp" ? "SP" : v);
  const stage = (v: Progression["transcendence"]) => (v === "none" ? "Not transcended" : v === "started" ? "Transcended, stage not known" : `Transcendence stage ${v}`);
  /** What was read, in words. The stars are drawn. */
  const values = (f: Found) => {
    const c = f.fields?.changes ?? {};
    return [c.transcendence != null && c.transcendence !== "none" ? stage(c.transcendence) : "", c.level != null ? `Lvl ${c.level}` : "", c.skill_level != null ? `Skill ${skill(c.skill_level)}` : ""].filter(Boolean).join(" · ");
  };
  /** The same for a small tile: the stars already show a transcendence. */
  const short = (f: Found) => { const c = f.fields?.changes ?? {}; return [c.level != null ? `Lvl ${c.level}` : "", c.skill_level != null ? `SL ${skill(c.skill_level)}` : ""].filter(Boolean).join(" · ") || (c.uncap != null ? "" : "No values read"); };
  const NAME: Record<Field, string> = { uncap: "Uncap", transcendence: "Transcendence", level: "Level", skill_level: "Skill level", plus: "Plus marks" };
  const shown = (field: Field, v: Progression[Field]) => (field === "uncap" ? `${v}★` : field === "transcendence" ? stage(v as Progression["transcendence"]) : field === "skill_level" ? `${skill(v as Progression["skill_level"])}` : `${v}`);
  const copies = (n: number) => `${n} ${n === 1 ? "copy" : "copies"}`;
  function says({ group: g, result }: Line): string {
    if (!result) return "";
    const n = result.entry?.add.length ?? 0;
    if (n) return g.kind === "character" ? "New" : g.registered.length ? `${copies(n)} more, ${g.total} in total` : n === 1 ? "New" : `New, ${copies(n)}`;
    return result.entry ? "Already registered, gets the values read" : g.registered.length > 1 ? `Already registered, ${copies(g.registered.length)}` : "Already registered";
  }
  const reason = ({ group: g }: Line) => (g.pictures > 1 ? "It is on several screenshots, and I can't tell whether they show the same copy." : "A copy you registered isn't on this screenshot with those values.");

  function focus(el: HTMLInputElement) { el.focus({ preventScroll: true }); el.closest("article")?.scrollIntoView({ block: "nearest" }); }
  function show(el: HTMLElement) { el.scrollIntoView({ block: "nearest" }); }
  /** The cut-out, drawn at its own size and scaled by the page. */
  function draw(canvas: HTMLCanvasElement, cut: ImageBitmap) {
    canvas.width = cut.width; canvas.height = cut.height;
    canvas.getContext("2d")?.drawImage(cut, 0, 0);
  }
</script>

{#snippet card(f: Found)}
  <article class:yes={f.answer === "yes"} class:off={f.answer === "skipped"} style:--c={color(f.item)} aria-label={f.item?.name ?? "Item not recognized"}>
    <div class="two">
      <span class="cut">{#if f.cut}<canvas use:draw={f.cut} aria-label="On your screenshot"></canvas>{:else}<small>No preview</small>{/if}</span>
      <span class="pic {f.item?.kind ?? ''}">{#if f.item}<Picture item={f.item} />{:else}<i aria-hidden="true">?</i>{/if}</span>
    </div>
    {#if f.item}
      <div class="nm">{#if f.item.element !== "any" && f.item.element}<ElementMark el={f.item.element} size={14} />{/if}<b title={f.item.name}>{f.item.name}</b></div>
      <small class="sub">{about(f.item)}</small>
      <div class="read" class:bare={f.bare}>
        {#if f.fields?.changes.uncap != null}<Stars kind={f.item.kind} uncap={f.fields.changes.uncap} max={f.item.max_uncap} transcendence={f.fields.changes.transcendence ?? null} size={11} />{/if}
        <span>{values(f) || (f.fields?.changes.uncap != null ? "" : f.failed || "No values read")}</span>
        {#if f.fields && !f.busy && Object.keys(f.fields.changes).length && f.answer !== "skipped"}<button class="link" onclick={() => (f.bare = !f.bare)}>{f.bare ? "Use values" : "Leave out values"}</button>{/if}
      </div>
    {:else}
      <div class="nm"><b>Which item is this?</b></div>
      <div class="offers">{#each f.offers.slice(0, 3) as i (keyOfItem(i))}<button disabled={f.busy} onclick={() => take(f, i)} title={i.title ?? undefined}><span class="mini {i.kind}"><Picture item={i} /></span><span>{i.name}{#if i.title}<small>{i.title}</small>{/if}</span></button>{:else}<p>I have no suggestion. Search for it by name.</p>{/each}</div>
    {/if}
    {#if f.asks === "values" && f.answer === "open"}<p class="why">Part of its values contradict each other, so I left that part out. Is the rest right?</p>
    {:else if f.asks === "sight" && f.answer === "open"}<p class="why">I can't show it from your screenshot. Is it the right item?</p>{/if}
    {#if finding === f.id}
      <div class="seek">
        {#if f.item}<div class="offers">{#each f.offers.filter((i) => keyOfItem(i) !== keyOfItem(f.item!)).slice(0, 3) as i (keyOfItem(i))}<button disabled={f.busy} onclick={() => take(f, i)}><span class="mini {i.kind}"><Picture item={i} /></span><span>{i.name}{#if i.title}<small>{i.title}</small>{/if}</span></button>{/each}</div>{/if}
        <input bind:value={query} use:focus placeholder="Search by name…" aria-label="Search the item by name" onkeydown={(e) => { if (e.key === "Escape") { e.stopPropagation(); finding = null; } }} />
        <div class="offers">{#each hits as i (keyOfItem(i))}<button disabled={f.busy} onclick={() => take(f, i)}><span class="mini {i.kind}"><Picture item={i} /></span><span>{i.name}<small>{[i.title, i.element && i.element !== "any" ? cap(i.element) : "", i.rarity].filter(Boolean).join(" · ")}</small></span></button>{:else}{#if query.trim()}<p>Nothing matches.</p>{/if}{/each}</div>
      </div>
    {/if}
    <div class="acts">
      {#if f.busy}<span role="status">Checking its values…</span>
      {:else if !f.asks}
        <button onclick={() => find(f)} aria-expanded={finding === f.id}>Other item</button>
        <button onclick={() => { f.answer = f.answer === "yes" ? "skipped" : "yes"; finding = null; }}>{f.answer === "yes" ? "Leave out" : "Select"}</button>
        <button class="link" onclick={() => { looking = finding = null; }}>Close</button>
      {:else if f.answer === "yes"}<span class="tick">✓ Confirmed</span><button class="link" onclick={() => (f.answer = "open")}>Undo</button>
      {:else if f.answer === "skipped"}<span>Skipped</span><button class="link" onclick={() => (f.answer = "open")}>Undo</button>
      {:else}
        {#if f.item}<button class="ok" onclick={() => { f.answer = "yes"; finding = null; }}>Confirm</button>{/if}
        <button onclick={() => find(f)} aria-expanded={finding === f.id}>{f.item ? "Other item" : "Search"}</button>
        <button onclick={() => { f.answer = "skipped"; finding = null; }}>Skip</button>
      {/if}
    </div>
  </article>
{/snippet}

<div class="panel shelf">
  <div class="bar">
    <input bind:this={input} type="file" accept="image/png,image/jpeg,image/webp" multiple hidden onchange={picked} />
    <button class="btn" class:dark={!plan.length} onclick={() => input?.click()}>{imports.pictures.length ? "Add more screenshots" : "Choose screenshots"}</button>
    <span role="status">{#if at >= 0}Reading screenshot {at + 1} of {imports.pictures.length}…{:else if imports.repeated}{imports.repeated} is already here.{:else if open + asked}{open + asked === 1 ? "1 item needs" : `${open + asked} items need`} your attention{:else if sure}Nothing left to answer. You can save.{:else if imports.pictures.length}Nothing left to answer.{:else}Or drop them anywhere in this window.{/if}</span>
    {#if leaving}<span class="sure">Nothing here is saved yet.</span><button class="btn" onclick={leave}>Discard</button><button class="btn" onclick={() => (leaving = false)}>Stay</button>
    {:else}<button class="x" aria-label="Close the import" title="Close" onclick={leave}>×</button>{/if}
  </div>
  <div class="lwrap">
    <div class="scroll" bind:this={scroller}>
      {#if imports.done}
        {@const d = imports.done}
        <div class="none" role="status">
          <b>{d.added || d.completed ? "Saved to your Inventory." : "Nothing had to be saved."}</b>
          <p>{[d.added && `${copies(d.added)} added`, d.completed && `${copies(d.completed)} updated`].filter(Boolean).join(", ")}{d.added || d.completed ? "." : ""}{#if d.left}{" "}{d.left} {d.left === 1 ? "item wasn't" : "items weren't"} answered and {d.left === 1 ? "wasn't" : "weren't"} saved.{/if}</p>
          {#if d.skills}<p>{d.skills === 1 ? "One new weapon" : `${d.skills} of the new weapons`} {d.skills === 1 ? "has" : "have"} skills you choose in the game. Until you say which, SIERO picks them for its teams, and you'd have to check them there.</p>
            <button class="btn dark" onclick={() => { forget(); onclose(); openLacking(); }}>Choose skills</button>{/if}
          <button class="btn" class:dark={!d.skills} onclick={() => { forget(); onclose(); }}>Show my Inventory</button>
        </div>
      {:else if !imports.pictures.length}
        <div class="none"><b>Drop screenshots of your lists here.</b>
          <p>Character, weapon and summon lists work. Several at once are fine. Items that two of them share are counted once, and I ask when I can't tell.</p>
          <p>I look for SSR items and read their stars, level and skill level where I can. What I recognize is selected for you, and I only ask about the rest. Nothing is saved until you press Save. Your screenshots aren't kept. If you correct an item, I keep its small cut-out on this computer to improve recognition.</p></div>
      {/if}
      {#if doubts.length}
        <section class="doubts" aria-label="Needs your attention">
          <header><b>Needs your attention</b><small>{unanswered() ? `${unanswered()} of ${doubts.length} left` : "All answered"}</small></header>
          <div class="cells">{#each doubts as f (f.id)}{@render card(f)}{/each}</div>
        </section>
      {/if}
      {#each imports.pictures as p (p.id)}
        {@const good = p.found.filter((f) => !f.asks).length}
        <section aria-label={p.name}>
          <header><b>{p.name}</b><small>{p.state === "waiting" ? "Waiting" : p.state === "reading" ? "Reading…" : p.state === "failed" ? "" : p.found.length ? `${good} recognized${good < p.found.length ? `, ${p.found.length - good} above` : ""}` : ""}</small>
            {#if p.state !== "reading"}<button class="link" onclick={() => dropPicture(p)}>Remove</button>{/if}</header>
          {#if p.state === "failed"}<p class="remark">{p.failed}{#if p.retry} <button class="link" onclick={() => readAgain(p)}>Try again</button>{/if}</p>
          {:else if p.outcome === "too_small" && !p.found.length}<p class="remark">The items in this screenshot are too small to recognize. Use a larger one.</p>
          {:else if p.outcome && SAYS[p.outcome]}<p class="remark">{SAYS[p.outcome]}</p>{/if}
          {#if p.found.some((f) => f.item && f.fields?.changes.transcendence && f.fields.changes.transcendence !== "none")}<p class="why">Transcended items can look different here, because I show their earlier art. Go by the name.</p>{/if}
          <div class="tiles">
            {#each p.found.filter((f) => !f.asks) as f (f.id)}
              {#if looking === f.id}<div class="wide" use:show>{@render card(f)}</div>
              {:else}
                <div class="tile" class:off={f.answer === "skipped"} style:--c={color(f.item)}>
                  <button class="look" onclick={() => { looking = f.id; finding = null; }} aria-label="{f.item?.name}: look closer or change">
                    <span class="cut"><canvas use:draw={f.cut!}></canvas></span><span class="pic {f.item?.kind}"><Picture item={f.item!} /></span>
                    <b title={f.item?.name}>{f.item?.name}</b>
                    <small>{#if f.bare}No values{:else}{#if f.fields?.changes.uncap != null}<Stars kind={f.item!.kind} uncap={f.fields.changes.uncap} max={f.item!.max_uncap} transcendence={f.fields.changes.transcendence ?? null} size={10} />{/if}{short(f)}{/if}</small>
                  </button>
                  <button class="mark" role="checkbox" aria-checked={f.answer === "yes"} aria-label="Save {f.item?.name}" disabled={f.busy} onclick={() => (f.answer = f.answer === "yes" ? "skipped" : "yes")}>{f.answer === "yes" ? "✓" : ""}</button>
                </div>
              {/if}
            {/each}
          </div>
        </section>
      {/each}
    </div>
    <ScrollRail target={scroller} right={3} />
  </div>
</div>

<aside class="panel side" aria-label="What will be saved">
  <h3>To save</h3>
  <div class="lwrap">
    <div class="scroll sums" bind:this={sums}>
      {#if higher.length > 1}<div class="many all"><span>{higher.length} items have higher values on your screenshots.</span><button onclick={() => { for (const l of higher) imports.swaps[l.swap!] = "take"; }}>Use all higher values</button></div>{/if}
      {#each sorted as l (l.group.key)}
        {@const g = l.group}
        <div class="line" class:ask={!l.result || l.wrong || (l.swap && !imports.swaps[l.swap])}>
          <span class="mini {g.kind}"><Picture item={l.item} /></span>
          <div>
            <b>{l.item.name}</b>
            {#if l.result && !l.wrong}<small>{l.lower ? "Your screenshot shows less than you registered." : l.swap ? "Your screenshot shows more than you registered." : says(l)}</small>{/if}
            {#each l.result?.replaces ?? [] as r}<small class="swap">{NAME[r.field]}: {shown(r.field, r.from)} → {shown(r.field, r.to)}</small>{/each}
            {#if l.swap}{@const key = l.swap}<div class="many" role="group" aria-label="Which values of {l.item.name} are right?">
                <button class:on={imports.swaps[key] === "keep"} aria-pressed={imports.swaps[key] === "keep"} onclick={() => (imports.swaps[key] = "keep")}>Keep mine</button>
                <button class:on={imports.swaps[key] === "take"} aria-pressed={imports.swaps[key] === "take"} onclick={() => (imports.swaps[key] = "take")}>Use new</button></div>{/if}
            {#if !l.result || l.wrong || imports.typed[g.key] !== undefined || imports.more[g.key]}
              {#if !l.result}<small>{reason(l)}</small>{/if}
              <div class="many" role="group" aria-label="How many {l.item.name} do you own in total?"><span>How many do you own in total?</span>
                {#each [0, 1, 2].map((n) => `${g.least + n}`) as n}<button class:on={imports.typed[g.key] === n} aria-pressed={imports.typed[g.key] === n} onclick={() => (imports.typed[g.key] = n)}>{n}</button>{/each}
                <input inputmode="numeric" maxlength="3" value={imports.typed[g.key] ?? ""} oninput={(e) => (imports.typed[g.key] = e.currentTarget.value)} aria-invalid={l.wrong} aria-label="Another number" placeholder="Other" /></div>
              {#if l.wrong}<small class="bad">Enter a number from {g.least} up.</small>{/if}
            {:else if g.kind !== "character"}<button class="link" onclick={() => (imports.more[g.key] = true)}>I own more</button>{/if}
          </div>
        </div>
      {:else}<p class="empty">Selected items appear here.</p>{/each}
    </div>
    <ScrollRail target={sums} right={3} />
  </div>
  <footer>
    {#if imports.failed}<p class="bad" role="alert">{imports.failed}</p>{/if}
    {#if plan.length}<p>{busy ? "You can save when all screenshots are read." : waiting ? "Checking the values of the item you picked." : asked ? `${asked === 1 ? "One item needs" : `${asked} items need`} a number first.` : !entries.length && !open ? "There is nothing new to save." : `${open ? `${open === 1 ? "One item still needs" : `${open} items still need`} your answer and won't be saved. ` : ""}${entries.length ? "Saving confirms the selected items and the values shown." : ""}`}</p>{/if}
    <button class="btn dark" disabled={busy || waiting || !!asked || !entries.length || imports.saving} onclick={() => save(entries)}>{imports.saving ? "Saving…" : !entries.length ? "Save" : `Save ${[fresh && `${fresh} new`, filled && `${filled} updated`].filter(Boolean).join(", ")}`}</button>
  </footer>
</aside>

<style>
  .shelf { left: 40px; top: 92px; width: 884px; bottom: 24px; display: flex; flex-direction: column; }
  .side { right: 40px; top: 92px; width: 296px; bottom: 24px; border-radius: 24px; overflow: hidden; display: flex; flex-direction: column; }
  .bar { flex: none; display: flex; align-items: center; gap: 12px; padding: 10px 18px; border-bottom: 1px solid var(--edge-2); font-weight: 650; color: var(--ink-2); }
  .bar .btn { padding: 7px 16px; color: var(--ink); } .bar .btn.dark { color: var(--btn-ink); }
  .bar > .x, .bar > .sure { margin-left: auto; } .sure { color: var(--ink); font-weight: 750; }
  .x { width: 30px; height: 30px; border-radius: 50%; font-size: 20px; line-height: 1; color: var(--ink-2); } .x:hover { color: var(--ink); background: var(--card-2); }
  .lwrap { position: relative; flex: 1; min-height: 0; }
  .scroll { position: absolute; inset: 0; overflow-y: auto; scrollbar-width: none; padding: 14px 20px 18px; }
  .none { display: grid; justify-items: center; gap: 10px; padding: 110px 120px 0; text-align: center; } .none b { font-size: 16px; font-weight: 850; } .none p { font-weight: 550; line-height: 1.5; color: var(--ink-2); } .none .btn { margin-top: 8px; }
  section + section { margin-top: 20px; padding-top: 14px; border-top: 1px solid var(--edge-2); }
  header { display: flex; align-items: baseline; gap: 10px; } header b { min-width: 0; font-weight: 800; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } header small { font-weight: 650; color: var(--ink-2); } header .link { margin-left: auto; }
  .remark { margin-top: 7px; padding: 7px 12px; border-radius: 10px; font-weight: 600; line-height: 1.45; background: color-mix(in srgb, var(--warn) 18%, transparent); }
  .link { flex: none; font-size: 11px; font-weight: 750; color: var(--ink-2); text-decoration: underline; text-underline-offset: 3px; } .link:hover { color: var(--ink); }
  .cells { margin-top: 10px; display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; align-items: start; }
  article { min-width: 0; padding: 10px; border-radius: 14px; background: var(--card-2); border: 1.5px solid var(--edge-2); }
  article.yes { border-color: var(--gold); box-shadow: 0 0 0 1px #e0ad4a66; } article.off > :not(.acts) { opacity: .45; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .cut, .pic { position: relative; height: 104px; border-radius: 10px; overflow: hidden; display: grid; place-items: center; background: var(--card); color: var(--ink-3); }
  .pic { background: radial-gradient(75% 90% at 50% 60%, color-mix(in srgb, var(--c) 26%, transparent), transparent), var(--card); } .pic i { font-style: normal; font-size: 26px; font-weight: 850; }
  canvas { width: 100%; height: 104px; object-fit: contain; }
  .nm { display: flex; align-items: center; gap: 5px; margin-top: 8px; } .nm b { min-width: 0; font-size: 12px; font-weight: 800; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sub { display: block; font-size: 10.5px; font-weight: 600; color: var(--ink-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .read { display: flex; flex-wrap: wrap; align-items: center; gap: 3px 8px; margin-top: 5px; min-height: 16px; font-size: 11px; font-weight: 700; } .read .link { margin-left: auto; font-size: 10.5px; }
  .read.bare > :not(.link) { opacity: .4; text-decoration: line-through; }
  .acts { display: flex; align-items: center; gap: 6px; margin-top: 9px; font-size: 11px; font-weight: 700; color: var(--ink-2); }
  .acts button:not(.link) { padding: 5px 11px; border-radius: 8px; font-size: 11px; font-weight: 750; color: var(--ink); background: var(--card); border: 1px solid var(--edge-2); } .acts button:not(.link):hover { border-color: var(--gold); }
  .acts .ok { background: var(--btn) !important; color: var(--btn-ink) !important; border-color: var(--btn-edge) !important; } .tick { color: var(--ink); } .acts .link { margin-left: auto; }
  .offers { display: grid; gap: 4px; margin-top: 6px; } .offers p { font-size: 11px; font-weight: 600; color: var(--ink-2); }
  .offers button { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 3px; border-radius: 9px; text-align: left; font-size: 11px; font-weight: 700; border: 1px solid var(--edge-2); background: var(--card); } .offers button:hover { border-color: var(--gold); } .offers button:disabled { opacity: .5; }
  .offers button > span:last-child { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .offers small { display: block; font-size: 10px; font-weight: 600; color: var(--ink-2); overflow: hidden; text-overflow: ellipsis; }
  .mini { position: relative; flex: none; width: 46px; height: 28px; border-radius: 6px; overflow: hidden; background: var(--card-2); } .mini :global(.weapon) { padding: 1px; } .mini :global(small) { display: none; } .mini :global(svg) { width: 16px; height: 16px; }
  .seek { margin-top: 6px; } .seek .offers { max-height: 170px; overflow-y: auto; scrollbar-width: thin; }
  input:not([type="file"]) { font: inherit; font-weight: 650; color: var(--ink); background: var(--card); border: 1px solid var(--edge-2); border-radius: 8px; outline: none; } input:focus { border-color: var(--gold); box-shadow: 0 0 0 2px #e0ad4a44; }
  .seek input { width: 100%; height: 28px; margin-top: 6px; padding: 0 9px; font-size: 11px; }
  .all { margin: 0 0 12px; }
  .why { margin-top: 6px; font-size: 11px; font-weight: 600; line-height: 1.4; color: var(--ink-2); }
  .doubts { padding: 12px 14px 14px; border-radius: 16px; background: color-mix(in srgb, var(--warn) 12%, transparent); } .doubts + section { border-top: 0; }
  .tiles { margin-top: 10px; display: grid; grid-template-columns: repeat(4, 1fr); gap: 10px; align-items: start; } .wide { grid-column: span 2; }
  .tile { position: relative; min-width: 0; border-radius: 12px; background: var(--card-2); border: 1.5px solid var(--gold); } .tile.off { border-color: var(--edge-2); } .tile.off .look { opacity: .45; } .tile:hover { box-shadow: 0 0 0 1px var(--gold); }
  .look { width: 100%; display: grid; grid-template-columns: 1fr 1fr; gap: 5px; padding: 6px 7px 7px; text-align: left; } .look .cut, .look .pic { height: 78px; border-radius: 8px; } .look canvas { height: 78px; }
  .look b, .look small { grid-column: 1 / -1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .look b { font-size: 11.5px; font-weight: 800; } .look > small { display: flex; align-items: center; gap: 6px; height: 14px; margin-top: -3px; font-size: 10.5px; font-weight: 700; color: var(--ink-2); }
  .mark { position: absolute; right: 5px; top: 5px; width: 22px; height: 22px; border-radius: 7px; font-size: 12px; font-weight: 900; line-height: 1; color: var(--ink); background: var(--card); border: 1.5px solid var(--ink-3); } .mark[aria-checked="true"] { color: #4a2f04; background: linear-gradient(180deg, var(--gold-2), var(--gold)); border-color: var(--gold); }

  h3 { flex: none; padding: 15px 20px 11px; font-size: 15px; font-weight: 850; border-bottom: 1px solid var(--edge-2); }
  .sums { padding: 6px 18px 10px; } .empty { padding: 16px 2px; font-weight: 600; color: var(--ink-2); }
  .line { display: flex; gap: 10px; padding: 9px 0; border-bottom: 1px solid var(--edge-2); } .line > div { min-width: 0; flex: 1; } .line b { display: block; font-size: 12px; font-weight: 800; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .line small { display: block; font-size: 11px; font-weight: 600; line-height: 1.4; color: var(--ink-2); } .line .swap { color: var(--ink); font-weight: 750; }
  .ask { margin: 0 -10px; padding: 9px 10px; border-radius: 10px; background: color-mix(in srgb, var(--warn) 16%, transparent); }
  .many { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; margin-top: 5px; font-size: 11px; font-weight: 700; } .many span { flex: 0 0 100%; } .many input { width: 52px; height: 26px; text-align: center; font-size: 11px; }
  .many button { min-width: 28px; height: 26px; padding: 0 8px; border-radius: 8px; font-weight: 750; background: var(--card); border: 1px solid var(--edge-2); } .many button:hover { border-color: var(--gold); } .many button.on { background: var(--btn); color: var(--btn-ink); border-color: var(--btn-edge); } input[aria-invalid="true"] { border-color: var(--warn); }
  .bad { font-weight: 700 !important; color: var(--ink) !important; }
  footer { flex: none; padding: 12px 18px 16px; border-top: 1px solid var(--edge-2); display: grid; gap: 9px; } footer p { font-size: 11.5px; font-weight: 600; line-height: 1.4; color: var(--ink-2); } footer .btn { justify-content: center; } footer .btn:disabled { opacity: .5; pointer-events: none; }
  button:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
</style>
