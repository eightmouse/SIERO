import tempfile
import unittest
from pathlib import Path

from pipeline.siero_pipeline import d21


class D21Tests(unittest.TestCase):
    def test_distinct_source_states(self):
        fields = {"null": None, "blank": " ", "zero": "0", "present": "4"}
        for key in ("absent", *fields):
            self.assertEqual(d21.observation(fields, key)["state"], key)
        self.assertEqual(d21.observation(fields, "blank")["raw"], " ")

    def test_page_preserves_repeated_fields_and_nested_markup(self):
        fields = d21.page_fields("""{{Weapon/Common/PremiumSSR
|id=1040017000
|s1_desc={{Nested
|id=unrelated
}}
|evo_max=6
|evo_max=0
|4star_unlock=Lvl 150
}}
{{Character
|id=unrelated
}}""")
        page = {"fields": fields}
        self.assertEqual(d21.field_values(page, "id"), ["1040017000"])
        self.assertEqual(d21.field_values(page, "evo_max"), ["6", "0"])
        self.assertEqual(d21.field_values(page, "s1_desc"), ["{{Nested\n|id=unrelated\n}}"])
        self.assertEqual(fields[-1]["level_mentions"][0]["level"], 150)

    def test_explicit_levels_and_alternate_slots(self):
        mentions = d21.level_mentions("{{InfoOb|obtained=1|enhanced=55}} Master Level 30")
        self.assertEqual(mentions[0]["track"], "master")
        self.assertEqual([(m["parameter"], m["raw"]) for m in mentions[1:]], [("obtained", "1"), ("enhanced", "55")])
        self.assertEqual([d21.page_ability_field("skill", slot) for slot in ("1a", "2a", "3a")], ["a1a_name", "a2a_name", "a3a_name"])
        self.assertIsNone(d21.page_ability_field("skill", "0"))

    def test_wrong_pack_digest_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            pack = Path(directory) / "game.sqlite"
            pack.write_bytes(b"not the pinned pack")
            with self.assertRaisesRegex(ValueError, "Frozen input digest mismatch"):
                d21.verify(pack, d21.PACK_SHA)
