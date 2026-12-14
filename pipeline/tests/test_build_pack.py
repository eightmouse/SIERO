import unittest

from pipeline.siero_pipeline.build_pack import clean, element, last


class CleanTests(unittest.TestCase):
    def test_links_keep_their_label(self):
        self.assertEqual(clean("150% boost to Dark [[Damage Formula|Elemental]] ATK."), "150% boost to Dark Elemental ATK.")
        self.assertEqual(clean("During [[Defense Order]]"), "During Defense Order")

    def test_markup_and_references_go(self):
        raw = "7% boost to MC's charge bar gain.\x7f'\"`UNIQ--ref-00000007-QINU`\"'\x7f"
        self.assertEqual(clean(raw), "7% boost to MC's charge bar gain.")
        self.assertEqual(clean("'''Bold''' and ''italic''"), "Bold and italic")

    def test_line_breaks_become_newlines(self):
        self.assertEqual(clean("one<br />two<br>three"), "one\ntwo\nthree")

    def test_empty_is_none(self):
        self.assertIsNone(clean("  "))
        self.assertIsNone(clean(None))


class FieldTests(unittest.TestCase):
    def test_last_skips_zero_stages(self):
        row = {"atk1": "2000", "atk2": "3010", "atk3": "0", "atk4": "", "atk5": "0"}
        self.assertEqual(last(row, "atk"), "3010")

    def test_unknown_elements_become_any(self):
        self.assertEqual(element("Fire "), "fire")
        self.assertEqual(element("all"), "any")


if __name__ == "__main__":
    unittest.main()
