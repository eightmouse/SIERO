import unittest

from pipeline.siero_pipeline.character_effects import _cooldown, statuses


class StatusTests(unittest.TestCase):
    def test_values_targets_and_groups(self):
        got = statuses("All allies gain {{status|ATK Up|a=20%|t=3T|m=n}}.<br />Inflict {{status|DEF Down|a=25%|t=180s}}.")
        self.assertEqual([(e["stat"], e["group"], e["value"], e["target"]) for e in got],
                         [("atk_up", "normal", 20.0, "team"), ("def_down", "other", 25.0, "foe")])
        self.assertEqual(got[0]["turns"], 3.0)

    def test_self_buffs_and_level_upgrades(self):
        text = "Inflict {{status|Foxflame|t=3T}}.|des1=All allies gain {{status|DA Up|a=30%|t=3T}}"
        got = statuses(text)
        self.assertEqual(got[1]["target"], "team")
        self.assertEqual(statuses("Gain {{status|Guaranteed TA|t=1T}}")[0]["target"], "self")

    def test_unknown_statuses_are_kept_but_marked(self):
        self.assertEqual(statuses("Gain {{status|Ruinmaker+}}")[0]["stat"], "status")

    def test_best_cooldown(self):
        self.assertEqual(_cooldown("{{InfoCd|num=1|cooldown=6|cooldown1=5|level1=55}}"), 5.0)


if __name__ == "__main__":
    unittest.main()


class StatusListTest(unittest.TestCase):
    def test_description_names_the_stats(self):
        from pipeline.siero_pipeline.character_effects import detail_stats
        self.assertEqual(detail_stats("ATK, DMG cap, and charge bar gain are boosted based on lvl (Max: 5)"), ["atk_up", "damage_cap_up", "charge_gain"])
        self.assertEqual(detail_stats("All wind allies' DEF and multiattack rate are boosted"), ["def_up", "da_up"])
        self.assertEqual(detail_stats("Multiattack rate is lowered based on lvl"), ["da_down"])
        self.assertEqual(detail_stats("Consumed by Gabriel's skills (Max: 8)"), [])

    def test_compound_and_m_code_values(self):
        from pipeline.siero_pipeline.character_effects import statuses
        got = statuses("Gain {{status|Thunderbolt of Disaster|a=10% ATK Up / 10% Skill accuracy|m=p}} and {{status|Salted Wound (Arvess Fermare)|a=230%|t=1T|m=ass}}.")
        self.assertEqual([(e["stat"], e["group"], e["value"]) for e in got], [("atk_up", "perpetuity", 10.0), ("atk_up", "assassin", 230.0)])

    def test_prose_actions_count_as_unread(self):
        from pipeline.siero_pipeline.character_effects import prose_effects
        got = prose_effects("Gaze into crystal ball.<br />All Earth allies gain 1 random buff.<br />200% Earth damage to a foe.<br />(Can't recast.)")
        self.assertEqual(len(got), 1)
        self.assertEqual(got[0]["stat"], "status")

    def test_prose_with_numbers_is_calculated(self):
        from pipeline.siero_pipeline.character_effects import classify_prose, recast_once, prose_effects
        self.assertEqual(classify_prose("3-turn cut to Water allies' skill cooldowns")["target"], "team")
        self.assertEqual(classify_prose("1-turn cut to skill cooldowns")["stat"], "cooldown_cut")
        self.assertEqual(classify_prose("End cooldown for caster's other skills")["stat"], "cooldown_reset")
        self.assertEqual(classify_prose("2-turn cut to Earth allies' debuff durations")["group"], "survival")
        self.assertEqual(classify_prose("1-turn extension to all allies' buffs")["value"], 1.0)
        self.assertTrue(recast_once("Gain X. (Can't recast.)"))
        self.assertFalse(recast_once("Gain X. (Can't recast.)|level1=95|des1=Can now be recast."))
        self.assertEqual(prose_effects("Gain {{status|ATK Up|a=20%}} and 2-turn cut to debuffs."), [])

    def test_modes_are_kept_apart(self):
        from pipeline.siero_pipeline.character_effects import effects_by_mode
        text = ("All allies gain {{status|Charge Bar|a=30%}}.<br />'''When in Blade mode:'''<br />"
                "All allies also gain {{status|ATK Up|a=20%|t=3T}}.<br />'''When in Shield mode:'''<br />"
                "All allies also gain {{status|DEF Up|a=20%|t=3T}}.")
        self.assertEqual([e.get("mode") for e in effects_by_mode(text)], [None, "Blade", "Shield"])


class RaidThreatTest(unittest.TestCase):
    def test_profile_reads_debuffs_dispels_and_wipes(self):
        from pipeline.siero_pipeline.raid_threats import profile
        p = profile(["*'''Iblis'''\n: 18-hits of random element damage.\n: Inflicts {{status|Skill Seal|t=2T}} and {{status|Petrified (Ally)|t=2T}}.\n"
                     ":# Removes all buffs on all allies.\n*'''Paradise Lost'''\n: 9,999,999 static damage to all allies.\n"
                     "*Immune to {{status|Coldcage}}."])
        self.assertEqual(p["debuff"], 4.0)
        self.assertEqual(p["dispel"], 3.0)
        self.assertEqual(p["burst"], 1.0)
        self.assertTrue(p["wipe"])


class SourcesTest(unittest.TestCase):
    def test_summary_names_places_and_costs(self):
        from pipeline.siero_pipeline.sources import summarize
        t = ('<div class="obtain-list-item"><span class="tooltip">[[File:Loc.png|56px]]<span class="tooltiptext">Chapter: [[X#Y|30]]</span></span> '
             '[[Colossus (Raid)#Extreme|Colossus Omega (Extreme)]]</div><div class="obtain-list-item"><span class="image_link">'
             '[[File:Renown Pendant square.png|25px|link=Renown Pendant]] [[Renown Pendant|Renown Pendant]] ×2,500</span></div>')
        self.assertEqual(summarize(t), "Colossus Omega (Extreme) · Renown Pendant ×2,500")
        self.assertEqual(summarize("[[Premium Draw]] <br /> [[Classic Draw]]"), "Premium Draw · Classic Draw")


class RaidInfoTest(unittest.TestCase):
    def test_hosting_and_blue_chest(self):
        from pipeline.siero_pipeline.content import raid_info
        body = ("|cost_host = 30 AP, {{Itm|Green Dragon Eye,3}}\n|cost_join = Rank 101+, 3 EP\n|participants = 30\n"
                "|loot_blue_contribution = 18.5%\n|loot_blue_contribution_min = {{ #expr: 155500000 / 100 * 0.185 round -3 }}\n|loot_notes = x\n")
        info = raid_info(body)
        self.assertEqual(info["host"], "30 AP, 3× Green Dragon Eye")
        self.assertEqual(info["players"], 30)
        self.assertEqual(info["blue_pct"], "18.5%")
        self.assertEqual(info["blue_honors"], 288000)


class UsesAndCooldownTest(unittest.TestCase):
    def test_n_uses_limit_an_indefinite_status(self):
        from pipeline.siero_pipeline.character_effects import statuses
        e = statuses("All allies gain {{Status|Guaranteed TA|n=1|t=i}}.")[0]
        self.assertEqual(e["turns"], 1.0)

    def test_cooldown_upon_use_wins(self):
        from pipeline.siero_pipeline.character_effects import _cooldown
        cd = "{{tt|Ready in <br /> {{InfoCd|num=0|cooldown=2}}|2-turn cooldown at start of battle.}} / <br /> {{tt|{{InfoCd|num=0|cooldown=8}}|8-turn cooldown upon use.}}"
        self.assertEqual(_cooldown(cd), 8.0)
        self.assertEqual(_cooldown("{{InfoCd|num=0|cooldown=6|cooldown1=5}}"), 5.0)
