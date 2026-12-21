"""Paired P4.1 controls on the frozen D2.1 snapshot and P4.0 inventory outputs."""
import argparse
import copy
import json
import sqlite3
from contextlib import closing
from pathlib import Path

from pipeline.siero_pipeline import d21, progression as p
from pipeline.tools.check_p40 import FROZEN, fingerprint
from pipeline.tools.check_scaling import execute

# Ordinary single-slot ATK curves. Fixtures only, never used by selection.
PIECES = dict(water="1040101500", fire="1040306200", earth="1040002200",
              wind="1040209400", dark="1040202000", light="1040015300")


def rejected(fn, reason):
    try:
        fn()
    except ValueError as exc:
        assert reason in str(exc), exc
    else:
        raise AssertionError(reason)


def paired(e, bundle):
    assert d21.paired_fixtures(e) == bundle and len(bundle["cases"]) == 10
    ids = e["identities"]
    for i in d21.FORM_IDS:
        entry = ids["characters"][i]
        rejected(lambda: p.form(entry), "ambiguous")
        assert len({p.form(entry, c["source_title"]["raw"])["source"] for c in entry["candidates"]}) == 2
    for table, i in d21.STAGE_EXAMPLES.items():
        rejected(lambda: p.stage(ids[table][i], 6), "stage")
    rejected(lambda: p.stone(ids["summons"]["2010001000"], 2, None, "wind"), "unresolved")
    assert not any(k.startswith("None:") for k in p.slots(e))
    alternate = next(x for x in bundle["cases"] if x["case"] == "alternate_slots")
    candidates = alternate["observed"][0]["candidates"]
    assert len(candidates) == 3
    for candidate in candidates:
        source = candidate["page_slot_matches"][0]["form_source"]
        assert not p.base_skill(candidates, source, 80, candidate["name"])
    source = p.form(ids["characters"]["3040101000"], "Sword of Azure Guidance")["source"]
    skill = next(x["candidates"][0] for x in e["ability_candidates"]["character_skills"]
                 if x["legacy_key"] == ["3040101000", "skill", 1, "skill"])
    assert p.available(skill, source, 1) and not p.available(skill, source, 0)
    assert not p.available(skill, "another form", 55)


def water_checks(db, evidence, request, result, build):
    def stats(answer):
        return {row["label"]: row["value"] for row in answer["Ok"]["details"]}

    changed = copy.deepcopy(request)
    original = stats(result)
    inv = changed["inventory"]
    assert " #1]" in result["Ok"]["weapons"][1] and " #2]" in result["Ok"]["weapons"][2]
    inv["weapons"][0]["skill_level"] = 10
    higher = build(changed)
    assert result["Ok"]["selections"] == higher["Ok"]["selections"]
    # SL1 to SL10 increases one copy from 6 to 15 points with a 10% reserve boost.
    assert abs(stats(higher)["Omega ATK"] - original["Omega ATK"] - 9.9) < 1e-8
    inv["weapons"][0]["uncap"] = 3
    changed["copies"]["1"]["atk"] = 2155
    assert stats(build(changed))["Equipment ATK"] == original["Equipment ATK"] - 545
    changed["stones"]["2040002000"]["main"] = "aura1"
    assert stats(build(changed))["Elemental ATK"] == original["Elemental ATK"] - 30
    inv["weapons"][0]["skill_level"] = 9
    assert "no exact" in build(changed)["Err"]
    inv["weapons"][0]["uid"] = 2
    assert "Repeated weapon UID" in build(changed)["Err"]
    assert "No confirmed class" in build(dict(request, unlocked={}))["Err"]
    unlocked = copy.deepcopy(request["unlocked"])
    unlocked["100301_sw"].remove("100301_sw:s1")
    assert build(dict(request, unlocked=unlocked))["Ok"]["class_id"] == "150301_sw"
    assert "unresolved" in build(dict(request, stones={}))["Err"]
    assert "level" in build(dict(request, actors={}))["Err"]
    changed = copy.deepcopy(request)
    target = "3040001000"
    changed["actors"][target]["level"] = 44
    actors = p.resolve(db, evidence, changed)[0]["actors"]
    assert [s["source"] for s in actors[target]["skills"]] == [target + ":skill:2"]
    changed["actors"][target]["level"] = 45
    assert len(p.resolve(db, evidence, changed)[0]["actors"][target]["skills"]) == 2
    changed["inventory"]["front"]["3040101000"] = 3
    state = changed["actors"]["3040101000"] = dict(level=54)
    rejected(lambda: p.resolve(db, evidence, changed), "ambiguous")
    state["form"] = "Sword of Azure Guidance"
    actor = p.resolve(db, evidence, changed)[0]["actors"]["3040101000"]
    assert actor["uncap"] == 3 and not actor["skills"]  # No supported enhanced payload in v2.


def fixture(db, element, control):
    inv = copy.deepcopy(control["inputs"]["pilot"])
    # Replace stage-six dependencies rather than silently treating stage five as equivalent.
    inv["front"] = {i: s for i, s in inv["front"].items() if s < 6}
    inv["summons"] = {i: s for i, s in inv["summons"].items() if s < 5 or
                      db.execute("SELECT max_uncap FROM summons WHERE id=?", (i,)).fetchone()[0] == s}
    choices = iter((i, s) for i, s in db.execute(
        """SELECT id,max_uncap FROM summons WHERE element=? AND max_uncap<=5 AND rarity='SSR'
           AND aura LIKE '%boost to %Elemental ATK.' AND aura NOT LIKE '%based%'
           ORDER BY atk_max DESC,id""", (element,)) if i not in inv["summons"] and i != inv["support"])
    if element in ("light", "dark"):
        inv["support"], inv["support_stage"] = next(choices)
    if element == "water":
        inv["mains"] = ["2040002000"]
    else:
        main, stage = next(choices)
        inv["mains"] = [main]
        inv["summons"][main] = stage
    piece = PIECES[element]
    maximum, atk = db.execute("SELECT max_uncap,atk_max FROM weapons WHERE id=?", (piece,)).fetchone()
    inv["weapons"][0].update(id=piece, uncap=maximum, skill_level=1)
    inv["weapons"][1].update(id=piece, uncap=maximum, skill_level=10 + 5 * (maximum - 3))
    copies = {str(w["uid"]): "pack" for w in inv["weapons"]}
    copies["1"] = dict(atk=atk, active_slot=1)
    stones = {i: "pack" for i in [*inv["summons"], inv["support"]]}
    if element == "water":
        inv["summons"]["2040002000"] = 3
        stones["2040002000"] = dict(atk=1880, main="aura2", sub="none")
    inv["reserves"][next(iter(inv["reserves"]))] = 3
    actors = {i: dict(level=80) for i in [*inv["front"], *inv["reserves"]]}
    return dict(version=1, inventory=inv, element=element, raid=control["raid"], ca=True,
                actors=actors, copies=copies, stones=stones, unlocked={
                    "100301_sw": ["100301_sw:s1", "100301_sw:ex1", "100301_sw:ex2", "120201_wa:s2"],
                    "150301_sw": ["150301_sw:s1", "150301_sw:ex2", "150301_sw:umex1", "120201_wa:s2"]})


def main():
    if not __debug__:
        raise RuntimeError("Assertions required")
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("binary", "d21", "controls"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--pack", type=Path, default=Path("pipeline/out/game.sqlite"))
    args = parser.parse_args()
    d21.verify(args.pack, d21.PACK_SHA)
    e = json.loads(d21.verify(args.d21 / "evidence.json", p.EVIDENCE))
    paired(e, json.loads(d21.verify(args.d21 / "fixtures.json", p.FIXTURES)))
    controls = json.loads((args.controls / "controls.json").read_bytes())
    assert controls["pack_sha256"] == d21.PACK_SHA
    print("pack SHA-256", d21.PACK_SHA)

    def build(request):
        return p.build(args.binary, args.pack, args.d21, request)

    with closing(sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        assert json.loads((args.controls / "facts.json").read_bytes()) == json.loads(
            db.execute("SELECT value FROM meta WHERE key='composition'").fetchone()[0])
        for el, digest in FROZEN.items():
            control = controls["elements"][el]
            assert fingerprint({k: control[k] for k in ("raid", "inputs", "results", "locked_probe")}) == digest
            request = fixture(db, el, control)
            before = execute(args.binary, args.controls / "facts.json", args.pack, el,
                             [(request["inventory"], request["raid"], True, False, 0)])[0][0]
            assert before == {"Err": "Unavailable or duplicate locked weapon"}
            result = build(request)
            if el == "fire":
                assert "No supported build" in result["Err"]
            else:
                assert "Ok" in result, result.get("Err")
            if el == "water":
                water_checks(db, e, request, result, build)
            front = {i: 3 for i, s in control["inputs"]["expanded"]["front"].items()
                     if s < 6 and len(e["identities"]["characters"][i]["candidates"]) == 1}
            request["inventory"]["front"] = front
            request["actors"].update({i: dict(level=60) for i in front})
            expanded = build(request)
            assert "Ok" in expanded, expanded.get("Err")
            print(el, result.get("Err") or result["Ok"]["strategy"], "expanded", expanded["Ok"]["strategy"])


if __name__ == "__main__":
    main()
