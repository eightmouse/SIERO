import sqlite3
import unittest
from unittest import mock

from pipeline.siero_pipeline import guards


def pack(*rows):
    db = sqlite3.connect(":memory:")
    db.execute("CREATE TABLE effects (source_kind, source_id, stat, value_json, condition)")
    db.executemany("INSERT INTO effects VALUES (?,?,?,?,?)", rows)
    return db


def row(source="1040000000:1:0", stat="atk", condition=None, value="{}", kind="weapon_skill"):
    return (kind, source, stat, value, condition)


class MarkerTests(unittest.TestCase):
    def test_runtime_only_markers_are_refused_wherever_they_stand(self):
        for condition in ("race:primal", "recipients:x", "element:fire;cost:Take damage", "position:2", "mc_only; Race:human"):
            self.assertEqual(len(guards.violations(pack(row(condition=condition)))), 1, condition)
        self.assertEqual(len(guards.violations(pack(row(kind="summon_aura", condition="race:x")))), 1)

    def test_the_conditions_a_pack_writes_pass(self):
        rows = [row(stat=str(i), condition=c) for i, c in enumerate(
            (None, "element:fire", "target:x;element:water", "specialty:staff", "mc_only", "main_weapon", "unclear",
             "battle:foes with Bounty", "weapon_type:sabre"))]
        self.assertEqual(guards.violations(pack(*rows)), [])


class WithdrawnTests(unittest.TestCase):
    def test_each_of_the_25_is_refused(self):
        self.assertEqual(len(guards.WITHDRAWN), 25)
        for source, stat in guards.WITHDRAWN:
            self.assertEqual(len(guards.violations(pack(row(source, stat)))), 1, source)

    def test_other_records_of_the_same_weapons_pass(self):
        source, stat = "1040416600:2:120", "skill_damage_cap"
        self.assertEqual(guards.violations(pack(row(source, "atk"), row("1040416600:1:0", stat), row(source, stat, kind="summon_aura"))), [])

    def test_only_the_exact_reviewed_value_may_return(self):
        key = ("1040416600:2:120", "skill_damage_cap")
        with mock.patch.dict(guards.REVIEWED, {key: '{"values": [1]}'}):
            self.assertEqual(guards.violations(pack(row(*key, value='{"values": [1]}'))), [])
            self.assertEqual(len(guards.violations(pack(row(*key, value='{"values": [2]}')))), 1)


if __name__ == "__main__":
    unittest.main()
