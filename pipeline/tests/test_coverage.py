import hashlib
import json
import sqlite3
import tempfile
import unittest
from pathlib import Path

from pipeline.siero_pipeline import coverage, content, public_inventory
from pipeline.siero_pipeline.build_util import insert_record
from pipeline.siero_pipeline.build_pack import SCHEMA
from pipeline.siero_pipeline.wiki import Wiki


class CoverageTests(unittest.TestCase):
    def test_conflict_is_retained_and_reported(self):
        db = sqlite3.connect(":memory:", factory=coverage.AuditedConnection)
        db.execute("CREATE TABLE items (id TEXT PRIMARY KEY, name TEXT)")
        insert_record(db, "items", ("1", "first"))
        insert_record(db, "items", ("1", "first"))
        insert_record(db, "items", ("1", "second"))
        self.assertEqual(db.execute("SELECT name FROM items").fetchone()[0], "first")
        self.assertEqual(len(db.conflicts), 1)
        self.assertEqual(db.conflicts[0]["candidate"], ["1", "second"])
        insert_record(db, "items", ("1", "third"), replace=True)
        self.assertEqual(db.execute("SELECT name FROM items").fetchone()[0], "third")
        self.assertEqual(db.conflicts[-1]["resolution"], "last")

    def test_legacy_cache_provenance_does_not_invent_date_or_revision(self):
        with tempfile.TemporaryDirectory() as root:
            wiki = Wiki(Path(root))
            params = {"action": "query", "format": "json", "titles": "Example"}
            key = hashlib.sha256(b"action=query&format=json&titles=Example").hexdigest()[:24]
            data = {"query": {"pages": {"1": {"title": "Example", "pageid": 1}}}}
            file = Path(root) / f"{key}.json"
            file.write_text(json.dumps(data), encoding="utf-8")
            self.assertEqual(wiki.query(titles="Example"), data)
            manifest = wiki.manifest[key]
            self.assertIsNone(manifest["retrieved_at"])
            self.assertIsNone(manifest["pages"][0]["revision_id"])
            self.assertEqual(manifest["sha256"], hashlib.sha256(file.read_bytes()).hexdigest())

    def test_recovering_pages_preserves_conflicting_snapshot_evidence(self):
        with tempfile.TemporaryDirectory() as root:
            cache = Path(root)
            for name, body in (("one", "unique"), ("two", "different")):
                data = {"query": {"pages": {"1": {"pageid": 1, "title": "Conflict", "revisions": [{"slots": {"main": {"*": body}}}]} ,
                                            "2": {"pageid": 2, "title": "Stable", "revisions": [{"slots": {"main": {"*": "same"}}}]}}}}
                (cache / f"{name}.json").write_text(json.dumps(data), encoding="utf-8")
            wiki = Wiki(cache)
            bodies, ambiguous = wiki.cached_wikitext(["Conflict", "Stable", "Missing"])
            self.assertEqual(bodies, {"Stable": "same"})
            self.assertEqual(ambiguous, ["Conflict"])
            self.assertEqual(wiki.manifest["one"]["recovered_pages"], ["Stable"])

    def test_additional_raid_catalog_recovers_only_matching_difficulty(self):
        class FakeWiki:
            offline = True
            encounter_inventory = []

            def wikitext(self, titles):
                return {"Raids": "==Standard Raids==\n===Omega Raids===\n[[File:X.jpg|link=Example (Raid)#Extreme]]\n"
                        "==Impossible Raids==\n===Story Raids===\n[[File:Y.jpg|link=Missing Raid]]\n===Omega Raids==="}

            def cached_wikitext(self, titles):
                pages = {"Example (Raid)": "{{Raids:Example Extreme}}\n{{Raids:Example Impossible}}",
                         "Raids:Example Extreme": "|name=Example\n{{BattleEnemy\n|name=Example\n|hp=10000\n|element=Fire\n}}"}
                return {title: pages[title] for title in titles if title in pages}, []

        db = sqlite3.connect(":memory:")
        db.executescript(SCHEMA.read_text(encoding="utf-8"))
        wiki = FakeWiki()
        self.assertEqual(content.additional_raids(db, wiki, {}), 1)
        self.assertEqual(db.execute("SELECT id,hp FROM raids").fetchall(), [("example-extreme", 10000)])
        self.assertEqual({row["status"] for row in wiki.encounter_inventory}, {"normalized", "missing_page"})

    def test_public_inventory_distinguishes_id_and_name_matches(self):
        db = sqlite3.connect(":memory:")
        db.execute("CREATE TABLE weapons (id TEXT, name TEXT, rarity TEXT, element TEXT)")
        db.executemany("INSERT INTO weapons VALUES (?,?,?,?)", [("1040000000", "Named", "SSR", "fire"), ("1040000001", "Option", "SSR", "fire")])
        rows = ('<tr data-type="w" data-filter-rarity="ssr"><td><a href="/Named" title="Named"><picture>Weapon_m_1040000000.jpg</picture></a></td></tr>'
                '<tr data-type="w" data-filter-rarity="ssr"><td><a href="/Option" title="Option (Fire)"><picture>other.jpg</picture></a></td></tr>')
        result = public_inventory.compare_weapons(db, {"Weapon_Lists/Fire": rows})["Fire"]
        self.assertEqual(result["image_id_matches"], 1)
        self.assertEqual(result["name_matches"][0]["candidate_id"], "1040000001")
        self.assertEqual(result["local_without_match"], {})



if __name__ == "__main__":
    unittest.main()
