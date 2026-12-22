"""Frontline pruning regressions on the pinned P4.4 profiles. No reference inputs."""
import argparse
import copy
import hashlib
import json
import tempfile
from pathlib import Path

from pipeline.siero_pipeline import d21
from pipeline.tools.check_p44 import PROFILES, run

# Frozen inventory IDs from 1a46c23. The last actor is added to an already viable roster.
BOUNDARY = {
    "wind": [0, 18, 42, 47, 58, 71, 102, 128, 154, 175, 186, 201, 204, 276, 387, 606, 210],
    "earth": [9, 53, 67, 69, 79, 85, 99, 113, 125, 151, 158, 170, 171, 176, 217, 366, 184],
    "light": [4, 8, 13, 20, 24, 45, 51, 56, 124, 131, 136, 143, 150, 162, 256, 325, 178],
    "water": [66, 93, 147, 190, 213, 327, 370, 374, 384, 439, 479, 502, 546, 589, 613,
              614, 621, 640, 657, 671, 679, 397],
}


def subset(entry, ids):
    result = copy.deepcopy(entry)
    inv = result["request"]["inventory"]
    inv["front"] = {i: inv["front"][i] for i in ids}
    actors = result["facts"]["actors"]
    result["facts"]["actors"] = {i: actors[i] for i in inv["front"].keys() | inv["reserves"].keys()}
    return result


def synthetic(entry, compare):
    # Equal-looking decoys, a directed grant, a unique partner and a safety slot.
    # Move all three roles across the ID order. Removing the recipient invalidates the grant.
    inv = entry["request"]["inventory"]
    ids = sorted(inv["front"].keys() - inv["reserves"].keys())[:24]
    for offset in (0, 11, 21):
        sample = subset(entry, ids)
        actors = sample["facts"]["actors"]
        source, target, safety = ids[offset:offset + 3]
        for i in ids:
            actors[i]["name"] = i
            actors[i]["skills"] = [dict(name="Hits", source=i, hits=1)]
        actors[source]["skills"][0].update(grant=dict(target=target, effect="triple", condition="chosen ally"))
        actors[target]["skills"][0].update(multi=True)
        actors[safety]["skills"][0].update(protect=True)
        result = compare(sample, "normal")
        assert {c["id"] for c in result["selections"]["characters"][:3]} == {source, target, safety}
        del sample["request"]["inventory"]["front"][target]
        assert compare(sample, "normal") is None


def oversized(entry, evaluate):
    # Beyond the supported work envelope a failed scan cannot prove infeasibility.
    sample = subset(entry, [])
    front = sample["request"]["inventory"]["front"]
    actors = sample["facts"]["actors"]
    for n in range(250):
        key = f"synthetic-{n:03}"
        actors[key] = dict(element="earth", name=key, uncap=3,
                           skills=[dict(name="Hits", source=key, hits=1)])
        front[key] = 3
    assert "Feasibility is unknown" in evaluate(sample)["Err"]
    for key, effect in zip(front, ["protect", "multi", "triple"]):
        actors[key]["skills"][0][effect] = True
    result = evaluate(sample)["Ok"]
    assert any("Search limit reached" in s for s in result["limits"])


def qualify(binary, rc, tmp):
    pack = rc / "game.sqlite"
    d21.verify(pack, d21.PACK_SHA)
    entries = json.loads(d21.verify(rc / "profiles.json", PROFILES))
    profiles = {}
    for entry in entries:
        req = entry["request"]
        if req["raid"] == "colossus-ira-omega-impossible":
            continue
        actor = next(iter(req["inventory"]["front"]))
        profiles[entry["facts"]["actors"][actor]["element"], req["ca"]] = entry
    assert len(profiles) == 12

    def pair(sample, plan):
        bounded, exact = [run(binary, pack, tmp / "facts.json", sample, plan, mode) for mode in (False, True)]
        assert bounded.keys() == exact.keys(), (plan, bounded.get("Err"), exact.get("Err"))
        if "Err" in exact:
            assert "No supported" in exact["Err"] and bounded == exact
        return bounded.get("Ok"), exact.get("Ok")

    def compare(sample, plan):
        a, b = pair(sample, plan)
        if a:
            assert a["priority"] == b["priority"] and a["strategy"] == b["strategy"]
        return a

    for el, numbers in BOUNDARY.items():
        plan = "charge" if el == "water" else "normal"
        ids = [f"304{n:04}000" for n in numbers]
        before, after = [compare(subset(profiles[el, plan == "charge"], pool), plan)
                         for pool in (ids[:-1], ids)]
        assert before and after and before["priority"] == after["priority"]
        if el == "water":
            assert after["priority"][1] == 20
        print(el, after["strategy"], after["front"], after["priority"])
    synthetic(profiles["earth", False], compare)
    oversized(profiles["earth", False], lambda e: run(binary, pack, tmp / "large.json", e, "normal"))

    builds = matches = 0
    for el in sorted({k[0] for k in profiles}):
        for seed in range(10):
            for plan in ("auto", "normal", "charge"):
                entry = profiles[el, plan != "normal"]
                actors = entry["facts"]["actors"]
                candidates = [i for i in entry["request"]["inventory"]["front"] if actors[i]["skills"]]
                ids = sorted(candidates, key=lambda i: hashlib.sha256(f"qualification/{seed}/{i}".encode()).digest())
                assert len(ids) >= 24
                a, b = pair(subset(entry, ids[:24]), plan)
                if a:
                    builds += 1
                    assert a["strategy"] == b["strategy"], (el, seed, plan)
                    matches += a["priority"] == b["priority"]
                    if a["priority"] != b["priority"]:
                        print("difference", el, seed, plan, a["priority"], b["priority"])
    print("Expanded priority matches", matches, "of", builds, "matched refusals", 180 - builds)
    assert builds == 167 and matches * 100 >= builds * 95


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions required")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("rc", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        qualify(args.binary, args.rc, Path(directory))
