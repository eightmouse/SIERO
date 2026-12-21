import tempfile
import unittest
from pathlib import Path

from pipeline.tools.check_p40 import LOCKED, evidence, fingerprint, probe


class P40Controls(unittest.TestCase):
    def test_wrong_pack_stops_before_report_or_engine(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "game.sqlite"
            path.write_bytes(b"other development pack")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                evidence(path, Path(root))

    def test_only_last_digits_of_details_are_disregarded(self):
        def sample(value, priority=1):
            return {"results": {"pilot": {"Ok": {"details": [{"value": value}], "priority": [priority]}}}}

        original = sample(330.16065983073617)
        expected = fingerprint(original)
        self.assertEqual(original, sample(330.16065983073617))
        self.assertEqual(expected, fingerprint(sample(330.1606598307361)))
        self.assertNotEqual(expected, fingerprint(sample(330.17)))
        self.assertNotEqual(expected, fingerprint(sample(330.16065983073617, 2)))
        self.assertNotEqual(fingerprint(sample(0.0)), fingerprint(sample(None)))
        self.assertNotEqual(fingerprint(sample(0.0)), fingerprint(sample(1e-14)))

    def test_probe_distinguishes_lock_failure_from_search_failure(self):
        small = dict(locked_subs=[7], weapons=[dict(uid=7, id="original")])
        rows = {"candidate": {"max_uncap": 4}}

        def run(cases):
            self.assertEqual(cases[0][0]["weapons"], [dict(uid=7, id="candidate", uncap=4, skill_level=15)])
            return [({"Err": LOCKED}, [])]

        self.assertEqual(probe(small, rows, run), {"candidate": "rejected_lock"})
        self.assertEqual(small["weapons"][0]["id"], "original")
        with self.assertRaises(AssertionError):
            probe(small, rows, lambda _: [({"Err": "Equipment search limit"}, [])])
