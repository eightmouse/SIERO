"""Primary artwork coverage by category, element and rarity (read-only against the pack and art directory)."""

from __future__ import annotations

import argparse
import collections
import json
import sqlite3
from pathlib import Path

from .coverage import primary_art

ELEMENTED = ("characters", "weapons", "summons")


def report(db, directory: Path) -> dict:
    coverage = primary_art(db, directory)
    out = {}
    for table, data in coverage.items():
        missing = {entry["id"] for entry in data["missing"]}
        row = {"present": data["present"], "missing": len(missing), "total": data["present"] + len(missing)}
        if table in ELEMENTED:
            tally = collections.defaultdict(lambda: [0, 0])
            for identifier, element, rarity in db.execute(f"SELECT id,element,rarity FROM {table}"):
                for key in (f"element:{element}", f"rarity:{rarity}"):
                    tally[key][0] += identifier not in missing
                    tally[key][1] += 1
            row["breakdown"] = {key: f"{a}/{b}" for key, (a, b) in sorted(tally.items())}
        out[table] = row
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--art", type=Path, required=True)
    args = parser.parse_args()
    with sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        print(json.dumps(report(db, args.art), indent=1))


if __name__ == "__main__":
    main()
