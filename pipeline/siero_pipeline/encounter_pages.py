"""Conditions, triggers and immunities of the bosses, read from the saved rendered raid pages.

The contract is docs/encounter-needs.md. Explanation only: nothing here is read by the ranking.
Strategy sections are community advice and are never read.
"""
from __future__ import annotations

import re
from html.parser import HTMLParser

VOID = {"area", "br", "col", "hr", "img", "input", "link", "meta", "source", "wbr"}
BLOCKS = {"p", "div", "li", "ul", "ol", "dl", "dd", "dt", "tr", "table", "br", "hr"}
BEFORE_ACTION = "before the foe's next action"


ALIASES = {"blinded": "Blind", "charmed": "Charm", "paralysis": "Paralyzed", "poison": "Poisoned", "burn": "Burned",
           "double attack rate lowered": "DA Down", "triple attack rate lowered": "TA Down",
           "debuff resistance": "Debuff Resistance Lowered"}


def status_name(name: str) -> str:
    """One name for a status, so that immunities, goals and gives match. Levels and removal notes are
    dropped. A stackable or damage taken status stays its own."""
    def keep(match: re.Match) -> str:
        parts = [p.strip() for p in match[1].split("/")
                 if not re.fullmatch(r"\s*(?:can't be [\w ]+|unremovable|local|global)\s*", p, re.I)]
        return f" ({' / '.join(parts)})" if parts else ""
    name = re.sub(r"\s*\(([^()]*)\)", keep, name).strip()
    name = re.sub(r"\s+\d+$", "", name)
    name = re.sub(r"\b(ATK|DEF) Lowered\b", r"\1 Down", name)
    # An element "Lowered" is that element's defence; its own label says so.
    name = re.sub(r"^(Fire|Water|Earth|Wind|Light|Dark) Lowered\b", r"\1 DEF Down", name)
    base, note = re.match(r"(.*?)( \(.*)?$", name).groups()
    return ALIASES.get(base.lower(), base) + (note or "")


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


def number(text: str) -> int:
    return int(text.replace(",", ""))


N = r"([\d,]+)"
MORE = r"(?: or more)?"
GOALS = [
    (rf"hit the foe {N}{MORE} times with normal attacks?(?: damage)?", "normal_hits"),
    (rf"hit the foe {N}{MORE} times with (?:damage )?skills?(?: damage)?", "skill_hits"),
    (rf"hit (?:the foe |foe )?{N}{MORE} times", "hit_count"),
    (rf"deal triple attacks {N}{MORE} times", "multiattack_count"),
    (rf"deal {N}{MORE} (?:c\.a\.|charge attack) (?:dmg|damage)", "ca_damage"),
    (rf"deal {N}{MORE} skill (?:dmg|damage)", "skill_damage"),
    (rf"deal {N}{MORE} (?:dmg|damage)", "damage"),
    (rf"(?:activate a charge attack|charge attack) {N}{MORE} times", "ca_count"),
    (rf"(?:activate )?(?:a )?{N}-chain (?:chain )?burst(?: or higher)?", "chain_burst"),
    (r"activate a fated chain", "fated_chain"),
    (rf"(?:land|inflict) {N}{MORE} debuffs", "debuffs_landed"),
    (rf"debuff {N}{MORE} times", "debuffs_landed"),
    (rf"triple attack {N}{MORE} times", "multiattack_count"),
    (rf"(?:use a )?buff-removing effect {N}{MORE} times", "dispel"),
    (r"use a buff-removing effect", "dispel"),
    (rf"(?:use a )?buff-removing effect 1 time", "dispel"),
    (rf"(?:use a )?buff-removing effect {N} times?", "dispel"),
    (rf"dispel {N}{MORE} times", "dispel"),
    (rf"deal {N}{MORE} hits", "hit_count"),
    (rf"remove {N}{MORE} buffs?", "dispel"),
]
ONE_HIT = re.compile(rf"deal {N}{MORE} (?:(skill|c\.a\.|charge attack|normal attack) )?(?:dmg|damage) in one hit {N} times")
SKILL_USE = re.compile(rf"use (?:a )?(damage|debuff|buff|healing)? ?skills? {N}{MORE} times|use {N}{MORE} (damage|debuff|buff|healing)? ?skills")


def goal(line: str) -> dict | None:
    """One stated goal. Anything that isn't wholly understood is left to the text."""
    text = line.strip().rstrip(".").lower().replace("’", "'")
    plain = re.fullmatch(rf"deal {N}{MORE} plain (?:dmg|damage)", text)
    if plain:
        return {"kind": "damage", "amount": number(plain[1]), "channel": "plain"}
    with_skills = re.fullmatch(rf"deal {N}{MORE} (?:dmg|damage) with skills", text)
    if with_skills:
        return {"kind": "skill_damage", "amount": number(with_skills[1])}
    one = ONE_HIT.fullmatch(text)
    if one:
        out = {"kind": "one_hit_damage", "amount": number(one[1]), "times": number(one[3])}
        if one[2]:
            out["channel"] = {"c.a.": "ca", "charge attack": "ca", "normal attack": "normal", "skill": "skill"}[one[2]]
        return out
    use = SKILL_USE.fullmatch(text)
    if use:
        out = {"kind": "skill_use", "amount": number(use[2] or use[3])}
        if use[1] or use[4]:
            out["skill"] = use[1] or use[4]
        return out
    for pattern, kind in GOALS:
        match = re.fullmatch(pattern, text)
        if match:
            out = {"kind": kind}
            if match.groups():
                out["amount"] = number(match[1])
            return out
    status = re.fullmatch(r"inflict ([a-z][a-z .\-()']+?)", text)
    if status and "debuff" not in status[1]:
        return {"kind": "specific_debuff", "status": status_name(line.strip().rstrip(".")[len("inflict "):])}
    return None


def condition(lines: list[str], within: str) -> dict:
    """The lines of one CANCEL entry, as goals and the way they combine."""
    goals, combine, understood = [], None, True
    # "Triple Attack 18 times or" followed by the other goal on its own line.
    either_lines = len(lines) > 1 and all(re.search(r"\sor$", line, re.I) for line in lines[:-1])
    for line in (re.sub(r"\s+or$", "", line, flags=re.I) for line in lines):
        either = re.fullmatch(r"(.*?)\s+or after (\d+) turns?\.?", line, re.I)
        if either:
            first = goal(either[1])
            found = [first, {"kind": "turns", "amount": int(either[2])}]
            combine, understood = "any", understood and first is not None
        else:
            found = [goal(line)]
            understood = understood and found[0] is not None
        goals.extend(g for g in found if g)
    if len(lines) > 1:
        combine = "any" if either_lines else "not_stated"
    text = " / ".join(lines)
    if re.search(r"(?:in one|within 1|within one|in 1) turn", text, re.I):
        within = "one_turn"
    if not understood or not lines:
        # Nothing may look complete when a part of it wasn't understood.
        return {"state": "not_calculated", "within": within, "combine": "not_stated", "goals": [], "text": text}
    return {"state": "present", "within": within, "combine": combine or "any", "goals": goals, "text": text}


def lines_of(node: Node) -> list[str]:
    return [line for line in node.text(breaks=True).split("\n") if line.strip(" .")]


def is_marker(node: Node) -> bool:
    return "text-color--aura2" in node.classes and node.text() == "CANCEL"


def cancel_of(marker: Node) -> tuple[list[str], str]:
    """The condition after a CANCEL marker: the first italic text in the nearest block that has one."""
    node = marker
    while node.parent is not None:
        node = node.parent
        order = list(node.walk())
        after = order[order.index(marker) + 1:]
        italic = next((n for n in after if n.tag == "i"), None)
        if italic is not None:
            stated = any(n.tag == "span" and BEFORE_ACTION in "".join(c for c in n.walk() for c in c.children if isinstance(c, str))
                         for n in node.walk())
            return lines_of(italic), "before_next_action" if stated else "not_stated"
        if node.tag in ("dd", "li", "td"):
            # Some pages write the condition as plain words after the mark.
            after = re.split(r"\bCANCEL\b", node.text(breaks=True), maxsplit=1)
            stated = "next action" in node.text()
            return ([line for line in after[-1].split("\n") if line.strip(" .")] if len(after) == 2 else [],
                    "before_next_action" if stated else "not_stated")
    return [], "not_stated"


def has_omen_icon(node: Node) -> bool:
    return any("_Omen" in (n.attrs.get("href", "") + n.attrs.get("src", "")) for n in node.walk())


def special_header(node: Node) -> dict | None:
    bold = next((n for n in node.walk() if n.tag == "b"), None)
    if bold is None or not bold.text() or bold.text() == "CANCEL":
        return None
    marks = [n for n in node.walk() if any(c.startswith("text-color--cb-") for c in n.classes)]
    types = [c.rsplit("-", 1)[1].upper() for n in marks for c in n.classes if c.startswith("text-color--cb-")]
    tr = " ".join(n.text() for n in marks if "text-color--cb-tr" in n.classes)
    omen = has_omen_icon(node)
    if not marks and not omen:
        return None
    return {"name": bold.text(), "types": types, "omen": omen,
            "percents": [int(p) for p in re.findall(r"(\d+)\s*%", tr)]}


def specials_of(column: Node, notes: Node) -> tuple[list[dict], int, int]:
    """Specials with their conditions, and how many CANCEL marks the two columns hold and were placed."""
    specials: list[dict] = []
    total = placed = 0
    current = None
    for block in column.elements():
        header = special_header(block) if block.tag in ("p", "ul") else None
        if header:
            current = dict(header, cancels=[])
            specials.append(current)
        for marker in block.find(is_marker):
            total += 1
            if current:
                current["cancels"].append(cancel_of(marker))
                placed += 1
    # Some pages list omens among the notes, each with its own bold name.
    current = None
    for node in notes.walk():
        if node.tag == "b" and has_omen_icon(node):
            current = next((s for s in specials if s["name"] == node.text()), None)
            if current is None:
                current = {"name": node.text(), "types": [], "omen": True, "percents": [], "cancels": []}
                specials.append(current)
        elif is_marker(node):
            total += 1
            if current:
                current["cancels"].append(cancel_of(node))
                placed += 1
    return specials, total, placed


TRIGGER = re.compile(r"(\d+)%(?:\s*[－～~\-–]\s*(\d+)%)?\s*(?:HP )?trigger:?", re.I)


def note_triggers(notes: Node, names: list[str]) -> list[tuple[dict, str]]:
    """'70% Trigger' followed by 'Readies Thueban.'; also what the page ties to the start of the battle."""
    found, at = [], None
    for line in notes.text(breaks=True).split("\n"):
        trigger = TRIGGER.fullmatch(line.strip())
        if trigger:
            high, low = int(trigger[1]), trigger[2]
            at = {"kind": "hp_range", "from": high, "to": int(low)} if low else {"kind": "hp_pct", "value": high}
            continue
        if re.match(r"(?:upon entering|at the start of|starts battle)", line, re.I):
            at = {"kind": "battle_start"}
        verb = re.match(r"(?:readies|casts|uses|unleashes)\b(.*)", line, re.I)
        if at and verb:
            for name in sorted(names, key=len, reverse=True):
                if re.search(rf"(?<![\w]){re.escape(name)}(?![\w])", verb[1]):
                    found.append((at, name))
                    verb = re.match("(.*)", verb[1].replace(name, ""))
        elif not verb:
            at = None
    return found


STANDING_HITS = re.compile(rf"after taking {N}{MORE} hits of {N} dmg")
STANDING = [
    (rf"after taking skill dmg {N}{MORE} times", [("skill_hits", 1)], "any"),
    (rf"after taking {N} hits of normal attack dmg or {N} hits of skill dmg", [("normal_hits", 1), ("skill_hits", 2)], "any"),
    (rf"after being inflicted with debuffs {N} times", [("debuffs_landed", 1)], "any"),
    (rf"after taking {N} or more buff-removing effects", [("dispel", 1)], "any"),
    (rf"after allies use charge attacks {N} times or dmg skills {N} times", [("ca_count", 1), ("skill_use", 2)], "any"),
]


def standing_of(notes: Node) -> tuple[list[dict], list[str]]:
    """Conditions that are always open: a one turn goal whose result weakens the foe's own effect.

    Returns them, and every other one turn clause, so that a reader of the build can check none was
    a goal. A clause that punishes the party is not one."""
    out, other = [], []
    for bold in notes.find(lambda n: n.tag == "b"):
        clause = bold.text().rstrip(":")
        if not re.match(r"(?:after|upon|when|if)\b.*(?:within 1 turn|within one turn|in one turn)$", clause, re.I):
            continue
        holder = bold.parent
        effect = holder.text().lower() if holder is not None else ""
        if holder is not None and holder.tag == "li" and holder.parent.tag == "ul":
            # The result stands in the list after the heading's own.
            after = holder.parent.parent.elements()
            after = after[after.index(holder.parent) + 1:][:1]
            effect += " " + " ".join(node.text().lower() for node in after if node.tag == "dl")
        if not re.search(r"lvl (?:lowers|is lowered) by|lowers by \d|is removed from the foe|foe loses", effect):
            other.append(clause)
            continue
        base = re.sub(r" (?:within 1 turn|within one turn|in one turn)$", "", clause, flags=re.I).lower()
        hits = STANDING_HITS.fullmatch(base)
        if hits:
            out.append({"state": "present", "within": "one_turn", "combine": "any", "text": clause,
                        "goals": [{"kind": "one_hit_damage", "amount": number(hits[2]), "times": number(hits[1])}]})
            continue
        for pattern, goals, combine in STANDING:
            match = re.fullmatch(pattern, base)
            if match:
                made = [{"kind": kind, "amount": number(match[group])} for kind, group in goals]
                for item in made:
                    if item["kind"] == "skill_use":
                        item["skill"] = "damage"
                out.append({"state": "present", "within": "one_turn", "combine": combine, "goals": made, "text": clause})
                break
        else:
            out.append({"state": "not_calculated", "within": "one_turn", "combine": "not_stated", "goals": [], "text": clause})
    return out, other


IMMUNITY = {"ok": "not_immune", "immune": "immune", "varies": "varies"}


def immunities_of(row: Node) -> list[dict]:
    out = []
    for span in row.find(lambda n: "battle-resist--debuff" in n.classes):
        state = next((c.rsplit("-", 1)[1] for c in span.classes if c.startswith("battle-resist--debuff--resist-")), "")
        link = next((n for n in span.walk() if n.tag == "a" and n.attrs.get("title")), None)
        if link is not None:
            out.append({"effect": status_name(link.attrs["title"]), "state": IMMUNITY.get(state, "unknown")})
    return out


def rows_of(table: Node) -> list[Node]:
    return [row for part in table.elements("tbody", "thead", "tr") for row in ([part] if part.tag == "tr" else part.elements("tr"))]


def enemies(markup: str, raid: str) -> tuple[list[dict], dict]:
    root = parse_tree(markup)
    total = len(root.find(is_marker))
    out: list[dict] = []
    report = {"marks": total, "placed": 0, "other_clauses": []}
    tables = root.find(lambda n: n.tag == "table" and any(
        cell.tag == "th" and cell.text() == "Special Attacks" for row in rows_of(n) for cell in row.elements("th")))
    for table in tables:
        label, pending, after_header, resist = "", None, False, []
        seen_labels: set[str] = set()
        for row in rows_of(table):
            cells = row.elements("td")
            if any(c.text() == "Special Attacks" for c in row.elements("th")):
                after_header = True
            elif after_header and len(cells) == 2 and pending:
                after_header = False
                enemy, pending = pending, None
                column, notes = cells
                specials, _, placed = specials_of(column, notes)
                report["placed"] += placed
                standing, other = standing_of(notes)
                report["other_clauses"] += other
                out.append(build_enemy(raid, len(out), enemy, resist, specials, note_triggers(notes, [s["name"] for s in specials]), standing))
            elif row.find(lambda n: any(c.startswith("battle-resist") for c in n.classes)):
                resist = immunities_of(row)
            elif len(cells) in (5, 6):
                if len(cells) == 6:
                    label = cells[0].text()
                phase = re.fullmatch(r"Phase (\d+)", label)
                key = label or "?"
                pending = {"name": cells[-5].text(), "phase": int(phase[1]) if phase else None,
                           "boss": key not in seen_labels and (label == "Boss" or bool(phase))}
                seen_labels.add(key)
                resist = []
    return out, report


def build_enemy(raid, index, enemy, immunities, specials, noted, standing) -> dict:
    triggers: list[dict] = []
    listed = []

    def add(at, name):
        if not any(t["at"] == at and t["special"] == name for t in triggers):
            triggers.append({"id": f"{raid}/{enemy['phase'] or 0}/{index}/t{len(triggers)}", "at": at, "special": name})

    for special in specials:
        if not special["cancels"] and not special["omen"]:
            continue
        cancels = [condition(lines, within) for lines, within in special["cancels"]]
        if not cancels:
            cancel = {"state": "unpublished"}
        elif all(c == cancels[0] for c in cancels):
            cancel = cancels[0]
        else:
            cancel = {"state": "conflicting", "values": cancels}
        listed.append({"name": special["name"], "cancel": cancel})
        for percent in special["percents"]:
            add({"kind": "hp_pct", "value": percent}, special["name"])
        if {"N", "OD"} & set(special["types"]):
            add({"kind": "charge_full"}, special["name"])
    names = {s["name"] for s in listed}
    for at, name in noted:
        if name in names:
            add(at, name)
    return {"phase": enemy["phase"], "name": enemy["name"], "boss": enemy["boss"], "immunities": immunities,
            "triggers": triggers, "specials": listed, "standing": standing}


def raid_entry(markup: str, raid: str) -> tuple[dict, dict]:
    """The state and the enemies of one page."""
    found, report = enemies(markup, raid)
    conditions = [s["cancel"] for e in found for s in e["specials"]] + [c for e in found for c in e["standing"]]
    if report["placed"] != report["marks"] or any(c["state"] in ("not_calculated", "conflicting") for c in conditions):
        state = "not_calculated"
    elif not any(c["state"] == "present" for c in conditions):
        state = "unpublished"
    else:
        state = "present"
    return {"state": state, "enemies": found}, report
