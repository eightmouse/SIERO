<script lang="ts">
  import { art } from "../lib/art";
  import { ui, go } from "../lib/state.svelte";
  import { BEATS, PARTY, GRID, SUMMON_GROUPS, weaponArt, summonArt, type El } from "../lib/sample";
  import { team } from "../lib/current.svelte";
  import { inApp, type DisplaySlot } from "../lib/api";
  import { raidById, raids, raidThumb } from "../lib/raids.svelte";
  import { blade, portrait } from "../lib/fit";

  // Only the browser preview plays fakeRun.

  const boss = $derived(raidById(ui.pick) ?? raids.list[0]);
  const el = $derived(((boss?.element ?? "any") === "any" ? "none" : boss!.element) as El);
  const name = $derived((boss?.name ?? "this raid").replace(/ \((Impossible|Hard)\)$/, ""));
  const lead = $derived(el === "none" ? "your strongest" : BEATS[el]);

  const STAGES = $derived([
    { t: "Reading your collection", unit: "pieces checked", max: 1186 },
    { t: `Scoring ${lead} weapons`, unit: "grids compared", max: 24310 },
    { t: "Choosing summons", unit: "auras weighed", max: 212 },
    { t: "Picking a class and characters", unit: "parties tried", max: 3920 },
    { t: "Checking the whole team together", unit: "swaps tested", max: 486 },
  ]);

  const real = $derived(team());
  const sid = (s: DisplaySlot) => (s.how === "Open" ? "" : s.id);
  const sname = (s: DisplaySlot) => (s.how === "Open" ? s.wiki : s.name);
  const PARTY_SHOWN = $derived(real ? real.slots.slice(0, 5).map((s, i) => ({ code: i < 3 ? `C${i + 1}` : `S${i - 2}`, name: sname(s), img: sid(s) ? `npc_t_${sid(s)}.png` : "", sub: i >= 3 })) : PARTY);
  // every grid weapon, extra slots included (raids that allow them)
  const WEAPONS = $derived(real ? real.weapons.slice(1).map((s) => ({ id: sid(s), blob: false })) : GRID.slice(0, 9));
  const WPN_TOTAL = $derived(1 + WEAPONS.length);
  const MAIN_ID = $derived(real ? sid(real.weapons[0]) : "1040913400");
  const SUMMONS = $derived(real ? real.summons.map((s) => ({ id: sid(s) })) : SUMMON_GROUPS.flatMap((g) => g.items));
  // real teams use the wiki's weapon art; the sample has its own
  const wart = (id: string) => (real ? `weapon_b_${id}.png` : weaponArt(id));
  // Candidates the slots flick through while a stage is still searching.
  const WPN_POOL = $derived([...new Set([MAIN_ID, ...WEAPONS.map((w) => w.id)])].filter(Boolean));
  const CHAR_POOL = ["t_kengo.png", "t_zeta.png", "t_shiva.png", "t_michael.png", "t_percival.png", "t_yuel.png", "t_metera.png", "t_wilnas.png"];
  const SUM_POOL = $derived(SUMMONS.map((s) => s.id).filter(Boolean));

  let stage = $state(0); // index of the stage in progress; STAGES.length when done
  let count = $state(0); // live counter for the current stage
  let wpnLocked = $state(0); // main weapon + grid tiles settled (0..10)
  let sumLocked = $state(0); // summons settled (0..8)
  let charLocked = $state(0); // party members settled (0..6)
  let score = $state(0); // whole-team check, 0..1
  let tick = $state(0); // drives the candidate flicker
  let launching = $state(false); // the team is ready: play the exit before Team opens
  /** Each stage's share of the bar, and how far the current stage has got: its live
   *  counter, or the pieces it has settled, whichever is further. So the bar follows the
   *  work as it happens instead of waiting for pieces to land. */
  const WEIGHT = [.1, .3, .15, .25, .2];
  const progress = $derived.by(() => {
    if (stage >= STAGES.length) return 1;
    const done = WEIGHT.slice(0, stage).reduce((a, b) => a + b, 0);
    const settled = [0, wpnLocked / WPN_TOTAL, sumLocked / SUMMONS.length, charLocked / 6, score][stage] ?? 0;
    const counted = STAGES[stage] ? count / STAGES[stage].max : 0;
    return Math.min(1, done + WEIGHT[stage] * Math.min(1, Math.max(settled, counted * .95)));
  });
  // What the bar shows: eases toward the progress on the frame clock, never faster than a
  // set speed and never backwards, so it moves steadily instead of in jumps.
  let shownProgress = $state(0);
  $effect(() => {
    if (inApp || ui.screen !== "think") return;
    let raf = 0, last = performance.now();
    const step = (now: number) => {
      const dt = Math.min(.05, (now - last) / 1000);
      last = now;
      const gap = progress - shownProgress;
      if (gap > 0) shownProgress += Math.min(gap * (1 - Math.exp(-dt * 5)), .45 * dt);
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  });

  const SUM_ROLE = ["Main", "Sup", "Sub", "Sub", "Sub", "Sub", "Ex", "Ex"];

  function reset() {
    stage = 0; count = 0; wpnLocked = 0; sumLocked = 0; charLocked = 0; score = 0; launching = false; shownProgress = 0;
  }

  /** Stand-in for the engine: same stages, made-up timings. */
  function fakeRun(): () => void {
    const timers: ReturnType<typeof setTimeout>[] = [];
    let t = 350;
    const at = (ms: number, f: () => void) => { t += ms; timers.push(setTimeout(f, t)); };
    const next = () => { stage += 1; count = 0; };
    at(850, next);
    for (let i = 0; i < WPN_TOTAL; i++) at(i === 0 ? 420 : 170, () => (wpnLocked = i + 1));
    at(260, next);
    for (let i = 0; i < SUMMONS.length; i++) at(i === 0 ? 300 : 110, () => (sumLocked = i + 1));
    at(220, next);
    for (let i = 0; i < 6; i++) at(i === 0 ? 380 : 210, () => (charLocked = i + 1));
    at(220, next);
    at(1050, next);
    // the flare, then the ring opens into the Team screen
    at(250, () => (launching = true));
    at(500, () => { ui.freshBuild = true; ui.teamTab = 0; go("team"); });
    return () => timers.forEach(clearTimeout);
  }

  $effect(() => {
    if (inApp || ui.screen !== "think") return;
    reset();
    const stop = fakeRun();
    const flick = setInterval(() => {
      tick += 1;
      const s = STAGES[stage];
      if (s) count = Math.min(s.max, Math.round(count + s.max / 16 + Math.random() * (s.max / 30)));
      if (stage === 4) score = Math.min(1, score + 0.05);
      if (stage >= 5) score = 1;
    }, 70);
    return () => { stop(); clearInterval(flick); };
  });

  const fmt = (n: number) => n.toLocaleString("en-US");
  const pick = <T,>(pool: T[], i: number) => pool[(tick + i * 3) % pool.length];
  // Slot state: settled, searching (its stage is running) or waiting.
  const slot = (locked: number, i: number, stageIdx: number) => (i < locked ? "lock" : stage === stageIdx ? "seek" : "wait");
</script>

<section class="screen think" class:on={ui.screen === "think"} class:launching>
  {#if inApp}
    <div class="working panel" role="status">
      <div class="boss">{#if boss?.image}<img src={art(raidThumb(boss))} alt="" />{/if}</div>
      <div>
        <span class="eye">Building your team for</span>
        <h2>{name}</h2>
        <p>Comparing characters, weapons and summons…</p>
        <div class="pulse"></div>
      </div>
    </div>
  {:else}
  <!-- the exit: the finished team glows, then the screen eases forward and dissolves into Team -->
  <div class="bloom" aria-hidden="true"></div>
  <div class="left">
    <div class="boss" class:still={stage >= STAGES.length}>
      {#if boss?.image}<img src={art(raidThumb(boss))} alt="" />{/if}
    </div>
    <span class="eye">Building your team for</span>
    <h2 class="ptitle">{name}</h2>
    <ol class="stages">
      {#each STAGES as s, i}
        <li class:done={i < stage} class:now={i === stage}>
          <i>{#if i < stage}✓{:else}{i + 1}{/if}</i>
          <div><b>{s.t}</b>{#if i === stage}<small>{fmt(count)} {s.unit}</small>{:else if i < stage}<small>{fmt(s.max)} {s.unit}</small>{/if}</div>
        </li>
      {/each}
    </ol>
    <p class="note">Comparing available equipment and characters.</p>
  </div>

  <div class="loadout panel">
    <div class="pnh"><b>Your team</b><span>{stage >= STAGES.length ? "ready" : "taking shape"}</span></div>
    <div class="stagebg" aria-hidden="true"><b lang="ja">{({ fire: "火", water: "水", earth: "土", wind: "風", light: "光", dark: "闇" } as Record<string, string>)[real?.element ?? "fire"]}</b></div>
    <div class="body">
      <div class="label"><span>Party</span></div>
      <div class="party">
        {#each PARTY_SHOWN as m, i}
          {@const st = slot(charLocked, i, 3)}
          <div class="pc {st}" class:bench={m.sub}>
            <div class="fr">
              <!-- placed by where each character's head actually is (same fit as the Home showcase) -->
              {#if st === "lock"}<span class="un">{#if m.img}<img class="face" src={art(m.img)} alt="" use:portrait={{ zoom: 1, lift: .06, key: m.img }} />{/if}<b class="nm">{m.name}</b></span>
              {:else if st === "seek"}{@const g = pick(CHAR_POOL, i)}<span class="un"><img class="face ghost" src={art(g)} alt="" use:portrait={{ zoom: 1, lift: .06, key: g }} /></span>{/if}
            </div>
            <em class="code">{m.code.replace(" · LEAD", "")}</em>
            {#if st === "lock"}<i class="gem"></i>{/if}
          </div>
        {/each}
      </div>

      <div class="label"><span>Weapon grid</span></div>
      <div class="grid">
        <div class="w main {slot(wpnLocked, 0, 1)}"><em class="mtag">MAIN</em>
          {#if wpnLocked > 0 && real}<img class="flat" src={art(wart(MAIN_ID))} alt="" />{:else if wpnLocked > 0}<img class="bl" src={art(wart(MAIN_ID))} alt="" use:blade={{ angle: 64, inset: 4 }} />{:else if stage === 1}<img class="ghost" src={art(wart(pick(WPN_POOL, 0)))} alt="" />{/if}
        </div>
        <div class="nine" class:wide={WEAPONS.length > 9}>
          {#each WEAPONS as w, i}
            {@const st = slot(wpnLocked, i + 1, 1)}
            <div class="w {st}">
              {#if st === "lock" && real}<img class="flat" src={art(wart(w.id))} alt="" />{:else if st === "lock"}<img class="bl" src={art(wart(w.id))} alt="" use:blade={{ blob: w.blob, inset: 4 }} />{:else if st === "seek"}<img class="ghost" src={art(wart(pick(WPN_POOL, i + 1)))} alt="" />{/if}
            </div>
          {/each}
        </div>
      </div>

      <div class="label"><span>Summons</span></div>
      <div class="sums">
        {#each SUMMONS as s, i}
          {@const st = slot(sumLocked, i, 2)}
          <div class="s {st}"><em class="role">{SUM_ROLE[i] ?? "Sub"}</em>
            {#if st === "lock"}<img src={art(summonArt(s.id))} alt="" />{:else if st === "seek"}<img class="ghost" src={art(summonArt(pick(SUM_POOL, i)))} alt="" />{/if}
          </div>
        {/each}
      </div>

      <div class="check on">
        <span>Progress</span>
        <span class="gbar smooth"><i style:transform="scaleX({shownProgress})"></i></span>
        <b>{stage >= STAGES.length ? "Team ready" : STAGES[stage]?.t.split(" ")[0] + "…"}</b>
      </div>
    </div>
  </div>
  {/if}
</section>

<style>
  /* the screen already starts under the title bar: equal room above and below */
  .think { display: grid; grid-template-columns: 340px 1fr; gap: 36px; padding: 22px 56px; align-items: stretch; }

  .working { display: flex; align-items: center; gap: 30px; padding: 32px; inset: 0; margin: auto; width: 720px; height: fit-content; background: var(--overlay); }
  .working .boss { flex: none; margin: 0; }
  .working h2 { font-size: 30px; margin: 4px 0 10px; }
  .working p { font-size: 15px; }
  .pulse { height: 5px; background: var(--edge-2); overflow: hidden; border-radius: 6px; margin-top: 20px; }
  .pulse::before { content: ""; display: block; width: 42%; height: 100%; background: var(--meter); border-radius: inherit; animation: sweep 1.1s ease-in-out alternate infinite; }
  @keyframes sweep { to { transform: translateX(138%); } }
  @media (prefers-reduced-motion: reduce) { .pulse::before, .working .boss::before { animation: none; } }

  /* left: the fight and the stages */
  .left { display: flex; flex-direction: column; min-height: 0; align-self: stretch; justify-content: center; }
  /* the raid banner, with a light running along its edge while the build runs */
  .boss { position: relative; width: 216px; height: 150px; margin-bottom: 18px; padding: 3px; border-radius: 16px; overflow: hidden; box-shadow: 0 12px 26px var(--shadow); }
  .boss::before { content: ""; position: absolute; inset: -50%; background: conic-gradient(from 0deg, transparent 0 70%, var(--gold) 85%, transparent 100%); animation: spin 1.6s linear infinite; }
  .boss.still::before { animation: none; background: var(--good); }
  .boss img { position: relative; display: block; width: 100%; height: 100%; object-fit: cover; border-radius: 13px; background: var(--card); }
  .left h2 { font-size: 30px; font-weight: 850; letter-spacing: -.03em; margin: 2px 0 16px; }
  .stages { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 4px; }
  .stages li { display: flex; align-items: center; gap: 12px; padding: 8px 12px; border-radius: 12px; color: var(--ink-3); transition: background .3s, color .3s, box-shadow .3s; }
  .stages li i { width: 24px; height: 24px; flex: none; border-radius: 50%; display: grid; place-items: center; font-style: normal; font-size: 11px; font-weight: 850; border: 1.5px solid var(--edge); }
  .stages li b { display: block; font-weight: 750; }
  .stages li small { display: block; font-size: 11px; font-weight: 650; font-variant-numeric: tabular-nums; color: var(--ink-3); }
  .stages li.now { background: var(--card); color: var(--ink); box-shadow: 0 6px 16px var(--shadow), inset 3px 0 0 var(--gold); }
  .stages li.now i { border: 2px solid var(--gold); border-top-color: transparent; animation: spin .9s linear infinite; color: transparent; }
  .stages li.done { color: var(--ink-2); }
  .stages li.done i { background: var(--good); border-color: var(--good); color: #fff; }
  .note { margin-top: 18px; font-size: 11px; color: var(--ink-3); font-weight: 600; line-height: 1.4; }

  /* right: the team filling in */
  .loadout { position: relative; display: flex; flex-direction: column; }
  .body { flex: 1; display: flex; flex-direction: column; justify-content: space-between; padding: 4px 22px 18px; }
  /* section titles: — ◆ PARTY ◆ — */
  .label { display: flex; align-items: center; gap: 10px; margin: 8px 40px 6px; font-size: 10px; font-weight: 850; letter-spacing: .16em; text-transform: uppercase; color: var(--ink-2); }
  .label::before, .label::after { content: ""; flex: 1; height: 1px; background: linear-gradient(90deg, transparent, var(--gold)); }
  .label::after { background: linear-gradient(90deg, var(--gold), transparent); }
  .label span { display: flex; align-items: center; gap: 8px; }
  .label span::before, .label span::after { content: ""; width: 6px; height: 6px; transform: rotate(45deg); background: linear-gradient(135deg, var(--gold-2), var(--gold)); }
  /* the stage behind the team: a warm spotlight and the element, faint */
  .stagebg { position: absolute; inset: 46px 0 0; overflow: hidden; border-radius: 0 0 20px 20px; pointer-events: none;
    background: radial-gradient(60% 55% at 50% 40%, color-mix(in srgb, var(--fire) 10%, transparent), transparent 75%); }
  .stagebg b { position: absolute; right: -10px; bottom: -40px; font-size: 260px; font-weight: 900; line-height: 1; color: var(--fire); opacity: .05; }
  .body { position: relative; }
  .lock { animation: settle .45s var(--ease); }
  @keyframes settle { 0% { transform: scale(1.08); filter: brightness(1.5); } 100% { transform: none; filter: none; } }
  .ghost { opacity: .35; filter: grayscale(.6); }
  .wait { opacity: .5; }

  .party { display: flex; align-items: flex-end; justify-content: center; gap: 14px; }
  .pc { width: 112px; text-align: center; }
  .pc.bench { width: 94px; }
  .pc.bench:nth-child(5) { margin-left: 14px; }
  .fr { position: relative; height: 158px; overflow: hidden; transform: skewX(-8deg); border-radius: 7px; background: var(--tile); border: 1.5px solid var(--edge); }
  .pc.bench .fr { height: 134px; }
  /* the name sits inside the portrait, on a dark fade at its foot */
  .nm { position: absolute; left: 0; right: 0; bottom: -1px; z-index: 1; padding: 24px 14px 8px; font-size: 12px; font-weight: 850; color: #fff; letter-spacing: -.01em;
    background: linear-gradient(180deg, transparent, #0a1422d9 70%); text-shadow: 0 1px 2px #000a; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pc.lock .fr { border-color: var(--gold); box-shadow: inset 0 0 0 1px #fff8, 0 0 12px color-mix(in srgb, var(--fire) 35%, transparent), 0 6px 14px var(--shadow); }
  .un { position: absolute; inset: 0 -12px; transform: skewX(8deg); }
  .face { position: absolute; max-width: none; }
  .gface { position: absolute; left: 9%; top: 0; width: 82%; }
  .pc.seek .fr::after, .w.seek::after, .s.seek::after { content: ""; position: absolute; inset: 0; background: linear-gradient(100deg, transparent 30%, #fff7 50%, transparent 70%); background-size: 250% 100%; animation: sweep 1.1s linear infinite; }
  @keyframes sweep { from { background-position: 120% 0; } to { background-position: -120% 0; } }

  .grid { display: flex; justify-content: center; gap: 10px; }
  .w { position: relative; overflow: hidden; border-radius: 8px; background: var(--tile); border: 1.5px solid var(--edge); }
  .w img.ghost { position: absolute; inset: 10%; width: 80%; height: 80%; object-fit: contain; }
  .w img.bl { position: absolute; left: 50%; top: 50%; max-width: none; height: auto; }
  .w.lock { border-color: color-mix(in srgb, var(--gold) 70%, var(--edge)); background: radial-gradient(70% 90% at 50% 55%, #ff6a3d33, transparent 75%), var(--tile); }
  /* gold corner diamonds on settled tiles */
  .w.lock::before, .s.lock::before { content: ""; position: absolute; left: 3px; top: 3px; z-index: 1; width: 5px; height: 5px; transform: rotate(45deg); background: var(--gold-2); box-shadow: 0 0 4px #e0ad4a; }
  .w.lock::after { content: ""; position: absolute; right: 3px; bottom: 3px; width: 5px; height: 5px; transform: rotate(45deg); background: var(--gold-2); box-shadow: 0 0 4px #e0ad4a; }
  /* slots still being decided: a gold shimmer runs along the edge */
  .w.seek, .s.seek, .pc.seek .fr { border-color: transparent; background-image: linear-gradient(var(--tile), var(--tile)), linear-gradient(90deg, var(--edge), var(--gold-2), var(--edge));
    background-origin: border-box; background-clip: padding-box, border-box; background-size: 100% 100%, 200% 100%; animation: edge 1.2s linear infinite; }
  @keyframes edge { to { background-position: 0 0, -200% 0; } }
  .main { width: 96px; height: 182px; flex: none; }
  .nine { display: grid; grid-template-columns: repeat(3, 128px); gap: 10px 9px; }
  .nine .w { height: 54px; }

  .sums { display: grid; grid-template-columns: repeat(8, 74px); justify-content: center; gap: 8px; }
  .s { position: relative; height: 64px; overflow: hidden; border-radius: 8px; background: var(--tile); border: 1.5px solid var(--edge); }
  .s img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: center 20%; transform: scale(1.2); transform-origin: center 25%; }
  .s.lock { border-color: color-mix(in srgb, var(--gold) 70%, var(--edge)); box-shadow: 0 4px 10px var(--shadow); }

  .check { margin-top: 4px; display: grid; grid-template-columns: auto 1fr auto; align-items: center; gap: 12px; font-size: 11px; font-weight: 750; color: var(--ink-3); opacity: .5; transition: opacity .3s; }
  .check.on { opacity: 1; color: var(--ink-2); }
  .check .gbar > i { --fill: linear-gradient(90deg, var(--gold), var(--good)); transition: none; }
  .check .gbar.smooth > i { width: 100%; transform-origin: left center; will-change: transform; }
  /* details on the slots */
  .pc { position: relative; }
  .code { position: absolute; left: 8px; top: 6px; z-index: 2; font-style: normal; font-size: 8.5px; font-weight: 850; letter-spacing: .08em; padding: 1px 5px; border-radius: 4px;
    color: #fff; background: #0a1422a6; box-shadow: 0 0 0 1px var(--gold-2); }
  /* centred on the slanted top edge: 158px / 2 × tan 8° right of the box centre */
  .pc .gem { position: absolute; top: -5px; left: calc(50% + 11px); width: 10px; height: 10px; margin-left: -5px; transform: rotate(45deg); border-radius: 2px; z-index: 2;
    background: radial-gradient(circle at 35% 30%, #ffe2d2, var(--fire) 60%, #b8432a); border: 1.5px solid var(--gold-2); box-shadow: 0 0 8px #ff6a3d99; }
  .mtag, .role { position: absolute; z-index: 2; font-style: normal; font-size: 8px; font-weight: 850; letter-spacing: .08em; text-transform: uppercase; padding: 1px 4px; border-radius: 4px;
    max-width: calc(100% - 8px); overflow: hidden; white-space: nowrap; line-height: 1.3; }
  .mtag { right: 6px; top: 6px; color: var(--btn-ink); background: var(--btn); }
  .role { left: 4px; top: 4px; color: #fff; background: #0a1422a6; }
  /* the exit: the finished team glows gold, a soft light blooms over it, then the whole
     screen eases toward you and dissolves while Team settles in from slightly behind */
  .bloom { position: absolute; inset: -10% -10%; pointer-events: none; opacity: 0; z-index: 5;
    background: radial-gradient(40% 50% at 62% 46%, #fff6dcb0, #ffe6a840 45%, transparent 70%); }
  .think.launching .bloom { animation: bloom .75s ease-out both; }
  @keyframes bloom { 0% { opacity: 0; transform: scale(.85); } 40% { opacity: 1; } 100% { opacity: 0; transform: scale(1.15); } }
  .think.launching .loadout { box-shadow: 0 0 0 2px var(--gold-2), 0 0 44px #e0ad4a88, 0 20px 50px var(--shadow); transition: box-shadow .3s; }
  .think.launching > :not(.bloom) { animation: through .7s .15s cubic-bezier(.5, 0, .3, 1) both; }
  @keyframes through { 0% { transform: none; filter: blur(0); opacity: 1; } 100% { transform: scale(1.05); filter: blur(10px); opacity: 0; } }
  .check b { color: var(--ink); }
  .w img.flat { position: absolute; inset: 6%; width: 88%; height: 88%; object-fit: contain; }
  /* raids with extra weapon slots: four per row */
  .nine.wide { grid-template-columns: repeat(4, 96px); }
  .nine.wide .w { height: 42px; }
</style>
