"""What each character actually does, read from their wiki page.

Character pages write every effect as a status template, for example

    All allies gain {{status|ATK Up|a=20%|t=3T|m=n}}.
    Inflict {{status|DEF Down|a=25%|t=180s}}.

The template gives the status, its strength (a=), duration (t=) and which
damage bucket it lands in (m=); the words before it say who it affects. Every
status becomes one effect row. Statuses the engine doesn't model yet are still
stored (stat "status"), so the interface can show them and coverage can grow.
"""

from __future__ import annotations

import json
import re

from .build_util import clean

# m= codes on ATK boosts -> modifier group
M_GROUPS = {"n": "normal", "u": "unique", "us": "unique", "ass": "assassin", "s": "special", "p": "perpetuity", "e": "elemental"}

# status name (lower-case, without trailing level numbers) -> (stat, default group)
STATUS: dict[str, tuple[str, str]] = {
    "atk up": ("atk_up", "normal"),
    "atk up (stackable)": ("atk_up", "unique"),
    "atk boosted (stackable)": ("atk_up", "unique"),
    "atk boosted (stackable / can't be removed)": ("atk_up", "unique"),
    "atk boosted (1 time)": ("atk_up", "assassin"),
    "atk sharply boosted": ("atk_up", "assassin"),
    "atk sharply boosted (can't be extended)": ("atk_up", "assassin"),
    "elemental atk up": ("atk_up", "elemental"),
    "da up": ("da_up", "other"),
    "double attack rate boosted (stackable)": ("da_up", "other"),
    "triple attack rate boosted (stackable)": ("ta_up", "other"),
    "dodge rate boosted (stackable)": ("dodge_rate", "survival"),
    "critical hit rate boosted (stackable)": ("crit_up", "other"),
    "dmg cap boosted (stackable)": ("damage_cap_up", "other"),
    "ta up": ("ta_up", "other"),
    "guaranteed ta": ("guaranteed_ta", "other"),
    "double strike": ("double_strike", "other"),
    "critical hit rate boosted": ("crit_up", "other"),
    "critical up": ("crit_up", "other"),
    "dmg cap boosted": ("damage_cap_up", "other"),
    "dmg amplified": ("damage_amplify", "other"),
    "supplemental dmg": ("supplemental", "other"),
    "c.a. dmg boosted (1 time)": ("ougi_damage_up", "other"),
    "c.a. dmg cap boosted (1 time)": ("ougi_cap_up", "other"),
    "charge bar": ("charge_bar", "other"),
    "charge boost": ("charge_gain", "other"),
    "instant charge": ("charge_bar", "other"),
    "hype": ("hype", "other"),
    "def down": ("def_down", "other"),
    "def lowered (stackable)": ("def_down_stack", "other"),
    "atk down": ("atk_down", "other"),
    "atk lowered (stackable)": ("atk_down_stack", "other"),
    "da down": ("da_down", "other"),
    "ta down": ("ta_down", "other"),
    "delay": ("delay", "other"),
    "debuff resistance lowered": ("debuff_res_down", "other"),
    "debuff resistance lowered (stackable)": ("debuff_res_down", "other"),
    "shield": ("shield", "survival"),
    "veil": ("veil", "survival"),
    "dispel cancel": ("dispel_cancel", "survival"),
    "substitute": ("substitute", "survival"),
    "substituted (all-ally)": ("substitute", "survival"),
    "dodge all": ("dodge_all", "survival"),
    "dodge rate boosted": ("dodge_rate", "survival"),
    "mirror image": ("mirror_image", "survival"),
    "def up": ("def_up", "survival"),
    "def boosted (stackable)": ("def_up", "survival"),
    "armored": ("armored", "survival"),
    "refresh": ("refresh", "survival"),
    "revitalize": ("refresh", "survival"),
    "drain": ("drain", "survival"),
    "undying (can't be removed)": ("undying", "survival"),
}
for el in ("fire", "water", "earth", "wind", "light", "dark"):
    STATUS[f"bonus {el} dmg"] = ("echo", "other")

DEBUFF_HINTS = ("down", "lowered", "delay", "blind", "poison", "paraly", "sleep", "petrif", "charm")

_STATUS = re.compile(r"\{\{status\|([^|}]+)((?:\|[^{}]*)?)\}\}", re.I)


def _param(args: str, key: str) -> str | None:
    m = re.search(rf"\|{key}\s*=\s*([^|}}]+)", args)
    return m.group(1).strip() if m else None


def _percent(v: str | None) -> float | None:
    if not v:
        return None
    m = re.search(r"-?\d+(?:\.\d+)?", v.replace(",", ""))
    return float(m.group(0)) if m else None


def _turns(v: str | None) -> float | None:
    if not v:
        return None
    v = v.strip().lower()
    if v in {"i", "inf", "indefinite"}:
        return -1.0
    m = re.match(r"(\d+(?:\.\d+)?)\s*([ts]?)", v)
    if not m:
        return None
    n = float(m.group(1))
    return round(n / 60.0, 2) if m.group(2) == "s" else n  # seconds -> rough turns


def _target(before: str, name: str) -> str:
    """Who an effect hits, from the words leading up to it in its sentence."""
    s = re.split(r"<br\s*/?>|\.\s|\n|\|des\d*\s*=|\|", before)[-1].lower()
    if "inflict" in s or "foe" in s or "enem" in s:
        return "foe"
    if "all allies" in s or "allies" in s or "party" in s:
        return "team"
    if "an ally" in s or "the ally" in s or "target" in s:
        return "ally"
    if "gain" in s or "grant" in s:
        return "self"
    return "foe" if any(h in name.lower() for h in DEBUFF_HINTS) else "self"


def statuses(text: str) -> list[dict]:
    """Every status template in a stretch of wikitext, with target and numbers."""
    out = []
    for m in _STATUS.finditer(text or ""):
        raw = m.group(1).strip()
        args = m.group(2) or ""
        key = re.sub(r"\s+\d+$", "", raw.lower())  # "Dodge All 1" -> "dodge all"
        stat, group = STATUS.get(key, ("status", "other"))
        mcode = _param(args, "m")
        if stat == "atk_up" and mcode:
            group = M_GROUPS.get(mcode.lower(), group)
        out.append({
            "name": raw, "stat": stat, "group": group,
            "value": _percent(_param(args, "a")), "rate": _percent(_param(args, "p")),
            "turns": _turns(_param(args, "t")), "target": _target(text[:m.start()], raw),
        })
    return out


def _field(page: str, name: str) -> str | None:
    m = re.search(rf"^\|{name}\s*=(.*?)(?=^\|[a-z0-9_]+\s*=|^\}}\}}|\Z)", page, re.M | re.S)
    return m.group(1).strip() if m else None


def _cooldown(cd: str | None) -> float | None:
    """Best cooldown from {{InfoCd|cooldown=6|cooldown1=5|...}}."""
    if not cd:
        return None
    vals = [float(v) for k, v in re.findall(r"\|(cooldown\d*)\s*=\s*(\d+(?:\.\d+)?)", cd)]
    if vals:
        return min(vals)
    m = re.search(r"\d+", cd)
    return float(m.group(0)) if m else None


def _ougi_multiplier(desc: str | None) -> float | None:
    m = re.search(r"\{\{tt\|(\d+(?:\.\d+)?)%", desc or "")
    return float(m.group(1)) if m else None


def parse_page(page: str) -> dict:
    """Skills, charge attack and support skills of one character page."""
    skills = []
    for n in range(1, 6):
        name = _field(page, f"a{n}_name")
        if not name:
            continue
        desc = _field(page, f"a{n}_effdesc") or ""
        skills.append({"kind": "skill", "ix": n, "name": clean(name), "cooldown": _cooldown(_field(page, f"a{n}_cd")),
                       "effects": statuses(desc)})
    # the strongest charge attack is the last one listed (5★/6★ upgrades come later)
    ougi = None
    for key in ("ougi4", "ougi3", "ougi2", "ougi"):
        d = _field(page, f"{key}_desc")
        if d:
            ougi = {"kind": "ougi", "ix": 1, "name": clean(_field(page, f"{key}_name")), "cooldown": None,
                    "multiplier": _ougi_multiplier(d), "effects": statuses(d)}
            break
    if ougi:
        skills.append(ougi)
    for i, key in enumerate(("sa", "sa2", "sa3"), 1):
        d = _field(page, f"{key}_desc")
        if d:
            skills.append({"kind": "support", "ix": i, "name": clean(_field(page, f"{key}_name")), "cooldown": None,
                           "text": clean(d), "effects": statuses(d)})
    return {"id": (_field(page, "id") or "").strip(), "skills": skills}


def write(db, wiki) -> dict[str, int]:
    rows = wiki.cargo("characters", ["_pageName=page", "id", "rarity"])
    pages = sorted({r["page"] for r in rows if (r.get("rarity") or "").upper() in {"SSR", "SR"} and r.get("page")})
    texts = wiki.wikitext(pages)
    known = {r[0] for r in db.execute("SELECT id FROM characters")}
    counts = {"characters": 0, "effects": 0, "modelled": 0}
    for page in pages:
        text = texts.get(page)
        if not text:
            continue
        parsed = parse_page(text)
        cid = parsed["id"]
        if cid not in known:
            continue
        counts["characters"] += 1
        for s in parsed["skills"]:
            kind = {"skill": "character_skill", "ougi": "ougi", "support": "support_skill"}[s["kind"]]
            src = f"{cid}:{s['kind']}:{s['ix']}"
            if s.get("multiplier"):
                db.execute(
                    "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, certainty, note)"
                    " VALUES (?, ?, 'ougi_multiplier', 'other', ?, 'target:self', 'documented', ?)",
                    (kind, src, json.dumps({"value": s["multiplier"]}), s["name"]))
            for e in s["effects"]:
                value = {"value": e["value"], "rate": e["rate"], "turns": e["turns"], "cooldown": s["cooldown"]}
                db.execute(
                    "INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition, duration, certainty, note)"
                    " VALUES (?, ?, ?, ?, ?, ?, ?, 'documented', ?)",
                    (kind, src, e["stat"], e["group"], json.dumps(value), f"target:{e['target']}",
                     int(e["turns"]) if e["turns"] and e["turns"] > 0 else None, e["name"]))
                counts["effects"] += 1
                counts["modelled"] += e["stat"] != "status"
    return counts
