"""Societte's Foxflame: a foe must already have it for the dispel and the healing; only the charge
attack applies it. The texts are the saved page's."""
import sqlite3
import unittest

from pipeline.siero_pipeline import abilities, character_effects
from pipeline.siero_pipeline.build_pack import SCHEMA
from pipeline.siero_pipeline.composition import compile_facts

CID = "3040241000"
PAGE = """{{Character
|id=3040241000
|a1_name=First Dance: Tamagushi
|a1_cd={{InfoCd|num=1|cooldown=7|level1=55|cooldown1=6}}
|a1_effdesc={{InfoDes|num=0|des=4-hit, 100% Wind damage to a foe.<br />Inflict {{status|Delay|acc=100%}}.<br />(Remove 1 buff from a foe with {{status|Foxflame}}.)}}
|s1_name=Loved Ones' Dance
|s1_desc=Restore 10% of all allies' HP at end of turn when a foe has {{status|Foxflame}}.
|ougi_name=Purification Dance: Jouka
|ougi_desc=Massive Wind damage to a foe.<br />Inflict {{status|Foxflame 3|t=3T|acc=120%}}.
}}"""
SHOWN = ("4-hit, 100% Wind damage to a foe (Damage cap: ~150,000 per hit).\n"
         "Inflict 25px|link=DelayDelayReduce a foe's filled charge diamonds by 1\nBase Accuracy: 100%.\n"
         "(Remove 1 buff from a foe with 25px|link=FoxflameFoxflameSlight chance for attacks to miss.)")


class FakeWiki:
    def cargo(self, table, fields):
        return [{"page": "Societte (Wind)", "id": CID, "rarity": "SSR"}]

    def wikitext(self, pages):
        return {page: PAGE for page in pages if page == "Societte (Wind)"}


def database():
    db = sqlite3.connect(":memory:")
    db.executescript(SCHEMA.read_text(encoding="utf-8"))
    db.execute("INSERT INTO meta VALUES ('built_at', 'now')")
    db.execute("INSERT INTO characters (id,name,element,rarity,max_uncap) VALUES (?,'Societte','wind','SSR',4)", (CID,))
    return db


class SocietteFoxflameTests(unittest.TestCase):
    def test_the_ranking_facts_keep_the_hits_and_no_foxflame(self):
        db = database()
        db.execute("INSERT INTO character_skills (character_id,kind,ix,variant,name,description) "
                   "VALUES (?,'skill',1,'skill','First Dance: Tamagushi',?)", (CID, SHOWN))
        skill, = compile_facts(db, {})["actors"][CID]["skills"]
        self.assertEqual(skill, {"source": CID + ":skill:1", "name": "First Dance: Tamagushi", "hits": 4})

    def test_only_the_charge_attack_applies_it_and_the_dispel_stays(self):
        db = database()
        character_effects.write(db, FakeWiki())
        db.execute("INSERT INTO character_skills (character_id,kind,ix,variant,name,description) "
                   "VALUES (?,'skill',1,'skill','First Dance: Tamagushi',?)", (CID, SHOWN))
        rows = db.execute("SELECT source_id, lower(note) FROM effects WHERE condition='target:foe'").fetchall()
        self.assertEqual([source for source, note in rows if "foxflame" in note], [CID + ":ougi:1"])
        self.assertIn((CID + ":skill:1", "delay"), rows)
        abilities.build(db)
        self.assertIn(("dispel", "foe"), db.execute(
            "SELECT ability, scope FROM character_abilities WHERE owner=?", (CID,)).fetchall())


if __name__ == "__main__":
    unittest.main()
