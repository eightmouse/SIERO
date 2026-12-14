<script lang="ts">
  import { art } from "../lib/art";
  import { ui, useSample, toast } from "../lib/state.svelte";
  import { COLLECTION_BY_ELEMENT, summonArt } from "../lib/sample";
  import { portrait } from "../lib/fit";
  import ElementMark from "../lib/components/ElementMark.svelte";
  import { profile, saveProfile, move, toggle, charOf, mcOf, summonOf, CHAR_POOL, SUMMON_POOL, SLOTS, ELEMENTS, BACKGROUNDS } from "../lib/profile.svelte";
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
  let bgOpen = $state(false);

  // collection totals
  const totals = COLLECTION_BY_ELEMENT.reduce((t, e) => ({ chars: t.chars + e.chars, weapons: t.weapons + e.weapons }), { chars: 0, weapons: 0 });
  const maxW = Math.max(...COLLECTION_BY_ELEMENT.map((e) => e.weapons));
  const maxC = Math.max(...COLLECTION_BY_ELEMENT.map((e) => e.chars));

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
      <div class="st card"><div class="n">01</div><b>Add your collection</b>
        <p>Screenshot your characters, weapons and summons in the game and drop them here. Skins are fine. Nothing leaves your computer.</p>
        <div class="row"><button class="btn dark" onclick={soon}>Import screenshots</button><button class="btn" onclick={soon}>Add by hand</button></div></div>
      <div class="st card dim"><div class="n">02</div><b>Pick a raid</b><p>Every raid, sorted by difficulty, from everyday Omegas to endgame.</p><small>After step 1</small></div>
      <div class="st card dim"><div class="n">03</div><b>Get your team</b><p>Class, characters, grid and summons, each with a short reason why.</p><small>After step 2</small></div>
    </div>
    <div class="just">Just looking? <button onclick={() => useSample(true)}>Look around first</button></div>
  </div>
  <div class="siero"><img src={art("siero_chibi.png")} alt="" /><div class="say">Hi! Start by showing me your collection, or <b>look around</b> first.</div></div>
</section>

<!-- returning: the player's profile -->
<section class="screen" class:on={ui.screen === "home" && !fresh}>
  <h1 class="hello">{greeting},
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
    <div class="backdrop" aria-hidden="true"><img src={art(profile.bg)} alt="" /></div>
    <div class="vignette" aria-hidden="true"></div>
    <div class="pnh"><b>Showcase</b><span>drag to reorder</span>
      <button class="bgbtn" onclick={(e) => { e.stopPropagation(); bgOpen = !bgOpen; }}>Backdrop</button></div>
    {#if bgOpen}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="bgpick card" onclick={(e) => e.stopPropagation()}>
        {#each BACKGROUNDS as [file, label]}
          <button class:on={profile.bg === file} title={label} onclick={() => { profile.bg = file; saveProfile(); }}><img src={art(file)} alt="" /><span>{label}</span></button>
        {/each}
      </div>
    {/if}
    <div class="floor" aria-hidden="true"></div>

    <div class="cards">
      {#each [mcOf(profile.mc)] as mc}
        <div class="fc mc">
          <div class="fr"><span class="un"><img src={art(mc.img)} alt="" draggable="false" use:portrait={{ zoom: 1 }} /></span><span class="shd"></span></div>
          <i class="gem" style:background="var(--{mc.el})"></i><em class="tag">MC</em>
          <b class="plate">{mc.name}</b>
        </div>
      {/each}
      {#each Array(SLOTS.chars) as _, i}
        {@const c = charOf(profile.chars[i] ?? "")}
        {#if c}
          <div class="fc" data-tip={c.id ? `character:${c.id}` : undefined} class:over={over === `c${i}`} draggable="true" role="listitem"
            ondragstart={() => (drag = { list: "chars", from: i })} ondragover={(e) => { e.preventDefault(); over = `c${i}`; }}
            ondragleave={() => (over = "")} ondrop={() => drop("chars", i)} ondragend={() => { drag = null; over = ""; }}>
            <div class="fr" class:poses={ui.hoverPoses && c.alt}>
              <span class="un"><img class="p1" src={art(c.img)} alt="" draggable="false" use:portrait={{ zoom: 1 }} />
                {#if ui.hoverPoses && c.alt}<img class="p2" src={art(c.alt)} alt="" draggable="false" use:portrait={{ zoom: 1 }} />{/if}</span>
              <span class="shd"></span><span class="glint"></span>
            </div>
            <i class="gem" style:background="var(--{c.el})"></i>
            <b class="plate">{c.name}</b>
            <button class="x" title="Remove" onclick={() => toggle(profile.chars, c.key, SLOTS.chars)}>×</button>
          </div>
        {:else}
          <button class="fc empty" onclick={() => (picking = "chars")}><span class="fr"><span class="plus">+</span></span><b class="plate">Add</b></button>
        {/if}
      {/each}
    </div>

    <div class="slab">Summons</div>
    <div class="sums">
      {#each Array(SLOTS.summons) as _, i}
        {@const sm = summonOf(profile.summons[i] ?? "")}
        {#if sm}
          <div class="stile" data-tip="summon:{sm.id}" class:over={over === `s${i}`} draggable="true" role="listitem"
            ondragstart={() => (drag = { list: "summons", from: i })} ondragover={(e) => { e.preventDefault(); over = `s${i}`; }}
            ondragleave={() => (over = "")} ondrop={() => drop("summons", i)} ondragend={() => { drag = null; over = ""; }}>
            <img src={art(summonArt(sm.id))} alt="" draggable="false" />
            <span class="sname">{sm.name}</span>
            <button class="x" title="Remove" onclick={() => toggle(profile.summons, sm.id, SLOTS.summons)}>×</button>
          </div>
        {:else}
          <button class="stile empty" onclick={() => (picking = "summons")}>+</button>
        {/if}
      {/each}
    </div>
  </div>

  <div class="side">
    <div class="panel coll">
      <div class="pnh"><b>Collection</b><span>{ui.sample ? "sample" : "yours"}</span></div>
      <div class="tot">
        <div><b>{totals.chars}</b><span>characters</span></div>
        <div><b>{totals.weapons}</b><span>weapons</span></div>
        <div><b>{status?.owned_summons || "–"}</b><span>summons</span></div>
      </div>
      <div class="rows">
        {#each COLLECTION_BY_ELEMENT as e}
          <div class="er">
            <span class="en"><ElementMark el={e.el} />{e.name}</span>
            <span class="bars">
              <span class="gbar thin" title="{e.chars} characters" style:--w="{(e.chars / maxC) * 100}%"><i style:--fill="var(--{e.el})"></i></span>
              <span class="gbar thin w" title="{e.weapons} weapons" style:--w="{(e.weapons / maxW) * 100}%"><i style:--fill="var(--{e.el})"></i></span>
            </span>
            <span class="num">{e.chars} <small>·</small> {e.weapons}</span>
          </div>
        {/each}
        <p class="leg">characters · weapons per element</p>
      </div>
    </div>

    <div class="panel prof">
      <div class="pnh"><b>Profile</b></div>
      <div class="fields">
        <label><span>Name</span><input bind:value={profile.name} onchange={saveProfile} maxlength="24" /></label>
        <label><span>Player ID</span>
          <span class="idrow"><input bind:value={profile.playerId} onchange={saveProfile} placeholder="your in-game ID" maxlength="12" inputmode="numeric" />
            <button class="copy" disabled={!profile.playerId} onclick={copyId}>{copied ? "Copied" : "Copy"}</button></span></label>
        <label><span>Rank</span><input bind:value={profile.rank} onchange={saveProfile} placeholder="–" maxlength="4" inputmode="numeric" /></label>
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
        <div class="pool">
          {#if picking === "chars"}
            {#each CHAR_POOL as c}
              <button class="pi" class:on={profile.chars.includes(c.key)} onclick={() => toggle(profile.chars, c.key, SLOTS.chars)}><span class="pf"><img src={art(c.img)} alt="" use:portrait={{ zoom: .9 }} /></span><b>{c.name}</b></button>
            {/each}
          {:else}
            {#each SUMMON_POOL as sm}
              <button class="pi" class:on={profile.summons.includes(sm.id)} onclick={() => toggle(profile.summons, sm.id, SLOTS.summons)}><span class="pf sq"><img src={art(summonArt(sm.id))} alt="" /></span><b>{sm.name}</b></button>
            {/each}
          {/if}
        </div>
        <p class="note">Picking from the sample collection for now; your own collection shows here once import lands.</p>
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
  .hello { position: absolute; left: 44px; top: 22px; font-size: 30px; font-weight: 850; letter-spacing: -.03em; display: flex; align-items: baseline; gap: .3em; }
  .nm { font: inherit; color: var(--ink); border-bottom: 2px dashed transparent; transition: border-color .2s; padding: 0; }
  button.nm:hover { border-bottom-color: var(--gold); }
  input.nm { background: none; border: 0; border-bottom: 2px solid var(--gold); outline: none; }

  .show { position: absolute; left: 40px; top: 84px; width: 776px; bottom: 28px; display: flex; flex-direction: column; overflow: hidden; }
  .show > .pnh { position: relative; z-index: 2; }
  .backdrop { position: absolute; inset: 0; overflow: hidden; border-radius: inherit; }
  .backdrop img { width: 100%; height: 100%; object-fit: cover; filter: blur(3px) saturate(1.1); transform: scale(1.08); opacity: .9; }
  /* fade the scene into the panel: solid under the header and at the edges, clear in the middle */
  .vignette { position: absolute; inset: 0; pointer-events: none;
    background: linear-gradient(180deg, var(--panel) 0 46px, color-mix(in srgb, var(--panel) 55%, transparent) 70px, transparent 150px, transparent 62%, color-mix(in srgb, var(--panel) 80%, transparent) 100%),
      radial-gradient(120% 90% at 50% 45%, transparent 45%, color-mix(in srgb, var(--panel) 85%, transparent) 100%); }
  /* where the characters stand: a soft spotlight and a glowing floor line */
  .floor { position: absolute; left: 8%; right: 8%; top: 41%; height: 120px; pointer-events: none;
    background: radial-gradient(50% 60% at 50% 100%, #ffe7b066, transparent 70%); }
  .floor::after { content: ""; position: absolute; left: 6%; right: 6%; bottom: 0; height: 2px;
    background: linear-gradient(90deg, transparent, #ffd98a, transparent); box-shadow: 0 0 14px #ffd98aaa; }
  .bgbtn { margin-left: 10px; padding: 4px 11px; border-radius: 999px; font-size: 10.5px; font-weight: 750; background: var(--card-2); border: 1px solid var(--edge-2); }
  .bgbtn:hover { border-color: var(--gold); }
  .bgpick { position: absolute; right: 16px; top: 48px; z-index: 5; width: 420px; padding: 10px; display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; background: var(--overlay); box-shadow: 0 20px 50px #0006; }
  .bgpick button { position: relative; height: 58px; border-radius: 10px; overflow: hidden; border: 2px solid transparent; }
  .bgpick button.on { border-color: var(--gold); }
  .bgpick img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .bgpick span { position: absolute; left: 0; right: 0; bottom: 0; padding: 2px 5px; font-size: 9.5px; font-weight: 750; color: #fff; background: linear-gradient(transparent, #000a); text-align: left; }

  .cards { position: relative; flex: 1; display: flex; justify-content: center; align-items: center; gap: 16px; padding: 4px 40px 0; }
  .fc { position: relative; width: 120px; text-align: center; cursor: grab; transition: transform .3s var(--ease); }
  .fc:hover, .fc.over { transform: translateY(-5px); }
  .fc.mc { cursor: default; width: 134px; }
  .fc .fr { position: relative; display: block; height: 246px; overflow: hidden; transform: skewX(-8deg); border-radius: 8px; background: var(--tile);
    border: 1.5px solid var(--gold); box-shadow: inset 0 0 0 1px #fff8, 0 10px 22px var(--shadow); }
  .fc.mc .fr { height: 270px; border-width: 2px; }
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
  .fc .gem { position: absolute; top: -6px; left: 50%; width: 12px; height: 12px; transform: translateX(-50%) rotate(45deg); border: 2px solid var(--gold-2); box-shadow: 0 2px 6px #0004; }
  .fc .tag { position: absolute; left: 6px; top: 10px; font-style: normal; font-size: 10px; font-weight: 850; letter-spacing: .08em; padding: 2px 7px; border-radius: 6px;
    color: #5a3a06; background: linear-gradient(180deg, var(--gold-2), var(--gold)); }
  .plate { display: inline-block; margin-top: 9px; padding: 2px 10px; border-radius: 999px; font-size: 12px; font-weight: 800; color: var(--ink); background: color-mix(in srgb, var(--panel) 82%, transparent); box-shadow: 0 0 0 1px var(--edge-2); }
  .fc .x, .stile .x { position: absolute; top: 6px; right: 2px; width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; font-size: 14px; line-height: 1; background: #000a; color: #fff; opacity: 0; transition: opacity .2s; }
  .fc:hover .x, .stile:hover .x { opacity: 1; }
  .fc.empty { cursor: pointer; }
  .fc.empty .fr { border: 1.5px dashed var(--edge); box-shadow: none; background: transparent; display: grid; place-items: center; }
  .fc.empty:hover .fr { border-color: var(--gold); }
  .fc.empty .plus { transform: skewX(8deg); font-size: 28px; color: var(--ink-3); }
  .fc.empty .plate { color: var(--ink-3); }

  .sums { position: relative; display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 12px; margin: 0 24px 20px; padding: 12px 16px; border-radius: 16px;
    background: color-mix(in srgb, var(--panel) 60%, transparent); backdrop-filter: blur(8px); box-shadow: inset 0 1px 0 var(--hi), 0 0 0 1px var(--edge-2); }
  .slab { position: relative; padding: 0 40px 6px; font-size: 10px; font-weight: 800; letter-spacing: .14em; text-transform: uppercase; color: var(--ink-3); }
  .stile { position: relative; height: 88px; border-radius: 12px; overflow: hidden; background: var(--tile); border: 1.5px solid color-mix(in srgb, var(--gold) 75%, var(--edge)); box-shadow: 0 6px 14px var(--shadow); cursor: grab; }
  .stile img { display: block; width: 100%; height: 100%; object-fit: cover; object-position: center 22%; }
  .stile .sname { position: absolute; left: 0; right: 0; bottom: 0; padding: 10px 6px 4px; font-size: 10.5px; font-weight: 800; color: #fff; text-align: center; background: linear-gradient(transparent, #000b); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .stile.over { outline: 2px solid var(--gold); }
  .stile.empty { border: 1.5px dashed var(--edge); background: transparent; font-size: 22px; color: var(--ink-3); cursor: pointer; box-shadow: none; }
  .stile.empty:hover { border-color: var(--gold); }

  .side { position: absolute; right: 40px; top: 84px; width: 410px; bottom: 28px; display: flex; flex-direction: column; gap: 14px; }
  .side .panel { position: relative; }
  .coll { flex: 1; min-height: 0; }
  .tot { display: grid; grid-template-columns: repeat(3, 1fr); padding: 12px 18px 4px; }
  .tot b { display: block; font-size: 24px; font-weight: 850; letter-spacing: -.02em; }
  .tot span { font-size: 11px; font-weight: 650; color: var(--ink-3); }
  .rows { padding: 6px 18px 12px; }
  .er { display: grid; grid-template-columns: 70px 1fr 60px; align-items: center; gap: 10px; padding: 5px 0; }
  .en { display: flex; align-items: center; gap: 7px; font-weight: 800; }
  .bars { display: flex; flex-direction: column; gap: 4px; }
  .gbar.w > i { opacity: .55; }
  .gbar.w::before { display: none; }
  .num { text-align: right; font-weight: 700; color: var(--ink-2); font-variant-numeric: tabular-nums; } .num small { color: var(--ink-3); }
  .leg { margin-top: 4px; font-size: 10.5px; color: var(--ink-3); font-weight: 600; text-align: right; }

  .prof { flex: none; }
  .fields { padding: 12px 18px 16px; display: flex; flex-direction: column; gap: 9px; }
  .fields label, .mains { display: grid; grid-template-columns: 70px 1fr; align-items: center; gap: 10px; }
  .fields label > span:first-child, .mains > span:first-child { font-size: 11px; font-weight: 750; color: var(--ink-3); }
  .fields input { font: inherit; font-weight: 700; color: var(--ink); padding: 6px 10px; border-radius: 10px; background: var(--card-2); border: 1px solid var(--edge-2); outline: none; width: 100%; }
  .fields input:focus { border-color: var(--gold); }
  .idrow { display: flex; gap: 6px; }
  .copy { padding: 0 12px; border-radius: 10px; font-weight: 750; font-size: 11px; background: var(--btn); color: var(--btn-ink); border: 1px solid var(--btn-edge); }
  .copy:disabled { opacity: .4; }
  .chips { display: flex; justify-content: space-between; }
  .chips button { width: 36px; height: 32px; display: grid; place-items: center; border-radius: 10px; border: 1px solid var(--edge-2); background: var(--card-2); transition: border-color .2s, transform .2s; }
  .chips button:hover { transform: translateY(-1px); }
  .chips button.on { border-color: var(--c); box-shadow: inset 0 0 0 1px var(--c); }

  /* picker */
  .veil { position: absolute; inset: 0; z-index: 50; background: #0a14228c; backdrop-filter: blur(3px); display: grid; place-items: center; }
  .picker { width: 640px; padding: 16px 18px; background: var(--overlay); box-shadow: 0 30px 70px #0007; }
  .ph { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
  .ph b { font-size: 15px; font-weight: 850; } .ph span { color: var(--ink-3); font-weight: 700; }
  .ph button { margin-left: auto; padding: 6px 14px; border-radius: 999px; font-weight: 750; background: var(--btn); color: var(--btn-ink); border: 1px solid var(--btn-edge); }
  .pool { display: grid; grid-template-columns: repeat(6, 1fr); gap: 10px; }
  .pi { text-align: center; border-radius: 12px; padding: 6px; border: 1.5px solid transparent; transition: background .2s; }
  .pi:hover { background: var(--card-2); }
  .pi.on { border-color: var(--gold); background: var(--card-2); }
  .pf { position: relative; display: block; height: 120px; border-radius: 8px; overflow: hidden; background: var(--tile); }
  .pf img { position: absolute; max-width: none; }
  .pf.sq { height: 84px; } .pf.sq img { inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: center 20%; }
  .pi b { display: block; margin-top: 5px; font-size: 11px; font-weight: 750; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .note { margin-top: 12px; font-size: 11px; color: var(--ink-3); font-weight: 600; }
</style>
