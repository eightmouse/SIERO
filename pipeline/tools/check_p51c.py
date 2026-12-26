"""Checks personal recommendations on the real catalog, from registered copies to the team.

    cargo build --locked --release -p siero-core --example resolve --example recommend
    python -B -m pipeline.tools.check_p51c target/release/examples <evidence root> <pack> [--runs 3]

The evidence root holds d21-final and d23-checkpoint. Seven encounters, three strategies and
several Inventories run without an app or a player's file. Teams are checked here again from the
pack and the D2.1 and D2.3 evidence, not from what the engine says about itself. This covers
legality, evidence and the time limits, which need a quiet computer. It doesn't measure
how good a team is.
"""
import argparse
import json
import random
import re
import shutil
import sqlite3
import subprocess
import tempfile
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from math import isclose, prod
from pathlib import Path

from ..siero_pipeline import d21
from ..siero_pipeline import progression as oracle

# Element, encounter and a lent summon whose main aura is plainly stated.
RAIDS = [("fire", "tiamat-aura-omega-impossible"), ("water", "atum-impossible"), ("water", "colossus-ira-omega-impossible"),
         ("earth", "leviathan-mare-omega-impossible"), ("wind", "yggdrasil-arbos-omega-impossible"),
         ("light", "celeste-ater-omega-impossible"), ("dark", "luminiera-credo-omega-impossible")]
JOBS = {"100301_sw": ["Armor Break II", "Rage IV", "Dispel"], "150301_sw": ["Unpredictable", "Bleak Disorder", "Dispel"]}
# The accepted p95 in ms: P5.1 for the first two, and since 2026-12-26 for a team as the app asks for it, with the
# class and the support summon picked too. Every answer counts, Celeste on Charge Attack included.
PICKED = "everything, class and support picked"
LIMITS = {"everything": 250, "mixed": 100, PICKED: 1000}
# That case is an accepted, temporary exception at 1.5 to 1.6 s. A p95 hardly shows it, so its median is held here.
# The number is a guard, about a tenth above the slowest answer measured, and no requirement.
SLOW_CASE, SLOW_LIMIT = ("celeste-ater-omega-impossible", "charge"), 1800
STRATEGIES = {"auto": {"Charge Attack", "Normal Attack"}, "charge": {"Charge Attack"}, "normal": {"Normal Attack"}}
KINDS = {"character": "characters", "weapon": "weapons", "summon": "summons"}


def run(binary, pack, cases, runs=1):
    out = subprocess.run([binary, pack, str(runs)], input=json.dumps(cases), capture_output=True, encoding="utf-8")
    if out.returncode:
        raise SystemExit(out.stderr[-2000:])
    return [json.loads(line) for line in out.stdout.splitlines()]


def teamless(asked, answer, elements):
    """Why this answer to (encounter, strategy, copies) is no complete team for that request, or None. A refusal is
    quick, so its time says nothing about generating a team."""
    raid, plan, copies = asked
    team, request = answer["team"], answer["personal"]["request"]
    if team is None or answer["refusal"] is not None:
        return "refused"
    if (team["raid_id"], request["raid"]) != (raid, raid) or team["element"] != dict((r, e) for e, r in RAIDS)[raid]:
        return "another encounter"
    if request["plan"] != plan or team["strategy"] not in STRATEGIES[plan]:
        return "another strategy"
    chosen, owned = team["selections"], {k: Counter(c["id"] for c in copies if c["kind"] == k) for k in KINDS}
    support = answer["personal"]["support"]
    # With every item owned nothing may stay open except the sub aura slots.
    if len(chosen["characters"]) != 5 or len(chosen["weapons"]) != 10 or len(chosen["summons"]) < 6 or not team["evaluated"]:
        return "an incomplete team"
    if not support or chosen["summons"][1]["id"] != support["id"] or answer["personal"]["package"]["class"]["id"] != team["class_id"]:
        return "no class or support summon picked"
    used = dict(character=chosen["characters"], weapon=chosen["weapons"], summon=chosen["summons"][:1] + chosen["summons"][2:])
    if any(Counter(p["id"] for p in used[k]) - owned[k] for k in KINDS) or any(elements[p["id"]] != team["element"] for p in used["character"]):
        return "items that can't be used"


def stats(db, table, i, uncap):
    """ATK and HP at these stars, if the catalog has values per star."""
    if db.execute("SELECT 1 FROM sqlite_master WHERE name='equipment_stats'").fetchone():
        return db.execute("SELECT atk,hp FROM equipment_stats WHERE kind=? AND id=? AND uncap=? AND atk IS NOT NULL", (table[:-1], i, uncap)).fetchone()


def equipment(db, pieces):
    """ATK and HP of (table, id, stars) together, read from the catalog alone. Without values per star it has only
    those of the highest one."""
    rows = [stats(db, *p) or db.execute(f"SELECT atk_max,hp_max FROM {p[0]} WHERE id=?", (p[1],)).fetchone() for p in pieces]
    return [sum(r[0] for r in rows), sum(r[1] for r in rows)]


def auras(folder, root, pack, db):
    """Every credited summon effect against the clauses D2.3 separated with its own parser."""
    evidence = json.loads((root / "d23-checkpoint" / "evidence.json").read_text(encoding="utf-8"))["summons"]
    copies = [dict(kind="summon", id=i, changes={}) for i, in db.execute("SELECT id FROM summons WHERE rarity='SSR' ORDER BY id")]
    out = subprocess.run([folder / "resolve", pack], input=json.dumps(copies), capture_output=True, encoding="utf-8", check=True)
    kinds = {("atk", "elemental"): {"elemental atk"}, ("atk", "normal"): {"allies' normal atk"},
             ("hp", "normal"): {"allies' hp", "hp"}, ("aura_boost", "normal"): {"weapon skill boost"},
             ("aura_boost", "omega"): {"weapon skill boost"}}
    counts, review = Counter(), []
    for asset in json.loads(out.stdout)["assets"]:
        i, state = asset["candidate"]["item_id"], asset["state"]
        if "resolved" not in state:
            continue
        if "Err" in state["resolved"]["current"]:
            # The twelve by stage have no values without their stars and level.
            counts["summons without a stage"] += 1
            continue
        for role in ("main", "sub"):
            aura = state["resolved"]["current"]["Ok"]["mechanics"]["summon"][role]
            clauses = [c for p in evidence[i]["profiles"] for a in p["aura_fields"].values() if a["role"] == role
                       for c in a["clauses"]]
            counts["withheld"] += len(aura["withheld"])
            for b in aura["effects"]:
                counts["credited"] += 1
                word = {"atk": "ATK", "hp": "HP", "damage_cap": "damage cap", "aura_boost": "weapon skills",
                        "advantage": "damage"}[b["stat"]]
                same = [c for c in clauses if word in (c["raw"] or "") and re.search(rf"(?<!\d){b['value']:.0f}% boost", c["raw"], re.I)]
                fits = [c for c in same if c["status"] == "source_stated" and c["kind"] in kinds.get((b["stat"], b["group"]), ())]
                element = (b["condition"] or "").removeprefix("element:").removesuffix(";advantage")
                if any(not c["conditions"] and c["value"] == b["value"] and c["recipient_element"] in (None, element) for c in fits):
                    counts["credited, D2.3 agrees"] += 1
                elif any(c["conditions"] for c in fits) or not same:
                    raise SystemExit(f"{i} {role}: {b} has no unconditional clause in D2.3")
                else:
                    counts["credited, D2.3 left open"] += 1
                    review.append(re.sub("Fire|Water|Earth|Wind|Light|Dark", "X", re.sub(r"\d+", "N", same[0]["raw"])))
    print("Summon effects:", dict(counts))
    for text, n in Counter(review).most_common():
        print(f"  read here, open in D2.3: {n} x {text}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("pack", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    db = sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True)
    auras(args.folder, args.root, args.pack, db)
    evidence = json.loads(d21.verify(args.root / "d21-final" / "evidence.json", oracle.EVIDENCE))
    facts = json.loads(db.execute("SELECT value FROM meta WHERE key='composition'").fetchone()[0])
    sources = defaultdict(list)
    for row in evidence["ability_candidates"]["character_skills"]:
        i, kind, ix, _ = row["legacy_key"]
        sources[f"{i}:{kind}:{ix}"].extend(row["candidates"])
    items = {k: {r[0]: r for r in db.execute(f"SELECT id,element,rarity,max_uncap{',weapon_type' if k == 'weapon' else ''} FROM {t}"
                                             f" WHERE rarity='SSR'{' AND weapon_type<>' + repr('boost') if k == 'weapon' else ''} ORDER BY id")}
             for k, t in KINDS.items()}
    dark_opus = {i for i, in db.execute("SELECT id FROM weapons WHERE series='dark opus'")}
    unlocked = [s["source"] for j, names in JOBS.items()
                for s in facts["classes"][j]["own"] + [facts["classes"][j]["options"][n] for n in names]]
    friend = {}
    for el in {e for e, _ in RAIDS}:
        # The pack holds some Omega summons only transcended, which isn't supported. Then a plain elemental aura.
        best = db.execute("SELECT s.id,s.max_uncap FROM summons s JOIN effects e ON e.source_kind='summon_aura' AND e.source_id=s.id||':main'"
                          " WHERE s.rarity='SSR' AND s.element=? AND s.max_uncap<6 AND (e.modifier_group='omega' OR s.aura LIKE '%% Elemental ATK.%'"
                          " AND e.modifier_group='elemental' AND s.aura NOT LIKE '%(%')"
                          " ORDER BY e.modifier_group='omega' DESC,json_extract(e.value_json,'$.value') DESC,s.id", (el,)).fetchone()
        friend[el] = dict(id=best[0], uncap=best[1])
        print("Lent summon,", el, *db.execute("SELECT name,max_uncap,substr(aura,1,60) FROM summons WHERE id=?", (best[0],)).fetchone())

    def inventory(style, el, rng):
        copies = []
        for kind, table in items.items():
            for i, row in table.items():
                n = 1 if kind == "character" else rng.randint(1, 2)
                if style == "few" and (row[1] != el or rng.random() > 0.05):
                    continue
                if style in ("half", "mixed") and rng.random() > 0.5:
                    continue
                for _ in range(n):
                    changes = {}
                    if style == "mixed" and rng.random() < 0.6:
                        changes["uncap"] = rng.randint(min(row[3], 5) - 1, min(row[3], 5))
                        if kind == "weapon" and rng.random() < 0.5:
                            changes["skill_level"] = rng.randint(1, 10)
                        if row[3] == 6 and changes["uncap"] == 5 and rng.random() < 0.5:
                            changes["transcendence"] = rng.choice(["none", "started", 5])
                    copies.append(dict(kind=kind, id=i, changes=changes))
        return copies

    labels, cases = [], []
    for el, raid in RAIDS:
        for style in ("everything", "half", "mixed", "few"):
            copies = inventory(style, el, random.Random(f"{raid} {style}"))
            for plan in ("auto", "charge", "normal"):
                for progression in ("obtainable", "current"):
                    if style != "mixed" and progression == "current":
                        continue
                    labels.append((el, raid, style, plan, progression, copies))
                    cases.append(dict(copies=copies, request=dict(
                        raid=raid, plan=plan, progression=progression, unlocked=unlocked, sub_aura_slots=True, support=friend[el],
                        jobs=[dict(id=j, skills=s) for j, s in JOBS.items()])))
    answers = run(args.folder / "recommend", args.pack, cases, args.runs)
    app_cases = [(raid, plan, copies) for _, raid, style, plan, _, copies in labels if style == "everything"]
    ask = lambda asked, runs: run(args.folder / "recommend", args.pack, [
        dict(copies=copies, wish=dict(raid=raid, plan=plan, progression="obtainable", sub_aura_slots=True, available={}))
        for raid, plan, copies in asked], runs)
    app_answers = ask(app_cases, args.runs)
    app_times = [found["times"] for found in app_answers]
    elements = dict(db.execute("SELECT id,element FROM characters"))
    check = lambda asked, found: [teamless(a, f["answer"], elements) for a, f in zip(asked, found, strict=True)]
    wrong = [f"{raid} {plan}: {why}" for (raid, plan, _), why in zip(app_cases, check(app_cases, app_answers)) if why]
    if wrong or any(len(times) != args.runs for times in app_times):
        raise SystemExit(f"The app's request gave no complete team, so its times don't count: {wrong}")
    # The other way round: refusals, and teams for another encounter or strategy, must never count as answers.
    no_weapons = [(raid, plan, [c for c in copies if c["kind"] != "weapon"]) for raid, plan, copies in app_cases]
    refused = ask(no_weapons, 1)
    assert check(no_weapons, refused) == ["refused"] * len(app_cases)
    assert check(app_cases[3:] + app_cases[:3], app_answers) == ["another encounter"] * len(app_cases)
    assert set(check([(r, {"auto": "charge", "charge": "normal", "normal": "auto"}[p], c) for r, p, c in app_cases], app_answers)) == {"another strategy"}
    print(f"The app's request gave a complete team in all {len(app_cases)} cases. Without weapons it was refused in all of them, "
          f"in at most {max(f['times'][0] for f in refused) / 1000:.0f} ms, and none of those would count")

    # Community teams must not matter. Remove them and ask again.
    with tempfile.TemporaryDirectory() as tmp:
        bare = Path(tmp) / "game.sqlite"
        shutil.copyfile(args.pack, bare)
        other = sqlite3.connect(bare)
        removed = other.execute("DELETE FROM reference_teams").rowcount
        other.commit()
        other.close()
        # Nothing is timed here, so four processes share it.
        with ThreadPoolExecutor(4) as pool:
            parts = list(pool.map(lambda n: run(args.folder / "recommend", bare, cases[n::4]), range(4)))
        again = [parts[n % 4][n // 4] for n in range(len(cases))]
    assert [a["answer"] for a in answers] == [a["answer"] for a in again], "Recorded teams change the result, or it isn't deterministic"

    tally, reasons, standing, slow = Counter(), Counter(), Counter(), defaultdict(list)
    for (el, raid, style, plan, progression, copies), found in zip(labels, answers, strict=True):
        slow[style].extend(found["times"])
        where = (raid, style, plan, progression)
        result = found["answer"].get("Ok")
        tally[style, progression, "team" if result else "refused"] += 1
        if not result:
            why = found["answer"]["Err"]["reason"]
            assert not any("selected" in a["outcome"] for a in found["answer"]["Err"]["assets"] if isinstance(a["outcome"], dict))
            reasons[style, json.dumps(why)[:150]] += 1
            continue
        # Copy numbers count within a kind, in the order the copies were added.
        by_uid, count = {}, Counter()
        for c in copies:
            count[c["kind"]] += 1
            by_uid[c["kind"], count[c["kind"]]] = c
        build, picked, levels, stage = result["build"], defaultdict(dict), {}, {}
        for a in result["assets"]:
            if not isinstance(a["outcome"], dict):
                continue
            c, sel = a["asset"]["candidate"], a["outcome"]["selected"]
            mine = by_uid[c["kind"], c["uid"]]
            assert mine["id"] == c["item_id"], where
            # Weapons and summons of another element are allowed since 25 December. Characters aren't.
            assert c["kind"] != "character" or items["character"][mine["id"]][1] == el, where
            assert sel["position"] not in picked[c["kind"]], where
            picked[c["kind"]][sel["position"]] = mine["id"]
            standing[progression, sel["standing"]] += 1
            state = a["asset"]["state"]["resolved"]
            top = min(items[c["kind"]][mine["id"]][3], 5)
            low = mine["changes"].get("uncap", top) < top
            transcended = mine["changes"].get("transcendence") not in (None, "none")
            if progression == "current":
                assert sel["standing"] in ("confirmed", "assumed", "lowered"), where
                profile = state["current"]["Ok"]
                if low and c["kind"] != "character":
                    # Since 25 December a copy at 3 or 4 stars counts there, if the catalog has its values.
                    assert profile["uncap"]["value"] == mine["changes"]["uncap"] >= 3, (where, mine)
                    assert stats(db, KINDS[c["kind"]], mine["id"], mine["changes"]["uncap"]), (where, mine)
            else:
                assert not low or sel["standing"] == "upgrade", where
                profile = state["potential"] or state["current"]["Ok"]
            # Since 25 December a transcended character, summon or Dark Opus counts as it was at 5 stars, and the
            # result has to say so. The skills of an unstated Dark Opus are assumed, which its standing puts first.
            assert transcended == ("transcendence_left_out" in profile["limits"]), (where, mine, profile["limits"])
            if transcended:
                opus = c["kind"] == "weapon"
                assert profile["uncap"]["value"] == 5 and (not opus or mine["id"] in dark_opus), (where, mine)
                assert sel["standing"] in ("lowered", "assumed" if opus else "lowered"), (where, mine, sel)
            if items[c["kind"]][mine["id"]][3] == 6 and mine["changes"].get("transcendence") != "none":
                assert sel["standing"] != "confirmed", where
            if c["kind"] == "character":
                levels[mine["id"]] = profile["level"]["value"]
            else:
                stage[c["kind"], sel["position"]] = profile["uncap"]["value"]
        s = build["selections"]
        # Since 25 December a place can stay open, and the result has to name each one. With enough items only the
        # two sub aura slots can, if no summon is left whose sub aura counts.
        sizes = (len(s["characters"]), len(s["weapons"]), len(s["summons"]))
        named = Counter()
        for place in result["open_places"]:
            named[place["kind"]] += place["count"]
        assert sum(named.values()) == 23 - sum(sizes) and all(n <= m for n, m in zip(sizes, (5, 10, 8))), (where, sizes, named)
        assert style == "few" or set(named) <= {"sub_aura"}, (where, named)
        assert s["summons"][1]["id"] == friend[el]["id"] and 1 not in picked["summon"], where
        for kind, key in (("character", "characters"), ("weapon", "weapons"), ("summon", "summons")):
            for n, pick in enumerate(s[key]):
                assert (kind, n) == ("summon", 1) or picked[kind][n] == pick["id"], where
        rows = {r["label"]: r["value"] for r in build["details"]}
        # Ten weapons, the main summon and four stat subs. Not the lent one or the two aura slots.
        pieces = [("weapons", p["id"], stage["weapon", n]) for n, p in enumerate(s["weapons"])]
        pieces += [("summons", p["id"], stage["summon", n]) for n, p in enumerate(s["summons"]) if n in (0, 2, 3, 4, 5)]
        assert [rows["Equipment ATK"], rows["Equipment HP"]] == equipment(db, pieces), where
        combined = prod(1 + rows[k] / 100 for k in (
            "Normal ATK", "Omega ATK", "EX ATK", "Odious ATK", "Elemental ATK", "Stamina", "Enmity (estimate)"))
        assert isclose(rows["Combined ATK modifier"], (combined - 1) * 100, abs_tol=1e-6), where
        names = [p["name"] for p in s["characters"]]
        assert len(set(names)) == len(names) and items["weapon"][s["weapons"][0]["id"]][4] in facts["classes"][build["class_id"]]["weapons"], where
        for e in build["evidence"]:
            if e["kind"] != "skill" or e["actor_id"] in facts["classes"]:
                continue
            i = e["actor_id"]
            entry = oracle.form(evidence["identities"]["characters"][i])
            assert oracle.base_skill(sources[e["source"]], entry["source"], levels[i], e["skill"]), (where, e)
            assert not (sources[e["source"]][0]["source_obtain"]["raw"] or "").startswith("Lvl 100"), (where, e)
    for (style, progression, kind), n in sorted(tally.items()):
        print(f"{style}, {progression}: {n} {kind}")
    for (style, why), n in sorted(reasons.items()):
        print(f"  refused, {style}: {n} x {why}")
    print("Standing of the selected copies:", {" ".join(k): n for k, n in sorted(standing.items())})
    print(f"Same answers without the {removed} recorded teams, and in a second process.")
    slow[PICKED] = [t for times in app_times for t in times]
    late = []
    for style, times in slow.items():
        times.sort()
        p95 = times[int(len(times) * .95)] / 1000
        if p95 > LIMITS.get(style, p95):
            late.append(f"p95 of {p95:.0f} ms, limit {LIMITS[style]} ({style})")
        print(f"{style}: median {times[len(times) // 2] / 1000:.1f} ms, p95 {p95:.1f} ms, worst {times[-1] / 1000:.1f} ms over {len(times)} answers")
    by_case = {(raid, plan): sorted(times) for (raid, plan, _), times in zip(app_cases, app_times, strict=True)}
    slowest = by_case[SLOW_CASE][len(by_case[SLOW_CASE]) // 2] / 1000
    print(f"Of those, {' '.join(SLOW_CASE)}: {', '.join(f'{t / 1000:.0f}' for t in by_case[SLOW_CASE])} ms. The other cases took at most "
          f"{max(times[-1] for case, times in by_case.items() if case != SLOW_CASE) / 1000:.0f} ms")
    if slowest > SLOW_LIMIT:
        late.append(f"median of {slowest:.0f} ms, limit {SLOW_LIMIT} ({' '.join(SLOW_CASE)})")
    if late:
        raise SystemExit("Too slow: " + "; ".join(late))


if __name__ == "__main__":
    main()
