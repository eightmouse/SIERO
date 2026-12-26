"""Checks Grand weapons, stated sword skills and staged summons in personal teams on the real catalog.

    python -B -m pipeline.tools.check_p53 target/release/examples/recommend <pack>

The expected numbers are written out here and not read from the engine's data files. Every
supported encounter runs with one copy or more of every SSR item and the pieces in question locked.
"""
import argparse
import sqlite3
from collections import Counter
from pathlib import Path

import json

from .check_p51c import JOBS, KINDS, RAIDS, equipment, run

# A Grand weapon per element, and its effects at skill levels 10 and 15.
GRAND = {
    "fire": ("1040502500", [("atk", 17, 22), ("critical_rate", 5, 6.5), ("double_attack_rate", 3.5, 5)]),
    "water": ("1040004600", [("atk", 17, 22), ("double_attack_rate", 2.5, 3.5), ("triple_attack_rate", 2.5, 3.5)]),
    "earth": ("1040504300", [("atk", 10, 12), ("atk", 17, 22), ("triple_attack_rate", 1.35, 2)]),
    "wind": ("1040108200", [("atk", 10, 12), ("atk", 17, 22), ("hp", 10, 12)]),
    "light": ("1040404300", [("atk", 17, 22), ("double_attack_rate", 2.5, 3.5), ("triple_attack_rate", 2.5, 3.5)]),
    "dark": ("1040008700", [("atk", 10, 12), ("atk", 17, 22), ("critical_rate", 2, 3)]),
}
ELEMENTS = list(GRAND)
# The Omega summon of each element at 4 stars and level 150, borrowed at 3 stars.
OMEGA = {"fire": "Colossus Omega", "water": "Leviathan Omega", "earth": "Yggdrasil Omega",
         "wind": "Tiamat Omega", "light": "Luminiera Omega", "dark": "Celeste Omega"}
DOMAINS = {"atk": "normal_atk", "hp": "hp", "critical_rate": "critical_rate",
           "double_attack_rate": "double_attack_rate", "triple_attack_rate": "triple_attack_rate"}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("binary", type=Path)
    parser.add_argument("pack", type=Path)
    args = parser.parse_args()
    db = sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True)
    facts = json.loads(db.execute("SELECT value FROM meta WHERE key='composition'").fetchone()[0])
    unlocked = [s["source"] for j, names in JOBS.items()
                for s in facts["classes"][j]["own"] + [facts["classes"][j]["options"][n] for n in names]]
    one = [dict(kind=k, id=i, changes={}) for k, t in KINDS.items() for i, in db.execute(
        f"SELECT id FROM {t} WHERE rarity='SSR'{' AND weapon_type<>' + repr('boost') if k == 'weapon' else ''} ORDER BY id")]
    cases, about = [], []
    for el, raid in RAIDS:
        atma, ultima = (str(first + 100 * ELEMENTS.index(el)) for first in (1040011300, 1040011900))
        omega, = db.execute("SELECT id FROM summons WHERE name=? AND element=? AND rarity='SSR'", (OMEGA[el], el)).fetchone()
        grand = GRAND[el][0]
        copies = [c for c in one if c["id"] not in (grand, atma, ultima, omega)]
        copies += [dict(kind="weapon", id=grand, changes=dict(uncap=4, level=150, skill_level=n)) for n in (10, 15)]
        copies += [dict(kind="weapon", id=i, changes={}) for i in (atma, ultima)]
        copies += [dict(kind="summon", id=omega, changes=dict(uncap=4, level=150))]
        uid = sum(c["kind"] == "weapon" for c in copies) - 3
        low, high, small, big = range(uid, uid + 4)
        skills = {small: {"1": "a3"}, big: {"1": "a1", "2": "a4", "3": "a3"}}
        for name, locked, stated in (("grand", [low, high], {}), ("sword", [big], skills), ("free", [], skills), ("silent", [], {})):
            about.append((el, raid, name, locked, (low, high, small, big), omega))
            cases.append(dict(copies=copies, request=dict(
                raid=raid, plan="auto", progression="current", unlocked=unlocked, sub_aura_slots=True, support=dict(id=omega, uncap=3),
                jobs=[dict(id=j, skills=s) for j, s in JOBS.items()], required_weapons=locked,
                weapon_skills={str(k): v for k, v in stated.items()})))
    answers = run(args.binary, args.pack, cases, 5)
    chosen, times = Counter(), []
    for (el, raid, name, locked, (low, high, small, big), omega), found in zip(about, answers, strict=True):
        where, times = (raid, name), times + found["times"]
        assert "Ok" in found["answer"], (where, found["answer"]["Err"]["reason"])
        build = found["answer"]["Ok"]["build"]
        weapons, effects = build["selections"]["weapons"], build["evaluation"]["effects"]
        uids = [int(w["copy_uid"]) for w in weapons]
        assert len(set(uids)) == 10 and set(locked) <= set(uids), where
        swords = {small, big} & set(uids)
        # A copy without stated skills can be used since 25 December, with skills SIERO assumes and names.
        assert len(swords) <= 1, where

        def of(uid):
            return [e for e in effects if e["source"]["kind"] == "weapon" and e["source"]["position"] == uids.index(uid)]

        if name == "grand":
            for uid, column in ((low, 1), (high, 2)):
                seen = sorted((e["domain"], e["stated"]["value"]) for e in of(uid))
                assert seen == sorted((DOMAINS[row[0]], row[column]) for row in GRAND[el][1]), (where, seen)
                assert all(e["source"]["ability"] for e in of(uid)), where
        if name == "sword":
            seen = sorted((e["domain"], e["stated"]["value"], e["status"], e["counted"]) for e in of(big))
            # The main character's class uses sabres. Amplified damage counts since 25 December.
            assert seen == [("chain_burst_cap", 50, "unsupported", None), ("damage_amplified", 25, "active", 25),
                            ("specialty_atk", 35, "active", 35), ("specialty_hp", 20, "active", 20)], (where, seen)
        # The borrowed Omega summon at 3 stars lends its 100% and no stats, whatever the owned copy has.
        lent = [e for e in effects if e["source"]["kind"] == "support_summon"]
        assert [(e["domain"], e["stated"]["value"]) for e in lent] == [("omega_skill_boost", 100)], (where, lent)
        summons = [s["id"] for s in build["selections"]["summons"]]
        rows = {r["label"]: r["value"] for r in build["details"]}
        if omega not in summons[:1] + summons[2:6]:
            pieces = [("weapons", w["id"]) for w in weapons] + [("summons", s) for n, s in enumerate(summons) if n in (0, 2, 3, 4, 5)]
            # Everything is owned at its highest stars, up to 5. The Grand weapons are at 4.
            stage = {(t, i): 4 if i == GRAND[el][0] else min(5, db.execute(f"SELECT max_uncap FROM {t} WHERE id=?", (i,)).fetchone()[0])
                     for t, i in pieces}
            assert [rows["Equipment ATK"], rows["Equipment HP"]] == equipment(db, stage, pieces), where
        chosen[name, "teams"] += 1
        chosen[name, "with a sword"] += bool(swords)
        chosen[name, "with a Grand weapon"] += any(w["id"] in {g for g, _ in GRAND.values()} for w in weapons)
        chosen[name, "own Omega summon as main"] += summons[0] == omega
    for (name, what), n in chosen.items():
        print(f"{name}: {n} {what}")
    times.sort()
    print(f"p95 {times[int(len(times) * .95)] / 1000:.1f} ms over {len(times)} answers")


if __name__ == "__main__":
    main()
