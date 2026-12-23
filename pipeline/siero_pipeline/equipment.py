"""Pinned P4.2 equipment compiler. A source sample never selects an owned state."""
import json

from . import d21
from .progression import EVIDENCE, require, stage

BUNDLES = {
    "d22-validated": ("cd8f9224361ef56f079f104e6337749dbcb84308929bd0dd75b5a5064464f25f",
                      "5b3c68ee42670a2edb0f2ebef276ab1da10a7fd88a4a77f364a9d8a825ee3f93"),
    "d23-checkpoint": ("8231e4d82d6b23804fb837d81c295aa32efbaa634e20089612be9fe6bbc66f8a",
                       "dc6fbd6c34baff52cee9f2255126a079e6e176cab1442b8ec6805a2b54f6d3f7"),
}


def load(root):
    bundles = []
    for name, hashes in BUNDLES.items():
        data, fixtures = [json.loads(d21.verify(root / name / file, digest))
                          for file, digest in zip(("evidence.json", "fixtures.json"), hashes)]
        require(data["pack_sha256"] == fixtures["pack_sha256"] == d21.PACK_SHA
                and data["d21_sha256"] == EVIDENCE, "Incompatible producer snapshot")
        bundles.append((data, fixtures["cases"]))
    require(bundles[1][0]["d22_sha256"] == BUNDLES["d22-validated"][0], "Mismatched evidence")
    return bundles


STATS = {"Might": "atk", "DA Rate": "double_attack_rate", "TA Rate": "triple_attack_rate",
         "HP": "hp", "Critical": "critical_rate"}


def samples(record, sl, element):
    specialty = record["family"] == "Dominion"
    require(record["family"] in {"Might", "Restraint", "Fandango", "Trium", "Majesty", "Celere", "Dominion"}
            and record["clauses"], f"Unsupported active skill: {record['name']}")
    result = {}
    for clause in record["clauses"]:
        label = clause["label"]
        target = clause["recipient"]
        expected = ("specialty", "sabre") if specialty else ("element", element)
        require((target["kind"], target["value"]) == expected and not clause["conditions"]
                and clause["status"] in ("source_observed", "partial"), "Unresolved target or condition")
        cells = [cell for row in record["table_rows"] if label in row["labels"] and row["column_status"] == "aligned"
                 for cell in row["cells"] if cell.get("skill_level") == sl]
        require(len(cells) == 1 and cells[0]["status"] == "source_stated" and cells[0]["unit"] == "%",
                f"No exact {label} value at SL{sl}")
        stat = {"EX Might": "sabre_atk", "HP": "sabre_hp"}[label] if specialty else STATS[label]
        result[stat] = cells[0]["value"]
    return result


# The Atma and Ultima Swords in the order of the catalog, and the one of each kind that D2.2 reviewed.
SWORDS = {str(first + 100 * n): (str(first), element) for first in (1040011300, 1040011900)
          for n, element in enumerate(("fire", "water", "earth", "wind", "light", "dark"))}


def reviewed(db, weapons, i):
    """The D2.2 entry for a weapon, or None.

    D2.2 has the Fire swords only, and its option values come from tables per skill, not per
    weapon. Another sword uses them if its own catalog rows list the same skills, texts and values.
    """
    if i in weapons or i not in SWORDS:
        return weapons.get(i)
    first, element = SWORDS[i]

    def listed(sword):
        state = db.execute("SELECT name,series,weapon_type,max_uncap,atk_max,hp_max FROM weapons WHERE id=?", (sword,)).fetchone()
        options = db.execute("SELECT ix,key,upgrade,unlock_level,name,description FROM weapon_skill_options"
                             " WHERE weapon_id=? ORDER BY ix,key,upgrade", (sword,)).fetchall()
        # The build stamped the Fire sword's element on every copy of these rows, so it is no evidence.
        effects = db.execute("SELECT substr(source_id,length(?)+1),stat,modifier_group,value_json FROM effects"
                             " WHERE source_kind='weapon_option' AND source_id LIKE ? ORDER BY 1,2", (sword, sword + ":%")).fetchall()
        return state, options, effects

    require(db.execute("SELECT element FROM weapons WHERE id=?", (i,)).fetchone() == (element,), "Unexpected sword")
    own = listed(i)
    require(all(own) and own == listed(first), "This sword's catalog rows differ from the reviewed one")
    return {**weapons[first], "element": element}


def weapon(entry, item, observed, element, series):
    require(isinstance(observed, dict), "Confirm level, ATK and configured slots")
    level, sl, stars = observed["level"], item["skill_level"], item["uncap"]
    require(entry["element"] == element and type(stars) is int and 3 <= stars <= 5
            and stars <= int(entry["progression"]["evo_max"]["raw"])
            and type(level) is int and 1 <= level <= {3: 100, 4: 150, 5: 200}[stars]
            and type(sl) is int and 1 <= sl <= 10 + 5 * (stars - 3), "Illegal equipment state")
    # An independently confirmed ATK is required even at a known skill unlock.
    atk = observed["atk"]
    require(type(atk) is int and 0 < atk <= max(int(v.get("raw") or 0)
            for k, v in entry["progression"].items() if k.startswith("atk")), "Invalid observed ATK")
    fixed = [r for r in entry["records"] if r["kind"] == "weapon_skills"]
    effects, names = {}, []
    if series == "grand":
        require(set(observed) == {"level", "atk"} and [r["family"] for r in fixed[:2]] == ["Might", "Might"]
                and [r["identity"]["source_slot_field"] for r in fixed] == ["s1", "s1u1", "s2"]
                and [r["legacy_key"][1:] for r in fixed] == [[1, 0], [1, 120], [2, 150]],
                "Unresolved replacement")
        active = [fixed[int(level >= 120)]]
        if level >= 150:
            active.append(fixed[2])
    elif series == "ultima":
        require(set(observed) == {"level", "atk", "options"}, "Missing confirmed option slots")
        options = observed["options"]
        require(isinstance(options, dict) and set(options) == {str(r["legacy_key"][1]) for r in fixed
                if level >= r["legacy_key"][2]}, "Missing, extra or locked option slot")
        active = []
        for slot, key in options.items():
            choices = [r for r in entry["records"] if r["legacy_key"][1:] == [int(slot), key, 0]]
            require(len(choices) == 1 and choices[0]["identity"]["source_unlock"]["raw"] == "0",
                    "Unknown option or upgrade")
            r = choices[0]
            require(r["family"] in ("Dominion", "Scandere Catena"), f"Unsupported or disputed: {r['name']}")
            active.append(r)
    else:
        raise ValueError("No confirmed replacement rule for this series")
    for r in active:
        names.append(r["name"])
        if r["family"] == "Scandere Catena":
            c, = r["clauses"]
            require(c["status"] == "source_observed" and c["value"] == c["cargo_value"]
                    and c["label"] == "C.B. DMG Cap", "Disputed chain cap")
            effects["chain_cap"] = c["value"]
        else:
            for stat, value in samples(r, sl, element).items():
                effects[stat] = effects.get(stat, 0) + value
    return dict(atk=atk, effects=effects, names=names)


def aura(entry, role, stars, level, element, foe, count, field=None):
    """Return only reviewed contributions. None indicates no verified role contribution."""
    main = role in ("main", "support")
    require(role in ("main", "support", "stat_sub", "sub_aura"), "Unknown summon role")
    if element != entry["element"]:
        return {}
    page = entry["page_evidence"]
    if field is not None:
        require(main and entry["series"] == "omega" and len(entry["profiles"]) == 1, "Unsupported aura locator")
        src = entry["profiles"][0]["aura_fields"][field]
        require(src["role"] == "main" and len(src["clauses"]) == 1, "Incomplete Omega profile")
        c = src["clauses"][0]
        require(c["kind"] == "weapon skill boost" and c["status"] == "source_stated"
                and not c["conditions"] and len(c["weapon_families"]) == 1, "Unsupported Omega effect")
        return dict(omega=c["value"], family=c["weapon_families"][0].lower())
    require(page and type(stars) is int, "Missing explicit aura state")
    states = [s for s in page["auras_by_explicit_state"] if s["uncap"] == stars
              and s["role"] == ("main" if main else "sub")
              and (s["minimum_level"] is None or (level is not None and level == s["minimum_level"]))]
    if len(states) != 1:
        return {}
    out = {}
    for c in states[0]["clauses"]:
        if c["recipient_element"] not in (element, "all") or c["foe_element"] not in (None, foe):
            continue
        if c["status"] == "bound_only" and c["kind"] == "elemental atk":
            rule = next((r for r in page["source_constraints"] if r["kind"] == "maximum_count"), None)
            if rule and rule["element"] == element and count == rule["count"]:
                out["elemental"] = c["value_upper_bound"]
                out["required_count"] = count
        elif c["status"] == "source_stated" and not c["conditions"] and c["unit"] == "%":
            stat = {"elemental atk": "elemental", "allies' hp": "hp",
                    "damage dealt against foe element": "advantage"}.get(c["kind"])
            if stat:
                out[stat] = c["value"]
    return out


def profile(entry, role, stars, state, element, foe, count):
    require(isinstance(state, dict), "Explicit summon profile required")
    level = state.get("level")
    field = state.get("field")
    require(set(state) <= {"level", "field", "atk", "role"} and state.get("role") == role
            and entry["element"] == element and type(stars) is int and 0 <= stars <= 6,
            "Unknown or incompatible summon state")
    require(level is None or (type(level) is int and level > 0), "Invalid summon level")
    require(entry["profiles"] and stars <= int(entry["profiles"][0]["source_maximum"]["raw"]),
            "Unsupported star state")
    if field is not None:
        require(stars <= 5 and level is None, "No inferred Omega transcendence mapping")
    else:
        require(entry["page_evidence"], "No explicit page profile")
    if role in ("support", "sub_aura"):
        require("atk" not in state, "No stat contribution in this slot")
    if stars == 6:
        require(level == 250, "Unresolved transcendence state")
    atk = 0
    if role in ("main", "stat_sub"):
        if field is not None:
            atk = state["atk"]
            require(type(atk) is int and atk > 0 and any(v.get("raw") == str(atk)
                    for k, v in entry["profiles"][0]["stats"].items() if k.startswith("atk")),
                    "Unconfirmed Omega ATK")
        else:
            rows = [r for r in entry["page_evidence"]["stats_by_level"] if r["level"] == level]
            require(len(rows) == 1 and type(level) is int, "No exact summon ATK at this level")
            atk = rows[0]["atk"]
            require(state.get("atk", atk) == atk, "Conflicting summon ATK")
    effects = aura(entry, role, stars, level, element, foe, count, field)
    require(effects, "Unresolved or inapplicable aura")
    return dict(stage=stars, atk=atk, effects=effects, role=role)
