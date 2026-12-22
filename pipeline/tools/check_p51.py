"""Compares P5.1b resolution with the Python rules that check confirmed P4 inventories.

    cargo build --locked --release -p siero-core --example resolve
    python -B -m pipeline.tools.check_p51 target/release/examples/resolve.exe <D2.1 folder> <pack>

Every SSR item the Inventory can hold goes through several states, one Inventory per state. SIERO may withhold what the
oracle accepts, and every such case is counted by reason. It must never give a number, an
ability or a stage that the oracle refuses. Reads the pack and writes nothing.
"""
import argparse
import json
import sqlite3
import subprocess
from collections import Counter, defaultdict
from pathlib import Path

from ..siero_pipeline import d21
from ..siero_pipeline import progression as oracle


def accepts(rule, *args):
    try:
        return True, rule(*args)
    except ValueError:
        return False, None


def name(gap):
    return gap if isinstance(gap, str) else ",".join(gap)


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
                if not good:
                    wrong.append((kind, i, c["changes"], sl))
            elif kind == "summon":
                if not accepts(oracle.stone, entry, uncap, "pack", None)[0]:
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
