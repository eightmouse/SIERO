"""Build the bounded P18 review pack from approved SQLite and saved item pages."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import sqlite3

from bs4 import BeautifulSoup
from pipeline.siero_pipeline import coverage


BASE_SHA = "60338ac5a97cb9d9fade218b62440e4d80b86f88c0b415dda815a142b245402e"
BASE_COMMIT = "5f72003d9496c103e40df091742edfcac1a26b1f"
WEAPONS = {
    "1040426600": ("Twelfth Cane of the Passel", "water", "staff", 4, None),
    "1040818900": ("Blooming Higan", "earth", "harp", 3, None),
    "1040320600": ("Fiendaxe of Knowledge Verboten", "light", "axe", 4, "odious"),
    "1040919200": ("Abyssblade of Knowledge Verboten", "light", "katana", 4, "odious"),
}
ACTORS = {
    "3040690000": ("Kumbhira", "water", 4),
    "3040689000": ("Nehan", "earth", 4),
    "3040061000": ("Feena", "wind", 5),
}
SUMMONS = {"2040464000": ("Fairy Princess", "earth", 4, "holiday"), "2040453000": ("Papahlukruva", "light", 5, "odious")}
UPDATED = {"3040061000", "2040453000"}
UNRESOLVED = [
    "Feena 5-star maximum HP and ATK are blank in the captured item page. Both stay null at the new maximum.",
    "Feena's old capability and effect rows are retired. All three affected actors' source ability descriptions are available, with evaluator payloads withheld pending review of level gates, conditional effects and choices.",
    "Weapon skills and unlocks are present as source text. Numeric curves, Befoulments, Exorcision and Odious family/count behavior need separate engine review.",
    "Summon aura and call evidence is recorded. Conditional effects, Fairy Princess's unspecified ATK modifier, and Papahlukruva's Odious aura need evaluator review. Unlisted aura stages are not filled forward.",
]


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def rows(table):
    return [tr.find_all(["th", "td"], recursive=False) for tr in table.select(":scope > tbody > tr, :scope > tr")]


def text(cell):
    return cell.get_text(" ", strip=True)


def table_for(page, title):
    matches = [t for t in page.select("table") if (r := rows(t)) and r[0] and text(r[0][0]).startswith(title)]
    if not matches:
        raise ValueError(f"Missing rendered table {title}")
    return matches[0]


def labelled(page, label):
    for tr in page.select("tr"):
        cells = tr.find_all(["th", "td"], recursive=False)
        if len(cells) >= 2 and text(cells[0]) == label:
            return text(cells[1])
    return None


def character_labels(page, label):
    for tr in page.select("tr"):
        cells = tr.find_all(["th", "td"], recursive=False)
        if len(cells) == 2 and text(cells[0]).startswith(label):
            names = [m[1].lower() for a in cells[1].select("a[title]")
                     if (m := re.fullmatch(r"Category:(.+) Characters", a["title"]))]
            if names:
                return ", ".join(names)
    return None


def stat_rows(page, maximum):
    result = {}
    for tr in page.select("tr"):
        cells = tr.find_all(["th", "td"], recursive=False)
        if len(cells) < 3 or not (m := re.fullmatch(r"Level (\d+)", text(cells[0]))):
            continue
        stage = {1: 0, 100: 3, 150: 4, 200: 5}.get(int(m[1]))
        if stage is not None and stage <= maximum:
            hp, atk = (text(c).replace(",", "") for c in cells[1:3])
            result[stage] = (int(atk), int(hp)) if hp.isdecimal() and atk.isdecimal() else (None, None)
    if set(result) != ({0} | set(range(3, maximum + 1))) or None in result[maximum]:
        raise ValueError("Missing exact equipment-stage observations")
    return result


def source_page(directory, identifier):
    manifest = json.loads((directory / f"{identifier}.json").read_bytes())
    raw = (directory / f"{identifier}.html").read_bytes()
    if sha(raw) != manifest["sha256"]:
        raise ValueError(f"Source digest mismatch for {identifier}")
    page = BeautifulSoup(raw, "html.parser")
    if labelled(page, "ID") != identifier:
        raise ValueError(f"Rendered page does not identify {identifier}")
    return page, manifest


def icon(cell):
    image = cell.find("img")
    match = re.search(r"(?:\d+px-)?([^/]+\.png)(?:\.webp)?$", image.get("src", "")) if image else None
    return match[1] if match else None


def weapon(db, identifier, page, declaration):
    name, element, kind, maximum, series = declaration
    stats = stat_rows(page, maximum)
    db.execute("INSERT INTO weapons VALUES (?,?,?,?,?,?,?,?,?,?)", (identifier, name, series, "SSR", element, kind, maximum, *stats[maximum], None))
    db.executemany("INSERT INTO equipment_stats VALUES ('weapon',?,?,?,?)", [(identifier, stage, *v) for stage, v in stats.items()])
    slot, unlock = 0, 0
    for cells in rows(page.select_one("table.weapon-skills")):
        if len(cells) != 3:
            continue
        if re.fullmatch(r"▶\s*\d+", text(cells[0])):
            unlock = int(re.search(r"\d+", text(cells[0]))[0])
            continue
        slot += 1
        db.execute("INSERT INTO weapon_skills VALUES (?,?,?,?,?,?)", (identifier, slot, unlock, text(cells[1]), icon(cells[0]), text(cells[2])))
        unlock = 0
    if slot != (2 if maximum == 3 else 3):
        raise ValueError(f"Unexpected skill layout: {identifier}")
    obtain = labelled(page, "Obtain")
    if obtain:
        db.execute("INSERT INTO sources VALUES ('weapon',?,?)", (identifier, obtain))


def summon(db, identifier, page, declaration):
    name, element, maximum, series = declaration
    stats = stat_rows(page, maximum)
    main = next((t for t in page.select("table") if (r := rows(t)) and r[0] and text(r[0][0]).startswith(("Aura -", "Main Aura"))), None)
    role, auras = "main", {}
    for cells in rows(main):
        if len(cells) == 1 and text(cells[0]).startswith("Sub Aura"):
            role = "sub"
        elif len(cells) == 2 and (m := re.match(r"(\d+)★", text(cells[0]))):
            key = (int(m[1]), role)
            if key in auras:
                raise ValueError(f"Multiple summon observations for {identifier}, {key}")
            auras[key] = text(cells[1])
    if (maximum, "main") not in auras:
        raise ValueError(f"Missing summon main cap-stage aura: {identifier}")
    if identifier in UPDATED:
        db.execute("UPDATE summons SET max_uncap=?,atk_max=?,hp_max=?,aura=?,sub_aura=? WHERE id=? AND max_uncap=4",
                   (maximum, *stats[maximum], auras[maximum, "main"], auras.get((maximum, "sub")), identifier))
        db.execute("DELETE FROM equipment_stats WHERE kind='summon' AND id=?", (identifier,))
        db.execute("DELETE FROM summon_auras WHERE id=?", (identifier,))
        db.execute("DELETE FROM effects WHERE source_kind IN ('summon_aura','summon_aura_uncap') AND source_id LIKE ?", (identifier + ":%",))
    else:
        db.execute("INSERT INTO summons VALUES (?,?,?,?,?,?,?,?,?,?,?)", (identifier, name, series, "SSR", element, maximum, *stats[maximum], auras[maximum, "main"], auras.get((maximum, "sub")), None))
    db.executemany("INSERT INTO equipment_stats VALUES ('summon',?,?,?,?)", [(identifier, stage, *v) for stage, v in stats.items()])
    db.executemany("INSERT INTO summon_auras VALUES (?,?,?,?)", [(identifier, stage, role, v) for (stage, role), v in auras.items()])
    obtain = labelled(page, "Obtain")
    if obtain:
        db.execute("INSERT INTO sources VALUES ('summon',?,?) ON CONFLICT(kind,id) DO UPDATE SET obtain=excluded.obtain", (identifier, obtain))
    call = table_for(page, "Call -")
    return [[text(c) for c in row] for row in rows(call)]


def actor(db, identifier, page, declaration, source):
    name, element, maximum = declaration
    updated = identifier in UPDATED
    if updated:
        for table in ("character_skills", "character_ability_variants", "character_ability_lists", "character_form_effects", "character_roles", "character_strategy"):
            db.execute(f"DELETE FROM {table} WHERE character_id=?", (identifier,))
        db.execute("DELETE FROM character_abilities WHERE owner_kind='character' AND owner=?", (identifier,))
        db.execute("DELETE FROM effects WHERE source_kind IN ('character_skill','ougi','support_skill') AND source_id LIKE ?", (identifier + ":%",))
        if labelled(page, "5★ Date") != "2026-12-21":
            raise ValueError("Missing Feena 5-star release evidence")
        db.execute("UPDATE characters SET max_uncap=5, atk_max=NULL,hp_max=NULL WHERE id=? AND max_uncap=4", (identifier,))
    else:
        atk, hp = (int(re.match(r"[\d,]+", labelled(page, label))[0].replace(",", "")) for label in ("MAX ATK", "MAX HP"))
        title = re.search(r"\[([^\[\]]+)\]", text(page.select("table")[1]))
        db.execute("INSERT INTO characters(id,name,title,rarity,element,style,race,specialty,max_uncap,atk_max,hp_max,release_date) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
                   (identifier, name, title[1] if title else None, "SSR", element, *(character_labels(page, k) for k in ("Style", "Race", "Specialty")),
                    maximum, atk, hp, labelled(page, "Release Date")))
        db.execute("INSERT INTO sources VALUES ('character',?,?)", (identifier, "Holiday Premium Draw"))
    count = 0
    for heading, kind, track, width in (("Skills", "skill", "skill", 6), ("Support Skills", "support", "innate", 4), ("Charge Attack", "ougi", "charge_attack", 3)):
        ix = 0
        for cells in rows(table_for(page, heading)):
            if len(cells) != width or cells[1].name != "td":
                continue
            ix += 1
            name = text(cells[1]); desc = text(cells[-1]); raw = str(cells[-1]); cooldown = text(cells[2]) if kind == "skill" else None
            dur = text(cells[3]) if kind == "skill" else None
            obtain = text(cells[-2]) if kind != "ougi" else None
            minimum = re.match(r"After (\d)★:\s*(.*)", name)
            if minimum:
                obtain, name = f"After {minimum[1]}★", minimum[2]
            slot = 0 if obtain == "EMP" else ix
            actual_track = "mastery" if obtain == "EMP" else track
            variant = "skill" if kind == "skill" else ""
            pic = icon(cells[0])
            db.execute("INSERT INTO character_skills VALUES (?,?,?,?,?,?,?,?,?,?)", (identifier, kind, slot, variant, name, desc, cooldown, dur, pic, obtain))
            key = f"{identifier}:1:{actual_track}:{slot}::-:{sha((name+'|'+raw).encode())[:10]}"
            values = (key, identifier, 1, actual_track, slot, "", None, str(ix), name, desc, raw, cooldown, dur, pic, obtain,
                        "not_established", "not_established", None, "mastery" if actual_track == "mastery" else "not_established", 0, None,
                        "not_established", None, None, "not_read", 1, "page", f"{source['url']}#{heading.replace(' ', '_')}", source["sha256"])
            db.execute(f"INSERT INTO character_ability_variants VALUES ({','.join('?' for _ in values)})", values)
            count += 1
    if count != (9 if updated else 6):
        raise ValueError(f"Unexpected rendered ability row count for {identifier}: {count}")
    db.execute("INSERT INTO character_ability_lists VALUES (?,1,0,?)", (identifier, json.dumps(["Rendered rows saved. Branch and enhanced effect coverage awaits review."])))


def build(db, sources):
    manifest, call_evidence, stage_art = {}, {}, {}
    for mapping, handler in ((ACTORS, actor), (WEAPONS, weapon), (SUMMONS, summon)):
        for identifier, definition in mapping.items():
            page, manifest[identifier] = source_page(sources, identifier)
            if identifier in UPDATED:
                stage = page.find(id="5★_Art")
                if stage is not None:
                    stage_art[identifier] = sorted({a["href"] for a in stage.select("a[href]") if identifier in a["href"] and "/File:" in a["href"]})
            if handler is actor:
                actor(db, identifier, page, definition, manifest[identifier])
            elif handler is summon:
                call_evidence[identifier] = summon(db, identifier, page, definition)
            else:
                weapon(db, identifier, page, definition)
    facts = json.loads(db.execute("SELECT value FROM meta WHERE key='composition'").fetchone()[0])
    for identifier in ACTORS:
        name, element, maximum = ACTORS[identifier]
        facts["actors"][identifier] = dict(name=name, element=element, uncap=maximum, skills=[])
    db.execute("UPDATE meta SET value=? WHERE key='composition'", (json.dumps(facts, ensure_ascii=False, sort_keys=True),))
    coverage.validate(db)
    return manifest, call_evidence, stage_art


def verify_delta(db, baseline):
    db.execute("ATTACH DATABASE ? AS baseline", (baseline.as_uri() + "?mode=ro&immutable=1",))
    actor_ids = ACTORS.keys()
    all_ids = ACTORS.keys() | WEAPONS.keys() | SUMMONS.keys()
    allowed = {"characters": ("id", actor_ids), "weapons": ("id", WEAPONS.keys()), "summons": ("id", SUMMONS.keys()),
               "weapon_skills": ("weapon_id", WEAPONS.keys()), "equipment_stats": ("id", WEAPONS.keys() | SUMMONS.keys()),
               "sources": ("id", all_ids), "summon_auras": ("id", SUMMONS.keys()), "character_abilities": ("owner", actor_ids),
               "meta": ("key", {"composition"})}
    for name in ("character_skills", "character_ability_variants", "character_ability_lists", "character_form_effects", "character_roles", "character_strategy"):
        allowed[name] = ("character_id", actor_ids)
    changes = {}
    for table, in db.execute("SELECT name FROM main.sqlite_master WHERE type='table' ORDER BY name").fetchall():
        clauses, args = "", []
        if table in allowed:
            key, ids = allowed[table]
            args = sorted(ids)
            clauses = f"WHERE {key} NOT IN ({','.join('?' for _ in args)})"
        if table == "effects":
            args = sorted(UPDATED)
            clauses = "WHERE substr(source_id,1,10) NOT IN (?,?)"
        for left, right in (("main", "baseline"), ("baseline", "main")):
            if db.execute(f"SELECT * FROM {left}.{table} {clauses} EXCEPT SELECT * FROM {right}.{table} {clauses} LIMIT 1", args * 2).fetchone():
                raise ValueError(f"Unexpected change outside approved IDs in {table}")
        counts = [db.execute(f"SELECT count(*) FROM (SELECT * FROM {l}.{table} EXCEPT SELECT * FROM {r}.{table})").fetchone()[0]
                  for l, r in (("main", "baseline"), ("baseline", "main"))]
        if any(counts):
            changes[table] = {"new_or_changed": counts[0], "removed_or_replaced": counts[1]}
    for table, mapping in (("characters", ACTORS), ("weapons", WEAPONS), ("summons", SUMMONS)):
        for identifier in mapping:
            expected = mapping[identifier][2] if table != "weapons" else mapping[identifier][3]
            if db.execute(f"SELECT max_uncap FROM {table} WHERE id=?", (identifier,)).fetchone() != (expected,):
                raise ValueError(f"Candidate maximum differs for {identifier}")
    current = json.loads(db.execute("SELECT value FROM main.meta WHERE key='composition'").fetchone()[0])
    prior = json.loads(db.execute("SELECT value FROM baseline.meta WHERE key='composition'").fetchone()[0])
    for identifier in ACTORS:
        if current["actors"].pop(identifier)["skills"]:
            raise ValueError(f"Unreviewed payload credited for {identifier}")
        prior["actors"].pop(identifier, None)
    if current != prior:
        raise ValueError("Unrelated composition facts changed")
    return changes


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for k in ("base", "sources", "comparison", "out"):
        p.add_argument("--" + k, required=True, type=Path)
    a = p.parse_args()
    baseline = a.base.resolve()
    if a.out.exists() or sha(baseline.read_bytes()) != BASE_SHA:
        p.error("Use the approved baseline bytes and a fresh output directory")
    comparison_bytes = a.comparison.read_bytes()
    comparison = json.loads(comparison_bytes)
    if (comparison["pack_sha256"] != BASE_SHA or set(comparison["verified_missing_weapons"]) != WEAPONS.keys()
            or set(comparison["roster"]["characters"]["source_only"]) != ACTORS.keys() - UPDATED
            or set(comparison["roster"]["summons"]["source_only"]) != SUMMONS.keys() - UPDATED
            or {r["id"] for r in comparison["progression"].values()} != UPDATED):
        p.error("Saved P18 comparison scope differs from the approved delta")
    a.out.mkdir(parents=True)
    tmp = a.out / "candidate.partial.sqlite"
    with sqlite3.connect(baseline.as_uri() + "?mode=ro&immutable=1", uri=True) as original, sqlite3.connect(tmp.resolve().as_uri(), uri=True) as candidate:
        original.backup(candidate)
        sources, calls, stage_art = build(candidate, a.sources)
        changes = verify_delta(candidate, baseline)
    candidate.close()
    original.close()
    tmp.rename(a.out / "candidate.sqlite")
    coverage.write_json(a.out / "manifest.json", {"baseline_commit": BASE_COMMIT, "baseline_sha256": BASE_SHA,
        "candidate_sha256": sha((a.out / "candidate.sqlite").read_bytes()), "sources": sources,
        "p18_comparison_sha256": sha(comparison_bytes), "p18_snapshot_manifests": comparison["source_manifests"], "table_delta": changes,
        "added": sorted((ACTORS.keys() | WEAPONS.keys() | SUMMONS.keys()) - UPDATED), "updated": sorted(UPDATED),
        "summon_call_evidence": calls, "source_stage_art": stage_art, "unresolved": UNRESOLVED,
        "verification": ["source digests, exact IDs, expected stage rows, SQLite quick_check, foreign_key_check, out-of-scope row equality, unaffected composition facts equality"],
        "reproduction": "Run pipeline.tools.build_p18_refresh with the pinned approved database, saved sources and a fresh output directory.",
        "rollback": "Select the existing approved database again. The builder only writes its fresh candidate directory."})


if __name__ == "__main__":
    main()
