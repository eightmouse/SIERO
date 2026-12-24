"""Effects a pack must never hold. The build refuses to write a pack that holds one."""

from __future__ import annotations

import sqlite3

# Condition markers the engine derives from the text of a skill itself. `position:` is never
# written by the pack either.
RUNTIME_MARKERS = ("race", "recipients", "cost", "position")

# The 25 effects withdrawn as unsupported by their weapon skill's text. Each was once read from
# another skill's table. (weapon ids, skill slot, unlock levels, stat, why the table does not apply)
_WITHDRAWN = (
    (range(1040121300, 1040121801, 100), 1, (0,), "triple_attack_rate", "main weapon skill that grants a guaranteed triple attack"),
    (range(1040424400, 1040424901, 100), 1, (0,), "triple_attack_rate", "main weapon skill that grants a guaranteed triple attack"),
    ((1040406900, *range(1040407100, 1040407501, 100)), 2, (100, 150), "hp", "Saving Grace cuts cooldowns; Grace raises HP"),
    ((1040416600,), 2, (120,), "skill_damage_cap", "depends on a number of buffs"),
)
WITHDRAWN = {(f"{weapon}:{slot}:{level}", stat): why
             for weapons, slot, levels, stat, why in _WITHDRAWN for weapon in weapons for level in levels}

# A withdrawn record may return only as a reviewed correction: (source_id, stat) to the exact
# value_json that was reviewed, with the evidence for it in a comment. None so far.
REVIEWED: dict[tuple[str, str], str] = {}


def violations(db: sqlite3.Connection) -> list[str]:
    """One line for each effect that must not be in a pack."""
    found = []
    for kind, source, stat, value, condition in db.execute(
            "SELECT source_kind, source_id, stat, value_json, condition FROM effects ORDER BY source_kind, source_id, stat"):
        markers = [part.strip() for part in (condition or "").split(";")
                   if part.split(":")[0].strip().lower() in RUNTIME_MARKERS]
        if markers:
            found.append(f"{kind} {source} {stat}: runtime-only marker {'; '.join(markers)}")
        key = (source, stat)
        if kind == "weapon_skill" and key in WITHDRAWN and REVIEWED.get(key) != value:
            found.append(f"{source} {stat} is back: {WITHDRAWN[key]}")
    return found
