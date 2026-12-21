"""Digest-pinned summon progression and aura review (P4 contracts A, B, D–F)."""
from __future__ import annotations

import argparse
from collections import Counter
from html.parser import HTMLParser
import json
from pathlib import Path
import re
from urllib.parse import quote

from . import coverage, d1, d21, d22
from .source_access import PermittedSource

PUBLIC = {"2040002000": "Macula Marius (Summon)", "2040240000": "The Devil (SSR)", "2040244000": "The Sun (SSR)",
          "2040229000": "Zaoshen", "2010001000": "Wind Rabbit", "2040003000": "Bahamut", "Summons": "Summons", "Uncap": "Uncap"}
D22_SHA = "cd8f9224361ef56f079f104e6337749dbcb84308929bd0dd75b5a5064464f25f"
D22_FIXTURES_SHA = "5b3c68ee42670a2edb0f2ebef276ab1da10a7fd88a4a77f364a9d8a825ee3f93"
ELEMENT = r"Fire|Water|Earth|Wind|Light|Dark"
OMEGA = {"fire": "2040034000", "water": "2040028000", "earth": "2040027000", "wind": "2040020000", "light": "2040047000", "dark": "2040046000"}


def url(title: str) -> str:
    return "https://gbf.wiki/" + quote(title.replace(" ", "_"), safe="()_")


def fetch_missing(directory: Path) -> None:
    """Fetch only the eight reviewed public pages, with normal source restrictions."""
    directory.mkdir(parents=True, exist_ok=True)
    source = PermittedSource()
    for identifier, title in PUBLIC.items():
        body, manifest = directory / f"{identifier}.html", directory / f"{identifier}.json"
        if body.exists() or manifest.exists():
            if not (body.exists() and manifest.exists()):
                raise ValueError(f"Incomplete existing public snapshot: {identifier}")
            continue
        data = source.fetch(url(title))
        body.write_bytes(data)
        coverage.write_json(manifest, {"id": identifier, "url": url(title), "sha256": d1.sha(data)})


class Visible(HTMLParser):
    """Separate visible text from tooltip/reference content; retain line breaks."""
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.stack = []
        self.text = []
        self.notes = []

    def handle_starttag(self, tag, attrs):
        classes = dict(attrs).get("class", "").split()
        hidden = (self.stack and self.stack[-1][1]) or "tooltiptext" in classes or "reference" in classes
        if tag == "br" and not hidden:
            self.text.append("\n")
        if tag not in {"br", "img", "source", "hr", "input", "meta", "link", "wbr"}:
            self.stack.append((tag, bool(hidden)))

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)
        self.handle_endtag(tag)

    def handle_endtag(self, tag):
        for i in range(len(self.stack) - 1, -1, -1):
            if self.stack[i][0] == tag:
                del self.stack[i:]
                break

    def handle_data(self, data):
        (self.notes if self.stack and self.stack[-1][1] else self.text).append(data)


def visible(raw: str) -> tuple[str, str]:
    p = Visible()
    p.feed(raw)
    def clean(text):
        return "\n".join(" ".join(line.split()) for line in text.splitlines() if line.strip())
    return clean("".join(p.text)), clean(" ".join(p.notes))


def cargo_text(raw: str) -> tuple[str, str]:
    raw = re.sub(r"\x7f[^\x7f]*\x7f", "", raw)
    raw = re.sub(r"\[\[[^\[\]]*?\|([^\[\]]*)\]\]", r"\1", raw)
    raw = re.sub(r"\[\[([^\[\]]+)\]\]", r"\1", raw)
    return visible(raw)


def clauses(text: str, notes: str = "") -> list[dict]:
    """Recognize bounded source clauses. Leave complex remainder visibly unresolved."""
    result = []
    for raw in re.split(r"\n|(?<=\.)\s+(?=[A-Z0-9])", text):
        raw = raw.strip()
        if not raw:
            continue
        c = {"raw": raw, "kind": None, "value": None, "unit": None, "recipient_element": None, "foe_element": None,
             "conditions": [], "status": "unresolved", "stacking": "unresolved"}
        fixed = re.fullmatch(rf"(\d+(?:\.\d+)?)% boost to (?:({ELEMENT}|all) )?(Elemental ATK|allies' Normal ATK|allies' HP|allies' DEF|HP|DEF)\.", raw, re.I)
        advantage = re.fullmatch(rf"(\d+(?:\.\d+)?)% boost to ({ELEMENT}) allies' damage dealt against ({ELEMENT}) foes\.", raw, re.I)
        bound = re.fullmatch(rf"Boost to ({ELEMENT}) Elemental ATK based on number of ({ELEMENT}) summons equipped \(Up to (\d+(?:\.\d+)?)%\)\.", raw, re.I)
        turns = re.fullmatch(rf"Boost to ({ELEMENT}) allies' multiattack rate \(Boost rises based on turns passed\)\.", raw, re.I)
        weapon = re.fullmatch(r"(\d+(?:\.\d+)?)% boost to ((?:[A-Za-z]+'s(?:,\s*(?:and )?| and |\s+))+?)weapon skills\.", raw, re.I)
        if fixed:
            c.update(kind=fixed[3].lower(), value=float(fixed[1]), unit="%", recipient_element=fixed[2].lower() if fixed[2] else None, status="source_stated")
            if not fixed[2]:
                c["conditions"].append("recipient scope requires review")
        elif advantage:
            c.update(kind="damage dealt against foe element", value=float(advantage[1]), unit="%", recipient_element=advantage[2].lower(), foe_element=advantage[3].lower(), status="source_stated")
        elif bound:
            c.update(kind="elemental atk", value_upper_bound=float(bound[3]), unit="%", recipient_element=bound[1].lower(),
                     conditions=[{"equipped_summon_element": bound[2].lower(), "scaling": "unresolved"}], status="bound_only")
        elif turns:
            c.update(kind="multiattack rate", recipient_element=turns[1].lower(), conditions=["turns passed"], status="conditional_unresolved")
            max_values = re.search(r"(\d+)% TA \+ (\d+)% DA at max stacks", notes)
            if max_values:
                c["maximum_observation"] = {"ta_percent": int(max_values[1]), "da_percent": int(max_values[2]), "raw": max_values[0]}
        elif weapon:
            c.update(kind="weapon skill boost", value=float(weapon[1]), unit="%", weapon_families=re.findall(r"[A-Za-z]+'s", weapon[2]), status="source_stated")
        elif re.search(r"summon (?:call|cooldown|standby)|1st call|Zaoshen's call", raw, re.I):
            c["status"] = "call_related_deferred"
        result.append(c)
    return result


def public_pages(directory: Path) -> dict:
    pages = {}
    for identifier, title in PUBLIC.items():
        manifest = json.loads((directory / f"{identifier}.json").read_bytes())
        if manifest["id"] != identifier or manifest["url"] != url(title):
            raise ValueError(f"Unexpected public source identity: {identifier}")
        body = d21.verify(directory / f"{identifier}.html", manifest["sha256"]).decode("utf-8")
        revision = re.search(r'"wgRevisionId":(\d+)', body)
        page_name = re.search(r'"wgPageName":"([^"]+)"', body)
        if not revision or not page_name or page_name[1] != title.replace(" ", "_"):
            raise ValueError(f"Missing or divergent public revision identity: {identifier}")
        pages[identifier] = {**manifest, "file": f"{identifier}.html", "revision_id": int(revision[1]), "body": body}
    return pages


def page_rows(body: str) -> list[dict]:
    result = []
    for i, row in enumerate(re.finditer(r"<tr\b[^>]*>.*?</tr>", body, re.S | re.I)):
        cells = [{"tag": m[1], "raw": m[2], "text": visible(m[2])[0], "tooltip": visible(m[2])[1]} for m in re.finditer(r"<(th|td)\b[^>]*>(.*?)</\1>", row[0], re.S | re.I)]
        if cells:
            result.append({"row": i, "cells": cells, "raw": row[0]})
    return result


def canonical(text: str) -> str:
    return re.sub(r"\s+", "", text).casefold()


def paragraphs_and_lists(body: str):
    """Keep nested list content (including tooltip lists) inside its parent."""
    stack = []
    for match in re.finditer(r"<(/?)(p|li)\b[^>]*>", body, re.I):
        if not match[1]:
            stack.append((match[2].lower(), match.start()))
        elif stack and stack[-1][0] == match[2].lower():
            _, start = stack.pop()
            yield body[start:match.end()]


def inspect_page(identifier: str, page: dict, fields: dict) -> dict:
    rows = page_rows(page["body"])
    if not any([c["text"] for c in r["cells"]] == ["ID", identifier] for r in rows):
        raise ValueError(f"Public source does not identify {identifier}")
    stats, auras, role = [], [], None
    stat_header = False
    for row in rows:
        cells = row["cells"]
        head = cells[0]["text"]
        if len(cells) == 3 and [c["text"] for c in cells[1:]] == ["HP", "ATK"]:
            stat_header = True
            continue
        level = re.fullmatch(r"Level (\d+)", head)
        if stat_header and level and len(cells) == 3 and all(c["text"].isdigit() for c in cells[1:]):
            hp, atk = [int(c["text"]) for c in cells[1:]]
            matches = [n for n in range(1, 6) if fields[f"hp{n}"].get("raw") == str(hp) and fields[f"atk{n}"].get("raw") == str(atk)]
            stats.append({"level": int(level[1]), "hp": hp, "atk": atk, "cargo_field_pairs": [{"hp": f"hp{n}", "atk": f"atk{n}"} for n in matches], "source_row": row})
            continue
        stat_header = False
        if head.startswith(("Aura -", "Main Aura -")):
            role = "main"
            continue
        if head == "Sub Aura":
            role = "sub"
            continue
        star = re.fullmatch(r"(\d+)★", head)
        if not role or not star or len(cells) != 2:
            role = None
            continue
        text, notes = cells[1]["text"], cells[1]["tooltip"]
        minimum_level = re.search(r"At level (\d+):", text, re.I)
        effect = re.sub(r"^At level \d+:\s*", "", text, flags=re.I)
        prefix = "aura" if role == "main" else "subaura"
        matches = [f"{prefix}{n}" for n in range(1, 6) if fields[f"{prefix}{n}"].get("raw") and canonical(cargo_text(fields[f"{prefix}{n}"]["raw"])[0]) == canonical(effect)]
        auras.append({"role": role, "uncap": int(star[1]), "minimum_level": int(minimum_level[1]) if minimum_level else None,
                      "cargo_candidates": matches, "tooltip_compatible_candidates": [f for f in matches if canonical(cargo_text(fields[f]["raw"])[1]) == canonical(notes)],
                      "text": effect, "tooltip": notes, "clauses": clauses(effect, notes), "source_row": row})
    if not stats or not auras:
        raise ValueError(f"Missing level or aura table for {identifier}")
    # Explicit aura-level rows can be joined with a stat observation at that
    # exact level. Other star-to-level-cap associations remain separate evidence.
    links = [{"uncap": a["uncap"], "level": s["level"], "role": a["role"], "status": "explicit_level_match", "stat_row": s["source_row"]["row"], "aura_row": a["source_row"]["row"]}
             for a in auras for s in stats if a["minimum_level"] == s["level"]]
    cap_candidates = []
    main_states = sorted({a["uncap"] for a in auras if a["role"] == "main" and a["minimum_level"] is None and a["uncap"] >= 3})
    # The item's endpoint tables corroborate these candidate associations;
    # neither their ordering nor the Cargo suffix establishes ownership or cap.
    endpoint_stats = [s for s in stats if s["level"] > 1 and s["level"] <= 200]
    if len(main_states) == len(endpoint_stats):
        cap_candidates = [{"uncap": stage, "level": s["level"], "hp": s["hp"], "atk": s["atk"], "stat_row": s["source_row"]["row"],
                           "status": "parallel_endpoint_candidate", "requires": "confirm item-specific level cap; general Uncap rules have exceptions"}
                          for stage, s in zip(main_states, endpoint_stats)]
    claims = []
    for raw in paragraphs_and_lists(page["body"]):
        text, notes = visible(raw)
        if len(text) < 1200 and re.search(r"maximum effect you need|summons do not count|does not stack|stacks with|only the highest", text, re.I):
            claims.append({"text": text, "tooltip": notes, "raw": raw})
    constraints = []
    if identifier == "2040229000" and any("5 Fire summons equipped" in c["text"] for c in claims) and any("support summon" in c["text"] and "do not count" in c["text"] for c in claims):
        constraints.append({"kind": "maximum_count", "count": 5, "element": "fire", "excluded_roles": ["support", "sub_aura"], "lower_count_curve": "unresolved", "source_claims": [c["text"] for c in claims]})
    if identifier == "2040240000" and any("other HP boosting sub auras" in c["text"] and "highest" in c["text"] for c in claims):
        constraints.append({"kind": "stacking", "source_family": "HP boosting sub auras", "rule": "highest_only", "source_claims": [c["text"] for c in claims]})
    if identifier == "2040244000" and any("Stacks with Sword of Michael" in c["text"] for c in claims):
        constraints.append({"kind": "stacking_exception", "source_family": "Sword of Michael's Blessing weapon skill", "rule": "stacks", "source_claims": [c["text"] for c in claims]})
    return {"source": identifier, "stats_by_level": stats, "auras_by_explicit_state": auras, "explicit_stat_aura_links": links,
            "cap_pair_candidates": cap_candidates, "stage_to_level_cap": "unresolved; explicit links are level-qualified state evidence", "source_claims": claims, "source_constraints": constraints}


def general_claims(page: dict, patterns: str) -> list[dict]:
    result = []
    for match in re.finditer(r"<p\b[^>]*>(.*?)</p>", page["body"], re.S | re.I):
        text, _ = visible(match[1])
        if re.search(patterns, text, re.I):
            result.append({"text": text, "raw": match[0]})
    return result


def build(pack: Path, d1_dir: Path, d21_dir: Path, d22_dir: Path, public: Path) -> dict:
    d21.verify(pack, d21.PACK_SHA)
    report = json.loads(d21.verify(d1_dir / "report.json", d21.D1_REPORT_SHA))
    d21.verify(d1_dir / "fixtures.json", d21.D1_FIXTURE_SHA)
    prior = json.loads(d21.verify(d21_dir / "evidence.json", d22.D21_SHA))
    d21.verify(d21_dir / "fixtures.json", d22.FIXTURE_SHA)
    d21.verify(d22_dir / "evidence.json", D22_SHA)
    d21.verify(d22_dir / "fixtures.json", D22_FIXTURES_SHA)
    pages = public_pages(public)
    general = {"roles": general_claims(pages["Summons"], r"assigned as a main summon|provides ATK and HP|same sub aura effects|only provide their sub auras|auras from a support summon"),
               "uncap": general_claims(pages["Uncap"], r"most summons can be uncapped 3 times|Arcarum Summons are another special case")}
    legacy = {r["key"]: {"status": r["status"], "effects": r["effects"]} for r in report["mechanics"]["auras"]}
    output, sources = {}, {}
    for identifier, entry in prior["identities"]["summons"].items():
        profiles = []
        for candidate in entry["candidates"]:
            key = candidate["source"]
            row = prior["source_rows"][key]
            sources[key] = row
            fields = candidate["progression_fields"]
            aura_fields = {}
            for role, prefix in (("main", "aura"), ("sub", "subaura")):
                for n in range(1, 6):
                    field = f"{prefix}{n}"
                    observation = fields[field]
                    text, notes = cargo_text(observation.get("raw") or "")
                    aura_fields[field] = {**observation, "role": role, "text": text, "tooltip": notes, "clauses": clauses(text, notes), "uncap": None}
            profiles.append({"source": key, "stats": {k: v for k, v in fields.items() if k.startswith(("hp", "atk"))},
                             "source_maximum": fields["evo_max"], "aura_fields": aura_fields, "cargo_stage_mapping": "unresolved"})
        raw = sources[profiles[0]["source"]]["raw_fields"] if profiles else {}
        output[identifier] = {"id": identifier, "name": entry["name"], "element": raw.get("element"), "rarity": raw.get("rarity"), "series": raw.get("series"),
                              "profiles": profiles, "legacy_extraction": {r: legacy[f"{identifier}:{r}"] for r in ("main", "sub")},
                              "page_evidence": inspect_page(identifier, pages[identifier], entry["candidates"][0]["progression_fields"]) if identifier in pages else None,
                              "evaluator_support": "separate P4.2 review"}
    return {"format": "d2.3-review-v1", "pack_sha256": d21.PACK_SHA, "d21_sha256": d22.D21_SHA, "d22_sha256": D22_SHA,
            "consumer_checkpoint": "48c71da23857b15761f8b177fe0250bc162e3225", "summons": output, "source_rows": sources,
            "public_sources": {k: {f: v for f, v in p.items() if f != "body"} for k, p in pages.items()}, "general_source_claims": general,
            "roles": {"main": {"aura": "main", "stats": "owned stats require confirmed level"},
                      "support": {"aura": "main", "stats": "separate borrowed profile; contribution subject to consumer contract"},
                      "stat_sub": {"aura": "sub", "stats": "owned stats require confirmed level"},
                      "sub_aura": {"aura": "sub", "stats": "no stats", "prerequisite": "rank 101 and source-supported sub aura"}},
            "stacking": {"sub": "same sub aura effect highest only; effect-family identity unresolved", "main_support": "stack in most cases; exceptions unresolved"}}


def fixtures(data: dict) -> dict:
    cases = [
        {"id": "2040002000", "case": "positive confirmed level and aura", "consumer_v1": {"atk": 1880, "main": "aura2", "sub": "none"}, "state": {"uncap": 3, "level": 100}, "expectation": "Water main/support aura 80%; level 100 ATK 1880, separate support confirmation; 0-star aura is 50%."},
        {"id": "2040002000", "case": "negative wrong element", "expectation": "Water elemental aura grants no Fire elemental bonus."},
        {"id": "2040240000", "case": "positive sub HP", "expectation": "3-star 20% and 4/5-star 30% Fire ally HP in eligible sub role."},
        {"id": "2040240000", "case": "negative role and stacking", "expectation": "Main/support do not receive sub HP; aura-only slot contributes no stats; same HP sub-aura highest only."},
        {"id": "2040244000", "case": "positive foe and element", "expectation": "3-star 7%, 4/5-star 10% Fire ally damage against Wind foe; same source note records weapon stacking."},
        {"id": "2040244000", "case": "negative recipient or foe", "expectation": "Non-Fire ally or non-Wind foe receives no effect; main turn-based multiattack is not opening maximum."},
        {"id": "2040229000", "case": "conditional count maximum", "expectation": "Five equipped Fire summons establish max 100/120/130%; borrowed support and aura-only slots excluded from count."},
        {"id": "2040229000", "case": "ambiguous count curve", "expectation": "Lower counts have unresolved numeric scaling; no maximum credit."},
        {"id": "2010001000", "case": "blank progression fields", "expectation": "0-star 5%, 3-star 10%; level 40 ATK 350; blank suffixes do not establish other states."},
        {"id": "2040003000", "case": "stage six substate", "expectation": "At 210/230/250 main all-element 150%; 220/240/250 sub call-related evidence deferred; level 250 ATK 3940. Star-only request lacks level substate."},
    ]
    cases.extend({"id": identifier, "case": "weapon family scope", "element": element,
                  "expectation": "Source-stated weapon skill family and percentage; apply only matching family in a confirmed main/support profile. Wrong family or sub role receives no main-aura credit; stage mapping remains unresolved."}
                 for element, identifier in OMEGA.items())
    # Consumer test inputs are review contexts, independent of an owned state
    # schema or any claim that P4.1 can evaluate these new mechanics already.
    checks = [
        [{"role": "main", "element": "water", "uncap": 3, "level": 100, "expected": {"elemental_percent": 80, "atk": 1880}},
         {"role": "support", "element": "water", "uncap": 0, "expected": {"elemental_percent": 50}}],
        [{"role": "main", "element": "fire", "uncap": 3, "expected": {"applicable": False}}],
        [{"role": "stat_sub", "element": "fire", "uncap": stage, "expected": {"hp_percent": hp}} for stage, hp in ((3, 20), (4, 30), (5, 30))],
        [{"role": role, "element": "fire", "uncap": 5, "expected": {"sub_hp_applicable": False}} for role in ("main", "support")] +
        [{"role": "sub_aura", "element": "fire", "uncap": 5, "same_effect_values_percent": [20, 30], "expected": {"hp_percent": 30, "stat_contribution": False}}],
        [{"role": "sub_aura", "element": "fire", "foe_element": "wind", "uncap": stage, "expected": {"damage_percent": value}} for stage, value in ((3, 7), (4, 10), (5, 10))],
        [{"role": "stat_sub", "element": el, "foe_element": foe, "uncap": 5, "expected": {"applicable": False}} for el, foe in (("water", "wind"), ("fire", "earth"))] +
        [{"role": "main", "element": "fire", "uncap": 5, "turn": 1, "expected": {"opening_maximum_verified": False}}],
        [{"role": "main", "uncap": 4, "equipped_fire_count": 5, "expected": {"elemental_percent": 130}},
         {"role": "support", "uncap": 4, "equipped_fire_count": 4, "borrowed_fire_count": 1, "aura_only_fire_count": 2, "expected": {"count": 4, "maximum_verified": False}}],
        [{"role": "main", "uncap": 3, "equipped_fire_count": 3, "expected": {"elemental_percent": None, "status": "unresolved"}}],
        [{"role": "main", "uncap": 0, "expected": {"elemental_percent": 5}}, {"role": "main", "uncap": 3, "level": 40, "expected": {"elemental_percent": 10, "atk": 350}}],
        [{"role": "main", "uncap": 6, "level": 250, "expected": {"elemental_percent": 150, "atk": 3940, "call_related_status": "deferred"}},
         {"role": "main", "uncap": 6, "level": None, "expected": {"status": "unresolved"}}],
    ]
    for case, contexts in zip(cases, checks):
        case["consumer_review_contexts"] = contexts
    for case in cases[len(checks):]:
        case["consumer_review_contexts"] = [{"role": "main", "confirmed_source_field": "aura2", "weapon_family_matches": True, "expected": {"weapon_skill_percent": 100}},
                                           {"role": "stat_sub", "confirmed_source_field": "aura2", "expected": {"main_aura_applicable": False}},
                                           {"role": "main", "confirmed_source_field": "aura2", "weapon_family_matches": False, "expected": {"applicable": False}}]
    selected = {c["id"] for c in cases}
    return {"format": data["format"], "pack_sha256": data["pack_sha256"], "cases": cases,
            "summons": {k: data["summons"][k] for k in sorted(selected)}, "public_sources": data["public_sources"],
            "source_rows": {p["source"]: data["source_rows"][p["source"]] for k in sorted(selected) for p in data["summons"][k]["profiles"]},
            "general_source_claims": data["general_source_claims"], "roles": data["roles"], "stacking": data["stacking"]}


def validate(data: dict) -> None:
    summons = data["summons"]
    if len(summons) != 429 or any(len(p["aura_fields"]) != 10 for s in summons.values() for p in s["profiles"]):
        raise ValueError("Summon source inventory incomplete")
    for identifier, role, expected in (("2040240000", "sub", [(3, 20), (4, 30), (5, 30)]), ("2040244000", "sub", [(3, 7), (4, 10), (5, 10)]), ("2040002000", "main", [(0, 50), (3, 80), (4, 80)]), ("2010001000", "main", [(0, 5), (3, 10)])):
        rows = summons[identifier]["page_evidence"]["auras_by_explicit_state"]
        if [(a["uncap"], a["clauses"][0]["value"]) for a in rows if a["role"] == role] != expected:
            raise ValueError(f"Missing explicit aura progression: {identifier}")
    zaoshen = summons["2040229000"]["page_evidence"]
    if [a["clauses"][0].get("value_upper_bound") for a in zaoshen["auras_by_explicit_state"]] != [100, 120, 130] or len(zaoshen["source_claims"]) < 2:
        raise ValueError("Zaoshen bounds or count exclusions lost")
    if any(a["clauses"][0]["value"] is not None for a in zaoshen["auras_by_explicit_state"]):
        raise ValueError("Zaoshen bound incorrectly treated as fixed")
    if not any(c["kind"] == "maximum_count" and c["count"] == 5 and c["excluded_roles"] == ["support", "sub_aura"] for c in zaoshen["source_constraints"]):
        raise ValueError("Zaoshen count and role restrictions lost")
    bahamut = summons["2040003000"]["page_evidence"]
    if {a["minimum_level"] for a in bahamut["auras_by_explicit_state"] if a["uncap"] == 6} != {210, 220, 230, 240, 250} or not bahamut["explicit_stat_aura_links"]:
        raise ValueError("Bahamut transcendence evidence lost")
    if not any("highest" in c["text"].lower() for c in summons["2040240000"]["page_evidence"]["source_claims"]):
        raise ValueError("Devil stacking restriction lost")
    sun = summons["2040244000"]["page_evidence"]
    maximum = next(a["clauses"][0]["maximum_observation"] for a in sun["auras_by_explicit_state"] if a["role"] == "main" and a["uncap"] == 5)
    if (maximum["ta_percent"], maximum["da_percent"]) != (30, 50) or not any(c["kind"] == "stacking_exception" for c in sun["source_constraints"]):
        raise ValueError("Sun maximum bound or stacking evidence lost")
    macula = summons["2040002000"]["page_evidence"]
    if not any(s["level"] == 100 and s["atk"] == 1880 and s["hp"] == 796 for s in macula["stats_by_level"]):
        raise ValueError("P4.1 Macula observed profile lost")
    for element, identifier in OMEGA.items():
        fields = summons[identifier]["profiles"][0]["aura_fields"]
        if [fields[f"aura{n}"]["clauses"][0]["value"] for n in range(1, 5)] != [50, 100, 120, 140] or summons[identifier]["element"] != element:
            raise ValueError(f"Omega source observations lost in {element}")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("pack", "d1", "d21", "d22", "public", "out"):
        p.add_argument("--" + name, type=Path, required=True)
    p.add_argument("--fetch", action="store_true", help="Retrieve missing targeted public snapshots using robots-aware access")
    args = p.parse_args()
    if args.out.exists() or any(args.out.resolve().is_relative_to(path.resolve()) for path in (args.d1, args.d21, args.d22, args.public)):
        p.error("Choose a fresh output directory outside frozen evidence and public snapshots")
    if args.fetch:
        if any(args.public.resolve().is_relative_to(path.resolve()) for path in (args.d1, args.d21, args.d22)):
            p.error("Choose a separate public snapshot directory")
        fetch_missing(args.public)
    data = build(args.pack, args.d1, args.d21, args.d22, args.public)
    validate(data)
    args.out.mkdir(parents=True)
    coverage.write_json(args.out / "evidence.json", data)
    coverage.write_json(args.out / "fixtures.json", fixtures(data))
    print("Summons", len(data["summons"]), "clause observations", Counter(c["status"] for s in data["summons"].values() for p in s["profiles"] for a in p["aura_fields"].values() for c in a["clauses"]))


if __name__ == "__main__":
    main()
