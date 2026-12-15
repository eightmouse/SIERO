"""What each character (and class skill) can do in a fight, as a short list of
abilities: dispel, cleanse, cover, DEF down, team ATK, charge bar for the team...

This is the layer that answers "who can deal with this boss's mechanics?". It is
built from the effects the readers already classified, plus a few things the skill
text says plainly that aren't effects yet (removing a foe's buffs, reviving,
multi-hit skill damage). Each ability records who it helps: the team, the caster
alone, or the foe (for debuffs).
"""

from __future__ import annotations

import json
import re

# effect stat -> ability
STAT_ABILITY = {
    "atk_up": "atk_buff", "da_up": "multiattack_buff", "ta_up": "multiattack_buff", "guaranteed_ta": "guaranteed_ta",
    "double_strike": "double_strike", "echo": "echo_buff", "damage_cap_up": "cap_buff", "crit_up": "crit_buff",
    "ougi_damage_up": "ca_buff", "ougi_cap_up": "ca_buff", "supplemental": "supplemental", "damage_amplify": "amplify",
    "charge_bar": "charge_bar", "charge_gain": "charge_gain", "hype": "charge_gain", "ougi_again": "ca_reactivation",
    "cooldown_cut": "cooldown", "cooldown_reset": "cooldown", "buff_extension": "buff_extension",
    "def_down": "def_down", "def_down_stack": "def_down", "atk_down": "atk_down", "atk_down_stack": "atk_down",
    "da_down": "multiattack_down", "ta_down": "multiattack_down", "debuff_res_down": "debuff_res_down", "delay": "delay",
    "heal": "heal", "refresh": "regen", "drain": "drain", "shield": "shield", "mitigation": "damage_cut", "def_up": "def_buff",
    "cleanse": "cleanse", "debuff_cut": "cleanse", "veil": "veil", "debuff_res_up": "debuff_res",
    "dispel_cancel": "dispel_guard", "substitute": "cover", "dodge_all": "dodge", "dodge_rate": "dodge",
    "undying": "undying", "armored": "armored",
}

# Debuffs counted toward "how many debuffs can this character put on a foe"
FOE_DEBUFF_STATS = {"def_down", "def_down_stack", "atk_down", "atk_down_stack", "da_down", "ta_down", "debuff_res_down", "delay"}
DEBUFF_WORDS = re.compile(r"(down|lowered|blind|poison|paraly|sleep|petrif|charm|burn|singed|glaciate|delay|gravity|slashed|stun|jammed|bounty|weaken)", re.I)

TEXT_ABILITIES = [
    ("dispel", re.compile(r"removes? (\d+|all) buffs?", re.I)),
    ("cleanse", re.compile(r"removes? (\d+|all) debuffs? from (all |an? )?(allies|ally|parties|party)", re.I)),
    ("revive", re.compile(r"\brevive|revival|resurrect", re.I)),
    ("taunt", re.compile(r"hostility|chance to be targeted", re.I)),
    ("multi_hit", re.compile(r"\b\d+-hit\b|\b\d+ times\b", re.I)),
    ("skill_damage", re.compile(r"\d+% [\w ]*damage to", re.I)),
]


def _scope(condition: str | None) -> str:
    t = (condition or "").replace("target:", "")
    return {"team": "team", "ally": "team", "foe": "foe"}.get(t, "self")


def build(db) -> int:
    """Fills character_abilities from effects and skill text. Returns rows written."""
    rows: dict[tuple, str] = {}

    def add(owner: str, kind: str, ability: str, scope: str, source: str, note: str):
        rows.setdefault((owner, kind, ability, scope), f"{source}: {note}"[:160])

    for kind, sql in (
        ("character", "SELECT source_id, stat, condition, note FROM effects WHERE source_kind IN ('character_skill', 'ougi', 'support_skill')"),
        ("class_skill", "SELECT source_id, stat, condition, note FROM effects WHERE source_kind = 'class_skill'"),
    ):
        for sid, stat, cond, note in db.execute(sql):
            # class skills are keyed by name (what teams list as the MC's skills)
            owner = sid.split(":")[0] if kind == "character" else (note or "").split(":")[0].strip().lower()
            scope = _scope(cond)
            ability = STAT_ABILITY.get(stat)
            if ability:
                add(owner, kind, ability, scope, sid, note or stat)
            elif stat == "status" and scope == "foe" and DEBUFF_WORDS.search(note or ""):
                add(owner, kind, "other_debuff", "foe", sid, note or "")

    # distinct debuffs a character can land, for "inflict N debuffs" omens
    debuffs: dict[str, set[str]] = {}
    for sid, stat, cond, note in db.execute(
            "SELECT source_id, stat, condition, note FROM effects WHERE source_kind IN ('character_skill', 'ougi', 'support_skill')"):
        if _scope(cond) == "foe" and (stat in FOE_DEBUFF_STATS or (stat == "status" and DEBUFF_WORDS.search(note or ""))):
            debuffs.setdefault(sid.split(":")[0], set()).add(re.sub(r"\s*\d+$", "", (note or stat).lower()))

    for cid, kind, ix, name, desc in db.execute("SELECT character_id, kind, ix, name, description FROM character_skills"):
        for ability, pat in TEXT_ABILITIES:
            if pat.search(desc or ""):
                scope = "foe" if ability in ("dispel", "multi_hit", "skill_damage") else ("team" if ability in ("revive", "cleanse") else "self")
                add(cid, "character", ability, scope, f"{cid}:{kind}:{ix}", name)

    for name, desc in db.execute("SELECT DISTINCT name, description FROM class_skills"):
        for ability, pat in TEXT_ABILITIES:
            if pat.search(desc or ""):
                scope = "foe" if ability in ("dispel", "multi_hit", "skill_damage") else ("team" if ability in ("revive", "cleanse") else "self")
                add((name or "").strip().lower(), "class_skill", ability, scope, name, name)

    db.execute("DELETE FROM character_abilities")
    db.executemany(
        "INSERT INTO character_abilities (owner, owner_kind, ability, scope, source) VALUES (?, ?, ?, ?, ?)",
        [(o, k, a, s, src) for (o, k, a, s), src in rows.items()])
    db.executemany(
        "INSERT INTO character_abilities (owner, owner_kind, ability, scope, source, strength) VALUES (?, 'character', 'debuffs', 'foe', ?, ?)",
        [(cid, ", ".join(sorted(d))[:160], len(d)) for cid, d in debuffs.items()])
    return len(rows) + len(debuffs)


# ---------------------------------------------------------------------------
# What a raid asks of a team, learned from the wiki's teams for it.
#
# A team covers an ability if any of its characters or MC skills has it (for
# self-only abilities, the character counts for itself only, so they don't count
# here: a raid "needs" what helps the team or hits the boss). An ability is a
# requirement of a raid when most of its working teams bring it AND they bring it
# clearly more often than teams do across all raids: that removes what every team
# has anyway (ATK buffs) and leaves what this boss calls for.

MIN_SHARE = 0.6   # at least this share of the raid's teams bring it
MIN_LIFT = 1.25   # and this many times more often than teams in general


def team_abilities(db, characters: list[str], mc_skills: list[str]) -> set[str]:
    """Abilities a team brings for the party or against the boss: "dispel/foe", "veil/team"..."""
    out: set[str] = set()
    for cid in characters:
        out |= {f"{a}/{s}" for a, s in db.execute(
            "SELECT ability, scope FROM character_abilities WHERE owner = ? AND owner_kind = 'character' AND scope != 'self'", (cid,))}
    for name in mc_skills:
        out |= {f"{a}/{s}" for a, s in db.execute(
            "SELECT ability, scope FROM character_abilities WHERE owner = ? AND owner_kind = 'class_skill' AND scope != 'self'", (name.strip().lower(),))}
    return out


def requirements(db) -> int:
    """Fills raid_requirements from the wiki teams. Returns rows written."""
    teams = []
    for raid, setup_tags, chars, skills, el in db.execute("SELECT raid_id, setup_tags, characters, mc_skills, element FROM reference_teams"):
        tags = set(json.loads(setup_tags or "[]"))
        kind = "speed" if "blue" in tags and "fa" not in tags else "steady"
        ids = [c["id"] for c in json.loads(chars or "[]") if c.get("id")]
        teams.append((raid, kind, team_abilities(db, ids, json.loads(skills or "[]")), el))
    # The baseline is teams of the same element in OTHER raids: what that element's
    # characters bring anyway, so only what this boss adds stands out.
    def baseline(raid: str, kind: str, el: str | None) -> dict[str, float]:
        pool = [ab for r, k, ab, e in teams if r != raid and k == kind and e == el] or [ab for r, k, ab, _ in teams if r != raid and k == kind]
        return {a: sum(a in ab for ab in pool) / max(1, len(pool)) for ab in pool for a in ab}
    rows = []
    for raid in sorted({r for r, *_ in teams}):
        for kind in ("speed", "steady"):
            mine = [(ab, e) for r, k, ab, e in teams if r == raid and k == kind]
            if len(mine) < 3:
                continue
            pool = [ab for ab, _ in mine]
            els = [e for _, e in mine if e]
            base = baseline(raid, kind, max(set(els), key=els.count) if els else None)
            for a in sorted({a for ab in pool for a in ab}):
                share = sum(a in ab for ab in pool) / len(pool)
                lift = share / max(base.get(a, 0.0), 0.05)
                if share >= MIN_SHARE and lift >= MIN_LIFT:
                    ability, scope = a.split("/")
                    rows.append((raid, kind, ability, scope, round(share, 3), round(lift, 2), len(pool)))
    db.execute("DELETE FROM raid_requirements")
    db.executemany("INSERT INTO raid_requirements VALUES (?, ?, ?, ?, ?, ?, ?)", rows)
    return len(rows)
