import sqlite3
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from pipeline.siero_pipeline.abilities import _scope
from pipeline.siero_pipeline.build_pack import SCHEMA
from pipeline.siero_pipeline.composition import compile_facts, encounter, facts
from pipeline.siero_pipeline.effects import _aura_effects
from pipeline.siero_pipeline.references import parse_grid_page
from pipeline.siero_pipeline.wiki import Wiki
from pipeline.tests.test_references import PAGE


def skill(text):
    return facts(text, "skill", "water")


class CompositionTest(unittest.TestCase):
    def test_timing_and_dispel_selectors(self):
        for condition in ("From 2nd cast onward", "From 10th turn onward"):
            text = f"All Fire allies gain Charge Bar +30%.\n({condition}: All allies also gain C.A. DMG Up.)"
            self.assertEqual(facts(text, "skill", "fire"), {"bar": 30})
        self.assertEqual(skill("Removes 1 buff from a foe."), {"dispel": True})
        self.assertNotIn("dispel", skill("Remove 1 buff from an ally."))
        self.assertNotIn("dispel", skill("All allies gain Dispel Cancel."))

    def test_windows_keep_distinct_units_and_decline_ambiguity(self):
        for condition, focus in (
            ("taking skill DMG 7 or more times", "skill_damage"),
            ("allies use charge attacks 2 times or DMG skills 5 times", "charge_or_skill"),
            ("being inflicted with debuffs 4 times", "debuff"),
            ("taking 11 hits of normal attack DMG or 18 hits of skill DMG", "normal_or_skill"),
            ("taking 2 or more buff-removing effects", "dispel"),
        ):
            clause = f"After {condition} within 1 turn"
            result = encounter([clause + ":"])
            self.assertEqual(result["window"]["focus"], focus)
            self.assertEqual(result["window"]["clause"], clause)
            self.assertEqual(result["window"].get("target"), {"skill_damage": 7, "debuff": 4, "dispel": 2}.get(focus))
            self.assertNotIn("hits", result)
            self.assertNotIn("debuffs", result)
        unknown = "After taking 5 hits of 1,000,000 DMG within 1 turn:"
        self.assertIn("unverified_window", encounter([unknown]))
        self.assertNotIn("window", encounter([clause + ":", unknown]))
        self.assertTrue(encounter(["Normal attacks hit 3 random allies."])["party_pressure"])
        self.assertFalse(encounter(["Normal attacks hit 1 random ally."])["party_pressure"])
        self.assertIn("buff loss", encounter(["Chance to remove 2 buffs."])["unmodelled"])

    def test_new_actor_and_encounter_need_no_id_rules(self):
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        db.executescript(SCHEMA.read_text(encoding="utf-8"))
        db.executescript("""
            INSERT INTO meta VALUES ('built_at', 'test');
            INSERT INTO raids(id,name,category,sort_order,element) VALUES ('new','Trial','test',1,'light');
            INSERT INTO characters(id,name,rarity,element) VALUES ('x','New','SSR','dark');
            INSERT INTO character_skills(character_id,kind,ix,variant,name,description,cooldown) VALUES
                ('x','skill',1,'','Delayed','Gain Instant Charge.', '10-turn cooldown at start of battle.'),
                ('x','skill',1,'alt','Alternate','Gain Instant Charge.',NULL),
                ('x','skill',2,'','Removal','Remove 1 buff from a foe.',NULL);
        """)
        raw = {"new": ["After taking 2 or more buff-removing effects within 1 turn:",
                       "50% boost to Mistfall's weapon skills."]}
        data = compile_facts(db, raw)
        self.assertEqual(data["raids"]["new"]["window"]["focus"], "dispel")
        self.assertEqual(data["actors"]["x"]["delayed"], 1)
        self.assertEqual(data["actors"]["x"]["skills"],
                         [{"source": "x:skill:2", "name": "Removal", "dispel": True}])

    def test_selectors(self):
        self.assertEqual(skill("All allies gain Damage Cut70% Fire CutFire DMG is cut 70%."), {"cuts": ["fire"]})
        self.assertEqual(skill("All allies gain Damage Cut60% DMG Cut."), {"protect": True})
        self.assertEqual(_scope("target:ally"), "ally")
        self.assertEqual(_scope("target:team"), "team")
        self.assertEqual(_aura_effects("50% boost to Fire and Dark elemental ATK."),
                         [("atk", "elemental", 50, "element:fire|dark")])
        self.assertEqual(skill("All Fire allies gain Charge Bar +40%."), {})
        self.assertEqual(skill("Grant a Water ally Charge Bar +30%."), {})
        self.assertEqual(skill("All Water allies gain Charge Bar +30% and C.A. DMG Up."),
                         {"bar": 30, "ca_up": True})

    def test_no_conditional_cast_or_repeated_variant(self):
        self.assertEqual(skill("8-hit Water damage to a foe.\nAt level 95: 9-hit Water damage to a foe."),
                         {"hits": 8})
        for clause in ("Requires 4 stacks.", "(Can only be used when Hype is 4.)",
                       "Skill changes to Second Form.", "Consumes 10% charge bar."):
            self.assertEqual(skill("All allies gain Charge Bar +100%.\n" + clause), {})
        self.assertEqual(skill("When hit: All allies gain Shield."), {})
        self.assertEqual(skill("All allies gain Shield.\n(When hit: All allies gain Charge Bar +10%.)"),
                         {"protect": True})
        self.assertEqual(facts("Gain Instant Charge.", "ougi", "water"), {})

    def test_attack_scope(self):
        self.assertEqual(skill("Gain Guaranteed TA and Bonus Water DMG."),
                         {"triple_skill": True, "personal_echo": True})
        self.assertEqual(skill("All allies gain Bonus Damage20% Bonus Water DMG and TA Up."),
                         {"echo": True, "multi": True})
        self.assertEqual(skill("Gain Instant Charge and C.A. DMG Up."), {"instant": True, "ca_self": True})
        self.assertEqual(skill("All allies gain Bonus Damage20% Bonus Fire DMG."), {})
        self.assertEqual(skill("Restore 30% of all allies' HP."), {"heal": True})
        self.assertEqual(skill("Restore 30% of caster's HP."), {})
        self.assertEqual(skill("Inflict ATK Down, ATK Down, and DEF Down."),
                         {"debuffs": ["atk down", "def down"]})
        self.assertEqual(skill("Inflict a random ATK Down or DEF Down."), {})

    def test_passive_conditions(self):
        passive = lambda s: facts(s, "support", "water")
        self.assertEqual(passive("Guaranteed triple attacks, normal attacks deal 3-hit damage."),
                         {"triple": True, "split": 3, "triple_echo": False})
        self.assertTrue(passive("Guaranteed triple attacks. Bonus Water DMG effect to Water allies' triple attacks.")["triple_echo"])
        self.assertEqual(passive("When buffed: Guaranteed triple attacks."), {})
        self.assertEqual(passive("10% boost to Oceansoul's weapon skills. (Even when a sub ally.)"),
                         {"family_passive": 10, "families": ["oceansoul's"]})
        self.assertEqual(passive("20% boost to Fire's, Hellfire's, Inferno's, and Ironflame's weapon skills. "
                                 "(Takes effect even when Michael is a sub ally.)"),
                         {"family_passive": 20, "families": ["fire's", "hellfire's", "inferno's", "ironflame's"]})
        self.assertEqual(passive("20% boost to Light's, Thunder's, Zion's, and Knightcode's skill effects. "
                                 "(Takes effect even when Sandalphon is a sub ally.)")["families"],
                         ["light's", "thunder's", "zion's", "knightcode's"])
        self.assertEqual(passive("10% boost to Oceansoul's weapon skills."), {})
        self.assertEqual(passive("5% boost to all allies' charge bars at battle start. Even when a sub ally."),
                         {"starting_bar": 5})

    def test_encounter_extraction_is_parameterized(self):
        data = encounter(["{{Cancel}} Hit the foe 12 times", "{{Cancel}} Land 3 debuffs",
                          "{{Cancel}} Deal 1,000 C.A. DMG", "Normal attacks hit all allies.",
                          "Reduce skill damage taken by 7% per lvl", "40% boost to Stormwyrm's weapon skills."])
        self.assertEqual([data[k] for k in ("hits", "debuffs", "ca_damage", "skill_reduction", "family", "boost")],
                         [12, 3, 1000, 7, "stormwyrm's", 40])
        self.assertTrue(data["party_pressure"])
        self.assertNotIn("hits", encounter(["Hit the foe 12 times"]))
        self.assertNotIn("hits", encounter(["{{Cancel}} Hit the foe 12 times", "{{Cancel}} Hit the foe 9 times"]))
        self.assertFalse(encounter([])["party_pressure"])
        self.assertNotEqual(encounter([])["digest"], data["digest"])

    def test_facts_without_reference_tables(self):
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        db.executescript(SCHEMA.read_text(encoding="utf-8"))
        db.execute("INSERT INTO meta VALUES ('built_at', 'fixture')")
        for table in ("reference_teams", "raid_requirements", "character_swaps", "character_roles", "character_strategy"):
            db.execute("DROP TABLE " + table)
        self.assertEqual(compile_facts(db, {})["built_at"], "fixture")

    def test_unresolved_slots_do_not_shift(self):
        page = PAGE.replace("char2=Yuel (Grand)", "char2=Any ally|wp2=Dagger|s2=Phoenix")
        team = parse_grid_page(page)[0]
        self.assertEqual(team["characters"], ["Zeta (Grand)", "Any ally", "Tien"])
        self.assertEqual([w["name"] for w in team["weapons"]], ["Open", "Open", "Dagger"])
        self.assertEqual(team["subs"], ["Open", "Phoenix"])

    def test_offline_snapshot_fails_closed(self):
        with tempfile.TemporaryDirectory() as root, patch("urllib.request.urlopen") as network:
            with self.assertRaises(FileNotFoundError):
                Wiki(Path(root), offline=True).query(titles="missing")
            network.assert_not_called()
