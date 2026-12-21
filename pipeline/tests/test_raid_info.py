import unittest

from pipeline.siero_pipeline import raid_info_audit, raid_info_validate as validate, raid_pages

RENDERED = ("Edit battle Cost to Host: 50 AP, Wind Crystal \u00d71 Wind Quartz \u00d71 Cost to Join: Rank 151+, 3 EP "
            "Unlock: Rank 151+, Clear Grimnir (Impossible) Participants: 18 Vice: 2nd-3rd Elixirs : Unlimited "
            "Blue 100% 50?% 9.72% (~1,249,895) 9.72% of total honor is required to guarantee a blue chest. "
            "Based on HP alone a minimum 1,055,495 honor is required to guarantee a blue chest. "
            "Typically 1,249,895 honor should be enough to guarantee a blue chest under normal circumstances.")


class RaidInfoTests(unittest.TestCase):
    def test_rendered_page_parse(self):
        info = raid_pages.parse(RENDERED)
        self.assertEqual(info["host"], "50 AP, 1\u00d7 Wind Crystal, 1\u00d7 Wind Quartz")
        self.assertEqual(info["join"], "Rank 151+, 3 EP")
        self.assertEqual((info["players"], info["blue_pct"]), (18, "9.72%"))
        self.assertEqual((info["honors_min"], info["honors_rec"]), (1055495, 1249895))

    def test_rec_only_template_is_not_mapped_to_the_minimum(self):
        body = ("{{Raids:Impossible Ennead\n|cost_host=60 AP,<br />{{Itm|True Fire Anima,1}}\n"
                "|loot_blue_contribution_rec={{ #expr: 570000000 / 100 * 0.08 round -3 }}\n")
        entry = raid_info_audit.audit_one(body)
        self.assertEqual(entry["wrapper"], "Raids:Impossible Ennead")
        self.assertEqual(entry["values"]["honors_rec"], 456000)
        self.assertIsNone(entry["values"]["honors_min"])
        self.assertEqual(entry["state"]["honors_min"], "wrapper_unavailable")
        self.assertEqual((entry["values"]["blue_pct"], entry["state"]["blue_pct"]), ("8%", "derived"))

    def test_validation_states(self):
        self.assertEqual(validate.compare("join", None, "Rank 120+, 3 EP"), "rendered_fill")
        self.assertEqual(validate.compare("join", "Rank 121+, 3 EP", "Rank 120+, 3 EP"), "conflict")
        self.assertEqual(validate.compare("host", "80 AP, 5\u00d7 A or 5\u00d7 B", "80 AP, 5\u00d7 A, 5\u00d7 B"), "agreed")
        self.assertEqual(validate.compare("host", "80 AP, Seal, 1/day", "80 AP, 1\u00d7 Seal"), "agreed")
        self.assertEqual(validate.compare("host", "100 AP, 3\u00d7 Odious Unique Item", "100 AP, 3\u00d7 Doomfire Missile"), "rendered_refines")
        self.assertEqual(validate.compare("honors_min", None, None), "unavailable")


if __name__ == "__main__":
    unittest.main()
