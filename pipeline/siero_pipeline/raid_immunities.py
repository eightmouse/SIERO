"""Which debuffs of the composition facts the bosses of a raid are immune to, from the saved raid pages.

A row of its own (`raid_immunities` in `meta`), not a field of the facts: older apps refuse facts with
a field they don't know and ignore a row they don't know. Only the page's resistance icons are read.
Unknown is never immune.
"""
from __future__ import annotations

import json
import re
from html.parser import HTMLParser
from pathlib import Path

KEY = "raid_immunities"
VERSION = 1
VOID = {"area", "br", "col", "hr", "img", "input", "link", "meta", "source", "wbr"}
BLOCKS = {"p", "div", "li", "ul", "ol", "dl", "dd", "dt", "tr", "table", "br", "hr"}
# The page's resistance names that are surely the statuses of the facts. Stone and Accuracy Lowered
# are not Petrified and Blind.
NAMES = {"ATK Down": "atk down", "DEF Down": "def down", "DA Down": "da down", "TA Down": "ta down",
         "Debuff Resistance": "debuff res. down", "Blind": "blind", "Foxflame": "foxflame",
         "Petrified": "petrified"}
STATES = {"ok": "not_immune", "immune": "immune", "varies": "varies"}


class Node:
    def __init__(self, tag, attrs=None, parent=None):
        self.tag, self.attrs, self.parent, self.children = tag, dict(attrs or {}), parent, []

    @property
    def classes(self):
        return (self.attrs.get("class") or "").split()

    def walk(self):
        yield self
        for child in self.children:
            if isinstance(child, Node):
                yield from child.walk()

    def find(self, test):
        return [n for n in self.walk() if test(n)]

    def elements(self, *tags):
        return [c for c in self.children if isinstance(c, Node) and (not tags or c.tag in tags)]

    def text(self, breaks=False) -> str:
        """The visible words. Tooltips are help text, not part of what the page states here."""
        parts = []

        def visit(node):
            if isinstance(node, str):
                parts.append(node)
                return
            if "tooltiptext" in node.classes or node.tag in ("script", "style", "picture"):
                return
            if breaks and node.tag in BLOCKS:
                parts.append("\n")
            for child in node.children:
                visit(child)
            if breaks and node.tag in BLOCKS:
                parts.append("\n")

        visit(self)
        joined = "".join(parts).replace("\xa0", " ")
        if not breaks:
            return re.sub(r"\s+", " ", joined).strip()
        return "\n".join(line for line in (re.sub(r"[^\S\n]+", " ", part).strip() for part in joined.split("\n")) if line)


class Tree(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = self.here = Node("root")

    def handle_starttag(self, tag, attrs):
        node = Node(tag, attrs, self.here)
        self.here.children.append(node)
        if tag not in VOID:
            self.here = node

    def handle_startendtag(self, tag, attrs):
        self.here.children.append(Node(tag, attrs, self.here))

    def handle_endtag(self, tag):
        node = self.here
        while node.parent is not None and node.tag != tag:
            node = node.parent
        if node.parent is not None:
            self.here = node.parent

    def handle_data(self, data):
        self.here.children.append(data)


def parse_tree(markup: str) -> Node:
    tree = Tree()
    tree.feed(markup)
    tree.close()
    return tree.root


def rows_of(table: Node) -> list[Node]:
    return [row for part in table.elements("tbody", "thead", "tr") for row in ([part] if part.tag == "tr" else part.elements("tr"))]


def states_of(row: Node) -> dict[str, str]:
    out = {}
    for span in row.find(lambda n: "battle-resist--debuff" in n.classes):
        state = next((c.rsplit("-", 1)[1] for c in span.classes if c.startswith("battle-resist--debuff--resist-")), "")
        link = next((n for n in span.walk() if n.tag == "a" and n.attrs.get("title")), None)
        if link is not None and link.attrs["title"] in NAMES:
            out[NAMES[link.attrs["title"]]] = STATES.get(state, "unknown")
    return out


def bosses(markup: str) -> list[dict]:
    """The boss of each phase with its resistance icons: one entry per block of the page's enemy table."""
    out: list[dict] = []
    tables = parse_tree(markup).find(lambda n: n.tag == "table" and any(
        cell.tag == "th" and cell.text() == "Special Attacks" for row in rows_of(n) for cell in row.elements("th")))
    for table in tables:
        label, pending, states, seen = "", None, {}, set()
        for row in rows_of(table):
            cells = row.elements("td")
            if any(c.text() == "Special Attacks" for c in row.elements("th")):
                if pending:
                    out.append({**pending, "states": states})
                    pending = None
            elif row.find(lambda n: any(c.startswith("battle-resist") for c in n.classes)):
                states = states_of(row)
            elif len(cells) in (5, 6):
                if len(cells) == 6:
                    label = cells[0].text()
                # Some pages name the phase too: "Phase 1: Analysis".
                phase = re.match(r"Phase (\d+)\b", label)
                boss = (label or "?") not in seen and (label == "Boss" or bool(phase))
                seen.add(label or "?")
                pending = {"phase": int(phase[1]) if phase else None, "name": cells[-5].text()} if boss else None
                states = {}
    return out


def summary(phases: list[dict]) -> dict:
    """`immune`: stated for a phase of the boss and nothing says otherwise. `varies`: they disagree."""
    immune, varies = [], []
    for name in sorted({name for phase in phases for name in phase["states"]}):
        stated = {phase["states"].get(name) for phase in phases} - {None, "unknown"}
        if stated == {"immune"}:
            immune.append(name)
        elif "varies" in stated or stated == {"immune", "not_immune"}:
            varies.append(name)
    return {"immune": immune, "varies": varies, "phases": phases}


def asks_for_debuffs(raid: dict) -> bool:
    return bool(raid.get("debuffs")) or (raid.get("window") or {}).get("focus") == "debuff"


def embed(db, pages: Path, raids: dict, built_at: str) -> dict:
    """`raids` are the composition facts' raids; only those that ask for debuffs are read."""
    found = {}
    for rid, raid in sorted(raids.items()):
        page = pages / f"{rid}.html"
        if asks_for_debuffs(raid) and page.is_file():
            found[rid] = summary(bosses(page.read_text(encoding="utf-8")))
    row = {"version": VERSION, "built_at": built_at, "raids": found}
    db.execute("INSERT INTO meta VALUES (?, ?)", (KEY, json.dumps(row, ensure_ascii=False, sort_keys=True)))
    return {rid: {"immune": r["immune"], "varies": r["varies"]} for rid, r in found.items()}
