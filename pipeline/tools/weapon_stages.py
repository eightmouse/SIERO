"""Write the runtime values of the reviewed Grand weapons and of the Atma and Ultima weapons.

    python -m pipeline.tools.weapon_stages EVIDENCE.json GAME.sqlite crates/siero-core/data/weapon_stages.json [--check]

EVIDENCE is the D2.2 file, pinned by digest. A Grand weapon is taken only if D2.2 resolved every
skill it has at 4 stars and level 150, and the pack agrees on its element, stars, ATK and HP.
D2.2 reviewed the Fire swords. The other elements and weapon types are taken when the pack lists the
same skills for them, with the same texts and values. Only the names of the first skill and the
specialty in its text differ by type. A value the evidence disputes is written as null and a missing one
isn't written. The first skill without a key and Ars come from a saved wiki page instead, written
out below. Nothing is interpolated. --check compares instead of writing.
"""
import argparse
import hashlib
import json
import re
import sqlite3
from pathlib import Path

EVIDENCE = "cd8f9224361ef56f079f104e6337749dbcb84308929bd0dd75b5a5064464f25f"
GRID = {"Might": "atk", "HP": "hp", "DA Rate": "double_attack_rate", "TA Rate": "triple_attack_rate", "Critical": "critical_rate"}
SPECIALTY = {"EX Might": "specialty_atk", "HP": "specialty_hp", "DA Rate": "double_attack_rate", "TA Rate": "triple_attack_rate",
         "Stamina": "stamina", "Enmity": "enmity"}
CAPS = {"N.A. DMG Cap": "damage_cap", "Skill DMG Cap": "skill_damage_cap", "C.A. DMG Cap": "ougi_damage_cap",
        "C.B. DMG Cap": "chain_cap", "DMG Cap": "damage_cap", "Heal Cap": "healing", "Elem. Amplify": "damage_amp",
        "Charge Gain": "charge_gain"}
SWORDS = {"atma": ("1040011300", 3, 1), "ultima": ("1040011900", 5, 3)}
# The first skill's own values and those of Ars, which D2.2 didn't have. From gbf.wiki "Ultima Weapons",
# revision 1049806, by its saved page's digest.
PAGE = "be96805991b72be7be62fa08a9642312d3dd1a922789d72ce6d17b59b5818a0d"
BASE = {"specialty_atk": [[10, 15.0], [15, 20.0], [20, 25.0]], "specialty_hp": [[10, 10.0], [15, 15.0], [20, 20.0]]}
ARS = {**BASE, "critical_rate": [[10, 15.0], [15, 17.5], [20, 20.0]]}
# What the catalog lists for a slot nobody used a key on. Only the first skill does something without one.
NO_KEY = "none"
TYPES = ("sabre", "dagger", "spear", "axe", "staff", "gun", "melee", "bow", "harp", "katana")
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
            effects[SPECIALTY[c["label"]]] = values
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

    def general(listing, specialty):
        """What the pack lists, without the parts that name the weapon type. The names of the first skill are apart."""
        rows, effects = listing
        text = f"{specialty}-specialty"
        assert all(text in r[5] for r in rows if r[0] == 1), specialty
        return ([(*r[:4], None if r[0] == 1 else r[4], r[5].replace(text, "*-specialty")) for r in rows], effects), {r[1]: r[4] for r in rows if r[0] == 1}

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
            options.setdefault(str(ix), {})[key] = {"name": name, "effects": effects} if ix > 1 else {"effects": effects}
        assert len(options) == slots
        assert options["1"]["a6"] == {"effects": None} and all(options["1"][k]["effects"].items() >= BASE.items() for k in ("a4", "a5"))
        options["1"]["a6"] = {"effects": ARS}

        def without_key(i):
            return dict(db.execute("SELECT slot,name FROM weapon_skills WHERE weapon_id=?", (i,)))
        own = without_key(first)
        assert len(own) == slots
        for ix in options:
            options[ix][NO_KEY] = {"effects": BASE} if ix == "1" else {"name": own[int(ix)], "effects": {}}
        top = db.execute("SELECT atk_max FROM weapons WHERE id=?", (first,)).fetchone()[0]
        assert str(top) == evidence[first]["progression"][f"atk{stars - 1}"]["raw"]
        types = {}
        for specialty in TYPES:
            rows = db.execute("SELECT id,element,atk_max,hp_max FROM weapons WHERE series='ultima' AND weapon_type=? AND max_uncap=? ORDER BY id",
                              (specialty, stars)).fetchall()
            assert sorted(r[1] for r in rows) == sorted(ELEMENTS) and len({r[2:] for r in rows}) == 1, (kind, specialty)
            names = None
            for i, *_ in rows:
                got, of_type = general(listed(i), specialty)
                assert got == general(reference, "sabre")[0], f"{i} lists other skills than {first}"
                of_type[NO_KEY] = without_key(i).pop(1)
                assert {n: s for n, s in without_key(i).items() if n > 1} == {n: s for n, s in own.items() if n > 1}
                assert names in (None, of_type), f"{i} names its skills differently"
                names = of_type
            types[specialty] = {"names": names, "weapons": {r[0]: r[1] for r in rows}}
        assert first in types["sabre"]["weapons"]
        swords[kind] = {"stars": stars, "types": types, "slots": options}
    assert sum(len(t["weapons"]) for s in swords.values() for t in s["types"].values()) == db.execute("SELECT count(*) FROM weapons WHERE series='ultima'").fetchone()[0]
    return {"format": 3, "evidence_sha256": EVIDENCE, "page_sha256": PAGE, "grand": grands, "swords": swords}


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
    print(len(data["grand"]), "Grand weapons and", sum(len(t["weapons"]) for s in data["swords"].values() for t in s["types"].values()), "Atma and Ultima weapons from", EVIDENCE[:16])


if __name__ == "__main__":
    main()
