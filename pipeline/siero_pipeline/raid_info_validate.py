"""Merge pack, cached-template and rendered-page raid info into a validated sidecar and an optional candidate pack.

Per field the outcome is one of:
  agreed               pack and rendered page agree (after formatting normalisation); pack text kept
  rendered_fill        pack had no value; the rendered public page supplies it
  rendered_refines     pack value is a generic placeholder; the rendered page names the actual items
  conflict             pack/cached template and rendered page disagree materially; BOTH are kept, pack value unchanged
  unavailable          neither source states it (confirmed absent from the rendered page, not merely uncached)
`honors_rec` is never written into the pack: it is the wiki's "typically enough" figure, separate from the
guaranteed-by-HP minimum stored in `blue_honors`. The candidate pack changes `raid_info` values only (no schema change).
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import sqlite3
from pathlib import Path

FIELDS = (("host", "host_cost"), ("join", "join_cost"), ("players", "players"), ("blue_pct", "blue_pct"),
          ("honors_min", "blue_honors"))
PLACEHOLDER = re.compile(r"Odious Unique Item", re.I)


def canon_host(value: str) -> frozenset:
    value = re.sub(r",?\s*1/day", "", value.lower())
    value = value.replace(" or ", ", ")
    value = re.sub(r"(\d+)×\s*", "", value)
    value = re.sub(r"\s*×\s*\d+", "", value)
    value = re.sub(r"(?<=ap)\s+", ", ", value)
    return frozenset(part.strip() for part in re.split(r",", value) if part.strip())


def compare(field: str, pack, rendered) -> str:
    if rendered is None and pack is None:
        return "unavailable"
    if pack is None:
        return "rendered_fill"
    if rendered is None:
        return "pack_only"
    if field == "host":
        if PLACEHOLDER.search(str(pack)):
            return "rendered_refines"
        return "agreed" if canon_host(str(pack)) == canon_host(str(rendered)) else "conflict"
    if field == "honors_min":
        return "agreed" if abs(pack - rendered) <= 5000 else "conflict"
    return "agreed" if str(pack) == str(rendered) else "conflict"


def merge(db, pages: dict, audit: dict) -> dict:
    out = {}
    for rid, *row in db.execute("SELECT raid_id,host_cost,join_cost,players,blue_pct,blue_honors FROM raid_info ORDER BY raid_id"):
        page = pages.get(rid, {})
        entry = {"fields": {}, "honors_rec": page.get("honors_rec") or (audit.get(rid, {}).get("values") or {}).get("honors_rec")}
        for (name, _), pack_value in zip(FIELDS, row):
            rendered = page.get(name)
            outcome = compare(name, pack_value, rendered)
            value = pack_value if outcome in ("agreed", "conflict", "pack_only") else rendered
            entry["fields"][name] = {"value": value, "state": outcome,
                                     **({"alternate": rendered} if outcome in ("conflict", "rendered_refines") else {})}
        derived = (audit.get(rid, {}).get("state") or {}).get("blue_pct") == "derived"
        if entry["fields"]["blue_pct"]["state"] == "unavailable" and derived:
            entry["blue_pct_derived"] = audit[rid]["values"]["blue_pct"]
        entry["honors_rec_source"] = "rendered" if page.get("honors_rec") else ("cached_template" if entry["honors_rec"] else None)
        out[rid] = entry
    return out


def apply(db, merged: dict) -> int:
    changed = 0
    for rid, entry in merged.items():
        for name, column in FIELDS:
            field = entry["fields"][name]
            if field["state"] in ("rendered_fill", "rendered_refines"):
                value = field["value"] if field["state"] == "rendered_fill" else field["alternate"]
                db.execute(f"UPDATE raid_info SET {column}=? WHERE raid_id=?", (value, rid))
                changed += 1
    return changed


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--pages", type=Path, required=True)
    parser.add_argument("--audit", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--candidate-pack", type=Path)
    args = parser.parse_args()
    pages = json.loads(args.pages.read_text(encoding="utf-8"))
    audit = json.loads(args.audit.read_text(encoding="utf-8"))["raids"]
    with sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        merged = merge(db, pages, audit)
    tally: dict = {}
    for entry in merged.values():
        for name, field in entry["fields"].items():
            tally.setdefault(name, {}).setdefault(field["state"], 0)
            tally[name][field["state"]] += 1
    args.out.write_text(json.dumps({"raids": merged, "state_counts": tally}, indent=1, ensure_ascii=False), encoding="utf-8")
    print(json.dumps(tally, indent=1))
    if args.candidate_pack:
        shutil.copyfile(args.pack, args.candidate_pack)
        with sqlite3.connect(args.candidate_pack) as db:
            print("updated", apply(db, merged), "values")
            assert db.execute("PRAGMA quick_check").fetchall() == [("ok",)] and not db.execute("PRAGMA foreign_key_check").fetchall()


if __name__ == "__main__":
    main()
