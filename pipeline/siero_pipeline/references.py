"""Community teams from the wiki's raid grid pages, used to check the engine.

"<Raid>/Grids" pages pull in "Advanced_Grids/<Summon>/<Raid>" pages, where each
team is a {{TeamSpread ...}} block: class, MC skills, characters, main hand,
nine weapons with uncap levels, summons, clear time and setup (full auto,
speed, ...). Names are resolved to pack ids through the wiki's page names.
"""

from __future__ import annotations

import json
import re

from .build_util import clean, text


def _blocks(src: str, name: str) -> list[str]:
    """Top-level {{name ...}} blocks, with nested templates intact."""
    out, i = [], 0
    key = "{{" + name
    while True:
        start = src.find(key, i)
        if start == -1:
            return out
        depth, j = 0, start
        while j < len(src):
            if src.startswith("{{", j):
                depth += 1
                j += 2
            elif src.startswith("}}", j):
                depth -= 1
                j += 2
                if depth == 0:
                    break
            else:
                j += 1
        out.append(src[start:j])
        i = j


def _top_fields(block: str) -> dict[str, str]:
    """key=value fields of a template, splitting only on its own top-level pipes."""
    body = block[2:-2]
    segments, depth, cur = [], 0, []
    i = 0
    while i < len(body):
        two = body[i:i + 2]
        if two in ("{{", "[["):
            depth += 1
            cur.append(two)
            i += 2
        elif two in ("}}", "]]"):
            depth -= 1
            cur.append(two)
            i += 2
        elif body[i] == "|" and depth == 0:
            segments.append("".join(cur))
            cur = []
            i += 1
        else:
            cur.append(body[i])
            i += 1
    segments.append("".join(cur))
    fields = {}
    for seg in segments[1:]:
        m = re.match(r"\s*([A-Za-z0-9_]+)\s*=(.*)", seg, re.S)
        if m:
            fields[m.group(1)] = m.group(2).strip()
    return fields


def _setups(page: str) -> list[tuple[str, str]]:
    """(setup tab, content) pairs: blue = speed, fa = full auto, and so on."""
    parts = re.split(r"\|-\|\{\{setuptab\|([^}|]+)[^}]*\}\}\s*=", page)
    return [(parts[i].strip(), parts[i + 1]) for i in range(1, len(parts) - 1, 2)] or [("", page)]


def _named(v: str | None) -> str:
    """Wiki links to things, as their names: {{itm|Zeta (Grand)}} -> Zeta (Grand),
    {{status|Veil}} -> Veil, {{CharacterSkill|Zeta|2}} -> Zeta skill 2, so cleaning
    the markup keeps who and what the notes are talking about."""
    v = v or ""
    v = re.sub(r"\{\{(?:itm|status|ClassSkill|SummonAura|WeaponSkill|tt|label)\|([^|}]+)[^{}]*\}\}", r"\1", v, flags=re.I)
    v = re.sub(r"\{\{Character(?:Skill2?|Ougi|SupportSkill)\|([^|}]+)\|(\d+)[^{}]*\}\}", r"\1 skill \2", v, flags=re.I)
    return v


_ITM = re.compile(r"\{\{itm\|([^|}]+)[^}]*\}\}", re.I)


def _picks(v: str) -> tuple[list[str], str]:
    """An alternatives field: the item names it lists, and any words around them
    ("Any character that provides continuous healing e.g. ...") as the role."""
    names = [n.strip() for n in _ITM.findall(v or "")]
    role = clean(_ITM.sub("", v or "")) or ""
    role = re.sub(r"\s*(e\.g\.?|such as|like)\s*[,.]*\s*$", "", re.sub(r"[\s,/]+$", "", role.strip())).strip(" ,.;:")
    return names, role


def _swaps(f: dict[str, str]) -> list[dict]:
    """Alternatives listed for slots: swapchar1-5 (characters), swapmain/swapsupport
    (summons), swapmh and swap1-12 (weapons)."""
    out = []
    for k, v in f.items():
        m = re.fullmatch(r"swap(char\d|main|support|mh|s\d|sub\d|\d+)", k)
        if not m or not text(v):
            continue
        names, role = _picks(v)
        out.append({"slot": m.group(1), "names": names, "role": role})
    return out


def _rotation(v: str | None) -> str:
    """{{Rotation|1=...|2=...}} or {{Rotation|...|...}}: one line per action, turns split by "--"."""
    if not v:
        return ""
    blocks = _blocks(v, "Rotation")
    body = blocks[0] if blocks else v
    fields = _top_fields(body) if blocks else {}
    turns = [fields[k] for k in sorted((k for k in fields if k.isdigit()), key=int)] if fields else []
    if not turns:
        inner = body[2:-2] if blocks else body
        turns = re.split(r"\n\s*\|\s*\n", inner.split("|", 1)[1] if blocks and "|" in inner else inner)
    lines = []
    for t in turns:
        acts = []
        for line in re.split(r"\n", t):
            line = re.sub(r"\{\{SkillRotation\|([^|}]+)\|([^}]+)\}\}", lambda m: f"{m.group(1)}: {m.group(2)}", line)
            c = (clean(_named(line)) or "").strip(" *|")
            if c:
                acts.append(c)
        if acts:
            lines.append("\n".join(acts))
    return "\n--\n".join(lines)


def parse_grid_page(page: str) -> list[dict]:
    teams = []
    for setup, content in _setups(page):
        for tabber in _blocks(content, "TeamTabber"):
            tf = _top_fields(tabber)
            for n in range(1, 15):
                body = tf.get(str(n))
                if not body:
                    continue
                spreads = _blocks(body, "TeamSpread")
                if not spreads:
                    continue
                f = _top_fields(spreads[0])
                # Preserve slot numbers, including an unspecified main hand.
                def slots(keys):
                    values = [text(f.get(k)) for k in keys]
                    while values and not values[-1]:
                        values.pop()
                    return [value or "Open" for value in values]

                weapons = [{"name": text(f.get("mh")) or "Open", "uncap": text(f.get("umh")), "main": True}]
                for i, w in enumerate(slots(f"wp{j}" for j in range(1, 13)), 1):
                    weapons.append({"name": w, "uncap": text(f.get(f"u{i}"))})
                teams.append({
                    "setup": setup,
                    "title": clean(tf.get(f"title{n}")),
                    "time": text(tf.get(f"time{n}")),
                    "class": text(f.get("class")),
                    "skills": [s for s in (text(f.get(f"skill{i}")) for i in (1, 2, 3)) if s],
                    "characters": slots(f"char{i}" for i in range(1, 6)),
                    "weapons": weapons,
                    "main_summon": text(f.get("main")),
                    "support_summon": text(f.get("support")),
                    "subs": slots(("s1", "s2", "s3", "s4", "sub1", "sub2")),
                    "keys": {k: [x.strip().lower() for x in f[k].split(",") if x.strip()] for k in ("opus", "ultima", "draconic", "ccw", "destroyer") if text(f.get(k))},
                    "setup_tags": [t for m in re.findall(r"\{\{Setup\|([^}]*)\}\}", f.get("setup") or "") for t in m.split("|") if t.strip()],
                    "swaps": _swaps(f),
                    "comments": clean(_named(f.get("comments"))) or "",
                    "rotation": _rotation(f.get("rotation")),
                })
    return teams


def write(db, wiki) -> int:
    """Imports the community teams of every raid in the pack that has a Grids page."""
    raids = {page: rid for rid, page in db.execute("SELECT id, page FROM raids")}
    grid_pages = {f"{p}/Grids": rid for p, rid in raids.items()}
    texts = wiki.wikitext(sorted(grid_pages))
    subpages: dict[str, tuple[str, str]] = {}
    for title, src in texts.items():
        rid = grid_pages.get(title)
        if not rid:
            continue
        for sub in re.findall(r"\{\{:(Advanced[ _]Grids/[^}|]+)\}\}", src):
            sub = sub.replace("_", " ")
            subpages[sub] = (rid, sub.split("/")[1])
    sub_texts = wiki.wikitext(sorted(subpages))

    # wiki page name -> pack id, for resolving the names used in the grids
    weapon_ids: dict[str, list[tuple[str, str]]] = {}
    for r in wiki.cargo("weapons", ["_pageName=page", "id", "element"]):
        if "_" in (r.get("id") or ""):
            continue
        weapon_ids.setdefault((r.get("page") or "").lower(), []).append((r["id"], (r.get("element") or "").lower()))
    char_ids = {(r.get("page") or "").lower(): r["id"] for r in wiki.cargo("characters", ["_pageName=page", "id"])}
    summon_ids = {(r.get("page") or "").lower(): r["id"] for r in wiki.cargo("summons", ["_pageName=page", "id"])}

    n = 0
    for sub, (rid, style) in subpages.items():
        src = sub_texts.get(sub)
        if not src:
            continue
        for t in parse_grid_page(src):
            # the team's element is the most common element among its weapons
            els = [e for w in t["weapons"] for _, e in weapon_ids.get(w["name"].lower(), []) if e in {"fire", "water", "earth", "wind", "light", "dark"}]
            # Use a deterministic tie break when the reference grid has mixed elements.
            team_el = max(sorted(set(els)), key=els.count) if els else None

            def weapon_id(name: str) -> str | None:
                opts = weapon_ids.get(name.lower()) or weapon_ids.get(f"{name} ({team_el})".lower() if team_el else "", [])
                if not opts:
                    return None
                same = [i for i, e in opts if e == team_el]
                return (same or [opts[0][0]])[0]

            weapons = [dict(w, id=weapon_id(w["name"])) for w in t["weapons"]]
            chars = [{"name": c, "id": char_ids.get(c.lower())} for c in t["characters"]]
            summon = lambda s: {"name": s, "id": summon_ids.get(s.lower()) if s else None}
            def swap_ids(sw: dict) -> dict:
                slot = sw["slot"]
                look = char_ids if slot.startswith("char") else summon_ids if slot in ("main", "support") or slot.startswith(("s", "sub")) else None
                picks = [{"name": nm, "id": (look.get(nm.lower()) if look is not None else weapon_id(nm))} for nm in sw["names"]]
                return {"slot": slot, "picks": picks, "role": sw["role"]}

            db.execute(
                "INSERT INTO reference_teams (raid_id, style, setup, title, clear_time, element, class, mc_skills, characters, weapons, main_summon, support_summon, subs, weapon_keys, setup_tags, swaps, comments, rotation)"
                " VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                (rid, style, t["setup"], t["title"], t["time"], team_el, t["class"], json.dumps(t["skills"]), json.dumps(chars),
                 json.dumps(weapons), json.dumps(summon(t["main_summon"])), json.dumps(summon(t["support_summon"])),
                 json.dumps([summon(s) for s in t["subs"]]), json.dumps(t["keys"]),
                 json.dumps(t["setup_tags"]), json.dumps([swap_ids(sw) for sw in t["swaps"]]), t["comments"], t["rotation"]),
            )
            n += 1
    return n
