import unittest

from pipeline.siero_pipeline.gap_taxonomy import classify


class GapTaxonomyTests(unittest.TestCase):
    def test_classes(self):
        self.assertEqual(classify(None), "empty_source")
        self.assertEqual(classify("  "), "empty_source")
        self.assertEqual(classify("10% boost to Fire allies' cap."), "numeric_percent")
        self.assertEqual(classify("Add 1 random Magic Circle"), "numeric_other")
        self.assertEqual(classify("Massive boost to your triple attack rate."), "qualitative_tier")
        self.assertEqual(classify("Refresh effect."), "qualitative")
        self.assertEqual(classify("Gain 25px|link=Status EffectsRefresh"), "qualitative")


if __name__ == "__main__":
    unittest.main()
