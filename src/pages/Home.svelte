<script lang="ts">
  import ArrowRight from "@lucide/svelte/icons/arrow-right";
  import Swords from "@lucide/svelte/icons/swords";
  import Target from "@lucide/svelte/icons/target";
  import Users from "@lucide/svelte/icons/users";
  import Database from "@lucide/svelte/icons/database";
  import Card from "../lib/components/Card.svelte";
  import Button from "../lib/components/Button.svelte";
  import ElementPicker from "../lib/components/ElementPicker.svelte";
  import { ui, go, focusElement } from "../lib/state.svelte";
  import type { Status } from "../lib/api";

  let { status }: { status: Status | null } = $props();

  const owned = $derived(
    status ? status.owned_characters + status.owned_weapons + status.owned_summons : 0,
  );

  const steps = [
    { icon: Target, label: "Pick the fight" },
    { icon: Users, label: "Set your goal" },
    { icon: Swords, label: "Get teams you can build" },
  ];
</script>

<div class="home">
  <div class="intro">
    <h1>What are we building today?</h1>
    <p>SIERO finds the strongest team you can build from what you own, and tells you why it works.</p>
  </div>

  <div class="grid">
    <Card span={2} accent>
      <div class="hero">
        <div class="flow">
          {#each steps as step, i}
            {@const Icon = step.icon}
            <div class="step">
              <span class="step-ic"><Icon size={16} strokeWidth={1.9} /></span>
              <span>{step.label}</span>
            </div>
            {#if i < steps.length - 1}<span class="arrow"><ArrowRight size={14} /></span>{/if}
          {/each}
        </div>
        <Button variant="primary" onclick={() => go("build")}>
          Build a team <ArrowRight size={14} strokeWidth={2.2} />
        </Button>
      </div>
    </Card>

    <Card title="Your collection" caption={owned ? `${owned} items` : "Nothing added yet"}>
      <div class="stats">
        <div><span class="n num">{status?.owned_characters ?? 0}</span><span class="k">Characters</span></div>
        <div><span class="n num">{status?.owned_weapons ?? 0}</span><span class="k">Weapons</span></div>
        <div><span class="n num">{status?.owned_summons ?? 0}</span><span class="k">Summons</span></div>
      </div>
      <div class="foot">
        <Button variant="ghost" onclick={() => go("collection")}>Open collection <ArrowRight size={13} /></Button>
      </div>
    </Card>

    <Card title="Game data" caption={status?.pack_version ? `Pack ${status.pack_version}` : "No data pack installed"}>
      <div class="pack">
        <span class="pack-ic"><Database size={18} strokeWidth={1.7} /></span>
        <div class="pack-text">
          {#if status?.pack_version}
            <span class="num">{status.weapons} weapons · {status.summons} summons · {status.characters} characters</span>
          {:else}
            <span>Game data arrives as a pack built from gbf.wiki. Packs install automatically once releases start.</span>
          {/if}
        </div>
      </div>
    </Card>

    <Card span={2} title="Element focus" caption="Tints SIERO to the element you are working on.">
      <ElementPicker value={ui.element} onchange={focusElement} />
    </Card>
  </div>
</div>

<style>
  .home {
    max-width: 1080px;
  }

  .intro {
    margin: var(--sp-4) 0 var(--sp-8);
  }
  h1 {
    margin: 0;
    font-size: 32px;
    font-weight: 650;
    letter-spacing: -0.025em;
    line-height: var(--lh-tight);
  }
  .intro p {
    margin: var(--sp-3) 0 0;
    font-size: 15px;
    color: var(--text-2);
    max-width: 520px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--sp-4);
  }

  .hero {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--sp-6);
    padding: var(--sp-2) 0;
  }
  .flow {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    flex-wrap: wrap;
  }
  .step {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    font-weight: 500;
  }
  .step-ic {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border-radius: var(--r-md);
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .arrow {
    color: var(--text-4);
    display: grid;
  }

  .stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: var(--sp-3);
  }
  .stats div {
    display: flex;
    flex-direction: column;
  }
  .n {
    font-size: 26px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .k {
    font-size: var(--fs-caption);
    color: var(--text-3);
  }
  .foot {
    margin: auto calc(-1 * var(--sp-3)) calc(-1 * var(--sp-2));
  }

  .pack {
    display: flex;
    gap: var(--sp-3);
    align-items: flex-start;
  }
  .pack-ic {
    flex: none;
    width: 36px;
    height: 36px;
    display: grid;
    place-items: center;
    border-radius: var(--r-md);
    background: var(--surface-2);
    color: var(--text-2);
  }
  .pack-text {
    color: var(--text-2);
    font-size: var(--fs-caption);
    padding-top: 2px;
  }
</style>
