"""Fetch an explicit list of reference images (e.g. recognition list crops) into a private, ignored folder.

URLs and filenames come only from the supplied manifest; nothing is built from IDs and no replacement name is
guessed. Requests go through PermittedSource (robots policy, 5 s crawl delay). A 404 or a non-image response is
recorded and skipped; 403, 429, 5xx, redirects and network failures stop the run. Reruns skip verified files.
Only one request stream per source host may be active, so do not run this beside another acquisition.
"""

from __future__ import annotations

import argparse
import json
import urllib.error
from pathlib import Path

from .artwork import digest, image_metadata
from .coverage import write_json
from .source_access import PermittedSource


def jpeg_dimensions(data: bytes) -> list[int] | None:
    offset = 2
    while offset + 9 <= len(data) and data[offset] == 0xFF:
        marker = data[offset + 1]
        if 0xC0 <= marker <= 0xCF and marker not in (0xC4, 0xC8, 0xCC):
            return [int.from_bytes(data[offset + 7:offset + 9], "big"), int.from_bytes(data[offset + 5:offset + 7], "big")]
        offset += 2 + int.from_bytes(data[offset + 2:offset + 4], "big")
    return None


def describe(data: bytes) -> dict:
    meta = image_metadata(data)
    if meta["format"] == "jpeg":
        meta["dimensions"] = jpeg_dimensions(data)
    return meta


def fetch_all(rows: list[dict], out: Path, permission: str, source=None) -> dict:
    out.mkdir(parents=True, exist_ok=True)
    path = out / "manifest.json"
    records = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    source = source or PermittedSource()
    for row in rows:
        name = row["filename"]
        if Path(name).name != name:
            raise ValueError(f"Unsafe filename: {name}")
        old, target = records.get(name), out / name
        if old and (old.get("status") or (target.is_file() and digest(target.read_bytes()) == old.get("sha256"))):
            continue
        base = {"catalog_id": row.get("catalog_id"), "source_url": row["source_url"], "permission": permission}
        try:
            data = source.fetch(row["source_url"])
        except urllib.error.HTTPError as error:
            if error.code != 404:
                raise
            records[name] = {**base, "status": 404}
        else:
            meta = describe(data)
            expected = {".jpg": "jpeg", ".jpeg": "jpeg", ".png": "png", ".webp": "webp"}.get(Path(name).suffix.lower())
            if not meta["format"] or meta["format"] != expected:
                records[name] = {**base, "status": "invalid-image", "bytes": len(data)}
            else:
                temporary = out / (name + ".acquiring")
                temporary.write_bytes(data)
                temporary.replace(target)
                records[name] = {**base, **meta}
        write_json(path, records)
    return records


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path, required=True, help="JSON with a 'files' list of filename/source_url")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--permission", required=True, help="access and use evidence recorded with every file")
    args = parser.parse_args()
    rows = json.loads(args.manifest.read_text(encoding="utf-8"))["files"]
    records = fetch_all(rows, args.out, args.permission)
    print(f"{sum('sha256' in r for r in records.values())} stored, "
          f"{sum('status' in r for r in records.values())} unavailable, of {len(rows)}")


if __name__ == "__main__":
    main()
