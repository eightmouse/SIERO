import unittest

from pipeline.siero_pipeline import d24


def status(label, metadata):
    return f'<span class="tooltip">[[Status Effects|{label}]]<span class="tooltiptext">{metadata}</span></span>'


class D24Tests(unittest.TestCase):
    def test_end_turn_trigger_recipient_and_strength(self):
        raw = "'''At end of turn when another Fire ally took damage from a foe that turn:'''<br />Tsubasa gains " + status("Charge Bar +20%", "Instant boost<br /><span class='hr'></span><strong>Strength</strong>: 20%")
        rows = d24.rendered(raw, "Tsubasa", "support")
        self.assertEqual(len(rows), 2)
        effect = rows[1]["status_observations"][0]
        self.assertEqual(effect["recipient"]["kind"], "self")
        self.assertEqual(effect["value"]["value"], 20)
        self.assertEqual(rows[1]["trigger"]["participant"], "another_ally")
        self.assertEqual(rows[1]["trigger"]["evaluation_time"], "end_of_turn")

    def test_duration_uses_cap_and_accuracy_remain_separate(self):
        raw = "Gain " + status("50% Healing Up (Stackable / Max: 100%) (1 time)", "<strong>Strength</strong>: 50% (Max: 100%)<span class='hr'></span><strong>Duration</strong>: 3.5 turns<span class='hr'></span>[[Debuff Resistance|Base Accuracy]]: 120%")
        effect = d24.rendered_statuses(raw, "Yuel")[0]
        self.assertEqual(effect["duration"]["value"], 3.5)
        self.assertEqual(effect["uses"], 1)
        self.assertEqual(effect["cap"]["value"], 100)
        self.assertEqual(effect["base_accuracy"]["value"], 120)
        self.assertEqual(d24.duration("180 seconds")["unit"], "seconds")
        self.assertEqual(d24.duration("Indefinite")["unit"], "indefinite")

    def test_level_branch_and_nested_status_templates(self):
        field = {"field": "a1_effdesc", "raw": "{{InfoDes|num=1|des=Inflict {{status|Foxflame|acc=120%|t=3T}}.|des1=Gain {{status|DA Up|a=30%|t=3T}} and [[Link|label]].|level1=90}}"}
        branches = d24.page_payload(field)["payload_branches"]
        self.assertEqual(branches[0]["level_labels"], [])
        self.assertEqual(branches[1]["level_labels"], ["90"])
        self.assertEqual(branches[1]["status_templates"][0]["parameters"], [{"name": "a", "raw": "30%"}, {"name": "t", "raw": "3T"}])

    def test_status_reference_is_not_application(self):
        raw = "Supplement all allies' damage against foes with " + status("Foxflame", "Status information") + " (Damage cap: 30,000)."
        effect = d24.rendered_statuses(raw, "Yuel")[0]
        self.assertEqual(effect["occurrence"], "condition_reference")

    def test_another_ally_and_team_recipient(self):
        self.assertEqual(d24.target("Grant another Dark ally", "Orologia")["kind"], "another_ally")
        self.assertEqual(d24.target("All Dark allies gain", "Orologia")["kind"], "all_allies")
        self.assertEqual(d24.target("Unspecified effect", "Orologia")["kind"], "unresolved")

    def test_hit_and_dispel_counts_are_source_observations(self):
        actions = d24.actions("4-hit, 100% Fire damage to a foe (Damage cap: ~155,000 per hit). Remove 1 buff.", "Yuel", "skill")
        hit = next(a for a in actions if a["family"] == "multi_hit")
        cap = next(a for a in actions if a["family"] == "damage_or_healing_cap")
        dispel = next(a for a in actions if a["family"] == "dispel")
        self.assertEqual(hit["count_observation"], 4)
        self.assertEqual(cap["scope"], "per hit")
        self.assertEqual(cap["value"]["status"], "estimated")
        self.assertEqual(dispel["count_observation"], 1)
