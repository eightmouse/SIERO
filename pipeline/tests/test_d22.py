import unittest

from pipeline.siero_pipeline import d22


class D22Tests(unittest.TestCase):
    def test_rowspan_and_literal_level_values(self):
        body = """{| class="wikitable wsmod"
|-
! 1 !! 10 !! 15
|-
! class="wsmod-icon" rowspan="2" | {{WeaponSkillIconLink|icon=ws_skill_weapon_atk_*.png}}
! class="wsmod-stat" | {{Label|EX Might}}
| - || 25.0% || 30.0%
|-
! class="wsmod-stat" | {{Label|HP}}
| - || 10.0% || {{verify|15.0%}}
|-
! class="wsmod-icon" | {{WeaponSkillIconLink|icon=unrelated_*.png}}
! class="wsmod-stat" | {{Label|Might}}
| 1% || 2% || 3%
|}"""
        rows = d22.table_rows(body, "ws_skill_weapon_atk_1.png")
        self.assertEqual([r["labels"] for r in rows], [["EX Might"], ["HP"]])
        self.assertEqual([c["value"] for c in rows[0]["cells"]], [None, 25.0, 30.0])
        self.assertEqual(rows[1]["cells"][-1]["status"], "source_marked_unverified")
        self.assertEqual(rows[0]["cells"][0]["status"], "missing")

    def test_unknown_and_flat_values(self):
        self.assertEqual(d22.cell("{{crit|2=15.0|3=50}}")['status'], "unresolved")
        self.assertEqual(d22.cell("12,500", ["Skill DMG Supp."])['value'], 12500)
        self.assertEqual(d22.cell("12,500", ["Might"])['status'], "unresolved")

    def test_conflicting_cap_is_unresolved(self):
        pages = [{"key": "source", "body": "* 50% boost to C.A. DMG Cap.\n* Affects all allies regardless of weapon specialty."}]
        result = d22.clauses("Scandere Arcanum", "15% boost to charge attack DMG cap", "", pages)["clauses"][0]
        self.assertEqual(result["status"], "ambiguous")
        self.assertIsNone(result["value"])
        self.assertEqual(result["cargo_value"], 15.0)
        self.assertEqual(result["template_values"][0]["value"], 50.0)

    def test_chain_burst_cap_is_distinct(self):
        pages = [{"key": "source", "body": "* 50% boost to C.B. DMG Cap."}]
        result = d22.clauses("Scandere Catena", "50% boost to chain burst DMG cap", "", pages)["clauses"][0]
        self.assertEqual((result["label"], result["value"], result["status"]), ("C.B. DMG Cap", 50.0, "source_observed"))
