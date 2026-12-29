# Data acquisition and validation

SIERO uses the Python pipeline, the schema in `crates/siero-core/schema/game.sql`, and compiled composition facts in pack metadata. The player database is separate. Build candidates in an isolated checkout or output directory and retain the working pack until validation passes.

For optional summon level evidence and Full Auto skill exclusions, see [Reusing an inventory review](inventory-review.md).

## Source snapshots

The December 2026 check of [gbf.wiki's robots.txt](https://gbf.wiki/robots.txt) found a five-second crawl delay and disallowed automated requests to `/api.php` and `/rest.php`. Existing snapshots can be processed offline. Obtain documented permission from the wiki operators before using the acquisition API, and observe any stricter conditions they specify. The wiki's [copyright policy](https://gbf.wiki/Granblue_Fantasy_Wiki:Copyrights) covers eligible text and data separately from Cygames artwork.

```powershell
python -B -m pipeline.siero_pipeline.build_pack --cache pipeline/.cache --out pipeline/out/game.sqlite
```

After operator permission is obtained, use a fresh, ignored snapshot directory and pass `--network-permission` with a reference to that permission. The same directory can be reused after an interrupted run. `--refresh` deliberately bypasses existing cached responses. Keep the prior snapshot for reproducibility. Future revision requests record revision IDs and timestamps; legacy responses have unknown acquisition and revision dates. Source manifests identify each response by its request parameters and SHA-256 digest.

The cache also holds `raid-pages/`, the saved public raid pages with their `index.json`. The build needs them and stops without them. See [raid evidence](raid-info-validation.md#storage-in-the-pack).

The build produces `game.coverage.json` beside the pack. It contains:

- Cached catalog inventory reconciliation and excluded source records.
- Encounter link processing results, including duplicates and skipped templates.
- Divergent candidates for primary-key conflicts. The original first/last collision policy remains visible in the report pending domain review.
- Ambiguous source fields, missing descriptions, unstructured effects and certainty counts.
- Skill and aura rows without extracted effects, composition fact counts and primary artwork gaps.
- Pack integrity checks, snapshot hashes, build duration and pack size.

Catalog counts concern source snapshots used by the build. They establish neither current live game completeness nor evaluator support. A missing effect can reflect an unsupported or non-numerical mechanic; a populated effect can still be partial or unsupported by the engine.

Ability rows outside the base set, styles and their checks are described in [ability variants](ability-variants.md).

## Public catalog reconciliation

The public Collection Tracker, Class List, elemental Weapon Lists and Raids pages are a complementary inventory source. The December 2026 robots check permits these page paths with a five-second crawl delay. The reconciler reads their rendered identifiers and entries without refreshing the restricted API.

```powershell
python -B -m pipeline.siero_pipeline.public_inventory --pack pipeline/out/game.sqlite --snapshots pipeline/out/public-inventory --out pipeline/out/public-inventory.json --fetch
```

`--fetch` retrieves missing index pages only, verifies their robots policy and resumes using existing HTML snapshots. Use a fresh directory for a new comparison. The report separates identifiers embedded in public indexes from candidate matches based on weapon name, rarity and element. It retains mismatched names and local-only records for investigation. Public page revision IDs identify the HTML page revision; transcluded catalog data may have been updated independently.

Additional standard and story encounters are compiled only when their page identifies a unique template for the intended difficulty. Earlier cached batches can supply these pages. Divergent snapshots, missing templates and missing source pages remain visible in the report. The initial recovered raids do not extend the reviewed desktop composition rollout or the reference team acquisition scope.

The initial public indexes omit one locally retained weapon, Buster Sword (`1020001000`), and ten summons. The individual wiki page identifies Buster Sword as unreleased and its asset as missing. Preserve its stable ID and record its availability separately from ownership eligibility in a future shared contract. [Buster Sword](https://gbf.wiki/Buster_Sword)

| Catalog-only summon | Game ID | Individual source status |
| --- | --- | --- |
| [Wind Rabbit](https://gbf.wiki/Wind_Rabbit) | `2010001000` | N, Rupie Draw/event |
| [Air Devil](https://gbf.wiki/Air_Devil) | `2010002000` | N, Rupie Draw/event |
| [Killer Bee](https://gbf.wiki/Killer_Bee) | `2010003000` | N, Rupie Draw/event |
| [Goblin](https://gbf.wiki/Goblin) | `2010004000` | N, Rupie Draw/event |
| [Scalewing](https://gbf.wiki/Scalewing) | `2010005000` | N, Rupie Draw/event |
| [Pincer](https://gbf.wiki/Pincer) | `2010006000` | N, Rupie Draw/event |
| [Skewerfish](https://gbf.wiki/Skewerfish) | `2010010000` | N, Rupie Draw |
| [Timber Wolf](https://gbf.wiki/Timber_Wolf) | `2010011000` | N, Rupie Draw/event |
| [Mirage Maker](https://gbf.wiki/Mirage_Maker) | `2010012000` | N upgrader, unobtainable |
| [Spearsting](https://gbf.wiki/Spearsting) | `2020006000` | R, removed in 2018, missing asset |

The Collection Tracker's rarity selection covers R, SR and SSR. The nine N omissions are consistent with its scope, and Spearsting has a documented removal. All ten IDs match their individual source pages. Preserve the records, including Mirage Maker's null aura. [Collection Tracker](https://gbf.wiki/Collection_Tracker)

The [Magus Mortal Scepter](https://gbf.wiki/Magus_Mortal_Scepter) page uses that title while displaying the in-game name Magus Scepter for the same ID. Retain the in-game name.

### Outstanding encounter sources

The public [Raids index](https://gbf.wiki/Raids) identifies 91 encounters in its standard and impossible listings. The 78 compiled records include nine recovered from older cached templates. The remaining 13 have the following source gaps in the local snapshot:

| Source link or template | Missing evidence |
| --- | --- |
| Michael's Test, Gabriel's Test, Uriel's Test, Raphael's Test | Four encounter pages |
| `Raids:Tiamat Extreme`, `Raids:Colossus Extreme`, `Raids:Leviathan Extreme`, `Raids:Yggdrasil Extreme`, `Raids:Luminiera Extreme`, `Raids:Celeste Extreme` | Six battle templates |
| `Raids:Grand Order Nightmare`, `Raids:Proto Bahamut Nightmare`, `Raids:Ultimate Bahamut Normal` | Three battle templates |

These are local acquisition gaps for listed encounters. Obtain the missing originals through the permitted snapshot workflow, check the exact difficulty and retain the established slug derivation. A public index entry alone supplies insufficient battle information to compile a complete encounter. Existing records and encounter IDs remain preserved.

## Validation

```powershell
python -B -m unittest discover -s pipeline/tests -t .
cargo test --locked --release -p siero-core desktop_sample_builds -- --ignored
```

The build checks SQLite integrity and foreign keys before replacing the output. Compare the candidate report against the previous pack and retain unresolved source evidence. Review schema and composition facts versions, catalog additions and removals, conflicting candidates, missing descriptions, and artwork gaps. The Rust desktop regression exercises the existing reviewed composition profiles using the development inventory; it is separate from coverage reporting.

## Primary artwork

```powershell
python -B -m pipeline.siero_pipeline.artwork --pack pipeline/out/game.sqlite --art design/art --report pipeline/out/artwork
```

This writes the current coverage, an ordered missing-file inventory and a hash manifest. The missing inventory uses SIERO's current primary asset names and prioritizes SSR weapons, SSR summons, other weapons, other characters and summons, then remaining assets. Existing art with unknown provenance remains identified as such.

Check that the permitted source provides the actual primary art used by SIERO. The catalog's wiki image filename is a source hint. The present `weapon_b_` and `summon_b_` assets are 640×554 and 640×628 PNGs respectively, and the `npc_t_` and `class_` assets are tall portraits. The rendered weapon catalog's `Weapon_m_` thumbnails are a different asset family. Do not silently substitute them for primary artwork.

Acquisition requires a JSON list of eligible assets with `filename`, `source_url`, and `permission` (an evidence reference). A verified `sha256` can be included if one is available. `local_file` optionally imports an already supplied asset. The `filename` must appear in the missing inventory. Pass the JSON file with `--acquire` after obtaining source and acquisition permission.

The downloader checks the source robots policy, observes request spacing, stops on HTTP failures or redirects for review, verifies the image format and optional expected digest, and records the actual digest and source evidence after each completed file. Repeat the same manifest to resume. Keep art, manifests and downloaded data in the ignored directories. Artwork reuse and distribution require the applicable Cygames rights; see [data licence](data-license.md).

### Pictures under another number

The source files the ten Cosmic weapons' pictures under other numbers. `pipeline/siero_pipeline/art_aliases.py` lists each catalog ID, picture number and name, and the build checks them against the catalog before writing them to `meta` as `art_aliases`. The files keep their published names. The app asks for the catalog ID first and follows the alias only when that file is missing. Aliases are for display: a picture number is never an item, and nothing else reads them.

### Acquisition sources and provenance review

The existing 2,192-file library is mirrored from the primary checkout's ignored `design/art` directory into its standalone build. The local `design/catalog_art.txt` and `design/proven_art.txt` identify requested asset types and game IDs. The tracked `crates/siero-core/examples/proven_export.rs` produces the latter list. These establish the historical selection and copying workflow. No retained original download manifest, source URLs, acquisition permissions or general downloader establish the historical external acquisition method. The failed Kengo response indicates at least one retrieval failure. Asset naming and image metadata are insufficient to establish the origin or licence of any particular file. Keep the existing manifest's unknown source fields until evidence is recovered.

| Candidate source | Feasibility and conditions |
| --- | --- |
| gbf.wiki public original-file pages | Best technical match. The [Dainsleif original](https://gbf.wiki/File:Weapon_b_1040000000.png), a missing SIERO SSR asset, is a 640×554 PNG. The [full summon example](https://gbf.wiki/File:Summon_b_2040430000.png) is 640×628, and the wiki also archives [160×430 portrait assets](https://gbf.wiki/File:Npc_t_3710236000_01.png). Check per-ID variants and completeness individually. The saved robots policy permits ordinary File pages and direct image paths at the five-second crawl delay, while API paths are disallowed. Its [copyright policy](https://gbf.wiki/Granblue_Fantasy_Wiki:Copyrights) excludes Cygames-owned art. |
| [GBF Asset Lookup](https://mizagbf.github.io/GBFAL/) | A community metadata/index source covering characters, weapons, summons and jobs by game ID; includes high-quality asset references. Its [MIT-licensed source](https://github.com/MizaGBF/GBFAL) can help identify asset variants within licence scope. The indexed artwork remains Cygames property, and the operator notes limited bandwidth. Review each origin's access terms and use rights independently. Direct game-client or traffic acquisition is outside SIERO's project boundaries. |
| Rights-cleared originals supplied locally | Compatible immediately with `local_file` imports when a provider can establish source identity, format and the applicable use rights. Prioritize original mobile-game assets with matching IDs and artwork types. |
| [Cygames' official website](https://granbluefantasy.com/en/about/) and [Sky Compass](https://skycompass.granbluefantasy.jp/terms/) | The website recognises private use within applicable legal limits and reserves other uses subject to consent or law. Sky Compass is a separate service with its own terms. Neither establishes blanket rights for an automated mobile-game artwork library. The [Versus Rising fan kit](https://rising.granbluefantasy.jp/event/fankit) is a product-specific distribution with separate conditions and unsuitable coverage for the original mobile game. |

Access permission governs requests to the source, including rate limits, redirects and restricted paths. Copyright and licence evidence govern the intended copies and uses. A private development library and redistribution in an installer, portable build, release, or Git repository require separate assessment. The wiki text/data licence, the Asset Lookup code licence and publicly reachable URLs do not transfer the underlying artwork rights. No blanket permission to acquire or redistribute the missing originals was established in this review. A rights-holder-authorised export or written permission covering the intended development use is a viable path. Review redistribution separately before preparing a public artwork pack. [Cygames contact portal](https://form.cygames.co.jp/en/individual/request)

For a permitted file-page route, start with the missing inventory. Resolve its stable ID and intended variant through a permitted public page, record the original-file URL and page/revision evidence, and record the acquisition and intended-use permission in a local manifest. Use actual original PNG links, not preview thumbnails. The existing downloader accepts that manifest with `--acquire` or accepts supplied originals via `local_file`; it retains hashes and source evidence and resumes verified files. Review each source's current robots rules and rate limit at acquisition time. The saved policy is historical evidence. No bulk acquisition was initiated in this follow-up.

The ten missing SSR summon images include several Arcarum summons; verify whether the source distinguishes uncap art using variant suffixes before selecting the primary image. A missing guessed filename is insufficient evidence of an unavailable asset. Preserve catalog IDs when actual artwork cannot be located.

### Kengo supplementary asset

`icon_kengo.png` (67 bytes) contains an HTML request-failure message. The same bytes occur in the development and standalone libraries. The valid local `class_kengo.png` and `t_kengo.png` are byte-identical 160×430 portraits, and `mc_kengo.webp` is another valid Kengo illustration. None establishes a matching job icon. The cached public Class List identifies Kengo as job `220301` and references an original 36×30 `Icon_job_220301.png` image. The application currently uses the primary `class_kengo.png`, which is valid. There is no tracked or local design reference to the failed `icon_kengo.png`, and no corresponding valid icon was found in the project artwork libraries. Preserve the failure diagnostic and leave the supplementary icon unresolved until a matching permitted original is available. [Class List](https://gbf.wiki/Class_List)

## Follow-up mechanic contracts

Before changing the shared data structures, coordinate the following with the Team Build Engineer:

- Character and equipment progression stages, unlock levels, alternative forms and configurable enhancements.
- Class progression and legal ability combinations.
- Summon calls and stage-specific aura and call effects.
- Conditional weapon and character effects, trigger timing, targets and stacking rules.
- Encounter phases, omens, resistance and requirement semantics.
- How the engine distinguishes missing, ambiguous, estimated, partial and unsupported mechanics.

Preserve the underlying source snapshots when a mechanic cannot be represented. The [data-to-engine handoff](data-engineering-handoff.md) provides the measured gaps, source conflict cases, shared contract decisions and verification gates for the Team Build Engineer. Keep changes to the composition evaluator and rollout list coordinated with its owner.

### Recorded gaps (2026-12-26)

None of these is represented or evaluated yet.

- **Transcended Lucifer.** The catalog stops at 5★, Light only. Transcendence gives all elements
  ATK; later stages add a debuff clear and Wings of Pure White after a foe's special attack, then
  max HP. Which other summons lack their transcendence stages is unchecked.
- **Odious summon auras.** The six have aura text and no effect rows, so Odious boost is never
  counted, including toward the threshold below.
- **Evoker mechanics.** Switch-in effects are in a support skill slot that isn't parsed, and "When
  Sub Ally" effects are kept unevaluated.
- **Intentional frontline replacement.** Unsupported until evidence establishes how it works and
  when it applies. That the research on Hexachromatic Hierarch is unfinished is not evidence that
  such strategies don't exist.

**The 280% threshold.** Omega, Optimus and Odious boosts each count on their own: one of them has to
reach 280%, and they are never added together. Athos and Swashbuckler skills name only Omega and
Optimus.

## Weapon skill boost passives

Character passives that boost weapon skill kinds are compiled into the `composition` facts as
`{"family_passive": 20, "families": ["fire's", "hellfire's", "inferno's", "ironflame's"]}`; a
one-kind passive has a one-item list. `stacks_with` lists the character IDs whose passive the
source says adds to this one, and is absent where no page says so. Light Sandalphon's passive is
worded "skill effects"; its page calls it a weapon skill boost and it is read as one. Facts version
stays 2. An engine that does not know these fields refuses the pack, so the reader and the pack
have to arrive together.


## Support effects from the back row

A support skill's text after a "When Sub Ally" heading works only from the back row, and after "When
Switching to Main Ally" only once the character has moved up. Nothing reads either condition yet, so
those effects are stored as `status` (read, not evaluated), with `while` (`sub_ally` or
`switched_in`), `as` and `as_group` in `value_json` keeping what they would do. No reader may treat
them as active for a character who started in front. Support skills beyond the third slot, where the
Evokers keep their switch-in effects, are not parsed.

## Encounter timing evidence

`build_pack` writes one `meta` row, `encounter_timing`, for explanations of what a raid asks for and
when. The contract is `docs/encounter-needs.md`. No schema change, nothing downloaded, and the
`composition` row is unaffected.

- Raids come from the saved rendered pages in `raid-pages/` (`encounter_pages.py`): the conditions on
  omens, their HP and charge triggers, the one turn conditions that weaken an Essentia, and each
  foe's immunities. Strategy sections aren't read.
- A condition with any line that isn't wholly understood is `not_calculated` and keeps only its text.
  Several lines without a stated "or" are `not_stated`, never read as alternatives. A raid is
  `present`, `unpublished` (the page states no condition), `not_calculated` or `not_acquired`.
- Skills (`encounter_skills.py`) come from the cached character pages and the class rows: what each
  reaches towards, its cooldown by level and its requirements. Conditions are an empty list only
  where no wording for one is found, which is less than a full reading.
- A class skill's shown text mixes in status help text, so its conditions are either none or
  `not_calculated`.
- An effect that only comes with a character level has `level`; raised numbers stay at the first value.
  What a Fate Episode or another unlock adds is left out. A class skill's level-gated effects are
  listed with conditions `not_calculated`, because a class level isn't a character level.
- A trigger is an HP threshold or a full charge bar, never a turn.
- A status has one name in immunities, goals and gives (`status_name`): levels and removal notes are
  dropped, stackable forms stay apart.
