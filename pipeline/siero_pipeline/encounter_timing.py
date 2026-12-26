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

# What the composition facts hold and `gives` rightly doesn't. Each was read on its page.
_COMBINED = "one combined status on the page: "
REVIEWED = {
    ("3040196000:skill:1", "debuffs"): _COMBINED + "Purifying Flame",
    ("3040217000:skill:1", "debuffs"): _COMBINED + "Grapple",
    ("3040251000:skill:1", "debuffs"): _COMBINED + "Dusky Verdict",
    ("3040255000:skill:1", "debuffs"): _COMBINED + "Passage of Peace",
    ("3040285000:skill:1", "debuffs"): _COMBINED + "Cloudcleave",
    ("3040372000:skill:1", "debuffs"): _COMBINED + "Henpecked",
    ("3040468000:skill:1", "debuffs"): _COMBINED + "Corrosion",
    ("3040537000:skill:2", "debuffs"): _COMBINED + "Gloomy Fog",
    ("3040525000:skill:3", "debuffs"): "comes after a Fate Episode, not with a level",
    ("3040528000:skill:1", "debuffs"): "comes after a Fate Episode, not with a level",
    ("3040571000:skill:2", "debuffs"): "comes after a Fate Episode, not with a level",
    ("3040241000:skill:1", "debuffs"): "the page names Foxflame as what a foe must have, not as inflicted",
}


def _label(status: str) -> str:
    """The composition facts' word for a status."""
    text = status.lower().replace("debuff resistance lowered", "debuff res. down")
    return text.replace(" (stackable)", "")


def uncovered(composition: dict, skills: dict) -> list[tuple]:
    """Every hits, dispel and debuffs entry of the composition facts that `gives` doesn't hold."""
    known = [s for actor in composition["actors"].values() for s in actor["skills"]]
    for job in composition["classes"].values():
        known += [*job["own"], *job["options"].values()]
    missing = []
    for fact in {f["source"]: f for f in known}.values():
        source = fact["source"].replace(":support:", ":none:")
        gives = skills.get(source, {}).get("gives", [])
        def of(kind):
            return [g for g in gives if g["kind"] == kind]
        if fact.get("hits") and max((g["amount"] for g in of("skill_hits")), default=0) < fact["hits"]:
            missing.append((fact["source"], "hits", fact["hits"]))
        if fact.get("dispel") and not of("dispel"):
            missing.append((fact["source"], "dispel", True))
        statuses = [_label(s) for g in of("debuffs_landed") for s in g["statuses"]]
        lacking = [d for d in fact.get("debuffs", []) if not any(d in s for s in statuses)]
        if lacking:
            missing.append((fact["source"], "debuffs", lacking))
    return sorted(missing)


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
