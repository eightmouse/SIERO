import unittest

from pipeline.siero_pipeline.effects import _aura_effects, icon_group
from pipeline.siero_pipeline.skills import SkillIndex, parse_template, value_at

MIGHT = """
{| class="wikitable wsmod"
|-
! colspan="7" class="wsmod-title" | {{icon|omega aura}} Omega
|-
! class="wsmod-icon" | Icons
! class="wsmod-tier" colspan="2" | Skill Level
! 1 !! 10 !! 15 !! 20
|-
! class="wsmod-icon" | {{WeaponSkillIconLink|icon=ws_skill_atk_m_*_3.png|size=50|category=Might}}
! class="wsmod-tier" | Big
! class="wsmod-stat" rowspan="1" | {{Label|Omega Might}}
| 6.0% || 15.0% || 18.0% || 20.0%
|}
"""

DUAL_EDGE = """
{| class="wikitable wsmod"
|-
! colspan="7" class="wsmod-title" | {{icon|normal aura}} Normal
|-
! class="wsmod-icon" | Icons
! class="wsmod-tier" colspan="2" | Skill Level
! 1 !! 10 !! 15 !! 20
|-
! class="wsmod-icon" | {{WeaponSkillIconLink|icon=ws_skill_da_*_2.png|size=50|category=Dual-Edge}}
! class="wsmod-tier" | Medium
! class="wsmod-stat" rowspan="1" | {{Label|DA Rate}}
| {{verify|0.8%}}
| 3.5%
| 5.0%
| 6.0%
|}
"""


class SkillTableTests(unittest.TestCase):
    def test_icon_patterns_match_any_element(self):
        index = SkillIndex(parse_template("Might", MIGHT))
        row = index.match("Ws_skill_atk_m_1_3.png")
        self.assertIsNotNone(row)
        self.assertEqual(row.labels, ["Omega Might"])
        self.assertEqual(row.values, [6.0, 15.0, 18.0, 20.0])
        self.assertIsNone(index.match("ws_skill_atk_m_1_2.png"))

    def test_values_on_separate_lines_and_verify_markers(self):
        row = parse_template("Dual-Edge", DUAL_EDGE)[0]
        self.assertEqual(row.values, [0.8, 3.5, 5.0, 6.0])

    def test_interpolates_between_known_levels(self):
        row = parse_template("Might", MIGHT)[0]
        self.assertAlmostEqual(value_at(row, 12), 16.2)
        self.assertEqual(value_at(row, 20), 20.0)

    def test_icon_encodes_the_group(self):
        self.assertEqual(icon_group("ws_skill_atk_m_1_3.png"), "omega")
        self.assertEqual(icon_group("ws_skill_atk_a_1_3.png"), "ex")
        self.assertEqual(icon_group("ws_skill_atk_1_3.png"), "normal")


class AuraTests(unittest.TestCase):
    def test_omega_and_optimus_boosts(self):
        self.assertEqual(_aura_effects("140% boost to Ironflame's weapon skills."), [("aura_boost", "omega", 140.0, None)])
        self.assertEqual(_aura_effects("150% boost to Fire's, Hellfire's, and Inferno's weapon skills."), [("aura_boost", "normal", 150.0, None)])

    def test_elemental_and_normal_atk(self):
        self.assertEqual(_aura_effects("160% boost to Fire Elemental ATK."), [("atk", "elemental", 160.0, "element:fire")])
        self.assertEqual(_aura_effects("140% boost to Fire ATK."), [("atk", "normal", 140.0, "element:fire")])

    def test_several_sentences(self):
        got = _aura_effects("50% boost to all Elemental ATK. 30% boost to Charge Attack damage.")
        self.assertIn(("atk", "elemental", 50.0, None), got)
        self.assertIn(("ougi_damage", "other", 30.0, None), got)


if __name__ == "__main__":
    unittest.main()


class CountSkillTest(unittest.TestCase):
    def test_vivification_and_wrath(self):
        from pipeline.siero_pipeline.effects import sentence_effects
        viv = sentence_effects("Iron's Vivification", "Boost to ATK and DMG cap based on how many weapons with Ironflame's weapon skills are equipped")
        self.assertIn(("atk_per_type", "ex", {"value": 2.0, "cap": 20.0, "unit": "%"}, "family:ironflame's"), viv)
        wrath = sentence_effects("Sword's Wrath", "Boost to ATK, max HP, and multiattack rate based on how many sabres are equipped")
        self.assertIn(("atk_per_type", "ex", {"value": 2.0, "cap": 80.0, "unit": "%"}, "weapon_type:sabre"), wrath)
