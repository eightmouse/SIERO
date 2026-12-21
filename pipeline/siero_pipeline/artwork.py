"""Inventory primary art and import or fetch assets from documented permitted sources.

No source URL is inferred from a game ID. Acquisition manifests must provide
the exact asset URL and permission evidence for each file. A supplied SHA-256
is checked against the acquired file.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sqlite3
import urllib.error
import zlib
from pathlib import Path

from .coverage import CATALOGS, primary_art, write_json
from .source_access import PermittedSource


def priority(category: str, rarity: str | None) -> int:
    if category == "weapons":
        return 0 if rarity == "SSR" else 2
    if category == "summons" and rarity == "SSR":
        return 1
    return 3 if category in {"characters", "summons"} else 4


def plan(db, directory: Path) -> list[dict]:
    coverage = primary_art(db, directory)
    entries = [dict(entry, category=category, priority=priority(category, entry["rarity"]))
               for category in CATALOGS for entry in coverage[category]["missing"]]
    return sorted(entries, key=lambda entry: (entry["priority"], entry["category"], entry["id"]))


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def image_kind(data: bytes) -> str | None:
    if data.startswith(b"\x89PNG\r\n\x1a\n") and valid_png(data):
        return "png"
    if data.startswith(b"\xff\xd8") and data.endswith(b"\xff\xd9"):
        return "jpeg"
    if data[:4] == b"RIFF" and data[8:12] == b"WEBP" and int.from_bytes(data[4:8], "little") + 8 == len(data):
        return "webp"
    return None


def valid_png(data: bytes) -> bool:
    if len(data) < 33 or data[12:16] != b"IHDR" or int.from_bytes(data[8:12], "big") != 13:
        return False
    if not int.from_bytes(data[16:20], "big") or not int.from_bytes(data[20:24], "big"):
        return False
    offset = 8
    has_pixels = False
    while offset + 12 <= len(data):
        size = int.from_bytes(data[offset:offset + 4], "big")
        end = offset + size + 8
        if end + 4 > len(data):
            return False
        chunk = data[offset + 4:end]
        if zlib.crc32(chunk) != int.from_bytes(data[end:end + 4], "big"):
            return False
        has_pixels |= chunk[:4] == b"IDAT"
        if chunk[:4] == b"IEND":
            return has_pixels and size == 0 and end + 4 == len(data)
        offset = end + 4
    return False


def image_metadata(data: bytes) -> dict:
    kind = image_kind(data)
    dimensions = [int.from_bytes(data[offset:offset + 4], "big") for offset in (16, 20)] if kind == "png" else None
    return {"sha256": digest(data), "bytes": len(data), "format": kind, "dimensions": dimensions}


def inventory(directory: Path, previous: dict) -> dict:
    records = {}
    for path in sorted(directory.iterdir()):
        if not path.is_file() or path.suffix == ".acquiring":
            continue
        data = path.read_bytes()
        metadata = image_metadata(data)
        sha = metadata["sha256"]
        old = previous.get(path.name, {})
        # Legacy assets retain unknown provenance until a verifiable source exists.
        records[path.name] = {**metadata,
                              "source_url": old.get("source_url") if old.get("sha256") == sha else None,
                              "permission": old.get("permission") if old.get("sha256") == sha else None}
    return records


def recover_pending(directory: Path, previous: dict) -> None:
    """Publish a verified staging file after an interrupted manifest checkpoint."""
    for filename, record in previous.items():
        if not record.get("pending") or Path(filename).name != filename:
            continue
        destination = directory / filename
        temporary = destination.with_suffix(destination.suffix + ".acquiring")
        if destination.exists() or not temporary.is_file():
            continue
        metadata = image_metadata(temporary.read_bytes())
        if metadata["sha256"] == record.get("sha256") and metadata["format"] == record.get("format"):
            temporary.replace(destination)


def acquire(entries: list[dict], pending: list[dict], directory: Path, manifest: Path, records: dict,
            unavailable: dict | None = None, on_unavailable=None) -> None:
    """Fetch entries. With `unavailable`, an HTTP 404 or an invalid image is recorded there and skipped;
    any other failure (403, 429, 5xx, redirects, robots) still stops the run for review."""
    wanted = {entry["filename"]: entry for entry in pending if entry["filename"]}
    if len({entry["filename"] for entry in entries}) != len(entries):
        raise ValueError("Duplicate artwork destinations in acquisition manifest")
    source = PermittedSource()
    for entry in sorted(entries, key=lambda row: (wanted.get(row["filename"], {}).get("priority", 5), row["filename"])):
        filename = entry["filename"]
        if Path(filename).name != filename or filename not in wanted:
            # A prior successful run can be resumed safely without downloading again.
            existing = records.get(filename, {})
            if (existing.get("source_url") == entry.get("source_url") and existing.get("permission") == entry.get("permission")
                    and existing.get("sha256") and entry.get("sha256", existing["sha256"]) == existing["sha256"]):
                continue
            raise ValueError(f"Asset is not an outstanding primary art file: {filename}")
        if not entry.get("permission") or not entry.get("source_url"):
            raise ValueError(f"Missing source or acquisition permission: {filename}")
        destination = directory / filename
        temporary = destination.with_suffix(destination.suffix + ".acquiring")
        if temporary.is_file() and entry.get("sha256") and digest(temporary.read_bytes()) == entry["sha256"]:
            data = temporary.read_bytes()
        elif "local_file" in entry:
            data = Path(entry["local_file"]).read_bytes()
        else:
            try:
                data = source.fetch(entry["source_url"])
            except urllib.error.HTTPError as error:
                if unavailable is None or error.code != 404:
                    raise
                unavailable[filename] = {"source_url": entry["source_url"], "status": 404}
                on_unavailable and on_unavailable()
                continue
        metadata = image_metadata(data)
        kind = metadata["format"]
        expected = {".png": "png", ".jpg": "jpeg", ".jpeg": "jpeg", ".webp": "webp"}.get(Path(filename).suffix.lower())
        sha = metadata["sha256"]
        if not kind or kind != expected or entry.get("sha256", sha) != sha:
            if unavailable is not None and "local_file" not in entry:
                unavailable[filename] = {"source_url": entry["source_url"], "status": "invalid-image", "bytes": len(data)}
                on_unavailable and on_unavailable()
                continue
            raise ValueError(f"Invalid image format or digest mismatch: {filename}")
        temporary.write_bytes(data)
        records[filename] = {**metadata,
                             "source_url": entry["source_url"], "permission": entry["permission"], "pending": True}
        write_json(manifest, records)
        temporary.replace(destination)
        records[filename].pop("pending")
        write_json(manifest, records)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--art", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--acquire", type=Path, help="JSON list of assets with documented source permission")
    parser.add_argument("--tolerate-missing", action="store_true",
                        help="Record 404 and non-image responses in artwork-unavailable.json and continue")
    args = parser.parse_args()
    args.art.mkdir(parents=True, exist_ok=True)
    args.report.mkdir(parents=True, exist_ok=True)
    manifest = args.report / "artwork-manifest.json"
    previous = json.loads(manifest.read_text(encoding="utf-8")) if manifest.exists() else {}
    recover_pending(args.art, previous)
    records = inventory(args.art, previous)
    write_json(manifest, records)
    with sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        pending = plan(db, args.art)
        if args.acquire:
            gone_path = args.report / "artwork-unavailable.json"
            gone = json.loads(gone_path.read_text(encoding="utf-8")) if gone_path.exists() else {}
            entries = [entry for entry in json.loads(args.acquire.read_text(encoding="utf-8"))
                       if entry["filename"] not in gone]
            try:
                acquire(entries, pending, args.art, manifest, records, gone if args.tolerate_missing else None,
                        lambda: write_json(gone_path, gone))
            finally:
                if args.tolerate_missing:
                    write_json(gone_path, gone)
        write_json(args.report / "artwork-missing.json", plan(db, args.art))
        write_json(args.report / "artwork-coverage.json", primary_art(db, args.art))


if __name__ == "__main__":
    main()
