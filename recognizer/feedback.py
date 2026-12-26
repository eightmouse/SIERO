"""Lists the items the player identified by hand, to find missing artwork and other shortcomings.

    python recognizer/feedback.py <recognition-feedback folder> <frozen folder> <new report.csv> <qualification folder>...

It only reads the corrections and the frozen folder, and runs no recognition. A correction from a page in one of
the qualification folders is left out and only counted. A correction is a hint: look at the cut-out before using it.
The report holds the player's items, so it stays private.
"""
import csv
import hashlib
import json
import sqlite3
import sys
from collections import Counter
from pathlib import Path


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def catalog(frozen):
    db = sqlite3.connect((frozen / "pipeline/out/game.sqlite").as_uri() + "?mode=ro", uri=True)
    return {(kind, str(i)): (name, rarity) for kind in ("weapon", "summon", "character")
            for i, name, rarity in db.execute(f"SELECT id, name, rarity FROM {kind}s")}


def finding(note, pictures, items):
    """The likely reason, from what is known without looking at the cut-out."""
    kind, item = note["item"]["kind"], note["item"]["item_id"]
    if (kind, item) not in items:
        return "not in the recognizer's catalog"
    if items[kind, item][1] != "SSR":
        return "not SSR, outside its scope"
    if note.get("was"):
        return "WRONG MATCH"
    if (kind, item) not in pictures:
        return "no picture in the library"
    context = note.get("context") or {}
    if context.get("outcome") == "too_small":
        return "screenshot too small"
    if "no close picture" in (context.get("reasons") or []):
        return "looks different from its picture"
    return "right picture, held back by a safeguard"


def main(folder, frozen, report, *qualification):
    pages = [f for q in qualification for f in Path(q).rglob("*") if f.suffix.lower() in (".png", ".jpg", ".jpeg", ".webp")]
    if not pages:
        sys.exit("The qualification folders hold no pictures, so their pages can't be left out.")
    kept_back = {digest(f) for f in pages}
    manifest = json.loads((Path(frozen) / "design/recognition/manifest.json").read_text(encoding="utf-8"))["files"]
    pictures = {(x["kind"], x["catalog_id"]) for x in manifest.values() if x["format_group"] == "list-crop"}
    items, counts, rows = catalog(Path(frozen).resolve()), Counter(), []
    for file in sorted(Path(folder).glob("*.json")):
        note, cut = json.loads(file.read_text(encoding="utf-8")), file.with_suffix(".png")
        if len(note["picture"]) != 64:  # not a checksum, so nobody can tell which page it was
            counts["left out: page unknown"] += 1
            continue
        if note["picture"] in kept_back:
            counts["left out: qualification page"] += 1
            continue
        if not cut.is_file() or digest(cut) != note["cut_sha256"]:
            counts["left out: cut-out missing or changed"] += 1
            continue
        kind, item = note["item"]["kind"], note["item"]["item_id"]
        context = note.get("context") or {}
        offered = [c[0] for c in context.get("candidates") or []]
        why = finding(note, pictures, items)
        counts[why] += 1
        rows.append([why, kind, item, items.get((kind, item), ("",))[0], (note.get("was") or {}).get("item_id", ""),
                     offered.index(item) + 1 if item in offered else "", "; ".join(context.get("reasons") or []),
                     context.get("item_width"), (note.get("recognizer") or "")[:8], cut.name])
    with open(report, "x", newline="", encoding="utf-8-sig") as f:
        out = csv.writer(f)
        out.writerow(["finding", "kind", "item_id", "name", "matched_as", "place_in_suggestions", "reasons", "item_width", "recognizer", "cut_out"])
        out.writerows(sorted(rows, key=lambda r: (r[0] != "WRONG MATCH", *map(str, r))))
    for why, n in counts.most_common():
        print(f"{n:4}  {why}")


if __name__ == "__main__":
    if len(sys.argv) < 5:
        sys.exit(__doc__)
    main(*sys.argv[1:])
