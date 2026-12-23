"""Characters with more than one style under one ID (docs/ability-variants.md).

`character_skills` holds the default style's rows, so that two styles are never mixed.
"""

from __future__ import annotations

import collections
import hashlib
import json
import re

from .build_util import clean, insert_record, integer, text

SOURCES = (
    ("skill", "character_skills", ["character_id", "ix", "type", "icon", "name", "description", "cooldown", "duration", "obtain"]),
    ("support", "character_passives", ["character_id", "ix", "icon", "name", "description", "obtain"]),
    ("ougi", "character_ougi", ["character_id", "ix", "type", "name", "description", "obtain"]),
)


# --- character pages ------------------------------------------------------------------------------

def field(page: str, name: str) -> str | None:
    m = re.search(rf"^\|{name}[ \t]*=(.*?)(?=^\|[A-Za-z0-9_]+[ \t]*=|^\}}\}}|\Z)", page, re.M | re.S)
    return m.group(1).strip() if m else None


def character_pages(wiki) -> dict[str, str]:
    """Every SSR and SR character page. One list for all callers, so they share the saved responses."""
    rows = wiki.cargo("characters", ["_pageName=page", "id", "rarity"])
    titles = sorted({r["page"] for r in rows if (r.get("rarity") or "").upper() in {"SSR", "SR"} and r.get("page")})
    return wiki.wikitext(titles)


def style_id(page: str) -> int:
    return integer(field(page, "style_id")) or 1


def styles(pages: dict[str, str]) -> dict[str, dict[int, tuple[str, str]]]:
    """character id -> style id -> (page title, page text). Two pages of one ID must be two styles."""
    out: dict[str, dict[int, tuple[str, str]]] = collections.defaultdict(dict)
    for title, page in sorted(pages.items()):
        cid = (field(page, "id") or "").strip()
        if not cid or "/" in title or field(page, "a1_name") is None:
            continue
        number = style_id(page)
        if number in out[cid]:
            raise ValueError(f"{cid}: pages {out[cid][number][0]!r} and {title!r} declare the same style")
        out[cid][number] = (title, page)
    for cid, found in out.items():
        if len(found) > 1 and 1 not in found:
            raise ValueError(f"{cid}: no default style among {sorted(t for t, _ in found.values())}")
    return out


def norm(name: str | None) -> str:
    return " ".join((clean(name) or "").replace("\xa0", " ").split()).lower()


def page_slots(page: str) -> list[dict]:
    """Every ability slot a page names."""
    out = []
    for key, raw in re.findall(r"^\|((?:a[1-4][ab]?|sa\d?|ougi\d?))_name[ \t]*=[ \t]*([^\n]*)$", page, re.M):
        if not norm(raw):
            continue
        if m := re.fullmatch(r"a([1-4])([ab]?)", key):
            kind, track, slot, set_id = "skill", "skill", int(m[1]), m[2]
        elif m := re.fullmatch(r"sa(\d?)", key):
            kind, track, slot, set_id = "support", "innate", int(m[1] or 1), ""
        else:
            kind, track, slot, set_id = "ougi", "charge_attack", int(key[4:] or 1), ""
        out.append(dict(field=key, kind=kind, track=track, slot=slot, set_id=set_id, name=clean(raw), source_name=raw))
    return out


def plain(wikitext: str | None) -> str | None:
    """Readable text of a page field. Templates keep what they display."""
    if not wikitext:
        return None
    s = re.sub(r"<ref[^>]*/>|<ref[^>]*>.*?</ref>", "", wikitext, flags=re.S)
    s = re.sub(r"\[\[(?:File|Image):[^\]]*\]\]", "", s)
    s = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", s)
    while m := re.search(r"\{\{([^{}]*)\}\}", s):
        parts = m[1].split("|")
        head = parts[0].strip().lower()
        named = dict(p.split("=", 1) for p in parts[1:] if "=" in p)
        first = next((p for p in parts[1:] if "=" not in p), "")
        if head == "infodes":
            out = named.get("des", "")
            for number in ("1", "2"):
                if named.get(f"des{number}"):
                    out += f"\nAt level {named.get(f'level{number}', '?')}: {named[f'des{number}']}"
        elif head in ("status", "tt", "atkmod"):
            out = first
        else:
            out = ""
        s = s[:m.start()] + out + s[m.end():]
    return clean(s)


def _turns(value: str | None) -> str | None:
    """`cooldown` and `duration` of a page-only ability, from the values its templates hold."""
    if not value or value.strip() in ("", "-"):
        return value.strip() if value else None
    out = []
    for template in re.findall(r"\{\{Info(?:Cd|Dur)\|([^{}]*)\}\}", value):
        values = dict(part.split("=", 1) for part in template.split("|") if "=" in part)
        base = values.get("cooldown") or values.get("duration")
        if not base:
            continue
        line = f"{base} {'sec' if values.get('type') == 's' else 'turns'}"
        if values.get("cooldown1"):
            line += f"\nLvl {values.get('level1', '?')}: {values['cooldown1']} turns"
        out.append(line)
    return " /\n".join(out) or plain(value)


def _unlock(value: str | None) -> str | None:
    values = dict(re.findall(r"\b(obtained|enhanced2?)\s*=\s*([0-9]+)", value or ""))
    lines = [f"Lvl {values['obtained']}"] if "obtained" in values else []
    lines += [f"⇧ Lvl {values[k]}" for k in ("enhanced", "enhanced2") if k in values]
    return "\n".join(lines) or plain(value)


def page_values(page: str, slot: dict) -> dict:
    key = slot["field"]
    description = field(page, f"{key}_effdesc" if slot["kind"] == "skill" else f"{key}_desc")
    obtain = field(page, f"{key}_oblevel") or field(page, f"{key}_level") or field(page, f"{key}_label")
    return dict(name=slot["name"], description=plain(description), source_description=description,
                cooldown=_turns(field(page, f"{key}_cd")), duration=_turns(field(page, f"{key}_dur")),
                icon=text(field(page, f"{key}_icon")), obtain=_unlock(obtain))


# --- the build ------------------------------------------------------------------------------------

TRACKS = {"skill": "skill", "support": "innate", "ougi": "charge_attack"}


def write(db, wiki) -> dict[str, int]:
    known = {r[0] for r in db.execute("SELECT id FROM characters")}
    styled = {cid: forms for cid, forms in styles(character_pages(wiki)).items() if len(forms) > 1 and cid in known}
    counts: collections.Counter = collections.Counter()
    matched: set[tuple[str, str]] = set()  # default-page fields that a source row carries

    def insert(cid, kind, ix, variant, name, description, cooldown, duration, icon, obtain):
        insert_record(db, "character_skills",
                      (cid, kind, ix, variant, name, description, cooldown, duration, icon, obtain))

    for kind, table, fields in SOURCES:
        for r in wiki.cargo(table, fields, order_by="_ID"):
            cid, name = text(r.get("character_id")), text(r.get("name"))
            if cid not in known or not name:
                continue
            # Mastery and domain passives aren't on style pages, so their labels aren't numbers.
            if cid in styled and (r.get("ix") or "").strip().isdigit():
                found = [(number, s["field"]) for number, (_, page) in styled[cid].items() for s in page_slots(page)
                         if s["track"] == TRACKS[kind] and norm(s["source_name"]) == norm(name)]
                if not found:
                    raise ValueError(f"{cid}: {name!r} is on neither style's page")
                matched.update((cid, key) for number, key in found if number == 1)
                if all(number != 1 for number, _ in found):
                    counts["rows of another style"] += 1
                    continue
            insert(cid, kind, integer(r.get("ix")) or 0, text(r.get("type")) or "", name, clean(r.get("description")),
                   text(r.get("cooldown")), text(r.get("duration")), text(r.get("icon")), clean(r.get("obtain")))
            counts[kind] += 1

    for cid, forms in sorted(styled.items()):
        _, page = forms[1]
        for s in page_slots(page):
            if (cid, s["field"]) not in matched and not s["set_id"]:
                v = page_values(page, s)
                insert(cid, s["kind"], s["slot"], "skill" if s["kind"] == "skill" else "", v["name"],
                       v["description"], v["cooldown"], v["duration"], v["icon"], v["obtain"])
                counts["abilities taken from pages"] += 1
        for number, (title, text_) in sorted(forms.items()):
            unlock = next((plain(line) for line in text_.splitlines() if "swap to this style" in line), None)
            db.execute("INSERT INTO character_forms VALUES (?,?,?,?,?,?)",
                       (cid, number, text(field(text_, "style_name")), title, unlock,
                        hashlib.sha256(text_.encode()).hexdigest()))
    return dict(counts)


def reference_team_forms(db) -> int:
    """Which style each recorded team names, for characters that have more than one."""
    titles: dict[str, dict[str, int]] = collections.defaultdict(dict)
    for cid, number, page in db.execute("SELECT character_id, style_id, page FROM character_forms"):
        titles[cid][page.lower()] = number
    out = []
    for team, characters, swaps in db.execute("SELECT id, characters, swaps FROM reference_teams ORDER BY id"):
        picks = [(f"character:{i}", c) for i, c in enumerate(json.loads(characters or "[]"))]
        picks += [(f"swap:{i}:{j}", p) for i, sw in enumerate(json.loads(swaps or "[]")) for j, p in enumerate(sw["picks"])]
        for place, pick in picks:
            cid = pick.get("id")
            if cid not in titles:
                continue
            number = titles[cid].get((pick.get("name") or "").lower())
            if number and number > 1:
                out.append((team, place, cid, pick["name"], number, "style_named"))
            else:
                # The default page's name doesn't show which style was used.
                out.append((team, place, cid, pick.get("name"), None,
                            "default_page_named" if number == 1 else "not_established"))
    db.executemany("INSERT INTO reference_team_forms VALUES (?,?,?,?,?,?)", out)
    return len(out)
