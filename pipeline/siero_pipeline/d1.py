"""Offline D1 evidence inventory. Reads a matching pack, coverage report and cache.

Results are diagnostics and source-backed review fixtures, not engine contracts.
No network access or pack writes are performed.
"""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import sqlite3

from . import coverage
from .build_util import integer, text

ELEMENTS = ("fire", "water", "earth", "wind", "light", "dark")
ORDINARY_SERIES = {None, "omega", "omega rebirth", "xeno", "proven", "olden primal", "regalia"}
CHARACTER_KINDS = {"skill": "character_skills", "support": "character_passives", "ougi": "character_ougi"}


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def evidence_index(cache: Path, manifest: dict) -> tuple[dict, dict, dict]:
    """Index manifest Cargo rows and all locally acquired wikitext revisions."""
    by_file = {entry["cache_file"]: entry for entry in manifest.values()}
    rows, pages, files = defaultdict(list), defaultdict(list), {}
    for path in sorted(cache.glob("*.json")):
        if path.name.endswith(".meta.json"):
            continue
        raw = path.read_bytes()
        digest = sha(raw)
        entry = by_file.get(path.name)
        if entry and digest != entry["sha256"]:
            raise ValueError(f"Source snapshot hash mismatch: {path.name}")
        data = json.loads(raw)
        query = (entry or {}).get("parameters") or {}
        table = query.get("tables")
        files[path.name] = {"sha256": digest, "pack_source": entry is not None}
        if not table and data.get("cargoquery"):
            files[path.name]["unidentified_cargo_fields"] = sorted(data["cargoquery"][0]["title"])
        for index, item in enumerate(data.get("cargoquery", [])) if table else ():
            fields = {key.replace(" ", "_"): value for key, value in item["title"].items()}
            owner = fields.get("id") or fields.get("character_id") or fields.get("weapon_id") or fields.get("class_id") or None
            if owner or table == "class_skill":
                rows[(table, owner)].append({"file": path.name, "row": index, "fields": fields})
        for page in data.get("query", {}).get("pages", {}).values():
            if not page.get("revisions"):
                continue
            revision = page["revisions"][0]
            body = revision["slots"]["main"]["*"]
            # Preserve all distinct source versions; do not select an apparent latest legacy copy.
            ref = {"file": path.name, "title": page["title"], "revision_id": revision.get("revid"),
                   "body_sha256": sha(body.encode())}
            pages[page["title"]].append(ref)
            for match in re.finditer(r"^\s*\|\s*id\s*=\s*(\d{10})\s*$", body, re.M):
                pages[match[1]].append(ref)
    missing = sorted(set(by_file) - set(files))
    if missing:
        raise ValueError(f"Missing pack source snapshots: {missing}")
    return rows, pages, files


def catalog_sources(rows: dict, table: str, identifier: str) -> list[dict]:
    return [r for r in rows.get((table, identifier), []) if "name" in r["fields"]]


def progression(db, rows: dict, pages: dict) -> dict:
    result = {}
    for table in ("characters", "weapons", "summons", "classes"):
        entries = {}
        stage_column = "max_uncap" if table != "classes" else "NULL"
        for identifier, name, stage in db.execute(f"SELECT id,name,{stage_column} FROM {table} ORDER BY id"):
            candidates = catalog_sources(rows, table, identifier)
            titles = {r["fields"]["page"] for r in rows.get((table, identifier), []) if r["fields"].get("page")}
            if table == "classes":
                titles.add(name)
            refs = pages.get(identifier, []) + [ref for title in sorted(titles) for ref in pages.get(title, [])]
            unique_refs = {(ref["file"], ref["title"], ref["body_sha256"]): ref for ref in refs}
            entries[identifier] = {"name": name, "normalized_max_uncap": stage, "source_candidates": candidates,
                                   "page_refs": [unique_refs[key] for key in sorted(unique_refs)],
                                   "status": "source_candidates_present" if candidates else "missing_catalog_source"}
        result[table] = entries
    return result


def read_effects(db) -> dict:
    result = defaultdict(list)
    for kind, key, stat, group, value, condition, duration, stack, cap, certainty, note in db.execute(
        "SELECT source_kind,source_id,stat,modifier_group,value_json,condition,duration,stack_group,cap,certainty,note FROM effects ORDER BY id"
    ):
        result[(kind, key)].append({"stat": stat, "group": group, "value": json.loads(value), "condition": condition,
                                   "duration": duration, "stack_group": stack, "cap": cap, "certainty": certainty, "note": note})
    return result


def mechanic_rows(db, rows: dict, effects: dict) -> dict:
    result = {}
    for table, source_kind, query in (
        ("weapon_skills", "weapon_skill", "SELECT weapon_id,slot,unlock_level,name,description,icon FROM weapon_skills ORDER BY 1,2,3"),
        ("weapon_options", "weapon_option", "SELECT weapon_id,ix,key,upgrade,name,description,icon FROM weapon_skill_options ORDER BY 1,2,3,4"),
        ("character_skills", None, "SELECT character_id,kind,ix,variant,name,description,icon FROM character_skills ORDER BY 1,2,3,4"),
    ):
        output = []
        for *key, name, description, icon in db.execute(query):
            owner = key[0]
            if table == "weapon_skills":
                _, slot, unlock = key
                refs = [r for r in catalog_sources(rows, "weapons", owner) if any(
                    text(r["fields"].get(f"s{slot}{suffix}_name")) and (integer(r["fields"].get(f"s{slot}{suffix}_lvl")) or 0) == unlock
                    for suffix in ("", "u1"))]
            elif table == "weapon_options":
                _, slot, variant, upgrade = key
                refs = [r for r in rows.get(("weapon_skills", owner), []) if (integer(r["fields"].get("ix")), r["fields"].get("type"), integer(r["fields"].get("upgrade"))) == (slot, variant, upgrade)]
            else:
                _, kind, slot, variant = key
                source_kind = {"skill": "character_skill", "support": "support_skill", "ougi": "ougi"}[kind]
                refs = [r for r in rows.get((CHARACTER_KINDS[kind], owner), []) if (integer(r["fields"].get("ix")) or 0, text(r["fields"].get("type")) or "") == (slot, variant)]
            # Character effect source keys omit the variant, so matching effects cannot certify a form.
            effect_key = ":".join(map(str, key[:3] if table == "character_skills" else key))
            extracted = effects.get((source_kind, effect_key), [])
            status = "missing_description" if not description else ("effect_present_review_required" if extracted else "no_effect_record")
            if table == "weapon_skills" and (not icon or "blank" in icon.lower()):
                status = "blank_or_missing_icon_review"
            output.append({"key": key, "name": name, "description": description, "source_refs": refs,
                           "effect_kind": source_kind, "effect_key": effect_key, "effect_count": len(extracted), "status": status})
        result[table] = output
    class_skills = []
    class_effects = defaultdict(list)
    for (kind, key), extracted in effects.items():
        if kind == "class_skill":
            for name in {e["value"].get("name") for e in extracted if e["value"].get("name")}:
                class_effects[(key.split(":")[0], name)].append(key)
    for owner, ix, name, description in db.execute("SELECT class_id,ix,name,description FROM class_skills ORDER BY 1,2,3"):
        refs = [r for r in rows.get(("class_skill", owner), []) if text(r["fields"].get("name")) == name]
        keys = sorted(class_effects[(owner, name)])
        class_skills.append({"key": [owner, ix, name], "description": description, "source_refs": refs,
                             "candidate_effect_keys": keys, "status": "unbound_class_identity" if owner is None else ("effect_candidate_review_required" if keys else "no_effect_record")})
    result["class_skills"] = class_skills
    auras = []
    for identifier, main, sub in db.execute("SELECT id,aura,sub_aura FROM summons ORDER BY id"):
        refs = catalog_sources(rows, "summons", identifier)
        for kind, description in (("main", main), ("sub", sub)):
            key = f"{identifier}:{kind}"
            extracted = effects.get(("summon_aura", key), [])
            auras.append({"key": key, "description": description, "source_refs": refs, "effects": extracted,
                          "status": "no_local_description" if not description else ("effect_present_review_required" if extracted else "no_effect_record")})
    result["auras"] = auras
    return result


def eligibility(db, effects: dict) -> dict:
    """Explain conservative data gates; remaining candidates are an upper bound."""
    skills, options = defaultdict(list), set()
    for identifier, slot, unlock, icon, description in db.execute("SELECT weapon_id,slot,unlock_level,icon,description FROM weapon_skills"):
        if "blank" not in (icon or "").lower() or any(word in (description or "").lower() for word in ("gauph key", "pendulum")):
            skills[identifier].append(f"{identifier}:{slot}:{unlock}")
    options.update(r[0] for r in db.execute("SELECT DISTINCT weapon_id FROM weapon_skill_options"))
    result = {}
    for identifier, name, element, rarity, series, atk, stage in db.execute("SELECT id,name,element,rarity,series,atk_max,max_uncap FROM weapons ORDER BY id"):
        reasons = []
        if rarity != "SSR": reasons.append("rarity_outside_pilot")
        if series not in ORDINARY_SERIES: reasons.append("series_outside_reviewed_rules")
        if identifier in options: reasons.append("selectable_skill_slots")
        if not atk or atk <= 0: reasons.append("missing_positive_atk")
        unread = [key for key in skills[identifier] if not effects.get(("weapon_skill", key))]
        if unread: reasons.append("unread_skill_rows")
        if not any(effects.get(("weapon_skill", key)) for key in skills[identifier]): reasons.append("no_effect_rows_in_checked_slots")
        result[identifier] = {"name": name, "element": element, "rarity": rarity, "series": series, "max_uncap": stage,
                              "data_gate_reasons": reasons, "unread_skill_keys": unread,
                              "remaining_engine_checks": "stage, skill level, applicable values/conditions, slot legality and ownership"}
    return result


def conflicts_with_sources(conflicts: list, rows: dict, pages: dict, mechanics: dict) -> list:
    result = []
    for conflict in conflicts:
        table, key = conflict["table"], conflict["key"]
        owner = key.get("id") or key.get("character_id") or key.get("weapon_id")
        if table in ("character_skills", "weapon_skills"):
            fields = (("character_id", "kind", "ix", "variant") if table == "character_skills" else ("weapon_id", "slot", "unlock_level"))
            refs = next((r["source_refs"] for r in mechanics[table] if r["key"] == [key[f] for f in fields]), [])
        elif table == "sources":
            refs = [r for r in rows.get((key["kind"] + "s", owner), []) if "obtain_text" in r["fields"]]
        else:
            refs = catalog_sources(rows, "characters", owner)
        titles = {r["fields"]["page"] for r in rows.get(("characters", owner), []) if r["fields"].get("page")}
        if table == "character_strategy":
            refs = refs + [ref for title in sorted(titles) for suffix in ("/Strategy", "/Strategy/Ratings") for ref in pages.get(title + suffix, [])]
        result.append({**conflict, "source_candidates": refs, "status": "requires_identity_or_progression_review"})
    return result


def summary(db, facts: dict, mechanics: dict, weapons: dict) -> dict:
    result = {}
    elements = {t: dict(db.execute(f"SELECT id,element FROM {t}")) for t in ("weapons", "summons", "characters")}
    for el in ELEMENTS:
        actors = [a for a in facts["actors"].values() if a["element"] == el]
        ssr = [w for w in weapons.values() if w["element"] == el and w["rarity"] == "SSR"]
        entry = {"ssr_actors": len(actors), "actors_with_facts": sum(bool(a["skills"]) for a in actors),
                 "ssr_weapons": len(ssr), "weapons_passing_basic_data_gates_upper_bound": sum(not w["data_gate_reasons"] for w in ssr),
                 "weapon_gate_reasons_overlapping": dict(Counter(reason for w in ssr for reason in w["data_gate_reasons"]))}
        for key, table in (("weapon_skills", "weapons"), ("weapon_options", "weapons"), ("character_skills", "characters"), ("auras", "summons")):
            records = [r for r in mechanics[key] if elements[table].get(r["key"].split(":")[0] if key == "auras" else r["key"][0]) == el]
            entry[key] = dict(Counter(r["status"] for r in records))
            if key == "auras":
                entry["auras_by_role"] = {role: dict(Counter(r["status"] for r in records if r["key"].endswith(":" + role))) for role in ("main", "sub")}
        result[el] = entry
    return result


def fixtures(db, mechanics: dict, progression_rows: dict, conflicts: list, effects: dict, encounters: list) -> list:
    """Select deterministic examples for semantic review, without expected gameplay results."""
    cases = []
    patterns = {"targeted": r"\b(?:another|one|target) (?:\w+ )?ally\b", "conditional": r"\b(?:when|if|only|requires|consumes)\b",
                "stacking": r"stackable|does not stack|can.t be removed", "duration": r"duration:|\d+ turns?", "progression": r"at level|lvl |uncap"}
    owners = {t: dict(db.execute(f"SELECT id,element FROM {t}")) for t in ("characters", "weapons", "summons")}
    ssr = {t: {r[0] for r in db.execute(f"SELECT id FROM {t} WHERE rarity='SSR'")} for t in owners}
    for el in ELEMENTS:
        for family, pattern in patterns.items():
            match = next((r for r in mechanics["character_skills"] if r["key"][0] in ssr["characters"] and owners["characters"].get(r["key"][0]) == el and r["source_refs"] and re.search(pattern, r["description"] or "", re.I)), None)
            if match: cases.append({"family": family, "element": el, "row": match, "existing_effects": effects.get((match["effect_kind"], match["effect_key"]), []), "review": "agree applicability and positive/negative evaluator expectation"})
        for table, role in (("weapon_options", None), ("auras", "main"), ("auras", "sub")):
            owner_table = "weapons" if table == "weapon_options" else "summons"
            candidates = []
            for row in mechanics[table]:
                identifier = row["key"].split(":")[0] if role else row["key"][0]
                if identifier in ssr[owner_table] and owners[owner_table].get(identifier) == el and row["source_refs"] and row["description"] and (not role or row["key"].endswith(":" + role)):
                    candidates.append(row)
            for status in ("effect_present_review_required", "no_effect_record"):
                match = next((r for r in candidates if r["status"] == status), None)
                if match: cases.append({"family": table if role is None else role + "_aura", "element": el, "row": match, "existing_effects": match.get("effects", effects.get((match.get("effect_kind"), match.get("effect_key")), [])), "review": "agree complete effect and stage applicability"})
        encounter = next((r for r in encounters if r.get("facts", {}).get("foe") == el and r["source_page_refs"] and any(r["facts"].get(k) for k in ("window", "hits", "skill_reduction"))), None)
        if encounter:
            cases.append({"family": "encounter_requirement", "foe_element": el, "evidence": encounter, "review": "separate available tools, timing, and actual cancellation"})
    for row in mechanics["class_skills"]:
        if row["source_refs"] and re.search(r"master|level", row["description"] or "", re.I):
            cases.append({"family": "class_progression", "row": row, "review": "agree unlock state and class skill identity"})
            break
    for table, entries in progression_rows.items():
        for identifier, entry in entries.items():
            if entry["normalized_max_uncap"] == 6 and entry["source_candidates"]:
                cases.append({"family": "progression_stage_six", "table": table, "id": identifier, "evidence": entry,
                              "review": "verify stage-specific fields, do not assume source field suffix equals uncap"})
                break
    for conflict in conflicts:
        if conflict["table"] in ("characters", "weapon_skills") or (conflict["table"] == "character_skills" and conflict["key"].get("ix") == 0 and conflict["key"].get("character_id") == "3040536000"):
            cases.append({"family": "divergent_identity", "evidence": conflict, "review": "resolve source identity and activation state"})
    return cases


def effect_fields(effects: dict) -> dict:
    grouped = defaultdict(list)
    for (kind, _), records in effects.items():
        grouped[kind].extend(records)
    return {kind: {"rows": len(records), "stat_groups": dict(Counter(f"{r['stat']}:{r['group']}" for r in records)),
                   "conditions_as_stored": dict(Counter(r["condition"] or "<null>" for r in records)),
                   "with_duration": sum(r["duration"] is not None for r in records),
                   "with_stack_group": sum(r["stack_group"] is not None for r in records),
                   "with_cap": sum(r["cap"] is not None for r in records),
                   "certainty": dict(Counter(r["certainty"] for r in records))}
            for kind, records in grouped.items()}


def report(pack: Path, cache: Path, build_report: Path) -> dict:
    baseline = json.loads(build_report.read_text(encoding="utf-8"))
    with sqlite3.connect(pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        coverage.validate(db)
        meta = dict(db.execute("SELECT key,value FROM meta"))
        facts = json.loads(meta["composition"])
        if baseline["built_at"] != meta["built_at"] or facts["built_at"] != meta["built_at"]:
            raise ValueError("Pack, facts and coverage build stamps differ")
        rows, pages, files = evidence_index(cache, baseline["source_manifest"])
        progress = progression(db, rows, pages)
        effects = read_effects(db)
        mechanics = mechanic_rows(db, rows, effects)
        weapons = eligibility(db, effects)
        conflicts = conflicts_with_sources(baseline["conflicts"], rows, pages, mechanics)
        encounters = [dict(row, facts=facts["raids"].get(row.get("id"), {}),
                           source_page_refs=pages.get(row.get("template"), []) + pages.get(row["link"].split("#")[0].replace("_", " "), []))
                      for row in baseline["catalogs"]["raids"]["source_links"]]
        return {"pack_sha256": sha(pack.read_bytes()), "built_at": meta["built_at"], "schema_version": meta["schema_version"],
                "facts_version": facts["version"], "source_files": files, "progression": progress, "mechanics": mechanics,
                "equipment": weapons, "divergent_candidates": conflicts, "six_elements": summary(db, facts, mechanics, weapons),
                "existing_extraction": coverage.extraction(db), "effect_fields": effect_fields(effects), "encounter_source_inventory": encounters,
                "summon_calls": {"catalog_call_fields_acquired": False, "summon_id_page_refs": sum(bool(pages.get(identifier)) for identifier in progress["summons"]),
                                 "status": "requires additional source evidence and a coordinated call representation"},
                "fixtures": fixtures(db, mechanics, progress, conflicts, effects, encounters),
                "support_boundary": "Diagnostic source and extraction evidence; evaluator support and gameplay validation require separate TBE review."}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    parser.add_argument("--coverage", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--fixtures-out", type=Path, help="Optional compact review fixture bundle")
    args = parser.parse_args()
    destinations = [args.out] + ([args.fixtures_out] if args.fixtures_out else [])
    for destination in destinations:
        if (destination.suffix != ".json" or destination.resolve() in {args.coverage.resolve(), args.pack.resolve()}
                or destination.resolve().is_relative_to(args.cache.resolve())):
            parser.error("Choose separate JSON output paths outside the source cache")
    if len({path.resolve() for path in destinations}) != len(destinations):
        parser.error("Report and fixtures destinations must differ")
    data = report(args.pack, args.cache, args.coverage)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    coverage.write_json(args.out, data)
    if args.fixtures_out:
        args.fixtures_out.parent.mkdir(parents=True, exist_ok=True)
        coverage.write_json(args.fixtures_out, {key: data[key] for key in ("pack_sha256", "built_at", "schema_version", "facts_version", "source_files", "fixtures", "support_boundary")})
    print(f"Wrote {args.out}: {len(data['fixtures'])} review fixtures, {len(data['divergent_candidates'])} divergent records")


if __name__ == "__main__":
    main()
