<script lang="ts">
  import type { Evidence, Generated } from "../../lib/api";
  import { art } from "../../lib/art";
  import { portrait } from "../../lib/fit";

  let { build }: { build: Generated } = $props();
  const messages = $derived(build.evidence.filter(e => e.kind !== "skill"));
  const checks = $derived(messages.filter(e => e.kind === "encounter"));
  const strategy = $derived(messages.filter(e => e.kind === "strategy"));
  const synergy = $derived(messages.filter(e => e.kind === "synergy"));
  const overview = $derived([...checks, ...strategy.slice(0, 1), ...synergy.slice(0, 1)]);
  const gear = $derived(messages.filter(e => e.kind === "equipment" || e.kind === "summon"));
  function reveal(event: Event) {
    const section = event.currentTarget as HTMLDetailsElement;
    if (section.open) section.scrollIntoView({ block: "nearest" });
  }
  const actors = $derived.by(() => {
    const skills = build.evidence.filter((e): e is Extract<Evidence, { kind: "skill" }> => e.kind === "skill");
    const roster = [
      { id: build.class_id, name: build.class, img: `class_${build.class.toLowerCase().replaceAll(" ", "_")}.png` },
      ...build.selections.characters.map(c => ({ ...c, img: `npc_t_${c.id}.png` })),
    ];
    return roster.map(a => ({ ...a, skills: skills.filter(s => s.actor_id === a.id) }))
      .filter(a => a.skills.length);
  });
</script>

<aside class="report">
  <h3>Team appraisal</h3>
  <h2>{build.strategy}</h2>
  <strong>{build.class}</strong>
  <div class="rule"></div>
  <h4>Limitations <span>{build.limits.length}</span></h4>
  <ul>
    {#each build.limits as limit}<li>{limit}</li>{/each}
  </ul>
</aside>

<section class="panel evidence">
  <div class="pnh"><b>Encounter & strategy</b><span>Available tools</span></div>
  <div class="overview">
    {#each overview as item}
      <p data-kind={item.kind}>{item.message}</p>
    {/each}
  </div>
  <div class="pnh"><b>What each pick brings</b><span>Expand for skills</span></div>
  <div class="body">
    {#each actors as actor (actor.id)}
      <details ontoggle={reveal}>
        <summary>
          <span class="frame"><img class="face" src={art(actor.img)} alt="" use:portrait={{ key: actor.img, zoom: .91, lift: .105 }}
            onerror={e => e.currentTarget.setAttribute("hidden", "")} /></span>
          <b>{actor.name}</b>
          <span class="effect">{actor.skills[0].effects.join(", ")}</span>
        </summary>
        <div class="sources">
          {#each actor.skills as skill}
            <p data-kind="skill"><b>{skill.skill}</b> · {skill.effects.join(", ")}<small>Source · {skill.source}</small></p>
          {/each}
        </div>
      </details>
    {/each}
    <details class="equipment" ontoggle={reveal}>
      <summary><b>Grid, summons & evaluation</b></summary>
      <div class="sources">
        <p>{build.evaluated.toLocaleString()} compositions evaluated</p>
        <p>{build.class} · {build.skills.join(" · ")}</p>
        {#each [...strategy.slice(1), ...synergy.slice(1), ...gear] as item}
          <p data-kind={item.kind}>{item.message}</p>
        {/each}
      </div>
    </details>
  </div>
</section>

<style>
  .report, .evidence { position: absolute; top: 8px; height: 540px; font-size: 15px; line-height: 1.35; overflow-wrap: anywhere; display: flex; flex-direction: column; }
  .report { left: 44px; width: 404px; padding: 28px; transform: rotate(-.6deg); border-radius: 6px;
    background: radial-gradient(120% 80% at 50% 0%, #fffaf0, #f6ecd6); color: #382919;
    box-shadow: inset 0 0 0 8px #fbf3e2, inset 0 0 0 9px #d6b874, inset 0 0 0 11px #fbf3e2, inset 0 0 0 12px #e6d3a6, 0 2px 4px #0002, 0 24px 50px #0004; }
  h3 { font: bold 14px Consolas, monospace; letter-spacing: .22em; text-transform: uppercase; color: #78531a; }
  h2 { margin: 10px 0 1px; font-size: 24px; letter-spacing: -.03em; }
  .rule { margin: 14px 0; border-top: 1px dashed #87633077; }
  h4 { color: #884215; font-size: 16px; }
  h4 span { float: right; }
  ul { padding: 0 6px 0 18px; overflow-y: auto; font-size: 14px; }
  li { margin-top: 10px; }
  li::marker { color: #ab701b; }
  .evidence { left: 476px; right: 40px; background: var(--overlay); }
  .pnh { flex: none; }
  .pnh span { color: var(--ink-2); }
  .overview, .body { overflow-y: auto; padding: 4px 18px; }
  .overview { flex: none; max-height: 40%; }
  .body { padding-top: 0; }
  p { padding: 4px 0; }
  [data-kind="synergy"] { border-left: 3px solid var(--gold); padding: 6px 12px; margin-top: 4px; background: #e0ad4a17; font-weight: 650; }
  details { border-bottom: 1px solid var(--edge-2); }
  summary { display: flex; align-items: center; gap: 14px; min-height: 54px; cursor: pointer; padding: 4px 10px 4px 0; }
  summary:hover, details[open] summary { background: var(--card-2); }
  summary:focus-visible { outline: 2px solid var(--gold); outline-offset: -2px; }
  summary::after { content: ""; flex: none; width: 7px; height: 7px; border: solid var(--ink-2); border-width: 0 2px 2px 0; transform: rotate(45deg); margin: 0 4px 4px auto; }
  details[open] summary::after { transform: rotate(225deg); margin-bottom: -4px; }
  .frame { position: relative; flex: 0 0 70px; height: 44px; overflow: hidden; background: var(--tile); clip-path: polygon(8px 0,100% 0,calc(100% - 8px) 100%,0 100%); }
  .frame img { left: 0; }
  .frame + b { flex: 0 0 152px; }
  .effect::first-letter { text-transform: uppercase; }
  .sources { padding: 6px 16px 10px; background: var(--card-2); font-size: 14px; }
  small { display: block; color: var(--ink-2); font-size: 13px; user-select: text; }
  .equipment { border: 0; }
  .equipment summary { min-height: 44px; }
</style>
