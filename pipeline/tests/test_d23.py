import unittest

from pipeline.siero_pipeline import d23


class D23Tests(unittest.TestCase):
    def test_tooltip_kept_separate_from_active_clause(self):
        raw = "Boost to Fire allies' <span class='tooltip'>multiattack rate (Boost rises based on turns passed)<span class='tooltiptext'>30% TA + 50% DA at max stacks</span></span>."
        text, notes = d23.cargo_text(raw)
        clause = d23.clauses(text, notes)[0]
        self.assertEqual(clause["status"], "conditional_unresolved")
        self.assertIsNone(clause["value"])
        self.assertEqual(clause["maximum_observation"]["ta_percent"], 30)

    def test_count_upper_bound_is_not_fixed(self):
        text, notes = d23.cargo_text("Boost to Fire [[Damage Formula|Elemental]] ATK based on number of [[:Category:Fire Summons|Fire summons]] equipped (Up to 130%).")
        clause = d23.clauses(text, notes)[0]
        self.assertEqual(clause["value_upper_bound"], 130)
        self.assertIsNone(clause["value"])
        self.assertEqual(clause["conditions"][0]["scaling"], "unresolved")

    def test_recipient_foe_and_weapon_family(self):
        effect = d23.clauses("7% boost to Fire allies' damage dealt against Wind foes.")[0]
        self.assertEqual((effect["recipient_element"], effect["foe_element"], effect["value"]), ("fire", "wind", 7))
        boost = d23.clauses("80% boost to Fire's, Hellfire's, and Inferno's weapon skills.")[0]
        self.assertEqual(boost["weapon_families"], ["Fire's", "Hellfire's", "Inferno's"])
        self.assertIsNone(boost["recipient_element"])

    def test_nested_stack_claim_keeps_all_children(self):
        body = "<ul><li>Stacks with <span class='tooltip'>Sword<span class='tooltiptext'><ul><li>A</li><li>B</li></ul></span></span> skill.</li></ul>"
        parent = list(d23.paragraphs_and_lists(body))[-1]
        text, notes = d23.visible(parent)
        self.assertIn("Stacks with Sword skill.", text)
        self.assertIn("A", notes)
        self.assertIn("B", notes)

    def test_page_labeled_progression_and_blank_distinctions(self):
        body = """<table><tr><th>Earth</th><th>HP</th><th>ATK</th></tr>
        <tr><th>Level 250</th><td>100</td><td>200</td></tr></table>
        <table><tr><th>ID</th><td>sample</td></tr></table>
        <table><tr><th>Aura - Sample</th></tr>
        <tr><th>6★</th><td>At level 250: 150% boost to all Elemental ATK.</td></tr>
        <tr><th>Call - Sample</th></tr><tr><th>6★</th><td>Call text</td></tr></table>"""
        fields = {f"{prefix}{n}": {"state": "blank", "raw": ""} for prefix in ("hp", "atk", "aura", "subaura") for n in range(1, 6)}
        fields["hp5"], fields["atk5"] = {"state": "present", "raw": "100"}, {"state": "present", "raw": "200"}
        result = d23.inspect_page("sample", {"body": body}, fields)
        self.assertEqual(result["stats_by_level"][0]["cargo_field_pairs"], [{"hp": "hp5", "atk": "atk5"}])
        self.assertEqual(len(result["auras_by_explicit_state"]), 1)
        self.assertEqual(result["auras_by_explicit_state"][0]["cargo_candidates"], [])
        self.assertEqual(result["explicit_stat_aura_links"][0]["level"], 250)
