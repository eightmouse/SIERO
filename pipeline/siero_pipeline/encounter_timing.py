"""The `encounter_timing` row: what each raid asks for and what each skill reaches towards it.

Read from the saved rendered raid pages and the saved wiki cache; nothing is downloaded. The row is
for explanations only, and a reader ignores it unless its `built_at` is the catalog's own.
"""
from __future__ import annotations

import json
from pathlib import Path

from . import encounter_pages, encounter_skills

KEY = "encounter_timing"
VERSION = 1


def compile_row(db, wiki, pages: Path, built_at: str) -> tuple[dict, dict]:
    index = json.loads((pages / "index.json").read_text(encoding="utf-8"))
    raids, report = {}, {"states": {}, "unplaced_marks": {}, "other_clauses": {}}
    for (rid,) in db.execute("SELECT id FROM raids ORDER BY id").fetchall():
        saved = index.get(rid)
        if not saved:
            raids[rid] = {"state": "not_acquired", "enemies": []}
            continue
        # raid_info has already checked every page against its digest.
        entry, found = encounter_pages.raid_entry((pages / f"{rid}.html").read_text(encoding="utf-8"), rid)
        raids[rid] = {"page": {key: saved[key] for key in ("title", "sha256", "observed_at")}, **entry}
        report["states"][entry["state"]] = report["states"].get(entry["state"], 0) + 1
        if found["placed"] != found["marks"]:
            report["unplaced_marks"][rid] = found["marks"] - found["placed"]
        if found["other_clauses"]:
            report["other_clauses"][rid] = found["other_clauses"]
    skills = {**encounter_skills.character_skills(db, wiki), **encounter_skills.class_skills(db)}
    report["skills"] = len(skills)
    return {"version": VERSION, "built_at": built_at, "raids": raids, "skills": skills}, report


def embed(db, wiki, pages: Path, built_at: str) -> dict:
    row, report = compile_row(db, wiki, pages, built_at)
    db.execute("INSERT INTO meta VALUES (?, ?)", (KEY, json.dumps(row, ensure_ascii=False, sort_keys=True)))
    return report
