import unittest

from pipeline.siero_pipeline.character_effects import _cooldown, statuses


class StatusTests(unittest.TestCase):
    def test_values_targets_and_groups(self):
        got = statuses("All allies gain {{status|ATK Up|a=20%|t=3T|m=n}}.<br />Inflict {{status|DEF Down|a=25%|t=180s}}.")
        self.assertEqual([(e["stat"], e["group"], e["value"], e["target"]) for e in got],
                         [("atk_up", "normal", 20.0, "team"), ("def_down", "other", 25.0, "foe")])
        self.assertEqual(got[0]["turns"], 3.0)

    def test_self_buffs_and_level_upgrades(self):
        text = "Inflict {{status|Foxflame|t=3T}}.|des1=All allies gain {{status|DA Up|a=30%|t=3T}}"
        got = statuses(text)
        self.assertEqual(got[1]["target"], "team")
        self.assertEqual(statuses("Gain {{status|Guaranteed TA|t=1T}}")[0]["target"], "self")

    def test_unknown_statuses_are_kept_but_marked(self):
        self.assertEqual(statuses("Gain {{status|Ruinmaker+}}")[0]["stat"], "status")

    def test_best_cooldown(self):
        self.assertEqual(_cooldown("{{InfoCd|num=1|cooldown=6|cooldown1=5|level1=55}}"), 5.0)


if __name__ == "__main__":
    unittest.main()
