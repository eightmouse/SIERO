"""Pair D2.4 contexts with confirmed v3 inventories and the release search."""
import argparse
import copy
import json
import sqlite3
from contextlib import closing
from pathlib import Path

from pipeline.siero_pipeline import d21, equipment, interactions as m, progression as p
from pipeline.tools.check_p40 import FROZEN, fingerprint
from pipeline.tools.check_p41 import rejected
from pipeline.tools.check_p42 import prepared, scenario


def paired(fixtures, compile_request, inventory):
    cases = fixtures["cases"]
    assert len(cases) == 17 and sum(len(c["contexts"]) for c in cases) == 52
    records = {r["name"]: r for r in fixtures["records"]}

    def effect(name, **fields):
        state = dict(level=95, uncap=5, enhanced=["skill:1", "skill:2", "ougi:2"])
        state.update(fields)
        return m.payload(records[name], state)

    def values(result):
        return [o["value"] for o in result.get("observations", [])]

    for index, case in enumerate(cases):
        owner = case["owner"]
        for context in case["contexts"]:
            x = context["expected"]
            if index == 0:
                tool = effect("We're Squad", **context)
                assert values(tool) == ([20] if x.get("recipient") == "self" else [])
                assert "bar" not in tool
            elif index == 1:
                if "level" in context:
                    tool = effect("Guren", **context)
                    assert values(tool) == ([30, 15, 20] if "da_percent" in x else [])
                    assert all("3 turns" in z["condition"] for z in tool.get("observations", []))
                else:
                    assert values(effect("Moonrise", **context)) == ([30000] if x.get("trigger_requires_status") else [])
            elif index == 2:
                result = effect("Crimson Dance: Yugetsu", uncap=context.get("uncap", 5),
                                ca_applications=context.get("stack_applications", 1))
                if "enhanced_ca_available" in x:
                    assert not result
                else:
                    assert "3.5 turns" in result["observations"][0]["condition"]
                    assert values(result) == ([15, 50, 50] if "uncap" in context else [15, 100, 100])
            elif index == 3:
                state = dict(mode="manual", target_id="peer", selected_slot="3a",
                             causal_intervention=4, level=45, target="another_dark_ally")
                state.update(context)
                options = [tool for name in case["names"] if (tool := effect(name, **state))]
                if x.get("only_selected_payload"):
                    assert len(options) == 1 and options[0]["grant"]["effect"] == "charge"
                    assert values(options[0]) == [1, 50, 20]
                else:
                    assert not options
            elif index == 4:
                tool = effect("Eye of the Sparrow", **context)
                repeats = x.get("source_activations", 1)
                assert values(tool)[:3] == [4, repeats, 155000] and tool["hits"] == 4 * repeats
            elif index == 5:
                tool = effect("Nunc Distorqueo", **context)
                assert tool["dispel"] and values(tool) == [1, 10, 100]
                assert "180 seconds" in tool["observations"][1]["condition"]
                assert "unresolved" in tool["observations"][2]["condition"]
                assert values(effect("Nunc Distorqueo", landed_stacks=5))[1] == 40
            elif index == 6:
                tool = effect("Full Arsenal III", enhancement_confirmed=True, **context)
                assert values(tool) == ([20, 10] if "uses" in x else [])
            elif index in (7, 8):
                for name in case["names"]:
                    row = records[name]
                    assert not m.ordinary(row) and row["source_override"]["playable_class_id"] is None
                if not context.get("ordinary_job_inventory"):
                    r = inventory("fire")
                    r["slot_states"] = {job["id"]: "unknown" for job in r["inventory"]["jobs"]}
                    rejected(lambda: compile_request(r), "No confirmed class package")
            elif index in (9, 10, 11):
                r = inventory(("water", "wind", "earth")[index - 9])
                r["inventory"]["front"][owner] = 3
                title = context["confirmed_form"]
                r["actors"][owner] = dict(level=60, form=title)
                if not title:
                    rejected(lambda: compile_request(r), "ambiguous form")
                elif p.form(fixtures["owner_identities"][owner], title)["maximum_label_status"] == "unresolved":
                    rejected(lambda: compile_request(r), "verified catalog binding")
                else:
                    assert not compile_request(r)["actors"][owner]["skills"]
            else:
                # Source review alone must not turn a targeted status into party credit.
                r = inventory(case["element"])
                r["inventory"]["front"][owner] = 3
                r["actors"][owner] = dict(level=60)
                name = case["names"][0]
                if "recipient" in x:
                    recipients = {z["recipient"]["raw"].lower().replace(" ", "_")
                                  if z["recipient"]["kind"] == "another_ally" else z["recipient"]["kind"]
                                  for section in records[name]["sections"] for z in section["status_observations"]}
                    assert (recipients or {"unresolved"}) == {x["recipient"]}
                assert not effect(name, **context)
                assert all(s["name"] != name for s in compile_request(r)["actors"][owner]["skills"])
    assert not effect("Guren", enhanced=[])
    assert values(effect("Eye of the Sparrow", eye_applications=5))[-3:] == [60, 30, 60]
    rejected(lambda: effect("Nunc Distorqueo", landed_stacks=-1), "stack count")


def frontline(result):
    return [c["name"] for c in result["selections"]["characters"][:3]]


def selection(inventory, build, decline, compile_request):
    yuel = "3040006000"
    r = inventory("fire")
    r["inventory"]["front"][yuel] = 5
    r["actors"][yuel] = dict(level=95)
    before = build(dict(r, version=2))
    base = build(r)
    assert frontline(before) != frontline(base)
    assert any("complement each other" in s.get("message", "") for s in base["evidence"])
    r["actors"][yuel]["enhanced"] = ["skill:1"]
    enhanced = build(r)
    # Keep the former shortlisted winner as a legal comparison on the same setup.
    restricted = copy.deepcopy(r)
    actors = compile_request(r)["actors"]
    restricted["inventory"]["front"] = {
        i: stage for i, stage in r["inventory"]["front"].items()
        if actors[i]["name"] in {"Yuel", "Ms. Miranda", "Cain"}
    }
    previous = build(restricted)
    assert frontline(previous) == ["Yuel", "Ms. Miranda", "Cain"]
    assert enhanced["priority"] >= previous["priority"]
    r["actors"][yuel]["enhanced"].extend(["skill:2", "ougi:2"])
    r["context"] = dict(raid=r["raid"], foe_has_foxflame=True)
    active = build(r)
    r["context"]["foe_has_foxflame"] = False
    assert frontline(build(r)) == frontline(enhanced)
    assert "Yuel" not in frontline(base) and "Yuel" in frontline(enhanced)
    assert frontline(enhanced) == ["Yuel", "Ms. Miranda", "Elmott"]
    assert frontline(active) == ["Yuel", "Ms. Miranda", "Naoise"]
    assert frontline(enhanced) != frontline(active)
    for result, n in [(enhanced, 1), (active, 2)]:
        stats = {z["label"]: z["value"] for z in result["details"]}
        assert stats["Yuel · Eye of the Sparrow · Activations per use"] == n
        assert ("Yuel · Moonrise · Supplemental cap" in stats) == (n == 2)
        assert stats["Listed skill hits"] >= stats["Window target"] == 10
        assert stats["Verified actions within window"] is None
    print("Fire v2 / paired / enhanced / Foxflame", *map(frontline, [before, base, enhanced, active]))
    r["inventory"]["front"][yuel] = 4
    rejected(lambda: compile_request(r), "four-star limit")
    r["inventory"]["front"][yuel] = 5
    r["context"]["raid"] = "different"
    rejected(lambda: compile_request(r), "Stale encounter")
    r = inventory("earth")
    job = "100301_sw"
    r["inventory"]["jobs"] = [j for j in r["inventory"]["jobs"] if j["id"] == job]
    r["mastery"] = {job: dict(master_level=30, enhancement_confirmed=True)}
    assert [z["value"] for z in build(r)["details"] if "Full Arsenal III" in z["label"]] == [20, 10]
    r["unlocked"][job].remove(job + ":s1")
    rejected(lambda: compile_request(r), "No confirmed class package")

    r = inventory("dark")
    owner, target = "3040536000", "3040094000"
    r["inventory"]["front"] = dict.fromkeys([owner, target, "3040063000", "3040209000"], 3)
    assert "No supported" in decline(dict(r, version=2))
    r["mode"] = "manual"
    state = dict(target_id=target, causal_intervention=4)
    r["context"] = dict(raid=r["raid"], actors={owner: state})
    for slot in [None, "1a", "2a"]:
        state["selected_slot"] = slot
        assert "No supported" in decline(r)
    state["selected_slot"] = "3a"
    result = build(r)
    assert frontline(result) == ["Veight", "Ferry", "Orologia"] and result["strategy"] == "Charge Attack"
    assert [s["skill"] for s in result["evidence"] if s.get("skill", "").endswith("Motus")] == ["Certus Motus"]
    stats = {z["label"]: z["value"] for z in result["details"]}
    assert stats["Buff removal tools"] == 3 and stats["Verified actions within window"] is None
    print("Dark decline ->", frontline(result), result["class"], result["strategy"])
    for invalid in [dict(mode="full_auto"), dict(ca=False)]:
        rejected(lambda: compile_request(dict(r, **invalid)), "manual choice")
    for invalid in [dict(causal_intervention=3), dict(target_id=owner), dict(target_id="absent")]:
        bad = copy.deepcopy(r)
        bad["context"]["actors"][owner].update(invalid)
        rejected(lambda: compile_request(bad), "manual choice")


def main():
    if not __debug__:
        raise RuntimeError("Assertions required")
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("binary", "root", "controls"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--runs", type=int, default=100)
    args = parser.parse_args()
    assert args.runs > 0
    d21.verify(args.pack, d21.PACK_SHA)
    print("pack SHA-256", d21.PACK_SHA)
    data = m.load(args.root)
    fixtures = json.loads(d21.verify(args.root / "d24-checkpoint/fixtures.json", m.FIXTURES))
    for source in data["public_sources"].values():
        d21.verify(args.root / "d24-public" / source["file"], source["sha256"])
    bundles = equipment.load(args.root)
    directory = args.root / "d21-final"
    evidence = json.loads(d21.verify(directory / "evidence.json", p.EVIDENCE))
    controls = json.loads((args.controls / "controls.json").read_bytes())["elements"]
    with closing(sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        def inventory(el):
            return dict(scenario(db, el, controls[el], bundles, evidence), version=3)

        def compile_request(r):
            return p.resolve(db, evidence, r, bundles, data)[0]

        def build(r, runs=0):
            return prepared(args, db, evidence, bundles, r, runs, data)

        def decline(r):
            return p.build(args.binary, args.pack, directory, r, bundles, data)["Err"]

        for el, digest in FROZEN.items():
            assert fingerprint({k: controls[el][k] for k in ("raid", "inputs", "results", "locked_probe")}) == digest
        paired(fixtures, compile_request, inventory)
        selection(inventory, build, decline, compile_request)
        for el in FROZEN:
            r = inventory(el)
            r["inventory"]["locked_subs"] = []
            result = build(r, args.runs)
            assert any(" #2]" in label for label in result["weapons"])
            assert len(result["weapons"]) == 10 and len(result["summons"]) == 8


if __name__ == "__main__":
    main()
