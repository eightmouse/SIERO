# Styles of one character

Status: implemented in the pipeline and built into a candidate pack. The approved catalog doesn't have these tables yet, and the app doesn't read them.

Three characters have two styles under one ID, and the rows of both were mixed. The character ID stays the identity used by the catalog and Inventory; a style is `(character_id, style_id)`, with 1 the default. `character_skills`, `effects` and the tags derived from them hold the default style only. `character_forms` lists the styles, `character_form_effects` keeps each style's effects apart, and `reference_team_forms` records which style a recorded team names. The default name doesn't show which style was used.
