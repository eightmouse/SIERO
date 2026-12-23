"""Replay the P3 engine on the shared D1 pack. See docs/p4-contracts.md."""
import argparse
import copy
import hashlib
import json
import math
import sqlite3
import subprocess
from contextlib import closing
from pathlib import Path

from pipeline.tools.check_scaling import FIXTURES, execute, fixture

PACK = "f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6"
REPORT = "03343f52807ef9be6f8b73d2b0e70814de37f15df40c75d17a6b09943a32264d"
FIXTURE_BUNDLE = "2447cb6dac251819d9c1d2d70276f7002a81bf09f3336f0124b46c4d6ac3d03c"
SERIES = "series_outside_reviewed_rules"
LOCKED = "Unavailable or duplicate locked weapon"
# Includes inventory inputs, complete responses and per-ID outcomes. Timings are excluded.
FROZEN = {
    "dark": "5f6ab4911b61bf68999af10ea0c98a8abc10f20125a8798a867ebd7bd0acd0d8",
    "earth": "52feb57818a66c6d402f4883821162e9b842ca3a14a4c3529748eb6fa4e5a714",
    "fire": "dcd25fd703924cde0dece90b40de3c3f267cb4037f32da353169bc1da51b02b9",
    "light": "6dcf924402af2a5b0cce7d1a3772cb756db51e7e52fdd166024e860fb6606a28",
    "water": "741899cb33e9475b0838812e6910860287a1504754d3f131722d0e0067373d16",
    "wind": "4ffb2c89363e196907004a33b3a0e51d44f51b099dc944848b4724946291d3ed",
}


# Successor response fingerprints only. FROZEN remains the input to P4.1 through P4.4.
# P5.3 changed numbers, and in some teams a weapon: Stamina is a factor of its own and no part of the
# ATK totals, skills count only where their text lets them, the ATK of Voltage and Wrath adds up, and
# Small Stamina skills have their published value above skill level 10. Boosts for Primal characters
# reach only them and the MC, and boosts that come with damage at battle start don't count. Only the
# teams in CORRECTED rank lower than before.
# docs/p5-contract.md lists the changes.
SEARCH_53 = {
    "dark": "c4c1d54db28dba1d03efb1a26eddcfb5da93fda8098e06fff28da43c944d3485",
    "earth": "c17b5daf887d40141d4c0145052c0216e0df20abdb32ecbdf824672ead0f6d7c",
    "fire": "cea268229ef6a4f58b1185ea0e04f4fde6d2c68d4b9de888b5bb0bc1d8956fae",
    "light": "e49aef2ff2d66bf9f64cada0d4d6e7ef60b048b1b740be167a8b3b6a4d58e5bc",
    "water": "e3d2cc165eebb1d424754fa97e93740d2f738b54a62ef533f74a0fe7a2f8b56d",
    "wind": "31d72b4a9fbde58015236297a10a8ddcbf28c51519e99c5abf6996c0af8bb6b0",
}


# These teams owed their rank to boosts that the skill texts don't give everyone, or that come with
# damage at battle start. The damage number is pinned here. The second and third keep it and lose only
# max HP, by the 10% cut of Ancient Cortana.
CORRECTED = {
    ("dark", "mixed"): 133108176,
    ("dark", "no_ca"): 128369796,
    ("dark", "pilot"): 66963900,
    ("wind", "alternate_main"): 151946255,
    ("wind", "expanded"): 151946255,
    ("wind", "mixed"): 116060719,
}


def fingerprint(data):
    # Modifier summation order can change the last binary digits between processes.
    # Retain raw values in the report and keep zero distinct from tiny contributions.
    snapshot = copy.deepcopy(data)
    for answer in snapshot["results"].values():
        for stat in answer.get("Ok", {}).get("details", []):
            if isinstance(stat["value"], float):
                stat["value"] = float(format(stat["value"], ".12g"))
    return hashlib.sha256(json.dumps(snapshot, sort_keys=True, allow_nan=False).encode()).hexdigest()


def verify(path, expected):
    actual = hashlib.sha256(path.read_bytes()).hexdigest()
    if actual != expected:
        raise ValueError(f"{path}: expected SHA-256 {expected}, got {actual}")


def evidence(pack, d1):
    verify(pack, PACK)
    verify(d1 / "report.json", REPORT)
    verify(d1 / "fixtures.json", FIXTURE_BUNDLE)
    report = json.loads((d1 / "report.json").read_bytes())
    bundle = json.loads((d1 / "fixtures.json").read_bytes())
    assert report["pack_sha256"] == PACK and all(report[k] == v for k, v in bundle.items())
    assert len(bundle["fixtures"]) == 82
    return report


def weapon(uid, item, stage):
    return dict(uid=uid, id=item, uncap=stage, skill_level=10 + 5 * max(0, min(stage, 6) - 3))


def probe(small, rows, run):
    # Change a single locked sub. The example checks that every successful team
    # actually contains the physical copy and satisfies the remaining locks.
    def forced(item, row):
        replacement = weapon(small["locked_subs"][0], item, row["max_uncap"])
        assert small["weapons"][0]["uid"] == replacement["uid"]
        return dict(small, weapons=[replacement, *small["weapons"][1:]])

    answers = run([(forced(i, r), True, False, 0) for i, r in rows.items()])
    outcomes = {}
    for item, (answer, _) in zip(rows, answers, strict=True):
        if "Ok" in answer:
            assert item in [w["id"] for w in answer["Ok"]["selections"]["weapons"][1:]]
            outcomes[item] = "built"
        else:
            # A later search refusal is not proof that a copy failed eligibility.
            assert answer["Err"] == LOCKED, (item, answer)
            outcomes[item] = "rejected_lock"
    return outcomes


def scenarios(db, element, small, rows):
    # Reproduce the pilot's summon cap. This does not resolve source progression.
    wide = copy.deepcopy(small)
    wide["front"] = {i: s for i, s in db.execute(
        "SELECT id,max_uncap FROM characters WHERE rarity='SSR' AND element=? ORDER BY id",
        (element,)) if i not in small["reserves"]}
    wide["locked_subs"] = []
    wide["weapons"] = [weapon(n, i, r["max_uncap"]) for n, (i, r) in enumerate(rows.items(), 1)]
    wide["summons"] = dict(db.execute(
        "SELECT id,min(max_uncap,5) FROM summons WHERE rarity='SSR' AND element=? AND atk_max>0 ORDER BY id",
        (element,)))
    del wide["summons"][wide["support"]]
    used = set(wide["fixed_subs"] + wide["sub_options"] + wide["mains"])
    # Ensure the second main can be tested independently as well.
    if len(wide["mains"]) == 1:
        main = next(i for i, in db.execute(
            """SELECT id FROM summons WHERE element=? AND rarity='SSR' AND atk_max>0
               AND EXISTS (SELECT 1 FROM effects WHERE source_kind='summon_aura'
               AND source_id=summons.id||':main' AND stat IN ('atk','aura_boost')
               AND (condition IS NULL OR condition='element:'||summons.element))
               ORDER BY atk_max DESC,id""", (element,)) if i in wide["summons"] and i not in used)
        wide["mains"].append(main)
        used.add(main)
    wide["sub_options"].append(next(i for i in wide["summons"] if i not in used))
    mixed = copy.deepcopy(wide)
    for i in sorted(mixed["front"])[::3]:
        mixed["front"][i] -= 1
    for w in mixed["weapons"][::3]:
        w["skill_level"] -= 1
    mixed["summons"][mixed["sub_options"][-1]] -= 1

    lower = copy.deepcopy(small)
    lower["weapons"][0]["skill_level"] -= 1
    partial = copy.deepcopy(small)
    partial["weapons"][0] = weapon(1, partial["weapons"][0]["id"], partial["weapons"][0]["uncap"] - 1)
    reserve = copy.deepcopy(small)
    reserve["reserves"][next(iter(reserve["reserves"]))] -= 1
    stone = copy.deepcopy(small)
    stone["summons"][stone["fixed_subs"][0]] -= 1
    option = next(i for i, r in rows.items() if "selectable_skill_slots" in r["data_gate_reasons"])
    unknown = copy.deepcopy(small)
    unknown["weapons"][0] = weapon(1, option, rows[option]["max_uncap"])
    return dict(pilot=small, no_ca=small, lower_skill=lower, lower_uncap=partial,
                lower_reserve=reserve, lower_summon=stone, unknown_option=unknown,
                alternate_main=dict(wide, mains=wide["mains"][1:]), mixed=mixed, expanded=wide)


def measure(binary, facts, pack, db, report, element, runs):
    if element == "water":
        raid = "atum-impossible"
        raw = subprocess.check_output([binary, facts, pack, "--fixture"], encoding="utf-8")
        small = json.loads(raw.splitlines()[1])
    else:
        raid, _, small, _ = fixture(db, element)

    def run(cases):
        return execute(binary, facts, pack, element, [(inv, raid, *flags) for inv, *flags in cases])

    rows = {i: r for i, r in sorted(report["equipment"].items())
            if r["element"] == element and r["rarity"] == "SSR"}
    outcomes = probe(small, rows, run)
    inputs = scenarios(db, element, small, rows)
    budgets = {"mixed": 100_000, "expanded": 250_000}
    declines = dict(lower_skill=LOCKED, lower_uncap=LOCKED, unknown_option=LOCKED,
                    lower_reserve="Need two confirmed reserves for this format",
                    lower_summon="Missing locked summon or unsupported stage")
    cases = [(inv, name != "no_ca", bool(inv["locked_subs"]), runs if name in budgets else 0)
             for name, inv in inputs.items()]
    results, timings = {}, {}
    for name, (answer, times) in zip(inputs, run(cases), strict=True):
        if name in declines:
            assert answer == {"Err": declines[name]}, (element, name, answer)
        else:
            assert "Ok" in answer, (element, name, answer)
        results[name] = answer
        assert len(times) == (runs if name in budgets else 0)
        if times:
            times.sort()
            p95 = times[math.ceil(.95 * runs) - 1]
            timings[name] = dict(calls=runs, p50_us=times[(runs - 1) // 2], p95_us=p95,
                                 evaluated=answer["Ok"]["evaluated"])
            if runs >= 100:
                assert p95 <= budgets[name], (element, name, p95)
    for item, row in rows.items():
        assert (outcomes[item] == "built") == (not row["data_gate_reasons"]), (element, item)
    basic = sum(not row["data_gate_reasons"] for row in rows.values())
    assert basic == report["six_elements"][element]["weapons_passing_basic_data_gates_upper_bound"]
    queue = {i: r["series"] for i, r in rows.items() if r["data_gate_reasons"] == [SERIES]}
    assert all(outcomes[i] == "rejected_lock" for i in queue)
    mixed = inputs["mixed"]
    selected = results["mixed"]["Ok"]["selections"]
    for actor in selected["characters"][:3]:
        i = actor["id"]
        assert mixed["front"][i] == inputs["expanded"]["front"][i]
    copies = {w["id"]: w for w in mixed["weapons"]}
    for w in selected["weapons"]:
        item = copies[w["id"]]
        assert item == weapon(item["uid"], item["id"], item["uncap"])
    assert selected["summons"][-1]["id"] != mixed["sub_options"][-1]
    data = dict(raid=raid, inputs=inputs, results=results, locked_probe=outcomes)
    digest = fingerprint(data)
    print(element, len(rows), basic, list(outcomes.values()).count("built"), len(queue), digest, timings, flush=True)
    return dict(**data, digest=digest, series_only=queue, timings=timings)


def main():
    if not __debug__:
        raise RuntimeError("P4 controls require Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("d1", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--pack", type=Path, default=Path("pipeline/out/game.sqlite"))
    parser.add_argument("--runs", type=int, default=100)
    parser.add_argument("--baseline", type=Path, help="Compare P4.4.1 against the original P4.0 controls directory")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    pack = args.pack.resolve()
    report = evidence(pack, args.d1)
    print("pack SHA-256", PACK, "D1 build", report["built_at"])
    args.out.mkdir(parents=True, exist_ok=False)
    facts = args.out / "facts.json"
    with closing(sqlite3.connect(pack.as_uri() + "?mode=ro", uri=True)) as db:
        raw = db.execute("SELECT value FROM meta WHERE key='composition'").fetchone()[0]
        assert json.loads(raw)["built_at"] == report["built_at"]
        facts.write_text(raw, encoding="utf-8")
        print("element SSR basic built series_only control_sha256 warm_timings")
        results = {el: measure(args.binary.resolve(), facts, pack, db, report, el, args.runs)
                   for el in ("water", *FIXTURES)}
    verify(pack, PACK)
    grand = {el: [i for i, series in data["series_only"].items() if series == "grand"]
             for el, data in results.items()}
    assert all(grand.values()) and sum(map(len, grand.values())) == 46
    controls = dict(pack_sha256=PACK, d1_report_sha256=REPORT, fixture_sha256=FIXTURE_BUNDLE,
                    grand_review_first=grand, elements=results)
    (args.out / "controls.json").write_text(json.dumps(controls, indent=2, sort_keys=True), encoding="utf-8")
    actual = {el: data["digest"] for el, data in results.items()}
    if args.baseline:
        previous = json.loads((args.baseline / "controls.json").read_bytes())["elements"]
        for el, digest in FROZEN.items():
            old, new = previous[el], results[el]
            assert fingerprint({k: old[k] for k in ("raid", "inputs", "results", "locked_probe")}) == digest
            for key in ("raid", "inputs", "locked_probe"):
                assert new[key] == old[key], (el, key)
            for name, answer in old["results"].items():
                candidate = new["results"][name]
                if "Ok" in answer:
                    new_rank, old_rank = candidate["Ok"]["priority"], answer["Ok"]["priority"]
                    if (el, name) in CORRECTED:
                        assert new_rank[:9] == old_rank[:9] and new_rank[9] == CORRECTED[el, name] <= old_rank[9], (el, name)
                    else:
                        assert new_rank >= old_rank, (el, name)
                    assert not any("Search limit reached" in s for s in candidate["Ok"]["limits"])
                else:
                    assert candidate == answer, (el, name)
    expected = SEARCH_53 if args.baseline else FROZEN
    assert actual == expected, [el for el in actual if actual[el] != expected.get(el)]


if __name__ == "__main__":
    main()
