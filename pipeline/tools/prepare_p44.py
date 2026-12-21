"""Replay a pinned snapshot into a fresh directory and compile desktop test inventories."""
import argparse
import datetime as dt
import hashlib
import json
import sqlite3
from contextlib import closing
from pathlib import Path

from pipeline.siero_pipeline import build_pack, d21, equipment, interactions, progression
from pipeline.tools.check_p40 import FROZEN, fingerprint
from pipeline.tools.check_p42 import scenario


def request(db, el, control, bundles, evidence):
    r = scenario(db, el, control, bundles, evidence)
    r.update(version=3, mastery={"100301_sw": dict(master_level=30, enhancement_confirmed=True)})
    inv = r["inventory"]
    if el == "fire":
        # Reviewed progression and configured options. No active statuses assumed.
        inv["front"]["3040006000"] = 5
        r["actors"]["3040006000"] = dict(level=95, enhanced=["skill:1", "skill:2", "ougi:2"])
        inv["weapons"][2].update(id="1040011900", uncap=3, skill_level=10)
        r["copies"]["3"] = dict(level=100, atk=3029, options={"1": "a1", "2": "a4"})
    return r


def inputs(root, controls):
    evidence = json.loads(d21.verify(root / "d21-final/evidence.json", progression.EVIDENCE))
    bundles = equipment.load(root)
    mechanics = interactions.load(root)
    cases = json.loads((controls / "controls.json").read_bytes())["elements"]
    for el, digest in FROZEN.items():
        actual = fingerprint({k: cases[el][k] for k in ("raid", "inputs", "results", "locked_probe")})
        progression.require(actual == digest, f"Unexpected {el} controls")
    return evidence, bundles, mechanics, cases


def compile_cases(db, evidence, bundles, mechanics, cases):
    for el in FROZEN:
        r = request(db, el, cases[el], bundles, evidence)
        raids = [r["raid"]]
        if el == "water":
            raids.append("colossus-ira-omega-impossible")
        for raid in raids:
            for ca in (True, False):
                facts, compiled = progression.resolve(db, evidence, dict(r, raid=raid, ca=ca), bundles, mechanics)
                # Keep only this inventory's actors and requested encounter.
                inv = compiled["inventory"]
                facts["actors"] = {i: facts["actors"][i] for i in inv["front"].keys() | inv["reserves"].keys()}
                facts["raids"] = {raid: facts["raids"][raid]}
                yield dict(facts=facts, request=compiled)


def serialize(db, data):
    return json.dumps(list(compile_cases(db, *data)), sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("root", "controls", "out"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    data = inputs(args.root, args.controls)
    args.out.mkdir(parents=True, exist_ok=False)
    pack = args.out / "game.sqlite"
    build_pack.build(pack, build_pack.Wiki(build_pack.CACHE_DIR, offline=True),
                     snapshot_time=dt.datetime.fromisoformat("2026-12-17T16:42:23+00:00"))
    d21.verify(pack, d21.PACK_SHA)
    print("game.sqlite", d21.PACK_SHA)
    with closing(sqlite3.connect(pack.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        payload = serialize(db, data)
    (args.out / "profiles.json").write_bytes(payload)
    print("profiles.json", hashlib.sha256(payload).hexdigest())


if __name__ == "__main__":
    main()
