# Ability sets, special passives and styles

Status: implemented in the pipeline and built into a candidate pack. The approved catalog doesn't have these tables yet, and the app doesn't read them.

## Why

Source rows carry labels such as `2a`, `1b`, `emp2`, `domain` or `1-2`. Reading them as numbers put them all at slot 0, where only the first row was kept: 104 rows of 49 characters were lost. Three characters also have two styles under one ID, and the rows of both were mixed.

## Identity

The character ID stays the identity used by the catalog and Inventory. A style is `(character_id, style_id)`; 1 is the default, and other numbers come from the style page. Which style a player has selected isn't recorded.

## Tables

`character_skills` keeps the base set and base passives of the default style. The additive tables need no schema version change.

| Table | Holds |
| --- | --- |
| `character_forms` | The styles of a character that has more than one |
| `character_ability_variants` | Alternate sets, variants, other styles, mastery, transcended mastery, domain and radiance abilities |
| `character_ability_lists` | Whether the stored abilities account for every name on the character's page. No row means it wasn't checked |
| `character_form_effects` | Effects of each style, kept apart |
| `reference_team_forms` | Which style a recorded team names |

Reading `character_ability_variants`:

- `ability_id` identifies a row without depending on load order. It changes if the source changes the name or text, so it isn't a permanent ID.
- `selection`, `replaces_state` and `condition_state` say `not_established` where the source doesn't settle them. A set letter or row order settles nothing.
- `condition_text` with state `stated` quotes the character's page saying that abilities switch. It doesn't say which set the sentence governs.
- Rows of one `exclusive_group` never apply together. Sets without a group aren't known to be compatible; until `selection` is known, two sets may not count together.
- `requires` names what owning the ability depends on, and `inventory_records` whether Inventory can record it. Nothing here grants an ability.
- `effects_state` is `not_read`, `read_none` or `read`. No row in this table adds to `effects`, tags or composition facts.
- `in_character_skills` marks rows that are also still in `character_skills`: mastery, and one row per slot 0 that current readers list. They leave `character_skills` when a reader lists this table.

## Build rules

- An unknown label stops the build, as does a `domain` passive that names neither Domain nor Radiance.
- Two different base abilities for one slot stop the build. The one reviewed exception is Lecia's two mastery rows.
- Two pages of one ID must declare different styles, one of them the default.
- A reviewed condition whose sentence is no longer on its page stops the build (`ability_conditions.json`).
- A default-style ability that only the page names is stored from the page, with `source_kind` `page` when it is outside the base set.

## Effects of the styled characters

`effects` and the tags derived from it hold the default style only. A reference team that uses the default name doesn't show the style, and one that names another style has no effects to use. Such characters are also left out of the raid requirement statistics. The charge attack effect of a page is still the last one it lists, which for default Yngwie is its Tough Guy mode version. Its multiplier and cap carry `battle:Tough Guy mode` after `target:self`. `effect_requirements.json` holds such reviewed limits with the page words that state them, and the build stops if those words or the charge attack are gone. The Proven teams calculation doesn't read this part yet.

## Runtime work still needed

These belong to the team builder and aren't implemented:

1. Treat a team as unresolved when `reference_team_forms` doesn't say `style_named`, and use `character_form_effects` when it does. Until then, ally tags of the three styled characters are the default style's.
2. List `character_ability_variants` beside `character_skills`, and still open a pack without the table. After that, the 28 slot 0 rows can leave `character_skills`.
3. New evaluation codes for alternate sets, agreed with the interface first.

## To assess in P5.5

Other characters may have the same charge attack problem: a page lists one charge attack per mode, and the effect stored is the last one listed, without the mode it needs. Only Yngwie's has been checked. Which other characters are affected isn't known.
