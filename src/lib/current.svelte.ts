/**
 * The team every Team tab shows: the picked raid's proven teams (wiki clears adapted
 * to the collection), and which one is chosen. Raids without recorded teams have
 * none, and the tabs fall back to the sample.
 */
import { provenTeams, type ProvenTeam } from "./api";
import { ui } from "./state.svelte";

export const current = $state<{ raid: string; teams: ProvenTeam[]; pick: number; loading: boolean }>({ raid: "", teams: [], pick: 0, loading: false });

/** Loads the picked raid's teams when the raid changes. */
export function followRaid() {
  $effect(() => {
    const raid = ui.pick;
    if (raid === current.raid) return;
    current.raid = raid;
    current.loading = true;
    provenTeams(raid).then((t) => {
      if (ui.pick !== raid) return;
      current.teams = t;
      current.pick = 0;
      current.loading = false;
    });
  });
}

/** The chosen team, if the raid has any. */
export const team = () => current.teams[current.pick] as ProvenTeam | undefined;
