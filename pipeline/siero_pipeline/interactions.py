"""Reviewed conditional tools on the pinned D2.4 source snapshot."""
import json

from . import d21, equipment
from .progression import EVIDENCE, available, form, require

DIGEST = "313256d15589bed6479a6feb31928fb9cd80156d868ec086fe41b00a0c9ca0fa"
FIXTURES = "927ef5b86d491b0143f6c023dd889b951b76c4941949c29777c6bfe6ecbf01d5"


def load(root):
    data = json.loads(d21.verify(root / "d24-checkpoint/evidence.json", DIGEST))
    require(data["pack_sha256"] == d21.PACK_SHA and data["d21_sha256"] == EVIDENCE
            and data["d22_sha256"] == equipment.BUNDLES["d22-validated"][0]
            and data["d23_sha256"] == equipment.BUNDLES["d23-checkpoint"][0], "Incompatible D2.4 inputs")
    return data


def statuses(record, level=None):
    return {z["stat_observation"]: z for section in record["sections"]
            if section["minimum_level_label"] == level for z in section["status_observations"]
            if z["stat_observation"] and z["occurrence"] == "application_candidate"}


def number(sample):
    require(sample["status"] == "source_stated", "Unverified magnitude")
    return sample["value"]


def stacked(status, applications):
    require(status["stackable_label"] and type(applications) is int and applications >= 0,
            "Unconfirmed stack count")
    return min(number(status["cap"]), number(status["value"]) * applications)


def ordinary(record):
    return record["legacy_key"][0] is not None and not record["source_override"]


def choice(record, state):
    """Return exactly one manual option, never the ordinary third skill as well."""
    return (state.get("mode") == "manual" and state.get("causal_intervention") == 4
            and state.get("selected_slot") == record["identity"]["source_slot"]["raw"]
            and state.get("level", 0) >= 45 and state.get("target") == "another_dark_ally")


def triggered(record, state):
    trigger = record["sections"][0]["trigger"]
    return (trigger["participant"] == "another_ally" and trigger["window"] == "that_turn"
            and state.get("event") == "foe_damage" and trigger["event"] == "damage_taken_from_foe"
            and state.get("participant") == f"another_{trigger['element']}_ally"
            and state.get("time") == trigger["evaluation_time"])


def payload(record, state):
    """One ability in one confirmed context. Numbers describe effects, never landed hits."""
    name = record["name"]
    level = state.get("level", 0)
    confirmed = state.get("enhanced", [])
    base = statuses(record)
    actions = {a["family"]: a for section in record["sections"] for a in section["action_observations"]}
    result = {}
    notes = []

    def note(label, value, unit, condition):
        notes.append(dict(label=label, value=value, unit=unit, condition=condition))

    if name == "Guren" and level >= 90 and state["uncap"] == 5 and "skill:1" in confirmed:
        buffs = statuses(record, 90)
        for key, label in [("da_up", "DA"), ("ta_up", "TA"), ("echo", "Bonus Fire damage")]:
            buff = buffs[key]
            require(buff["recipient"]["kind"] == "all_allies", "Unknown recipient")
            note(label, number(buff["value"]), "%", f"All allies for {buff['duration']['raw']} on use")
        result.update(multi=True, echo=True)
    elif name == "Eye of the Sparrow":
        hits = actions["multi_hit"]["count_observation"]
        enhanced = level >= 95 and state["uncap"] == 5 and "skill:2" in confirmed
        repeat = enhanced and state.get("foe_has_foxflame") is True
        result["hits"] = hits * (2 if repeat else 1)
        note("Listed hits", hits, "hits", "Per activation, landing unverified")
        note("Activations per use", 2 if repeat else 1, "activations",
             "Confirmed Foxflame and enhancement" if repeat else "Base activation only")
        note("Per-hit cap", number(actions["damage_or_healing_cap"]["value"]), "damage", "No damage threshold verified")
        stacks = state.get("eye_applications", 1)
        for key, label in [("da_up", "DA"), ("ta_up", "TA")]:
            note(label, stacked(base[key], stacks), "%", f"Self after {stacks} application(s), indefinite")
        if enhanced:
            note("ATK", stacked(statuses(record, 95)["atk_up"], stacks), "%",
                 f"Self after {stacks} application(s), indefinite")
    elif name == "Moonrise" and state.get("foe_has_foxflame") is True:
        note("Supplemental cap", number(actions["damage_or_healing_cap"]["value"]), "damage",
             "All allies against Foxflame only")
    elif name == "We're Squad" and triggered(record, state):
        gain = base["charge_bar_increase_observation"]
        require(gain["recipient"]["kind"] == "self", "Unconfirmed charge recipient")
        note("Charge bar", number(gain["value"]), "%",
             "Self at end of turn after another Fire ally took foe damage")
    elif name == "Crimson Dance: Yugetsu" and state["uncap"] == 5 and "ougi:2" in confirmed:
        cap = base["damage_cap_up"]
        note("Damage cap", number(cap["value"]), "%", f"Self after CA for {cap['duration']['raw']}")
        for key, label in [("healing_up_observation", "Healing"), ("healing_cap_up_observation", "Healing cap")]:
            stacks = state.get("ca_applications", 1)
            note(label, stacked(base[key], stacks), "%", f"Self after {stacks} CA application(s), indefinite")
    elif name == "Nunc Distorqueo":
        atk = base["atk_down_stack"]
        result.update(dispel=actions["dispel"]["count_observation"] == 1, debuffs=["atk down"])
        note("Buff removal", actions["dispel"]["count_observation"], "buff", "Per use, success unverified")
        stacks = state.get("landed_stacks", 1)
        note("ATK Down", stacked(atk, stacks), "%",
             f"After {stacks} successful application(s) for {atk['duration']['raw']}, max {number(atk['cap']):g}%")
        note("Base accuracy", number(atk["base_accuracy"]), "%", "Foe resistance unresolved")
    elif name in ("Certus Motus", "Fortis Motus", "Sapiens Motus") and choice(record, state):
        result["grant"] = dict(target=state["target_id"], condition="Manual choice at 4 Causal Intervention")
        if name == "Certus Motus":
            result["grant"]["effect"] = "charge"
            note("Instant charge and CA reactivation", base["ougi_again"]["uses"], "use", "One other Dark ally for 1 turn")
            for k, label in [("ougi_damage_up", "CA damage"), ("ougi_cap_up", "CA cap")]:
                note(label, number(base[k]["value"]), "%", "One other Dark ally, one use within 1 turn")
        elif name == "Fortis Motus":
            result["grant"]["effect"] = "triple"
            note("TA", number(base["ta_up"]["value"]), "%", "One other Dark ally for 1 turn")
        else:
            result["grant"]["effect"] = "recast"
            note("Instant recast", 1, "use", "One other Dark ally, per skill this turn, repeats unverified")
    elif (name == "Full Arsenal III" and state.get("master_level") == 30
          and state.get("confirmed_slot") == "s1" and state.get("enhancement_confirmed") is True):
        buffs = statuses(record, 30)
        for k, label in [("ougi_damage_up", "CA damage"), ("ougi_cap_up", "CA cap")]:
            note(label, number(buffs[k]["value"]), "%", f"MC only for {buffs[k]['uses']} use")
        result["ca_self"] = True
    if notes:
        result["observations"] = notes
    return result


def compile_tools(data, facts, inv, request, limits):
    """Only extend the already bound form, slot and job. Preserve ordinary tools."""
    facts["interactions"] = True
    context = request.get("context", {})
    require(context.keys() <= {"actors", "raid", "time", "foe_has_foxflame"}, "Unknown encounter state")
    if context:
        require(context.get("raid") == request["raid"], "Stale encounter state")
    active = context.get("actors", {})
    require(set(active) <= inv["front"].keys(), "Missing actor for encounter state")
    choices = {i for i, state in active.items() if state.get("selected_slot") is not None}
    for state in active.values():
        require(state.keys() <= {"selected_slot", "target_id", "causal_intervention", "event", "participant",
                                 "eye_applications", "ca_applications", "landed_stacks"}, "Unknown active state")
    for i in inv["front"]:
        actor = request["actors"][i]
        require(actor.keys() <= {"form", "level", "enhanced"} and isinstance(actor.get("enhanced", []), list),
                "Expected actor progression and a list of confirmed enhancements")
        if actor.get("enhanced"):
            limits.append(f"{i}: only enhancements with reviewed payloads and confirmed prerequisites included.")
    applied = set()
    for row in data["records"]:
        owner, kind, _ = row["legacy_key"][:3]
        if not ordinary(row):
            continue
        identity = row["identity"]
        slot = identity["source_slot"].get("raw")
        name = row["name"]
        if row["table"] == "class_skills":
            if not any(job["id"] == owner for job in inv["jobs"]):
                continue
            state = request.get("mastery", {}).get(owner, {})
            if owner + ":" + slot not in request["unlocked"][owner] or slot != "s1":
                continue
            if request["ca"]:
                for skill in facts["classes"][owner]["own"]:
                    if skill["name"] == name:
                        skill.update(payload(row, dict(state, confirmed_slot=slot)))
            continue
        if owner not in inv["front"]:
            continue
        actor = facts["actors"][owner]
        state = dict(request["actors"][owner], uncap=inv["front"][owner])
        state.update(active.get(owner, {}))
        source = form(data["owner_identities"][owner], state.get("form"))["source"]
        if kind == "ougi":
            if not request["ca"] or not any(m["form_source"] == source for m in identity["page_slot_matches"]):
                continue
        elif not available(identity, source, state["level"]):
            continue
        for key in ("time", "foe_has_foxflame"):
            state[key] = context.get(key)
        if slot in ("1a", "2a", "3a"):
            state["mode"] = request.get("mode")
            target = state.get("target_id")
            if target not in inv["front"] or target == owner or facts["actors"][target]["element"] != "dark":
                continue
            if not request["ca"] and slot == "3a":
                continue
            state["target"] = "another_dark_ally"
        if name == "Causa Temporis / Victoriae Calculus" and state.get("causal_intervention") == 4:
            actor["skills"] = [s for s in actor["skills"] if s["source"] != f"{owner}:skill:3"]
            if owner not in choices:
                limits.append(f"{name}: no confirmed manual option, replacement withheld")
            continue
        update = payload(row, state)
        if not update:
            continue
        if "grant" in update:
            require(owner not in applied, "Ambiguous manual option")
            applied.add(owner)
        key = f"{owner}:{kind}:{slot}"
        skill = next((s for s in actor["skills"] if s["source"] == key and s["name"] == name), None)
        if skill is None:
            skill = dict(source=key, name=name)
            actor["skills"].append(skill)
        skill.update(update)
    require(applied == choices, "Unresolved manual choice, target or resource")
    limits.append("Conditional tools require the supplied encounter state. No rotation or status uptime assumed.")
