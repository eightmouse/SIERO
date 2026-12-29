"""Attach offline, reviewed endpoint and action evidence to one composition snapshot."""

import json
import sqlite3


def embed(db: sqlite3.Connection, facts: dict, review: dict) -> None:
    """Validate the complete review before writing. Never infer a level from stars alone."""
    if (not isinstance(review, dict) or review.get("version") != 1
            or not isinstance(review.get("levels"), list) or not isinstance(review.get("excluded"), list)):
        raise ValueError("Expected an inventory review v1 with levels and excluded lists")
    levels, excluded = {}, {}
    for row in review["levels"]:
        item, stars, level, atk, hp = (row[k] for k in ("id", "uncap", "level", "atk", "hp"))
        if (not isinstance(item, str) or not item or not row.get("source")
                or any(type(n) is not int or n <= 0 for n in (stars, level, atk, hp))
                or (stars, level) not in {(3, 100), (4, 150), (5, 200)} or (item, stars) in levels):
            raise ValueError(f"Invalid or duplicate summon endpoint {item} at {stars} stars")
        found = db.execute("""
            SELECT e.atk,e.hp FROM equipment_stats e JOIN summons s ON s.id=e.id
            WHERE e.kind='summon' AND e.id=? AND e.uncap=? AND s.rarity='SSR'
              AND (e.uncap<s.max_uncap OR (e.uncap=s.max_uncap AND e.atk=s.atk_max AND e.hp=s.hp_max))
        """, (item, stars)).fetchall()
        if found != [(atk, hp)]:
            raise ValueError(f"Summon stats changed for {item} at {stars} stars")
        levels[item, stars] = (item, stars, level, atk, hp)

    for row in review["excluded"]:
        actor, slot, name = row["id"], row["slot"], row["name"]
        key = f"{actor}:skill:{slot}"
        if (not isinstance(actor, str) or not actor or type(slot) is not int or slot <= 0
                or not row.get("source") or not row.get("reason") or key in excluded):
            raise ValueError(f"Invalid or duplicate exclusion {key}")
        matches = db.execute("""
            SELECT name,icon FROM character_skills WHERE character_id=? AND kind='skill' AND ix=?
        """, (actor, slot)).fetchall()
        skills = facts["actors"].get(actor, {}).get("skills", [])
        if (len(matches) != 1 or matches[0][0] != name or ("icon" in row and matches[0][1] != row["icon"])
                or [s["name"] for s in skills if s["source"] == key] != [name]):
            raise ValueError(f"Skill changed, ambiguous or absent from composition for {key}")
        excluded[key] = name

    data = {"built_at": facts["built_at"], "levels": sorted(levels.values()), "excluded": sorted(excluded.items())}
    db.execute("INSERT INTO meta VALUES ('inventory_review_v1',?)", (json.dumps(data, sort_keys=True),))
