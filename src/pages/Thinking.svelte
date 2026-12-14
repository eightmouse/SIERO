<script lang="ts">
  import { art } from "../lib/art";
  import { ui, go } from "../lib/state.svelte";
  import { BEATS, type El } from "../lib/sample";
  import { raidById, raids, raidThumb } from "../lib/raids.svelte";

  const boss = $derived(raidById(ui.pick) ?? raids.list[0]);
  const el = $derived(((boss?.element ?? "any") === "any" ? "none" : boss!.element) as El);
  const name = $derived((boss?.name ?? "this fight").replace(/ \((Impossible|Hard)\)$/, ""));
  const lines = $derived([
    "Read your characters, weapons and summons",
    el === "none" ? "No single element, so your strongest element leads" : `${el[0].toUpperCase() + el.slice(1)} boss, so ${BEATS[el]} hits hardest`,
    "Compared the grids you can build",
    "Picked a class and four characters",
  ]);
  let shown = $state(0);

  // Each time this screen opens, tick the steps off and then show the team.
  $effect(() => {
    if (ui.screen !== "think") return;
    shown = 0;
    const timers = [0, 1, 2, 3].map((i) => setTimeout(() => (shown = i + 1), 450 + i * 420));
    timers.push(setTimeout(() => { ui.teamTab = 0; go("team"); }, 450 + 4 * 420 + 500));
    return () => timers.forEach(clearTimeout);
  });
</script>

<section class="screen think" class:on={ui.screen === "think"}>
  <div class="tk">
    <div class="orb">
      {#if boss?.image}<img src={art(raidThumb(boss))} alt="" />{/if}
      <svg viewBox="0 0 150 150"><circle cx="75" cy="75" r="72" fill="none" stroke="var(--gold)" stroke-width="3" stroke-dasharray="80 400" stroke-linecap="round" /></svg>
    </div>
    <h2>Building your team for {name}</h2>
    <div class="lines">
      {#each lines as line, i}<div class:on={i < shown}><i>✓</i>{line}</div>{/each}
    </div>
  </div>
</section>

<style>
  .think { display: grid; place-items: center; }
  .tk { text-align: center; width: 520px; }
  .orb { position: relative; width: 150px; height: 150px; margin: 0 auto 22px; }
  .orb img { position: absolute; inset: 10px; width: 130px; height: 130px; border-radius: 50%; object-fit: cover; object-position: 30% 30%; }
  .orb svg { position: absolute; inset: 0; animation: spin 1.6s linear infinite; }
  .tk h2 { font-size: 24px; font-weight: 850; letter-spacing: -.02em; }
  .lines { margin-top: 16px; text-align: left; display: inline-block; }
  .lines div { display: flex; align-items: center; gap: 10px; padding: 5px 0; font-weight: 600; color: var(--ink-2); opacity: 0; transform: translateY(6px); transition: .35s; }
  .lines div.on { opacity: 1; transform: none; }
  .lines i { width: 18px; height: 18px; border-radius: 50%; display: grid; place-items: center; font-style: normal; font-size: 10px; font-weight: 900; color: #fff; background: var(--good); }
</style>
