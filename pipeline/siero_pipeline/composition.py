"""Evidence for the headless builder. Read only the mechanics tables and original raid text.

python -m pipeline.siero_pipeline.composition --out pipeline/out/composition.json
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sqlite3
from pathlib import Path

from . import content
from .build_pack import CACHE_DIR, OUT_DIR, SCHEMA
from .character_effects import NAMED_NOT_APPLIED
from .wiki import Wiki


# A counter describes a relevant tool, never a promise to execute it in time.
# Preserve the original clause for inspection. Different damage channels and
# numbers of casts must not be added together as if they were the same unit.
WINDOWS = {
    "skill_damage": r"taking skill DMG \d+ or more times",
    "charge_or_skill": r"allies use charge attacks \d+ times or DMG skills \d+ times",
    "debuff": r"being inflicted with debuffs \d+ times",
    "normal_or_skill": r"taking \d+ hits of normal attack DMG or \d+ hits of skill DMG",
    "dispel": r"taking \d+ or more buff-removing effects",
}


def encounter(texts: list[str]) -> dict:
    # Preserve separate checks. They don't all happen at once.
    raw = "\n".join(texts)
    result = {}
    patterns = {
        "hits": r"\{\{Cancel\}\}\s*'*Hit the foe (\d+) times",
        "debuffs": r"\{\{Cancel\}\}\s*'*Land (\d+) debuffs",
        "ca_damage": r"\{\{Cancel\}\}\s*'*Deal ([\d,]+) C\.A\. DMG",
        "skill_reduction": r"Reduce skill damage taken by (\d+)% per lvl",
    }
    for key, pattern in patterns.items():
        matches = {int(n.replace(",", "")) for n in re.findall(pattern, raw, re.I)}
        if len(matches) == 1:
            result[key] = matches.pop()
    boost = set(re.findall(r"(\d+)% boost to ([a-z]+)'s weapon skills\.", raw.lower()))
    if len(boost) == 1:
        amount, family = boost.pop()
        result.update(family=family + "'s", boost=int(amount))
    result["party_pressure"] = bool(re.search(r"normal attacks hit (?:all|[2-9] random) allies", raw, re.I))
    clauses = set(re.findall(r"After [^:\n]+? within 1 turn(?=:)", raw, re.I))
    if len(clauses) == 1:
        clause = clauses.pop()
        focus = next((name for name, pattern in WINDOWS.items()
                      if re.fullmatch("After " + pattern + " within 1 turn", clause, re.I)), None)
        if focus:
            result["window"] = {"focus": focus, "clause": clause}
            if focus in ("skill_damage", "debuff", "dispel"):
                result["window"]["target"] = int(re.search(r"\d+", clause)[0])
        else:
            result["unverified_window"] = clause
    elif clauses:
        result["unverified_window"] = "Multiple distinct one-turn requirements"
    # Surface unsupported risks without turning a text match into coverage.
    risks = {
        "charge bar gain lowered": "reduced charge gain",
        "chance to remove": "buff loss",
        "inflict {{status|heavy": "Heavy",
        "based on the number of combined total debuffs": "debuff-dependent damage cap",
        "dmg fixed": "fixed damage",
    }
    result["unmodelled"] = [label for phrase, label in risks.items() if phrase in raw.lower()]
    result["digest"] = hashlib.sha256(raw.encode()).hexdigest()
    return result


# Weapon skill boost passives that add up. gbf.wiki Advanced Grids (rev 1038451), "Additional Aura
# Boost Sources": all of them stack with each other within the same element. One pair per element.
STACKING_PASSIVES = {one: other for pair in (
    ("3040440000", "3040525000"),  # Michael, Chichiri
    ("3040492000", "3040526000"),  # Gabriel, Uruki
    ("3040501000", "3040527000"),  # Uriel, Shushuku
    ("3040568000", "3040528000"),  # Raphael, Ami
    ("3040515000", "3040587000"),  # Sandalphon, Pijiu
    ("3040611000", "3040571000"),  # Sariel, Koku
) for one, other in (pair, pair[::-1])}


# A buff removal the skill does itself: a sentence of its own, or "... and remove 1 buff".
DISPEL = re.compile(r"(?:^|\. |\band |, )removes? (\d+|one|a|all) buffs?(?! and debuffs)"
                    r"(?P<from> from (?:a foe|the foe|foe|all foes)\b)?")


def dispels(text: str) -> bool:
    """Whether the base part of a skill's text removes a foe's buff with nothing asked for first.
    Lines of a status the skill grants, of one weapon type or in brackets are not the skill's own.

    It cuts its own base part: a status's help text says "if the foe ..." in passing, which is no
    condition of the skill."""
    text = text.replace("\xa0", " ")
    # Stripping the allies' own buffs too is no dispel to plan with.
    if re.search(r"removes? all buffs(?: and debuffs)? from all (?:other )?(?:\w+ )?allies", text):
        return False
    base = re.split(r"\bat level \d+|\blvl \d+:|\bfrom \d+(?:st|nd|rd|th) (?:turn|cast) onward|after clearing"
                    r"|\n\(? *(?:if |when |upon |based on |caster gains )", text)[0]
    for line in base.split("\n"):
        line = line.strip()
        if (line.startswith("(") or " / " in line or "can't be removed" in line or "end cooldown" in line
                or re.match(r"(?:sabre|sword|dagger|spear|lance|axe|staff|gun|melee|bow|harp|katana)\b[^.]*:", line)):
            continue
        for found in DISPEL.finditer(line):
            before, after = line[:found.start()], line[found.end():]
            if re.search(r"\b(?:when|upon|if|while|chance)\b", before):
                continue
            # "all buffs" without a foe named may strip the allies' own as well.
            if found[1] == "all" and not found["from"]:
                continue
            if after.startswith(" based on") or after.startswith(" from ") or (found["from"] and after.startswith(" with")):
                continue
            return True
    return False


DEBUFFS = re.compile(r"\b(?:atk down|def down|da down|ta down|debuff res\. down|blind|foxflame|petrified)")

# Skills whose debuffs a Fate Episode of the character's own weapon adds. Reviewed one by one.
UNLOCKS = ("3040525000:skill:3", "3040528000:skill:1", "3040571000:skill:2")
UNLOCK = re.compile(r"(after clearing (\d+)(?:st|nd|rd|th) fate episode at (.+?) level (\d+)):", re.I)


def unlock_requirements(db, built_at: str) -> dict:
    """What each of those skills adds, and what it asks for. A row of its own in `meta`, outside the
    facts, so that older apps still read the catalog. The engine reports it and doesn't count it."""
    skills = {}
    for source in UNLOCKS:
        cid, kind, ix = source.split(":")
        row = db.execute("SELECT description FROM character_skills WHERE character_id=? AND kind=? AND ix=? "
                         "ORDER BY variant LIMIT 1", (cid, kind, int(ix))).fetchone()
        if row is None:
            continue
        found = UNLOCK.search(row[0])
        added = sorted(set(DEBUFFS.findall(row[0][found.end():].lower()))) if found else []
        if not added:
            raise ValueError(f"{source}: the reviewed Fate Episode text is no longer there")
        skills[source] = [{"debuffs": added, "fate_episode": int(found[2]), "item": found[3],
                           "level": int(found[4]), "text": found[1]}]
    return {"version": 1, "built_at": built_at, "skills": skills}


# Facts are evidence of tools, never guaranteed casts, uptime or landed statuses.
def facts(description: str | None, kind: str, element: str) -> dict:
    text = (description or "").lower().strip()
    if not text:
        return {}
    if kind == "support":
        if "even when" in text and "sub ally" in text:
            m = re.match(r"(\d+)% boost to all allies' charge bars at battle start", text)
            if m:
                return {"starting_bar": int(m[1])}
            # Light Sandalphon's wording is "skill effects"; their page calls it a weapon skill boost.
            m = re.match(r"(\d+)% boost to ((?:[a-z]+'s,? (?:and )?)*[a-z]+'s) (?:weapon skills|skill effects)\.", text)
            if m:
                return {"family_passive": int(m[1]), "families": re.findall(r"[a-z]+'s", m[2])}
        if re.match(r"guaranteed triple attacks[.,]", text):
            hits = re.search(r"normal attacks deal (\d+)-hit damage", text)
            return {"triple": True, "split": int(hits[1]) if hits else 1,
                    "triple_echo": "bonus " + element + " dmg effect to " + element + " allies' triple attacks" in text}
        return {}
    if kind != "skill" or re.search(
            r"\b(?:consumes?|requires?|only usable|usable after|can't be used|can only be used|only available|"
            r"skill changes to|when sub ally|randomly|usable only|only when)\b"
            r"|\b(?:an|target|one|another|a) (?:\w+ )?ally\b|^if |^when |^upon ", text):
        return {}
    # Use the base clause only. Never count level variants as extra attacks.
    base = re.split(r"\bat level \d+|\blvl \d+:|\bfrom \d+(?:st|nd|rd|th) (?:turn|cast) onward"
                    r"|\n\(? *(?:if |when |upon |based on |caster gains )", text)[0]
    base = re.split(r" \(?(?:if |when |upon )", base)[0]
    out = {}
    if dispels(text):
        out["dispel"] = True
    hit = re.match(r"(\d+)-hit,?\s+(?:[\d%.-]+\s+)?(?:\w+ )?(?:damage|dmg) to ", base)
    if hit:
        out["hits"] = int(hit[1])
    if "inflict " in base:
        part = base.split("inflict ", 1)[1].split("\ngain ", 1)[0]
        # What a weapon's Fate Episode adds isn't counted: nothing the pack or the Inventory holds
        # can confirm it.
        part = part.split("after clearing ", 1)[0]
        if not part.startswith(("a random", "random")) and "self-inflict" not in base:
            debuffs = sorted(set(DEBUFFS.findall(part)))
            if debuffs:
                out["debuffs"] = debuffs
    party = re.search(r"(?:^|\n)all (?:" + re.escape(element) + r" )?allies gain ", base)
    if party:
        grant = base[party.end():].split("\ninflict ")[0].split("\ngain ")[0]
        charge = re.search(r"charge bar \+(\d+)%", grant)
        if charge:
            out["bar"] = int(charge[1])
        if "c.a. dmg up" in grant:
            out["ca_up"] = True
        if "bonus damage" in grant and "bonus " + element + " dmg" in grant:
            out["echo"] = True
        if "ta up" in grant or "da up" in grant:
            out["multi"] = True
        cuts = sorted(set(re.findall(
            r"\b(fire|water|earth|wind|light|dark) (?:cut|damage cut|dmg (?:is cut|lowered))", grant)))
        if cuts:
            out["cuts"] = cuts
        if re.search(r"dmg taken is lowered|unchallenged|armored|shield", grant) or (
                not cuts and re.search(r"damage cut|dmg lowered", grant)):
            out["protect"] = True
    if re.search(r"(?:^|\n)restore (?:[\d%]+ of )?(?:all |" + re.escape(element) + r" )allies' hp", base):
        out["heal"] = True
    if base.startswith("gain instant charge"):
        out["instant"] = True
    personal = re.search(r"(?:^|\n)gain ([^\n]*)", base)
    if personal and "c.a. dmg up" in personal[1]:
        out["ca_self"] = True
    if personal and "guaranteed ta" in personal[1]:
        out["triple_skill"] = True
        grant = base[personal.start():].split("\nall ")[0]
        out["personal_echo"] = "bonus " + element + " dmg" in grant
    return out


def compile_facts(db, raw: dict) -> dict:
    meta = dict(db.execute("SELECT key,value FROM meta"))
    data = {"version": 2, "built_at": meta["built_at"], "actors": {}, "classes": {}, "raids": {}}
    for rid, element in db.execute("SELECT id,element FROM raids"):
        if rid in raw:
            data["raids"][rid] = dict(encounter(raw[rid]), foe=element)
    for cid, name, el, uncap in db.execute(
            "SELECT id,name,element,max_uncap FROM characters WHERE rarity='SSR' ORDER BY id"):
        data["actors"][cid] = dict(name=name, element=el, uncap=uncap, skills=[])
    seen = set()
    for cid, kind, ix, name, desc, cooldown in db.execute(
            "SELECT character_id,kind,ix,name,description,cooldown FROM character_skills "
            "WHERE ix>0 AND kind IN ('skill','support') ORDER BY character_id,kind,ix,variant"):
        actor = data["actors"].get(cid)
        if actor and (cid, kind, ix) not in seen:
            seen.add((cid, kind, ix))
            if "cooldown at start of battle" in (cooldown or "").lower():
                # A delayed skill is unsafe as the sole enabler. Do not select
                # another variant of this slot just to bypass the restriction.
                actor["delayed"] = actor.get("delayed", 0) + 1
                continue
            effects = facts(desc, kind, actor["element"])
            applied = [d for d in effects.pop("debuffs", [])
                       if (f"{cid}:{kind}:{ix}", d) not in NAMED_NOT_APPLIED]
            if applied:
                effects["debuffs"] = applied
            if "family_passive" in effects and cid in STACKING_PASSIVES:
                effects["stacks_with"] = [STACKING_PASSIVES[cid]]
            # An entry with nothing counted stays, so the engine can still show what is withheld.
            if effects or f"{cid}:{kind}:{ix}" in UNLOCKS:
                actor["skills"].append(dict(source=f"{cid}:{kind}:{ix}", name=name, **effects))
    for cid, name, weapons in db.execute("SELECT id,name,weapons FROM classes ORDER BY id"):
        data["classes"][cid] = dict(name=name, weapons=[s.strip().lower() for s in (weapons or "").split(",")],
                                    own=[], options={})
    for cid, name, desc, sub, ex in db.execute(
            "SELECT class_id,name,description,is_sub,is_ex FROM class_skills ORDER BY class_id,name"):
        skill = dict(source=f"{cid}:{name}", name=name, **facts(desc, "skill", "elemental"))
        if sub or ex:
            for key, job in data["classes"].items():
                if sub or key == cid:
                    job["options"][name] = skill
        elif cid in data["classes"]:
            data["classes"][cid]["own"].append(skill)
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, default=OUT_DIR / "game.sqlite")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.out.suffix != ".json" or args.out.resolve() == args.pack.resolve():
        parser.error("Choose a separate .json destination")
    # Recover the structured Cancel and element templates before clean() strips them.
    raids = sqlite3.connect(":memory:")
    raids.executescript(SCHEMA.read_text(encoding="utf-8"))
    raw = {}
    wiki = Wiki(CACHE_DIR, offline=True)
    content.raids(raids, wiki, raw)
    content.additional_raids(raids, wiki, raw)
    db = sqlite3.connect(args.pack.resolve().as_uri() + "?mode=ro", uri=True)
    data = compile_facts(db, raw)
    args.out.write_text(json.dumps(data, sort_keys=True, ensure_ascii=False), encoding="utf-8")
    print(f"{len(data['actors'])} SSR records, {len(data['raids'])} encounter records")


if __name__ == "__main__":
    main()
