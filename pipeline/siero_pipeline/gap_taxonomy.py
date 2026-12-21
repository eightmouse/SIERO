"""Classify source clauses that have no effect records, by what their original text can support.

Read-only. Classes (extraction status only; evaluator support is a separate question):
  empty_source        no description text exists in the snapshot (missing from source)
  numeric_percent     states a percentage (available, not extracted)
  numeric_other       states other numbers (available, not extracted or non-effect numbers)
  qualitative_tier    magnitude word only (Small/Medium/Big/Massive...): needs an agreed tier table
  qualitative         no magnitude (status, rule or resource text)
Weapon skills are additionally grouped by skill name so one extractor can cover every uncap/element copy.
"""

from __future__ import annotations

import argparse
import collections
import json
import re
import sqlite3
from pathlib import Path

TIER = re.compile(r"\b(small|medium|big|massive|sky-high|moderate|slight|considerable|extra)\b", re.I)
PERCENT = re.compile(r"\d+(\.\d+)?\s*%")
NUMBER = re.compile(r"(?<![\w|])\d+(\.\d+)?(?!px|\w)")
SOURCES = {
    "weapon_skills": ("SELECT weapon_id||':'||slot||':'||unlock_level, name, description FROM weapon_skills", "weapon_skill", None),
    "weapon_options": ("SELECT weapon_id||':'||ix||':'||key||':'||upgrade, name, description FROM weapon_skill_options", "weapon_option", None),
    "main_auras": ("SELECT id||':main', name, aura FROM summons WHERE aura IS NOT NULL", "summon_aura", None),
    "sub_auras": ("SELECT id||':sub', name, sub_aura FROM summons WHERE sub_aura IS NOT NULL", "summon_aura", None),
}


def classify(text: str | None) -> str:
    text = re.sub(r"\d+px\|link=\S*", "", text or "")
    if not text.strip():
        return "empty_source"
    if PERCENT.search(text):
        return "numeric_percent"
    if NUMBER.search(text):
        return "numeric_other"
    return "qualitative_tier" if TIER.search(text) else "qualitative"


ELEMENT = re.compile(r"\b(fire|water|earth|wind|light|dark)\b", re.I)


def template(text: str | None) -> str:
    """Normalise a clause so wording families group: numbers, elements and icon markup are abstracted."""
    text = re.sub(r"\d+px\|link=\S*", "", text or "").lower()
    text = ELEMENT.sub("<E>", text)
    text = re.sub(r"\d+(\.\d+)?", "<N>", text)
    return re.sub(r"\s+", " ", text).strip()[:110]


def report(db) -> dict:
    out = {}
    for label, (query, kind, _) in SOURCES.items():
        parsed = {row[0] for row in db.execute("SELECT DISTINCT source_id FROM effects WHERE source_kind=?", (kind,))}
        classes, families = collections.Counter(), collections.defaultdict(collections.Counter)
        keys = collections.defaultdict(list)
        templates = collections.Counter()
        total = 0
        for key, name, text in db.execute(query):
            total += 1
            if key in parsed:
                continue
            cls = classify(text)
            classes[cls] += 1
            families[cls][name] += 1
            keys[cls].append(key)
            if cls.startswith("numeric"):
                templates[template(text)] += 1
        out[label] = {"total": total, "without_effects": sum(classes.values()), "classes": dict(classes),
                      "top_templates": templates.most_common(25),
                      "top_families": {cls: families[cls].most_common(15) for cls in families},
                      "source_keys": {cls: sorted(v) for cls, v in keys.items()}}
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    with sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        data = report(db)
    args.out.write_text(json.dumps(data, indent=1, ensure_ascii=False), encoding="utf-8")
    for label, row in data.items():
        print(label, row["total"], row["without_effects"], row["classes"])


if __name__ == "__main__":
    main()
