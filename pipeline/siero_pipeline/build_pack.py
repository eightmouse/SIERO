"""Builds a SIERO game data pack (SQLite) from gbf.wiki.

Usage, from the repository root:
    python -m pipeline.siero_pipeline.build_pack            # full build
    python -m pipeline.siero_pipeline.build_pack --cache path/to/snapshot

The schema comes from crates/siero-core/schema/game.sql, the same file the app
uses, so the pack and the app can never disagree on table layout.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import sqlite3
import time
from pathlib import Path

from .wiki import Wiki
from .build_util import ELEMENTS, clean, element, integer, last, text, insert_record  # noqa: F401 (re-exported for tests)
from . import abilities, roles, strategy, character_effects, class_effects, content, effects, raid_threats, references, sources, summon_auras
from . import (ability_variants, art_aliases, coverage, encounter_timing, equipment_stats, guards, raid_immunities,
               raid_info_validate)

ROOT = Path(__file__).resolve().parents[2]
SCHEMA = ROOT / "crates" / "siero-core" / "schema" / "game.sql"
SCHEMA_VERSION = 9  # keep in step with GAME_SCHEMA_VERSION in db.rs
OUT_DIR = ROOT / "pipeline" / "out"
CACHE_DIR = ROOT / "pipeline" / ".cache"

WEAPON_FIELDS = [
    "id", "name", "series", "rarity", "element", "type", "evo_max", "img_square",
    *[f"atk{i}" for i in range(1, 6)],
    *[f"hp{i}" for i in range(1, 6)],
    *[f"s{n}{suffix}_{f}" for n in (1, 2, 3) for suffix in ("", "u1") for f in ("name", "icon", "lvl", "desc")],
]

SUMMON_FIELDS = [
    "id", "name", "series", "rarity", "element", "evo_max", "img_square",
    *[f"atk{i}" for i in range(1, 6)],
    *[f"hp{i}" for i in range(1, 6)],
    *[f"aura{i}" for i in range(1, 6)],
    *[f"subaura{i}" for i in range(1, 6)],
]


def build(out: Path, wiki: Wiki, *, art_dir: Path | None = None, network_permission: str | None = None,
          snapshot_time: dt.datetime | None = None, raid_pages: Path | None = None,
          inventory_review: Path | None = None) -> dict[str, int]:
    started = time.monotonic()
    if snapshot_time is not None and (not wiki.offline or snapshot_time.utcoffset() != dt.timedelta(0)):
        raise ValueError("Snapshot replay requires offline inputs and a UTC build time")
    if out.name.lower() == "user.sqlite":
        raise ValueError("Game pack output must not be a player database")
    out.parent.mkdir(parents=True, exist_ok=True)
    tmp = out.with_suffix(".tmp")
    tmp.unlink(missing_ok=True)

    db = sqlite3.connect(tmp, factory=coverage.AuditedConnection)
    db.executescript(SCHEMA.read_text(encoding="utf-8"))

    weapons = wiki.cargo("weapons", WEAPON_FIELDS)
    for w in weapons:
        if not text(w.get("id")) or not text(w.get("name")) or "_" in w["id"]:
            continue  # "_note" rows are wiki stand-ins, not real weapons
        insert_record(db, "weapons",
            (
                w["id"].strip(), w["name"].strip(), text(w.get("series")),
                (text(w.get("rarity")) or "N").upper(), element(w.get("element")),
                (text(w.get("type")) or "unknown").lower(), integer(w.get("evo_max")) or 3,
                integer(last(w, "atk")), integer(last(w, "hp")), text(w.get("img_square")),
            ),
        )
        for slot in (1, 2, 3):
            for suffix in ("", "u1"):
                name = text(w.get(f"s{slot}{suffix}_name"))
                if not name:
                    continue
                insert_record(db, "weapon_skills",
                    (
                        w["id"].strip(), slot, integer(w.get(f"s{slot}{suffix}_lvl")) or 0, name,
                        text(w.get(f"s{slot}{suffix}_icon")), clean(w.get(f"s{slot}{suffix}_desc")),
                    ),
                )

    summons = wiki.cargo("summons", SUMMON_FIELDS)
    for s in summons:
        if not text(s.get("id")) or not text(s.get("name")):
            continue
        insert_record(db, "summons",
            (
                s["id"].strip(), s["name"].strip(), text(s.get("series")),
                (text(s.get("rarity")) or "N").upper(), element(s.get("element")),
                integer(s.get("evo_max")) or 3, integer(last(s, "atk")), integer(last(s, "hp")),
                clean(last(s, "aura")), clean(last(s, "subaura")), text(s.get("img_square")),
            ),
        )

    equipment_stats.write(db, {"weapon": weapons, "summon": summons})

    # Player-chosen skills (Ultima keys, Opus pendulums/chains, ...): every option.
    effects.weapon_options(db, wiki)

    # Numbers behind the text: weapon skills and summon auras become effects.
    index = effects.load_index(wiki)
    ws_matched, ws_total = effects.weapon_skill_effects(db, index)
    aura_rows = effects.summon_aura_effects(db)
    option_rows = effects.option_effects(db, index)

    skill_counts = content.characters(db, wiki)
    char_effects = character_effects.write(db, wiki)
    ability_variants.mark_effects(db)
    class_skills = content.classes(db, wiki)
    class_counts = class_effects.write(db, wiki)
    raid_raw: dict = {}
    raid_count = content.raids(db, wiki, raid_raw)
    sources.write(db, wiki)
    reference_count = references.write(db, wiki)
    team_forms = ability_variants.reference_team_forms(db)
    # Keep the existing community reference scope while recovering additional
    # encounter catalog rows from cached source templates.
    content.additional_raids(db, wiki, raid_raw)
    raid_threats.write(db, raid_raw)
    strategy.write(db, wiki)
    roles.write(db)
    abilities.build(db)
    abilities.requirements(db)
    abilities.swaps(db)

    summon_auras.write(db, summons)  # last, so the effect rows before it keep their ids
    now = snapshot_time or dt.datetime.now(dt.timezone.utc)
    db.executemany(
        "INSERT INTO meta VALUES (?, ?)",
        [
            ("schema_version", str(SCHEMA_VERSION)),
            ("pack_version", now.strftime("%Y.%m.%d")),
            ("built_at", now.isoformat(timespec="seconds")),
            ("source", "Adapted from gbf.wiki (https://gbf.wiki), licensed CC BY-NC-SA 4.0"),
            ("license", "CC BY-NC-SA 4.0 (https://creativecommons.org/licenses/by-nc-sa/4.0/)"),
            ("changes", "Wiki pages and tables parsed and restructured into SQLite; skill text turned into numeric effects"),
        ],
    )
    # The reviewed raid pages: fill what the templates lack and keep the evidence for every value.
    raid_report = raid_info_validate.embed(db, wiki.cache_dir, raid_pages or wiki.cache_dir / "raid-pages",
                                           now.isoformat(timespec="seconds"))
    encounter_report = encounter_timing.embed(db, wiki, raid_pages or wiki.cache_dir / "raid-pages",
                                              now.isoformat(timespec="seconds"))
    art_aliases.write(db)
    from .composition import compile_facts, unlock_requirements
    facts = compile_facts(db, raid_raw)
    db.execute("INSERT INTO meta VALUES (?, ?)",
               ("composition", json.dumps(facts, ensure_ascii=False, sort_keys=True)))
    if inventory_review is not None:
        from .inventory_review import embed
        embed(db, facts, json.loads(inventory_review.read_text(encoding="utf-8")))
    raid_immunities.embed(db, raid_pages or wiki.cache_dir / "raid-pages", facts["raids"], facts["built_at"])
    db.execute("INSERT INTO meta VALUES (?, ?)", ("unlock_requirements", json.dumps(
        unlock_requirements(db, facts["built_at"]), ensure_ascii=False, sort_keys=True)))
    db.commit()

    counts = {
        t: db.execute(f"SELECT COUNT(*) FROM {t}").fetchone()[0]
        for t in ("weapons", "weapon_skills", "summons", "characters", "character_skills", "classes",
                  "class_skills", "raids", "raid_enemies", "reference_teams", "effects", "character_abilities", "raid_requirements", "character_swaps", "character_strategy", "character_roles")
    }
    counts["abilities"] = json.dumps(skill_counts)
    counts["reference team style mappings"] = team_forms
    counts["weapon skills read"] = f"{ws_matched}/{ws_total}"
    counts["selectable skills read"] = f"{option_rows}/{db.execute('SELECT COUNT(*) FROM weapon_skill_options').fetchone()[0]}"
    counts["class skills read"] = f"{class_counts['skills']} skills, {class_counts['effects']} effects ({class_counts['classes']} classes)"
    counts["character effects modelled"] = f"{char_effects['modelled']}/{char_effects['effects']} ({char_effects['characters']} characters)"
    counts["raid values from pages"] = f"{raid_report['updated']} ({len(raid_report['conflicts'])} conflicts kept)"
    db.execute("VACUUM")
    coverage.validate(db)
    if problems := guards.violations(db) + equipment_stats.violations(db) + summon_auras.violations(db):
        db.close()
        raise ValueError(f"Pack refused, {len(problems)} rows break its rules:\n" + "\n".join(problems))
    report = {"built_at": now.isoformat(timespec="seconds"), "catalogs": coverage.reconcile(db, wiki),
              "source_scope": "cached acquisition snapshots; live source completeness unverified" if wiki.offline else "API acquisition snapshots",
              "network_permission": network_permission,
              "conflicts": db.conflicts, "extraction": coverage.extraction(db),
              "artwork": coverage.primary_art(db, art_dir) if art_dir is not None else None,
              "raid_info": raid_report, "encounter_timing": encounter_report, "integrity": "ok", "source_manifest": wiki.manifest}
    db.close()
    tmp.replace(out)
    report["build_seconds"] = round(time.monotonic() - started, 3)
    report["pack_bytes"] = out.stat().st_size
    coverage.write_json(out.with_suffix(".coverage.json"), report)
    return counts


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=Path, default=OUT_DIR / "game.sqlite")
    parser.add_argument("--cache", type=Path, default=CACHE_DIR)
    parser.add_argument("--raid-pages", type=Path, help="rendered raid pages with their index.json (default: raid-pages in the cache)")
    parser.add_argument("--inventory-review", type=Path, help="reviewed summon levels and Full Auto exclusions (JSON)")
    parser.add_argument("--art", type=Path, default=ROOT / "design" / "art")
    parser.add_argument("--refresh", action="store_true", help="ignore cached wiki responses (requires source permission)")
    parser.add_argument("--network-permission", help="documented permission from the wiki operators for API acquisition")
    args = parser.parse_args()
    if args.refresh and not args.network_permission:
        parser.error("The wiki disallows automated API requests; refresh requires documented operator permission")
    counts = build(args.out, Wiki(args.cache, use_cache=not args.refresh, offline=not bool(args.network_permission)),
                   art_dir=args.art, network_permission=args.network_permission, raid_pages=args.raid_pages,
                   inventory_review=args.inventory_review)
    print(f"Wrote {args.out}")
    for table, n in counts.items():
        print(f"  {table:<20} {n:>10}")


if __name__ == "__main__":
    main()
