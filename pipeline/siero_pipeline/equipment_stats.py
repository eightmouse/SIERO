"""ATK and HP of SSR weapons and summons at each uncap, from the saved catalog rows.

Uncap 0 is the value at level 1; 3 to 6 are the maximum at that many stars, 6 being the transcended
maximum. A blank or zero source value stays NULL. Nothing is estimated.

These are the rows of the `equipment_stats` table (schema 9).
"""

from __future__ import annotations

import sqlite3

from .build_util import integer

# The source columns atk1..atk5 and hp1..hp5, by the uncap each one belongs to.
_COLUMNS = ((0, 1), (3, 2), (4, 3), (5, 4), (6, 5))
_TOPS = (3, 4, 5, 6)


def uncaps(max_uncap: int | None) -> tuple[int, ...]:
    """The uncaps an SSR item with this highest uncap has a row for."""
    return (0, *range(3, max_uncap + 1)) if max_uncap in _TOPS else ()


def stat_rows(kind: str, item_id: str, row: dict, max_uncap: int | None) -> list[tuple]:
    """(kind, id, uncap, atk, hp) rows of one SSR item."""
    wanted = uncaps(max_uncap)
    return [(kind, item_id, uncap, integer(row.get(f"atk{n}")) or None, integer(row.get(f"hp{n}")) or None)
            for uncap, n in _COLUMNS if uncap in wanted]


def write(db: sqlite3.Connection, sources: dict[str, list[dict]]) -> None:
    """Rows for every SSR item of the pack, from the catalog rows it was built from."""
    for kind, rows in sources.items():
        by_id: dict[str, dict] = {}
        for row in rows:
            by_id.setdefault((row.get("id") or "").strip(), row)  # the first, as the item itself was
        for item, top in db.execute(f"SELECT id, max_uncap FROM {kind}s WHERE rarity = 'SSR' ORDER BY id").fetchall():
            db.executemany("INSERT INTO equipment_stats VALUES (?,?,?,?,?)", stat_rows(kind, item, by_id[item], top))


def violations(db: sqlite3.Connection) -> list[str]:
    """One line for each way `equipment_stats` breaks its agreed shape."""
    rows: dict[tuple[str, str], dict[int, tuple]] = {}
    for kind, item, uncap, atk, hp in db.execute("SELECT kind, id, uncap, atk, hp FROM equipment_stats"):
        rows.setdefault((kind, item), {})[uncap] = (atk, hp)
    found = []
    for kind in ("weapon", "summon"):
        for item, top, atk_max, hp_max in db.execute(
                f"SELECT id, max_uncap, atk_max, hp_max FROM {kind}s WHERE rarity = 'SSR' ORDER BY id"):
            have = rows.pop((kind, item), {})
            if not uncaps(top) or set(have) != set(uncaps(top)):
                found.append(f"{kind} {item}: rows for uncaps {sorted(have)}, highest uncap {top}")
                continue
            if have[top] != (atk_max, hp_max):
                found.append(f"{kind} {item}: the highest uncap differs from atk_max and hp_max")
            if any((atk is None) != (hp is None) for atk, hp in have.values()):
                found.append(f"{kind} {item}: only one of ATK and HP is blank")
            for column, name in enumerate(("ATK", "HP")):
                known = [have[u][column] for u in sorted(have) if have[u][column] is not None]
                if known != sorted(known):
                    found.append(f"{kind} {item}: {name} decreases")
    found += [f"{kind} {item}: rows for an item that is not an SSR {kind}" for kind, item in sorted(rows)]
    return found
