"""Checks that a pack holds none of the 25 effects withdrawn as unsupported by their weapon skill's text.

    python -B -m pipeline.tools.check_removed_records <pack>

Each was once read from another skill's table. A count of effects would not notice one coming
back, so they are listed by record. Exit code 1 if any is present or its skill is missing.
"""
import sqlite3
import sys
from pathlib import Path

# (weapon ids, skill slot, unlock levels, stat, why the table does not apply)
REMOVED = (
    (range(1040121300, 1040121801, 100), 1, (0,), "triple_attack_rate", "main weapon skill that grants a guaranteed triple attack"),
    (range(1040424400, 1040424901, 100), 1, (0,), "triple_attack_rate", "main weapon skill that grants a guaranteed triple attack"),
    ((1040406900, *range(1040407100, 1040407501, 100)), 2, (100, 150), "hp", "Saving Grace cuts cooldowns; Grace raises HP"),
    ((1040416600,), 2, (120,), "skill_damage_cap", "depends on a number of buffs"),
)


def main():
    db = sqlite3.connect(Path(sys.argv[1]).resolve().as_uri() + "?mode=ro", uri=True)
    records = [(str(i), slot, level, stat, why) for ids, slot, levels, stat, why in REMOVED for i in ids for level in levels]
    assert len(records) == 25
    failed = 0
    for i, slot, level, stat, why in records:
        source = f"{i}:{slot}:{level}"
        if not db.execute("SELECT 1 FROM weapon_skills WHERE weapon_id=? AND slot=? AND unlock_level=?", (i, slot, level)).fetchone():
            print(source, "has no such skill")
        elif db.execute("SELECT 1 FROM effects WHERE source_kind='weapon_skill' AND source_id=? AND stat=?", (source, stat)).fetchone():
            print(source, stat, "is back:", why)
        else:
            continue
        failed += 1
    print(f"{len(records) - failed} of {len(records)} withdrawn effects are absent.")
    sys.exit(failed > 0)


if __name__ == "__main__":
    main()
