"""Buff removals the composition facts read, and the immunities of the raids that ask for debuffs."""
import sqlite3
import unittest

from pipeline.siero_pipeline.composition import UNLOCKS, facts, unlock_requirements
from pipeline.siero_pipeline.raid_immunities import asks_for_debuffs, bosses, summary


def dispel(text):
    return facts(text, "skill", "water").get("dispel", False)


class DispelWordingTests(unittest.TestCase):
    def test_status_help_and_odd_spaces_do_not_hide_it(self):
        self.assertTrue(dispel("Raise foes' Tune (lands if the foe lacks resistance) lvl by 1.\nRemove 1 buff from all foes."))
        self.assertTrue(dispel("3-hit damage to a foe.\nRemove\xa01 buff."))

    def test_stripping_the_allies_too_leaves_it_out(self):
        self.assertFalse(dispel("Remove all buffs from all foes.\nRemove all buffs and debuffs from all allies."))

    def test_counted(self):
        for text in ("Remove 1 buff.", "Remove 1 buff from a foe.", "Remove 3 buffs.", "Removes 1 buff from the foe.",
                     "Remove a buff from all foes.", "Remove all buffs from all foes.",
                     "300% Water damage to all foes (Damage cap: ~660,000) and remove 1 buff.",
                     "Inflict a random debuff and remove 1 buff.",
                     "10-hit damage to a foe. Remove 2 buffs and inflict Blind.",
                     "Remove 1 buff from a foe. If successful, all allies gain C.A. DMG Up."):
            self.assertTrue(dispel(text), text)

    def test_not_counted(self):
        for text in ("Attack.\nAt level 90: Also remove 1 buff.", "From 5th cast onward: Remove 1 buff.",
                     "400% damage to a foe.\nAfter clearing 5th Fate Episode:\nRemove 1 buff.",
                     "400% damage to a foe. When foe is in Break: Remove 1 buff.",
                     "400% damage to a foe.\n(Remove 1 buff from a foe with Foxflame.)",
                     "Remove 1 buff from a foe with Foxflame.", "Remove buffs based on number of foe's debuffs (Max: 5).",
                     "Gain Cunning Ploy / When a foe uses a special attack: Consume effect and remove 2 buffs",
                     "Gain Whirlwind: Remove 1 buff from all foes (Can't be removed)", "Remove all buffs.",
                     "Remove all buffs from all other allies and foes.", "Remove all buffs and debuffs from all allies.",
                     "Remove 1 debuff from all allies.", "Act now and I'll remove a buff too!",
                     "30% chance to remove 1 buff.", "Spear: Remove 1 buff.",
                     "End cooldown for Abraxas, which will damage a foe and remove 1 buff."):
            self.assertFalse(dispel(text), text)


class FateEpisodeTests(unittest.TestCase):
    def read(self, text):
        return facts(text, "skill", "wind")

    def test_zhurong(self):
        found = self.read("Inflict Gravity on a foe.\nAfter clearing 6th Fate Episode at Zhurong's Yupei level 10:\n"
                          "Also inflict Petrified.")
        self.assertNotIn("debuffs", found)

    def test_goumang(self):
        found = self.read("4-hit, 200% Wind damage to a foe.\nInflict 10% Wind DEF Down.\n"
                          "After clearing 4th Fate Episode at Goumang's Yupei level 7:\nAlso inflict DA Down and TA Down.")
        self.assertEqual((found["hits"], found["debuffs"]), (4, ["def down"]))

    def test_longxin(self):
        found = self.read("4-hit, 150% Dark damage to a foe.\nInflict ATK Down and DEF Down.\n"
                          "After clearing 5th Fate Episode at Obsidian Longxin level 9:\nAlso inflict Debuff Res. Down.")
        self.assertEqual((found["hits"], found["debuffs"]), (4, ["atk down", "def down"]))

    def test_a_level_upgrade_is_read_as_before(self):
        self.assertEqual(self.read("Inflict DEF Down.\nAt level 90:\nAlso inflict Blind.")["debuffs"], ["def down"])

    def test_requirement_row(self):
        db = sqlite3.connect(":memory:")
        db.execute("CREATE TABLE character_skills (character_id, kind, ix, variant, description)")
        for source in UNLOCKS:
            cid, kind, ix = source.split(":")
            db.execute("INSERT INTO character_skills VALUES (?,?,?,0,?)",
                       (cid, kind, int(ix), "Inflict Gravity.\nAfter clearing 6th Fate Episode at Zhurong's Yupei "
                                            "level 10:\nAlso inflict Petrified."))
        row = unlock_requirements(db, "now")
        self.assertEqual(list(row["skills"]), list(UNLOCKS))
        self.assertEqual(row["skills"][UNLOCKS[0]], [{
            "debuffs": ["petrified"], "fate_episode": 6, "item": "Zhurong's Yupei", "level": 10,
            "text": "After clearing 6th Fate Episode at Zhurong's Yupei level 10"}])
        db.execute("UPDATE character_skills SET description='Inflict Gravity.'")
        with self.assertRaises(ValueError):
            unlock_requirements(db, "now")


def icon(name, state):
    return (f'<span class="battle-resist--debuff battle-resist--debuff--resist-{state}">'
            f'<a title="{name}"></a></span>')


def phase(n, icons):
    return (f"<tr><td><b>Phase {n}</b></td><td>Boss{n}</td><td>1</td><td>2</td><td>3</td><td>No</td></tr>"
            f"<tr><td>{icons}</td></tr><tr><th>Special Attacks</th><th>Notes</th></tr><tr><td></td><td></td></tr>")


class ImmunityTests(unittest.TestCase):
    def test_states_by_phase(self):
        one = icon("Petrified", "immune") + icon("Blind", "immune") + icon("DEF Down", "ok") + icon("ATK Down", "varies")
        two = icon("Blind", "ok") + icon("Debuff Resistance", "immune") + icon("Stone", "immune")
        found = summary(bosses(f"<table><tr><th>Special Attacks</th></tr>{phase(1, one)}{phase(2, two)}</table>"))
        self.assertEqual(found["immune"], ["debuff res. down", "petrified"])
        self.assertEqual(found["varies"], ["atk down", "blind"])
        self.assertEqual(found["phases"][1], {"phase": 2, "name": "Boss2",
                                              "states": {"blind": "not_immune", "debuff res. down": "immune"}})

    def test_a_named_phase_is_read(self):
        table = phase(1, icon("Petrified", "immune")).replace("<b>Phase 1</b>", "<b>Phase 1: Analysis</b>")
        self.assertEqual(summary(bosses(f"<table><tr><th>Special Attacks</th></tr>{table}</table>"))["immune"], ["petrified"])

    def test_unknown_is_never_immune(self):
        found = summary([{"phase": 1, "name": "a", "states": {"blind": "unknown"}}])
        self.assertEqual((found["immune"], found["varies"]), ([], []))

    def test_only_raids_that_ask_for_debuffs(self):
        self.assertTrue(asks_for_debuffs({"debuffs": 5}))
        self.assertTrue(asks_for_debuffs({"window": {"focus": "debuff", "target": 6}}))
        self.assertFalse(asks_for_debuffs({"hits": 20, "window": {"focus": "dispel"}}))


if __name__ == "__main__":
    unittest.main()
