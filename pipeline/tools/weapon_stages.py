"""Write the runtime values of the reviewed Grand weapons and of the Atma and Ultima Swords.

    python -m pipeline.tools.weapon_stages EVIDENCE.json GAME.sqlite crates/siero-core/data/weapon_stages.json [--check]

EVIDENCE is the D2.2 file, pinned by digest. A Grand weapon is taken only if D2.2 resolved every
skill it has at 4 stars and level 150, and the pack agrees on its element, stars, ATK and HP.
D2.2 reviewed the Fire swords. The others are taken when the pack lists the same skills for them,
with the same texts and values. A value the evidence disputes is written as null and a missing one
isn't written. Nothing is interpolated. --check compares instead of writing.
"""
import argparse
import hashlib
import json
import re
import sqlite3
from pathlib import Path

EVIDENCE = "cd8f9224361ef56f079f104e6337749dbcb84308929bd0dd75b5a5064464f25f"
GRID = {"Might": "atk", "HP": "hp", "DA Rate": "double_attack_rate", "TA Rate": "triple_attack_rate", "Critical": "critical_rate"}
SABRE = {"EX Might": "sabre_atk", "HP": "sabre_hp", "DA Rate": "double_attack_rate", "TA Rate": "triple_attack_rate",
         "Stamina": "stamina", "Enmity": "enmity"}
CAPS = {"N.A. DMG Cap": "damage_cap", "Skill DMG Cap": "skill_damage_cap", "C.A. DMG Cap": "ougi_damage_cap",
        "C.B. DMG Cap": "chain_cap", "DMG Cap": "damage_cap", "Heal Cap": "healing", "Elem. Amplify": "damage_amp",
        "Charge Gain": "charge_gain"}
SWORDS = {"atma": ("1040011300", 3, 1), "ultima": ("1040011900", 5, 3)}
ELEMENTS = ("fire", "water", "earth", "wind", "light", "dark")


def points(record, clause):
    """The stated values as (skill level, value), or nothing if the table isn't clear."""
    rows = [r for r in record["table_rows"] if clause["label"] in r["labels"] and r["column_status"] == "aligned"]
    if len(rows) != 1:
        return []
    return [[c["skill_level"], c["value"]] for c in rows[0]["cells"]
            if c["status"] == "source_stated" and c["unit"] == "%" and c.get("skill_level")]


def grand(entry, row):
    name, element, stars, atk, hp = row
    if entry["element"] != element or stars != 4 or entry["progression"]["evo_max"]["raw"] != "4":
        return None
    if (entry["progression"]["atk3"]["raw"], entry["progression"]["hp3"]["raw"]) != (str(atk), str(hp)):
        return None
    slots = {}
    for r in entry["records"]:
        _, slot, unlock = r["legacy_key"]
        if r["kind"] != "weapon_skills" or unlock > 150:
            return None
        if slot not in slots or slots[slot][0] < unlock:
            slots[slot] = (unlock, r)
    skills = []
    for _, (unlock, r) in sorted(slots.items()):
        effects = {}
        for c in r["clauses"]:
            values = points(r, c)
            if (c["label"] not in GRID or c["conditions"] or 15 not in dict(values)
                    or (c["recipient"]["kind"], c["recipient"]["value"]) != ("element", element)
                    or not any(t["raw"] == "|aura_boostable=yes" for t in r["template_claims"])):
                return None
            effects[GRID[c["label"]]] = values
        if not effects or r["coverage"] != "structured_review":
            return None
        skills.append({"name": r["name"], "unlock": unlock, "effects": effects})
    return {"name": name, "element": element, "skills": skills} if skills else None


def option(r):
    """The effects of a selectable skill. None if a value is missing altogether."""
    effects = {}
    for c in r["clauses"]:
        if r["legacy_key"][1] == 1:
            assert (c["recipient"]["kind"], c["recipient"]["value"]) == ("specialty", "sabre")
            values = points(r, c)
            if not values:
                return None
            effects[SABRE[c["label"]]] = values
        else:
            assert c["recipient"]["kind"] == "all_allies" and c["unit"] == "%"
            assert (c["value"] is None) == (c["status"] == "ambiguous")
            effects[CAPS[c["label"]]] = c["value"]
    assert effects, r["name"]
    return effects


def build(raw: bytes, pack: Path) -> dict:
    assert hashlib.sha256(raw).hexdigest() == EVIDENCE, "not the reviewed evidence"
    evidence = json.loads(raw)["weapons"]
    db = sqlite3.connect(pack.resolve().as_uri() + "?mode=ro", uri=True)
    grands = {}
    for i, name, series, *row in db.execute("SELECT id,name,series,element,max_uncap,atk_max,hp_max FROM weapons ORDER BY id"):
        found = grand(evidence[i], (name, *row)) if series == "grand" and i in evidence else None
        if found:
            grands[i] = found
    assert len(grands) == 10, sorted(grands)
    # Where the pack has a value for one of these skills too, it has to be the same.
    for i, weapon in grands.items():
        for name, stat, group, text in db.execute(
                "SELECT s.name,e.stat,e.modifier_group,e.value_json FROM weapon_skills s JOIN effects e ON e.source_kind='weapon_skill'"
                " AND e.source_id=s.weapon_id||':'||s.slot||':'||s.unlock_level WHERE s.weapon_id=?", (i,)):
            for skill in weapon["skills"]:
                if skill["name"] == name:
                    value = json.loads(text)
                    assert group == "normal" and skill["effects"][stat] == [
                        [level, v] for level, v in zip(value["levels"], value["values"]) if v is not None], (i, name, stat)

    def listed(i):
        rows = db.execute("SELECT ix,key,upgrade,unlock_level,name,description FROM weapon_skill_options WHERE weapon_id=? ORDER BY ix,key", (i,)).fetchall()
        effects = db.execute("SELECT substr(source_id,length(weapon.id)+1),stat,modifier_group,value_json FROM effects, (SELECT ? AS id) weapon"
                             " WHERE source_kind='weapon_option' AND source_id LIKE weapon.id||':%' ORDER BY 1,2", (i,)).fetchall()
        return rows, effects

    swords = {}
    for kind, (first, stars, slots) in SWORDS.items():
        rows, _ = reference = listed(first)
        records = {tuple(r["legacy_key"][1:]): r for r in evidence[first]["records"] if r["kind"] == "weapon_options"}
        assert {(ix, key, up): (name, text) for ix, key, up, _, name, text in rows}.keys() == records.keys()
        options = {}
        for ix, key, upgrade, unlock, name, _ in rows:
            r = records[ix, key, upgrade]
            assert (upgrade, unlock) == (0, 0) and r["name"] == name
            effects = option(r)
            options.setdefault(str(ix), {})[key] = {"name": name, "effects": effects}
        assert len(options) == slots
        ids = {}
        for n, element in enumerate(ELEMENTS):
            i = str(int(first) + 100 * n)
            assert listed(i) == reference, f"{i} lists other skills than {first}"
            state = db.execute("SELECT series,element,weapon_type,max_uncap,atk_max,hp_max FROM weapons WHERE id=?", (i,)).fetchone()
            top = evidence[first]["progression"]
            assert state[:4] == ("ultima", element, "sabre", stars) and str(state[4]) == top[f"atk{stars - 1}"]["raw"]
            ids[i] = element
        swords[kind] = {"stars": stars, "weapons": ids, "slots": options}
    return {"format": 1, "evidence_sha256": EVIDENCE, "grand": grands, "swords": swords}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    parser.add_argument("pack", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    data = build(args.evidence.read_bytes(), args.pack)
    text = json.dumps(data, indent=1, ensure_ascii=False)
    # One line per list of points.
    text = re.sub(r"\[\s+(\[[^][]*\](?:,\s+\[[^][]*\])*)\s+\]", lambda m: "[" + re.sub(r"\s+", " ", m[1]).replace("[ ", "[").replace(" ]", "]") + "]", text) + "\n"
    assert json.loads(text) == data
    if args.check:
        assert args.out.read_text(encoding="utf-8") == text, "the runtime values differ from the evidence"
    else:
        args.out.write_text(text, encoding="utf-8", newline="\n")
    print(len(data["grand"]), "Grand weapons and", sum(len(s["weapons"]) for s in data["swords"].values()), "swords from", EVIDENCE[:16])


if __name__ == "__main__":
    main()
