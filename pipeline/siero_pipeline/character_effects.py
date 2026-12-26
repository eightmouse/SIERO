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
from pathlib import Path

from . import ability_variants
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
    "def lowered": ("def_down", "other"),
    "atk lowered": ("atk_down", "other"),
    "double attack rate lowered": ("da_down", "other"),
    "triple attack rate lowered": ("ta_down", "other"),
})

# ---------------------------------------------------------------------------
# The wiki's status list (Module:StatusList) describes every status in one line,
# e.g. "ATK is boosted based on number of Rubrum / Gains Bonus Earth DMG effect".
# Those words say WHICH stat a status moves; the character page says by HOW MUCH
# (a=). A status is only modelled when both are known: no made-up numbers.

# description clause -> stat (first match wins, checked per clause)
DETAIL_STATS = [
    (r"(maximum amount of dmg .* per hit|dmg cap) (is|are) boosted|boost to dmg cap", "damage_cap_up"),
    (r"c\.a\. dmg (and c\.a\. dmg cap )?(is|are) boosted|charge attack dmg is boosted|boost to c\.a\. specs|c\.a\. specs are boosted", "ougi_damage_up"),
    (r"bonus (fire |water |earth |wind |light |dark )?dmg", "echo"),
    (r"(dmg dealt|dmg|skill dmg dealt) is supplemented", "supplemental"),
    (r"(normal attack )?dmg (dealt )?is amplified|amplify normal attack dmg", "damage_amplify"),
    (r"deals? triple attacks", "guaranteed_ta"),
    (r"attacks twice each turn", "double_strike"),
    (r"triple attack rate is boosted", "ta_up"),
    (r"double attack rate is boosted", "da_up"),
    (r"multiattack rate is boosted", "da_up"),
    (r"critical hit rate|keen effect", "crit_up"),
    (r"charge bar is boosted", "charge_gain"),
    (r"^(fire |water |earth |wind |light |dark )?atk (is|are) (sharply |gradually )?boosted|^atk and (?!def).* are boosted|boost to atk|^based on lvl: atk", "atk_up"),
    (r"multiattack rate is lowered|double attack rate is lowered", "da_down"),
    (r"triple attack rate is lowered", "ta_down"),
    (r"^(fire |water |earth |wind |light |dark )?def (is|are) (sharply )?lowered|^atk and def are lowered|hit to def", "def_down"),
    (r"^atk (is|are) (sharply )?lowered", "atk_down"),
    (r"dmg taken is (boosted|amplified)", "damage_taken_up"),
    (r"dmg (taken )?is (cut|reduced|lowered)|taking \d+% less dmg|dmg taken is lowered", "mitigation"),
    (r"^def (is|are) (sharply )?boosted|boost to def|atk and def are boosted", "def_up"),
    (r"ineffective|dodge|mirror image", "dodge_all"),
    (r"withstand lethal|won't lower below", "undying"),
    (r"receives all attacks", "substitute"),
    (r"debuffs (will be|are) nullified|nullif(y|ies) debuffs", "debuff_res_up"),
]

# Stats the engine reads from uptime alone, so a status that names one of them is
# fully read even without a number.
NO_NUMBER_STATS = {"guaranteed_ta", "double_strike", "dodge_all", "undying", "substitute", "veil", "debuff_res_up"}

# Statuses whose whole description is something the damage and safety model has no
# part for: counters that other skills spend, item drops, foes' HP drain over time,
# accuracy, targeting. They are read and noted, not left as "unread".
NOT_DAMAGE = re.compile(
    r"^(consumed (by|upon)|skills are boosted (by consuming|based on number)|lvl rises|.*item drop|"
    r"hp is lowered on every turn|max hp is lowered|.*chance to miss|attacks are (slightly )?limited|"
    r"charge diamonds don't fill|can't use charge attack|targeted by|\d+% chance to be targeted|"
    r".*elemental dmg from foes turns into|.*changed to )", re.I)
SURVIVAL_STATS = {"def_up", "mitigation", "dodge_all", "undying", "substitute", "shield", "veil", "dodge_rate", "refresh", "drain"}

_STATUS_LIST: dict[str, str] = {}


def _detail(raw: str) -> str | None:
    low = raw.lower().strip()
    for key in (low, re.sub(r"\s+\d+$", "", low), re.sub(r"\s*\(.*\)$", "", low)):
        if key in _STATUS_LIST:
            return _STATUS_LIST[key]
    return None


def not_damage(raw: str) -> bool:
    """A status the model has no part for (see NOT_DAMAGE)."""
    d = _detail(raw)
    return bool(d) and all(NOT_DAMAGE.match(c.strip()) for c in re.split(r"\s*/\s*", re.sub(r"\s*\((max|can't|stackable|\d+ time)[^)]*\)\s*$", "", d, flags=re.I)) if c.strip())


def load_status_list(wiki) -> int:
    """Name -> one-line description, for every status the wiki knows."""
    text = next(iter(wiki.wikitext(["Module:StatusList"]).values()), "")
    _STATUS_LIST.clear()
    for name, body in re.findall(r"\[\s*'((?:[^'\\]|\\.)+)'\s*\]\s*=\s*\{(.*?)\n\s*\}", text, re.S):
        d = re.search(r"\bdetail\s*=\s*'((?:[^'\\]|\\.)*)'", body)
        if d and d.group(1):
            _STATUS_LIST[name.replace("\\'", "'").lower()] = d.group(1).replace("\\'", "'")
    return len(_STATUS_LIST)


# "<subjects> is/are (sharply) boosted/lowered": subject -> (stat if boosted, stat if lowered)
SUBJECTS = [
    (r"c\.a\. dmg cap", ("ougi_cap_up", None)),
    (r"c\.a\. dmg|charge attack dmg|c\.a\. specs", ("ougi_damage_up", None)),
    (r"dmg cap|maximum amount of dmg", ("damage_cap_up", None)),
    (r"triple attack rate", ("ta_up", "ta_down")),
    (r"double attack rate|multiattack rate", ("da_up", "da_down")),
    (r"critical hit rate", ("crit_up", None)),
    (r"charge bar gain", ("charge_gain", None)),
    (r"^(fire |water |earth |wind |light |dark )?atk$", ("atk_up", "atk_down")),
    (r"^(fire |water |earth |wind |light |dark )?def$", ("def_up", "def_down")),
]


def _subject_stats(clause: str) -> list[str] | None:
    m = re.match(r"^(.*?) (?:is|are) (?:sharply |greatly |slightly |massively |gradually )?(boosted|lowered)\b", clause)
    if not m:
        return None
    out = []
    for subj in re.split(r",\s*(?:and\s+)?|\s+and\s+", m.group(1)):
        subj = subj.strip()
        for pat, (up, down) in SUBJECTS:
            if re.search(pat, subj):
                st = up if m.group(2) == "boosted" else down
                if st:
                    out.append(st)
                break
    return out


def detail_stats(detail: str) -> list[str]:
    """Stats a status description says it moves, in order, without duplicates."""
    out: list[str] = []
    for clause in re.split(r"\s*/\s*|\s*\(", detail.lower()):
        clause = re.sub(r"^(when at lvl \d+: |based on lvl: |gains? effects in order based on lvl: )", "", clause.strip())
        clause = re.sub(r"^.*?\b(?:allies|foes|ally|foe)'s?\s+", "", clause)  # "all wind allies' def ..." -> "def ..."
        subj = _subject_stats(clause)
        if subj:
            out += [st for st in subj if st not in out]
            continue
        for pat, stat in DETAIL_STATS:
            if re.search(pat, clause):
                if stat not in out:
                    out.append(stat)
                break
    return out


def _described(raw: str) -> list[str]:
    """Stats for a status name, from the wiki's status list."""
    low = raw.lower().strip()
    for key in (low, re.sub(r"\s+\d+$", "", low), re.sub(r"\s*\(.*\)$", "", low)):
        if key in _STATUS_LIST:
            return detail_stats(_STATUS_LIST[key])
    return []


def _compound(a: str) -> list[tuple[str, float]]:
    """'10% ATK Up / 10% Skill accuracy' -> [(atk_up, 10)] (parts we can't place are dropped)."""
    out = []
    for part in re.split(r"\s*/\s*", a):
        m = re.match(r"\s*(-?\d+(?:\.\d+)?)%?\s+(.+)", part)
        if not m:
            continue
        label = m.group(2).lower()
        stat = STATUS.get(label, (None,))[0] or next(iter(detail_stats(label.replace(" up", " is boosted").replace(" down", " is lowered"))), None)
        if stat:
            out.append((stat, float(m.group(1))))
    return out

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
    if "all allies" in s or "allies" in s or "party" in s or "parties" in s:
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
        a = _param(args, "a")
        # n=N: the status is spent after N attacks, whatever its duration says
        uses = _param(args, "n")
        turns = _turns(_param(args, "t"))
        if uses and uses.strip().isdigit():
            turns = float(uses.strip())
        base = {"name": raw, "rate": _percent(_param(args, "p")), "turns": turns,
                "target": _target(text[:m.start()], raw)}
        if stat == "status" and a and "/" in a:
            # several numbers in one status: place each one by its own label
            parts = _compound(a)
            if parts:
                for st, v in parts:
                    g = M_GROUPS.get((mcode or "").lower(), "unique") if st == "atk_up" else ("survival" if st in SURVIVAL_STATS else "other")
                    out.append(dict(base, stat=st, group=g, value=v))
                continue
        if stat == "status" and _percent(a) is not None:
            if mcode and mcode.lower() in M_GROUPS:
                # an m= code only ever marks an ATK modifier group
                stat, group = "atk_up", M_GROUPS[mcode.lower()]
            else:
                # one number: only place it if the description names exactly one damage stat
                kinds = _described(raw)
                damage = [k for k in kinds if k not in SURVIVAL_STATS]
                if len(damage) == 1 or (not damage and len(kinds) == 1):
                    stat = (damage or kinds)[0]
                    group = "unique" if stat == "atk_up" else ("survival" if stat in SURVIVAL_STATS else "other")
        elif stat == "atk_up" and mcode:
            group = M_GROUPS.get(mcode.lower(), group)
        if stat == "status" and _percent(a) is None:
            kinds = _described(raw)
            if len(kinds) == 1 and kinds[0] in NO_NUMBER_STATS:
                stat = kinds[0]
                group = "survival" if stat in SURVIVAL_STATS else "other"
            elif not_damage(raw):
                stat, group = "noted", "other"
        # The status list's entry for a plain "Skill DMG Cap Boosted" describes another status of
        # that name, one that deals bonus damage. A cap is never bonus damage.
        if stat == "echo" and re.search(r"\bcap\b", key):
            stat, group = "status", "other"
        out.append(dict(base, stat=stat, group=group, value=_percent(a)))
    return out


# Things a skill can do in plain words, with no status template to read a number from.
PROSE_ACTION = re.compile(
    r"\b(\d+-turn (cut|extension)|cut to .*(cooldown|duration)|extend|random buff|end cooldown|"
    r"activate[sd]? |remove \d+|removes? all|dispel|restore|heal|reset|switch|mode\b|"
    r"lower .*(charge|diamond)|boost to .*(specs|dmg)|summon cooldown)", re.I)
# Skill notes, not effects ("Can't recast.", "Ends on recast.")
NOTE_ONLY = re.compile(r"recast", re.I)


def _whose(text: str) -> str:
    t = text.lower()
    if re.search(r"\ball\b.*allies|allies'", t):
        return "team"
    if re.search(r"\ban ally|ally's|target", t):
        return "ally"
    return "self"


SKILL_REF = re.compile(r"\{\{CharacterSkill2?\|([^|}]+)\|(\d+)[^}]*\}\}", re.I)


def skill_refs(raw: str) -> list[tuple[str, int]]:
    """Skills a sentence names: {{CharacterSkill2|Aglovale and Tor|1}} -> ("aglovale and tor", 1)."""
    return [(n.strip().lower(), int(i)) for n, i in SKILL_REF.findall(raw or "")]


def classify_targeted(text: str, refs: list[tuple[str, int]]) -> dict | None:
    """Plain-words effects aimed at named skills: "End cooldown for <skill>",
    "Activate <skill>" (an extra cast, which works like ending its cooldown) and
    "N-turn cut to <skill>'s cooldown". The engine applies them to those skills only."""
    if not refs:
        return None
    t = text.lower()
    only = [f"skill:{i}" for _, i in refs]
    if re.match(r"^(chance|slight)", t):
        return None  # chance-based: no rate to calculate with
    m = re.match(r"^(\d+)-turn cut to .*'s? (skill standby and )?cooldowns?", t)
    if m:
        return {"stat": "cooldown_cut", "group": "other", "value": float(m.group(1)), "target": "self", "only": only}
    if re.match(r"^(end cooldown for|activate)\b", t):
        return {"stat": "cooldown_reset", "group": "other", "value": None, "target": "self", "only": only}
    return None


def classify_prose(text: str) -> dict | None:
    """Plain-words effects the engine can calculate from the skill's own numbers."""
    t = text.lower()
    m = re.search(r"(\d+)-turn cut to (.*?)debuff durations", t)
    if m:
        return {"stat": "debuff_cut", "group": "survival", "value": float(m.group(1)), "target": _whose(m.group(2))}
    m = re.search(r"(\d+)-turn cut to (.*?)skill cooldowns?", t)
    if m:
        return {"stat": "cooldown_cut", "group": "other", "value": float(m.group(1)), "target": _whose(m.group(2))}
    if re.search(r"end cooldown for (the )?(caster's|own|all of [a-z]+'s|all own|[a-z' ]*'s)? ?other skills|end (all )?skill cooldowns", t):
        return {"stat": "cooldown_reset", "group": "other", "value": None, "target": "self"}
    m = re.search(r"(\d+)-turn extension to (.*?)buffs?|extend (.*?)buff durations? by (\d+) turns?", t)
    if m:
        n = m.group(1) or m.group(4)
        return {"stat": "buff_extension", "group": "other", "value": float(n), "target": _whose(m.group(2) or m.group(3) or "")}
    if re.search(r"remove (\d+|all) debuffs?|removes? all debuffs|cure", t) and "foe" not in t:
        return {"stat": "cleanse", "group": "survival", "value": None, "target": _whose(t)}
    if re.search(r"\b(restore|heal)", t) and "foe" not in t:
        return {"stat": "heal", "group": "survival", "value": None, "target": _whose(t)}
    return None


def prose_effects(desc: str) -> list[dict]:
    """Sentences that act without a status template: calculated where the skill's
    own words give the numbers, otherwise kept as unread so a character is never
    called 'fully read' when they aren't."""
    out = []
    flat = re.sub(r"<ref[^>]*>.*?</ref>|<ref[^>]*/>", " ", desc or "", flags=re.S)
    flat = re.sub(r"\|des\d+=.*|\|level\d+=.*", "", flat)  # level-up notes repeat the skill
    for sentence in re.split(r"<br\s*/?>|\n|(?<=\.)\s+", flat):
        if "{{status" in sentence.lower() or NOTE_ONLY.search(sentence) or not PROSE_ACTION.search(sentence):
            continue
        text = (clean(sentence) or "").strip(" .()")
        if not text or re.match(r"^(when|if|upon|after|during)\b[^:]*:?$", text, re.I):
            continue
        base = {"name": f"(text) {text[:90]}", "rate": None, "turns": None}
        refs = skill_refs(sentence)
        known = classify_targeted(text, refs) or (None if refs else classify_prose(text))
        if known and refs:
            known = dict(known, refs=refs)
        out.append(dict(base, **known) if known else dict(base, stat="status", group="other", value=None, target="self"))
    return out


MODE_SPLIT = re.compile(r"(?:''')?\s*When in ([A-Z][^:<\n]{1,40}?) mode:\s*(?:''')?", re.I)


def effects_by_mode(desc: str) -> list[dict]:
    """Every effect in a skill text, tagged with the mode it belongs to (if any).
    Characters with modes (Elea's Chivalrous Blade / Inspiring Justice) only have
    one mode's effects at a time, so each mode's lines are kept apart."""
    parts = MODE_SPLIT.split(desc or "")
    out = statuses(parts[0]) + prose_effects(parts[0])
    for mode, text in zip(parts[1::2], parts[2::2]):
        for e in statuses(text) + prose_effects(text):
            out.append(dict(e, mode=mode.strip()))
    return out


# What follows these headings in a support skill doesn't hold for a character who started in front:
# it works from the back row, or once they have moved up from it.
BACK_ROW = re.compile(r"'''\s*When (Sub[ -]Ally|Switching to Main)\b[^']*'''", re.I)


def support_effects(desc: str) -> list[dict]:
    """The effects of a support skill, with those tied to the back row marked."""
    desc = desc or ""
    # Cut only where the kind changes: a level-up note repeats the heading, and cutting there
    # would separate the note's text from the marker that drops it.
    cuts: list[tuple[int, str]] = []
    for m in BACK_ROW.finditer(desc):
        when = "sub_ally" if m[1].lower().startswith("sub") else "switched_in"
        if not cuts or cuts[-1][1] != when:
            cuts.append((m.start(), when))
    out = effects_by_mode(desc[:cuts[0][0]] if cuts else desc)
    # A status given up front that only a back-row section spends does nothing in front either.
    for e in out if cuts else []:
        stem = re.sub(r"\s+\d+$", "", e["name"])
        for (start, when), end in zip(cuts, [c[0] for c in cuts[1:]] + [len(desc)]):
            if re.search(r"(?i)consum\w+ \d+ \{\{status\|" + re.escape(stem) + r"\b", desc[start:end]):
                e["back_row"] = when
    for (start, when), end in zip(cuts, [c[0] for c in cuts[1:]] + [len(desc)]):
        out += [dict(e, back_row=when) for e in effects_by_mode(desc[start:end])]
    return out


def recast_once(desc: str) -> bool:
    """A skill usable once per fight (at its best level)."""
    d = (desc or "").lower()
    return bool(re.search(r"can't (be )?recast", d)) and "can now be recast" not in d


def _field(page: str, name: str) -> str | None:
    m = re.search(rf"^\|{name}\s*=(.*?)(?=^\|[a-z0-9_]+\s*=|^\}}\}}|\Z)", page, re.M | re.S)
    return m.group(1).strip() if m else None


def _cooldown(cd: str | None) -> float | None:
    """Best cooldown from {{InfoCd|cooldown=6|cooldown1=5|...}}. When the text separates a
    start-of-battle wait from the cooldown "upon use", the latter is the real one."""
    if not cd:
        return None
    m = re.search(r"cooldown\s*=\s*(\d+(?:\.\d+)?)\s*\}\}[^/]*?upon use", cd, re.S)
    if m:
        return float(m.group(1))
    vals = [float(v) for k, v in re.findall(r"\|(cooldown\d*)\s*=\s*(\d+(?:\.\d+)?)", cd)]
    if vals:
        return min(vals)
    m = re.search(r"\d+", cd)
    return float(m.group(0)) if m else None


def _ougi_cap(desc: str | None) -> float | None:
    """'(Damage cap: ~2,900,000)' in the charge attack's own damage sentence. A later clause's
    cap belongs to a bonus or extra hit, not to the charge attack."""
    for line in re.split(r"<br\s*/?>|\n", desc or ""):
        if re.search(r"(?i)(damage|dmg)(\}\})? to ", line):
            sentence = re.split(r"\.(?=\s|<|$)", line)[0]
            m = re.search(r"Damage cap:\s*~?\s*(?:\{\{tt\|)?([\d,]+)", sentence)
            return float(m.group(1).replace(",", "")) if m else None
    return None


def _ougi_multiplier(desc: str | None) -> float | None:
    m = re.search(r"\{\{tt\|(\d+(?:\.\d+)?)%", desc or "")
    return float(m.group(1)) if m else None


CONDITIONS = Path(__file__).with_name("ougi_conditions.json")


def _ougi_forms(page: str, last: str) -> list[dict]:
    """The charge attack's numbers: the usual ones as target:self, and those that need a mode, a
    day, a transcendence stage or another style with that need as a second condition part."""
    def numbers(key: str, suffix: str = "", multiplier: float | None = None, note: str = "") -> dict:
        d = _field(page, f"{key}_desc") or ""
        name = clean(_field(page, f"{key}_name"))
        return {"multiplier": multiplier or _ougi_multiplier(d), "cap": _ougi_cap(d),
                "condition": "target:self" + (f";{suffix}" if suffix else ""), "name": f"{name}: {note}" if note else name}

    cid = (_field(page, "id") or "").strip()
    style = (_field(page, "style_id") or "").strip()
    if style not in ("", "1"):
        return [numbers(last, f"style:{style}")]
    for item in json.loads(CONDITIONS.read_text(encoding="utf-8")):
        if item["character_id"] != cid:
            continue
        if item["label"] not in (_field(page, f"{item['conditional']}_label") or ""):
            raise ValueError(f"charge attack condition no longer on the page: {cid} {item['label']}")
        out = [numbers(item["plain"], multiplier=item.get("plain_multiplier"))] if item["plain"] else []
        return out + [numbers(item["conditional"], item["requires"], item.get("conditional_multiplier"),
                              item.get("conditional_note", ""))]
    stage = re.search(r"After Stage (\d) Transcendence", _field(page, f"{last}_label") or "")
    if stage:
        plain = [k for k in ("ougi", "ougi2", "ougi3", "ougi4") if _field(page, f"{k}_desc")
                 and "Transcendence" not in (_field(page, f"{k}_label") or "")]
        return [numbers(plain[-1]), numbers(last, f"transcendence:{stage[1]}")]
    return [numbers(last)]


def parse_page(page: str) -> dict:
    """Skills, charge attack and support skills of one character page."""
    skills = []
    for n in range(1, 6):
        name = _field(page, f"a{n}_name")
        if not name:
            continue
        desc = _field(page, f"a{n}_effdesc") or ""
        skills.append({"kind": "skill", "ix": n, "name": clean(name), "cooldown": _cooldown(_field(page, f"a{n}_cd")),
                       "once": recast_once(desc), "effects": effects_by_mode(desc)})
    # the strongest charge attack is the last one listed (5★/6★ upgrades come later)
    ougi = None
    for key in ("ougi4", "ougi3", "ougi2", "ougi"):
        d = _field(page, f"{key}_desc")
        if d:
            ougi = {"kind": "ougi", "ix": 1, "name": clean(_field(page, f"{key}_name")), "cooldown": None,
                    "forms": _ougi_forms(page, key), "effects": effects_by_mode(d)}
            break
    if ougi:
        skills.append(ougi)
    for i, key in enumerate(("sa", "sa2", "sa3"), 1):
        d = _field(page, f"{key}_desc")
        if d:
            skills.append({"kind": "support", "ix": i, "name": clean(_field(page, f"{key}_name")), "cooldown": None,
                           "text": clean(d), "effects": support_effects(d)})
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
        # A skill page often lists alternate forms of the same skill (Arvess Prelude /
        # Arvess Fugue); the same effect in one skill is one buff, not several.
        seen, unique = set(), []
        for e in expanded:
            k = (e["name"].lower(), e["stat"], e["value"], e["target"], e.get("mode"), e.get("back_row"))
            if k not in seen:
                seen.add(k)
                unique.append(e)
        s["effects"] = unique
    # Skill-targeted effects only count when they name this character's own skills.
    own = re.sub(r"\s*\(.*\)$", "", (_field(page, "name") or "").strip().lower())
    for s in skills:
        for e in s["effects"]:
            refs = e.pop("refs", None)
            if refs and any(re.sub(r"\s*\(.*\)$", "", n) != own for n, _ in refs):
                e.update(stat="status", group="other", value=None)
                e.pop("only", None)
    return {"id": (_field(page, "id") or "").strip(), "skills": skills}


# Statuses a skill's text names only as what a foe must already have. The readers take any named
# status as applied, so each of these was read on its page and is left out by hand.
NAMED_NOT_APPLIED = {
    ("3040241000:skill:1", "foxflame"),    # "(Remove 1 buff from a foe with Foxflame.)"
    ("3040241000:support:1", "foxflame"),  # "... at end of turn when a foe has Foxflame"
}


def write(db, wiki) -> dict[str, int]:
    load_status_list(wiki)
    texts = ability_variants.character_pages(wiki)
    pages = sorted(texts)
    forms = ability_variants.styles(texts)
    known = {r[0] for r in db.execute("SELECT id FROM characters")}
    counts = {"characters": 0, "effects": 0, "modelled": 0}
    parsed_all = []
    for page in pages:
        text = texts.get(page)
        if text:
            parsed_all.append(parse_page(text))
    # Charge attack caps: stated on many pages; for the rest, estimated from how the stated
    # ones scale with the multiplier (the median cap per 1% of multiplier).
    ratios = sorted(f["cap"] / f["multiplier"] for p in parsed_all for s in p["skills"]
                    for f in s.get("forms", []) if f["cap"] and f["multiplier"])
    cap_per_pct = ratios[len(ratios) // 2] if ratios else None
    for page in pages:
        text = texts.get(page)
        if not text:
            continue
        parsed = parse_page(text)
        cid = parsed["id"]
        if cid not in known:
            continue
        counts["characters"] += 1
        # A character with two styles: `effects` holds the default style only, so that two styles
        # never add up. Every style is also kept under its own key, which nothing evaluates yet.
        number = ability_variants.style_id(text)
        styled = len(forms.get(cid, {})) > 1
        default = not styled or number == 1

        def add(kind, src, stat, group, value, condition, duration, certainty, note):
            if default:
                db.execute("INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json,"
                           " condition, duration, certainty, note) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                           (kind, src, stat, group, value, condition, duration, certainty, note))
            if styled:
                _, track, ix = src.split(":")
                db.execute("INSERT INTO character_form_effects (character_id, style_id, kind, ix, stat, modifier_group,"
                           " value_json, condition, duration, certainty, note) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                           (cid, number, track, int(ix), stat, group, value, condition, duration, certainty, note))

        for s in parsed["skills"]:
            kind = {"skill": "character_skill", "ougi": "ougi", "support": "support_skill"}[s["kind"]]
            src = f"{cid}:{s['kind']}:{s['ix']}"
            for f in s.get("forms", []):
                if not f["multiplier"]:
                    continue
                add(kind, src, "ougi_multiplier", "other", json.dumps({"value": f["multiplier"]}), f["condition"],
                    None, "documented", f["name"])
                cap, certainty = f["cap"], "documented"
                if not cap and cap_per_pct:
                    cap, certainty = round(f["multiplier"] * cap_per_pct, -4), "estimated"
                if cap:
                    add(kind, src, "ougi_cap", "other", json.dumps({"value": cap}), f["condition"], None,
                        certainty, f["name"])
            for e in s["effects"]:
                if (src, e["name"].lower()) in NAMED_NOT_APPLIED:
                    continue
                value = {"value": e["value"], "rate": e["rate"], "turns": e["turns"], "cooldown": s["cooldown"]}
                if s.get("once"):
                    value["once"] = True
                if e.get("mode"):
                    value["mode"] = e["mode"]
                if e.get("only"):
                    value["only"] = e["only"]
                stat, group = e["stat"], e["group"]
                if e.get("back_row") and stat not in ("status", "noted"):
                    # No reader knows about the back row yet: keep what it would do, count it as unread.
                    value.update({"while": e["back_row"], "as": stat, "as_group": group})
                    stat, group = "status", "other"
                add(kind, src, stat, group, json.dumps(value), f"target:{e['target']}",
                    int(e["turns"]) if e["turns"] and e["turns"] > 0 else None,
                    "estimated" if e.get("estimated") else "documented", e["name"])
                if not default:
                    continue
                counts["effects"] += 1
                counts["modelled"] += stat not in ("status", "noted")
                counts["noted"] = counts.get("noted", 0) + (stat == "noted")
    return counts
