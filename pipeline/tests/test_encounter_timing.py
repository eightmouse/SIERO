"""The page reader and the skill reader on small pages written for the purpose."""
import json
import os
import sqlite3
from pathlib import Path

import pytest

from pipeline.siero_pipeline.encounter_timing import REVIEWED, uncovered
from pipeline.siero_pipeline.encounter_pages import condition, goal, raid_entry, status_name
from pipeline.siero_pipeline.encounter_skills import BY_WEAPON, conditions, cooldown, gives, page_of, shown_debuffs

CANCEL = '<dd><span class="tooltip"><span class="text-color--aura2">CANCEL</span><span class="tooltiptext">Cancelled before the foe\'s next action.</span></span> <i>{}</i></dd>'


def page(cancel: str, trigger: str = "Readies Thueban.", tr: str = "TR 70% ", standing: str = "") -> str:
    return f"""<table><tbody><tr><th>Phase</th><th>Name</th></tr>
<tr><td><b>Phase 1</b></td><td>Atum</td><td>120</td><td>570</td><td>◇◇</td><td>No</td></tr>
<tr><td><span class="battle-resist--debuff battle-resist--debuff--resist-immune"><a title="Paralyzed"></a></span></td></tr>
<tr><th>Special Attacks</th><th>Triggers and Notes</th></tr>
<tr><td><p><b>Thueban</b> <span class="text-color--cb-n">N</span> <span class="text-color--cb-tr">{tr}</span></p>
<dl><dd>Damage.</dd>{CANCEL.format(cancel)}</dl></td>
<td>{standing}<ul><li><b>50% Trigger</b></li></ul><dl><dd>{trigger}</dd></dl></td></tr></tbody></table>"""


def test_a_condition_with_its_triggers_and_immunities():
    entry, report = raid_entry(page("Land 5 debuffs"), "atum")
    enemy = entry["enemies"][0]
    assert entry["state"] == "present" and report["placed"] == report["marks"] == 1
    assert enemy["phase"] == 1 and enemy["boss"] and enemy["immunities"] == [{"effect": "Paralyzed", "state": "immune"}]
    assert [t["at"] for t in enemy["triggers"]] == [{"kind": "hp_pct", "value": 70}, {"kind": "charge_full"}, {"kind": "hp_pct", "value": 50}]
    assert enemy["specials"][0]["cancel"] == {"state": "present", "within": "before_next_action", "combine": "any",
                                              "goals": [{"kind": "debuffs_landed", "amount": 5}], "text": "Land 5 debuffs"}


def test_several_lines_are_not_alternatives_unless_the_page_says_so():
    assert condition(["Hit the foe 30 times", "Use a buff-removing effect"], "not_stated")["combine"] == "not_stated"
    assert condition(["Triple Attack 18 times or", "Charge Attack 18 times"], "not_stated")["combine"] == "any"
    either = condition(["Deal 3,000,000 DMG or after 4 turns"], "not_stated")
    assert either["combine"] == "any" and either["goals"][1] == {"kind": "turns", "amount": 4}


def test_one_line_that_is_not_understood_leaves_no_goals():
    part = condition(["Hit the foe 30 times", "Deal DMG with 6 different elements."], "not_stated")
    assert part["state"] == "not_calculated" and part["goals"] == []
    assert raid_entry(page("Debuff 15 / 18 times"), "atum")[0]["state"] == "not_calculated"


def test_goal_channels_stay_apart():
    assert goal("Deal 2,000,000 or more Skill damage in one hit 9 times") == {
        "kind": "one_hit_damage", "amount": 2000000, "times": 9, "channel": "skill"}
    assert goal("Hit the foe 3 times with Normal Attack damage")["kind"] == "normal_hits"
    assert goal("Use a debuff skill 2 times")["skill"] == "debuff"


def test_a_standing_condition_is_a_goal_only_if_it_weakens_the_foe():
    good = "<ul><li><b>After taking skill DMG 10 or more times within 1 turn:</b></li></ul><dl><dd>Essentia lvl lowers by 1.</dd></dl>"
    bad = good.replace("lvl lowers by 1", "lvl rises by 1")
    assert raid_entry(page("Land 5 debuffs", standing=good), "a")[0]["enemies"][0]["standing"][0]["goals"] == [{"kind": "skill_hits", "amount": 10}]
    assert raid_entry(page("Land 5 debuffs", standing=bad), "a")[0]["enemies"][0]["standing"] == []


def test_cooldown_steps_waits_and_unknowns():
    steps = cooldown('11 turns<br /><span class="skill-upgrade-text">Lvl 55:</span><br />10 turns', "")
    assert steps["steps"] == [{"level": 0, "turns": 11}, {"level": 55, "turns": 10}] and steps["state"] == "present"
    assert cooldown("5T", "")["steps"] == [{"level": 0, "turns": 5}]
    other = cooldown("7 turns<br />Yupei Lvl 1:<br />5 turns", "")
    assert other["state"] == "not_calculated" and other["steps"] == []
    once = cooldown("-", "Restore HP. (Can't recast.)")
    assert once["once"] and once["steps"] == []
    assert cooldown("", "")["state"] == "not_calculated"


def test_conditions_are_none_only_where_no_wording_is_found():
    assert conditions("Remove 1 buff from a foe.") == {"state": "present", "list": []}
    needs = conditions("Can only be used when charge bar is at least 25%.")
    assert needs["state"] == "present" and needs["list"][0]["kind"] == "charge_bar" and needs["list"][0]["amount"] == 25
    assert conditions("Deal more damage if the foe is in Break.")["state"] == "not_calculated"


def test_gives_reads_what_is_inflicted_and_not_what_is_gained():
    reach = gives("{{InfoDes|num=0|des=4-hit, 100% Fire damage to a foe.<br />Inflict {{status|ATK Down|a=20%}}.<br />Gain {{status|ATK Up}}.}}", "red")
    assert reach == [{"kind": "debuffs_landed", "statuses": ["ATK Down"]}, {"kind": "skill_damage"},
                     {"kind": "skill_hits", "amount": 4}, {"kind": "skill_use", "skill": "damage"}]


def test_a_dispel_is_read_without_naming_the_foe_and_a_delay_is_no_debuff():
    reach = gives("{{InfoDes|num=0|des=Remove 1 buff.<br />Inflict {{status|Delay}}.}}", None)
    assert reach == [{"kind": "dispel", "amount": 1}]
    assert gives("{{InfoDes|num=0|des=Remove 1 buff from caster.}}", None) == []


def test_a_text_followed_by_a_reference_keeps_its_condition():
    text = '{{InfoDes|num=0|des=Can only be used on turn 3. Remove 1 buff from a foe.}}<ref name="x" />'
    assert conditions(text)["list"][0]["kind"] == "turn"
    assert gives(text, None) == [{"kind": "dispel", "amount": 1}]


def test_a_dispel_reaching_foes_counts_and_one_that_only_sets_a_skill_off_does_not():
    assert gives("Remove all buffs from all other allies and foes.", None) == [{"kind": "dispel"}]
    assert gives("Auto-activates when a Fire ally removes a foe's buff.", None) == []


def test_a_status_has_one_name():
    assert status_name("Blinded 2") == status_name("Blind") == "Blind"
    assert status_name("ATK Lowered (Can't be removed)") == status_name("ATK Down 3") == "ATK Down"
    assert status_name("ATK Lowered (Stackable / Can't be removed / Local)") == "ATK Down (Stackable)"
    assert status_name("Double Attack Rate Lowered (Stackable)") == "DA Down (Stackable)"
    assert status_name("Supplemental DMG (Taken) 3") == "Supplemental DMG (Taken)"


def test_uncovered_compares_hits_dispel_and_debuffs():
    fact = {"source": "1:skill:1", "hits": 3, "dispel": True, "debuffs": ["def down", "debuff res. down"]}
    composition = {"actors": {"1": {"skills": [fact]}}, "classes": {}}
    gives = [{"kind": "skill_hits", "amount": 3}, {"kind": "dispel"},
             {"kind": "debuffs_landed", "statuses": ["Dark DEF Down (Stackable)", "Debuff Resistance Lowered"]}]
    assert uncovered(composition, {"1:skill:1": {"gives": gives}}) == []
    assert [item[1] for item in uncovered(composition, {})] == ["debuffs", "dispel", "hits"]


def test_every_composition_fact_of_a_built_pack_is_in_gives():
    """Needs a built pack with the row: SIERO_ENCOUNTER_PACK, else the pack in pipeline/out."""
    pack = Path(os.environ.get("SIERO_ENCOUNTER_PACK") or Path(__file__).parents[1] / "out" / "game.sqlite")
    if not pack.is_file():
        pytest.skip("no built pack")
    with sqlite3.connect(pack.resolve().as_uri() + "?mode=ro", uri=True) as db:
        meta = dict(db.execute("SELECT key,value FROM meta WHERE key IN ('composition','encounter_timing')"))
    if "encounter_timing" not in meta:
        pytest.skip("the pack has no encounter_timing row")
    missing = uncovered(json.loads(meta["composition"]), json.loads(meta["encounter_timing"])["skills"])
    assert [item for item in missing if item[:2] not in REVIEWED] == []


def test_a_class_skill_names_a_stackable_debuff_once():
    text = ("Inflict 25px|link=ATK Down10% ATK Down (Stackable / Max: 40%)ATK is lowered (Stackable)\n"
            "Strength: 10%Duration: 180 seconds on all foes.\nGain Charge Bar +20%.")
    assert shown_debuffs(text) == ["ATK Down (Stackable)"]


def test_an_effect_that_comes_with_a_level_says_so_and_raised_numbers_do_not():
    text = ("{{InfoDes|num=2|des=4-hit Water damage to random foes.|des1=Damage increased.|level1=75|level2=95"
            "|des2=Number of hits increased to 6.<br />Also removes 1 buff from all foes.}}")
    assert gives(text, None) == [{"kind": "skill_damage"}, {"kind": "skill_hits", "amount": 4},
                                 {"kind": "dispel", "amount": 1, "level": 95}]
    inline = "{{InfoDes|num=0|des=Inflict {{status|Blind}}.<br />At level 90: Also inflict {{status|Charm}}.}}"
    assert gives(inline, None) == [{"kind": "debuffs_landed", "statuses": ["Blind"]},
                                   {"kind": "debuffs_landed", "statuses": ["Charm"], "level": 90}]
    episode = ("{{InfoDes|num=0|des=10-hit Wind damage to random foes.}}<br />"
               "{{InfoSkillUpgrade|text=After a Fate Episode:}}<br />Also remove 1 buff from all foes.")
    assert [g["kind"] for g in gives(episode, None)] == ["skill_damage", "skill_hits"]


def test_a_full_stop_inside_a_status_does_not_hide_the_next_one():
    text = ("{{InfoDes|num=0|des=Inflict {{status|Dark Lowered (Stackable)}} and "
            "{{status|Corrosion|a=10% Debuff Res. Down / 20,000 DMG}}.}}")
    assert gives(text, None)[0]["statuses"] == ["Dark DEF Down (Stackable)", "Corrosion"]


def test_words_that_only_name_a_status_or_a_size_are_no_condition():
    for text in ("All Earth allies gain {{status|Water DMG Lowered}} and {{status|Water Switch}}.",
                 "Restore Earth allies' HP based on 10% of damage dealt.",
                 "{{status|Degradative Spinel}} effect specs increase upon each cast [Max: Lvl 5]."):
        assert conditions(text) == {"state": "present", "list": []}, text
    assert conditions("When {{status|Sync 4}} is 80% or above: Deals double damage.")["list"][0]["text"].startswith("When Sync is")
    assert BY_WEAPON.search("Inflict ATK Down.\nAxe: Inflict DA Down.")


def test_a_note_inside_a_duration_or_text_after_the_template_is_not_lost():
    inside = ("{{InfoDes|num=0|des=Gain {{status|Double Strike|t=2T {{InfoSkillUpgrade|text=Lvl 95:}} 4T}}."
              "<br />Remove 1 buff from a foe.}}")
    assert gives(inside, None) == [{"kind": "dispel", "amount": 1}]
    after = "{{InfoDes|num=0|des=Remove 1 buff from a foe}}.<br />Inflict {{status|Blind}}."
    assert [g["kind"] for g in gives(after, None)] == ["dispel", "debuffs_landed"]


def test_an_effect_from_a_later_cast_is_not_unconditional():
    assert conditions("From 5th cast onward: Also remove 1 buff from all foes.")["state"] == "not_calculated"


# Two pages of one ID are two styles; the one the catalog shows is read.
USUAL = "{{Character\n|a1_name=Jinx of the Tiger\n}}"
OTHER = "{{Character\n|style_id=2\n|a1_name=Luck Goes Up\n}}"


def test_the_named_style_is_read():
    assert page_of([USUAL, OTHER], 1, "Jinx of the Tiger") == USUAL
    assert page_of([USUAL, OTHER], 1, "Luck Goes Up") == OTHER


def test_a_shared_name_reads_the_usual_style():
    other = USUAL.replace("{{Character\n", "{{Character\n|style_id=2\n")
    assert page_of([other, USUAL], 1, "Jinx of the Tiger") == USUAL
