"""Weapon skill values from gbf.wiki's skill templates.

Each "Template:Weapon Skills/<Name>" page holds value tables. Every row lists
the skill icons it applies to (with `*` standing for the element digit), the
skill size, the stats it changes, and its value at a few skill levels:

    ! {{WeaponSkillIconLink|icon=ws_skill_atk_m_*_3.png|...}}
    ! class="wsmod-tier" | Big
    ! class="wsmod-stat" rowspan="3" | {{Label|Omega Might}}
    | 6.0% || 15.0% || 18.0% || 20.0%

A weapon's own skill carries its icon (for example Ws_skill_atk_m_1_3.png), so
matching the icon against these patterns gives the skill's numbers.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field

_ICON = re.compile(r"icon=([^|}\s]+\.png)", re.I)
_LABEL = re.compile(r"\{\{Label\|([^}|]+)", re.I)
_LEVELS = re.compile(r"^!\s*1\s*!!(.*)$", re.M)
_SPAN = re.compile(r'wsmod-icon"[^|\n]*rowspan\s*=\s*"(\d+)"')
# References and comments aren't published text, and their digits aren't values.
_REF = re.compile(r"<!--.*?-->|<ref[^>]*/>|<ref[^>]*>.*?</ref>", re.S)
# The layout attributes in front of a cell: style="font-size: 1.3em;" | 12.0
_ATTRS = re.compile(r'^\s*(?:[\w-]+\s*=\s*"[^"]*"\s*;?\s*)+\|')
_PLAIN = re.compile(r"[+-]?(?:\d[\d,]*)?\.?\d+\s*%?")


@dataclass
class SkillRow:
    skill: str                 # template name, e.g. "Might"
    table: str                 # table title, e.g. "Normal & Omega"
    icons: list[str]           # lower-case icon patterns with `*` for the element digit
    tier: str                  # "Small", "Big II", ...
    labels: list[str]          # stat labels, e.g. ["Omega Might"] or ["Might", "HP"]
    levels: list[int]          # skill levels the values are given at
    values: list[float | None] # one per level; None where unknown
    unit: str = "%"            # "%" for percentages, "" for flat numbers
    also: list[SkillRow] = field(default_factory=list)  # further stats sharing the icon cell
    at_hp: int | None = None   # the only HP percentage the values are published for

    def patterns(self) -> list[re.Pattern]:
        return [re.compile("^" + re.escape(i).replace(r"\*", r"\d") + "$") for i in self.icons]


def _number(cell: str) -> tuple[float | None, str]:
    cell = re.sub(r"\{\{verify\|([^}]*)\}\}", r"\1", cell, flags=re.I)
    while (bare := re.sub(r"\{\{[^{}]*\}\}", "", cell)) != cell:
        cell = bare
    cell = cell.replace("'''", "").strip()
    if not _PLAIN.fullmatch(cell):  # a cell that says anything else than one number is no value
        return None, ""
    return float(cell.replace(",", "").rstrip("% ")), "%" if "%" in cell else ""


def _cells(line: str) -> list[tuple[float | None, str]]:
    """The values of one table line. A cell spanning columns states its value for each."""
    out = []
    for cell in line[1:].split("||"):
        attributes = _ATTRS.match(cell)
        span = 1
        if attributes:
            cell = cell[attributes.end():]
            width = re.search(r'colspan\s*=\s*"(\d+)"', attributes.group(0))
            span = int(width.group(1)) if width else 1
        out += [_number(cell)] * span
    return out


def _values(chunk: str, levels: list[int]) -> tuple[list[float | None], str] | None:
    """(value per level, unit) of one table row."""
    lines = [l for l in chunk.splitlines() if l.startswith("|") and not l.startswith(("|-", "|}"))]
    if not lines:
        return None
    parsed = [v for l in lines for v in _cells(l)][: len(levels)]
    values = [v for v, _ in parsed] + [None] * (len(levels) - len(parsed))
    return values, next((u for _, u in parsed if u), "")


def parse_template(name: str, wikitext: str) -> list[SkillRow]:
    """All value rows in one skill template."""
    text = _REF.sub("", wikitext)
    rows: list[SkillRow] = []
    for table in re.findall(r"\{\|(.*?)\n\|\}", text, re.S):
        if "wsmod" not in table:
            continue
        title_m = re.search(r'wsmod-title"\s*\|\s*(.*)', table)
        title = re.sub(r"\{\{icon\|[^}]*\}\}", "", title_m.group(1)).strip() if title_m else ""
        lv_m = _LEVELS.search(table)
        if not lv_m:
            continue
        levels = [1] + [int(x) for x in re.findall(r"\d+", lv_m.group(1))]
        labels: list[str] = []
        held, spanned = None, 0  # the row whose icon cell covers the rows below it
        for chunk in table.split("\n|-")[1:]:
            icons = [i.lower() for i in _ICON.findall(chunk)]
            if not icons:
                if spanned > 0:
                    spanned -= 1
                    if "wsmod-stat" in chunk:
                        stat_line = chunk[chunk.index("wsmod-stat"):].split("\n", 1)[0]
                        found = _values(chunk, levels)
                        if found:
                            scope = re.search(r"\(At (\d+)% HP\)", stat_line)
                            held.also.append(SkillRow(name, title, held.icons, held.tier,
                                                      [l.strip() for l in _LABEL.findall(stat_line)], levels, *found,
                                                      at_hp=int(scope.group(1)) if scope else None))
                continue
            tier_m = re.search(r'wsmod-tier"[^|\n]*\|\s*([^\n{<]*)', chunk)
            tier = tier_m.group(1).strip() if tier_m else ""
            if "wsmod-stat" in chunk:
                stat_line = chunk[chunk.index("wsmod-stat"):].split("\n", 1)[0]
                labels = [l.strip() for l in _LABEL.findall(stat_line)] or labels
            found = _values(chunk, levels)
            if not found:
                held, spanned = None, 0
                continue
            held = SkillRow(name, title, icons, tier, list(labels), levels, *found)
            span = _SPAN.search(chunk)
            spanned = int(span.group(1)) - 1 if span else 0
            rows.append(held)
    _shared_formula(text, rows)
    rows.extend(_coefficient_tables(name, text))
    return rows


def _shared_formula(text: str, rows: list[SkillRow]) -> None:
    """A Stamina cell that only points to a table (Verve): the published table computes every
    cell from one Stamina coefficient, and the page says the boost is identical to Stamina's."""
    if "identical to [[#Stamina|Stamina]]" not in text:
        return
    used = set(re.findall(r"\{\{\s*#var:\s*hp_ratio\s*\}\}\s*/\s*\((\d+\.\d+)\s*-\s*\d+\)\)\^2\.9", text))
    if len(used) != 1:
        return
    for row in rows:
        for other in row.also:
            if other.labels == ["Stamina"] and not any(other.values):
                other.levels, other.values, other.unit = [0], [float(used.pop())], "coef"
                return


def _coefficient_tables(name: str, text: str) -> list[SkillRow]:
    """Formula skills (Stamina and similar) list one coefficient per skill size
    in a transposed table: a header row of icons, then a "Coefficient" row."""
    rows: list[SkillRow] = []
    for table in re.findall(r"\{\|(.*?)\n\|\}", text, re.S):
        if "wsmod" in table or "Coefficient" not in table:
            continue
        parts = table.split("\n|-")
        icon_part = next((p for p in parts if _ICON.search(p)), "")
        icons = [i.lower() for i in _ICON.findall(icon_part)]
        tiers_part = parts[parts.index(icon_part) + 1] if icon_part in parts and parts.index(icon_part) + 1 < len(parts) else ""
        tiers = [re.sub(r"\[\[[^|\]]*\|([^\]]*)\]\]", r"\1", t).strip() for t in re.findall(r"^!([^\n]*)", tiers_part, re.M)]
        coef_part = next((p for p in parts if "Coefficient" in p), "")
        coefs = [_cells(l)[0][0] for l in coef_part.splitlines() if l.startswith("|") and not l.startswith(("|-", "|}"))]
        for i, icon in enumerate(icons):
            if i < len(coefs) and coefs[i] is not None:
                rows.append(SkillRow(name, "formula", [icon], tiers[i] if i < len(tiers) else "", [name], [0], [coefs[i]], "coef"))
    return rows


@dataclass
class SkillIndex:
    rows: list[SkillRow] = field(default_factory=list)

    def __post_init__(self):
        self._compiled = [(r, r.patterns()) for r in self.rows]

    def match(self, icon: str | None) -> SkillRow | None:
        """The value row for a weapon skill's icon, if any."""
        return next(iter(self.matches(icon)), None)

    def matches(self, icon: str | None) -> list[SkillRow]:
        """Every value row whose icon patterns take this icon, in source order."""
        if not icon:
            return []
        icon = icon.strip().lower().replace(" ", "_")
        return [row for row, pats in self._compiled if any(p.match(icon) for p in pats)]


def value_at(row: SkillRow, level: int) -> float | None:
    """Value at a skill level, interpolating linearly between known points."""
    pts = [(l, v) for l, v in zip(row.levels, row.values) if v is not None]
    if not pts:
        return None
    if level <= pts[0][0]:
        return pts[0][1]
    for (l1, v1), (l2, v2) in zip(pts, pts[1:]):
        if l1 <= level <= l2:
            return v1 + (v2 - v1) * (level - l1) / (l2 - l1)
    return pts[-1][1] if level >= pts[-1][0] else None


def parse_level_table(name: str, wikitext: str) -> list[SkillRow]:
    """WpnSkill<Name> templates: a "Skill Level" header with stat labels, then one
    row per level, for example

        !Skill Level!!{{Label|DMG Cap}}
        |-
        !1
        |3.0%
    """
    text = _REF.sub("", wikitext)
    rows: list[SkillRow] = []
    for table in re.findall(r"\{\|(.*?)\n\|\}", text, re.S):
        head = re.search(r"Skill Level\s*!!(.*)", table)
        if not head:
            continue
        labels = [l.strip() for l in _LABEL.findall(head.group(1))]
        if not labels:
            continue
        levels, cols = [], [[] for _ in labels]
        for chunk in table.split("\n|-")[1:]:
            lv = re.search(r"^!\s*(\d+)\s*$", chunk.strip().split("\n")[0].strip())
            if not lv:
                continue
            cells = [v for l in chunk.splitlines() if l.startswith("|") and not l.startswith(("|-", "|}")) for v, _ in _cells(l)]
            levels.append(int(lv.group(1)))
            for i in range(len(labels)):
                cols[i].append(cells[i] if i < len(cells) else None)
        if not levels:
            continue
        cap = re.search(r"maximum of (\d+(?:\.\d+)?)%", text)
        for label, values in zip(labels, cols):
            row = SkillRow(name, "level", [], "", [label], levels, values, "%")
            if cap:
                row.tier = f"cap {cap.group(1)}"
            rows.append(row)
    return rows

