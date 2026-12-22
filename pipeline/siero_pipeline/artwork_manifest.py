"""Build an acquisition manifest for missing primary art from the gbf.wiki original-file layout.

Original files live at /images/<md5[0]>/<md5[:2]>/<File_name> (MediaWiki hashed layout), the same
URL each File page links as its original. The names are derived from the catalog's own source_file
(characters, raids) or the documented Weapon_b_/Summon_b_ families, never guessed from other fields.
Run `artwork --acquire` on the result; the downloader enforces robots.txt and the crawl delay.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sqlite3
import urllib.parse
from pathlib import Path

from .artwork import plan

PERMISSION = ("ACCESS: gbf.wiki robots.txt (checked 2026-12-21) allows /images/ paths at a 5 s crawl delay. "
              "RIGHTS: Cygames owns the artwork and no licence was obtained; the owner decided on 2026-12-21 to use "
              "public files for private, noncommercial local development only. No redistribution until rights are cleared")
FAMILY = {"weapons": "Weapon_b_{id}.png", "summons": "Summon_b_{id}.png"}


def source_name(entry: dict) -> str:
    if entry["category"] in FAMILY:
        return FAMILY[entry["category"]].format(id=entry["id"])
    return entry["source_file"]


def original_url(name: str) -> str:
    digest = hashlib.md5(name.replace(" ", "_").encode("utf-8")).hexdigest()
    return f"https://gbf.wiki/images/{digest[0]}/{digest[:2]}/{urllib.parse.quote(name.replace(' ', '_'))}"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--art", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--category", action="append", help="Limit to a category; repeatable")
    parser.add_argument("--limit", type=int)
    args = parser.parse_args()
    with sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        pending = plan(db, args.art)
    rows = [{"filename": e["filename"], "source_url": original_url(source_name(e)), "permission": PERMISSION}
            for e in pending if not args.category or e["category"] in args.category]
    args.out.write_text(json.dumps(rows[:args.limit], indent=1), encoding="utf-8")
    print(f"{len(rows[:args.limit])} entries")


if __name__ == "__main__":
    main()
