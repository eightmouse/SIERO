"""Reconcile a development pack with the wiki's public rendered catalog indexes.

This supplements the Cargo snapshot pipeline. Public indexes can omit content
or resolve a row differently; preserve evidence and report disagreements instead
of changing stable game IDs or inventing unretrieved catalog fields.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import html
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import sqlite3
import urllib.parse

from .coverage import write_json
from .source_access import PermittedSource


BASE = "https://gbf.wiki/"
ELEMENTS = ("Fire", "Water", "Earth", "Wind", "Light", "Dark")
PAGES = ("Collection_Tracker", "Class_List", "Raids", *(f"Weapon_Lists/{element}" for element in ELEMENTS))


class Collection(HTMLParser):
    def __init__(self):
        super().__init__()
        self.rows = {"c": {}, "s": {}}

    def handle_starttag(self, tag, attrs):
        row = dict(attrs)
        kind, identifier = row.get("data-type"), row.get("data-id")
        if kind in self.rows and identifier:
            self.rows[kind][identifier] = {"name": row.get("data-name"), "rarity": row.get("data-rarity"),
                                           "element": row.get("data-element")}


def reconcile(local: dict, source: dict) -> dict:
    return {"source_count": len(source), "local_count": len(local), "matched": len(local.keys() & source.keys()),
            "source_only": {key: source[key] for key in sorted(source.keys() - local.keys())},
            "local_only": {key: local[key] for key in sorted(local.keys() - source.keys())}}


def weapon_rows(page: str) -> list[dict]:
    rows = []
    for attrs, row in re.findall(r'<tr\b((?=[^>]*\bdata-type="w")[^>]*)>(.*?)</tr>', page, re.S):
        rarity = re.search(r'data-filter-rarity="([^"]+)"', attrs)
        picture = re.search(r'<a href="([^"]+)" title="([^"]+)"><picture>(.*?)</picture>', row, re.S)
        if picture is None:
            rows.append({"reason": "missing weapon image link", "rarity": rarity[1] if rarity else None})
            continue
        link, name, image = picture.groups()
        identifier = re.search(r"Weapon_[mb]_(\d{10})(?:[_\.]|$)", image, re.I)
        rows.append({"name": html.unescape(name), "page": html.unescape(link), "image_id": identifier[1] if identifier else None,
                     "rarity": rarity[1].upper() if rarity else None})
    return rows


def weapon_name(name: str) -> str:
    return re.sub(r"\s*\((?:fire|water|earth|wind|light|dark|ssr|sr|r|n|weapon)\)$", "", name.casefold())


def compare_weapons(db, bodies: dict) -> dict:
    results = {}
    for element in ELEMENTS:
        page = f"Weapon_Lists/{element}"
        if page not in bodies:
            continue
        local = {identifier: {"name": name, "rarity": rarity} for identifier, name, rarity in db.execute(
            "SELECT id,name,rarity FROM weapons WHERE element=?", (element.lower(),))}
        source = weapon_rows(bodies[page])
        if not source:
            raise ValueError(f"No weapon rows extracted from {page}; review the source markup")
        matched, name_matches, unresolved, name_disagreements = set(), [], [], []
        for row in source:
            name, rarity, identifier = row.get("name"), row.get("rarity"), row.get("image_id")
            if not name:
                unresolved.append(row)
                continue
            candidates = [i for i, record in local.items() if weapon_name(record["name"]) == weapon_name(name) and record["rarity"] == rarity]
            if identifier in local and local[identifier]["rarity"] == rarity:
                matched.add(identifier)
                if identifier not in candidates:
                    name_disagreements.append(dict(row, local_name=local[identifier]["name"]))
            elif len(candidates) == 1:
                name_matches.append(dict(row, candidate_id=candidates[0]))
            else:
                unresolved.append(dict(row, candidate_ids=candidates))
        possible = {row["candidate_id"] for row in name_matches}
        results[element] = {"source_rows": len(source), "local_count": len(local), "image_id_matches": len(matched),
                            "name_matches": name_matches, "name_disagreements": name_disagreements, "unresolved_source_rows": unresolved,
                            "local_without_match": {i: local[i] for i in sorted(local.keys() - matched - possible)}}
    return results


def class_rows(page: str) -> dict:
    matches = re.findall(r'<a href="/[^"]+" title="([^"]+)"><picture><source srcset="https://gbf\.wiki/images/thumb/[^\"]*?/Icon_job_(\d+)\.png/', page)
    return {identifier: {"name": html.unescape(name)} for name, identifier in matches}


def canonical_link(link: str) -> str:
    return urllib.parse.unquote(html.unescape(link)).lstrip("/").replace("_", " ").casefold()


def raid_rows(page: str, selected_links: list[dict]) -> dict:
    section = page[page.index('mw-parser-output'):page.index('class="printfooter"')]
    pictures = re.findall(r'<a href="(/[^"<>]+)" title="[^"<>]+"><picture>(.*?)</picture>', section, re.S)
    selected = {canonical_link(row["link"]): row["id"] for row in selected_links if row["status"] == "normalized"}
    image_links = {canonical_link(link): link for link, _ in pictures}
    # Older raid thumbnails use twitter art. Keep additional candidates for
    # follow-up source acquisition; these links have no locally compiled facts.
    additional = {canonical_link(link): link for link, picture in pictures
                  if re.search(r"(?:twitter|battleraid)", picture, re.I) and canonical_link(link) not in selected}
    return {"selected_local_links": len(selected), "selected_matched": len(selected.keys() & image_links.keys()),
            "selected_missing_from_page": sorted(selected.keys() - image_links.keys()),
            "additional_raid_candidates": sorted(additional.values())}


def snapshot(path: Path, page: str) -> tuple[str, dict]:
    file = path / (page.replace("/", "_") + ".html")
    data = file.read_bytes()
    body = data.decode("utf-8")
    revision = re.search(r'"wgRevisionId":(\d+)', body)
    return body, {"url": BASE + page, "file": file.name, "sha256": hashlib.sha256(data).hexdigest(),
                  "saved_at": dt.datetime.fromtimestamp(file.stat().st_mtime, dt.timezone.utc).isoformat(),
                  "page_revision_id": revision[1] if revision else None}


def report(db, directory: Path, selected_links: list[dict]) -> dict:
    source = {}
    bodies = {}
    unavailable = []
    for page in PAGES:
        try:
            bodies[page], source[page] = snapshot(directory, page)
        except FileNotFoundError:
            unavailable.append(page)
    results = {"source_manifest": source, "unavailable_pages": unavailable, "catalogs": {}}
    catalogs = results["catalogs"]
    if "Collection_Tracker" in bodies:
        tracker = Collection()
        tracker.feed(bodies["Collection_Tracker"])
        for kind, table in (("c", "characters"), ("s", "summons")):
            if not tracker.rows[kind]:
                raise ValueError(f"No {table} extracted from Collection Tracker; review the source markup")
            local = {identifier: {"name": name, "rarity": rarity} for identifier, name, rarity in db.execute(f"SELECT id,name,rarity FROM {table}")}
            catalogs[table] = reconcile(local, tracker.rows[kind])
    if "Class_List" in bodies:
        # The public list identifies class families by their six-digit job icon
        # identifier. The pack additionally retains the weapon-type suffix.
        local = {identifier.split("_")[0]: {"id": identifier, "name": name} for identifier, name in db.execute("SELECT id,name FROM classes")}
        classes = class_rows(bodies["Class_List"])
        if not classes:
            raise ValueError("No classes extracted from Class List; review the source markup")
        catalogs["classes"] = reconcile(local, classes)
    catalogs["weapons"] = compare_weapons(db, bodies)
    if "Raids" in bodies:
        catalogs["raids"] = raid_rows(bodies["Raids"], selected_links)
    return results


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--snapshots", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--fetch", action="store_true", help="fetch missing public HTML index snapshots subject to robots policy")
    args = parser.parse_args()
    if args.fetch:
        args.snapshots.mkdir(parents=True, exist_ok=True)
        access = PermittedSource()
        for page in PAGES:
            path = args.snapshots / (page.replace("/", "_") + ".html")
            if not path.exists():
                temporary = path.with_suffix(".tmp")
                temporary.write_bytes(access.fetch(BASE + page))
                temporary.replace(path)
    build_report = json.loads(args.pack.with_suffix(".coverage.json").read_text(encoding="utf-8"))
    with sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        data = report(db, args.snapshots, build_report["catalogs"]["raids"]["source_links"])
    args.out.parent.mkdir(parents=True, exist_ok=True)
    write_json(args.out, data)


if __name__ == "__main__":
    main()
