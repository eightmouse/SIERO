# Data acquisition and validation

SIERO uses the Python pipeline, the schema in `crates/siero-core/schema/game.sql`, and compiled composition facts in pack metadata. The player database is separate. Build candidates in an isolated checkout or output directory and retain the working pack until validation passes.

## Source snapshots

The December 2026 check of [gbf.wiki's robots.txt](https://gbf.wiki/robots.txt) found a five-second crawl delay and disallowed automated requests to `/api.php` and `/rest.php`. Existing snapshots can be processed offline. Obtain documented permission from the wiki operators before using the acquisition API, and observe any stricter conditions they specify. The wiki's [copyright policy](https://gbf.wiki/Granblue_Fantasy_Wiki:Copyrights) covers eligible text and data separately from Cygames artwork.

```powershell
python -B -m pipeline.siero_pipeline.build_pack --cache pipeline/.cache --out pipeline/out/game.sqlite
```

After operator permission is obtained, use a fresh, ignored snapshot directory and pass `--network-permission` with a reference to that permission. The same directory can be reused after an interrupted run. `--refresh` deliberately bypasses existing cached responses. Keep the prior snapshot for reproducibility. Future revision requests record revision IDs and timestamps; legacy responses have unknown acquisition and revision dates. Source manifests identify each response by its request parameters and SHA-256 digest.

The build produces `game.coverage.json` beside the pack. It contains:

- Cached catalog inventory reconciliation and excluded source records.
- Encounter link processing results, including duplicates and skipped templates.
- Divergent candidates for primary-key conflicts. The original first/last collision policy remains visible in the report pending domain review.
- Ambiguous source fields, missing descriptions, unstructured effects and certainty counts.
- Skill and aura rows without extracted effects, composition fact counts and primary artwork gaps.
- Pack integrity checks, snapshot hashes, build duration and pack size.

Catalog counts concern source snapshots used by the build. They establish neither current live game completeness nor evaluator support. A missing effect can reflect an unsupported or non-numerical mechanic; a populated effect can still be partial or unsupported by the engine.

## Public catalog reconciliation

The public Collection Tracker, Class List, elemental Weapon Lists and Raids pages are a complementary inventory source. The December 2026 robots check permits these page paths with a five-second crawl delay. The reconciler reads their rendered identifiers and entries without refreshing the restricted API.

```powershell
python -B -m pipeline.siero_pipeline.public_inventory --pack pipeline/out/game.sqlite --snapshots pipeline/out/public-inventory --out pipeline/out/public-inventory.json --fetch
```

`--fetch` retrieves missing index pages only, verifies their robots policy and resumes using existing HTML snapshots. Use a fresh directory for a new comparison. The report separates identifiers embedded in public indexes from candidate matches based on weapon name, rarity and element. It retains mismatched names and local-only records for investigation. Public page revision IDs identify the HTML page revision; transcluded catalog data may have been updated independently.

Additional standard and story encounters are compiled only when their page identifies a unique template for the intended difficulty. Earlier cached batches can supply these pages. Divergent snapshots, missing templates and missing source pages remain visible in the report. The initial recovered raids do not extend the reviewed desktop composition rollout or the reference team acquisition scope.

The initial public indexes omit one locally retained weapon, [Buster Sword](https://gbf.wiki/Buster_Sword), and ten summons, including [Spearsting](https://gbf.wiki/Spearsting). The wiki identifies both named items as unobtainable and flags missing assets. Keep those stable IDs in the development catalog. The [Magus Mortal Scepter](https://gbf.wiki/Magus_Mortal_Scepter) page uses that title while displaying the in-game name Magus Scepter for the same ID. Retain the in-game name.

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

The December 2026 acquisition remains blocked pending an eligible artwork source and access permission. The existing local library is available for offline development.

## Follow-up mechanic contracts

Before changing the shared data structures, coordinate the following with the Team Build Engineer:

- Character and equipment progression stages, unlock levels, alternative forms and configurable enhancements.
- Class progression and legal ability combinations.
- Summon calls and stage-specific aura and call effects.
- Conditional weapon and character effects, trigger timing, targets and stacking rules.
- Encounter phases, omens, resistance and requirement semantics.
- How the engine distinguishes missing, ambiguous, estimated, partial and unsupported mechanics.

Preserve the underlying source snapshots when a mechanic cannot be represented. Keep changes to the composition evaluator and rollout list coordinated with its owner.
