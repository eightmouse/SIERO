# Automatic class choice: unfinished checkpoint

**Experimental and unqualified. Not to be merged, promoted or built into an app.** I stopped the work on 2026-12-27 before it was finished. The final version of the code was never run through the test suite.

| | |
| --- | --- |
| Branch | `engineering/automatic-choice`, one commit on `af56b2c` |
| Clean baseline | `af56b2c`, the head of `engineering/combined-candidate`. The review app is built from it and has none of these changes |
| Catalogs | Candidate `1755d3e8` ("new") and approved `e92f3ae9` ("approved") |
| Evidence | `pipeline/out/automatic-choice` in this worktree. Private, ignored by Git, 115 MB, with `SHA256SUMS`. A verified second copy, with this file, is in the private archive folder `siero-automatic-choice-2026-12-27` on the same disk |

## The question

With the candidate, SIERO can pick a class whose team ranks lower than the one it gave before, although the earlier team is still possible. This was first seen in Tiamat Aura Omega on the review app.

**Classification: a regression in results, caused by existing search limitations.** The new dispels in the catalog trigger it. The limitations are in `main` too and can hide better teams there. The three ranking corrections didn't introduce them.

## Confirmed

Reproduced with invented Inventories.

**1. Twenty characters decide which classes are searched.** `personal/automatic.rs` compares class packages with a sample of characters. It took at most 20, those with the most kinds of tools first. A dispel counted as a kind even where the raid asks for none, so more known dispels pushed useful characters out.

- The same program (`af56b2c`) on both catalogs, Tiamat Aura Omega, 150 Inventories, Automatic and Normal Attack: 2 of 300 answers rank lower with the new catalog, none higher.
- Without the limit of 20, both are gone.
- With every SSR item, 7 of 21 answers of `af56b2c` rank lower than without the limit.

**2. The search tries one choice of selectable weapon skills.** The forecast counts every choice, the search only the first. In one Luminiera Credo Omega Inventory (seed 33), only another skill on Katana of Repudiation supports charge attacks. All 12 class searches went to packages that needed it, and none gave a team. `main` finds one there. This happens with Automatic and Charge Attack.

**The existing sentence in [ranking-corrections.md](ranking-corrections.md) is wrong:** "With the dispels alone, no team gets a lower rank than before." It held for the 366 requests measured there and not in general. I haven't corrected it on `engineering/combined-candidate`.

## The changes in this commit

| Change | Where | Part of the three approved corrections? |
| --- | --- | --- |
| Compare characters and packages only by tools that this raid and strategy read | `Encounter::useful` | Yes in my view: it repairs a side effect of the dispels |
| No limit of 20 characters | `automatic::recommend` | No, it also improves teams that `main` gets wrong |
| If a search finds no team, try once more with weapon skills that open charge attacks, and once with those that give double attack | `Catalog::with_other_skills` | No, for the same reason |
| Forecast each kind of front once, and skip those that can't reach the best | `Summary::kind`, `ceiling` in `automatic::recommend` | Only speed |
| Skip front lines that can't reach the best strategy depth | `Tools::depth_bound` in `attempt_from` | Only speed |

The owner hasn't approved the changes marked "No".

**What they mean for the design**

- `Encounter::useful`, `Summary::kind` and the two bounds repeat what `Summary::route`, `contributors`, `coverage` and `window_tool` read. Whoever changes the ranking has to change them too. The test `leaving_out_unused_tools_or_equal_fronts_never_changes_a_rank` is meant to catch a mismatch.
- `with_other_skills` runs only where there was no team, so for a stated class it can't change a team that was found. It leaves required weapons alone.
- The depth bound applies only to Inventories, not to the P4 path. It changes how many teams an answer reports as compared (`evaluated`).
- The result fields, the contract version and the catalog stay as they are.

## Results

Three versions matter: **A** has the first three changes, **B** adds the faster forecast, **C** adds the depth bound and is this commit.

**Rank** means the first nine ranking values, before ATK and HP. "945" is seven encounters, three strategies and 45 invented Inventories. "Full" is the same 21 cases with every SSR item.

| Comparison | Result |
| --- | --- |
| Tools and limit only, against no limit at all | 945 and full: the same |
| Tools and limit only, against `af56b2c` | 945: 2 higher, none lower, 1 with more ATK. Full: 7 higher, none lower, 3 with more ATK, **1 with 7% less** (Tiamat Aura Omega, Charge Attack) |
| Adding other weapon skills | 945: 3 requests get a team that had none (Luminiera seed 33 twice, Atum seed 22). Full: the same |
| A against `main` on the approved catalog | 945: 89 higher, 10 lower, 36 with more ATK, 5 with less, 86 instead of 87 without a team, none that only `main` finds. Full: 8 higher, none lower, 2 with more ATK, 3 with less |
| A against `af56b2c`, the 366 requests of [combined-integration.md](combined-integration.md) | No team changes, 3 requests get a team that had none |
| A against `main`, the same 366 | 157 teams differ, 66 rank higher and 34 lower (24 Yggdrasil Arbos Omega, 10 Atum), as with `af56b2c` |
| C against A | 756 requests, full and the 366: the same in every field but `evaluated` |

For the 10 lower answers of the 945, and the 8 with less ATK there and in Full, I fixed every class in turn. In 17 of the 18 no class gives a better team. The other one is the first open point below.

## Tests

| What | State |
| --- | --- |
| Whole engine suite with the ignored tests, version A | 291 passed, 3 failed. Two of those only lacked `SIERO_TIMING_PACK` and `SIERO_CORRECTED_PACK` and passed with them. The third is the known damage cap discrepancy |
| The three new tests, version B | Passed |
| The two new regression tests with changes 1 to 3 taken out | Both failed, as they should |
| An early version of `Summary::kind` | Failed its test: it counted debuffs instead of naming them. Corrected in B |
| **Whole engine suite, version C** | **Interrupted. No result** |
| **The new check of `depth_bound` in the first test, version C** | **Written, never finished a run** |
| Pipeline, interface and P4 checks | Not run on any version |

No failure is unexplained so far, but C has none on record only because its run didn't finish.

## Speed

**Nothing here is a qualification.** All runs were on the usual computer, right after builds and tests and with other programs open.

`check_p51c`, single runs with every SSR item, class and support picked by SIERO. The limit is a p95 of 1,000 ms:

| Program | p95 | Celeste, Charge Attack | |
| --- | --- | --- | --- |
| `af56b2c`, during a build and a disk scan | 1,088 ms | 1,900 ms | Over the limit |
| `af56b2c`, right after version A | 1,151 ms | 2,016 ms | Over the limit |
| Version A | 1,335 ms | 1,911 ms | Over the limit |

The program file of that version A run is larger than my other builds (6.5 against 4.9 MB). I don't know why. It may come from the test build before it, so don't rely on that figure.

The same 21 cases with `ab.py`, one request at a time, one run each. Times in ms:

| Case | `af56b2c` | B | C |
| --- | --- | --- | --- |
| Colossus Ira Omega, Automatic | 860 | 1,335 and 1,380 | 675 |
| Colossus Ira Omega, Charge Attack | 739 | 962 and 973 | 564 |
| Leviathan Mare Omega, Automatic | 699 | 931 and 974 | 587 |
| Celeste Ater Omega, Charge Attack | 1,413 | 1,403 and 1,437 | 1,470 |
| Slowest other case | 829 | 819 and 825 | 603 |

- `af56b2c` and B ran in turn, and so did B and C. `af56b2c` and C never ran side by side.
- B was slow in Colossus because its better team ties with very many fronts. That is what the depth bound is for.
- The forecast for Atum on Automatic took 394 ms before B and 13 ms after.
- C was tried once. The per-case times stand only in this file, there is no saved log.

## Not known

- **Luminiera Credo Omega, Normal Attack, seed 4:** Automatic picks Cavalier, although Paladin has the same rank and 13.9% more ATK. `main` also misses it. I haven't looked for the cause. The limit of 12 class searches is my guess.
- Before any change, 5 of 42 answers with the new catalog and 7 of 42 with the approved one had up to 15.7% less ATK than another class at the same rank. So this kind of miss is common and older than the candidate.
- The original case on the review app hasn't been repeated with this code. UI/UX can do that on a disposable copy.
- The 34 lower answers of the 366 weren't checked class by class. Corrected immunities are the likely cause, as in the 10 that were.
- A required weapon with selectable skills still isn't tried with its other skills.
- A class that finds some team keeps the first choice of weapon skills in its search and can miss a better one.

**Explanations I ruled out for Luminiera:** a charge weapon that only works as the main weapon, a skill that names one ally, a weapon that stops the charge bar, and classes that can't work at all. Checks for the first and last changed no answer and aren't in the commit.

## Repeating it

The folder keeps the layout the scripts expect. From it, with `PYTHONUTF8=1`:

    S=$(pwd -W)
    python arch/drop.py $S arch/comb.exe comb.sqlite x.json 0-150 auto,normal 0 base.sqlite
    python arch/modes.py $S arch/var.exe comb.sqlite x.json 0-45 auto,normal,charge 0123456 x,dc
    python arch/same.py $S arch/fix4.exe,arch/fix.exe comb.sqlite - 0-36 auto,normal,charge 0123456 z
    python arch/ab.py $S arch/fix4.exe,arch/comb.exe 3

The digits pick encounters from the list in `miss.py`, `0-45` the Inventories, and a last word `full` every SSR item. Seeds make the Inventories repeatable. `arch/comb.sqlite` is `1755d3e8` and `arch/base.sqlite` is `e92f3ae9`.

| File | What it is |
| --- | --- |
| `int/ex/recommend.exe`, `arch/comb.exe` | `main` and `af56b2c` |
| `arch/fix.exe`, `fix3.exe`, `fix4.exe` | Versions A, B and C |
| `arch/var.exe` | `af56b2c` with switches: `x` as it is, `c` without the limit, `d` without any dispels, `dc` both. `d` also drops them for Luminiera, which needs them, so compare with `c` |
| `arch/var2.exe`, `var5.exe` | Tools and limit only, and then with other weapon skills |
| `arch/b`, `n`, `q`, `r` and `mm.json` | The 945: `main`, `var2`, `var5`, A, and the switches. With `f` at the end: every SSR item |
| `arch/r366_*.json.gz` | The 366 requests for `main`, `af56b2c`, A and C |
| `arch/verify.py`, `why*.py`, `lock.py` | Fixing every class in turn, and the Luminiera case |
| `q/` | Single speed runs, the prepared qualification `run.sh` and the drafted limitations `limits.md` |
| `automatic-choice.patch` | This commit's code as a patch on `af56b2c` |

`q/run.sh` and `limits.md` were written for `af56b2c`. The script also needs paths outside this folder. The engine tests need `SIERO_PACK`, `SIERO_PACK9`, `SIERO_TIMING_PACK` and `SIERO_CORRECTED_PACK` set to `comb.sqlite`, and `SIERO_P4_DIR` set to a copy of the two P4 reference inputs.

## What I'd do next

1. Run the whole engine suite on this commit, the new `depth_bound` check above all.
2. Read `useful`, `kind` and `depth_bound` against `route` independently. A mistake there would hide teams silently.
3. Get the owner's decision on the two changes beyond the approved corrections. A smaller choice is to keep only `Encounter::useful`. That alone wasn't measured with the limit of 20 in place.
4. Repeat the original case on a disposable copy, through UI/UX.
5. If accepted: correct the sentence in `ranking-corrections.md` and the proposal, make a new review build, and then run the formal speed qualification on that commit.

The formal speed qualification hasn't run on any version, `af56b2c` included.
