"""Audit raid hosting, joining and blue-chest data against cached instance templates (offline, read-only).

Writes a candidate sidecar keyed by raid id. It never alters the pack. Each field carries an explicit state:
  recorded            value read from the cached instance template
  derived             value computed from other recorded fields (basis given)
  wrapper_unavailable the instance delegates to a wrapper template that is not in the snapshot
  absent_in_source    the cached template has no such field and no wrapper that could supply it

`loot_blue_contribution_rec` semantics (validated against every cached template that carries it):
  * With `_min` also present, rec = min's formula x 1.1 (10% margin) in most cases, but the two can use
    different HP bases (Tiamat/Colossus/Luminiera: rec < min) or rec can be a rounded literal (Lindwurm).
    It is therefore a *recommended* target, not a threshold, and must not overwrite honors_min.
  * With `_min` absent (Ennead, Revans, Mastery Trials), rec = HP / 100 x share with no margin, i.e. the
    same quantity `_min` expresses. It is reported as honors_rec only; whether it is the guaranteed
    threshold is unconfirmed.
"""

from __future__ import annotations

import argparse
import glob
import json
import re
import sqlite3
from pathlib import Path

from .content import _expr, _items, _raid_field, clean, integer

FORMULA = re.compile(r"#expr:\s*([\d.]+)\s*/\s*100\s*\*\s*([\d.]+)(?:\s*\*\s*([\d.]+))?\s*(?:round\s*(-?\d+))?")


def load_templates(cache: Path) -> dict[str, list[str]]:
    pages: dict[str, list[str]] = {}
    for path in sorted(glob.glob(str(cache / "*.json"))):
        try:
            data = json.loads(Path(path).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        for page in ((data.get("query") or {}).get("pages") or {}).values():
            title = page.get("title", "")
            try:
                body = page["revisions"][0]["slots"]["main"]["*"]
            except (KeyError, IndexError, TypeError):
                continue
            if title.startswith("Raids:") and body not in pages.setdefault(title, []):
                pages[title].append(body)
    return pages


def formula(value: str | None) -> dict | None:
    m = FORMULA.search(value or "")
    if not m:
        return None
    return {"hp_basis": float(m.group(1)), "share": float(m.group(2)),
            "margin": float(m.group(3)) if m.group(3) else None}


def wrapper(body: str) -> str | None:
    m = re.search(r"\{\{\s*(Raids:[^|\n}]+?)\s*(?:\||\n)", body)
    return m.group(1) if m else None


def audit_one(body: str) -> dict:
    wrap = wrapper(body)
    raw_pct = _raid_field(body, "loot_blue_contribution")
    pct = (clean(raw_pct) or "").strip() or None if raw_pct else None
    raw_min, raw_rec = _raid_field(body, "loot_blue_contribution_min"), _raid_field(body, "loot_blue_contribution_rec")
    values = {"host": _items(_raid_field(body, "cost_host")), "join": _items(_raid_field(body, "cost_join")),
              "players": integer(_raid_field(body, "participants")), "blue_pct": pct,
              "honors_min": _expr(raw_min), "honors_rec": _expr(raw_rec)}
    states = {}
    for key, value in values.items():
        states[key] = "recorded" if value is not None else ("wrapper_unavailable" if wrap else "absent_in_source")
    rec_formula = formula(raw_rec) or formula(raw_min)
    if pct is None and rec_formula:
        values["blue_pct"] = f"{rec_formula['share'] * 100:g}%"
        states["blue_pct"] = "derived"
    return {"values": values, "state": states, "wrapper": wrap,
            "honors_rec_basis": {"formula": formula(raw_rec), "min_formula": formula(raw_min),
                                 "literal": raw_rec is not None and formula(raw_rec) is None}}


def report(db, pages: dict[str, list[str]]) -> dict:
    by_slug = {re.sub(r"[^a-z0-9]+", "-", t.split(":", 1)[-1].lower()).strip("-"): b for t, b in pages.items()}
    out, checks = {}, {"share_matches_pct": 0, "share_differs_from_pct": [], "rec_below_min": [], "rec_over_min": 0}
    for rid, title in db.execute("SELECT id, page FROM raids ORDER BY id"):
        bodies = by_slug.get(rid, [])
        if not bodies:
            out[rid] = {"page": title, "template": "not_cached"}
            continue
        results = [audit_one(body) for body in bodies]
        entry = {"page": title, **results[0]}
        if any(r["values"] != results[0]["values"] for r in results[1:]):
            entry["divergent_snapshots"] = [r["values"] for r in results]
        out[rid] = entry
        v, basis = entry["values"], entry["honors_rec_basis"]
        stated = entry["state"]["blue_pct"] == "recorded"
        for f in (basis["formula"], basis["min_formula"]):
            if f and stated:
                same = abs(float(v["blue_pct"].rstrip("%")) - f["share"] * 100) < 1e-6
                checks["share_matches_pct"] += same
                if not same:
                    checks["share_differs_from_pct"].append(rid)
        if v["honors_min"] and v["honors_rec"]:
            if v["honors_rec"] < v["honors_min"]:
                checks["rec_below_min"].append(rid)
            else:
                checks["rec_over_min"] += 1
    counts = {}
    for entry in out.values():
        for field, state in (entry.get("state") or {}).items():
            counts.setdefault(field, {}).setdefault(state, 0)
            counts[field][state] += 1
    return {"raids": out, "state_counts": counts, "rec_validation": checks}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    with sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        data = report(db, load_templates(args.cache))
    args.out.write_text(json.dumps(data, indent=1, ensure_ascii=False), encoding="utf-8")
    print(json.dumps({"state_counts": data["state_counts"], "rec_validation": data["rec_validation"]}, indent=1))


if __name__ == "__main__":
    main()
