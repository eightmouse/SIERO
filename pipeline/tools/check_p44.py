"""Independent release qualification of confirmed inventories. Requires Python assertions."""
import argparse
import copy
import hashlib
import json
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from pathlib import Path

from pipeline.siero_pipeline import d21, progression
from pipeline.tools.check_p40 import FROZEN, fingerprint
from pipeline.tools.check_scaling import COMMUNITY, execute
from pipeline.tools.prepare_p44 import inputs, request, serialize

PROFILES = "dbc408f95bc559b793fe3a5ab020a4b33ff53f6f89c0cfeb2df29d0ee420a217"


def run(binary, pack, path, entry, plan="auto", exact=False, runs=0):
    path.write_text(json.dumps(entry["facts"]), encoding="utf-8")
    compiled = entry["request"]
    el = entry["facts"]["actors"][next(iter(compiled["inventory"]["front"]))]["element"]
    command = [binary, path, pack, "--confirmed", "--element", el, "--plan", plan, "--runs", str(runs)]
    lines = subprocess.check_output(command + (["--exact"] if exact else []),
                                    input=json.dumps(compiled), encoding="utf-8").splitlines()
    result = json.loads(lines[-1])
    if "Ok" in result:
        team = result["Ok"]
        legal(team, compiled, plan)
        if runs:
            times = sorted(json.loads(lines[1]))
            assert len(times) == 100 and times[94] <= 100_000
            print(el, team["strategy"], team["evaluated"], "p95 us", times[94])
    return result


def legal(team, compiled, plan):
    inv = compiled["inventory"]
    assert team["raid_id"] == compiled["raid"]
    assert any(j["id"] == team["class_id"] and j["skills"] == team["skills"] for j in inv["jobs"])
    if plan != "auto":
        assert team["strategy"] == {"normal": "Normal Attack", "charge": "Charge Attack"}[plan]
    sel = team["selections"]
    names = [c["name"] for c in sel["characters"]]
    assert len(set(names)) == len(names) == 5
    for i, c in enumerate(sel["characters"]):
        assert c["id"] in inv["front" if i < 3 else "reserves"]
    copies = {w["uid"]: w["id"] for w in inv["weapons"]}
    selected = [w["copy_uid"] for w in sel["weapons"]]
    assert len(set(selected)) == len(selected) == 10
    assert set(inv["locked_subs"]) <= set(selected[1:])
    assert [copies[i] for i in selected] == [w["id"] for w in sel["weapons"]]
    stones = [s["id"] for s in sel["summons"]]
    assert len(stones) == 8 and stones[0] in inv["mains"] and stones[1] == inv["support"]
    assert len(set(stones[:1] + stones[2:])) == 7 and set(stones[:1] + stones[2:]) <= inv["summons"].keys()
    assert set(inv["fixed_subs"]) <= set(stones[2:])
    actors = {c["id"] for c in sel["characters"]} | {team["class_id"]}
    assert {"skill", "equipment", "summon", "strategy"} <= {e["kind"] for e in team["evidence"]}
    for e in team["evidence"]:
        if e["kind"] == "skill":
            assert e["actor_id"] in actors and e["source"] and e["effects"]
        elif e["kind"] == "summon":
            assert stones[e["slot"]] == e["id"]
    stats = {s["label"]: s["value"] for s in team["details"]}
    assert stats["Character HP"] is None and stats["Character ATK"] is None
    assert stats["Equipment ATK"] > 0 and "Damage cap (estimate)" in stats
    if "Window target" in stats:
        assert stats["Verified actions within window"] is None
    assert any("unverified" in s.lower() or "guaranteed" in s for s in team["limits"])


def held_out(r, seed):
    # Stable samples without ranking, skill, outcome or community inputs.
    inv = r["inventory"]
    pool = inv["front"]
    ordered = sorted(pool, key=lambda i: hashlib.sha256(f"p44/{seed}/{i}".encode()).digest())
    inv["front"] = {i: pool[i] for i in ordered[:18]}
    for i in ordered[:18:3]:
        if i not in inv["reserves"]:
            inv["front"][i] = 2
            r["actors"][i] = dict(level=40)
    return r


def qualify(args, tmp):
    pack = args.rc / "game.sqlite"
    d21.verify(pack, d21.PACK_SHA)
    print("pack", d21.PACK_SHA, "profiles", PROFILES)
    raw = d21.verify(args.rc / "profiles.json", PROFILES)
    bundle = json.loads(raw)
    data = inputs(args.root, args.controls)
    evidence, bundles, mechanics, cases = data
    clone = tmp / "stripped.sqlite"
    path = tmp / "scoped.json"
    with closing(sqlite3.connect(pack.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        assert raw == serialize(db, data)
        with closing(sqlite3.connect(clone)) as stripped:
            db.backup(stripped)
            for table in COMMUNITY:
                stripped.execute("DROP TABLE " + table)
            assert raw == serialize(stripped, data)
        results = {}
        for entry in bundle:
            req = entry["request"]
            for plan in (["auto", "charge"] if req["ca"] else ["normal"]):
                key = req["raid"] + "/" + plan
                a = run(args.binary, pack, path, entry, plan, runs=100 if plan == "auto" else 0)
                b = run(args.binary, clone, path, entry, plan)
                assert fingerprint(dict(results={"result": a})) == fingerprint(dict(results={"result": b}))
                assert key not in results
                assert "Ok" in a, (key, a)
                actor = a["Ok"]["selections"]["characters"][0]["id"]
                a["Ok"]["element"] = entry["facts"]["actors"][actor]["element"]
                results[key] = a
        assert len(results) == 21
        print("desktop request matrix", sum("Ok" in a for a in results.values()), "of 21 built")
        fire = results["tiamat-aura-omega-impossible/auto"]["Ok"]
        stats = {s["label"]: s["value"] for s in fire["details"]}
        assert stats["Ultima Sword #3 SL10 · chain cap"] == 50 and stats["Normal ATK"] == 38
        assert stats["Elemental ATK"] == 180 and stats["Yuel · Guren · DA"] == 30
        assert stats["Yuel · Eye of the Sparrow · Activations per use"] == 1
        assert [s["id"] for s in fire["selections"]["weapons"][1:3]] == ["1040502500"] * 2
        built = 0
        declines = set()
        for el in FROZEN:
            for seed in range(3):
                r = held_out(request(db, el, cases[el], bundles, evidence), seed)
                facts, req = progression.resolve(db, evidence, r, bundles, mechanics)
                entry = dict(facts=facts, request=req)
                bounded = run(args.binary, pack, path, entry)
                exact = run(args.binary, pack, path, entry, exact=True)
                assert bounded.keys() == exact.keys(), (el, seed, bounded.keys(), exact.keys())
                if "Ok" in bounded:
                    assert bounded["Ok"]["priority"] == exact["Ok"]["priority"], (el, seed)
                    built += 1
                else:
                    assert "No supported" in bounded["Err"] and "No supported" in exact["Err"]
                    declines.add((el, seed))
                legacy = execute(args.binary, args.controls / "facts.json", pack, el,
                                 [(req["inventory"], req["raid"], True, False, 0)])[0][0]
                assert legacy == {"Err": "Fewer than three eligible characters with relevant verified tools"}, legacy
                if seed == 0:
                    bad = copy.deepcopy(entry)
                    bad["request"]["inventory"]["weapons"][1]["uid"] = 1
                    assert "Repeated weapon UID" in run(args.binary, pack, path, bad)["Err"]
                    bad = copy.deepcopy(entry)
                    bad["request"]["inventory"]["front"] = dict(list(req["inventory"]["front"].items())[:2])
                    assert "Fewer than three" in run(args.binary, pack, path, bad)["Err"]
            print(el, "held-out cumulative builds", built)
        print("18 exhaustive matches,", built, "builds")
        assert built == 16 and declines == {("fire", 2), ("wind", 2)}
        if args.results:
            with args.results.open("x", encoding="utf-8") as file:
                json.dump(results, file, allow_nan=False)


def main():
    if not __debug__:
        raise RuntimeError("Assertions required")
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("binary", "root", "controls", "rc"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--results", type=Path)
    with tempfile.TemporaryDirectory() as tmp:
        qualify(parser.parse_args(), Path(tmp))


if __name__ == "__main__":
    main()
