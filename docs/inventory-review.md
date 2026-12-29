# Reusing a summon and Full Auto review

The optional review belongs with a maintainer's offline inputs. Preserve the original evidence, its revision and the licence with that file. Keep generated game data outside Git as described in [Data licence](data-license.md). A build without a review keeps existing eligibility and hides the filter.

```sh
python -m pipeline.siero_pipeline.build_pack --cache pipeline/.cache --inventory-review pipeline/out/inventory-review.json --out pipeline/out/game.sqlite
```

This uses the usual offline snapshot, art and raid inputs. The review only checks entries already present in the pack. It cannot populate a missing catalog or supply missing auras. A mismatched review stops the build before publication. Investigate the changed records before reusing the review.

## Review format

The following IDs and values are synthetic. The executable example is in [the pipeline tests](../pipeline/tests/test_inventory_review.py).

```json
{
  "version": 1,
  "levels": [
    {"id": "s", "uncap": 4, "level": 150, "atk": 2500, "hp": 700, "source": "fixture"}
  ],
  "excluded": [
    {"id": "a", "slot": 1, "name": "One", "reason": "manual target", "source": "fixture"}
  ]
}
```

- Each list can be empty. Record the source of each decision. The optional skill `icon` field pins its exact filename when available.
- A level needs explicit evidence of its association with an SSR summon, uncap, ATK and HP. The allowed pairs are 3★/100, 4★/150 and 5★/200. Do not fill the file by assuming that every stage ends at those levels. Missing stats, mismatched rows, duplicates and transcended stages are rejected.
- An exclusion identifies a single active character skill by ID, slot and name. The slot must be unique across variants and the action must exist in the current composition. Passive abilities, charge attacks and MC skills are untouched.

## Runtime

Schema 9 stores only the validated records and composition timestamp in `meta.inventory_review_v1`. An absent, stale or inconsistent review supplies no extra levels and no filter. The player database is unchanged. Existing specialized stage rules take precedence. No stats are interpolated. An exact endpoint requires a confirmed uncap and level and still needs a usable aura at that stage.

In **Raids**, the inventory builder offers **Full Auto filter** when the pack has matching exclusions. It starts unchecked. The filter removes those actions from team selection, unlock checks and timing explanations. Strategy selection remains independent. The two modes keep separate cached answers. Exclusions only cover the reviewed actions. SIERO cannot infer personal toggles, timing or clear success.

## Verify

```sh
python -B -m unittest pipeline.tests.test_inventory_review
cargo test --locked -p siero-core --lib composition::assumptions::tests
```

The focused tests use synthetic data. The full desktop sample tests also require a built game pack. For an interactive check, compare a supported raid with the filter off, on, then off again. Verify that each mode returns its own answer. Rebuild without the review and confirm the control disappears.
