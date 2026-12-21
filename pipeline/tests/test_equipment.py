import unittest

from pipeline.siero_pipeline import equipment as eq


class EquipmentTests(unittest.TestCase):
    def test_unaligned_or_missing_point_never_borrows_another_level(self):
        row = dict(labels=["Might"], column_status="aligned",
                   cells=[dict(skill_level=10, status="source_stated", unit="%", value=16)])
        clause = dict(recipient=dict(kind="element", value="fire"), label="Might",
                      conditions=[], status="partial")
        record = dict(name="Test", family="Might", clauses=[clause], table_rows=[row])
        self.assertEqual(eq.samples(record, 10, "fire"), {"atk": 16})
        with self.assertRaises(ValueError):
            eq.samples(record, 9, "fire")
        with self.assertRaises(ValueError):
            eq.samples(record, 10, "earth")
        record["table_rows"].append(row)
        with self.assertRaises(ValueError):
            eq.samples(record, 10, "fire")

    def test_explicit_bound_is_not_a_curve(self):
        clause = dict(kind="elemental atk", recipient_element="fire", foe_element=None,
                      status="bound_only", value_upper_bound=130)
        state = dict(uncap=4, role="main", clauses=[clause], minimum_level=None)
        constraints = [dict(kind="maximum_count", count=5, element="fire")]
        page = dict(auras_by_explicit_state=[state], source_constraints=constraints)
        entry = dict(element="fire", page_evidence=page)
        for role in ("main", "support"):
            self.assertEqual(eq.aura(entry, role, 4, None, "fire", "wind", 4), {})
            self.assertEqual(eq.aura(entry, role, 4, None, "fire", "wind", 5),
                             {"elemental": 130, "required_count": 5})
        self.assertEqual(eq.aura(entry, "sub_aura", 4, None, "fire", "wind", 5), {})
        constraints.clear()
        self.assertEqual(eq.aura(entry, "main", 4, None, "fire", "wind", 5), {})

    def test_aura_slot_and_stat_slot_use_independent_evidence(self):
        clause = dict(kind="allies' hp", recipient_element="fire", foe_element=None,
                      status="source_stated", value=20, unit="%", conditions=[])
        state = dict(uncap=3, role="sub", clauses=[clause], minimum_level=None)
        page = dict(auras_by_explicit_state=[state], stats_by_level=[dict(level=100, atk=1680)])
        entry = dict(element="fire", page_evidence=page, profiles=[dict(source_maximum=dict(raw="5"))])

        def get(role, **fields):
            return eq.profile(entry, role, 3, dict(role=role, **fields), "fire", "wind", 5)

        self.assertEqual(get("sub_aura")["atk"], 0)
        self.assertEqual(get("stat_sub", level=100)["atk"], 1680)
        with self.assertRaises(ValueError):
            get("stat_sub", level=99)
        with self.assertRaises(ValueError):
            get("sub_aura", atk=1680)
        with self.assertRaises(ValueError):
            get("main", level=100)
