"""What each class does: its own skills, the EX skills it can lend as sub-skills,
and its support passives, read from the class pages like character pages are."""

from __future__ import annotations

import json
import re

from .build_util import clean, text
from .character_effects import _cooldown, statuses


def _field(page: str, name: str) -> str | None:
    m = re.search(rf"^\|\s*{name}\s*=(.*?)(?=^\|\s*[a-z0-9_]+\s*=|^\}}\}}|\Z)", page, re.M | re.S)
    return m.group(1).strip() if m else None


def parse_class(page: str) -> dict:
    skills = []
    for prefix, kind in (("s", "own"), ("ex", "ex"), ("sup", "support")):
        for n in range(1, 10):
            name = _field(page, f"{prefix}{n}_name") if prefix != "sup" else _field(page, f"sup{n}")
            if not text(name):
                continue
            desc = _field(page, f"{prefix}{n}_desc") or ""
            skills.append({
                "kind": kind, "slot": f"{prefix}{n}", "name": clean(name),
                "cooldown": _cooldown(_field(page, f"{prefix}{n}_cd")) if prefix != "sup" else None,
                "sub": (text(_field(page, f"s{n}_sub")) or "").lower() in {"yes", "y", "1", "true"} if prefix == "s" else kind == "ex",
                "effects": statuses(desc),
            })
    weapons = [w.strip().lower() for w in (text(_field(page, "wep1")), text(_field(page, "wep2"))) if w]
    return {"weapons": weapons, "base_da": text(_field(page, "base_da")), "base_ta": text(_field(page, "base_ta")), "skills": skills}


def write(db, wiki) -> dict[str, int]:
    classes = {name: cid for cid, name in db.execute("SELECT id, name FROM classes")}
    texts = wiki.wikitext(sorted(classes))
    counts = {"classes": 0, "skills": 0, "effects": 0}
    for name, cid in classes.items():
        page = texts.get(name)
        if not page:
            continue
        parsed = parse_class(page)
        counts["classes"] += 1
        db.execute("UPDATE classes SET weapons = COALESCE(?, weapons) WHERE id = ?", (", ".join(parsed["weapons"]) or None, cid))
        for s in parsed["skills"]:
            counts["skills"] += 1
            # kind: own skill, ex (usable as a sub-skill by any class), support passive
            src = f"{cid}:{s['slot']}"
            meta = {"name": s["name"], "kind": s["kind"], "sub": s["sub"]}
            if not s["effects"]:
                db.execute(
                    "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, certainty, note)"
                    " VALUES ('class_skill', ?, 'none', 'other', ?, NULL, 'documented', ?)",
                    (src, json.dumps({**meta, "cooldown": s["cooldown"]}), s["name"]))
            for e in s["effects"]:
                value = {"value": e["value"], "rate": e["rate"], "turns": e["turns"], "cooldown": s["cooldown"], **meta}
                db.execute(
                    "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, duration, certainty, note)"
                    " VALUES ('class_skill', ?, ?, ?, ?, ?, ?, 'documented', ?)",
                    (src, e["stat"], e["group"], json.dumps(value), f"target:{e['target']}",
                     int(e["turns"]) if e["turns"] and e["turns"] > 0 else None, f"{s['name']}: {e['name']}"))
                counts["effects"] += 1
    return counts
