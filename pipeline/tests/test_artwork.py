import json
import tempfile
import unittest
import zlib
from pathlib import Path

from unittest import mock
import urllib.error

from pipeline.siero_pipeline import artwork, artwork_manifest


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

    def test_manifest_urls_follow_the_hashed_original_layout(self):
        self.assertEqual(artwork_manifest.original_url("Weapon_b_1040000000.png"),
                         "https://gbf.wiki/images/1/1c/Weapon_b_1040000000.png")
        self.assertEqual(artwork_manifest.source_name({"category": "weapons", "id": "7"}), "Weapon_b_7.png")
        self.assertEqual(artwork_manifest.source_name({"category": "characters", "id": "1", "source_file": "Npc_t_1_01.png"}),
                         "Npc_t_1_01.png")

    def test_tolerant_acquisition_records_only_404_and_stops_on_other_failures(self):
        pending = [{"filename": "a.png", "priority": 0}]
        entry = {"filename": "a.png", "source_url": "https://example.com/a.png", "permission": "test fixture"}
        def failing(code):
            return urllib.error.HTTPError(entry["source_url"], code, "x", {}, None)
        with tempfile.TemporaryDirectory() as root, mock.patch.object(artwork.PermittedSource, "fetch", side_effect=failing(404)):
            gone = {}
            artwork.acquire([entry], pending, Path(root), Path(root) / "m.json", {}, gone)
            self.assertEqual(gone["a.png"]["status"], 404)
        with tempfile.TemporaryDirectory() as root, mock.patch.object(artwork.PermittedSource, "fetch", side_effect=failing(403)):
            with self.assertRaises(urllib.error.HTTPError):
                artwork.acquire([entry], pending, Path(root), Path(root) / "m.json", {}, {})
        with tempfile.TemporaryDirectory() as root, mock.patch.object(artwork.PermittedSource, "fetch", return_value=b"<html>"):
            gone = {}
            artwork.acquire([entry], pending, Path(root), Path(root) / "m.json", {}, gone)
            self.assertEqual(gone["a.png"]["status"], "invalid-image")


if __name__ == "__main__":
    unittest.main()
