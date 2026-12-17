<script lang="ts">
  import type { Evidence, Generated } from "../../lib/api";
  import { art } from "../../lib/art";
  import { portrait } from "../../lib/fit";
  import { raidById } from "../../lib/raids.svelte";

  let { build }: { build: Generated } = $props();
  const messages = $derived(build.evidence.filter(e => e.kind !== "skill"));
  const checks = $derived(messages.filter(e => e.kind === "encounter"));
  const strategy = $derived(messages.filter(e => e.kind === "strategy"));
  const synergy = $derived(messages.filter(e => e.kind === "synergy"));
  const overview = $derived([...checks, ...strategy.slice(0, 1), ...synergy.slice(0, 1)]);
  const gear = $derived(messages.filter(e => e.kind === "equipment" || e.kind === "summon"));
  function reveal(event: Event) {
    const section = event.currentTarget as HTMLDetailsElement;
    if (section.open) section.querySelector(".sources")?.scrollIntoView({ block: "nearest" });
  }
  const pairs = $derived.by(() => {
    const skills = build.evidence.filter((e): e is Extract<Evidence, { kind: "skill" }> => e.kind === "skill");
    const roster = [
      { id: build.class_id, name: build.class, img: `class_${build.class.toLowerCase().replaceAll(" ", "_")}.png` },
      ...build.selections.characters.map(c => ({ ...c, img: `npc_t_${c.id}.png` })),
    ];
    const actors = roster.map((a, i) => ({ ...a, slot: i === 0 ? "MC" : i <= 3 ? `C${i}` : `S${i - 3}`, skills: skills.filter(s => s.actor_id === a.id) }))
      .filter(a => a.skills.length);
    return Array.from({ length: Math.ceil(actors.length / 2) }, (_, i) => actors.slice(i * 2, i * 2 + 2));
  });
</script>

<aside class="report">
  <header>
    <h3>Team appraisal</h3>
    <span>{raidById(build.raid_id)?.name}</span>
    <div class="seal" aria-hidden="true">SIERO<b>◆</b>APPRAISED</div>
  </header>
  <div class="rule"></div>
  <div class="entry">Strategy<i></i><b>{build.strategy}</b></div>
  <div class="entry">Class<i></i><b>{build.class}</b></div>
  <div class="rule"></div>
  <h4>Limitations <span>{build.limits.length}</span></h4>
  <ul>
    {#each build.limits as limit}<li>{limit}</li>{/each}
  </ul>
</aside>

<section class="evidence">
  <div class="panel assessment">
    <div class="pnh"><b>Encounter & strategy</b><span>Available tools</span></div>
    <div class="overview">
      {#each overview as item}
        <p data-kind={item.kind}>{item.message}</p>
      {/each}
    </div>
  </div>
  <div class="panel picks">
    <div class="pnh"><b>What each pick brings</b><span>Expand for skills</span></div>
    <div class="body">
      {#each pairs as pair (pair[0].id)}
        <div class="pair">
          {#each pair as actor (actor.id)}
            <details class="pick" ontoggle={reveal}>
              <summary>
                <span class="frame tl">
                  <span class="fc"><span class="in"><img class="face" src={art(actor.img)} alt="" use:portrait={{ key: actor.img, zoom: .94, lift: .092 }}
                    onerror={e => e.currentTarget.setAttribute("hidden", "")} /></span></span>
                  <em>{actor.slot}</em>
                </span>
                <span class="caption"><b>{actor.name}</b><span class="effect">{actor.skills[0].effects.join(", ")}</span></span>
              </summary>
              <div class="sources"><strong>{actor.name} · Skills</strong>
                {#each actor.skills as skill}
                  <p data-kind="skill"><b>{skill.skill}</b> · {skill.effects.join(", ")}<small>Source · {skill.source}</small></p>
                {/each}
              </div>
            </details>
          {/each}
        </div>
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
  </div>
</section>

<style>
  .report, .evidence { position: absolute; top: 8px; height: 540px; font-size: 15px; line-height: 1.35; overflow-wrap: anywhere; display: flex; flex-direction: column; }
  .report { left: 44px; width: 404px; padding: 28px; transform: rotate(-.6deg); border-radius: 6px;
    background: radial-gradient(120% 80% at 50% 0%, #fffaf0, #f6ecd6); color: #382919;
    box-shadow: inset 0 0 0 8px #fbf3e2, inset 0 0 0 9px #d6b874, inset 0 0 0 11px #fbf3e2, inset 0 0 0 12px #e6d3a6, 0 2px 4px #0002, 0 24px 50px #0004; }
  .report::before { content: "◆"; position: absolute; top: 2px; left: 48%; padding: 0 6px; color: #be8b31; background: #fbf3e2; font-size: 11px; }
  header, .entry, h4 { font-family: "Cascadia Mono", Consolas, monospace; }
  header { position: relative; padding: 9px 74px 9px 0; text-align: center; }
  h3 { font-size: 16px; letter-spacing: .2em; text-transform: uppercase; color: #634315; }
  header span { font-size: 13px; }
  .seal { position: absolute; right: 4px; top: -4px; width: 70px; height: 70px; border: 4px double; border-radius: 50%;
    transform: rotate(13deg); color: #ad3929; opacity: .84; font-size: 9px; letter-spacing: .02em; font-weight: 900;
    display: grid; align-content: center; line-height: 1.1; box-shadow: inset 0 0 0 2px #ad392915; }
  .seal b { font-size: 20px; }
  .rule { margin: 11px 0; border-top: 1px dashed #87633088; }
  .entry { display: flex; align-items: baseline; gap: 7px; line-height: 1.55; }
  .entry i { flex: 1; border-bottom: 2px dotted #87633066; }
  .entry b { text-align: right; }
  h4 { color: #853b17; font-size: 15px; text-transform: uppercase; letter-spacing: .12em; }
  h4 span { float: right; }
  ul { padding: 0 4px 0 17px; overflow-y: auto; font-size: 14px; line-height: 1.32; }
  li { margin-top: 8px; padding-left: 3px; }
  li::marker { content: "◆ "; color: #ad7522; font-size: 10px; }
  .evidence { left: 476px; right: 40px; gap: 14px; }
  .evidence .panel { position: relative; min-height: 0; display: flex; flex-direction: column; }
  .assessment { flex: none; max-height: 43%; }
  .picks { flex: 1; }
  .pnh { flex: none; height: 42px; }
  .overview, .body { overflow-y: auto; padding: 8px 18px 12px; }
  p { padding: 3px 0; }
  .overview p { display: flex; align-items: baseline; gap: 10px; }
  .overview p::before { content: ""; flex: none; width: 6px; height: 6px; transform: translateY(-2px) rotate(45deg); border: 1px solid var(--accent-text); }
  [data-kind="synergy"] { padding: 7px 10px; margin-top: 5px; background: linear-gradient(90deg, #e0ad4a33, #e0ad4a09); font-weight: 700; border-radius: 8px; }
  .overview [data-kind="synergy"]::before { background: var(--gold); }
  .body { display: grid; grid-template-columns: minmax(0, 1fr); gap: 8px; align-content: start; }
  .pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0 12px; }
  /* Keep each pair aligned while the native disclosure spans both columns. */
  .pick { display: contents; }
  .pick::details-content { grid-column: 1 / -1; }
  .pick:not([open])::details-content { display: none; }
  .pick summary { grid-row: 1; }
  .pick .sources { margin-top: 6px; border: 1px solid var(--edge-2); border-radius: 12px; background: var(--card-2); }
  .sources strong { color: var(--accent-text); }
  .pick .sources p { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px; }
  .pick summary, .equipment { border: 1px solid var(--edge-2); border-radius: 12px; background: var(--card-2); }
  summary { display: flex; align-items: center; gap: 12px; min-height: 88px; cursor: pointer; padding: 4px 10px 4px 5px; border-radius: 12px; }
  summary:hover, details[open] summary { border-color: var(--gold); background: var(--tile); }
  summary:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  summary::after { content: ""; flex: none; width: 7px; height: 7px; border: solid var(--ink-2); border-width: 0 2px 2px 0; transform: rotate(45deg); margin: 0 4px 4px auto; }
  details[open] summary::after { transform: rotate(225deg); margin-bottom: -4px; }
  .frame { flex: 0 0 98px; height: 80px; filter: drop-shadow(0 3px 3px var(--shadow)); }
  .frame .fc { background: linear-gradient(160deg, #ffe7b0, var(--gold), #925c1d); }
  .frame .in { background: linear-gradient(155deg, #fff4d5, #b28964); }
  .frame em { position: absolute; bottom: 3px; left: 4px; color: #fff3cb; font: bold 11px Consolas, monospace;
    background: #132141ef; border: 1px solid var(--gold); border-radius: 5px; padding: 1px 5px; }
  .caption b { font-size: 16px; font-weight: 850; text-shadow: var(--heading-depth); }
  .effect { display: block; color: var(--ink-2); font-size: 14px; margin-top: 3px; }
  .effect::first-letter { text-transform: uppercase; }
  .sources { padding: 6px 14px 10px; border-top: 1px solid var(--edge-2); font-size: 14px; }
  small { margin-left: auto; display: block; color: var(--ink-2); font-size: 13px; user-select: text; }
  .equipment { grid-column: 1 / -1; background: var(--tile); }
  .equipment summary { min-height: 40px; padding-left: 14px; }
  .equipment summary::before { content: "◆"; color: var(--accent-text); }
</style>
