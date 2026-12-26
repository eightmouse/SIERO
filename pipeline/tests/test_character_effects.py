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

    def test_join_cost_written_on_the_host_line(self):
        from pipeline.siero_pipeline.content import raid_info
        body = ("|cost_host=100 AP, {{Itm|Galbinus Centrum,5}}|cost_join=Rank 120+, 3 EP\n|participants=30\n"
                "|unlock=Rank 120+\n")
        info = raid_info(body)
        self.assertEqual(info["host"], "100 AP, 5× Galbinus Centrum")
        self.assertEqual(info["join"], "Rank 120+, 3 EP")
        self.assertEqual(info["players"], 30)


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


class SkillTargetedTest(unittest.TestCase):
    """Cooldown effects that name one of the character's own skills."""

    def test_end_cooldown_and_activate_name_the_skill(self):
        from pipeline.siero_pipeline.character_effects import prose_effects
        got = prose_effects("End cooldown for {{CharacterSkill2|Aglovale and Tor|1}}.<br />Activate {{CharacterSkill2|Aglovale and Tor|3}}.")
        self.assertEqual([(e["stat"], e["only"]) for e in got], [("cooldown_reset", ["skill:1"]), ("cooldown_reset", ["skill:3"])])

    def test_cut_to_one_skills_cooldown(self):
        from pipeline.siero_pipeline.character_effects import prose_effects
        got = prose_effects("2-turn cut to {{CharacterSkill2|Zeta|2}}'s cooldown.")
        self.assertEqual((got[0]["stat"], got[0]["value"], got[0]["only"]), ("cooldown_cut", 2.0, ["skill:2"]))

    def test_chance_based_stays_unread(self):
        from pipeline.siero_pipeline.character_effects import prose_effects
        got = prose_effects("Chance to end cooldown for {{CharacterSkill2|Zeta|1}} upon using charge attack.")
        self.assertEqual(got[0]["stat"], "status")

    def test_another_characters_skill_stays_unread(self):
        from pipeline.siero_pipeline.character_effects import parse_page
        page = "|name=Zeta\n|a1_name=Go\n|a1_cd={{InfoCd|num=0|cooldown=5}}\n|a1_effdesc=End cooldown for {{CharacterSkill2|Vaseraga|1}}.\n"
        self.assertEqual(parse_page(page)["skills"][0]["effects"][0]["stat"], "status")


class NoNumberAndNotedTest(unittest.TestCase):
    def setUp(self):
        from pipeline.siero_pipeline import character_effects as ce
        self.ce = ce
        ce._STATUS_LIST.update({
            "immune (no limit)": "Debuffs will be nullified",
            "oreikhalkos": "Consumed by Uriel's skills (Max: 9 / Can't be removed)",
            "bounty": "Item drop rate is boosted",
            "magic crest": "Magic is amplified (Can't be removed)",
            "full moon": "ATK and DEF are gradually boosted (Can't be removed)",
        })

    def test_stats_that_need_no_number_are_read(self):
        self.assertEqual(self.ce.statuses("All allies gain {{status|Immune (No Limit)|t=1T}}")[0]["stat"], "debuff_res_up")

    def test_non_damage_statuses_are_noted(self):
        got = self.ce.statuses("Gain 1 {{status|Oreikhalkos}}. Gain {{status|Bounty}}.")
        self.assertEqual([e["stat"] for e in got], ["noted", "noted"])

    def test_vague_ones_stay_unread(self):
        # "Magic is amplified" could be damage: not enough to place, and not safe to dismiss
        self.assertEqual(self.ce.statuses("Gain 1 {{status|Magic Crest}}")[0]["stat"], "status")

    def test_gradually_boosted(self):
        self.assertEqual(self.ce.detail_stats("ATK and DEF are gradually boosted"), ["atk_up", "def_up"])


class PartiesTargetTest(unittest.TestCase):
    def test_all_parties_is_team_wide(self):
        got = statuses("All parties gain {{status|ATK Up|a=40%|t=3T|m=n}}.")
        self.assertEqual(got[0]["target"], "team")


class ChargeAttackNumbersTest(unittest.TestCase):
    @staticmethod
    def forms(body, cid="1"):
        from pipeline.siero_pipeline.character_effects import parse_page
        page = "{{Character\n|id=%s\n%s\n}}" % (cid, body)
        skill = [s for s in parse_page(page)["skills"] if s["kind"] == "ougi"][0]
        return [(f["multiplier"], f["cap"], f["condition"]) for f in skill["forms"]]

    def test_cap_comes_from_the_damage_sentence(self):
        body = ("|ougi_name=A\n|ougi_desc={{tt|500%|Massive}} Wind damage to a foe.<br />"
                "(100% Bonus Wind damage to a foe [Damage cap: ~110,000 per hit].)")
        self.assertEqual(self.forms(body), [(500.0, None, "target:self")])

    def test_stage_and_mode_numbers_carry_their_need(self):
        row = "{{tt|%s%%|x}} damage to a foe (Damage cap: ~%s)."
        body = ("|ougi_name=A\n|ougi_desc=" + row % (500, "1,000") + "\n|ougi2_name=B\n|ougi2_label=After Stage 5 Transcendence:"
                "\n|ougi2_desc=" + row % (1350, "3,000"))
        self.assertEqual(self.forms(body), [(500.0, 1000.0, "target:self"), (1350.0, 3000.0, "target:self;transcendence:5")])
        body = ("|ougi_name=A\n|ougi_desc=" + row % (450, "1,000") + "\n|ougi2_name=B\n|ougi2_label=Rampage mode:"
                "\n|ougi2_desc=" + row % (1000, "3,000"))
        self.assertEqual(self.forms(body, "3040267000"),
                         [(450.0, 1000.0, "target:self"), (1000.0, 3000.0, "target:self;battle:Rampage mode")])
        with self.assertRaises(ValueError):
            self.forms(body.replace("Rampage", "Calm"), "3040267000")


class SubAllyTest(unittest.TestCase):
    def test_back_row_effects_are_marked(self):
        from pipeline.siero_pipeline.character_effects import support_effects
        up = "All allies gain {{status|ATK Up|a=10%}}."
        got = support_effects(up + "<br />'''When Sub Ally:''' All allies gain {{status|DEF Up|a=20%}}.")
        self.assertEqual([(e["stat"], e.get("back_row")) for e in got], [("atk_up", None), ("def_up", "sub_ally")])
        got = support_effects("'''When Switching to Main Ally:''' Gain {{status|DEF Up|a=20%}}.")
        self.assertEqual([e.get("back_row") for e in got], ["switched_in"])

    def test_a_repeated_heading_in_a_level_up_note_adds_nothing(self):
        from pipeline.siero_pipeline.character_effects import support_effects
        head = "'''When Sub Ally:'''<br />"
        note = "\n|des1=Skill upgrades to:<br/>" + head + "Boost to specs."
        self.assertEqual(support_effects(head + note), [])

    def test_a_status_only_the_back_row_spends_is_marked(self):
        from pipeline.siero_pipeline.character_effects import support_effects
        text = ("MC starts with {{status|Dodge All 3}}.<br />'''When Sub Ally:'''<br />"
                "MC dodges (Consumes 1 {{status|Dodge All 1}}).")
        self.assertEqual(support_effects(text)[0]["back_row"], "sub_ally")

    def test_a_cap_is_not_bonus_damage(self):
        got = statuses("All allies gain {{status|Skill DMG Cap Boosted|a=6%}}.")
        self.assertNotEqual(got[0]["stat"], "echo")
