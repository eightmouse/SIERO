<script lang="ts">
  import { art } from "../lib/art";
  import { ui } from "../lib/state.svelte";
</script>

<section class="screen" class:on={ui.screen === "collection"}>
  <div class="panel soon">
    <div class="pnh"><b>Collection</b><span>next up</span></div>
    <div class="pnb">
      <h2>Your characters, weapons and summons will live here.</h2>
      <p>Import from screenshots or add pieces by hand, browse by element, and see what each piece is good for.</p>
    </div>
  </div>
  <div class="siero"><img src={art("siero_chibi.png")} alt="" /><div class="say">I'm still setting up the shelves. <b>Soon!</b></div></div>
</section>

<style>
  .soon { left: 50%; top: 150px; width: 520px; transform: translateX(-50%); }
  h2 { font-size: 20px; font-weight: 850; letter-spacing: -.02em; margin: 4px 0 6px; }
  p { color: var(--ink-2); line-height: 1.5; font-size: 13px; }
</style>
