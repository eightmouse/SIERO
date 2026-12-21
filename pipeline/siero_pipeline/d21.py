"""D2.1 identity and progression evidence on the frozen P4.0/D1 baseline.

This offline review artifact does not define a production inventory or schema.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import sqlite3

from . import coverage, d1


# Published P4.0 contract (a127a8e), never regenerate the frozen controls here.
PACK_SHA = "f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6"
D1_REPORT_SHA = "03343f52807ef9be6f8b73d2b0e70814de37f15df40c75d17a6b09943a32264d"
D1_FIXTURE_SHA = "2447cb6dac251819d9c1d2d70276f7002a81bf09f3336f0124b46c4d6ac3d03c"
FORM_IDS = ("3040088000", "3040101000", "3040377000")
OROLOGIA = "3040536000"
STAGE_EXAMPLES = {"characters": "3040030000", "weapons": "1040017000", "summons": "2040003000"}
ZERO = re.compile(r"[+-]?0+(?:\.0+)?$")
FIELD = re.compile(r"^\s*\|\s*([\w]+)\s*=(.*)$")
PROGRESSION_FIELD = re.compile(r"^(?:id|name|class|title|style_name|base_evo|max_evo|evo_max|uncap_type|prereq|(?:min|max|flb|t5|bonus)_(?:atk|hp)|(?:atk|hp|aura|subaura)\d+|\d+star_unlock|(?:master|um)?lvl\w*_bonus|masterbonus|(?:a\d+[a-z]?|sa\d*|ougi\d*|s\d+(?:u\d+)?|ex\d+|sup\d+|master_sup\d+)_(?:name|oblevel|level|lvl|desc)|(?:master_)?sup\d+)$", re.I)


def verify(path: Path, expected: str) -> bytes:
    data = path.read_bytes()
    if d1.sha(data) != expected:
        raise ValueError(f"Frozen input digest mismatch: {path}")
    return data


def observation(fields: dict, name: str) -> dict:
    """Keep missing keys, nulls, empty strings and literal zeros distinct."""
    if name not in fields:
        return {"state": "absent"}
    value = fields[name]
    if value is None:
        state = "null"
    elif isinstance(value, str) and not value.strip():
        state = "blank"
    elif ZERO.fullmatch(str(value).strip()):
        state = "zero"
    else:
        state = "present"
    return {"state": state, "raw": value}


def level_mentions(raw: str | None) -> list[dict]:
    """Record explicit source level labels; never turn them into availability."""
    if not raw:
        return []
    labels = []
    for match in re.finditer(r"\b(?:(Master|Ultimate Mastery)\s+)?(?:Lvl|Level)\.?\s*(\d+)\b", raw, re.I):
        labels.append({"label": match[0], "level": int(match[2]), "track": (match[1] or "unspecified").lower()})
    for match in re.finditer(r"\{\{InfoOb\|([^{}]*)\}\}", raw, re.I):
        for field in match[1].split("|"):
            key, sep, value = field.partition("=")
            if sep and re.fullmatch(r"(?:obtained|enhanced\d*)", key.strip(), re.I):
                labels.append({"template": "InfoOb", "parameter": key.strip(), **observation({"value": value.strip()}, "value")})
    return labels


def page_fields(body: str, field_pattern: re.Pattern = PROGRESSION_FIELD) -> list[dict]:
    """Read only top-level named fields of a Character/Class/Weapon infobox.

    Capture entire field text, including continuation lines; retain repeated
    fields rather than interpreting templates or stripping the original markup.
    """
    lines = body.splitlines()
    start = next((i for i, line in enumerate(lines) if re.fullmatch(r"\s*\{\{(?:Character|Class|Weapon|Summon)(?:/[\w-]+)*\s*", line, re.I)), None)
    if start is None:
        return []
    depth, fields, current = 1, [], None
    for index in range(start + 1, len(lines)):
        line = lines[index]
        match = FIELD.match(line) if depth == 1 else None
        if match:
            if current:
                fields.append(current)
            current = {"field": match[1], "raw": match[2], "line": index + 1}
        elif current and not (depth == 1 and line.strip() == "}}"):
            current["raw"] += "\n" + line
        depth += line.count("{{") - line.count("}}")
        if depth <= 0:
            if current:
                fields.append(current)
            return [dict(field, level_mentions=level_mentions(field["raw"])) for field in fields if field_pattern.fullmatch(field["field"])]
    # Incomplete template boundaries are uncertain; the source page remains in cache.
    return []


class Sources:
    def __init__(self, cache: Path, files: dict):
        self.files = files
        self.data = {name: json.loads(verify(cache / name, ref["sha256"])) for name, ref in sorted(files.items())}
        self.rows: dict = {}
        self.pages: dict = {}

    def row(self, ref: dict) -> str:
        key = f"{ref['file']}:{ref['row']}"
        if key not in self.rows:
            raw = self.data[ref["file"]]["cargoquery"][ref["row"]]["title"]
            if {k.replace(" ", "_"): v for k, v in raw.items()} != ref["fields"]:
                raise ValueError(f"D1 source row differs from cached evidence: {key}")
            self.rows[key] = {"file": ref["file"], "row": ref["row"], "file_sha256": self.files[ref["file"]]["sha256"],
                              "raw_fields": raw}
        return key

    def page(self, ref: dict) -> str:
        key = f"{ref['file']}:{ref['title']}"
        if key not in self.pages:
            candidate = next(p for p in self.data[ref["file"]]["query"]["pages"].values() if p["title"] == ref["title"])
            body = candidate["revisions"][0]["slots"]["main"]["*"]
            if d1.sha(body.encode()) != ref["body_sha256"]:
                raise ValueError(f"D1 source page differs from cached evidence: {key}")
            self.pages[key] = {**ref, "file_sha256": self.files[ref["file"]]["sha256"], "fields": page_fields(body)}
        return key

    def locate(self, ref: dict) -> str:
        return self.row(ref) if "row" in ref else self.page(ref)


def field_values(page: dict, field: str) -> list[str]:
    return [entry["raw"].strip() for entry in page["fields"] if entry["field"] == field]


def progression_fields(table: str) -> list[str]:
    if table == "characters":
        return ["max_evo", "max_atk", "flb_atk", "t5_atk", "max_hp", "flb_hp", "t5_hp"]
    if table in ("weapons", "summons"):
        fields = ["evo_max", *(f"{stat}{n}" for stat in ("atk", "hp") for n in range(1, 6))]
        if table == "summons":
            fields.extend(f"{kind}{n}" for kind in ("aura", "subaura") for n in range(1, 6))
        return fields
    return []


def identities(d1_report: dict, sources: Sources) -> dict:
    result = {}
    for table, entries in d1_report["progression"].items():
        output = {}
        for identifier, entry in entries.items():
            pages = [sources.page(ref) for ref in entry["page_refs"]]
            matching_id = [key for key in pages if field_values(sources.pages[key], "id") == [identifier]]
            candidates = []
            for ref in entry["source_candidates"]:
                fields = ref["fields"]
                title = fields.get("title")
                matching = [key for key in matching_id if table != "characters" or field_values(sources.pages[key], "title") == [str(title or "").strip()]]
                observed = {name: observation(fields, name) for name in progression_fields(table)}
                maximum = observed.get("max_evo", observed.get("evo_max", {"state": "absent"}))
                candidates.append({"source": sources.row(ref), "source_title": observation(fields, "title"),
                                   "page_candidates": matching, "progression_fields": observed,
                                   "maximum_label_status": "source_declared" if (d1.integer(maximum.get("raw")) or 0) > 0 else "unresolved",
                                   "stage_mapping": "unresolved"})
            output[identifier] = {"catalog_id": identifier, "name": entry["name"], "legacy_max_uncap": entry["normalized_max_uncap"],
                                  "candidates": candidates, "page_refs": pages,
                                  "identity_status": "competing_source_candidates" if len(candidates) > 1 else ("single_source_candidate" if candidates else "missing_source")}
        result[table] = output
    return result


def page_ability_field(kind: str, slot: str) -> str | None:
    if not re.fullmatch(r"[1-9]\d*[a-z]?", slot):
        return None
    if kind == "skill":
        return f"a{slot}_name"
    if kind in ("support", "ougi"):
        prefix = "sa" if kind == "support" else "ougi"
        return f"{prefix}{'' if slot == '1' else slot}_name"
    return None


def abilities(d1_report: dict, ids: dict, sources: Sources) -> dict:
    output = {}
    for table, owner_table in (("character_skills", "characters"), ("class_skills", "classes")):
        entries = []
        for row in d1_report["mechanics"][table]:
            owner = row["key"][0]
            candidates = []
            for ref in row["source_refs"]:
                fields = ref["fields"]
                raw_slot = fields.get("ix") or ""
                kind = row["key"][1] if table == "character_skills" else "class"
                if kind == "class":
                    page_field = raw_slot if re.fullmatch(r"(?:master_)?sup\d+", raw_slot) else f"{raw_slot}_name"
                else:
                    page_field = page_ability_field(kind, raw_slot)
                page_matches = []
                for form in ids[owner_table].get(owner, {}).get("candidates", []):
                    for key in form["page_candidates"]:
                        if page_field and str(fields.get("name") or "").strip() in field_values(sources.pages[key], page_field):
                            page_matches.append({"form_source": form["source"], "page": key, "field": page_field})
                explicit = level_mentions(fields.get("obtain"))
                candidates.append({"source": sources.row(ref), "source_slot": observation(fields, "ix"),
                                   "source_variant": observation(fields, "type"), "name": fields.get("name"),
                                   "source_obtain": observation(fields, "obtain"), "level_mentions": explicit,
                                   "page_slot_matches": page_matches,
                                   "form_status": "single_form_evidence" if len({m['form_source'] for m in page_matches}) == 1 else "unresolved"})
            entries.append({"legacy_key": row["key"], "candidates": candidates,
                            "identity_status": "unbound_owner" if owner is None else ("competing_source_candidates" if len(candidates) > 1 else "source_candidate_review_required")})
        output[table] = entries
    # Preserve original weapon field identity without interpreting replacement or key effects.
    for table in ("weapon_skills", "weapon_options"):
        entries = []
        for row in d1_report["mechanics"][table]:
            candidates = []
            for ref in row["source_refs"]:
                fields = ref["fields"]
                source = sources.row(ref)
                if table == "weapon_skills":
                    _, slot, legacy_unlock = row["key"]
                    for suffix in ("", "u1"):
                        prefix = f"s{slot}{suffix}"
                        if d1.text(fields.get(prefix + "_name")) and (d1.integer(fields.get(prefix + "_lvl")) or 0) == legacy_unlock:
                            candidates.append({"source": source, "source_slot_field": prefix,
                                               "name": fields[prefix + "_name"], "source_unlock": observation(fields, prefix + "_lvl")})
                else:
                    candidates.append({"source": source, "source_slot": observation(fields, "ix"), "source_option": observation(fields, "type"),
                                       "source_upgrade": observation(fields, "upgrade"), "source_unlock": observation(fields, "lvl")})
            entries.append({"legacy_key": row["key"], "candidates": candidates,
                            "identity_status": "competing_source_candidates" if len(candidates) > 1 else "source_candidate_review_required"})
        output[table] = entries
    return output


def run(pack: Path, d1_dir: Path, cache: Path) -> dict:
    verified_pack = verify(pack, PACK_SHA)
    report = json.loads(verify(d1_dir / "report.json", D1_REPORT_SHA))
    bundle = json.loads(verify(d1_dir / "fixtures.json", D1_FIXTURE_SHA))
    if report["pack_sha256"] != d1.sha(verified_pack) or any(report[k] != v for k, v in bundle.items()):
        raise ValueError("Frozen D1 bundle and pack disagree")
    with sqlite3.connect(pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        coverage.validate(db)
        meta = dict(db.execute("SELECT key,value FROM meta"))
        facts = json.loads(meta["composition"])
        if (meta["schema_version"], facts["version"], facts["built_at"]) != (report["schema_version"], report["facts_version"], report["built_at"]):
            raise ValueError("Frozen pack metadata and D1 disagree")
    sources = Sources(cache, report["source_files"])
    ids = identities(report, sources)
    skills = abilities(report, ids, sources)
    conflicts = [{**{k: v for k, v in row.items() if k != "source_candidates"},
                  "source_candidates": [sources.locate(ref) for ref in row["source_candidates"]]}
                 for row in report["divergent_candidates"]]
    return {"evidence_format": "d2.1-review-v1", "contract_checkpoint": "a127a8e009e4ad18e663c10e4b71e7165662a930",
            "pack_sha256": PACK_SHA, "d1_report_sha256": D1_REPORT_SHA, "d1_fixture_sha256": D1_FIXTURE_SHA,
            "schema_version": meta["schema_version"], "facts_version": facts["version"], "built_at": facts["built_at"],
            "identities": ids, "ability_candidates": skills, "divergent_candidates": conflicts,
            "source_rows": sources.rows, "source_pages": sources.pages,
            "boundary": "Source observations only; progression mappings, inventory and effect semantics require joint production contract review."}


def paired_fixtures(evidence: dict) -> dict:
    ids, skills = evidence["identities"], evidence["ability_candidates"]
    cases = []
    for identifier in FORM_IDS:
        entry = ids["characters"][identifier]
        cases.append({"case": "competing_forms", "id": identifier, "observed": entry,
                      "producer_expectation": "two distinct source forms; raw zero preserved; no automatic form selection",
                      "consumer_review": "confirmed form only; ambiguous forms never combined"})
    cases.append({"case": "alternate_slots", "id": OROLOGIA, "observed": [row for row in skills["character_skills"] if row["legacy_key"] == [OROLOGIA, "skill", 0, "skill"]],
                  "producer_expectation": "preserve original alternate slots 1a, 2a, 3a", "consumer_review": "resolve legal state; no summing alternatives"})
    for table, identifier in STAGE_EXAMPLES.items():
        cases.append({"case": "stage_six", "table": table, "id": identifier, "observed": ids[table][identifier],
                      "producer_expectation": "retain explicit maximum and raw fields; stage mapping unresolved",
                      "consumer_review": "lower confirmed state uses verified values; no inferred sixth-stage value"})
    cases.append({"case": "nonconsecutive_aura_fields", "id": "2010001000", "observed": ids["summons"]["2010001000"],
                  "producer_expectation": "preserve aura1/aura2 and blank aura3–5", "consumer_review": "verify source stage mapping before using values"})
    cases.append({"case": "unbound_class_abilities", "observed": [row for row in skills["class_skills"] if row["legacy_key"][0] is None],
                  "producer_expectation": "preserve six unbound skills and original slots", "consumer_review": "no legal class assumed"})
    lecia = ids["characters"]["3040101000"]
    cases.append({"case": "explicit_lower_level_and_enhancement", "id": "3040101000", "observed": lecia,
                  "producer_expectation": "default-form a1_oblevel explicitly declares obtained=1 and enhanced=55; retain separate alternate-form fields",
                  "consumer_review": "do not grant the enhanced ability below the confirmed threshold"})
    sources = {candidate["source"] for case in cases if isinstance(case["observed"], dict) for candidate in case["observed"].get("candidates", [])}
    sources.update(candidate["source"] for case in cases if isinstance(case["observed"], list) for row in case["observed"] for candidate in row["candidates"])
    sources.update(match["form_source"] for case in cases if isinstance(case["observed"], list) for row in case["observed"] for candidate in row["candidates"] for match in candidate.get("page_slot_matches", []))
    pages = {page for case in cases if isinstance(case["observed"], dict) for page in case["observed"].get("page_refs", [])}
    pages.update(match["page"] for case in cases if isinstance(case["observed"], list) for row in case["observed"] for candidate in row["candidates"] for match in candidate.get("page_slot_matches", []))
    return {"pack_sha256": evidence["pack_sha256"], "evidence_format": evidence["evidence_format"], "cases": cases,
            "source_rows": {key: evidence["source_rows"][key] for key in sorted(sources)},
            "source_pages": {key: evidence["source_pages"][key] for key in sorted(pages)}}


def validate(evidence: dict) -> None:
    """Check the approved D2.1 producer expectations on the pinned baseline."""
    ids, skills, rows, pages = (evidence[key] for key in ("identities", "ability_candidates", "source_rows", "source_pages"))
    for identifier in FORM_IDS:
        forms = ids["characters"][identifier]["candidates"]
        if (len(forms) != 2 or len({f["source"] for f in forms}) != 2 or any(not f["page_candidates"] for f in forms)
                or {f["progression_fields"]["max_evo"]["state"] for f in forms} != {"zero", "present"}):
            raise ValueError(f"Lost form or raw progression evidence for {identifier}")
    alternate = next(row for row in skills["character_skills"] if row["legacy_key"] == [OROLOGIA, "skill", 0, "skill"])
    if {c["source_slot"]["raw"] for c in alternate["candidates"]} != {"1a", "2a", "3a"} or any(not c["page_slot_matches"] for c in alternate["candidates"]):
        raise ValueError("Lost Orologia alternate source slots")
    rabbit = ids["summons"]["2010001000"]["candidates"][0]["progression_fields"]
    if [rabbit[f"aura{n}"]["state"] for n in range(1, 6)] != ["present", "present", "blank", "blank", "blank"]:
        raise ValueError("Wind Rabbit source aura fields changed")
    for table, identifier in STAGE_EXAMPLES.items():
        entry = ids[table][identifier]
        maximum = "max_evo" if table == "characters" else "evo_max"
        if (entry["legacy_max_uncap"] != 6 or not entry["candidates"]
                or any(c["stage_mapping"] != "unresolved" or c["progression_fields"][maximum] != {"state": "present", "raw": "6"}
                       for c in entry["candidates"])):
            raise ValueError(f"Stage-six evidence or unresolved mapping lost for {identifier}")
    bahamut = ids["summons"][STAGE_EXAMPLES["summons"]]["candidates"][0]["progression_fields"]
    if bahamut["aura5"] != {"state": "blank", "raw": ""}:
        raise ValueError("Bahamut's blank fifth aura field was lost")
    lecia = ids["characters"]["3040101000"]["candidates"]
    lower = [m for form in lecia if form["source_title"].get("raw") == "Sword of Azure Guidance" for page in form["page_candidates"]
             for field in pages[page]["fields"] if field["field"] == "a1_oblevel" for m in field["level_mentions"]]
    if not {("obtained", "1"), ("enhanced", "55")} <= {(m.get("parameter"), m.get("raw")) for m in lower}:
        raise ValueError("Lost explicit lower-level and enhancement evidence")
    if sum(row["identity_status"] == "unbound_owner" for row in skills["class_skills"]) != 6:
        raise ValueError("Unbound class identities changed")
    conflicts = evidence["divergent_candidates"]
    if len(conflicts) != 114 or any(not c["source_candidates"] or any(ref not in rows and ref not in pages for ref in c["source_candidates"]) for c in conflicts):
        raise ValueError("Lost divergent source candidates")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--d1", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True, help="Fresh output directory")
    args = parser.parse_args()
    if args.out.exists() or args.out.resolve().is_relative_to(args.d1.resolve()) or args.out.resolve().is_relative_to(args.cache.resolve()):
        parser.error("Choose a fresh directory outside frozen evidence and source caches")
    data = run(args.pack, args.d1, args.cache)
    validate(data)
    args.out.mkdir(parents=True)
    coverage.write_json(args.out / "evidence.json", data)
    coverage.write_json(args.out / "fixtures.json", paired_fixtures(data))
    print(f"Wrote D2.1 evidence for {sum(map(len, data['identities'].values()))} catalog identities and {len(data['divergent_candidates'])} conflicts")


if __name__ == "__main__":
    main()
