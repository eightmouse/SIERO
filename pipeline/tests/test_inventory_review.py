import json
import sqlite3
import unittest
from pathlib import Path

from pipeline.siero_pipeline.inventory_review import embed


class InventoryReview(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        schema = Path(__file__).resolve().parents[2] / "crates/siero-core/schema/game.sql"
        self.db.executescript(schema.read_text(encoding="utf-8"))
        self.db.executescript("""
            INSERT INTO summons(id,name,rarity,element,max_uncap,atk_max,hp_max)
                VALUES ('s','S','SSR','fire',4,2500,700);
            INSERT INTO equipment_stats VALUES ('summon','s',4,2500,700);
            INSERT INTO characters(id,name,rarity,element,max_uncap) VALUES ('a','A','SSR','fire',4);
            INSERT INTO character_skills(character_id,kind,ix,variant,name) VALUES ('a','skill',1,'','One');
        """)
        self.facts = {"built_at": "fixture", "actors": {"a": {"skills": [{"source": "a:skill:1", "name": "One"}]}}}
        self.level = dict(id="s", uncap=4, level=150, atk=2500, hp=700, source="fixture")
        self.skill = dict(id="a", slot=1, name="One", reason="manual", source="fixture")
        self.review = dict(version=1, levels=[self.level], excluded=[self.skill])

    def test_binds_both_lists_to_the_pack_without_editing_facts(self):
        embed(self.db, self.facts, self.review)
        raw, = self.db.execute("SELECT value FROM meta WHERE key='inventory_review_v1'").fetchone()
        self.assertEqual(json.loads(raw), {"built_at": "fixture", "levels": [["s", 4, 150, 2500, 700]],
                                           "excluded": [["a:skill:1", "One"]]})
        self.assertEqual(len(self.facts["actors"]["a"]["skills"]), 1)

    def test_bad_or_duplicate_evidence_cannot_partly_apply(self):
        for change in [dict(level=149), dict(uncap=6, level=250), dict(hp=701), dict(atk=None), dict(source="")]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                embed(self.db, self.facts, dict(self.review, levels=[self.level | change]))
        for change in [dict(levels=[self.level]*2), dict(excluded=[self.skill]*2),
                       dict(excluded=[self.skill | {"name": "Different"}]), dict(version=2),
                       dict(excluded=[self.skill | {"icon": "changed.png"}])]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                embed(self.db, self.facts, self.review | change)
        self.assertIsNone(self.db.execute("SELECT value FROM meta WHERE key='inventory_review_v1'").fetchone())

    def test_variant_is_ambiguous_even_when_the_names_match(self):
        self.db.execute("INSERT INTO character_skills(character_id,kind,ix,variant,name) VALUES ('a','skill',1,'x','One')")
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            embed(self.db, self.facts, self.review)
