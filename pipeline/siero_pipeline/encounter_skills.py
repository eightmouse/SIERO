"""What a skill does towards a stated condition, when it can be used again, and what it needs.

The contract is docs/encounter-needs.md. Explanation only. The composition facts, which decide the
ranking, are built elsewhere and leave some of these skills out; here they are listed with their
requirement. Unknown is a state, never zero and never "none".
"""
from __future__ import annotations

import json
import re

from .character_effects import _field
from .build_util import clean
from .encounter_pages import status_name

STATUS = re.compile(r"\{\{status\|([^|}]+)(?:\|[^{}]*)?\}\}", re.I)
COLOURS = {"red": "damage", "yellow": "buff", "blue": "debuff", "green": "healing"}
# Wordings that say, or may say, that a skill needs something. One of them and the list is not empty.
WORDING = re.compile(
    r"\b(consum\w*|requir\w*|only|can't be (?:used|recast|activated)|cannot be|usable|if|when|while|upon|after|"
    r"until|unless|based on|at least|or (?:higher|more|above|below|lower)|on turn|turn \d|randomly|chance|onward|upon \w+ casts?|"
    r"charge bar (?:is|of)|\d+% (?:or \w+ )?(?:hp|charge)|hp is|changes to|switch\w*|sub ally|main weapon)\b", re.I)
# A sentence that is wholly a requirement to use the skill, and the kind of thing it asks for.
REQUIREMENT = re.compile(r"(?:can only be used|only usable|can be used only|requires|consumes|can't be used)\b", re.I)
# Act on the foe's gauges or on the caster's own dodge: none is a debuff that was landed.
GAUGE = re.compile(r"delay|break |mode bar|bonus effect on dodge", re.I)
# A damage line, and the part of one that only says how much damage it does.
DAMAGE = re.compile(r"(?:(\d+)-hit,? )?[\d.]+%(?:\s*[~\-]\s*[\d.]+%)? (?:[\w-]+ )?(?:damage|dmg) to (?:a|all|the|random) ?(?:foes?|enem)|"
                    r"(?:(\d+)-hit,? )(?:[\w-]+ )?(?:damage|dmg) to (?:a|all|the|random) ?(?:foes?|enem)|"
                    r"plain (?:damage|dmg) to (?:a|all) foes?", re.I)
SCALING = re.compile(r"\bbased on (?:how (?:high|low) [^.(]*?\bHP is|\d+% of (?:the )?[^.(]*?\bHP|\d+% of (?:the )?damage dealt)", re.I)
GROWS = re.compile(r"\bincreases? upon each cast(?: \[[^\]]*\])?\.?$", re.I)
# "Axe: Inflict DA Down": what the skill does depends on the MC's weapon.
BY_WEAPON = re.compile(r"(?:^|\n)\s*\(?(?:Sabre|Sword|Dagger|Spear|Lance|Axe|Staff|Gun|Melee|Bow|Harp|Katana)(?: [\w/ ]+)?:", re.I)
UPGRADE_NOTE = re.compile(r"\{\{InfoSkillUpgrade\|text=", re.I)
AT_LEVEL = re.compile(r"(?=(?:^|<br\s*/?>|\n)\s*'*\(?At (?:level|lvl) \d+)", re.I)
# Debuffs under the labels the shown text of a class skill gives them.
LABELS = re.compile(r"\b((?:(?:Fire|Water|Earth|Wind|Light|Dark|Element) )?(?:ATK|DEF) Down|DA Down|TA Down|Debuff Res\. Down|Blind)"
                    r"(?![a-z])( \(Stackable)?")

KINDS = [("charge_bar", r"charge bar"), ("hp", r"\bhp\b"), ("resource", r"\blvl\b|consum|stock"), ("turn", r"\bturn \d|on turn"),
         ("form", r"\bform\b|\bmode\b|style"), ("position", r"sub ally|main ally"), ("chance", r"chance|random"),
         ("status", r"in effect|while .* is|status")]


def body(effdesc: str) -> str:
    """The skill's own text. The template around it is opened first: left closed, a text without
    templates of its own would be dropped whole, and a lost condition reads as none."""
    # Some pages put a non-breaking space inside a damage line.
    text = re.sub(r"\xa0|&nbsp;", " ", effdesc or "")
    text = re.sub(r"<ref[^>]*/>|<ref[^>]*>.*?</ref>|<!--.*?-->", "", text, flags=re.S)
    text = re.sub(r"\{\{InfoDes\|num=\d+\|", "", text)
    return re.sub(r"\|?\bdes\d*=", "\n", re.sub(r"\|level\d*=\d+", "", text)).strip()


def _named(match: re.Match) -> str:
    parts = match[1].split("|")
    named = parts[0].strip().lower() in ("status", "characterskill", "characterskill2", "itm", "tt")
    if not named or len(parts) < 2:
        return ""
    return re.sub(r"\s+\d+$", "", parts[1]) if parts[0].strip().lower() == "status" else parts[1]


def plain(text: str) -> str:
    """Wikitext as words: status templates by their name, references and markup dropped."""
    text = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", body(text))
    # Innermost templates first: the named ones become their name, the rest are markup.
    found = 1
    while found:
        text, found = re.subn(r"\{\{([^{}]*)\}\}", _named, text)
    # A template the page never closes still shows its name only.
    text = re.sub(r"\{\{status\|([^|{}\n]+)\|[^{}\n]*", r"\1", text, flags=re.I).replace("}}", "")
    text = re.sub(r"<br\s*/?>", "\n", text)
    return re.sub(r"<[^>]+>|'''|''", "", text).strip()


def sentences(text: str) -> list[str]:
    return [s.strip(" ()") for s in re.split(r"\n|(?<=\.)\s+", text) if s.strip(" ()")]


def conditions(text: str) -> dict:
    """An empty list only where no wording for a condition is found. In doubt: not calculated."""
    found, doubt = [], False
    text = "\n".join(part for _, part in stretches(text))
    # The words of a status name ("Water Switch") are no requirement of the skill.
    without_names = sentences(plain(STATUS.sub("STATUS", text)))
    shown = sentences(plain(text))
    if len(without_names) != len(shown):
        without_names = shown
    for sentence, bare in zip(shown, without_names):
        # How much damage a hit does may follow HP. That is no requirement for using the skill.
        rest = SCALING.sub("", bare) if DAMAGE.match(bare) or bare.startswith("Restore ") else bare
        if GROWS.search(rest) or not WORDING.search(rest):
            continue
        if not REQUIREMENT.match(sentence):
            doubt = True
        kind = next((k for k, pattern in KINDS if re.search(pattern, sentence, re.I)), "text")
        item = {"kind": kind, "text": sentence}
        amount = re.search(r"(\d+)\s*%", sentence) if kind in ("charge_bar", "hp") else (
            re.search(r"(?:lvl|consumes)\D{0,12}?(\d+)", sentence, re.I) if kind == "resource" else None)
        if amount and REQUIREMENT.match(sentence):
            item["amount"] = int(amount[1])
        found.append(item)
    return {"state": "not_calculated" if doubt else "present", "list": found}


def _reach(text: str) -> list[dict]:
    """What one stretch of a skill's text does."""
    # A status template's numbers hold full stops ("Debuff Res. Down"), which would end the sentence.
    text = STATUS.sub(lambda m: "{{status|" + m[1] + "}}", re.sub(r"\{\{InfoSkillUpgrade\|[^{}]*\}\}", "", body(text)))
    out: list[dict] = []
    debuffs: list[str] = []
    # Statuses named by their template in a sentence that inflicts them on a foe.
    for sentence in re.split(r"<br\s*/?>|\n|(?<=\.)\s+", text):
        at = re.search(r"(?<!self-)(?<!self )\binflicts?\b", sentence, re.I)
        if not at:
            continue
        rest = re.split(r"\b(?:gains?|grants?|self-inflicts?)\b", sentence[at.end():], maxsplit=1, flags=re.I)[0]
        for match in STATUS.finditer(rest):
            # Delay, Break and mode bar cuts act on the foe's gauges; none is a debuff that was landed.
            if not GAUGE.match(match[1]) and not re.search(r"\b(?:with|while|if)\b", rest[:match.start()], re.I) \
                    and match[1] not in debuffs:
                debuffs.append(match[1])
    if debuffs:
        out.append({"kind": "debuffs_landed", "statuses": list(dict.fromkeys(map(status_name, debuffs)))})
    words = plain(text)
    for sentence in sentences(words):
        removed = re.search(r"\bremoves? (\d+|a|an|one|all) (?:[a-z']+ )?buffs?\b", sentence, re.I)
        if not removed or re.search(r"\bwhen(?:ever)?\b.*\b(?:ally|allies)\b", sentence[:removed.start()], re.I):
            continue  # Another ally's dispel that sets this skill off is not one of its own.
        tail = sentence[removed.start():]
        if re.search(r"\bfoes?\b", tail, re.I) or not re.search(r"\b(?:ally|allies|caster|self|own|party)\b", tail, re.I):
            amount = int(removed[1]) if removed[1].isdigit() else 1 if removed[1].lower() in ("a", "an", "one") else None
            out.append({"kind": "dispel", **({"amount": amount} if amount else {})})
            break
    damage = DAMAGE.search(words)
    if damage:
        out.append({"kind": "skill_damage"})
        out.append({"kind": "skill_hits", "amount": int(damage[1] or damage[2] or 1)})
    if re.search(r"\b(?:c\.a\. reactivation|instant charge)\b", words, re.I):
        out.append({"kind": "ca_count"})
    if re.search(r"\bguaranteed (?:ta|triple)", words, re.I):
        out.append({"kind": "multiattack_count"})
    return out


def _without_note(text: str) -> str:
    """Up to a note about an unlock that isn't a level. A note inside a status's duration isn't one."""
    for match in UPGRADE_NOTE.finditer(text):
        if text.count("{{", 0, match.start()) == text.count("}}", 0, match.start()):
            return text[:match.start()]
    return text


def _arguments(template: str) -> tuple[dict[str, str], str]:
    """The named arguments of the first template, keeping the templates inside whole, and what follows it."""
    parts, depth, start, i = [], 0, 0, 0
    while i < len(template):
        pair = template[i:i + 2]
        if pair in ("{{", "[["):
            depth, i = depth + 1, i + 2
            continue
        if pair in ("}}", "]]"):
            depth, i = depth - 1, i + 2
            if depth == 0:
                break
            continue
        if template[i] == "|" and depth == 1:
            parts.append(template[start:i])
            start = i + 1
        i += 1
    parts.append(template[start:i - 2 if template[i - 2:i] == "}}" else i])
    return {k.strip(): v for k, _, v in (p.partition("=") for p in parts[1:]) if _}, template[i:]


def stretches(effdesc: str) -> list[tuple[int | None, str]]:
    """The text by the character level it holds from. None is from the start. What a note adds after a
    Fate Episode or the like isn't tied to a level and is left out."""
    text = (effdesc or "").strip()
    arguments, after = _arguments(text) if text.startswith("{{InfoDes") else ({}, "")
    parts = [(None, arguments.get("des", text)), (None, after)]
    for n in range(1, 5):
        level = re.match(r"\s*(\d+)", arguments.get(f"level{n}", ""))
        if level and arguments.get(f"des{n}", "").strip():
            parts.append((int(level[1]), arguments[f"des{n}"]))
    out = []
    for level, part in parts:
        for piece in AT_LEVEL.split(_without_note(part)):
            stated = re.match(r"(?:<br\s*/?>|\s)*'*\(?At (?:level|lvl) (\d+)", piece, re.I)
            out.append((int(stated[1]) if stated else level, piece))
    return sorted((item for item in out if item[1].strip()), key=lambda item: item[0] or 0)


def gives(effdesc: str, colour: str | None) -> list[dict]:
    """Towards which goals the skill's text reaches, whether or not it has a requirement. An effect that
    only comes with a level says so; raised numbers stay at the first value."""
    out: list[dict] = []
    for level, text in stretches(effdesc):
        kinds = {g["kind"] for g in out}
        listed = {_family(s) for g in out for s in g.get("statuses", [])}
        for found in _reach(text):
            if found["kind"] == "debuffs_landed":
                # "Also inflict" adds to what is there. Without it a later stretch restates the debuff.
                named = {s for g in out for s in g.get("statuses", [])}
                adds = re.search(r"\bAlso inflict", text)
                new = [s for s in found["statuses"] if (s not in named if adds else _family(s) not in listed)]
                if not new:
                    continue
                found = {**found, "statuses": new}
            elif found["kind"] in kinds:
                continue
            out.append({**found, "level": level} if level and level > 1 else found)
    if colour in COLOURS:
        out.append({"kind": "skill_use", "skill": COLOURS[colour]})
    return out


def cooldown(shown: str | None, description: str) -> dict:
    """Turns by the level from which they hold, read from the catalog's own cooldown text."""
    once = bool(re.search(r"can't recast|cannot (?:be )?recast|can only be used once|one-time use", plain(description), re.I))
    text = re.sub(r"<[^>]+>", "|", shown or "").replace("&nbsp;", " ")
    linked = "linked skill" in text.lower()
    text = re.split(r"\|[\s|]*Linked Skill:", text, flags=re.I)[0]
    parts = [p.strip() for p in text.split("|") if p.strip()]
    joined = "|".join(parts)
    out = {"state": "not_calculated", "steps": [], "initial_wait": None, "once": once, "linked": linked}
    turns = r"(\d+)\s*(?:turns?|T)"
    ready = re.match(rf"Ready in\|{turns}\|(?:\d+-turn cooldown at start of battle\.\|?)?(.*)$", joined, re.I)
    if ready:
        out["initial_wait"] = int(ready[1])
        joined = re.sub(rf"^/?\|?|\|?\d+-turn cooldown upon use\.?", "", ready[2]).strip("|")
        if not joined:
            out["state"] = "present" if once else "not_calculated"
            return out
    plain_steps = re.fullmatch(rf"{turns}((?:\|Lvl \d+:\|{turns})*)", joined, re.I)
    if plain_steps:
        out["steps"] = [{"level": 0, "turns": int(plain_steps[1])}] + [
            {"level": int(level), "turns": int(value)} for level, value in re.findall(rf"Lvl (\d+):\|{turns}", plain_steps[2], re.I)]
        out["state"] = "present"
    elif once and joined in ("", "-"):
        out["state"] = "present"
    return out


def page_of(texts: list[str], n: int, name: str) -> str:
    """A character with two styles has two pages under one ID. Read the one whose skill the catalog
    shows, so that what a skill gives and its cooldown are the same style's."""
    named = [t for t in texts if clean(_field(t, f"a{n}_name")) == name]
    named.sort(key=lambda t: (_field(t, "style_id") or "").strip() not in ("", "1"))
    return (named or texts[-1:])[0]


def character_skills(db, wiki) -> dict[str, dict]:
    """`<character>:skill:<n>` for every SSR and SR skill that reaches towards a goal."""
    rows = wiki.cargo("characters", ["_pageName=page", "id", "rarity"])
    pages = sorted({r["page"] for r in rows if (r.get("rarity") or "").upper() in {"SSR", "SR"} and r.get("page")})
    texts = wiki.wikitext(pages)
    shown, names = {}, {}
    for cid, ix, name, value in db.execute("SELECT character_id,ix,name,cooldown FROM character_skills "
                                           "WHERE kind IN ('skill','options') AND ix>0 "
                                           "ORDER BY character_id,ix,variant"):
        shown.setdefault((cid, ix), value)
        names.setdefault((cid, ix), name)
    by_id: dict[str, list[str]] = {}
    for page in pages:
        text = texts.get(page)
        cid = (_field(text or "", "id") or "").strip()
        if cid:
            by_id.setdefault(cid, []).append(text)
    out = {}
    for cid, found in by_id.items():
        for n in range(1, 6):
            if (cid, n) not in shown:
                continue
            text = page_of(found, n, names[cid, n])
            effdesc = _field(text, f"a{n}_effdesc")
            if not effdesc:
                continue
            colour = (_field(text, f"a{n}_color") or "").strip().lower()
            reach = gives(effdesc, colour)
            if reach:
                out[f"{cid}:skill:{n}"] = {"gives": reach, "cooldown": cooldown(shown[cid, n], effdesc),
                                           "conditions": conditions(effdesc) if plain(effdesc) else {"state": "not_calculated", "list": []}}
    return out


def _family(status: str) -> str:
    return re.sub(r" \(.*\)$", "", status).lower()


def shown_debuffs(description: str) -> list[str]:
    """What a class skill's shown text says it inflicts, by the labels of the debuffs."""
    found = []
    for part in re.split(r"(?<!Self-)(?<!self-)\b[Ii]nflicts? ", description)[1:]:
        part = re.split(r"\n(?=Gain |All |Remove |Restore |\()", part)[0]
        for label, stackable in LABELS.findall(part):
            name = status_name(label.replace("Debuff Res. Down", "Debuff Resistance") + (" (Stackable)" if stackable else ""))
            if name not in found:
                found.append(name)
    # The link before a stackable label names the debuff without saying so. It is one debuff.
    return [name for name in found if f"{name} (Stackable)" not in found]


def class_skills(db) -> dict[str, dict]:
    """`<class>:<skill>`, the keys of the composition facts. What it inflicts comes from the effect rows
    already read from the class pages; the rest from the skill's shown text."""
    inflicted: dict[tuple, list] = {}
    for source, value, note in db.execute("SELECT source_id,value_json,note FROM effects "
                                          "WHERE source_kind='class_skill' AND condition='target:foe' ORDER BY id"):
        name = json.loads(value).get("name")
        status = (note or "").split(": ", 1)[-1]
        if name and status and not status.startswith(("(", "{")) and "{{" not in status:
            found = inflicted.setdefault((source.split(":")[0], name), [])
            if status not in found:
                found.append(status)
    out = {}
    for cid, name, description, shown in db.execute("SELECT class_id,name,description,cooldown FROM class_skills ORDER BY class_id,name"):
        # Status pictures and their help text stand between the words; drop the picture marks.
        words = re.sub(r"\d+px\|link=(?:Status Effects)?", "", description or "")
        reach = [g for g in gives(words, None) if g["kind"] != "debuffs_landed"]
        # The shown labels first; an effect row adds only a status of a family they don't name.
        statuses = shown_debuffs(description or "")
        for status in map(status_name, inflicted.get((cid, name), [])):
            if not GAUGE.match(status) and not any(_family(status) == _family(other) for other in statuses):
                statuses.append(status)
        if statuses:
            reach.insert(0, {"kind": "debuffs_landed", "statuses": statuses})
        if reach:
            # "At level 30" here is the class's level, which `level` doesn't mean. Listed, not counted.
            by_class_level = any("level" in g for g in reach)
            reach = [{k: v for k, v in g.items() if k != "level"} for g in reach]
            # The shown text mixes in the help text of each status, so a condition can't be quoted
            # from it. Where a wording is found, the conditions are not calculated.
            needs = conditions(words)
            if needs["state"] != "present" or needs["list"] or BY_WEAPON.search(description or "") or by_class_level:
                needs = {"state": "not_calculated", "list": []}
            out[f"{cid}:{name}"] = {"gives": reach, "cooldown": cooldown(shown, description or ""), "conditions": needs}
    return out
