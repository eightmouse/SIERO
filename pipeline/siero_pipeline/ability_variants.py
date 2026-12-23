"""Ability rows by track, set and style (docs/ability-variants.md).

`character_skills` keeps the base set and base passives of the default style. Everything else goes to
`character_ability_variants`, which carries no effects and grants nothing. A source label that isn't
understood stops the build; no row is dropped silently.
"""

from __future__ import annotations

import collections
import hashlib
import json
import re
from pathlib import Path

from .build_util import clean, integer, text

CONDITIONS = Path(__file__).with_name("ability_conditions.json")

SOURCES = (
    ("skill", "character_skills", ["character_id", "ix", "type", "icon", "name", "description", "cooldown", "duration", "obtain"]),
    ("support", "character_passives", ["character_id", "ix", "icon", "name", "description", "obtain"]),
    ("ougi", "character_ougi", ["character_id", "ix", "type", "name", "description", "obtain"]),
)

# Characters known to hold two different mastery rows with nothing saying which applies.
REVIEWED_MASTERY_CONFLICTS = {"3040101000"}

_COLUMNS = ("ability_id", "character_id", "style_id", "track", "slot", "set_id", "variant", "source_label",
            "name", "description", "source_description", "cooldown", "duration", "icon", "obtain",
            "selection", "replaces_state", "replaces", "requires", "inventory_records", "exclusive_group",
            "condition_state", "condition_text", "condition_source", "effects_state", "in_character_skills",
            "source_kind", "source_ref", "source_sha256")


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


# --- source labels --------------------------------------------------------------------------------

def parse_label(table: str, label: str | None, obtain: str | None) -> tuple[str, int | None, str, int | None]:
    """(track, slot, set, variant) of a source row. Anything else is an error, never slot 0."""
    value = (label or "").strip()
    if table == "character_skills":
        if m := re.fullmatch(r"([1-4])([ab]?)", value):
            return "skill", int(m[1]), m[2], None
        if m := re.fullmatch(r"([1-4])-([12])", value):
            return "skill", int(m[1]), "", int(m[2])
    elif table == "character_passives":
        if re.fullmatch(r"[1-4]", value):
            return "innate", int(value), "", None
        if value == "emp":
            return "mastery", None, "", None
        if value == "emp2":
            return "transcended_mastery", None, "", None
        if value == "domain":
            if "Domain of the Evoker" in (obtain or ""):
                return "domain", None, "", None
            if "Radiance of the Eternal" in (obtain or ""):
                return "radiance", None, "", None
    elif table == "character_ougi" and re.fullmatch(r"[1-9]", value):
        return "charge_attack", int(value), "", None
    raise ValueError(f"Unknown ability label {label!r} in {table} (unlock text {obtain!r})")


def requires(track: str) -> tuple[str, int]:
    """What owning it depends on, and whether Inventory can record that."""
    need = {"mastery": "mastery", "transcended_mastery": "mastery and transcendence", "domain": "domain",
            "radiance": "radiance", "charge_attack": "uncap"}.get(track, "level")
    return need, int(need in ("level", "uncap"))


# --- the build ------------------------------------------------------------------------------------

def write(db, wiki) -> dict[str, int]:
    known = {r[0] for r in db.execute("SELECT id FROM characters")}
    pages = styles(character_pages(wiki))
    conditions = _conditions(pages)
    counts: collections.Counter = collections.Counter()
    variants: dict[str, dict] = {}
    base: dict[tuple, tuple] = {}
    matched: set[tuple[str, int, str]] = set()  # (character, style, page field) that a source row carries

    def add_base(values: tuple, *, placeholder: bool = False) -> bool:
        """Inserts into character_skills. A different row already there is an error, except where
        the slot is a placeholder that keeps its first row for current readers."""
        key = values[:4]
        if key not in base:
            base[key] = values
            db.execute("INSERT INTO character_skills VALUES (?,?,?,?,?,?,?,?,?,?)", values)
            return True
        if base[key] == values:
            return True
        if not placeholder:
            raise ValueError(f"Two different abilities for {key}: {base[key][4]!r} and {values[4]!r}")
        return False

    def add_variant(row: dict) -> None:
        digest = hashlib.sha256(f"{row['name']}|{row['source_description'] or ''}".encode()).hexdigest()[:10]
        ident = ":".join(str(row[k] if row[k] is not None else "-")
                         for k in ("character_id", "style_id", "track", "slot", "set_id", "variant")) + f":{digest}"
        previous = variants.get(ident)
        if previous is None:
            variants[ident] = dict(row, ability_id=ident)
        elif all(previous[k] == row[k] for k in ("cooldown", "duration", "obtain", "icon")):
            counts["duplicate source rows"] += 1
        else:
            raise ValueError(f"Two different abilities share the identity {ident}")

    for kind, table, fields in SOURCES:
        for position, r in enumerate(wiki.cargo(table, fields, order_by="_ID")):
            cid, name = text(r.get("character_id")), text(r.get("name"))
            if cid not in known or not name:
                counts["rows without a known character or name"] += 1
                continue
            counts["source rows"] += 1
            obtain = clean(r.get("obtain"))
            track, slot, set_id, variant = parse_label(table, r.get("ix"), obtain)
            forms = pages.get(cid, {})
            found: list[int] = []
            if len(forms) > 1 and track in ("skill", "innate", "charge_attack"):
                for number, (_, page) in forms.items():
                    for s in page_slots(page):
                        if s["track"] == track and norm(s["source_name"]) == norm(name):
                            found.append(number)
                            matched.add((cid, number, s["field"]))
                if not found:
                    raise ValueError(f"{cid}: {name!r} is on neither style's page")
            else:
                for number, (_, page) in forms.items():
                    for s in page_slots(page):
                        if s["track"] == track and norm(name) in (norm(p) for p in s["source_name"].split(" / ") + [s["source_name"]]):
                            matched.add((cid, number, s["field"]))
            values = (cid, kind, integer(r.get("ix")) or 0, text(r.get("type")) or "", name, clean(r.get("description")),
                      text(r.get("cooldown")), text(r.get("duration")), text(r.get("icon")), obtain)
            default = not found or 1 in found
            plain_slot = set_id == "" and variant is None and track in ("skill", "innate", "charge_attack")
            kept = False
            if plain_slot and default:
                kept = add_base(values)
            elif set_id or variant is not None:
                # Current readers still find one of these at slot 0. They stay until a reader lists the table.
                kept = add_base(values, placeholder=True)
            elif track == "mastery":
                had = values[:4] in base
                kept = add_base(values, placeholder=True)
                if had and not kept and cid not in REVIEWED_MASTERY_CONFLICTS:
                    raise ValueError(f"{cid}: two different mastery abilities")
            if plain_slot and default and len(found) < 2:
                counts["base rows"] += 1
                continue
            need, recorded = requires(track)
            row = dict(character_id=cid, style_id=None, track=track, slot=slot, set_id=set_id, variant=variant,
                       source_label=text(r.get("ix")), name=name, description=clean(r.get("description")),
                       source_description=text(r.get("description")), cooldown=text(r.get("cooldown")),
                       duration=text(r.get("duration")), icon=text(r.get("icon")), obtain=obtain,
                       selection="not_established", replaces_state="not_established", replaces=None,
                       requires=need, inventory_records=recorded, exclusive_group=None,
                       condition_state="not_established", condition_text=None, condition_source=None,
                       effects_state="not_read", in_character_skills=int(kept), source_kind="cargo",
                       source_ref=f"{table}#{position}",
                       source_sha256=hashlib.sha256(json.dumps(r, sort_keys=True, ensure_ascii=False).encode()).hexdigest())
            if variant == 2:
                row.update(replaces_state="known_slot", replaces=f"skill:{slot}:variant 1")
            if len(forms) <= 1:
                add_variant(dict(row, style_id=1 if forms else None))
            else:
                for number in sorted(found) or [None]:
                    if not (number == 1 and plain_slot):
                        add_variant(dict(row, style_id=number))
            if plain_slot and default:
                counts["base rows"] += 1

    # Abilities a page names that no source row carries.
    for cid, forms in pages.items():
        if cid not in known:
            continue
        for number, (title, page) in forms.items():
            for s in page_slots(page):
                if (cid, number, s["field"]) in matched:
                    continue
                if len(forms) == 1:
                    continue  # counted below as a list that doesn't account for its page
                values = page_values(page, s)
                counts["abilities taken from pages"] += 1
                if number == 1 and not s["set_id"]:
                    add_base((cid, s["kind"], s["slot"], "skill" if s["kind"] == "skill" else "", values["name"],
                              values["description"], values["cooldown"], values["duration"], values["icon"], values["obtain"]))
                    continue
                need, recorded = requires(s["track"])
                add_variant(dict(values, character_id=cid, style_id=number, track=s["track"], slot=s["slot"],
                                 set_id=s["set_id"], variant=None, source_label=s["field"], selection="not_established",
                                 replaces_state="not_established", replaces=None, requires=need,
                                 inventory_records=recorded, exclusive_group=None, condition_state="not_established",
                                 condition_text=None, condition_source=None, effects_state="not_read",
                                 in_character_skills=0, source_kind="page", source_ref=f"{title}#{s['field']}",
                                 source_sha256=hashlib.sha256(page.encode()).hexdigest()))

    for row in variants.values():
        cid = row["character_id"]
        forms = pages.get(cid, {})
        if len(forms) > 1 and row["style_id"] is not None:
            row["exclusive_group"] = f"style:{cid}"
        if row["set_id"] or row["variant"] is not None:
            if found := conditions.get(cid):
                row.update(condition_state="stated", condition_text=found["text"], condition_source=found["source"],
                           selection=found["selection"])
    db.executemany(f"INSERT INTO character_ability_variants ({','.join(_COLUMNS)}) VALUES ({','.join('?' * len(_COLUMNS))})",
                   [tuple(v[c] for c in _COLUMNS) for _, v in sorted(variants.items())])

    for cid, forms in sorted(pages.items()):
        if cid not in known:
            continue
        for number, (title, page) in sorted(forms.items()):
            if len(forms) > 1:
                unlock = next((plain(line) for line in page.splitlines() if "swap to this style" in line), None)
                db.execute("INSERT INTO character_forms VALUES (?,?,?,?,?,?)",
                           (cid, number, text(field(page, "style_name")), title, unlock,
                            hashlib.sha256(page.encode()).hexdigest()))
            names = {r[0] for r in db.execute("SELECT name FROM character_skills WHERE character_id=?", (cid,))}
            names |= {v["name"] for v in variants.values()
                      if v["character_id"] == cid and v["style_id"] in (number, None)}
            have = {norm(n) for n in names}
            missing = [s["name"] for s in page_slots(page) if norm(s["source_name"]) not in have
                       and not all(norm(p) in have for p in s["source_name"].split(" / "))]
            db.execute("INSERT INTO character_ability_lists VALUES (?,?,?,?)",
                       (cid, number, int(not missing), json.dumps(missing, ensure_ascii=False) if missing else None))
            counts["ability lists not accounting for their page"] += bool(missing)
    counts["variant rows"] = len(variants)
    counts["base rows stored"] = len(base)
    return dict(counts)


def _conditions(pages) -> dict[str, dict]:
    """Reviewed sentences that state a switch. Each must still be on the page it cites."""
    out = {}
    for item in json.loads(CONDITIONS.read_text(encoding="utf-8")):
        cid = item["character_id"]
        if cid not in pages:
            continue
        title, page = pages[cid][item.get("style_id", 1)]
        if item["text"] not in (plain(field(page, item["field"])) or "").replace("\n", " "):
            raise ValueError(f"{cid}: the reviewed condition {item['text']!r} is no longer in {title}#{item['field']}")
        out[cid] = dict(text=item["text"], source=f"{title}#{item['field']}", selection=item["selection"])
    return out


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


def mark_effects(db) -> None:
    """Says which style abilities had their effects read into `character_form_effects`."""
    db.execute("""UPDATE character_ability_variants SET effects_state = CASE
        WHEN EXISTS(SELECT 1 FROM character_form_effects e WHERE e.character_id = character_ability_variants.character_id
            AND e.style_id = character_ability_variants.style_id
            AND e.kind = CASE track WHEN 'innate' THEN 'support' ELSE 'skill' END AND e.ix = slot) THEN 'read'
        ELSE 'read_none' END
        WHERE track IN ('skill', 'innate') AND set_id = '' AND variant IS NULL AND source_kind IN ('cargo', 'page')
            AND EXISTS(SELECT 1 FROM character_forms f WHERE f.character_id = character_ability_variants.character_id
                AND f.style_id = character_ability_variants.style_id)""")
    db.execute("""UPDATE character_ability_variants SET effects_state = 'read'
        WHERE track = 'charge_attack' AND EXISTS(SELECT 1 FROM character_form_effects e
            WHERE e.character_id = character_ability_variants.character_id
            AND e.style_id = character_ability_variants.style_id AND e.kind = 'ougi' AND e.note = name)""")
