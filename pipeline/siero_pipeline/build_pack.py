"""Builds a SIERO game data pack (SQLite) from gbf.wiki.

Usage, from the repository root:
    python -m pipeline.siero_pipeline.build_pack            # full build
    python -m pipeline.siero_pipeline.build_pack --refresh  # ignore the cache

The schema comes from crates/siero-core/schema/game.sql, the same file the app
uses, so the pack and the app can never disagree on table layout.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import re
import sqlite3
from pathlib import Path

from .wiki import Wiki
from .build_util import ELEMENTS, clean, element, integer, last, text  # noqa: F401 (re-exported for tests)
from . import abilities, roles, strategy, character_effects, class_effects, content, effects, raid_threats, references, sources

ROOT = Path(__file__).resolve().parents[2]
SCHEMA = ROOT / "crates" / "siero-core" / "schema" / "game.sql"
SCHEMA_VERSION = 8  # keep in step with GAME_SCHEMA_VERSION in db.rs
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


def build(out: Path, wiki: Wiki) -> dict[str, int]:
    out.parent.mkdir(parents=True, exist_ok=True)
    tmp = out.with_suffix(".tmp")
    tmp.unlink(missing_ok=True)

    db = sqlite3.connect(tmp)
    db.executescript(SCHEMA.read_text(encoding="utf-8"))

    weapons = wiki.cargo("weapons", WEAPON_FIELDS)
    for w in weapons:
        if not text(w.get("id")) or not text(w.get("name")) or "_" in w["id"]:
            continue  # "_note" rows are wiki stand-ins, not real weapons
        db.execute(
            "INSERT OR IGNORE INTO weapons VALUES (?,?,?,?,?,?,?,?,?,?)",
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
                db.execute(
                    "INSERT OR IGNORE INTO weapon_skills VALUES (?,?,?,?,?,?)",
                    (
                        w["id"].strip(), slot, integer(w.get(f"s{slot}{suffix}_lvl")) or 0, name,
                        text(w.get(f"s{slot}{suffix}_icon")), clean(w.get(f"s{slot}{suffix}_desc")),
                    ),
                )

    summons = wiki.cargo("summons", SUMMON_FIELDS)
    for s in summons:
        if not text(s.get("id")) or not text(s.get("name")):
            continue
        db.execute(
            "INSERT OR IGNORE INTO summons VALUES (?,?,?,?,?,?,?,?,?,?,?)",
            (
                s["id"].strip(), s["name"].strip(), text(s.get("series")),
                (text(s.get("rarity")) or "N").upper(), element(s.get("element")),
                integer(s.get("evo_max")) or 3, integer(last(s, "atk")), integer(last(s, "hp")),
                clean(last(s, "aura")), clean(last(s, "subaura")), text(s.get("img_square")),
            ),
        )

    # Player-chosen skills (Ultima keys, Opus pendulums/chains, ...): every option.
    effects.weapon_options(db, wiki)

    # Numbers behind the text: weapon skills and summon auras become effects.
    index = effects.load_index(wiki)
    ws_matched, ws_total = effects.weapon_skill_effects(db, index)
    aura_rows = effects.summon_aura_effects(db)
    option_rows = effects.option_effects(db, index)

    skill_counts = content.characters(db, wiki)
    char_effects = character_effects.write(db, wiki)
    class_skills = content.classes(db, wiki)
    class_counts = class_effects.write(db, wiki)
    raid_raw: dict = {}
    raid_count = content.raids(db, wiki, raid_raw)
    raid_threats.write(db, raid_raw)
    sources.write(db, wiki)
    reference_count = references.write(db, wiki)
    strategy.write(db, wiki)
    roles.write(db)
    abilities.build(db)
    abilities.requirements(db)
    abilities.swaps(db)

    now = dt.datetime.now(dt.timezone.utc)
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
    from .composition import compile_facts
    db.execute("INSERT INTO meta VALUES (?, ?)",
               ("composition", json.dumps(compile_facts(db, raid_raw), ensure_ascii=False, sort_keys=True)))
    db.commit()

    counts = {
        t: db.execute(f"SELECT COUNT(*) FROM {t}").fetchone()[0]
        for t in ("weapons", "weapon_skills", "summons", "characters", "character_skills", "classes",
                  "class_skills", "raids", "raid_enemies", "reference_teams", "effects", "character_abilities", "raid_requirements", "character_swaps", "character_strategy", "character_roles")
    }
    counts["weapon skills read"] = f"{ws_matched}/{ws_total}"
    counts["selectable skills read"] = f"{option_rows}/{db.execute('SELECT COUNT(*) FROM weapon_skill_options').fetchone()[0]}"
    counts["class skills read"] = f"{class_counts['skills']} skills, {class_counts['effects']} effects ({class_counts['classes']} classes)"
    counts["character effects modelled"] = f"{char_effects['modelled']}/{char_effects['effects']} ({char_effects['characters']} characters)"
    db.execute("VACUUM")
    db.close()
    tmp.replace(out)
    return counts


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=Path, default=OUT_DIR / "game.sqlite")
    parser.add_argument("--refresh", action="store_true", help="ignore cached wiki responses")
    args = parser.parse_args()

    counts = build(args.out, Wiki(CACHE_DIR, use_cache=not args.refresh))
    print(f"Wrote {args.out}")
    for table, n in counts.items():
        print(f"  {table:<20} {n:>10}")


if __name__ == "__main__":
    main()
