import json
import sqlite3
import unittest
from pathlib import Path

from pipeline.siero_pipeline import ability_variants as av
from pipeline.siero_pipeline import character_effects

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


class Labels(unittest.TestCase):
    def test_known_labels(self):
        self.assertEqual(av.parse_label("character_skills", "3b", None), ("skill", 3, "b", None))
        self.assertEqual(av.parse_label("character_skills", "1-2", None), ("skill", 1, "", 2))
        self.assertEqual(av.parse_label("character_passives", "emp2", None)[0], "transcended_mastery")
        self.assertEqual(av.parse_label("character_passives", "domain", "Radiance of the Eternal")[0], "radiance")

    def test_unknown_labels_fail(self):
        for table, label, obtain in (("character_skills", "5", None), ("character_skills", "2c", None),
                                     ("character_skills", "", None), ("character_passives", "emp3", None),
                                     ("character_passives", "domain", "Something else"), ("character_ougi", "x", None)):
            with self.assertRaises(ValueError, msg=label):
                av.parse_label(table, label, obtain)


class OneStyle(unittest.TestCase):
    pages = {"Test": page("1", {"a1": "Base", "a1a": "Other"})}

    def test_alternate_set_is_kept_apart_and_not_evaluated(self):
        db, _ = build(Wiki(self.pages, skills=[row("1", "Base"), row("1a", "Other"), row("2a", "Second other")],
                           passives=[row("emp", "Mastery"), row("emp2", "Higher", description="x")]))
        # One row stays at slot 0 for readers that don't list the table yet.
        self.assertEqual(base(db), [("skill", 0, "Other"), ("skill", 1, "Base"), ("support", 0, "Mastery")])
        rows = db.execute("SELECT name,track,set_id,effects_state,replaces_state,condition_state,in_character_skills"
                          " FROM character_ability_variants ORDER BY name").fetchall()
        self.assertEqual([r[0] for r in rows], ["Higher", "Mastery", "Other", "Second other"])
        self.assertTrue(all(r[3:6] == ("not_read", "not_established", "not_established") for r in rows))
        self.assertEqual([r[6] for r in rows], [0, 1, 1, 0])
        self.assertEqual(db.execute("SELECT COUNT(*) FROM effects").fetchone()[0], 0)

    def test_two_different_base_abilities_in_one_slot_fail(self):
        with self.assertRaisesRegex(ValueError, "Two different abilities"):
            build(Wiki(self.pages, skills=[row("1", "Base"), row("1", "Another")]))

    def test_a_list_that_misses_a_page_ability_says_so(self):
        db, _ = build(Wiki(self.pages, skills=[row("1", "Base")]))
        self.assertEqual(db.execute("SELECT accounts_for_page,missing FROM character_ability_lists").fetchone(),
                         (0, json.dumps(["Other"])))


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
        self.assertEqual(db.execute("SELECT name,style_id,exclusive_group FROM character_ability_variants ORDER BY name").fetchall(),
                         [(n, 2, "style:1") for n in ("New", "New attack", "New passive", "Shared")])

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


class Requirements(unittest.TestCase):
    CANNON = ("3040088000", 1, "ougi", "Full Metal Cannon")

    def forms(self, label):
        return {"3040088000": {1: ("Yngwie", "{{Character\n|ougi4_label= " + label + "\n}}")}}

    def test_the_limit_is_read_with_its_page_words(self):
        found = character_effects.requirements(self.forms("{{InfoSkillUpgrade|text=After 5★ - Tough Guy mode:}}<br />"))
        self.assertEqual(found, {self.CANNON: "battle:Tough Guy mode"})

    def test_missing_page_words_stop_the_build(self):
        with self.assertRaisesRegex(ValueError, "no longer in"):
            character_effects.requirements(self.forms("Normal mode:"))


if __name__ == "__main__":
    unittest.main()
