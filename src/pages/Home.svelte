<script lang="ts">
  import { art } from "../lib/art";
  import { ui, go, useSample, toast } from "../lib/state.svelte";
  import { onMount } from "svelte";
  import { COLLECTION_BY_ELEMENT, RECENT, bossThumb } from "../lib/sample";
  import { raids, loadRaids, readiness, groupLabel, raidThumb } from "../lib/raids.svelte";
  import type { Status } from "../lib/api";

  let { fresh, status }: { fresh: boolean; status: Status | null } = $props();
  onMount(loadRaids);
  const short = (n: string) => n.replace(/ \((Impossible|Hard)\)$/, "");
  /** Fights the collection handles well, hardest first, then the workable ones. */
  const good = $derived(
    [...raids.list]
      .filter((r) => readiness(r) !== "x")
      .sort((a, b) => (readiness(a) === readiness(b) ? (b.level ?? 0) - (a.level ?? 0) : readiness(a) === "g" ? -1 : 1))
      .slice(0, 4),
  );
  const pickFight = (id: string) => { ui.pick = id; go("fights"); };
  const fmt = (n: number) => n.toLocaleString("en-US");
  const greeting = (() => {
    const h = new Date().getHours();
    return h < 5 ? "Up late, Captain" : h < 12 ? "Good morning, Captain" : h < 18 ? "Good afternoon, Captain" : "Good evening, Captain";
  })();
  const soon = () => toast("Importing is coming soon");
</script>

<!-- first launch -->
<section class="screen" class:on={ui.screen === "home" && fresh}>
  <div class="welcome">
    <span class="eye">Welcome aboard</span>
    <h1>Hi Captain, I'm SIERO.</h1>
    <p>Show me what you own, pick a fight, and I'll put together the best team you can make.</p>
    <div class="steps3">
      <div class="st card"><div class="n">01</div><b>Add your collection</b>
        <p>Screenshot your characters, weapons and summons in the game and drop them here. Skins are fine. Nothing leaves your computer.</p>
        <div class="row"><button class="btn dark" onclick={soon}>Import screenshots</button><button class="btn" onclick={soon}>Add by hand</button></div></div>
      <div class="st card dim"><div class="n">02</div><b>Pick a fight</b><p>Every raid, sorted by difficulty, from everyday Omegas to endgame.</p><small>After step 1</small></div>
      <div class="st card dim"><div class="n">03</div><b>Get your team</b><p>Class, characters, grid and summons, each with a short reason why.</p><small>After step 2</small></div>
    </div>
    <div class="just">Just looking? <button onclick={() => useSample(true)}>Try a sample collection</button></div>
  </div>
  <div class="siero"><img src={art("siero_chibi.png")} alt="" /><div class="say">Hi! Start by showing me your collection, or <b>try the sample</b> to look around first.</div></div>
</section>

<!-- returning -->
<section class="screen" class:on={ui.screen === "home" && !fresh}>
  <div class="h-left">
    <span class="eye">{greeting}</span>
    <h1>What are we fighting today?</h1>
    <p>Pick a fight and SIERO builds the best team you can make right now, with a reason for every piece.</p>
    <div class="cta">
      <button class="bigcard main" onclick={() => go("fights")}><b>Pick a fight</b><p>{raids.list.length || "All the"} raids, from everyday Omegas to endgame.</p>
        <span class="strip">{#each ["tiamat", "grimnir", "wilnas", "belial"] as k}<span><img src={art(bossThumb(k))} alt="" /></span>{/each}</span>
        <span class="go">→</span></button>
      <button class="bigcard card" onclick={() => go("team")}><span class="eye">Continue</span><b>Tiamat Omega team</b><p>Fire Omega · saved 2 days ago</p>
        <span class="team-mini">{#each ["kengo", "zeta", "shiva", "michael", "percival", "yuel"] as k}<span><img src={art(`t_${k}.png`)} alt="" /></span>{/each}</span>
        <span class="go">→</span></button>
    </div>
    <div class="snap">
      <span class="eye">Your collection · characters · weapons</span>
      <div class="els">
        {#each COLLECTION_BY_ELEMENT as e}
          <div class="el card"><b><i style:background="var(--{e.el})"></i>{e.name}</b><span>{e.chars} · {e.weapons}</span><div class="m"><i style:width="{e.fill}%" style:background="var(--{e.el})"></i></div></div>
        {/each}
      </div>
    </div>
    <div class="pack">
      {#if status?.pack_version}
        <span class="eye">Data pack</span> <b>{status.pack_version}</b> · {fmt(status.characters)} characters · {fmt(status.weapons)} weapons · {fmt(status.summons)} summons
      {:else}
        <span class="eye">Data pack</span> preview mode, no pack loaded
      {/if}
    </div>
    {#if ui.sample}<button class="leave" onclick={() => useSample(false)}>You're browsing the sample collection · <u>Leave sample</u></button>{/if}
  </div>
  <div class="h-right">
    <div class="panel goodp">
      <div class="pnh"><b>Good fights for you</b><span>{ui.sample ? "sample collection" : "your collection"}</span></div>
      <div class="goods">
        {#each good as r}
          {@const ready = readiness(r)}
          <button class="gf" onclick={() => pickFight(r.id)}>
            <span class="th">{#if r.image}<img src={art(raidThumb(r))} alt="" />{/if}</span>
            <span class="gn"><b>{short(r.name)}</b><small>{groupLabel(r.category)}{r.level ? ` · Lv ${r.level}` : ""}</small></span>
            <span class="gr"><span class="rd {ready}"></span>{ready === "g" ? "Ready" : "Workable"}</span>
            <span class="gchev">›</span>
          </button>
        {/each}
      </div>
    </div>
    <div class="recent card">
      <span class="eye">Recently · sample</span>
      {#each RECENT.slice(0, 3) as a}
        <div class="act"><span class="ic" style:background="var(--{a.el})">{a.ic}</span><div><b>{a.t}</b><span>{a.s}</span></div><small>{a.when}</small></div>
      {/each}
    </div>
  </div>
  <div class="siero"><img src={art("siero_chibi.png")} alt="" /><div class="say">{#if good[0]}Your Fire is looking strong. <b>{short(good[0].name)}</b> would be a great one to start with!{:else}Pick a fight and I'll see what we can do.{/if}</div></div>
</section>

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
  .just button, .leave u { color: var(--ink); font-weight: 650; text-decoration: underline; text-decoration-color: var(--gold); text-underline-offset: 3px; }

  .h-left { position: absolute; left: 40px; top: 34px; width: 600px; }
  .h-left h1 { font-size: 40px; font-weight: 850; letter-spacing: -.035em; line-height: 1.05; margin: 8px 0 10px; }
  .h-left > p { font-size: 14px; color: var(--ink-2); line-height: 1.5; max-width: 460px; }
  .cta { display: flex; gap: 12px; margin-top: 24px; }
  .bigcard { position: relative; flex: 1; height: 196px; border-radius: 22px; padding: 18px; overflow: hidden; text-align: left; display: flex; flex-direction: column; align-items: flex-start; justify-content: flex-start; transition: transform .3s var(--ease); }
  .bigcard:hover { transform: translateY(-3px); }
  .bigcard b { display: block; font-size: 18px; font-weight: 850; letter-spacing: -.01em; margin-top: 2px; } .bigcard p { color: var(--ink-2); margin-top: 4px; line-height: 1.45; }
  .bigcard .go { position: absolute; right: 16px; bottom: 16px; width: 38px; height: 38px; border-radius: 50%; display: grid; place-items: center; background: var(--btn); color: var(--btn-ink); font-size: 16px; border: 1px solid var(--btn-edge); box-shadow: inset 0 1px 0 #ffffff8c; }
  .strip { position: absolute; left: 18px; bottom: 16px; display: flex; gap: 6px; }
  .strip span { width: 58px; height: 32px; border-radius: 8px; overflow: hidden; border: 1.5px solid #ffffffaa; }
  .strip img { width: 100%; height: 100%; object-fit: cover; object-position: center 28%; display: block; transform: scale(1.18); }
  .bigcard.main { background: radial-gradient(120% 90% at 85% 0%, #ffffff40, transparent 60%), var(--btn); color: #fff; border: 1px solid var(--btn-edge); box-shadow: inset 0 0 0 2px #f6d27e80, inset 0 1px 0 #ffffffa0, 0 16px 36px #2a7fd455; text-shadow: 0 1px 0 #1f62ad; }
  .bigcard.main p { color: #fffd; } .bigcard.main .go { background: linear-gradient(180deg, var(--gold-2), var(--gold)); color: #5a3a06; text-shadow: none; box-shadow: inset 0 1px 0 #fff9; }
  .team-mini { position: absolute; left: 18px; bottom: 16px; display: flex; }
  .team-mini span { width: 38px; height: 38px; border-radius: 50%; overflow: hidden; border: 2px solid var(--gold-2); margin-right: -8px; background: linear-gradient(180deg, #ffe4d6, #e8643f); }
  .team-mini img { width: 150%; margin: -52% 0 0 -25%; }
  .snap { margin-top: 30px; }
  .els { display: grid; grid-template-columns: repeat(6, 1fr); gap: 10px; margin-top: 10px; }
  .el { padding: 10px 12px; border-radius: 14px; }
  .el b { display: flex; align-items: center; gap: 6px; font-weight: 800; } .el b i { width: 9px; height: 9px; border-radius: 50%; }
  .el span { display: block; color: var(--ink-2); margin-top: 3px; font-weight: 550; font-size: 11px; }
  .el .m { height: 4px; border-radius: 2px; background: var(--edge-2); margin-top: 8px; overflow: hidden; } .el .m i { display: block; height: 100%; border-radius: 2px; }
  .leave { margin-top: 14px; color: var(--ink-3); font-weight: 600; }
  .h-right { position: absolute; right: 40px; top: 34px; width: 520px; bottom: 34px; display: flex; flex-direction: column; gap: 14px; }
  .pack { margin-top: 16px; color: var(--ink-2); font-weight: 600; }
  .pack b { color: var(--ink); }
  .goodp { position: relative; height: 322px; flex: none; }
  .goods { padding: 8px 12px; display: flex; flex-direction: column; gap: 4px; }
  .gf { display: flex; align-items: center; gap: 12px; padding: 6px 8px; border-radius: 12px; text-align: left; transition: background .2s; }
  .gf:hover { background: var(--card-2); }
  .gf .th { position: relative; width: 92px; height: 50px; flex: none; border-radius: 10px; overflow: hidden; border: 2px solid var(--edge); }
  .gf .th img { position: absolute; width: 120px; left: -24px; top: -4px; }
  .gn { flex: 1; min-width: 0; } .gn b { display: block; font-size: 13px; font-weight: 800; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .gn small { color: var(--ink-2); font-weight: 600; }
  .gr { display: flex; align-items: center; gap: 6px; font-weight: 700; color: var(--ink-2); }
  .gchev { font-size: 20px; color: var(--gold); padding: 0 4px; }
  .recent { flex: 1; padding: 16px 18px; }
  .act { display: flex; align-items: center; gap: 12px; padding: 10px 0; border-bottom: 1px solid var(--edge-2); }
  .act:last-child { border: 0; }
  .act .ic { width: 34px; height: 34px; border-radius: 10px; display: grid; place-items: center; font-weight: 800; flex: none; color: #fff; }
  .act b { font-weight: 750; } .act span { display: block; color: var(--ink-2); font-size: 11px; margin-top: 1px; } .act small { margin-left: auto; color: var(--ink-3); font-weight: 600; }
</style>
