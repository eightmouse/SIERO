"""Write the runtime values of the twelve Omega and Optimus summons from the approved evidence.

    python -m pipeline.tools.summon_stages EVIDENCE.json crates/siero-core/data/summon_stages.json [--check]

The evidence is pinned by digest and stays where it is. The output holds what the engine uses and
nothing the evidence leaves open: no 1 or 2 star aura, no transcendence, no sub aura, and no claim
about which level a star ends at. --check compares instead of writing.
"""
import argparse
import hashlib
import json
import re
from pathlib import Path

EVIDENCE = "66036023ff46b54d1d5e0115be0e77ea512753b2963f4dd0f90728ea2ad2422e"
STARS = {"omega": {0: 50, 3: 100, 4: 120, 5: 140}, "optimus": {0: 80, 3: 120, 4: 140, 5: 150}}
FAMILIES = {
    "fire": ("Ironflame's", "Fire's, Hellfire's, and Inferno's"),
    "water": ("Oceansoul's", "Water's, Tsunami's, and Hoarfrost's"),
    "earth": ("Lifetree's", "Earth's, Mountain's, and Terra's"),
    "wind": ("Stormwyrm's", "Wind's, Whirlwind's, and Ventosus's"),
    "light": ("Knightcode's", "Light's, Thunder's, and Zion's"),
    "dark": ("Mistfall's", "Dark's, Hatred's, and Oblivion's"),
}
# Transcended levels need a stage that SIERO doesn't support.
LEVELS = (1, 100, 150, 200)


def build(raw: bytes) -> dict:
    assert hashlib.sha256(raw).hexdigest() == EVIDENCE, "not the approved evidence"
    evidence, summons = json.loads(raw), {}
    for s in evidence["summons"]:
        family = FAMILIES[s["element"]][s["series"] == "optimus"]
        aura = {}
        for row in s["main_aura"]:
            if row["star"] > 5:
                continue
            assert row["status"] == "source_stated" and row["transcendence"] == {"state": "not_applicable"}
            [clause] = row["clauses"]
            assert clause["condition"] is None and clause["scope"] == "main and support" and clause["text"] == row["verbatim"]
            value = re.fullmatch(rf"(\d+)% boost to {re.escape(family)} weapon skills\.", row["verbatim"])
            aura[row["star"]] = int(value[1])
        assert aura == STARS[s["series"]], s["name"]
        assert all(row["star"] == 6 for row in s["sub_aura"]) and s["sub_aura_below_6_star"]["state"] == "not_published"
        stats = {row["level"]: [row["atk"], row["hp"]] for row in s["stats_by_level"] if row["status"] == "source_stated"}
        summons[s["catalog_id"]] = {
            "name": s["name"], "element": s["element"], "group": "omega" if s["series"] == "omega" else "normal",
            "aura": aura, "stats": {level: stats[level] for level in LEVELS},
        }
    assert len(summons) == 12 and len({(s["element"], s["group"]) for s in summons.values()}) == 12
    return {"format": 1, "evidence_sha256": EVIDENCE, "summons": dict(sorted(summons.items()))}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    data = build(args.evidence.read_bytes())
    lines = [f'  {json.dumps(k)}: {json.dumps(v)}' for k, v in data["summons"].items()]
    text = f'{{"format": 1, "evidence_sha256": "{EVIDENCE}", "summons": {{\n' + ",\n".join(lines) + "\n}}\n"
    assert json.loads(text) == json.loads(json.dumps(data))
    if args.check:
        assert args.out.read_text(encoding="utf-8") == text, "the runtime values differ from the evidence"
    else:
        args.out.write_text(text, encoding="utf-8", newline="\n")
    print(len(data["summons"]), "summons from", EVIDENCE[:16])


if __name__ == "__main__":
    main()
