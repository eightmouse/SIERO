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
    "bonus dmg": ("echo", "other"),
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
    STATUS[f"{el} atk boosted"] = ("atk_up", "elemental")
    STATUS[f"{el} atk up"] = ("atk_up", "elemental")
    STATUS[f"{el} def lowered"] = ("def_down", "other")
STATUS.update({
    "triple strike": ("multistrike", "other"),
    "quadruple strike": ("multistrike", "other"),
    "double strike (can't be removed)": ("double_strike", "other"),
    "c.a. reactivation (1 time)": ("ougi_again", "other"),
    "dmg mitigation": ("mitigation", "survival"),
    "def boosted (stackable / can't be removed)": ("def_up", "survival"),
    "double attack rate lowered (stackable)": ("da_down", "other"),
    "triple attack rate lowered (stackable)": ("ta_down", "other"),
    "debuff resistance boosted": ("debuff_res_up", "survival"),
    "counters on dodge/dmg": ("counter", "survival"),
    "dmg taken amplified": ("damage_taken_up", "other"),
    "supplemental dmg (taken)": ("supplemental_taken", "other"),
})

# Header words in a status table -> (stat, group); the ATK column's group comes from its m= code.
TABLE_STATS = [
    (r"dmg cap|damage cap", ("damage_cap_up", "other")),
    (r"\bta\b|triple attack", ("ta_up", "other")),
    (r"\bda\b|double attack", ("da_up", "other")),
    (r"crit", ("crit_up", "other")),
    (r"bonus .*dmg|echo", ("echo", "other")),
    (r"def down|def lowered", ("def_down", "other")),
    (r"dodge", ("dodge_rate", "survival")),
    (r"\bdef\b", ("def_up", "survival")),
    (r"atk", ("atk_up", "normal")),
]


def status_tables(page: str) -> dict[str, list[tuple[str, str, float, str]]]:
    """Per-status value tables from a character page's notes:

        !Lvl||Status||{{atkmod|ATK Up|m=p}}||TA Up||DMG Cap Up
        !1  |{{Status|Heavenly Howl 1|icon}}  |35%  |15%  |3%

    Returns status name (lower-case, no level) -> [(stat, group, value, note)],
    using a middle level for levelled statuses so stacking buffs aren't overrated.
    """
    out: dict[str, list[tuple[str, str, float, str]]] = {}
    for table in re.findall(r"\{\|(.*?)\n\|\}", page, re.S):
        head = next((l for l in table.splitlines() if l.startswith("!") and "||" in l), None)
        if not head:
            continue
        cols = [c.strip() for c in head.lstrip("!").split("||")]
        if not any("status" in c.lower() for c in cols):
            continue
        rows = []
        for chunk in table.split("\n|-")[1:]:
            st = re.search(r"\{\{status\|([^|}]+?)(?:\s+(\d+))?\|[^}]*icon", chunk, re.I)
            if not st:
                continue
            cells = [c.strip() for l in chunk.splitlines() if l.startswith(("|", "!")) and not l.startswith("|-") for c in l.lstrip("|!").split("||")]
            rows.append((st.group(1).strip().lower(), int(st.group(2) or 0), cells))
        if not rows:
            continue
        name = rows[0][0]
        pick = sorted(rows, key=lambda r: r[1])[(len(rows) - 1) // 2] if len(rows) > 1 else rows[0]
        effects = []
        for i, col in enumerate(cols):
            low = col.lower()
            if "status" in low or low in {"lvl", "level", "stacks", ""}:
                continue
            kind = next((k for pat, k in TABLE_STATS if re.search(pat, low)), None)
            if not kind:
                continue
            stat, group = kind
            if stat == "atk_up":
                m = re.search(r"\|m=([a-z]+)", col)
                group = M_GROUPS.get(m.group(1), "unique") if m else "unique"
            cell = pick[2][i] if i < len(pick[2]) else ""
            val = _percent(cell)
            if val is not None:
                lvl = f" at lvl {pick[1]}" if pick[1] else ""
                effects.append((stat, group, val, f"{name}{lvl}"))
        if effects:
            out.setdefault(name, []).extend(effects)
    return out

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
    # Collapse finished templates first, so their own pipes and words don't count.
    prev = None
    while prev != before:
        prev, before = before, re.sub(r"\{\{[^{}]*\}\}", " ~ ", before)
    s = re.split(r"<br\s*/?>|\.\s|\n|\|des\d*\s*=", before)[-1].lower()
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
    # Unique statuses without a value: use the page's own table for that status.
    # A status raised by several skills is still one buff: count its table once per
    # character, on the passive if it has one (that's usually where it lives).
    tables = status_tables(page)
    used: set[str] = set()
    order = sorted(skills, key=lambda s: 0 if s["kind"] == "support" else 1)
    for s in order:
        expanded = []
        for e in s["effects"]:
            key = re.sub(r"\s+\d+$", "", e["name"].lower())
            if e["stat"] == "status" and e["value"] is None and key in tables:
                if key in used:
                    continue
                used.add(key)
                for stat, group, val, note in tables[key]:
                    expanded.append(dict(e, stat=stat, group=group, value=val, turns=-1.0 if s["kind"] == "support" else e["turns"],
                                         name=f"{e['name']} ({note})", estimated=True))
            else:
                expanded.append(e)
        s["effects"] = expanded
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
                    " VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    (kind, src, e["stat"], e["group"], json.dumps(value), f"target:{e['target']}",
                     int(e["turns"]) if e["turns"] and e["turns"] > 0 else None,
                     "estimated" if e.get("estimated") else "documented", e["name"]))
                counts["effects"] += 1
                counts["modelled"] += e["stat"] != "status"
    return counts
