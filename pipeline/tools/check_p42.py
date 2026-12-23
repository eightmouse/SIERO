"""Exercise D2.2 and D2.3 against the frozen P4.1 inputs and release engine."""
import argparse
import copy
import json
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from pathlib import Path

from pipeline.siero_pipeline import d21, equipment as eq, progression as p
from pipeline.tools.check_p40 import FROZEN, fingerprint
from pipeline.tools.check_p41 import fixture, rejected
from pipeline.tools.check_scaling import execute


def paired(bundles):
    (w, cases), (a, checks) = bundles
    assert len(cases) == 10 and len(checks) == 16
    for case in cases[:6]:
        item = w["weapons"][case["id"]]

        def at(level, sl=15):
            return eq.weapon(item, dict(uncap=4, skill_level=sl), dict(level=level, atk=2000),
                             case["element"], "grand")["effects"]

        assert at(119, 10) == {"atk": 16} and at(120, 10) == {"atk": 17}
        assert at(119) == {"atk": 20} and at(149) == {"atk": 22}
        assert at(150) == {
            "fire": dict(atk=22, double_attack_rate=5, critical_rate=6.5),
            "water": dict(atk=22, double_attack_rate=3.5, triple_attack_rate=3.5),
            "earth": dict(atk=34, triple_attack_rate=2),
            "wind": dict(atk=34, hp=12),
            "light": dict(atk=22, double_attack_rate=3.5, triple_attack_rate=3.5),
            "dark": dict(atk=34, critical_rate=3),
        }[case["element"]]
        rejected(lambda: at(119, 9), "exact")
    rejected(lambda: eq.weapon(w["weapons"]["1040600000"], dict(uncap=4, skill_level=15),
                               dict(level=150, atk=2840), "light", "vintage"), "replacement")

    def option(i, opts, sl=10, level=100):
        return eq.weapon(w["weapons"][i], dict(uncap=5 if level == 200 else 3, skill_level=sl),
                         dict(level=level, atk=2000, options=opts), "fire", "ultima")["effects"]

    key = {"1": "a1"}
    assert option("1040011300", key) == dict(sabre_atk=25, sabre_hp=10)
    rejected(lambda: option("1040011300", key, 1), "exact")
    assert option("1040011900", {**key, "2": "a4"}) == dict(sabre_atk=25, sabre_hp=10, chain_cap=50)
    rejected(lambda: option("1040011900", {**key, "2": "a3"}), "disputed")
    disputed = {**key, "2": "a4", "3": "a1"}
    rejected(lambda: option("1040011900", disputed), "locked")
    rejected(lambda: option("1040011900", disputed, level=200), "disputed")
    for case in checks:
        s = a["summons"][case["id"]]
        for ctx in case["consumer_review_contexts"]:
            el = ctx.get("element", s["element"])
            role, expected = ctx["role"], ctx["expected"]
            field = ctx.get("confirmed_source_field")
            if field and role == "stat_sub":
                rejected(lambda: eq.aura(s, role, 3, None, el, None, 5, field), "locator")
                continue
            effects = eq.aura(s, role, ctx.get("uncap", 3), ctx.get("level"), el,
                              ctx.get("foe_element"), ctx.get("equipped_fire_count", 5), field)
            if field:
                assert effects["family"] == dict(fire="ironflame's", water="oceansoul's", wind="stormwyrm's",
                                                  earth="lifetree's", light="knightcode's", dark="mistfall's")[el]
                if not ctx["weapon_family_matches"]:
                    continue
            for stat, key in [("elemental", "elemental_percent"), ("hp", "hp_percent"),
                              ("advantage", "damage_percent"), ("omega", "weapon_skill_percent")]:
                if key in expected:
                    assert effects.get(stat) == expected[key], (case["id"], effects, expected)
            if "atk" in expected:
                prof = eq.profile(s, role, ctx["uncap"], dict(level=ctx["level"], role=role), el, None, 5)
                assert prof["atk"] == expected["atk"]
            if expected.get("applicable") is False or expected.get("maximum_verified") is False:
                assert not effects
            if expected.get("sub_hp_applicable") is False:
                assert "hp" not in effects
            if expected.get("stat_contribution") is False:
                assert eq.profile(s, role, ctx["uncap"], dict(role=role), el, None, 5)["atk"] == 0
            if expected.get("opening_maximum_verified") is False or expected.get("status") == "unresolved":
                assert not effects


# Confirmed fixture observations, independent of any numeric Cargo suffix.
ATK = {"1040502500": (2980, 3600), "1040004600": (2760, 3340), "1040504300": (2965, 3580),
       "1040108200": (2650, 3200), "1040404300": (2375, 2760), "1040008700": (2790, 3370)}


def scenario(db, el, control, bundles, evidence):
    (_, cases), (a, checks) = bundles
    r = fixture(db, el, control)
    inv = r["inventory"]
    inv["front"] = {i: 3 for i, s in control["inputs"]["expanded"]["front"].items()
                    if s < 6 and len(evidence["identities"]["characters"][i]["candidates"]) == 1}
    r["actors"].update({i: dict(level=60) for i in inv["front"]})
    i = next(c["id"] for c in cases[:6] if c["element"] == el)
    for n, (level, sl, stars) in enumerate([(100, 10, 3), (150, 15, 4)]):
        inv["weapons"][n].update(id=i, uncap=stars, skill_level=sl)
        r["copies"][str(n + 1)] = dict(level=level, atk=ATK[i][n])
    omega = next(c["id"] for c in checks[10:] if a["summons"][c["id"]]["element"] == el)
    inv.update(support=omega, support_stage=3)
    r.update(version=2, aura_slots_unlocked=True, borrowed=dict(role="support", field="aura2"))
    if el == "water":
        r["stones"]["2040002000"] = dict(role="main", level=100)
    if el == "fire":
        inv["summons"]["2040240000"] = 4
        r["stones"]["2040240000"] = dict(role="sub_aura")
        inv["summons"]["2040244000"] = 5
        inv["sub_options"].append("2040244000")
        r["stones"]["2040244000"] = dict(role="sub_aura")
        inv["sub_options"].append(inv["fixed_subs"].pop())
        inv["summons"]["2040229000"] = 4
        inv["mains"].append("2040229000")
        r["stones"]["2040229000"] = dict(role="main", level=150)
    return r


def prepared(args, db, evidence, bundles, request, runs=0, mechanics=None):
    facts, compiled = p.resolve(db, evidence, request, bundles, mechanics)
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "facts.json"
        path.write_text(json.dumps(facts), encoding="utf-8")
        lines = subprocess.check_output([args.binary, path, args.pack, "--confirmed", "--element",
                                         request["element"], "--runs", str(runs)],
                                        input=json.dumps(compiled), encoding="utf-8").splitlines()
    result = json.loads(lines[-1])
    assert "Ok" in result, result
    times = sorted(json.loads(lines[1]))
    assert len(times) == runs
    if runs:
        p95 = times[(95 * runs - 1) // 100]
        if runs >= 100:
            assert p95 <= 250_000
        print("warm", request["element"], result["Ok"]["evaluated"], runs, "p95 us", p95)
    return result["Ok"]


def fire_controls(build, original):
    r = copy.deepcopy(original)
    inv = r["inventory"]
    inv["weapons"][2].update(id="1040011900", uncap=3, skill_level=10)
    r["copies"]["3"] = dict(level=100, atk=3029, options={"1": "a1", "2": "a4"})
    team = build(r)
    stats = {s["label"]: s["value"] for s in team["details"]}
    assert stats["Normal ATK"] == 38 and stats["Elemental ATK"] == 180
    assert stats["Double attack rate incl. base"] == 11.5 and stats["Expected critical bonus"] == 3.25
    assert stats["Ultima Sword #3 SL10 · chain cap"] == 50 and stats["Damage cap (estimate)"] != 50
    assert stats["Ultima Sword #3 SL10 · sabre atk"] == 25 and stats["Ultima Sword #3 SL10 · sabre hp"] == 10
    recipients = next(s["condition"] for s in team["details"] if s["label"].endswith("sabre atk"))
    assert "MC" in recipients and "Separate" in recipients
    assert any("Gladius Dominion" in m.get("message", "") for m in team["evidence"])
    assert any("5 matching" in (s["condition"] or "") for s in team["details"])
    assert {s["id"] for s in team["selections"]["summons"][6:]} == {"2040240000", "2040244000"}
    inv["sub_options"] = ["2040240000", "2040244000"]
    inv["summons"]["2040240000"] = 3
    lower = {s["label"]: s["value"] for s in build(r)["details"]}
    assert abs(stats["Max HP modifier"] - lower["Max HP modifier"] - 10) < 1e-8
    assert lower["Equipment ATK"] == stats["Equipment ATK"]
    inv["weapons"][3].update(id="1040011300", uncap=3, skill_level=10)
    r["copies"]["4"] = dict(level=100, atk=2594, options={"1": "a1"})
    return r


def sword_controls(args, db, directory, bundles, original, el, build):
    """One selectable configuration per element, with its refusals."""
    atma, ultima = (next(i for i, (first, e) in eq.SWORDS.items() if e == el and first == f) for f in ("1040011300", "1040011900"))
    results = {}
    for i, name, options in ((atma, "Atma Sword", {"1": "a1"}), (ultima, "Ultima Sword", {"1": "a1", "2": "a4"})):
        atk, = db.execute("SELECT atk_max FROM weapons WHERE id=?", (i,)).fetchone()
        r = copy.deepcopy(original)
        r["inventory"]["weapons"][2].update(id=i, uncap=3, skill_level=10)
        r["copies"]["3"] = dict(level=100, atk=min(atk, 3029), options=options)
        team = build(r)
        assert [w["id"] for w in team["selections"]["weapons"]].count(i) == 1 and any(f"{i} #3]" in w for w in team["weapons"])
        stats = {s["label"]: s["value"] for s in team["details"]}
        assert stats[f"{name} #3 SL10 · sabre atk"] == 25 and stats[f"{name} #3 SL10 · sabre hp"] == 10
        assert stats.get(f"{name} #3 SL10 · chain cap") == (50 if i == ultima else None)
        results[i] = r

    def error(change, i=ultima):
        r = copy.deepcopy(results[i])
        change(r)
        return p.build(args.binary, args.pack, directory, r, bundles)["Err"]

    def options(**slots):
        return lambda r: r["copies"]["3"].update(options={k[1:]: v for k, v in slots.items()})

    def top(slots):
        def change(r):
            r["inventory"]["weapons"][2].update(uncap=5, skill_level=20)
            r["copies"]["3"].update(level=200, atk=3807, options=slots)
        return change

    assert "option slot" in error(options(_1="a1"))
    assert "option slot" in error(options(_1="a1", _2="a4", _3="a2"))
    assert "disputed" in error(options(_1="a1", _2="a3"))
    assert "Unknown option" in error(options(_1="a7", _2="a4"))
    assert "option slot" in error(options(_1="a1", _2="a4"), atma)
    # A later stage opens the third slot, which this path doesn't support.
    assert "option slot" in error(top({"1": "a1", "2": "a4"}))
    assert "disputed" in error(top({"1": "a1", "2": "a4", "3": "a1"}))
    assert "Conflicting locked" in error(lambda r: (r["inventory"]["weapons"][3].update(id=atma, uncap=3, skill_level=10),
                                                    r["copies"].update({"4": results[atma]["copies"]["3"]})))


def main():
    if not __debug__:
        raise RuntimeError("Assertions required")
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("binary", "root", "controls"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--pack", type=Path, default=Path("pipeline/out/game.sqlite"))
    parser.add_argument("--runs", type=int, default=100)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("Positive warm run count required")
    bundles = eq.load(args.root)
    for source in bundles[1][0]["public_sources"].values():
        d21.verify(args.root / "d23-public" / source["file"], source["sha256"])
    paired(bundles)
    directory = args.root / "d21-final"
    evidence = json.loads(d21.verify(directory / "evidence.json", p.EVIDENCE))
    controls = json.loads((args.controls / "controls.json").read_bytes())
    print("pack SHA-256", d21.PACK_SHA)
    d21.verify(args.pack, d21.PACK_SHA)
    with closing(sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        assert json.loads((args.controls / "facts.json").read_bytes()) == json.loads(
            db.execute("SELECT value FROM meta WHERE key='composition'").fetchone()[0])
        def build(request, runs=0):
            return prepared(args, db, evidence, bundles, request, runs)

        counts = [0, 0]
        for el, digest in FROZEN.items():
            control = controls["elements"][el]
            assert fingerprint({k: control[k] for k in ("raid", "inputs", "results", "locked_probe")}) == digest
            r = scenario(db, el, control, bundles, evidence)
            inv = r["inventory"]
            # Change only the two locked copies on the frozen, successful pilot.
            prior = copy.deepcopy(control["inputs"]["pilot"])
            prior["weapons"][:2] = inv["weapons"][:2]
            before = execute(args.binary, args.controls / "facts.json", args.pack, el,
                             [(prior, r["raid"], True, False, 0)])[0][0]
            assert before == {"Err": "Unavailable or duplicate locked weapon"}
            locked = build(r)
            assert [x["id"] for x in locked["selections"]["weapons"][1:3]] == [inv["weapons"][0]["id"]] * 2
            if el == "fire":
                illegal = fire_controls(build, r)
                assert "Conflicting locked" in p.build(args.binary, args.pack, directory, illegal, bundles)["Err"]
            sword_controls(args, db, directory, bundles, r, el, build)
            if el == "water":
                same = copy.deepcopy(r)
                same["inventory"].update(support="2040002000", support_stage=0)
                same["borrowed"] = dict(role="support")
                chosen = build(same)
                stats = {s["label"]: s["value"] for s in chosen["details"]}
                assert stats["Elemental ATK"] == 180
                assert chosen["selections"]["summons"][0] == chosen["selections"]["summons"][1]
                old = {s["label"]: s["value"] for s in locked["details"]}
                assert stats["Normal ATK"] == old["Normal ATK"] == 38
                assert stats["Omega ATK"] < old["Omega ATK"]
            data = bundles[0][0]
            for i in data["grand_review_first"][el]:
                assert control["locked_probe"][i] == "rejected_lock"
                for index, (level, stars, sl) in enumerate([(100, 3, 10), (150, 4, 15)]):
                    candidate = copy.deepcopy(r)
                    candidate["inventory"]["weapons"][0].update(id=i, uncap=stars, skill_level=sl)
                    candidate["copies"]["1"] = dict(level=level, atk=2000)
                    try:
                        eq.weapon(data["weapons"][i], candidate["inventory"]["weapons"][0],
                                  candidate["copies"]["1"], el, "grand")
                    except ValueError:
                        continue
                    assert build(candidate)["selections"]["weapons"][1]["id"] == i
                    counts[index] += 1
            inv["locked_subs"] = []
            chosen = build(r, args.runs)
            assert any(" #2]" in label for label in chosen["weapons"])
            print(el, chosen["strategy"], chosen["class"], chosen["summons"][0])
        print("Selectable configurations of 6 elements, with their refusals")
        assert counts == [14, 7], counts
        print("Grand locked probes at level 100 / 150", counts)


if __name__ == "__main__":
    main()
