import json
import sqlite3
import unittest
from pathlib import Path

from pipeline.siero_pipeline import ability_variants as av

SCHEMA = Path(__file__).resolve().parents[2] / "crates" / "siero-core" / "schema" / "game.sql"


def page(cid, abilities, *, style=None):
    lines = ["{{Character", f"|id={cid}"]
    if style:
        lines += [f"|style_id={style}", "|style_name=Second", "* must be level 100 to swap to this style."]
    for key, name in abilities.items():
        lines.append(f"|{key}_name={name}")
        suffix = "effdesc" if key.startswith("a") else "desc"
        lines.append(f"|{key}_{suffix}={{{{InfoDes|num=0|des=Does {{{{status|{name}|t=1T}}}}.}}}}")
    return "\n".join(lines) + "\n}}"


class Wiki:
    def __init__(self, pages, skills=(), passives=(), ougi=()):
        self.pages = pages
        self.tables = {"character_skills": list(skills), "character_passives": list(passives),
                       "character_ougi": list(ougi)}

    def cargo(self, table, fields, order_by=None):
        if table == "characters":
            return [{"page": title, "id": "1", "rarity": "SSR"} for title in self.pages]
        return self.tables[table]

    def wikitext(self, titles):
        return {title: self.pages[title] for title in titles}


def row(ix, name, **extra):
    return dict({"character_id": "1", "ix": ix, "name": name, "type": "skill"}, **extra)


def build(wiki):
    db = sqlite3.connect(":memory:")
    db.executescript(SCHEMA.read_text(encoding="utf-8"))
    db.execute("INSERT INTO characters (id,name,rarity,element) VALUES ('1','Test','SSR','fire')")
    return db, av.write(db, wiki)


def base(db):
    return db.execute("SELECT kind,ix,name FROM character_skills ORDER BY kind,ix,variant").fetchall()


class TwoStyles(unittest.TestCase):
    default = page("1", {"a1": "Old", "a2": "Shared", "sa": "Old passive", "ougi": "Old attack"})
    second = page("1", {"a1": "New", "a2": "Shared", "sa": "New passive", "ougi": "New attack"}, style=2)

    def wiki(self, titles):
        pages = {"Test": self.default, "Test (Second)": self.second}
        return Wiki({t: pages[t] for t in titles}, skills=[row("1", "New"), row("2", "Shared")],
                    passives=[row("1", "Old passive"), row("1", "New passive")],
                    ougi=[row("1", "New attack"), row("1", "Old attack")])

    def test_base_is_the_default_style_whatever_the_order(self):
        results = []
        for titles in (["Test", "Test (Second)"], ["Test (Second)", "Test"]):
            db, _ = build(self.wiki(titles))
            results.append(list(db.iterdump()))
        self.assertEqual(results[0], results[1])
        # "Old" has no source row and comes from the default page.
        self.assertEqual(base(db), [("ougi", 1, "Old attack"), ("skill", 1, "Old"), ("skill", 2, "Shared"),
                                    ("support", 1, "Old passive")])
        self.assertEqual(db.execute("SELECT style_id,page FROM character_forms").fetchall(),
                         [(1, "Test"), (2, "Test (Second)")])

    def test_two_pages_for_one_style_fail(self):
        with self.assertRaisesRegex(ValueError, "same style"):
            av.styles({"A": self.default, "B": self.default})

    def test_a_team_is_mapped_only_when_it_names_the_style(self):
        db, _ = build(self.wiki(["Test", "Test (Second)"]))
        team = json.dumps([{"name": "Test", "id": "1"}, {"name": "Test (Second)", "id": "1"}])
        db.execute("INSERT INTO reference_teams (raid_id,style,setup,title,characters,weapons,main_summon,support_summon,"
                   "subs,swaps,class,mc_skills,weapon_keys,setup_tags) VALUES ('r','s','x','t',?,'[]','{}','{}','[]','[]','',"
                   "'[]','{}','[]')", (team,))
        av.reference_team_forms(db)
        self.assertEqual(db.execute("SELECT style_id,state FROM reference_team_forms ORDER BY place").fetchall(),
                         [(None, "default_page_named"), (2, "style_named")])


class PageText(unittest.TestCase):
    def test_templates_keep_what_they_display(self):
        self.assertEqual(av.plain("{{InfoDes|num=1|des=Gain {{status|Shield|t=1T}}.<ref name=x />|des1=Also heal.|level1=55}}"),
                         "Gain Shield.\nAt level 55: Also heal.")

    def test_timers_keep_their_units(self):
        self.assertEqual(av._turns("{{InfoDur|type=s|duration=180}} /<br />{{InfoDur|type=t|duration=3}}"), "180 sec /\n3 turns")
        self.assertEqual(av._turns("{{InfoCd|num=1|cooldown=8|level1=55|cooldown1=7}}"), "8 turns\nLvl 55: 7 turns")
        self.assertEqual(av._turns("-"), "-")


if __name__ == "__main__":
    unittest.main()
