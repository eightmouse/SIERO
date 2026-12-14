"""Turns weapon skills and summon auras into effect rows the engine can compute with.

Anything we can't read with confidence is simply left out: the engine treats a
skill without effects as "not calculated yet" instead of guessing.
"""

from __future__ import annotations

import json
import re

from .skills import SkillIndex, SkillRow, parse_template

# Stat labels used in the wiki's skill tables -> (stat, fixed group or None).
# A None group means "take the group from the skill icon" (normal/omega/ex/odious).
LABEL_STATS: dict[str, tuple[str, str | None]] = {
    "Might": ("atk", None),
    "Omega Might": ("atk", "omega"),
    "EX Might": ("atk", "ex"),
    "Od Might": ("atk", "odious"),
    "HP": ("hp", None),
    "Enmity": ("enmity", None),
    "Stamina": ("stamina", None),
    "DA Rate": ("double_attack_rate", None),
    "TA Rate": ("triple_attack_rate", None),
    "Critical": ("critical_rate", None),
    "C.A. DMG": ("ougi_damage", None),
    "C.A. DMG Cap": ("ougi_damage_cap", None),
    "Skill DMG Cap": ("skill_damage_cap", None),
    "Debuff Res.": ("debuff_resistance", None),
    "Heal Cap": ("healing", None),
}

ELEMENT_DIGIT = {"1": "fire", "2": "water", "3": "earth", "4": "wind", "5": "light", "6": "dark"}


def icon_group(icon: str) -> str:
    """Modifier group encoded in a weapon skill icon."""
    icon = icon.lower()
    if "_m_" in icon:
        return "omega"
    if "_a_" in icon:
        return "ex"
    if "_k_" in icon:
        return "odious"
    return "normal"


def load_index(wiki) -> SkillIndex:
    titles = wiki.page_titles(10, "Weapon Skills/")
    texts = wiki.wikitext(titles)
    rows: list[SkillRow] = []
    for title, text in texts.items():
        if title.startswith("Template:Weapon Skills/"):
            rows += parse_template(title.split("/", 1)[1], text)
    return SkillIndex(rows)


def weapon_skill_effects(db, index: SkillIndex) -> tuple[int, int]:
    """Writes effects for every weapon skill we can read. Returns (matched, total)."""
    matched = total = 0
    for weapon_id, slot, unlock, icon in db.execute(
        "SELECT weapon_id, slot, unlock_level, icon FROM weapon_skills WHERE icon IS NOT NULL AND lower(icon) NOT LIKE '%blank%'"
    ).fetchall():
        total += 1
        row = index.match(icon)
        if not row:
            continue
        stats = [LABEL_STATS[l] for l in row.labels if l in LABEL_STATS]
        if row.unit == "coef":
            stats = [("stamina", None)] if row.skill == "Stamina" else []
        if not stats:
            continue
        matched += 1
        digit = re.search(r"_(\d)(?:_|\.)", icon.lower())
        cond = f"element:{ELEMENT_DIGIT[digit.group(1)]}" if digit and digit.group(1) in ELEMENT_DIGIT else None
        if row.unit == "coef":
            value = {"formula": row.skill.lower(), "coefficient": row.values[0]}
        else:
            value = {"levels": row.levels, "values": row.values, "unit": row.unit}
        for stat, group in stats:
            db.execute(
                "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, certainty, note)"
                " VALUES ('weapon_skill', ?, ?, ?, ?, ?, 'documented', ?)",
                (f"{weapon_id}:{slot}:{unlock}", stat, group or icon_group(icon), json.dumps(value), cond,
                 f"{row.skill} {row.tier}".strip()),
            )
    return matched, total


# ---------- summon auras ----------

_OMEGA_NAMES = {"ironflame", "oceansoul", "lifetree", "stormwyrm", "knightcode", "mistfall"}
_NORMAL_NAMES = {"fire", "hellfire", "inferno", "water", "tsunami", "hoarfrost", "earth", "mountain", "terra",
                 "wind", "whirlwind", "ventosus", "light", "thunder", "zion", "dark", "hatred", "oblivion"}
_ELEMENTS = ("fire", "water", "earth", "wind", "light", "dark")


def _aura_effects(text: str) -> list[tuple[str, str, float, str | None]]:
    """(stat, group, value %, condition) for each sentence we recognise."""
    out = []
    for part in re.split(r"(?<=\.)\s+|\s*/\s*|\n", text or ""):
        p = part.strip().rstrip(".").lower()
        m = re.match(r"(\d+(?:\.\d+)?)% boost to (.+)", p)
        if not m:
            continue
        val, rest = float(m.group(1)), m.group(2)
        el = next((e for e in _ELEMENTS if re.search(rf"\b{e}\b", rest)), None)
        cond = f"element:{el}" if el and "all elemental" not in rest else None
        if "weapon skills" in rest:
            names = set(re.findall(r"([a-z]+)'s", rest))
            if names & _OMEGA_NAMES:
                out.append(("aura_boost", "omega", val, None))
            elif names & _NORMAL_NAMES:
                out.append(("aura_boost", "normal", val, None))
        elif "elemental atk" in rest:
            out.append(("atk", "elemental", val, cond))
        elif re.search(r"\batk\b", rest) and "charge" not in rest:
            out.append(("atk", "normal", val, cond))
        elif "damage cap" in rest:
            out.append(("damage_cap", "other", val, cond))
        elif "charge attack damage" in rest:
            out.append(("ougi_damage", "other", val, cond))
        elif re.search(r"\bhp\b", rest):
            out.append(("hp", "normal", val, cond))
        elif "debuff resistance" in rest:
            out.append(("debuff_resistance", "other", val, cond))
    return out


def summon_aura_effects(db) -> int:
    n = 0
    for sid, aura, sub in db.execute("SELECT id, aura, sub_aura FROM summons").fetchall():
        for kind, text in (("main", aura), ("sub", sub)):
            for stat, group, val, cond in _aura_effects(text):
                db.execute(
                    "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, certainty, note)"
                    " VALUES ('summon_aura', ?, ?, ?, ?, ?, 'documented', ?)",
                    (f"{sid}:{kind}", stat, group, json.dumps({"value": val, "unit": "%"}), cond, kind),
                )
                n += 1
    return n
