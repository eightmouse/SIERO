use super::*;
use crate::composition::aura::AuraText;
use crate::inventory::{Change, Copy as Owned, Items, Snapshot, Store};
use serde_json::json;

/// Actors a (4 stars), b (5) and t (transcends). Weapons w (one documented curve), v (another
/// curve that doesn't match its value), k (selectable), o (grand), x (transcends). Summons s and z.
fn game() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("../../../schema/game.sql")).unwrap();
    db.execute_batch("
        INSERT INTO meta VALUES ('schema_version','8'),('built_at','fixture');
        INSERT INTO characters(id,name,rarity,element,max_uncap) VALUES
            ('a','A','SSR','fire',4),('b','B','SSR','fire',5),('t','T','SSR','fire',6),('r','R','SR','fire',4);
        INSERT INTO character_skills(character_id,kind,ix,variant,name,obtain) VALUES
            ('a','skill',1,'','One','Lvl 1\n⇧ Lvl 55Enhanced.'),('a','skill',2,'','Two','Lvl 45'),
            ('a','skill',3,'','Three','Lvl 45\nComplete an event'),
            ('b','skill',1,'','One','Lvl 1'),('b','skill',2,'','Two','Lvl 90'),('b','skill',3,'','Three','Lvl 100'),
            ('b','skill',4,'','Four','Lvl 1'),('b','skill',4,'x','Other','Lvl 1'),
            ('t','skill',1,'','One','Lvl 95');
        INSERT INTO weapons(id,name,rarity,element,weapon_type,max_uncap,atk_max,series) VALUES
            ('w','W','SSR','fire','sabre',4,2000,NULL),('v','V','SSR','fire','sabre',4,2000,'omega'),
            ('k','K','SSR','fire','sabre',4,2000,NULL),('o','O','SSR','fire','sabre',4,2000,'bahamut'),
            ('x','X','SSR','fire','sabre',6,4000,NULL),('n','N','SSR','any','sabre',4,2000,NULL),
            ('u','U','SSR','fire','sabre',4,2000,NULL);
        INSERT INTO weapon_skills(weapon_id,slot,unlock_level,name,icon) VALUES
            ('w',1,0,'Might','i'),('v',1,0,'Might','i'),('k',1,0,'Might','i'),('o',1,0,'Might','i'),
            ('x',1,0,'Might','i'),('n',1,0,'Might','i'),('u',1,0,'Riddle','i'),('v',2,0,'Majesty','i');
        INSERT INTO weapon_skill_options(weapon_id,ix,key,upgrade,unlock_level,name) VALUES
            ('k',2,'a10',0,0,'Ten'),('k',2,'a2',0,120,'Two');
        INSERT INTO summons(id,name,rarity,element,max_uncap,atk_max,aura,sub_aura) VALUES
            ('s','S','SSR','fire',4,2500,'100% boost to Fire Elemental ATK.','Something else'),
            ('p','P','SSR','fire',4,2500,'100% boost to Fire ATK (Boost rises based on turns passed).',NULL),
            ('z','Z','SSR','fire',6,4000,NULL,NULL),('2040094000','Agni','SSR','fire',6,4157,NULL,NULL);
        INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty) VALUES
            ('summon_aura','s:main','atk','elemental','{\"value\":100}','element:fire','documented'),
            ('summon_aura','p:main','atk','elemental','{\"value\":100}','element:fire','documented');
    ").unwrap();
    for id in ["w", "v", "k", "o", "x", "n"] {
        db.execute("INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty)
            VALUES ('weapon_skill',?1,'atk','normal','{\"unit\":\"%\",\"levels\":[1,10,15],\"values\":[3,12,14.5]}','documented')",
            [format!("{id}:1:0")]).unwrap();
    }
    db.execute_batch("INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty)
        VALUES ('weapon_skill','v:2:0','hp','normal','{\"unit\":\"%\",\"levels\":[1,15],\"values\":[1,5]}','documented')").unwrap();
    let skill = |id: &str, ix: u32, name: &str| json!({"source": format!("{id}:skill:{ix}"), "name": name, "hits": 1});
    let facts = json!({
        "version": 2, "built_at": "fixture", "raids": {},
        "actors": {
            "a": {"name":"A","element":"fire","uncap":4,"skills":[skill("a",1,"One"),skill("a",2,"Two"),skill("a",3,"Three")]},
            "b": {"name":"B","element":"fire","uncap":5,"skills":[skill("b",1,"One"),skill("b",2,"Two"),skill("b",3,"Three"),skill("b",4,"Four")]},
            "t": {"name":"T","element":"fire","uncap":6,"skills":[skill("t",1,"One")]},
        },
        "classes": {"j": {"name":"J","weapons":["sabre"],"own":[skill("j",0,"Own")],"options":{"Sub": skill("j",1,"Sub")}}},
    });
    db.execute("INSERT INTO meta VALUES ('composition',?1)", [facts.to_string()]).unwrap();
    db
}

fn setup() -> (Store, Rules) {
    let db = game();
    (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap())
}

/// One copy of an item, seen with these confirmed changes and these fields left unconfirmed.
fn seen(kind: Kind, id: &str, changes: serde_json::Value, unverified: &[Field]) -> Snapshot {
    let (mut store, _) = setup();
    let row = store.add(kind, id, 0).unwrap().row;
    if changes != json!({}) {
        store.update(kind, row.uid, row.revision, Change::from_json(&changes).unwrap()).unwrap();
    }
    let mut snapshot = store.snapshot().unwrap();
    snapshot.copies[0].unverified = unverified.to_vec();
    snapshot
}

fn run(rules: &Rules, snapshot: &Snapshot) -> Assets {
    rules.resolve(rules.catalog.resolve(snapshot)).unwrap()
}

fn state(kind: Kind, id: &str, changes: serde_json::Value, unverified: &[Field]) -> State {
    run(&setup().1, &seen(kind, id, changes, unverified)).assets.remove(0).state
}

type Parts = (std::result::Result<Box<Profile>, Vec<Gap>>, Option<Box<Profile>>);
fn resolved(kind: Kind, id: &str, changes: serde_json::Value, unverified: &[Field]) -> Parts {
    match state(kind, id, changes, unverified) {
        State::Resolved { current, potential, .. } => (current, potential),
        other => panic!("{other:?}"),
    }
}

const ASSUMED: Basis<u32> = Basis::Assumed { unverified: None };
fn set(value: u32, basis: Basis<u32>) -> Setting<u32> {
    Setting { value, basis }
}
fn abilities(p: &Profile) -> (Vec<&str>, Vec<(&str, AbilityGap)>) {
    let Mechanics::Character { abilities, withheld } = &p.mechanics else { panic!() };
    (abilities.iter().map(String::as_str).collect(), withheld.iter().map(|(s, g)| (s.as_str(), *g)).collect())
}
fn percent(p: &Profile) -> f64 {
    let Mechanics::Weapon(w) = &p.mechanics else { panic!() };
    assert_eq!(w.fixed.len(), w.bonuses.len());
    assert_eq!(w.skill_level, p.skill_level.unwrap().value);
    w.bonuses[0].value
}

#[test]
fn ownership_alone_assumes_the_highest_supported_state_and_says_so() {
    let (now, better) = resolved(Kind::Character, "a", json!({}), &[]);
    let now = now.unwrap();
    assert_eq!((now.uncap, now.level, now.skill_level), (set(4, ASSUMED), Some(set(80, ASSUMED)), None));
    // An event requirement isn't proven by a level.
    assert_eq!(abilities(&now), (vec!["a:skill:1", "a:skill:2"], vec![("a:skill:3", AbilityGap::UnlockNotProven)]));
    assert!(better.is_none() && now.limits.is_empty());

    let (now, better) = resolved(Kind::Weapon, "w", json!({}), &[]);
    let now = now.unwrap();
    assert_eq!((now.uncap, now.level, now.skill_level), (set(4, ASSUMED), Some(set(150, ASSUMED)), Some(set(15, ASSUMED))));
    assert_eq!(percent(&now), 14.5);
    assert!(better.is_none());

    let (now, better) = resolved(Kind::Summon, "s", json!({}), &[]);
    let now = now.unwrap();
    assert_eq!((now.uncap, now.level), (set(4, ASSUMED), None));
    assert_eq!(now.limits, [Limit::LevelNotStated]);
    let Mechanics::Summon { atk, main, sub } = &now.mechanics else { panic!() };
    // A text without a readable number is not "no aura".
    assert_eq!((*atk, &main.text, main.effects[0].value, &sub.text), (2500., &AuraText::Read, 100., &AuraText::Unread));
    assert!(better.is_none());
    let Mechanics::Summon { main, sub, .. } = resolved(Kind::Summon, "p", json!({}), &[]).0.unwrap().mechanics else { panic!() };
    assert_eq!((main.text, main.effects.len(), main.withheld.len(), sub.text), (AuraText::Read, 0, 1, AuraText::NotListed));
}

#[test]
fn level_100_and_competing_abilities_stay_unproven() {
    let now = resolved(Kind::Character, "b", json!({}), &[]).0.unwrap();
    assert_eq!(now.level, Some(set(100, ASSUMED)));
    assert_eq!(abilities(&now), (vec!["b:skill:1", "b:skill:2"],
        vec![("b:skill:3", AbilityGap::UnlockNotProven), ("b:skill:4", AbilityGap::Ambiguous)]));
}

#[test]
fn confirmed_lower_progression_stays_current_and_the_rest_is_an_upgrade() {
    let (now, better) = resolved(Kind::Character, "b", json!({"uncap":4}), &[]);
    let now = now.unwrap();
    assert_eq!((now.uncap, now.level), (set(4, Basis::Confirmed), Some(set(80, ASSUMED))));
    assert_eq!(abilities(&now).1[0], ("b:skill:2", AbilityGap::Locked(90)));
    let better = better.unwrap();
    assert_eq!((better.uncap, better.level), (set(5, Basis::Upgrade { from: 4 }), Some(set(100, ASSUMED))));
    assert_eq!(abilities(&better).0, ["b:skill:1", "b:skill:2"]);

    // Level alone is enough for a character, and it is respected.
    let (now, better) = resolved(Kind::Character, "a", json!({"level":44}), &[]);
    let now = now.unwrap();
    assert_eq!((now.uncap, now.level), (set(4, ASSUMED), Some(set(44, Basis::Confirmed))));
    assert_eq!(abilities(&now).1[0], ("a:skill:2", AbilityGap::Locked(45)));
    assert_eq!(better.unwrap().level, Some(set(80, Basis::Upgrade { from: 44 })));
    assert_eq!(abilities(&resolved(Kind::Character, "a", json!({"level":45}), &[]).0.unwrap()).0, ["a:skill:1", "a:skill:2"]);

    let (now, better) = resolved(Kind::Weapon, "w", json!({"skill_level":10}), &[]);
    let now = now.unwrap();
    assert_eq!((now.skill_level, percent(&now)), (Some(set(10, Basis::Confirmed)), 12.));
    let better = better.unwrap();
    assert_eq!((better.skill_level, percent(&better)), (Some(set(15, Basis::Upgrade { from: 10 })), 14.5));
}

#[test]
fn missing_values_are_gaps_and_never_numbers() {
    for (kind, id, changes, gaps) in [
        // The pack holds the highest uncap only.
        (Kind::Weapon, "w", json!({"uncap":3}), vec![Gap::NoValuesAtUncap(3)]),
        (Kind::Summon, "s", json!({"uncap":0}), vec![Gap::NoValuesAtUncap(0)]),
        (Kind::Weapon, "w", json!({"uncap":4,"level":149}), vec![Gap::NoValuesAtLevel(149)]),
        (Kind::Weapon, "w", json!({"level":100}), vec![Gap::UncapUnknownAtLevel(100)]),
        (Kind::Summon, "s", json!({"level":150}), vec![Gap::NoValuesAtLevel(150)]),
        // 11 lies between two documented points. "v" has a second skill, so no single curve.
        (Kind::Weapon, "w", json!({"skill_level":11}), vec![Gap::NoValuesAtSkillLevel(11)]),
        (Kind::Weapon, "v", json!({"skill_level":10}), vec![Gap::NoValuesAtSkillLevel(10)]),
        (Kind::Character, "a", json!({"uncap":3}), vec![Gap::LevelCapUnknown(3)]),
    ] {
        let (now, better) = resolved(kind, id, changes.clone(), &[]);
        assert_eq!(now.unwrap_err(), gaps, "{id} {changes}");
        assert!(better.is_some(), "{id} {changes}");
    }
}

#[test]
fn unconfirmed_values_are_neither_used_nor_silently_replaced() {
    use Field::*;
    for (kind, id, changes, unverified, gap) in [
        (Kind::Weapon, "w", json!({"uncap":3}), vec![Uncap], Uncap),
        (Kind::Weapon, "w", json!({"skill_level":10}), vec![SkillLevel], SkillLevel),
        (Kind::Weapon, "w", json!({"skill_level":"sp"}), vec![SkillLevel], SkillLevel),
        (Kind::Character, "b", json!({"level":80}), vec![Level], Level),
        (Kind::Summon, "s", json!({"level":100}), vec![Level], Level),
    ] {
        let (now, better) = resolved(kind, id, changes, &unverified);
        assert_eq!(now.unwrap_err(), [Gap::Unconfirmed(gap)]);
        assert!(!matches!(better.unwrap().uncap.basis, Basis::Confirmed | Basis::Upgrade { .. }));
    }
    // It agrees with the assumption, which still isn't a confirmation.
    let now = resolved(Kind::Weapon, "w", json!({"uncap":4,"skill_level":15}), &[Uncap, SkillLevel]).0.unwrap();
    assert_eq!(now.uncap, set(4, Basis::Assumed { unverified: Some(4) }));
    assert_eq!(now.skill_level, Some(set(15, Basis::Assumed { unverified: Some(15) })));
    // An old level that can't belong to the confirmed uncap is ignored.
    let now = resolved(Kind::Character, "b", json!({"uncap":4,"level":100}), &[Level]).0.unwrap();
    assert_eq!(now.level, Some(set(80, Basis::Assumed { unverified: Some(100) })));
}

#[test]
fn confirmed_contradictions_resolve_to_nothing() {
    for (kind, id, changes, field) in [
        (Kind::Weapon, "w", json!({"uncap":3,"level":101}), Field::Level),
        (Kind::Weapon, "w", json!({"uncap":3,"skill_level":11}), Field::SkillLevel),
        (Kind::Weapon, "w", json!({"skill_level":16}), Field::SkillLevel),
        (Kind::Character, "b", json!({"uncap":4,"level":81}), Field::Level),
        (Kind::Character, "t", json!({"uncap":4,"level":130}), Field::Level),
        (Kind::Character, "t", json!({"uncap":5,"transcendence":"none","level":101}), Field::Level),
    ] {
        assert!(matches!(state(kind, id, changes.clone(), &[]), State::Contradictory(f) if f == [field]), "{id} {changes}");
    }
}

#[test]
fn transcendence_counts_at_5_stars_and_is_never_read_as_absent() {
    // Transcended to any stage: the state before it, marked as less than the player has.
    let at = |changes, unverified: &[Field]| {
        let (now, better) = resolved(Kind::Character, "t", changes, unverified);
        let now = now.unwrap();
        assert!(better.is_none() && now.limits == [Limit::TranscendenceLeftOut]);
        (now.uncap, now.level.unwrap())
    };
    let stars = set(5, Basis::Confirmed);
    for stage in [json!("started"), json!(1), json!(4), json!(5)] {
        assert_eq!(at(json!({"uncap":5,"transcendence":stage}), &[]), (stars, set(100, ASSUMED)));
        assert_eq!(at(json!({"uncap":5,"transcendence":stage,"level":130}), &[]), (stars, set(100, Basis::Lowered { from: 130 })));
        assert_eq!(at(json!({"uncap":5,"transcendence":stage,"level":100}), &[]), (stars, set(100, Basis::Confirmed)));
        assert_eq!(at(json!({"uncap":5,"transcendence":stage,"level":54}), &[Field::Level]), (stars, set(100, ASSUMED)));
    }
    // Nothing said, or only 5 stars. It stays an open question beside the supported state.
    for changes in [json!({}), json!({"uncap":5})] {
        let (now, better) = resolved(Kind::Character, "t", changes, &[]);
        assert_eq!(now.unwrap().limits, [Limit::TranscendenceNotSupported, Limit::TranscendenceUnknown]);
        assert!(better.is_none());
    }
    let now = resolved(Kind::Character, "t", json!({"uncap":5,"transcendence":"none"}), &[]).0.unwrap();
    assert_eq!(now.limits, [Limit::TranscendenceNotSupported]);
    // Signs of transcendence: no 5 star reading and no "upgrade" that would step down.
    for (changes, unverified, gap) in [
        (json!({"uncap":5,"transcendence":3}), vec![Field::Transcendence], Gap::Unconfirmed(Field::Transcendence)),
        (json!({"level":130}), vec![], Gap::NoValuesAtLevel(130)),
        (json!({"uncap":5,"level":130}), vec![Field::Level], Gap::Unconfirmed(Field::Level)),
    ] {
        let (now, better) = resolved(Kind::Character, "t", changes, &unverified);
        assert_eq!(now.unwrap_err(), [gap]);
        assert!(better.is_none());
    }
    assert!(matches!(state(Kind::Weapon, "x", json!({}), &[]), State::Unsupported(w) if w == [Unsupported::OnlyTranscendedValues]));
    assert!(matches!(state(Kind::Summon, "z", json!({"uncap":5}), &[]), State::Unsupported(w) if w == [Unsupported::OnlyTranscendedValues]));
    // No values from before a transcendence: still unusable.
    for (kind, id) in [(Kind::Weapon, "x"), (Kind::Summon, "z")] {
        assert!(matches!(state(kind, id, json!({"uncap":5,"transcendence":5}), &[]), State::Unsupported(_)));
    }
    let (now, better) = resolved(Kind::Summon, "2040094000", json!({"uncap":5,"transcendence":3,"level":230}), &[]);
    let now = now.unwrap();
    let Mechanics::Summon { atk, main, .. } = &now.mechanics else { panic!() };
    assert_eq!((*atk, main.effects[0].value, now.level, better.is_none()), (3685., 150., Some(set(200, Basis::Lowered { from: 230 })), true));
    // Without its level there is still nothing to go by.
    assert_eq!(resolved(Kind::Summon, "2040094000", json!({"uncap":5,"transcendence":3}), &[]).0.unwrap_err(), [Gap::LevelCapUnknown(5)]);
}

/// Agni's values below its transcendence come from the approved evidence.
#[test]
fn staged_summons_need_their_stars_and_level() {
    let agni = "2040094000";
    for (stars, level, atk, boost) in [(3, 100, 2270., 120.), (4, 150, 3213., 140.), (5, 200, 3685., 150.), (5, 150, 3213., 150.)] {
        let (now, better) = resolved(Kind::Summon, agni, json!({"uncap": stars, "level": level, "transcendence": "none"}), &[]);
        let now = now.unwrap();
        let Mechanics::Summon { atk: found, main, sub } = &now.mechanics else { panic!() };
        assert_eq!((*found, main.effects[0].value, main.effects.len()), (atk, boost, 1));
        assert_eq!((sub.text, sub.effects.len()), (AuraText::NotListed, 0));
        assert_eq!((now.uncap, now.level), (set(stars, Basis::Confirmed), Some(set(level, Basis::Confirmed))));
        assert_eq!(now.limits, [Limit::TranscendenceNotSupported]);
        assert!(better.is_none());
    }
    // Not saying anything about transcendence matters at 5 stars only.
    let limits = |changes| resolved(Kind::Summon, agni, changes, &[]).0.unwrap().limits;
    assert_eq!(limits(json!({"uncap":5,"level":200})), [Limit::TranscendenceNotSupported, Limit::TranscendenceUnknown]);
    assert_eq!(limits(json!({"uncap":4,"level":150})), [Limit::TranscendenceNotSupported]);
    for (changes, unverified, gaps) in [
        (json!({}), vec![], vec![Gap::LevelCapUnknown(5)]),
        (json!({"uncap":4}), vec![], vec![Gap::LevelCapUnknown(4)]),
        (json!({"level":150}), vec![], vec![Gap::UncapUnknownAtLevel(150)]),
        (json!({"uncap":2,"level":60}), vec![], vec![Gap::NoValuesAtUncap(2)]),
        (json!({"uncap":0,"level":1}), vec![], vec![Gap::NoValuesAtLevel(1)]),
        (json!({"uncap":5,"level":180}), vec![], vec![Gap::NoValuesAtLevel(180)]),
        (json!({"uncap":3,"level":150}), vec![], vec![Gap::NoValuesAtLevel(150)]),
        (json!({"uncap":5,"level":200}), vec![Field::Level], vec![Gap::Unconfirmed(Field::Level)]),
        (json!({"uncap":5,"level":200}), vec![Field::Uncap], vec![Gap::Unconfirmed(Field::Uncap)]),
        (json!({"uncap":5,"level":200,"transcendence":3}), vec![Field::Transcendence], vec![Gap::Unconfirmed(Field::Transcendence)]),
    ] {
        let (now, better) = resolved(Kind::Summon, agni, changes.clone(), &unverified);
        assert_eq!(now.unwrap_err(), gaps, "{changes}");
        assert!(better.is_none());
    }
    let rules = setup().1;
    let boost = |uncap| rules.support(agni, uncap).unwrap().map(|a| a.effects[0].value);
    assert_eq!([0, 3, 4, 5].map(|n| boost(n).unwrap()), [80., 120., 140., 150.]);
    for n in [1, 2, 6] { assert_eq!(boost(n), Err(vec![0, 3, 4, 5])); }
}

#[test]
fn selectable_skills_and_unsupported_items_stay_explicit() {
    let (_, rules) = setup();
    assert!(matches!(state(Kind::Weapon, "k", json!({"uncap":4}), &[]), State::Withheld));
    let listed: Vec<_> = rules.choices("k").iter().map(|c| (c.key.as_str(), c.unlock_level)).collect();
    assert_eq!(listed, [("a2", 120), ("a10", 0)]);
    assert!(rules.choices("w").is_empty());
    for (id, why) in [
        ("o", Unsupported::Series("bahamut".into())), ("n", Unsupported::Element), ("u", Unsupported::UnreadSkills),
    ] {
        let State::Unsupported(found) = state(Kind::Weapon, id, json!({}), &[]) else { panic!("{id}") };
        assert_eq!(found[0], why);
    }
    assert!(matches!(state(Kind::Character, "r", json!({}), &[]), State::Unsupported(w) if w == [Unsupported::Rarity]));
}

#[test]
fn class_unlocks_are_never_assumed() {
    let (_, rules) = setup();
    let key = |s: &str| s.to_string();
    let unlocked = BTreeSet::from([key("j:skill:0"), key("j:skill:1")]);
    assert_eq!(rules.job("j", &[key("Sub")], &unlocked).unwrap().skills, ["Sub"]);
    assert_eq!(rules.job("j", &[key("Sub")], &BTreeSet::from([key("j:skill:0")])).unwrap_err(), [JobGap::UnlockNotConfirmed(key("j:skill:1"))]);
    assert_eq!(rules.job("j", &[], &BTreeSet::new()).unwrap_err(), [JobGap::UnlockNotConfirmed(key("j:skill:0"))]);
    assert_eq!(rules.job("j", &[key("Sub"), key("Sub")], &unlocked).unwrap_err(), [JobGap::RepeatedSkill(key("Sub"))]);
    assert_eq!(rules.job("j", &[key("Else")], &unlocked).unwrap_err(), [JobGap::NotAnOption(key("Else"))]);
    assert_eq!(rules.job("?", &[], &unlocked).unwrap_err(), [JobGap::UnknownClass]);
}

#[test]
fn copies_are_independent_deterministic_and_never_written_back() {
    let (mut store, rules) = setup();
    let rows: Vec<Owned> = (0..3).map(|n| store.add(Kind::Weapon, "w", n).unwrap().row).collect();
    for (row, change) in rows.iter().zip([json!({"uncap":3}), json!({"skill_level":10,"plus":5})]) {
        store.update(row.kind, row.uid, row.revision, Change::from_json(&change).unwrap()).unwrap();
    }
    let mut snapshot = store.snapshot().unwrap();
    let assets = run(&rules, &snapshot);
    assert_eq!((assets.policy, assets.inventory_revision, assets.catalog_built_at.as_str(), assets.facts_version),
        (POLICY, snapshot.revision, "fixture", 2));
    let got: Vec<_> = assets.assets.iter().map(|a| match &a.state {
        State::Resolved { uid, current, potential } =>
            (*uid, a.candidate.uid, current.as_ref().ok().map(|p| percent(p)), potential.is_some()),
        other => panic!("{other:?}"),
    }).collect();
    assert_eq!(got, [(1, 1, None, true), (2, 2, Some(12.), true), (3, 3, Some(14.5), false)]);
    let State::Resolved { current: Ok(p), .. } = &assets.assets[1].state else { panic!() };
    assert_eq!(p.limits, [Limit::PlusMarksNotModelled]);
    assert_eq!(store.snapshot().unwrap(), snapshot);

    let text = serde_json::to_value(&assets).unwrap();
    snapshot.copies.reverse();
    assert_eq!(serde_json::to_value(run(&rules, &snapshot)).unwrap(), text);
    // Neither the whole nor a single copy passes for a confirmed P4 profile.
    assert!(serde_json::from_value::<Confirmed>(text.clone()).is_err());
    assert!(serde_json::from_value::<Inventory>(text["assets"][2].clone()).is_err());
}

#[test]
fn another_pack_or_stale_facts_are_refused() {
    let (store, rules) = setup();
    let mut resolution = rules.catalog.resolve(&store.snapshot().unwrap());
    resolution.catalog_built_at = "other".into();
    assert!(rules.resolve(resolution).is_err());
    let db = game();
    db.execute_batch("UPDATE meta SET value='later' WHERE key='built_at'").unwrap();
    assert!(Rules::load(&db).is_err());
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn real_pack_gives_owned_copies_the_values_the_engine_already_uses() {
    let db = Connection::open_with_flags(std::env::var_os("SIERO_PACK").unwrap(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let rules = Rules::load(&db).unwrap();
    let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
    let ids: Vec<_> = store.catalog().iter().map(|i| (i.kind, i.id.clone())).collect();
    for (kind, id) in &ids { store.add(*kind, id, 0).unwrap(); }
    let assets = run(&rules, &store.snapshot().unwrap());
    let json: String = db.query_row("SELECT value FROM meta WHERE key='composition'", [], |r| r.get(0)).unwrap();
    let (mut weapons, mut summons, mut grand) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for element in Element::PLAYABLE {
        let c = Catalog::load(&db, &json, element).unwrap();
        weapons.extend(c.weapons.into_iter().map(|(id, (stage, mut w))| {
            in_order(&mut w);
            (id, (stage, serde_json::to_value(w).unwrap()))
        }));
        summons.extend(c.summons);
        grand.extend(engine::load_weapons(&db, element).unwrap().into_iter().filter(|w| w.series.as_deref().is_some_and(|s| REVIEWED_SERIES.contains(&s))).map(|w| (w.id.clone(), w)));
    }
    let mut counts = BTreeMap::<_, u32>::new();
    let mut found = (0, 0);
    let mut left_out = 0;
    let mut reviewed = BTreeMap::<String, u32>::new();
    for a in &assets.assets {
        let label = match &a.state {
            State::Withheld => "withheld", State::Unsupported(_) => "unsupported", State::Contradictory(_) => "contradictory",
            State::Resolved { current: Ok(_), .. } => "resolved", State::Resolved { .. } => "gap",
        };
        *counts.entry(format!("{:?} {label}", a.candidate.kind)).or_default() += 1;
        let State::Resolved { current: Ok(p), .. } = &a.state else { continue };
        match &p.mechanics {
            // The pack has the same ATK, and only values that the reviewed list has too or leaves out on purpose.
            Mechanics::Weapon(w) if w.series.as_deref().is_some_and(|s| REVIEWED_SERIES.contains(&s)) => {
                let pack = &grand[&w.id];
                let highest: u32 = db.query_row("SELECT max_uncap FROM weapons WHERE id=?1", [&w.id], |r| r.get(0)).unwrap();
                assert_eq!((pack.atk, pack.skill_level, highest), (w.atk, w.skill_level, p.uncap.value), "{}", w.name);
                let values = |w: &GridWeapon| w.bonuses.iter().map(|b| format!("{b:?}")).collect::<BTreeSet<_>>();
                let gone = values(pack).difference(&values(w)).cloned().collect::<Vec<_>>();
                // The skill for an anklet doesn't count, and the copy says so.
                assert!(gone.is_empty() || p.limits.contains(&Limit::AnkletSkillLeftOut), "{}: {gone:?}", w.name);
                *reviewed.entry(w.series.clone().unwrap()).or_insert(0) += 1;
                let more = values(w).difference(&values(pack)).cloned().collect::<Vec<_>>();
                if !more.is_empty() { eprintln!("{}: only reviewed {more:?}", w.name); }
            }
            // The general list refuses a weapon with a skill the engine can't count. An owned copy
            // counts with the rest and says that something was left out.
            Mechanics::Weapon(w) if !weapons.contains_key(&w.id) => {
                assert!(rules.selectable(&w.id) || p.limits.contains(&Limit::SkillLeftOut), "{} [{}] {:?}", w.name, w.id, p.limits);
                left_out += 1;
            }
            Mechanics::Weapon(w) => {
                assert_eq!(weapons[&w.id], (p.uncap.value, serde_json::to_value(w).unwrap()));
                found.0 += 1;
            }
            Mechanics::Summon { atk, main, sub } => {
                let s = &summons[&a.candidate.item_id];
                assert_eq!((s.stage, s.atk), (p.uncap.value, *atk));
                let mut sub = sub.clone();
                // The only number that comes from the text and not from the pack.
                sub.effects.retain(|b| b.stat != "advantage");
                // The same numbers. Which of them count is the clause rule's decision.
                for (all, a) in [(&s.main, main), (&s.sub, &sub)] {
                    let values = |list: &mut dyn Iterator<Item = &Bonus>| {
                        let mut v: Vec<_> = list.map(|b| format!("{} {} {}", b.stat, b.group, b.value)).collect();
                        v.sort();
                        v
                    };
                    assert_eq!(values(&mut all.iter()), values(&mut a.effects.iter().chain(&a.withheld)));
                }
                found.1 += 1;
            }
            Mechanics::Character { .. } => {}
        }
    }
    // Nothing the engine supports is lost, apart from finished transcendence it reads through stage 5.
    assert_eq!(found.0, weapons.len());
    // Ten Grand weapons have values of their own. The rest passes the general rules.
    assert_eq!(reviewed, BTreeMap::from([("celestial", 10), ("destroyer", 6), ("grand", 70), ("odious", 23), ("revans", 24), ("seraphic", 12)].map(|(s, n)| (s.to_string(), n))));
    let finished: i64 = db.query_row("SELECT count(*) FROM summons WHERE rarity='SSR' AND max_uncap=6 AND element<>'any'", [], |r| r.get(0)).unwrap();
    assert_eq!(found.1 + finished as usize, summons.len());
    println!("{counts:#?}, {left_out} weapons beyond the general list");
}

/// Weapon w at 3 of its 4 stars, with a skill that comes at level 120, and weapon v with one nobody read.
#[test]
fn a_weapon_below_its_highest_uncap_counts_with_what_it_has_there() {
    let db = game();
    db.execute_batch("
        INSERT INTO weapon_skills(weapon_id,slot,unlock_level,name,icon) VALUES ('w',1,120,'Might II','i'),('w',2,150,'Later','i'),('u',2,120,'Might','i');
        INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty) VALUES
            ('weapon_skill','w:1:120','atk','normal','{\"unit\":\"%\",\"levels\":[1,10,15],\"values\":[5,16,20]}','documented'),
            ('weapon_skill','w:2:150','hp','normal','{\"unit\":\"%\",\"levels\":[1,15],\"values\":[1,5]}','documented');
        INSERT INTO equipment_stats VALUES ('weapon','w',0,300,30),('weapon','w',3,1500,150),('weapon','w',4,2000,200),
            ('weapon','v',3,NULL,NULL),('weapon','u',3,1500,150),('weapon','k',3,1500,150),('summon','s',3,1800,500);
    ").unwrap();
    let rules = Rules::load(&db).unwrap();
    let at = |kind, id: &str, changes| {
        let assets = rules.resolve(rules.catalog.resolve(&seen(kind, id, changes, &[]))).unwrap();
        assets.assets.into_iter().next().unwrap().state
    };
    let State::Resolved { current: Ok(now), potential: Some(best), .. } = at(Kind::Weapon, "w", json!({"uncap":3})) else { panic!() };
    let gear = |p: &Profile| match &p.mechanics { Mechanics::Weapon(w) => w.clone(), _ => panic!() };
    let (low, high) = (gear(&now), gear(&best));
    assert_eq!((low.atk, low.skill_level, low.bonuses.len(), low.bonuses[0].value), (1500., 10, 1, 12.));
    assert_eq!((high.atk, high.skill_level, high.bonuses.len()), (2000., 15, 2));
    assert_eq!((now.uncap.value, now.level.unwrap().value), (3, 100));
    assert_eq!((rules.hp(Kind::Weapon, "w", &now), rules.below_top(Kind::Weapon, "w", 4)), (Some(150.), false));

    let gaps = |kind, id, changes| match at(kind, id, changes) { State::Resolved { current: Err(gaps), .. } => gaps, other => panic!("{other:?}") };
    assert_eq!(gaps(Kind::Weapon, "w", json!({"uncap":3,"level":90})), [Gap::NoValuesAtLevel(90)]);
    assert_eq!(gaps(Kind::Weapon, "w", json!({"uncap":3,"skill_level":9})), [Gap::NoValuesAtSkillLevel(9)]);
    // Level 1 has values, and nothing says what the copy has between that and 3 stars.
    assert_eq!(gaps(Kind::Weapon, "w", json!({"uncap":0})), [Gap::NoValuesAtUncap(0)]);
    // Not published, and a summon whose auras aren't known there.
    assert_eq!(gaps(Kind::Weapon, "v", json!({"uncap":3})), [Gap::NoValuesAtUncap(3)]);
    assert_eq!(gaps(Kind::Summon, "s", json!({"uncap":3})), [Gap::NoValuesAtUncap(3)]);
    assert!(matches!(at(Kind::Weapon, "u", json!({"uncap":3})), State::Unsupported(_)));
}

/// Summon s (4 stars) has 100% there. At 3 stars it has 80%, and p has no aura text there.
#[test]
fn a_summon_below_its_highest_uncap_has_the_aura_of_that_uncap() {
    let db = game();
    db.execute_batch("
        INSERT INTO equipment_stats VALUES ('summon','s',0,300,50),('summon','s',3,1800,500),('summon','s',4,2500,700),('summon','p',3,1800,500);
        INSERT INTO summon_auras VALUES ('s',0,'main','50% boost to Fire Elemental ATK.'),('s',3,'main','80% boost to Fire Elemental ATK.'),
            ('p',3,'sub','Something');
        INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty) VALUES
            ('summon_aura_uncap','s:main:0','atk','elemental','{\"value\":50}','element:fire','documented'),
            ('summon_aura_uncap','s:main:3','atk','elemental','{\"value\":80}','element:fire','documented');
    ").unwrap();
    let rules = Rules::load(&db).unwrap();
    let at = |id: &str, uncap: u32| {
        let assets = rules.resolve(rules.catalog.resolve(&seen(Kind::Summon, id, json!({"uncap":uncap}), &[]))).unwrap();
        let State::Resolved { current, .. } = assets.assets.into_iter().next().unwrap().state else { panic!() };
        current
    };
    let values = |p: &Profile| match &p.mechanics {
        Mechanics::Summon { atk, main, sub } => (*atk, main.effects.iter().map(|b| b.value).collect::<Vec<_>>(), sub.text),
        _ => panic!(),
    };
    let low = at("s", 3).unwrap();
    // Its sub aura is unknown there, although the one at 4 stars is on record.
    assert_eq!(values(&low), (1800., vec![80.], AuraText::NotListed));
    assert_eq!(rules.hp(Kind::Summon, "s", &low), Some(500.));
    let high = at("s", 4).unwrap();
    assert_eq!((values(&high), rules.hp(Kind::Summon, "s", &high)), ((2500., vec![100.], AuraText::Unread), None));
    // Level 1 doesn't say what a copy at 0 stars has. Without a main aura on record the summon stays out.
    assert_eq!(at("s", 0).unwrap_err(), [Gap::NoValuesAtUncap(0)]);
    assert_eq!(at("p", 3).unwrap_err(), [Gap::NoValuesAtUncap(3)]);
}

#[test]
fn exact_summon_levels_require_the_same_stage_stats_and_confirmed_level() {
    let db = game();
    db.execute_batch("
        UPDATE summons SET hp_max=700 WHERE id='s';
        INSERT INTO equipment_stats VALUES ('summon','s',4,2500,700);
    ").unwrap();
    let set_review = |hp: u32| {
        let data = json!({"built_at":"fixture", "levels":[["s",4,150,2500,hp]], "excluded":[]});
        db.execute("INSERT OR REPLACE INTO meta VALUES ('inventory_review_v1',?1)", [data.to_string()]).unwrap();
    };
    let at = |level: u32, unverified: &[Field]| {
        let rules = Rules::load(&db).unwrap();
        let snapshot = seen(Kind::Summon, "s", json!({"uncap":4,"level":level}), unverified);
        let State::Resolved { current, .. } = run(&rules, &snapshot).assets.remove(0).state else { panic!() };
        current
    };
    assert!(at(150, &[]).is_err());
    set_review(700);
    assert_eq!(at(150, &[]).unwrap().level, Some(set(150, Basis::Confirmed)));
    assert!(at(149, &[]).is_err());
    assert!(at(150, &[Field::Level]).is_err());
    assert!(at(150, &[Field::Uncap]).is_err());
    set_review(701);
    assert!(at(150, &[]).is_err());
}

#[test]
fn reviewed_actions_are_opt_in_and_bound_to_the_same_pack() {
    let db = game();
    let set_review = |built: &str, key: &str, name: &str| {
        let data = json!({"built_at":built, "levels":[], "excluded":[[key,name]]});
        db.execute("INSERT OR REPLACE INTO meta VALUES ('inventory_review_v1',?1)", [data.to_string()]).unwrap();
        Rules::load(&db).unwrap()
    };
    assert!(!Rules::load(&db).unwrap().has_full_auto_filter());
    for (built, key, name) in [("old", "a:skill:1", "One"), ("fixture", "a:skill:1", "Changed"),
                               ("fixture", "a:support:1", "One")] {
        assert!(set_review(built, key, name).into_full_auto().is_err());
    }
    let rules = set_review("fixture", "a:skill:1", "One");
    assert_eq!(rules.facts.actors["a"].skills.len(), 3);
    let filtered = rules.into_full_auto().unwrap();
    assert_eq!(filtered.facts.actors["a"].skills.len(), 2);
    assert!(filtered.kits["a"].abilities.iter().all(|(key, _)| key != "a:skill:1"));
    assert_eq!(filtered.facts.actors["b"].skills.len(), 4);
    assert_eq!(Rules::load(&db).unwrap().facts.actors["a"].skills.len(), 3);
}

/// One Opus that opens its second skill at level 120 and its third at 200, and transcends after that.
#[test]
fn an_opus_counts_with_the_stated_skills_of_its_stars() {
    let db = game();
    db.execute_batch("
        INSERT INTO weapons(id,name,rarity,element,weapon_type,max_uncap,atk_max,series) VALUES ('d','D','SSR','fire','axe',6,4000,'dark opus');
        INSERT INTO weapon_skills(weapon_id,slot,unlock_level,name,icon,description) VALUES ('d',1,0,'Inferno''s Majesty','i',''),
            ('d',2,120,'Second','i','Empowered by a chosen pendulum.'),('d',3,200,'Third','i','Empowered by a chosen pendulum.');
        INSERT INTO weapon_skill_options(weapon_id,ix,key,upgrade,unlock_level,name) VALUES ('d',2,'a1',0,0,'Alpha'),('d',2,'a1',1,210,'Alpha II'),
            ('d',2,'a3',0,0,'Gamma'),('d',3,'a3',0,0,'Hellfire''s Trium'),('d',3,'a11',0,0,'Fallacy'),
            ('d',3,'a8',0,0,'Temptation'),('d',3,'a10',0,0,'Conduct'),('d',3,'a12',0,210,'Ruination');
        INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty) VALUES
            ('weapon_skill','d:1:0','atk','normal','{\"unit\":\"%\",\"levels\":[10,15,20],\"values\":[15,18,20]}','element:fire','documented'),
            ('weapon_option','d:2:a1:0','damage_cap','other','{\"value\":10}',NULL,'documented'),
            ('weapon_option','d:3:a3:0','double_attack_rate','normal','{\"unit\":\"%\",\"levels\":[10,15,20],\"values\":[3,5,6]}','element:fire','documented'),
            ('weapon_option','d:3:a12:0','atk','ex','{\"value\":40}','element:fire;boost_at_least:280','documented'),
            ('weapon_option','d:3:a11:0','echo','other','{\"value\":20}',NULL,'documented');
    ").unwrap();
    // Without values below the transcendence nothing about it can be used, whatever is stated.
    assert!(!Rules::load(&db).unwrap().selectable("d"));
    db.execute_batch("INSERT INTO equipment_stats VALUES ('weapon','d',0,400,40),('weapon','d',3,1500,150),('weapon','d',4,2000,200),
        ('weapon','d',5,3000,300),('weapon','d',6,4000,400);").unwrap();
    let rules = Rules::load(&db).unwrap();
    let at = |changes, skills: Option<&[(u32, &str)]>| {
        let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
        let row = store.add(Kind::Weapon, "d", 0).unwrap().row;
        if changes != json!({}) { store.update(Kind::Weapon, row.uid, row.revision, Change::from_json(&changes).unwrap()).unwrap(); }
        let stated = skills.map(|list| (row.uid as u32, list.iter().map(|(n, key)| (*n, key.to_string())).collect())).into_iter().collect();
        let assets = rules.resolve_with(rules.catalog.resolve(&store.snapshot().unwrap()), &stated).unwrap();
        assets.assets.into_iter().next().unwrap().state
    };
    let got = |state| {
        let State::Resolved { current: Ok(now), .. } = state else { panic!("{state:?}") };
        let Mechanics::Weapon(w) = &now.mechanics else { panic!() };
        let mut list: Vec<_> = w.bonuses.iter().map(|b| (b.stat.clone(), b.value)).collect();
        list.sort_by(|a, b| a.partial_cmp(b).unwrap());
        (now.uncap.value, w.atk, w.skill_level, list, rules.hp(Kind::Weapon, "d", &now), now.limits.contains(&Limit::TranscendenceLeftOut))
    };
    let list = |of: &[(&str, f64)]| of.iter().map(|(s, v)| (s.to_string(), *v)).collect::<Vec<_>>();
    assert_eq!(got(at(json!({"uncap":3}), None)), (3, 1500., 10, list(&[("atk", 15.)]), Some(150.), false));
    assert_eq!(got(at(json!({"uncap":4}), Some(&[(2, "a3")]))), (4, 2000., 15, list(&[("atk", 18.), ("ougi_damage_cap", 50.)]), Some(200.), false));
    let full = list(&[("atk", 20.), ("damage_cap", 10.), ("double_attack_rate", 6.)]);
    let both: &[(u32, &str)] = &[(2, "a1"), (3, "a3")];
    assert_eq!(got(at(json!({}), Some(both))), (5, 3000., 20, full.clone(), Some(300.), false));
    // Transcended: as it was before, and marked as less than the player has.
    let changes = json!({"uncap":5,"transcendence":5,"level":250,"skill_level":25});
    assert_eq!(got(at(changes.clone(), Some(both))), (5, 3000., 20, full, Some(300.), true));
    assert!(matches!(at(changes.clone(), None), State::Withheld));
    // Below the highest skill level of its stars it counts at the next lower one with values.
    assert_eq!(got(at(json!({"uncap":5,"skill_level":18}), Some(both))), (5, 3000., 15, list(&[("atk", 18.), ("damage_cap", 10.), ("double_attack_rate", 5.)]), Some(300.), false));
    assert_eq!(got(at(json!({"uncap":4,"skill_level":15}), Some(&[(2, "a3")]))).2, 15);
    // Temptation keeps its cut to max HP, a slot can have nothing, and Ruination is only for a transcended copy.
    let third = |changes, key| at(changes, Some(&[(2, "a1"), (3, key)]));
    assert!(got(third(json!({}), "a8")).3.contains(&("hp".into(), -30.)));
    assert_eq!(got(third(json!({}), "none")).3, list(&[("atk", 20.), ("damage_cap", 10.)]));
    assert_eq!(got(third(changes.clone(), "a12")).3, list(&[("atk", 20.), ("atk", 40.), ("damage_cap", 10.)]));
    assert!(matches!(third(json!({"uncap":5,"transcendence":"none"}), "a12"), State::Unsupported(why) if why == [Unsupported::StatedSkills(vec![SkillGap::Unknown(3)])]));

    let (_, listed) = rules.stated_skills().find(|(id, _)| *id == "d").unwrap();
    assert_eq!(listed.iter().map(|c| (c.slot, c.key.as_str(), c.from_uncap)).collect::<Vec<_>>(), [(2, "none", 4), (2, "a1", 4), (2, "a3", 4), (3, "none", 5), (3, "a3", 5), (3, "a8", 5), (3, "a10", 5), (3, "a11", 5), (3, "a12", 5)]);
    let gaps = |state| match state { State::Unsupported(why) => why, other => panic!("{other:?}") };
    assert_eq!(gaps(at(json!({}), Some(&[(2, "a1")]))), [Unsupported::StatedSkills(vec![SkillGap::NotStated(3)])]);
    assert_eq!(gaps(at(json!({}), Some(&[(2, "a1"), (3, "a99")]))), [Unsupported::StatedSkills(vec![SkillGap::NoValues(3)])]);
}
