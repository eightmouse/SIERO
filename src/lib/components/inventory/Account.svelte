<script lang="ts">
  /** What the player has unlocked and can borrow. Stated once, kept apart from the Inventory. */
  import { onMount } from "svelte";
  import { art } from "../../art";
  import { go, ui } from "../../state.svelte";
  import { ELEMENTS } from "../../profile.svelte";
  import { summonArt } from "../../sample";
  import { account, choices, flipClass, flipSkill, loadChoices, saved, setAll, setSlots, setSupport } from "../../account.svelte";
  import ElementMark from "../ElementMark.svelte";
  import ScrollRail from "../ScrollRail.svelte";

  onMount(loadChoices);
  const data = $derived(choices.data);

  /** Class IDs start with the family and the row, two digits each. */
  const ROWS: [string, string][] = [["05", "Origin"], ["04", "Class V"], ["03", "Class IV and EX II"], ["02", "Class III and EX I"], ["01", "Class II"], ["00", "Class I"]];
  const rows = $derived.by(() => {
    const list = data?.classes ?? [], known = new Set(ROWS.map(([id]) => id));
    return [...ROWS.map(([id, name]) => ({ name, list: list.filter((c) => c.id.slice(2, 4) === id) })), { name: "Other classes", list: list.filter((c) => !known.has(c.id.slice(2, 4))) }].filter((r) => r.list.length);
  });
  /** Only skills that can change a team are asked for. */
  const useful = $derived((data?.skills ?? []).filter((s) => s.counts).sort((a, b) => a.name.localeCompare(b.name)));

  let query = $state(""), element = $state<string | null>(null), markedOnly = $state(false);
  const lent = $derived(Object.fromEntries(account.supports.map((s) => [s.id, s.uncap])));
  const lenders = $derived((data?.supports ?? []).filter((s) => (!element || s.element === element) && (!markedOnly || lent[s.id] !== undefined)
    && s.name.toLowerCase().includes(query.trim().toLowerCase())));

  const classes = $derived((data?.classes ?? []).filter((c) => account.classes.includes(c.id)).length);
  const skills = $derived(useful.filter((s) => account.skills.includes(s.key)).length);
  const supports = $derived((data?.supports ?? []).filter((s) => lent[s.id] !== undefined).length);
  const PAGES = $derived([["classes", "Classes", classes], ["skills", "Class skills", skills], ["supports", "Friends' summons", supports]] as const);
  const has = (list: string[], ids: string[]) => ids.length > 0 && ids.every((id) => list.includes(id));

  let scroller = $state<HTMLDivElement>();
  $effect(() => { ui.accountPage; if (scroller) scroller.scrollTop = 0; });
  const SLOTS: [boolean | null, string][] = [[true, "Open"], [false, "Not open"], [null, "Not sure"]];
</script>

{#snippet all(name: string, which: "classes" | "skills", ids: string[])}
  {@const on = has(account[which], ids)}
  <button class="all" aria-label="{on ? 'Clear' : 'Mark'} all: {name}" onclick={() => setAll(which, ids, !on)}>{on ? "Clear all" : "Mark all"}</button>
{/snippet}

<div class="panel shelf">
  <div class="tools">
    <div class="set" role="group" aria-label="Account">
      {#each PAGES as [id, text, n]}<button class:on={ui.accountPage === id} aria-pressed={ui.accountPage === id} onclick={() => (ui.accountPage = id)}>{text} <small>{n}</small></button>{/each}
    </div>
    {#if ui.accountPage === "supports" && data}
      <label class="find"><span aria-hidden="true">⌕</span><input bind:value={query} placeholder="Search by name…" aria-label="Search friends' summons by name" />
        {#if query}<button aria-label="Clear the search" onclick={() => (query = "")}>×</button>{/if}</label>
      <div class="els" role="group" aria-label="Element">
        {#each ELEMENTS as e}<button class:on={element === e} aria-pressed={element === e} aria-label={e[0].toUpperCase() + e.slice(1)} onclick={() => (element = element === e ? null : e)}><ElementMark el={e} size={20} dim={!!element && element !== e} /></button>{/each}
      </div>
      <div class="set"><button class:on={markedOnly} aria-pressed={markedOnly} onclick={() => (markedOnly = !markedOnly)}>Marked</button></div>
    {/if}
  </div>
  <div class="lwrap">
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="body" bind:this={scroller} tabindex="0" role="region" aria-label={PAGES.find(([id]) => id === ui.accountPage)![1]}>
      {#if !data}
        <div class="none">{#if choices.failed}<b>The class list could not be loaded.</b><button class="btn" onclick={loadChoices}>Try again</button>{:else}<b>Loading…</b>{/if}</div>
      {:else if ui.accountPage === "classes"}
        {#each rows as row}
          <section><h4>{row.name}{@render all(row.name, "classes", row.list.map((c) => c.id))}</h4>
            <div class="tiles">
              {#each row.list as c (c.id)}
                {@const on = account.classes.includes(c.id)}
                <button class="cls" class:on aria-pressed={on} onclick={() => flipClass(c.id)}>
                  <span class="face"><img src={art(`class_${c.name.toLowerCase().replace(/ /g, "_")}.png`)} alt="" loading="lazy" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} /></span>
                  <b>{c.name}</b>{#if on}<i aria-hidden="true">✓</i>{/if}</button>
              {/each}
            </div></section>
        {/each}
      {:else if ui.accountPage === "skills"}
        <section><h4>Skills you can equip on another class{@render all("class skills", "skills", useful.map((s) => s.key))}</h4>
          <p class="lead">Only the skills that can change a team are listed. The fixed skills of the classes you marked count already.</p>
          <div class="chips">{#each useful as s (s.key)}{@const on = account.skills.includes(s.key)}<button class:on aria-pressed={on} onclick={() => flipSkill(s.key)}>{s.name}</button>{/each}</div></section>
      {:else}
        <p class="lead">Pick the uncap your friend has. Only the uncaps SIERO can evaluate are offered.</p>
        <div class="lend">
          {#each lenders as s (s.id)}
            <div class="sum" class:on={lent[s.id] !== undefined} style:--c="var(--{s.element})">
              <span class="pic"><img src={art(summonArt(s.id))} alt="" loading="lazy" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} /><i><ElementMark el={s.element} size={14} /></i></span>
              <div><b title={s.name}>{s.name}</b>
                <span role="group" aria-label="{s.name}, {s.element}: uncap">{#each s.uncaps as u}<button class:on={lent[s.id] === u} aria-pressed={lent[s.id] === u} aria-label="{u} stars" onclick={() => setSupport(s.id, lent[s.id] === u ? null : u)}>{u}★</button>{/each}</span></div>
            </div>
          {:else}<div class="none"><b>{markedOnly && !supports ? "None marked yet." : "Nothing matches."}</b><button class="btn" onclick={() => { query = ""; element = null; markedOnly = false; }}>Show all</button></div>{/each}
        </div>
      {/if}
    </div>
    <ScrollRail target={scroller} right={3} />
  </div>
</div>

<aside class="panel side" aria-label="Your account">
  <h3>Your account</h3>
  <p>SIERO picks the class, its skills and the friend's summon for each team from what you mark here. Anything you leave out is never used.</p>
  <dl>
    {#each PAGES as [id, text, n]}
      <div class:todo={!n && id !== "skills"}><dt>{text}</dt><dd>{n ? `${n} marked` : id === "skills" ? "None marked" : "Needed"}</dd></div>
    {/each}
  </dl>
  <div class="slots" role="group" aria-labelledby="slots-q"><b id="slots-q">Are your two sub aura summon slots open?</b>
    <div class="set">{#each SLOTS as [v, text]}<button class:on={account.sub_aura_slots === v} aria-pressed={account.sub_aura_slots === v} onclick={() => setSlots(v)}>{text}</button>{/each}</div>
    {#if account.sub_aura_slots === null}<small>Until you say so, SIERO counts them as not open.</small>{/if}
  </div>
  {#if classes && supports}<button class="btn dark" onclick={() => go("raids")}>Pick a raid →</button>{/if}
  <p class="kept" class:warn={!saved.account} role="status">{saved.newer.account ? "These settings were saved by a newer SIERO. Changes here only last until you close it."
    : saved.account ? "Saved on this computer, apart from your Inventory." : "Couldn't be saved. Your changes only last until you close SIERO."}</p>
</aside>

<style>
  .shelf { left: 40px; top: 92px; width: 884px; bottom: 24px; display: flex; flex-direction: column; }
  .side { left: 944px; right: 40px; top: 92px; bottom: 24px; padding: 20px; display: flex; flex-direction: column; gap: 14px; line-height: 1.5; }
  .side h3 { font-size: 18px; font-weight: 850; } .side p { color: var(--ink-2); font-weight: 550; }
  .tools { flex: none; display: flex; align-items: center; gap: 10px; padding: 12px 18px; border-bottom: 1px solid var(--edge-2); }
  .set { display: flex; gap: 2px; padding: 2px; border-radius: 10px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .set button { height: 26px; padding: 0 11px; border-radius: 8px; border: 1px solid transparent; font-size: 11px; font-weight: 750; color: var(--ink-2); white-space: nowrap; }
  .set button small { margin-left: 6px; font-size: 10.5px; opacity: .85; font-variant-numeric: tabular-nums; }
  .set button:not(.on):hover { color: var(--ink); background: var(--card); }
  .set button.on, .chips button.on, .sum span button.on { background: var(--btn); color: var(--btn-ink); border-color: var(--btn-edge); text-shadow: 0 1px 0 var(--btn-edge); }
  .find { flex: 1; min-width: 0; display: flex; align-items: center; gap: 7px; height: 32px; padding: 0 12px; border-radius: 999px; background: var(--card-2); border: 1px solid var(--edge-2); color: var(--ink-3); }
  .find:focus-within { border-color: var(--gold); box-shadow: 0 0 0 2px #e0ad4a44; }
  .find input { flex: 1; min-width: 0; font: inherit; font-weight: 650; color: var(--ink); background: none; border: 0; outline: none; } .find input::placeholder { color: var(--ink-3); opacity: 1; }
  .els { display: flex; } .els button { padding: 3px; border-radius: 50%; border: 1.5px solid transparent; } .els button.on { border-color: var(--gold); }
  .lwrap { position: relative; flex: 1; min-height: 0; }
  .body { position: absolute; inset: 0; overflow-y: auto; scrollbar-width: none; padding: 16px 20px 20px; outline: none; }
  .body:focus-visible { box-shadow: inset 0 0 0 2px var(--gold); border-radius: 0 0 20px 20px; }
  section + section { margin-top: 20px; }
  h4 { display: flex; align-items: center; font-size: 13px; font-weight: 850; margin-bottom: 9px; }
  .all { margin-left: 12px; font-size: 11px; font-weight: 750; color: var(--ink-2); text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; } .all:hover { color: var(--ink); }
  .lead { margin-bottom: 12px; color: var(--ink-2); font-weight: 550; }
  .tiles { display: grid; grid-template-columns: repeat(5, 1fr); gap: 8px; }
  .cls { position: relative; display: flex; align-items: center; gap: 9px; min-width: 0; height: 46px; padding: 0 22px 0 5px; border-radius: 12px; text-align: left; background: var(--card-2); border: 1px solid var(--edge-2); transition: border-color .2s; }
  .cls b { font-size: 11.5px; font-weight: 750; line-height: 1.2; color: var(--ink-2); }
  .cls:hover { border-color: var(--gold); } .cls.on { border-color: var(--gold); box-shadow: inset 0 0 0 1px var(--gold); background: var(--card); } .cls.on b { color: var(--ink); }
  .cls i { position: absolute; right: 7px; top: 50%; translate: 0 -50%; font-style: normal; font-weight: 900; color: var(--gold); }
  .face { flex: none; width: 36px; height: 36px; border-radius: 9px; overflow: hidden; background: var(--card); opacity: .7; } .cls.on .face, .cls:hover .face { opacity: 1; }
  .face img { width: 100%; height: 100%; object-fit: cover; object-position: center 12%; display: block; }
  .chips { display: flex; flex-wrap: wrap; gap: 7px; }
  .chips button { padding: 7px 12px; border-radius: 9px; font-size: 11.5px; font-weight: 700; color: var(--ink-2); background: var(--card-2); border: 1px solid var(--edge-2); } .chips button:not(.on):hover { border-color: var(--gold); color: var(--ink); }
  .lend { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .sum { display: flex; gap: 10px; min-width: 0; padding: 6px; border-radius: 12px; background: var(--card-2); border: 1px solid var(--edge-2); } .sum.on { border-color: var(--gold); box-shadow: inset 0 0 0 1px var(--gold); background: var(--card); }
  .sum .pic { position: relative; flex: none; width: 78px; height: 46px; border-radius: 8px; overflow: hidden; background: color-mix(in srgb, var(--c) 18%, var(--card)); } .sum .pic img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .sum .pic i { position: absolute; left: 3px; bottom: 3px; line-height: 0; }
  .sum > div { min-width: 0; flex: 1; display: flex; flex-direction: column; justify-content: space-between; }
  .sum b { font-size: 11.5px; font-weight: 750; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sum div span { display: flex; gap: 4px; } .sum span button { padding: 2px 8px; border-radius: 7px; font-size: 11px; font-weight: 750; color: var(--ink-2); background: var(--card); border: 1px solid var(--edge-2); } .sum span button:not(.on):hover { border-color: var(--gold); color: var(--ink); }
  .none { grid-column: 1 / -1; display: grid; justify-items: center; gap: 12px; padding: 60px 0; font-size: 14px; }
  dl div { display: flex; justify-content: space-between; padding: 8px 0; border-bottom: 1px solid var(--edge-2); } dt { color: var(--ink-2); font-weight: 600; } dd { font-weight: 800; }
  .todo dd { color: var(--warn-ink, var(--ink)); } .todo dd::before { content: "! "; color: var(--warn); font-weight: 900; }
  .slots { display: grid; gap: 8px; } .slots b { font-weight: 800; } .slots .set button { flex: 1; padding: 0 6px; } .slots small { font-size: 11px; font-weight: 600; color: var(--ink-2); }
  .side .btn { justify-content: center; }
  .side .kept { margin-top: auto; font-size: 11px; } .side .kept.warn { padding: 8px 10px; border-radius: 10px; color: var(--ink); background: color-mix(in srgb, var(--warn) 18%, transparent); }
</style>
