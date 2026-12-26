# Integrating the ability tables: proposal

**State: prepared on 2026-12-26 for my separate approval. Nothing is integrated.** It is about `engineering/ability-normalization` (`d17014d`), described there in `docs/ability-variants.md`.

The candidate on the current catalog, its measured effect on Proven Teams and the decision are in [combined-integration.md](combined-integration.md).

## What it brings

Five more tables. They keep 1,175 rows of alternate sets, masteries and special passives. 1,059 of them are in `character_skills` today as well, and 116 are not. They also separate the two styles of Yngwie, Lecia and Cidala. None of the 1,175 rows adds to `effects`, tags or the facts the ranking uses. For 1,131 of them the source doesn't settle when they apply, and 1,157 have no effects read.

So this is a more complete record. By itself it makes no team better.

## Dependencies

| What | State |
| --- | --- |
| Merge into `main` | Conflicts in `build_pack.py` (one import) and `character_effects.py` (four places). Both branches solve the charge attack conditions in their own way. `main`'s has to stay, because it covers 23 characters and the branch's covers Yngwie |
| Catalog | The branch's candidates are from 23 December, schema 8, without `equipment_stats` and `summon_auras`. They can't be promoted. A new candidate on top of `f06e2705` is needed |
| Schema | The tables are additions. Whether the version changes is part of the approval |
| Encounter needs | Independent. They use the base skills and their cooldowns, which are in the catalog already |
| Engine | Works without changes. Using the tables is separate work: treat a team whose style isn't named as unresolved, list the variants, and agree new codes with the interface |

## Runtime impact, measured

The branch's own baseline against its candidate `yngwie.sqlite`, with the engine of `main`:

| | Before | After |
| --- | --- | --- |
| Catalog size | 15.8 MB | 16.9 MB |
| Opening it in the test program | 0.67 to 0.72 s | 0.68 to 0.69 s |
| Mean time for an answer | 88 to 92 ms | 88 to 90 ms |
| Composition facts | | identical |
| 36 Fire requests with invented Inventories, 30 with a team | | all 36 answers identical |

**What does change:** 8 rows of `character_skills`, 42 effects removed and 2 added, a few ally tags and roles, and 5 to 6 raid requirements that are derived from them. Recommendations don't read these. The Proven teams do, so their order can change, as it did with `f06e2705`. That hasn't been measured.

## Steps, if approved

1. Data Engineering merges `main` into the branch, keeps `main`'s charge attack conditions, and builds a candidate from the inputs of `f06e2705`.
2. The engine compares both catalogs: recommendations have to be identical, and every changed Proven team gets a reason.
3. I decide on the merge and on the promotion, each on its own.

**Recommendation:** after the encounter needs, not alongside them. Both touch the catalog build, and one candidate at a time keeps the causes of a change apart.
