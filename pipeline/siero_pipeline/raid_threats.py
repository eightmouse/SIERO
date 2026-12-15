"""What each raid's bosses do to the party, read from their special attacks and
triggers, as a small threat profile:

- debuff:  debuffs inflicted on the party (incapacitating ones count fully,
           soft ones like DEF Down at 0.3: wiki teams bring debuff answers
           mostly against the hard ones)
- dispel:  buffs stripped from the party ("removes all buffs" counts 3)
- burst:   heavy multi-hit or party-wide attacks
- wipe:    scripted fixed-damage nukes (e.g. 9,999,999 damage to all allies)

The engine uses it to value utility: a debuff cleanse is worth a lot against a
boss that keeps inflicting debuffs and little against one that doesn't. Raw
counts are kept, so the weighting can be tuned without rebuilding.
"""

from __future__ import annotations

import json
import re

INCAPACITATING = ("petrif", "paraly", "charm", "sleep", "skill seal", "stun", "silence", "zombie", "fear", "comatose", "coldcage", "jammed")
_STATUS = re.compile(r"\{\{status\|([^|}]+)", re.I)
# names that sit in "inflict" sentences but aren't debuffs on the party
NOT_DEBUFF = re.compile(r"boosted|\bup\b|refresh|^c\.a\.|charge cut|cut to|hostility|shield|veil|regen|revitali", re.I)
_HARMFUL = re.compile(r"lowered|can't|cannot|reduced|damage|lose|limited|miss|taken|sealed|petrif|paraly|charm|sleep|death|ko|unable|decrease", re.I)


def is_party_debuff(name: str) -> bool:
    """A status the boss puts on the party that hurts it (checked against the wiki's status list)."""
    from .character_effects import _STATUS_LIST
    n = name.strip()
    if NOT_DEBUFF.search(n):
        return False
    low = n.lower()
    detail = next((_STATUS_LIST[k] for k in (low, re.sub(r"\s+\d+$", "", low), re.sub(r"\s*\(.*\)$", "", low)) if k in _STATUS_LIST), None)
    if detail is None or _HARMFUL.search(detail):
        return True
    return not re.search(r"(is|are) (sharply |greatly )?boosted|restor|immun|\bgains?\b", detail, re.I)


def _sentences(raw: str) -> list[str]:
    raw = re.sub(r"<ref[^>]*>.*?</ref>|<ref[^>]*/>", " ", raw or "", flags=re.S)
    return [s for s in re.split(r"\n+|<br\s*/?>|(?<=\.)\s+", raw) if s.strip()]


def profile(raw_texts: list[str]) -> dict:
    debuff = dispel = burst = 0.0
    wipe = False
    seen_debuffs: list[str] = []
    for raw in raw_texts:
        for s in _sentences(raw):
            low = s.lower()
            if "immune to" in low or "immunity" in low:
                continue
            # debuffs on the party: "Inflicts X", "inflict X on all allies" (not the boss buffing itself)
            if "inflict" in low and "self-inflict" not in low:
                party_wide = "all allies" in low or "all party" in low
                for name in _STATUS.findall(s):
                    if not is_party_debuff(name):
                        continue
                    n = name.strip().lower()
                    # players counter the debuffs that stop them (petrify, paralyze, charm,
                    # skill seal...); soft ones like DEF Down barely change who they bring
                    w = 2.0 if any(k in n for k in INCAPACITATING) else 0.3
                    debuff += w * (1.5 if party_wide else 1.0)
                    seen_debuffs.append(name.strip())
            m = re.search(r"remov\w*\s+(all|\d+)\s+buffs?", low)
            if m and "foe" not in low and "enem" not in low:
                dispel += 3.0 if m.group(1) == "all" else float(m.group(1))
            hits = re.search(r"(\d+)[- ]hits?", low)
            if hits and int(hits.group(1)) >= 5:
                burst += 1.0
            elif re.search(r"damage to all allies", low) and re.search(r"\d{3,}%|large|massive|huge", low):
                burst += 1.0
            if re.search(r"\b9,?999,?999\b|\b999,?999\b", low) or ("static" in low and "all allies" in low):
                wipe = True
    return {"debuff": round(debuff, 1), "dispel": round(dispel, 1), "burst": round(burst, 1), "wipe": wipe,
            "debuffs": sorted(set(seen_debuffs))[:20]}


def write(db, raw_by_raid: dict[str, list[str]]) -> int:
    for rid, texts in raw_by_raid.items():
        p = profile(texts)
        db.execute("INSERT INTO raid_threats VALUES (?,?,?,?,?,?)",
                   (rid, p["debuff"], p["dispel"], p["burst"], int(p["wipe"]), json.dumps(p["debuffs"])))
    return len(raw_by_raid)
