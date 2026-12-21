"""Characters, classes and raids for the data pack."""

from __future__ import annotations

import re

from .build_util import clean, integer, text, element, insert_record

CHARACTER_FIELDS = ["id", "name", "title", "rarity", "element", "type", "race", "weapon", "max_evo",
                    "max_atk", "flb_atk", "t5_atk", "max_hp", "flb_hp", "t5_hp", "base_da", "base_ta", "release_date"]


def _number(v) -> float | None:
    m = re.search(r"-?\d+(?:\.\d+)?", str(v or ""))
    return float(m.group(0)) if m else None


def characters(db, wiki) -> dict[str, int]:
    for c in wiki.cargo("characters", CHARACTER_FIELDS):
        cid, name = text(c.get("id")), text(c.get("name"))
        if not cid or not name:
            continue
        atk = next((integer(c.get(k)) for k in ("t5_atk", "flb_atk", "max_atk") if integer(c.get(k))), None)
        hp = next((integer(c.get(k)) for k in ("t5_hp", "flb_hp", "max_hp") if integer(c.get(k))), None)
        insert_record(db, "characters",
            (cid, name, text(c.get("title")), (text(c.get("rarity")) or "R").upper(), element(c.get("element")),
             (text(c.get("type")) or "").lower() or None, text(c.get("race")), text(c.get("weapon")),
             integer(c.get("max_evo")) or 4, f"Npc_t_{cid}_01.png", atk, hp,
             _number(c.get("base_da")), _number(c.get("base_ta")), text(c.get("release_date"))),
        )

    known = {r[0] for r in db.execute("SELECT id FROM characters")}
    kinds = [
        ("skill", "character_skills", ["character_id", "ix", "type", "icon", "name", "description", "cooldown", "duration", "obtain"]),
        ("support", "character_passives", ["character_id", "ix", "icon", "name", "description", "obtain"]),
        ("ougi", "character_ougi", ["character_id", "ix", "type", "name", "description", "obtain"]),
    ]
    counts = {}
    for kind, table, fields in kinds:
        n = 0
        for r in wiki.cargo(table, fields, order_by="_ID"):
            cid = text(r.get("character_id"))
            if cid not in known or not text(r.get("name")):
                continue
            insert_record(db, "character_skills",
                (cid, kind, integer(r.get("ix")) or 0, text(r.get("type")) or "", text(r.get("name")),
                 clean(r.get("description")), text(r.get("cooldown")), text(r.get("duration")),
                 text(r.get("icon")), clean(r.get("obtain"))),
            )
            n += 1
        counts[kind] = n
    return counts


def classes(db, wiki) -> int:
    for c in wiki.cargo("classes", ["id", "name", "family", "row", "style", "wep1", "wep2", "description"]):
        if not text(c.get("id")) or not text(c.get("name")):
            continue
        weps = ", ".join(w for w in (text(c.get("wep1")), text(c.get("wep2"))) if w)
        insert_record(db, "classes",
                   (text(c["id"]), text(c["name"]), text(c.get("family")), text(c.get("row")),
                    text(c.get("style")), weps or None, clean(c.get("description"))))
    n = 0
    for s in wiki.cargo("class_skill", ["class_id", "class", "ix", "name", "description", "cooldown", "duration", "icon", "is_sub", "ex"], order_by="_ID"):
        if not text(s.get("name")):
            continue
        db.execute("INSERT INTO class_skills VALUES (?,?,?,?,?,?,?,?,?,?)",
                   (text(s.get("class_id")), text(s.get("class")), integer(s.get("ix")) or 0, text(s.get("name")),
                    clean(s.get("description")), text(s.get("cooldown")), text(s.get("duration")), text(s.get("icon")),
                    1 if (text(s.get("is_sub")) or "").lower() in {"1", "yes", "true"} else 0,
                    1 if (text(s.get("ex")) or "").lower() in {"1", "yes", "true"} else 0))
        n += 1
    return n


# ---------- raids ----------

def _sections(raids_page: str):
    """(category, [link targets]) for every raid group from the Impossible tier up."""
    start = raids_page.find("Impossible Raids==")
    body = raids_page[start:]
    parts = re.split(r"^(={3,4})\s*(.+?)\s*\1\s*$", body, flags=re.M)
    out = []
    for i in range(1, len(parts) - 2, 3):
        title, content = parts[i + 1], parts[i + 2]
        title = title.replace("{{star}}", "★").replace(" Raids", "").strip()
        if title in {"Story", "Omega"} and "link=" not in content:
            continue
        links = re.findall(r"link=([^|\]]+)", content)
        if title == "Story" or not links:
            continue
        out.append((title, [l.strip() for l in links]))
    return out


def _pick_template(page_text: str, anchor: str) -> str | None:
    temps = re.findall(r"\{\{(Raids:[^}|]+)\}\}", page_text)
    if not temps:
        return None
    a = anchor.replace("_", " ").replace(".28", "(").replace(".29", ")").lower()
    hard = "hard" in a
    words = [w for w in re.findall(r"[a-z]+", a) if w not in {"impossible", "hard", "raid", "the"}]

    def score(t: str) -> int:
        tl = t.lower()
        s = 0
        s += 4 if ("impossible" in tl) else 0
        s += 3 if (("hard" in tl) == hard) else -3
        s += sum(2 for w in words if w in tl)
        return s
    return max(temps, key=score)


def _field(block: str, name: str) -> str | None:
    m = re.search(rf"^\s*\|{name}\s*=(.*?)(?=^\s*\|[a-z_]+\s*=|\Z)", block, re.M | re.S)
    return text(m.group(1)) if m else None


def _enemies(t: str) -> list[dict]:
    out = []
    for chunk in re.split(r"\{\{\s*BattleEnemy", t)[1:]:
        out.append({
            "name": clean(_field(chunk, "name")),
            "level": integer(_field(chunk, "lvl")),
            "element": element(_field(chunk, "element")),
            # "1,013,000,000 (100%)": the first number is the HP
            "hp": integer((re.search(r"[\d,]{4,}", _field(chunk, "hp") or "") or re.search("", "")).group(0).replace(",", "") or None),
            "charge": integer(_field(chunk, "ct")),
            # defence sits inside the BattleResist block: |def=42
            "def": integer((re.search(r"\|\s*def\s*=\s*(\d+)", chunk) or re.search("()", "")).group(1) or None),
            "specials": clean(_field(chunk, "ca_desc")),
            "notes": clean(_field(chunk, "notes")),
            # raw text keeps the status templates, for the threat profile
            "raw": (_field(chunk, "ca_desc") or "") + "\n" + (_field(chunk, "notes") or ""),
        })
    return [e for e in out if e["name"]]


def _items(v: str | None) -> str | None:
    """'30 AP, {{Itm|Green Dragon Eye,3}}' -> '30 AP, 3× Green Dragon Eye'."""
    if not v:
        return None
    v = re.sub(r"\{\{\s*Itm\|([^,}|]+),\s*(\d+)[^}]*\}\}", lambda m: f"{m.group(2)}× {m.group(1).strip()}", v)
    v = re.sub(r"\{\{\s*Itm\|([^,}|]+)[^}]*\}\}", lambda m: m.group(1).strip(), v)
    # item lists: {{ItmLst|Michael Anima,1|Gabriel Anima,1}} -> "1× Michael Anima, 1× Gabriel Anima"
    v = re.sub(r"\{\{\s*ItmLst\|([^}]*)\}\}", lambda m: ", ".join(
        (f"{p.split(',')[1].strip()}× {p.split(',')[0].strip()}" if "," in p else p.strip())
        for p in m.group(1).split("|") if p.strip() and "=" not in p), v)
    v = re.sub(r"\{\{\s*location\|[^}]*\}\}", "a story chapter", v)
    v = re.sub(r"\s*<br\s*/?>\s*|\s*</br>\s*", " ", v)
    v = re.split(r"\s*\|\s*|\{\{", clean(v) or "")[0]  # stop where the next template field begins
    v = re.sub(r",\s*,", ",", re.sub(r"\s+", " ", v)).strip(" ,·")
    return v or None


def _expr(v: str | None) -> int | None:
    """The wiki writes some numbers as '{{ #expr: 155500000 / 100 * 0.185 round -3 }}'."""
    if not v:
        return None
    m = re.search(r"#expr:\s*([0-9.\s+*/()-]+?)\s*(?:round\s*(-?\d+))?\s*\}\}", v)
    if not m:
        n = re.search(r"[\d,]+", v)
        return int(n.group(0).replace(",", "")) if n else None
    value = eval(m.group(1), {"__builtins__": {}}, {})  # digits and arithmetic only (checked by the pattern)
    places = int(m.group(2) or 0)
    return int(round(value, places))


def _raid_field(block: str, name: str) -> str | None:
    """Like _field, but also reads a field written on the same line as the previous one
    (`...{{Itm|Galbinus Centrum,5}}|cost_join=Rank 120+, 3 EP`)."""
    m = re.search(rf"(?:^\s*|(?<=\}}\}}))\|{name}\s*=(.*?)(?=^\s*\|[a-z_]+\s*=|(?<=\}}\}})\|[a-z_]+\s*=|\Z)",
                  block, re.M | re.S)
    return text(m.group(1)) if m else None


def raid_info(body: str) -> dict:
    """Hosting, joining and blue-chest details from a raid template."""
    pct = _raid_field(body, "loot_blue_contribution")
    return {
        "host": _items(_raid_field(body, "cost_host")),
        "join": _items(_raid_field(body, "cost_join")),
        "unlock": _items(_raid_field(body, "unlock")),
        "players": integer(_raid_field(body, "participants")),
        "blue_pct": (clean(pct) or "").strip() or None if pct else None,
        "blue_honors": _expr(_raid_field(body, "loot_blue_contribution_min")),
    }


def _insert_raid(db, cat, title, tmpl, body, enemies, rid, order, raw_out):
    name = clean(_field(body, "name")) or title.replace(" (Raid)", "")
    # Some raids use quest titles; players know them by the boss.
    base = title.replace(" (Raid)", "").strip()
    if title.endswith("(Raid)") and base.lower() not in name.lower():
        name = base + (" (Hard)" if "hard" in (tmpl or "").lower() else "")
    boss = max(enemies, key=lambda e: e["hp"] or 0)
    tweet = _field(body, "tweetdeck") or ""
    lvl_m = re.search(r"Lvl?\s*(\d+)", tweet)
    level = boss["level"] or (int(lvl_m.group(1)) if lvl_m else None)
    els = {e["element"] for e in enemies if e["element"] != "any"}
    el = boss["element"] if boss["element"] != "any" else (els.pop() if len(els) == 1 else "any")
    image = text((_field(body, "image") or "").replace(" ", "_")) if _field(body, "image") else None
    db.execute("INSERT INTO raids VALUES (?,?,?,?,?,?,?,?,?)",
               (rid, name, cat, order, level, el, boss["hp"], image, title))
    if raw_out is not None:
        raw_out[rid] = [e["raw"] for e in enemies]
    info = raid_info(body)
    db.execute("INSERT INTO raid_info VALUES (?,?,?,?,?,?,?,?)",
               (rid, info["host"], info["join"], info["unlock"], info["players"], info["blue_pct"], info["blue_honors"], boss.get("def")))
    for i, e in enumerate(enemies):
        db.execute("INSERT INTO raid_enemies VALUES (?,?,?,?,?,?,?,?,?)",
                   (rid, i, e["name"], e["level"], e["element"], e["hp"], e["charge"], e["specials"], e["notes"]))


def raids(db, wiki, raw_out: dict | None = None) -> int:
    page = wiki.wikitext(["Raids"])["Raids"]
    groups = _sections(page)
    diagnostics = getattr(wiki, "encounter_inventory", None)
    pages = sorted({l.split("#")[0].replace("_", " ") for _, links in groups for l in links})
    texts = wiki.wikitext(pages)

    chosen = []  # (category, page, template)
    for cat, links in groups:
        for link in links:
            title, _, anchor = link.partition("#")
            title = title.replace("_", " ")
            src = texts.get(title)
            if src is None:
                if diagnostics is not None:
                    diagnostics.append({"category": cat, "link": link, "status": "missing_page"})
                continue
            tmpl = _pick_template(src, anchor)
            chosen.append((cat, title, tmpl, link))

    tmpl_texts = wiki.wikitext(sorted({t for _, _, t, _ in chosen if t}))
    order = 0
    seen = set()
    for cat, title, tmpl, link in chosen:
        body = tmpl_texts.get(tmpl) if tmpl else texts.get(title)
        if not body or "BattleEnemy" not in body:
            if diagnostics is not None:
                diagnostics.append({"category": cat, "link": link, "template": tmpl, "status": "missing_battle_data"})
            continue
        enemies = _enemies(body)
        if not enemies:
            if diagnostics is not None:
                diagnostics.append({"category": cat, "link": link, "template": tmpl, "status": "unparsed_enemies"})
            continue
        rid = re.sub(r"[^a-z0-9]+", "-", (tmpl or title).split(":", 1)[-1].lower()).strip("-")
        if rid in seen:
            if diagnostics is not None:
                diagnostics.append({"category": cat, "link": link, "template": tmpl, "id": rid, "status": "duplicate_id"})
            continue
        if diagnostics is not None:
            diagnostics.append({"category": cat, "link": link, "template": tmpl, "id": rid, "status": "normalized"})
        seen.add(rid)
        _insert_raid(db, cat, title, tmpl, body, enemies, rid, order, raw_out)
        order += 1
    return order


def additional_raids(db, wiki, raw_out: dict | None = None) -> int:
    """Include standard and story raids with unambiguous source templates."""
    index = wiki.wikitext(["Raids"])["Raids"]
    if not all(heading in index for heading in ("==Standard Raids==", "==Impossible Raids==", "===Story Raids===")):
        raise ValueError("The raid inventory headings changed; review the source before rebuilding")
    standard = index.split("==Standard Raids==", 1)[1].split("==Impossible Raids==", 1)[0]
    story = index.split("===Story Raids===", 1)[1].split("===", 1)[0]
    sections = re.split(r"^={3,4}\s*(.+?)\s*={3,4}\s*$", standard, flags=re.M)
    groups = [("Story", story)]
    for i in range(1, len(sections) - 1, 2):
        category = sections[i].replace(" Raids", "")
        groups.append(("Standard " + category, sections[i + 1]))
    links = [(category, link.strip()) for category, section in groups
             for link in re.findall(r"link=([^|\]]+)", section)]
    titles = sorted({link.split("#")[0].replace("_", " ") for _, link in links})
    if wiki.offline:
        pages, ambiguous = wiki.cached_wikitext(titles)
    else:
        pages, ambiguous = wiki.wikitext(titles), []
    candidates = []
    diagnostics = wiki.encounter_inventory
    for category, link in links:
        title, _, anchor = link.partition("#")
        title = title.replace("_", " ")
        if title not in pages:
            diagnostics.append({"category": category, "link": link,
                                "status": "ambiguous_page" if title in ambiguous else "missing_page"})
            continue
        templates = re.findall(r"\{\{(Raids:[^}|]+)\}\}", pages[title])
        tier = {"Story": "Impossible", "Standard Omega": "Extreme", "Standard Tier 2 Summon": "Extreme",
                "Standard Primarch": "Extreme", "Standard Nightmare": "Nightmare", "Standard Ultimate": "Normal"}.get(category)
        matches = [template for template in templates if template.endswith(" " + (anchor or tier or ""))]
        if len(matches) != 1:
            diagnostics.append({"category": category, "link": link, "status": "ambiguous_template", "templates": templates})
            continue
        candidates.append((category, link, title, matches[0]))
    templates = sorted({template for _, _, _, template in candidates})
    if wiki.offline:
        bodies, ambiguous = wiki.cached_wikitext(templates)
    else:
        bodies, ambiguous = wiki.wikitext(templates), []
    order = db.execute("SELECT COALESCE(MAX(sort_order), -1) + 1 FROM raids").fetchone()[0]
    count = 0
    for category, link, title, template in candidates:
        body = bodies.get(template)
        enemies = _enemies(body) if body else []
        if not enemies:
            diagnostics.append({"category": category, "link": link, "template": template,
                                "status": "ambiguous_template" if template in ambiguous else "missing_battle_data"})
            continue
        rid = re.sub(r"[^a-z0-9]+", "-", template.split(":", 1)[-1].lower()).strip("-")
        if db.execute("SELECT 1 FROM raids WHERE id=?", (rid,)).fetchone():
            diagnostics.append({"category": category, "link": link, "template": template, "id": rid, "status": "duplicate_id"})
            continue
        _insert_raid(db, category, title, template, body, enemies, rid, order, raw_out)
        diagnostics.append({"category": category, "link": link, "template": template, "id": rid, "status": "normalized"})
        count += 1
        order += 1
    return count
