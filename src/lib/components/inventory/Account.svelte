<script lang="ts">
  /** What the player has or hasn't unlocked. Optional, saved with the Inventory. */
  import { onMount } from "svelte";
  import { art } from "../../art";
  import { go, ui } from "../../state.svelte";
  import { account, answers, canAnswer, choices, classEquipment, equipmentOwned, setEquipmentOwned, loadChoices, lockedText, nextUnlock, readAccount, setSlots, setUnlock, unlockOf } from "../../account.svelte";
  import { owned } from "../../owned.svelte";
  import AccountNotice from "./AccountNotice.svelte";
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

  const said = (which: "classes" | "skills") => account[which].length + account.locked[which].length;
  const PAGES = $derived([["classes", "Classes", said("classes")], ["skills", "Class skills", said("skills")],
    ["equipment", "Class equipment", Object.keys(classEquipment.ownership).length]] as const);
  const OWNERSHIP = [[true, "Owned"], [false, "Absent"], [null, "Unknown"]] as const;
  let pendingEquipment = $state<string | null>(null);
  async function markEquipment(id: string, value: boolean | null) {
    pendingEquipment = id;
    try { await setEquipmentOwned(id, value); }
    finally { pendingEquipment = null; }
  }
  const has = (list: string[], ids: string[]) => ids.length > 0 && ids.every((id) => list.includes(id));
  const SAID = { unlocked: "unlocked", locked: "not unlocked", none: "not said" };

  let scroller = $state<HTMLDivElement>();
  $effect(() => { ui.accountPage; if (scroller) scroller.scrollTop = 0; });
  const SLOTS: [boolean | null, string][] = [[true, "Open"], [false, "Not open"], [null, "Not sure"]];
</script>

{#snippet all(name: string, which: "classes" | "skills", ids: string[])}
  {@const on = has(account[which], ids)}
  <button class="all" disabled={!canAnswer()} aria-label="{on ? 'Clear' : 'I have all'}: {name}" onclick={() => setUnlock(which, ids, on ? null : "unlocked")}>{on ? "Clear" : "I have all of these"}</button>
{/snippet}

<div class="panel shelf">
  <AccountNotice />
  <div class="tools">
    <div class="set" role="group" aria-label="Account">
      {#each PAGES as [id, text, n]}<button class:on={ui.accountPage === id} aria-pressed={ui.accountPage === id} onclick={() => (ui.accountPage = id)}>{text} <small>{n}</small></button>{/each}
    </div>
  </div>
  <div class="lwrap">
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="body" bind:this={scroller} tabindex="0" role="region" aria-label={PAGES.find(([id]) => id === ui.accountPage)![1]}>
      {#if !data}
        <div class="none">{#if choices.failed}<b>The class list could not be loaded.</b><button class="btn" onclick={loadChoices}>Try again</button>{:else}<b>Loading…</b>{/if}</div>
      {:else if ui.accountPage === "classes"}
        <p class="lead">Click once if you have it, twice if you don't, and a third time to clear it.</p>
        {#each rows as row}
          <section><h4>{row.name}{@render all(row.name, "classes", row.list.map((c) => c.id))}</h4>
            <div class="tiles">
              {#each row.list as c (c.id)}
                {@const is = unlockOf("classes", c.id)}
                <button class="cls" disabled={!canAnswer()} class:on={is === "unlocked"} class:off={is === "locked"} aria-label="{c.name}: {SAID[is ?? 'none']}" onclick={() => nextUnlock("classes", c.id)}>
                  <span class="face"><img src={art(`class_${c.name.toLowerCase().replace(/ /g, "_")}.png`)} alt="" loading="lazy" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} /></span>
                  <b>{c.name}</b>{#if is}<i aria-hidden="true">{is === "unlocked" ? "✓" : "✕"}</i>{/if}</button>
              {/each}
            </div></section>
        {/each}
      {:else if ui.accountPage === "skills"}
        <section><h4>Skills you can equip on another class{@render all("class skills", "skills", useful.map((s) => s.key))}</h4>
          <p class="lead">Only the skills that can change a team are listed. Click once if you have it, twice if you don't, and a third time to clear it.</p>
          <div class="chips">{#each useful as s (s.key)}{@const is = unlockOf("skills", s.key)}<button disabled={!canAnswer()} class:on={is === "unlocked"} class:off={is === "locked"} aria-label="{s.name}: {SAID[is ?? 'none']}" onclick={() => nextUnlock("skills", s.key)}>{is === "locked" ? "✕ " : ""}{s.name}</button>{/each}</div></section>
      {:else}
        <section><h4>Manatura</h4>
          <p class="lead">Record the familiars you own. SIERO does not infer ownership from class unlocks.</p>
          {#each data.class_equipment as option (option.id)}
            <div class="equipment" role="group" aria-label={option.name}>
              <div><b>{option.name}</b><small>{option.classes.map(id => data.classes.find(row => row.id === id)?.name ?? id).join(", ")}</small></div>
              <div class="set">
                {#each OWNERSHIP as [value, label]}
                  <button class:on={equipmentOwned(option.id) === value} aria-pressed={equipmentOwned(option.id) === value}
                    disabled={!canAnswer() || pendingEquipment !== null} onclick={() => markEquipment(option.id, value)}>{label}</button>
                {/each}
              </div>
            </div>
          {:else}<p>No class equipment options are available.</p>{/each}
        </section>
      {/if}
    </div>
    <ScrollRail target={scroller} right={3} />
  </div>
</div>

<aside class="panel side" aria-label="Your account">
  <h3>Your account</h3>
  <p>This is optional. SIERO picks the class and its skills for each team, and tells you when it isn't sure you have them. What you mark here settles that in advance.</p>
  <dl>
    {#each PAGES as [id, text, n]}
      <div><dt>{text}</dt><dd>{n ? `${n} marked` : "None marked"}</dd></div>
    {/each}
  </dl>
  <div class="slots" role="group" aria-labelledby="slots-q"><b id="slots-q">Are your two sub aura summon slots open?</b>
    <div class="set">{#each SLOTS as [v, text]}<button disabled={!canAnswer()} class:on={account.sub_aura_slots === v} aria-pressed={account.sub_aura_slots === v} onclick={() => setSlots(v)}>{text}</button>{/each}</div>
    {#if account.sub_aura_slots === null}<small>Until you say so, SIERO counts them as not open.</small>{/if}
  </div>
  {#if data}<button class="btn dark" onclick={() => go("raids")}>Pick a raid →</button>{/if}
  <div class="kept" class:warn={answers.state === "locked" || !!answers.failed} role="status"><p>{lockedText() || answers.failed || (answers.state === "ready" ? "Saved with your Inventory."
    : answers.state === "temporary" ? "Test session: what you say here is gone when SIERO closes." : "Loading…")}</p>
    {#if answers.lock === "failed" && owned.storage}<button class="btn" onclick={() => readAccount(owned.storage!)}>Try again</button>{/if}</div>
</aside>

<style>
  .equipment { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 9px 0; border-bottom: 1px solid var(--edge); }
  .equipment small { display: block; color: var(--ink-2); margin-top: 3px; }
  .shelf { left: 40px; top: 92px; width: 884px; bottom: 24px; display: flex; flex-direction: column; }
  .side { left: 944px; right: 40px; top: 92px; bottom: 24px; padding: 20px; display: flex; flex-direction: column; gap: 14px; line-height: 1.5; }
  .side h3 { font-size: 18px; font-weight: 850; } .side p { color: var(--ink-2); font-weight: 550; }
  .tools { flex: none; display: flex; align-items: center; gap: 10px; padding: 12px 18px; border-bottom: 1px solid var(--edge-2); }
  .set { display: flex; gap: 2px; padding: 2px; border-radius: 10px; background: var(--card-2); border: 1px solid var(--edge-2); }
  .set button { height: 26px; padding: 0 11px; border-radius: 8px; border: 1px solid transparent; font-size: 11px; font-weight: 750; color: var(--ink-2); white-space: nowrap; }
  .set button small { margin-left: 6px; font-size: 10.5px; opacity: .85; font-variant-numeric: tabular-nums; }
  .set button:not(.on):hover { color: var(--ink); background: var(--card); }
  .set button.on, .chips button.on { background: var(--btn); color: var(--btn-ink); border-color: var(--btn-edge); text-shadow: 0 1px 0 var(--btn-edge); }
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
  .cls.off, .chips button.off { opacity: .6; } .cls.off b { text-decoration: line-through; } .cls.off i { color: var(--ink-2); }
  .none { grid-column: 1 / -1; display: grid; justify-items: center; gap: 12px; padding: 60px 0; font-size: 14px; }
  dl div { display: flex; justify-content: space-between; padding: 8px 0; border-bottom: 1px solid var(--edge-2); } dt { color: var(--ink-2); font-weight: 600; } dd { font-weight: 800; }
  .slots { display: grid; gap: 8px; } .slots b { font-weight: 800; } .slots .set button { flex: 1; padding: 0 6px; } .slots small { font-size: 11px; font-weight: 600; color: var(--ink-2); }
  .side .btn { justify-content: center; }
  .side .kept { margin-top: auto; font-size: 11px; } .side .kept.warn { padding: 8px 10px; border-radius: 10px; color: var(--ink); background: color-mix(in srgb, var(--warn) 18%, transparent); }
  button:disabled { opacity: .5; cursor: default; pointer-events: none; }
</style>
