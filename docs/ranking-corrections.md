# Two corrections to what the ranking counts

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

## Tests

- `a_debuff_the_foe_is_confirmed_immune_to_is_no_tool` covers confirmed, varying and unknown statuses, one skill with several effects, the same status twice, and a raid that asks for no debuffs.
- `without_a_readable_row_of_this_build_no_foe_is_immune` covers a missing, older, newer and unreadable row.
