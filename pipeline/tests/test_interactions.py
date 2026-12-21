import unittest

from pipeline.siero_pipeline import d24, interactions as m


class InteractionTests(unittest.TestCase):
    def test_trigger_is_not_starting_bar(self):
        text = ("'''At end of turn when another Fire ally took damage from a foe that turn:'''<br />"
                'Tsubasa gains <span class="tooltip">[[Status Effects|Charge Bar +20%]]'
                '<span class="tooltiptext"><strong>Strength</strong>: 20%</span></span>')
        record = dict(name="We're Squad", sections=d24.rendered(text, "Tsubasa", "support"))
        state = dict(time="end_of_turn", participant="another_fire_ally", event="foe_damage")
        self.assertEqual(set(m.payload(record, state)), {"observations"})
        for change in [dict(time="opening"), dict(event="self_damage"), dict(participant="self")]:
            self.assertFalse(m.payload(record, dict(state, **change)))

    def test_stack_cap_requires_evidence(self):
        stat = dict(stackable_label=True, value=dict(status="source_stated", value=10),
                    cap=dict(status="source_stated", value=40))
        self.assertEqual([m.stacked(stat, n) for n in [0, 1, 3, 8]], [0, 10, 30, 40])
        for n in [True, None, -1, 1.5]:
            with self.assertRaises(ValueError):
                m.stacked(stat, n)
        for change in [dict(stackable_label=False), dict(cap=dict(status="unresolved"))]:
            with self.assertRaises(ValueError):
                m.stacked(dict(stat, **change), 2)

    def test_variant_needs_every_prerequisite(self):
        record = dict(identity=dict(source_slot=dict(raw="3a")))
        state = dict(mode="manual", level=45, causal_intervention=4, selected_slot="3a",
                     target="another_dark_ally")
        self.assertTrue(m.choice(record, state))
        for key in state:
            self.assertFalse(m.choice(record, {k: v for k, v in state.items() if k != key}))
