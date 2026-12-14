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
import re
import sqlite3
from pathlib import Path

from .wiki import Wiki

ROOT = Path(__file__).resolve().parents[2]
SCHEMA = ROOT / "crates" / "siero-core" / "schema" / "game.sql"
SCHEMA_VERSION = 1  # keep in step with GAME_SCHEMA_VERSION in db.rs
OUT_DIR = ROOT / "pipeline" / "out"
CACHE_DIR = ROOT / "pipeline" / ".cache"

ELEMENTS = {"fire", "water", "earth", "wind", "light", "dark"}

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


def text(v: str | None) -> str | None:
    v = (v or "").strip()
    return v or None


def integer(v: str | None) -> int | None:
    try:
        return int(str(v).replace(",", ""))
    except (TypeError, ValueError):
        return None


def last(row: dict, prefix: str, count: int = 5):
    """Value at the highest uncap stage that has one: atk5, then atk4, and so on.
    The wiki fills unused stages with "0", which counts as missing."""
    for i in range(count, 0, -1):
        v = text(row.get(f"{prefix}{i}"))
        if v and v != "0":
            return v
    return None


_REF_MARKER = re.compile("\x7f'\"`UNIQ--[^\x7f]*\x7f")
_LINK = re.compile(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]")
_TEMPLATE = re.compile(r"\{\{[^{}]*\}\}")
_TAG = re.compile(r"<(?!br)[^>]+>")


def clean(v: str | None) -> str | None:
    """Wikitext to plain text: links keep their label, markup and references go,
    line breaks stay as newlines."""
    v = text(v)
    if not v:
        return None
    v = _REF_MARKER.sub("", v)
    v = re.sub(r"<br\s*/?>", "\n", v, flags=re.I)
    v = _LINK.sub(r"\1", v)
    v = _TEMPLATE.sub("", v)
    v = _TAG.sub("", v)
    v = v.replace("'''", "").replace("''", "")
    v = re.sub(r"[ \t]+", " ", v)
    v = re.sub(r"\n\s*", "\n", v)
    return text(v)


def element(v: str | None) -> str:
    v = (v or "").strip().lower()
    return v if v in ELEMENTS else "any"


def build(out: Path, wiki: Wiki) -> dict[str, int]:
    out.parent.mkdir(parents=True, exist_ok=True)
    tmp = out.with_suffix(".tmp")
    tmp.unlink(missing_ok=True)

    db = sqlite3.connect(tmp)
    db.executescript(SCHEMA.read_text(encoding="utf-8"))

    weapons = wiki.cargo("weapons", WEAPON_FIELDS)
    for w in weapons:
        if not text(w.get("id")) or not text(w.get("name")):
            continue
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

    now = dt.datetime.now(dt.timezone.utc)
    db.executemany(
        "INSERT INTO meta VALUES (?, ?)",
        [
            ("schema_version", str(SCHEMA_VERSION)),
            ("pack_version", now.strftime("%Y.%m.%d")),
            ("built_at", now.isoformat(timespec="seconds")),
            ("source", "gbf.wiki (CC BY-SA 3.0)"),
        ],
    )
    db.commit()

    counts = {
        t: db.execute(f"SELECT COUNT(*) FROM {t}").fetchone()[0]
        for t in ("weapons", "weapon_skills", "summons")
    }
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
        print(f"  {table:<14} {n:>6}")


if __name__ == "__main__":
    main()
