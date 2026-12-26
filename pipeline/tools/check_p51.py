"""Compares P5.1b resolution with the Python rules that check confirmed P4 inventories.

    cargo build --locked --release -p siero-core --example resolve
    python -B -m pipeline.tools.check_p51 target/release/examples/resolve.exe <D2.1 folder> <pack>

Every SSR item the Inventory can hold goes through several states, one Inventory per state. SIERO may withhold what the
oracle accepts, and every such case is counted by reason. It must never give a number, an
ability or a stage that the oracle refuses. Reads the pack and writes nothing.

The oracle knows equipment at its highest stars only, and weapons with a single skill. SIERO learned two
more states since, and each is compared with a source of its own, value by value:

- Ten Grand weapons at lower skill levels (P5.3 C, accepted on 2026-12-24): the reviewed D2.2 evidence, which
  has to lie in d22-validated beside the D2.1 folder.
- Weapons and summons at 3 to 5 stars below their highest (2e8baac, 660e625): the catalog's values for those stars.
"""
import argparse
import hashlib
import json
import re
import sqlite3
import subprocess
from collections import Counter, defaultdict
from pathlib import Path

from ..siero_pipeline import d21
from ..siero_pipeline import progression as oracle
from . import weapon_stages


def accepts(rule, *args):
    try:
        return True, rule(*args)
    except ValueError:
        return False, None


def name(gap):
    return gap if isinstance(gap, str) else ",".join(gap)


def reviewed_grand(root, db):
    """The skills of the ten Grand weapons as D2.2 states them, by weapon."""
    raw = (root / "d22-validated" / "evidence.json").read_bytes()
    assert hashlib.sha256(raw).hexdigest() == weapon_stages.EVIDENCE, "not the reviewed evidence"
    evidence, found = json.loads(raw)["weapons"], {}
    for i, *row in db.execute("SELECT id,name,element,max_uncap,atk_max,hp_max FROM weapons WHERE series='grand'"):
        weapon = weapon_stages.grand(evidence[i], row) if i in evidence else None
        if weapon:
            found[i] = (row[3], weapon["skills"])
    assert len(found) == 10
    return found


def same_grand(weapon, reviewed, uncap):
    atk, skills = reviewed
    stated = Counter((stat, "normal", dict(map(tuple, values)).get(weapon["skill_level"])) for s in skills for stat, values in s["effects"].items())
    return uncap == 4 and weapon["atk"] == atk and stated == values_of(weapon["bonuses"])


def values_of(effects):
    return Counter((e["stat"], e["group"], e["value"] if e["value"] is None else round(e["value"], 6)) for e in effects)


def lower_stars(db, kind, i, uncap, top, mechanics):
    """What is wrong with a state below the highest stars, against the catalog's rows for those stars. None if nothing."""
    if not db.execute("SELECT 1 FROM sqlite_master WHERE name='equipment_stats'").fetchone():
        return "a catalog without values per star"
    row = db.execute("SELECT atk FROM equipment_stats WHERE kind=? AND id=? AND uncap=?", (kind, i, uncap)).fetchone()
    if not (3 <= uncap < top and row and row[0] == mechanics["atk"]):
        return f"ATK {mechanics['atk']}, catalog {row}"
    if kind == "summon":
        for part in ("main", "sub"):
            listed = Counter((s, g, json.loads(v).get("value")) for s, g, v in db.execute(
                "SELECT stat,modifier_group,value_json FROM effects WHERE source_kind='summon_aura_uncap' AND source_id=?", (f"{i}:{part}:{uncap}",)))
            # The Arcarum sub auras have their value in the text for those stars only.
            text = db.execute("SELECT text FROM summon_auras WHERE id=? AND uncap=? AND role=?", (i, uncap, part)).fetchone()
            against = re.fullmatch(r"(\d+)% boost to \w+ allies' damage (?:dealt )?against \w+ foes\.?", (text or [""])[0])
            if against:
                listed["advantage", "other", float(against[1])] += 1
            if values_of(mechanics[part]["effects"]) - listed:
                return f"{part} aura {mechanics[part]['effects']}, catalog {dict(listed)}"
        return None
    # A slot's last unlocked skill replaces the ones before it. SSR weapons reach level 100, 150 and 200.
    level, sl = {3: 100, 4: 150, 5: 200}[uncap], mechanics["skill_level"]
    if sl > {3: 10, 4: 15, 5: 20}[uncap]:
        return f"skill level {sl}"
    slots = dict(db.execute("SELECT slot,unlock_level FROM weapon_skills WHERE weapon_id=? AND unlock_level<=? ORDER BY unlock_level", (i, level)))
    element = db.execute("SELECT element FROM weapons WHERE id=?", (i,)).fetchone()[0]
    listed, foreign = Counter(), Counter()
    for slot, unlock in slots.items():
        for stat, group, text, condition in db.execute(
                "SELECT stat,modifier_group,value_json,condition FROM effects WHERE source_kind='weapon_skill' AND source_id=?", (f"{i}:{slot}:{unlock}",)):
            v = json.loads(text)
            value = dict(zip(v["levels"], v["values"])).get(sl) if "levels" in v else v.get("value", v.get("coefficient"))
            of = re.search(r"element:([a-z|]+)", condition or "")
            (listed if not of or element in of[1].split("|") else foreign)[stat, group, value] += 1
        # Two effects are only in the skill's text: a cut to max HP, and the EX ATK of Revans weapons.
        text = db.execute("SELECT description FROM weapon_skills WHERE weapon_id=? AND slot=? AND unlock_level=?", (i, slot, unlock)).fetchone()[0] or ""
        for cut in re.findall(r"(\d+)% cut to \w+ allies' max HP", text):
            listed["hp", "other", -float(cut)] += 1
        for ex in re.findall(r"(\d+)% ATKMultiplier: EX boost", text):
            listed["atk", "ex", float(ex)] += 1
    mine = values_of(mechanics["bonuses"])
    # A skill for another element than the weapon's may be left out, and nothing else.
    return None if mine == listed or mine == listed + foreign else f"skills {dict(mine)}, catalog {dict(listed)}, for another element {dict(foreign)}"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("binary", type=Path)
    parser.add_argument("d21", type=Path)
    parser.add_argument("pack", type=Path)
    args = parser.parse_args()
    evidence = json.loads(d21.verify(args.d21 / "evidence.json", oracle.EVIDENCE))
    ids, abilities = evidence["identities"], evidence["ability_candidates"]
    db = sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True)
    facts = json.loads(db.execute("SELECT value FROM meta WHERE key='composition'").fetchone()[0])
    competing = {r["legacy_key"][0] for r in abilities["weapon_skills"] if len(r["candidates"]) != 1}
    sources = defaultdict(list)
    for row in abilities["character_skills"]:
        i, kind, ix, _ = row["legacy_key"]
        sources[f"{i}:{kind}:{ix}"].extend(row["candidates"])

    copies = []
    for i, top, in db.execute("SELECT id,max_uncap FROM weapons WHERE rarity='SSR' AND weapon_type<>'boost' ORDER BY id"):
        cap = 10 + 5 * max(0, top - 3)
        states = [{}, {"uncap": top - 1}, {"level": 1}] + [{"skill_level": n} for n in (1, 9, 10, 15, 20) if n <= cap]
        copies += [dict(kind="weapon", id=i, changes=s, top=top, cap=cap) for s in states if s.get("uncap", 0) <= 5]
    for i, top in db.execute("SELECT id,max_uncap FROM summons WHERE rarity='SSR' ORDER BY id"):
        copies += [dict(kind="summon", id=i, changes=s, top=top) for s in ({}, {"uncap": min(top, 5)}, {"uncap": top - 1})]
    for i, top in db.execute("SELECT id,max_uncap FROM characters WHERE rarity='SSR' ORDER BY id"):
        copies += [dict(kind="character", id=i, changes=s, top=top)
                   for s in ({}, {"level": 1}, {"level": 44}, {"level": 45}, {"level": 79}, {"uncap": 4})]
    # A character can be owned once, so the n-th state of every item shares an Inventory.
    batches, seen = defaultdict(list), Counter()
    for c in copies:
        batches[seen[c["kind"], c["id"]]].append(c)
        seen[c["kind"], c["id"]] += 1
    pairs, timings, stamp = [], [], None
    for batch in batches.values():
        # The answer is ordered by kind, then by copy number, which follows the input.
        batch.sort(key=lambda c: ("character", "weapon", "summon").index(c["kind"]))
        run = subprocess.run([args.binary, args.pack], capture_output=True, encoding="utf-8",
                             input=json.dumps([{k: c[k] for k in ("kind", "id", "changes")} for c in batch]))
        if run.returncode:
            raise SystemExit(run.stderr[-2000:])
        result = json.loads(run.stdout)
        stamp = f"{result['policy']} on {result['catalog_built_at']}"
        timings.append(run.stderr.strip())
        for c, asset in zip(batch, result["assets"], strict=True):
            assert asset["candidate"]["item_id"] == c["id"], "Unexpected order"
            pairs.append((c, asset["state"]))

    grands = reviewed_grand(args.d21.parent, db)
    counts, wrong, checked = Counter(), [], Counter()
    for c, state in pairs:
        kind, i = c["kind"], c["id"]
        body = state.get("resolved") if isinstance(state, dict) else None
        profiles = [] if not body else [p for p in (body["current"].get("Ok"), body["potential"]) if p]
        if not body:
            why = state if isinstance(state, str) else name([name(w) for w in state.get("unsupported", ["contradictory"])])
        elif "Ok" in body["current"]:
            why = "resolved"
        else:
            why = "gap " + name([name(g) for g in body["current"]["Err"]])
        counts[kind, why] += 1
        for p in profiles:
            checked[kind] += 1
            uncap, level = p["uncap"]["value"], (p["level"] or {}).get("value")
            entry = ids[kind + "s"][i]
            if uncap > 5 or uncap > c["top"]:
                wrong.append((kind, i, c["changes"], "stage", uncap))
            if kind == "weapon":
                item, sl = p["mechanics"]["weapon"], p["skill_level"]["value"]
                if sl == c["cap"]:
                    ok, _ = accepts(oracle.attack, db, entry, dict(id=i, uncap=uncap, skill_level=sl), "pack", competing)
                    good = ok
                else:
                    ok, found = accepts(oracle.attack, db, entry, dict(id=i, uncap=uncap, skill_level=sl),
                                        dict(atk=int(item["atk"]), active_slot=1), competing)
                    good = ok and [b["value"] for b in item["bonuses"]] == [found["percent"]] and found["atk"] == item["atk"]
                if not good and uncap < c["top"]:
                    good = not (why_not := lower_stars(db, kind, i, uncap, c["top"], item))
                    counts["below the highest stars", "weapon, same values as the catalog" if good else "WRONG"] += 1
                    sl = why_not or sl
                elif not good and i in grands:
                    good = same_grand(item, grands[i], uncap)
                    counts["Grand weapons at a lower skill level", "same values as D2.2" if good else "WRONG"] += 1
                if not good:
                    wrong.append((kind, i, c["changes"], sl))
            elif kind == "summon":
                if uncap < c["top"]:
                    why_not = lower_stars(db, kind, i, uncap, c["top"], p["mechanics"]["summon"])
                    counts["below the highest stars", "WRONG" if why_not else "summon, same values as the catalog"] += 1
                    if why_not:
                        wrong.append((kind, i, c["changes"], why_not))
                elif not accepts(oracle.stone, entry, uncap, "pack", None)[0]:
                    wrong.append((kind, i, c["changes"], uncap))
            else:
                kit = p["mechanics"]["character"]
                ok, form = accepts(oracle.form, entry, db.execute("SELECT title FROM characters WHERE id=?", (i,)).fetchone()[0])
                allowed = {s["source"] for s in facts["actors"][i]["skills"]
                           if ok and oracle.base_skill(sources[s["source"]], form["source"], level, s["name"])}
                extra = set(kit["abilities"]) - allowed
                if extra:
                    wrong.append((kind, i, c["changes"], sorted(extra)))
                for source, gap in kit["withheld"]:
                    if source in allowed:
                        counts["ability", "oracle accepts, SIERO says " + name(gap)] += 1
                counts["ability", "granted"] += len(kit["abilities"])
    # Single-curve weapon states the oracle would accept and SIERO withholds.
    for c, state in pairs:
        sl = c["changes"].get("skill_level")
        if c["kind"] != "weapon" or sl is None or sl == c["cap"]:
            continue
        atk = db.execute("SELECT atk_max FROM weapons WHERE id=?", (c["id"],)).fetchone()[0]
        ok, _ = accepts(oracle.attack, db, ids["weapons"][c["id"]], dict(id=c["id"], uncap=c["top"], skill_level=sl),
                        dict(atk=atk, active_slot=1), competing)
        mine = isinstance(state, dict) and "resolved" in state and "Ok" in state["resolved"]["current"]
        label = ("selectable skills" if isinstance(state, str) else
                 "unsupported series or skills" if "unsupported" in state else "gap")
        if mine and not ok and c["id"] in grands:
            counts["lower skill level (copies)", "SIERO only: a Grand weapon, compared above"] += 1
            continue
        counts["lower skill level (copies)", "both resolve" if ok and mine else f"oracle only: {label}" if ok else "neither" if not mine else "WRONG"] += 1
    print(f"{stamp}: {len(pairs)} copies, profiles checked {dict(checked)}")
    for (kind, why), n in sorted(counts.items()):
        print(f"  {kind}: {why}: {n}")
    print("  Everything SSR owned:", timings[0])
    if wrong or counts["lower skill level (copies)", "WRONG"]:
        raise SystemExit(f"{len(wrong)} results the oracle refuses, such as {wrong[:5]}")
    print("Nothing resolved that the oracle refuses.")


if __name__ == "__main__":
    main()
