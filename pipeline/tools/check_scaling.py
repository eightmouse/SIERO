"""Cross-element regression and bounded search benchmarks on the local game pack.

python -B -m pipeline.tools.check_scaling path/to/composition.exe output_directory
"""
from __future__ import annotations

import argparse
import copy
import json
import math
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

from pipeline.siero_pipeline.build_pack import OUT_DIR
from pipeline.tools.check_composition import COMMUNITY

# Available inventory, never expected selections. The final two actors are reserves.
# Seven ordinary slots share three common weapon types. The remaining copies
# include at least one potential hand and three flexible alternatives.
FIXTURES = {
    "fire": ("tiamat-aura", "ironflame", [6, 15, 27, 39, 60, 202, 234, 391, 185, 196],
             ["Colossus Cane Omega", "Ancient Ecke Sachs", "Scimitar of Brahman",
              "Colossus Bomber Ira", "Colossus Buster Ira", "Colossus Carbine Omega"],
             ["Colossus Omega", "Shiva", "The Devil", "Michael"]),
    "earth": ("leviathan-mare", "lifetree", [2, 9, 22, 53, 107, 158, 170, 321, 19, 41],
              ["Yggdrasil Crystal Blade Omega", "Nibelung Horn", "Nibelung Klinge",
               "Yggdrasil Crystal Blade Arbos", "Yggdrasil Dagger Omega", "Yggdrasil Bow Omega"],
              ["Yggdrasil Omega", "Godsworn Alexiel", "The Tower", "Uriel"]),
    "wind": ("yggdrasil-arbos", "stormwyrm", [0, 3, 18, 36, 38, 42, 140, 175, 21, 68],
             ["Tiamat Bolt Omega", "Tiamat Gauntlet Omega", "Last Storm Harp",
              "Tiamat Amood Omega", "Tiamat Bolt Aura", "Last Storm Blade"],
             ["Tiamat Omega", "Grimnir", "Temperance", "Raphael"]),
    "light": ("celeste-ater", "knightcode", [8, 40, 45, 73, 91, 193, 194, 195, 14, 106],
              ["Luminiera Sword Omega", "Luminiera Bolt Omega", "Luminiera Harp Omega",
               "Luminiera Bhuj Omega", "Mittron's Treasured Blade", "Pillar of Flame"],
              ["Luminiera Omega", "Lucifer", "Artemis", "Metatron"]),
    "dark": ("luminiera-credo", "mistfall", [57, 86, 108, 118, 156, 206, 209, 262, 26, 55],
             ["Celeste Claw Omega", "Abyss Spine", "Abyss Gaze",
              "Ancient Cortana", "Celeste Horn Omega", "Celeste Harp Omega"],
             ["Celeste Omega", "Bahamut", "Zirnitra", "Sariel"]),
}


def fixture(db, element):
    slug, family, roster, weapons, summons = FIXTURES[element]

    def rows(table, extra=""):
        return list(db.execute(f"SELECT id,name,max_uncap FROM {table} "
                               f"WHERE rarity='SSR' AND element=? {extra} ORDER BY id", (element,)))

    chars = {i: stage for i, _, stage in rows("characters")}
    ids = [f"304{n:04}000" for n in roster]
    pieces = rows("weapons")
    by_name = {name: (i, stage) for i, name, stage in pieces}

    def weapon(uid, record):
        i, stage = record
        return dict(id=i, uid=uid, uncap=stage, skill_level=10 + 5 * max(0, min(stage, 6) - 3))

    pool = [weapon(uid, by_name[weapons[k]]) for uid, k in
            enumerate([0, 0, 0, 1, 1, 2, 2, 3, 4, 5, 0, 1], 1)]
    stones = rows("summons", "AND atk_max>0")
    stages = {i: min(stage, 5) for i, _, stage in stones}
    names = {name: i for i, name, _ in stones}
    main, friend, hp, cap = [names[n] for n in summons]
    fixed = [i for i, name, _ in rows("summons", "AND atk_max>0 AND sub_aura IS NULL") if name not in summons][:5]
    jobs = [dict(id="100301_sw", skills=["Armor Break II", "Rage IV", "Dispel"]),
            dict(id="150301_sw", skills=["Unpredictable", "Bleak Disorder", "Dispel"])]
    small = dict(front={i: chars[i] for i in ids[:-2]}, reserves={i: chars[i] for i in ids[-2:]},
                 jobs=jobs, weapons=pool, locked_subs=list(range(1, 8)),
                 summons={i: stages[i] for i in [*fixed, main, hp, cap]}, mains=[main],
                 fixed_subs=fixed, sub_options=[hp, cap], support=friend, support_stage=stages[friend])
    large = copy.deepcopy(small)
    large["front"] = {k: v for k, v in chars.items() if k not in small["reserves"]}
    large["summons"] = {k: v for k, v in stages.items() if k != friend}
    for i, _, stage in pieces[:288]:
        large["weapons"].append(weapon(len(large["weapons"]) + 1, (i, stage)))
    return slug + "-omega-impossible", family + "'s", small, large


def execute(binary, facts, db, element, tests):
    payload = "".join(json.dumps(case) + "\n" for case in tests)
    run = subprocess.run([binary, facts, db, "--scale", "--element", element], input=payload,
                         encoding="utf-8", check=True, stdout=subprocess.PIPE)
    lines = run.stdout.splitlines()
    assert len(lines) == len(tests) + 1
    return [json.loads(line) for line in lines[1:]]


def check_latency(element, name, times):
    # Warm release builds only. Smoke runs are too short for a tail estimate.
    times.sort()
    p95 = times[math.ceil(0.95 * len(times)) - 1]
    if len(times) >= 100:
        budget = {"small": 5_000, "roster": 15_000, "large": 50_000, "synthetic": 5_000}[name]
        assert p95 <= budget, (element, name, p95, budget)
    return p95


def validate(binary, pack, facts, db, element, runs, stress_runs):
    raid, family, small, large = fixture(db, element)

    def evaluate(cases):
        return execute(binary, facts, pack, element, cases)

    initial = evaluate([(small, raid, True, True, 0)])[0][0]
    assert "Ok" in initial, (element, initial)
    chosen = [label.split("[")[-1].rstrip("]") for label in initial["Ok"]["front"]]
    reduced = copy.deepcopy(small)
    del reduced["front"][chosen[0]]
    sparse = dict(small, front={i: small["front"][i] for i in chosen})
    incomplete = dict(sparse, front=dict(list(sparse["front"].items())[:2]))
    conflict = dict(sparse, reserves={chosen[0]: sparse["front"][chosen[0]], **dict(list(small["reserves"].items())[:1])})
    absent = dict(small, weapons=small["weapons"][1:])
    wrong = dict(small, support_stage=0)
    cases = {
        "small": (small, raid, True, True, runs),
        "no_ca": (small, raid, False, True, 0),
        "removed": (reduced, raid, True, True, 0),
        "sparse": (sparse, raid, True, True, 0),
        "incomplete": (incomplete, raid, True, True, 0),
        "conflict": (conflict, raid, True, True, 0),
        "missing_lock": (absent, raid, True, True, 0),
        "wrong_stage": (wrong, raid, True, True, 0),
        "wrong_element": (small, "atum-impossible", True, True, 0),
        "roster": (dict(small, front=large["front"]), raid, True, False, stress_runs),
        "large": (large, raid, True, False, stress_runs),
    }
    out = {}
    for (name, case), (result, times) in zip(cases.items(), evaluate(cases.values())):
        if name in ("incomplete", "conflict", "missing_lock", "wrong_stage", "wrong_element"):
            assert "Err" in result, (element, name)
        elif name != "removed":
            assert "Ok" in result, (element, name, result)
        if "Ok" in result:
            b = result["Ok"]
            assert b["raid_id"] == raid and any(family in s and "60%" in s for s in b["reasons"])
            assert any("Unverified condition" in s for s in b["limits"])
            assert any("Encounter tools" in s for s in b["reasons"])
            assert any("party protection" in s or "party healing" in s for s in b["reasons"])
            assert not (name == "removed" and any(chosen[0] in s for s in b["reasons"]))
            if name == "no_ca":
                assert b["strategy"] != "Charge Attack"
            if element == "light" and name == "small":
                assert b["strategy"] == "Normal Attack"
            if name == "large":
                assert b["evaluated"] <= 16 * 15 * 14 // 6 * 2 * 3 * 28 * 2
        out[name] = result
        if times:
            p95 = check_latency(element, name, times)
            inv = case[0]
            print(element, name, len(inv["front"]), len(inv["weapons"]), len(inv["summons"]),
                  b["evaluated"], len(times), times[(len(times) - 1) // 2], p95)
            out[name + "_us"] = times
    # These are frozen regression pools. Bounded search has no universal
    # monotonicity guarantee when more characters compete for the shortlist.
    for name in ("roster", "large"):
        assert out[name]["Ok"]["priority"] >= out["small"]["Ok"]["priority"], (element, name)
    if element == "fire":
        assert out["small"]["Ok"]["priority"][2] >= 9
    return out


def growth_control(binary, facts, db, pack, runs):
    """Synthetic content, isolated from the real inventory benchmarks."""
    raid, _, inv, large = fixture(db, "earth")
    data = json.loads(facts.read_text(encoding="utf-8"))
    baseline = execute(binary, facts, pack, "earth", [(inv, raid, True, True, 0)])[0][0]["Ok"]
    # Rename one selected ID and the encounter. Duplicate existing, nonstacking
    # capabilities under new source IDs. Neither action should improve priority.
    old = baseline["front"][0].split("[")[-1].rstrip("]")
    new = old + "-fixture"
    data["raids"]["fixture"] = data["raids"].pop(raid)
    actor = data["actors"].pop(old)
    data["actors"][new] = actor
    for skill in actor["skills"]:
        skill["source"] = skill["source"].replace(old, new)
    inv["front"][new] = inv["front"].pop(old)
    added = 0
    for cid in inv["front"]:
        skills = data["actors"][cid]["skills"]
        repeat = [s for s in skills if not s.get("hits") and not s.get("dispel")]
        for i in range(8):
            skills.extend(dict(s, source=f"{s['source']}-copy{i}") for s in repeat)
            added += len(repeat)
    assert added > 0
    path = facts.with_name("synthetic.json")
    path.write_text(json.dumps(data), encoding="utf-8")
    result, times = execute(binary, path, pack, "earth", [(inv, "fixture", True, True, runs)])[0]
    b = result["Ok"]
    assert b["priority"] == baseline["priority"] and b["evaluated"] == baseline["evaluated"]
    assert any(new in actor for actor in b["front"])
    assert all(b[k] == baseline[k] for k in ("strategy", "class_id", "weapons", "summons"))
    print("synthetic nonstacking sources added", added, "p95_us", check_latency("earth", "synthetic", times))
    # Keep the stated input limits but expand independent slot choices enough
    # to exceed the joint equipment budget. A partial winner must not escape.
    large["reserves"].update(dict(list(large["front"].items())[:4]))
    large["mains"] += large["sub_options"]
    extra = [s for s in large["summons"] if s not in large["mains"] + large["fixed_subs"]]
    large["sub_options"] += extra[:2]
    decline = execute(binary, facts, pack, "earth", [(large, raid, True, False, 0)])[0][0]
    assert "Equipment search limit" in decline.get("Err", ""), decline
    return dict(added=added, times_us=times, budget=decline)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--pack", type=Path, default=OUT_DIR / "game.sqlite")
    parser.add_argument("--runs", type=int, default=100)
    parser.add_argument("--stress-runs", type=int, default=100)
    args = parser.parse_args()
    if args.runs < 1 or args.stress_runs < 1:
        parser.error("Use positive run counts")
    args.out.mkdir(exist_ok=True, parents=True)
    pack = args.pack.resolve()
    src = sqlite3.connect(pack.as_uri() + "?mode=ro", uri=True)
    results = {}
    with tempfile.TemporaryDirectory() as tmp:
        clone = Path(tmp) / "stripped.sqlite"
        other = sqlite3.connect(clone)
        try:
            src.backup(other)
            with other:
                for table in COMMUNITY:
                    other.execute("DROP TABLE " + table)
        finally:
            other.close()
        for path in (pack, clone):
            facts = Path(tmp) / "facts.json"
            subprocess.run([sys.executable, "-B", "-m", "pipeline.siero_pipeline.composition",
                            "--pack", path, "--out", facts], check=True)
            if path == pack:
                original = facts.read_bytes()
                print("element workload actors copies summons candidates calls p50_us p95_us")
            else:
                assert original == facts.read_bytes()
            for element in FIXTURES:
                result = validate(args.binary.resolve(), path, facts, src, element,
                                  args.runs if path == pack else 0, args.stress_runs if path == pack else 0)
                if path == pack:
                    results[element] = result
                else:
                    assert result == {k: v for k, v in results[element].items() if not k.endswith("_us")}
        assert sum("Ok" in r["removed"] for r in results.values()) >= 4
        results["synthetic"] = growth_control(args.binary.resolve(), facts, src, clone, args.runs)
    src.close()
    (args.out / "scaling.json").write_text(json.dumps(results, ensure_ascii=False, indent=2), encoding="utf-8")
    print("Identical facts, builds, declines and evidence without reference tables.")


if __name__ == "__main__":
    main()
