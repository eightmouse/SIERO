import json
import tempfile
import unittest
import zlib
from pathlib import Path

from pipeline.siero_pipeline import artwork


class ArtworkTests(unittest.TestCase):
    def test_artwork_import_is_verified_and_resumable(self):
        with tempfile.TemporaryDirectory() as root:
            directory = Path(root) / "art"
            directory.mkdir()
            asset = Path(root) / "supplied.png"
            def chunk(kind, payload):
                value = kind + payload
                return len(payload).to_bytes(4, "big") + value + zlib.crc32(value).to_bytes(4, "big")
            data = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", b"\x00\x00\x00\x01\x00\x00\x00\x01\x08\x00\x00\x00\x00")
                    + chunk(b"IDAT", zlib.compress(b"\x00\xff")) + chunk(b"IEND", b""))
            asset.write_bytes(data)
            filename = "example.png"
            pending = [{"filename": filename, "priority": 0}]
            entry = {"filename": filename, "source_url": "https://example.com/art.png", "permission": "test fixture",
                     "sha256": artwork.digest(data), "local_file": str(asset)}
            records = {}
            manifest = Path(root) / "manifest.json"
            with self.assertRaises(ValueError):
                artwork.acquire([{**entry, "sha256": "wrong"}], pending, directory, manifest, records)
            self.assertFalse((directory / filename).exists())
            artwork.acquire([entry], pending, directory, manifest, records)
            self.assertEqual((directory / filename).read_bytes(), data)
            asset.unlink()
            artwork.acquire([entry], [], directory, manifest, records)
            self.assertEqual(json.loads(manifest.read_text())[filename]["source_url"], entry["source_url"])

            # Simulate interruption after the manifest checkpoint but before publish.
            destination = directory / filename
            destination.replace(directory / (filename + ".acquiring"))
            previous = json.loads(manifest.read_text())
            previous[filename]["pending"] = True
            artwork.recover_pending(directory, previous)
            self.assertEqual(destination.read_bytes(), data)
            self.assertEqual(artwork.inventory(directory, previous)[filename]["source_url"], entry["source_url"])

if __name__ == "__main__":
    unittest.main()
