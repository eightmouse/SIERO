# Societte (Wind): Foxflame attribution

A correction to the ranking's facts, kept apart from the encounter evidence. Candidate only until approved.

## What the source says

Saved character page `Societte (Wind)`, id `3040241000`, read from the wiki cache. The catalog's shown
text in `character_skills` says the same.

| Ability | Text | Applies Foxflame |
| --- | --- | --- |
| Skill 1, First Dance: Tamagushi | 4-hit, 100% Wind damage to a foe. Inflict Delay. (Remove 1 buff from a foe with Foxflame.) | No |
| Support, Loved Ones' Dance | Restore 10% of all allies' HP at end of turn when a foe has Foxflame | No |
| Charge attack, Purification Dance: Jouka | Massive Wind damage. Inflict Foxflame. | Yes |

## Records

| Record in f06e2705 | Correction |
| --- | --- |
| `composition`: `3040241000:skill:1` has `debuffs: ["foxflame"]` | The debuff is removed; its 4 hits stay |
| `effects`: Foxflame on a foe from `3040241000:skill:1` | Row removed |
| `effects`: Foxflame on a foe from `3040241000:support:1` | Row removed |
| `effects`: Foxflame 3 from `3040241000:ougi:1` | Unchanged |
| `character_abilities`: dispel on a foe from skill 1 | Unchanged |

Both readers take any status a text names as applied. The two records are excluded by name
(`NAMED_NOT_APPLIED` in `character_effects.py`). Tests: `pipeline/tests/test_societte_foxflame.py`.
Rows of `effects` written after the removed ones have new `id` numbers and are otherwise the same.

## Limitations

- **The dispel's requirement isn't structured.** `character_abilities` has no column for a condition, so
  the dispel stands there unqualified. The requirement, a foe that already has Foxflame, is kept only in
  the skill's text. The composition facts don't count this dispel at all.
- Only her charge attack applies Foxflame, so the dispel depends on it having landed first.
- Other characters' records with the same kind of wording were not checked.
- **Dispels that arrive through a granted status** are not in the encounter evidence's `gives`. This is an
  outstanding coverage limit of that separate candidate.

## Impact on ranking and requirements

Assessed by the engine (TBE) on 2026-12-26, running `main`'s code on f06e2705 and on the candidate
`e92f3ae9`. Reported here, not rerun by Data Engineering. Scripts and output are kept with the engine's
branch in `pipeline/out/societte-impact` (not committed).

| Requests | Result |
| --- | --- |
| General set, 114 over 19 raids | No answer changes. Those Inventories don't use her |
| Targeted set, 180 with her owned: Wind, Yggdrasil Arbos Omega, Yggdrasil, Godsworn Alexiel, auto and normal | 67 teams change, 1 keeps its team with another ranking value, 63 change only in the explanation, 49 identical. No refusal appears or disappears |
| Same set, how often she is in front | 68 before, 1 after: the false debuff was nearly the only reason to pick her |
| Yggdrasil Arbos Omega, 6 debuffs in one turn, 60 requests | "Tools available" 54 to 43, "tools short" 6 to 17 |
| Dispel checks | Unchanged |
| Party evaluation | No value changes, only the count of effects it can't calculate |
| Proven Teams, 139 in 50 raids | Same teams and order. None has her |

The engine recommends promoting the correction. Not covered: the charge strategy in the targeted set,
and real Inventories.

