import sqlite3
import unittest

from pipeline.siero_pipeline import summon_auras

A, B = "100% boost to Fire Elemental ATK.", "120% boost to Fire Elemental ATK."


def pack(top=4, aura=B, sub=None, rarity="SSR"):
    db = sqlite3.connect(":memory:")
    db.execute("CREATE TABLE summons (id, rarity, max_uncap, aura, sub_aura)")
    db.execute("CREATE TABLE summon_auras (id, uncap, role, text)")
    db.execute("CREATE TABLE effects (source_kind, source_id, stat, modifier_group, value_json, condition, certainty, note)")
    db.execute("INSERT INTO summons VALUES ('1', ?, ?, ?, ?)", (rarity, top, aura, sub))
    return db


def add(db, uncap, text=B, role="main", item="1"):
    db.execute("INSERT INTO summon_auras VALUES (?,?,?,?)", (item, uncap, role, text))
    return db


class WriteTests(unittest.TestCase):
    def test_only_saved_texts_at_uncaps_the_summon_has(self):
        db = pack()
        row = {"id": "1", "aura1": "", "aura2": A, "aura3": B, "aura4": B, "subaura3": A}
        self.assertEqual(summon_auras.write(db, [row]), 3)
        self.assertEqual(db.execute("SELECT uncap, role FROM summon_auras ORDER BY uncap, role").fetchall(),
                         [(3, "main"), (4, "main"), (4, "sub")])
        self.assertEqual(db.execute("SELECT source_kind, source_id, note FROM effects ORDER BY source_id").fetchall(),
                         [("summon_aura_uncap", "1:main:3", "main"), ("summon_aura_uncap", "1:main:4", "main"),
                          ("summon_aura_uncap", "1:sub:4", "sub")])

    def test_a_transcending_summon_gets_no_row_at_six(self):
        db = pack(top=6)
        summon_auras.write(db, [{"id": "1", "aura4": B, "aura5": B}])
        self.assertEqual(db.execute("SELECT uncap FROM summon_auras").fetchall(), [(5,)])


class GuardTests(unittest.TestCase):
    def test_rows_that_agree_pass_and_a_missing_row_is_allowed(self):
        self.assertEqual(summon_auras.violations(add(add(pack(), 3, A), 4)), [])
        self.assertEqual(summon_auras.violations(pack()), [])
        self.assertEqual(summon_auras.violations(add(pack(top=6), 5, A)), [])

    def test_each_break_is_refused(self):
        cases = [(add(pack(), 4, A), "differs from summons.aura"), (add(pack(), 4, A, "sub"), "differs from summons.sub_aura"),
                 (add(pack(), 5), "not an uncap"), (add(pack(top=6), 6), "not an uncap"), (add(pack(), 3, ""), "empty"),
                 (add(pack(rarity="SR"), 3), "not an uncap"), (add(pack(), 3, item="2"), "not an uncap")]
        db = pack()
        db.execute("INSERT INTO effects (source_kind, source_id) VALUES ('summon_aura_uncap', '1:main:3')")
        cases.append((db, "without their text row"))
        for db, why in cases:
            found = summon_auras.violations(db)
            self.assertEqual(len(found), 1, (why, found))
            self.assertIn(why, found[0])


if __name__ == "__main__":
    unittest.main()
