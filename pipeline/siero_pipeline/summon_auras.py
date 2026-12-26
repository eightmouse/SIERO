"""Summon auras at each uncap of SSR summons, from the saved catalog rows (table `summon_auras`).

A row only where the text is saved: no row means unknown, never "no aura". An aura is never carried
from one uncap to another. The source columns stop at 5 stars; nothing is saved for transcendence.
Effects read from a row are in `effects` as `summon_aura_uncap`, source id `{id}:{role}:{uncap}`.
"""

from __future__ import annotations

import sqlite3

from .build_util import clean
from .effects import aura_effects
from .equipment_stats import uncaps

# The source columns aura1..aura4 and subaura1..subaura4, by the uncap each one belongs to.
_COLUMNS = ((0, 1), (3, 2), (4, 3), (5, 4))
_FIELDS = {"main": ("aura", "aura"), "sub": ("subaura", "sub_aura")}  # source column, column of `summons`
SOURCE_KIND = "summon_aura_uncap"


def write(db: sqlite3.Connection, rows: list[dict]) -> int:
    """Text rows and their effects for every SSR summon of the pack; the number of text rows."""
    by_id: dict[str, dict] = {}
    for row in rows:
        by_id.setdefault((row.get("id") or "").strip(), row)  # the first, as the summon itself was
    count = 0
    for item, top in db.execute("SELECT id, max_uncap FROM summons WHERE rarity = 'SSR' ORDER BY id").fetchall():
        for uncap, n in _COLUMNS:
            if uncap not in uncaps(top):
                continue
            for role, (field, _) in _FIELDS.items():
                if text := clean(by_id[item].get(f"{field}{n}")):
                    db.execute("INSERT INTO summon_auras (id, uncap, role, text) VALUES (?,?,?,?)", (item, uncap, role, text))
                    aura_effects(db, SOURCE_KIND, f"{item}:{role}:{uncap}", role, text)
                    count += 1
    return count


def violations(db: sqlite3.Connection) -> list[str]:
    """One line for each row or effect that breaks the agreed shape."""
    summons = {item: (rarity, top, {"main": main, "sub": sub}) for item, rarity, top, main, sub
               in db.execute("SELECT id, rarity, max_uncap, aura, sub_aura FROM summons")}
    found, sources = [], set()
    for item, uncap, role, text in db.execute("SELECT id, uncap, role, text FROM summon_auras ORDER BY id, uncap, role"):
        at = f"summon {item} {role} aura at uncap {uncap}"
        sources.add(f"{item}:{role}:{uncap}")
        rarity, top, at_top = summons.get(item, (None, None, None))
        if rarity != "SSR" or role not in _FIELDS or uncap not in dict(_COLUMNS) or uncap not in uncaps(top):
            found.append(f"{at}: not an uncap of an SSR summon that has saved auras")
        elif not text:
            found.append(f"{at}: empty")
        elif uncap == top and text != at_top[role]:
            found.append(f"{at}: differs from summons.{_FIELDS[role][1]}")
    for source, in db.execute("SELECT DISTINCT source_id FROM effects WHERE source_kind = ? ORDER BY source_id", (SOURCE_KIND,)):
        if source not in sources:
            found.append(f"{source}: effects without their text row")
    return found
