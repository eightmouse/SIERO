# Data licence

SIERO has two kinds of content, under different terms.

## Code: MIT

Everything in this repository is SIERO's own code, released under the [MIT License](../LICENSE).

## Game data pack: CC BY-NC-SA 4.0

The data pack SIERO uses (`game.sqlite`) is built by the pipeline in `pipeline/` from [gbf.wiki](https://gbf.wiki). The wiki's text and data are licensed under [Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International](https://creativecommons.org/licenses/by-nc-sa/4.0/) (see the wiki's [copyright page](https://gbf.wiki/Granblue_Fantasy_Wiki:Copyrights)). The data pack is an adaptation of that material, so it is shared under the same licence:

- **Attribution:** data adapted from gbf.wiki, by its editors. The pack records its source and licence in its `meta` table.
- **Changes made:** the wiki's pages and tables are parsed and restructured into SQLite, and skill descriptions are turned into numeric effects SIERO can calculate with.
- **NonCommercial:** SIERO is free. Nothing built on this data is sold or put behind a paywall. Support on Ko-fi is voluntary and unlocks nothing.
- **ShareAlike:** anyone who redistributes the data pack, or something built from it, must do so under CC BY-NC-SA 4.0 as well.

The data pack is not committed to this repository; it is published separately with each release.

## Game art: Cygames

Granblue Fantasy's images, art and story belong to Cygames, Inc. They are not covered by the wiki's licence or by SIERO's. SIERO is a fan-made project, not affiliated with or endorsed by Cygames, and art is shown with credit to Cygames.
