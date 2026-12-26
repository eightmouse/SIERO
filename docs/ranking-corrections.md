# Three corrections to what the ranking counts

Approved for implementation as a separate candidate on 2026-12-26. Promotion needs its own approval. The base is the approved catalog `e92f3ae9`.

## Dispels

The pipeline didn't recognize a dispel worded "and remove 1 buff", or one without a target, such as "Remove 1 buff.". It now sets the existing `dispel` flag for them. A skill counts once, however many buffs it removes. A dispel that depends on something, such as a level, a later cast or a status of the foe, doesn't count.

## Immunities

A debuff counted towards a raid's debuff requirement even if the raid's page says the foe is immune to it, such as Petrified on Yggdrasil Arbos Omega.

- The catalog has a new `meta` row `raid_immunities`, with version and `built_at`. It isn't part of the composition facts, because versions of SIERO without this correction refuse facts with unknown fields. They ignore the row.
- `immune` lists what the page confirms in at least one phase and contradicts in none. `varies` lists what differs between phases. `phases` has every statement as it is, including unknown ones.
- Only `immune` changes the evaluation. A status that varies or isn't stated remains a possible tool.
- `Encounter::tools` in `composition.rs` is the only place that applies it. The search, the comparison with other members, the class packages and the explanation all read a member's tools there.
- It applies only to raids that ask for debuffs, by number or in one turn. No other raid changes.
- The effect of such a debuff is `inactive` with the reason `foe_immune`. The code is used only for confirmed immunity. The contract version stays 4.
- Without a readable row for the same build, nothing changes.

## Debuffs that need a Fate Episode

The facts credited three skills with debuffs their text gives only after a Fate Episode and a weapon level: Petrified of Chichiri (`3040525000:skill:3`), DA Down and TA Down of Ami (`3040528000:skill:1`) and Debuff Resistance Down of Koku (`3040571000:skill:2`).

The [established rule](p5-contract.md) is that an ability counts when its text states an unlock level below 100 and no other condition:

| Unlock | Example | Result |
| --- | --- | --- |
| Confirmed or assumed by level | Ami's DEF Down | Counts |
| Unavailable, the confirmed level is too low | A skill of level 55 at level 40 | `inactive`, `not_unlocked` |
| Can't be confirmed | Ami's DA Down | `unevaluated`, `unlock_not_proven`, never counted |

The Inventory records neither Fate Episodes nor these weapons, so nobody can confirm the three today. The facts no longer list these debuffs. The `meta` row `unlock_requirements` has them with episode, weapon and level, and the engine shows them as not counted.

Not changed, because it isn't part of the approval: `3040587000:skill:1` still credits a charge attack boost that its text gives only after a Fate Episode.

## Tests

- `a_debuff_the_foe_is_confirmed_immune_to_is_no_tool` covers confirmed, varying and unknown statuses, one skill with several effects, the same status twice, and a raid that asks for no debuffs.
- `without_a_readable_row_of_this_build_no_foe_is_immune` covers a missing, older, newer and unreadable row.
- `a_debuff_that_needs_a_fate_episode_is_named_and_never_counted` compares the same team with and without the row.
- `the_corrected_catalog_counts_what_the_sources_say` checks each correction on the real catalog (`SIERO_CORRECTED_PACK`).
- `pipeline/tests/test_ranking_corrections.py` has the wordings that count and those that don't.

One existing test changed. `penalties_agree_with_an_exact_*_search` draws random parties from the characters known to dispel. With more of them, one Earth draw locks the same Celestial weapon twice, although only one may be equipped. The test expected that every draw could be prepared. It now accepts the refusal `RequiredWeapon` only if the locked weapons really can't be equipped together. All other draws are still compared with the exact search.

## Results

Base `e92f3ae9` with the program of `main`, against the candidate `371bcd5a` with this branch. 366 requests with invented Inventories: 114 general ones over all 19 raids and 252 with the affected characters. Not a qualification run.

| Correction alone | Teams changed | Checks with enough tools |
| --- | --- | --- |
| Dispels | 134 | Luminiera Credo Omega 25 to 74 of 76 |
| Immunities | 23 | Atum 36 to 30 of 39, Yggdrasil Arbos Omega 64 to 58 of 76 |
| Fate Episodes | 0, explanations only | No change |
| All three | 157, of these 47 in the general requests | The sum of the above |

- No request changes between a team and a refusal. 48 are refused before and after.
- With the dispels alone, no team gets a lower rank than before.
- Outside Luminiera Credo Omega the dispels change 67 teams. 66 have the same front row and ranking values, and only a class skill or the reserves differ. In one, the search found a better team.
- The ATK figure of the 157 teams is equal in 116, higher in 18 and lower in 23, from -49% to +11%. The large drops are in Luminiera Credo Omega. There, utility such as removal tools and attack support ranks before the ATK figure.
- The 139 Proven Teams of 50 raids are unchanged.
- All exact search comparisons agree on both catalogs.
- Mean time 100 ms, before 102 ms. The 95th percentile is 169 and 178 ms, before 183 and 168 ms.
- With the old catalog, this branch gives the same answers as `main`. The program of `main` reads the new catalog, but knows only the dispels and the Fate Episodes. The immunities need this branch.
