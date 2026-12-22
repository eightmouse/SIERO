<script lang="ts">
  import { art } from "../lib/art";
  import { ui, go, useSample, toast } from "../lib/state.svelte";
  import { summonArt } from "../lib/sample";
  import { allItems, copiesOf, loadInventory, owned, possible, storageText } from "../lib/owned.svelte";
  import { portrait } from "../lib/fit";
  import { profile, saveProfile, move, toggle, charOf, mcOf, summonOf, catalog, SLOTS, ELEMENTS, BACKGROUNDS } from "../lib/profile.svelte";
  import ElementMark from "../lib/components/ElementMark.svelte";
  import Stars from "../lib/components/inventory/Stars.svelte";
  import type { Status } from "../lib/api";

  let { fresh, status }: { fresh: boolean; status: Status | null } = $props();
  const greeting = (() => {
    const h = new Date().getHours();
    return h < 5 ? "Up late" : h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening";
  })();
  const soon = () => toast("Importing is coming soon");
  const cap = (s: string) => s[0].toUpperCase() + s.slice(1);

  // name, edited in place in the greeting
  let editing = $state(false);
  let nameInput: HTMLInputElement | undefined = $state();
  function startEdit() { editing = true; queueMicrotask(() => { nameInput?.focus(); nameInput?.select(); }); }
  function endEdit() { profile.name = profile.name.trim().slice(0, 24) || "Captain"; saveProfile(); editing = false; }

  // drag to reorder (the MC always stays first)
  let drag: { list: "chars" | "summons"; from: number } | null = $state(null);
  let over = $state("");
  function drop(list: "chars" | "summons", to: number) {
    if (drag && drag.list === list) move(profile[list], drag.from, to);
    drag = null; over = "";
  }

  let picking: "chars" | "summons" | null = $state(null);
  let query = $state("");
  let pickEl = $state<string>(profile.mains[0] ?? "fire");
  const match = (name: string, title = "") => (name + " " + title).toLowerCase().includes(query.trim().toLowerCase());
  // a search looks across every element; otherwise one element's list
  const shownChars = $derived(catalog.chars.filter((c) => (query ? match(c.name, c.title) : c.el === pickEl)).slice(0, 120));
  const shownSummons = $derived(catalog.summons.filter((s) => (query ? match(s.name) : s.el === pickEl)).slice(0, 120));
  let bgOpen = $state(false);

  // What the player registered. null while it can't be read: never shown as 0.
  $effect(() => { if (ui.screen === "home") loadInventory(); });
  const mine = $derived.by(() => {
    if (!owned.copies) return null;
    const rows = ELEMENTS.map((el) => ({ el, name: cap(el), chars: 0, weapons: 0 }));
    const total = { chars: 0, weapons: 0, summons: 0 };
    for (const i of allItems()) {
      const n = copiesOf(i).length;
      if (!n) continue;
      const key = i.kind === "character" ? "chars" : i.kind === "weapon" ? "weapons" : "summons";
      total[key] += n;
      const row = rows.find((r) => r.el === i.element);
      if (row && key !== "summons") row[key] += n;
    }
    return { rows, total, any: total.chars + total.weapons + total.summons > 0, maxC: Math.max(1, ...rows.map((r) => r.chars)), maxW: Math.max(1, ...rows.map((r) => r.weapons)) };
  });

  /** A favourite's uncap as the player registered it. Nothing is shown for one that isn't known. */
  function confirmed(id: string) {
    const item = allItems().find((i) => i.kind === "character" && i.id === id), copy = item && copiesOf(item)[0];
    if (!item || !copy || item.gone || copy.unverified.includes("uncap")) return null;
    const { uncap, transcendence } = possible(item, copy.progression);
    return uncap === null ? null : { uncap, transcendence: copy.unverified.includes("transcendence") ? null : transcendence, max: item.max_uncap };
  }

  let copied = $state(false);
  async function copyId() {
    if (!profile.playerId) return;
    await navigator.clipboard?.writeText(profile.playerId);
    copied = true; setTimeout(() => (copied = false), 1400);
  }
  function toggleMain(el: string) { toggle(profile.mains, el, 6); }
</script>

<!-- first launch -->
<section class="screen" class:on={ui.screen === "home" && fresh}>
  <div class="welcome">
    <span class="eye">Welcome aboard</span>
    <h1>Hi Captain, I'm SIERO.</h1>
    <p>Show me what you own, pick a raid, and I'll put together the best team you can make.</p>
    <div class="steps3">
      <div class="st card"><div class="n">01</div><b>Fill your Inventory</b>
        <p>Screenshot your characters, weapons and summons in the game and drop them here. Skins are fine. Nothing leaves your computer.</p>
        <div class="row"><button class="btn dark" onclick={soon}>Import screenshots</button><button class="btn" onclick={soon}>Add by hand</button></div></div>
      <div class="st card dim"><div class="n">02</div><b>Pick a raid</b><p>Every raid, sorted by difficulty, from everyday Omegas to endgame.</p><small>After step 1</small></div>
      <div class="st card dim"><div class="n">03</div><b>Get your team</b><p>Class, characters, grid and summons, each with a short reason why.</p><small>After step 2</small></div>
    </div>
    <div class="just">Just looking? <button onclick={() => useSample(true)}>Look around first</button></div>
  </div>
  <div class="siero"><img src={art("siero_chibi.png")} alt="" /><div class="say">Hi! Start by showing me what you own, or <b>look around</b> first.</div></div>
</section>

<!-- returning: the player's profile -->
<section class="screen" class:on={ui.screen === "home" && !fresh}>
  <h1 class="hello ptitle">{greeting},
    {#if editing}
      <input class="nm" bind:this={nameInput} bind:value={profile.name} style:width="{Math.max(4, profile.name.length + 1)}ch"
        onblur={endEdit} onkeydown={(e) => { if (e.key === "Enter" || e.key === "Escape") endEdit(); }} maxlength="24" />
    {:else}
      <button class="nm" title="Click to change your name" onclick={startEdit}>{profile.name}</button>
    {/if}
  </h1>

  <!-- showcase -->
  <div class="show panel">
    <!-- backdrop: the chosen scene, softly blurred and faded into the panel -->
    {#if profile.bg}
      <div class="backdrop" aria-hidden="true"><img src={art(profile.bg)} alt="" /></div>
      <div class="vignette" aria-hidden="true"></div>
    {/if}
    <div class="pnh"><b>Showcase</b><span>drag to reorder</span>
      <button class="bgbtn" onclick={(e) => { e.stopPropagation(); bgOpen = !bgOpen; }}>Backdrop</button></div>
    {#if bgOpen}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="bgpick card" onclick={(e) => e.stopPropagation()}>
        <button class="none" class:on={!profile.bg} title="No backdrop" onclick={() => { profile.bg = ""; saveProfile(); }}><span>None</span></button>
        {#each BACKGROUNDS as [file, label]}
          <button class:on={profile.bg === file} title={label} onclick={() => { profile.bg = file; saveProfile(); }}><img src={art(file)} alt="" /><span>{label}</span></button>
        {/each}
      </div>
    {/if}

    <!-- a short comment, like the game's profile comment -->
    <label class="comment"><span aria-hidden="true">“</span><input bind:value={profile.comment} onchange={saveProfile} maxlength="60" placeholder="Say something…" /><span aria-hidden="true">”</span></label>
    <div class="cards">
      {#each [mcOf(profile.mc)] as mc}
        <div class="fc mc">
          <div class="fr"><span class="un"><img src={art(mc.img)} alt="" draggable="false" use:portrait={{ zoom: 1 }} /></span><span class="shd"></span></div>
          <span class="ped" aria-hidden="true"></span>
          <i class="gem" style:background="var(--{mc.el})"></i><em class="tag">MC</em>
          <span class="info"><b>{mc.name}</b><span class="cls">Class</span></span>
        </div>
      {/each}
      {#each Array(SLOTS.chars) as _, i}
        {@const c = charOf(profile.chars[i] ?? "")}
        {@const known = c?.id ? confirmed(c.id) : null}
        {#if c}
          <div class="fc" data-tip={c.id ? `character:${c.id}` : undefined} class:over={over === `c${i}`} draggable="true" role="button" tabindex="0"
            title="Drag to reorder, click to change" onclick={() => (picking = "chars")} onkeydown={(e) => { if (e.key === "Enter") picking = "chars"; }}
            ondragstart={() => (drag = { list: "chars", from: i })} ondragover={(e) => { e.preventDefault(); over = `c${i}`; }}
            ondragleave={() => (over = "")} ondrop={() => drop("chars", i)} ondragend={() => { drag = null; over = ""; }}>
            <div class="fr" class:poses={ui.hoverPoses && c.alt}>
              <span class="un"><img class="p1" src={art(c.img)} alt="" draggable="false" use:portrait={{ zoom: 1 }} />
                {#if ui.hoverPoses && c.alt}<img class="p2" src={art(c.alt)} alt="" draggable="false" use:portrait={{ zoom: 1 }} />{/if}</span>
              <span class="shd"></span><span class="glint"></span>
            </div>
            <span class="ped" aria-hidden="true"></span>
            <i class="gem" style:background="var(--{c.el})"></i>
            <span class="info"><b>{c.name}</b>{#if known}<Stars kind="character" uncap={known.uncap} max={known.max} transcendence={known.transcendence} size={10} />{/if}</span>
          </div>
        {:else}
          <button class="fc empty" onclick={() => (picking = "chars")}><span class="fr"><span class="plus">+</span></span><span class="info"><b>Add</b></span></button>
        {/if}
      {/each}
    </div>

    <div class="slab"><span>Summons</span></div>
    <div class="sums">
      {#each Array(SLOTS.summons) as _, i}
        {@const sm = summonOf(profile.summons[i] ?? "")}
        {#if sm}
          <div class="stile" data-tip="summon:{sm.id}" class:over={over === `s${i}`} draggable="true" role="button" tabindex="0"
            title="Drag to reorder, click to change" onclick={() => (picking = "summons")} onkeydown={(e) => { if (e.key === "Enter") picking = "summons"; }}
            ondragstart={() => (drag = { list: "summons", from: i })} ondragover={(e) => { e.preventDefault(); over = `s${i}`; }}
            ondragleave={() => (over = "")} ondrop={() => drop("summons", i)} ondragend={() => { drag = null; over = ""; }}>
            <span class="sfr"><span class="sun"><img src={art(summonArt(sm.id))} alt="" draggable="false" /></span><span class="sglint"></span>
              <span class="sname">{sm.name}</span></span>
            <i class="sgem" aria-hidden="true"></i>
          </div>
        {:else}
          <button class="stile empty" aria-label="Add favourite summon" onclick={() => (picking = "summons")}>
            <span class="sfr"><span>+</span><span class="sglint"></span></span><i class="sgem" aria-hidden="true"></i>
          </button>
        {/if}
      {/each}
    </div>
  </div>

  <div class="side">
    <div class="panel coll">
      <div class="pnh"><b>Inventory</b><span class="legend"><span><i></i>characters</span><span><i class="w"></i>weapons</span></span></div>
      <div class="tot">
        <div><i aria-hidden="true"><svg viewBox="0 0 24 24"><circle cx="12" cy="8" r="4" /><path d="M4 21c1.5-4.5 4.5-6.5 8-6.5s6.5 2 8 6.5" /></svg></i><b>{mine?.total.chars ?? "–"}</b><span>characters</span></div>
        <div><i aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M14.5 3.5 20.5 3.5 20.5 9.5 9 21 3 15z" /><path d="M7 13l4 4" /></svg></i><b>{mine?.total.weapons ?? "–"}</b><span>weapons</span></div>
        <div><i aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M12 2.5 20 8l-3 11H7L4 8z" /><path d="M12 2.5 9 8h6zM4 8h16" /></svg></i><b>{mine?.total.summons ?? "–"}</b><span>summons</span></div>
      </div>
      {#if !mine || !mine.any}
        <div class="nothing"><p>{mine ? "Nothing registered yet." : owned.loading ? "Loading…" : storageText(owned.storage) || "Your Inventory could not be loaded."}</p>
          <button class="btn" onclick={() => go("collection")}>Open Inventory</button></div>
      {:else}
      <div class="rows">
        {#each mine.rows as e}
          <div class="er" style:--c="var(--{e.el})">
            <span class="en"><ElementMark el={e.el} size={18} />{e.name}</span>
            <span class="bars">
              <span class="gbar thin" title="{e.chars} characters" style:--w="{(e.chars / mine.maxC) * 100}%"><i style:--fill="var(--{e.el})"></i></span>
              <span class="gbar thin w" title="{e.weapons} weapons" style:--w="{(e.weapons / mine.maxW) * 100}%"><i style:--fill="var(--{e.el})"></i></span>
            </span>
            <span class="num"><b>{e.chars}</b><small>{e.weapons}</small></span>
          </div>
        {/each}
      </div>
      {/if}
    </div>

    <div class="panel prof">
      <div class="card-id">
        <span class="av"><img src={art(mcOf(profile.mc).img)} alt="" use:portrait={{ zoom: 2.1, lift: .015 }} /></span>
        <div class="who2">
          <b>{profile.name}</b>
          <span>{profile.crew || "No crew set"}</span>
        </div>
        <span class="rank"><small>Rank</small>{profile.rank || "–"}</span>
      </div>
      <div class="fields">
        <label><span>Player ID</span>
          <span class="idrow">
            {#if profile.hideId}<input class="masked" value={profile.playerId ? "•".repeat(profile.playerId.length) : ""} placeholder="hidden" readonly />
            {:else}<input bind:value={profile.playerId} onchange={saveProfile} placeholder="your in-game ID" maxlength="12" inputmode="numeric" />{/if}
            <button class="eye" title={profile.hideId ? "Show ID" : "Hide ID"} aria-label={profile.hideId ? "Show ID" : "Hide ID"} onclick={() => { profile.hideId = !profile.hideId; saveProfile(); }}>
              <svg viewBox="0 0 24 24"><path d="M2 12s3.6-6.5 10-6.5S22 12 22 12s-3.6 6.5-10 6.5S2 12 2 12z" /><circle cx="12" cy="12" r="3" />{#if profile.hideId}<path d="M4 20 20 4" />{/if}</svg>
            </button>
            <button class="copy" disabled={!profile.playerId} onclick={copyId}>{copied ? "Copied" : "Copy"}</button></span></label>
        <div class="two">
          <label><span>Rank</span><input bind:value={profile.rank} onchange={saveProfile} placeholder="–" maxlength="4" inputmode="numeric" /></label>
          <label><span>Crew</span><input bind:value={profile.crew} onchange={saveProfile} placeholder="–" maxlength="24" /></label>
        </div>
        <div class="mains"><span>Mains</span>
          <span class="chips">{#each ELEMENTS as el}<button class:on={profile.mains.includes(el)} style:--c="var(--{el})" title={cap(el)} onclick={() => toggleMain(el)}><ElementMark {el} size={22} dim={!profile.mains.includes(el)} /></button>{/each}</span>
        </div>
      </div>
    </div>
  </div>

  {#if picking}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="veil" onclick={() => (picking = null)}>
      <div class="picker card" onclick={(e) => e.stopPropagation()}>
        <div class="ph"><b>{picking === "chars" ? "Favourite characters" : "Favourite summons"}</b><span>{picking === "chars" ? profile.chars.length : profile.summons.length} / {picking === "chars" ? SLOTS.chars : SLOTS.summons}</span><button onclick={() => (picking = null)}>Done</button></div>
        <!-- one element at a time (or a search across all), so a thousand entries stay quick -->
        <div class="pfilter">
          <input class="psearch" bind:value={query} placeholder={picking === "chars" ? "Search characters…" : "Search summons…"} />
          <div class="ptabs">{#each ELEMENTS as e}<button class:on={pickEl === e && !query} onclick={() => { pickEl = e; query = ""; }}><ElementMark el={e} size={18} dim={pickEl !== e || !!query} /></button>{/each}</div>
        </div>
        <div class="pool">
          {#if picking === "chars"}
            {#each shownChars as c (c.id)}
              <button class="pi" class:on={profile.chars.includes(c.id ?? c.key)} onclick={() => toggle(profile.chars, c.id ?? c.key, SLOTS.chars)} title={c.title ? `${c.name} (${c.title})` : c.name}>
                <span class="pf tall"><img src={art(c.img)} alt="" loading="lazy" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} /></span><b>{c.name}</b>{#if c.title}<small>{c.title}</small>{/if}</button>
            {:else}<p class="none">{catalog.ready ? "No match." : "Loading the characters…"}</p>{/each}
          {:else}
            {#each shownSummons as sm (sm.id)}
              <button class="pi" class:on={profile.summons.includes(sm.id)} onclick={() => toggle(profile.summons, sm.id, SLOTS.summons)}><span class="pf sq"><img src={art(summonArt(sm.id))} alt="" loading="lazy" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} /></span><b>{sm.name}</b></button>
            {:else}<p class="none">{catalog.ready ? "No match." : "Loading the summons…"}</p>{/each}
          {/if}
        </div>
        <p class="note">Every SSR in the game. Favourites don't change your Inventory.</p>
      </div>
    </div>
  {/if}
</section>


<svelte:window onclick={() => (bgOpen = false)} />

<style>
  .welcome { position: absolute; left: 0; right: 0; top: 64px; text-align: center; }
  .welcome h1 { font-size: 44px; font-weight: 850; letter-spacing: -.035em; margin: 8px 0; }
  .welcome > p { font-size: 14px; color: var(--ink-2); }
  .steps3 { display: flex; justify-content: center; gap: 14px; margin-top: 34px; }
  .st { width: 310px; height: 280px; border-radius: 24px; padding: 22px; text-align: left; position: relative; }
  .st .n { font-size: 46px; font-weight: 850; letter-spacing: -.04em; line-height: 1; color: var(--gold); text-shadow: 0 1px 0 #fff6; }
  .st b { display: block; font-size: 17px; font-weight: 850; margin: 10px 0 6px; } .st p { color: var(--ink-2); line-height: 1.5; }
  .st .row { position: absolute; left: 22px; right: 22px; bottom: 22px; display: flex; gap: 8px; }
  .st .row .btn { padding: 9px 14px; }
  .st.dim { opacity: .55; } .st.dim .n { color: var(--ink-3); }
  .st small { position: absolute; left: 22px; bottom: 26px; color: var(--ink-3); font-weight: 650; }
  .just { margin-top: 18px; color: var(--ink-3); font-weight: 600; }
  .just button { color: var(--ink); font-weight: 650; text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }

  /* profile */
  .hello { position: absolute; left: 44px; top: 18px; font-size: 34px; font-weight: 900; color: var(--ink); text-shadow: var(--heading-depth), 0 0 16px var(--overlay); letter-spacing: -.03em; display: flex; align-items: baseline; gap: .3em; }
  .nm { font: inherit; color: var(--ink); text-shadow: inherit; border-bottom: 2px dashed transparent; transition: border-color .2s; padding: 0; }
  button.nm:hover { border-bottom-color: var(--gold); }
  input.nm { background: none; border: 0; border-bottom: 2px solid var(--gold); outline: none; }

  .show { --header: 38px; position: absolute; left: 40px; top: 92px; width: 776px; bottom: 48px; display: flex; flex-direction: column; overflow: hidden; }
  .show > .pnh { position: relative; z-index: 2; flex: 0 0 var(--header); }
  /* the scene sits below the header bar, blurred and dimmed so it reads as a backdrop */
  .backdrop { position: absolute; inset: var(--header) 0 0; overflow: hidden; border-radius: 0 0 20px 20px; }
  .backdrop img { width: 100%; height: 100%; object-fit: cover; filter: blur(5px) brightness(.82) saturate(.92); transform: scale(1.1); }
  /* the scene keeps its colours: edges darken softly (an overlay, not a wash) and only the
     strip under the header fades into the panel, so it suits every look */
  .vignette { position: absolute; inset: var(--header) 0 0; border-radius: 0 0 20px 20px; pointer-events: none;
    background: linear-gradient(180deg, var(--vig) 0, transparent 60px, transparent calc(100% - 90px), var(--vig) 100%),
      radial-gradient(120% 100% at 50% 45%, transparent 45%, var(--vig) 100%); }
  .show > .pnh { background: var(--panel); border-radius: 20px 20px 0 0; }
  :global(:root) { --vig: #0b142c73; }
  :global(:root[data-style$="dark"]) { --vig: #000000a0; }
  /* where each character stands: a soft gold pedestal glow, under the frame */
  /* where each character stands: a light pooled under the frame's slanted foot (the frame leans,
     so its foot sits left of centre by fh/2 * tan 8deg) */
  .ped { position: absolute; left: 50%; top: calc(var(--fh) - 18px); width: 118%; height: 28px; z-index: -1; pointer-events: none;
    transform: translateX(calc(-50% - var(--fh) * .07));
    background: radial-gradient(50% 50% at 50% 50%, #ffe3a6e6, #f6c86a66 45%, transparent 72%); mix-blend-mode: screen; }
  .comment { position: relative; z-index: 1; align-self: center; display: flex; align-items: center; gap: 2px; margin-top: 12px; padding: 4px 12px; border-radius: 999px;
    background: color-mix(in srgb, var(--panel) 70%, transparent); backdrop-filter: blur(6px); box-shadow: 0 0 0 1px var(--edge-2); font-style: italic; }
  .comment span { color: var(--gold); font-size: 16px; font-weight: 800; line-height: 1; }
  .comment input { width: 360px; font: inherit; font-size: 12.5px; font-weight: 650; text-align: center; color: var(--ink); background: none; border: 0; outline: none; }
  .comment input::placeholder { color: var(--ink-3); }
  .bgbtn { min-height: 26px; margin-left: 10px; padding: 4px 11px; border-radius: 999px; font-size: 10.5px; font-weight: 750; background: var(--card-2); border: 1px solid var(--edge-2); }
  .bgbtn:hover { border-color: var(--gold); }
  .bgpick { position: absolute; right: 16px; top: calc(var(--header) + 4px); z-index: 5; width: 420px; padding: 10px; display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; background: var(--overlay); box-shadow: 0 20px 50px #0006; }
  .bgpick button { position: relative; height: 58px; border-radius: 10px; overflow: hidden; border: 2px solid transparent; }
  .bgpick button.on { border-color: var(--gold); }
  .bgpick img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .bgpick .none { display: grid; place-items: center; background: repeating-linear-gradient(135deg, var(--card-2) 0 6px, transparent 6px 12px); border: 2px dashed var(--edge); }
  .bgpick .none.on { border: 2px solid var(--gold); }
  .bgpick .none span { position: static; background: none; color: var(--ink-2); font-size: 11px; }
  .bgpick span { position: absolute; left: 0; right: 0; bottom: 0; padding: 2px 5px; font-size: 9.5px; font-weight: 750; color: #fff; background: linear-gradient(transparent, #000a); text-align: left; }

  .cards { position: relative; flex: 1; display: flex; justify-content: center; align-items: center; gap: 16px; padding: 4px 40px 0; }
  .fc { --fh: 226px; isolation: isolate; position: relative; width: 120px; text-align: center; cursor: grab; transition: transform .3s var(--ease); }
  .fc:hover, .fc.over { transform: translateY(-5px); }
  .fc.mc { --fh: 248px; cursor: default; width: 134px; }
  .fc .fr { position: relative; display: block; height: var(--fh); overflow: hidden; transform: skewX(-8deg); border-radius: 8px; background: var(--tile);
    border: 1.5px solid var(--gold); box-shadow: inset 0 0 0 1px #fff8, 0 10px 22px var(--shadow); }
  .fc.mc .fr { border-width: 2px; }
  .fc .un { position: absolute; inset: 0 -20px; transform: skewX(8deg); }
  .fc .un img { position: absolute; max-width: none; }
  /* other pose on hover: cross-fade with a slight push-in, and a light sweep */
  .fc .p2 { opacity: 0; transform: scale(1.04); transition: opacity .45s ease, transform .6s var(--ease); }
  .fc .p1 { transition: opacity .45s ease, transform .6s var(--ease); }
  .fc:hover .poses .p2 { opacity: 1; transform: none; }
  .fc:hover .poses .p1 { opacity: 0; transform: scale(.98); }
  .fc .glint { position: absolute; inset: 0; pointer-events: none; background: linear-gradient(105deg, transparent 35%, #ffffff66 50%, transparent 65%);
    background-size: 260% 100%; background-position: 130% 0; }
  .fc:hover .poses .glint { background-position: -130% 0; transition: background-position .8s ease; }
  .fc .shd { position: absolute; inset: 0; background: linear-gradient(180deg, transparent 72%, #0005); pointer-events: none; }
  /* centred on the slanted top edge: half the frame height × tan 8° right of the box centre */
  .fc .gem { position: absolute; top: -6px; left: calc(50% + var(--fh) * .0703); width: 12px; height: 12px; transform: translateX(-50%) rotate(45deg); border: 2px solid var(--gold-2); box-shadow: 0 2px 6px #0004; }
  .fc .tag { position: absolute; left: 6px; top: 10px; font-style: normal; font-size: 10px; font-weight: 850; letter-spacing: .08em; padding: 2px 7px; border-radius: 6px;
    color: #5a3a06; background: linear-gradient(180deg, var(--gold-2), var(--gold)); }
  /* name, class or uncap stars, written on the portrait's lower edge (outside the slanted frame, so it stays sharp) */
  .info { position: absolute; left: 0; right: 0; bottom: 10px; z-index: 2; display: flex; flex-direction: column; align-items: center; gap: 1px; transform: translateX(calc(var(--fh) * -.055));
    color: #fff; text-shadow: 0 1px 4px #000c; pointer-events: none; }
  .info b { font-size: 13px; font-weight: 850; letter-spacing: -.01em; }
  .info .cls { font-size: 9.5px; font-weight: 800; letter-spacing: .14em; text-transform: uppercase; color: var(--gold-2); }
  .fc .shd { background: linear-gradient(180deg, transparent 58%, #0a1422d0) !important; }
  .fc.empty .info { color: var(--ink-3); text-shadow: none; bottom: 46%; }
  .fc.empty { cursor: pointer; }
  .fc.empty .fr { border: 1.5px dashed var(--edge); box-shadow: none; background: transparent; display: grid; place-items: center; }
  .fc.empty:hover .fr { border-color: var(--gold); }
  .fc.empty .plus { transform: skewX(8deg); font-size: 28px; color: var(--ink-3); }

  /* the summons sit on a lit shelf under the cards: a glass ledge with a gold edge */
  .sums { position: relative; display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 14px; margin: 0 24px 20px; padding: 14px 22px 12px; border-radius: 16px;
    background: linear-gradient(180deg, #0a142233, #0a142299);
    backdrop-filter: blur(8px); box-shadow: inset 0 1px 0 #e0ad4a99, inset 0 0 0 1px var(--edge-2), 0 10px 24px #0003; }
  .sums::before { content: ""; position: absolute; left: 24px; right: 24px; top: 0; height: 1px; background: linear-gradient(90deg, transparent, var(--gold-2), transparent); }
  .slab { position: relative; padding: 0 40px 6px; }
  .slab span { display: inline-flex; align-items: center; gap: 6px; padding: 2px 11px 2px 9px; font-size: 10px; font-weight: 850; letter-spacing: .14em; text-transform: uppercase; color: #fff;
    background: linear-gradient(90deg, var(--gold-ink), var(--gold)); clip-path: polygon(0 0, 100% 0, calc(100% - 7px) 100%, 0 100%); text-shadow: 0 1px 0 #0004; }
  .slab span::before { content: ""; width: 5px; height: 5px; transform: rotate(45deg); background: #fff; }
  /* each summon: a leaning gold frame like the character cards, a gem on top, the name inside */
  .stile { position: relative; height: 76px; cursor: grab; transition: transform .3s var(--ease); }
  .stile:hover, .stile.over { transform: translateY(-4px); }
  .sfr { position: absolute; inset: 0; display: block; overflow: hidden; transform: skewX(-8deg); border-radius: 7px; background: var(--tile);
    border: 1.5px solid var(--gold); box-shadow: inset 0 0 0 1px #fff8, 0 8px 16px var(--shadow); }
  .stile:hover .sfr, .stile.over .sfr { box-shadow: inset 0 0 0 1px #fff8, 0 0 14px #e0ad4a88, 0 8px 16px var(--shadow); }
  .sun { position: absolute; inset: 0 -12px; transform: skewX(8deg); }
  .sun img { display: block; width: 100%; height: 100%; object-fit: cover; object-position: center 22%; transform: scale(1.08); transition: transform .6s var(--ease); }
  .stile:hover .sun img { transform: scale(1.15); }
  .sglint { position: absolute; inset: 0; pointer-events: none; background: linear-gradient(105deg, transparent 35%, #ffffff66 50%, transparent 65%); background-size: 260% 100%; background-position: 130% 0; }
  .stile:hover .sglint { background-position: -130% 0; transition: background-position .8s ease; }
  .sname { position: absolute; left: -10px; right: -10px; bottom: 0; padding: 16px 14px 5px; transform: skewX(8deg); font-size: 10.5px; font-weight: 850; color: #fff; text-align: center;
    background: linear-gradient(transparent, #0a1422d0); text-shadow: 0 1px 2px #000a; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sgem { position: absolute; top: -5px; left: 50%; width: 10px; height: 10px; margin-left: -5px; transform: rotate(45deg); border-radius: 2px; z-index: 1;
    background: radial-gradient(circle at 35% 30%, #fff, var(--gold-2) 45%, var(--gold) 85%); border: 1.5px solid #fff; box-shadow: 0 0 8px #ffd98a, 0 2px 4px #0004; }
  .stile.empty { cursor: pointer; }
  .stile.empty .sfr { display: grid; place-items: center; border-color: #e0ad4a9c; background: linear-gradient(155deg,#41517499,#09132cc9); box-shadow: inset 0 0 0 3px #0f1b3380; }
  .stile.empty .sfr > span:first-child { transform: skewX(8deg); color: #ffe7af; font-size: 24px; }
  .stile.empty .sgem { background: #39425c; }
  .stile:focus-visible { outline: 2px solid var(--gold-2); outline-offset: 4px; }
  .stile.empty:is(:hover,:focus-visible) .sfr { box-shadow: inset 0 0 0 1px #fff8, 0 0 14px #e0ad4a88; }
  .stile.empty:hover .sfr { border-color: var(--gold); }

  .side { position: absolute; right: 40px; top: 92px; width: 410px; bottom: 48px; display: flex; flex-direction: column; gap: 14px; }
  .side .panel { position: relative; }
  .coll { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .tot { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; padding: 12px 16px 6px; }
  .tot > div { position: relative; display: grid; grid-template-columns: auto 1fr; column-gap: 8px; align-items: center; padding: 8px 10px; border-radius: 12px;
    background: var(--card-2); box-shadow: inset 0 1px 0 var(--hi), 0 0 0 1px var(--edge-2); }
  .tot > div::before { content: ""; position: absolute; left: 12px; right: 12px; top: 0; height: 2px; border-radius: 2px; background: linear-gradient(90deg, transparent, var(--gold), transparent); }
  .tot i { grid-row: 1 / 3; width: 26px; height: 26px; border-radius: 8px; display: grid; place-items: center; color: var(--gold-ink); background: color-mix(in srgb, var(--gold) 18%, transparent); }
  .tot svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linejoin: round; stroke-linecap: round; }
  .tot b { font-size: 19px; font-weight: 850; letter-spacing: -.02em; line-height: 1.1; }
  .tot span { font-size: 10.5px; font-weight: 650; color: var(--ink-3); }
  .legend { display: flex; gap: 10px; letter-spacing: .06em !important; }
  .legend span { display: flex; align-items: center; gap: 5px; }
  .legend i { width: 14px; height: 5px; border-radius: 2px; background: var(--ink-2); } .legend i.w { opacity: .45; }
  .nothing { flex: 1; display: grid; place-content: center; justify-items: center; gap: 12px; padding: 0 28px; text-align: center; font-weight: 600; line-height: 1.45; color: var(--ink-2); }
  .rows { flex: 1; min-height: 0; display: flex; flex-direction: column; justify-content: space-evenly; padding: 0 16px 8px; }
  .er { display: grid; grid-template-columns: 78px 1fr 46px; align-items: center; gap: 10px; padding: 2px 6px; border-radius: 10px; transition: background .2s; }
  .er:hover { background: color-mix(in srgb, var(--c) 10%, transparent); }
  .en { display: flex; align-items: center; gap: 7px; font-weight: 800; }
  .bars { display: flex; flex-direction: column; gap: 4px; }
  .gbar.w > i { opacity: .55; }
  .num { display: flex; flex-direction: column; align-items: flex-end; line-height: 1.15; font-variant-numeric: tabular-nums; }
  .num b { font-weight: 850; } .num small { font-size: 10.5px; font-weight: 650; color: var(--ink-3); }

  .prof { flex: none; overflow: hidden; }
  .card-id { position: relative; display: flex; align-items: center; gap: 12px; padding: 14px 16px 12px;
    background: linear-gradient(115deg, color-mix(in srgb, var(--gold) 22%, transparent), transparent 70%); border-bottom: 1px solid var(--edge-2); }
  .card-id::after { content: ""; position: absolute; left: 0; right: 0; bottom: -1px; height: 1px; background: linear-gradient(90deg, var(--gold) 0, var(--gold) 30%, transparent); }
  .av { position: relative; width: 46px; height: 46px; flex: none; border-radius: 50%; overflow: hidden; background: var(--tile); box-shadow: 0 0 0 2px var(--gold), 0 0 0 4px color-mix(in srgb, var(--gold) 25%, transparent); }
  .av img { position: absolute; max-width: none; }
  .who2 { flex: 1; min-width: 0; } .who2 b { display: block; font-size: 16px; font-weight: 850; letter-spacing: -.01em; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .who2 span { font-size: 11px; font-weight: 650; color: var(--ink-3); }
  .rank { display: flex; flex-direction: column; align-items: center; min-width: 54px; padding: 4px 10px 5px; border-radius: 10px; font-size: 16px; font-weight: 850; line-height: 1;
    color: #5a3a06; background: linear-gradient(180deg, var(--gold-2), var(--gold)); box-shadow: inset 0 1px 0 #fff8, 0 2px 6px #b07a1640; }
  .rank small { font-size: 8.5px; letter-spacing: .14em; text-transform: uppercase; margin-bottom: 2px; }
  .fields { padding: 10px 16px 14px; display: flex; flex-direction: column; gap: 8px; }
  .fields label, .mains { display: grid; grid-template-columns: 66px 1fr; align-items: center; gap: 10px; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; } .two label { grid-template-columns: 66px 1fr; }
  .two label + label { grid-template-columns: 40px 1fr; }
  .fields label > span:first-child, .mains > span:first-child { font-size: 11px; font-weight: 750; color: var(--ink-3); }
  .fields input { font: inherit; font-weight: 700; color: var(--ink); padding: 6px 10px; border-radius: 10px; background: var(--card-2); border: 1px solid var(--edge-2); outline: none; width: 100%; min-width: 0; }
  .fields input:focus { border-color: var(--gold); }
  .fields input.masked { letter-spacing: .2em; color: var(--ink-2); }
  .idrow { display: flex; gap: 6px; }
  .eye { width: 32px; flex: none; display: grid; place-items: center; border-radius: 10px; color: var(--ink-2); background: var(--card-2); border: 1px solid var(--edge-2); }
  .eye:hover { color: var(--ink); border-color: var(--gold); }
  .eye svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; }
  .copy { padding: 0 12px; border-radius: 10px; font-weight: 750; font-size: 11px; background: var(--btn); color: var(--btn-ink); border: 1px solid var(--btn-edge); }
  .copy:disabled { opacity: .4; }
  .chips { display: flex; justify-content: space-between; }
  .chips button { width: 36px; height: 32px; display: grid; place-items: center; border-radius: 10px; border: 1px solid var(--edge-2); background: var(--card-2); transition: border-color .2s, transform .2s; }
  .chips button:hover { transform: translateY(-1px); }
  .chips button.on { border-color: var(--c); box-shadow: inset 0 0 0 1px var(--c); }

  /* picker */
  .veil { position: absolute; inset: 0; z-index: 50; background: #0a14228c; backdrop-filter: blur(3px); display: grid; place-items: center; }
  .picker { width: 680px; padding: 16px 18px; background: var(--overlay); box-shadow: 0 30px 70px #0007; }
  .ph { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
  .ph b { font-size: 15px; font-weight: 850; } .ph span { color: var(--ink-3); font-weight: 700; }
  .ph button { margin-left: auto; padding: 6px 14px; border-radius: 999px; font-weight: 750; background: var(--btn); color: var(--btn-ink); border: 1px solid var(--btn-edge); }
  .pool { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 10px; max-height: 470px; overflow-y: auto; padding-right: 4px; align-content: start; }
  .pi { text-align: center; border-radius: 12px; padding: 6px; border: 1.5px solid transparent; transition: background .2s; }
  .pi:hover { background: var(--card-2); }
  .pi.on { border-color: var(--gold); background: var(--card-2); }
  .pf { position: relative; display: block; height: 120px; border-radius: 8px; overflow: hidden; background: var(--tile); }
  .pf img { position: absolute; max-width: none; }
  .pf.sq { height: 84px; } .pf.sq img { inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: center 20%; }
  .pi b { display: block; margin-top: 5px; font-size: 11px; font-weight: 750; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .note { margin-top: 12px; font-size: 11px; color: var(--ink-3); font-weight: 600; }
  .pfilter { display: flex; align-items: center; gap: 10px; margin-bottom: 10px; }
  .psearch { flex: 1; padding: 8px 12px; border-radius: 999px; font: inherit; font-weight: 650; color: var(--ink); background: var(--card-2); border: 1px solid var(--edge-2); outline: none; }
  .psearch:focus { border-color: var(--gold); }
  .ptabs { display: flex; gap: 4px; }
  .ptabs button { padding: 3px; border-radius: 50%; border: 1.5px solid transparent; }
  .ptabs button.on { border-color: var(--gold); }
  .pi small { display: block; font-size: 9.5px; font-weight: 650; color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .none { grid-column: 1 / -1; padding: 20px; text-align: center; color: var(--ink-3); font-weight: 650; }
  /* tall portraits in small tiles: full width, head and shoulders from the top */
  .pf.tall img { left: 0; top: -4%; width: 100%; height: auto; }
</style>
