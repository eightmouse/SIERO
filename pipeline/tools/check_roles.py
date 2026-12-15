"""Our kit-read roles against the wiki's role lines."""
import sys, sqlite3, json, collections
from pathlib import Path
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from pipeline.siero_pipeline import roles as R
c = sqlite3.connect(str(ROOT / "pipeline" / "out" / "game.sqlite"))
sql = open(str(ROOT / "crates" / "siero-core" / "schema" / "game.sql"), encoding="utf-8").read()
c.executescript(sql[sql.index("CREATE TABLE IF NOT EXISTS character_roles"):])
print("profiles", R.write(c)); c.commit()
NORM = {"supporter": "support", "buffer": "support", "defensive support": "support"}
tp = collections.Counter(); fp = collections.Counter(); fn = collections.Counter(); n = 0
for cid, wroles in c.execute("select character_id, roles from character_strategy where roles != '[]'"):
    w = {NORM.get(r, r) for r in json.loads(wroles)} & {"attacker", "support", "healer", "defender", "debuffer"}
    row = c.execute("select roles from character_roles where character_id=?", (cid,)).fetchone()
    if not row or not w: continue
    ours = set(json.loads(row[0])); n += 1
    for r in {"attacker", "support", "healer", "defender", "debuffer"}:
        if r in ours and r in w: tp[r] += 1
        elif r in ours: fp[r] += 1
        elif r in w: fn[r] += 1
print(f"{n} characters with a wiki role line")
for r in ["attacker", "support", "healer", "defender", "debuffer"]:
    p = tp[r] / max(1, tp[r] + fp[r]); rc = tp[r] / max(1, tp[r] + fn[r])
    print(f"  {r:9} precision {p:.0%}  recall {rc:.0%}  (wiki says {tp[r]+fn[r]}, we say {tp[r]+fp[r]})")
