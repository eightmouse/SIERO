"""Turns weapon skills and summon auras into effect rows the engine can compute with.

Anything we can't read with confidence is simply left out: the engine treats a
skill without effects as "not calculated yet" instead of guessing.
"""

from __future__ import annotations

import json
import re

from .build_util import insert_record, clean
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

# Words a skill's text uses for each stat. A row found by the skill's name is another skill's
# row unless the text speaks of its stat.
_STATED = {
    "atk": r"\batk\b|attack(?! rate)|might", "hp": r"\bhp\b|\bvit\b", "double_attack_rate": r"double|multiattack",
    "triple_attack_rate": r"triple|multiattack", "critical_rate": r"critical", "crit_damage": r"critical",
    "stamina": r"\bhp\b", "enmity": r"\bhp\b", "skill_damage_cap": r"skill (dmg|damage) cap",
    "ougi_damage_cap": r"(c\.a\.|charge attack).*cap", "ougi_damage": r"c\.a\.|charge attack", "damage_cap": r"(dmg|damage) cap",
    "healing": r"heal", "debuff_resistance": r"debuff res", "def_ignore": r"def\b", "echo": r"bonus",
    "supplemental": r"supplement", "skill_supplemental": r"supplement", "ougi_supplemental": r"supplement",
    "ougi_echo": r"bonus|c\.a\.|charge attack", "normal_amp": r"amplif", "damage_amp": r"amplif|bonus|dmg",
}

# In these icons the number is a weapon type, a race or a position, never an element.
_UNNUMBERED = re.compile(r"ws_skill_(weapon|race|numbers)_")


def _states(desc: str | None, stat: str) -> bool:
    text = (desc or "").lower()
    if stat == "atk":
        text = re.sub(r"(charge|normal|c\.a\.) attacks?", "", text)
    return stat not in _STATED or bool(re.search(_STATED[stat], text))


def _other_size(index: SkillIndex, row: SkillRow, stat: str, desc: str) -> bool:
    """The text gives this stat another size than the row's, and the template has that size for it.

    Tyros Bow's "Medium boost to ATK / Small boost to triple attack rate" is no published
    combination. A further stat that only one size states, like True Supremacy's HP, is kept.
    """
    clause = next((c for c in re.split(r" / |\n|\. ", (desc or "").lower()) if re.search(_STATED.get(stat, r"(?!)"), c)), "")
    said = re.search(r"\b(small|medium|big|massive)\b", clause)
    if not said or said.group(1) == (_size(row) or "").split(" ")[0]:
        return False
    return any(r.skill == row.skill and _size(r) == said.group(1)
               and any(LABEL_STATS.get(l, ("",))[0] == stat for x in (r, *r.also) for l in x.labels) for r in index.rows)


def _second(row: SkillRow, group: str) -> list[tuple[str, str, dict]]:
    """(stat, group, value) for the further stats of a skill, which keep the skill's own group.

    Left out until the engine can hold them: enmity outside Normal and Omega, stamina
    published with neither its formula nor a value at full HP, and skill supplemental,
    which has no domain.
    """
    out = []
    for other in row.also:
        if not any(v is not None for v in other.values):
            continue  # the source states no number
        for label in other.labels:
            if label not in LABEL_STATS:
                continue
            stat, fixed = LABEL_STATS[label]
            if stat == "skill_supplemental" or stat == "enmity" and group not in ("normal", "omega"):
                continue
            if stat == "stamina" and other.unit == "coef":
                out.append((stat, fixed or group, {"formula": "stamina", "coefficient": other.values[0]}))
            elif stat != "stamina" or other.at_hp == 100:
                out.append((stat, fixed or group, {"levels": other.levels, "values": other.values, "unit": other.unit}))
    return out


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


_SIZES = ("small", "medium", "big", "massive")


def _size(row: SkillRow) -> str | None:
    """The skill size a value row is for: its tier, else the size suffix of its icon."""
    tier = row.tier.strip().lower()
    if tier.split(" ")[0] in _SIZES:
        return tier
    suffix = re.search(r"_([1-4])(?:_\d)?\.png$", row.icons[0] if row.icons else "")
    return _SIZES[int(suffix.group(1)) - 1] if suffix else None


def named_row(index: SkillIndex, icon: str, skill_name: str, desc: str) -> tuple[SkillRow | None, str | None]:
    """The template row a skill's name leads to, or why that row can't be taken for this skill.

    A name alone doesn't identify a skill. The skill's own text has to agree with the
    template on what the skill is, its modifier family and its size.
    """
    fam, level = _family(skill_name)
    rows = [r for r in index.rows if r.skill.lower() == fam.lower() and r.unit != "coef"]
    if not rows:
        return None, None
    text = (desc or "").lower()
    low = (icon or "").lower()
    if re.search(rf"\bof {re.escape(fam.lower())}\b|\bsaving {re.escape(fam.lower())}\b", skill_name.lower()):
        return None, "name only resembles the template"
    if text.startswith("when main weapon"):
        return None, "main weapon effect, not the template's grid skill"
    if "turns passed" in text or re.search(r"based on (their |the )?number of", text):
        return None, "value depends on a count the template doesn't state"
    if re.search(r"\b(humans|erunes|draphs|harvins)\b", text) and not _UNNUMBERED.search(low):
        return None, "race restriction the template doesn't state"
    group = icon_group(low)
    words = {"omega": ("omega",), "ex": ("ex",), "odious": ("odious", "taboo"), "normal": ("normal",)}[group]
    # Only a table titled after an aura family says which skills it holds.
    rows = [r for r in rows if not re.search(r"normal|omega|taboo|odious|\bex\b", r.table.lower())
            or any(w in r.table.lower() for w in words)]
    if not rows:
        return None, "modifier family not published for this skill"
    stated = re.search(r"\b(small|medium|big|massive)\b", text)
    row = rows[0]
    if len(rows) > 1:
        sized = [r for r in rows if stated and (_size(r) or "").split(" ")[0] == stated.group(1)]
        if not sized or level > 1 and any(_size(r) == f"{stated.group(1)} ii" for r in sized):
            return None, "size or progression not settled by the text"
        row = sized[0]
    number = re.search(r"(\d[\d,]*(?:\.\d+)?)%? boost", text)
    if number and float(number.group(1).replace(",", "")) not in [v for v in row.values if v is not None]:
        return None, "text states another number"
    return row, None


def _classify(phrase: str) -> tuple[str, str] | None:
    """What a "N% boost to <phrase>" changes, as (stat, group)."""
    p = phrase.strip().lower()
    if "weapon skills" in p:
        return None  # Exalto, handled separately
    if re.search(r"(dmg|damage) cap", p):
        if "chain" in p or "healing" in p:
            return None
        if "skill" in p:
            return ("skill_damage_cap", "other")
        if "c.a." in p or "charge attack" in p:
            return ("ougi_damage_cap", "other")
        return ("damage_cap", "other")
    if "double attack rate" in p:
        return ("double_attack_rate", "other")
    if "triple attack rate" in p:
        return ("triple_attack_rate", "other")
    if "multiattack rate" in p:
        return ("double_attack_rate", "other")
    if "critical hit rate" in p:
        return ("critical_rate", "other")
    if "charge bar gain" in p:
        return ("charge_gain", "other")
    if re.search(r"\bc\.a\. dmg\b|charge attack (dmg|damage)", p):
        return ("ougi_damage", "other")
    if re.search(r"\bmax hp\b|\bhp\b", p) and "atk" not in p:
        return ("hp", "normal")
    if "def" in p.split() and "atk" not in p:
        return ("defense", "other")
    return None


def sentence_effects(name: str, desc: str) -> list[tuple[str, str, dict, str | None]]:
    """(stat, group, value, condition) read straight from a skill's wording, for the
    patterns that state their numbers. Arcarum-only clauses are skipped."""
    out = []
    text = (desc or "").replace("Multiplier:", " Multiplier: ")
    parts = [p for p in re.split(r"\s*/\s*|\n|(?<=\.)\s+", text) if p and "arcarum" not in p.lower()]
    for p in parts:
        low = p.lower()
        # "damage taken from Fire" names the foe, not the allies the boost is for
        allies = re.sub(rf"taken from (?:{'|'.join(_EL_WORD)})\b", "", low)
        el = next((e for e in _EL_WORD if re.search(rf"\b{e}\b", allies)), None)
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
        # every other "N% boost to X" phrase in the sentence
        for m in re.finditer(r"(\d+(?:\.\d+)?)% boost to (.+?)(?=,|;| and \d|\. |\.$|$)", low):
            if "multiplier" in m.group(2):
                continue
            kind = _classify(m.group(2))
            if kind:
                out.append((kind[0], kind[1], {"value": float(m.group(1)), "unit": "%"}, cond))
        m = re.search(r"(\d+(?:\.\d+)?)% bonus [a-z ]*?(dmg|damage) effect", low)
        if m and "c.a." not in low:
            out.append(("echo", "other", {"value": float(m.group(1)), "unit": "%"}, cond))
        m = re.search(r"amplify[a-z ]*?superior elemental (dmg|damage) by (\d+(?:\.\d+)?)%", low)
        if m:
            out.append(("damage_amp", "other", {"value": float(m.group(2)), "unit": "%"}, "advantage"))
        else:
            m = re.search(r"amplify (normal attack |charge attack |skill )?(?:damage|dmg)[a-z' ]* by (\d+(?:\.\d+)?)%", low)
            if m:
                stat = {"normal attack ": "normal_amp", "charge attack ": "ougi_amp", "skill ": "skill_amp"}.get(m.group(1) or "", "damage_amp")
                out.append((stat, "other", {"value": float(m.group(2)), "unit": "%"}, cond))
    gate = re.search(r"boost of (\d+)% or above", (desc or "").lower())
    if gate:
        tag = f"boost_at_least:{gate.group(1)}"
        out = [(st, g, v, ";".join(x for x in (c, tag) if x)) for st, g, v, c in out]
    fam, level = _family(name)
    if fam == "Voltage":
        m = re.search(r"many ([a-z]+?)s? (?:weapons )?are equipped", (desc or "").lower())
        wtype = _VOLTAGE_TYPES.get(m.group(1), m.group(1)) if m else None
        per = 8.0 if level >= 2 else 4.0
        if wtype:  # Excess Voltage shares the name and states no weapon type or number
            out.append(("atk_per_type", "ex", {"value": per, "cap": 80.0, "unit": "%"}, f"weapon_type:{wtype}"))
    # Vivification (Omega III): +2% EX ATK and +1% DMG cap (max 20%) per weapon in the grid
    # carrying that element's Omega family (gbf.wiki, Template:WpnSkillVivification)
    if fam == "Vivification":
        m = re.search(r"weapons with ([a-z]+'s) weapon skills", (desc or "").lower())
        if m:
            out.append(("atk_per_type", "ex", {"value": 2.0, "cap": 20.0, "unit": "%"}, f"family:{m.group(1)}"))
            out.append(("cap_per_type", "other", {"value": 1.0, "cap": 20.0, "unit": "%"}, f"family:{m.group(1)}"))
    # Wrath: +2% EX ATK, +1% HP, +1% multiattack per weapon of a type (up to 10); shares the
    # 80% ATK cap with Voltage (gbf.wiki, Template:WpnSkillWrath)
    if fam == "Wrath":
        m = re.search(r"many ([a-z]+?)s? (?:weapons )?are equipped", (desc or "").lower())
        wtype = _VOLTAGE_TYPES.get(m.group(1), m.group(1)) if m else None
        if wtype:
            for st, v, cap, grp in (("atk_per_type", 2.0, 80.0, "ex"), ("hp_per_type", 1.0, 10.0, "other"), ("da_per_type", 1.0, 10.0, "other"), ("ta_per_type", 1.0, 10.0, "other")):
                out.append((st, grp, {"value": v, "cap": cap, "unit": "%"}, f"weapon_type:{wtype}"))
    return out


def weapon_options(db, wiki) -> int:
    """Every selectable skill (rows whose type isn't "base") from the wiki's weapon_skills table."""
    known = {r[0] for r in db.execute("SELECT id FROM weapons")}
    n = 0
    for r in wiki.cargo("weapon_skills", ["weapon_id", "ix", "type", "upgrade", "icon", "name", "lvl", "text"], order_by="_ID"):
        wid, key = (r.get("weapon_id") or "").strip(), (r.get("type") or "").strip()
        if wid not in known or not key or key == "base" or not (r.get("name") or "").strip():
            continue
        insert_record(db, "weapon_skill_options",
                   (wid, int(r.get("ix") or 0), key, int(r.get("upgrade") or 0), int(r.get("lvl") or 0),
                    r["name"].strip(), (r.get("icon") or "").strip().replace(" ", "_"), clean(r.get("text"))), replace=True)
        n += 1
    return n


_SPECIALTY = {"sabre": "sabre", "sword": "sabre", "dagger": "dagger", "spear": "spear", "axe": "axe", "staff": "staff",
               "gun": "gun", "melee": "melee", "bow": "bow", "harp": "harp", "katana": "katana"}


def _specialty(desc: str | None) -> str | None:
    """'...staff-specialty allies' ATK' -> 'specialty:staff' (or several, joined by '|')."""
    found = [_SPECIALTY[w] for w in re.findall(r"([a-z]+)-(?:and |or )?(?:[a-z]+-)?specialty", (desc or "").lower()) if w in _SPECIALTY]
    found += [_SPECIALTY[w] for w in re.findall(r"([a-z]+)- and [a-z]+-specialty", (desc or "").lower()) if w in _SPECIALTY]
    found = sorted(set(found))
    return "specialty:" + "|".join(found) if found else None


def _negative(value: dict) -> bool:
    return any(v is not None and v < 0 for v in value.get("values", []))


def _with(cond: str | None, extra: str | None) -> str | None:
    return ";".join(x for x in (cond, extra) if x) or None


def _on_allies(desc: str, found: list) -> list:
    """Hold each effect to the one element of allies the wording names. A wording that
    also speaks of all allies only corrects an element it contradicts."""
    low = (desc or "").lower()
    named = set(re.findall(rf"\b({'|'.join(_ELEMENTS)})[ -](?:all(?:y|ies)|element(?!al| foe)|mc\b)", low))
    if len(named) != 1:
        return found
    tag = f"element:{named.pop()}"
    out = []
    for stat, group, value, cond in found:
        parts = cond.split(";") if cond else []
        if any(p.startswith("element:") for p in parts):
            parts = [tag if p.startswith("element:") else p for p in parts]
        elif stat != "aura_boost" and "all allies" not in low:
            parts.insert(0, tag)
        out.append((stat, group, value, ";".join(parts) or None))
    return out


def _read_skill(index: SkillIndex, icon: str, skill_name: str, desc: str):
    """(effects as (stat, group, value_json, condition), note) for one skill, or None."""
    read = _read_wording(index, icon, skill_name, desc)
    return read and (_on_allies(desc, read[0]), read[1])


def _read_wording(index: SkillIndex, icon: str, skill_name: str, desc: str):
    def usable(r):
        if r is None:
            return False
        if r.unit == "coef":
            return r.skill == "Stamina"
        return any(l in LABEL_STATS for l in r.labels)
    row = index.match(icon)
    named = not usable(row)
    if named:
        row, _ = named_row(index, icon or "", skill_name or "", desc or "")
    else:  # several templates share some icons: the one carrying the skill's own name is its own
        own_name = _family(skill_name or "")[0].lower()
        if row.skill.lower() != own_name:
            row = next((r for r in index.matches(icon) if r.skill.lower() == own_name and usable(r)), row)
    if usable(row):
        stats = [("stamina", None)] if row.unit == "coef" else [LABEL_STATS[l] for l in row.labels if l in LABEL_STATS]
        low = (icon or "").lower()
        generic = named or bool(_UNNUMBERED.search(low))
        limit = None
        if _UNNUMBERED.search(low):
            # The element comes from the text alone. Races and positions can't be tested, and the
            # false element restriction no longer keeps them out.
            el = re.search(rf"\b({'|'.join(_ELEMENTS)})[ -](?:all(?:y|ies)|element)", (desc or "").lower())
            cond = f"element:{el.group(1)}" if el else None
            limit = "unclear" if re.search(r"_(race|numbers)_", low) else None
        else:
            digit = re.search(r"_(\d)(?:_|\.)", low)
            cond = f"element:{ELEMENT_DIGIT[digit.group(1)]}" if digit and digit.group(1) in ELEMENT_DIGIT else None
        value = ({"formula": "stamina", "coefficient": row.values[0]} if row.unit == "coef"
                 else {"levels": row.levels, "values": row.values, "unit": row.unit})
        spec = _specialty(desc)
        own = stats[0][1] if stats[0][1] in ("omega", "ex", "odious") else icon_group(icon or "")
        read = [(stat, group or icon_group(icon or ""), value) for stat, group in stats]
        read += [x for x in _second(row, own) if x[0] not in {s for s, _ in stats}]
        # A penalty keeps its sign, and no aura boosts it.
        found = [(stat, group, number, _with(_with(_with(cond, spec), limit), "fixed" if _negative(number) else None))
                 for stat, group, number in read
                 if (not generic or _states(desc, stat)) and not (named and _other_size(index, row, stat, desc))]
        if found:
            return found, f"{row.skill} {row.tier}".strip()
    found = sentence_effects(skill_name or "", desc or "")
    spec = _specialty(desc)
    found = [(st, g, v, _with(c, spec)) for st, g, v, c in found]
    return (found, f"{skill_name} (from text)") if found else None


def option_effects(db, index: SkillIndex) -> int:
    n = 0
    for wid, ix, key, up, icon, name, desc in db.execute(
            "SELECT weapon_id, ix, key, upgrade, icon, name, description FROM weapon_skill_options").fetchall():
        read = _read_skill(index, icon, name, desc)
        if not read:
            continue
        effs, note = read
        for stat, group, value, cond in effs:
            db.execute(
                "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, certainty, note)"
                " VALUES ('weapon_option', ?, ?, ?, ?, ?, 'documented', ?)",
                (f"{wid}:{ix}:{key}:{up}", stat, group, json.dumps(value), cond, note))
        n += 1
    return n


def weapon_skill_effects(db, index: SkillIndex) -> tuple[int, int]:
    """Writes effects for every weapon skill we can read. Returns (matched, total)."""
    matched = total = 0
    for weapon_id, slot, unlock, icon, skill_name, desc in db.execute(
        "SELECT weapon_id, slot, unlock_level, icon, name, description FROM weapon_skills WHERE icon IS NOT NULL AND lower(icon) NOT LIKE '%blank%'"
    ).fetchall():
        total += 1
        read = _read_skill(index, icon, skill_name, desc)
        if not read:
            continue
        effs, note = read
        matched += 1
        for stat, group, value, cond in effs:
            db.execute(
                "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, certainty, note)"
                " VALUES ('weapon_skill', ?, ?, ?, ?, ?, 'documented', ?)",
                (f"{weapon_id}:{slot}:{unlock}", stat, group, json.dumps(value), cond, note))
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
        elements = [e for e in _ELEMENTS if re.search(rf"\b{e}\b", rest)]
        cond = "element:" + "|".join(elements) if elements and "all elemental" not in rest else None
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
            if re.search(r"\bnormal atk and (max )?hp$", rest):
                out.append(("hp", "normal", val, cond))
        elif "damage cap" in rest:
            out.append(("damage_cap", "other", val, cond))
        elif "charge attack damage" in rest:
            out.append(("ougi_damage", "other", val, cond))
        elif re.search(r"\bhp\b", rest):
            out.append(("hp", "normal", val, cond))
        elif "debuff resistance" in rest:
            out.append(("debuff_resistance", "other", val, cond))
    return out


def aura_effects(db, source_kind: str, source_id: str, role: str, text: str | None) -> int:
    """The effects read from one aura text, `role` being main or sub."""
    n = 0
    for stat, group, val, cond in _aura_effects(text):
        db.execute(
            "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, certainty, note)"
            " VALUES (?, ?, ?, ?, ?, ?, 'documented', ?)",
            (source_kind, source_id, stat, group, json.dumps({"value": val, "unit": "%"}), cond, role),
        )
        n += 1
    return n


def summon_aura_effects(db) -> int:
    n = 0
    for sid, aura, sub in db.execute("SELECT id, aura, sub_aura FROM summons").fetchall():
        for role, text in (("main", aura), ("sub", sub)):
            n += aura_effects(db, "summon_aura", f"{sid}:{role}", role, text)
    return n
