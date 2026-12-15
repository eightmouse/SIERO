"""What players wrote about each character: the wiki's "<Character>/Strategy" and
"<Character>/Strategy/Ratings" pages.

Kept: the role line ("Role: Attacker/Debuffer/Support"), the reasons in plain words,
the overview and how-to-play text, the synergy lists (classes, characters, weapons
that work with them) and the ratings per use (grind, full auto, high-level).

The ratings are opinions and can be inflated by a single skill, a passive or the
character's weapon, so they are kept as a weak hint only; the roles, reasons and
synergies are what the engine learns from.
"""

from __future__ import annotations

import json
import re

from .build_util import clean
from .references import _blocks, _named, _top_fields

ROLE_LINE = re.compile(r"Role\s*:\s*([^\n*<]+)", re.I)


def _text(v: str | None) -> str:
    v = re.sub(r"\{\{ItmGSI\|title=([^|}]+)[^{}]*\}\}", r"\1", v or "", flags=re.I)
    return (clean(_named(v)) or "").strip()


def _sections(page: str) -> dict[str, str]:
    """Top-level and sub sections: lower-case heading -> its text (up to the next heading)."""
    out: dict[str, str] = {}
    parts = re.split(r"^(=+)\s*(.*?)\s*\1\s*$", page, flags=re.M)
    for i in range(1, len(parts) - 2, 3):
        out[parts[i + 1].strip().lower()] = parts[i + 2]
    return out


def _names(v: str) -> list[str]:
    """Things a synergy list links to: {{itm|X}}, {{ItmGSI|title=X|...}}, [[X]], {{ClassSkill|X}}."""
    found = re.findall(r"\{\{itm\|([^|}]+)", v, re.I)
    found += re.findall(r"\{\{ItmGSI\|title=([^|}]+)", v, re.I)
    found += re.findall(r"\{\{(?:ClassSkill|WeaponSkill|SummonAura)\|([^|}]+)", v, re.I)
    found += [x for x in re.findall(r"\[\[([^|\]#]+)", v) if not x.lower().startswith(("file:", "category:"))]
    return list(dict.fromkeys(n.strip() for n in found if n.strip()))


def parse_ratings(page: str) -> dict:
    """{{CharacterTier2 ...}}: role, reasons and ratings."""
    blocks = _blocks(page, "CharacterTier2")
    if not blocks:
        return {}
    f = _top_fields(blocks[0])
    reasons_raw = f.get("reasons") or ""
    roles = []
    m = ROLE_LINE.search(reasons_raw) or ROLE_LINE.search(f.get("kg_roles") or "")
    if m:
        roles = [r.strip().lower() for r in re.split(r"[/,&]| and ", m.group(1)) if r.strip()]
    ratings = {k: f[k].strip() for k in ("gw_rating", "gw_rating_grind", "gw_rating_fa", "gw_rating_hl",
                                        "kg_rating", "kg_rating_grind", "kg_rating_fa", "kg_rating_hl") if (f.get(k) or "").strip()}
    reasons = [_text(line) for line in re.split(r"\n\s*\*+", "\n" + reasons_raw) if _text(line)]
    return {"roles": roles, "reasons": reasons, "ratings": ratings}


def parse_strategy(page: str) -> dict:
    """Overview, how to play, priorities and synergy lists."""
    s = _sections(page)
    synergy = {}
    for key in ("classes", "characters", "weapons", "summons"):
        if key in s:
            synergy[key] = _names(s[key])
    return {
        "overview": _text(s.get("overview")),
        "how_to_play": _text(s.get("how to play")),
        "priorities": _text(s.get("priorities")),
        "synergy": synergy,
        "stub": "{{StrategyStub" in page,
    }


def write(db, wiki) -> int:
    """Fills character_strategy from the strategy and ratings pages. Returns characters written."""
    rows = wiki.cargo("characters", ["_pageName=page", "id", "rarity"])
    ids = {r["page"]: r["id"] for r in rows if (r.get("rarity") or "").upper() in {"SSR", "SR"} and r.get("page") and r.get("id")}
    pages = sorted(ids)
    texts = wiki.wikitext([f"{p}/Strategy" for p in pages] + [f"{p}/Strategy/Ratings" for p in pages])
    known = {r[0] for r in db.execute("SELECT id FROM characters")}
    n = 0
    for p in pages:
        cid = ids[p]
        if cid not in known:
            continue
        rat = parse_ratings(texts.get(f"{p}/Strategy/Ratings", "")) or parse_ratings(texts.get(f"{p}/Strategy", ""))
        st = parse_strategy(texts[f"{p}/Strategy"]) if f"{p}/Strategy" in texts else {}
        if not rat and not st:
            continue
        db.execute(
            "INSERT OR IGNORE INTO character_strategy (character_id, roles, reasons, ratings, overview, how_to_play, priorities, synergy, stub)"
            " VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (cid, json.dumps(rat.get("roles", [])), "\n".join(rat.get("reasons", [])), json.dumps(rat.get("ratings", {})),
             st.get("overview", ""), st.get("how_to_play", ""), st.get("priorities", ""), json.dumps(st.get("synergy", {})),
             int(bool(st.get("stub")))),
        )
        n += 1
    return n
