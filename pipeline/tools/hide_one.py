"""Hide-one test: does SIERO pick the replacements the wiki itself lists?

For every wiki team slot that lists alternatives (swapcharN), hide that character
and rank every other character of the team's element as a replacement. A hit is
when one of the wiki's listed alternatives lands in the top k. Runs in seconds on
the data pack; no team building, no damage maths.

    python -m pipeline.tools.hide_one [--k 5]
"""
from __future__ import annotations

import argparse
import collections
import json
import math
import random
import re
import sqlite3
from pathlib import Path

PACK = Path(__file__).resolve().parents[1] / "out" / "game.sqlite"


def load(db):
    ab = collections.defaultdict(set)
    for owner, a, s in db.execute("SELECT owner, ability, scope FROM character_abilities WHERE owner_kind = 'character'"):
        ab[owner].add(f"{a}/{s}")
    element = {i: e for i, e in db.execute("SELECT id, element FROM characters WHERE rarity = 'SSR'")}
    req = collections.defaultdict(set)
    for raid, a, s in db.execute("SELECT raid_id, ability, scope FROM raid_requirements WHERE kind = 'steady'"):
        req[raid].add(f"{a}/{s}")
    teams = []
    for rid, raid, chars, swaps, el in db.execute("SELECT id, raid_id, characters, swaps, element FROM reference_teams"):
        teams.append({"id": rid, "raid": raid, "el": el, "chars": [c.get("id") for c in json.loads(chars or "[]")],
                      "swaps": json.loads(swaps or "[]")})
    return ab, element, req, teams


def swap_edges(teams):
    """Who replaces whom, per raid: the character in a slot and each listed
    alternative replace each other, and alternatives listed together replace each
    other too. Kept per raid so a test can leave its own raid out."""
    edges = collections.defaultdict(collections.Counter)  # (a, b) -> raid -> count
    for t in teams:
        for sw in t["swaps"]:
            if not sw["slot"].startswith("char"):
                continue
            i = int(sw["slot"][4:]) - 1
            group = [p["id"] for p in sw["picks"] if p.get("id")]
            if i < len(t["chars"]) and t["chars"][i]:
                group.append(t["chars"][i])
            group = list(dict.fromkeys(group))
            for a in group:
                for b in group:
                    if a != b:
                        edges[(a, b)][t["raid"]] += 1
    # Near-identical teams for the same raid: when two teams share every character but
    # one, the differing pair did the same job there.
    by_raid = collections.defaultdict(list)
    for t in teams:
        by_raid[t["raid"]].append({c for c in t["chars"] if c})
    for raid, sets in by_raid.items():
        for i in range(len(sets)):
            for j in range(i + 1, len(sets)):
                a, b = sets[i] - sets[j], sets[j] - sets[i]
                if len(a) == 1 and len(b) == 1 and len(sets[i] & sets[j]) >= 2:
                    x, y = next(iter(a)), next(iter(b))
                    edges[(x, y)][raid] += 1
                    edges[(y, x)][raid] += 1
    return edges


def role_vectors(db):
    """Each character's role scores (support, healer, defender, debuffer, and the three
    damage styles) as a vector, plus whether a passive works from the back row."""
    out = {}
    keys = ("support", "healer", "defender", "debuffer", "dps_na", "dps_ca", "dps_skill")
    for cid, sc, back, st in db.execute("SELECT character_id, scores, backline, strength FROM character_roles"):
        v = json.loads(sc)
        w = json.loads(st or "{}")
        out[cid] = ([v[k] for k in keys], bool(json.loads(back)), [w.get(k, 0.0) for k in keys])
    return out


ROLES = {}


def scorers(ab, req, teams):
    edges = swap_edges(teams)
    nbrs = collections.defaultdict(set)
    for a, b in edges:
        nbrs[a].add(b)

    def link(a, b, raid):
        return sum(n for r, n in edges.get((a, b), {}).items() if r != raid)
    use = collections.Counter(c for t in teams for c in t["chars"] if c)
    raid_use = collections.Counter((t["raid"], c) for t in teams for c in t["chars"] if c)

    def jaccard(a, b):
        return len(a & b) / len(a | b) if a | b else 0.0

    # rare abilities say more about a character's job than ones nearly everyone has
    n_chars = max(1, len(ab))
    df = collections.Counter(a for s in ab.values() for a in s)
    idf = {a: math.log(n_chars / (1 + c)) for a, c in df.items()}

    def weighted(a, b):
        num = sum(idf.get(x, 0) for x in a & b)
        den = sum(idf.get(x, 0) for x in a | b)
        return num / den if den else 0.0

    def popular(team, hidden, cand):
        return use[cand] - (cand == hidden)

    def same_job(team, hidden, cand):
        return jaccard(ab[hidden], ab[cand])

    def rare_job(team, hidden, cand):
        return weighted(ab[hidden], ab[cand])

    def combined(team, hidden, cand):
        rest = set().union(*(ab[c] for c in team["chars"] if c and c != hidden))
        lost = (ab[hidden] & req[team["raid"]]) - rest        # requirements only the hidden one covered
        covers = len(lost & ab[cand]) / len(lost) if lost else 0.0
        pop = (use[cand] - (cand == hidden)) / max(1, max(use.values()))
        here = (raid_use[(team["raid"], cand)] - (cand == hidden)) / 5
        return 2.0 * weighted(ab[hidden], ab[cand]) + 1.5 * covers + 1.0 * pop + 0.5 * min(1.0, here)

    def swap_map(team, hidden, cand):
        """Listed as each other's alternatives in other raids; two steps away counts less."""
        direct = link(hidden, cand, team["raid"])
        two = sum(min(link(hidden, m, team["raid"]), link(m, cand, team["raid"])) for m in nbrs[hidden] if m != cand)
        return direct + 0.3 * two

    def role_sim(hidden, cand):
        a, b = ROLES.get(hidden), ROLES.get(cand)
        if not a or not b:
            return 0.0
        dot = sum(x * y for x, y in zip(a[0], b[0]))
        na = math.sqrt(sum(x * x for x in a[0])); nb = math.sqrt(sum(y * y for y in b[0]))
        sim = dot / (na * nb) if na and nb else 0.0
        return sim + (0.2 if a[1] == b[1] else 0.0)

    def same_role(team, hidden, cand):
        return role_sim(hidden, cand)

    def roles_plus(team, hidden, cand):
        pop = (use[cand] - (cand == hidden)) / max(1, max(use.values()))
        return math.log1p(swap_map(team, hidden, cand)) + 1.0 * role_sim(hidden, cand) + 0.8 * pop

    top = [max((r[2][i] for r in ROLES.values()), default=1.0) or 1.0 for i in range(7)]

    def strength_in_role(hidden, cand):
        """The candidate's strength in the hidden character's main job (0-1 across all characters)."""
        a, b = ROLES.get(hidden), ROLES.get(cand)
        if not a or not b:
            return 0.0
        i = max(range(7), key=lambda k: a[0][k])
        return min(1.0, b[2][i] / top[i] * 3)

    def roles_strength(team, hidden, cand):
        pop = (use[cand] - (cand == hidden)) / max(1, max(use.values()))
        return math.log1p(swap_map(team, hidden, cand)) + 1.0 * role_sim(hidden, cand) + 0.8 * pop + 0.6 * strength_in_role(hidden, cand)

    def swap_plus(team, hidden, cand):
        pop = (use[cand] - (cand == hidden)) / max(1, max(use.values()))
        return math.log1p(swap_map(team, hidden, cand)) + 0.5 * weighted(ab[hidden], ab[cand]) + 0.8 * pop

    return {"popular": popular, "same job": same_job, "rare job": rare_job, "combined": combined,
            "swap map": swap_map, "swap+pop+job": swap_plus, "same role": same_role, "swap+pop+role": roles_plus,
            "+strength": roles_strength}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--k", type=int, default=5)
    k = ap.parse_args().k
    db = sqlite3.connect(PACK)
    ab, element, req, teams = load(db)
    ROLES.update(role_vectors(db))
    cases = []
    for t in teams:
        for sw in t["swaps"]:
            if not sw["slot"].startswith("char"):
                continue
            i = int(sw["slot"][4:]) - 1
            if i >= len(t["chars"]) or not t["chars"][i]:
                continue
            alts = {p["id"] for p in sw["picks"] if p.get("id")}
            # filler slots ("Any non-Water character", "...dies to the entry trigger") list
            # examples, not a job: they aren't a test of finding the same job
            filler = re.search(r"(?i)non-\w+|any (character|ally)\b(?! (that|with|who))|dies|see comments|check", sw["role"] or "")
            if alts and not filler and all(element.get(a) == element.get(t["chars"][i]) for a in alts):
                cases.append((t, t["chars"][i], alts))
    fns = scorers(ab, req, teams)
    rnd = random.Random(1)
    hits = collections.Counter()
    for t, hidden, alts in cases:
        el = element.get(hidden) or t["el"]
        pool = [c for c, e in element.items() if e == el and c not in t["chars"]]
        hits["random"] += any(a in rnd.sample(pool, min(k, len(pool))) for a in alts)
        for name, f in fns.items():
            top = sorted(pool, key=lambda c: f(t, hidden, c), reverse=True)[:k]
            hits[name] += any(a in top for a in alts)
    n = len(cases)
    print(f"{n} hidden slots with wiki-listed alternatives; hit = a listed alternative in the top {k}")
    for name in ("random", "popular", "same role", "swap map", "swap+pop+role", "+strength"):
        print(f"  {name:10} {hits[name]:4} / {n}  ({100 * hits[name] / max(1, n):.0f}%)")


if __name__ == "__main__":
    main()
