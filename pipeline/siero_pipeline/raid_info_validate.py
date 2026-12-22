"""Merge pack, cached-template and rendered-page raid info into a validated sidecar and an optional candidate pack.

Per field the outcome is one of:
  agreed               pack and rendered page agree (after formatting normalisation); pack text kept
  rendered_fill        pack had no value; the rendered public page supplies it
  rendered_refines     pack value is a generic placeholder; the rendered page names the actual items
  conflict             pack/cached template and rendered page disagree materially; BOTH are kept, pack value unchanged
  unavailable          neither source states it (confirmed absent from the rendered page, not merely uncached)
`honors_rec` is never written into `raid_info`: it is the wiki's "typically enough" figure, separate from the
guaranteed-by-HP minimum stored in `blue_honors`. The candidate pack changes `raid_info` values only (no schema change).

`embed` runs the same steps inside a pack build and keeps the evidence in the pack's metadata, so a rebuilt pack can
still say that sources disagree.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import re
import shutil
import sqlite3
from pathlib import Path

from . import raid_info_audit, raid_pages

CONTRACT_KEY = "raid_info_contract"
CONTRACT_VERSION = 1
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
                                     **({"alternate": rendered} if outcome == "conflict" else {}),
                                     **({"alternate": pack_value} if outcome == "rendered_refines" else {})}
        derived = (audit.get(rid, {}).get("state") or {}).get("blue_pct") == "derived"
        if entry["fields"]["blue_pct"]["state"] == "unavailable" and derived:
            entry["blue_pct_derived"] = audit[rid]["values"]["blue_pct"]
        entry["honors_rec_source"] = "rendered" if page.get("honors_rec") else ("cached_template" if entry["honors_rec"] else None)
        out[rid] = entry
    return out

COLUMN = {"host": "host_cost", "join": "join_cost", "players": "players", "blue_pct": "blue_pct",
          "honors_min": "blue_honors", "honors_rec": "blue_honors_rec"}
AGREEMENT = {"agreed": "agreed", "rendered_fill": "single_source", "pack_only": "single_source",
             "rendered_refines": "refined", "conflict": "conflict"}


def contract_rows(merged: dict, snapshots: Path, audit: dict, titles: dict, index: dict | None = None) -> dict:
    """Shape the merge result as the agreed additive contract: raid_info_field and raid_info_observation rows.

    Every raid's rendered page was fetched and parsed, so a field with no value anywhere is `unpublished`
    (scoped to that page snapshot), never `not_applicable`. `not_acquired` applies only when no page snapshot exists.
    `index` supplies each page's recorded observation time; without it the file time stands in.
    """
    fields, observations = [], []
    for rid, entry in merged.items():
        page = snapshots / f"{rid}.html"
        have_page = page.is_file()
        digest = hashlib.sha256(page.read_bytes()).hexdigest() if have_page else None
        observed = index[rid]["observed_at"] if index and have_page else (datetime.datetime.fromtimestamp(page.stat().st_mtime, datetime.timezone.utc).isoformat(timespec="seconds")
                    if have_page else None)
        locator = "https://gbf.wiki/" + titles.get(rid, "").replace(" ", "_") if rid in titles else None
        cached = (audit.get(rid) or {}).get("values") or {}
        rows = dict(entry["fields"])
        rec = entry["honors_rec"]
        rows["honors_rec"] = {"value": rec, "state": "unavailable" if rec is None else
                              ("rendered_fill" if entry["honors_rec_source"] == "rendered" else "pack_only"),
                              # The pack has no column for this figure, so a cached value comes from the template itself.
                              "cached": rec is not None and entry["honors_rec_source"] == "cached_template"}
        for name, field in rows.items():
            has = field["value"] is not None
            state = field["state"]
            if has:
                availability, agreement = "present", AGREEMENT[state]
            else:
                availability, agreement = ("unpublished" if have_page else "not_acquired"), None
            derived = name == "blue_pct" and not has and entry.get("blue_pct_derived") is not None
            if field.get("cached"):
                fields.append({"raid_id": rid, "field": COLUMN[name], "availability": availability, "agreement": agreement,
                               "derived": False, "source_kind": "cached_template", "source_locator": f"cache:{titles.get(rid)}",
                               "snapshot_digest": None})
                continue
            fields.append({"raid_id": rid, "field": COLUMN[name], "availability": availability, "agreement": agreement,
                           "derived": derived, "source_kind": "rendered_page" if state in ("rendered_fill", "rendered_refines") else
                           ("pack_snapshot" if has else ("rendered_page" if have_page else None)),
                           "source_locator": locator if state in ("rendered_fill", "rendered_refines") or not has else f"pack:raid_info/{rid}",
                           "snapshot_digest": digest if state in ("rendered_fill", "rendered_refines") or not has else None})
            if state in ("conflict", "rendered_refines"):
                stored, page_value = ((field["alternate"], field["value"]) if state == "rendered_refines"
                                      else (field["value"], field["alternate"]))
                observations.append({"raid_id": rid, "field": COLUMN[name], "value": stored,
                                     "source_kind": "pack_snapshot", "source_locator": f"pack:raid_info/{rid}",
                                     "snapshot_digest": None, "observed_at": None})
                observations.append({"raid_id": rid, "field": COLUMN[name], "value": page_value,
                                     "source_kind": "rendered_page", "source_locator": locator,
                                     "snapshot_digest": digest, "observed_at": observed})
        if entry.get("blue_pct_derived"):
            observations.append({"raid_id": rid, "field": "blue_pct", "value": entry["blue_pct_derived"], "derived": True,
                                 "source_kind": "template_formula", "source_locator": f"cache:{titles.get(rid)}",
                                 "snapshot_digest": None, "observed_at": None})
    return {"raid_info_field": fields, "raid_info_observation": observations}


def apply(db, merged: dict) -> int:
    changed = 0
    for rid, entry in merged.items():
        for name, column in FIELDS:
            field = entry["fields"][name]
            if field["state"] in ("rendered_fill", "rendered_refines"):
                value = field["value"]
                db.execute(f"UPDATE raid_info SET {column}=? WHERE raid_id=?", (value, rid))
                changed += 1
    return changed


def load_snapshots(db, snapshots: Path) -> tuple[dict, dict]:
    """The rendered page of every raid in the pack, verified against the recorded index. Offline."""
    try:
        index = json.loads((snapshots / "index.json").read_text(encoding="utf-8"))
    except FileNotFoundError:
        raise FileNotFoundError(f"Missing rendered raid pages: {snapshots / 'index.json'} (see docs/data-pipeline.md)") from None
    pages = {}
    for (rid,) in db.execute("SELECT raid_id FROM raid_info ORDER BY raid_id"):
        if rid not in index:
            raise ValueError(f"No rendered page recorded for raid {rid}")
        data = (snapshots / f"{rid}.html").read_bytes()
        if hashlib.sha256(data).hexdigest() != index[rid]["sha256"]:
            raise ValueError(f"Rendered page for {rid} differs from its recorded digest")
        pages[rid] = {"title": index[rid]["title"], **raid_pages.parse(raid_pages.page_text(data.decode("utf-8", "replace")))}
    return pages, index


def embed(db, cache: Path, snapshots: Path, built_at: str) -> dict:
    """Fills `raid_info` from the reviewed pages and stores the evidence beside it. Conflicts keep the pack value."""
    pages, index = load_snapshots(db, snapshots)
    audit = raid_info_audit.report(db, raid_info_audit.load_templates(cache))["raids"]
    merged = merge(db, pages, audit)
    contract = {"version": CONTRACT_VERSION, "built_at": built_at,
                **contract_rows(merged, snapshots, audit, {rid: page["title"] for rid, page in pages.items()}, index),
                "blue_honors_rec": {rid: entry["honors_rec"] for rid, entry in merged.items() if entry["honors_rec"] is not None}}
    updated = apply(db, merged)
    db.execute("INSERT INTO meta VALUES (?, ?)", (CONTRACT_KEY, json.dumps(contract, ensure_ascii=False, sort_keys=True)))
    return {"updated": updated, "conflicts": sorted(f"{row['raid_id']}.{row['field']}" for row in contract["raid_info_field"]
                                                     if row["agreement"] == "conflict"),
            "pages": {rid: index[rid] for rid in pages}}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--pages", type=Path, required=True)
    parser.add_argument("--audit", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--snapshots", type=Path, help="Rendered page HTML directory, enables contract rows")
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
    document = {"raids": merged, "state_counts": tally}
    if args.snapshots:
        titles = {rid: info["title"] for rid, info in pages.items()}
        document["contract"] = contract_rows(merged, args.snapshots, audit, titles)
    args.out.write_text(json.dumps(document, indent=1, ensure_ascii=False), encoding="utf-8")
    print(json.dumps(tally, indent=1))
    if args.candidate_pack:
        shutil.copyfile(args.pack, args.candidate_pack)
        with sqlite3.connect(args.candidate_pack) as db:
            print("updated", apply(db, merged), "values")
            assert db.execute("PRAGMA quick_check").fetchall() == [("ok",)] and not db.execute("PRAGMA foreign_key_check").fetchall()


if __name__ == "__main__":
    main()
