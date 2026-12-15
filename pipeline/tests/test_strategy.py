import unittest

from pipeline.siero_pipeline.strategy import parse_ratings, parse_strategy

RATINGS = """{{CharacterTier2
|id=3040403000
|gw_rating=9.6
|gw_rating_fa=S
|reasons=
* Role: Attacker/Debuffer/Support
* Valuable {{status|Delay}} effect for Wind element.
** Multi-hit will increase when placed in first or third position.
}}"""

STRATEGY = """{{StrategyStub}}
== Overview ==
* Works well in a Charge Attack based team. Remove {{ItmGSI|title=Ring of Raphael|Ring of Wandergale}} from the grid.
== Synergy ==
=== Characters ===
* {{itm|Zeta (Grand)}} and [[Tien]]
=== Weapons ===
* {{itm|Chivalrous Blade}}
"""


class StrategyTest(unittest.TestCase):
    def test_roles_reasons_ratings(self):
        r = parse_ratings(RATINGS)
        self.assertEqual(r["roles"], ["attacker", "debuffer", "support"])
        self.assertIn("Valuable Delay effect for Wind element.", r["reasons"])
        self.assertEqual(r["ratings"], {"gw_rating": "9.6", "gw_rating_fa": "S"})

    def test_overview_keeps_names_and_synergy_lists(self):
        s = parse_strategy(STRATEGY)
        self.assertIn("Remove Ring of Raphael from the grid", s["overview"])
        self.assertEqual(s["synergy"]["characters"], ["Zeta (Grand)", "Tien"])
        self.assertEqual(s["synergy"]["weapons"], ["Chivalrous Blade"])
        self.assertTrue(s["stub"])


if __name__ == "__main__":
    unittest.main()
