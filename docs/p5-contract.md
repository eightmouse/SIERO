# P5 recommendation contract

P5.1a uses the [C1 snapshot](inventory.md) integrated at `18f4cfb`. Neutral snapshot resolution (P5.1a), progression assumptions (P5.1b) and headless personal recommendations (P5.1c) are implemented, [accepted](#p51-acceptance) and not yet used by the app. [Evaluation evidence](#p52-evaluation-evidence) (P5.2) is [accepted](#p52-acceptance) too. [P5.3](#p53-equipment-and-progression) is in progress. The remaining policy describes planned work.

## P5.1 acceptance

P5.1 is formally accepted at `8361ce89080e7196e7e650fd30d52fcab90f4e3e`, after Astra's independent review of that commit.

These controls are permanent. A later change has to keep them, or explain and agree why not:

- The core suite with its ignored tests, including the comparisons with an exact search: 360 answers on water, 378 across the seven encounters, and the expansion set.
- [check_p51](../pipeline/tools/check_p51.py) for progression and [check_p51c](../pipeline/tools/check_p51c.py) for personal recommendations.
- The P4.0 to P4.3 replays and [P4.4.1](p441-search.md), against the pinned inputs.
- A p95 of at most 100 ms for mixed Inventories and 250 ms with every SSR item.
- Since 2026-12-26, a p95 of at most 1,000 ms for [a team as the app asks for it](#b-app-path), with every SSR item.

**Met again since 2026-12-26.** The work on Inventory teams of 25 December had broken the time limit without anyone noticing. [What it was and how it is guarded](#b-speed) is recorded with the P5.1 checks. `check_p51c` and `check_p53` follow the rules that changed on purpose that day and pass on the approved catalog and on `f06e2705`.

The search is bounded, and that is accepted as documented: what each stage leaves out is under [What a refusal guarantees](#what-a-refusal-guarantees), and what never reaches the ranking under [Bounds](#bounds). `SearchLimited` says nothing about the Inventory, and a found team isn't proven to be the best one.

## P5.1a runtime boundary

Load [RuntimeCatalog](../crates/siero-core/src/composition/runtime.rs) once from the engine's game connection. Pass a successful `Store::snapshot()` by reference to `RuntimeCatalog::resolve`. A storage error must propagate to the caller. An empty snapshot is a successful read with no registered assets.

`Resolution` carries the pack build stamp, session-scoped Inventory revision and candidates in kind and UID order. Preserve the original signed 64-bit UID and copy revision. The physical key is the pair of kind and UID. Recheck the catalog ID and maximum independently. Each observation is absent, unverified or confirmed according to its value and field mark. Row source alone never confirms progression.

- `PendingRules` supplies a checked 32-bit UID for subsequent mechanical resolution. It grants no eligibility, numeric value or unlock. This applies even to a fully populated copy.
- `Withheld` lists identity, catalog, conflict and unsupported-state reasons. Confirmed transcendence that is begun but not finished, with a known stage or not, and confirmed SP are withheld. The observation keeps the stage. For characters and summons the assumption policy then uses [the state before it](#b-transcended-copies). C1 has no selectable weapon configurations. Preserve distinct catalog slot numbers as unresolved without assuming any slot is active. A missing option record does not establish mechanical support.

`transcendence_unresolved` marks a copy confirmed at 5 stars on an item with catalog maximum 6 whose transcendence is absent or unverified. It is an open question for P5.1b, not a reason to withhold and not "not transcended". It can accompany either outcome.

Colliding rows are all withheld and ordered by their content, so the result never depends on the order of the input.

P5.1b consumes this result with its own versioned rules and assumption policy. Keep projected values separate from observations. Bind downstream results to the Inventory revision, request, pack and policy identities. The build stamp alone cannot verify a pack digest. Only the existing confirmed path accepts complete P4 profiles.

### Reproduce the core checks

Use the approved development catalog for C1 and the separate [pinned pack and profiles](p44-qualification.md) for P4. Check their SHA-256 digests before running. The approved catalog is `771870c8f9011e6c5c1e4350656eeb866fdea46f884e15ca8514fb0d1ae42c2e`. Checkpoints A to K were qualified on the one before it, `e1d099171d630404831bc6e71da25e32bcef434b18bcc51d48f409408547098d`.

```powershell
$env:SIERO_PACK = (Resolve-Path pipeline/out/game.sqlite).Path
$env:SIERO_P4_DIR = (Resolve-Path pipeline/out/p44-rc).Path
cargo test --locked --offline -p siero-core --lib -- --include-ignored --nocapture
```

The catalog check registered 4,349 identities in memory. Of these, 270 weapons had unresolved selectable slots. These counts measure representation, not recommendation coverage. The separate pinned control exercises seven encounters and three strategies through the existing confirmed preview in Rust. Neither check launches the app.

## P5.1b progression assumptions

Load [Rules](../crates/siero-core/src/composition/assumptions.rs) once from the game pack and pass it a `Resolution`. A resolution made against another pack stamp is refused. `Assets` carries the policy version (`POLICY`, now `p17-1`), Inventory revision, pack stamp, facts version, and every candidate with its original observations. Raise the policy version whenever the same snapshot and pack could resolve differently.

Each copy has one state:

| State | Meaning |
| --- | --- |
| `Withheld` | P5.1a withheld it. The candidate has the reasons |
| `Unsupported` | SIERO has no mechanics for the item, or for a transcended weapon, whatever else is known |
| `Contradictory` | Confirmed values that can't belong to one copy |
| `Resolved` | `current` is a profile or a list of gaps. `potential` is the highest supported state, present only when `current` isn't already that |

`current` is what the player has, as far as SIERO knows. `potential` is what the copy could become. Never present the second as owned. Every progression value in a profile states its basis:

- `Confirmed` by the player.
- `Assumed`, with an old unconfirmed value beside it if there is one.
- `Upgrade { from }`, a confirmed lower value that the potential raises. It never appears in `current`.

### Rules

- **Nothing recorded:** assume the highest supported state. That is the catalog maximum up to 5 stars, the level cap where a reviewed rule states it (weapons 100, 150 and 200 at 3, 4 and 5 stars, characters 80 and 100 at 4 and 5), and a reviewed weapon skill level available at the resolved uncap and with the evaluated configuration. The default does not establish the game cap or write a value to Inventory.
- **Confirmed lower:** it stays. If no reviewed value exists for that state, `current` lists the gap and only `potential` has numbers.
- **Unconfirmed:** a value that differs from the assumption is a gap, neither used nor replaced. One that equals it is still `Assumed`. An old item level known to be impossible at a confirmed uncap can be ignored. An unconfirmed weapon skill level must agree with the allowed default to count.
- **Transcendence:** a transcended character or summon counts at 5 stars, marked as [less than the player has](#b-transcended-copies). A transcended weapon is unusable, except a [Dark Opus](#b-dark-opus). Unknown is reported as `TranscendenceUnknown`. If an unconfirmed stage or a level above the 5-star cap suggests it, there is no current profile and no potential, because 5 stars could be a step down.
- **Characters:** abilities follow the level and are base effects only. An ability counts when its text states an unlock level below 100 and no other condition. No source says whether level 100 abilities also need a Fate Episode, so they are `UnlockNotProven`. The confirmed P4 path accepts those once the player confirms level 100.
- **Weapons:** a lower skill level works only for a single documented ATK skill with an exact point at that level. No interpolation.
- **Weapons below their highest uncap:** with a pack of version 9, a weapon at 3 or 4 stars counts with its ATK, HP and skills there, at level 100 or 150 and skill level 10 or 15. A skill that unlocks later is left out. This needs every skill the weapon has by then to be read, and published ATK. Another level or skill level is a gap, and so are 0 to 2 stars. The ten Grand weapons with their own reviewed values, and weapons with stated skills, still count at the highest uncap only.
- **Summons below their highest uncap:** with a pack that has `summon_auras`, a summon at 3 or 4 stars counts with its ATK, HP and auras there. Without a main aura on record at that uncap it is a gap. A missing sub aura is reported as not listed. The auras of the highest uncap never stand in for either. 0 to 2 stars are a gap, because the values of level 1 don't say what such a copy has. The twelve summons with [reviewed stages](#b-summons) keep those.
- **Summons:** no source states the level of the pack's ATK, so profiles carry `LevelNotStated` and a recorded level is a gap. `AuraText` separates no text, unread text and read text. "Read" doesn't mean every clause was read, and only [plainly stated effects](#summon-effects) are credited.
- **Classes:** the Inventory records neither classes nor their unlocks. `Rules::job` accepts a package only from unlocks the caller confirms.
- **Selectable weapon skills:** such weapons stay withheld. `Rules::choices` lists what the catalog offers, with unlock levels and names, and says nothing about what a copy has.

The result can't be read as a confirmed P4 request, and nothing here writes to the Inventory.

### Coverage

One copy of each of the 4,349 registrable items, nothing recorded, on the development pack:

| | SSR | Resolved | Not resolved |
| --- | ---: | ---: | --- |
| Characters | 685 | 684 | 1 without an element |
| Weapons | 2,041 | 454 | 960 in series without reviewed rules, 357 with skills the engine can't read, 270 with selectable skills. Weapons with several reasons count once, in this order, after selectable skills |
| Summons | 321 | 307 | 14 whose only values are for a finished transcendence |

The other 1,302 are R and SR, which the engine doesn't evaluate. "Resolved" means usable values, not complete mechanics:

- Of the 684 characters, 144 have no tool the engine reads. The rest have 854 abilities, of which 844 count at the assumed level, 9 have an unproven unlock and 1 has an unresolved form.
- Of the 307 summons, 45 have a main aura without a readable number. Of the 342 effects the pack reads from main and sub auras, 222 are credited and 120 withheld.
- A pack of version 8, like the approved one, has no weapon or summon values below the highest uncap. With version 9, 255 weapons count at 3 stars and 33 at 4. That is every weapon usable at a higher uncap except 14 at 3 stars.

### Evidence needed for more

Data Engineering owns these. None blocks P5.1c.

1. What `atk1` to `atk5` and `aura1` to `aura5` mean, and the level cap at each stage. This opens lower uncaps for weapons and summons ([assessment](progression-evidence.md)).
2. Whether the seven level 100 abilities need a Fate Episode.
3. Reviewed values for finished transcendence, for 5-star weapons and summons that can go further, and the level at which each star of the Omega and elemental Primal summons ends. [Those twelve](#b-summons) work at 3 to 5 stars once their stars and level are recorded.

Selected weapon skills and class unlocks are not recorded anywhere. That is a later Inventory decision.

### Reproduce the comparison

[check_p51](../pipeline/tools/check_p51.py) puts every SSR item through several states and compares each profile with the Python rules of the confirmed path. `$root` is the evidence folder from [P4.4](p44-qualification.md). It only reads the pack, so the development pack is fine here.

```powershell
cargo build --locked --release -p siero-core --example resolve
python -B -m pipeline.tools.check_p51 target/release/examples/resolve.exe "$root/d21-final" pipeline/out/game.sqlite
```

At this checkpoint 19,160 copies gave 10,846 profiles on each of the development and pinned packs, and none held anything the oracle refuses. SIERO is stricter in two places: the level 100 abilities, and 157 weapon states with documented lower skill levels in series the engine doesn't support. Loading the rules took about 0.3 s, once. Reading and resolving 4,349 copies took 9.2 ms at the median and 9.9 ms at p95.

**Repeated on 2026-12-26 for the corrected engine.** The check had not run since that checkpoint and failed on all three packs, because the engine has learned two states since that the Python rules don't know. Neither was a wrong value. The check now compares each with a source of its own instead of accepting it:

| New state | Copies or profiles | Compared with |
| --- | --- | --- |
| The ten Grand weapons at skill levels 1 and 10, [accepted](#c-weapon-progression) with P5.3 C | 20 on every pack | ATK and every effect in the reviewed D2.2 evidence, pinned by digest |
| Weapons and summons at 3 to 5 stars below their highest, `2e8baac` and `660e625` | 394 and 171 with `f06e2705`, none on the other packs | ATK, every skill and every counted aura effect the pack has for those stars |

- All 19,160 copies pass on the approved catalog, `f06e2705` and the pinned P4 pack. Nothing else in the check changed.
- A weapon must have exactly the values the pack lists. Only a skill for another element than the weapon's may be missing.
- Six controls each change one value in a copy of the pack: weapon ATK, a skill value, an HP cut, a sub aura, summon ATK and a Grand weapon's ATK. The check fails on all six.

## P5.1c personal recommendations

[`personal::recommend`](../crates/siero-core/src/composition/personal.rs) takes the loaded `Rules`, a snapshot and a `Request`. It resolves the snapshot, keeps the usable copies that [can help the encounter's element](#b-any-element) and runs the shared search on them. Nothing else can enter: the search gets no catalog weapons or summons, no sample collection and no recorded teams. The confirmed P4 path is separate and unchanged.

The Inventory doesn't record everything, so the request states the rest. Nothing missing is assumed:

| Input | Rule |
| --- | --- |
| Encounter and strategy | One of the 19 [supported encounters](#b-encounters). Auto, Charge or Normal |
| Class packages and unlocks | Up to four. Each skill has to be in `unlocked`. Refused packages are listed with the reason |
| Sub aura slots | Used only if stated as open. Closed or unfilled slots stay empty |
| Support | One summon the player can borrow, at an uncap with reviewed values: 0, 3, 4 or 5 stars for the [twelve by stage](#b-summons), the highest one for the rest. It is never matched against owned copies |
| Progression | `Current` uses what the player has. `Obtainable` uses the highest supported state of each owned copy |
| Required weapons | Optional physical copies the grid must contain |
| Weapon skills | `weapon_skills`: the chosen skills of [Atma and Ultima weapons](#c-weapon-progression), [Dark Opus](#b-dark-opus) and [Draconic](#b-draconic) weapons by copy, as slot and catalog key. What isn't stated is [assumed](#b-assumed-skills) |

### Characters

The search compares a character's stage with the one in the facts. The personal path gives it facts made for this player: only owned characters, at their resolved uncap, with only the abilities the profile grants. The comparison itself is unchanged, so no other ability can return. This is how the 15 SSR characters that can transcend are used at 5 stars. The seven unproven level 100 abilities stay out here, also at a confirmed level 100.

### Reserves

Reserves are chosen after the front line, so they never keep anyone out of it. The search compares up to three characters with a reserve passive, plus open places. Open places go to whoever the front leaves over, fewest abilities first. Any front line therefore has legal reserves when the player owns five characters with different names. The pack has at most two reserve passives per element, so none is left out today.

### Main summons

A main summon needs an ATK aura or a boost to weapon skills that reaches the team's element. Its own element doesn't matter: Beelzebub and Versusia boost all Elemental ATK. In the 778 recorded teams, 202 have a main summon of another element.

ATK percentages of different kinds aren't comparable. Baal's 70% Elemental ATK says nothing about Marduk's 50% Normal ATK, and a grid without ATK skills works only with the second. So no main summon is shortlisted by percentage. One is dropped only if another has the same boosts to weapon skills and at least as much of everything else. That leaves 9 to 14 per element in the pack.

The evaluator then judges each of them with every compared grid. The search keeps the strongest for each thing they make possible (an ATK boost, double attack), two in total. Each main summon has its own stat subs and aura candidates, so a summon that doesn't lead can still sit in a sub slot.

### Summon effects

The pack reads numbers out of aura texts and can lose what limits them. "Skill damage cap" becomes a general cap, "Cinderella girls' ATK" becomes everyone's, and "for each weapon group" disappears. [aura.rs](../crates/siero-core/src/composition/aura.rs) credits an effect only if one complete clause states the same number, kind and recipients with nothing attached. Anything in brackets, after a heading ending in a colon, or followed by a bracket doesn't qualify. Neither does a clause that doesn't say who gets the boost, or which kind of ATK it raises.

Everything else goes to `withheld`. It gets no credit and doesn't influence the ranking, and other effects of the same summon still count. Withheld doesn't mean wrong. "50% boost to Wind and Light ATK" may well be a plain boost, but the text doesn't name the kind. P5.3 owns normalization and stacking. The desktop sample and older controls still use the unfiltered numbers.

Verified sub auras count only where the search uses them: HP, damage cap, boosts to normal and Omega weapon skills, and damage against the weaker element. The strongest of each counts.

### Result

- `Identity` holds the Inventory revision, a fingerprint of the copies, the policy, pack stamp, facts version and request. Compare it with `personal::identity` to see whether a result is out of date. The fingerprint covers a restored backup that repeats a revision.
- Every registered copy has an outcome: selected, not chosen, not shortlisted, spare summon, other element, no current profile, or unusable. Its state carries the evidence.
- A selected copy is `Confirmed`, `Assumed`, `Upgrade` or `Unresolved`. `Upgrade` means a confirmed value would have to rise. It doesn't say the team needs that. `Unresolved` means the current state is unknown, which is no evidence for an upgrade.
- A character that can transcend is `Confirmed` only if the player confirmed that it isn't transcended. Otherwise it still counts at 5 stars, as `Assumed`, and the result names it.
- Between copies with the same values, one is preferred if it certainly needs no more stars, levels and skill levels than the other. These three aren't weighed against each other. An unknown value stays a range. Copies that can't be compared fall back to standing, then UID. Required copies stay, and the choice never changes the team's values.
- `pruned` says separately whether reserves, equipment or front lines were left out.
- A `Refusal` has a specific reason and the same outcomes. Nothing is filled in. `NoTeam` means that none of the evaluated class packages works with anything the player owns, under the supported rules. `SearchLimited` means the search left out something that might have worked, so it shows nothing about the Inventory.

### Recovery

The grid search keeps three hands and favors ATK. That can drop the only weapon that makes a route possible, for example Shade and Suffering, whose double attack comes from the number of staves. Two rules cover this:

- With nine locked weapons there is one grid per main hand, so every hand is compared, up to the existing limit of 4,096 equipment sets per class.
- If no team is found, the search checks whether any three characters could work with what the player's weapons, main summons and reserve passives can offer. If not, the answer is `NoTeam`. If so, it searches once more. This time characters without a skill that the engine reads can take a place too, and the result names them. If grids were left out, it compares four per kind of hand: with a charge attack skill, with double attack, with both and with neither.

Double attack is read from `engine::evaluate`, so conditions, weapon counts, caps and boost thresholds follow the same rules as the final result. There is no separate list of effects to keep up to date. With open slots the check counts more than any real grid can have:

- The main hand and the required weapons count in full, with what they take away. Every kind of main hand is tried.
- All other weapons count at once, but only with what they give. Nobody has to equip them, so what they take away can't rule a team out. A place can also stay open, so no weapon is needed only to fill the grid.

It can therefore call for a needless second search or `SearchLimited`, but it can't rule out a grid that works. This relies on penalties being fixed amounts of max HP or double attack that no aura changes. `supported_penalties_are_fixed_amounts` checks that for every SSR weapon in the pack.

Recovery adds one weapon for double attack, or a set of weapons if only several together provide it, for example to make up for a required Haunt weapon. It fills the remaining slots by ATK and leaves out weapons that would undo the route. If that isn't enough, it picks by double attack until the grid fits. Main hands with different penalties are tried separately. It looks for a set beside each main hand and can still miss one. The answer is then `SearchLimited`.

### What a refusal guarantees

If the second search finds nothing either, the answer is `SearchLimited` if any stage left out something relevant, and `NoTeam` otherwise. Comparing everything in one stage isn't enough.

| Stage | What is left out | Effect on a refusal |
| --- | --- | --- |
| Characters | First search: those without a readable skill. Second: all but three of those, because they differ only by name | None |
| Front lines | Those after 2,000,000 comparisons | `SearchLimited` |
| Reserves | Passives after the third | `SearchLimited` if a passive changes what a grid makes possible. Otherwise it only affects ranking |
| Main hands and grids | All but three hands, and most grids | `SearchLimited`, unless the check above rules out every team |
| Main summons | Covered ones, and all but two per grid | `SearchLimited` if something they make possible is lost. Otherwise only ranking |
| Sub summons | All but four by ATK and up to six by aura | `SearchLimited` if a boost to weapon skills is lost that makes something possible, which needs closed aura slots. Otherwise only ranking |

The minimum counts, class packages, required copies and the borrowed summon are part of the question. They have their own reasons.

### Bounds

- Two main summons per grid, four stat subs by ATK, up to six aura candidates and three reserve passives reach the ranking. One copy of each summon is used. Another choice could be better, and results say so.
- Three characters with different names, a main weapon and a main summon are the minimum. [Everything else can stay open](#b-open-places).
- Characters use base abilities only. Reviewed enhancements and interactions remain on the confirmed path.

### Reproduce the checks

```powershell
cargo build --locked --release -p siero-core --example resolve --example recommend
python -B -m pipeline.tools.check_p51c target/release/examples $root pipeline/out/game.sqlite
```

[check_p51c](../pipeline/tools/check_p51c.py) runs 105 cases over the seven encounters: everything owned, half, mixed progression, and too little. It checks ownership, stages, abilities and class weapons again from the pack and the D2.1 evidence. At this checkpoint 83 gave a legal team and 22 a refusal. The answers were the same in a second process with the recorded teams removed.

It also compares all 222 credited summon effects with the clauses D2.3 separated using its own parser. D2.3 read 163 the same way. It left 59 open, such as those naming two elements, and those are complete clauses in its text too. None had a condition.

With every SSR item owned (5,088 copies) and two classes, p95 was 55 to 99 ms per encounter, from snapshot to team. The build before main summons were judged per grid measured 52 to 71 ms in turn on the same machine. With nine locked weapons on top, p95 was 25 to 64 ms. Searches that fail took at most 49 ms. The ceiling for expanded Inventories is 250 ms. Mixed Inventories had a p95 of 49 ms, with a ceiling of 100 ms.

<a id="b-speed"></a>
**Speed, corrected on 2026-12-26.** Measured from 14:16 to 14:33 with nothing else running, one process at a time, release build, Intel i5-11400H with 12 threads. The workload is that of `check_p51c`. p95 in ms:

| Inventory | `238f13b`, approved | `238f13b`, `efaa9e52` | Now, approved | Now, `f06e2705` | Limit |
| --- | --- | --- | --- | --- | --- |
| Every SSR item | 4,695 | 6,746 | 164 and 174 | 209 and 175 | 250 |
| Half | 1,266 | 1,276 | 57 and 52 | 68 and 58 | |
| Mixed | 1,302 | 1,374 | 56 and 56 | 71 and 61 | 100 |

`238f13b` had one run per case. The rest had three, and the whole set was run twice.

With class and support summon picked by SIERO, as the app does, over seven encounters and three strategies with three runs each:

| SSR items owned | Approved: median, p95, worst | `f06e2705`: median, p95, worst |
| --- | --- | --- |
| 8% | 89, 143, 247 | 86, 154, 256 |
| 25% | 158, 181, 197 | 166, 196, 210 |
| 60% | 294, 390, 440 | 326, 445, 560 |
| All | 587, 894, 1,488 | 662, 926, 1,645 |

- `238f13b` had a median of 9.2 s and a worst of 16 s there, with every SSR item on Automatic.
- **Exception:** Celeste on Charge Attack with every SSR item takes 235 to 295 ms, and 1.5 to 1.6 s with class and support picked. Very many front lines are equal in everything but ATK there. A p95 leaves this one case of 21 out, so it has to be named.
- Figures from four processes side by side, such as 9.1 s and 2.5 s for `238f13b`, showed the problem first. They say nothing about one request and don't count here.
- **Cause.** One answer needs about 30 whole searches, because P5.3 and P5.4 added searches per kind of main aura, for the element alone and without each equip limit. Each compared about 13,000 grids and read the text conditions of every weapon skill again for each. Trying single weapons took about 70% of the time and comparing front lines 25%. Comparing single pieces for the reasoning, which I suspected first, took 2%.
- **Correction.** Conditions are read once per weapon and fight. A grid with one open place is added up once, and most weapons for it are ruled out from that. The explanation is written only for the team that is shown. Independent searches share up to four threads per class. No candidate, comparison or bound was removed.
- **Same answers.** 126 requests on the approved catalog and on `f06e2705`, and 56 more on the approved one of which half let SIERO pick class and support, are equal to those of `967c3c5` in every field, the number of evaluated teams included.
- **Guard.** `check_p51c` fails when a limit is exceeded. It has to run on a quiet computer before each milestone, and its times belong in the milestone's record.

What one answer with every SSR item spends, on one thread each, in ms: reading and resolving 14, preparing 1, building grids 54 to 93, front lines 45 to 60, trying weapons 180 to 200, a last round with everything 18, comparing pieces and characters for the reasoning 12, the explanation 1.

<a id="b-app-path"></a>
**Requirement for a team as the app asks for it, approved on 2026-12-26.** With every SSR item, p95 is at most 1,000 ms over the seven encounters and three strategies, with class, support summon and team picked by SIERO. The other two limits stay as they are.

| Result of `check_p51c`, 14:47 to 14:51 | Median | p95 | Slowest | Celeste, Charge Attack |
| --- | --- | --- | --- | --- |
| Approved catalog | 621 ms | 924 ms | 1,529 ms | 1,500, 1,515 and 1,529 ms |
| `f06e2705` | 685 ms | 942 ms | 1,598 ms | 1,564, 1,581 and 1,598 ms |

A run five minutes earlier gave a p95 of 935 and 957 ms, and 1,541 and 1,615 ms at most.

- **Celeste on Charge Attack** is accepted for now at 1.5 to 1.6 s, and it counts like every other case. Its three answers are the slowest of 63 and p95 is the fourth slowest, so p95 is in effect the slowest answer of all other cases. The check therefore prints this case and fails when its median exceeds 1,800 ms. That number is my guard, about a tenth above the slowest answer so far, and no requirement.
- **Only teams count.** Every one of these answers has to be a complete team for the encounter and strategy that was asked for, with class and support summon picked and only items that can be used. Otherwise the check stops before it looks at any time. As controls, the same 21 requests without weapons are all refused, in at most 39 ms, and none of them would count. Neither would an answer for another encounter or strategy. A repetition with this rule gave a p95 of 883 ms on the approved catalog and 922 ms on `f06e2705`, with Celeste at 1,504 and 1,512 ms at the median.
- **On the integrated branch,** 26 December, 16:30 to 16:41: p95 834 ms on the approved catalog and 876 ms on `f06e2705`, Celeste at 1,464 and 1,483 ms at the median.
- **It depends on the computer's state.** Earlier that afternoon the same build failed three of four runs, with a p95 of 1,086 to 1,244 ms and Celeste at 1.9 to 2.1 s. The build qualified before was just as slow then. Chrome was open, which is the likely cause and not a proven one. So the limit holds on a rested computer without other programs, and a busy one can exceed it. Such a run is repeated with everything closed, 3 minutes of rest before each catalog, and the previously qualified build as control. Failed runs are reported too.
- **Samples:** 7 encounters × 3 strategies × 3 runs, 63 answers per catalog. The runs of one case follow each other.
- **Inventory:** every SSR character once, every SSR weapon and summon once or twice, drawn with a fixed seed per encounter. No progression, class, skill or support summon is stated.
- **Timed:** from the Inventory snapshot to the finished reply, in a release build. Starting the process, loading the catalog and drawing the screen aren't included.
- **Warm-up:** none, and no run is discarded. The catalog is loaded once before the first case. Nothing is kept between requests.
- **Conditions:** one request at a time on the reference computer, an Intel i5-11400H with 6 cores and 12 threads and Windows 11, with no other SIERO, build, encoder or test running. One request uses several threads itself.
- **Purpose:** it guards against getting slower. It isn't a reason to optimize now, and never one to compare fewer teams or mechanics. SIERO supports more raids than these seven, so the coverage has to be looked at again as encounters and mechanics are added.

**A required copy is never offered for exchange.** An independent review found that `238f13b` did: with nine required weapons on Leviathan Mare Omega it offered free dagger #11 for required spear #1. Its original request is now `the_reviewed_required_spears_are_never_offered_for_exchange`. The copied request lists seven spears by mistake. With seven there is no weapon #11 and no team, while with eight `238f13b` gives the recorded numbers exactly: 11,758,503 and 12,119,881 ATK, 201% and 215% HP. The numbers are the same now, but the dagger stands under `if_not_required`.

<a id="changed-expectations"></a>
**Expectations changed on 2026-12-26.** Both checks were written before the rules of 25 December. Each change below follows a rule that already had its own section and tests. Everything else they assert is as it was: ownership, one use per copy, the character's element, abilities per stage, class weapons, evidence and the forecast's arithmetic.

| Expected before | Rule that changed | Why the new expectation is right |
| --- | --- | --- |
| Every item has the raid's element | [Equipment of another element](#equipment-of-another-element), `e3dcce4` | My instruction was to judge eligibility and effects separately. Characters still need the element |
| Exactly 5 characters, 10 weapons and 8 summons | [Open places](#open-places), `56dfe37`, in `main` | An incomplete Inventory may leave places open. The check now demands that the result names each one, and with enough items only sub aura slots may be open |
| No transcended copy is used | [Transcended copies](#transcended-copies), in `main`, and [Dark Opus](#dark-opus-below-transcendence), `71a5dc0` | It counts as it was at 5 stars. The check demands exactly 5, the limit that says so, and a standing of `lowered`, or `assumed` for a Dark Opus |
| A weapon or summon below its highest stars is never used | `2e8baac` and `660e625` | It counts at 3 or 4 stars with the values of those stars. The check demands the registered stars, and that the catalog has values for them |
| Equipment ATK and HP add up the highest values | The same two | They add up the values at the stars used. The check reads those from the catalog itself. All 28 teams of `check_p53` add up |
| Amplified damage is `unsupported` | [Seraphic weapons and amplified damage](#seraphic-weapons-and-amplified-damage), `9ef0d78` | It has counted in the ranking since then. The check demands `active` and the exact 25% |
| A sword whose skills nobody stated is never used | [Skills nobody stated](#skills-nobody-stated), `049a24c` | I decided that an owned weapon isn't excluded only because of that, and accepted the behavior. At most one sword still holds |

Tests compare answers with an exact search on small Inventories with eight or nine locked weapons. The exact search tries every hand, grid, character and owned main summon:

- On water, all 360 answers agree: 99 teams and 261 refusals.
- Across the seven encounters and three strategies, all 378 agree: 252 teams and 126 refusals. Adding main hands never lost a team or lowered its rank.
- A third set starts with little, often without any ATK skill or with characters that have no readable skill. It then adds summons, characters, weapons, or all three. It gave 632 teams and 2,212 refusals. The exact search confirmed every refusal. Additions led to a team where there was none in 162 cases, and never lost one or lowered its rank.

These are targeted checks of legality and evidence. The 72 Inventory scenarios and 120 search comparisons under Qualification have not been run, and nothing here measures how good a team is.

## Teams from the registered Inventory

The app connects to the accepted P5.1c path through two commands. Search, ranking and policy are unchanged. [automatic.rs](../crates/siero-core/src/composition/personal/automatic.rs) picks the class, its skills and the support summon, and [reply.rs](../crates/siero-core/src/composition/personal/reply.rs) is what the app receives.

| Command | Answer |
| --- | --- |
| `team_choices` | Every class, class skill, support summon and selectable weapon skill a player can state. It says nothing about the account. `counts` marks the class skills the evaluation reads. The others never change a team |
| `inventory_team` | A team or a refusal for a `Wish`, and beside it what only holds for this Inventory |

`build_team` answers from the sample collection. It works in private review builds, the pinned P4 data and development, and refuses in the standard SIERO.

### What the player states

The ordinary request is a raid, a strategy and `available: {}`. Nothing has to be set up first.

- `available.classes` and `available.skills` each hold `unlocked` and `locked`, by class ID and by skill key. Everything in neither list is unknown. Locked ones are never used. Unknown ones are considered like unlocked ones, and the reply says that nobody confirmed them. On an equal result the option with fewer unconfirmed unlocks wins.
- An unlocked class includes its own fixed skill, because it can't be used without it. A skill that only locked classes bring counts as locked, unless it was stated as unlocked. A skill that can be equipped on several classes isn't ruled out by a locked class.
- `package` in the reply names the class and the equipped skills of the team, each `confirmed` or `not_confirmed`. The second is something to check or unlock, never shown as available. `same_classes` says the same about each class, and nothing about its skills.
- `support` is the summon to borrow in the game, at the highest uncap with values. A friend's copy at a lower uncap can give less than shown. `other_supports` names up to five more that work with the same class and skills, the best one first. The rest of the team can change with them, so one of them needs its own request. All have the origin `borrowed`: none is owned, and nothing says that a friend offers it.
- The game doesn't let players set some summons as support. [lending.rs](../crates/siero-core/src/composition/lending.rs) lists nine SSR ones whose gbf.wiki page says so, read on 2026-12-25. They are never borrowed, aren't in `team_choices`, and a request for one is refused with `support_not_allowed`. Owned ones can be main, sub or aura summons as before.
- `lending` on `support` and on each summon in `team_choices` is `checked` or `not_checked`. Checked means that the summon's page states no restriction or that a recorded team borrowed it. SIERO only picks checked ones by itself: 38 of the 162 it could evaluate. The other 124 are used only if the player asks for one, and must not be shown as certain to be allowed.
- `available.supports` limits the summons to a list, checked or not. The app doesn't send it.
- `sub_aura_slots` can be left out. The slots then count as closed, and `sub_aura_slots_stated` is false.
- A class, its skills and the support can be fixed for one request. A chosen skill that is locked is refused.

Skills of Atma, Ultima, Dark Opus and Draconic weapons are stated per copy, together with the item ID. A restored backup can give a UID to another item. A statement that no longer matches is left out and listed in `ignored_weapon_skills`.

<a id="b-open-places"></a>
### Open places

A player without ten usable weapons or five usable summons still gets a team. Nothing is made up to fill it.

- The main weapon, the main summon and the front line are always filled. Other weapons, the four stat summons and the two reserves can stay open. Lists in the result are then shorter, with the filled places first.
- In the search an open weapon place is a weapon without ATK, HP or skills. The ranking is unchanged. A place therefore also stays open when every weapon that is left would take away more than it gives, and a weapon's downside is never hidden to fill the grid. Required weapons always count in full.
- `personal.open_places` lists them by kind, with `count` and `why`. `nothing_left` means that every usable copy is in the team, or an [equip limit](#b-equip-limits) keeps it out. `none_helps` means that other usable ones are left, but none that was compared can join and improves it.
- Copies that could go there and that SIERO can't use as they are count in three groups. For characters and weapons those are the ones of the team's element, and Atma, Ultima and Celestial weapons of any. For summons it is every one: `to_settle` (the player can state or correct what is missing), `not_supported` (SIERO can't evaluate the item or its state yet) and `spare` (further copies of a summon, because the search takes one of each). The player can still equip all of them. `copies` has the reason for each. `equip_limit` counts usable weapons that a weapon of the team keeps out. No copy is in two groups.
- In `selections.summons`, 2 to 5 are always ordinary sub places and 6 to 7 sub aura slots. A sub aura slot is only filled when no ordinary sub place is open.
- What the player adds to an open place doesn't reduce anything the result counts for the other pieces. A weapon that SIERO can't evaluate can still take something away itself, and nothing says so.
- Empty sub aura slots are an entry of their own, with the kind `sub_aura`, if the player stated them as open. `not_supported` then also counts usable summons that are left over with a sub aura that SIERO can't evaluate, such as Belial's supplemental damage. Closed slots and slots nobody stated aren't open places. The notice `sub_aura_slots_empty` counts all of them.
- A sub aura slot is only filled by a summon with a sub aura that SIERO can count, because the slot gives nothing else. ATK and HP of a summon there don't count.
- `too_few` is left for no usable weapon, no usable summon, or fewer than three characters with different names.

<a id="b-equip-limits"></a>
### Equip limits

A party takes one weapon of each of these, in any slot. Source: gbf.wiki, Weapons, "Series-Based Restriction", read on 2026-12-24. The 778 recorded teams agree.

| One per party | Series |
| --- | --- |
| Each on its own | Ultima (with Atma), Celestial, Destroyer (Doombringer), Bahamut, Hollowsky |
| Together | Dark Opus and Draconic |
| Together | Draconic Provenance and Draconic |

- A Dark Opus and a Draconic Provenance go together. Seraphic weapons have no limit.
- The rule is about legal teams, not ownership or worth. Further copies stay in the Inventory as `not_chosen` or `not_shortlisted`, and the search compares which one to take.
- Each of these copies has `equip_limit`: a list of the weapons in the team that keep it out, with the `rule` as a code and their `uid`. Every weapon is listed once. Where two rules apply, it is `opus_draconic`. The field is missing if no limit applies, and it doesn't say that the copy would have helped.
- The codes are `EquipRule` in the contract file: `ultima`, `celestial`, `destroyer`, `bahamut`, `hollowsky`, `opus_draconic` and `provenance_draconic`.
- Two required weapons that exclude each other are refused with `required_weapon`, naming the second.
- Beelzebub and The Supreme Conqueror exclude each other as summons. The catalog gives them the same ATK and auras, so the search takes only Beelzebub if the player has both. It takes every other summon once, which covers those limited to one copy.
- Of these series, SIERO can use the Atma and Ultima weapons, [Celestial weapons](#b-celestial) and [Doombringer weapons](#b-doombringer) at 5 stars, [Draconic weapons](#b-draconic) and [Dark Opus](#b-dark-opus) with a pack of version 9. The rule comes before the others are admitted.

<a id="b-encounters"></a>
### Supported encounters

| Encounters | What the search aims for |
| --- | --- |
| Atum and the six Omega III raids at Impossible | The raid's own check, such as a number of hits in one turn, then the general ranking |
| Omega at Impossible: Tiamat, Colossus, Leviathan, Yggdrasil, Luminiera, Celeste | The general ranking |
| Omega II at Impossible: Shiva, Europa, Godsworn Alexiel, Grimnir, Metatron, Avatar | The general ranking. Where normal attacks can hit all allies (Godsworn Alexiel, Grimnir, Avatar), the front line needs protection or healing |

- The owner approved the twelve Omega and Omega II raids on 2026-12-25. The saved page of each was read. None asks for a certain action in one turn, so there is no check to meet, and two raids against the same element can get the same team.
- Each of them lists what matters in the fight and isn't evaluated, as `other_raid_effect` in the checks: Avatar's 99,999,999 damage to all allies at 10% HP, Tiamat's debuffs at 75% HP, or the second target of Colossus. A team is no promise to survive these.
- The list is `REVIEWED` in [desktop.rs](../crates/siero-core/src/composition/desktop.rs). If a later catalog names a check for one of these raids, it is no longer supported until someone reviews it again. A raid that only has an element stays unsupported.
- The pinned P4 test inventories were made for the first seven, so the app offers only those seven with them.

<a id="b-any-element"></a>
### Equipment of another element

Whether a piece can join and what it does there are two questions.

| Piece | Can join | What counts |
| --- | --- | --- |
| Character | Only of the team's element | |
| Main weapon | Only of the team's element, because it gives the main character theirs | |
| Other weapons | Of the team's element. Atma, Ultima and Celestial weapons of any | ATK and HP, and every skill by its own conditions: specialty, chosen skills, main weapon, equipped types |
| Main summon | Any with an aura that reaches the team | The parts of the aura that name the team's element or all |
| Sub summons and sub auras | Any | ATK and HP in ordinary sub places, and the parts of the sub aura that name the team's element or all |
| Friend's summon | Only of the team's element, as before | |

- **Why these three weapon series:** no text of their skills, selectable ones included, names an element. A test checks that against the catalog. In the recorded teams 731 of 8,911 weapons have another element: 390 are Celestial and 31 Atma or Ultima.
- **Why no others yet:** the pack leaves the element out of many effects whose text names one, such as "Boost to Dark allies' skill DMG cap". Without a review they would count for the wrong team. World (219 uses) and Bahamut weapons (49) can't be evaluated at all yet. About 30 old weapons have a skill for another element, and they stay out too.
- A weapon of another element that stays out has the outcome `other_element`. Summons never have it.

<a id="b-celestial"></a>
### Celestial weapons

The ten Celestial weapons count at 5 stars, with either catalog. The pack doesn't read their second skill, so its values come from the ten weapon pages that Data Engineering read on 2026-12-25. All ten are the same. The digest is that of the `second_skill` section of `opus_celestial.json`, as JSON with sorted keys and no spaces: `18de75bb035b108b29068e8d7e6ca2774daacd9d8812d85d6deb673451e92ae1`.

| Second skill at level 200 | Everyone | Allies with the weapon's specialty |
| --- | ---: | ---: |
| EX ATK | 20% | 40% |
| Elemental ATK | | 10% |
| Double and triple attack rate | 10% and 5% | 15% and 10% |
| Charge attack damage and its cap | 10% and 5% | 20% and 15% |
| Damage cap | 5% | 10% |

- **Inferred:** the pages don't say which weapon level the numbers are for. They include elemental ATK, which only the text for level 200 has. Nothing is known for level 100, so 3 and 4 stars stay out.
- **Not published:** whether the EX ATK shares a limit with anything. It counts outside the 80% of Voltage.
- Everyone's part counts in the totals. What users of the specialty get on top is an effect of its own. Its ATK counts for exactly those members, in `specialty_atk` and in a Details row like `Name · dagger ex atk`, and in no total.
- The rest of what they get on top is `unsupported` with `recipients_not_supported`, because only ATK is worked out for each member.
- Two packages with the same forecast and weapon types can now have different ATK, because the package decides who has to be in front. The same holds for boosts to a race and for sabre skills. Such packages are searched last, and `left_out` says when some remain.
- A weapon that fits once per party can be a sub weapon in any grid, so its ATK no longer decides which classes are searched first.
- A bounded search improves one setup only, and a weapon that fits once per party can win the start and still lead to less. If the Inventory has any with an [equip limit](#b-equip-limits) and grids were left out, the search runs again without the weapons of each limit in turn, without any, and without those that the best team doesn't use. That last search repeats whenever a better team leaves out others, because two limits together can be in the way. The best team counts. Without this, 4 of 945 requests got worse by up to 12% when Celestial weapons were added.
- For the same reason every other kind of main aura gets a search of its own, such as Elemental ATK or a boost to Normal skills. Beelzebub can win with the first grid, and a boost to Normal skills with a grid built for it. Without this, 4 of 945 requests got worse by up to 18% when main summons of any element were let in.
- If there is equipment of another element or a weapon that [counts without one of its skills](#b-left-out-skills), further searches leave it out: first the other elements, then the partly read weapons too. More to choose from could otherwise lead a bounded search to a weaker team.

<a id="b-seraphic"></a>
### Seraphic weapons and amplified damage

The twelve SSR Seraphic weapons count at their highest uncap, with either catalog. The pack doesn't read their first skill, so SIERO reads its text: "Amplify Fire allies' damage against Wind foes by 23%." It has to be exactly that sentence with the weapon's element, the element it is strong against and a number. Any other text keeps the weapon out. Six amplify by 23% and six by 20%. The second skill is an ordinary boost from the catalog.

- **Documented: only the highest counts** among Seraphic weapons and Fulgor Impetus, the third skill of an Ultima (25%). The others are inactive with `stronger_same_kind`. gbf.wiki states it on both sides: "Template:Weapon Skills/Fulgor Impetus" names Blessing, Godflair, Godheart and Godstrike, and the template for Blessing names that Ultima skill. Data Engineering's copy of these pages is `pipeline/.cache/d2fbb1934710ea4cba070e0d.json` (SHA-256 `3e960e6f49ceb5b51b692441bc7293499cbdd048292084030fcb21084a64e7b6`). The digest of the `amplify_stacking` section of `step4_part2.json`, as JSON with sorted keys and no spaces, is `baf1884f5ac956df855af1f96e5920ead4a6080a1f78dbc174ebec74ad5ff2fb`.
- "Basic Grids" says that a front-row character's passive for amplified damage doesn't stack with Seraphic weapons either. SIERO counts no such passive.
- They need elemental advantage and don't have to be the main weapon.
- **The ranking now uses amplified damage.** It multiplies the ATK that a personal team is compared by. What amplifies normal attacks only counts for the normal attack strategy. The label "Amplification" and the domain `damage_amplified` stay, and its `influence` can now be `ranking`. The strict P4 path keeps its ranking.
- **Inferred:** other amplification in the grid adds to it, as the total already did. No source was read for that.
- Amplified skill damage is still only listed.
- If grids were left out, the search also runs again without these weapons, like those with an [equip limit](#b-celestial).

<a id="b-doombringer"></a>
### Doombringer weapons

The six Doombringer weapons (series `destroyer`) count at 5 stars with either catalog, and at 4 stars where the pack has ATK for that uncap. Their first two skills reach all allies from level 150 on. Only [one fits in a party](#b-equip-limits).

- **The first two skills count as the catalog has them:** 25% EX ATK, 15% bonus damage and 20% HP. The 5% bonus charge attack damage of the second skill isn't in the catalog and isn't listed.
- **The third skill, Cycle of Strife, needs an anklet.** The anklet gives it one of three powers: Strife's Godstrike, Godflair or Godheart. Nothing recorded says whether a copy has one. Without a statement that is **not stated**, which doesn't mean that it has none. All powers only add, so the copy counts without it and has the limit and the gap `anklet_skill_left_out`. Its standing stays what it is. `lowered` is for transcendence only.
- The player can state the power in `weapon_skills`, in slot 3 with the keys `a1` to `a3`. In `team_choices` these entries have `optional: true`, which means that the copy can be used without stating the slot. All other entries have `false`. An empty statement is the same as none. Any other slot or key gives `stated_skills` with `unknown`.
- A stated power counts at 5 stars and level 200, where it reaches all allies. The slot opens at 4 stars and level 150, but the text there names only the main character, and the ranking counts no such effect. So `from_uncap` is 5, and a statement for a copy below 5 stars is left out with the same limit.
- A power amplifies damage against the weaker element by 30%, if a boost to weapon skills is 280% or more. [Only the highest counts](#b-seraphic) among these, Seraphic weapons and Fulgor Impetus.
- **Not evaluated:** the supplemental damage of the powers, their damage reduction, and the raised cap for charge attacks. The raised caps for normal attacks and skills are in the catalog, but for every element except Fire and Light under the wrong element, so SIERO doesn't list them there. The ranking uses none of these.

<a id="b-reviewed-families"></a>
### Grand, Revans and Odious weapons

They have no equip limit and pass the same rules as ordinary weapons: at their highest state without transcendence, without a selectable skill, and with an effect in the catalog for every skill except those that [only add something](#b-left-out-skills). The ten Grand weapons from D2.2 keep their reviewed values. The rest stays `unsupported`.

| Skill | What SIERO does |
| --- | --- |
| Enforcement (Revans) | 20% EX ATK and 15% DEF, only from a boost of 280% to weapon skills on. The catalog has the DEF alone, so SIERO reads the ATK from the text, under the same condition. DEF counts nowhere |
| Insignia III, Bloodshed III (Revans), Bloodrage (Grand) | Their downside has no rule. The boost is `unevaluated` with `cost_not_evaluated`. Other skills of the weapon count |
| Tyranny (Odious) | Its ATK counts and so does the 10% cut to max HP |
| Optimus Exalto (Grand) | 30% to Normal skills, with the limit of 90% together |
| Odious Exalto | `unsupported`. Odious skills count without any boost, which understates them |
| Odious Stamina and Enmity | `unsupported` with `stacking_not_published` |
| Skill damage cap, charge attack damage cap, supplemental charge attack damage, healing cap, debuff resistance | `unsupported` with `no_rule` |
| Amplified damage | Shown as a total, and [the ranking uses it](#b-seraphic) |
| Supplemental and bonus damage, ignored DEF | Shown as totals. The ranking doesn't use them |

The catalog has no effect for the supplemental skill damage of Tempering or the chain burst part of Glory, on any weapon. Both only understate a weapon.

<a id="b-drawbacks"></a>
### Drawbacks that SIERO can't rate

Three cases stay apart, for generated teams, their alternatives and Proven teams:

| Case | What SIERO does |
| --- | --- |
| A drawback with a rule: less max HP or double attack | It counts, like any other effect |
| A drawback of the copy that nobody stated: `copy_drawback_not_stated` | The weapon counts without it, so its benefit is overstated. SIERO says so |
| A consequence without a rule, such as damage every turn: `cost_not_evaluated` | The boost that comes with it doesn't count. SIERO says so |

Every copy of an Odious weapon has a rolled drawback (befoulment): which one and how strong differ from copy to copy. Source: gbf.wiki, Befoulments, revision 1050630. The catalog can't hold it. `ROLLED_DRAWBACK` in [worth.rs](../crates/siero-core/src/composition/worth.rs) lists the series. Agreed with UI/UX and approved by the owner on 2026-12-26. All of it only adds to version 4:

- `evaluation.notices` has one `copy_drawback_not_stated` per team, with every affected copy as a subject.
- `evaluation.assets[].gaps` has the same code on each of them, so its coverage is never complete.
- `drawbacks` on `worth` of a weapon is about the piece in the team, and on each alternative about that one. With an entry on either side the comparison is incomplete, and its result isn't settled.
- A Proven team has `drawbacks`: per code, the item IDs of affected weapons, in the team or among `weapon_options`. It doesn't depend on whether the team gets totals. The full notice for everything left out of a Proven total stays a requirement of its own.
- The search and the ranking are unchanged. No weapon is preferred or avoided for it.

**Later:** players state the drawback of their copies, and SIERO weighs it. That belongs to the Inventory and equipment evaluation before or after the alpha, with recognition from screenshots where practical. Nothing of it is built.

<a id="b-left-out-skills"></a>
### Skills without values that only add something

Many weapons were kept out by one skill that the catalog has no values for, such as "Supplement dark allies' DMG". The rest of the weapon now counts if every such skill passes this check on its text:

- Each sentence says that something is supplemented, boosted or amplified, with or without a condition before it.
- No word hints at a downside: a cut, a hit, a cost, consumed HP, damage taken, "can't", a negative number and similar. A text that merely sounds unclear fails too, and so does a skill without a text.
- At least one other skill of the weapon was read.

Otherwise the weapon stays `unsupported` with `unread_skills`. The series rules come first, so World or Bahamut weapons stay out.

The weapon has the limit and the gap `skill_left_out`, and the skill is in `effects` with its name as `nothing_read`. This understates the weapon, so another one can win only because its skills could be read.

| Weapon uses in the 778 recorded teams that SIERO can use at 5 stars | Before this and Draconic weapons | Now |
| --- | ---: | ---: |
| Approved catalog | 51.7% | 73.7% |
| Catalog of version 9 | 60.2% | 82.2% |

<a id="b-transcended-copies"></a>
### Transcended copies

Transcended states aren't reviewed. A character or summon confirmed as transcended, at any stage, counts at 5 stars and at level 100 or 200. Its standing is `lowered`, its level has the basis `lowered` with the level it really has, and the limit `transcendence_left_out` says what is missing.

This understates the copy and never overstates it. In the approved catalog, transcendence changes only two of the 13 abilities that SIERO reads on the 15 characters, and only adds to both. All twelve staged summons keep their main aura and have more ATK and HP. An unrecorded summon level stays `level_cap_unknown`.

A transcended weapon stays unusable, because no values from before are known. The exception is a [Dark Opus](#b-dark-opus) with a pack of version 9. Signs of a transcendence that nobody confirmed still give no profile.

<a id="b-dark-opus"></a>
### Dark Opus below transcendence

With a pack of version 9, the twelve Dark Opus weapons count at 3, 4 and 5 stars, with their ATK, HP and first skill there. The approved catalog has no such values, so they stay unusable with it.

The player states the other skills per copy in `weapon_skills`, like those of a sword. `team_choices` lists the options. Each entry has `from_uncap`, the stars from which a copy has that slot: 4 for the second skill and 5 for the third. It is 0 for Atma and Ultima weapons, which means that no limit is known.

| Stars | Skills to state |
| ---: | --- |
| 3 | None |
| 4 | The second (α, β, γ or Δ Revelation) |
| 5 | The second and the third |

- A missing skill is [assumed](#b-assumed-skills), transcended or not. A 5-star copy never counts as a 4-star one.
- A slot nobody used a pendulum or chain on has the key `none`, as with Atma and Ultima weapons. Draconic weapons have it too. It has no effect.
- **Third skills that work:** Stamina, Enmity, Trium, Celere, Majesty and Glory.
- **Ruination, Honing and Fathoms (`a12` to `a14`):** `unlock_level` is 210, so only a transcended copy has them. A copy recorded as not transcended gives `stated_skills` with `unknown`. They count only with a boost to weapon skills of 280% or more. Their amplified damage isn't in the pack and isn't counted.
- **Third skills that count in part:** the copy can be used, and the effects say what is missing.
  - Progression: 1.2% (skill level 15) or 1.5% (20) Elemental ATK per turn is listed, but depends on the battle.
  - Cunning Temptation: the 30% cut to max HP counts. The buffs of the first 4 turns don't.
  - Forbidden Fruit and Deceitful Fallacy: `cost_not_evaluated`, so their effects don't count. With Fallacy in the grid no charge bar rises, so there is no Charge Attack team with it. The weapons without it get a search of their own.
  - Wicked Conduct: `cost_not_evaluated` too, because of the damage to the party every turn.
- **Skill level:** a copy counts at the highest of 10, 15 and 20 that isn't above its own, with the basis and the standing `lowered`. A level below the highest of its stars is still a gap.
- The caps for charge attacks, chain bursts and skills, and chain burst damage, are listed as `unsupported` with `no_rule`. They don't change the ranking, so SIERO can't tell β, γ and Δ apart by worth.
- The pack leaves out the caps of γ and Δ and the chain burst part of Glory. They come from the values Data Engineering prepared from saved pages. The digest is that of the `opus` section of `opus_celestial.json`, as JSON with sorted keys and no spaces: `1c3401e4082682b576739b55289a7268c2a549b308dc78856f59b5a47f67b731`.
- A transcended copy counts as it was at 5 stars, level 200 and skill level 20. Its standing is `lowered`, with `transcendence_left_out`. A higher skill level gets the basis `lowered` too. Its skills are stated or assumed like those of any other.
- Two copies with different skills are two candidates. Only one fits in a grid.

<a id="b-assumed-skills"></a>
### Skills nobody stated

A Dark Opus, Draconic, Atma or Ultima weapon whose skills the player didn't state counts with supported ones. The team then depends on them, so the answer always says so:

- The copy has the standing `assumed` and the limit `skills_assumed`.
- `weapon_skills` of a selected copy has an entry per open slot: `slot`, `key`, `name` and `basis`. The field is absent on weapons without selectable skills.

| `basis` | Meaning |
| --- | --- |
| `confirmed` | The player stated it. It is never changed |
| `assumed` | Nobody stated it. The copy may have another skill, and the player would have to change it |
| `left_out` | Not evaluated, and it can only add something. `key` and `name` are null if nobody knows which one it is |

- **Which skills:** only those with values that change the ranking and no drawback. Opus: α and, from 5 stars, Stamina, Enmity, Trium, Celere, Majesty or Glory. Ruination only on a copy recorded as transcended. Draconic: either Majesty. The barrier is left out. Ultima: Dominion and Impetus. The second skill is left out, because nothing ranks it. Atma: Dominion.
- **How they are chosen:** the search uses the first combination and then swaps in the others, one weapon at a time, for as long as the team gets better. That isn't every combination in every grid. A refusal is therefore `search_limited` if another combination could still make a team.
- **Stating them later:** the listed skills give a team that is at least as good in every case I compared, but not always the same one. In 7 of 36 Inventories with several of these weapons the new search chose other pieces, five times with the same ranking and twice with a better one.
- **Known limit:** in 2 of 121 full grids with an Omega weapon that has Glory, the search missed a grid that was 8 to 9% stronger.
- **What stays unknown:** the copy may already have a skill with a drawback, such as Temptation (30% less max HP) or Fallacy (no charge bar). HP and charge attacks hold only for the listed skills.
- A copy known to have the same skills comes before one that may have them. A second unstated copy in the same state adds nothing, because a party takes only one.
- Arcanum and Fortis can be stated. The sources disagree on their values, so they are `left_out` with `skill_left_out`, and the rest of the weapon counts.
- The third skill of Celestial weapons isn't assumed. It stays `left_out` with `anklet_skill_left_out`.

<a id="b-draconic"></a>
### Draconic and Draconic Provenance

These twelve weapons count at 5 stars with both catalogs, and at 4 stars where the pack has values for that uncap. The player states the second and third skill, as for a [Dark Opus](#b-dark-opus). `from_uncap` is 4 for the second skill of a Draconic weapon and 5 for the others.

| Skill | How it counts |
| --- | --- |
| First | EX ATK of 0.1% per skill level, 2% at skill level 20. In battle it grows each turn up to 25%. SIERO counts the first turn only, so it understates the weapon in a long fight. The first turn counts, because the wiki's skill table reaches 25% on turn 13 at 2% a turn. The effect has the condition `first_turn` |
| Second | Listed as `unsupported` with `no_rule`, and without effect on the ranking: DEF, less damage from one element (25% at skill level 15, 30% at 20), 10,000 HP, or 10% more damage to foes without an element |
| Third | Normal or Omega ATK and HP, from the pack |

- The second skills use the details `fire_damage_reduction` to `dark_damage_reduction`, `added_hp` with the unit `hp`, and `non_elemental_foe_amp`. The team doesn't show which second skill suits the encounter best, and SIERO doesn't claim that it does.
- The values come from the `draconic` section of `step4_part2.json`. Its digest, made like that of the Opus values, is `287f3cf19dea053e184ecaa090724248155a212282981dc5f948ead0740dc566`.

<a id="p54-worth"></a>
### What one piece is worth (P5.4)

Every selected weapon and own summon in `copies` has `worth`. The finished team is ranked again with one change, and everything else stays: characters, class, the friend's summon and all other equipment. It isn't a search for another team, and it says nothing about changing several pieces at once. Front characters have [their own](#p55-scope), and the friend's summon has `other_supports`.

| Field | Meaning |
| --- | --- |
| `without` | The place stays empty. Null for the main weapon and the main summon |
| `alternatives` | Up to three owned copies that aren't in the team, the best first, each a different item. If there are fewer than three and fewer than `compared`, the rest leave no working team. Each has `standing`, `uncap`, `level`, `skill_level`, `limits` and `weapon_skills` as it was counted, like a selected copy |
| `compared` | How many other items could go there. All of them were compared |
| `kept_out`, `equip_limit` | How many other items an equip limit keeps out, and the weapons of the team it is about |
| `upgrade` | Null unless the copy has a confirmed state below the highest supported one |

Each of them is judged the same way:

- `result` is `no_team`, `other_strategy`, `weaker`, `same` or `stronger`, seen from the team shown. `no_team` means that no working team is left after this one change. It doesn't mean that the piece is required, because other characters or equipment could make up for it.
- `change` is null without a team. `attack` is the change in percent of the ATK forecast that the ranking uses. It is not damage. `hp` is in percentage points of the HP boost. `totals` lists what else changes, by domain, with its unit.
- `decided_by` names the first thing in the ranking that differs: `plan_support` (whether the equipment supports the attack plan, which comes before ATK), `attack`, or `hp` if ATK is equal. So a change can be `weaker` with more ATK. The other names are about [characters](#p55-scope), and no single piece of equipment causes them today.
- `other_strategy` has the new plan in `strategy`. ATK of two plans can't be compared, so `attack` and `decided_by` are null.
- `attack` and `hp` are rounded to 0.1. If what decides rounds to 0, the result is `same`.

`upgrade` has the states `from` and `to`. With `counted` the team already counts the upgrade, and the result says what happens with the copy as it is now: `no_team` or `weaker` means that this team depends on it. Without `counted` the player asked for current states, and the result says what the upgrade would bring. If SIERO has no values for the current state, `result` and `change` are null and `gaps` says why. A value nobody confirmed is an assumption and no upgrade. Transcendence isn't part of it, because SIERO doesn't evaluate it.

`stronger` appears beside weapons the request fixed. Elsewhere none should be left: since `p5.4-1` the finished team gets the best single swap until none helps, from every owned weapon and summon, the main ones included. The searches before it only compare some of them. This step never lowers a team. Since `p5.5-1` it also [looks at the front characters](#p55-scope) again.

How the reasons should read is on the [roadmap](#equipment-explanations), with a reference example.

<a id="p54-status"></a>
**Status on 2026-12-26: implemented.** No separate list of acceptance criteria was written for P5.4, so I hold it against its scope in the delivery order.

| Scope | State | Evidence |
| --- | --- | --- |
| Reasoning for each piece | `without` and the evaluation of each selected piece | 185 engine tests pass, 31 tests on the real catalog pass on 771870c8, db56807e and e3352b76 |
| Alternatives | Up to three owned ones, with what changes and what decides | Same tests. The added swaps made 40 of 945 fixed requests and 35 of 108 automatic ones better, and none worse |
| Upgrade requirements | `upgrade` for weapons and own summons | Same tests |
| Interface | On `engineering/equipment-reasons` with engine `a9f10b3` | 52 of 52 desktop checks on `e4281c7`, reported by UI/UX. Later label changes were checked in a browser only |

The engine has not changed since then, apart from one ignored regression test. Still open: the independent review, my practical test, and the next review build with the later labels. Damage caps, the skills of alternatives and conditions for them are later work and not part of P5.4.

**Checks.** A test puts each changed setup into an Inventory of its own and compares the normal search with the judgement. A team that can't be ranked again exactly as it was found gets no `worth`. That didn't happen in 290 teams from 945 requests. It takes about 3 ms per team, and up to 61 ms with thousands of copies.

### Automatic selection

It only decides what to ask. The team always comes from `personal::recommend` with one explicit request, which is part of the answer, so every automatic team can be repeated as a chosen one.

1. Every considered class is combined with up to three skills that the evaluation reads. A package is dropped if another one covers its tools and main weapon types and needs no more unconfirmed unlocks. Those with the same of both count as one. `same_classes` names the other classes, because the evaluation can't tell them apart.
2. Packages are ranked by the best encounter priorities they could reach with up to 20 of the player's characters and the attack routes that the owned weapons can open.
3. Searches decide, four at a time and twelve at most. They leave out the extra passes of a full search, such as those for equip limits. Only the final request gets these. Each new best team shows which other packages would suit it better, and those come next.
4. The best package is then compared with every support summon of the element, 27 at most today. Since `p5.5-2` a last round decides with full searches and finished teams: the best package with the best support for each kind of main aura, four at most, and the next three packages with the best two of those supports. Pairings outside this round aren't searched together.

`compared` counts what was searched. `left_out` means that a package or a support summon which could do as well or better had no full search. It doesn't cover the pairings from step 4. `NoTeam` is only given if no available package and support summon could work with anything the player owns. Otherwise the answer is `SearchLimited`.

The forecast in step 2 counts everything that depends on equipment as reached, so it is never below a real team. A package that is ruled out can't have better priorities with the same characters.

### Checked

| Check | Result |
| --- | --- |
| 945 stored requests before and after | Identical: 204 teams and 741 refusals. Only the shape of the two refusals with a reason per class changed |
| Every package with every support, 48 small accounts, 3,686 combinations | All 37 automatic teams have the best result there is. The other 11 have none either way |
| 54 larger accounts, against the class stated in the stored request | 23 better, 6 equal, none worse. The other 25 have no team either way |
| Each automatic answer asked again as its explicit request | Same team |
| Time with eight supports, before all of them were compared | 12 accounts of 2,037 to 4,235 copies, five runs each on a quiet machine: median 0.23 s, slowest 0.56 s. Under other load up to 0.92 s |
| Open places: 945 requests made before them, next to the engine before | 47 new teams where there were too few items. None lost, none ranked lower |
| Open places: 525 Inventories with one weapon or summon less | None ranked higher than with it |
| Open places: Inventories made from recorded teams | A team for 56% with the items of one team, 94% of three and 100% of ten. Before: 0%, 1% and 61% |
| Time with nothing stated: 1,388 packages and up to 27 supports | Three accounts of 43 to 2,160 copies, three runs each: 0.11 to 0.28 s |

Large accounts were only compared with one stated class, not with every package, so the best one can be missed there. `left_out` says when that is possible.

### The reply

- `team` has the fields of a sample result. `refusal` is one of the reasons above. Exactly one of them is set.
- For each class package, `no_team` and `search_limited` say `why` in a code: `characters`, `equipment`, `protection`, `plan`, `route`, `search_limit` or `request`. The sentence beside it is for diagnostics.
- `copies` has an outcome for every registered copy. A weapon isn't kept out because its selectable skills aren't stated: they are [assumed](#b-assumed-skills), and `skills_not_stated` is left for a weapon without any skill to assume. Whatever else keeps it out is reported first, such as an uncap without values. Weapons whose selectable skills SIERO can't use yet are `unsupported`.
- UIDs and revisions are decimal text.
- Every code is listed under `personal` in [evaluation.contract.ts](../src/lib/evaluation.contract.ts), which the engine writes.

## P5.2 acceptance

P5.2 is formally accepted at `ec6f83cd57ec1a02d6d0f96406b2d0db95a823cc`, with version 3 of the evidence contract, after Astra's independent review. These controls are permanent, next to those of P5.1:

- Every total equals its base plus the listed contributions and matches Details, for real teams in all seven encounters and three strategies, the desktop sample and the confirmed P4 copies.
- Status and conditions never contradict each other. An effect that wasn't evaluated never makes a zero.
- Influence removes a whole mechanic, including its suppressed copies.
- A stacking rule is only claimed where a source states it.
- The contract file matches the code, and every code has a disposition in `scripts/check-presentation.mjs`.

Open when P5.2 was accepted: Voltage and Wrath are undercounted, God Incoming is overcounted, and 104 ability rows are missing from the pack. P5.3 owns the first two. Data Engineering owns the third.

## P5.2 evaluation evidence

A result carries `evaluation`: what SIERO counted for the chosen team, what it didn't, and what it can't say. [evaluation.rs](../crates/siero-core/src/composition/evaluation.rs) describes every field and code. Personal recommendations, the desktop sample and the P4 test inventories have it. The headless P4 tools leave it out, so their output stays byte-identical.

It changes no choice. It follows the evaluator and has no rules of its own:

- `engine::evaluate` and the evidence are one function. `engine::trace` reports what happens to each weapon skill and aura at the point where it is counted or dropped.
- Character and class skills go through the search's own `Tools::read`, one skill at a time.
- `influence` comes from ranking the team again with the search's own rank function.

### Effects

| Status | Meaning | `counted` |
| --- | --- | --- |
| `active` | Evaluated, and it counts | The contribution, or `null` if only its presence is used |
| `inactive` | Evaluated, and the setup itself rules it out: another element, charge attacks off, a stronger copy. `reason` says which | 0, or `null` for an ability the copy hasn't unlocked |
| `conditional` | It depends on something that changes in battle, such as HP or using a skill | The contribution at the `reference`, or `null`. Enmity at full HP is 0 |
| `unsupported` | Known, and no rule evaluates it | `null` |
| `unevaluated` | Something is there, and what it does here wasn't established | `null` |

`reference` says what these refer to: HP in percent, elemental advantage, charge attacks on or off, and the whole kit instead of a particular turn.

- `stated` is the number in the source. `counted` is what it added after boosts, thresholds and stacking, before a limit on the total. A 14.5% ATK skill can count 33.35%. A `null` is never a zero.
- `credit` says how it was used: with its `amount`, only as `presence` (charge attack damage skills, party buffs), or `reported` without being part of any comparison.
- `conditions` have a kind, a subject or a threshold with operator and unit, and a state: `met`, `not_met`, `assumed` (full HP) or `unverified` (using a skill). Only the kind `text` holds prose, from the source or the confirmed input.
- `detail` says which one it is where a mechanic has several, and its kind says what the value names. Every `stat` and `element` is in the contract file. `status` and `option` are text from the source or the confirmed input: show them as they are, or not at all. The same goes for the `subject` of a condition, apart from elements.
- `recipients` have a scope and the members it stands for.
- `id` is the effect's place in the list and only valid within the result. `outranked_by` lists the effects that count instead of this one.
- `certainty` separates stated numbers from estimates, upper bounds and numbers whose application isn't verified.
- `influence` belongs to a mechanic, not to one effect. `required` means the evaluator refuses this team without everything of that mechanic, `ranking` that it ranks it differently, and `none` that nothing changes. Weaker and suppressed effects are removed too, so they can't take over and hide what the mechanic does. An effect that isn't used has `none`, whatever its mechanic does. No other team or item is compared. What a single weapon is worth belongs to P5.4.

Status and conditions never contradict each other: an `active` effect has no condition that is unmet or unverified, and a `conditional` one names what it depends on.

Several reasons say why something else counts instead. Only the first is a rule of the game. The others describe SIERO, so those effects are `unevaluated` with a `counted` of `null`, and they lower the coverage:

| Reason | Meaning |
| --- | --- |
| `stronger_same_kind` | By a documented rule only the strongest applies, such as key skills of the same name or sub auras with the same effect |
| `side_not_published` | Bonus damage counts once per side, and the source doesn't say which side a weapon is on. SIERO counts the two strongest, the best case |
| `stacking_not_evaluated` | SIERO counts only the strongest skill that counts weapons of one kind, such as Vivification or the HP of Wrath. The source doesn't say whether copies add up, so the total can be too low |
| `stacking_not_established` | SIERO counts the strongest. Whether they add up in game isn't settled, such as two sub auras of a kind with different recipients |
| `same_status_counted_once` | Each status counts once for the raid's requirement |
| `foe_immune` | The raid's page confirms that the foe is immune to this debuff, see [ranking-corrections.md](ranking-corrections.md). Never used for an unknown immunity |

### Completeness

There are no percentages. Every level has counts per status and a coverage:

| Coverage | Meaning |
| --- | --- |
| `no_known_gaps` | Everything that was read is evaluated. **It doesn't mean complete.** A skill or aura can have clauses that nobody has read, and the pack doesn't mark those. `documented` in the pack only means that a number came from a source text |
| `partial` | Something is unsupported, unevaluated, missing, or used without its amount |
| `none` | Nothing about it is evaluated |

- **Assets:** each selected piece, with `gaps` for what is missing about it as a whole. `sub_aura_not_listed` doesn't lower the coverage, because the pack doesn't say whether the summon has one. Personal results add the Inventory copy (`copy_uid`, as text) and its `standing`: confirmed, assumed, upgrade or unresolved.
- **Domains:** one entry per mechanic, with `base`, `before_limit` and `total`. `base` plus every `counted` of that domain is `before_limit`. `over_limit` is what the limit takes away. It is 0 where penalties went below the lowest value, 0 for DA and TA and -70% for max HP, and `total` is then higher than `before_limit`. `label` names the Details row with the same number, which is empty when `total` is `null`. How to read a total:

| Case | `total` | `coverage` | `certainty` |
| --- | --- | --- | --- |
| Nothing listed, or evaluated without giving anything | 0 | `no_known_gaps` | The evaluator's own |
| Only effects that weren't evaluated | `null`, with a `reason` | `none` | `unverified` |
| Evaluated and other effects, or a base rate and other effects | The evaluated part | `partial` | The least certain that counts |
| Conditional or approximate | The number at the `reference` | By its effects | `estimate`, `upper_bound` or `unverified`. `counts.conditional` says how many depend on the battle |
- **Composition:** the counts, `unassigned` and `outside`. `unassigned` is the number of effects nobody could assign to a mechanic. While it isn't 0, no domain is known to be complete. `list_complete` is always `false`, because the pack never proves that it lists everything a piece does. `outside` lists what no result covers at all, such as character ATK and HP, summon calls and enemy actions.

`checks` has the raid's requirements with the number needed and available. `tools_available` counts what the kit lists. Timing and success stay unverified. `effects` lists what supplies them. A `needed` of `null` never means "none", and a requirement the pack doesn't list isn't proof that the raid has none. Which teams are refused, and why, hasn't changed.

`notices` has one code for every sentence in `limits`, in the same order, with the pieces and the number it is about. The two are only ever added together.

A result without `evaluation`, such as a Proven team, reports nothing about completeness. That isn't "nothing missing".

### Changing it

`version` rises when a field or code changes meaning, is renamed or is removed. A new skill rule belongs in `engine::trace` or `Tools::read`, and the evidence follows. Then write the contract again, and give everything new a [disposition](details-presentation.md#p5-safeguard-no-silent-omissions):

```powershell
cmd /c "cargo run --locked --release -p siero-core --example recommend -- --contract > src\lib\evaluation.contract.ts"
node scripts/check-presentation.mjs
```

A test fails if the file is out of date, if the pack has a stat without a name, or if a result's effects don't add up to the totals in Details.

### Corrections after review

Version 3 corrects contradictions in the evidence. No choice or ranking changed.

- Effects that weren't evaluated produced totals of 0 that looked stated, such as Charlotta's Apostle of Justice in the front line.
- Redundant copies hid the influence of a mechanic: ten God Incoming (60% bonus damage) and ten Leviathan Gaze Mare (20% EX ATK).
- The bonus damage of Zeta's Arvess Resonance was `active` without a condition. It is `conditional` on a triple attack now, and names the element's allies.
- Extra bonus damage and weapon-counting skills claimed a documented stacking rule.
- Critical damage skills name the critical rate they need, and the total leaves them out without one.

New codes: the reasons `side_not_published` and `stacking_not_evaluated`, and the conditions `triple_attack` and `critical_rate`. The fields are the same.

### Verified

- 840 stored personal requests and 42 app results are the same as at `8361ce8`, apart from `evaluation`. P4.4.1 (167 of 167) and `check_p51c` (83 teams, 22 refusals) replay unchanged. P4.0 to P4.3 were last replayed before version 3.
- For real teams in all seven encounters and three strategies, from different parts of the catalog, every total equals its base plus the listed contributions and matches Details. The same holds for the desktop sample and the confirmed P4 copies.
- Tests cover each status, locked and unproven abilities, unclear auras, presence without an amount, and all three kinds of influence. Every effect that lost to another names it, and every tool count of a check is the sum of the effects listed for it.
- With every SSR item, medians rose by up to 5 ms and p95 was 39 to 66 ms. Nine locked weapons had a p95 of 22 to 44 ms and refused searches took at most 48 ms. The desktop paths take 2 to 4 ms longer, and loading the rules once 20 to 50 ms longer. The evidence is at most 56 KB per result.
- The corrections of version 3 take no measurable time. Medians moved by less than 3 ms in either direction. p95 was 22 ms for mixed Inventories, 36 to 56 ms with every SSR item, and up to 87 ms for nine locked weapons in Celeste, where the build before them took up to 100 ms in the same runs.

### Limits

- Most character abilities are `nothing_read`. Many do something SIERO doesn't read, and the pack can't tell which mechanic it belongs to.
- The pack's ability lists have gaps. The build kept one row where several shared a slot, which dropped 104 rows of 49 characters.
- An effect is only as precise as the pack and the skill's own text. See [A. Weapon skills](#a-weapon-skills).
- The pack lists no class passives. Classes always carry that gap.
- On the desktop sample, a selectable weapon skill for another element is reported as `nothing_read`, because the loader drops it before the evaluator. The sample also counts auras whose text doesn't plainly support them. Those are marked `unverified` with `unclear_text`.
- The interface doesn't show any of this yet.

## P5.3 equipment and progression

Eleven checkpoints, each committed and reviewable on its own. P5.3 is done when all eleven pass and the permanent controls still hold. A result that changes on purpose is listed with its reason.

| Checkpoint | Scope | Accepted when |
| --- | --- | --- |
| A. Weapon skills | Voltage and Wrath add up to their shared limit. Main weapon, main character and battle conditions stated in a skill's text apply | Independent sums for one, several and too many copies match. No skill in the pack whose text limits it is credited without that limit |
| B. Summons | The twelve Omega and Optimus summons by stage. Sub auras that the source plainly states | Every value matches the approved evidence. Unpublished stages and levels are refused, not guessed |
| C. Weapon progression | Reviewed Grand weapons. Atma and Ultima Swords of every element with skills the player states | Values match D2.2 or the item's own catalog row. Locked skills are refused, missing ones assumed and disputed ones left out |
| D. Statistics | Numbers in Details that follow from supported inputs | Each has a documented formula and an independent control. Anything without its inputs stays `null` |
| E. Proven teams | The aura and text rules of generated teams for Proven teams and the comparison tool | No listed effect counts where its text doesn't allow it. Recorded teams keep their pieces and order |
| F. Stamina and Enmity | Each counts for its own kind, with the published values | Values match the published formulas. An unknown kind counts nowhere. Generated and Proven teams share the rule |
| G. Stamina and Enmity formula | Both multiply with ATK instead of adding to it | Independent sources agree per kind. Multipliers that others published come out the same. What no source states isn't counted |
| H. Weapon search | Every open sub slot is judged by what a weapon does for the team, not by its ATK | No team ranks lower. Required weapons stay. Speed limits hold |
| I. Recipients and downsides | A boost for some races reaches only them. What a skill costs is counted, or the boost isn't | Each member gets exactly what the text gives them. Generated and Proven teams agree. No boost with an unrated downside affects a recommendation |
| J. Feasibility with penalties | Owning a weapon with a penalty never rules a team out | Answers match an exact search with optional and required penalties. `NoTeam` only when no team can exist |
| K. Weaker boosts and recovery | A stronger sub aura or a spare weapon never costs the team | Both findings on J give their team, and an independent search agrees near the penalty |

### A. Weapon skills

**Voltage and Wrath.** Each copy adds its ATK for every weapon of its type, up to ten weapons. All copies share a limit of 80% EX ATK, across weapon types. Other EX ATK is outside that limit. Source: gbf.wiki, `Template:WpnSkillVoltage` and `Template:WpnSkillWrath`. Grand Epic shares the limit in game, and the pack has no numbers for it.

Four Axe Voltage II over four axes are 4 × 4 × 8% = 128%, so 80% counts: the domain has 128 `before_limit` and 48 `over_limit`. The HP, DA and TA of Wrath and everything of Vivification stay at the strongest copy, because the source doesn't say whether copies add up.

**Limits in a skill's text.** The pack keeps a skill's numbers and loses some of its conditions. [skill_text.rs](../crates/siero-core/src/skill_text.rs) reads them from the skill's text when weapons load, so the approved pack is unchanged.

| The text says | In the evidence | Counts |
| --- | --- | --- |
| When main weapon | Condition `main_weapon` | Only from the main weapon slot. Elsewhere `inactive` with `not_main_weapon` |
| MC only | Recipient `own`, the class | `unsupported` with `main_character_only`. SIERO's totals stand for the whole party |
| Against foes with a status, on a triple attack, while a buff is active and the like | Condition `text` with the wording | `conditional` with `depends_on_battle`, and `counted` is `null` |
| Another number, or none for this stat | Recipients `unknown` if nothing else is said | `unevaluated` with `unclear_text`. The pack read Excess Voltage as Voltage from its name |

A conditional effect without a number is a gap, so its domain is at most `partial`. The weapon itself stays usable for its ATK and its other skills. A test looks for each limit again in every SSR weapon skill of the pack with a plain text search: 237 effects have one.

`no_team` still means no supported build. A team that existed only because of a limited skill is refused.

**What changed on purpose**

- P4.0: no team changed. God Incoming and similar skills no longer add 20% bonus damage (dark, earth, water, wind), 56% DA and 25% TA (dark) or 5% damage cap (water). Voltage copies add 4 to 8% EX ATK (light). `SEARCH_53` in `check_p40` pins the new responses.
- P4.1 to P4.4.1: no change.
- 840 stored personal requests: 30 kept their team with other numbers, 10 chose other weapons, and 2 are now refused. Those two took double attacks for the whole party from a skill that is only for the main character.
- The app's sample teams, `ec6f83c` against `6fe7b2f`: other weapons for Leviathan in all three strategies, and another reserve in Normal Attack. The old teams used True Judgement Lyre, whose 55% DA and 30% TA are for the main character with it as main weapon. Celeste has 28% EX ATK instead of 12%, from Voltage. Yggdrasil's 20% bonus damage applies to the third hit of triple attacks, so its total is empty. The other 12 results have the same weapons and Details.

### B. Summons

**The twelve by stage.** The pack has the six Omega and six elemental Primal summons only as transcended. Their lower stages come from the evidence that Data Engineering prepared and I approved, digest `66036023ff46b54d1d5e0115be0e77ea512753b2963f4dd0f90728ea2ad2422e`. [summon_stages.py](../pipeline/tools/summon_stages.py) checks it and writes [summon_stages.json](../crates/siero-core/data/summon_stages.json), which carries the digest. It ships with the engine, because the pack can't change without a promotion. It belongs in the pack at the next one.

| Main aura, own element only | 0 stars | 3 stars | 4 stars | 5 stars |
| --- | ---: | ---: | ---: | ---: |
| Omega: boost to Omega weapon skills | 50% | 100% | 120% | 140% |
| Primal: boost to normal weapon skills | 80% | 120% | 140% | 150% |

- **Borrowed:** any of these four. It lends the aura and nothing else, so it has no ATK, HP or level. Another uncap is refused with the ones that work.
- **Owned:** needs confirmed stars (3 to 5) and a confirmed level with a published value (100, 150 or 200). ATK is the one at that exact level. No source says which level a star ends at, so a missing level is a gap (`level_cap_unknown`) and never filled in. A level above the usual cap for the stars is refused too.
- **Several copies:** the strongest aura is used, then the most ATK.
- **Open:** 1 and 2 stars, transcendence, and whether an owned one has a sub aura below 6 stars. That one is `sub_aura_not_listed`, not zero.

**Sub auras.** The Summons page of gbf.wiki (revision 1021454) says: "Same sub aura effects don't stack. Only the aura with the greatest effect will take effect." It says nothing about effects of another kind or for other recipients. So of two equal effects the weaker one is `inactive` with `stronger_same_kind`, and one with other recipients stays `unevaluated` with `stacking_not_established`. Different kinds count together.

Personal recommendations count two more kinds. The confirmed P4 profiles keep the auras they were reviewed with.

| Sub aura | Summons |
| --- | --- |
| 40% boost to normal weapon skills | Wilnas, Wamdus, Galleon, Ewiyar, Lu Woh, Fediel |
| 30% boost to Omega weapon skills | Wedges of the Sky |
| 10% boost to damage against the weaker element. The pack has no row, so it is read from the text | The Sun, The Moon, The Hanged Man, Judgement, The Star, Death |

**What changed on purpose**

- P4.0 to P4.4.1: nothing beyond checkpoint A.
- 121 stored personal requests with a team: all rank higher, with the same characters and weapons. 32 use another main summon, because the sub auras change which one is best. No refusal changed its reason.
- `SupportUncap` in a refusal lists every uncap that works.

### C. Weapon progression

The values come from [D2.2](d22-weapon-normalization.md), digest `cd8f9224361ef56f079f104e6337749dbcb84308929bd0dd75b5a5064464f25f`. [weapon_stages.py](../pipeline/tools/weapon_stages.py) checks them against the pack and writes [weapon_stages.json](../crates/siero-core/data/weapon_stages.json). Like the summons, they belong in the pack at the next promotion.

**Grand weapons.** At this milestone ten of 74 counted (more do [since](#b-reviewed-families)), at 4 stars and level 150: Murgleis, Blutgang, Love Eternal, Reunion, Parazonium, Gambanteinn, Benedia, AK-4A, Fist of Destruction and Taisai Spirit Bow. D2.2 states every skill they have there, and its ATK and HP match the pack. The pack alone isn't enough, because it misses the second effect of several skills. The other 64 stay unsupported.

- The skill that unlocks at level 120 or 150 replaces the first one in its slot. The one in the second slot adds to it.
- Values exist at skill levels 1, 10 and 15 only. Anything between is a gap (`no_values_at_skill_level`).
- Several copies of one weapon are allowed, each with its own skill level.
- Below 4 stars there are no values, because no source links the published ATK numbers to a stage.

**Atma and Ultima weapons.** The Inventory doesn't record their selectable skills so the request states them for each copy. That counts as confirmed. Without it they are [assumed](#b-assumed-skills). A skill level between 10, 15 and 20 counts as the lower one, with the basis `lowered`.

| Slot | Counted | Listed, not counted | Left out |
| --- | --- | --- | --- |
| 1. For users of the weapon's type | EX ATK and HP of Dominion, Parity, Utopia, Plenum, Ultio and Ars, and of the skill without a Gauph Key (Gladius Rubell on swords) | The multiattack rates of Parity, Stamina of Plenum, Enmity of Ultio, and the critical rate of Ars, which only works against the weaker element | |
| 2. Ultima only | | Normal attack cap (Aggressio), skill cap (Facultas), chain burst cap (Catena) | Arcanum, whose sources disagree |
| 3. Ultima only | [Amplified damage](#b-seraphic) (Impetus), for the whole party | Healing cap (Sanatio), charge bar gain (Elatio) | Fortis, whose cap isn't clear |

- Values exist for the highest stage: 3 stars and skill level 10 for Atma, 5 stars and skill level 10, 15 or 20 for Ultima. A slot that isn't stated is [assumed or left out](#b-assumed-skills).
- A slot nobody used a Gauph Key on has the key `none`, which SIERO adds to the catalog's options. Its name is the catalog's own: Gladius Rubell, Soulless Passage or Gate of Omnipotence. In slots 2 and 3 it has no effect.
- The values of Ars and of the skill without a key come from the wiki page "Ultima Weapons", revision 1049806, digest `be96805991b72be7be62fa08a9642312d3dd1a922789d72ce6d17b59b5818a0d`. D2.2 didn't have them.
- "Counted" in the first slot affects the ranking by the share of the four active members who use the weapon's type. It never changes the party's totals.
- "Listed" effects are `unsupported` in the evidence with their stated value.
- Only one of these weapons fits in a grid. That is an [equip limit](#b-equip-limits) of the whole series.
- Skills that don't describe the weapon give `stated_skills` with `unknown` or `no_values` per slot. Skills stated for any other copy refuse the request with `weapon_skills`.

**The other elements and types.** D2.2 reviewed the Fire swords. Its values are tables per skill, not per weapon. The other 118 weapons use them only because their own catalog rows list the same skills, texts and values. Between types, only the names of the first skill (Gladius, Sica, Arcus and so on) and the specialty in its text may differ. Stars, ATK and HP have to be the same for all six elements of a type. `weapon_stages.py` stops if a row differs. Its values fit both the approved catalog and the pinned P4 pack, whose `check_p42` still knows the swords only.

The effects are `dagger_atk` and `dagger_hp`, and the Details rows `Name #1 SL15 · dagger atk` and `Name #1 SL15 · dagger hp`, with the weapon's own type. The domains `specialty_atk` and `specialty_hp` are the same for all types, and the condition `specialty` names the type. `check_p42` builds one Atma and one Ultima configuration per element on the pinned P4 pack. It also refuses a missing, locked, disputed or unknown skill, and a second sword.

That covers the five scenarios missing from the historical 43/48. [P4.4.1](p441-search.md#accepted-deviation-and-open-work) asks for a separately approved digest before they count. There is none, so 48/48 waits for that approval.

**What changed on purpose**

- P4.0 to P4.4.1: nothing beyond checkpoint A.
- Requests without stated skills keep their form. The ten Grand weapons can now win a place where they are owned. With every SSR item, 5 of 7 teams use one.
- 121 stored requests with a team and 719 refusals: no difference, because their Inventories have none of these weapons.

### D. Statistics

Two new Details rows, on personal results only.

| Row | Formula | Missing when |
| --- | --- | --- |
| Equipment HP | HP of the ten weapons, the main summon and the four stat subs, the pieces of Equipment ATK. The support summon and aura slots give none | One piece has no HP in the source |
| Combined ATK modifier | (1 + Normal) × (1 + Omega) × (1 + EX) × (1 + Odious) × (1 + Elemental) × (1 + Stamina) × (1 + Enmity) − 1, from those seven rows. Skills of one type add up and types multiply, as gbf.wiki's Damage Formula says and D2.2 recorded. Stamina and Enmity joined with checkpoint G | One of the seven is missing |

Neither is a character's stat or a damage estimate. These stay `null` or absent until their inputs exist:

| Number | Missing |
| --- | --- |
| Character ATK and HP | Values by level and uncap, master and perpetuity bonuses, plus marks, awakenings, support skills |
| Max HP | Character HP. Max HP modifier and Equipment HP are ready for it |
| Damage per hit | Character ATK, the foe's defense per encounter, whose published values aren't linked to the evaluator, and cap reductions |
| Damage per turn | All of the above, skill use and buffs over time |

### E. Proven teams

Recorded teams stay as their authors wrote them. Only the numbers SIERO adds to them follow the same rules as generated teams now. Equipment assessment found both defects.

- **Summon auras.** Proven teams added every number the pack read from a main aura. They now use [`aura::load`](../crates/siero-core/src/composition/aura.rs), the reader behind personal teams, so only what the text states without conditions counts. That withholds 89 effects of 87 SSR summons.
- **Selectable weapon skills.** They get the limits of their text like fixed skills: 84 effects need the main weapon slot, some of them for the main character only. The app never credited these, because recorded teams reach its evaluation without their selected skills. An earlier version of these notes said it did. The comparison tool and the team builder behind it (`compare.rs`, `team.rs`) did.
- **"MC's".** "25% boost to Fire MC's ATK" and similar texts now reach the main character only, in fixed skills too: 30 effects of selectable skills and 20 of fixed ones. If such a skill has another sentence without a recipient, that one is withheld as well.

A main aura without anything established leaves the grid totals empty, as an unread aura always did. If only part of it is established, the totals leave the rest out and there is no damage number.

**What changed on purpose**

- All 778 Proven teams of the 50 raids keep their pieces, notes and order. None had a damage number before, and none has one now.
- 53 show other totals. 43 of them show none now, mostly teams with Ewiyar or Belial as main summon. The other 10 have Qilin, whose 25% is for the skill damage cap and counted as damage cap.
- Comparison tool, 61 teams: 37 of our grids chose other weapons or skills. Kengo's Divinity, 50% bonus damage for the main character at 100% charge bar, lost its place 27 times.
- Personal teams: the 840 stored requests give the same answers. The app's 21 sample results are identical.
- P4.0: one wind team in two controls has 12.5% expected critical bonus instead of 12.95%. The pack stores Aetherial Bow's "10% boost to MC's debuff success rate" as critical damage. `CORRECTED` in `check_p40` allows exactly this. P4.1 to P4.4.1 are unchanged.

**Controls.** `selectable_skills_count_only_where_their_text_allows` looks up all 114 records with plain SQL. `proven_teams_count_only_what_an_aura_states` checks named auras and a recorded team against hand-written numbers.

**Still open**

- Most of the 87 summons say only "140% boost to Wind ATK". The text doesn't say whether that is Normal or Elemental ATK, and the pack files it under Normal. A source for the kind would bring these totals back. Data Engineering owns it.
- Others depend on turns, the front line, weapon groups or a mode. They need rules, not data.
- The confirmed path and the app's sample teams still search with the pack's aura numbers and compare them with the text afterwards. No main aura or stat of the 21 sample results counts without support. Using the new reader there would drop the withheld effects from the evidence and change accepted P4.0 results, so I left it.
- Selectable skills of a recorded team aren't evaluated in the app.

### F. Stamina and Enmity

The engine added every Stamina and Enmity skill that wasn't Omega to Normal ATK. The wiki lists Normal, Omega, Odious and EX versions of both ([Stamina](https://gbf.wiki/Template:Weapon_Skills/Stamina), [Enmity](https://gbf.wiki/Template:Weapon_Skills/Enmity), [Damage Formula](https://gbf.wiki/Damage_Formula)). One function, `engine::attack`, now names the total for ATK, Stamina and Enmity alike. This checkpoint put Stamina and Enmity into the ATK total of their kind. Checkpoint G corrects that.

- **Kind.** Each skill counts in the total of its own kind. A kind nobody stated counts nowhere and is reported as `no_rule`. Normal and Omega get the boosts to weapon skills, EX has none. Boosts to Odious skills exist too, but still aren't evaluated, and results list them as unsupported.
- **Specialties.** The party calculation gave a boost for one weapon specialty in full to its users only for plain ATK, and took Odious for EX. It now does this for all three stats and four kinds.
- **Small Stamina.** From skill level 11 on, Small skills grow faster than the others. The engine missed that: at level 15 they give 5.59%, not 4.91%. This also concerns Normal skills. 13 weapons have one.
- **HP.** Stamina gives nothing below 25% HP, and Enmity follows its published curve instead of a straight line. SIERO evaluates at full HP, so no result changes. A Stamina number published for 100% HP only counts there.
- **Limits.** The sources state no limit of their own for either stat.

**What changed on purpose**

| Compared with `e1439ac` | Result |
| --- | --- |
| 778 Proven teams | Same pieces, notes and order. Two show a lower Normal ATK: Swan Shieldsworn 336% instead of 355%, and Fighter at Zamalvoch 30% instead of 49% |
| Comparison tool, 117 teams | Our grids keep their weapons. The recorded grid has another number in 9 teams |
| 840 stored personal requests | Same pieces and refusals. 33 teams with a Small Stamina skill have a higher damage number |
| 21 app samples | 19 are identical. The dark team for Auto and Charge Attack takes Scarlet Sapphire over Fudo-Kuniyuki |
| P4.0 | Same teams. Fire and water have new digests in `check_p40`, with the Small Stamina values. P4.1 to P4.4.1 are unchanged |

**Controls.** `stamina_and_enmity_follow_their_published_curves` uses numbers worked out from the wiki's formulas and its own examples. `stamina_and_enmity_are_totals_of_their_own` covers four kinds, the boosts and an unknown kind. `stamina_for_a_specialty_reaches_only_its_users` covers the party. `stamina_and_enmity_of_the_pack_count_in_their_own_total` compares every skill in the pack with the kind in its icon, and the four Odious ones by name.

**The withheld effects** are all skills of Ultima weapons. I first counted 216, but that list left out the 24 katana skills. The right total alone doesn't make them usable. Data Engineering checked the sources and agrees:

| Effects | State |
| --- | --- |
| 120 × Stamina of Plenum (108 of the 216) | Can go into the equipment candidate as a number for 100% HP, with its weapon specialty and without a formula. No coefficient is published |
| 120 × Enmity of Ultio (108 of the 216) | Stay withheld. The published numbers are for 1% HP. The base value they come from isn't published |
| 1 × Stamina of Whirlwind's Verve, Normal | Can go in with the coefficient 65.0 of Medium Stamina. The 3.0 read from its page is a table width, not a value |

Stated Atma and Ultima skills in personal teams still list both and count neither.

**"When main weapon" effects.** [`main_weapon_effects.json`](../crates/siero-core/fixtures/main_weapon_effects.json) names all 156 effects that belong to such skills, the 14 that were read from other skills by mistake, with what their text says, and the 25 withdrawn with the equipment data. `main_weapon_skills_give_the_effects_their_text_states` compares the pack with it record by record. It accepts only a pack with none of the 39.

The 19 supplemental skill damage effects stay deferred until Data Engineering and UI/UX agree on how to represent and show them.

### G. Stamina and Enmity formula

SIERO added Stamina and Enmity to ATK of the same kind. The game multiplies them, so teams with Stamina were rated too low. For Normal and Omega alike:

`(1 + ATK) × (1 + Stamina) × (1 + Enmity)`

Skills of one stat and one kind still add up, each with its aura: `sum × (1 + aura)`.

| Source | What it says |
| --- | --- |
| [gbf.wiki, detailed formula](https://gbf.wiki/Damage_Formula/Detailed_Damage_Formula) | Writes ATK, Enmity and Stamina of Normal and Omega, and ATK and Enmity of EX, as separate factors. Defines a separate EX Stamina boost too, without an aura. The page calls itself old |
| gbf.wiki, character pages such as Florence and Lelouch | Support skills stack "additively with Normal Stamina", which is a modifier of its own there |
| [Kamigame, Stamina](https://kamigame.jp/%E3%82%B0%E3%83%A9%E3%83%96%E3%83%AB/%E3%82%B2%E3%83%BC%E3%83%A0%E7%9F%A5%E8%AD%98/%E3%82%B9%E3%82%AD%E3%83%AB-%E6%B8%BE%E8%BA%AB.html) | Stamina multiplies with Normal and Omega ATK. Normal and Omega Stamina multiply with each other. Gives a worked example |
| [Kamigame, damage formula](https://kamigame.jp/%E3%82%B0%E3%83%A9%E3%83%96%E3%83%AB/%E6%AD%A6%E5%99%A8%E7%B7%A8%E6%88%90/%E7%81%AB%E5%8A%9B%E8%A8%88%E7%AE%97%E5%BC%8F.html), December 2026 | Stamina and Enmity are factors next to Normal, Omega, EX and elemental ATK |
| [motocal](https://github.com/MotocalDevelopers/motocal/blob/master/src/global_logic.js), a player calculator | Multiplies the same factors in code: Normal and Omega with their auras, EX Enmity without one |
| [gbfcalc](https://gbfcalc.com/formula) | Had added them, and corrected it in August 2026. Its formula comes from the wiki, so it only confirms the arithmetic |

| Kind | Rule in SIERO | Basis |
| --- | --- | --- |
| Normal, Omega | Own factors for ATK, Stamina and Enmity. Auras and weapon boosts raise all three | The wiki, Kamigame and motocal |
| EX | Own factors, never boosted | Enmity: the wiki and motocal. Stamina: only the wiki's definition |
| Odious | ATK is a factor of its own. Stamina and Enmity aren't counted: `unsupported`, reason `stacking_not_published` | [GameWith](https://xn--bck3aza1a2if6kra4ee0hf.gamewith.jp/article/show/537534) gives Odious ATK its own category. I found no source that says how the other two stack |

**HP and limits.** The value of a skill comes from the HP first, then the aura applies, then skills add up, then factors multiply. Stamina follows `(HP% / (coefficient − level))^2.9 + 2.1` from 25% HP, and Enmity `value × (1 + 2 × missing HP) × missing HP`. Kamigame's tables agree with both. No source states a limit for either total. SIERO evaluates at full HP, where Enmity adds nothing.

**In the result.** This is version 4 of the evidence contract, because existing fields change their meaning. UI/UX agreed to it.

- The ATK rows hold only ATK. Stamina and Enmity are new domains for each kind, such as `normal_stamina`.
- The rows "Stamina" and "Enmity (estimate)" are the product of the Normal, Omega and EX domains, from unrounded numbers. No domain names them in `label`, because a row isn't the total of a single one.
- A row is `null` if the team has such skills and none is counted. If only some are, it keeps its number, and the uncounted ones are listed as unsupported.
- Proven teams get both rows when they have such a skill, with a dash if none is counted.

**What changed on purpose**

| Compared with checkpoint F | Result |
| --- | --- |
| 840 stored personal requests | The 719 refusals are the same. 5 of 121 teams change weapons, one or two each. None ranks lower, and everything ranked before damage is equal |
| 21 app samples | 6 change one weapon for one with Stamina: three earth teams take Fourth Fork of the Fluffle, three fire teams Gold Beak |
| P4.0 | Every element has a new digest in `check_p40`. All damage numbers with Stamina rise, and no team ranks below its P4 baseline. P4.1 to P4.4.1 pass unchanged |
| 778 Proven teams | Same pieces, notes and order. 188 show a Stamina number and one a dash |
| Comparison tool, 117 teams | Our grid changes in 94, and shares 4.5 instead of 4.4 of its weapons with the recorded one |

**Controls.** `attack_multipliers_match_published_results` has ten whole multipliers. Three are results others published: 406% and 640% from Kamigame, whose inputs I derived from its numbers (15% per skill, two 120% auras), and 472% from gbfcalc, where I found inputs that give both of its numbers. Adding would give 406% instead of 640%, and 336% instead of 472%. The other seven are worked out by hand. `stamina_of_several_types_multiplies_and_an_unpublished_one_is_no_zero` covers the rows, and `check_p51c` recomputes the combined modifier from outside.

**Still open**

- How Odious Stamina and Enmity stack. Four weapons have one: three with Stamina, one with Enmity.
- motocal's value for Small Stamina is slightly higher than the wiki's above level 10. SIERO keeps the wiki's, which is newer.
- Stamina and Enmity from characters, rings and awakenings are further factors. SIERO doesn't calculate character ATK, so they aren't part of this.

### H. Weapon search

The search filled eight of the ten weapon slots by weapon ATK, after preferring weapons with an ATK skill, and compared skills only for the last two. A weapon with a little less ATK and far better skills was often never tried. The values were right, and the search didn't reach the better grid. This is older than P5.3.

**Rule.** After the search has its best team, it tries every spare weapon in every open sub slot, takes the best swap and repeats until none ranks higher, ten times at most. The rank is the same one that chose the team, so encounter needs still come before damage. Required weapons, the main weapon, summons, class and characters stay.

This applies to personal results. The app's sample teams and the P4 replays keep the accepted search, which fills slots the same way. How much they miss isn't measured.

**What changed on purpose**

| Compared with checkpoint G | Result |
| --- | --- |
| 21 personal requests with every SSR | All 21 teams improve, by a median of 89% and up to 138% estimated damage |
| 21 with half of them | All 20 teams improve, by a median of 35% and up to 135%. The refusal is the same |
| 42 with mixed Inventories | 41 teams improve, by a median of 28% and up to 76% |
| 840 stored personal requests | The 719 refusals are the same. 44 of 121 teams improve, by a median of 6% and up to 13%. Two others tie with another class and use it |
| All of these | No team ranks lower, and everything ranked before damage is equal |
| P4.0 to P4.4.1 | Pass without new digests |

The damage is SIERO's estimate before damage caps, so real gains can be smaller.

**Controls.** `a_weapon_with_little_atk_and_strong_skills_takes_every_slot_it_improves` and `a_better_weapon_never_replaces_a_required_one` fail without the swaps. The engine of checkpoint G, given the new grids as required weapons, reaches the same rank or a higher one in all 83 teams of the first three rows, so the gains come from the weapons and not from the new code. In the 121 teams of the stored requests, requiring one more spare weapon never gives a better team. In checkpoint G it did in 38.

**Still open**

- Grids that need two swaps at once, or another main weapon, can still be missed. Of those 83 teams, 24 rank higher when their new weapons are required, because the search then compares other main weapons and summons too. Results keep saying that not every grid was compared.
- An earlier version of these notes gave up to 55% for Celeste. That test replaced the request's nine required weapons instead of adding to them, so the number was wrong.

### I. Recipients and downsides

An independent review of checkpoint H found that Medusiana Floatie gave its boost for Primal characters to everyone, and that the downsides of some skills were neither counted nor mentioned. The numbers of G and H above are from before this correction and stay as they were.

**Who receives a boost.** The races come from the skill's text and are checked together with its element. No weapon has a rule of its own.

| The text says | Reaches | In the evidence |
| --- | --- | --- |
| Boost to fire primal allies' ATK, the Essence skills | Primal characters and the MC. gbf.wiki says so for Essence skills, and that other characters of the race Other get nothing | Domain `race_atk`, condition `race`, and the members it reaches by name |
| Also affects Primal and Other allies, the Bahamut skills | The named races and the MC, whose race is Other for race-based mechanics | The same. In the approved pack these rows carry an element that the text doesn't state, or a stat it doesn't raise, so all of them are `unclear_text` and count nothing |
| An ally in second position, or a boost by the number of Humans | Can't be told | `unsupported` with `recipients_not_supported`, and `counted` is `null` |
| Nobody in the front line fits | Nobody | `inactive` with `no_recipient` |

A character with several races counts if one of them fits. A character without a recorded race gets nothing.

The amount a boost adds is worked out for each member, and the ranking takes the mean of the four, the MC included. It is in no grid total. Details has a row of its own such as `Medusiana Floatie · primal normal atk`, and so do Proven teams, whose per-member numbers use the same rule. Only ATK works this way. HP, multiattack, Stamina or Enmity for some races is `recipients_not_supported`. No such skill in the approved pack is readable today.

**Downsides**

| Kind | Rule | Weapons (SSR) |
| --- | --- | --- |
| Cut to max HP | The percentage in the text, 10% per skill. They add up to -70% at most and no aura changes them, as gbf.wiki's Tyranny page says | 16, such as Ancient Cortana. Guivre Rod and Red Sun cut 7%, but the pack has no values for their skills, so they can't be used yet |
| Hit to double attack rate | -10% per skill, and no aura changes it, as its Haunt page says. SIERO keeps the rate at 0 or above, which is an assumption and not from a source | 5, such as Ancient Perseus |
| Damage at battle start | Lowers current HP and never max HP. It also reaches sub allies and stacks up to 40%. The evaluator judges teams at full HP and can't rate it | 14, such as Tahar Masala and Tiamat Arc Aura |
| Damage every turn, less DEF and the like | No rule | 12 |

A boost that comes with a downside of the last two kinds is `unevaluated` with `cost_not_evaluated`. It counts nowhere, and the notice `weapon_cost_not_evaluated` names each such weapon in the team and what it does. The weapon stays available for its ATK and its other skills. The pack stores the boost of these skills and not the downside, so SIERO reads it from the text. If the pack has the penalty too, it counts once.

**What changed on purpose**

| Compared with checkpoint H | Result |
| --- | --- |
| 83 teams from large Inventories | 37 change and 34 of them choose other weapons. Estimated damage moves by -28% to +0.5%, with a median of -8%. The 22 refusals keep their reasons |
| 840 stored personal requests | 20 of 121 teams change and 10 choose other weapons, by -15% to -6%. The 719 refusals keep their reasons |
| All of these | Every changed team has, or had, one of these weapons. Everything ranked before damage is equal. Required weapons all stay, and no copy is used twice |
| P4.0 | 13 answers of four elements change, each with one of these weapons. Four have less damage than the frozen answers and two less max HP. `CORRECTED` in `check_p40` pins them |
| P4.1 to P4.4.1 | Pass without a change |
| 139 Proven teams of all encounters | 17 show other totals, each with one of these weapons, such as 267% Normal ATK instead of 467% with three Heldenhymne. Pieces and order stay |

The lower numbers are the correction. The old ones counted boosts that part of the team never gets, or that cost HP nobody mentioned.

**Controls.** `medusiana_floatie_raises_atk_of_primals_and_the_mc` keeps the reviewed case on the real pack. `every_limited_or_costly_boost_of_the_pack_is_known` lists every weapon above by name, so another one in a later pack fails until someone has read it. `a_boost_for_a_race_counts_for_the_members_it_reaches` and its Proven counterpart cover Primal, mixed, multi-race, unrecorded and unreached parties. `what_cannot_be_placed_or_rated_gets_no_credit_and_is_said` covers the rest.

**Still open**

- A weapon whose boost isn't counted can still be chosen for its ATK or its other skills, with the notice.
- On Proven screens nothing says that a contribution was left out, so a total can look too low without a reason. That goes for boosts with a downside SIERO can't rate (17 totals) and for omitted, unsupported or unevaluated ones such as Supplemental damage without an amount. One notice for all of them is mandatory before the public alpha. It needs two things from the engine. Each total has to say whether it is evaluated (a real 0 included), incomplete or unavailable. Each contribution left out needs its weapon, effect and reason. The fields aren't designed yet, and the contract change needs UI/UX's agreement and the owner's approval.
- Checkpoint H's search limit remains. Of the 83 teams, 27 rank higher when their own weapons are required, next to 24 before, 18 of them with another main weapon. The largest difference is 21%, for light against Celeste, and is the same in H.

### J. Feasibility with penalties

An independent review of checkpoint I found a false `NoTeam` with Ancient Perseus. Rebuilt from its description, the case fails like this: with Godsworn Edge as the only source of double attack, owning two Ancient Perseus turned a working team into a refusal. The check whether a team can exist counted all owned weapons at once and took for granted that weapons only add. Since I, Haunt weapons take 10% double attack away, so spare copies nobody has to use pushed the total down. The section on I above is unchanged. Its unchanged refusals only show that the stored requests don't have this case.

**What changed**

| Place | Before | Now |
| --- | --- | --- |
| Whether a team can exist | All weapons with everything they do | Main hand and required weapons in full, others only with what they give |
| Recovery grids | Double attack was looked for in all weapons together. Filling the rest by ATK could undo it | Penalties are left out where possible, and the finished grid is checked again |
| Recovery when that isn't enough | Stopped there | Picks by double attack until the grid fits. With five Ancient Perseus required and every earth SSR weapon owned, a team is found where the answer was `SearchLimited` |
| Main hands in recovery | The strongest of each type stood for the others, even with a penalty | One for each type and penalty |
| Shortlist of the first search | A weapon that lowers HP or double attack could take the place kept for one that raises it | Only a weapon that raises it can |

No penalty, required weapon, encounter priority or budget changed, and no rule names a weapon. Pruning setups and front lines compares finished grids, so it never assumed that weapons only add. Leaving out weaker sets of sub summons is not sound with a penalty, as the qualification below shows.

**Controls**

- `an_optional_ancient_perseus_never_costs_the_team`: the rebuilt case with Nightmare Mobilizer, Euripides and Godsworn Edge, one to four spare copies, and none to nine required weapons. With Ancient Perseus required, each answer has to match an exact search.
- `penalties_agree_with_an_exact_…_search`: 144 requests for each element, before and after adding Haunt weapons and weapons that cut max HP. Every team and refusal has to match an exact search, and adding a weapon may never cost the team. Light has neither kind in the pack, so it compares ordinary weapons.
- `what_a_spare_weapon_takes_away_never_rules_a_team_out`, `recovery_makes_up_for_a_required_penalty_with_several_weapons` and `weapons_the_grid_cannot_do_without_take_away_in_full`: the same without the pack, for both kinds of penalty.
- With the old rule put back, the Ancient Perseus and recovery controls fail.

The exact search in these tests now also tries the strongest sub summons in the stat slots. Before, it could call a team impossible that the engine had found.

**Still open**

- The check counts all useful weapons at once, however many slots are open. With a penalty required and too few slots to make up for it, the answer can be `SearchLimited` although nothing works.
- Recovery isn't exhaustive with open slots, so `SearchLimited` can also hide a team that exists.
- The two findings below, corrected in K.

### Adversarial same-provider qualification of J

**Recommendation: Hold.** Assessed: `426bb92`, with the speed evidence of `96ce453`. The assessment was done by the same provider that wrote J, trying to prove it wrong. Independent cross-provider review is still to come. The implementation wasn't changed.

J's own case is fixed, and the check whether a team can exist was never wrong in these controls. The search after it still loses teams in two ways, so two conditions of J aren't met: `NoTeam` only when no team can exist, and owning more never costs the team. Both came with the penalties of checkpoint I.

**1. A stronger sub aura gives a false `NoTeam`.** The search only keeps the strongest set of sub summons. The aura doesn't change the penalty, but it raises what the penalty is taken from. If that turns double attack from off to on, the engine reads some charge attack teams as normal attack teams, which then miss an encounter requirement. The set without the aura was dropped, and nothing marks the search as limited.

| | |
| --- | --- |
| Encounter | Colossus Ira Omega (Impossible), Automatic, class `150301_sw` with Just the Cure, friend Europa at 4 stars |
| Characters | Silva `3040049000`, Lucio `3040286000`, Yodarha `3040064000`, Romeo `3040098000`, Diantha `3040129000` |
| Weapons | Ain Soph `1040018700`, Froststar Staff `1040415200`, Arvess Demiclone `1040215900`, six Pistolet Fleuri `1040518600`, Blue Lightning `1040023200` as main hand |
| Summons | `2040429000`, `2040225000`, `2040417000`, `2040444000`, `2040293000`, `2040340000` |
| Result | A charge attack team. After adding Wamdus `2040413000`: `NoTeam` with eight or nine required weapons, `SearchLimited` with three or none. With the sub aura slots off, the team is back |

The team without Wamdus equipped stays legal, so the refusal is wrong. Checkpoint I does the same.

**2. Recovery skips its own grids when few characters have readable tools.** If fewer than three do, the first search stops before it looks at weapons. Recovery then adds others but doesn't build the grids that avoid penalties, because it only does so after a limited search (`again == Some(true)` in `composition.rs`).

| | |
| --- | --- |
| Encounter | Leviathan Mare Omega (Impossible), Normal Attack, class `110301_sw` with Just the Cure, friend Godsworn Alexiel at 4 stars |
| Characters | `3040084000`, `3040158000`, `3040257000`, `3040302000`, `3040483000`, `3040579000` |
| Weapons | Ancient Perseus `1040803500`, `1040619000`, `1040900100`, `1040300800`, `1040313600`, `1040316400`, two `1040217900`, `1040020600`, `1040705500` |
| Summons | `2040018000`, `2040036000`, `2040168000`, `2040241000`, `2040328000`, `2040342000`, `2040374000`, `2040401000`, `2040406000` |
| Result | A normal attack team. After adding a second Ancient Perseus: `SearchLimited`, with nothing required too |

`50baebd`, before the penalties, keeps the team. Checkpoint I answers `NoTeam`. J only turns it into `SearchLimited`. With that one condition changed in a scratch copy, the team comes back and so do all 49 others lost in the same run. The change doesn't solve the first finding.

**Independent controls.** These use a search written for this assessment that tries every main hand, grid, main summon, set of sub auras, reserve passive and front line. It shares the evaluation of a single grid and team with the engine, and nothing of the search.

| Control | Result |
| --- | --- |
| Random small Inventories in all seven encounters, growing by weapons, summons and characters | 18,500 answers, none wrong |
| Inventories with double attack close to the penalty, five encounters | 17,368 answers. Five false `NoTeam` from two Inventories, 12 `SearchLimited` that hide a team. Six growing Inventories lost their team |
| Few or no required weapons with spare penalty weapons | 2,616 answers. 103 `SearchLimited` that hide a team, all from finding 2 and only with fewer than three characters with readable tools |
| Larger Inventories, up to every weapon, summon and character of the element | No team lost. 1,631 full searches of parts of refused Inventories found nothing either |
| Encounter requirements, read from each character's own data, and the first three priorities against every option | Met by every team. Best possible in all 170 compared |
| Owned copies, no copy twice, required weapons in sub slots, five different characters | Held for every team |
| Two swords with stated skills in fire | 750 answers match, never two in a grid |
| ATK, HP and double attack of 21,000 grids added up by hand, with boosts for races and specialties and 39,925 penalties | All match once the limits of 75% double attack and 70% HP cut are applied |
| Penalty weapons at every star and skill level that can be recorded | The penalty counts in all 9 states the engine can use. The other 941 have no values and stay unusable |

**Reused evidence.** All 192 core tests pass again on the approved pack. The P4 replays, `check_p51c`, `check_p53`, the 864 requests of J and the 945 stored requests weren't repeated, because the code is the same.

**Speed.** The numbers of J support its limits for ordinary requests. Growing Inventories, which J hadn't measured, took 105 ms at most with every item of the element owned twice, in a test build.

**Limits of this assessment.** Both searches share the evaluation of a finished team, so an error in it would go unseen except where it was added up by hand. The random Inventories aim at the thresholds, so their failure rates say nothing about how often players would see this.

**Needed before J can pass:** keep a set of sub summons without the aura where a penalty is in the grid, or call the search limited, and let recovery build its grids whatever stopped the first search. Both cases above become permanent controls. K does this.

### K. Weaker boosts and recovery

Corrects the two findings above, in `805e631`. J's check of whether a team can exist, the required weapons, the encounter priorities and the penalties are unchanged.

**Sub summons.** More boost to weapon skills isn't always better: next to a penalty it decides whether a grid has double attack. If an owned weapon has such a penalty, or a double attack skill that needs a certain boost, the search now also has the sub summons that go with every weaker boost, down to the weakest. That includes the stat slots, where a summon like Wamdus can end up for its ATK. They are only compared in grids where the boost decides about double attack, and have a budget of 4,096 of their own. If it runs out, the search counts as limited. Recovery now looks for grids without double attack at the weakest boost instead of the strongest.

**Recovery.** If the first search ended before it got to the weapons and the second had to leave some out, a third builds the grids for each attack route. If the second left nothing out, its `NoTeam` stands.

**Controls**

- `a_stronger_sub_aura_never_costs_the_team`: finding 1 with none to nine required weapons, with Wamdus for an aura slot, for a stat slot, and with the aura slots off. The rank may not drop either.
- `few_readable_characters_still_get_the_grids_without_penalties`: finding 2 with up to three spare Ancient Perseus. Without a source of double attack the answer stays `NoTeam`.
- Both fail on J.
- The independent search of the qualification, with the seeds that had found the failures and new ones: 18,144 answers, none wrong. The 62 `SearchLimited` among them are all cases where nothing works.
- After adding a booster, the rank held in 5,429 of 5,430 comparisons. The other one has 1.1% less of the damage number with equal encounter priorities, and is the same in J.

These controls come from the same provider as the correction. Independent cross-provider review is still to come.

**State:** provisionally accepted by the owner on 2026-12-24, on the adversarial qualification from the same provider, the permanent controls, the historical replays and the measured speed. The documented limits of the bounded search are accepted for this milestone. Independent qualification by another provider is deferred, not done.

### Equipment Stage 1 integration

**Promoted on 2026-12-24**, authorized by the owner. The approved catalog is now `771870c8f9011e6c5c1e4350656eeb866fdea46f884e15ca8514fb0d1ae42c2e`, and the branch came to `main` at `b270f2d` in the same step. The digest was checked before and after. The previous catalog `e1d09917…` is kept with its records in `pipeline/out/equipment-stage1-promotion/rollback`. The pinned P4 inputs are unchanged. "Previous catalog" below means `e1d09917…`.

Qualifies the equipment candidate `d596d4ff85492e88b84d6b4ca1a54432d36d2ae3f8b9fb5562cd221390bda753` (built from `c7d91f8`) with the engine of checkpoint K.

**Restamped candidate.** `771870c8f9011e6c5c1e4350656eeb866fdea46f884e15ca8514fb0d1ae42c2e`, built offline from `7909148` with the same saved sources and stamped 2026-12-24T06:15:50Z. This is the promoted file. Compared with `d596d4ff…`:

- All 55,939 rows of the 20 other tables are identical, with their IDs and order. Only `built_at`, `pack_version` and the time inside `composition` and `raid_info_contract` differ.
- The 945 stored requests, 139 Proven teams and 42 app results give the same answers apart from the stamp. The varying explanation under "Found on the way" isn't part of that.
- All 194 core tests and 136 pipeline tests pass on it.

So the results below, measured on `d596d4ff…`, hold for it too.

**Build safeguards.** A pack build now fails if one of the 25 withdrawn effects is back or if a condition has a marker that only the engine may derive (`guards.py`). The previous catalog fails the same check.

**Data.** Same schema 8 and the same tables, except `effects` (18,616 rows become 20,079) and the build stamp. No new stats, groups or internal markers.

**Expectations**

- At least 156 "when main weapon" and 133 "MC only" effects.
- The 25 withdrawn effects are listed by record, and none may come back. The previous catalog fails this test, as it should.
- Asclepius Rod is no longer among the weapons with a limit on who benefits. Its healing rows came from a picture without a size and are withheld.

**What changes for teams.** The same engine answered the 945 stored requests with both packs. Every change involves a weapon or summon whose data changed.

| | 105 large Inventories | 840 requests |
| --- | --- | --- |
| Teams / refusals | 83 / 22 in both | 121 / 719 in both |
| Other weapons | 57 | 23 |
| Same weapons, other damage number | 23 | 64 |
| Unchanged | 3 | 34 |
| Rank before damage lower | 0 | 0 |
| Damage number | -11.5% to +44.7%, median +8.2% | 0% to +24.5%, median +2.8% |

- 12 refusals count one usable weapon less, Last Storm Lance. The rest are the same.
- Of the 57, the previous weapons rank lower with the new data in 47. In 9 they rank higher and the bounded search missed them: 8 by up to 2.9%, one by 21% (earth, half of everything, Normal Attack). That one is the -11.5% above. The other way round, the previous catalog misses 8 of the candidate's grids, by up to 26.6%. So the candidate doesn't make these misses more common for personal requests. Sample teams are under "Found on the way".
- In the last of the 57, Aetherial Bow can't be used any more (-1.3%).

**App results.** Of the 42, the 21 on the pinned P4 pack are the same. Of the 21 sample teams, 8 have other weapons and 13 other values. `check-presentation` passes on all 42.

**Proven teams.** The same 139 teams in the same order. The totals of 105 change, 169 values in all, and each one traces to a changed row of an equipped weapon:

| Total | Change |
| --- | --- |
| Supplemental | Gone from 63 teams, new in 4 |
| Critical | New in 23, higher in 12 |
| Normal ATK | Higher in 30, lower in 1. The largest goes from +166% to +310%: three Executioners with 12% each, under a 300% aura |
| Triple attack, double attack, damage cap | Higher in 21, 7 and 8 |

The lost Supplemental comes from Grand weapons like Harmonia ("Supplement light allies' DMG"). The previous catalog gave them the numbers of the boostable Pact skills (4,700 to 7,000) because of the name. Those were wrong for these six, see below. The game still has that effect. Proven screens don't say so yet, and a missing total must not be read as none.

**Supplemental damage of the six Grand weapons.** Data Engineering acquired their pages after the candidate was built (`pipeline/out/equipment-assessment/pact-pages/EVIDENCE.md`). It applies to Piercing Galewing, Gospel of Water and Sky, Pain and Suffering, Crimson Scale, Pillardriver and Harmonia.

- **Stated on all six pages:** 1% of the foe's max HP with a damage cap of 50,000. Copies stack up to 100,000, a limit shared with Hollowsky weapons. Damage amplification applies.
- **Inferred, not stated there:** summon auras don't boost it, and it doesn't grow with skill level.
- **Not in the catalog.** One number can't represent it: it depends on the foe's max HP, which isn't published for every encounter, and has a shared limit. It needs an agreed representation, engine support and a review of its own. Until then the value is known but not evaluated, which isn't the same as none.

**Weapons that can no longer be used.** Eight SSR weapons were usable only because a wrong or incomplete effect made their skills look readable. SIERO leaves them out now. Why differs:

| Weapon | Skill | Why |
| --- | --- | --- |
| Sealed Claustrum | Lessens Dark damage | **Source:** no amount in any saved page |
| Architect Frame | Chance of a random buff | **Source:** no amount in any saved page |
| Plasma Ripper | Chance of stacking double and triple attack | **Source:** no amount in any saved page |
| Last Storm Lance | Double and triple attack that grow each turn | **Runtime:** a saved table has the values up to turn 10. SIERO can't evaluate growth by turn, and the previous catalog had one flat double attack value |
| Mysterian Holy Scepter | 15% charge attack damage for staff allies | **Runtime:** the value is in the candidate. SIERO can't apply a specialty condition to this effect |
| Gotle Bell Cane | 5% EXP | **Runtime:** the value is stated. SIERO has no effect for it, and a skill it can't represent rules the weapon out |
| Aetherial Bow | 10% debuff success for the MC | **Runtime:** the same |
| Sharom Bow | 2.5% debuff success | **Runtime:** the same |

"No amount in any saved page" says what we have. It doesn't say that the amount is unpublished. No screen names either reason yet. That isn't visible while generated teams use the test inventory, and is needed before they use the player's Inventory.

**Found on the way.** Neither comes from the new data. The sample search is corrected in checkpoint L below, the varying explanation in checkpoint M.

- **Sample teams miss better grids.** The generated teams in the app use a simpler search than personal ones: eight slots by weapon ATK, the last two from a shortlist with one weapon per stat, and no swaps afterwards. With the new data, weapons with more ATK also list double or triple attack and take the shortlist place of better ones. Of the 21 sample teams, Celeste (all three strategies) and Leviathan (Normal Attack) show a 14% to 27% lower damage number than on the previous catalog, while their old weapons would now rank higher by 28% to 108%. Yggdrasil misses 2.6%. The encounter priorities are equal. The swaps that personal teams already get, tried in a copy, find all of these. They also raise the damage number of all 21 on both catalogs, by 24% to 1,064% on the new one and 15% to 486% on the approved one, for about 25 ms more per team (p95 142 ms). They change a pinned P4.0 result when switched on everywhere, so this needs a checkpoint of its own.
- **One explanation varies.** Black Dragon's Maw has two skills with 18% ATK, one of them with a cost SIERO doesn't rate. The engine reads the slots of a weapon in random order, so the explanation sometimes names the wrong one as counted. Team and totals stay the same. The previous catalog does this too.

**Checks on the candidate**

| Check | Result |
| --- | --- |
| Core tests | All 194 pass |
| Pipeline tests, withdrawn effects | 131 pass, 25 of 25 absent |
| Independent exact search over the seven encounters | 16,450 answers, none wrong. 17 `SearchLimited`, all where nothing works |
| After adding a booster | Rank held in all 1,069 comparisons |
| ATK, HP and double attack of 21,000 grids by hand, with recipient limits and 40,000 penalties | All match once the -70% limit on HP cuts is applied |
| Haunt | -10% double attack is in the pack now and counted once |
| `check_p51c`, `check_p53`, `check_composition` | Pass |
| Result fields and types | The same. `debuff_resistance` now occurs, and the interface has words for it |
| p95, previous catalog and candidate | Everything 119 and 154 ms (limit 250), mixed 38 and 37 ms (limit 100), one or two required Haunt weapons up to 103 and 97 ms |

The engine code is the one of K, so its P4 replays still hold. They run only on the pinned pack, which is unchanged.

**State of the integration**

- **Data Engineering** confirmed the candidate and its source, and rebuilt the same rows from the merged code.
- **UI/UX** checked the app results and Proven teams on its screens at both sizes. Nothing blocks a promotion. The words for left out Supplemental damage go with the downside notice that is required before the public alpha.
- Independent qualification by another provider is still deferred, for the engine and for this integration.

### Checkpoint L: sample team search

The generated teams in the app now end their search with the same weapon swaps as personal teams (`swap_weapons`). One switch on the catalog, `swaps`, turns this on for personal and sample teams. There is no second search. The P4 inventories stay without it, because their results are pinned.

**Unchanged.** Sample inventory and its copies, characters, class, summons, main weapon, strategy and the nine encounter priorities of all 21 teams. All 945 stored personal requests and the 21 P4 previews give identical answers.

**Changed.** The other weapons of all 21 sample teams, five to eight of nine. The damage number is compared here with the previous search on the same catalog, and with what the app showed before the promotion:

| Encounter | Auto | Charge Attack | Normal Attack | Against the previous catalog and search |
| --- | --- | --- | --- | --- |
| Atum | +170% | +107% | +170% | +134% to +204% |
| Celeste | +1,064% | +501% | +1,064% | +417% to +747% |
| Colossus | +117% | +117% | +175% | +150% to +215% |
| Leviathan | +253% | +253% | +617% | +284% to +424% |
| Luminiera | +206% | +206% | +464% | +215% to +558% |
| Tiamat | +230% | +230% | +249% | +232% to +283% |
| Yggdrasil | +59% | +59% | +24% | +34% to +71% |

The damage number compares teams and isn't an estimate of damage in battle. The gains are this large because the old grids were picked by weapon ATK, with skills that the team's Omega summons hardly boost. Celeste on Normal Attack goes from 84.6% to 522.8% Omega ATK, from 6% to 75% triple attack and from 0% to 183% Stamina, with three Luminiera Bolt Credo, two Luminiera Saber Credo and a Luminiera Sword Omega. Stamina counts at full HP. Luminiera on Normal Attack now has 20% less max HP from its weapons, since HP only decides between teams with the same damage number.

**Still limited.** Swaps go one at a time and never change the main weapon. Searches started from other weapons still found a better grid for 9 of the 21 teams, by at most 3.8% and never with a higher encounter priority.

**Speed.** A sample team takes 117 to 122 ms at the median instead of 92 ms, and 170 to 190 ms instead of 113 to 131 ms at p95 (two runs each, taken in turns). A third run is left out because other load slowed even the unchanged previews. The slowest team is Celeste on Charge Attack, with a median of 179 ms instead of 113 ms and at most 215 ms in 21 runs.

**Checks.** All 195 core tests, P4.0 to P4.4.1 with `check_p44`, `check_p51c`, `check_p53`, `check_composition` and the presentation check on 42 results. No pinned value changed. The new test `sample_teams_are_no_worse_than_known_grids` holds the four missed Celeste and Leviathan grids and fails without the swaps. Independent qualification by another provider is still deferred.

**Accepted** by the owner on 2026-12-24, with the remaining misses of up to 3.8%. That closes the implementation scope of P5.3.

### Checkpoint M: the skill that counts is the one named

Black Dragon's Maw has two skills with 18% ATK. Inferno's Might counts. Inferno's Bloodshed doesn't, because SIERO can't rate its cost. In some runs the explanation had the two names the wrong way round.

**Cause: evidence selection.** The evaluation was right every time, and so was the order on screen. Skill names were matched to effects by stat and amount only, so with equal amounts the first one won. The order of a weapon's skills differs from load to load. Personal teams weren't affected, because they put the skills in a fixed order first.

**Correction.** A name now also has to match the limits in the skill's text, such as a cost. If none does, the amount decides as before. The evaluator, search and data are unchanged.

**Affected.** Two of the 42 app results: Tiamat on Auto and on Charge Attack. Seven SSR weapons have two skills with the same stat and amount. In three of them the skills also differ in what counts, and SIERO can't use the other two, Blossom Axe and Zhuque Lyrewings, in a personal team.

**Checks.** All 196 core tests, `check_p53`, 945 stored personal requests unchanged, and the presentation check on 42 results. Three runs of the 42 results are identical. Compared with checkpoint L only the names of these two skills differ. The new test fails on the previous code. The P4 replays weren't repeated, because the search and evaluator didn't change and the 21 P4 previews are identical.

### Verified

- After K, all 194 core tests, P4.0 to P4.4.1 with `check_p44`, `check_p51c`, `check_p53` and `check_composition`.
- After K, the 945 stored requests keep the same 204 teams and 741 refusals as after J. For the 840 that aren't from large Inventories, everything else in the result is the same too, except the policy version.
- After K, p95 with every SSR item is 142 and 119 ms and with mixed Inventories 33 and 39 ms in two runs on a quiet machine, next to 153 and 125 ms and 38 and 34 ms for J in the same runs. The limits are 250 and 100 ms. One single call took 233 ms. With one or two Haunt weapons required, p95 is up to 115 ms, and 106 ms for J.
- After J, all 192 core tests, P4.0 to P4.4.1 with `check_p44`, `check_p51c`, `check_p53` and `check_composition`. The new controls also pass on the Equipment Stage 1 candidate, read-only.
- After J, 840 stored requests and 105 from large Inventories give the same answers as after I: the same 204 teams with the same weapons and priorities, and the same reasons for all 741 refusals.
- After J, p95 with every SSR item is 173 and 141 ms and with mixed Inventories 52 and 44 ms in two runs on a quiet machine, next to 211 and 186 ms and 62 and 51 ms for I in the same runs. The limits are 250 and 100 ms. One single call took 258 ms, and 316 ms for I. J does no less work than I, so its lower numbers are variation between runs. With one to five Haunt weapons required, recovery included, no call was above 145 ms.
- After I, all 181 core tests, P4.0 to P4.4.1 with `check_p44`, `check_p51c`, `check_p53` and the presentation check on 83 results.
- After I, p95 with every SSR item is 123 and 153 ms and with mixed Inventories 36 and 50 ms in two runs on a quiet machine, next to 116 and 30 to 36 ms for H in the same runs. The limits are 250 and 100 ms, and no single call was above 206 ms. With other work on all cores, p95 with every SSR item was 297 ms, and 280 ms for H.
- At H, all 172 core tests, including the ones that need the pack. The P4.0 to P4.4.1 replays pass on the pinned pack.
- `check_p51c` on 315 personal requests, with ownership, legality and both new rows checked against the pack.
- [`check_p53`](../pipeline/tools/check_p53.py) on the seven encounters with hand-written numbers: two copies of a Grand weapon at different skill levels, a sword with stated skills, at most one sword, and an Omega summon owned at 4 stars and borrowed at 3.
- After H, p95 with every SSR item is 106 ms and with mixed Inventories 33 ms, next to 60 and 22 ms for G in the same run. With nearly every core busy, H stayed at 215 and 60 ms or less in two paired runs.
- After G, p95 with every SSR item was 84 ms and with mixed Inventories 30 ms, while other tests ran.
- After F, p95 with every SSR item was 55 ms and with mixed Inventories 18 ms.
- Before E, p95 with every SSR item was 38 to 75 ms, next to 39 to 59 ms for the accepted P5.2 build in the same run. The limit is 250 ms. Mixed Inventories had 26 ms, with a limit of 100 ms. Nine locked weapons had 26 to 36 ms.

### Limits

- **Required or optional upgrades:** not part of P5.3. [P5.4](#p54-worth) says it for weapons and own summons.
- Weapons and ordinary summons have values for their highest stage only. What transcendence adds is left out.
- Two uses of the summon evidence go beyond what its approval names, and need mine: ATK of an owned copy at an exact confirmed level, and keeping the values with the engine instead of the pack.
- The Inventory can't record a sword's skills, so only a request can state them. The interface has no input for it.

Yngwie's charge attack depends on Tough Guy mode. The condition comes from a marker in the ability data, never from a rule for one character in the engine. The corrected ability data (`609c8c8` on `engineering/ability-normalization`) is integrated with the character mechanics in P5.5. `party.rs` [reads such conditions](#p55-scope) since P5.5. P5.5 also has to assess whether other characters have charge attacks of a mode stored without it. Only Yngwie was checked.

Not part of P5.3: what one piece of equipment is worth (P5.4), character and encounter mechanics (P5.5), the missing ability rows, catalog promotion and interface work.

## Progression and readiness

Resolve confirmed ownership and physical copies from the read-only Inventory snapshot. For an owned character, weapon or summon with no progression observations, ordinarily assume its applicable maximum supported progression. Missing routine observations alone must not exclude an otherwise evaluable asset. For partial observations, fill only compatible gaps using validated rules. Preserve explicit lower states for current readiness and evaluate upgrades separately.

Use a coherent, mechanically validated profile. Never infer unsupported effects, selectable configurations, independent unlocks or account capabilities. Keep assumptions visible, separate from observations and out of storage. Preserve unknowns and conflicts. An incomplete projection cannot become a confirmed P4 fixture.

## Selection and evidence

Rank supported compositions using owned assets, including meaningful progression potential. Fewer upgrades alone must not displace a mechanically stronger recommendation. Show a confirmed-current alternative only when it offers a meaningful difference. Keep missing items and additional copies outside the owned composition. Identify borrowed support separately and disclose hypothetical availability.

Report assumptions, necessary upgrades, beneficial improvements and unresolved readiness independently for the relevant asset or copy. Establish necessity against the composition's requirements. A score gain alone proves no requirement. Label the lowest verified sufficient state as such unless lower states have been ruled out. Progression potential establishes neither immediate usability nor a raid clear.

## Delivery order

- P5.1a — Neutral snapshot resolution. Accepted.
- P5.1b — Confirmed mechanical resolution and explicit progression assumptions. Accepted.
- P5.1c — Headless personal recommendations. Accepted.
- P5.2 — Evaluation transparency, completeness and presentation safeguards before substantial mechanical expansion. Accepted.
- P5.3 — [Equipment correctness, progression and summon expansion](#p53-equipment-and-progression). Implemented, waiting for independent review.
- P5.4 — Individual equipment reasoning, alternatives and upgrade requirements. [Implemented](#p54-status), waiting for independent review.
- P5.5 — Character, class and encounter intelligence, including [owned character alternatives](#owned-character-alternatives-p55). [Scope and order](#p55-scope).
- P5.6 — Integrated desktop and personal Inventory qualification.
- P5.7 — Progression Advisor: [unowned characters](#unowned-character-suggestions-p57) and [equipment](#equipment-suggestions-p57). Required for the first public alpha. Implementation needs its own authorization.

Also required before the first public alpha: [Dark Opus and artwork](#pre-alpha-opus-artwork). [Archangels, off-element summons and Ultima](#pre-alpha-contributions) and [my feedback of 2026-12-26](#owner-feedback-1226) are in the same backlog, and so are [community recognition feedback](#pre-alpha-feedback) and the [fresh start](#alpha-reset). It doesn't hold up P5.4.

<a id="pre-alpha-opus-artwork"></a>
## Dark Opus and artwork before the public alpha

A backlog, not a current assignment. Starting on it, merging and releasing each need their own authorization.

**Artwork completeness (Data Engineering)**

- The correct artwork for each progression and transcendence appearance of the Dark Opus weapons.
- Artwork for all Ultima weapon variants.
- Artwork that depends on progression is mapped to the right state of the equipment.
- Where another appearance affects screenshot recognition, this is coordinated with Collection Recognition.

**Dark Opus mechanics (Data Engineering and Team Building Engine)**

- Enhanced variants of the existing selectable skills that transcendence unlocks are verified and supported.
- So are the additional skills that only a transcended weapon can have.
- Progression requirements, effect sizes, applicability and relevant interactions are represented correctly.
- The skills a player can choose from match the actual progression of the weapon.

Findings come from reliable sources and become verified mechanical contracts. [Dark Opus](#b-dark-opus) has what is supported today.

<a id="pre-alpha-contributions"></a>
## Archangels, off-element summons and Ultima before the public alpha

From my review of the P5.4 build on 2026-12-25. A backlog, like the one above. None of it asks for a preference: an Archangel or an Ultima is chosen only if what it does makes the team better. The numbers are from invented Inventories on candidate e3352b76.

**Archangel characters: missing coverage ([done in P5.5](#p55-scope))**

What I found then:

- Michael, Gabriel, Uriel, Raphael, Sariel and the light Sandalphon (3040515000) have a passive of 20% to four kinds of weapon skill, also as a sub ally. SIERO ignores it. `composition.py` reads such a passive only if it names a single kind. The 10% ones of Chichiri, Uruki, Shushuku, Ami, Pijiu and Koku name one, so they count. The pack has them in its composition facts, not as `effects` rows, and the approved catalog has them too. Chichiri's was worth 3.0 to 6.4% ATK in three Fire Inventories, and she was picked in all three. Sandalphon's text also says "skill effects" instead of "weapon skills".
- In a trial with only the Omega part of these passives added, on Inventories with many Omega weapons, the Archangel was a sub ally in 16 of 18 teams, up from none. ATK changed by -0.2% to +11.6%, and rose in 15.
- The other three kinds are Normal weapon skills. The engine has no path from a character to those yet.
- The passive counts only for sub allies. "Takes effect even when" the character is a sub ally means that it also works in the front row, where SIERO gives nothing for it.
- Only the strongest passive counts. Whether Michael's 20% and Chichiri's 10% add up needs a source. Data Engineering checks this and the front row when the work starts, and proposes one entry per passive with one value and a list of kinds, so that no passive counts once per kind.

**Archangel summons: read, but little effect on the ranking (engine)**

- The sub aura of the six with 4 stars, 15% damage cap for their element, is read, limited to that element, and only the strongest counts.
- The ATK forecast is a value before damage caps. A cap decides only whether the equipment supports a mixed plan, so 15% more cap never shows as a gain. In an ordinary sub slot the summon competes by its ATK alone.
- **Requirement:** damage caps must eventually influence the ranking, not only be recognized and shown. That covers Archangel summons, Ultima weapons and other equipment that raises a cap. It needs the damage a team actually reaches, because a higher cap helps only a team that reaches it. No milestone is set yet. [What it has to tell apart](#equipment-explanations) is recorded separately.
- Until then the interface says with every comparison that the ATK estimate doesn't count damage caps.

**Agni in an Earth team: correct**

- An ordinary sub slot gives the ATK of the summon, whatever its element, and Agni has one of the highest. At 5 stars it was in the first of these slots in 19 of 20 teams of other elements, never as the main summon. Leaving the slot empty cost 7.2 to 10.1% ATK, the best other summon mostly 1 to 2%.
- What was wrong is the picture: every summon had the team's element icon, so Agni looked like an Earth summon. Fixed in the interface (3a787a7).
- The interface should say that such a summon gives only its ATK and that its aura does nothing there.

**Sword of Valorblaze or an Ultima: justified by what SIERO counts, but incomplete**

I compared a skill level 15 Sword of Valorblaze with each of the ten Fire Ultima weapons at skill level 20 in five Inventories, with Dominion, Aggressio and Impetus.

| | Sword of Valorblaze | Ultima |
| --- | --- | --- |
| Amplified damage, only the highest counts | 23% | 25% |
| ATK | Normal, raised by the main and support aura: 35 to 38 points in the teams I looked at | 35%, only for users of its weapon type |
| HP | Raised by the aura too | 20%, only for the same users |
| Cap of normal attacks | None | 10%, not compared |

- 43 of 50 teams took the sword and 7 the Ultima. None took both.
- Putting the Ultima in place of the sword cost 4.4 to 12.9% ATK if nobody in the team uses its weapon type, and 0.1 to 9.0% if someone does. The party's weapon types decide.
- The cap of the second skill has no part in this, for the reason above. In a team that reaches its cap the Ultima can be the better one, and SIERO can't tell.
- P5.4 shows this comparison if the Ultima is among the three best alternatives.
- **The case this came from:** Tiamat Aura Omega (M3), strategy Auto, an Earth Ultima Sword with Gladius Rubell, Scandere Facultas and Fulgor Impetus. I compared the two swords in 38 invented Fire teams with the other weapons fixed, the Ultima at skill level 20 and the sword at 15:

  | Sabre users among the three front characters and the main character | Teams | Chosen | ATK with the other sword instead |
  | --- | --- | --- | --- |
  | None | 9 | Sword of Valorblaze | -0.9 to -8.8% |
  | One | 7 | Sword of Valorblaze | -1.9 to -5.1% |
  | Two | 2 | One each | -2.4% and -0.7% |
  | Three | 19 | Ultima | -2.9 to -6.8% |
  | Four | 1 | Ultima | -11.1% |

  - **Element:** the Ultima's skills name no element, so all of them count in a Fire team. Its ATK counts in full (3,807 against 2,980).
  - **Proficiency:** Rubell gives 25% ATK and 20% HP to sabre users only. The sword's Majesty gives 12% Normal ATK and HP to every Fire ally, raised by the auras to 12 to 46 points.
  - **Amplification:** 25% against 23%, and only the higher counts. That is 1.6% more damage.
  - **Cap:** Facultas raises the cap of skill damage by 50%. SIERO doesn't count it. It can only matter in a team whose skills reach that cap, and it does nothing for normal or charge attacks.
  - **My own team,** rebuilt from two screenshots, not from the Inventory: Street King, Kyojuro Rengoku, Naoise and Cain, with Triple Zero and a friend's Colossus Omega. Nobody in it uses a sabre, so Rubell gives nothing. SIERO chose the same ten weapons again. With the Ultima in place of the sword, ATK is 7.5% and HP 12 points lower, whatever the Ultima's skill level is. Dominion instead of Rubell changes nothing.
  - So the choice is justified by the estimate before caps. **The limit of that:** the more the team's normal attacks reach their cap, the less the sword's 12% Normal ATK is worth, while the Ultima's 1.6% from amplification stays. In a team fully at its cap the Ultima would be slightly ahead, and skills at their cap would gain from Facultas too. SIERO can't tell yet whether this team gets there. That is the damage cap requirement above.

<a id="equipment-explanations"></a>
## Explaining equipment choices, and damage caps

On the roadmap, not a current assignment. No finished milestone is reopened for it.

**What an explanation has to answer (P5.4 presentation and later interface work)**

The comparison of [Sword of Valorblaze with my Ultima Sword](#pre-alpha-contributions) is the reference example for the reasoning, not a rule for these two weapons.

| Question | In the example | What the engine gives today |
| --- | --- | --- |
| Why does this piece help this composition? | 12% Normal ATK and HP reach every Fire ally | `worth.without`, and the evaluation of the selected piece |
| Why not the owned alternative that looks stronger? | 7.5% less ATK with it | `worth.alternatives`, but only for the best three |
| Which of its skills apply, and which don't? | Rubell gives nothing, because nobody uses a sabre. Impetus counts. Facultas isn't evaluated | Only for selected pieces. An alternative lists its skills without saying what each did |
| When would it be preferable? | With allies who use a sabre, or in a team at its damage cap | Nothing |

- Three things stay apart: what SIERO evaluated as better, what could be better under a stated condition, and what SIERO can't evaluate yet.
- The short explanation comes first. The mechanical evidence is there on demand.
- A conclusion from an incomplete evaluation is never presented as definitely better in combat.
- The two missing engine parts, the skills of an alternative and the conditions, need fields. I design them with UI/UX, and they are approved before either side builds them. Damage caps in the ranking come first.

**Damage caps in the ranking**

- **Data Engineering's findings** (2026-12-26, private report `pipeline/out/damage-cap-research/REPORT.md` with pages and revisions). They come from gbf.wiki, which cites community tests, not from the game's publisher.
  - Weapon skills raise the damage cap by at most 20%, and "damage cap (Special)" by another 20%. Archangel sub auras, buffs and support skills add on top.
  - Damage Cap Penetration comes from what weapon skills have above such a limit. Below 2% excess it is nothing, then 1% gives 0.5%, up to 20%. It softens the reduction beyond each threshold and doesn't move the thresholds or hard caps.
  - At the last threshold of a normal attack, with 20% cap, the full 20% penetration is worth 6.5% more damage. Below the first threshold neither is worth anything.
  - Not stated: whether general and Special excess add up, whether penetration applies to skills and charge attacks, and how it meets the extra reduction of skill damage. The two formula pages also describe amplification differently.
- **The engine today, checked:** `engine.rs` adds the damage cap from every source and trims the sum at 70%. It has no limit of 20% for weapon skills and no penetration, so weapons above 20% count too much. In 24 generated teams, 9 had 21 to 23% apart from sub auras.
  - The order of generated teams doesn't depend on the amount. It only asks whether there is any cap, for a mixed plan. The total shown is too high in such teams.
  - Neither does the order of the 778 proven teams. Their damage estimate would use the amount, but none of them has one in either catalog. Their orders are the same with a limit of 20%.
  - So only the damage cap totals shown in Details can be too high, for generated and proven teams.
  - Keeping general and Special apart needs a field in the pack, agreed with Data Engineering first.
- **Decided on 2026-12-26:** the limits, Overskills and the part damage caps play in the ranking are built together, in the planned damage cap implementation. There is no separate milestone or catalog revision before that.
  - **Until then** the total reads "DMG cap (incomplete)", agreed with UI/UX: in Details and in the short summary of the grid, for generated and proven teams, and in the comparison of two pieces. Details also says what is missing.
    - Counted for generated teams: weapon skills, the main and support summon, and the strongest sub aura. For proven teams: weapon skills and the first two summons, without sub auras.
    - Left out for both: support skills and buffs of characters and the class, the 20% limit, Overskills and penetration. So the real value can be lower or higher.
    - UI/UX built it in `669fc84` and `35ccdbf` on `engineering/equipment-reasons`. It comes with the next review build. The mark goes away when the engine applies the limits, so the implementation has to tell UI/UX.
    - Single contributions don't get the mark. Charge attack, skill and chain burst caps have no total. The engine's fields and labels stay as they are.
  - **Regression case:** `weapon_skills_raise_the_damage_cap_by_at_most_20_percent` in `engine.rs`. Weapons with 15% and 8% have to give 20%, and 35% with a sub aura of 15%. The engine gives 23% for the first today, so the test is ignored until the implementation. Its 3% excess is also the first case for penetration.
- **The engine then counts the real marginal benefit** for the composition and the encounter. It tells apart a team that

  1. struggles to reach the cap it has
  2. gains from a higher cap
  3. gains from going past the limits of weapon skills through Damage Cap Penetration
  4. gains more from another offensive modifier or from utility
- A damage cap is neither undervalued nor a priority in every case.

No comparison is hardcoded, no equipment is preferred, and no usual order of progression is enforced.

<a id="owner-feedback-1226"></a>
## Owner feedback of 2026-12-26

From my test of the review build `238f13b`. These points go into the existing milestones and the pre-alpha backlog. No finished milestone is reopened, the alpha scope doesn't grow, and none of it asks for a preference or for community teams to be copied. Data Engineering verifies the mechanics first.

**Summon configurations as a whole** (engine, after the verification)

- Double Omega, double Primal and one boosted aura with another summon are compared for the composition, its weapon skills and the encounter. None of them is the default, and neither is a popular support summon.
- Reaching a threshold can make another summon worth more than more amplification. Being above it doesn't make more amplification useless.
- **Today:** skills with a threshold, such as 280%, already switch on by the boost the team reaches, and every compared pair of main and support summon is judged with it. The boost is the larger of Normal and Omega. It adds the summons, sub auras, weapons up to their limits, passives of characters and the encounter's own boost.
- **Verified on 2026-12-26:** the encounter's boost counts toward such a threshold. gbf.wiki says so for the six Omega III raids, for Omega skills of the superior element: "This counts towards weapon skills that have a conditional boost amount." Nobody checked it in the game. Normal and Omega never add up to reach it. `a_skill_that_needs_280_percent_counts_from_exactly_there` holds 279% and 280%, both kinds apart, the passive of a character and a raid without the boost.
- SIERO counts the encounter's boost only with a weapon of the raid's family in the grid. Whether the game needs one isn't stated, so this can understate a team.
- **Open, required before the public alpha:** the reasoning doesn't say yet when a skill is on only because of this encounter's boost. I deferred it until after the requalification of 2026-12-26. The proposed field, on every effect with such a threshold, is `threshold: { needed, reached, without_raid }` in percent. `without_raid` is a value of its own, because the larger of Normal and Omega counts and the encounter raises only one of them.
- **To verify:** whether Odious boosts count, which weapon families have other thresholds, and what fully transcended Lucifer is chosen for. Until then an Odious boost never switches a skill on.
- **Limit today:** a grid keeps two main summons, and what a summon does besides ATK, HP and weapon skills is mostly not compared.

**Sub allies (P5.5 and later)** kept apart as

| Kind | Today |
| --- | --- |
| Support that works from the back | Boosts to weapon skills and charge bar at battle start. Nothing else |
| A benefit when the character moves to the front, such as Evokers | Not evaluated |
| A replacement strategy for one encounter | Not evaluated |
| Another sub ally with more marginal value than more amplification | Can only be found once its support is evaluated |

- The 20% and 10% characters get no priority, and Evokers don't replace them automatically.
- Sacrificing a character on purpose is an advanced strategy for one encounter. SIERO never presents it as generally good or certain without evidence for the mechanic and the encounter.
- The alpha needs neither a full turn simulator nor complete support for the hardest encounters.

**Character suggestions** stay in three groups: owned ones that are available now, [unowned ones](#unowned-character-suggestions-p57) that would be a real improvement (P5.7), and situational ones with another use instead of more damage. The first group exists since P5.5. It already lists alternatives that are weaker in one thing and better in another, but doesn't label them as situational. Unowned ones never replace what the Inventory allows. No tier lists, and nothing that encourages spending.

**Drawbacks** (Odious weapons first, then all equipment and characters)

- Odious weapons are considered if the player owns them. Their strength alone is no reason. Survivability, pressure of the encounter, negative modifiers and mitigation count too, and whether the team can bear the drawback.
- If SIERO can't evaluate a material downside, it says so and doesn't present the recommendation as clearly better.
- **Today:** cuts to max HP and to double attack count. A boost that comes with another downside isn't counted, and a notice names the weapon. **Gaps:** HP comes last in the ranking, so more ATK always wins over it, whatever the encounter does. Odious Exalto, Stamina and Enmity aren't supported. [Drawbacks of single copies](#b-drawbacks) are said, not rated.
- How much HP or safety an encounter asks for needs evidence and a decision on the ranking. That is a proposal for me to approve, not something to change on the side.

<a id="pre-alpha-feedback"></a>
## Optional community recognition feedback before the public alpha

A requirement, not a current assignment. The way it works is proposed for approval when the alpha is prepared, and nothing is built before that. It builds on the local feedback of the screenshot import.

- Nothing leaves the computer without explicit consent. The player can have the choice remembered and take it back in Settings.
- Only the cut-out picture of the item, its corrected identity and the metadata recognition needs are shared. Never whole screenshots, Inventories, account identifiers or unrelated personal data.
- Recognition and import work offline, and also if the player declines.
- Submissions are deduplicated and validated before any update of the recognizer. Unverified ones never change its library on their own.
- It should be light, secure and preferably free, with little effort for players and for upkeep. A GitHub-based way, an export file and a free endpoint are options. Automated pull requests may not fit.
- Open question for the proposal: the cut-outs are game artwork whose rights aren't cleared, so they can't simply go to a public place.

<a id="alpha-reset"></a>
## Fresh start at the public alpha

At the alpha I start with an empty Inventory and new account settings and import everything again, to judge recognition and registration as a new player would. The reset needs its own authorization at that point. Nothing is reset or deleted before.

- First back up the Inventory and the account settings, and verify the backup.
- Save the local recognition feedback separately. `recognition-feedback` is in the same data folder as `user.sqlite`, so it is copied elsewhere and compared by checksum. The whole data folder is never deleted.
- The reset keeps recognition improvements, catalog data and application assets.
- Until then the review Inventory is kept across review builds. Moving it to the standard build isn't needed for me. Migration and compatible backups stay on the roadmap for other players.

## Alternatives and progression advice

Required before the first public alpha. None of it is part of P5.3.

### Owned character alternatives (P5.5)

"Others you could use" in Reasoning becomes functional. For each selected character it lists up to three characters the player owns, judged inside the same composition. Each comes with a short explanation of what changes: encounter requirements, its responsibilities in the team, interactions, offense and defense, utility, consistency and fit with the strategy. An alternative doesn't have to be stronger. A workable one with another advantage or trade-off counts. Places stay empty when nothing supported fits.

<a id="p55-scope"></a>
### P5.5: scope and order

1. **Owned character alternatives.** Engine and interface, no catalog change. Each front character is replaced by every other owned one, and the finished team is ranked again as in P5.4: class, equipment, summons and the other characters stay. The proposed fields are below.
2. **Passives of the Archangel characters.** Implemented, with the results below. In the approved catalog since 2026-12-26.
3. **Yngwie's mode** and conditions on charge attack values in `party.rs`. The engine part is done, and a candidate has the corrected charge attacks, see below. The new ability tables are a [separate proposal](ability-table-integration.md).
4. **Encounter needs with timing**, as far as the ability data supports them. Approved on 2026-12-26 for explanations only: [contract](encounter-needs.md).

**Required copies.** `worth.required` is true for a weapon that `required_weapons` names. Nothing may take its place, so its `alternatives` are empty, and `if_not_required` has what would be possible without the requirement. `without` is hypothetical then as well. `upgrade` keeps the copy and still applies. An independent review found that such replacements were listed as usable ones. `a_required_copy_has_no_alternatives_that_can_be_used` keeps the case. The other counterfactuals need no such rule: a request can't require a character or an own summon, the friend's summon isn't judged, and a class is never replaced.

**What the engine reports (step 1).** Agreed with UI/UX on 2026-12-26. The contract stays at version 4.

- A selected front character has `worth` with `alternatives`, `compared` and `kept_out`. There is no `without`, because no team goes without three of them, and no `upgrade` yet. Reserves have no `worth`.
- `compared` counts the other owned characters who could stand there, all of them compared. Reserves of the team aren't among them. `kept_out` counts other versions of characters who are in the team.
- `alternatives` lists up to three, in the order of the ranking. Each also has `tools`, with `gains` and `loses` against the character who is replaced, as domains. A domain can be in both, such as `debuffs` with other statuses.
- `change.differs` lists what else in the ranking is better or worse, for equipment too. It has no amounts, because most are ranking values and not values of the game. ATK and HP stay in `attack` and `hp`. Which demand of the raid it is about isn't said yet.
- The names in place of `party`: `raid_routes`, `raid_hits`, `raid_checks`, `plan_assist`, `contributors`, `protection_and_healing`, `plan_depth` and `plan_resource`.

**What it doesn't say.** The ATK forecast is about equipment. The characters' own damage isn't compared, so `attack` changes only through what the equipment gives them. A tool says that a skill exists, not when it is used. `same` means that the ranking sees no difference, and `tools` can still name one.

In 36 generated teams on e3352b76, 97 of 108 places got three alternatives and 3 got none. All 15 alternatives that were the same had different tools.

**The finished team looks at its characters again.** The search picks characters before the last equipment swaps. In one of 240 generated teams another owned character was then `stronger`: Vane instead of Noire, with 1.5% more ATK. Since `p5.5-1` the finished team also gets the best single change of a front character with the same attack plan, followed by the equipment swaps for that front row, until nothing helps. A team never gets lower. That one team now has Vane. In 108 other teams, on both catalogs, nothing changed, and the time stayed the same.

**Passives of characters (step 2).** Policy `p5.5-2`. The contract stays at version 4.

- A passive has one value and a list of the weapon skill families it raises (`families`). The engine also reads the older form with a single `family`, so the approved catalog still works. An engine before this step refuses a catalog in the new form. So the engine has to be integrated first and the catalog promoted afterwards.
- It counts for Omega skills, for Normal skills or for both, if the team has a weapon of such a family for its element. It adds to the summon auras.
- It counts for sub allies and, new, for the three front characters.
- Two passives add up only if the catalog names the other character in `stacks_with`. That is documented for all six pairs of one element: gbf.wiki's Advanced Grids (revision 1038451) lists both kinds of passive and the sub auras, and says that they stack within the same element. Without such a source only the stronger counts, and the weaker is reported as `unevaluated` with `stacking_not_established`.
- Details has "Normal boost from characters" and "Omega boost from characters" in place of "Reserve boost". The reviewed P4 teams keep the old row and their results.
- The search compares equipment before it knows the front row. So it counts only the passives of sub allies then, adds those of the front row to the team it found, and uses them in the last swaps. A team that would only win through a front passive can be missed.

Results with invented Inventories, compared by the ATK forecast, which is before damage caps:

| Catalog | Teams | Result |
| --- | --- | --- |
| Candidate a498b765, with the passives and all six pairs, next to e3352b76 and the engine before | 36 | All higher, by 8.1 to 35.8%. An Archangel is a sub ally in 33 and in front in 3 |
| The same with 5eee9205, which had two of the pairs | 36 | All higher, by 7.4 to 30.9%. The other four pairs then raised 16 teams by 2.9 to 12.8% and lowered none |
| e3352b76 and the approved 771870c8, next to the engine before | 72 | 14 higher by 0.8 to 13.1%, 57 equal, one 1.1% lower |

Most of the first two rows is a passive that was ignored before and now counts. It isn't that much more damage in a team that reaches its damage cap.

The last round of the automatic selection is part of this step. Without it, the new values turned the choice of class around in a few teams, and one lost 9%. An answer takes about 0.4 s longer with it (median 4.4 to 4.9 s in the test program, of which 3.6 s is loading the catalog).

**Conditions on charge attacks (step 3).** Only the Proven teams calculation uses the multiplier and cap of a charge attack. Recommendations from the Inventory don't.

- A multiplier or cap with any condition besides its target isn't taken as the character's usual charge attack. Nothing there follows modes, so without an unconditional value the character keeps the common SSR values and counts as incomplete. The rule reads the condition in the data and names no character.
- No charge attack in the approved catalog or the candidates has such a condition, so nothing changes with them. With the corrected ability data (`609c8c8`) it applies to Yngwie, whose stored 900% needs Tough Guy mode.
- Data Engineering checked the saved pages on 2026-12-26. Besides Yngwie, 11 characters have numbers of a mode or condition stored as their usual charge attack, such as 1250% instead of 450% for Dorothy and Claudia. Nine of the ten Eternals, all but Threo, have the numbers of transcendence stage 5. The approved catalog and a498b765 mark none of these.
- 56 of the 183 documented caps are under 600,000. Some of them belong to a secondary hit and not to the charge attack, as for Yuisis. They aren't checked one by one.
- Candidate efaa9e52 (`78c4853` on `engineering/equipment-stats`) is a498b765 with both corrected. Such values now have their condition, 23 characters in all, and the second styles of Yngwie, Lecia and Cidala are marked too. No documented cap is under 600,000 anymore. Only charge attack rows differ.
- **Nothing the app shows changes.** The 778 Proven teams keep their pieces, order, totals and notes with either file. None has a damage number, because in none of them everything is readable, and only that number would use charge attacks. 36 generated teams are identical as well. The numbers matter for the developers' comparison tool and for the later damage cap work.
- **The estimated caps have no good basis.** They take the median cap per 1% of the documented ones, most of which belong to attacks of 1250% and more. For 500% that gives 1,160,000, while the 17 documented caps are 1,685,000 to 2,020,000. No estimated cap may influence a ranking. The damage cap work needs a source for the usual charge attack first.

**Encounter needs with timing (step 4): assessment.** Checked on 2026-12-26 with 5eee9205 and the saved raid pages. Nothing is implemented.

| Question | What there is |
| --- | --- |
| How long is a need open? | 26 of the 79 saved pages have a goal for hits or debuffs, and 24 of these say that such a condition has to be met before the foe's next action. The windows SIERO knows say "within 1 turn". So a need is about what the team can do in one turn |
| When does it come? | Atum's page gives triggers, such as 70% HP for "Land 5 debuffs". The others aren't read for that yet. The pack has none: its facts hold one number per raid for hits and one for debuffs, without when or how often |
| Can the team do it then? | Cooldowns are in `effects` for 826 of the 841 abilities the search reads, and for all 276 with hits that it could match. The median is 6 turns. The composition facts don't have them |
| Can it do it again? | Not known. It depends on how many turns pass between two triggers, and no source SIERO has gives the pace of a fight |

- The ranking today adds up everything the front row and the class can do once. That fits a single need with all abilities ready. It doesn't see that two needs may come shortly after each other, or that an ability was used just before.
- **Possible without assumptions:** store each need with its trigger and goal, and say for each ability that answers it how many turns it takes to come back. Then the interface can explain it, and the ranking stays as it is.
- **Not possible without an assumption:** ranking teams by whether they can answer every need in time. That needs a pace of the fight, which would be SIERO's own rule. It is a product decision.
- First steps, if I want it: Data Engineering reads the triggers from the saved pages into a candidate, and the fields are agreed with the interface.

### Unowned character suggestions (P5.7)

The same three places can also show characters the player doesn't own, if one shows a real improvement or opens a strategy in this composition. A tier ranking alone is no reason. They are future opportunities if obtained. The wording never encourages spending or implies that they can be guaranteed. They look different from owned ones, preferably with a gray portrait and a short note.

### Equipment suggestions (P5.7)

Replacements are judged in the actual grid and composition, and linked to a verified source. Three kinds stay apart:

- a direct upgrade of the current setup
- another configuration that opens a different strategy
- a configuration for one encounter that rewards it

Newer equipment isn't assumed to be better. A weapon with a meaningful improvement gets an indicator, with the reason, the replacement and where it comes from. Where the encounter to farm is supported, SIERO checks whether the Inventory can produce a workable composition for it. That is never a promise of a clear.

**Omega and Odious.** Odious equipment isn't the successor of Omega. It can open strategies that an element's Omega equipment offers little for, such as charge attacks in fire. Both are judged by encounter, strategy and Inventory, and a player can move from one to the other in steps where that works. Changes that only pay off together are judged together, so no single step is recommended that weakens the grid. Odious encounters that reward Odious equipment need their exact requirements, conditions and values from a source first.

### What it depends on

| Area | Needed | Today |
| --- | --- | --- |
| Data | Sources linked to raids by ID | `sources` has a text for 2,860 of 2,996 weapons. 112 of them contain the name of a raid in the pack. Nothing links them |
| Data | What each Odious encounter rewards, with counts, conditions and values | Not in the pack |
| Data | Values for Odious skills that count weapons, such as Vitiation and Execration | Text only. 44 of the 54 Odious skills have an effect |
| Data | Which characters can still be obtained, and how | `sources` has a text for 1,014 of 1,030 characters |
| Engine | Odious weapons admitted: limits per grid, family boosts (Exalto), conditions and caps | Refused as a series. The evaluator has Odious totals |
| Engine | One composition judged again with one member or a set of weapons replaced | P5.2 can take a mechanic out of a chosen team, but not replace a piece. P5.4 starts with single pieces |
| Engine | Hypothetical items marked as such through the whole result | Every selected item has to be an owned copy, apart from the support summon |
| Engine | The farmed encounter is supported | Seven encounters are, none of them Odious. More need my approval |
| Engine | Enough character abilities read | Most are `nothing_read`. Data Engineering's recovery comes first |
| Interface | Separate looks for usable alternatives, future characters, direct upgrades, other grids and farming advice, inside the appraisal and Reasoning. No separate dashboard | The three places exist |

**P5.3 already provides** resolved copies with their own progression, conditions in weapon skills, additive stacking with shared limits, and conditional or unavailable values that are never counted. Odious weapons will need the same rules. **P5.5 needs first** the replacement evaluation from P5.4 and readable abilities.

### Accepted when

- Ownership and equipment rules hold. A hypothetical piece is never shown as usable now.
- Every suggestion names a measured benefit or a real strategic difference. A working setup stays when the alternative doesn't improve it.
- Replacements that only work together are never offered one by one.
- Sources and encounter requirements are verified.
- Whatever SIERO can't evaluate about a suggestion is said with it.

## Mechanics recorded for later

Recorded on 2026-12-26 for the coverage work. None of them is evaluated, and an unfinished investigation is no evidence that a strategy doesn't exist.

| What | Today |
| --- | --- |
| Effects of Lucifer's transcendence | Counts at 5 stars, marked as less than the player has |
| Auras of the six Odious summons | No effect in the catalog, so nothing is credited and no Odious threshold is reached |
| Exalto, Stamina and Enmity of Odious weapons | Not counted |
| Evokers in reserve, and what they do when they move to the front | Listed as a status of the character. Never credited in front |
| Strategies that replace a front character on purpose, such as against Hexachromatic Hierarch | Not supported until their mechanics are verified |

**Proven Teams with `f06e2705`.** Compared with `efaa9e52` on five made-up collections and all 50 raids with recorded teams, 3,890 teams in 250 lists: 88 lists have another order and 20 another first team. No team uses other equipment, and 298 have other members. Every change comes from the 23 corrected characters, or from raid needs that Data Engineering's build derives again from them. Without either, no score moves by more than 0.0002. Two things are worth knowing:

- A need is one that a raid's teams bring at least 1.25 times as often as others. Some lie right at that edge, so a small correction can add or remove one, which moves a score by up to 3 points.
- A stand-in is chosen by likeness to the missing character. In one raid the new stand-in for Nier lost a damage cap boost that the old one happened to bring.

## Qualification

Retain all approved legality, search, recommendation quality, performance and regression gates, including the [P4.4.1 controls](p441-search.md). Preserve the historical 43/48 separately from the evidence-dependent P5 target of 48/48.

Keep the 72 assumption-aware Inventory scenarios and 120 additional independent search comparisons. Include ownership-only cases for all three asset kinds, explicit lower observations, unsupported or conflicting states, a stronger upgrade-dependent result versus a current alternative, redundant alternative suppression and independently verified upgrade classifications. Require complete assumption disclosure, no false confirmations or Inventory writes, and no unsupported credit or false readiness claims.

## Class equipment legality

Automatic Inventory requests may include one `class_equipment` selection, tagged by `mode` as `empty`, `automatic` or `specific` (with `id`). Omission preserves the legacy request and reply. `team_choices` exposes the reviewed Manatura identities, compatible class IDs and effect support. The IDs are stable SIERO keys anchored to reviewed sources.

`inventory_team` reads copy and familiar ownership answers in one Inventory transaction. A specific choice requires an owned familiar and constrains class packages before equivalence and search, with regular class and mainhand rules still in force. A typed `class_equipment` refusal identifies an unknown option, incompatible or locked class, unavailable compatible class, unknown ownership or confirmed absence.

An explicit legal choice appears in `personal.class_equipment.equipped` with its ownership and effect support level. For automatic choice, the result lists compatible identities and ownership for the chosen class. The slot stays empty while their evaluator inputs tie. Class equipment contributes zero ranking credit. The fixed evaluation request in `personal.request` still reflects the unchanged combat evaluator inputs. To replay legality, send the original choice with the Inventory request.

### One stated opening action

A specific choice may include an optional `opening` with a stated MC action, a target and the MC's elemental Crest count at that trigger. The first supported packet is Ouroboros Mino on confirmed Wizard Origin with the Normal plan, an explicitly stated MC normal attack, a single eligible encounter foe and at least one MC-element Crest. The existing mainhand restriction determines the MC's element. Abyssal Pact provides the reviewed zero-bar path. The packet contributes six elemental hits within that scenario. Unknown evidence, zero or wrong-element Crests, an unsupported action or a target outside the one-foe window give no packet credit.

`personal.class_equipment.opening` reports the counted packet or why it was withheld. It describes the packet size under the stated inputs, without a landed-damage estimate or credit against raid checks. Supplemental damage, DEF Down, additional actions and other Manatura effects remain outside this scope. [Manatura](https://gbf.wiki/index.php?title=Manatura&oldid=1050583) · [Wizard Origin](https://gbf.wiki/index.php?title=Wizard_Origin&oldid=1043585)
