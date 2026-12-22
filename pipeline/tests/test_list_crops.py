import tempfile
import unittest
import urllib.error
from pathlib import Path

from pipeline.siero_pipeline import list_crops

# Minimal JPEG: SOI, SOF0 (height 160, width 280), EOI.
JPEG = b"\xff\xd8\xff\xc0\x00\x0b\x08\x00\xa0\x01\x18\x01\x01\x11\x00\xff\xd9"


class Source:
    def __init__(self, responses):
        self.responses, self.calls = responses, []

    def fetch(self, url):
        self.calls.append(url)
        result = self.responses[url]
        if isinstance(result, int):
            raise urllib.error.HTTPError(url, result, "x", {}, None)
        return result


class ListCropTests(unittest.TestCase):
    def test_records_measured_images_and_unavailable_ones_once(self):
        rows = [{"filename": n + ".jpg", "source_url": n} for n in ("a", "b", "c")]
        source = Source({"a": JPEG, "b": 404, "c": b"<html>"})
        with tempfile.TemporaryDirectory() as root:
            out = Path(root)
            records = list_crops.fetch_all(rows, out, "test", source)
            self.assertEqual(records["a.jpg"]["dimensions"], [280, 160])
            self.assertEqual((records["b.jpg"]["status"], records["c.jpg"]["status"]), (404, "invalid-image"))
            self.assertFalse((out / "c.jpg").exists())
            list_crops.fetch_all(rows, out, "test", source)
            self.assertEqual(len(source.calls), 3)

    def test_access_failures_stop_the_run(self):
        with tempfile.TemporaryDirectory() as root, self.assertRaises(urllib.error.HTTPError):
            list_crops.fetch_all([{"filename": "a.jpg", "source_url": "a"}], Path(root), "test", Source({"a": 403}))


if __name__ == "__main__":
    unittest.main()
