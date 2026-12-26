# Combined integration: proposal

**State: proposed on 2026-12-26. Nothing here is merged into `main`, promoted or installed.** I asked for one proposal that covers the ranking corrections, the encounter evidence, the ability tables and screenshot import in my private application.

| | Value |
| --- | --- |
| Code | `engineering/combined-candidate`, on top of `main` `23a1752` |
| Catalog | `pipeline/out/combined-candidate/candidate-combined.sqlite`, `1755d3e807a4a34b31b481de680d376e44518fcebb7aabc41b796c400e9e641a` |
| Compared with | The approved catalog `e92f3ae9` and the program of `main` |
| Recognizer | Candidate 7, freeze `13a80574`, unchanged |

## What each part does

| Part | Source | What a player notices | Own validation |
| --- | --- | --- | --- |
| Dispels | [ranking-corrections.md](ranking-corrections.md) | 118 more character and class skills count as dispels. In Luminiera Credo Omega 74 of 76 tested teams have enough, before 25 | Each new skill read against its text, wording tests, exact search |
| Immunities | Same | Petrified no longer helps to pass a check of a foe that is immune to it. Fewer teams pass in Atum and Yggdrasil Arbos Omega | Sources of nine raids, tests for confirmed, varying and unknown |
| Fate Episodes | Same | Three skills no longer get credit for debuffs nobody can confirm. No team changes | One test per skill |
| Encounter evidence | [encounter-needs.md](encounter-needs.md) | The explanations I tested, with level and weapon requirements respected. No team changes | Teams identical with and without it |
| Ability tables | [ability-table-integration.md](ability-table-integration.md) | 1,175 more records, 116 of them new to the catalog. Yngwie, Lecia and Cidala no longer mix their two styles | Teams identical, each Proven Team change explained |
| Screenshot import | [screenshot-import.md](screenshot-import.md) | Import in my own application | The accepted qualification of Candidate 7 |

## Combined impact

366 requests with invented Inventories over the 19 supported raids:

- 157 teams change, exactly those of the ranking corrections. Evidence and ability tables add none. In 8 Atum answers two abilities get the name of the right style or form.
- The merged program with the approved catalog gives the same answers as `main`. The merge by itself changes nothing.
- No request changes between a team and a refusal.
- **Proven Teams:** the members of all 139 are the same. The score or the reasoning of 115 changes, mostly in the sixth digit and by 15% at most. In 13 teams the suggested replacements differ, and in 9 the list of covered needs. The cause is the corrected styles of the three characters.
- **Two interactions** appear only in the combination: Cidala's first skill counts as a dispel, and five skills of Yngwie and Cidala show the evidence of the right style.
- **Speed:** mean 135 ms against 140 and 138 ms, 95th percentile 266 and 271 ms against 263 and 282 ms, on the same computer one after the other. Not a qualification run.
- **Size:** the catalog grows from 16.5 to 18.8 MB, the application by about 392 MB for the recognizer.

## Checks

| Check | Result |
| --- | --- |
| Engine tests with every needed input | 290 pass, 1 fails |
| Pipeline tests | 198 pass, 1 skipped |
| Interface wording check | Passes, 0 pending |
| Needs against ranking checks | 2 of 54 differ, both in one Atum request. Before 5 |
| Items against the recognizer's catalog | 1,030 characters, 2,996 weapons and 429 summons identical in ID, rarity, element, highest uncap and name |

The failing test, `weapon_skills_raise_the_damage_cap_by_at_most_20_percent`, is a documented discrepancy and fails on `main` as well. An earlier run on `main` reported 7 failures. The other 6 only lacked local files: 3 the catalog in its usual place, 2 the reference inputs of P4 and 1 the setting for a version 9 catalog. With them they pass. None is a defect.

**Reused, not repeated:** the recognition qualification, the Inventory and account upgrade checks of Stage 2, and my practical test of the explanations.

**Still to do once, on the final commit:** the full interface check in a review build, `check-import.mjs` with disposable data, and the speed safeguard (95% of answers within one second, Celeste Charge Attack included).

## Dependencies

- **Program and catalog belong together.** The program of `main` reads the new catalog, but ignores the immunities and the explanations.
- **`main` lacks the Societte correction in the catalog builder.** A catalog built from `main` would bring her old Foxflame back. The merge includes the fix.
- **New tables:** the catalog gets five additional tables. The schema version stays 9, because nothing reads them yet.
- **Import** depends on none of the other parts and can be left out. Since its approval any standard build includes it, so none should be built before this proposal is decided.

## Remaining limitations

- Teams were compared with invented Inventories, not with my own.
- An ability that brings a dispel, a hit or a debuff isn't a promise that it is ready in time. The practical side, Full Auto included, is recorded as future work.
- In 4 of the 19 supported raids the explanation and the ranking check can still disagree. In Atum and Yggdrasil Arbos Omega (17 of 115 teams) the explanation knows more debuffs than the ranking counts. In Leviathan Mare Omega and Celeste Ater Omega the check accepts charge or normal attacks, which the explanation can't count.
- `3040587000:skill:1` still gets credit for a charge attack boost that needs a Fate Episode.
- Societte's dispel has no Foxflame requirement in the evidence. No supported raid is affected.
- The ability tables make the record complete. The engine doesn't evaluate alternate sets yet.
- The two new sentences for immune and unconfirmed debuffs are on no screen yet. The requirements window has its own.

**Import:** on my 11 pages 88 of 92 SSR items matched, none was wrong and 4 were left to me. That is one account, not a general accuracy.

- The right item was among the suggestions for 3 of those 4, below the target of 95%.
- Six-star items and recolored weapons side by side have no independent test.
- It reads SSR lists in English only. R and SR items are added by hand.
- It hasn't run in the standard application with the real Inventory.
- There is no "undo this import". Going back needs a backup, which also loses later edits.
- **No feature gate yet.** Any build with a recognizer folder beside it offers import. The gate is required before any public build. It doesn't block the private one, whose approval is recorded.
- Qualification with independent players remains mandatory before the public alpha.

## Steps

1. Build the review application from the combined code and catalog, run the interface and import checks, and let me test it.
2. Run the speed safeguard on the same commit.
3. After my decision, merge into `main` and promote the catalog. Keep `e92f3ae9` and its record for going back.
4. Back up the player file, the account settings and the recognition feedback from a normal terminal, and verify the copy.
5. Keep the current standard application, build the new one, and check its files without starting it. I start it first.

**Going back:** the previous application together with its catalog. The player file stays at version 4, so it opens in both. Imported items stay in the Inventory unless the backup is restored.

## Decisions

Needed now:

1. Replace the review application with this combination for my test.

Needed after the test, each on its own:

2. Merge `engineering/combined-candidate` into `main`.
3. Promote catalog `1755d3e8`, the new tables included.
4. Replace the standard application, with import.

Can wait:

5. Correct the charge attack boost of `3040587000:skill:1` the same way, in the next candidate. Recommended.

Import itself is approved for private use. The web showcase stays undecided.
