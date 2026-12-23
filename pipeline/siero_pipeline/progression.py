"""P4.1 offline inventory adapter. No writes to the catalog or player database."""
import copy
import json
import re
import sqlite3
import subprocess
import tempfile
from collections import defaultdict
from pathlib import Path

from . import d21

EVIDENCE = "6c33e8cf89cd1685566824be334e3e605f3f5b8ac2fc8d61a2ec9cfed82ea0b9"
FIXTURES = "f9d6cdc8869f1d3d421235e8cee2d588d61823c4e7445b0cdd2d5916845e0d38"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def form(entry, title=None):
    choices = entry["candidates"]
    if title is not None:
        choices = [c for c in choices if c["source_title"].get("raw") == title]
    require(len(choices) == 1, f"{entry['catalog_id']}: missing or ambiguous form")
    return choices[0]


def stage(entry, value):
    require(type(value) is int and 0 <= value <= entry["legacy_max_uncap"] and value < 6,
            f"{entry['catalog_id']}: unknown or unsupported stage")


def available(candidate, source, level):
    # Only explicit initial unlocks. Enhanced clauses never replace base facts here.
    obtain = candidate["source_obtain"].get("raw") or ""
    match = re.match(r"^Lvl (\d+)(?:<|$)", obtain)
    return bool(match and int(match[1]) <= level and candidate["form_status"] == "single_form_evidence"
                and any(p["form_source"] == source for p in candidate["page_slot_matches"]))


def base_skill(matches, source, level, name):
    return (len(matches) == 1 and matches[0]["name"] == name
            and available(matches[0], source, level))


def slots(evidence):
    result = {}
    for row in evidence["ability_candidates"]["class_skills"]:
        owner, _, name = row["legacy_key"]
        if owner and len(row["candidates"]) == 1:
            slot = row["candidates"][0]["source_slot"].get("raw")
            if slot:
                result[f"{owner}:{name}"] = f"{owner}:{slot}"
    return result


def attack(db, entry, item, observation, competing):
    i, sl = item["id"], item["skill_level"]
    stage(entry, item["uncap"])
    maximum = 10 + 5 * max(0, entry["legacy_max_uncap"] - 3)
    require(type(sl) is int and 1 <= sl <= maximum, f"{i}: missing or invalid skill level")
    require(i not in competing, f"{i}: competing skill versions")
    if observation == "pack":
        require(item["uncap"] == entry["legacy_max_uncap"] and sl == maximum, f"{i}: profile mismatch")
        return None
    # Only a confirmed single, active base skill with an exact documented value.
    fields = form(entry)["progression_fields"]
    require(isinstance(observation, dict) and set(observation) == {"active_slot", "atk"}
            and observation.get("active_slot") == 1
            and type(observation.get("atk")) is int and observation["atk"] > 0
            and any(fields[f"atk{k}"].get("raw") == str(observation["atk"]) for k in range(1, 6)),
            f"{i}: unresolved ATK or slot")
    rows = db.execute("""SELECT s.slot,s.unlock_level,e.stat,e.value_json,e.certainty
        FROM weapon_skills s LEFT JOIN effects e ON e.source_kind='weapon_skill'
        AND e.source_id=s.weapon_id||':'||s.slot||':'||s.unlock_level WHERE s.weapon_id=?""", (i,)).fetchall()
    require(len(rows) == 1 and rows[0][:3] == (1, 0, "atk") and rows[0][4] == "documented",
            f"{i}: unresolved skill mapping")
    curve = json.loads(rows[0][3])
    points = dict(zip(curve.get("levels", []), curve.get("values", []), strict=True))
    require(curve.get("unit") == "%" and points.get(sl) is not None and points.get(maximum) is not None,
            f"{i}: no exact skill value at {sl}")
    return dict(atk=observation["atk"], percent=points[sl], maximum_percent=points[maximum])


def stone(entry, uncap, observation, element):
    stage(entry, uncap)
    i = entry["catalog_id"]
    if observation == "pack":
        require(uncap == entry["legacy_max_uncap"], f"{i}: unresolved summon profile")
        return None
    fields = form(entry)["progression_fields"]
    require(isinstance(observation, dict) and type(observation.get("atk")) is int
            and observation["atk"] > 0 and any(fields[f"atk{k}"].get("raw") == str(observation["atk"])
                                                for k in range(1, 6)), f"{i}: unresolved summon ATK")
    key = observation.get("main")
    require(isinstance(key, str) and re.fullmatch("aura[1-5]", key)
            and all(fields[f"subaura{k}"]["state"] == "blank" for k in range(1, 6))
            and observation.get("sub") == "none", f"{i}: unresolved aura profile")
    match = re.fullmatch(r"(\d+)% boost to " + element.capitalize()
                         + r" \[\[Damage[ _]Formula\|Elemental\]\] ATK\.", fields[key].get("raw") or "")
    require(match, f"{i}: unresolved elemental aura")
    return dict(stage=uncap, atk=observation["atk"], elemental=int(match[1]))


def resolve(db, evidence, request, bundles=None, mechanics=None):
    v3 = request.get("version") == 3
    v2 = request.get("version") in (2, 3)
    require(request.get("version") == 1 or (v2 and bundles), "Expected confirmed inventory v1, v2 or v3")
    require(not v3 or mechanics, "Missing D2.4 evidence")
    require(request.get("element") in ("water", "fire", "earth", "wind", "light", "dark"),
            "Unknown element")
    inv = copy.deepcopy(request["inventory"])
    require(set(inv) == {"front", "reserves", "jobs", "weapons", "locked_subs", "summons", "mains",
                         "fixed_subs", "sub_options", "support", "support_stage"}, "Invalid inventory fields")
    facts = json.loads(db.execute("SELECT value FROM meta WHERE key='composition'").fetchone()[0])
    ids = evidence["identities"]
    abilities = evidence["ability_candidates"]
    limits = ["Only confirmed base abilities evaluated. Enhancements and unresolved unlocks excluded."]
    if v3:
        limits = ["Only bound base tools and reviewed enhancements evaluated. Other payloads excluded."]
    candidates = defaultdict(list)
    for row in abilities["character_skills"]:
        i, kind, ix, _ = row["legacy_key"]
        candidates[f"{i}:{kind}:{ix}"].extend(row["candidates"])
    for i in sorted(inv["front"].keys() | inv["reserves"].keys()):
        state = request["actors"].get(i, {})
        actor = facts["actors"][i]
        entry = ids["characters"][i]
        uncap = inv["front"].get(i, inv["reserves"].get(i))
        stage(entry, uncap)
        require(inv["reserves"].get(i, uncap) == uncap, f"{i}: conflicting actor states")
        selected = form(entry, state.get("form"))
        title = db.execute("SELECT title FROM characters WHERE id=?", (i,)).fetchone()[0]
        require(selected["source_title"].get("raw") == title and selected["maximum_label_status"] == "source_declared",
                f"{i}: form has no verified catalog binding")
        # V1 only carries SSR base kits through level 100. The envelope is
        # a consistency check, never a substitute for a confirmed level.
        level = state.get("level")
        require(type(level) is int and 1 <= level <= (40, 50, 60, 80, 100, 100)[uncap],
                f"{i}: missing or unsupported character level")
        if v3 and level > 80:
            require(uncap == 5, f"{i}: unconfirmed level above the four-star limit")
        kept = []
        for skill in actor["skills"]:
            matches = candidates[skill["source"]]
            if base_skill(matches, selected["source"], level, skill["name"]):
                kept.append(skill)
            else:
                limits.append(f"{skill['source']}: locked or unresolved base ability")
        actor.update(uncap=uncap, skills=kept)

    keys = slots(evidence)
    jobs = []
    for job in inv["jobs"]:
        if v3 and request.get("slot_states", {}).get(job["id"], "ordinary") != "ordinary":
            limits.append(f"{job['id']}: replacement or mode override unresolved")
            continue
        cls = facts["classes"][job["id"]]
        confirmed = request["unlocked"].get(job["id"], [])
        sources = cls["own"] + [cls["options"][name] for name in job["skills"]]
        if isinstance(confirmed, list) and all(s["source"] in keys and keys[s["source"]] in confirmed
                                               for s in sources):
            jobs.append(job)
        else:
            limits.append(f"{job['id']}: class package lacks confirmed unlocks")
    require(jobs, "No confirmed class package")
    inv["jobs"] = jobs
    if v3:
        from .interactions import compile_tools
        compile_tools(mechanics, facts, inv, request, limits)
    competing = {r["legacy_key"][0] for r in abilities["weapon_skills"] if len(r["candidates"]) != 1}
    copies, stones = {}, {}
    configured, profiles, borrowed = {}, {}, None
    if v2:
        from .equipment import profile, reviewed, weapon
        weapons = bundles[0][0]["weapons"]
        summons = bundles[1][0]["summons"]
        require(request.get("aura_slots_unlocked") is True, "Confirm aura-only slots")
        require(len(inv["fixed_subs"]) in (4, 5), "Confirm four stat slots and optionally one aura slot")
        pools = [set(inv["mains"]), set(inv["fixed_subs"][:4]), set(inv["fixed_subs"][4:] + inv["sub_options"])]
        require(sum(map(len, pools)) == len(set.union(*pools)), "Confirm one role per owned summon")
        require(set.union(*pools) <= inv["summons"].keys(), "Missing owned summon")
        # All candidate slots in this pilot must match the team element.
        require(all(summons[i]["element"] == request["element"] for i in set.union(*pools)),
                "Mixed-element summon count unresolved")
        count = 1 + len(pools[1])
        require(count == 5, "Expected four distinct stat slots")
        foe = facts["raids"][request["raid"]]["foe"]
        borrowed = profile(summons[inv["support"]], "support", inv["support_stage"],
                           request["borrowed"], request["element"], foe, count)
        limits.append("Only reviewed aura clauses scored. Calls, turn-dependent effects and DEF omitted.")
    require(len({w["uid"] for w in inv["weapons"]}) == len(inv["weapons"]), "Repeated weapon UID")
    for w in inv["weapons"]:
        require(set(w) == {"uid", "id", "uncap", "skill_level"}, "Unsupported weapon configuration")
        entry = reviewed(db, weapons, w["id"]) if v2 else None
        if entry:
            series, = db.execute("SELECT series FROM weapons WHERE id=?", (w["id"],)).fetchone()
            configured[w["uid"]] = weapon(entry, w, request["copies"][str(w["uid"])],
                                          request["element"], series)
            continue
        resolved = attack(db, ids["weapons"][w["id"]], w, request["copies"].get(str(w["uid"])), competing)
        if resolved:
            copies[w["uid"]] = resolved
    require(v2 or inv["support"] not in inv["summons"], "Separate support profile required for same ID")
    owned = inv["summons"] if v2 else {**inv["summons"], inv["support"]: inv["support_stage"]}
    for i, uncap in owned.items():
        if v2 and (summons[i]["page_evidence"] or isinstance(request["stones"].get(i), dict)):
            role = "main" if i in pools[0] else "stat_sub" if i in pools[1] else "sub_aura"
            profiles[i] = profile(summons[i], role, uncap, request["stones"][i], request["element"], foe, count)
            continue
        resolved = stone(ids["summons"][i], uncap, request["stones"].get(i), request["element"])
        if resolved:
            stones[i] = resolved
    return facts, dict(inventory=inv, raid=request["raid"], ca=request["ca"], copies=copies,
                       stones=stones, limits=limits, configured=configured, profiles=profiles, borrowed=borrowed)


def build(binary, pack, directory, request, bundles=None, mechanics=None):
    """Bind evidence before compiling any request. Legacy Inventory stays a separate input."""
    d21.verify(pack, d21.PACK_SHA)
    evidence = json.loads(d21.verify(directory / "evidence.json", EVIDENCE))
    db = sqlite3.connect(pack.resolve().as_uri() + "?mode=ro", uri=True)
    try:
        facts, compiled = resolve(db, evidence, request, bundles, mechanics)
    except (ValueError, KeyError, TypeError, AttributeError) as exc:
        return {"Err": f"Unresolved inventory: {exc}"}
    finally:
        db.close()
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "facts.json"
        path.write_text(json.dumps(facts), encoding="utf-8")
        output = subprocess.check_output([binary, path, pack, "--confirmed", "--element", request["element"]],
                                         input=json.dumps(compiled), encoding="utf-8")
        return json.loads(output.splitlines()[1])
