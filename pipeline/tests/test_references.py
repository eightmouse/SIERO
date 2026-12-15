import unittest

from pipeline.siero_pipeline.references import parse_grid_page

PAGE = """{{TeamTabber
|title1=FA
|time1=5:00
|1={{TeamSpread
|class=Manadiver|char1=Zeta (Grand)|char2=Yuel (Grand)|char3=Tien
|swapchar2=Any character that provides continuous healing e.g. {{itm|Ms. Miranda}},  {{itm|Satyr}}
|swap9={{itm|Nilakantha}}<br/>{{itm|Scimitar of Brahman}}
|setup={{Setup|fa|noca}}
|comments=This team uses {{ClassSkill|Sei Colpi}} and {{itm|Zeta (Grand)}} to remove buffs.
|rotation={{Rotation
|1=
* Call {{itm|Beelzebub}}
* {{SkillRotation|Percival (Grand)|3}}
|2=
* {{SkillRotation|MC|Secret Triad}}
}}
}}
}}"""


class ReferenceTeamTest(unittest.TestCase):
    def setUp(self):
        self.t = parse_grid_page(PAGE)[0]

    def test_setup_tags(self):
        self.assertEqual(self.t["setup_tags"], ["fa", "noca"])

    def test_alternatives_keep_names_and_role(self):
        sw = {s["slot"]: s for s in self.t["swaps"]}
        self.assertEqual(sw["char2"]["names"], ["Ms. Miranda", "Satyr"])
        self.assertEqual(sw["char2"]["role"], "Any character that provides continuous healing")
        self.assertEqual(sw["9"]["names"], ["Nilakantha", "Scimitar of Brahman"])

    def test_comments_keep_linked_names(self):
        self.assertIn("Sei Colpi and Zeta (Grand)", self.t["comments"])

    def test_rotation_turns(self):
        self.assertEqual(self.t["rotation"], "Call Beelzebub\nPercival (Grand): 3\n--\nMC: Secret Triad")


if __name__ == "__main__":
    unittest.main()
