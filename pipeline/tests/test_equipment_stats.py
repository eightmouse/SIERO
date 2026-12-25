import sqlite3
import unittest

from pipeline.siero_pipeline.equipment_stats import stat_rows, uncaps, violations

ROW = {"atk1": "100", "hp1": "10", "atk2": "200", "hp2": "20", "atk3": "", "hp3": "0",
       "atk4": "400", "hp4": "40", "atk5": "500", "hp5": "50"}


def pack(rows, top=4, atk_max=None, hp_max=None):
    db = sqlite3.connect(":memory:")
    for table in ("weapons", "summons"):
        db.execute(f"CREATE TABLE {table} (id, rarity, max_uncap, atk_max, hp_max)")
    db.execute("CREATE TABLE equipment_stats (kind, id, uncap, atk, hp)")
    db.execute("INSERT INTO weapons VALUES ('1', 'SSR', ?, ?, ?)", (top, atk_max, hp_max))
    db.executemany("INSERT INTO equipment_stats VALUES (?,?,?,?,?)", rows)
    return db


def stats(*values, item="1", kind="weapon"):
    return [(kind, item, uncap, atk, hp) for uncap, atk, hp in values]


GOOD = stats((0, 100, 10), (3, None, None), (4, 300, 30))


class RowTests(unittest.TestCase):
    def test_one_row_for_each_uncap_the_item_has(self):
        self.assertEqual([uncaps(top) for top in (3, 4, 6, 2, None)], [(0, 3), (0, 3, 4), (0, 3, 4, 5, 6), (), ()])
        self.assertEqual([r[2:] for r in stat_rows("weapon", "1", ROW, 6)],
                         [(0, 100, 10), (3, 200, 20), (4, None, None), (5, 400, 40), (6, 500, 50)])

    def test_values_above_the_highest_uncap_are_left_out(self):
        self.assertEqual([r[2] for r in stat_rows("summon", "1", ROW, 3)], [0, 3])


class GuardTests(unittest.TestCase):
    def test_the_agreed_shape_passes(self):
        self.assertEqual(violations(pack(GOOD, atk_max=300, hp_max=30)), [])

    def test_each_break_is_refused(self):
        for rows, atk_max, why in (
                (GOOD[:2], 300, "rows for uncaps"),
                (GOOD + stats((5, 400, 40)), 300, "rows for uncaps"),
                (GOOD, 301, "differs from"),
                (stats((0, 100, 10), (3, 200, None), (4, 300, 30)), 300, "only one of"),
                (stats((0, 100, 10), (3, 400, 20), (4, 300, 30)), 300, "ATK decreases"),
                (GOOD + stats((0, 1, 1), item="2"), 300, "not an SSR"),
                (GOOD + stats((0, 1, 1), kind="summon"), 300, "not an SSR")):
            found = violations(pack(rows, atk_max=atk_max, hp_max=30))
            self.assertEqual(len(found), 1, (why, found))
            self.assertIn(why, found[0])


if __name__ == "__main__":
    unittest.main()
