import sqlite3
import unittest

from pipeline.siero_pipeline import art_aliases


class ArtAliasTests(unittest.TestCase):
    ROW = (("1", "9", "Cosmic Sword"),)

    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.executescript("CREATE TABLE meta(key PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE weapons(id, name)")

    def test_round_trip_keeps_the_catalog_id_as_the_identity(self):
        self.db.execute("INSERT INTO weapons VALUES ('1', 'Cosmic Sword')")
        self.assertEqual(art_aliases.load(self.db), {})
        art_aliases.write(self.db, self.ROW)
        self.assertEqual(art_aliases.load(self.db), {"weapons": {"1": "9"}})
        self.assertEqual(self.db.execute("SELECT id FROM weapons").fetchall(), [("1",)])

    def test_refuses_a_wrong_name_or_a_picture_that_is_an_item(self):
        self.db.execute("INSERT INTO weapons VALUES ('1', 'Other')")
        with self.assertRaisesRegex(ValueError, "expects"):
            art_aliases.write(self.db, self.ROW)
        self.db.executescript("UPDATE weapons SET name = 'Cosmic Sword'; INSERT INTO weapons VALUES ('9', 'Real item')")
        with self.assertRaisesRegex(ValueError, "item of its own"):
            art_aliases.write(self.db, self.ROW)

    def test_ten_distinct_pairs(self):
        catalog, pictures, _ = zip(*art_aliases.WEAPONS)
        self.assertEqual(len(set(catalog) | set(pictures)), 20)


if __name__ == "__main__":
    unittest.main()
