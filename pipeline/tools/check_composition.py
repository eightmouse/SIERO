"""Replay the headless pilot against unchanged, empty and absent community data.

python -m pipeline.tools.check_composition path/to/composition.exe output_directory
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import random
import sqlite3
import subprocess
import tempfile
from pathlib import Path

from pipeline.siero_pipeline import content
from pipeline.siero_pipeline.build_pack import CACHE_DIR, OUT_DIR, SCHEMA
from pipeline.siero_pipeline.composition import compile_facts
from pipeline.siero_pipeline.wiki import Wiki

COMMUNITY = ("reference_teams", "character_swaps", "raid_requirements", "character_roles",
             "character_strategy", "character_abilities")
RAIDS = ("atum-impossible", "colossus-ira-omega-impossible")


def cases(template, actors, seed):
    # Reproducible, separate from the development matrix. Sample available IDs,
    # never require a particular team, class, strategy or ranking in the output.
    rng = random.Random(seed)
    ids = [1, 7, 23, 49, 54, 66, 116, 138, 147, 159, 190, 213, 224, 286, 323, 348,
           374, 379, 384, 439, 492, 526, 566]
    for i in range(30):
        own = copy.deepcopy(template)
        pool = [f"304{n:04}000" for n in ids if f"304{n:04}000" not in own["reserves"]]
        own["front"] = {k: actors[k]["uncap"] for k in rng.sample(pool, 9 + i % 4)}
        if i % 5 == 0:
            own["jobs"].pop(i % 2)
        if i % 3 == 1:
            own["mains"].pop(i % 2)
        if i % 7 == 1:
            own["sub_options"].pop(i % 2)
        if i % 4 == 2:
            own["weapons"].pop(rng.randrange(8, 13))
        yield own, RAIDS[i % 2], (i // 2) % 2 == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--pack", type=Path, default=OUT_DIR / "game.sqlite")
    parser.add_argument("--runs", type=int, default=100)
    parser.add_argument("--seed", type=int, default=91337)
    args = parser.parse_args()
    args.out.mkdir(exist_ok=True, parents=True)
    pack = args.pack.resolve()
    raw = {}
    mem = sqlite3.connect(":memory:")
    mem.executescript(SCHEMA.read_text(encoding="utf-8"))
    wiki = Wiki(CACHE_DIR, offline=True)
    content.raids(mem, wiki, raw)
    content.additional_raids(mem, wiki, raw)
    mem.close()
    src = sqlite3.connect(pack.as_uri() + "?mode=ro", uri=True)
    snapshot = compile_facts(src, raw)
    path = args.out / "facts.json"

    def write(name, data):
        (args.out / name).write_text(json.dumps(data, ensure_ascii=False, sort_keys=True), encoding="utf-8")

    def run(db, *flags, batch="", runs=1):
        p = subprocess.run([args.binary.resolve(), path, db, *flags], check=True,
                           encoding="utf-8", input=batch, stdout=subprocess.PIPE,
                           env=dict(os.environ, SIERO_RUNS=str(runs)))
        return p.stdout.splitlines()

    write("facts.json", snapshot)
    template = json.loads(run(pack, "--fixture")[1])
    write("inventory.json", template)
    inputs = list(cases(template, snapshot["actors"], args.seed))
    write("cases.json", inputs)
    batch = "".join(json.dumps(test) + "\n" for test in inputs)
    lines = run(pack, runs=args.runs)
    (args.out / "results.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(line for line in lines if "{" not in line))
    pairs = run(pack, "--batch", batch=batch)[1:]
    assert len(pairs) == len(inputs)

    # Delete or remove tables only in a private, disposable backup of game.sqlite.
    with tempfile.TemporaryDirectory() as tmp:
        clone = Path(tmp) / "copy.sqlite"
        db = sqlite3.connect(clone)
        src.backup(db)
        src.close()
        try:
            for operation in ("DELETE FROM", "DROP TABLE"):
                with db:
                    for table in COMMUNITY:
                        db.execute(f"{operation} {table}")
                assert compile_facts(db, raw) == snapshot
                deterministic = lambda rows: [s for s in rows if " us" not in s]
                assert deterministic(run(clone)) == deterministic(lines)
                assert run(clone, "--batch", batch=batch)[1:] == pairs
                print(f"{operation} on scratch database: identical facts, builds, declines and review pairs")
        finally:
            db.close()

    cards = []
    for i, row in enumerate(pairs):
        for method, result in zip(("joint", "standalone"), json.loads(row)):
            b = result.get("Ok", result)
            evidence = {k: v for k, v in b.items() if k not in ("priority", "evaluated", "encounter_digest")}
            cards.append((i, method, dict(raid=inputs[i][1], ca=inputs[i][2], **evidence)))
    random.Random(args.seed ^ 73581).shuffle(cards)
    write("review.json", [c for _, _, c in cards])
    write("key.json", [(i, m) for i, m, _ in cards])
    print("Inspect review.json before opening key.json. Record a verdict and reasons for each card.")


if __name__ == "__main__":
    main()
