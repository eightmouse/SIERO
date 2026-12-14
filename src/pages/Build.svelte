<script lang="ts">
  import Target from "@lucide/svelte/icons/target";
  import Flag from "@lucide/svelte/icons/flag";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import Zap from "@lucide/svelte/icons/zap";
  import Bot from "@lucide/svelte/icons/bot";
  import Repeat from "@lucide/svelte/icons/repeat";
  import PageHeader from "../lib/components/PageHeader.svelte";

  type Objective = "safe" | "fast" | "auto" | "farm";
  const objectives: { id: Objective; label: string; hint: string; icon: typeof Target }[] = [
    { id: "safe", label: "Clear safely", hint: "Survive every trigger", icon: ShieldCheck },
    { id: "fast", label: "Clear fast", hint: "Most damage per turn", icon: Zap },
    { id: "auto", label: "Full auto", hint: "No buttons to press", icon: Bot },
    { id: "farm", label: "Farm", hint: "Fewest clicks per clear", icon: Repeat },
  ];

  let objective = $state<Objective>("safe");
</script>

<PageHeader title="Build a team" subtitle="Pick a fight and a goal. SIERO works out what you can field and why." />

<div class="steps">
  <section class="step">
    <div class="head">
      <span class="no">1</span>
      <span class="ic"><Target size={16} strokeWidth={1.9} /></span>
      <h2>Encounter</h2>
    </div>
    <div class="placeholder">
      <p>The encounter library opens with the grid optimizer.</p>
      <span class="soon">v0.3</span>
    </div>
  </section>

  <section class="step">
    <div class="head">
      <span class="no">2</span>
      <span class="ic"><Flag size={16} strokeWidth={1.9} /></span>
      <h2>Objective</h2>
    </div>
    <div class="objectives" role="radiogroup" aria-label="Objective">
      {#each objectives as o (o.id)}
        {@const Icon = o.icon}
        <button class="obj" class:on={objective === o.id} role="radio" aria-checked={objective === o.id} onclick={() => (objective = o.id)}>
          <Icon size={16} strokeWidth={1.8} />
          <span class="obj-text">
            <span class="obj-label">{o.label}</span>
            <span class="obj-hint">{o.hint}</span>
          </span>
        </button>
      {/each}
    </div>
  </section>

  <section class="step">
    <div class="head">
      <span class="no">3</span>
      <span class="ic"><Sparkles size={16} strokeWidth={1.9} /></span>
      <h2>Teams</h2>
    </div>
    <div class="placeholder">
      <p>Three options, each with its trade-off: highest damage, safest, easiest to pilot.</p>
      <span class="soon">v0.3</span>
    </div>
  </section>
</div>

<style>
  .steps {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--sp-4);
  }

  .step {
    display: flex;
    flex-direction: column;
    gap: var(--sp-4);
    padding: var(--sp-5);
    border-radius: var(--r-lg);
    background: var(--surface-1);
    border: 1px solid var(--border-1);
    box-shadow: var(--highlight);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
  }
  .no {
    font-size: var(--fs-micro);
    font-weight: 600;
    color: var(--text-4);
    width: 14px;
  }
  .ic {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: var(--r-sm);
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-body);
    font-weight: 600;
  }

  .placeholder {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: center;
    gap: var(--sp-3);
    min-height: 180px;
    padding: var(--sp-4);
    border-radius: var(--r-md);
    border: 1px dashed var(--border-2);
  }
  .placeholder p {
    margin: 0;
    color: var(--text-2);
    font-size: var(--fs-caption);
  }
  .soon {
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: var(--r-xs);
    background: var(--surface-2);
    color: var(--text-3);
  }

  .objectives {
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
  }
  .obj {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    padding: 10px var(--sp-3);
    border-radius: var(--r-md);
    border: 1px solid var(--border-1);
    color: var(--text-3);
    text-align: left;
    transition:
      background var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .obj:hover {
    background: var(--surface-1);
    color: var(--text-2);
  }
  .obj.on {
    background: var(--accent-soft);
    border-color: var(--accent-line);
    color: var(--accent-text);
  }
  .obj-text {
    display: flex;
    flex-direction: column;
  }
  .obj-label {
    color: var(--text-1);
    font-weight: 500;
  }
  .obj-hint {
    font-size: var(--fs-micro);
    color: var(--text-3);
  }
</style>
