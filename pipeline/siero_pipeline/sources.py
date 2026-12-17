"""Where each weapon, summon and character comes from, as a short list of
sources ("Colossus Omega (Extreme) · Renown Pendant ×2,500 · Arcarum"), for
tooltips that tell new players how to get something."""

from __future__ import annotations

import re

from .build_util import insert_record

_LINK = re.compile(r"\[\[([^\]|]+)(?:\|([^\]]+))?\]\]")


def summarize(obtain_text: str, limit: int = 4) -> str:
    """The places named in the wiki's obtain list, newest wording, no markup."""
    text = obtain_text or ""
    items = re.findall(r'<div class="obtain-list-item">(.*?)</div>\s*(?=<div class="obtain-list-item">|$)', text, re.S) or re.split(r"<br\s*/?>|</div>", text)
    out: list[str] = []
    for item in items:
        # drop the hover cards (they repeat the place) and file links
        item = re.sub(r'<span class="tooltiptext".*?</span></span>', " ", item, flags=re.S)
        links = [(t, d) for t, d in _LINK.findall(item) if not t.lower().startswith(("file:", "image:"))]
        if not links:
            continue
        target, shown = links[-1]
        name = (shown or target).split("#")[0].strip()
        if re.fullmatch(r"\d+(\s*\(.*\))?", name):  # chapter numbers, not places
            name = target.split("#")[0].strip()
        amount = re.search(r"×\s*([\d,]+)", item)
        if amount:
            name += f" ×{amount.group(1)}"
        if name and name not in out:
            out.append(name)
    return " · ".join(out[:limit]) + (" · …" if len(out) > limit else "")


def write(db, wiki) -> int:
    n = 0
    for kind, table in (("weapon", "weapons"), ("summon", "summons"), ("character", "characters")):
        for r in wiki.cargo(table, ["id", "obtain_text"]):
            s = summarize(r.get("obtain_text") or "")
            if r.get("id") and s and "_" not in r["id"]:
                insert_record(db, "sources", (kind, r["id"], s), replace=True)
                n += 1
    return n
