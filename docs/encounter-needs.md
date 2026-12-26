# Encounter needs and timing (P5.5, step 4)

**State: 2026-12-26, agreed by Data Engineering, the engine and the interface.** Approved for explanations only. Rankings, choices and refusals stay exactly as they are. Ranking by damage caps and Overskills are separate work. A catalog with this evidence is a candidate until I approve it.

It answers, for the team shown: what does this raid ask for, when, which abilities in the team fit, how soon can they be used again, and what could stop them. It says what fits. It never says that something will be ready, land or succeed.

## Evidence in the catalog (Data Engineering)

One row in `meta` with the key `encounter_timing`, so the schema version stays. The composition facts, which decide the ranking, don't change. An app that doesn't know the row ignores it, and without the row the app shows what it shows today. A reader ignores it if `built_at` differs from `meta.built_at`. The form is Data Engineering's proposal of 2026-12-26 with the additions marked **+**.

```json
{"version": 1, "built_at": "...",
 "raids": {"atum-impossible": {
   "page": {"title": "...", "sha256": "...", "observed_at": "..."}, "state": "present",
   "enemies": [{"phase": 1, "name": "Atum", "boss": true,
     "immunities": [{"effect": "Blind", "state": "immune"}],
     "triggers": [{"id": "atum-impossible/1/0/t1", "at": {"kind": "hp_pct", "value": 70}, "special": "Thueban"}],
     "specials": [{"name": "Thueban", "cancel": {"state": "present", "within": "before_next_action",
       "combine": "any", "goals": [{"kind": "debuffs_landed", "amount": 5}], "text": "Land 5 debuffs"}}],
     "standing": []}]}},
 "skills": {"3040000000:skill:1": {
   "gives": [{"kind": "debuffs_landed", "statuses": ["atk down"]}],
   "cooldown": {"state": "present", "steps": [{"level": 0, "turns": 7}, {"level": 55, "turns": 6}], "initial_wait": null, "once": false, "linked": false},
   "conditions": {"state": "present", "list": []}}}}
```

| Part | Rule |
| --- | --- |
| States | `present`, `unpublished` (the checked page has no statement, never "none required"), `not_acquired`, `conflicting` (all values kept), `not_calculated` (the text is kept and not structured) |
| `at.kind` | `battle_start`, `hp_pct`, `hp_range`, `on_cancel`, `charge_full`, `other`. A trigger belongs to a condition through the special it stands on or names ("Readies Thueban"). A special marked N or OD has `charge_full`, and one without any mark has no trigger. A special can have several, also at other percentages in another phase. A trigger is never a turn |
| `kind` of a goal | `hit_count`, `skill_damage`, `ca_damage`, `damage`, `ca_count`, `chain_burst`, `fated_chain`, `debuffs_landed`, `multiattack_count`, `skill_use`, `dispel`, `specific_debuff`, `other`, **+** `skill_hits`, `normal_hits`, `turns`, `one_hit_damage` (with `times`). `specific_debuff` has the status, `skill_use` the type of skill if the page names it |
| `goals`, `combine` **+** | All goals of one condition, and whether `any` or `all` of them are needed, or `not_stated`. About 29 specials have several lines without saying which. Different kinds are never added together |
| `within` **+** | `before_next_action`, `one_turn` or `not_stated` |
| `standing` **+** | Conditions that are always open, such as those of an Essentia, in the same form as `cancel` |
| `immunities` | For each enemy and phase: `immune`, `not_immune`, `varies` or `unknown`. An empty list means that the page states none for this phase. For a need of several phases, an immunity stated in one of them holds, and a status that isn't stated for all of them is unknown |
| `gives`, limit | Only what the skill's own text does. A dispel that comes through a status the skill grants isn't listed (about a dozen skills), so a missing ability is no proof that a character can't. `other_ways_not_counted` covers it |
| `cooldown.steps` **+** | Turns by the level from which they hold, because some skills improve twice. `initial_wait` is the wait at the start of the battle, `once` that there is no second use, `linked` that it shares its cooldown. A cooldown that depends on another state, or has a cast and a recast value, is left out |
| `gives` **+** | What the skill does towards one of the goals, read like the composition facts. It also covers skills that the facts leave out because of a requirement. `level` is the character level from which a skill does it, if not from the start ("At level 90: Also removes 1 buff"). It counts only for a character with that level. Raised numbers, such as more hits at level 95, stay at the first value |
| `conditions` | Each with `kind` (`resource`, `charge_bar`, `hp`, `status`, `form`, `turn`, `position`, `chance`, `text`), its `text`, and `amount` where the text plainly states one. An empty list with `present` means that the text has none of the wordings for a condition that Data Engineering looks for. That is less than a full reading. In doubt the state is `not_calculated` |

- Unknown is a state or null, never 0.
- Skills have their usual keys, `<character>:skill:<n>` and `<class>:<skill>`.
- Strategy sections are community advice and aren't read. `raid_enemies.notes` loses status names and isn't used.
- **First version:** the 19 supported encounters. The seven with special checks are compared with their pages by hand, the other twelve are parsed and marked by state. Further raids may be in the row, and the engine doesn't read them.
- A need is a condition the page states as a goal. What a special inflicts isn't one, so it isn't in the first version. Raids without such a condition, such as Tiamat, get nothing new. The check for protection and the listed raid effects stay as they are.

## Result (engine)

Two additions to `evaluation`, so the contract stays at version 4. `checks` keeps its meaning.

`needs_coverage` is `read`, `partial` if any condition on the page is `not_calculated` or `conflicting`, `none` if the page was read and names no condition, `raid_not_read` if there is no entry for this raid or it is `not_acquired`, or `no_evidence` if the catalog has no such row. Sample teams, which aren't built from an Inventory, always have `no_evidence`. A need whose goal isn't structured is listed with its `clause`. `needs` is the list:

| Field | Meaning |
| --- | --- |
| `key`, `within`, `answers_to`, `clause` | From the evidence |
| `triggers` | Each has `kind` as in the evidence, or `standing` for a condition that is always open. `value` is the HP percentage, `from` and `to` are the ends of an `hp_range`, `phase` is given where known, and `other` has its `text`. Several are separate occasions, never conditions that must hold together. An empty list means that SIERO doesn't know when it comes |
| `combine` | From the evidence |
| `goals` | Each goal with `kind`, `amount` and `unit`, the `status` of a `specific_debuff`, the type of `skill` of a `skill_use`, the `times` of a `one_hit_damage`, and also `listed`, what the abilities that count have together, and `reached` (true, false or null). Both are null if they can't be compared |
| `check` | The index in `checks` of the same requirement, or null. Several needs may link to one check |
| `fit` | See below |
| `with_conditions` | Only for `short` and `only_with_conditions`: whether the goal would be reached if the abilities with conditions counted too. Null if no ability has a condition, or if that can't be said |
| `spare` | True if `fit` stays `enough_listed` without any single one of the abilities, false if it doesn't, null if `fit` is something else or unread parts leave it open. This is what "more than one way" means |
| `answers` | The abilities of the MC and the front row |
| `limits` | What holds for the whole need |

An ability **counts** for a need if its text was understood and names no condition. One with a condition, or one whose text wasn't understood, never counts. It is listed as a further possibility.

Conditions that weren't read mostly belong to an extra part, such as "activates twice when the foe has 5 debuffs". If the composition facts, which decide the ranking, already read a base part without a condition, the ability counts with that part and no more. It then has `counts` true and still `conditions_not_read`, with the wordings that were found in `conditions`. The need is `some_listed` instead of `short` if the unread parts could close the gap.

| `fit` | When |
| --- | --- |
| `enough_listed` | The goals are reached if each ability that counts is used once and works: one of them with `any`, all with `all` and with `not_stated` |
| `short` | Some count, and the goals aren't reached |
| `some_listed` | There are abilities, but it can't be said whether they are enough. This goes before `only_with_conditions` if any of them wasn't understood. Also if `combine` is `not_stated` and only some goals are reached |
| `only_with_conditions` | None counts, and at least one has a known condition |
| `none_listed` | No ability that could help, although abilities can meet this kind of goal. Answers whose statuses the foe is all immune to may still be listed |
| `not_calculated` | No goal is of a kind that SIERO compares with abilities. Those are `hit_count`, `skill_hits`, `debuffs_landed`, `specific_debuff`, `dispel` and `skill_use`. The kinds of the goals say why, such as damage |
| `not_read` | The condition has no structured goal, only its `clause` |

**Immunity.** A status the foe is `immune` to never counts. `amount` is what counts, and the answer names the rest in `immune_statuses`. If nothing is left, the ability has `foe_immune`, doesn't count and stands last. With `varies` and `unknown` the status counts, and the answer has `immunity_not_known`. If phases of one need state different things, that is `varies`.

Each answer has `source`, `amount` with its unit, `cooldown`, `ready_in`, `once`, `linked`, `conditions`, `counts`, `essential`, `also_for`, `immune_statuses` and `limits`.

- `essential` is true if `fit` is `enough_listed` with this ability and not without it, and null if `fit` is something else, the ability doesn't count, or unread parts of the others could be enough.
- Of several abilities of one character with a linked cooldown only the first counts, because they can't be used in the same turn.
- `also_for` has the keys of the other needs of this raid that the ability also answers.
- `cooldown` is the one at the level the copy is evaluated with.
- **Order:** abilities that count, then those with conditions, then those whose text wasn't understood, then those the foe is immune to. Within each, the larger amount, the shorter cooldown with unknown ones last, the MC before the front row, and the place in the team. It is an order for reading and no advice on what to use first.
- `limits` of an answer: `cooldown_not_known`, `delayed_at_start`, `one_use`, `linked_cooldown`, `has_condition`, `conditions_not_read`, `level_assumed`, `unlock_not_confirmed`, `foe_immune`, `immunity_not_known`.
- `limits` of a need: `timing_not_verified` always, `landing_not_verified` for debuffs, `trigger_not_stated`, `combination_not_stated`, `counting_not_stated`, and `other_ways_not_counted`, because normal attacks, charge attacks, summon calls and reserves can help too.

`counting_not_stated` is for `hit_count` and `debuffs_landed`. No saved source says whether "Hit the foe 20 times" includes normal attacks, or whether the same debuff from two characters counts twice. SIERO counts hits of skills and different statuses, which is the careful side. Some statuses count as two debuffs, and those are counted only if the page says so.

The same condition of the same special in several phases is one need with all its triggers, each with its phase.

**Needs and checks can disagree.** A check has one number per raid, from the facts the ranking uses. A need has its own evidence. The interface shows the need in place of the check it links to. A test lists every pair that disagrees, with the reason, for the supported raids.

**Never in the result:** whether an ability is ready at a trigger, how many turns pass between two triggers, a chance of success, or a score.

**Shown to be harmless:** the same requests with and without the evidence give the same teams, order, ranking values and refusals. Only `needs` differs. That is a permanent test.

## Presentation (interface)

- Reasoning gets at most a few short lines, only for needs of this raid that the team can do something about or clearly can't. The rest goes behind "more". It isn't a raid guide.
- A line has the need, when it comes, and who can answer it. The first three answers are the main ones. Cooldowns, requirements and limits follow on demand.
- Example: "At 70% HP: land 5 debuffs before Atum's next action. Your team lists 6, from Noire and Vane. After use they take 6 and 7 turns to come back." Below it, if one is essential: "Without Noire's skill, the rest isn't enough."
- No advice to hold an ability back, because it may be needed elsewhere.
- Words such as "can", "fits" and "lists", never "will", "guarantees" or "ready at 70%". That timing isn't verified is said once per screen.
- `short` and `none_listed` say that SIERO found no fitting ability, not that the raid can't be cleared.
- Damage goals are behind "more". If a raid has only those, the short text says that SIERO doesn't calculate damage.
- With `needs_coverage` `none`: "SIERO knows of no such conditions for this raid." With `raid_not_read` and `no_evidence` nothing new appears, and never "no requirements". Screens name no page or source.

## Where a need and its check differ

The checks count what the ranking's facts read, and the needs count what the evidence reads. With the candidates `22d0c9f7` and `b39f3dfb` 5 of 54 linked needs differ in 77 generated teams (test `real_evidence_changes_no_answer_and_every_difference_to_a_check_has_a_reason`). The reasons are limits of the facts:

- The facts miss dispels in the wording "and remove 1 buff", for 60 characters with no condition on it. So the check can say 2 of 3 where the team has more.
- The facts count debuffs the foe is immune to, such as Petrified on Yggdrasil.
- The facts read one skill wrongly: Societte's `3040241000:skill:1` removes a buff from a foe with Foxflame and doesn't inflict Foxflame.
- The facts count debuffs of three skills that come only with a Fate Episode: `3040525000:skill:3`, `3040528000:skill:1` and `3040571000:skill:2`.

Correcting any of these can change teams, so it is outside this assignment and needs its own approval.
