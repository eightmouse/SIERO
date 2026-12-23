# P4.4.1 · Search qualification

**Owner decision · 2026-12-22.** P4 was formally accepted as a bounded engineering milestone at `2be11a54a12e202a5ee0cd7875fe28a548715db1`. Acceptance covers the qualified engine and the deviation recorded below. Release, distribution, integration and production data promotion require separate approval.

Baseline `1a46c23`. Use the [P4.4 pinned pack, profiles and replay](p44-qualification.md). This checkpoint changes selection and search caveats only. Eligibility, scoring, progression, reference separation and profile serialization are unchanged.

## Search invariant

The old shortlist allowed two party multiattack providers to exclude the only compatible triple attacker. The same cutoff could remove a high-hit contributor before evaluating Charge. The bounded path now keeps all eligible actors. Above 16 it reduces already generated equipment alternatives and screens complete triples. Smaller pools retain the direct loop.

- Within a class, reserve name conflicts, charge weapon availability and the double attack threshold determine whether the same frontline is legal and takes the same route. Within each such group retain the best equipment for each strategy and every possible Sabre recipient count (0–4). Compare the actual ordered equipment coordinates, including starting bar, adjusted proxy and HP. Preserve the earliest tie. Physical copies and configurations stay attached to the winning setup.
- Compute an optimistic bound on the first seven priority coordinates. Assume three contributors and permit potential assistance. For a normal-or-skill window with no debuff goal, only specialist Normal can earn the optimistic window point. Other routes lose earlier in the ordering. Skip strictly inferior prefixes or a confirmed lack of mandatory safety. Bind directed grants and evaluate surviving teams normally. A new grant affecting safety, status families, hits, dispels, bar or echo must also update the bound. New gear-dependent routes or rank terms require updating the grouping or disabling that reduction.
- The worst case still grows cubically with eligible actors. A bounded request spends at most two million work units across jobs, one per triple plus one per retained gear alternative on surviving triples. An incomplete scan reports uncertainty on refusal or a limitation alongside its legal incumbent. The independent 4,096 equipment construction limit and upstream hand and grid restrictions remain. No guarantee extends to arbitrary grids or over-budget requests. `evaluated` counts full evaluations, excluding bound checks.

## Verification

Use a fresh working copy of the pinned data and Python assertions. Keep the original controls separate. The [replay commands](p44-qualification.md#replay-on-windows) include `check_p40 --baseline`, which verifies the old fingerprints, inputs, 2,041 locked probes, refusals and nondecreasing priority before checking separate successor fingerprints. Original controls still feed P4.1 through P4.4. To isolate the new checks run:

```powershell
cargo build --locked --release -p siero-core --example composition
python -B -m pipeline.tools.check_p441 target/release/examples/composition.exe $rc
```

The runner uses the pinned profiles without references. It reconstructs the four original additions, moves a directed grant and its two partners through three ID positions, removes the necessary recipient, and tests explicit budget exhaustion with and without an incumbent. It samples ten deterministic 24-actor rosters per element across three plans. Comparisons across plans are correlated. Exhaustive search shares the evaluator. Agreement measures search quality, not actual clear rates.

| Control | P4.4 | P4.4.1 |
|---|---:|---:|
| Feasible Normal builds after the Wind, Earth and Light additions | 0/3 | 3/3 |
| Water Charge listed skill hits after adding Sophia | 2 | 20 |
| Equal priority on paired builds | 154/167 | 167/167 |
| Matched refusals in the expanded sample | 13/13 | 13/13 |
| Original smaller comparisons across five elements | 45/45 | 45/45 |
| Original held-outs | 16 builds, 2 refusals | Same 18 outcomes and exact priorities |

All 198 original exhaustive records matched the private replay. No legality or mandatory strategy disagreements occurred. Eleven of the 18 larger P4.0 requests improved and seven tied. Nine of the 21 desktop requests improved and twelve tied. The original enhanced Fire lineup with Cain remains a forced comparison in `check_p43`. The unrestricted winner now includes Elmott. Confirming Foxflame still selects Naoise.

Additional private controls retained 31/31 preclassified viable results (Fire 6/6, others 5/5), six intended insufficient declines, 72/72 malformed declines, six configured-copy cases and six free-grid comparisons. Removing community tables preserved the 37-case panel and all 21 desktop requests. These role-based positives do not establish independent player approval.

Warm release p95 maxima in ms, 100 calls per workload on the qualification machine:

| Workload | P4.4 | P4.4.1 | Budget |
|---|---:|---:|---:|
| Small / synthetic | 1.711 / 0.598 | 1.837 / 0.441 | 5 |
| Expanded characters | 3.216 | 11.420 | 15 |
| Large constrained | 27.133 | 16.335 | 50 |
| Mixed progression | 24.916 | 12.627 | 100 provisional |
| Expanded equipment | 42.738 | 26.178 | 250 provisional |
| Desktop Auto including IPC, excluding animation | 204.9 | 192.4 | 1,000 provisional |

The five expanded rosters offered 106–122 actors, 12 weapons and eight summons. Full evaluations ranged from 402 to 36,706. The corresponding 300-copy cases ranged from 786 to 87,921. Checking more triples costs time even where fewer setups need full scoring. Recheck the 15 ms budget as content grows.

## Standing regression requirements

Subsequent engine changes must retain the four inventory additions, directed-grant and budget controls, 45 legacy comparisons, 180 expanded comparisons, invalid-inventory checks and reference-removal checks. Require full legality and mandatory strategy feasibility agreement, zero false refusals in the boundary controls, and at least 95% best-priority agreement on paired successes. Review every strategy or encounter discrepancy. Preserve the frozen inputs and fingerprints. Record any successor results separately and explain differences.

Keep the 100-call warm release benchmarks and the established 5, 15 and 50 ms p95 limits above. Continue measuring mixed progression, expanded equipment and desktop latency against the provisional budgets. Record candidate populations, exclusions and search cost alongside timing, identifying any missing diagnostics.

## Accepted deviation and open work

- **Selectable skills.** The strict matrix remains **43/48**. The owner accepted physical-copy configuration coverage across all six elements for P4. Only Fire has approved Atma and Ultima Sword option mappings. The five non-Fire selectable scenarios remain open until their mappings are established, approved and tested. Physical-copy checks do not count toward those five cases. P5.3 [builds and refuses them](p5-contract.md#c-weapon-progression). They count once the evidence is approved.
- **Data Engineering.** The pinned catalog contains the following Atma / Ultima IDs absent from D2.2: Water 1040011400 / 1040012000, Earth 1040011500 / 1040012100, Wind 1040011600 / 1040012200, Light 1040011700 / 1040012300, Dark 1040011800 / 1040012400. Supply per-ID source evidence, element and stage, slot unlocks, option keys, replaced defaults, recipient restrictions, exact SL samples, coexistence and ambiguity dispositions. Pair each positive with a missing or conflicting option and an unavailable stage. Verify against a separately approved digest before any support change.
- **Mechanics and diagnostics.** Retain the D1 queue dispositions and D2.1–D2.4 paired suites. The 451 demonstrated contributing IDs are a lower bound, including six Grand and one Fire Ultima above the 444 basic gate. No new family is claimed. Unmapped progression, conflicting cap channels, conditional maxima, unconfirmed variants and timed encounter success remain excluded or explicitly uncertain. Full per-family positive, negative and unresolved traceability and per-candidate pruning telemetry remain incomplete. The existing ledgers record gate failures and forced placement, not every exclusion inside a timed search.
- **Desktop and UI/UX.** Windows qualification covers seven profiles and three strategies, Auto setup rows, copy IDs, class and active skill evidence, Atum Proven round trip and unsupported decline. The adapter tests a two-actor decline and recovery on an in-memory copy. The live pinned bundle has no insufficient profile. Verify that state visually in a separate test host, including stale-result clearing and long caveats. Preserve search limitations and distinguish unknown feasibility from missing inventory. Full visual parity remains a separate review.

The owner acknowledged the outstanding traceability, pruning telemetry, visual verification and live insufficient-inventory presentation gaps. Independent gameplay effectiveness also remains unverified. None of these items is closed by milestone acceptance.
