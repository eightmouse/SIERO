# Progression evidence for reducing manual collection input

A focused assessment from local sources only (cached wiki cargo rows and the validated pack). No values are inferred into data, and no schema or pack changed.

## Stage ATK and HP

| Item | Local fields | Coverage | What can be said |
| --- | --- | --- | --- |
| Summons | `evo max`, `atk1`..`atk5`, `hp1`..`hp5` | 429/429 rows matched | For every summon the pack's `atk_max` equals `atk(evo_max - 1)` (3★ to 6★). So `atk2`..`atk5` behave as the maximum at 3★, 4★, 5★ and 6★. |
| Weapons | same | 2,996/2,996 | Same pattern for most. About 100 five-uncap weapons have empty intermediate fields, and in 501 five-uncap cases `atk_max` is `atk4`. Missing fields stay unknown. |
| Characters | `max atk`, `flb atk`, `t5 atk` (and HP) | all / 169 / 10 | Endpoint values only. No base or intermediate levels. |

`atk1` is far below `atk2` and looks like the level 1 value. That reading, like the star labels above, is an observed pattern. The field definitions are not in the local snapshot and need the wiki's template documentation before any consumer relies on them.

## Level caps and transcendence

No level or level-cap field exists for weapons or summons. The usual caps (100, 150, 200, 250) are game knowledge that no local source states. Only the final transcendence endpoint (`atk5`) is present; the intermediate transcendence stages and their levels are absent.

## Summon aura by stage

`aura1`..`aura4` and `subaura1`..`subaura4` exist on some rows (aura1 408, aura2 420, aura3 185, aura4 37). Which star or transcendence stage each index means is not documented locally, and some rows start at `aura2`. It cannot be derived safely.

## Fate Episodes and level 100 unlocks

The pack has 86 active skills and 4 support entries whose unlock text starts "Lvl 100". None of those texts mentions a Fate Episode. The source does state the requirement explicitly elsewhere, for level 100 enhancements ("Complete a Fate Episode to unlock"). Silence is therefore suggestive but not proof that no episode is needed. The figure of 94 unlocks does not match these counts, so the exact set needs to be named before anyone relies on it.

## Reliably derivable versus player input

| Value | Status |
| --- | --- |
| Max ATK/HP of a summon or weapon at a confirmed star stage, at that stage's level cap | Candidate, once the field meanings and caps are documented |
| ATK below the cap, or at an intermediate transcendence level | Player input |
| Character ATK/HP | Player input, except endpoint values at confirmed final stages |
| Summon aura strength | Player input or unknown until the index mapping is documented |
| Level 100 ability unlock | Player level alone is not yet enough evidence; confirm the Fate Episode question |

## Acquisition needed before implementation

One small, rate-limited set of documentation pages, not a bulk task: the wiki templates that define the weapon, summon and character stat and aura fields and their level caps (a handful of pages), and, for the unlock question, the individual pages of the affected characters (under 90). Both should be approved as their own task.
