"""Turns weapon skills and summon auras into effect rows the engine can compute with.

Anything we can't read with confidence is simply left out: the engine treats a
skill without effects as "not calculated yet" instead of guessing.
"""

from __future__ import annotations

import json
import re

from .skills import SkillIndex, SkillRow, parse_level_table, parse_template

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
    "Bonus Elem. DMG": ("echo", None),
    "Crit. Amp.": ("crit_damage", None),
    "DEF Ignore": ("def_ignore", None),
    "N.A. Amp.": ("normal_amp", None),
    "Od DMG Amp": ("damage_amp", None),
    "Dmg Supp.": ("supplemental", None),
    "C.A. Supp.": ("ougi_supplemental", None),
    "Bonus C.A.": ("ougi_echo", None),
    "EX Might Sp.": ("atk", "ex"),
    "DMG Cap": ("damage_cap", "other"),
    "N.A. DMG Cap": ("damage_cap", "other"),
    "DMG Supp.": ("supplemental", None),
    "Skill DMG Supp.": ("skill_supplemental", None),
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
    # Per-level tables (Template:WpnSkill<Name>), for skills found by name
    level_titles = wiki.page_titles(10, "WpnSkill")
    for title, text in wiki.wikitext(level_titles).items():
        name = title.split(":", 1)[1][len("WpnSkill"):]
        name = re.sub(r"(?<=[a-z])(?=[A-Z])", " ", name)  # "OptimusExalto" -> "Optimus Exalto"
        name = re.sub(r"II$", "", name).strip()
        rows += parse_level_table(name, text)
    return SkillIndex(rows)


_ROMAN = {"II": 2, "III": 3, "IV": 4}
_EL_WORD = {"fire": "fire", "water": "water", "earth": "earth", "wind": "wind", "light": "light", "dark": "dark"}
# weapon type words used by Voltage skills -> weapon_type values in the pack
_VOLTAGE_TYPES = {"sabre": "sabre", "sword": "sabre", "dagger": "dagger", "spear": "spear", "axe": "axe", "staff": "staff",
                  "gun": "gun", "melee": "melee", "gauntlet": "melee", "fist": "melee", "bow": "bow", "harp": "harp", "katana": "katana"}


def _family(name: str) -> tuple[str, int]:
    """'Blaze's Pact II' -> ('Pact', 2); 'Baculum Rubell' -> ('Rubell', 1)."""
    words = name.replace("'s", "").split()
    level = 1
    if words and words[-1] in _ROMAN:
        level = _ROMAN[words.pop()]
    return (words[-1] if words else ""), level


def by_name(index: SkillIndex, skill_name: str) -> SkillRow | None:
    """Value row for a skill whose icon is generic, found through its family name."""
    fam, level = _family(skill_name)
    rows = [r for r in index.rows if r.skill.lower() == fam.lower() and r.unit != "coef"]
    if not rows:
        return None
    if len(rows) == 1:
        return rows[0]
    tiers = {"Big": 3, "Big II": 4, "Massive": 5, "Medium": 2, "Small": 1}
    want = {1: "Big", 2: "Big II", 3: "Big II", 4: "Massive"}.get(level, "Big")
    return next((r for r in rows if r.tier.strip() == want), max(rows, key=lambda r: tiers.get(r.tier.strip(), 0)))


def sentence_effects(name: str, desc: str) -> list[tuple[str, str, dict, str | None]]:
    """(stat, group, value, condition) read straight from a skill's wording, for the
    patterns that state their numbers. Arcarum-only clauses are skipped."""
    out = []
    text = (desc or "").replace("Multiplier:", " Multiplier: ")
    parts = [p for p in re.split(r"\s*/\s*|\n|(?<=\.)\s+", text) if p and "arcarum" not in p.lower()]
    for p in parts:
        low = p.lower()
        el = next((e for e in _EL_WORD if re.search(rf"\b{e}\b", low)), None)
        cond = f"element:{el}" if el else None
        m = re.search(r"(\d+(?:\.\d+)?)% boost to ([a-z' ,]+?)weapon skills", low)
        if m:
            names = set(re.findall(r"([a-z]+)'s", m.group(2)))
            group = "omega" if names & _OMEGA_NAMES else ("odious" if "taboo" in m.group(2) else "normal")
            out.append(("aura_boost", group, {"value": float(m.group(1)), "unit": "%"}, None))
            continue
        m = re.search(r"(\d+(?:\.\d+)?)% boost to ([a-z' ]*?)atk\s*multiplier:\s*(normal|ex|elemental)", low)
        if m:
            mc_only = "mc's" in m.group(2) or "(mc only)" in low
            c2 = ";".join(x for x in (cond, "mc_only" if mc_only else None) if x) or None
            out.append(("atk", m.group(3), {"value": float(m.group(1)), "unit": "%"}, c2))
        m = re.search(r"(\d+(?:\.\d+)?)% bonus [a-z ]*?dmg effect", low)
        if m and "c.a." not in low:
            out.append(("echo", "other", {"value": float(m.group(1)), "unit": "%"}, cond))
        m = re.search(r"(\d+(?:\.\d+)?)% boost to [a-z' ]*damage cap", low)
        if m:
            out.append(("damage_cap", "other", {"value": float(m.group(1)), "unit": "%"}, cond))
        m = re.search(r"amplify (normal attack |charge attack |skill )?(?:damage|dmg)[a-z' ]* by (\d+(?:\.\d+)?)%", low)
        if m:
            stat = {"normal attack ": "normal_amp", "charge attack ": "ougi_amp", "skill ": "skill_amp"}.get(m.group(1) or "", "damage_amp")
            out.append((stat, "other", {"value": float(m.group(2)), "unit": "%"}, cond))
    fam, level = _family(name)
    if fam == "Voltage":
        m = re.search(r"many ([a-z]+?)s? (?:weapons )?are equipped", (desc or "").lower())
        wtype = _VOLTAGE_TYPES.get(m.group(1), m.group(1)) if m else None
        per = 8.0 if level >= 2 else 4.0
        out.append(("atk_per_type", "ex", {"value": per, "cap": 80.0, "unit": "%"}, f"weapon_type:{wtype}" if wtype else None))
    return out


def weapon_skill_effects(db, index: SkillIndex) -> tuple[int, int]:
    """Writes effects for every weapon skill we can read. Returns (matched, total)."""
    matched = total = 0
    for weapon_id, slot, unlock, icon, skill_name, desc in db.execute(
        "SELECT weapon_id, slot, unlock_level, icon, name, description FROM weapon_skills WHERE icon IS NOT NULL AND lower(icon) NOT LIKE '%blank%'"
    ).fetchall():
        total += 1
        def usable(r):
            if r is None:
                return False
            if r.unit == "coef":
                return r.skill == "Stamina"
            return any(l in LABEL_STATS for l in r.labels)

        row = index.match(icon)
        if not usable(row):
            row = by_name(index, skill_name or "")
        if not usable(row):
            found = sentence_effects(skill_name or "", desc or "")
            if found:
                matched += 1
                for stat, group, value, cond in found:
                    db.execute(
                        "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, certainty, note)"
                        " VALUES ('weapon_skill', ?, ?, ?, ?, ?, 'documented', ?)",
                        (f"{weapon_id}:{slot}:{unlock}", stat, group, json.dumps(value), cond, f"{skill_name} (from text)"))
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
