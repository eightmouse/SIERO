"""Data completeness and extraction diagnostics, independent of engine coverage."""

from __future__ import annotations

import collections
import json
import sqlite3
from pathlib import Path

from . import art_aliases
from .build_util import ELEMENTS, integer, text


CATALOGS = ("characters", "classes", "weapons", "summons", "raids")


class AuditedConnection(sqlite3.Connection):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.conflicts: list[dict] = []


def reconcile(db, wiki) -> dict:
    catalogs = {}
    for table in CATALOGS[:-1]:
        local = {row[0] for row in db.execute(f"SELECT id FROM {table}")}
        source = set()
        excluded, missing, ambiguous = [], [], []
        for row in wiki.catalogs.get(table, []):
            identifier = text(row.get("id"))
            if table == "weapons" and identifier and "_" in identifier:
                excluded.append({"id": identifier, "reason": "wiki stand-in"})
                continue
            if not identifier or not text(row.get("name")):
                missing.append(row)
                continue
            source.add(identifier)
            fields = []
            if table != "classes":
                if (text(row.get("rarity")) or "").upper() not in {"N", "R", "SR", "SSR"}:
                    fields.append("rarity")
                if (text(row.get("element")) or "").lower() not in ELEMENTS | {"any", "all"}:
                    fields.append("element")
                stage = "max_evo" if table == "characters" else "evo_max"
                if not integer(row.get(stage)):
                    fields.append(stage)
                if table == "weapons" and not text(row.get("type")):
                    fields.append("type")
            if fields:
                normalized = dict(zip((column[1] for column in db.execute(f"PRAGMA table_info({table})")),
                                      db.execute(f"SELECT * FROM {table} WHERE id=?", (identifier,)).fetchone() or ()))
                target_fields = {"max_evo": "max_uncap", "evo_max": "max_uncap", "type": "weapon_type"}
                ambiguous.append({"id": identifier, "fields": {field: row.get(field) for field in fields},
                                  "normalized": {field: normalized.get(target_fields.get(field, field)) for field in fields},
                                  "status": "missing or ambiguous source; compatibility defaults may apply"})
        catalogs[table] = {
            "source_ids": len(source), "local_ids": len(local), "missing_local_ids": sorted(source - local),
            "local_only_ids": sorted(local - source), "excluded_source_rows": excluded,
            "missing_identity_rows": missing, "ambiguous_fields": ambiguous,
        }
    catalogs["raids"] = {"local_ids": db.execute("SELECT COUNT(*) FROM raids").fetchone()[0],
                         "source_links": wiki.encounter_inventory}
    return catalogs


def extraction(db) -> dict:
    report = {}
    for label, table, kind, id_expression in (
        ("weapon_skills", "weapon_skills", "weapon_skill", "weapon_id||':'||slot||':'||unlock_level"),
        ("weapon_options", "weapon_skill_options", "weapon_option", "weapon_id||':'||ix||':'||key||':'||upgrade"),
        ("main_auras", "summons", "summon_aura", "id||':main'"),
        ("sub_auras", "summons", "summon_aura", "id||':sub'"),
    ):
        where = {"main_auras": " WHERE aura IS NOT NULL", "sub_auras": " WHERE sub_aura IS NOT NULL"}.get(label, "")
        ids = {row[0] for row in db.execute(f"SELECT {id_expression} FROM {table}{where}")}
        parsed = {row[0] for row in db.execute("SELECT DISTINCT source_id FROM effects WHERE source_kind=?", (kind,))}
        report[label] = {"local": len(ids), "with_effects": len(ids & parsed), "without_effects": sorted(ids - parsed)}
    report["missing_descriptions"] = {
        table: [list(row) for row in db.execute(f"SELECT * FROM {table} WHERE description IS NULL OR trim(description)=''")]
        for table in ("character_skills", "weapon_skills", "weapon_skill_options", "class_skills")
    }
    report["effect_certainty"] = [list(row) for row in db.execute(
        "SELECT source_kind,certainty,count(*) FROM effects GROUP BY source_kind,certainty ORDER BY 1,2")]
    report["unstructured_effects"] = [list(row) for row in db.execute(
        "SELECT source_kind,source_id,stat,note FROM effects WHERE stat IN ('status','noted','none') ORDER BY 1,2,3,4")]
    facts = json.loads(db.execute("SELECT value FROM meta WHERE key='composition'").fetchone()[0])
    report["composition_facts"] = {"version": facts["version"], "actors": len(facts["actors"]),
                                   "actors_with_skills": sum(bool(actor["skills"]) for actor in facts["actors"].values()),
                                   "classes": len(facts["classes"]), "raids": len(facts["raids"]),
                                   "engine_support": "requires evaluator verification"}
    return report


def primary_art(db, directory: Path) -> dict:
    files = {path.name.casefold() for path in directory.iterdir() if path.is_file()} if directory.is_dir() else set()
    aliases, report = art_aliases.load(db), {}
    for table in CATALOGS:
        rarity = "rarity" if table in {"characters", "weapons", "summons"} else "NULL"
        image = "image" if table != "classes" else "NULL"
        missing, present = [], []
        for identifier, name, tier, source_file in db.execute(f"SELECT id,name,{rarity},{image} FROM {table} ORDER BY id"):
            picture = aliases.get(table, {}).get(identifier, identifier)
            filename = {"characters": f"npc_t_{identifier}.png", "weapons": f"weapon_b_{picture}.png",
                        "summons": f"summon_b_{identifier}.png", "classes": f"class_{name.lower().replace(' ', '_')}.png",
                        "raids": (source_file or "").lower()}[table]
            entry = {"id": identifier, "name": name, "rarity": tier, "filename": filename, "source_file": source_file}
            (present if filename and filename.casefold() in files else missing).append(entry)
        report[table] = {"present": len(present), "missing": missing,
                         "present_by_rarity": dict(collections.Counter(row["rarity"] or "all" for row in present)),
                         "missing_by_rarity": dict(collections.Counter(row["rarity"] or "all" for row in missing))}
    return report


def validate(db) -> None:
    integrity = db.execute("PRAGMA quick_check").fetchall()
    foreign_keys = db.execute("PRAGMA foreign_key_check").fetchall()
    if integrity != [("ok",)] or foreign_keys:
        raise ValueError(f"Invalid game pack: integrity={integrity}, foreign_keys={foreign_keys}")
    if any(not db.execute(f"SELECT EXISTS(SELECT 1 FROM {table})").fetchone()[0] for table in CATALOGS):
        raise ValueError("Game pack has an empty catalog")


def write_json(path: Path, data: dict) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(data, ensure_ascii=False, indent=2, sort_keys=True), encoding="utf-8")
    temporary.replace(path)
