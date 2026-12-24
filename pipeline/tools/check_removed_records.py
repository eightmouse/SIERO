"""Checks a pack before it is handed over: none of the 25 withdrawn effects, no runtime-only marker.

    python -B -m pipeline.tools.check_removed_records <pack>

The build refuses the same effects (`siero_pipeline/guards.py`). A count of effects would not
notice one coming back, so they are listed by record. Exit code 1 if any is present or the skill
of a withdrawn record is missing.
"""
import sqlite3
import sys
from pathlib import Path

from ..siero_pipeline.guards import WITHDRAWN, violations


def main():
    db = sqlite3.connect(Path(sys.argv[1]).resolve().as_uri() + "?mode=ro", uri=True)
    assert len(WITHDRAWN) == 25
    problems = violations(db)
    missing = [source for source, _ in WITHDRAWN if not db.execute(
        "SELECT 1 FROM weapon_skills WHERE weapon_id||':'||slot||':'||unlock_level=?", (source,)).fetchone()]
    for line in problems + [f"{source} has no such skill" for source in missing]:
        print(line)
    present = sum(1 for source, stat in WITHDRAWN if db.execute(
        "SELECT 1 FROM effects WHERE source_kind='weapon_skill' AND source_id=? AND stat=?", (source, stat)).fetchone())
    print(f"{len(WITHDRAWN) - present} of {len(WITHDRAWN)} withdrawn effects are absent.")
    sys.exit(bool(problems or missing))


if __name__ == "__main__":
    main()
