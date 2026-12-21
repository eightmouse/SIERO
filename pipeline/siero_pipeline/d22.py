"""Offline weapon clause review for P4 contracts A–C, E and F."""
from __future__ import annotations

import argparse
from collections import Counter
import json
from pathlib import Path
import re

from . import coverage, d1, d21, skills

D21_SHA = "6c33e8cf89cd1685566824be334e3e605f3f5b8ac2fc8d61a2ec9cfed82ea0b9"
FIXTURE_SHA = "f9d6cdc8869f1d3d421235e8cee2d588d61823c4e7445b0cdd2d5916845e0d38"
REVIEW_IDS = ("1040600000", "1040011300", "1040011900")
SIMPLE_GRAND = {"fire": "1040502500", "water": "1040004600", "earth": "1040504300",
                "wind": "1040108200", "light": "1040404300", "dark": "1040008700"}
FROZEN = {
    "dark": "5f6ab4911b61bf68999af10ea0c98a8abc10f20125a8798a867ebd7bd0acd0d8",
    "earth": "52feb57818a66c6d402f4883821162e9b842ca3a14a4c3529748eb6fa4e5a714",
    "fire": "dcd25fd703924cde0dece90b40de3c3f267cb4037f32da353169bc1da51b02b9",
    "light": "6dcf924402af2a5b0cce7d1a3772cb756db51e7e52fdd166024e860fb6606a28",
    "water": "741899cb33e9475b0838812e6910860287a1504754d3f131722d0e0067373d16",
    "wind": "4ffb2c89363e196907004a33b3a0e51d44f51b099dc944848b4724946291d3ed",
}
FAMILIES = {
    "Might": ("Might",), "Majesty": ("Might", "HP"), "Trium": ("DA Rate", "TA Rate"),
    "Celere": ("Might", "Critical"), "Fandango": ("Might", "TA Rate"),
    "Primacy": ("Might", "DA Rate"), "Sentence": ("C.A. DMG", "C.A. DMG Cap"),
    "Verity": ("Critical",), "Dominion": ("EX Might", "HP"), "Rubell": ("EX Might", "HP"),
    "Parity": ("EX Might", "HP", "DA Rate", "TA Rate"), "Utopia": ("EX Might", "HP"),
    "Plenum": ("EX Might", "HP", "Stamina"), "Ultio": ("EX Might", "HP", "Enmity"),
    "Ars": ("EX Might", "HP", "Critical"), "Grace": ("HP", "Debuff Res."),
    "Restraint": ("DA Rate", "Critical"), "Tempering": ("Skill DMG Cap", "Skill DMG Supp."),
    "Stamina": ("Stamina",), "Enmity": ("Enmity",),
}
CAPS = {"Scandere Aggressio": "N.A. DMG Cap", "Scandere Facultas": "Skill DMG Cap",
        "Scandere Arcanum": "C.A. DMG Cap", "Scandere Catena": "C.B. DMG Cap"}
FULGOR = {"Fulgor Fortis": "DMG Cap", "Fulgor Sanatio": "Heal Cap", "Fulgor Impetus": "Elem. Amplify", "Fulgor Elatio": "Charge Gain"}


def family_name(name: str) -> str:
    if name.startswith("Optimus Exalto "):
        return "Optimus Exalto"
    words = name.split()
    if words and words[-1] in {"I", "II", "III", "IV"}:
        words.pop()
    return name if name in CAPS or name in FULGOR else words[-1] if words else ""


def cell(raw: str, labels: list[str] | None = None) -> dict:
    value = raw.strip()
    exact = re.fullmatch(r"(-?\d+(?:\.\d+)?)%", value)
    estimated = re.fullmatch(r"\{\{verify\|\s*(-?\d+(?:\.\d+)?)%\s*\}\}", value, re.I)
    flat = re.fullmatch(r"(?:\d{1,3}(?:,\d{3})+|\d+)", value) if labels and all("Supp." in label for label in labels) else None
    if flat:
        return {"raw": raw, "value": int(value.replace(",", "")), "unit": "flat", "status": "source_stated"}
    match = exact or estimated
    return {"raw": raw, "value": float(match[1]) if match else None, "unit": "%" if match else None,
            "status": "source_stated" if exact else "source_marked_unverified" if estimated else "missing" if value in {"", "-", "?"} else "unresolved"}


def table_rows(body: str, icon: str) -> list[dict]:
    """Retain every matching label row, including icon and label rowspans.

    Unlike the legacy single-row lookup, this review reader never interpolates,
    resolves conflicting tiers or combines columns with unrecognized markup.
    """
    text = skills._REF.sub("", body)
    rows = []
    for table_no, table in enumerate(re.findall(r"\{\|(.*?)\n\|\}", text, re.S)):
        header = skills._LEVELS.search(table)
        if not header or "wsmod" not in table:
            continue
        levels = [1, *map(int, re.findall(r"\d+", header[1]))]
        group = re.search(r'wsmod-title"\s*\|([^\n]*)', table)
        icons, labels, tier, label_text = [], [], "", ""
        for row_no, chunk in enumerate(table.split("\n|-")[1:]):
            found = [s.lower() for s in skills._ICON.findall(chunk)]
            if found:
                icons = found
                match = re.search(r'wsmod-tier"\s*\|\s*([^\n{<]*)', chunk)
                tier = match[1].strip() if match else ""
            if 'wsmod-stat"' in chunk:
                label_text = chunk[chunk.index('wsmod-stat"'):].splitlines()[0]
                labels = skills._LABEL.findall(label_text)
            if not any(re.fullmatch(re.escape(pattern).replace(r"\*", r"\d"), icon.lower().replace(" ", "_")) for pattern in icons):
                continue
            cells = [c for line in chunk.splitlines() if line.startswith("|") and not line.startswith(("|-", "|}")) for c in line[1:].split("||")]
            if not cells:
                continue
            rows.append({"table": table_no, "row": row_no, "icons": icons[:], "labels": labels[:], "tier": tier, "table_label": group[1].strip() if group else None,
                         "label_text": label_text, "cells": [{"skill_level": level, **cell(raw, labels)} for level, raw in zip(levels, cells)],
                         "column_status": "aligned" if len(cells) == len(levels) else "unresolved", "raw_chunk": chunk})
    return rows


def templates(sources: d21.Sources) -> dict:
    result = {}
    for filename, data in sources.data.items():
        for p in data.get("query", {}).get("pages", {}).values():
            title = p.get("title", "")
            if not title.startswith("Template:Weapon Skills/") or not p.get("revisions"):
                continue
            rev = p["revisions"][0]
            body = rev["slots"]["main"]["*"]
            key = f"{filename}:{title}"
            result.setdefault(title.split("/", 1)[1], []).append({"key": key, "title": title, "file": filename,
                "file_sha256": sources.files[filename]["sha256"], "revision_id": rev.get("revid"), "body_sha256": d1.sha(body.encode()), "body": body})
    return result


def clauses(name: str, desc: str, icon: str, pages: list[dict]) -> dict:
    family = family_name(name)
    rows = [{"source": p["key"], **r} for p in pages for r in table_rows(p["body"], icon)]
    coefficients = [{"source": p["key"], "icons": r.icons, "tier": r.tier, "coefficient": r.values[0], "status": "formula_review_required"}
                    for p in pages for r in skills.parse_template(family, p["body"])
                    if r.unit == "coef" and any(pattern.fullmatch(icon.lower().replace(" ", "_")) for pattern in r.patterns())] if family in {"Stamina", "Enmity"} else []
    # Raw clauses and full source template retain every qualification and exception.
    raw_clauses = [part.strip() for part in re.split(r"\s+/\s+|<br\s*/?>|\n", desc) if part.strip()]
    recipient = re.search(r"([a-z]+)(-specialty)? allies'", desc, re.I)
    targeting = {"source_text": recipient[0], "kind": "specialty" if recipient[2] else "element", "value": recipient[1].lower()} if recipient else None
    effects = []
    for label in FAMILIES.get(family, ()):
        matches = [r for r in rows if label in r["labels"]]
        distinct = {json.dumps(r["cells"], sort_keys=True) for r in matches}
        effects.append({"label": label, "recipient": targeting, "value_rows": [{"source": r["source"], "table": r["table"], "row": r["row"]} for r in matches],
                        "conditions": ["superior element"] if name.endswith(" Ars") and label == "Critical" else [],
                        "value_scope": "conditional HP sample; formula unresolved" if label in {"Stamina", "Enmity"} else "source skill-level samples",
                        "status": "missing" if not matches else "ambiguous" if len(distinct) > 1 else "partial" if any(r["column_status"] != "aligned" or any(c["status"] != "source_stated" for c in r["cells"]) for r in matches) else "source_observed"})
    if name in CAPS:
        cargo = re.fullmatch(r"(\d+(?:\.\d+)?)% boost to .+ DMG cap", desc, re.I)
        source_values = [{"source": p["key"], "value": float(m[1]), "raw": m[0]} for p in pages for m in re.finditer(r"(\d+(?:\.\d+)?)% boost to [^\n.]+(?:\.[^\n]*)?DMG Cap", p["body"], re.I)]
        # The template label binds the channel; an explicit source disagreement stays unresolved.
        value = float(cargo[1]) if cargo else None
        conflict = any(v["value"] != value for v in source_values)
        effects.append({"label": CAPS[name], "value": None if conflict else value, "cargo_value": value, "unit": "%", "template_values": source_values,
                        "recipient": {"kind": "all_allies", "source_text": "Affects all allies regardless of weapon specialty."} if any("Affects all allies regardless of weapon specialty." in p["body"] for p in pages) else None,
                        "status": "ambiguous" if conflict else "source_observed" if value is not None and source_values else "partial"})
    if name in FULGOR:
        # These options have fixed source percentages. Fortis has divergent
        # channel wording within its template, even though its value agrees.
        cargo = re.search(r"(\d+(?:\.\d+)?)%", desc)
        value = float(cargo[1]) if cargo else None
        source_values = [{"source": p["key"], "raw": m[0], "value": float(m[1])} for p in pages for m in re.finditer(r"^\* [^\n]*?(\d+(?:\.\d+)?)%[^\n]*", p["body"], re.M)]
        conflict = name == "Fulgor Fortis" or any(v["value"] != value for v in source_values)
        effects.append({"label": FULGOR[name], "value": None if conflict else value, "cargo_value": value, "unit": "%", "template_values": source_values,
                        "recipient": {"kind": "all_allies", "source_text": "Affects all allies regardless of weapon specialty."} if any("Affects all allies regardless of weapon specialty." in p["body"] for p in pages) else None,
                        "conditions": ["superior element"] if name == "Fulgor Impetus" else [],
                        "status": "ambiguous" if conflict else "source_observed" if value is not None and source_values else "partial"})
    claims = [{"source": p["key"], "raw": line} for p in pages for line in p["body"].splitlines() if line.startswith("*") or re.match(r"\|(?:desc|aura_boostable)=", line)]
    return {"family": family, "raw_description": desc, "raw_clauses": raw_clauses, "template_sources": [p["key"] for p in pages], "template_claims": claims,
            "table_rows": rows, "formula_coefficients": coefficients, "clauses": effects, "coverage": "structured_review" if effects else "unresolved",
            "unresolved": ["stacking, application and stage/skill level legality require TBE review"] + (["no complete clause mapping for this family"] if not effects else []),
            "evaluator_status": "not_assessed"}


def build(pack: Path, d1_dir: Path, d21_dir: Path, cache: Path, controls: Path) -> dict:
    d21.verify(pack, d21.PACK_SHA)
    report = json.loads(d21.verify(d1_dir / "report.json", d21.D1_REPORT_SHA))
    d21.verify(d1_dir / "fixtures.json", d21.D1_FIXTURE_SHA)
    prior = json.loads(d21.verify(d21_dir / "evidence.json", D21_SHA))
    d21.verify(d21_dir / "fixtures.json", FIXTURE_SHA)
    control = json.loads(controls.read_bytes())
    if (control["pack_sha256"], control["d1_report_sha256"], control["fixture_sha256"]) != (d21.PACK_SHA, d21.D1_REPORT_SHA, d21.D1_FIXTURE_SHA) or {e: v["digest"] for e, v in control["elements"].items()} != FROZEN:
        raise ValueError("P4.0 controls do not match the approved fingerprints")
    queue = control["grand_review_first"]
    if queue != {el: [i for i, series in v["series_only"].items() if series == "grand"] for el, v in control["elements"].items()} or sum(map(len, queue.values())) != 46:
        raise ValueError("P4.0 Grand review queue mismatch")
    sources = d21.Sources(cache, report["source_files"])
    pages = templates(sources)
    legacy = {kind: {tuple(r["key"]): r for r in report["mechanics"][kind]} for kind in ("weapon_skills", "weapon_options")}
    selected = set(REVIEW_IDS) | {i for ids in queue.values() for i in ids}
    weapons, used_pages, source_rows = {}, {}, {}
    for identifier in sorted(selected):
        entry = prior["identities"]["weapons"][identifier]
        catalog = entry["candidates"][0]["source"]
        raw = prior["source_rows"][catalog]["raw_fields"]
        if identifier not in REVIEW_IDS and (raw["series"].lower() != "grand" or identifier not in queue[raw["element"].lower()]):
            raise ValueError(f"Grand queue source identity mismatch for {identifier}")
        source_rows[catalog] = prior["source_rows"][catalog]
        records = []
        for kind in ("weapon_skills", "weapon_options"):
            for row in prior["ability_candidates"][kind]:
                if row["legacy_key"][0] != identifier:
                    continue
                for candidate in row["candidates"]:
                    key = candidate["source"]
                    source_rows[key] = prior["source_rows"][key]
                    fields = source_rows[key]["raw_fields"]
                    prefix = candidate.get("source_slot_field")
                    name = fields[f"{prefix} name"] if prefix else fields["name"]
                    desc = fields.get(f"{prefix} desc" if prefix else "text") or ""
                    icon = fields.get(f"{prefix} icon" if prefix else "icon") or ""
                    refs = pages.get(family_name(name), [])
                    used_pages.update({p["key"]: p for p in refs})
                    baseline = legacy[kind][tuple(row["legacy_key"])]
                    records.append({"kind": kind, "legacy_key": row["legacy_key"], "identity": candidate, "name": name, "icon": icon,
                                    "legacy_extraction": {"status": baseline["status"], "effect_count": baseline["effect_count"]},
                                    **clauses(name, desc, icon, refs)})
        groups = {}
        for record in records:
            groups.setdefault(str(record["legacy_key"][1]), []).append({"kind": record["kind"], "identity": record["identity"]})
        relationships = []
        for slot, group in sorted(groups.items()):
            base = next((g["identity"] for g in group if g["identity"].get("source_slot_field") == f"s{slot}"), None)
            upgrade = next((g["identity"] for g in group if g["identity"].get("source_slot_field") == f"s{slot}u1"), None)
            relationships.append({"slot": slot, "candidates": group, "relationship": "same_slot_alternatives_review" if len(group) > 1 else "single_candidate",
                                  "replacement_candidate": {"base": base, "upgrade": upgrade, "evidence": "same source slot, u1 upgrade field", "activation": "unresolved"} if base and upgrade else None,
                                  "option_selection": "requires confirmed selection; default, availability and coexistence unresolved" if any(g["kind"] == "weapon_options" for g in group) else None,
                                  "activation": "unresolved"})
        weapons[identifier] = {"name": raw["name"], "series": raw["series"], "element": raw["element"], "catalog_source": catalog,
                               "progression": entry["candidates"][0]["progression_fields"], "records": records, "slot_relationships": relationships,
                               "cross_slot_relationship": "distinct source slots; coexistence subject to confirmed unlock and legality", "eligibility": "unchanged"}
    return {"format": "d2.2-review-v1", "pack_sha256": d21.PACK_SHA, "d21_sha256": D21_SHA, "grand_review_first": queue,
            "weapons": weapons, "source_rows": source_rows, "template_pages": used_pages, "control_fingerprints": FROZEN}


def validate(data: dict) -> None:
    weapons = data["weapons"]
    if len(weapons) != 49 or any(not w["records"] for w in weapons.values()):
        raise ValueError("Incomplete Grand or paired fixture inventory")
    records = weapons["1040600000"]["records"]
    might = [r for r in records if r["legacy_key"] == ["1040600000", 1, 0]]
    if {r["identity"]["source_slot_field"] for r in might} != {"s1", "s1u1"}:
        raise ValueError("Zion's Might alternatives lost")
    if not weapons["1040600000"]["slot_relationships"][0]["replacement_candidate"]:
        raise ValueError("Zion's Might replacement relationship lost")
    dominion = next(r for r in weapons["1040011300"]["records"] if r["legacy_key"] == ["1040011300", 1, "a1", 0])
    if {c["label"] for c in dominion["clauses"]} != {"EX Might", "HP"} or any(not c["value_rows"] for c in dominion["clauses"]):
        raise ValueError("Gladius Dominion clause evidence lost")
    catena = next(r for r in weapons["1040011900"]["records"] if r["legacy_key"] == ["1040011900", 2, "a4", 0])
    if [(c["label"], c["value"]) for c in catena["clauses"]] != [("C.B. DMG Cap", 50.0)]:
        raise ValueError("Scandere Catena channel or value lost")
    arcanum = next(r for r in weapons["1040011900"]["records"] if r["legacy_key"] == ["1040011900", 2, "a3", 0])
    if arcanum["clauses"][0]["status"] != "ambiguous" or arcanum["clauses"][0]["value"] is not None:
        raise ValueError("Conflicting Scandere Arcanum values were resolved without evidence")
    for element, identifier in SIMPLE_GRAND.items():
        if identifier not in data["grand_review_first"][element]:
            raise ValueError("Representative weapon missing from Grand queue")
        weapon = weapons[identifier]
        mighty = [r for r in weapon["records"] if r["family"] == "Might"]
        if len(mighty) != 2 or any(len(r["table_rows"]) != 1 for r in mighty):
            raise ValueError(f"Lost unambiguous Might progression for {identifier}")
        for r, expected in zip(mighty, (16.0, 17.0)):
            points = {c["skill_level"]: c["value"] for c in r["table_rows"][0]["cells"]}
            if points.get(10) != expected or points.get(15) is None:
                raise ValueError(f"Unexpected progression evidence for {identifier}")
    for weapon in weapons.values():
        for record in weapon["records"]:
            if record["identity"]["source"] not in data["source_rows"] or any(p not in data["template_pages"] for p in record["template_sources"]):
                raise ValueError("Untraceable source candidate")


def fixtures(data: dict) -> dict:
    cases = [{"id": identifier, "producer": "Preserve base and upgrade skill candidates, independent slot and unlock evidence, source level samples and all companion clauses.",
              "consumer": "Compare confirmed legal copies at different skill levels and unlocks; reject an unresolved replacement and never count both alternatives.",
              "owned_copy_examples": [{"copy": "lower", "skill_level": 10}, {"copy": "higher", "skill_level": 15}],
              "element": element} for element, identifier in SIMPLE_GRAND.items()]
    cases.extend([
        {"id": REVIEW_IDS[0], "producer": "Both original slot-one variants survive with blank unlock data.", "consumer": "Confirmed variant only; unresolved activation withholds credit."},
        {"id": REVIEW_IDS[1], "option": [1, "a1", 0], "producer": "Dominion retains both specialty ATK and HP, with missing skill-level cells.", "consumer": "Apply only to sabre specialty and a confirmed selected option."},
        {"id": REVIEW_IDS[2], "option": [2, "a4", 0], "producer": "Catena is 50% chain burst cap.", "consumer": "Do not substitute charge attack cap; unselected or unknown choice contributes no claimed effect."},
        {"id": REVIEW_IDS[2], "option": [2, "a3", 0], "producer": "Arcanum has conflicting source values 15% and 50%.", "consumer": "Withhold disputed value until source reconciliation."},
    ])
    selected = {c["id"] for c in cases}
    weapons = {i: data["weapons"][i] for i in sorted(selected)}
    sources = {w["catalog_source"] for w in weapons.values()} | {r["identity"]["source"] for w in weapons.values() for r in w["records"]}
    pages = {p for w in weapons.values() for r in w["records"] for p in r["template_sources"]}
    return {"format": data["format"], "pack_sha256": data["pack_sha256"], "cases": cases, "weapons": weapons,
            "source_rows": {k: data["source_rows"][k] for k in sorted(sources)}, "template_pages": {k: data["template_pages"][k] for k in sorted(pages)}}


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("pack", "d1", "d21", "cache", "controls", "out"):
        p.add_argument("--" + name, type=Path, required=True)
    args = p.parse_args()
    if args.out.exists() or any(args.out.resolve().is_relative_to(path.resolve()) for path in (args.d1, args.d21, args.cache)):
        p.error("Choose a fresh output directory outside frozen evidence and source caches")
    data = build(args.pack, args.d1, args.d21, args.cache, args.controls)
    validate(data)
    args.out.mkdir(parents=True)
    coverage.write_json(args.out / "evidence.json", data)
    coverage.write_json(args.out / "fixtures.json", fixtures(data))
    print("Weapons:", len(data["weapons"]), "record coverage:", Counter(r["coverage"] for w in data["weapons"].values() for r in w["records"]))


if __name__ == "__main__":
    main()
