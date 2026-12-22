<script lang="ts">
  import { onMount } from "svelte";
  import ElementReveal from "./lib/components/ElementReveal.svelte";
  import TitleBar from "./lib/components/TitleBar.svelte";
  import Search from "./lib/components/Search.svelte";
  import Tooltip from "./lib/components/Tooltip.svelte";
  import Home from "./pages/Home.svelte";
  import Raids from "./pages/Raids.svelte";
  import Thinking from "./pages/Thinking.svelte";
  import Team from "./pages/Team.svelte";
  import Collection from "./pages/Collection.svelte";
  import { ui, tintWindow } from "./lib/state.svelte";
  import { loadCatalog } from "./lib/profile.svelte";
  import { loadReview } from "./lib/raids.svelte";
  import { followRaid } from "./lib/current.svelte";

  // the picked raid's teams load as soon as a raid is picked, for every screen
  followRaid();
  import { getStatus, getMaterial, type Status } from "./lib/api";

  let status = $state<Status | null>(null);
  let booting = $state(true);

  /** First launch: nothing imported yet and not browsing the sample. */
  // The first-launch welcome asks for a collection; until importing exists, open on the profile.
  const IMPORT_READY = false;
  const fresh = $derived(IMPORT_READY && !ui.sample && (status?.owned_characters ?? 0) === 0);

  $effect(() => {
    document.documentElement.dataset.style = ui.look;
    document.documentElement.dataset.palette = ui.palette;
  });

  function fit() {
    ui.scale = Math.min(innerWidth / 1280, innerHeight / 720);
  }

  onMount(async () => {
    fit();
    setTimeout(() => (booting = false), 80);
    document.documentElement.dataset.material = await getMaterial().catch(() => "none");
    tintWindow(ui.look);
    loadCatalog();
    loadReview();
    status = await getStatus().catch(() => null);
  });
</script>

<svelte:window onresize={fit} onkeydown={(e) => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); ui.searchOpen = !ui.searchOpen; } }} />

<div class="winbg"></div>
<div class="stage" class:revealing={!!ui.reveal && ui.screen === "team"} class:boot={booting} style:transform="translate(-50%, -50%) scale({ui.scale})">
  <TitleBar {status} />
  <Home {fresh} {status} />
  <Raids />
  <Thinking />
  <Team />
  <Collection />
  <Search />
  <Tooltip />
  <div class="toast" class:show={ui.toast}>{ui.toast}</div>
</div>
<!-- The elemental transition sits above the whole window, not only the stage's content. -->
{#if ui.reveal}<ElementReveal element={ui.reveal} />{/if}
