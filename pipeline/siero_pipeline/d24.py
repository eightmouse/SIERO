"""D2.4 character/class source-clause evidence for P4.3 review."""
from __future__ import annotations

import argparse
from collections import Counter
import json
from pathlib import Path
import re

from . import abilities, character_effects, coverage, d1, d21, d22, d23
from .source_access import PermittedSource

D23_SHA = "8231e4d82d6b23804fb837d81c295aa32efbaa634e20089612be9fe6bbc66f8a"
D23_FIXTURES_SHA = "dc6fbd6c34baff52cee9f2255126a079e6e176cab1442b8ec6805a2b54f6d3f7"
ACTORS = set(d21.FORM_IDS) | {d21.OROLOGIA, "3040180000", "3040006000"}
PUBLIC = {"Evoking_Solomonis": "Evoking Solomonis", "Zosimos": "Zosimos", "Orologia_(Summon)": "Orologia (Summon)"}
PAGE_FIELDS = re.compile(r"^(?:id|name|title|style_name|prereq|masterlvl\d+_bonus|umlvl\d+_bonus|(?:a\d+[a-z]?|sa\d*|ougi\d*|s\d+|ex\d+|umex\d+|sup\d+)_(?:name|name_custom|oblevel|level|effdesc|desc|cd|dur|option\d*|sub)|(?:master_)?sup\d+)$", re.I)
ELEMENT = r"Fire|Water|Earth|Wind|Light|Dark"
RENDERED_ALIASES = {"dmg cap up": "dmg cap boosted", "c.a. dmg up (1 time)": "c.a. dmg boosted (1 time)",
                    "c.a. dmg cap up (1 time)": "c.a. dmg cap boosted (1 time)", "atk down (stackable)": "atk lowered (stackable)",
                    "def down (stackable)": "def lowered (stackable)", "da up (stackable)": "double attack rate boosted (stackable)",
                    "ta up (stackable)": "triple attack rate boosted (stackable)"}


def clean_markup(raw: str) -> str:
    text = re.sub(r"\[\[(?:File|Image):[^\[\]]*\]\]", "", raw, flags=re.I)
    text = re.sub(r"\x7f[^\x7f]*\x7f", "", text)
    text = re.sub(r"\[\[[^\[\]]*?\|([^\[\]]*)\]\]", r"\1", text)
    text = re.sub(r"\[\[([^\[\]]+)\]\]", r"\1", text)
    return d23.visible(text.replace("'''", "").replace("''", ""))[0]


def spans(raw: str) -> list[dict]:
    stack, result = [], []
    for tag in re.finditer(r"<(/?)span\b([^>]*)>", raw, re.I):
        if not tag[1]:
            cls = re.search(r'''class\s*=\s*["']([^"']*)["']''', tag[2], re.I)
            stack.append((tag.start(), tag.end(), cls[1].split() if cls else []))
        elif stack:
            start, inner, classes = stack.pop()
            result.append({"start": start, "end": tag.end(), "inner_start": inner, "inner_end": tag.start(), "classes": classes})
    return sorted(result, key=lambda s: s["start"])


def sections(raw: str) -> list[str]:
    # A tooltip's own line breaks describe that status rather than new actions.
    hidden = [s for s in spans(raw) if "tooltiptext" in s["classes"]]
    start, result = 0, []
    for match in re.finditer(r"<br\s*/?>|\n", raw, re.I):
        if not any(s["start"] <= match.start() < s["end"] for s in hidden):
            result.append(raw[start:match.start()])
            start = match.end()
    result.append(raw[start:])
    return [r for r in result if r.strip()]


def number(raw: str | None) -> dict | None:
    if raw is None:
        return None
    m = re.fullmatch(r"\s*(~)?(-?\d+(?:,\d{3})*(?:\.\d+)?)\s*(%)?\s*", raw)
    if not m:
        return {"raw": raw, "value": None, "unit": None, "status": "unresolved"}
    return {"raw": raw, "value": float(m[2].replace(",", "")), "unit": "%" if m[3] else "unspecified",
            "status": "estimated" if m[1] else "source_stated"}


def duration(raw: str | None) -> dict | None:
    if raw is None:
        return None
    if raw.strip().lower() in {"i", "indefinite"}:
        return {"raw": raw, "value": None, "unit": "indefinite"}
    m = re.fullmatch(r"\s*(\d+(?:\.\d+)?)\s*(turns?|t|seconds?|s)\s*", raw, re.I)
    return {"raw": raw, "value": float(m[1]), "unit": "seconds" if m[2].lower().startswith("s") else "turns"} if m else {"raw": raw, "value": None, "unit": "unresolved"}


def target(text: str, actor: str) -> dict:
    # Only explicit action grammar. Unknown or conditional recipient remains unknown.
    patterns = ((rf"(?:another|one other) ({ELEMENT}) ally", "another_ally"), (rf"all ({ELEMENT}) allies", "all_allies"),
                (rf"({ELEMENT}) allies", "element_allies"),
                (r"all allies", "all_allies"), (r"all parties", "all_parties"), (r"all foes", "all_foes"),
                (r"(?:a|the|one) foe", "one_foe"), (r"another ally", "another_ally"), (r"(?:an|targeted) ally", "selected_ally"), (r"(?:MC|Main Character)(?:'s)?", "mc"))
    matched = [(m.start(), kind, m) for expression, kind in patterns for m in re.finditer(expression, text, re.I)]
    if matched:
        _, kind, m = max(matched, key=lambda v: (v[2].end(), len(v[2][0])))
        return {"kind": kind, "element": m[1].lower() if m.lastindex else None, "raw": m[0]}
    if re.search(r"\b(?:self-inflict|caster gains?|self|" + re.escape(actor) + r" gains?)\b", text, re.I) or re.match(r"\s*(?:also )?gain\b", text, re.I):
        return {"kind": "self", "element": None, "raw": text.strip()}
    if re.match(r"\s*inflict\b", text, re.I):
        return {"kind": "foe_unspecified", "element": None, "raw": text.strip()}
    return {"kind": "unresolved", "element": None, "raw": text.strip()}


def tooltip_metadata(raw: str) -> dict:
    chunks = re.split(r'<span\b[^>]*class=["\']hr["\'][^>]*>\s*</span>|<br\s*/?>', raw, flags=re.I)
    fields, remarks = {}, []
    for chunk in chunks:
        text = clean_markup(chunk).strip()
        m = re.fullmatch(r"(Strength|Duration|Base Accuracy|Stacking|Multiplier|Chance|Rate)\s*:\s*(.*)", text, re.I)
        if m:
            fields.setdefault(m[1].lower(), []).append(m[2])
        elif text:
            remarks.append(text)
    return {"fields": fields, "remarks": remarks}


def metadata_effect(label: str, raw: str, note: str, preceding: str, actor: str) -> dict:
    meta = tooltip_metadata(note)
    fields = meta["fields"]
    strength = fields.get("strength", [None])[0]
    cap = re.search(r"\bMax:\s*([\d,.]+%?)", strength or label, re.I)
    base_strength = re.sub(r"\s*\(Max:.*?\)\s*$", "", strength) if strength else None
    uses = re.search(r"\((\d+) times?\)", label, re.I)
    normalized = re.sub(r"^\d+(?:\.\d+)?%\s+", "", label).lower()
    normalized = re.sub(r"\s*\(stackable\s*/\s*max:.*?\)", " (stackable)", normalized)
    stat = character_effects.STATUS.get(RENDERED_ALIASES.get(normalized, normalized), (None, None))[0]
    # The source label supplies the amount even when the tooltip omits it; charge
    # bar and charge gain stay distinguishable via their actual source wording.
    if normalized.startswith("charge bar +") or re.fullmatch(r"Charge Bar \+\d+%", label, re.I):
        stat = "charge_bar_increase_observation"
    if normalized.startswith("healing up"):
        stat = "healing_up_observation"
    if normalized.startswith("healing cap up"):
        stat = "healing_cap_up_observation"
    explicit = number(base_strength)
    recipient = target(preceding, actor)
    conditional_ref = bool(re.search(r"(?:against foes with|while|when|if|based on|depending on|afflicted with|is in effect)\s*$", preceding, re.I)
                           or re.match(r"\s*\(?\s*(?:when|while|if|based on)", preceding, re.I) and not re.search(r"\b(?:gain|grant|inflict)\b", preceding, re.I))
    return {"label": label, "source_status_raw": raw, "tooltip_raw": note, "metadata": meta, "stat_observation": stat,
            "recipient": recipient, "occurrence": "condition_reference" if conditional_ref else "application_candidate" if recipient["kind"] != "unresolved" else "unresolved",
            "value": explicit, "duration": duration(fields.get("duration", [None])[0]), "uses": int(uses[1]) if uses else None,
            "cap": number(cap[1]) if cap else None, "base_accuracy": number(fields.get("base accuracy", [None])[0]),
            "stacking": fields.get("stacking", []), "stackable_label": bool(re.search("stackable", label, re.I)),
            "multiplier": fields.get("multiplier", []), "certainty": "source_observation",
            "review_state": "partial" if stat is None or recipient["kind"] == "unresolved" or (explicit and explicit["status"] == "unresolved") else "source_status_candidate",
            "evaluator_support": "unassessed"}


def rendered_statuses(raw: str, actor: str) -> list[dict]:
    all_spans = spans(raw)
    hidden = [s for s in all_spans if "tooltiptext" in s["classes"]]
    result = []
    for span in all_spans:
        if "tooltip" not in span["classes"] or any(h["start"] < span["start"] < h["end"] for h in hidden):
            continue
        note = next((h for h in hidden if span["start"] < h["start"] < span["end"]), None)
        if not note:
            continue
        label_raw = raw[span["inner_start"]:note["start"]]
        # Damage multiplier/tooltips are observations of prose, not status grants.
        if "[[" not in label_raw:
            continue
        label = clean_markup(label_raw)
        if not label:
            continue
        prior = clean_markup(raw[:span["start"]])
        # Reset recipient at actual sentence boundaries, avoiding abbreviations.
        prior = re.split(r"(?<!\bC\.A)(?<!\bC\.B)\.\s+(?=[A-Z])", prior)[-1]
        effect = metadata_effect(label, raw[span["start"]:span["end"]], raw[note["inner_start"]:note["inner_end"]], prior, actor)
        result.append(effect)
    return result


def actions(text: str, actor: str, kind: str) -> list[dict]:
    result = []
    for name, pattern in abilities.TEXT_ABILITIES:
        for m in pattern.finditer(text):
            count = re.search(r"\b(\d+|all)\b", m[0])
            quantity = int(count[1]) if count and count[1].isdigit() else count[1] if count else None
            result.append({"family": name, "raw": m[0], "count_observation": quantity if name in {"dispel", "cleanse"} or (name == "multi_hit" and "-hit" in m[0].lower()) else None,
                           "channel": "charge_attack" if kind == "ougi" else "skill" if kind == "skill" else "unresolved", "recipient": target(text, actor), "certainty": "source_mention_review"})
    cap = re.search(r"(?:Damage|Healing) cap:\s*(~?[\d,]+)(?:\s+(per hit|total))?", text, re.I)
    if cap:
        result.append({"family": "damage_or_healing_cap", "raw": cap[0], "value": number(cap[1]), "scope": cap[2] or "unspecified"})
    for family, pattern in (("cleanse_mention", r"\bremove\s+(\d+|all)\s+debuffs?\b"),
                            ("cooldown_reset_mention", r"\bEnd cooldown for [^.]+?skills\b"),
                            ("cooldown_cut_mention", r"\b\d+-turn cut to [^.]+?cooldowns?\b"),
                            ("charge_fill_mention", r"\bFill [^.]+?charge bars?\b"),
                            ("resource_cost_mention", r"\bConsumes?\s+\d+%\s+of [^.]+?charge bar\b")):
        for match in re.finditer(pattern, text, re.I):
            result.append({"family": family, "raw": match[0], "recipient": target(text, actor), "certainty": "source_mention_review"})
    return result


def rendered(raw: str, actor: str, kind: str) -> list[dict]:
    result, activation, level = [], None, None
    for section in sections(raw):
        text = clean_markup(section)
        if not text:
            continue
        gate = re.fullmatch(r"(?:At|After) (?:level|Lvl)\s*(\d+)\s*:", text, re.I)
        if gate:
            level = int(gate[1])
        if re.match(r"(?:\(?\s*)?(?:At end of turn|At battle start|When |While |If )", text, re.I) and text.endswith(":"):
            activation = text
        trigger = None
        if re.fullmatch(r"At end of turn when another Fire ally took damage from a foe that turn:", activation or "", re.I):
            trigger = {"event": "damage_taken_from_foe", "participant": "another_ally", "element": "fire", "evaluation_time": "end_of_turn", "window": "that_turn"}
        result.append({"raw": section, "text": text, "minimum_level_label": level, "activation_source": activation, "trigger": trigger,
                       "status_observations": rendered_statuses(section, actor), "action_observations": actions(text, actor, kind),
                       "remainder_status": "review_raw_clause; header scope requires review"})
    return result


def template_parts(raw: str) -> list[str]:
    """Split a single outer wiki template without splitting nested status/link args."""
    inner = raw[2:-2]
    parts, start, braces, links = [], 0, 0, 0
    i = 0
    while i < len(inner):
        pair = inner[i:i + 2]
        if pair in ("{{", "}}", "[[", "]]"):
            braces += int(pair == "{{") - int(pair == "}}")
            links += int(pair == "[[") - int(pair == "]]")
            i += 2
            continue
        if inner[i] == "|" and braces == links == 0:
            parts.append(inner[start:i])
            start = i + 1
        i += 1
    return [*parts, inner[start:]]


def templates(raw: str, name: str) -> list[dict]:
    stack, result = [], []
    for token in re.finditer(r"\{\{|\}\}", raw):
        if token[0] == "{{":
            stack.append(token.start())
        elif stack:
            start = stack.pop()
            value = raw[start:token.end()]
            parts = template_parts(value)
            if parts[0].strip().casefold() == name.casefold():
                result.append({"raw": value, "start": start, "positional": [p for p in parts[1:] if "=" not in p],
                               "parameters": [{"name": p.split("=", 1)[0].strip(), "raw": p.split("=", 1)[1]} for p in parts[1:] if "=" in p]})
    return sorted(result, key=lambda t: t["start"])


def page_payload(field: dict) -> dict:
    raw = field["raw"]
    branches = []
    for info in templates(raw, "InfoDes"):
        params = info["parameters"]
        for param in params:
            m = re.fullmatch(r"des(\d*)", param["name"])
            if m and param["raw"].strip():
                gates = [p["raw"] for p in params if p["name"] == f"level{m[1]}"] if m[1] else []
                branches.append({"name": param["name"], "raw": param["raw"], "level_labels": gates,
                                 "status_templates": templates(param["raw"], "status")})
    if not branches:
        branches.append({"name": "source_field", "raw": raw, "level_labels": [], "status_templates": templates(raw, "status")})
    return {**field, "payload_branches": branches,
            "progression_templates": [t for name in ("InfoOb", "InfoCd", "InfoDur", "InfoDes") for t in templates(raw, name)]}


def public_sources(directory: Path, fetch: bool) -> dict:
    if fetch:
        directory.mkdir(parents=True, exist_ok=True)
        source = PermittedSource()
        for key, title in PUBLIC.items():
            html, manifest = directory / f"{key}.html", directory / f"{key}.json"
            if html.exists() or manifest.exists():
                if not html.exists() or not manifest.exists():
                    raise ValueError(f"Incomplete public snapshot: {key}")
                continue
            data = source.fetch(d23.url(title))
            html.write_bytes(data)
            coverage.write_json(manifest, {"title": title, "url": d23.url(title), "sha256": d1.sha(data)})
    result = {}
    for key, title in PUBLIC.items():
        manifest = json.loads((directory / f"{key}.json").read_bytes())
        if manifest["title"] != title or manifest["url"] != d23.url(title):
            raise ValueError(f"Unexpected public source identity: {key}")
        body = d21.verify(directory / f"{key}.html", manifest["sha256"]).decode("utf-8")
        rev = re.search(r'"wgRevisionId":(\d+)', body)
        name = re.search(r'"wgPageName":"([^"]+)"', body)
        if not rev or not name or name[1] != key:
            raise ValueError(f"Unexpected public page revision: {key}")
        # Match source text by exact ability names and preserve the original
        # surrounding paragraph, list or table row with the override condition.
        markers = {"Evoking_Solomonis": "Overrides MC skills with the following", "Zosimos": "Changes MC's first-slot skill to The Final Abstinence", "Orologia_(Summon)": "Changes MC's first-slot skill to Transcendent Blue"}
        blocks = [m[0] for m in re.finditer(r"<tr\b[^>]*>.*?</tr>", body, re.S | re.I) if markers[key] in d23.visible(m[0])[0] or markers[key] in d23.visible(m[0])[1]]
        blocks.extend(raw for raw in d23.paragraphs_and_lists(body) if markers[key] in d23.visible(raw)[0])
        if not blocks:
            raise ValueError(f"Public override context missing: {key}")
        result[key] = {**manifest, "file": f"{key}.html", "revision_id": int(rev[1]), "claims": [{"raw": raw, "text": d23.visible(raw)[0], "tooltip": d23.visible(raw)[1]} for raw in blocks]}
    return result


def build(pack: Path, d1_dir: Path, d21_dir: Path, d22_dir: Path, d23_dir: Path, cache: Path, public: Path, fetch: bool) -> dict:
    d21.verify(pack, d21.PACK_SHA)
    report = json.loads(d21.verify(d1_dir / "report.json", d21.D1_REPORT_SHA))
    d21.verify(d1_dir / "fixtures.json", d21.D1_FIXTURE_SHA)
    prior = json.loads(d21.verify(d21_dir / "evidence.json", d22.D21_SHA))
    d21.verify(d21_dir / "fixtures.json", d22.FIXTURE_SHA)
    d21.verify(d22_dir / "evidence.json", d23.D22_SHA)
    d21.verify(d22_dir / "fixtures.json", d23.D22_FIXTURES_SHA)
    d21.verify(d23_dir / "evidence.json", D23_SHA)
    d21.verify(d23_dir / "fixtures.json", D23_FIXTURES_SHA)
    sources = d21.Sources(cache, report["source_files"])
    public_data = public_sources(public, fetch)
    chosen = {tuple(f["row"]["key"]) for f in report["fixtures"] if f.get("family") in {"targeted", "conditional", "stacking", "duration", "progression"} and "row" in f}
    registry, pages, records, inventory, owners = {}, {}, [], {}, {}
    for table, owner_table in (("character_skills", "characters"), ("class_skills", "classes")):
        legacy = {tuple(r["key"]): r for r in report["mechanics"][table]}
        counters = Counter()
        for row in prior["ability_candidates"][table]:
            key = tuple(row["legacy_key"])
            owner = key[0]
            entry = prior["identities"][owner_table].get(owner, {})
            element = None
            if entry.get("candidates"):
                element = (prior["source_rows"][entry["candidates"][0]["source"]]["raw_fields"].get("element") or "").lower() or None
            counters[(element or "class", row["identity_status"])] += len(row["candidates"])
            if not (key in chosen or owner in ACTORS or owner in {None, "100301_sw"}):
                continue
            if owner is not None:
                owners[owner] = entry
                for form in entry["candidates"]:
                    registry[form["source"]] = prior["source_rows"][form["source"]]
            for candidate in row["candidates"]:
                source = candidate["source"]
                source_row = prior["source_rows"][source]
                registry[source] = source_row
                fields = source_row["raw_fields"]
                raw = fields.get("description") or ""
                kind = key[1] if table == "character_skills" else "class_skill"
                page_refs = []
                for match in candidate["page_slot_matches"]:
                    page_key = match["page"]
                    registry[match["form_source"]] = prior["source_rows"][match["form_source"]]
                    if page_key not in pages:
                        ref = prior["source_pages"][page_key]
                        original = next(p for p in sources.data[ref["file"]]["query"]["pages"].values() if p["title"] == ref["title"])
                        body = original["revisions"][0]["slots"]["main"]["*"]
                        if d1.sha(body.encode()) != ref["body_sha256"]:
                            raise ValueError(f"Cached source body changed: {page_key}")
                        notes = re.findall(r"^===\s*(?:Causa Temporis / Victoriae Calculus|Wedge of Time and Causality|Living Our Best Lives, Together|Bonus DMG Stacking Information)\s*===\s*\n(.*?)(?=^==|\Z)", body, re.M | re.S)
                        pages[page_key] = {k: v for k, v in ref.items() if k != "fields"} | {"fields": d21.page_fields(body, PAGE_FIELDS), "relevant_gameplay_notes": notes}
                    prefix = match["field"].removesuffix("_name")
                    fields_for_slot = [page_payload(f) for f in pages[page_key]["fields"] if f["field"].startswith(prefix + "_") or f["field"] in {"prereq", "masterlvl30_bonus"}]
                    page_refs.append({**match, "source_payload_fields": fields_for_slot})
                source_class = (fields.get("class") or "").replace(" ", "_")
                override = None
                if owner is None and source_class in PUBLIC:
                    activation = {"Evoking_Solomonis": "MC harbors the power of the Omnipotent; mode-specific skill override", "Zosimos": "main weapon, Theion reaches 20; first slot replacement returns after use", "Orologia_(Summon)": "Yearning Blue; first slot replacement returns after use"}
                    override = {"source": source_class, "kind": "mode_skill_override" if source_class == "Evoking_Solomonis" else "temporary_first_slot_replacement", "playable_class_id": None, "activation_source_context": activation[source_class], "availability": "source-specific prerequisites; no ordinary job unlock"}
                review_sections = rendered(raw, entry.get("name") or "MC", kind)
                records.append({"table": table, "legacy_key": list(key), "name": candidate["name"], "owner_name": entry.get("name"), "element": element,
                                "identity": candidate, "source_row": source, "source_override": override, "page_evidence": page_refs,
                                "source_cooldown": d21.observation(fields, "cooldown"), "source_duration": d21.observation(fields, "duration"),
                                "source_obtain": d21.observation(fields, "obtain"), "source_class_ex": d21.observation(fields, "ex"), "source_class_is_sub": d21.observation(fields, "is sub"),
                                "sections": review_sections, "raw_description": raw, "extraction_status": "structured_review" if any(s["status_observations"] or s["action_observations"] for s in review_sections) else "raw_only" if raw else "description_missing",
                                "legacy_extraction": {k: legacy[key][k] for k in ("status", "effect_count", "effect_key", "candidate_effect_keys") if k in legacy[key]}, "evaluator_support": "unassessed"})
        inventory[table] = [{"element": e, "identity_status": status, "candidates": count} for (e, status), count in sorted(counters.items())]
    return {"format": "d2.4-review-v1", "pack_sha256": d21.PACK_SHA, "d21_sha256": d22.D21_SHA, "d22_sha256": d23.D22_SHA, "d23_sha256": D23_SHA,
            "consumer_checkpoint": "48c71da23857b15761f8b177fe0250bc162e3225", "catalog_identity_coverage": inventory, "records": records,
            "owner_identities": owners, "source_rows": registry, "source_pages": pages, "public_sources": public_data,
            "boundary": "Source observations and review contexts; no finalized evaluator semantics, inferred activation, legal job package, uptime or shared schema."}


def find(data: dict, owner: str | None, name: str) -> list[dict]:
    return [r for r in data["records"] if r["legacy_key"][0] == owner and r["name"] == name]


def status_observations(record: dict) -> list[dict]:
    return [{**s, "minimum_level_label": section["minimum_level_label"], "activation_source": section["activation_source"], "trigger": section["trigger"]}
            for section in record["sections"] for s in section["status_observations"]]


def validate(data: dict) -> None:
    tsubasa = status_observations(find(data, "3040180000", "We're Squad")[0])
    if not any(s["recipient"]["kind"] == "self" and s["trigger"] and s["trigger"]["participant"] == "another_ally" and s["value"]["value"] == 20 for s in tsubasa):
        raise ValueError("Tsubasa trigger or recipient evidence lost")
    guren = status_observations(find(data, "3040006000", "Guren")[0])
    if {s["value"]["value"] for s in guren if s["minimum_level_label"] == 90 and s["value"] and s["recipient"]["kind"] == "all_allies"} != {30, 15, 20}:
        raise ValueError("Yuel level-90 additions lost")
    yugetsu = status_observations(find(data, "3040006000", "Crimson Dance: Yugetsu")[0])
    if not any(s["duration"] and s["duration"]["value"] == 3.5 for s in yugetsu) or sum(s["cap"] is not None and s["cap"]["value"] == 100 and s["duration"]["unit"] == "indefinite" for s in yugetsu) != 2:
        raise ValueError("Yuel half-turn/stack caps lost")
    orologia = [r for r in data["records"] if r["legacy_key"] == ["3040536000", "skill", 0, "skill"]]
    if {r["identity"]["source_slot"]["raw"] for r in orologia} != {"1a", "2a", "3a"} or any(not r["page_evidence"] for r in orologia):
        raise ValueError("Orologia alternatives lost")
    arsenal = find(data, "100301_sw", "Full Arsenal III")[0]
    if arsenal["identity"]["source_slot"]["raw"] != "s1" or {s["value"]["value"] for s in status_observations(arsenal) if s["minimum_level_label"] == 30 and s["value"]} != {10, 20}:
        raise ValueError("Master level 30 additions lost")
    if not any("masterlvl30_bonus" == f["field"] and "Full Arsenal III" in f["raw"] for p in arsenal["page_evidence"] for f in p["source_payload_fields"]):
        raise ValueError("Berserker mastery track evidence missing")
    unbound = [r for r in data["records"] if r["legacy_key"][0] is None]
    if len(unbound) != 6 or any(not r["source_override"] or r["source_override"]["playable_class_id"] is not None for r in unbound):
        raise ValueError("Unbound class override identity evidence missing")
    for r in unbound:
        if not any(r["name"] in c["raw"] for c in data["public_sources"][r["source_override"]["source"]]["claims"]):
            raise ValueError(f"Public source does not identify {r['name']}")
    if not any("option of selecting" in n and "alt=true" in n for p in data["source_pages"].values() if p["title"] == "Orologia" for n in p["relevant_gameplay_notes"]):
        raise ValueError("Orologia mutually exclusive selection source missing")
    if not any(s["occurrence"] == "condition_reference" for s in status_observations(find(data, "3040006000", "Moonrise")[0]) if s["label"] == "Foxflame"):
        raise ValueError("Foxflame condition incorrectly lost or treated as application")
    eye = find(data, "3040006000", "Eye of the Sparrow")[0]
    if not any(a["family"] == "multi_hit" and a["count_observation"] == 4 for s in eye["sections"] for a in s["action_observations"]) or not any("Activates twice against foes with Foxflame" in s["text"] for s in eye["sections"]):
        raise ValueError("Conditional hit count evidence lost")
    nunc = find(data, "3040536000", "Nunc Distorqueo")[0]
    if not any(a["family"] == "dispel" and a["count_observation"] == 1 for s in nunc["sections"] for a in s["action_observations"]) or not any(s["base_accuracy"] and s["base_accuracy"]["value"] == 100 and s["duration"]["unit"] == "seconds" for s in status_observations(nunc)):
        raise ValueError("Dispel, accuracy or duration evidence lost")
    for r in data["records"]:
        if r["source_row"] not in data["source_rows"] or any(p["page"] not in data["source_pages"] or p["form_source"] not in data["source_rows"] for p in r["page_evidence"]):
            raise ValueError("Untraceable record source")


def fixtures(data: dict) -> dict:
    cases = [
        {"owner": "3040180000", "names": ["We're Squad"], "case": "end-of-turn trigger", "contexts": [
            {"participant": "another_fire_ally", "event": "foe_damage", "time": "end_of_turn", "expected": {"recipient": "self", "charge_bar_delta_percent": 20}},
            {"participant": "self", "event": "foe_damage", "time": "end_of_turn", "expected": {"applicable": False}},
            {"participant": "another_fire_ally", "event": "self_damage", "time": "end_of_turn", "expected": {"applicable": False}},
            {"participant": "another_water_ally", "event": "foe_damage", "time": "end_of_turn", "expected": {"applicable": False}},
            {"time": "opening", "expected": {"applicable": False}}]},
        {"owner": "3040006000", "names": ["Guren", "Moonrise"], "case": "enhancement and conditional synergy", "contexts": [
            {"level": 89, "expected": {"level_90_payload_available": False}}, {"level": 90, "expected": {"da_percent": 30, "ta_percent": 15, "bonus_fire_percent": 20, "duration_turns": 3}},
            {"foe_has_foxflame": False, "expected": {"moonrise_applicable": False}}, {"foe_has_foxflame": True, "expected": {"supplemental_cap_observation": 30000, "trigger_requires_status": True}}]},
        {"owner": "3040006000", "names": ["Crimson Dance: Yugetsu"], "case": "uncap, fractional duration and stack limits", "contexts": [
            {"uncap": 4, "expected": {"enhanced_ca_available": False}}, {"uncap": 5, "expected": {"damage_cap_percent": 15, "duration_turns": 3.5, "healing_each_stack_percent": 50, "healing_stack_cap_percent": 100}},
            {"stack_applications": 3, "expected": {"healing_up_max_percent": 100, "healing_cap_up_max_percent": 100}}]},
        {"owner": "3040536000", "names": ["Sapiens Motus", "Fortis Motus", "Certus Motus", "Causa Temporis / Victoriae Calculus", "Cras Es Noster"], "case": "mutually exclusive ability selection", "contexts": [
            {"level": 44, "expected": {"alternative_available": False}}, {"level": 45, "causal_intervention": 4, "selected_slot": "3a", "target": "another_dark_ally", "expected": {"only_selected_payload": True, "instant_charge": True, "ca_reactivation_uses": 1}},
            {"level": 45, "causal_intervention": 4, "selected_slot": None, "expected": {"status": "unresolved"}}, {"mode": "full_auto", "expected": {"manual_choice_available": False}}]},
        {"owner": "3040006000", "names": ["Eye of the Sparrow"], "case": "hit count versus uses", "contexts": [
            {"confirmed_skill_uses": 1, "foe_has_foxflame": False, "expected": {"source_hits_per_activation": 4, "skill_uses": 1, "per_hit_cap_observation": 155000, "verified_damage_threshold": False}},
            {"confirmed_skill_uses": 1, "level": 94, "foe_has_foxflame": True, "expected": {"level_95_repeat_available": False}},
            {"confirmed_skill_uses": 1, "level": 95, "foe_has_foxflame": True, "expected": {"source_hits_per_activation": 4, "source_activations": 2, "landed_hits_verified": False}}]},
        {"owner": "3040536000", "names": ["Nunc Distorqueo"], "case": "dispel and conditional debuff", "contexts": [
            {"confirmed_skill_uses": 1, "expected": {"source_buff_removal_count": 1, "base_accuracy_percent": 100, "atk_down_percent": 10, "stack_cap_percent": 40, "duration_seconds": 180}},
            {"foe_resistance": "unknown", "expected": {"landed_debuffs_verified": False}}]},
        {"owner": "100301_sw", "names": ["Full Arsenal III"], "case": "mastery enhancement", "contexts": [
            {"confirmed_slot": "s1", "master_level": 29, "expected": {"level_30_additions_available": False}}, {"confirmed_slot": "s1", "master_level": 30, "expected": {"ca_damage_percent": 20, "ca_cap_percent": 10, "uses": 1}},
            {"confirmed_slot": None, "master_level": 30, "expected": {"status": "unresolved_unlock"}}]},
        {"owner": None, "names": ["Armor Break Blue", "Decimate Blue", "Full Arsenal Blue", "Phalanx Blue"], "case": "mode-specific class override", "contexts": [
            {"ordinary_job_inventory": True, "expected": {"admitted_as_job_abilities": False}}, {"mode": "Evoking Solomonis", "override_confirmed": False, "expected": {"status": "unresolved"}}]},
        {"owner": None, "names": ["The Final Abstinence", "Transcendent Blue"], "case": "temporary first-slot replacement", "contexts": [
            {"ordinary_job_inventory": True, "expected": {"admitted_as_job_abilities": False}}, {"replacement_state": "unknown", "expected": {"status": "unresolved", "coexistence_with_original": False}}]},
    ]
    for owner in d21.FORM_IDS:
        cases.append({"owner": owner, "names": [], "case": "form identity", "contexts": [{"confirmed_form": None, "expected": {"status": "ambiguous"}},
            *[{"confirmed_form": c["source_title"].get("raw"), "expected": {"merge_form_payloads": False}} for c in data["owner_identities"][owner]["candidates"]]]})
    selected = [r for r in data["records"] if any(r["legacy_key"][0] == c["owner"] and (not c["names"] or r["name"] in c["names"]) for c in cases)]
    # One targeted/conditional representative per remaining element from D1.
    for element, owner, name, scope in (("water", "3040181000", "Recognition", "another_water_ally"), ("earth", "3040291000", "Sandy Sniper", "unresolved"), ("wind", "3040166000", "Third Movement: Guard", "another_wind_ally"), ("light", "3040187000", "Invisible Hawk", "self"), ("dark", "3040094000", "Blood Red Rose", "another_dark_ally")):
        contexts = [{"requested_target": scope, "expected": {"recipient": scope, "status": "review_source" if scope != "unresolved" else "unresolved"}},
                    {"requested_target": "entire_party", "expected": {"party_wide_credit_verified": False}}, {"target_confirmed": False, "expected": {"status": "unresolved"}}]
        cases.append({"owner": owner, "names": [name], "element": element, "case": "target source review", "contexts": contexts})
        selected.extend(find(data, owner, name))
    page_keys = {p["page"] for r in selected for p in r["page_evidence"]}
    source_keys = {r["source_row"] for r in selected} | {p["form_source"] for r in selected for p in r["page_evidence"]}
    owner_keys = {r["legacy_key"][0] for r in selected if r["legacy_key"][0] is not None}
    source_keys.update(form["source"] for owner in owner_keys for form in data["owner_identities"][owner]["candidates"])
    return {"format": data["format"], "pack_sha256": data["pack_sha256"], "cases": cases, "records": selected,
            "owner_identities": {k: data["owner_identities"][k] for k in sorted(owner_keys)}, "source_rows": {k: data["source_rows"][k] for k in sorted(source_keys)}, "source_pages": {k: data["source_pages"][k] for k in sorted(page_keys)}, "public_sources": data["public_sources"]}


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("pack", "d1", "d21", "d22", "d23", "cache", "public", "out"):
        p.add_argument("--" + name, type=Path, required=True)
    p.add_argument("--fetch", action="store_true", help="Retrieve the three public identity pages if missing")
    args = p.parse_args()
    frozen = (args.d1, args.d21, args.d22, args.d23, args.cache)
    if args.out.exists() or any(args.out.resolve().is_relative_to(path.resolve()) for path in (*frozen, args.public)):
        p.error("Choose fresh output outside frozen inputs")
    if args.fetch and any(args.public.resolve().is_relative_to(path.resolve()) for path in frozen):
        p.error("Choose a separate public snapshot directory")
    data = build(args.pack, args.d1, args.d21, args.d22, args.d23, args.cache, args.public, args.fetch)
    validate(data)
    bundle = fixtures(data)
    if any(not any(r["legacy_key"][0] == c["owner"] and (not c["names"] or r["name"] in c["names"]) for r in bundle["records"]) for c in bundle["cases"]):
        raise ValueError("Fixture missing source evidence")
    args.out.mkdir(parents=True)
    coverage.write_json(args.out / "evidence.json", data)
    coverage.write_json(args.out / "fixtures.json", bundle)
    print("Reviewed", len(data["records"]), "source ability candidates;", len(bundle["cases"]), "review cases")


if __name__ == "__main__":
    main()
