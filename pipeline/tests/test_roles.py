import sqlite3
import unittest

from pipeline.siero_pipeline.roles import profile, roles_of


def db_with(effects, skills):
    db = sqlite3.connect(":memory:")
    db.execute("CREATE TABLE effects (source_kind, source_id, stat, modifier_group, value_json, condition, note)")
    db.execute("CREATE TABLE character_skills (character_id, kind, ix, name, description, cooldown)")
    db.executemany("INSERT INTO effects VALUES (?, ?, ?, 'other', ?, ?, ?)", effects)
    db.executemany("INSERT INTO character_skills VALUES (?, ?, ?, ?, ?, NULL)", skills)
    return db


class RoleTest(unittest.TestCase):
    def test_team_buffer_reads_as_support(self):
        db = db_with([("character_skill", "c:skill:1", "atk_up", '{"value": 20}', "target:team", "ATK Up"),
                      ("character_skill", "c:skill:2", "ta_up", '{"value": 20}', "target:team", "TA Up")], [])
        roles, _ = roles_of(profile(db, "c"))
        self.assertIn("support", roles)

    def test_damage_style_and_back_row(self):
        db = db_with([("ougi", "c:ougi:1", "ougi_multiplier", '{"value": 1250}', "target:self", "Ougi"),
                      ("character_skill", "c:skill:1", "ougi_again", '{"value": null}', "target:self", "C.A. Reactivation")],
                     [("c", "skill", 1, "Blades", "10-hit, 300% Fire damage to a foe."),
                      ("c", "support", 1, "Passive", "Boost to fire allies' DMG cap. (Takes effect even when c is a sub ally.)")])
        p = profile(db, "c")
        roles, mix = roles_of(p)
        self.assertIn("attacker", roles)
        self.assertGreater(mix["ca"], mix["na"])
        self.assertGreater(mix["skill"], 0)
        self.assertEqual(p["backline"], ["Passive"])


class StrengthTest(unittest.TestCase):
    def test_bigger_and_longer_buffs_rank_higher(self):
        small = db_with([("character_skill", "c:skill:1", "atk_up", '{"value": 10, "turns": 1, "cooldown": 7}', "target:team", "ATK Up")], [])
        big = db_with([("character_skill", "c:skill:1", "atk_up", '{"value": 30, "turns": 4, "cooldown": 5}', "target:team", "ATK Up")], [])
        self.assertGreater(profile(big, "c")["strength"]["support"], profile(small, "c")["strength"]["support"])


if __name__ == "__main__":
    unittest.main()
