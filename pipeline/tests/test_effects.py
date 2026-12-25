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


class NameAndIconLimitsTest(unittest.TestCase):
    MIGHT_ROW = """
{| class="wikitable wsmod"
|-
! class="wsmod-title" | Normal
|-
! 1 !! 10
|-
! class="wsmod-icon" | {{WeaponSkillIconLink|icon=ws_skill_weapon_atk_*.png}}
! class="wsmod-tier" | Big
! class="wsmod-stat" | {{Label|EX Might}}
| 6.0% || 15.0%
|}
"""

    def read(self, icon, name, text):
        from pipeline.siero_pipeline.effects import _read_skill
        got = _read_skill(SkillIndex(parse_template("Dominion", self.MIGHT_ROW)), icon, name, text)
        return [(stat, cond) for stat, _, _, cond in got[0]] if got else []

    def test_a_weapon_type_digit_is_no_element(self):
        self.assertEqual(self.read("ws_skill_weapon_atk_1.png", "Gladius Dominion", "Boost to sabre-specialty allies' ATK"),
                         [("atk", "specialty:sabre")])
        self.assertEqual(self.read("ws_skill_weapon_atk_1.png", "X Dominion", "Boost to wind allies' ATK"),
                         [("atk", "element:wind")])

    def test_a_race_is_withheld(self):
        self.assertEqual(self.read("ws_skill_race_atk_1.png", "Human Animus Dominion", "Boost to Humans' and Geonoids' ATK."),
                         [("atk", "unclear")])

    def test_another_skills_number_is_dropped(self):
        self.assertEqual(self.read("ws_skill_job_weapon.png", "Bells of Dominion", "5% boost to EXP"), [])
        self.assertEqual(self.read("ws_skill_weapon_atk_5.png", "Mysteries of Dominion", "15% boost to staff-specialty allies' charge attack damage."),
                         [("ougi_damage", "specialty:staff")])

    def test_voltage_needs_a_weapon_type(self):
        from pipeline.siero_pipeline.effects import sentence_effects
        self.assertEqual(sentence_effects("Excess Voltage", "Chance to gain DA Up upon one-foe attacks."), [])

    def test_the_foe_element_is_not_the_allies_element(self):
        from pipeline.siero_pipeline.effects import sentence_effects
        read = sentence_effects("Strife's Godstrike II", "10% boost to Water allies' normal attack damage cap, "
                                "amplify superior elemental damage by 30%, and 30% reduced damage taken from Fire.")
        self.assertEqual([(stat, cond) for stat, _, _, cond in read if stat == "damage_cap"],
                         [("damage_cap", "element:water")])

    def test_the_wording_names_the_allies_element(self):
        from pipeline.siero_pipeline.effects import _on_allies
        fire = "25% boost to Fire allies' ATK. \n15% Bonus DMG effect."
        self.assertEqual(_on_allies(fire, [("echo", "other", {}, None)]), [("echo", "other", {}, "element:fire")])
        # an icon numbered for the wrong element loses to the wording
        self.assertEqual(_on_allies("Big boost to water allies' ATK", [("atk", "normal", {}, "element:earth;fixed")]),
                         [("atk", "normal", {}, "element:water;fixed")])
        both = "Boost to Fire allies' ATK / 10% boost to all allies' healing cap"
        self.assertEqual(_on_allies(both, [("healing_cap", "other", {}, None)]), [("healing_cap", "other", {}, None)])

    def test_normal_atk_and_hp_are_two_rows(self):
        self.assertEqual(_aura_effects("25% boost to Water allies' Normal ATK and HP."),
                         [("atk", "normal", 25.0, "element:water"), ("hp", "normal", 25.0, "element:water")])


class SecondStatTest(unittest.TestCase):
    TABLE = """
{| class="wikitable wsmod"
|-
! class="wsmod-title" | Normal
|-
! 1 !! 10
|-
! class="wsmod-icon" rowspan="4" | {{WeaponSkillIconLink|icon=ws_skill_two_*.png}}
! class="wsmod-tier" rowspan="4" | Big
! class="wsmod-stat" | {{Label|EX Might}}
| 6.0% || 15.0%
|-
! class="wsmod-stat" | {{Label|HP}}
| 5.0% || 10.0%
|-
! class="wsmod-stat" | {{Label|Stamina}}
| 7.0% || 13.0%
|-
! class="wsmod-stat" | {{Label|Critical}}
| - || -
|}
"""

    def test_rows_under_one_icon_keep_the_skills_group(self):
        from pipeline.siero_pipeline.effects import _read_skill
        got, _ = _read_skill(SkillIndex(parse_template("Two", self.TABLE)), "ws_skill_two_1.png", "Fire Two", "ATK and max HP")
        # Stamina is held outside Normal and Omega, and a row without numbers is no row.
        self.assertEqual([(stat, group) for stat, group, _, _ in got], [("atk", "ex"), ("hp", "ex")])


def _table(name, stat, icons="ws_skill_x_*.png", cells="| 1.0% || 2.0% || 3.0%", tier="Big", title="Normal & Omega"):
    return parse_template(name, f"""
{{| class="wikitable wsmod"
|-
! colspan="6" class="wsmod-title" | {title}
|-
! class="wsmod-icon" | Icons
! class="wsmod-tier" colspan="2" | Skill Level
! 1 !! 10 !! 15
|-
! class="wsmod-icon" | {{{{WeaponSkillIconLink|icon={icons}}}}}
! class="wsmod-tier" | {tier}
! class="wsmod-stat" | {{{{Label|{stat}}}}}
{cells}
|}}
""")


class CellTest(unittest.TestCase):
    """A cell's layout and notes are never its value."""

    def values(self, cells):
        return _table("Might", "Might", cells=cells)[0].values

    def test_a_spanned_cell_states_its_number_for_each_column(self):
        self.assertEqual(self.values('| colspan="3" | 5.0%'), [5.0, 5.0, 5.0])
        self.assertEqual(self.values('| colspan="3" | -10%'), [-10.0, -10.0, -10.0])

    def test_style_comments_and_prose_are_no_numbers(self):
        self.assertEqual(self.values('| style="font-size: 1.3em;" | 12.0% || <!-- 4.0% --> || colspan="1" | See table 2.'),
                         [12.0, None, None])
        self.assertEqual(self.values('| {{verify|0.4%}}\n| 2.2%\n| -'), [0.4, 2.2, None])

    def test_a_penalty_keeps_its_sign_and_takes_no_aura_boost(self):
        from pipeline.siero_pipeline.effects import _read_skill
        text = """
{| class="wikitable wsmod"
|-
! class="wsmod-icon" | Icons
! class="wsmod-tier" colspan="2" | Skill Level
! 1 !! 10
|-
! class="wsmod-icon" rowspan="2" | {{WeaponSkillIconLink|icon=ws_skill_x_*.png}}
! class="wsmod-tier" rowspan="2" | Medium
! class="wsmod-stat" | {{Label|Might}}
| 3.0% || 12.0%
|-
! class="wsmod-stat" | {{Label|DA Rate}}
| colspan="2" | -10%
|}
"""
        got = _read_skill(SkillIndex(parse_template("Haunt", text)), "ws_skill_x_4.png", "Wind's Haunt",
                          "Medium boost to wind allies' ATK / 10% hit to double attack rate")[0]
        self.assertEqual([(s, v["values"], c) for s, _, v, c in got],
                         [("atk", [3.0, 12.0], "element:wind"), ("double_attack_rate", [-10.0, -10.0], "element:wind;fixed")])

    def test_stamina_needs_a_formula_or_a_value_at_full_hp(self):
        from pipeline.siero_pipeline.effects import _second
        def stamina(label, cells, after=""):
            text = f"""
{{| class="wikitable wsmod"
|-
! class="wsmod-icon" | Icons
! class="wsmod-tier" colspan="2" | Skill Level
! 1 !! 10
|-
! class="wsmod-icon" rowspan="2" | {{{{WeaponSkillIconLink|icon=ws_skill_x_*.png}}}}
! class="wsmod-tier" rowspan="2" | Medium
! class="wsmod-stat" | {{{{Label|HP}}}}
| 3.0% || 12.0%
|-
! class="wsmod-stat" | {label}
{cells}
|}}
{after}"""
            return [(s, v) for s, _, v in _second(parse_template("Verve", text)[0], "normal")]
        self.assertEqual(stamina("{{Label|Stamina}} (At 100% HP)", "| - || 13.0%"),
                         [("stamina", {"levels": [1, 10], "values": [None, 13.0], "unit": "%"})])
        self.assertEqual(stamina("{{Label|Stamina}}", "| - || 13.0%"), [])
        table = "identical to [[#Stamina|Stamina]] <td>(({{ #var: hp_ratio }} / (65.0 - 10))^2.9 + 2.1)</td>"
        self.assertEqual(stamina("{{Label|Stamina}}", '| colspan="2" | See table below.', table),
                         [("stamina", {"formula": "stamina", "coefficient": 65.0})])
        self.assertEqual(stamina("{{Label|Stamina}}", '| colspan="2" | See table below.'), [])


class NamedRowTest(unittest.TestCase):
    """A name leads to a template; the skill's own text has to agree before its numbers are used."""

    def read(self, rows, name, text, icon="ws_skill_job_weapon.png"):
        from pipeline.siero_pipeline.effects import _read_skill
        got = _read_skill(SkillIndex(rows), icon, name, text)
        return [(stat, value.get("values", value.get("value"))) for stat, _, value, _ in got[0]] if got else []

    def test_the_fourteen_main_weapon_records_stay_out(self):
        # The records TBE's fixture lists as misread, as (skill name, own text, template that was borrowed).
        strike = "When main weapon (MC only): ~10 Bonus Light DMG effect to a foe with Bounty"
        onslaught = "When main weapon (MC only): At battle start and at end of turn when allies deal damage 40 or more times"
        sapience = "When main weapon (MC only): Onmyoji Shikigami: Mizuchi 3-hit, triple attack rate"
        records = [
            ("Rose's Refuge", "Boost to earth allies' DEF for the first 8 turns of battle. When main weapon, reduce "
             "all allies' DMG taken from poisoned foes", "Refuge", "Debuff Res."),
            ("Bountiful Strike", strike, "Strike", "DMG Cap"),
            ("Cyclonic Strike", "When main weapon (MC only): normal attacks deal 3-hit damage cap", "Strike", "DMG Cap"),
            ("Cyclonic Strike II", "When main weapon (MC only): normal attacks deal 3-hit damage cap", "Strike", "DMG Cap"),
            ("Electrifying Onslaught", onslaught, "Onslaught", "Bonus C.A."),
            ("Electrifying Onslaught II", onslaught, "Onslaught", "Bonus C.A."),
            ("Architect Battle Arts", "When main weapon (MC only): Chance to gain a random buff", "Arts", "Skill DMG Cap"),
            *[("Exorcist's Sapience", sapience, "Sapience", "TA Rate")] * 6,  # six weapons
        ]
        self.assertEqual(len(records), 13)
        for name, text, template, label in records:
            with self.subTest(name):
                self.assertEqual(self.read(_table(template, label, tier=""), name, text), [])
        # The fourteenth, Excess Voltage, was read from its text: see test_voltage_needs_a_weapon_type.

    def test_the_withdrawn_records_stay_out(self):
        # By record in pipeline/tools/check_removed_records.py. Here by the rule that keeps each one out.
        granted = "When main weapon (MC only): Increase Wild Magica's specs. Gain Guaranteed TA."
        for name, text, template, label in (
                ("Conjurer's Sapience", granted, "Sapience", "TA Rate"),
                ("Physician-Seer's Sapience", granted, "Sapience", "TA Rate"),
                ("Saving Grace", "When main weapon (MC only): Cut to skill cooldowns every turn when HP is 50% or below.", "Grace", "HP"),
                ("Saving Grace II", "When main weapon (MC only): Cut to skill cooldowns every turn when HP is 75% or below.", "Grace", "HP"),
                ("Astral Arts", "When main weapon: Boost to Earth allies' skill damage cap based on their number of buffs.", "Arts", "Skill DMG Cap")):
            with self.subTest(name):
                self.assertEqual(self.read(_table(template, label, tier=""), name, text), [])

    def test_exact_name_text_and_size_establish_a_value(self):
        rows = _table("Restraint", "DA Rate", tier="Small") + _table("Restraint", "DA Rate", tier="Medium",
                                                                     cells="| 4.0% || 5.0% || 6.0%")
        self.assertEqual(self.read(rows, "Tsunami's Restraint", "Medium boost to water allies' double attack rate"),
                         [("double_attack_rate", [4.0, 5.0, 6.0])])
        self.assertEqual(self.read(rows, "Tsunami's Restraint", "Boost to water allies' double attack rate"), [])

    def test_a_resemblance_or_a_conflict_is_withheld(self):
        hp = _table("Grace", "HP", tier="")
        self.assertEqual(self.read(hp, "Saving Grace", "Cut to skill cooldowns when HP is 50% or below"), [])
        self.assertEqual(self.read(_table("Might", "Might", tier=""), "Discipline's Might", "1000 boost to ATK"), [])
        self.assertEqual(self.read(_table("Pact", "Dmg Supp.", title="Taboo"), "Blaze's Pact", "Supplement allies' DMG"), [])
        self.assertEqual(self.read(_table("Arts", "Skill DMG Cap", tier=""), "Astral Arts II",
                                   "Boost to skill damage cap based on their number of buffs."), [])

    def test_a_further_stat_of_another_published_size_is_withheld(self):
        def size(skill, tier, stats):
            body = "".join(f'\n|-\n! class="wsmod-stat" | {{{{Label|{label}}}}}\n| {a}% || {b}%' for label, a, b in stats)
            return (f'\n|-\n! class="wsmod-icon" rowspan="{len(stats)}" | {{{{WeaponSkillIconLink|icon=ws_skill_{skill}_*.png}}}}'
                    f'\n! class="wsmod-tier" rowspan="{len(stats)}" | {tier}' + body.replace("\n|-", "", 1))
        def table(name, *sizes):
            head = '{| class="wikitable wsmod"\n|-\n! class="wsmod-title" | Normal\n|-\n! 1 !! 10'
            return parse_template(name, head + "".join(sizes) + "\n|}\n")
        fandango = table("Fandango", size("f1", "Small", (("Might", 1, 10), ("TA Rate", 2, 3))),
                         size("f2", "Medium", (("Might", 3, 12), ("TA Rate", 4, 5))))
        text = "Medium boost to water allies' ATK / Small boost to triple attack rate"
        self.assertEqual(self.read(fandango, "Sea's Fandango", text), [("atk", [3.0, 12.0])])
        self.assertEqual(self.read(fandango, "Sea's Fandango", text.replace("Small", "Medium")),
                         [("atk", [3.0, 12.0]), ("triple_attack_rate", [4.0, 5.0])])
        # One published size: its HP is small by wording and still this row's.
        supremacy = table("Supremacy", size("s4", "Massive", (("Might", 9, 18), ("HP", 3, 12))))
        self.assertEqual(self.read(supremacy, "Sea's Supremacy", "Massive boost to water allies' ATK. Small boost to max HP."),
                         [("atk", [9.0, 18.0]), ("hp", [3.0, 12.0])])

    def test_a_shared_icon_goes_to_the_skills_own_template(self):
        rows = _table("Dominion", "EX Might", tier="") + _table("Rubell", "EX Might", tier="", cells="| 4.0% || 5.0% || 6.0%")
        self.assertEqual(self.read(rows, "Gladius Rubell", "Big boost to sabre-specialty allies' ATK", "ws_skill_x_1.png"),
                         [("atk", [4.0, 5.0, 6.0])])
