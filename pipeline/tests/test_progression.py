import unittest

from pipeline.siero_pipeline import progression as p


class ProgressionTests(unittest.TestCase):
    def test_identity_and_slot_ambiguity(self):
        default = dict(source_title=dict(raw="Standard"))
        other = dict(source_title=dict(raw="Alternate"))
        entry = dict(catalog_id="42", candidates=[default, other])
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            p.form(entry)
        self.assertIs(p.form(entry, "Standard"), default)
        skill = dict(name="Heal", form_status="single_form_evidence",
                     page_slot_matches=[dict(form_source="A")],
                     source_obtain=dict(raw="Lvl 45<br />Enhanced at level 55"))
        self.assertTrue(p.base_skill([skill], "A", 45, "Heal"))
        self.assertFalse(p.base_skill([skill], "A", 44, "Heal"))
        self.assertFalse(p.base_skill([skill], "B", 55, "Heal"))
        self.assertFalse(p.base_skill([skill, skill], "A", 55, "Heal"))
        skill["source_obtain"] = dict(raw="Enhanced at level 55")
        self.assertFalse(p.base_skill([skill], "A", 55, "Heal"))

    def test_slot_requires_owner_and_original_index(self):
        def row(owner, name, slot):
            return dict(legacy_key=[owner, 0, name], candidates=[dict(source_slot=dict(raw=slot))])

        rows = [row(None, "Unbound", "s1"), row("42", "One", "s1"), row("42", "Two", "ex1")]
        self.assertEqual(p.slots(dict(ability_candidates=dict(class_skills=rows))),
                         {"42:One": "42:s1", "42:Two": "42:ex1"})

    def test_missing_uncap_and_missing_observation_are_not_pack(self):
        entry = dict(catalog_id="42", legacy_max_uncap=4, candidates=[dict(progression_fields={})])
        for unknown in (None, False, -1, 5, "4"):
            with self.assertRaisesRegex(ValueError, "stage"):
                p.stage(entry, unknown)
        with self.assertRaisesRegex(ValueError, "unresolved"):
            p.stone(entry, 4, None, "fire")
        with self.assertRaisesRegex(ValueError, "unresolved"):
            p.stone(entry, 3, "pack", "fire")
        self.assertIsNone(p.stone(entry, 4, "pack", "fire"))

    def test_no_guess_from_field_suffix_or_conditional_cap(self):
        fields = {f"subaura{k}": dict(state="blank") for k in range(1, 6)}
        fields.update(atk1=dict(raw="450"), aura2=dict(raw="80% boost to Fire [[Damage Formula|Elemental]] ATK."))
        entry = dict(catalog_id="42", legacy_max_uncap=4, candidates=[dict(progression_fields=fields)])
        state = dict(atk=450, main="aura2", sub="none")
        self.assertEqual(p.stone(entry, 3, state, "fire"), dict(stage=3, atk=450, elemental=80))
        with self.assertRaisesRegex(ValueError, "unresolved"):
            p.stone(entry, 3, state, "water")
        fields["aura2"]["raw"] += " Depends on summon count."
        with self.assertRaisesRegex(ValueError, "unresolved"):
            p.stone(entry, 3, state, "fire")
