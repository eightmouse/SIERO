"""Pictures the source files under another number than the catalog item they show.

Display only. The catalog ID stays the item's identity; the picture number is never an item. Evidence: on the saved
elemental weapon list each row links the catalog item and states its name, maximum ATK and HP beside the other picture.
"""

from __future__ import annotations

import json

KEY = "art_aliases"
VERSION = 1

# catalog_id, picture_id, name in the pack
WEAPONS = (
    ("1040019500", "1040008000", "Cosmic Sword"),
    ("1040112400", "1040107300", "Cosmic Dagger"),
    ("1040213500", "1040206000", "Cosmic Lance"),
    ("1040311500", "1040304900", "Cosmic Scythe"),
    ("1040416400", "1040407600", "Cosmic Rod"),
    ("1040511800", "1040505100", "Cosmic Rifle"),
    ("1040612300", "1040605000", "Cosmic Gauntlet"),
    ("1040709500", "1040704300", "Cosmic Bow"),
    ("1040811500", "1040804400", "Cosmic Harp"),
    ("1040911800", "1040905000", "Cosmic Blade"),
)


def write(db, weapons=WEAPONS) -> None:
    """Records the aliases in the pack's metadata, after checking them against its catalog."""
    names = dict(db.execute("SELECT id, name FROM weapons"))
    for catalog_id, picture_id, name in weapons:
        if names.get(catalog_id) != name:
            raise ValueError(f"Art alias for {catalog_id} expects {name!r}, the catalog has {names.get(catalog_id)!r}")
        if picture_id in names:
            raise ValueError(f"Art alias picture {picture_id} is a catalog item of its own")
    db.execute("INSERT INTO meta VALUES (?, ?)", (KEY, json.dumps(
        {"version": VERSION, "weapons": {catalog_id: picture_id for catalog_id, picture_id, _ in weapons}}, sort_keys=True)))


def load(db) -> dict[str, dict[str, str]]:
    """Aliases by catalog table. Empty for packs built before they existed."""
    row = db.execute("SELECT value FROM meta WHERE key = ?", (KEY,)).fetchone()
    data = json.loads(row[0]) if row else {}
    return {"weapons": data.get("weapons", {})} if data.get("version") == VERSION else {}
