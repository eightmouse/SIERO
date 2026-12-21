"""Fetch and parse the public rendered raid pages for hosting, joining and blue-chest honors.

The rendered `Raids:<Template>` page resolves wrapper templates and `#expr` formulas, so it carries the values
the snapshot's raw templates lack. Pages are ordinary public paths (allowed by robots.txt at the 5 s crawl delay,
fetched through PermittedSource). HTML snapshots are kept in an ignored directory and reused, so reruns are free.

The blue-chest sentence is the wiki's own statement of what the two honor figures mean:
  "<pct>% (~<rec>) ... Based on HP alone a minimum <min> honor is required to guarantee a blue chest.
   Typically <rec> honor should be enough to guarantee a blue chest under normal circumstances."
"""

from __future__ import annotations

import argparse
import html
import json
import re
from pathlib import Path

from .raid_info_audit import load_templates
from .source_access import PermittedSource

BASE = "https://gbf.wiki/"
NUM = r"([\d,]+)"
ITEM = re.compile(r"([A-Z][^×,]*?)\s*×\s*(\d+)")


def page_text(markup: str) -> str:
    markup = re.sub(r"<script.*?</script>|<style.*?</style>", "", markup, flags=re.S)
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", markup)))


def items(value: str) -> str:
    """'50 AP, Wind Crystal ×1 Wind Quartz ×1' -> '50 AP, 1× Wind Crystal, 1× Wind Quartz' (pack style)."""
    head, _, tail = value.partition(",")
    found = [f"{n}× {name.strip()}" for name, n in ITEM.findall(tail)]
    return ", ".join([head.strip()] + found) if found else value.strip()


def parse(text: str) -> dict:
    out: dict = {}
    m = re.search(r"Cost to Host:\s*(.*?)\s*(?:Cost to Join:|Unlock:|Participants:|Vice:)", text)
    out["host"] = items(m.group(1)) if m else None
    m = re.search(r"Cost to Join:\s*(.*?)\s*(?:Unlock:|Participants:|Vice:)", text)
    out["join"] = m.group(1).strip() if m else None
    m = re.search(r"Unlock:\s*(.*?)\s*(?:Participants:|Vice:|Elixirs)", text)
    out["unlock"] = m.group(1).strip() if m else None
    m = re.search(r"Participants:\s*(\d+)", text)
    out["players"] = int(m.group(1)) if m else None
    m = re.search(rf"([\d.]+)% \(~{NUM}\) [\d.]+% of total honor is required to guarantee a blue chest\.\s*"
                  rf"Based on HP alone a minimum {NUM} honor is required to guarantee a blue chest\.\s*"
                  rf"Typically {NUM} honor", text)
    if m:
        out.update(blue_pct=f"{m.group(1)}%", honors_rec=int(m.group(2).replace(",", "")),
                   honors_min=int(m.group(3).replace(",", "")))
    else:
        m = re.search(r"([\d.]+)% \(~" + NUM + r"\)[^.]{0,80}blue chest", text)
        out["blue_sentence"] = bool(m)
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, required=True, help="API snapshot (used only for template titles)")
    parser.add_argument("--snapshots", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--fetch", action="store_true")
    parser.add_argument("--only", action="append", help="Template slug to include; repeatable")
    args = parser.parse_args()
    args.snapshots.mkdir(parents=True, exist_ok=True)
    titles = {re.sub(r"[^a-z0-9]+", "-", t.split(":", 1)[-1].lower()).strip("-"): t for t in load_templates(args.cache)}
    access, report = PermittedSource(), {}
    for slug, title in sorted(titles.items()):
        if args.only and slug not in args.only:
            continue
        path = args.snapshots / f"{slug}.html"
        if not path.exists() and args.fetch:
            temporary = path.with_suffix(".part")
            temporary.write_bytes(access.fetch(BASE + title.replace(" ", "_")))
            temporary.replace(path)
        if path.exists():
            report[slug] = {"title": title, **parse(page_text(path.read_text(encoding="utf-8", errors="replace")))}
    args.out.write_text(json.dumps(report, indent=1, ensure_ascii=False), encoding="utf-8")
    print(len(report), "pages parsed")


if __name__ == "__main__":
    main()
