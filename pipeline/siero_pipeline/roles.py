"""What job a character does, read from their kit, the way players sort them:

- support: buffs the team (and how broadly), healer: keeps it alive, defender:
  takes the hits, debuffer: weakens the boss;
- damage dealers, split by where the damage comes from: normal attacks (own DA/TA,
  guaranteed triple attacks, echoes), charge attacks (big multiplier, C.A. boosts,
  reactivation, own charge bar) or skills (several damage skills, many hits, resets).
  A kit can lean several ways; the profile keeps all three.
- back row: passives that keep working when the character is a sub ally.

Scores are sums of what the kit does, weighted by how much each thing matters for
that job; they rank characters within a role, they are not percentages.
"""

from __future__ import annotations

import json
import re

# effect stat (and who it reaches) -> (role, weight)
TEAM = {
    "atk_up": 1.2, "da_up": 1.0, "ta_up": 1.2, "guaranteed_ta": 1.5, "echo": 1.2, "damage_cap_up": 1.0, "crit_up": .7,
    "ougi_damage_up": .8, "ougi_cap_up": .6, "charge_bar": 1.0, "charge_gain": .8, "hype": .6, "supplemental": .8,
    "damage_amplify": 1.0, "cooldown_cut": .6, "buff_extension": .5, "def_up": .6, "mitigation": .8, "shield": .6,
    "veil": 1.0, "debuff_res_up": .8, "dispel_cancel": 1.0, "double_strike": 1.2,
}
HEAL = {"heal": 1.0, "refresh": 1.0, "drain": .5, "cleanse": 1.0, "debuff_cut": .6}
DEFEND = {"substitute": 1.5, "dodge_all": .8, "dodge_rate": .6, "undying": .8, "armored": .6, "mitigation": .5, "def_up": .5, "shield": .4}
DEBUFF = {"def_down": 1.0, "def_down_stack": 1.0, "atk_down": .8, "atk_down_stack": .8, "da_down": .6, "ta_down": .6,
          "debuff_res_down": .6, "delay": 1.0}
NA_SELF = {"guaranteed_ta": 1.5, "ta_up": 1.0, "da_up": .8, "double_strike": 1.5, "echo": 1.0, "crit_up": .5, "supplemental": .6,
           "damage_amplify": .6, "atk_up": .5}
CA_SELF = {"ougi_damage_up": 1.2, "ougi_cap_up": 1.0, "ougi_again": 2.0, "charge_bar": .8, "charge_gain": .8, "hype": .6}

BACKLINE = re.compile(r"sub ally|backline|back row|even when .{0,40}(sub|back)|when in the sub", re.I)
DMG_SKILL = re.compile(r"(\d+)(?:%|% ?-? ?\d*%)?\s*[\w ]{0,20}damage to (a|all) foes?", re.I)
HITS = re.compile(r"(\d+)-hit|(\d+) times", re.I)


def _target(cond: str | None) -> str:
    return (cond or "").replace("target:", "") or "self"


def profile(db, cid: str) -> dict:
    """Role scores for one character, with the reasons behind each."""
    s = {k: 0.0 for k in ("support", "healer", "defender", "debuffer", "dps_na", "dps_ca", "dps_skill")}
    why: dict[str, list[str]] = {k: [] for k in s}
    back: list[str] = []

    def add(role: str, w: float, note: str):
        s[role] += w
        if note and note not in why[role]:
            why[role].append(note)

    for src, stat, cond, val, note in db.execute(
            "SELECT source_id, stat, condition, value_json, note FROM effects WHERE source_kind IN ('character_skill', 'ougi', 'support_skill') AND source_id LIKE ?",
            (f"{cid}:%",)):
        t = _target(cond)
        name = (note or stat)[:50]
        if stat == "ougi_multiplier":
            m = json.loads(val or "{}").get("value") or 0
            if m >= 1000:
                add("dps_ca", 1.5, f"{m:.0f}% charge attack")
            elif m >= 600:
                add("dps_ca", .7, f"{m:.0f}% charge attack")
            continue
        if t in ("team", "ally"):
            if stat in TEAM:
                add("support", TEAM[stat], name)
            if stat in HEAL:
                add("healer", HEAL[stat], name)
        elif t == "foe":
            if stat in DEBUFF:
                add("debuffer", DEBUFF[stat], name)
        else:
            if stat in DEFEND:
                add("defender", DEFEND[stat], name)
            if stat in NA_SELF:
                add("dps_na", NA_SELF[stat], name)
            if stat in CA_SELF:
                add("dps_ca", CA_SELF[stat], name)
            if stat in HEAL and stat != "drain":
                add("healer", .3 * HEAL[stat], name)

    # skill damage and multi-hits, and passives that work from the back row
    for kind, ix, name, desc in db.execute("SELECT kind, ix, name, description FROM character_skills WHERE character_id = ?", (cid,)):
        d = desc or ""
        if kind == "skill":
            dm = DMG_SKILL.search(d)
            if dm:
                hits = max([int(a or b) for a, b in HITS.findall(d)] or [1])
                add("dps_skill", 1.0 + min(hits, 10) * .15, f"{name} ({hits}-hit)" if hits > 1 else name)
            if re.search(r"end cooldown for|cooldown.*reset|reactivat", d, re.I):
                add("dps_skill", .3, f"{name}: resets")
            if re.search(r"hostility|chance to be targeted", d, re.I):
                add("defender", .8, f"{name}: draws attacks")
            if re.search(r"\brevive|revival", d, re.I):
                add("healer", 1.2, f"{name}: revive")
            if re.search(r"removes? (\d+|all) buffs?", d, re.I):
                add("debuffer", .5, f"{name}: dispel")
        if kind == "support":
            if BACKLINE.search(d):
                back.append(name)
            if re.search(r"(guaranteed|boost to) (triple|double) attack|multiattack", d, re.I):
                add("dps_na", .8, f"{name} (passive)")
            if re.search(r"charge bar|charge attack", d, re.I):
                add("dps_ca", .4, f"{name} (passive)")
            if re.search(r"skill (dmg|damage)", d, re.I):
                add("dps_skill", .4, f"{name} (passive)")
    return {"scores": {k: round(v, 2) for k, v in s.items()}, "why": why, "backline": back}


# Fitted to the wiki's role lines (best balance of agreeing and finding): see
# pipeline/tools/check_roles.py. The attacker bar is kept higher than the fit, which
# would call nearly everyone an attacker.
ROLE_MIN = {"support": 0.6, "healer": 1.0, "defender": 1.5, "debuffer": 1.0}
DPS_MIN = 2.0


def roles_of(p: dict) -> tuple[list[str], dict[str, float]]:
    """Roles a profile earns, and the damage-style mix (shares of the three styles)."""
    sc = p["scores"]
    roles = [r for r, m in ROLE_MIN.items() if sc[r] >= m]
    dps = {k: sc[k] for k in ("dps_na", "dps_ca", "dps_skill")}
    total = sum(dps.values())
    if total >= DPS_MIN:
        roles.insert(0, "attacker")
    mix = {k[4:]: round(v / total, 2) for k, v in dps.items()} if total else {}
    return roles, mix


def write(db) -> int:
    """Fills character_roles for every SSR and SR character."""
    db.execute("DELETE FROM character_roles")
    n = 0
    for (cid,) in db.execute("SELECT id FROM characters WHERE rarity IN ('SSR', 'SR')").fetchall():
        p = profile(db, cid)
        roles, mix = roles_of(p)
        db.execute("INSERT INTO character_roles VALUES (?, ?, ?, ?, ?, ?)",
                   (cid, json.dumps(roles), json.dumps(mix), json.dumps(p["scores"]), json.dumps(p["why"]), json.dumps(p["backline"])))
        n += 1
    return n
