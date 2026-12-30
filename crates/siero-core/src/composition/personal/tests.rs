use super::*;
use super::super::assumptions::SkillBasis;
use crate::composition::assumptions::{Gap, POLICY};
use crate::inventory::{Change, Copy as Owned, Items, Store};
use serde_json::{json, Value};

pub(in crate::composition) const ELEMENTS: [(&str, &str, &str, &str); 6] = [
    ("fire", "wind", "tiamat-aura-omega-impossible", "Fire"),
    ("water", "fire", "atum-impossible", "Water"),
    ("earth", "water", "leviathan-mare-omega-impossible", "Earth"),
    ("wind", "earth", "yggdrasil-arbos-omega-impossible", "Wind"),
    ("light", "dark", "celeste-ater-omega-impossible", "Light"),
    ("dark", "light", "luminiera-credo-omega-impossible", "Dark"),
];

/// Seven characters c1 to c7, where c7 can transcend. Weapons w1 to w6 with one curve each, and k
/// with selectable skills. Summons s1 to s8, and x with a main aura that needs something.
pub(in crate::composition) fn game(n: usize) -> Connection {
    let (element, foe, raid, name) = ELEMENTS[n];
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("../../../schema/game.sql")).unwrap();
    db.execute_batch("INSERT INTO meta VALUES ('schema_version','8'),('built_at','fixture')").unwrap();
    let mut actors = serde_json::Map::new();
    for i in 1..=7 {
        let id = format!("c{i}");
        db.execute("INSERT INTO characters(id,name,rarity,element,max_uncap) VALUES (?1,?1,'SSR',?2,?3)",
            rusqlite::params![id, element, if i == 7 { 6 } else { 4 }]).unwrap();
        let mut skills = vec![];
        // c7 has a strong first skill, and one at level 100 that its 5 star state must not get.
        let mut give = |ix: u32, obtain: &str, effect: Value| {
            let mut s = json!({"source": format!("{id}:skill:{ix}"), "name": format!("S{ix}")});
            s.as_object_mut().unwrap().extend(effect.as_object().unwrap().clone());
            skills.push(s);
            db.execute("INSERT INTO character_skills(character_id,kind,ix,name,obtain) VALUES (?1,'skill',?2,?3,?4)",
                rusqlite::params![id, ix, format!("S{ix}"), obtain]).unwrap();
        };
        match i {
            1 => give(1, "Lvl 1", json!({"ca_up": true, "bar": 20})),
            2 => { give(1, "Lvl 1", json!({"instant": true, "protect": true})); give(2, "Lvl 45", json!({"hits": 5})) }
            3 => give(1, "Lvl 1", json!({"hits": 5, "debuffs": ["atk down"]})),
            7 => { give(1, "Lvl 55", json!({"hits": 10, "ca_self": true, "debuffs": ["def down", "blind"]})); give(2, "Lvl 100", json!({"hits": 50})) }
            _ => {}
        }
        actors.insert(id.clone(), json!({"name": id, "element": element, "uncap": if i == 7 { 6 } else { 4 }, "skills": skills}));
    }
    for i in 0..=6 {
        let id = if i == 0 { "k".to_string() } else { format!("w{i}") };
        db.execute("INSERT INTO weapons(id,name,rarity,element,weapon_type,max_uncap,atk_max) VALUES (?1,?1,'SSR',?2,'sabre',4,?3)",
            rusqlite::params![id, element, 3000 - i * 100]).unwrap();
        db.execute("INSERT INTO weapon_skills(weapon_id,slot,name,icon) VALUES (?1,1,'Might','i')", [&id]).unwrap();
        db.execute("INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty)
            VALUES ('weapon_skill',?1,'atk','normal','{\"unit\":\"%\",\"levels\":[1,10,15],\"values\":[3,12,14.5]}','documented')",
            [format!("{id}:1:0")]).unwrap();
    }
    db.execute_batch("INSERT INTO weapon_skill_options(weapon_id,ix,key,name) VALUES ('k',2,'a1','First')").unwrap();
    let summon = |id: &str, atk: i64, aura: String, sub: Option<&str>, effects: Vec<(&str, &str, &str, f64)>| {
        db.execute("INSERT INTO summons(id,name,rarity,element,max_uncap,atk_max,aura,sub_aura) VALUES (?1,?1,'SSR',?2,4,?3,?4,?5)",
            rusqlite::params![id, element, atk, aura, sub]).unwrap();
        for (slot, stat, group, value) in effects {
            db.execute("INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty)
                VALUES ('summon_aura',?1,?2,?3,?4,?5,'documented')", rusqlite::params![format!("{id}:{slot}"), stat, group,
                    json!({"value": value}).to_string(), (stat == "atk" && slot == "main").then(|| format!("element:{element}"))]).unwrap();
        }
    };
    for i in 1..=8i64 {
        let v = 40 + 10 * i;
        summon(&format!("s{i}"), 2000 + i, format!("{v}% boost to {name} Elemental ATK."), None, vec![("main", "atk", "elemental", v as f64)]);
    }
    // Far stronger than the rest if its conditions were ignored.
    summon("x", 1000, format!("900% boost to {name} Elemental ATK. (Only while alone.)"), Some("90% boost to skill damage cap."),
        vec![("main", "atk", "elemental", 900.), ("sub", "damage_cap", "other", 90.)]);
    let skill = |ix: u32, effect: Value| {
        let mut s = json!({"source": format!("j:{ix}"), "name": format!("J{ix}")});
        s.as_object_mut().unwrap().extend(effect.as_object().unwrap().clone());
        s
    };
    let facts = json!({"version": 2, "built_at": "fixture", "actors": actors,
        "raids": {raid: {"digest": "d", "foe": foe, "party_pressure": false, "hits": 10}},
        "classes": {"j": {"name": "J", "weapons": ["sabre"], "own": [skill(0, json!({"hits": 1}))], "options": {"J1": skill(1, json!({"hits": 2}))}},
                    "bow": {"name": "Bow", "weapons": ["bow"], "own": [{"source": "bow:0", "name": "B0"}], "options": {}}}});
    db.execute("INSERT INTO meta VALUES ('composition',?1)", [facts.to_string()]).unwrap();
    db
}

pub(in crate::composition) fn setup(n: usize) -> (Store, Rules) {
    let db = game(n);
    (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap())
}

pub(in crate::composition) fn own(store: &mut Store, kind: Kind, id: &str, changes: Value) -> Owned {
    let held = store.snapshot().unwrap().copies.iter().filter(|c| c.kind == kind && c.item_id == id).count();
    let row = store.add(kind, id, held as u32).unwrap().row;
    if changes == json!({}) { return row; }
    store.update(kind, row.uid, row.revision, Change::from_json(&changes).unwrap()).unwrap()
}

/// Enough for one team: c1 to c6, two copies each of w1 to w5, and s1 to s7.
pub(in crate::composition) fn enough(store: &mut Store) {
    for i in 1..=6 { own(store, Kind::Character, &format!("c{i}"), json!({})); }
    for i in 0..10 { own(store, Kind::Weapon, &format!("w{}", i / 2 + 1), json!({})); }
    for i in 1..=7 { own(store, Kind::Summon, &format!("s{i}"), json!({})); }
}

pub(in crate::composition) fn ask(n: usize) -> Request {
    Request {
        raid: ELEMENTS[n].2.into(), plan: Plan::Auto, progression: Progression::Obtainable,
        jobs: vec![Job { id: "j".into(), skills: vec!["J1".into()] }],
        unlocked: ["j:0", "j:1"].map(String::from).into(), sub_aura_slots: true,
        support: Some(Support { id: "s8".into(), uncap: 4 }), required_weapons: vec![], weapon_skills: BTreeMap::new(),
    }
}

pub(in crate::composition) fn run(rules: &Rules, store: &Store, request: &Request) -> std::result::Result<Box<Recommendation>, Box<Refusal>> {
    recommend(rules, &store.snapshot().unwrap(), request).unwrap()
}
fn refused(rules: &Rules, store: &Store, request: &Request) -> Reason {
    run(rules, store, request).map(|r| r.build.front.clone()).unwrap_err().reason
}
fn outcome(assets: &[Reviewed], kind: Kind, uid: i64) -> Outcome {
    assets.iter().find(|a| a.asset.candidate.kind == kind && a.asset.candidate.uid == uid).unwrap().outcome
}
fn ids(list: &[Selection]) -> Vec<&str> {
    list.iter().map(|s| s.id.as_str()).collect()
}

/// Every pick is a different owned copy that the resolver supports, apart from the friend's summon.
fn check(r: &Recommendation, snapshot: &Snapshot) {
    let s = &r.build.selections;
    assert_eq!((s.characters.len(), s.weapons.len()), (5, 10));
    let mut seen = BTreeSet::new();
    for a in &r.assets {
        let Outcome::Selected { position, .. } = a.outcome else { continue };
        let c = &a.asset.candidate;
        assert!(snapshot.copies.iter().any(|o| (o.kind, o.uid, &o.item_id) == (c.kind, c.uid, &c.item_id)));
        let list = match c.kind { Kind::Character => &s.characters, Kind::Weapon => &s.weapons, Kind::Summon => &s.summons };
        assert_eq!(list[position].id, c.item_id);
        assert!(matches!(a.asset.state, State::Resolved { .. }) && seen.insert((format!("{:?}", c.kind), position)));
    }
    assert_eq!(seen.len(), 5 + 10 + s.summons.len() - 1);
    assert!(!seen.contains(&("Summon".to_string(), 1)) && s.summons[1].id == r.support.support.id);
    assert_eq!((r.identity.inventory_revision, r.identity.policy), (snapshot.revision, POLICY));
}

#[test]
fn an_owned_team_is_built_for_each_element_and_marked_as_assumed() {
    for n in 0..6 {
        let (mut store, rules) = setup(n);
        enough(&mut store);
        let snapshot = store.snapshot().unwrap();
        let r = run(&rules, &store, &ask(n)).unwrap();
        check(&r, &snapshot);
        // Two of the seven are left over, and neither has a sub aura.
        assert_eq!(r.build.selections.summons.len(), 6);
        assert_eq!(r.open_places, [OpenPlaces { kind: Place::SubAura, count: 2, why: Open::NoneHelps }]);
        assert_eq!(serde_json::to_value(r.element).unwrap(), ELEMENTS[n].0);
        assert!(r.assets.iter().all(|a| !matches!(a.outcome, Outcome::Selected { standing, .. } if standing != Standing::Assumed)));
        assert_eq!(store.snapshot().unwrap(), snapshot);
        // The copies of other elements don't exist in this fixture, so the raid of another element has none.
        let mut other = ask(n);
        other.raid = ELEMENTS[(n + 1) % 6].2.into();
        assert_eq!(refused(&rules, &store, &other), Reason::UnsupportedEncounter);
    }
}

#[test]
fn a_transcendable_character_counts_at_5_stars_with_only_its_proven_abilities() {
    let (mut store, rules) = setup(0);
    enough(&mut store);
    let c7 = own(&mut store, Kind::Character, "c7", json!({}));
    let r = run(&rules, &store, &ask(0)).unwrap();
    assert!(ids(&r.build.selections.characters[..3]).contains(&"c7"));
    let text = serde_json::to_string(&r.build.evidence).unwrap();
    // Its level 100 skill would add 50 hits.
    assert!(text.contains("c7:skill:1") && !text.contains("c7:skill:2") && !text.contains("50 skill hits"));
    // Level 54 loses the first skill too, and the search has nothing left to pick it for.
    let mut now = ask(0);
    now.progression = Progression::Current;
    let c7 = store.update(Kind::Character, c7.uid, c7.revision, Change::from_json(&json!({"level": 54})).unwrap()).unwrap();
    let r = run(&rules, &store, &now).unwrap();
    assert!(!ids(&r.build.selections.characters[..3]).contains(&"c7"));
    // Transcended to any stage: it counts at 5 stars again, and the result says so.
    for stage in [json!("started"), json!(3), json!(5)] {
        let row = store.snapshot().unwrap().copies.into_iter().find(|c| c.item_id == "c7").unwrap();
        store.update(Kind::Character, c7.uid, row.revision, Change::from_json(&json!({"uncap": 5, "transcendence": stage})).unwrap()).unwrap();
        let r = run(&rules, &store, &ask(0)).unwrap();
        assert!(matches!(outcome(&r.assets, Kind::Character, c7.uid), Outcome::Selected { standing: Standing::Lowered, position: 0..3 }));
        assert!(!serde_json::to_string(&r.build.evidence).unwrap().contains("50 skill hits"));
        assert!(r.build.limits.iter().any(|l| l == "Counted at 5 stars, without what their transcendence adds: c7."));
    }
}

#[test]
fn current_and_obtainable_states_stay_apart() {
    let (mut store, rules) = setup(1);
    enough(&mut store);
    // The best weapon, three times: lower skill level, lower uncap, and an old unconfirmed uncap.
    let low = own(&mut store, Kind::Weapon, "w1", json!({"skill_level": 10}));
    let short = own(&mut store, Kind::Weapon, "w1", json!({"uncap": 3}));
    let sure = own(&mut store, Kind::Weapon, "w1", json!({"uncap": 4, "level": 150, "skill_level": 15}));
    let old = own(&mut store, Kind::Weapon, "w1", json!({"uncap": 3}));
    let mut snapshot = store.snapshot().unwrap();
    snapshot.copies.iter_mut().find(|c| c.kind == Kind::Weapon && c.uid == old.uid).unwrap().unverified = vec![crate::inventory::Field::Uncap];
    let mut request = ask(1);
    let r = recommend(&rules, &snapshot, &request).unwrap().unwrap();
    check(&r, &snapshot);
    for (row, expected) in [(&low, Standing::Upgrade), (&short, Standing::Upgrade), (&sure, Standing::Confirmed), (&old, Standing::Unresolved)] {
        assert!(matches!(outcome(&r.assets, Kind::Weapon, row.uid), Outcome::Selected { standing, .. } if standing == expected), "{}", row.uid);
    }
    request.progression = Progression::Current;
    let r = recommend(&rules, &snapshot, &request).unwrap().unwrap();
    check(&r, &snapshot);
    assert!(matches!(outcome(&r.assets, Kind::Weapon, sure.uid), Outcome::Selected { standing: Standing::Confirmed, .. }));
    for row in [&short, &old] { assert_eq!(outcome(&r.assets, Kind::Weapon, row.uid), Outcome::NoCurrentProfile); }
    let reasons = r.assets.iter().find(|a| a.asset.candidate.uid == old.uid && a.asset.candidate.kind == Kind::Weapon).unwrap();
    assert!(matches!(&reasons.asset.state, State::Resolved { current: Err(gaps), .. } if gaps == &[Gap::Unconfirmed(crate::inventory::Field::Uncap)]));
    assert!(!r.assets.iter().any(|a| matches!(a.outcome, Outcome::Selected { standing: Standing::Upgrade | Standing::Unresolved, .. })));
    // The same item at two skill levels keeps two sets of numbers.
    request.required_weapons = vec![u32::try_from(low.uid).unwrap(), u32::try_from(sure.uid).unwrap()];
    let r = recommend(&rules, &snapshot, &request).unwrap().unwrap();
    let uids: Vec<_> = r.build.selections.weapons.iter().filter_map(|w| w.copy_uid.map(i64::from)).collect();
    assert!(uids.contains(&low.uid) && uids.contains(&sure.uid));
}

#[test]
fn missing_capabilities_are_refused_and_never_assumed() {
    let (mut store, rules) = setup(2);
    enough(&mut store);
    let refuse = |change: &dyn Fn(&mut Request)| {
        let mut r = ask(2);
        change(&mut r);
        refused(&rules, &store, &r)
    };
    let gap = |name: &str| Reason::Classes(vec![("j".into(), vec![JobGap::UnlockNotConfirmed(name.into())])]);
    assert_eq!(refuse(&|r| { r.unlocked.remove("j:1"); }), gap("j:1"));
    assert_eq!(refuse(&|r| { r.unlocked.remove("j:0"); }), gap("j:0"));
    assert_eq!(refuse(&|r| r.jobs.clear()), Reason::NoClassGiven);
    assert_eq!(refuse(&|r| r.jobs = vec![r.jobs[0].clone(); 5]), Reason::TooManyClasses);
    assert_eq!(refuse(&|r| r.support = None), Reason::NoSupportGiven);
    assert_eq!(refuse(&|r| r.support.as_mut().unwrap().id = "none".into()), Reason::UnknownSupport);
    assert_eq!(refuse(&|r| r.support.as_mut().unwrap().uncap = 3), Reason::SupportUncap(vec![4]));
    // Its only main effect isn't stated on its own.
    assert_eq!(refuse(&|r| r.support.as_mut().unwrap().id = "x".into()), Reason::SupportAura);
    assert_eq!(refuse(&|r| r.required_weapons = vec![99]), Reason::RequiredWeapon(99));
    assert_eq!(refuse(&|r| r.required_weapons = vec![1, 1]), Reason::RequiredWeapon(1));
    assert_eq!(refuse(&|r| r.raid = "other".into()), Reason::UnsupportedEncounter);
    // A class that can't hold any owned weapon.
    let bow = |r: &mut Request| { r.jobs = vec![Job { id: "bow".into(), skills: vec![] }]; r.unlocked.insert("bow:0".into()); };
    assert!(matches!(refuse(&bow), Reason::NoTeam(why) if why[0].class == "bow"));
    // One confirmed package is enough, and the other is named.
    let mut two = ask(2);
    two.jobs.insert(0, Job { id: "bow".into(), skills: vec![] });
    let r = run(&rules, &store, &two).unwrap();
    assert_eq!((r.build.class_id.as_str(), r.refused_jobs[0].0.as_str()), ("j", "bow"));
}

#[test]
fn closed_or_empty_aura_slots_stay_empty() {
    let (mut store, rules) = setup(3);
    enough(&mut store);
    let mut closed = ask(3);
    closed.sub_aura_slots = false;
    let r = run(&rules, &store, &closed).unwrap();
    check(&r, &store.snapshot().unwrap());
    assert_eq!(r.build.selections.summons.len(), 6);
    assert!(r.build.limits.iter().any(|l| l == "2 sub aura slots are empty."));
    // Nobody said that they are open, so they aren't places the player could fill.
    assert_eq!(r.open_places, []);
    // Open slots, and a summon that adds nothing doesn't fill them.
    let r = run(&rules, &store, &ask(3)).unwrap();
    assert_eq!((r.build.selections.summons.len(), &r.open_places[..]), (6, &[OpenPlaces { kind: Place::SubAura, count: 2, why: Open::NoneHelps }][..]));
}

/// Weapons with boostable normal skills, Agni, and sub auras of several kinds.
fn boosted() -> (Store, Rules) {
    let sub = |id: &str, atk: i64, text: &str, effect: &str| format!("INSERT INTO summons(id,name,rarity,element,max_uncap,atk_max,aura,sub_aura)
        VALUES ('{id}','{id}','SSR','fire',4,{atk},'','{}');{effect}", text.replace('\'', "''"));
    let boost = |id: &str, group: &str, value: u32| format!("INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty)
        VALUES ('summon_aura','{id}:sub','aura_boost','{group}','{{\"value\":{value}}}','documented');");
    setup_with(0, &[
        ("c1", json!({"instant": true, "ca_up": true, "bar": 20})), ("c2", json!({"protect": true})), ("c3", json!({"debuffs": ["blind"]})),
    ], &[
        "UPDATE weapon_skills SET name='Fire''s Might';
         INSERT INTO summons(id,name,rarity,element,max_uncap,atk_max) VALUES ('2040094000','Agni','SSR','fire',6,4157);".to_string(),
        sub("b40", 10, "40% boost to Fire's, Hellfire's, and Inferno's weapon skills.", &boost("b40", "normal", 40)),
        sub("b20", 9000, "20% boost to Fire's, Hellfire's, and Inferno's weapon skills.", &boost("b20", "normal", 20)),
        sub("o30", 10, "30% boost to Ironflame's weapon skills.", &boost("o30", "omega", 30)),
        sub("sun", 10, "10% boost to Fire allies' damage dealt against Wind foes.", ""),
    ].concat())
}

#[test]
fn a_staged_summon_is_borrowed_at_its_stars_and_owned_at_its_level() {
    let normal = |r: &Recommendation| r.build.details.iter().find(|d| d.label == "Normal ATK").unwrap().value.unwrap();
    let (mut store, rules) = boosted();
    enough(&mut store);
    // Ten normal skills of 14.5%, times one plus Agni's boost.
    for (uncap, boost) in [(0, 80.), (3, 120.), (4, 140.), (5, 150.)] {
        let request = Request { support: Some(Support { id: "2040094000".into(), uncap }), ..ask(0) };
        let r = run(&rules, &store, &request).unwrap();
        assert!((normal(&r) - 145. * (1. + boost / 100.)).abs() < 1e-9, "{uncap} {}", normal(&r));
    }
    for uncap in [1, 2, 6] {
        let request = Request { support: Some(Support { id: "2040094000".into(), uncap }), ..ask(0) };
        assert_eq!(refused(&rules, &store, &request), Reason::SupportUncap(vec![0, 3, 4, 5]));
    }
    // An owned one without a level can't be used. Of two that can, the stronger aura is.
    let unknown = own(&mut store, Kind::Summon, "2040094000", json!({"uncap": 5}));
    let low = own(&mut store, Kind::Summon, "2040094000", json!({"uncap": 3, "level": 100}));
    let r = run(&rules, &store, &ask(0)).unwrap();
    check(&r, &store.snapshot().unwrap());
    assert!(matches!(outcome(&r.assets, Kind::Summon, low.uid), Outcome::Selected { position: 0, standing: Standing::Confirmed }));
    assert_eq!(outcome(&r.assets, Kind::Summon, unknown.uid), Outcome::NoCurrentProfile);
    assert!((normal(&r) - 145. * 2.2).abs() < 1e-9);
    let high = own(&mut store, Kind::Summon, "2040094000", json!({"uncap": 5, "level": 200}));
    let r = run(&rules, &store, &ask(0)).unwrap();
    assert!(matches!(outcome(&r.assets, Kind::Summon, high.uid), Outcome::Selected { position: 0, standing: Standing::Assumed }));
    assert_eq!(outcome(&r.assets, Kind::Summon, low.uid), Outcome::SpareSummon);
    assert!((normal(&r) - 145. * 2.5).abs() < 1e-9);
    assert!(r.build.limits.iter().any(|l| l.contains("whether they are transcended: Agni")), "{:?}", r.build.limits);
}

#[test]
fn sub_auras_of_one_kind_do_not_stack_and_different_ones_do() {
    use crate::composition::evaluation::{Domain, Reason as Why, Status};
    let (mut store, rules) = boosted();
    enough(&mut store);
    let of = |r: &Recommendation, id: &str| r.build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.source.id == id)
        .map(|e| (e.domain, e.status, e.reason, e.counted)).collect::<Vec<_>>();
    let normal = |r: &Recommendation| r.build.details.iter().find(|d| d.label == "Normal ATK").unwrap().value.unwrap();
    // b20 has the most ATK, so it is a stat sub. b40 still joins, and only its 40% counts.
    for id in ["b20", "b40"] { own(&mut store, Kind::Summon, id, json!({})); }
    let r = run(&rules, &store, &ask(0)).unwrap();
    check(&r, &store.snapshot().unwrap());
    assert!((normal(&r) - 145. * 1.4).abs() < 1e-9, "{}", normal(&r));
    assert_eq!(of(&r, "b40"), [(Some(Domain::NormalSkillBoost), Status::Active, None, Some(40.))]);
    assert_eq!(of(&r, "b20"), [(Some(Domain::NormalSkillBoost), Status::Inactive, Some(Why::StrongerSameKind), Some(0.))]);
    let domain = r.build.evaluation.as_ref().unwrap().domains.iter().find(|d| d.domain == Domain::NormalSkillBoost).unwrap();
    assert_eq!((domain.total, domain.base, domain.before_limit), (Some(40.), Some(0.), Some(40.)));
    // Without open slots b40 takes the place of a sub with more ATK, because its aura does more.
    let closed = run(&rules, &store, &Request { sub_aura_slots: false, ..ask(0) }).unwrap();
    assert_eq!(closed.build.selections.summons.len(), 6);
    assert!((normal(&closed) - 145. * 1.4).abs() < 1e-9 && ids(&closed.build.selections.summons).contains(&"b40"));
    // A boost to damage against the weaker element is another kind, and works beside it.
    own(&mut store, Kind::Summon, "sun", json!({}));
    let r = run(&rules, &store, &ask(0)).unwrap();
    assert!((normal(&r) - 145. * 1.4).abs() < 1e-9);
    assert_eq!(of(&r, "sun"), [(Some(Domain::ElementalAdvantage), Status::Active, None, Some(10.))]);
}

#[test]
fn the_friends_summon_is_never_taken_from_or_added_to_the_inventory() {
    let (mut store, rules) = setup(4);
    enough(&mut store);
    let r = run(&rules, &store, &ask(4)).unwrap();
    assert!(!r.assets.iter().any(|a| a.asset.candidate.item_id == "s8"));
    assert!(r.build.limits.iter().any(|l| l.contains("friend with s8 at 4 stars")));
    // Owning the same summon makes it a second, separate one. One spare copy stays unused.
    let mine = own(&mut store, Kind::Summon, "s8", json!({}));
    let spare = own(&mut store, Kind::Summon, "s8", json!({}));
    let r = run(&rules, &store, &ask(4)).unwrap();
    check(&r, &store.snapshot().unwrap());
    assert!(matches!(outcome(&r.assets, Kind::Summon, mine.uid), Outcome::Selected { position: 0, .. }));
    assert_eq!(outcome(&r.assets, Kind::Summon, spare.uid), Outcome::SpareSummon);
}

#[test]
fn equal_copies_are_used_in_order_of_readiness() {
    let (mut store, rules) = setup(3);
    // The copies that need work have the lower UIDs.
    let work: Vec<_> = (0..10).map(|i| own(&mut store, Kind::Weapon, &format!("w{}", i / 2 + 1), json!({"uncap": 3})).uid).collect();
    let low = own(&mut store, Kind::Summon, "s7", json!({"uncap": 3}));
    enough(&mut store);
    let ready = own(&mut store, Kind::Summon, "s7", json!({"uncap": 4}));
    let r = run(&rules, &store, &ask(3)).unwrap();
    check(&r, &store.snapshot().unwrap());
    assert!(matches!(outcome(&r.assets, Kind::Summon, ready.uid), Outcome::Selected { standing: Standing::Confirmed, .. }));
    assert_eq!(outcome(&r.assets, Kind::Summon, low.uid), Outcome::SpareSummon);
    // No copy needs an upgrade while an equal one without it stays unused.
    for i in 1..=5 {
        let id = format!("w{i}");
        let of = |up: bool| r.assets.iter().filter(|a| a.asset.candidate.kind == Kind::Weapon && a.asset.candidate.item_id == id)
            .filter(|a| work.contains(&a.asset.candidate.uid) == up).map(|a| a.outcome).collect::<Vec<_>>();
        let needs = of(true).iter().any(|o| matches!(o, Outcome::Selected { .. }));
        assert!(!needs || of(false).iter().all(|o| matches!(o, Outcome::Selected { .. })), "{id}");
    }
    assert!(r.assets.iter().any(|a| matches!(a.outcome, Outcome::Selected { standing: Standing::Upgrade, .. })));
    // A required copy stays, also when another would do.
    let mut request = ask(3);
    request.required_weapons = vec![u32::try_from(work[0]).unwrap()];
    let r = run(&rules, &store, &request).unwrap();
    assert!(matches!(outcome(&r.assets, Kind::Weapon, work[0]), Outcome::Selected { standing: Standing::Upgrade, .. }));
}

#[test]
fn unclear_auras_change_neither_the_choice_nor_the_priority() {
    let (mut store, rules) = setup(5);
    enough(&mut store);
    let before = run(&rules, &store, &ask(5)).unwrap();
    let x = own(&mut store, Kind::Summon, "x", json!({}));
    let after = run(&rules, &store, &ask(5)).unwrap();
    // A 900% main aura and a 90% skill cap, and it still isn't the main summon.
    assert_eq!(after.build.selections.summons[0].id, before.build.selections.summons[0].id);
    assert_eq!(after.build.priority, before.build.priority);
    assert!(!matches!(outcome(&after.assets, Kind::Summon, x.uid), Outcome::Selected { position: 0, .. }));
    let detail = |r: &Recommendation| r.build.details.iter().find(|d| d.label.starts_with("Damage cap")).unwrap().value;
    assert_eq!(detail(&after), detail(&before));
}

#[test]
fn selectable_weapons_never_fill_a_gap_and_a_new_copy_does() {
    let (mut store, rules) = setup(0);
    enough(&mut store);
    let gone = store.snapshot().unwrap().copies.into_iter().find(|c| c.kind == Kind::Weapon).unwrap();
    store.remove(gone.kind, gone.uid, gone.revision).unwrap();
    let k = own(&mut store, Kind::Weapon, "k", json!({"uncap": 4, "level": 150, "skill_level": 15}));
    let no = run(&rules, &store, &ask(0)).unwrap();
    assert_eq!((no.build.selections.weapons.len(), outcome(&no.assets, Kind::Weapon, k.uid)), (9, Outcome::Unusable));
    assert_eq!(no.open_places, [OpenPlaces { kind: Place::Weapon, count: 1, why: Open::NothingLeft }, OpenPlaces { kind: Place::SubAura, count: 2, why: Open::NoneHelps }]);
    // An unusable copy can't be required either.
    let mut request = ask(0);
    request.required_weapons = vec![u32::try_from(k.uid).unwrap()];
    assert_eq!(refused(&rules, &store, &request), Reason::RequiredWeapon(u32::try_from(k.uid).unwrap()));
    store.restore(gone.kind, gone.uid).unwrap();
    let yes = run(&rules, &store, &ask(0)).unwrap();
    assert_ne!(yes.identity, no.identity);
    check(&yes, &store.snapshot().unwrap());
}

#[test]
fn too_little_of_anything_is_refused_with_the_count() {
    let (mut store, rules) = setup(1);
    assert_eq!(refused(&rules, &store, &ask(1)), Reason::TooFew { kind: Kind::Character, usable: 0, needed: 3 });
    enough(&mut store);
    let remove = |store: &mut Store, kind: Kind, id: &str| {
        let row = store.snapshot().unwrap().copies.into_iter().find(|c| c.kind == kind && c.item_id == id).unwrap();
        store.remove(kind, row.uid, row.revision).unwrap();
        row.uid
    };
    for id in ["s1", "s2"] { remove(&mut store, Kind::Summon, id); }
    let gone: Vec<_> = (3..=7).map(|i| remove(&mut store, Kind::Summon, &format!("s{i}"))).collect();
    assert_eq!(refused(&rules, &store, &ask(1)), Reason::TooFew { kind: Kind::Summon, usable: 0, needed: 1 });
    for uid in gone { store.restore(Kind::Summon, uid).unwrap(); }
    assert!(run(&rules, &store, &ask(1)).is_ok());
    let gone: Vec<_> = store.snapshot().unwrap().copies.iter().filter(|c| c.kind == Kind::Weapon).map(|c| c.item_id.clone()).collect();
    let gone: Vec<_> = gone.iter().map(|id| remove(&mut store, Kind::Weapon, id)).collect();
    assert_eq!(refused(&rules, &store, &ask(1)), Reason::TooFew { kind: Kind::Weapon, usable: 0, needed: 1 });
    for uid in gone { store.restore(Kind::Weapon, uid).unwrap(); }
    // Five characters remain, and only two of them have a tool the engine reads. That is enough
    // here, and the result says so about the third.
    remove(&mut store, Kind::Character, "c3");
    let r = run(&rules, &store, &ask(1)).unwrap();
    let third = &r.build.selections.characters[2].name;
    assert_eq!(r.build.limits.iter().filter(|l| l.contains("no skill that this evaluation reads")).count(), 1);
    assert!(r.build.limits.iter().any(|l| l.starts_with(&format!("{third} has no skill"))));
}

#[test]
fn equal_inputs_give_equal_results_and_every_change_shows() {
    let (mut store, rules) = setup(2);
    enough(&mut store);
    let mut snapshot = store.snapshot().unwrap();
    let text = |s: &Snapshot| serde_json::to_string(&recommend(&rules, s, &ask(2)).unwrap().unwrap()).unwrap();
    let first = text(&snapshot);
    let before = identity(&rules, &snapshot, &ask(2)).unwrap();
    snapshot.copies.reverse();
    assert_eq!(text(&snapshot), first);
    assert_eq!(identity(&rules, &snapshot, &ask(2)).unwrap(), before);
    let mut request = ask(2);
    request.plan = Plan::Charge;
    assert_ne!(identity(&rules, &snapshot, &request).unwrap(), before);
    // A restored backup can reach the same revision with other copies.
    snapshot.copies[0].progression.level = Some(1);
    let changed = identity(&rules, &snapshot, &ask(2)).unwrap();
    assert_eq!(changed.inventory_revision, before.inventory_revision);
    assert_ne!(changed.inventory_content, before.inventory_content);
}

pub(in crate::composition) fn pack() -> Connection {
    Connection::open_with_flags(std::env::var_os("SIERO_PACK").unwrap(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

/// The facts the search would see for one owned character.
fn seen_by_search(rules: &Rules, db: &Connection, id: &str, changes: Value, progression: Progression) -> Option<Actor> {
    let mut store = Store::temporary(Items::load(db).unwrap()).unwrap();
    own(&mut store, Kind::Character, id, changes);
    let assets = rules.resolve(rules.catalog.resolve(&store.snapshot().unwrap())).unwrap();
    let element = rules.element(Kind::Character, id).unwrap();
    let raid = ELEMENTS.iter().find(|e| serde_json::to_value(element).unwrap() == e.0).unwrap().2;
    let pool = collect(rules, &assets, element, &Request { progression, ..ask(0) });
    rules.scoped_facts(raid, std::iter::empty(), &pool.actors).actors.remove(id)
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn all_15_transcendable_characters_reach_the_search_only_at_supported_stages() {
    use Progression::*;
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    let mut query = db.prepare("SELECT id FROM characters WHERE rarity='SSR' AND max_uncap=6 ORDER BY id").unwrap();
    let ids: Vec<String> = query.query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    assert_eq!(ids.len(), 15);
    let json: String = db.query_row("SELECT value FROM meta WHERE key='composition'", [], |r| r.get(0)).unwrap();
    let facts = Catalog::read_facts(&db, &json).unwrap();
    let mut tools = 0;
    for id in &ids {
        // The unscoped actor sits at stage 6, so the old lookup finds nothing at 5.
        assert_eq!(facts.actors[id].uncap, 6);
        // Read from the source text here, without the resolver.
        let known_at = |n: u32| -> Vec<String> {
            facts.actors[id].skills.iter().filter(|s| {
                let (_, ix) = s.source.split_once(":skill:").unwrap();
                let text: String = db.query_row("SELECT obtain FROM character_skills WHERE character_id=?1 AND kind='skill' AND ix=?2",
                    [id.as_str(), ix], |r| r.get(0)).unwrap();
                text.lines().next().unwrap().trim_start_matches("Lvl ").parse::<u32>().unwrap() <= n
            }).map(|s| s.source.clone()).collect()
        };
        for (changes, progression, stage, reached) in [
            (json!({}), Current, 5, 100), (json!({"uncap": 5}), Current, 5, 100),
            (json!({"uncap": 5, "transcendence": "none"}), Obtainable, 5, 100),
            (json!({"uncap": 4}), Current, 4, 80), (json!({"uncap": 4}), Obtainable, 5, 100),
            (json!({"uncap": 5, "level": 44}), Current, 5, 44), (json!({"level": 1}), Current, 5, 1),
        ] {
            let actor = seen_by_search(&rules, &db, id, changes.clone(), progression).unwrap();
            assert_eq!(actor.uncap, stage, "{id} {changes}");
            assert_eq!(actor.skills.iter().map(|s| s.source.clone()).collect::<Vec<_>>(), known_at(reached), "{id} {changes}");
            tools += actor.skills.len();
        }
        let beyond = [json!("started"), json!(1), json!(4), json!(5)].map(|t| json!({"uncap": 5, "transcendence": t}));
        for progression in [Current, Obtainable] {
            // The state before the transcendence, with nothing that came later.
            for changes in &beyond {
                let actor = seen_by_search(&rules, &db, id, changes.clone(), progression).unwrap();
                assert_eq!((actor.uncap, actor.skills.iter().map(|s| s.source.clone()).collect::<Vec<_>>()), (5, known_at(100)), "{id} {changes}");
            }
            // Only a level points to one, and nobody confirmed it.
            assert!(seen_by_search(&rules, &db, id, json!({"level": 130}), progression).is_none(), "{id}");
        }
    }
    assert!(tools > 0);
    println!("{} transcendable characters, {tools} ability grants compared", ids.len());
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn the_seven_level_100_abilities_never_reach_the_search() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    for id in ["3040006000", "3040008000", "3040041000", "3040060000", "3040141000", "3040159000", "3040298000"] {
        for changes in [json!({}), json!({"uncap": 5, "level": 100})] {
            let actor = seen_by_search(&rules, &db, id, changes, Progression::Obtainable).unwrap();
            assert!(actor.skills.iter().all(|s| s.source != format!("{id}:skill:4")), "{id}");
        }
    }
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn reported_summon_effects_are_withheld_and_sound_ones_beside_them_are_kept() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    let aura = |id: &str, slot: usize| {
        let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
        own(&mut store, Kind::Summon, id, json!({}));
        let assets = rules.resolve(rules.catalog.resolve(&store.snapshot().unwrap())).unwrap();
        let (p, _) = usable(&assets.assets[0].state, Progression::Current).unwrap();
        let Mechanics::Summon { main, sub, .. } = &p.mechanics else { panic!() };
        let a = [main, sub][slot];
        [&a.effects, &a.withheld].map(|l| l.iter().map(|b| format!("{} {} {}", b.stat, b.group, b.value)).collect::<Vec<_>>().join(", "))
    };
    // Hisoka, Golden Piña (main and sub), Grand Order.
    assert_eq!(aura("2040440000", 0), ["", "atk normal 50, damage_cap other 10"]);
    assert_eq!(aura("2040364000", 0), ["", "atk normal 50"]);
    assert_eq!(aura("2040364000", 1), ["", "atk normal 20"]);
    assert_eq!(aura("2040065000", 0), ["", "atk normal 40"]);
    // Sethlans and Qilin keep the clause that stands on its own.
    assert_eq!(aura("2040171000", 0), ["hp normal 10", "atk elemental 90"]);
    assert_eq!(aura("2040158000", 0), ["atk elemental 50", "damage_cap other 25"]);
}

/// The fixture with other base skills: one list per character, "S1" and so on.
pub(in crate::composition) fn setup_with(n: usize, skills: &[(&str, Value)], weapons: &str) -> (Store, Rules) {
    let db = game(n);
    for i in 1..=7 {
        let id = format!("c{i}");
        let effect = skills.iter().find(|(c, _)| *c == id).map(|(_, e)| e.clone());
        let list: Vec<Value> = effect.into_iter().map(|mut e| {
            e["source"] = json!(format!("{id}:skill:1"));
            e["name"] = json!("S1");
            e
        }).collect();
        db.execute("INSERT OR IGNORE INTO character_skills(character_id,kind,ix,name,obtain) VALUES (?1,'skill',1,'S1','Lvl 1')", [&id]).unwrap();
        db.execute("UPDATE meta SET value=json_set(value,?1,json(?2)) WHERE key='composition'",
            [format!("$.actors.{id}.skills"), json!(list).to_string()]).unwrap();
    }
    // Out of reach, so that no team works through skill hits alone.
    db.execute("UPDATE meta SET value=json_set(value,?1,999) WHERE key='composition'", [format!("$.raids.{}.hits", ELEMENTS[n].2)]).unwrap();
    db.execute_batch(weapons).unwrap();
    (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap())
}

const ONE_CHARGE_USER: fn() -> [(&'static str, Value); 3] = || [
    ("c1", json!({"instant": true, "bar": 20})), ("c2", json!({"protect": true})), ("c3", json!({"debuffs": ["blind"]})),
];
/// A second skill for w6, the weapon with the least ATK.
pub(in crate::composition) fn w6(stat: &str, value: f64) -> String {
    format!("INSERT INTO weapon_skills(weapon_id,slot,name,icon) VALUES ('w6',2,'Second','i');
        INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty) VALUES ('weapon_skill','w6:2:0','{stat}','normal',
        '{{\"unit\":\"%\",\"levels\":[1,10,15],\"values\":[{value},{value},{value}]}}','documented')")
}

#[test]
fn a_reserve_never_keeps_anyone_out_of_the_front() {
    // Whoever has the fewest abilities, the three that work together must stay available.
    for quiet in [["c4", "c5"], ["c5", "c6"], ["c4", "c6"]] {
        let mut skills = ONE_CHARGE_USER().to_vec();
        skills[0].1["ca_up"] = json!(true);
        for id in quiet { skills.push((id, json!({"debuffs": ["blind"], "hits": 1}))); }
        let (mut store, rules) = setup_with(1, &skills, "");
        enough(&mut store);
        let extra = ["c4", "c5", "c6"].into_iter().find(|id| !quiet.contains(id)).unwrap();
        let row = store.snapshot().unwrap().copies.into_iter().find(|c| c.item_id == extra).unwrap();
        store.remove(row.kind, row.uid, row.revision).unwrap();
        // Exactly five characters: the front takes c1 and c2, and only they protect or charge.
        let r = run(&rules, &store, &ask(1)).unwrap();
        check(&r, &store.snapshot().unwrap());
        let front = ids(&r.build.selections.characters[..3]);
        assert!(front.contains(&"c1") && !r.pruned.reserves, "{front:?}");
    }
}

#[test]
fn reserve_passives_are_used_when_free_and_reported_when_left_out() {
    // More passives than the search compares, on the characters the front needs too.
    let mut skills = ONE_CHARGE_USER().to_vec();
    skills[0].1["ca_up"] = json!(true);
    for (n, s) in skills.iter_mut().enumerate() { s.1["starting_bar"] = json!(30 - n); }
    skills.push(("c4", json!({"starting_bar": 5})));
    let (mut store, rules) = setup_with(1, &skills, "");
    enough(&mut store);
    let r = run(&rules, &store, &ask(1)).unwrap();
    assert!(r.pruned.reserves && r.build.limits.iter().any(|l| l.contains("reserve passives")));
    assert!(ids(&r.build.selections.characters[..3]).contains(&"c1"));
    // With only c4's passive there is nothing to leave out, and c4 is in reserve for it.
    for s in &mut skills[..3] { s.1.as_object_mut().unwrap().remove("starting_bar"); }
    let (mut store, rules) = setup_with(1, &skills, "");
    enough(&mut store);
    let r = run(&rules, &store, &ask(1)).unwrap();
    assert!(!r.pruned.reserves && ids(&r.build.selections.characters[3..]).contains(&"c4"));
    assert!(r.build.reasons.iter().any(|l| l.contains("5% starting charge from reserve")));
}

/// A passive for several kinds of weapon skill counts once for each kind, from the front row too, and
/// adds to another one only where that is documented.
#[test]
fn passives_of_characters_raise_normal_and_omega_skills_wherever_they_stand() {
    use crate::composition::evaluation::{Domain, Reason as Why};
    let element: Element = serde_json::from_value(json!(ELEMENTS[1].0)).unwrap();
    let (normal, omega) = (engine::normal_families(element), engine::omega_family(element).unwrap());
    let all: Vec<&str> = normal.iter().copied().chain([omega]).collect();
    let names = format!("UPDATE weapon_skills SET name='{} Might' WHERE weapon_id IN ('w1','w2');
        UPDATE effects SET modifier_group='omega' WHERE source_id IN ('w1:1:0','w2:1:0');
        UPDATE weapon_skills SET name='{} Might' WHERE weapon_id IN ('w3','w4','w5');", omega.replace('\'', "''"), normal[1].replace('\'', "''"));
    // What the team counts, and the reasons for passives that don't.
    let team = |passives: &[(&str, Value)]| {
        // The front three are the only ones who can attack together.
        let mut skills: Vec<_> = ["c1", "c2", "c3"].map(|id| (id, json!({"triple": true, "echo": true, "debuffs": ["atk down"]}))).into();
        for (id, passive) in passives {
            let mut skill = skills.iter().find(|s| s.0 == *id).map_or(json!({}), |s| s.1.clone());
            skill.as_object_mut().unwrap().extend(passive.as_object().unwrap().clone());
            skills.retain(|s| s.0 != *id);
            skills.push((*id, skill));
        }
        let (mut store, rules) = setup_with(1, &skills, &names);
        enough(&mut store);
        let r = run(&rules, &store, &ask(1)).unwrap();
        let row = |label: &str| r.build.details.iter().find(|d| d.label == label).and_then(|d| d.value).unwrap_or(0.);
        let at = |id: &str| r.build.selections.characters.iter().position(|c| c.id == id);
        let unclear = r.build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.domain == Some(Domain::OmegaSkillBoost) && e.reason == Some(Why::StackingNotEstablished)).count();
        ([row("Normal boost from characters"), row("Omega boost from characters")], [at("c1"), at("c4"), at("c5")], unclear, r.build.priority[9])
    };
    let wide = json!({"family_passive": 20, "families": all});
    let mut both = wide.clone();
    both["stacks_with"] = json!(["c5"]);
    let narrow = json!({"family_passive": 10, "family": omega});
    let none = team(&[]);
    assert_eq!((none.0, none.2), ([0., 0.], 0));
    // Sub allies.
    let one = team(&[("c4", wide.clone())]);
    assert_eq!((one.0, one.1[1].is_some_and(|n| n > 2)), ([20., 20.], true));
    assert!(one.3 > none.3);
    let documented = team(&[("c4", both), ("c5", narrow.clone())]);
    assert_eq!((documented.0, documented.2), ([20., 30.], 0));
    let unknown = team(&[("c4", wide.clone()), ("c5", narrow)]);
    assert_eq!(unknown.0, [20., 20.]);
    assert_eq!(unknown.2, usize::from(unknown.1[2].is_some()));
    // The front row.
    let front = team(&[("c1", wide)]);
    assert_eq!((front.0, front.1[0].is_some_and(|n| n < 3)), ([20., 20.], true));
    assert_eq!(front.3, one.3);
}

/// A skill that needs a boost of 280% looks at each kind of weapon skill alone. The encounter's 60% count for
/// its own family only, as gbf.wiki says of the Omega III raids. Character passives count too.
#[test]
fn a_skill_that_needs_280_percent_counts_from_exactly_there() {
    use crate::composition::evaluation::{Domain, Reason as Why, Status};
    let element: Element = serde_json::from_value(json!(ELEMENTS[1].0)).unwrap();
    let omega = engine::omega_family(element).unwrap();
    // Boosts from auras, the passive, the family that the encounter boosts, and whether the skill counts.
    for (boosts, passive, family, counts) in [
        ([0, 219], 0, Some(omega), false),
        ([0, 220], 0, Some(omega), true),
        ([200, 200], 0, Some(omega), false),
        ([220, 0], 0, Some(omega), false),
        ([0, 200], 20, Some(omega), true),
        ([0, 200], 0, Some(omega), false),
        ([0, 220], 0, None, false),
        ([280, 0], 0, Some(omega), true),
        ([279, 0], 0, Some(omega), false),
    ] {
        let mut skills: Vec<_> = ["c1", "c2", "c3"].map(|id| (id, json!({"triple": true, "echo": true, "debuffs": ["atk down"]}))).into();
        if passive > 0 { skills[0].1.as_object_mut().unwrap().extend(json!({"family_passive": passive, "family": omega}).as_object().unwrap().clone()); }
        let aura = |id: &str, group: &str, value: i32, names: &str| if value == 0 { String::new() } else {
            format!("DELETE FROM effects WHERE source_id='{id}:main';
                UPDATE summons SET aura='{value}% boost to {names} weapon skills.' WHERE id='{id}';
                INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty)
                VALUES ('summon_aura','{id}:main','aura_boost','{group}','{{\"value\":{value}}}','documented');")
        };
        let raid = family.map_or(String::new(), |f| format!("UPDATE meta SET value=json_set(value,'$.raids.{0}.family','{1}','$.raids.{0}.boost',60) WHERE key='composition';",
            format_args!("\"{}\"", ELEMENTS[1].2), f.replace('\'', "''")));
        // Only s7 can lead, and s8 is lent.
        let sql = [
            format!("UPDATE weapon_skills SET name='{} Might'; UPDATE effects SET modifier_group='omega' WHERE source_kind='weapon_skill';
                DELETE FROM effects WHERE source_id IN ('s1:main','s2:main','s3:main','s4:main','s5:main','s6:main');", omega.replace('\'', "''")),
            aura("s7", "normal", boosts[0], "Water''s, Tsunami''s, and Hoarfrost''s"), aura("s8", "omega", boosts[1], "Oceansoul''s"), raid,
            second("w1", &[("damage_amp", json!({"value": 5}), Some("boost_at_least:280"))]),
        ].concat();
        let (mut store, rules) = setup_with(1, &skills, &sql);
        enough(&mut store);
        let r = run(&rules, &store, &ask(1)).unwrap();
        let row = |label: &str| r.build.details.iter().find(|d| d.label == label).and_then(|d| d.value).unwrap_or(0.);
        assert_eq!(row("Omega boost from characters"), f64::from(passive));
        let effects = &r.build.evaluation.as_ref().unwrap().effects;
        let found: Vec<_> = effects.iter().filter(|e| e.domain == Some(Domain::DamageAmplified)).map(|e| (e.status, e.reason)).collect();
        let expected = if counts { (Status::Active, None) } else { (Status::Inactive, Some(Why::SkillBoostTooLow)) };
        assert_eq!(found, vec![expected; 2], "{boosts:?} {passive} {family:?}");
    }
    // The boost of a raid for another element never gets that far.
    let raid = format!("$.raids.{}", ELEMENTS[1].2);
    let (mut store, rules) = setup_with(1, &ECHO(), &format!("UPDATE meta SET value=json_set(value,'{raid}.family','{}','{raid}.boost',60)
        WHERE key='composition';", engine::omega_family(Element::Fire).unwrap().replace('\'', "''")));
    enough(&mut store);
    assert_eq!(refused(&rules, &store, &ask(1)), Reason::UnsupportedEncounter);
}

/// Two stronger stat summons have less skill boost. The third is worth keeping only
/// when its aura switches on the weapon's team-wide amplification.
#[test]
fn a_main_summon_that_activates_a_weapon_threshold_survives_the_shortlist() {
    use evaluation::{Domain, Reason as Why, Status};
    for (last_aura, wins, status, reason) in [
        (140, true, Status::Active, None),
        (139, false, Status::Inactive, Some(Why::SkillBoostTooLow)),
    ] {
        let mut sql = "DELETE FROM effects WHERE source_kind='summon_aura';
            UPDATE effects SET modifier_group='omega' WHERE source_kind='weapon_skill';
            UPDATE summons SET atk_max=2500;
            UPDATE summons SET atk_max=3900 WHERE id='s1';
            UPDATE summons SET atk_max=3600 WHERE id='s2';
            UPDATE summons SET atk_max=100 WHERE id='s3';".to_string();
        for (id, value) in [("s1", 134), ("s2", 138), ("s3", last_aura), ("s8", 140)] {
            sql.push_str(&format!("UPDATE summons SET aura='{value}% boost to Oceansoul''s weapon skills.' WHERE id='{id}';
                INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty)
                VALUES ('summon_aura','{id}:main','aura_boost','omega','{{\"value\":{value}}}','documented');"));
        }
        sql.push_str(&second("w1", &[("damage_amp", json!({"value":30}), Some("advantage;boost_at_least:280;unique:test amplification"))]));
        let skills = ["c1", "c2", "c3"].map(|id| (id, json!({"triple":true, "echo":true, "debuffs":["atk down"]})));
        let (mut store, rules) = setup_with(1, &skills, &sql);
        enough(&mut store);
        let request = Request { required_weapons: (1..=9).collect(), sub_aura_slots: false, ..ask(1) };
        let snapshot = store.snapshot().unwrap();
        let element = rules.encounter(&request.raid).unwrap();
        let assets = rules.resolve(rules.catalog.resolve(&snapshot)).unwrap();
        let mut pool = collect(&rules, &assets, element, &request);
        let class = packages(&rules, &request).unwrap();
        let Prepared { mut catalog, mut inventory, jobs, .. } = prepare(&rules, &mut pool, element, &request, class)
            .unwrap_or_else(|why| panic!("{why:?}"));
        inventory.jobs = jobs;
        catalog.explain = true;
        let build = |search| catalog.build_for(&inventory, &request.raid, true, search, request.plan).unwrap();
        let bounded = build(Search::Bounded);
        let exact = build(Search::Exhaustive);
        assert_eq!(exact.selections.summons[0].id == "s3", wins, "{last_aura}");
        assert_eq!(bounded.selections.summons[0].id == "s3", wins, "{last_aura}");
        assert_eq!(bounded.priority, exact.priority);
        let effects = bounded.evaluation.unwrap().effects;
        assert!(effects.iter().any(|e| e.domain == Some(Domain::DamageAmplified) && e.status == status && e.reason == reason));
    }
}

/// Nine locked copies, and five hands of which w6 has the least ATK.
fn locked(n: usize, store: &mut Store) -> Request {
    for i in 1..=6 { own(store, Kind::Character, &format!("c{i}"), json!({})); }
    for i in 1..=7 { own(store, Kind::Summon, &format!("s{i}"), json!({})); }
    let locks = (0..9).map(|i| own(store, Kind::Weapon, &format!("w{}", i / 2 + 1), json!({})).uid as u32).collect();
    for i in [1, 2, 3, 4, 6] { own(store, Kind::Weapon, &format!("w{i}"), json!({})); }
    Request { required_weapons: locks, ..ask(n) }
}

#[test]
fn the_only_hand_that_makes_a_route_possible_is_recovered() {
    let (mut store, rules) = setup_with(1, &ONE_CHARGE_USER(), &w6("ougi_damage", 7.5));
    let request = locked(1, &mut store);
    let r = run(&rules, &store, &request).unwrap();
    check(&r, &store.snapshot().unwrap());
    assert_eq!((r.build.selections.weapons[0].id.as_str(), r.build.strategy.as_str()), ("w6", "Charge Attack"));
    // Every hand was compared, so nothing was left out.
    assert_eq!(r.pruned, Pruned::default());
    // Without the locks the grid finds room for it.
    let r = run(&rules, &store, &ask(1)).unwrap();
    assert!(ids(&r.build.selections.weapons).contains(&"w6"));
}

#[test]
fn a_limited_search_and_a_missing_item_are_told_apart() {
    // Hands were left out here too, but none of them could help.
    let (mut store, rules) = setup_with(1, &ONE_CHARGE_USER(), "");
    let request = locked(1, &mut store);
    let Reason::NoTeam(why) = refused(&rules, &store, &request) else { panic!() };
    assert!(!why[0].text.contains("limited"), "{}", why[0].text);
    // Double attack that needs a 20% boost, and two weapons that supply 10% each. Recovery
    // looks for three open places beside the main hand. No weapon in the pack needs this today.
    let weapons = second("w6", &[("double_attack_rate", json!({"value": 5}), Some("boost_at_least:20"))])
        + &second("w5", &[("aura_boost", json!({"value": 10}), None)]);
    for (locks, found) in [(6, true), (7, false)] {
        let (mut store, rules) = setup_with(1, &ECHO(), &weapons);
        let request = Request { plan: Plan::Normal, ..locked(1, &mut store) };
        own(&mut store, Kind::Weapon, "w5", json!({}));
        // w6 has less ATK than anything else, so only recovery reaches for it.
        for i in 0..8 { own(&mut store, Kind::Weapon, &format!("w{}", i / 2 + 1), json!({})); }
        let mut request = request;
        request.required_weapons.truncate(locks);
        let answer = run(&rules, &store, &request);
        if found {
            let picks = ids(&answer.as_ref().unwrap().build.selections.weapons).into_iter().map(String::from).collect::<Vec<_>>();
            assert_eq!((picks.iter().filter(|w| *w == "w5").count(), picks.contains(&"w6".into())), (2, true));
        } else {
            // It would fit with one of the three as main hand. The search misses that and says so.
            assert!(matches!(answer.unwrap_err().reason, Reason::SearchLimited(why) if why[0].text.contains("limited")));
        }
    }
}

const ECHO: fn() -> [(&'static str, Value); 3] = || [
    ("c1", json!({"echo": true})), ("c2", json!({"protect": true})), ("c3", json!({"heal": true})),
];
/// A second skill with these effects: stat, value and condition.
fn second(id: &str, effects: &[(&str, Value, Option<&str>)]) -> String {
    let mut sql = format!("INSERT INTO weapon_skills(weapon_id,slot,name,icon) VALUES ('{id}',2,'Second','i');");
    for (stat, value, condition) in effects {
        let condition = condition.map_or("NULL".into(), |c| format!("'{c}'"));
        sql += &format!("INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty)
            VALUES ('weapon_skill','{id}:2:0','{stat}','normal','{value}',{condition},'documented');");
    }
    sql
}

#[test]
fn every_effect_the_evaluator_reads_can_make_a_route_possible() {
    // Every element, with the hand that matters last in ATK behind four others.
    for (n, element) in ELEMENTS.iter().enumerate() {
        let (own_element, other) = (format!("element:{}", element.0), format!("element:{}", ELEMENTS[(n + 1) % 6].0));
        let rate = |c: &str| vec![("double_attack_rate", json!({"value": 5}), Some(c.to_string()))];
        let per_type = |c: &str| vec![("da_per_type", json!({"value": 1, "cap": 10}), Some(c.to_string()))];
        let boosted = |c: &str| vec![("aura_boost", json!({"value": 10}), None), ("double_attack_rate", json!({"value": 5}), Some(c.to_string()))];
        let charge = |c: &str| vec![("ougi_damage", json!({"value": 5}), Some(c.to_string()))];
        for (plan, effects, applies) in [
            (Plan::Normal, rate(&own_element), true), (Plan::Normal, rate(&other), false),
            (Plan::Normal, rate("advantage"), true),
            (Plan::Normal, per_type("weapon_type:sabre"), true), (Plan::Normal, per_type("weapon_type:axe"), false),
            (Plan::Normal, boosted("boost_at_least:10"), true), (Plan::Normal, boosted("boost_at_least:11"), false),
            (Plan::Charge, charge(&own_element), true), (Plan::Charge, charge(&other), false),
            // Conditions the charge rule doesn't accept give no route, in the search and here.
            (Plan::Charge, charge("advantage"), false),
        ] {
            let list: Vec<_> = effects.iter().map(|(s, v, c)| (*s, v.clone(), c.as_deref())).collect();
            let skills = if plan == Plan::Normal { ECHO() } else { ONE_CHARGE_USER() };
            let (mut store, rules) = setup_with(n, &skills, &second("w6", &list));
            let request = Request { plan, ..locked(n, &mut store) };
            // Then with open slots and more spare weapons than the search compares.
            for i in 0..8 { own(&mut store, Kind::Weapon, &format!("w{}", i / 2 + 1), json!({})); }
            for locks in [9, 8, 0] {
                let mut request = request.clone();
                request.required_weapons.truncate(locks);
                match run(&rules, &store, &request) {
                    Ok(r) => {
                        assert!(applies, "{element:?} {list:?}");
                        check(&r, &store.snapshot().unwrap());
                        let weapons = ids(&r.build.selections.weapons);
                        assert!(if locks == 9 { weapons[0] == "w6" } else { weapons.contains(&"w6") && r.pruned.equipment });
                        let again = run(&rules, &store, &request).unwrap();
                        assert_eq!(serde_json::to_string(&again).unwrap(), serde_json::to_string(&r).unwrap());
                    }
                    Err(e) => assert!(!applies && matches!(e.reason, Reason::NoTeam(_)), "{element:?} {list:?} {locks} {:?}", e.reason),
                }
            }
        }
    }
}

#[test]
fn unknown_transcendence_is_never_confirmed() {
    let (mut store, rules) = setup(0);
    enough(&mut store);
    let c7 = own(&mut store, Kind::Character, "c7", json!({"uncap": 5, "level": 100}));
    let c1 = store.snapshot().unwrap().copies.into_iter().find(|c| c.item_id == "c1").unwrap();
    store.update(c1.kind, c1.uid, c1.revision, Change::from_json(&json!({"uncap": 4, "level": 80})).unwrap()).unwrap();
    for progression in [Progression::Current, Progression::Obtainable] {
        let request = Request { progression, ..ask(0) };
        let standing = |r: &Recommendation, uid| match outcome(&r.assets, Kind::Character, uid) {
            Outcome::Selected { standing, .. } => standing,
            other => panic!("{other:?}"),
        };
        let r = run(&rules, &store, &request).unwrap();
        // Still used at 5 stars, with the open question stated.
        assert_eq!(standing(&r, c7.uid), Standing::Assumed);
        assert!(r.build.limits.iter().any(|l| l.contains("transcended: c7")));
        // It can't transcend, so nothing is open.
        assert_eq!(standing(&r, c1.uid), Standing::Confirmed);
        let asset = &r.assets.iter().find(|a| a.asset.candidate.item_id == "c7").unwrap().asset;
        assert_eq!(asset.candidate.observations.transcendence, crate::composition::runtime::Observation::Absent);
    }
    let row = store.snapshot().unwrap().copies.into_iter().find(|c| c.item_id == "c7").unwrap();
    let change = json!({"uncap": 5, "transcendence": "none", "level": 100});
    store.update(row.kind, row.uid, row.revision, Change::from_json(&change).unwrap()).unwrap();
    let r = run(&rules, &store, &ask(0)).unwrap();
    assert!(matches!(outcome(&r.assets, Kind::Character, c7.uid), Outcome::Selected { standing: Standing::Confirmed, .. }));
    assert!(!r.build.limits.iter().any(|l| l.contains("transcended:")));
}

#[test]
fn equal_copies_are_ranked_by_what_they_certainly_still_need() {
    let (mut store, rules) = setup(1);
    let changes = [
        json!({"uncap": 3, "level": 1, "skill_level": 1}),    // 0
        json!({"uncap": 3, "level": 100, "skill_level": 1}),  // 1: incomparable with 2
        json!({"uncap": 3, "level": 1, "skill_level": 10}),   // 2
        json!({"uncap": 3}),                                  // 3: unknown level, at most 100
        json!({"uncap": 3, "level": 100, "skill_level": 10}), // 4: no more than any of the above
        json!({}),                                            // 5
        json!({"uncap": 4, "level": 150, "skill_level": 15}), // 6
    ];
    let uids: Vec<_> = changes.into_iter().map(|c| own(&mut store, Kind::Weapon, "w1", c).uid).collect();
    let assets = rules.resolve(rules.catalog.resolve(&store.snapshot().unwrap())).unwrap();
    let mut left: Vec<Ready<i64>> = assets.assets.iter().map(|a| {
        let (p, standing) = usable(&a.state, Progression::Obtainable).unwrap();
        (needs(Kind::Weapon, p), standing, a.candidate.uid)
    }).collect();
    let pick = |mut left: Vec<Ready<i64>>| {
        let mut order = vec![];
        while let Some(i) = readiest(&left) {
            let uid = left.remove(i).2;
            order.push(uids.iter().position(|u| *u == uid).unwrap());
        }
        order
    };
    assert_eq!(pick(left.clone()), [6, 5, 4, 1, 2, 0, 3]);
    left.reverse();
    assert_eq!(pick(left), [6, 5, 4, 1, 2, 0, 3]);
}

/// w6 has the least ATK and by far the best skills. Four copies, beside two each of w1 to w5.
fn strong_and_light() -> (Store, Rules) {
    let db = game(1);
    db.execute_batch(&w6("atk", 40.).replace("'normal'", "'ex'")).unwrap();
    let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
    enough(&mut store);
    for _ in 0..4 { own(&mut store, Kind::Weapon, "w6", json!({})); }
    (store, rules)
}

#[test]
fn a_weapon_with_little_atk_and_strong_skills_takes_every_slot_it_improves() {
    let (store, rules) = strong_and_light();
    let r = run(&rules, &store, &ask(1)).unwrap();
    check(&r, &store.snapshot().unwrap());
    // Two flexible slots alone would leave two of the four copies out.
    let grid = ids(&r.build.selections.weapons);
    assert_eq!(grid.iter().filter(|id| **id == "w6").count(), 4, "{grid:?}");
    // Requiring them changes nothing, and swapped weapons are still not a full comparison.
    let all = (11..=14).collect();
    let l = run(&rules, &store, &Request { required_weapons: all, ..ask(1) }).unwrap();
    assert_eq!(l.build.priority, r.build.priority);
    assert!(r.pruned.equipment);
}

#[test]
fn a_better_weapon_never_replaces_a_required_one() {
    let (store, rules) = strong_and_light();
    let free = run(&rules, &store, &ask(1)).unwrap();
    // The five weakest of the rest, and then as many as leave a single slot.
    for locks in [vec![6, 7, 8, 9, 10], (3..=10).collect::<Vec<u32>>()] {
        let r = run(&rules, &store, &Request { required_weapons: locks.clone(), ..ask(1) }).unwrap();
        check(&r, &store.snapshot().unwrap());
        for uid in &locks {
            assert!(r.build.selections.weapons[1..].iter().any(|w| w.copy_uid == Some(*uid)), "{uid}");
        }
        let taken = ids(&r.build.selections.weapons).iter().filter(|id| **id == "w6").count();
        // The main weapon can be one of them too.
        assert_eq!(taken, 4.min(10 - locks.len()), "{locks:?}");
        assert!(r.build.priority <= free.build.priority);
    }
}

/// Water, with this text for w6's second skill of 40% ATK, and these races for c1 to c6.
fn worded(text: &str, races: [&str; 6]) -> (Store, Rules) {
    let db = game(1);
    db.execute_batch(&w6("atk", 40.)).unwrap();
    db.execute("UPDATE weapon_skills SET description=?1 WHERE weapon_id='w6' AND slot=2", [text]).unwrap();
    for (i, race) in races.iter().enumerate() {
        db.execute("UPDATE characters SET race=NULLIF(?1,'') WHERE id=?2", [race.to_string(), format!("c{}", i + 1)]).unwrap();
    }
    let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
    enough(&mut store);
    for _ in 0..2 { own(&mut store, Kind::Weapon, "w6", json!({})); }
    (store, rules)
}
fn w6_boost(r: &Recommendation) -> Vec<&crate::composition::evaluation::Effect> {
    r.build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.source.ability.as_deref() == Some("Second")).collect()
}

#[test]
fn a_boost_for_a_race_counts_for_the_members_it_reaches() {
    use crate::composition::evaluation::{Domain, Reason as Why, RecipientKind, Status};
    let both = |text, races| {
        let (store, rules) = worded(text, races);
        let r = run(&rules, &store, &Request { required_weapons: vec![11, 12], ..ask(1) }).unwrap();
        check(&r, &store.snapshot().unwrap());
        r
    };
    let raw = |r: &Recommendation| r.build.priority[9] as f64;
    let normal = |r: &Recommendation| r.build.details.iter().find(|d| d.label == "Normal ATK").unwrap().value.unwrap();
    const PRIMAL: &str = "Big boost to water primal allies' ATK";
    let everyone = both("Big boost to water allies' ATK", ["Human"; 6]);
    let without = both("Boost to Humans' HP.", ["Human"; 6]);
    assert_eq!(normal(&everyone) - normal(&without), 80.);
    let factor = raw(&everyone) / raw(&without);
    for (races, reached) in [(["Primal"; 6], 4), (["human"; 6], 1), (["Other"; 6], 1), ([""; 6], 1), (["Human,Primal"; 6], 4)] {
        let r = both(PRIMAL, races);
        // The MC and each Primal have all of it, and the rest have nothing.
        let expected = 1. + (factor - 1.) * reached as f64 / 4.;
        assert!((raw(&r) / raw(&without) - expected).abs() < 1e-3, "{races:?}: {} {expected}", raw(&r) / raw(&without));
        assert_eq!(normal(&r), normal(&without));
        let rows: Vec<_> = r.build.details.iter().filter(|d| d.label == "w6 · primal normal atk").collect();
        assert_eq!((rows.len(), rows[0].value), (1, Some(80.)));
        assert!(rows[0].condition.as_deref().unwrap().starts_with("Primal characters and MC only (MC"));
        let effects = w6_boost(&r);
        assert_eq!(effects.len(), 2);
        for e in effects {
            assert_eq!((e.status, e.domain, e.counted, e.recipients.kind, e.recipients.members.len()), (Status::Active, Some(Domain::RaceAtk), Some(40.), RecipientKind::Named, reached));
        }
    }
    // A mixed party. Whoever is in front, exactly the Primal ones are named.
    let r = both(PRIMAL, ["Primal", "Human", "Primal", "Erune", "Primal", "Draph"]);
    let primal = r.build.selections.characters[..3].iter().filter(|c| ["c1", "c3", "c5"].contains(&c.id.as_str())).count();
    assert!(w6_boost(&r).iter().all(|e| e.recipients.members.len() == 1 + primal));
    assert!((raw(&r) / raw(&without) - 1. - (factor - 1.) * (1 + primal) as f64 / 4.).abs() < 1e-3);
    // Nobody fits, not even the MC.
    let r = both("Boost to water Harvins' ATK", ["Human"; 6]);
    assert_eq!((raw(&r), normal(&r)), (raw(&without), normal(&without)));
    assert!(w6_boost(&r).iter().all(|e| (e.status, e.reason, e.counted) == (Status::Inactive, Some(Why::NoRecipient), Some(0.))));
    assert!(!r.build.details.iter().any(|d| d.label.contains("harvin")));
}

#[test]
fn what_cannot_be_placed_or_rated_gets_no_credit_and_is_said() {
    use crate::composition::evaluation::{NoticeCode, Reason as Why, Status};
    let required = |text: &str| {
        let (store, rules) = worded(text, ["Primal"; 6]);
        run(&rules, &store, &Request { required_weapons: vec![11, 12], ..ask(1) }).unwrap()
    };
    let without = required("Boost to Humans' HP.");
    for (text, status, reason) in [
        ("Big boost to ATK for a water ally in second position.", Status::Unsupported, Why::RecipientsNotSupported),
        ("Big boost to water allies' ATK / Take DMG worth 20% of max HP at battle start", Status::Unevaluated, Why::CostNotEvaluated),
    ] {
        let r = required(text);
        assert_eq!(r.build.priority, without.build.priority, "{text}");
        assert!(w6_boost(&r).iter().all(|e| (e.status, e.reason, e.counted, e.credit) == (status, Some(reason), None, None)));
        let notices: Vec<_> = r.build.evaluation.as_ref().unwrap().notices.iter().filter(|n| n.code == NoticeCode::WeaponCostNotEvaluated).collect();
        let cost = reason == Why::CostNotEvaluated;
        // One subject for both copies.
        assert_eq!(notices.iter().map(|n| n.subjects.len()).collect::<Vec<_>>(), if cost { vec![1] } else { vec![] });
        assert_eq!(r.build.limits.iter().any(|l| l.contains("w6 (Take DMG worth 20% of max HP at battle start)")), cost);
        // The strong number alone never puts it in the grid. Without the downside it would be there.
        let (store, rules) = worded(text, ["Primal"; 6]);
        assert!(!ids(&run(&rules, &store, &ask(1)).unwrap().build.selections.weapons).contains(&"w6"), "{text}");
    }
    let (store, rules) = worded("Big boost to water allies' ATK", ["Primal"; 6]);
    assert!(ids(&run(&rules, &store, &ask(1)).unwrap().build.selections.weapons).contains(&"w6"));

    // The two downsides with a rule count next to the boost.
    let plain = required("Big boost to water allies' ATK");
    let value = |r: &Recommendation, label: &str| r.build.details.iter().find(|d| d.label == label).unwrap().value.unwrap();
    for (more, hp, double) in [("10% cut to water allies' max HP", -20., 6.5), ("10% hit to double attack rate", 0., 0.)] {
        let r = required(&format!("Big boost to water allies' ATK / {more}"));
        assert_eq!((value(&r, "Normal ATK"), value(&r, "Max HP modifier"), value(&r, "Double attack rate incl. base")), (value(&plain, "Normal ATK"), hp, double), "{more}");
        assert_eq!(w6_boost(&r).iter().filter(|e| e.counted == Some(-10.)).count(), 2);
    }
}

/// The weapon that showed the missing limit, with the pack's own texts and races.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn medusiana_floatie_raises_atk_of_primals_and_the_mc() {
    use crate::composition::evaluation::{Domain, Source, SourceKind};
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    let class = facts.classes.iter().find(|(_, c)| c.weapons.iter().any(|w| w == "bow")).unwrap().0;
    let mut seen = BTreeSet::new();
    for races in ["race='Human'", "race='Primal' OR race='Erune'", "race<>'Human'", "1"] {
        let party: Vec<String> = db.prepare(&format!("SELECT id FROM characters WHERE rarity='SSR' AND element='fire' AND ({races}) ORDER BY id")).unwrap()
            .query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        let store = real(&db, "fire", &party.iter().map(String::as_str).collect::<Vec<_>>(), &["1040711800"; 10]);
        let request = Request { progression: Progression::Obtainable, ..real_request(&db, &facts, "tiamat-aura-omega-impossible", "fire", class, Plan::Auto, 0) };
        // Without other weapons the grid's ATK has to come from the first skill.
        let r = run(&rules, &store, &request).unwrap_or_else(|e| panic!("{races} {:?}", e.reason));
        let primal = |id: &str| db.query_row("SELECT lower(race)='primal' FROM characters WHERE id=?1", [id], |r| r.get::<_, bool>(0)).unwrap();
        let expected: Vec<_> = r.build.selections.characters[..3].iter().enumerate().filter(|(_, c)| primal(&c.id)).map(|(n, _)| Some(n)).collect();
        seen.insert(expected.len());
        let effects: Vec<_> = r.build.evaluation.as_ref().unwrap().effects.iter()
            .filter(|e| matches!(&e.source, Source { kind: SourceKind::Weapon, ability: Some(name), .. } if name == "Hellfire's Essence")).collect();
        assert_eq!(effects.len(), 10);
        for e in effects {
            assert_eq!(e.domain, Some(Domain::RaceAtk));
            assert_eq!((e.recipients.members[0].kind, e.recipients.members[1..].iter().map(|m| m.position).collect::<Vec<_>>()), (SourceKind::Class, expected.clone()));
        }
        assert_eq!(r.build.details.iter().filter(|d| d.label == "Medusiana Floatie · primal normal atk").count(), 1);
    }
    assert!(seen.contains(&0) && seen.len() > 1, "{seen:?}");
}

#[test]
fn the_grid_and_the_summons_take_the_copies_that_need_least() {
    let (mut store, rules) = setup(1);
    for i in 1..=6 { own(&mut store, Kind::Character, &format!("c{i}"), json!({})); }
    let far = own(&mut store, Kind::Summon, "s7", json!({"uncap": 1})).uid;
    let near = own(&mut store, Kind::Summon, "s7", json!({"uncap": 3})).uid;
    for i in 1..=6 { own(&mut store, Kind::Summon, &format!("s{i}"), json!({})); }
    let poor: Vec<_> = (0..2).map(|_| own(&mut store, Kind::Weapon, "w1", json!({"uncap": 3, "level": 1, "skill_level": 1})).uid).collect();
    for _ in 0..10 { own(&mut store, Kind::Weapon, "w1", json!({"uncap": 3, "level": 100, "skill_level": 10})); }
    let r = run(&rules, &store, &ask(1)).unwrap();
    check(&r, &store.snapshot().unwrap());
    for uid in &poor { assert_eq!(outcome(&r.assets, Kind::Weapon, *uid), Outcome::NotChosen); }
    assert_eq!(outcome(&r.assets, Kind::Summon, far), Outcome::SpareSummon);
    assert!(matches!(outcome(&r.assets, Kind::Summon, near), Outcome::Selected { .. }));
    // A lock wins over readiness. The other poor copy still stays out, and the values are the same.
    let locked = Request { required_weapons: vec![poor[1] as u32], ..ask(1) };
    let l = run(&rules, &store, &locked).unwrap();
    check(&l, &store.snapshot().unwrap());
    assert!(matches!(outcome(&l.assets, Kind::Weapon, poor[1]), Outcome::Selected { .. }));
    assert_eq!(outcome(&l.assets, Kind::Weapon, poor[0]), Outcome::NotChosen);
    assert_eq!(l.build.priority, r.build.priority);
}

/// Real water Inventories for Atum: characters with their changes, and weapons in order.
fn water(db: &Connection, characters: &[(&str, Value)], weapons: &[&str]) -> Store {
    let mut store = Store::temporary(Items::load(db).unwrap()).unwrap();
    for (id, changes) in characters { own(&mut store, Kind::Character, id, changes.clone()); }
    for id in weapons { own(&mut store, Kind::Weapon, id, json!({})); }
    let mut query = db.prepare("SELECT id FROM summons WHERE rarity='SSR' AND element='water' AND max_uncap<6 ORDER BY atk_max DESC LIMIT 8").unwrap();
    for id in query.query_map([], |r| r.get::<_, String>(0)).unwrap() { own(&mut store, Kind::Summon, &id.unwrap(), json!({})); }
    store
}
fn atum(rules: &Rules, db: &Connection, class: &str, skills: &[&str]) -> Request {
    let facts = rules.scoped_facts("atum-impossible", [class].into_iter(), &BTreeMap::new());
    let c = &facts.classes[class];
    Request {
        raid: "atum-impossible".into(), plan: Plan::Auto, progression: Progression::Current,
        jobs: vec![Job { id: class.into(), skills: skills.iter().map(|s| s.to_string()).collect() }],
        unlocked: c.own.iter().chain(skills.iter().map(|s| &c.options[*s])).map(|s| s.source.clone()).collect(),
        sub_aura_slots: true, required_weapons: vec![], weapon_skills: BTreeMap::new(),
        support: Some(Support { id: db.query_row("SELECT id FROM summons WHERE name='Europa' AND rarity='SSR' AND element='water'", [], |r| r.get(0)).unwrap(), uncap: 4 }),
    }
}
/// The same Inventory with every hand and free slot compared. Needs seven locks.
fn exact(rules: &Rules, store: &Store, request: &Request) -> bool {
    let element = rules.encounter(&request.raid).unwrap();
    let assets = rules.resolve(rules.catalog.resolve(&store.snapshot().unwrap())).unwrap();
    let mut pool = collect(rules, &assets, element, request);
    let Ok(mut p) = packages(rules, request).and_then(|jobs| prepare(rules, &mut pool, element, request, jobs)) else { panic!() };
    p.inventory.jobs = p.jobs.clone();
    // Every owned main summon, not only the ones the search tells apart.
    p.inventory.mains = p.catalog.summons.keys().cloned().collect();
    // Sub summons matter to a route only by what they boost: once in any order, once the strongest first.
    [false, true].into_iter().any(|strongest| {
        let boost = |id: &String| p.catalog.sub_boosts(std::iter::once(id.as_str())).map(|v| (v * 100.) as i64);
        p.catalog.subs = p.inventory.mains.iter().map(|main| {
            let mut subs: Vec<_> = p.catalog.summons.keys().filter(|id| *id != main).cloned().collect();
            if strongest {
                for group in [1, 0] {
                    let best = (0..subs.len()).max_by_key(|&i| boost(&subs[i])[group]).unwrap();
                    subs[..=best].rotate_right(1);
                }
            }
            subs.truncate(4);
            (main.clone(), [subs, vec![]])
        }).collect();
        match p.catalog.build_for(&p.inventory, &request.raid, request.plan != Plan::Normal, Search::Exhaustive, request.plan) {
            Ok(_) => true,
            Err(why) => { assert!(!why.contains("limit"), "{why}"); false }
        }
    })
}

/// Plain water weapons with ATK, none for a charge attack or double attack.
const PLAIN: [&str; 9] = ["1040912300", "1040518600", "1040916600", "1040415600", "1040814200", "1040905700", "1040423400", "1040319800", "1040311000"];

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn alba_learning_an_ability_never_costs_the_team() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    // Olivier, Rosetta, Andira, Charlotta. Jeanne, Yatima, Joel, Rosetta. Vikala, Izmir, Olivier, Andira.
    for others in [["3040657000", "3040301000", "3040330000", "3040010000"], ["3040420000", "3040566000", "3040614000", "3040301000"],
                   ["3040488000", "3040100000", "3040657000", "3040330000"]] {
        for level in [44, 45] {
            let mut party: Vec<_> = others.iter().map(|id| (*id, json!({}))).collect();
            party.push(("3040679000", json!({"level": level})));
            let hands = ["1040023200", "1040016000"];
            let store = water(&db, &party, &[&PLAIN[..], &hands].concat());
            let mut request = atum(&rules, &db, "100301_sw", &["Armor Break II", "Rage IV", "Dispel"]);
            let other = atum(&rules, &db, "150301_sw", &["Unpredictable", "Bleak Disorder", "Dispel"]);
            request.jobs.extend(other.jobs);
            request.unlocked.extend(other.unlocked);
            let r = run(&rules, &store, &request).unwrap_or_else(|e| panic!("{others:?} {level} {:?}", e.reason));
            check(&r, &store.snapshot().unwrap());
        }
    }
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn gottfried_and_frostbite_enable_the_team_in_flexible_and_locked_grids() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    // Lancelot charges alone, so a charge attack weapon has to be in the grid.
    let party = ["3040374000", "3040686000", "3040526000", "3040406000", "3040119000"].map(|id| (id, json!({})));
    // Three stronger hands for a Sentinel: Blue Lightning, Arvess Demiclone, Mystique.
    let hands = ["1040023200", "1040215900", "1040217800"];
    for key in ["1040016000", "1040012500"] {
        for locks in [0u32, 8, 9] {
            let request = Request { required_weapons: (1..=locks).collect(), ..atum(&rules, &db, "110101_sw", &[]) };
            let store = water(&db, &party, &[&PLAIN[..], &hands, &[key]].concat());
            let r = run(&rules, &store, &request).unwrap_or_else(|e| panic!("{key} {locks} {:?}", e.reason));
            check(&r, &store.snapshot().unwrap());
            assert!(ids(&r.build.selections.weapons).contains(&key));
            // Without it nothing is left to find, and that is a fact about the Inventory.
            let store = water(&db, &party, &[&PLAIN[..], &hands].concat());
            assert!(matches!(refused(&rules, &store, &request), Reason::NoTeam(_)), "{key} {locks}");
        }
    }
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn refusals_agree_with_an_exact_search() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    let ids: Vec<String> = db.prepare("SELECT id FROM characters WHERE rarity='SSR' AND element='water' ORDER BY id").unwrap()
        .query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    let hands = ["1040023200", "1040215900", "1040121900", "1040115100", "1040217800", "1040018700", "1040012500", "1040122100"];
    let mut seed = 7usize;
    let mut next = |n: usize| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff; (seed >> 8) % n };
    let (mut found, mut none, mut open) = (0, 0, 0);
    for round in 0..60 {
        let mut party: BTreeSet<&str> = BTreeSet::new();
        while party.len() < 6 { party.insert(&ids[next(ids.len())]); }
        let party: Vec<_> = party.into_iter().map(|id| (id, json!({}))).collect();
        let hands: Vec<_> = hands.iter().copied().filter(|_| next(3) > 0).collect();
        if hands.len() < 2 { continue; }
        let store = water(&db, &party, &[&PLAIN[..], &hands].concat());
        let class = ["110101_sw", "150301_sw", "100301_sw"][round % 3];
        for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
            for locks in [8, 9] {
                let request = Request { plan, required_weapons: (1..=locks).collect(), ..atum(&rules, &db, class, &[]) };
                let answer = run(&rules, &store, &request).map(|_| ()).map_err(|e| e.reason);
                if matches!(answer, Err(Reason::TooFew { .. })) { continue; }
                let truth = exact(&rules, &store, &request);
                match answer {
                    Ok(()) => { assert!(truth); found += 1 }
                    Err(Reason::NoTeam(why)) => { assert!(!truth, "{party:?} {hands:?} {locks} {why:?}"); none += 1 }
                    Err(Reason::SearchLimited(_)) => open += 1,
                    Err(other) => panic!("{other:?}"),
                }
            }
        }
    }
    println!("exact search agrees with {found} teams and {none} refusals, {open} left open");
    assert!(found > 20 && none > 20);
}

/// Any element: five or more characters, weapons in order, and the eight summons with the most ATK.
pub(in crate::composition) fn real(db: &Connection, element: &str, characters: &[&str], weapons: &[&str]) -> Store {
    let mut store = Store::temporary(Items::load(db).unwrap()).unwrap();
    for id in characters { own(&mut store, Kind::Character, id, json!({})); }
    for id in weapons { own(&mut store, Kind::Weapon, id, json!({})); }
    let mut query = db.prepare("SELECT id FROM summons WHERE rarity='SSR' AND element=?1 AND max_uncap<6 ORDER BY atk_max DESC,id LIMIT 8").unwrap();
    for id in query.query_map([element], |r| r.get::<_, String>(0)).unwrap() { own(&mut store, Kind::Summon, &id.unwrap(), json!({})); }
    store
}
pub(in crate::composition) fn real_request(db: &Connection, facts: &Facts, raid: &str, element: &str, class: &str, plan: Plan, locks: u32) -> Request {
    let friend = match element { "fire" => "Shiva", "water" => "Europa", "earth" => "Godsworn Alexiel", "wind" => "Grimnir", "light" => "Metatron", _ => "Sariel" };
    let id = db.query_row("SELECT id FROM summons WHERE name=?1 AND rarity='SSR' AND element=?2", [friend, element], |r| r.get(0)).unwrap();
    Request {
        raid: raid.into(), plan, progression: Progression::Current,
        jobs: vec![Job { id: class.into(), skills: vec![] }],
        unlocked: facts.classes[class].own.iter().map(|s| s.source.clone()).collect(),
        sub_aura_slots: true, support: Some(Support { id, uncap: 4 }), required_weapons: (1..=locks).collect(), weapon_skills: BTreeMap::new(),
    }
}
pub(in crate::composition) fn real_facts(db: &Connection) -> Facts {
    let json: String = db.query_row("SELECT value FROM meta WHERE key='composition'", [], |r| r.get(0)).unwrap();
    Catalog::read_facts(db, &json).unwrap()
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn more_main_hands_never_hide_shade_and_suffering() {
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    // Cagliostro, Mahira and Lennah, with Siegfried and Threo to spare. Nine Babylon Staves.
    let party = ["3040009000", "3040107000", "3040340000", "3040025000", "3040032000"];
    let request = real_request(&db, &facts, "leviathan-mare-omega-impossible", "earth", "130301_wa", Plan::Normal, 9);
    let answer = |hands: &[&str]| {
        let store = real(&db, "earth", &party, &[&["1040401900"; 9][..], hands].concat());
        let answer = run(&rules, &store, &request);
        if let Ok(r) = &answer { check(r, &store.snapshot().unwrap()); }
        answer
    };
    let shade = "1040425000";
    // Yggdrasil Dagger Omega, Arsene, Jackknife.
    let others = ["1040101400", "1040106300", "1040116000"];
    let alone = answer(&[shade]).unwrap();
    assert!(alone.build.reasons.iter().any(|l| l.contains("+10.0 DA") || l.contains("add 10.0 DA")));
    for hands in [[&[shade][..], &others].concat(), [&others[..], &[shade]].concat()] {
        let r = answer(&hands).unwrap();
        assert_eq!(r.build.selections.weapons[0].id, shade);
        assert_eq!((&r.build.selections.characters, &r.build.priority), (&alone.build.selections.characters, &alone.build.priority));
        assert!(!r.pruned.equipment);
    }
    // With open slots, stronger spare weapons crowd it out of the compared grids too.
    let spare: Vec<String> = db.prepare("SELECT id FROM weapons WHERE rarity='SSR' AND element='earth' AND max_uncap<6 AND atk_max>2617
        AND weapon_type NOT IN ('staff','boost') AND COALESCE(series,'')<>'celestial' ORDER BY atk_max DESC,id").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    // Only weapons without double attack of their own, so that everything depends on this one. The pack
    // doesn't list that of a Celestial.
    let plain: Vec<&str> = spare.iter().map(String::as_str).filter(|id| {
        let n: i64 = db.query_row("SELECT count(*) FROM effects WHERE source_kind='weapon_skill' AND source_id LIKE ?1||':%'
            AND stat IN ('double_attack_rate','da_per_type')", [id], |r| r.get(0)).unwrap();
        n == 0
    }).collect();
    for locks in [8u32, 0] {
        let open = Request { required_weapons: (1..=locks).collect(), ..request.clone() };
        let store = real(&db, "earth", &party, &[&["1040401900"; 9][..], &others, &plain, &[shade]].concat());
        let r = run(&rules, &store, &open).unwrap_or_else(|e| panic!("{locks} {:?}", e.reason));
        check(&r, &store.snapshot().unwrap());
        assert!(ids(&r.build.selections.weapons).contains(&shade) && r.pruned.equipment);
        let store = real(&db, "earth", &party, &[&["1040401900"; 9][..], &others, &plain].concat());
        assert!(matches!(run(&rules, &store, &open).unwrap_err().reason, Reason::NoTeam(_)));
    }
    // Without it, nothing owned gives this party a normal attack route.
    assert!(matches!(answer(&others).unwrap_err().reason, Reason::NoTeam(_)));
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn every_encounter_and_strategy_agrees_with_an_exact_search() {
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    let mut seed = 3usize;
    let mut next = |n: usize| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff; (seed >> 8) % n };
    let raids = ELEMENTS.iter().map(|e| (e.0, e.2)).chain([("water", "colossus-ira-omega-impossible")]);
    let (mut found, mut none, mut open, mut worse) = (BTreeMap::new(), 0, 0, 0);
    for (element, raid) in raids {
        // Every supported weapon of the element, from the resolver.
        let all: Vec<String> = db.prepare("SELECT id FROM weapons WHERE rarity='SSR' AND element=?1 ORDER BY id").unwrap()
            .query_map([element], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        let store = real(&db, element, &[], &all.iter().map(String::as_str).collect::<Vec<_>>());
        let assets = rules.resolve(rules.catalog.resolve(&store.snapshot().unwrap())).unwrap();
        let weapons = collect(&rules, &assets, rules.encounter(raid).unwrap(), &Request { progression: Progression::Current, ..ask(0) }).weapons;
        let weapons: Vec<&GridWeapon> = weapons.values().map(|(_, w)| w).collect();
        let plain: Vec<_> = weapons.iter().filter(|w| w.bonuses.iter().all(|b| b.stat == "atk" || b.stat == "hp")
            && w.bonuses.iter().any(|b| b.stat == "atk")).collect();
        let has = |a: &Actor, f: fn(&Skill) -> bool| a.skills.iter().any(f);
        let of = |f: &dyn Fn(&Actor) -> bool| -> Vec<&str> {
            facts.actors.iter().filter(|(_, a)| serde_json::to_value(a.element).unwrap() == element && f(a)).map(|(id, _)| id.as_str()).collect()
        };
        // Parties that often depend on the grid: one source, one protector, others.
        let echo = of(&|a| has(a, |s| s.echo) && !has(a, |s| s.triple || s.multi));
        let charge = of(&|a| has(a, |s| s.instant || s.ca_self) && !has(a, |s| s.ca_up));
        let safe = of(&|a| has(a, |s| s.protect || s.heal));
        // Luminiera needs a removal skill.
        let dispel = if element == "dark" { of(&|a| has(a, |s| s.dispel)) } else { vec![] };
        let any = of(&|_| true);
        let classes: Vec<_> = facts.classes.iter().filter(|(_, c)| !c.own.is_empty()).collect();
        let mut tried = 0;
        while tried < 9 {
            let mut party = BTreeSet::new();
            for list in [&echo, &charge, &safe, &dispel] { if !list.is_empty() { party.insert(list[next(list.len())]); } }
            while party.len() < 6 { party.insert(any[next(any.len())]); }
            let party: Vec<_> = party.into_iter().collect();
            let (class, c) = classes[next(classes.len())];
            let hands: Vec<_> = weapons.iter().filter(|w| c.weapons.contains(&w.weapon_type)).collect();
            if hands.len() < 6 { continue; }
            tried += 1;
            let lock = plain[next(plain.len())].id.as_str();
            let hands: Vec<_> = (0..6).map(|_| hands[next(hands.len())].id.as_str()).collect();
            let many = real(&db, element, &party, &[&[lock; 9][..], &hands].concat());
            let one = real(&db, element, &party, &[&[lock; 9][..], &hands[..1]].concat());
            for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
                for locks in [8, 9] {
                    let request = real_request(&db, &facts, raid, element, class, plan, locks);
                    let answer = run(&rules, &many, &request);
                    if matches!(&answer, Err(e) if matches!(e.reason, Reason::TooFew { .. })) { continue; }
                    let truth = exact(&rules, &many, &request);
                    let place = format!("{raid} {class} {plan:?} {locks} {lock} {hands:?} {party:?}");
                    match &answer {
                        Ok(r) => {
                            check(r, &many.snapshot().unwrap());
                            assert!(truth);
                            *found.entry((element, r.build.strategy.clone())).or_insert(0) += 1;
                        }
                        Err(e) if matches!(e.reason, Reason::NoTeam(_)) => { assert!(!truth, "{place}"); none += 1 }
                        Err(e) if matches!(e.reason, Reason::SearchLimited(_)) => { open += 1; println!("open, exact {truth}: {place}") }
                        Err(e) => panic!("{:?}", e.reason),
                    }
                    // What one hand makes possible, more hands don't take away.
                    if let Ok(before) = run(&rules, &one, &request) {
                        assert!(answer.is_ok(), "{place}");
                        let after = answer.unwrap();
                        if after.build.priority < before.build.priority {
                            worse += 1;
                            println!("WORSE {place}\n  {:?} {:?} {:?}\n  {:?} {:?} {:?}", before.build.priority, before.build.weapons[0], before.build.front,
                                after.build.priority, after.build.weapons[0], after.build.front);
                        }
                    }
                }
            }
        }
    }
    println!("teams {found:?}, {none} refusals, {open} left open, {worse} teams rank lower than with one hand");
    assert!(found.len() > 10 && none > 50 && worse == 0);
}

#[test]
fn main_summons_are_only_dropped_for_one_that_covers_them() {
    let aura = |stat: &str, group: &str, value: f64, condition: &str| Bonus {
        condition: (!condition.is_empty()).then(|| condition.to_string()), ..crate::composition::bonus(stat, group, value)
    };
    let kept = |list: Vec<(&str, f64, Vec<Bonus>)>| -> Vec<String> {
        let summons: BTreeMap<_, _> = list.into_iter().map(|(id, atk, main)| {
            (id.to_string(), Summon { name: id.into(), stage: 4, atk, main, sub: vec![] })
        }).collect();
        distinct_mains(&summons, Element::Earth).into_iter().cloned().collect()
    };
    let normal = |v| aura("atk", "normal", v, "element:earth");
    let elemental = |v| aura("atk", "elemental", v, "element:earth|light");
    // Every channel stays, however large the number next to it.
    assert_eq!(kept(vec![
        ("a", 2000., vec![elemental(70.)]), ("b", 1000., vec![normal(40.)]),
        ("c", 1000., vec![aura("aura_boost", "omega", 140., "")]), ("d", 1000., vec![aura("aura_boost", "normal", 150., "")]),
        // Weaker boosts stay too, because skills can switch on at a certain boost.
        ("e", 900., vec![aura("aura_boost", "omega", 100., "")]),
    ]), ["a", "b", "c", "d", "e"]);
    // Covered in everything, or equal with a later ID.
    assert_eq!(kept(vec![("a", 2000., vec![normal(50.)]), ("b", 2000., vec![normal(50.)]), ("c", 1900., vec![normal(40.)])]), ["a"]);
    // More ATK, more HP or a condition is a reason to stay.
    assert_eq!(kept(vec![
        ("a", 2000., vec![normal(50.)]), ("b", 2100., vec![normal(40.)]),
        ("c", 1000., vec![normal(40.), aura("hp", "normal", 20., "")]), ("d", 1000., vec![aura("atk", "normal", 40., "element:earth;advantage")]),
    ]), ["a", "b", "c", "d"]);
    // Other elements and auras without a supported boost can't lead.
    assert!(kept(vec![("a", 1., vec![aura("atk", "normal", 50., "element:water")]), ("b", 1., vec![aura("hp", "normal", 50., "")])]).is_empty());
}

#[test]
fn a_stronger_aura_of_another_kind_never_hides_the_one_that_works() {
    for (n, element) in ELEMENTS.iter().enumerate() {
        // No weapon here boosts ATK, so only a Normal ATK aura gives the grid one.
        let hp_only = "UPDATE effects SET stat='hp' WHERE source_kind='weapon_skill';";
        let main = |text: &str, value: u32, of: &str| format!("UPDATE summons SET aura='{value}% boost to {text}.' WHERE id='s1';
            UPDATE effects SET modifier_group='normal', value_json='{{\"value\":{value}}}', condition='element:{of}' WHERE source_id='s1:main';");
        for (sql, applies) in [
            (main(&format!("{} allies'' Normal ATK", element.3), 10, element.0), true),
            (main(&format!("{} allies'' Normal ATK", ELEMENTS[(n + 1) % 6].3), 10, ELEMENTS[(n + 1) % 6].0), false),
            (String::new(), false),
        ] {
            let skills = [("c1", json!({"echo": true, "instant": true, "bar": 20})), ("c2", json!({"protect": true, "instant": true, "triple": true})), ("c3", json!({"heal": true}))];
            for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
                let (mut store, rules) = setup_with(n, &skills, &format!("{hp_only}{sql}"));
                let request = Request { plan, ..locked(n, &mut store) };
                for locks in [9, 0] {
                    let mut request = request.clone();
                    request.required_weapons.truncate(locks);
                    match run(&rules, &store, &request) {
                        Ok(r) => {
                            check(&r, &store.snapshot().unwrap());
                            assert!(applies && r.build.selections.summons[0].id == "s1", "{element:?} {plan:?} {locks}");
                        }
                        Err(e) => assert!(!applies && matches!(e.reason, Reason::NoTeam(_)), "{element:?} {plan:?} {locks} {:?}", e.reason),
                    }
                }
            }
        }
    }
}

#[test]
fn characters_without_a_relevant_skill_can_take_a_free_place() {
    let two = [("c1", json!({"instant": true, "bar": 20, "protect": true})), ("c2", json!({"instant": true}))];
    for n in 0..6 {
        let (mut store, rules) = setup_with(n, &two, "");
        let request = Request { plan: Plan::Charge, ..locked(n, &mut store) };
        let r = run(&rules, &store, &request).unwrap();
        check(&r, &store.snapshot().unwrap());
        let front = ids(&r.build.selections.characters[..3]);
        assert!(front.contains(&"c1") && front.contains(&"c2"));
        // One of the two isn't enough, and nobody else changes that.
        let (mut store, rules) = setup_with(n, &two[..1], "");
        let request = Request { plan: Plan::Charge, ..locked(n, &mut store) };
        assert!(matches!(refused(&rules, &store, &request), Reason::NoTeam(_)));
    }
}

/// Items in the given order. The friend, and the class with only its own skills.
fn stock(db: &Connection, characters: &[&str], weapons: &[&str], summons: &[&str]) -> Store {
    let mut store = Store::temporary(Items::load(db).unwrap()).unwrap();
    for (kind, list) in [(Kind::Character, characters), (Kind::Weapon, weapons), (Kind::Summon, summons)] {
        for id in list { own(&mut store, kind, id, json!({})); }
    }
    store
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn baal_and_vohu_manah_never_hide_marduk() {
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    // Mahira, Lennah, Cagliostro, Eustace, Yggdrasil. Ten Yggdrasil Dagger Omega.
    let party = ["3040107000", "3040340000", "3040009000", "3040099000", "3040125000"];
    // Marduk, Avaritia, Custos Citrullus, Forest Ranger, Allosaurus.
    let summons = ["2040043000", "2040072000", "2040168000", "2040219000", "2040035000"];
    let (baal, vohu_manah) = ("2040013000", "2040014000");
    for locks in [9, 0] {
        let mut request = real_request(&db, &facts, "leviathan-mare-omega-impossible", "earth", "130301_wa", Plan::Normal, locks);
        request.support = Some(Support { id: baal.into(), uncap: 4 });
        let answer = |list: &[&str]| {
            let store = stock(&db, &party, &["1040101400"; 10], list);
            let r = run(&rules, &store, &request).unwrap_or_else(|e| panic!("{locks} {list:?} {:?}", e.reason));
            check(&r, &store.snapshot().unwrap());
            assert_eq!(serde_json::to_string(&run(&rules, &store, &request).unwrap()).unwrap(), serde_json::to_string(&r).unwrap());
            r
        };
        let before = answer(&summons);
        assert_eq!(before.build.selections.summons[0].id, "2040043000");
        for extra in [&[baal][..], &[vohu_manah], &[baal, vohu_manah]] {
            for list in [[&summons[..], extra].concat(), [extra, &summons[..]].concat()] {
                let after = answer(&list);
                assert_eq!(after.build.selections.summons[0].id, "2040043000");
                assert_eq!(ids(&after.build.selections.characters[..3]), ids(&before.build.selections.characters[..3]));
                assert!(after.build.priority >= before.build.priority);
            }
        }
        // Without a Normal ATK aura the grid has no boost, and that is certain.
        let none: Vec<String> = db.prepare("SELECT id FROM summons s WHERE rarity='SSR' AND element='earth' AND max_uncap<5 AND NOT EXISTS
            (SELECT 1 FROM effects WHERE source_id=s.id||':main' AND modifier_group='normal' AND stat='atk') ORDER BY atk_max DESC,id").unwrap()
            .query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        assert!(none.iter().any(|id| id == baal));
        let store = stock(&db, &party, &["1040101400"; 10], &none.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(matches!(refused(&rules, &store, &request), Reason::NoTeam(_)));
    }
}

/// Different ones, in a fixed order.
fn some<'a>(from: &[&'a str], n: usize, next: &mut dyn FnMut(usize) -> usize) -> Vec<&'a str> {
    let mut list = BTreeSet::new();
    while list.len() < n { list.insert(from[next(from.len())]); }
    list.into_iter().collect()
}

/// Small Inventories that often lack something, before and after adding items of every kind.
fn expand(element: &str, raid: &str) {
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    let mut seed = raid.bytes().map(usize::from).sum::<usize>();
    let mut next = |n: usize| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff; (seed >> 8) % n };
    let list = |sql: &str| -> Vec<String> {
        db.prepare(sql).unwrap().query_map([element], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    };
    let all = list("SELECT id FROM weapons WHERE rarity='SSR' AND element=?1 ORDER BY id");
    let summons = list("SELECT id FROM summons WHERE rarity='SSR' AND element=?1 AND max_uncap<6 ORDER BY id");
    let store = stock(&db, &[], &all.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    let assets = rules.resolve(rules.catalog.resolve(&store.snapshot().unwrap())).unwrap();
    let weapons = collect(&rules, &assets, rules.encounter(raid).unwrap(), &Request { progression: Progression::Current, ..ask(0) }).weapons;
    let weapons: Vec<&GridWeapon> = weapons.values().map(|(_, w)| w).collect();
    let atk = |w: &GridWeapon| w.bonuses.iter().any(|b| matches!(b.stat.as_str(), "atk" | "atk_per_type" | "stamina" | "enmity"));
    // Nine copies of one weapon are required, so none that a party takes once.
    let many = |w: &&&GridWeapon| equip_limits(w).is_empty();
    let kinds = [weapons.iter().filter(many).filter(|w| !atk(w)).collect::<Vec<_>>(), weapons.iter().filter(many).filter(|w| atk(w)).collect()];
    let people: Vec<(&str, bool)> = facts.actors.iter().filter(|(_, a)| serde_json::to_value(a.element).unwrap() == element)
        .map(|(id, a)| (id.as_str(), a.skills.is_empty())).collect();
    let classes: Vec<_> = facts.classes.iter().filter(|(_, c)| !c.own.is_empty()).collect();
    let (mut teams, mut gained, mut none, mut open, mut lower, mut tried) = (0, 0, 0, 0, 0, 0);
    while tried < 24 {
        let (class, c) = classes[next(classes.len())];
        // Two grids in three have no ATK skill of their own.
        let kind = &kinds[usize::from(tried % 3 == 2)];
        let hands: Vec<_> = kind.iter().filter(|w| c.weapons.contains(&w.weapon_type)).collect();
        if hands.is_empty() || kind.is_empty() { tried += 1; continue; }
        tried += 1;
        let mut grid = vec![kind[next(kind.len())].id.as_str(); 9];
        for _ in 0..2 { grid.push(hands[next(hands.len())].id.as_str()); }
        let skilled: Vec<_> = people.iter().filter(|p| !p.1).map(|p| p.0).collect();
        let without: Vec<_> = people.iter().filter(|p| p.1).map(|p| p.0).collect();
        // Luminiera needs a removal skill.
        let dispel: Vec<_> = if element == "dark" {
            people.iter().map(|p| p.0).filter(|id| facts.actors[*id].skills.iter().any(|s| s.dispel)).collect()
        } else { vec![] };
        let mut party = if tried % 2 == 0 { some(&skilled, 6, &mut next) } else { [some(&skilled, 3, &mut next), some(&without, 3, &mut next)].concat() };
        let mut owned = some(&summons.iter().map(String::as_str).collect::<Vec<_>>(), 9, &mut next);
        if !dispel.is_empty() {
            let one = dispel[next(dispel.len())];
            if !party.contains(&one) { party[0] = one; }
        }
        let others: Vec<_> = skilled.iter().copied().filter(|id| !party.contains(id)).collect();
        let (extra_people, extra_summons) = (some(&others, 2, &mut next), owned.split_off(5));
        let extra_weapons: Vec<_> = (0..3).map(|_| weapons[next(weapons.len())].id.as_str()).collect();
        let small = stock(&db, &party, &grid, &owned);
        let more = [
            stock(&db, &party, &grid, &[&owned[..], &extra_summons].concat()),
            stock(&db, &[&party[..], &extra_people].concat(), &grid, &owned),
            stock(&db, &party, &[&grid[..], &extra_weapons].concat(), &owned),
            stock(&db, &[&party[..], &extra_people].concat(), &[&grid[..], &extra_weapons].concat(), &[&extra_summons[..], &owned].concat()),
        ];
        for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
            for locks in [9, 8] {
                let request = real_request(&db, &facts, raid, element, class, plan, locks);
                let mut answer = |store: &Store| {
                    let answer = run(&rules, store, &request);
                    let place = || format!("{raid} {class} {plan:?} {locks} {:?}", store.snapshot().unwrap().copies.iter().map(|c| c.item_id.clone()).collect::<Vec<_>>());
                    match &answer {
                        Ok(r) => { check(r, &store.snapshot().unwrap()); teams += 1; }
                        Err(e) => match &e.reason {
                            Reason::NoTeam(_) => { assert!(!exact(&rules, store, &request), "{}", place()); none += 1 }
                            Reason::SearchLimited(_) => { open += 1; println!("open, exact {}: {}", exact(&rules, store, &request), place()) }
                            Reason::TooFew { .. } | Reason::NoMainSummon => {}
                            other => panic!("{other:?}"),
                        },
                    }
                    (answer.map(|r| r.build.priority).map_err(|e| e.reason), place())
                };
                let before = answer(&small).0;
                for store in &more {
                    let (after, place) = answer(store);
                    match (&before, after) {
                        (Ok(b), Ok(a)) => if a < *b { lower += 1; println!("LOWER {b:?} {a:?} {place}") },
                        (Ok(_), Err(e)) => panic!("lost {e:?} {place}"),
                        (Err(_), Ok(_)) => gained += 1,
                        _ => {}
                    }
                }
            }
        }
    }
    println!("{raid}: {teams} teams, {gained} gained by adding, {none} refusals, {open} left open, {lower} lower");
    assert!(teams > 20 && none > 20);
}
macro_rules! expansions { ($($name:ident $element:literal $raid:literal,)*) => { $(
    #[test]
    #[ignore = "needs the development game pack in SIERO_PACK"]
    fn $name() { expand($element, $raid) }
)* } }
expansions! {
    adding_items_never_costs_a_fire_team "fire" "tiamat-aura-omega-impossible",
    adding_items_never_costs_a_water_team "water" "atum-impossible",
    adding_items_never_costs_a_colossus_team "water" "colossus-ira-omega-impossible",
    adding_items_never_costs_an_earth_team "earth" "leviathan-mare-omega-impossible",
    adding_items_never_costs_a_wind_team "wind" "yggdrasil-arbos-omega-impossible",
    adding_items_never_costs_a_light_team "light" "celeste-ater-omega-impossible",
    adding_items_never_costs_a_dark_team "dark" "luminiera-credo-omega-impossible",
}

/// The fixture with Benedia, an Atma and an Ultima Sword under their real IDs.
pub(in crate::composition) fn armory() -> (Store, Rules) {
    let fire = ELEMENTS.iter().position(|e| e.0 == "fire").unwrap();
    let db = game(fire);
    db.execute_batch("
        INSERT INTO weapons(id,name,series,rarity,element,weapon_type,max_uncap,atk_max) VALUES
            ('1040502500','Benedia','grand','SSR','fire','gun',4,3600),
            ('1040011300','Atma Sword','ultima','SSR','fire','sabre',3,2594),
            ('1040011900','Ultima Sword','ultima','SSR','fire','sabre',5,3807);
        INSERT INTO weapon_skills(weapon_id,slot,name,icon) VALUES ('1040502500',1,'Might III','i'),('1040011300',1,'Rubell','i'),('1040011900',1,'Rubell','i');
        INSERT INTO weapon_skill_options(weapon_id,ix,key,name) VALUES
            ('1040011300',1,'a1','Gladius Dominion'),('1040011900',1,'a1','Gladius Dominion');").unwrap();
    (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap())
}
fn fire() -> Request { ask(ELEMENTS.iter().position(|e| e.0 == "fire").unwrap()) }
fn stated(list: &[(u32, &[(u32, &str)])]) -> BTreeMap<u32, Skills> {
    list.iter().map(|(uid, skills)| (*uid, skills.iter().map(|(slot, key)| (*slot, key.to_string())).collect())).collect()
}

#[test]
fn grand_copies_keep_their_own_skill_levels() {
    let (mut store, rules) = armory();
    enough(&mut store);
    let low = own(&mut store, Kind::Weapon, "1040502500", json!({"skill_level": 10})).uid as u32;
    let high = own(&mut store, Kind::Weapon, "1040502500", json!({})).uid as u32;
    let between = own(&mut store, Kind::Weapon, "1040502500", json!({"skill_level": 12})).uid;
    let three_stars = own(&mut store, Kind::Weapon, "1040502500", json!({"uncap": 3, "level": 100, "skill_level": 10})).uid;
    let request = Request { progression: Progression::Current, required_weapons: vec![low, high], ..fire() };
    let r = run(&rules, &store, &request).unwrap();
    let evaluation = r.build.evaluation.as_ref().unwrap();
    let mut seen = Vec::new();
    for (n, w) in r.build.selections.weapons.iter().enumerate().filter(|(_, w)| w.id == "1040502500") {
        for e in evaluation.effects.iter().filter(|e| e.source.kind == SourceKind::Weapon && e.source.position == Some(n)) {
            seen.push((w.copy_uid.unwrap(), e.source.ability.clone().unwrap(), e.key.clone(), e.stated.unwrap().value));
        }
    }
    seen.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let expected = |uid, atk, da, crit| [
        (uid, "Hellfire's Restraint", "critical_rate:normal", crit), (uid, "Hellfire's Restraint", "double_attack_rate:normal", da),
        (uid, "Inferno's Might III", "atk:normal", atk),
    ].map(|(u, a, k, v)| (u, a.to_string(), k.to_string(), v));
    assert_eq!(seen, [expected(low, 17., 3.5, 5.), expected(high, 22., 5., 6.5)].concat());
    // No point between two documented ones, and no value for 3 stars.
    for uid in [between, three_stars] { assert_eq!(outcome(&r.assets, Kind::Weapon, uid), Outcome::NoCurrentProfile); }
}

#[test]
fn a_sword_counts_only_with_the_skills_the_player_states() {
    let (mut store, rules) = armory();
    enough(&mut store);
    let atma = own(&mut store, Kind::Weapon, "1040011300", json!({})).uid as u32;
    let ultima = own(&mut store, Kind::Weapon, "1040011900", json!({})).uid as u32;
    let r = run(&rules, &store, &fire()).unwrap();
    // Without a statement supported skills stand in for them, and the answer says so. Only one of the two fits.
    let of = |r: &Recommendation, uid: u32| outcome(&r.assets, Kind::Weapon, uid.into());
    assert_eq!((of(&r, atma), matches!(of(&r, ultima), Outcome::Selected { standing: Standing::Assumed, .. })), (Outcome::NotChosen, true));
    let assumed = &r.weapon_skills[&ultima];
    let seen: Vec<_> = assumed.iter().map(|s| (s.slot, s.name.as_deref(), s.basis)).collect();
    assert_eq!(seen, [(1, Some("Gladius Dominion"), SkillBasis::Assumed), (2, None, SkillBasis::LeftOut), (3, Some("Fulgor Impetus"), SkillBasis::Assumed)]);
    // The player has exactly these: the same team, now confirmed.
    let same: Vec<_> = assumed.iter().map(|s| (s.slot, s.key.as_deref().unwrap_or("none"))).collect();
    let confirmed = run(&rules, &store, &Request { weapon_skills: stated(&[(ultima, &same)]), ..fire() }).unwrap();
    assert_eq!((&confirmed.build.priority, &confirmed.build.selections), (&r.build.priority, &r.build.selections));
    assert!(confirmed.weapon_skills[&ultima].iter().all(|s| s.basis == SkillBasis::Confirmed));
    // A part of the statement stays, and a disputed skill is left out by name.
    let part = run(&rules, &store, &Request { required_weapons: vec![ultima], weapon_skills: stated(&[(ultima, &[(1, "a3"), (2, "a3")])]), ..fire() }).unwrap();
    let seen: Vec<_> = part.weapon_skills[&ultima].iter().map(|s| (s.slot, s.key.as_deref(), s.basis)).collect();
    assert_eq!(seen, [(1, Some("a3"), SkillBasis::Confirmed), (2, Some("a3"), SkillBasis::LeftOut), (3, Some("a3"), SkillBasis::Assumed)]);
    // A copy that is known to have the skills comes before one that may have them.
    let mut two = store.snapshot().unwrap();
    two.copies.push({ let mut c = two.copies.iter().find(|c| c.uid == i64::from(ultima)).unwrap().clone(); c.uid = 900; c });
    let r2 = recommend(&rules, &two, &Request { weapon_skills: stated(&[(900, &same)]), ..fire() }).unwrap().unwrap();
    assert!(matches!(of(&r2, 900), Outcome::Selected { .. }) && of(&r2, ultima) == Outcome::NotChosen);
    assert!(!r.identity.request.contains("weapon_skills"), "requests without stated skills keep their identity");

    let with = |uid, skills: &[(u32, &str)]| Request { required_weapons: vec![uid], weapon_skills: stated(&[(uid, skills)]), ..fire() };
    let r = run(&rules, &store, &with(ultima, &[(1, "a1"), (2, "a2"), (3, "a4")])).unwrap();
    check(&r, &store.snapshot().unwrap());
    let e = r.build.evaluation.as_ref().unwrap();
    let of = |ability: &str| e.effects.iter().filter(|e| e.source.ability.as_deref() == Some(ability))
        .map(|e| (e.key.as_str(), e.status, e.stated.unwrap().value, e.counted)).collect::<Vec<_>>();
    use evaluation::Status::*;
    // 35% EX ATK and 20% HP at skill level 20, for the main character's sabre class. No character here has the specialty.
    assert_eq!(of("Gladius Dominion"), [("sabre_atk:other", Active, 35., Some(35.)), ("sabre_hp:other", Active, 20., Some(20.))]);
    assert_eq!(of("Scandere Facultas"), [("skill_damage_cap:other", Unsupported, 50., None)]);
    assert_eq!(of("Fulgor Elatio"), [("charge_gain:other", Unsupported, 10., None)]);
    // One of four members gets it: 5% HP on average in the ranking.
    let utopia = run(&rules, &store, &with(ultima, &[(1, "a3"), (2, "a2"), (3, "a4")])).unwrap();
    assert!(r.build.priority[9] > utopia.build.priority[9] && r.build.priority[10] + 250 == utopia.build.priority[10]);

    // Parity's rates reach sabre users only, so the party's totals don't have them.
    let plain = run(&rules, &store, &with(atma, &[(1, "a1")])).unwrap();
    let parity = run(&rules, &store, &with(atma, &[(1, "a2")])).unwrap();
    let rate = |r: &Recommendation| r.build.details.iter().find(|s| s.label.starts_with("Double attack rate")).map(|s| s.value);
    assert_eq!(rate(&plain), rate(&parity));
    assert!(parity.build.evaluation.as_ref().unwrap().effects.iter().any(|e| e.source.ability.as_deref() == Some("Gladius Parity")
        && e.key == "double_attack_rate:other" && e.status == Unsupported && e.stated.unwrap().value == 20. && e.counted.is_none()));

    // Without a Gauph Key the first skill still has its own ATK and HP, and the other two do nothing.
    let own = |weapon: &str, slot: i64| rules.choices(weapon).iter().filter(|c| c.slot == slot && c.key == "none").map(|c| c.name.clone()).collect::<Vec<_>>();
    assert_eq!([own("1040011300", 1), own("1040011300", 2), own("1040011900", 2), own("1040011900", 3)],
        [vec!["Gladius Rubell".to_string()], vec![], vec!["Soulless Passage".into()], vec!["Gate of Omnipotence".into()]]);
    let effects = |r: &Recommendation, name: &str| r.build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.source.ability.as_deref() == Some(name))
        .map(|e| (e.key.clone(), e.status, e.stated.unwrap().value)).collect::<Vec<_>>();
    let bare = run(&rules, &store, &with(ultima, &[(1, "none"), (2, "none"), (3, "none")])).unwrap();
    assert_eq!(effects(&bare, "Gladius Rubell"), [("sabre_atk:other".to_string(), Active, 25.), ("sabre_hp:other".to_string(), Active, 20.)]);
    // Ars adds a critical rate that only works against the weaker element, and nothing ranks it.
    let ars = run(&rules, &store, &with(ultima, &[(1, "a6"), (2, "none"), (3, "none")])).unwrap();
    assert_eq!(effects(&ars, "Gladius Ars")[0], ("critical_rate:other".to_string(), Unsupported, 20.));
    assert_eq!(ars.build.priority, bare.build.priority);
}

#[test]
fn actual_ultima_claw_keys_change_evaluation_with_the_same_skill_level_default() {
    let db = game(ELEMENTS.iter().position(|e| e.0 == "fire").unwrap());
    db.execute_batch("INSERT INTO weapons(id,name,series,rarity,element,weapon_type,max_uncap,atk_max)
        VALUES ('1040608100','Ultima Claw','ultima','SSR','fire','melee',5,3702);
        INSERT INTO weapon_skills(weapon_id,slot,name,icon) VALUES ('1040608100',1,'Rubell','i');
        INSERT INTO weapon_skill_options(weapon_id,ix,key,name) VALUES ('1040608100',1,'a1','Luctor Dominion');
        UPDATE characters SET specialty='Melee';").unwrap();
    let rules = Rules::load(&db).unwrap();
    let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
    enough(&mut store);
    let copy = own(&mut store, Kind::Weapon, "1040608100", json!({"uncap":5}));
    let uid = copy.uid as u32;
    let request = Request { required_weapons: vec![uid], ..fire() };
    let assumed = run(&rules, &store, &request).unwrap_or_else(|r| panic!("{:?}", r.reason));
    let actual = run(&rules, &store, &Request {
        weapon_skills: stated(&[(uid, &[(1, "none"), (2, "none"), (3, "none")])]), ..request
    }).unwrap_or_else(|r| panic!("{:?}", r.reason));
    let effects = |result: &Recommendation| result.build.evaluation.as_ref().unwrap().effects.iter()
        .filter(|e| e.source.kind == SourceKind::Weapon && e.source.id == "1040608100")
        .filter_map(|e| e.counted).collect::<Vec<_>>();
    assert_ne!(effects(&assumed), effects(&actual));
    assert!(assumed.build.priority[9] > actual.build.priority[9]);
    assert!(actual.weapon_skills[&uid].iter().all(|skill| skill.basis == SkillBasis::Confirmed));
    for result in [&assumed, &actual] {
        let row = result.assets.iter().find(|row| row.asset.candidate.kind == Kind::Weapon
            && row.asset.candidate.uid == copy.uid).unwrap();
        let State::Resolved { current: Ok(profile), .. } = &row.asset.state else { panic!("expected an evaluable Claw") };
        assert_eq!(profile.skill_level, Some(Setting { value: 20, basis: Basis::Assumed { unverified: None } }));
    }
    let row = store.snapshot().unwrap().copies.into_iter().find(|c| c.uid == copy.uid && c.kind == Kind::Weapon).unwrap();
    assert_eq!(row.progression.skill_level, None);
}

/// The skills of the other nine types have their own names and users, with the values of the swords.
#[test]
fn an_ultima_of_another_type_counts_for_users_of_that_type() {
    let team = |specialties: [&str; 6]| {
        let db = game(ELEMENTS.iter().position(|e| e.0 == "fire").unwrap());
        db.execute_batch("INSERT INTO weapons(id,name,series,rarity,element,weapon_type,max_uncap,atk_max) VALUES ('1040109700','Ultima Dagger','ultima','SSR','fire','dagger',5,3525);
            INSERT INTO weapon_skills(weapon_id,slot,name,icon) VALUES ('1040109700',1,'Rubell','i');").unwrap();
        for (i, s) in specialties.iter().enumerate() {
            db.execute("UPDATE characters SET specialty=?1 WHERE id=?2", [s.to_string(), format!("c{}", i + 1)]).unwrap();
        }
        let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
        enough(&mut store);
        let uid = own(&mut store, Kind::Weapon, "1040109700", json!({})).uid as u32;
        run(&rules, &store, &Request { required_weapons: vec![uid], weapon_skills: stated(&[(uid, &[(1, "a1"), (2, "a2"), (3, "a4")])]), ..fire() }).unwrap()
    };
    // The class uses sabres, so it gets nothing.
    let nobody = team(["Sabre"; 6]);
    let ex = nobody.build.details.iter().find(|d| d.label == "EX ATK").map_or(0., |d| d.value.unwrap());
    for (specialties, reached) in [(["Sabre"; 6], 0), (["Dagger"; 6], 3), (["Sabre,Dagger"; 6], 3)] {
        let r = team(specialties);
        let factor = 1. + 0.35 / (1. + ex / 100.) * reached as f64 / 4.;
        assert!((r.build.priority[9] as f64 / nobody.build.priority[9] as f64 - factor).abs() < 1e-3);
        assert_eq!(r.build.priority[10] - nobody.build.priority[10], 500 * reached as i64);
        let effects: Vec<_> = r.build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.source.ability.as_deref() == Some("Sica Dominion")).collect();
        assert_eq!(effects.iter().map(|e| (e.key.as_str(), e.conditions[0].subject.as_deref().unwrap(), e.recipients.members.len(), e.counted)).collect::<Vec<_>>(),
            [("dagger_atk:other", "dagger", reached, Some(if reached > 0 { 35. } else { 0. })), ("dagger_hp:other", "dagger", reached, Some(if reached > 0 { 20. } else { 0. }))]);
        let rows: Vec<_> = r.build.details.iter().filter(|d| d.label.contains(" · dagger ")).map(|d| (d.label.rsplit(" · ").next().unwrap(), d.value)).collect();
        assert_eq!(rows, if reached > 0 { vec![("dagger atk", Some(35.)), ("dagger hp", Some(20.))] } else { vec![] });
    }
}

/// The owner's example: an Earth Ultima in grids of other elements. What a weapon does is up to each of its
/// effects, and only the main weapon has to match the team.
#[test]
fn a_weapon_of_another_element_gives_what_reaches_the_team() {
    let team = |ultima: &str, element: &str| {
        let db = game(ELEMENTS.iter().position(|e| e.0 == "fire").unwrap());
        db.execute_batch(&format!("INSERT INTO weapons(id,name,series,rarity,element,weapon_type,max_uncap,atk_max) VALUES
                ('{ultima}','Ultima Sword','ultima','SSR','{element}','sabre',5,3807),
                ('other','Other',NULL,'SSR','earth','sabre',4,3900);
            INSERT INTO weapon_skills(weapon_id,slot,name,icon,description) VALUES ('{ultima}',1,'Rubell','i',''),
                ('other',1,'Might','i','Big boost to earth allies'' ATK');
            INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty) VALUES
                ('weapon_skill','other:1:0','atk','normal','{{\"unit\":\"%\",\"levels\":[1,10,15],\"values\":[3,12,15]}}','documented');")).unwrap();
        let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
        enough(&mut store);
        let uid = own(&mut store, Kind::Weapon, ultima, json!({})).uid;
        let other = own(&mut store, Kind::Weapon, "other", json!({})).uid;
        let request = Request { weapon_skills: stated(&[(uid as u32, &[(1, "a1"), (2, "a2"), (3, "a4")])]), ..fire() };
        (run(&rules, &store, &request).unwrap(), uid, other, rules, store)
    };
    let (same, ..) = team("1040011900", "fire");
    let (r, uid, other, rules, store) = team("1040012100", "earth");
    check(&r, &store.snapshot().unwrap());
    // The search picks it without being asked, never as the main weapon, although it has the most ATK.
    assert!(matches!(outcome(&r.assets, Kind::Weapon, uid), Outcome::Selected { position: 1.., .. }));
    assert_eq!(rules.catalog_element(Kind::Weapon, &r.build.selections.weapons[0].id), Some(Element::Fire));
    // The pack has no element for this skill, but its text does.
    assert_eq!(outcome(&r.assets, Kind::Weapon, other), Outcome::OtherElement);
    // It gives the same as the one of the team's element.
    let ex = |r: &Recommendation| r.build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.source.ability.as_deref() == Some("Gladius Dominion"))
        .map(|e| (e.key.clone(), e.status, e.counted)).collect::<Vec<_>>();
    assert_eq!(ex(&r), ex(&same));
    assert_eq!(ex(&r)[0], ("sabre_atk:other".into(), evaluation::Status::Active, Some(35.)));
    // Weapons of another element alone make no team: nobody would be Fire.
    let mut alone = store;
    for c in alone.snapshot().unwrap().copies { if c.kind == Kind::Weapon && c.item_id != "1040012100" { alone.remove(c.kind, c.uid, c.revision).unwrap(); } }
    let request = Request { weapon_skills: stated(&[(uid as u32, &[(1, "a1"), (2, "a2"), (3, "a4")])]), ..fire() };
    assert_eq!(refused(&rules, &alone, &request), Reason::TooFew { kind: Kind::Weapon, usable: 0, needed: 1 });
}

/// Why these series count in a grid of any element.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn no_skill_text_of_these_series_names_an_element() {
    let db = pack();
    let mut query = db.prepare("SELECT s.description FROM weapon_skills s JOIN weapons w ON w.id=s.weapon_id WHERE w.series IN ('ultima','celestial')
        UNION SELECT o.description FROM weapon_skill_options o JOIN weapons w ON w.id=o.weapon_id WHERE w.series IN ('ultima','celestial')").unwrap();
    let texts: Vec<String> = query.query_map([], |r| Ok(r.get::<_, Option<String>>(0)?.unwrap_or_default().to_lowercase())).unwrap().map(|t| t.unwrap()).collect();
    assert!(texts.len() > 50);
    for text in texts {
        assert!(!text.split(|c: char| !c.is_alphanumeric()).any(|word| ELEMENTS.iter().any(|e| e.0 == word)), "{text}");
    }
}

/// A skill without values that only adds something doesn't keep the weapon out. The answer names it.
#[test]
fn a_weapon_counts_without_a_skill_that_only_adds() {
    let team = |text: &str| {
        let db = game(ELEMENTS.iter().position(|e| e.0 == "fire").unwrap());
        db.execute_batch("INSERT INTO weapons(id,name,series,rarity,element,weapon_type,max_uncap,atk_max) VALUES ('g','Edge','grand','SSR','fire','sabre',5,9000);
            INSERT INTO weapon_skills(weapon_id,slot,unlock_level,name,icon) VALUES ('g',1,0,'Inferno''s Might','i');
            INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty) VALUES
                ('weapon_skill','g:1:0','atk','normal','{\"unit\":\"%\",\"levels\":[1,10,15,20],\"values\":[6,15,18,20]}','element:fire','documented');").unwrap();
        db.execute("INSERT INTO weapon_skills(weapon_id,slot,unlock_level,name,icon,description) VALUES ('g',2,0,'Blaze''s Pact','i',?1)", [text]).unwrap();
        let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
        enough(&mut store);
        let uid = own(&mut store, Kind::Weapon, "g", json!({})).uid;
        (run(&rules, &store, &fire()).unwrap(), uid)
    };
    let (adds, uid) = team("Supplement fire allies' DMG");
    assert!(matches!(outcome(&adds.assets, Kind::Weapon, uid), Outcome::Selected { .. }));
    let result = serde_json::to_value(adds.build.evaluation.as_ref().unwrap()).unwrap();
    let piece = result["assets"].as_array().unwrap().iter().find(|a| a["copy_uid"] == json!(uid.to_string())).unwrap();
    assert!(piece["gaps"].as_array().unwrap().contains(&json!("skill_left_out")), "{piece}");
    assert!(result["effects"].as_array().unwrap().iter().any(|e| e["source"]["ability"] == "Blaze's Pact" && e["reason"] == "nothing_read"));
    for text in ["", "Supplement fire allies' DMG. 10% cut to fire allies' DEF"] {
        let (without, uid) = team(text);
        assert_eq!(outcome(&without.assets, Kind::Weapon, uid), Outcome::Unusable, "{text}");
    }
}

/// A Draconic weapon counts with its stated skills. What it does for defense is shown and changes no rank.
#[test]
fn a_draconic_weapon_counts_with_its_stated_skills() {
    use evaluation::{Domain, Reason as Why, Status};
    let db = game(ELEMENTS.iter().position(|e| e.0 == "fire").unwrap());
    db.execute_batch("INSERT INTO weapons(id,name,series,rarity,element,weapon_type,max_uncap,atk_max) VALUES ('d','Harp','draconic','SSR','fire','harp',5,3240);
        INSERT INTO weapon_skills(weapon_id,slot,unlock_level,name,icon,description) VALUES
            ('d',1,0,'Firestorm','i','Boost to Fire allies'' ATK'),('d',2,150,'Judgment','i','Empowered by a chosen teluma.'),('d',3,200,'Radiance','i','Empowered by a chosen teluma.');
        INSERT INTO weapon_skill_options(weapon_id,ix,key,name) VALUES ('d',2,'a1','True Dragon Barrier'),('d',2,'a5','Emerald Barrier'),('d',3,'a1','Inferno''s Majesty');
        INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty) VALUES
            ('weapon_option','d:3:a1:0','atk','normal','{\"unit\":\"%\",\"levels\":[1,10,15,20],\"values\":[6,15,18,20]}','element:fire','documented'),
            ('weapon_option','d:3:a1:0','hp','normal','{\"unit\":\"%\",\"levels\":[1,10,15,20],\"values\":[6,15,18,20]}','element:fire','documented');").unwrap();
    let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
    enough(&mut store);
    let without = run(&rules, &store, &fire()).unwrap();
    let uid = own(&mut store, Kind::Weapon, "d", json!({})).uid as u32;
    // A barrier changes no rank, so nothing is assumed for it.
    let unstated = run(&rules, &store, &fire()).unwrap();
    let seen: Vec<_> = unstated.weapon_skills[&uid].iter().map(|s| (s.slot, s.key.as_deref(), s.basis)).collect();
    assert_eq!(seen, [(2, None, SkillBasis::LeftOut), (3, Some("a1"), SkillBasis::Assumed)]);
    let with = |barrier: &str| run(&rules, &store, &Request { weapon_skills: stated(&[(uid, &[(2, barrier), (3, "a1")])]), ..fire() }).unwrap();
    let (wind, def) = (with("a5"), with("a1"));
    assert!(matches!(outcome(&wind.assets, Kind::Weapon, uid.into()), Outcome::Selected { .. }) && wind.build.priority > without.build.priority);
    let of = |r: &Recommendation, name: &str| r.build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.source.ability.as_deref() == Some(name))
        .map(|e| (e.domain, e.status, e.reason, e.stated.unwrap().value, e.detail.as_ref().map(|d| d.value.clone()))).collect::<Vec<_>>();
    // 0.1% per skill level on the first turn.
    assert_eq!(of(&wind, "Firestorm"), [(Some(Domain::ExAtk), Status::Active, None, 2., None)]);
    assert_eq!(of(&wind, "Emerald Barrier"), [(Some(Domain::Other), Status::Unsupported, Some(Why::NoRule), 30., Some("wind_damage_reduction".into()))]);
    assert_eq!(of(&def, "True Dragon Barrier"), [(Some(Domain::Defense), Status::Unsupported, Some(Why::NoRule), 20., None)]);
    assert_eq!(wind.build.priority, def.build.priority);
    assert_eq!(wind.build.priority, unstated.build.priority);
}

/// Any summon can go into the sub places. Its aura counts for the allies that the text names.
#[test]
fn summons_of_another_element_fill_sub_places_and_lead_only_with_an_aura_for_all() {
    let summon = |id: &str, atk: i64, aura: &str, sub: &str, effects: &str| format!("INSERT INTO summons(id,name,rarity,element,max_uncap,atk_max,aura,sub_aura)
        VALUES ('{id}','{id}','SSR','dark',4,{atk},'{}','{}');{effects}", aura.replace('\'', "''"), sub.replace('\'', "''"));
    let effect = |id: &str, slot: &str, group: &str, value: u32, of: &str| format!("INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty)
        VALUES ('summon_aura','{id}:{slot}','{}','{group}','{{\"value\":{value}}}',{of},'documented');", if group == "elemental" { "atk" } else { "aura_boost" });
    let (mut store, rules) = setup_with(0, &[
        ("c1", json!({"instant": true, "ca_up": true, "bar": 20})), ("c2", json!({"protect": true})), ("c3", json!({"debuffs": ["blind"]})),
    ], &[
        summon("strong", 9000, "150% boost to Dark Elemental ATK.", "10% boost to Dark allies' damage dealt against Light foes.", &effect("strong", "main", "elemental", 150, "'element:dark'")),
        summon("skills", 10, "150% boost to Dark Elemental ATK.", "40% boost to Fire's, Hellfire's, and Inferno's weapon skills.",
            &(effect("skills", "main", "elemental", 150, "'element:dark'") + &effect("skills", "sub", "normal", 40, "NULL"))),
        summon("all", 20, "300% boost to all Elemental ATK.", "", &effect("all", "main", "elemental", 300, "NULL")),
    ].concat());
    enough(&mut store);
    for id in ["strong", "skills"] { own(&mut store, Kind::Summon, id, json!({})); }
    let r = run(&rules, &store, &ask(0)).unwrap();
    let used = ids(&r.build.selections.summons);
    assert!(used[0].starts_with('s') && !["strong", "skills"].contains(&used[0]));
    assert!(used[2..6].contains(&"strong"));
    assert!(r.assets.iter().all(|a| a.asset.candidate.kind != Kind::Summon || a.outcome != Outcome::OtherElement));
    // The aura for Dark allies is no reason to lead or to count.
    assert!(!r.build.evaluation.as_ref().unwrap().effects.iter().any(|e| e.source.id == "strong" && e.counted.is_some_and(|v| v != 0.)));
    own(&mut store, Kind::Summon, "all", json!({}));
    let led = run(&rules, &store, &ask(0)).unwrap();
    assert_eq!(led.build.selections.summons[0].id, "all");
    assert!(led.build.priority > r.build.priority);
}

#[test]
fn wedges_flat_hp_breaks_an_attack_and_percent_hp_tie() {
    use evaluation::{Domain, Influence, RecipientKind, SourceKind, Status, Unit};
    let db = game(0);
    db.execute_batch(r#"
        UPDATE summons SET aura = '140% boost to all Elemental ATK.' WHERE id = 's7';
        UPDATE effects SET value_json = '{"value":140}', condition = NULL WHERE source_id = 's7:main';
        INSERT INTO summons(id,name,rarity,element,max_uncap,atk_max,aura,sub_aura)
        SELECT 'wedges','Wedges of the Sky',rarity,element,4,atk_max,
            '140% boost to all Elemental ATK and 25,000 boost to all allies'' max HP.',
            '30% boost to Ironflame''s, Oceansoul''s, Lifetree''s, Stormwyrm''s, Knightcode''s, and Mistfall''s weapon skills.'
        FROM summons WHERE id = 's7';
        INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty) VALUES
            ('summon_aura','wedges:main','atk','elemental','{"value":140}','documented'),
            ('summon_aura','wedges:sub','aura_boost','omega','{"value":30}','documented');
    "#).unwrap();
    let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
    enough(&mut store);
    let before = run(&rules, &store, &ask(0)).unwrap();
    assert_eq!(before.build.selections.summons[0].id, "s7");
    let previous = store.snapshot().unwrap().copies.into_iter().find(|c| c.item_id == "s7").unwrap();
    store.remove(Kind::Summon, previous.uid, previous.revision).unwrap();
    own(&mut store, Kind::Summon, "wedges", json!({"uncap":4}));
    let after = run(&rules, &store, &ask(0)).unwrap();
    let b = &after.build;
    assert_eq!(b.selections.summons[0].id, "wedges");
    assert_eq!(b.selections.summons[1..], before.build.selections.summons[1..]);
    assert_eq!(b.selections.weapons, before.build.selections.weapons);
    assert_eq!(b.selections.characters, before.build.selections.characters);
    assert_eq!(b.priority[..11], before.build.priority[..11]);
    assert_eq!(before.build.priority[11], 0);
    assert!(!before.build.details.iter().any(|r| r.label == "Flat max HP per ally"));
    assert_eq!(b.priority[11], 25_000);
    assert!(b.details.iter().any(|r| r.label == "Flat max HP per ally" && r.value == Some(25_000.) && r.unit == "HP"));
    let e = b.evaluation.as_ref().unwrap();
    let main = |domain| e.effects.iter().find(|e| e.source.kind == SourceKind::MainSummon && e.domain == Some(domain)).unwrap();
    let atk = main(Domain::ElementalAtk);
    assert_eq!(atk.source.id, "wedges");
    assert_eq!(atk.status, Status::Active);
    assert_eq!(atk.stated.unwrap().unit, Unit::Percent);
    assert_eq!(atk.counted, Some(140.));
    assert_eq!(atk.influence, Influence::Ranking);
    assert!(b.details.iter().any(|r| r.label == "Main · Wedges of the Sky · elemental ATK" && r.value == Some(140.) && r.unit == "%"));
    let hp = main(Domain::AddedHp);
    assert_eq!(hp.source.kind, SourceKind::MainSummon);
    assert_eq!(hp.source.id, "wedges");
    assert_eq!(hp.status, Status::Active);
    assert_eq!(hp.influence, Influence::Ranking);
    assert_eq!(hp.stated.unwrap().unit, Unit::Hp);
    assert_eq!(hp.counted, Some(25_000.));
    assert_eq!(hp.recipients.kind, RecipientKind::Party);
    assert_eq!(hp.recipients.members.len(), 4);
    assert!(!e.effects.iter().any(|e| e.source.id == "wedges" && e.domain == Some(Domain::OmegaSkillBoost)));
}

/// Seraphic weapons and Fulgor Impetus of an Ultima amplify damage. Only the strongest of them counts.
#[test]
fn amplified_damage_counts_once_and_raises_the_rank() {
    use evaluation::{Domain, Influence, Reason as Why, Status};
    let run_with = |text: &str, wanted: &[&str]| {
        let db = game(ELEMENTS.iter().position(|e| e.0 == "fire").unwrap());
        db.execute_batch("INSERT INTO weapons(id,name,series,rarity,element,weapon_type,max_uncap,atk_max) VALUES
                ('1040011900','Ultima Sword','ultima','SSR','fire','sabre',5,3807),('s1','Valorblaze','seraphic','SSR','fire','sabre',4,2000);
            INSERT INTO weapon_skills(weapon_id,slot,name,icon,description) VALUES ('1040011900',1,'Rubell','i',''),('s1',2,'Majesty','i','Boost.');
            INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty) VALUES
                ('weapon_skill','s1:2:0','atk','normal','{\"unit\":\"%\",\"levels\":[10,15],\"values\":[10,12]}','element:fire','documented');").unwrap();
        db.execute("INSERT INTO weapon_skills(weapon_id,slot,name,icon,description) VALUES ('s1',1,'Blessing III','i',?1)", [text]).unwrap();
        let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
        enough(&mut store);
        let uids: Vec<u32> = wanted.iter().map(|id| own(&mut store, Kind::Weapon, id.trim_end_matches('+'), json!({})).uid as u32).collect();
        // "+" states Fulgor Impetus, which amplifies. Without it Fulgor Elatio, which doesn't.
        let skills: Vec<(u32, Vec<(u32, &str)>)> = wanted.iter().zip(&uids).filter(|(id, _)| id.starts_with("104"))
            .map(|(id, uid)| (*uid, vec![(1, "a1"), (2, "a2"), (3, if id.ends_with('+') { "a3" } else { "a4" })])).collect();
        let list: Vec<(u32, &[(u32, &str)])> = skills.iter().map(|(uid, s)| (*uid, &s[..])).collect();
        run(&rules, &store, &Request { required_weapons: uids, weapon_skills: stated(&list), ..fire() })
    };
    let known = "Amplify Fire allies' damage against Wind foes by 23%.";
    // Any other text isn't the known skill, so the weapon stays out.
    assert!(run_with("Amplify Fire allies' damage against Water foes by 23%.", &["s1"]).is_err());
    let raw = |r: &Recommendation| r.build.priority[9] as f64;
    let total = |r: &Recommendation| r.build.details.iter().find(|d| d.label == "Amplification").map_or(0., |d| d.value.unwrap());
    let amplifying = |r: &Recommendation| r.build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.domain == Some(Domain::DamageAmplified))
        .map(|e| (e.source.ability.clone().unwrap(), e.status, e.reason, e.counted, e.influence)).collect::<Vec<_>>();
    let (plain, ultima) = (run_with(known, &["1040011900"]).unwrap(), run_with(known, &["1040011900+"]).unwrap());
    assert!((raw(&ultima) / raw(&plain) - 1.25).abs() < 1e-4);
    assert_eq!((total(&plain), total(&ultima)), (0., 25.));
    let one = run_with(known, &["s1"]).unwrap();
    assert_eq!(amplifying(&one), [("Blessing III".to_string(), Status::Active, None, Some(23.), Influence::Ranking)]);
    let both = run_with(known, &["1040011900+", "s1"]).unwrap();
    assert_eq!(total(&both), 25.);
    let mut seen = amplifying(&both);
    seen.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!((seen[0].0.as_str(), seen[0].2, seen[1].0.as_str(), seen[1].3), ("Blessing III", Some(Why::StrongerSameKind), "Fulgor Impetus", Some(25.)));
}

/// The third skill of a Doombringer weapon needs an anklet. Without a statement the copy counts and leaves it out.
#[test]
fn a_doombringer_counts_with_and_without_a_stated_third_skill() {
    use super::super::assumptions::{Limit, Unsupported};
    use super::super::weapon_stages::SkillGap;
    use evaluation::{Domain, Reason as Why};
    let db = game(ELEMENTS.iter().position(|e| e.0 == "fire").unwrap());
    db.execute_batch("INSERT INTO weapons(id,name,series,rarity,element,weapon_type,max_uncap,atk_max) VALUES ('d1','Doombringer Sword','destroyer','SSR','fire','sabre',5,3931);
        INSERT INTO weapon_skills(weapon_id,slot,name,icon,description,unlock_level) VALUES ('d1',1,'Godblade I','i','',100),('d1',1,'Godblade II','i','',150),('d1',3,'Cycle of Strife','ws_skill_blank.png','',150);
        INSERT INTO weapon_skill_options(weapon_id,ix,key,upgrade,unlock_level,name) VALUES ('d1',3,'a1',0,0,'Godstrike I'),('d1',3,'a1',1,200,'Godstrike II');
        INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty) VALUES
            ('weapon_skill','d1:1:100','atk','ex','{\"unit\":\"%\",\"value\":25}','element:fire;mc_only','documented'),
            ('weapon_skill','d1:1:150','atk','ex','{\"unit\":\"%\",\"value\":25}','element:fire','documented'),
            ('weapon_option','d1:3:a1:0','damage_amp','other','{\"unit\":\"%\",\"value\":30}','advantage;mc_only','documented'),
            ('weapon_option','d1:3:a1:1','damage_amp','other','{\"unit\":\"%\",\"value\":30}','advantage;boost_at_least:10','documented');").unwrap();
    let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
    enough(&mut store);
    let uid = own(&mut store, Kind::Weapon, "d1", json!({})).uid as u32;
    let listed: Vec<_> = rules.stated_skills().find(|(id, _)| *id == "d1").unwrap().1.into_iter().map(|c| (c.slot, c.name.as_str(), c.from_uncap, c.optional)).collect();
    assert_eq!(listed, [(3, "Godstrike II", 5, true)]);
    let request = |skills: &[(u32, &[(u32, &str)])]| Request { required_weapons: vec![uid], weapon_skills: stated(skills), ..fire() };
    let left_out = |r: &Recommendation| r.assets.iter().filter(|a| a.asset.candidate.item_id == "d1").any(|a| match &a.asset.state {
        State::Resolved { current, .. } => current.as_ref().unwrap().limits.contains(&Limit::AnkletSkillLeftOut),
        other => panic!("{other:?}"),
    });
    let amplified = |r: &Recommendation| r.build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.domain == Some(Domain::DamageAmplified))
        .map(|e| (e.source.ability.clone().unwrap(), e.counted, e.reason)).collect::<Vec<_>>();
    let plain = run(&rules, &store, &request(&[])).unwrap();
    assert!(left_out(&plain) && amplified(&plain).is_empty());
    let empty = run(&rules, &store, &request(&[(uid, &[])])).unwrap();
    assert!(left_out(&empty) && empty.build.priority == plain.build.priority);
    let given = run(&rules, &store, &request(&[(uid, &[(3, "a1")])])).unwrap();
    assert!(!left_out(&given));
    // Leaving the power out doesn't lower the copy.
    for r in [&plain, &given] {
        assert!(r.assets.iter().any(|a| a.asset.candidate.item_id == "d1" && matches!(a.outcome, Outcome::Selected { standing: Standing::Assumed, .. })));
    }
    // The boost to weapon skills decides whether it works.
    let [(name, counted, reason)] = &amplified(&given)[..] else { panic!("one effect") };
    assert_eq!(name, "Godstrike II");
    match reason {
        Some(why) => assert!(*why == Why::SkillBoostTooLow && *counted == Some(0.)),
        None => assert!(*counted == Some(30.) && given.build.priority > plain.build.priority),
    }
    for (slot, key) in [(3, "a9"), (2, "a1")] {
        let refused = run(&rules, &store, &request(&[(uid, &[(slot, key)])])).unwrap_err();
        let state = &refused.assets.iter().find(|a| a.asset.candidate.item_id == "d1").unwrap().asset.state;
        assert!(matches!(state, State::Unsupported(why) if *why == [Unsupported::StatedSkills(vec![SkillGap::Unknown(slot)])]), "{state:?}");
    }
}

#[test]
fn stated_skills_are_refused_when_they_do_not_fit() {
    use super::super::weapon_stages::SkillGap::*;
    let (mut store, rules) = armory();
    enough(&mut store);
    let atma = own(&mut store, Kind::Weapon, "1040011300", json!({})).uid as u32;
    let ultima = own(&mut store, Kind::Weapon, "1040011900", json!({})).uid as u32;
    let why = |uid: u32, skills: &[(u32, &str)]| {
        let r = run(&rules, &store, &Request { weapon_skills: stated(&[(uid, skills)]), ..fire() }).unwrap();
        let State::Unsupported(why) = r.assets.iter().find(|a| a.asset.candidate.kind == Kind::Weapon && a.asset.candidate.uid == i64::from(uid)).unwrap().asset.state.clone()
            else { panic!() };
        why
    };
    assert_eq!(why(ultima, &[(1, "a9"), (2, "a4")]), [Unsupported::StatedSkills(vec![Unknown(1), NotStated(3)])]);
    assert_eq!(why(atma, &[(1, "a1"), (2, "a4")]), [Unsupported::StatedSkills(vec![Unknown(2)])]);
    // Skills for a copy that has none to choose, or that isn't owned.
    for uid in [1, 99] {
        assert_eq!(refused(&rules, &store, &Request { weapon_skills: stated(&[(uid, &[(1, "a1")])]), ..fire() }), Reason::WeaponSkills(uid));
    }
    // Only one of them fits in a grid.
    let both = stated(&[(atma, &[(1, "a1")]), (ultima, &[(1, "a1"), (2, "a4"), (3, "a2")])]);
    let r = run(&rules, &store, &Request { weapon_skills: both.clone(), ..fire() }).unwrap();
    assert!(r.build.selections.weapons.iter().filter(|w| w.id.starts_with("104001")).count() <= 1);
    assert_eq!(refused(&rules, &store, &Request { required_weapons: vec![atma, ultima], weapon_skills: both.clone(), ..fire() }), Reason::RequiredWeapon(ultima));
    for _ in 0..2 {
        let row = store.snapshot().unwrap().copies.into_iter().find(|c| c.kind == Kind::Weapon && c.item_id == "w1").unwrap();
        store.remove(Kind::Weapon, row.uid, row.revision).unwrap();
    }
    // Two swords and eight others: one place stays open, because the second sword can't join.
    let r = run(&rules, &store, &Request { weapon_skills: both, ..fire() }).unwrap();
    assert_eq!(r.build.selections.weapons.iter().filter(|w| w.id.starts_with("104001")).count(), 1);
    assert_eq!(r.open_places, [OpenPlaces { kind: Place::Weapon, count: 1, why: Open::NothingLeft }, OpenPlaces { kind: Place::SubAura, count: 2, why: Open::NoneHelps }]);
}

#[test]
fn equipment_hp_covers_the_pieces_of_equipment_atk_and_atk_types_multiply() {
    let row = |r: &Recommendation, label: &str| r.build.details.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("no {label}")).value;
    let (mut store, rules) = setup(0);
    enough(&mut store);
    let r = run(&rules, &store, &ask(0)).unwrap();
    // The fixture has no HP, and a missing number isn't zero.
    assert_eq!(row(&r, "Equipment HP"), None);
    // Written out: auras of 120% (friend) and one owned main summon, plus 50% elemental advantage.
    let [normal, omega, ex, odious, elemental] = ["Normal ATK", "Omega ATK", "EX ATK", "Odious ATK", "Elemental ATK"].map(|l| row(&r, l).unwrap());
    assert_eq!((normal, omega, ex, odious, elemental), (145., 0., 0., 0., 280.));
    assert!((row(&r, "Combined ATK modifier").unwrap() - (2.45 * 3.8 - 1.) * 100.).abs() < 1e-9);

    let db = game(0);
    db.execute_batch("UPDATE weapons SET hp_max=atk_max/10; UPDATE summons SET hp_max=atk_max-1000 WHERE id!='x'").unwrap();
    let rules = Rules::load(&db).unwrap();
    let r = run(&rules, &store, &ask(0)).unwrap();
    // Two copies each of w1 to w5: 290, 280, 270, 260, 250. Five of s1 to s7 give HP, and the friend's doesn't.
    let s = &r.build.selections.summons;
    let summons: f64 = [0, 2, 3, 4, 5].iter().map(|n| 1000. + s[*n].id[1..].parse::<f64>().unwrap()).sum();
    assert_eq!(row(&r, "Equipment HP"), Some(2700. + summons));
    assert_eq!(row(&r, "Equipment ATK").unwrap(), 27000. + summons + 5000.);
    db.execute_batch("UPDATE weapons SET hp_max=0 WHERE id='w3'").unwrap();
    let r = run(&Rules::load(&db).unwrap(), &store, &ask(0)).unwrap();
    assert_eq!(row(&r, "Equipment HP"), None, "one unknown piece leaves no total");
}

/// A request on the real pack with one class that has Just the Cure, and a friend's summon at 4 stars.
fn curing(db: &Connection, raid: &str, class: &str, plan: Plan, friend: &str, locks: u32) -> Request {
    let facts = real_facts(db);
    let c = &facts.classes[class];
    Request {
        raid: raid.into(), plan, progression: Progression::Current, jobs: vec![Job { id: class.into(), skills: vec!["Just the Cure".into()] }],
        unlocked: c.own.iter().chain([&c.options["Just the Cure"]]).map(|s| s.source.clone()).collect(), sub_aura_slots: true,
        support: Some(Support { id: friend.into(), uncap: 4 }), required_weapons: (1..=locks).collect(), weapon_skills: BTreeMap::new(),
    }
}
fn owning(db: &Connection, characters: &[&str], weapons: &[&str], summons: &[&str]) -> Store {
    let mut store = Store::temporary(Items::load(db).unwrap()).unwrap();
    for (kind, ids) in [(Kind::Character, characters), (Kind::Weapon, weapons), (Kind::Summon, summons)] {
        for id in ids { own(&mut store, kind, id, json!({})); }
    }
    store
}

/// Wamdus boosts normal weapon skills by 40% from a sub slot. Here that lifts double attack over the
/// penalty of Ain Soph, and the charge attack team no longer works. Nobody has to equip it. It gave
/// `NoTeam` at 426bb92.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn a_stronger_sub_aura_never_costs_the_team() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    let wamdus = "2040413000";
    let party = ["3040049000", "3040286000", "3040064000", "3040098000", "3040129000"];
    let mut weapons = vec!["1040018700", "1040415200", "1040215900"];
    weapons.extend(["1040518600"; 6]);
    weapons.push("1040023200");
    // Beside stronger summons Wamdus is for an aura slot. Beside weaker ones its ATK gives it a stat slot.
    let strong = ["2040429000", "2040225000", "2040417000", "2040444000", "2040293000", "2040340000"];
    let weak: Vec<String> = db.prepare("SELECT id FROM summons s WHERE element='water' AND rarity='SSR' AND max_uncap<6
        AND atk_max<(SELECT atk_max FROM summons WHERE id=?1)
        AND NOT EXISTS (SELECT 1 FROM effects e WHERE e.source_id LIKE s.id||':sub%' AND e.stat='aura_boost') ORDER BY atk_max DESC,id LIMIT 6").unwrap()
        .query_map([wamdus], |r| r.get(0)).unwrap().map(|id| id.unwrap()).collect();
    let weak: Vec<&str> = weak.iter().map(String::as_str).collect();
    for (summons, slots) in [(&strong[..], true), (&weak[..], true), (&weak[..], false)] {
        for locks in [0, 3, 8, 9] {
            let request = Request { sub_aura_slots: slots, ..curing(&db, "colossus-ira-omega-impossible", "150301_sw", Plan::Auto, "2040225000", locks) };
            let before = run(&rules, &owning(&db, &party, &weapons, summons), &request).unwrap();
            let store = owning(&db, &party, &weapons, &[summons, &[wamdus]].concat());
            let after = run(&rules, &store, &request).unwrap();
            check(&after, &store.snapshot().unwrap());
            assert!(after.build.priority >= before.build.priority, "{locks} required");
            assert!(after.build.selections.summons.iter().all(|s| s.id != wamdus));
        }
    }
}

/// With fewer than three characters that have readable tools, the first search ends before it looks
/// at weapons. The grids that avoid penalties still have to come. It gave `SearchLimited` at 426bb92.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn few_readable_characters_still_get_the_grids_without_penalties() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    let party = ["3040084000", "3040158000", "3040257000", "3040302000", "3040483000", "3040579000"];
    let weapons = ["1040803500", "1040619000", "1040900100", "1040300800", "1040313600", "1040316400", "1040217900", "1040020600", "1040217900", "1040705500"];
    let summons = ["2040018000", "2040036000", "2040168000", "2040241000", "2040328000", "2040342000", "2040374000", "2040401000", "2040406000"];
    let friend: String = db.query_row("SELECT id FROM summons WHERE name='Godsworn Alexiel' AND rarity='SSR' AND element='earth'", [], |r| r.get(0)).unwrap();
    for locks in [0, 1, 3, 6] {
        let request = curing(&db, "leviathan-mare-omega-impossible", "110301_sw", Plan::Normal, &friend, locks);
        for spare in 0..=3 {
            let store = owning(&db, &party, &[&weapons[..], &["1040803500"; 3][..spare]].concat(), &summons);
            let r = run(&rules, &store, &request).unwrap();
            check(&r, &store.snapshot().unwrap());
        }
        // Without its two sources of double attack, only leaving out what takes it away works.
        let plain: Vec<&str> = weapons.iter().map(|id| if ["1040619000", "1040020600"].contains(id) { "1040300800" } else { id }).collect();
        let answer = run(&rules, &owning(&db, &party, &plain, &summons), &request);
        if locks == 0 {
            let r = answer.unwrap();
            assert!(matches!(r.open_places[..], [OpenPlaces { kind: Place::Weapon, why: Open::NoneHelps, .. }, ..]));
            let used: Vec<_> = r.assets.iter().filter(|a| a.asset.candidate.kind == Kind::Weapon)
                .map(|a| (matches!(a.outcome, Outcome::Selected { .. }), rules.arms_cost(&a.asset.candidate.item_id))).collect();
            assert!(used.iter().any(|(_, cost)| *cost) && used.iter().all(|(selected, cost)| selected != cost), "{used:?}");
        }
    }
}

/// Cagliostro, Mahira and Lennah, with Siegfried and Threo to spare. Only double attack from
/// weapons gives them a normal attack route.
const NEEDS_DOUBLE: [&str; 5] = ["3040009000", "3040107000", "3040340000", "3040025000", "3040032000"];
const STAVES: [&str; 9] = ["1040401900"; 9];

/// Ancient Perseus takes 10% double attack away. Nobody has to equip it, so owning it changes nothing.
/// Reported against c38f3df, where it turned these teams into `NoTeam`.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn an_optional_ancient_perseus_never_costs_the_team() {
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    let perseus = "1040803500";
    // Jackknife is a main hand without double attack.
    let hand = "1040116000";
    let request = |locks: Vec<u32>| Request { required_weapons: locks,
        ..real_request(&db, &facts, "leviathan-mare-omega-impossible", "earth", "130301_wa", Plan::Normal, 0) };
    // No double attack on any of these, whether given or taken.
    let crowd: Vec<String> = db.prepare("SELECT id FROM weapons w WHERE rarity='SSR' AND element='earth' AND max_uncap<6 AND atk_max>2700
        AND weapon_type NOT IN ('staff','boost') AND NOT EXISTS (SELECT 1 FROM weapon_skills s WHERE s.weapon_id=w.id AND s.description LIKE '%attack rate%')
        AND NOT EXISTS (SELECT 1 FROM effects e WHERE e.source_kind='weapon_skill' AND e.source_id LIKE w.id||':%' AND e.stat LIKE 'da%')
        ORDER BY atk_max DESC,id LIMIT 12").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    let mut refusals = 0;
    // Nightmare Mobilizer, Euripides, Godsworn Edge.
    for gain in ["1040506300", "1040415400", "1040020600"] {
        // Copies 1 to 9 are staves, 10 the hand and 11 the weapon with double attack.
        let small = real(&db, "earth", &NEEDS_DOUBLE, &[&STAVES[..], &[hand, gain]].concat());
        for extra in 1..=4usize {
            let more = real(&db, "earth", &NEEDS_DOUBLE, &[&STAVES[..], &[hand, gain], &vec![perseus; extra]].concat());
            for locks in [vec![], (1..=4).collect(), (1..=7).collect(), (1..=8).collect(),
                          vec![11], (1..=7).chain([11]).collect(), (1..=8).chain([11]).collect::<Vec<u32>>()] {
                let request = request(locks.clone());
                let before = run(&rules, &small, &request).unwrap_or_else(|e| panic!("{gain} {locks:?} {:?}", e.reason));
                let after = run(&rules, &more, &request).unwrap_or_else(|e| panic!("{gain} {extra} {locks:?} {:?}", e.reason));
                check(&after, &more.snapshot().unwrap());
                assert!(after.build.priority >= before.build.priority, "{gain} {extra} {locks:?}");
            }
        }
        // Stronger spare weapons crowd the one with double attack out of the first search.
        for extra in 0..=3usize {
            let spare: Vec<_> = crowd.iter().map(String::as_str).chain(vec![perseus; extra]).collect();
            let more = real(&db, "earth", &NEEDS_DOUBLE, &[&STAVES[..], &[hand, gain], &spare].concat());
            for locks in [0, 4, 8] {
                let r = run(&rules, &more, &request((1..=locks).collect())).unwrap_or_else(|e| panic!("{gain} {extra} {locks} {:?}", e.reason));
                check(&r, &more.snapshot().unwrap());
                assert!(ids(&r.build.selections.weapons).contains(&gain));
            }
        }
        // Required, its penalty counts. The refusal has to hold in an exact search.
        let more = real(&db, "earth", &NEEDS_DOUBLE, &[&STAVES[..], &[hand, gain, perseus, perseus]].concat());
        for locks in [(1..=7).chain([12]).collect::<Vec<u32>>(), (1..=8).chain([12]).collect(), (1..=7).chain([11, 12]).collect(),
                      (1..=5).chain([11, 12, 13]).collect(), (1..=6).chain([11, 12, 13]).collect(), (1..=6).chain([12, 13]).collect()] {
            let request = request(locks.clone());
            let truth = exact(&rules, &more, &request);
            println!("{gain} {locks:?} exact {truth}");
            match run(&rules, &more, &request) {
                Ok(r) => { assert!(truth); check(&r, &more.snapshot().unwrap()) }
                Err(e) => { assert!(!truth && matches!(e.reason, Reason::NoTeam(_)), "{gain} {locks:?} {:?}", e.reason); refusals += 1 }
            }
        }
    }
    assert!(refusals > 0);
}

/// Parties that need double attack from weapons, with the element's weapons that take it away or cut
/// max HP. Every answer is compared with an exact search, before and after adding more of them.
fn penalize(element: &str, raid: &str) {
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    let mut seed = raid.bytes().map(usize::from).sum::<usize>();
    let mut next = |n: usize| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff; (seed >> 8) % n };
    let all: Vec<String> = db.prepare("SELECT id FROM weapons WHERE rarity='SSR' AND element=?1 ORDER BY id").unwrap()
        .query_map([element], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    let owned = stock(&db, &[], &all.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    let assets = rules.resolve(rules.catalog.resolve(&owned.snapshot().unwrap())).unwrap();
    let weapons = collect(&rules, &assets, rules.encounter(raid).unwrap(), &Request { progression: Progression::Current, ..ask(0) }).weapons;
    let weapons: Vec<&GridWeapon> = weapons.values().map(|(_, w)| w).collect();
    let weapons_known = weapons.clone();
    let kind = |f: &dyn Fn(&GridWeapon) -> bool| weapons.iter().filter(|w| f(w)).map(|w| (w.id.as_str(), &w.weapon_type)).collect::<Vec<_>>();
    let has = |w: &GridWeapon, stat: &str, less: bool| w.bonuses.iter().any(|b| b.stat == stat && (b.value < 0.) == less);
    let double = |w: &GridWeapon| has(w, "double_attack_rate", false) || has(w, "da_per_type", false);
    let haunt = kind(&|w| has(w, "double_attack_rate", true));
    let cut = kind(&|w| has(w, "hp", true) && !has(w, "double_attack_rate", true));
    let gain = kind(&|w| double(w) && !has(w, "double_attack_rate", true));
    // Several copies of these may be locked, so none that fits only once.
    let plain = kind(&|w| !double(w) && w.bonuses.iter().all(|b| b.value >= 0.) && has(w, "atk", false) && equip_limits(w).is_empty());
    println!("{element}: {} take double attack, {} cut HP", haunt.len(), cut.len());
    let people = |f: &dyn Fn(&crate::composition::Actor) -> bool| facts.actors.iter()
        .filter(|(_, a)| serde_json::to_value(a.element).unwrap() == element && f(a)).map(|(id, _)| id.as_str()).collect::<Vec<_>>();
    let no_route = |a: &crate::composition::Actor| a.skills.iter().all(|s| !s.triple && !s.multi);
    let echo = people(&|a| no_route(a) && a.skills.iter().any(|s| s.echo || s.triple_echo));
    let guard = people(&|a| no_route(a) && a.skills.iter().any(|s| s.protect || s.heal));
    let dispel = people(&|a| no_route(a) && a.skills.iter().any(|s| s.dispel));
    let others = people(&|a| a.skills.iter().all(|s| !s.triple && !s.multi && !s.echo));
    let classes: Vec<_> = facts.classes.iter().filter(|(_, c)| !c.own.is_empty() && c.own.iter().all(|s| !s.triple && !s.multi)).collect();
    // Without either, only what is added at random is compared.
    let taking = [&haunt, &cut, &plain].into_iter().find(|l| !l.is_empty()).unwrap();
    let (mut teams, mut none, mut open, mut gained, mut tried) = (0, 0, 0, 0, 0);
    while tried < 24 {
        let (class, c) = classes[next(classes.len())];
        let hand = |list: &[(&str, &String)]| list.iter().any(|(_, kind)| c.weapons.contains(kind));
        if !hand(&plain) { continue; }
        tried += 1;
        let mut party: BTreeSet<_> = some(&others, 3.min(others.len()), &mut next).into_iter().collect();
        for useful in [&echo, &guard, &dispel] { if !useful.is_empty() { party.insert(useful[next(useful.len())]); } }
        while party.len() < 7 { party.insert(others[next(others.len())]); }
        let party: Vec<_> = party.into_iter().collect();
        // Seven or eight weapons to lock, then what stays open.
        let locks = 7 + tried % 2;
        let mut grid: Vec<&str> = (0..locks).map(|_| plain[next(plain.len())].0).collect();
        for (n, at) in [(tried % 3, 0), (tried % 4, 3)] {
            let from = if at == 0 { taking } else { &gain };
            if from.is_empty() { continue; }
            for i in 0..n { grid[at + i] = from[next(from.len())].0; }
        }
        let hands: Vec<_> = plain.iter().filter(|(_, kind)| c.weapons.contains(kind)).collect();
        grid.push(hands[next(hands.len())].0);
        for _ in 0..2 { grid.push(if gain.is_empty() { plain[next(plain.len())].0 } else { gain[next(gain.len())].0 }); }
        grid.push(plain[next(plain.len())].0);
        let mut more: Vec<&str> = (0..1 + next(3)).map(|_| taking[next(taking.len())].0).collect();
        if !cut.is_empty() { more.push(cut[next(cut.len())].0); }
        let summons: Vec<String> = db.prepare("SELECT id FROM summons WHERE rarity='SSR' AND element=?1 AND max_uncap<6 ORDER BY atk_max DESC,id LIMIT 6").unwrap()
            .query_map([element], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        let summons: Vec<_> = summons.iter().map(String::as_str).collect();
        for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
            let request = real_request(&db, &facts, raid, element, class, plan, locks as u32);
            let mut before = None;
            for weapons in [grid.clone(), [&grid[..], &more].concat()] {
                let store = stock(&db, &party, &weapons, &summons);
                let place = || format!("{raid} {class} {plan:?} {locks} {party:?} {weapons:?}");
                let answer = run(&rules, &store, &request);
                // The random locks can hold a weapon that may be equipped once two times. No search can place those.
                if let Err(Reason::RequiredWeapon(uid)) = answer.as_ref().map_err(|e| &e.reason) {
                    let locked: Vec<_> = grid[..locks].iter().filter_map(|id| weapons_known.iter().find(|w| w.id == *id)).filter(|w| !equip_limits(w).is_empty()).collect();
                    assert!((1..=locks as u32).contains(uid) && most_together(locked.iter().map(|w| **w)) < locked.len(), "{}", place());
                    break;
                }
                let truth = exact(&rules, &store, &request);
                match &answer {
                    Ok(r) => { check(r, &store.snapshot().unwrap()); assert!(truth, "{}", place()); teams += 1; }
                    Err(e) => match &e.reason {
                        Reason::NoTeam(_) => { assert!(!truth, "{}", place()); none += 1 }
                        Reason::SearchLimited(_) => { open += 1; println!("open, exact {truth}: {}", place()) }
                        Reason::TooFew { .. } | Reason::NoMainSummon => {}
                        other => panic!("{other:?}"),
                    },
                }
                let found = answer.is_ok();
                match before { Some(true) => assert!(found, "lost {}", place()), Some(false) if found => gained += 1, _ => {} }
                before = Some(found);
            }
        }
    }
    println!("{element}: {teams} teams, {gained} gained by adding, {none} refusals, {open} left open");
    assert!(teams + none > 60);
}
macro_rules! penalized { ($($name:ident $element:literal $raid:literal,)*) => { $(
    #[test]
    #[ignore = "needs the development game pack in SIERO_PACK"]
    fn $name() { penalize($element, $raid) }
)* } }
penalized! {
    penalties_agree_with_an_exact_fire_search "fire" "tiamat-aura-omega-impossible",
    penalties_agree_with_an_exact_water_search "water" "colossus-ira-omega-impossible",
    penalties_agree_with_an_exact_earth_search "earth" "leviathan-mare-omega-impossible",
    penalties_agree_with_an_exact_wind_search "wind" "yggdrasil-arbos-omega-impossible",
    penalties_agree_with_an_exact_light_search "light" "celeste-ater-omega-impossible",
    penalties_agree_with_an_exact_dark_search "dark" "luminiera-credo-omega-impossible",
}

/// Grand, Revans and Odious weapons in teams that ask for them: conditions are checked, and what
/// no rule covers counts nowhere and says why.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn reviewed_families_count_what_their_skills_state() {
    use crate::composition::evaluation::{Reason as Why, Status};
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    let ids = |sql: &str, element: &str| -> Vec<String> {
        db.prepare(sql).unwrap().query_map([element], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    };
    let effects = |raid: &str, element: &str, weapon: &str| {
        let own = ids("SELECT id FROM characters WHERE rarity='SSR' AND element=?1 ORDER BY id", element);
        let mut grid = ids("SELECT id FROM weapons WHERE rarity='SSR' AND element=?1 AND series IS NULL AND weapon_type<>'boost' ORDER BY id", element);
        grid.insert(0, weapon.into());
        let store = real(&db, element, &own.iter().map(String::as_str).collect::<Vec<_>>(), &grid.iter().map(String::as_str).collect::<Vec<_>>());
        let uid = store.snapshot().unwrap().copies.iter().find(|c| c.kind == Kind::Weapon && c.item_id == weapon).unwrap().uid as u32;
        let request = Request { progression: Progression::Obtainable, required_weapons: vec![uid], ..real_request(&db, &facts, raid, element, "100301_sw", Plan::Auto, 0) };
        let build = run(&rules, &store, &request).unwrap().build;
        assert!(build.selections.weapons.iter().any(|w| w.id == weapon));
        build.evaluation.unwrap().effects.into_iter().filter(|e| e.source.id == weapon).map(|e| (e.status, e.reason)).collect::<Vec<_>>()
    };
    // Damage every turn: its ATK doesn't count, while its other skill does.
    let costly = effects("leviathan-mare-omega-impossible", "earth", "1040116400");
    assert!(costly.contains(&(Status::Unevaluated, Some(Why::CostNotEvaluated))) && costly.contains(&(Status::Active, None)), "{costly:?}");
    // The EX ATK of Enforcement needs a 280% boost, and holds or fails together with its DEF.
    let gated = effects("leviathan-mare-omega-impossible", "earth", "1040316600");
    let low = gated.iter().filter(|e| e.1 == Some(Why::SkillBoostTooLow)).count();
    assert!(low == 0 || low == 2, "{gated:?}");
    assert_eq!(gated.len(), 4, "{gated:?}");
    // No source says how Odious boosts to skills add up here, so none counts.
    let odious = effects("atum-impossible", "water", "1040221600");
    assert!(odious.contains(&(Status::Unsupported, Some(Why::NoRule))) && odious.contains(&(Status::Active, None)), "{odious:?}");
}

/// The feasibility bound relies on this: what a weapon takes away is max HP or double attack, by a
/// fixed amount that neither boosts nor the rest of the grid change.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn supported_penalties_are_fixed_amounts() {
    let db = pack();
    let mut seen = BTreeMap::new();
    for element in ["fire", "water", "earth", "wind", "light", "dark"] {
        let element = serde_json::from_value(json!(element)).unwrap();
        for w in crate::engine::load_weapons(&db, element).unwrap() {
            for b in w.bonuses.iter().filter(|b| b.value < 0.) {
                let condition = b.condition.as_deref().unwrap_or("");
                assert!(matches!(b.stat.as_str(), "hp" | "double_attack_rate"), "{} {b:?}", w.id);
                assert!(!matches!(b.group.as_str(), "normal" | "omega") || condition.split(';').any(|c| c == "fixed"), "{} {b:?}", w.id);
                assert!(!condition.contains("boost_at_least:"), "{} {b:?}", w.id);
                *seen.entry(b.stat.clone()).or_insert(0) += 1;
            }
        }
    }
    println!("{seen:?}");
    assert_eq!(seen.len(), 2);
}

/// `w6` has the least ATK of all and the only double attack. `w5` takes some away.
fn taking(text: &str, gain: f64) -> (Store, Rules) {
    let weapons = w6("double_attack_rate", gain) + ";" + &second("w5", &[("atk", json!({"value": 1}), None)])
        + "UPDATE weapon_skills SET description='" + text + "' WHERE weapon_id='w5' AND slot=2;";
    setup_with(1, &ECHO(), &weapons)
}

#[test]
fn what_a_spare_weapon_takes_away_never_rules_a_team_out() {
    for text in ["10% hit to double attack rate", "10% cut to water allies'' max HP"] {
        let double = text.contains("double");
        let (mut store, rules) = taking(text, 7.);
        for i in 1..=6 { own(&mut store, Kind::Character, &format!("c{i}"), json!({})); }
        for i in 1..=7 { own(&mut store, Kind::Summon, &format!("s{i}"), json!({})); }
        // Copies 1 to 12 are plain, 13 brings double attack.
        for i in 0..12 { own(&mut store, Kind::Weapon, &format!("w{}", i / 3 + 1), json!({})); }
        own(&mut store, Kind::Weapon, "w6", json!({}));
        let request = |locks: Vec<u32>| Request { plan: Plan::Normal, required_weapons: locks, ..ask(1) };
        let open = [vec![], (1..=4).collect(), (1..=8).collect(), (1..=8).chain([13]).collect::<Vec<u32>>()];
        let before: Vec<_> = open.iter().map(|l| run(&rules, &store, &request(l.clone())).unwrap().build.priority).collect();
        // Up to twenty copies nobody has to use.
        let mut taken = Vec::new();
        for _ in 0..20 {
            taken.push(own(&mut store, Kind::Weapon, "w5", json!({})).uid as u32);
            if ![1, 2, 5, 20].contains(&taken.len()) { continue; }
            for (locks, before) in open.iter().zip(&before) {
                let r = run(&rules, &store, &request(locks.clone())).unwrap_or_else(|e| panic!("{text} {} {locks:?} {:?}", taken.len(), e.reason));
                check(&r, &store.snapshot().unwrap());
                assert!(r.build.priority >= *before, "{text} {locks:?}");
            }
        }
        // Required, it counts. 7% does not make up for 10%, and several w6 do.
        let forced = request(vec![taken[0]]);
        match run(&rules, &store, &forced) {
            Ok(r) => { assert!(!double); check(&r, &store.snapshot().unwrap()) }
            Err(e) => assert!(double && matches!(e.reason, Reason::NoTeam(_)), "{:?}", e.reason),
        }
        own(&mut store, Kind::Weapon, "w6", json!({}));
        for locks in [vec![taken[0]], vec![taken[0], 1, 2, 3, 4, 5, 6], vec![taken[0], 13, 1, 2, 3, 4, 5, 6]] {
            let r = run(&rules, &store, &request(locks.clone())).unwrap_or_else(|e| panic!("{text} {locks:?} {:?}", e.reason));
            check(&r, &store.snapshot().unwrap());
            assert!(!double || ids(&r.build.selections.weapons).iter().filter(|w| **w == "w6").count() == 2);
        }
        // Two required against two available: 14% does not make up for 20%.
        assert_eq!(run(&rules, &store, &request(taken[..2].to_vec())).is_err(), double);
    }
}

#[test]
fn a_place_stays_open_rather_than_undo_the_team() {
    // Ten weapons, and both that take double attack away can't join together. One place stays open.
    let (mut store, rules) = taking("10% hit to double attack rate", 15.);
    for i in 1..=6 { own(&mut store, Kind::Character, &format!("c{i}"), json!({})); }
    for i in 1..=7 { own(&mut store, Kind::Summon, &format!("s{i}"), json!({})); }
    for id in ["w1", "w1", "w2", "w2", "w3", "w3", "w4", "w5", "w5", "w6"] { own(&mut store, Kind::Weapon, id, json!({})); }
    let request = Request { plan: Plan::Normal, ..ask(1) };
    let r = run(&rules, &store, &request).unwrap();
    assert_eq!(ids(&r.build.selections.weapons).iter().filter(|w| **w == "w5").count(), 1);
    assert_eq!(r.open_places, [OpenPlaces { kind: Place::Weapon, count: 1, why: Open::NoneHelps }, OpenPlaces { kind: Place::SubAura, count: 2, why: Open::NoneHelps }]);
    // Required ones do take away in full.
    let both = store.snapshot().unwrap().copies.iter().filter(|c| c.item_id == "w5").map(|c| c.uid as u32).collect();
    assert!(run(&rules, &store, &Request { required_weapons: both, ..request.clone() }).is_err());
    // One more weapon leaves one of them out.
    own(&mut store, Kind::Weapon, "w4", json!({}));
    let r = run(&rules, &store, &request).unwrap();
    check(&r, &store.snapshot().unwrap());
    assert_eq!(ids(&r.build.selections.weapons).iter().filter(|w| **w == "w5").count(), 1);
}

#[test]
fn recovery_makes_up_for_a_required_penalty_with_several_weapons() {
    // 4% each: three make up for the required 10%. The first search opens two places only.
    let (mut store, rules) = taking("10% hit to double attack rate", 4.);
    for i in 1..=6 { own(&mut store, Kind::Character, &format!("c{i}"), json!({})); }
    for i in 1..=7 { own(&mut store, Kind::Summon, &format!("s{i}"), json!({})); }
    let less = own(&mut store, Kind::Weapon, "w5", json!({})).uid as u32;
    for i in 0..12 { own(&mut store, Kind::Weapon, &format!("w{}", i / 3 + 1), json!({})); }
    for _ in 0..2 { own(&mut store, Kind::Weapon, "w6", json!({})); }
    let request = |locks: &[u32]| Request { plan: Plan::Normal, required_weapons: locks.to_vec(), ..ask(1) };
    let locks = [vec![less], vec![less, 2, 3, 4], vec![less, 2, 3, 4, 5, 6]];
    for locks in &locks { assert!(matches!(refused(&rules, &store, &request(locks)), Reason::NoTeam(_)), "{locks:?}"); }
    own(&mut store, Kind::Weapon, "w6", json!({}));
    for spare in 0..6 {
        for locks in &locks {
            let r = run(&rules, &store, &request(locks)).unwrap_or_else(|e| panic!("{spare} {locks:?} {:?}", e.reason));
            check(&r, &store.snapshot().unwrap());
            let weapons = ids(&r.build.selections.weapons);
            assert_eq!(["w5", "w6"].map(|id| weapons.iter().filter(|w| **w == id).count()), [1, 3], "{spare} {locks:?}");
        }
        // More copies that nobody has to use.
        own(&mut store, Kind::Weapon, "w5", json!({}));
    }
    // Eight required weapons leave two places, which can't hold three. The bound counts all three,
    // so this stays open instead of becoming a definite refusal.
    let full = request(&[less, 2, 3, 4, 5, 6, 7, 8]);
    assert!(!exact(&rules, &store, &full));
    assert!(matches!(refused(&rules, &store, &full), Reason::SearchLimited(_)));
}

#[test]
fn equip_limits_hold_in_every_slot_and_never_cost_the_player_a_team() {
    let series = ["dark opus", "draconic", "draconicprovenance", "ultima", "celestial", "seraphic"];
    // The rule itself: what one party can take, for every pair.
    let weapon = |s: &str| { let (_, rules) = setup(0); let mut w = rules.arm("w1").clone(); w.series = Some(s.into()); w };
    let kinds: Vec<_> = series.iter().map(|s| weapon(s)).collect();
    for (i, a) in kinds.iter().enumerate() { for (j, b) in kinds.iter().enumerate() {
        let apart = (i == j && series[i] != "seraphic") || [(0, 1), (1, 0), (1, 2), (2, 1)].contains(&(i, j));
        assert_eq!(exclude_each_other(a, b), apart, "{} {}", series[i], series[j]);
    } }
    assert_eq!(most_together([1, 0, 2, 0, 1].map(|i| &kinds[i]).into_iter()), 2);
    assert_eq!(most_together([1, 1].map(|i| &kinds[i]).into_iter()), 1);

    // Random series for the six weapons, and random copies. `w1` has the most ATK.
    let mut seed = 7u64;
    let mut next = |n: u64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) % n };
    let mut limited = 0;
    for round in 0..60 {
        let (mut store, mut rules) = setup(0);
        for i in 1..=6 { if next(3) > 0 { rules.set_series(&format!("w{i}"), series[next(6) as usize]); } }
        for i in 1..=6 { own(&mut store, Kind::Character, &format!("c{i}"), json!({})); }
        for i in 1..=7 { own(&mut store, Kind::Summon, &format!("s{i}"), json!({})); }
        let copies: Vec<_> = (0..next(9) + 4).map(|_| own(&mut store, Kind::Weapon, &format!("w{}", next(6) + 1), json!({}))).collect();
        let r = run(&rules, &store, &ask(0)).unwrap();
        let used: Vec<_> = r.build.selections.weapons.iter().map(|w| rules.arm(&w.id)).collect();
        for (n, a) in used.iter().enumerate() { assert!(!used[..n].iter().any(|b| exclude_each_other(a, b)), "{round}"); }
        // These weapons only add, so a team is as full as the limits allow.
        let most = most_together(copies.iter().map(|c| rules.arm(&c.item_id))).min(10);
        assert_eq!(used.len(), most, "{round}");
        limited += u32::from(most < copies.len().min(10));
        // No legal grid of the same size has more ATK. All six have the same skill.
        let atk = |ws: &[&GridWeapon]| ws.iter().map(|w| w.atk).sum::<f64>();
        let all: Vec<_> = copies.iter().map(|c| rules.arm(&c.item_id)).collect();
        let best = (0u32..1 << all.len()).filter(|m| m.count_ones() as usize == most).filter_map(|m| {
            let ws: Vec<_> = all.iter().enumerate().filter(|(i, _)| m >> i & 1 == 1).map(|(_, w)| *w).collect();
            (0..ws.len()).all(|n| !ws[..n].iter().any(|b| exclude_each_other(ws[n], b))).then(|| atk(&ws))
        }).fold(0., f64::max);
        assert_eq!(atk(&used), best, "{round}");
    }
    assert!(limited > 20, "{limited}");

    // Two required weapons that exclude each other are refused by name.
    let (mut store, mut rules) = setup(0);
    enough(&mut store);
    rules.set_series("w1", "dark opus");
    rules.set_series("w2", "draconic");
    let uid = |id: &str| store.snapshot().unwrap().copies.iter().find(|c| c.item_id == id).unwrap().uid as u32;
    let both = Request { required_weapons: vec![uid("w1"), uid("w2")], ..ask(0) };
    assert_eq!(refused(&rules, &store, &both), Reason::RequiredWeapon(uid("w2")));
    let one = run(&rules, &store, &Request { required_weapons: vec![uid("w2")], ..ask(0) }).unwrap();
    assert!(ids(&one.build.selections.weapons).contains(&"w2") && !ids(&one.build.selections.weapons).contains(&"w1"));
}

/// Deceitful Fallacy: no charge bar rises, so a charge attack team can't have it, however much ATK it has.
#[test]
fn a_weapon_that_stops_the_charge_bar_never_joins_a_charge_attack_team() {
    let two = [("c1", json!({"instant": true, "bar": 20, "protect": true})), ("c2", json!({"instant": true}))];
    let (mut store, mut rules) = setup_with(0, &two, "");
    enough(&mut store);
    let has = |r: &Recommendation| ids(&r.build.selections.weapons).contains(&"w1");
    let charge = Request { plan: Plan::Charge, ..ask(0) };
    let before = run(&rules, &store, &charge).unwrap();
    assert!(has(&before));
    rules.add_bonus("w1", Bonus { stat: "echo".into(), group: "other".into(), value: 20., formula: None, cap: None,
        condition: Some("cost:100% hit to charge bar gain".into()) });
    let after = run(&rules, &store, &charge).unwrap();
    assert!(!has(&after) && after.build.strategy == before.build.strategy);
    // The player's own choice stands, and then there is no such team.
    let uid = store.snapshot().unwrap().copies.iter().find(|c| c.item_id == "w1").unwrap().uid as u32;
    refused(&rules, &store, &Request { required_weapons: vec![uid], ..charge.clone() });
    // Only charge attacks work here, so without a chosen strategy the team is the same.
    assert_eq!(run(&rules, &store, &ask(0)).unwrap().build.selections, after.build.selections);
}

/// The screens tell the slots apart by position: 2 to 5 are ordinary subs, 6 and 7 sub aura slots.
#[test]
fn a_sub_aura_slot_is_only_filled_when_no_sub_place_is_open() {
    let (mut store, rules) = boosted();
    enough(&mut store);
    for c in store.snapshot().unwrap().copies { if c.kind == Kind::Summon { store.remove(c.kind, c.uid, c.revision).unwrap(); } }
    own(&mut store, Kind::Summon, "s7", json!({}));
    // `sun` is the only one with a sub aura, and its ATK is the lowest.
    own(&mut store, Kind::Summon, "sun", json!({}));
    for more in 0..=4 {
        if more > 0 { own(&mut store, Kind::Summon, &format!("s{more}"), json!({})); }
        let r = run(&rules, &store, &Request { sub_aura_slots: true, ..ask(0) }).unwrap();
        let used = ids(&r.build.selections.summons);
        let open = r.open_places.iter().find(|o| o.kind == Place::Summon).map_or(0, |o| o.count);
        assert_eq!((used.len(), open), (3 + more, 3 - more.min(3)), "{more}");
        assert_eq!(used.iter().position(|id| *id == "sun"), Some(2 + more), "{more}");
    }
}

#[test]
fn a_small_inventory_gets_a_team_with_open_places() {
    let (mut store, rules) = setup(0);
    for i in 1..=3 { own(&mut store, Kind::Character, &format!("c{i}"), json!({})); }
    own(&mut store, Kind::Weapon, "w1", json!({}));
    own(&mut store, Kind::Summon, "s3", json!({}));
    own(&mut store, Kind::Summon, "s3", json!({}));
    let r = run(&rules, &store, &ask(0)).unwrap();
    let s = &r.build.selections;
    assert_eq!((ids(&s.characters).len(), ids(&s.weapons), ids(&s.summons)), (3, vec!["w1"], vec!["s3", "s8"]));
    let open = |kind, count| OpenPlaces { kind, count, why: Open::NothingLeft };
    assert_eq!(r.open_places, [open(Place::Character, 2), open(Place::Weapon, 9), open(Place::Summon, 4), open(Place::SubAura, 2)]);
    // Nothing without a name gets out, in any part of the answer.
    assert!(!serde_json::to_string(&r).unwrap().contains("\"id\":\"\""));
    assert!(r.build.reserves.is_empty() && r.build.weapons.len() == 1);
    // Every further usable copy goes in, and is worth at least as much.
    let mut last = r.build.priority.clone();
    for (n, (kind, id)) in [(Kind::Weapon, "w2"), (Kind::Weapon, "w2"), (Kind::Summon, "s1"), (Kind::Summon, "s7"), (Kind::Character, "c4"), (Kind::Weapon, "w5")].into_iter().enumerate() {
        own(&mut store, kind, id, json!({}));
        let r = run(&rules, &store, &ask(0)).unwrap();
        assert!(r.build.priority >= last, "{n}");
        assert!(r.assets.iter().all(|a| matches!(a.outcome, Outcome::Selected { .. } | Outcome::SpareSummon)), "{n}");
        last = r.build.priority.clone();
    }
    // The slots for sub auras are only open once the others are filled.
    let r = run(&rules, &store, &ask(0)).unwrap();
    let e = r.build.evaluation.as_ref().unwrap();
    assert_eq!(e.notices.iter().find(|n| n.code == N::SubAuraSlotsEmpty).unwrap().value, Some(2.));
}

/// Every usable weapon below its highest uncap: never more ATK, never more skills than unlocked by
/// then, and every effect of it carries the skill it comes from.
#[test]
#[ignore = "needs a game pack of version 9 in SIERO_PACK9"]
fn weapons_below_their_highest_uncap_have_what_the_pack_lists_there() {
    let db = Connection::open_with_flags(std::env::var("SIERO_PACK9").unwrap(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let rules = Rules::load(&db).unwrap();
    let mut seen = [0; 2];
    for (n, stars) in [3u32, 4].into_iter().enumerate() {
        let level = [100, 150][n];
        for element in Element::PLAYABLE {
            for w in crate::engine::load_weapons_at(&db, element, stars).unwrap() {
                if !rules.below_top(Kind::Weapon, &w.id, stars) { continue; }
                seen[n] += 1;
                let (atk, top): (f64, f64) = db.query_row("SELECT e.atk,w.atk_max FROM equipment_stats e JOIN weapons w ON w.id=e.id
                    WHERE e.kind='weapon' AND e.id=?1 AND e.uncap=?2", rusqlite::params![w.id, stars], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
                let slots: u32 = db.query_row("SELECT count(DISTINCT slot) FROM weapon_skills WHERE weapon_id=?1 AND unlock_level<=?2
                    AND lower(coalesce(icon,'')) NOT LIKE '%blank%'", rusqlite::params![w.id, level], |r| r.get(0)).unwrap();
                assert!(w.atk == atk && atk <= top, "{}", w.name);
                // The first skill of Draconic weapons comes from the reviewed values.
                let reviewed = w.series.as_deref().is_some_and(|s| weapon_stages::DRACONIC.contains(&s));
                assert!(w.unread_skills == 0 || reviewed || rules.left_out.contains(&evaluation::Index::weapon_key(&w.id, Some(stars))), "{}", w.name);
                assert!(slots > 0 || w.bonuses.is_empty(), "{}", w.name);
            }
        }
    }
    println!("{seen:?} weapons at 3 and 4 stars");
    // Few weapons with 5 stars are usable at all, so few are at 4.
    assert!(seen[0] > 200 && seen[1] > 30, "{seen:?}");
}

/// w6 as a Celestial dagger: its second skill comes from the reviewed values.
#[test]
fn a_celestial_gives_everyone_its_skill_and_more_to_users_of_its_type() {
    use crate::composition::evaluation::{Domain, Reason as Why, SourceKind, Status};
    let team = |series: &str, specialties: [&str; 6]| {
        let db = game(1);
        db.execute_batch("UPDATE weapons SET series=NULL, weapon_type='dagger', max_uncap=5 WHERE id='w6';
            DELETE FROM weapon_skills WHERE weapon_id='w6' AND slot<>1;
            INSERT INTO weapon_skills(weapon_id,slot,unlock_level,name,icon,description) VALUES ('w6',2,100,'Bond','i','Boost.'),('w6',2,200,'Bond II','i','Boost.');").unwrap();
        db.execute("UPDATE weapons SET series=?1 WHERE id='w6'", [series]).unwrap();
        for (i, s) in specialties.iter().enumerate() {
            db.execute("UPDATE characters SET specialty=?1 WHERE id=?2", [s.to_string(), format!("c{}", i + 1)]).unwrap();
        }
        let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
        enough(&mut store);
        let uid = own(&mut store, Kind::Weapon, "w6", json!({})).uid as u32;
        run(&rules, &store, &Request { required_weapons: vec![uid], ..ask(1) })
    };
    // Any other weapon with an unread skill stays out.
    assert!(team("grand", ["Axe"; 6]).is_err());
    let raw = |r: &Recommendation| r.build.priority[9] as f64;
    let total = |r: &Recommendation, label: &str| r.build.details.iter().find(|d| d.label == label).unwrap().value.unwrap();
    let nobody = team("celestial", ["Axe"; 6]).unwrap();
    let ex = total(&nobody, "EX ATK");
    let elemental = total(&nobody, "Elemental ATK");
    assert_eq!((ex, total(&nobody, "Double attack rate incl. base")), (20., 16.5));
    // What one user gets on top of everyone's: 20% EX ATK and 10% elemental ATK.
    let own = (100. + ex + 20.) / (100. + ex) * (100. + elemental + 10.) / (100. + elemental);
    for (specialties, reached) in [(["Dagger"; 6], 3), (["Axe,Dagger"; 6], 3), (["Axe"; 6], 0)] {
        let r = team("celestial", specialties).unwrap();
        let expected = 1. + (own - 1.) * reached as f64 / 4.;
        assert!((raw(&r) / raw(&nobody) - expected).abs() < 1e-3, "{specialties:?}: {} {expected}", raw(&r) / raw(&nobody));
        assert_eq!(total(&r, "EX ATK"), ex);
        let effects: Vec<_> = r.build.evaluation.as_ref().unwrap().effects.iter()
            .filter(|e| e.source.kind == SourceKind::Weapon && e.source.ability.as_deref() == Some("Bond II")).collect();
        assert_eq!(effects.len(), 13);
        let (atk, rest): (Vec<_>, Vec<_>) = effects.into_iter().filter(|e| !e.conditions.is_empty()).partition(|e| e.domain == Some(Domain::SpecialtyAtk));
        assert_eq!((atk.len(), rest.len()), (2, 5));
        assert!(atk.iter().all(|e| e.recipients.members.len() == reached && (e.status == Status::Active) == (reached > 0)));
        assert!(rest.iter().all(|e| (e.status, e.reason, e.counted) == (Status::Unsupported, Some(Why::RecipientsNotSupported), None)));
        let rows: BTreeSet<_> = r.build.details.iter().filter(|d| d.label.contains(" dagger ")).map(|d| (d.label.as_str(), d.value.unwrap() as i64)).collect();
        assert_eq!(rows, if reached > 0 { [("w6 · dagger elemental atk", 10), ("w6 · dagger ex atk", 20)].into() } else { BTreeSet::new() });
    }
}

/// The search picks the characters before the last equipment swaps, so the finished team looks at them again.
#[test]
fn the_finished_team_gets_a_better_front_character_back() {
    let (mut store, rules) = setup(0);
    enough(&mut store);
    let (snapshot, request) = (store.snapshot().unwrap(), ask(0));
    let assets = rules.resolve_open(rules.catalog.resolve(&snapshot), &request.weapon_skills).unwrap();
    let element = rules.encounter(&request.raid).unwrap();
    let mut pool = collect(&rules, &assets, element, &request);
    let jobs = packages(&rules, &request).unwrap();
    let Ok(Prepared { catalog, mut inventory, jobs, .. }) = prepare(&rules, &mut pool, element, &request, jobs) else { panic!("no team") };
    inventory.jobs = jobs;
    let search = |inv: &Inventory| catalog.build_or_recover(inv, &request.raid, true, request.plan).ok().map(|b| b.0);
    let best = search(&inventory).unwrap();
    let mut raised = 0;
    for c in &best.selections.characters[..3] {
        let mut without = inventory.clone();
        without.front.remove(&c.id);
        without.reserves.remove(&c.id);
        let Some(mut build) = search(&without) else { continue };
        let (before, plan) = (build.priority.clone(), build.strategy.clone());
        catalog.polish(&inventory, &request.raid, true, request.plan, &mut build);
        assert!(build.priority >= before);
        raised += usize::from(build.priority > before);
        // A character who only helps another plan isn't brought back, because ATK of two plans can't be compared.
        let same_plan = plan == best.strategy;
        if before < best.priority && same_plan { assert!(build.priority > before, "{}", c.name); }
    }
    assert!(raised > 0);
}

/// What a piece is worth is what the normal search finds if nothing but the changed setup is owned.
#[test]
fn a_judged_change_ranks_like_a_team_made_of_exactly_that() {
    let (mut store, rules) = setup(0);
    enough(&mut store);
    own(&mut store, Kind::Weapon, "w6", json!({}));
    let low = own(&mut store, Kind::Weapon, "w1", json!({"skill_level": 10})).uid;
    let snapshot = store.snapshot().unwrap();
    let only = |r: &Recommendation, out: Option<(Kind, i64)>, add: Option<(Kind, i64)>, request: &Request| {
        let mut some = snapshot.clone();
        some.copies.retain(|c| add == Some((c.kind, c.uid)) || (out != Some((c.kind, c.uid))
            && (c.kind == Kind::Character || matches!(outcome(&r.assets, c.kind, c.uid), Outcome::Selected { .. }))));
        let found = recommend(&rules, &some, request).unwrap().unwrap();
        (found.build.strategy, found.build.priority)
    };
    let same = |r: &Recommendation, judged: &Judged, found: &(String, Vec<i64>)| {
        let (plan, found) = found;
        if *plan != r.build.strategy {
            let change = judged.change.as_ref().unwrap();
            assert_eq!((judged.result, judged.strategy, change.attack, change.differs.len()), (Verdict::OtherStrategy, Some(plan.as_str()), None, 0));
            return;
        }
        let (old, change) = (&r.build.priority, judged.change.as_ref().unwrap());
        assert_eq!(change.attack, Some(super::super::worth::tenth(100. * (found[9] as f64 / old[9] as f64 - 1.))));
        assert_eq!(change.hp, super::super::worth::tenth((found[10] - old[10]) as f64 / 100.));
        // Less than 0.05 of what decides counts as the same.
        let decides = (0..11).find(|n| found[*n] != old[*n]);
        let tiny = (decides == Some(9) && change.attack == Some(0.)) || (decides == Some(10) && change.hp == 0.);
        assert_eq!(judged.result, match found.cmp(old) { _ if tiny => Verdict::Same, std::cmp::Ordering::Less => Verdict::Weaker, std::cmp::Ordering::Equal => Verdict::Same, _ => Verdict::Stronger });
        assert!(change.totals.iter().all(|t| t.from != t.to));
    };
    let at = |r: &Recommendation, kind: Kind, n: usize| r.assets.iter().find(|a| a.asset.candidate.kind == kind
        && matches!(a.outcome, Outcome::Selected { position, .. } if position == n)).unwrap().asset.candidate.uid;
    for progression in [Progression::Obtainable, Progression::Current] {
        let request = Request { progression, ..ask(0) };
        let r = recommend(&rules, &snapshot, &request).unwrap().unwrap();
        assert_eq!((r.worth.weapons.len(), r.worth.summons.len()), (10, r.build.selections.summons.len() - 1));
        let mut compared = 0;
        for (n, w) in &r.worth.weapons {
            let uid = at(&r, Kind::Weapon, *n);
            assert_eq!(w.without.is_none(), *n == 0);
            if let Some(j) = &w.without { same(&r, j, &only(&r, Some((Kind::Weapon, uid)), None, &request)); }
            for a in &w.alternatives {
                assert_ne!(a.item_id, r.build.selections.weapons[*n].id);
                same(&r, &a.judged, &only(&r, Some((Kind::Weapon, uid)), Some((Kind::Weapon, a.uid.parse().unwrap())), &request));
                compared += 1;
            }
            assert!(w.alternatives.iter().all(|a| a.judged.result != Verdict::Stronger));
            // Only the copy with a confirmed lower skill level has another state to judge.
            assert_eq!(w.upgrade.is_some(), uid == low);
            if let Some(u) = &w.upgrade {
                let counted = progression == Progression::Obtainable;
                let other = Request { progression: if counted { Progression::Current } else { Progression::Obtainable }, ..ask(0) };
                assert_eq!((u.from, u.to), (Stage { uncap: 4, level: Some(150), skill_level: Some(10) }, Stage { uncap: 4, level: Some(150), skill_level: Some(15) }));
                same(&r, &Judged { result: u.result.unwrap(), strategy: None, change: u.change.clone() }, &only(&r, None, None, &other));
                assert_eq!((u.counted, u.result.unwrap()), (counted, if counted { Verdict::Weaker } else { Verdict::Stronger }));
            }
        }
        for (n, s) in &r.worth.summons {
            let uid = at(&r, Kind::Summon, *n);
            assert_eq!(s.without.is_none(), *n == 0);
            if let Some(j) = &s.without { same(&r, j, &only(&r, Some((Kind::Summon, uid)), None, &request)); }
            // With another main summon the search could still choose a better one of the rest.
            for a in s.alternatives.iter().filter(|_| *n > 0) {
                same(&r, &a.judged, &only(&r, Some((Kind::Summon, uid)), Some((Kind::Summon, a.uid.parse().unwrap())), &request));
                compared += 1;
            }
        }
        // Reserves of the team stay out of the front row, so an alternative is never one of them.
        assert_eq!(r.worth.characters.len(), 3);
        for (n, w) in &r.worth.characters {
            assert!(w.compared >= w.alternatives.len());
            for a in &w.alternatives {
                assert!(r.build.selections.characters.iter().all(|c| c.id != a.item_id && c.name != a.name));
                assert!(a.tools.is_some() && a.judged.result != Verdict::Stronger);
                same(&r, &a.judged, &only(&r, Some((Kind::Character, at(&r, Kind::Character, *n))), Some((Kind::Character, a.uid.parse().unwrap())), &request));
            }
        }
        assert!(compared > 10);
        assert!(progression == Progression::Current || r.worth.weapons.values().any(|w| w.upgrade.is_some()));
    }
}

/// Reproduces the finding of an independent review: a required copy was listed with replacements.
#[test]
fn a_required_copy_has_no_alternatives_that_can_be_used() {
    let (mut store, rules) = setup(1);
    enough(&mut store);
    let free = run(&rules, &store, &ask(1)).unwrap();
    assert!(free.worth.weapons.values().all(|w| !w.required && w.if_not_required.is_empty()));
    let mut shown = 0;
    for uid in 1..=10 {
        let r = run(&rules, &store, &Request { required_weapons: vec![uid], ..ask(1) }).unwrap();
        for (n, pick) in r.build.selections.weapons.iter().enumerate() {
            let w = &r.worth.weapons[&n];
            assert_eq!(w.required, pick.copy_uid == Some(uid), "{uid}: place {n}");
            assert!(if w.required { w.alternatives.is_empty() } else { w.if_not_required.is_empty() }, "{uid}: place {n}");
            // Nobody may take the required copy away from its place to use it elsewhere either.
            assert!(w.alternatives.iter().chain(&w.if_not_required).all(|a| a.uid != uid.to_string()));
            shown += w.if_not_required.len();
        }
        assert!(r.worth.summons.values().all(|s| !s.required && s.if_not_required.is_empty()));
    }
    // More weapons than places, so there is something to replace it with.
    own(&mut store, Kind::Weapon, "w5", json!({}));
    for _ in 0..2 { own(&mut store, Kind::Weapon, "w1", json!({})); }
    let uid = free.build.selections.weapons[9].copy_uid.unwrap();
    let r = run(&rules, &store, &Request { required_weapons: vec![uid], ..ask(1) }).unwrap();
    shown += r.worth.weapons.values().map(|w| w.if_not_required.len()).sum::<usize>();
    assert!(shown > 0, "no case has a hypothetical replacement");
}

#[test]
fn a_drawback_nobody_stated_is_said_everywhere_and_changes_no_choice() {
    use crate::composition::evaluation::{AssetGap, Coverage, NoticeCode};
    use crate::composition::worth::Drawback;
    let team = |series: &str, required: bool| {
        let db = game(1);
        db.execute("UPDATE weapons SET series=?1 WHERE id IN ('w1','w2')", [series]).unwrap();
        let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
        enough(&mut store);
        for _ in 0..4 { own(&mut store, Kind::Weapon, "w3", json!({})); }
        run(&rules, &store, &Request { required_weapons: if required { vec![1, 3] } else { vec![] }, ..ask(1) }).unwrap()
    };
    for required in [false, true] {
        let (plain, odious) = (team("grand", required), team("odious", required));
        assert_eq!((&plain.build.priority, ids(&plain.build.selections.weapons)), (&odious.build.priority, ids(&odious.build.selections.weapons)));
        let affected: Vec<usize> = ids(&odious.build.selections.weapons).iter().enumerate().filter(|(_, id)| ["w1", "w2"].contains(id)).map(|(n, _)| n).collect();
        let notices = |r: &Recommendation| r.build.evaluation.as_ref().unwrap().notices.iter().filter(|n| n.code == NoticeCode::CopyDrawbackNotStated)
            .map(|n| n.subjects.iter().filter_map(|s| s.position).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert!(notices(&plain).is_empty());
        assert_eq!(notices(&odious), if affected.is_empty() { vec![] } else { vec![affected.clone()] }, "one notice for all of them");
        let v = odious.build.evaluation.as_ref().unwrap();
        let mut alternatives = 0;
        for (n, w) in &odious.worth.weapons {
            let piece = v.assets.iter().find(|a| a.kind == SourceKind::Weapon && a.position == Some(*n)).unwrap();
            let has = affected.contains(n);
            assert_eq!((w.drawbacks.as_slice(), piece.gaps.contains(&AssetGap::CopyDrawbackNotStated)), (if has { &[Drawback::CopyDrawbackNotStated][..] } else { &[] }, has));
            if has { assert_ne!(piece.coverage, Coverage::NoKnownGaps); }
            for a in w.alternatives.iter().chain(&w.if_not_required) {
                let has = ["w1", "w2"].contains(&a.item_id.as_str());
                assert_eq!(!a.drawbacks.is_empty(), has, "{}", a.item_id);
                alternatives += usize::from(has);
            }
        }
        if required { assert!(!affected.is_empty()); } else { assert!(alternatives > 0 || !affected.is_empty()); }
    }
}

/// The request of the independent review of 26 December, in its original order: nine required copies and
/// a free dagger, #11, that beats spear #1. With the catalog `efaa9e52`, `238f13b` offered it for exchange:
/// 11,758,503 to 12,119,881 ATK (+3.1%) and 201% to 215% HP. A corrected catalog may change the numbers.
/// The recovered text lists seven spears. Only eight make dagger #11 exist, and give those numbers.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn the_reviewed_required_spears_are_never_offered_for_exchange() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
    for id in ["3040107000", "3040340000", "3040009000", "3040025000", "3040074000"] { own(&mut store, Kind::Character, id, json!({})); }
    for id in ["1040203800"; 8].into_iter().chain(["1040101400", "1040610900"]) { own(&mut store, Kind::Weapon, id, json!({})); }
    for id in ["2040043000", "2040072000", "2040168000", "2040219000", "2040035000"] { own(&mut store, Kind::Summon, id, json!({})); }
    own(&mut store, Kind::Weapon, "1040101400", json!({}));
    let with = |required: &[u32]| run(&rules, &store, &serde_json::from_value(json!({
        "raid": "leviathan-mare-omega-impossible", "plan": "normal", "progression": "current",
        "jobs": [{"id": "130301_wa", "skills": []}], "unlocked": ["130301_wa:Aether Blast III"],
        "support": {"id": "2040013000", "uncap": 4}, "sub_aura_slots": false, "required_weapons": required,
    })).unwrap()).unwrap();
    let grid = |r: &Recommendation| r.build.selections.weapons.iter().map(|w| w.copy_uid.unwrap()).collect::<Vec<_>>();
    let required = [1, 2, 3, 4, 5, 6, 7, 8, 10];
    let r = with(&required);
    assert_eq!(grid(&r)[0], 9, "the free dagger leads");
    let mut rest = grid(&r)[1..].to_vec();
    rest.sort();
    assert_eq!(rest, required);
    let mut hypothetical = None;
    for (n, uid) in grid(&r).into_iter().enumerate() {
        let w = &r.worth.weapons[&n];
        assert_eq!(w.required, uid != 9, "{uid}");
        if w.required { assert!(w.alternatives.is_empty(), "{uid}"); }
        if uid == 1 { hypothetical = w.if_not_required.iter().find(|a| a.uid == "11"); }
    }
    // What it would gain is still true, and is said as something the request rules out.
    let gain = &hypothetical.expect("the dagger is named as ruled out").judged.change.as_ref().unwrap();
    let other = with(&[11, 2, 3, 4, 5, 6, 7, 8, 10]);
    assert!(!grid(&other).contains(&1));
    let (before, after) = (&r.build.priority, &other.build.priority);
    assert!((gain.attack.unwrap() - (after[9] as f64 / before[9] as f64 - 1.) * 100.).abs() < 0.06);
    assert!((gain.hp - (after[10] - before[10]) as f64 / 100.).abs() < 0.06);
}

/// The three ranking corrections in a catalog that has them. See docs/ranking-corrections.md.
#[test]
#[ignore = "needs a game pack with the ranking corrections in SIERO_CORRECTED_PACK"]
fn the_corrected_catalog_counts_what_the_sources_say() {
    let db = Connection::open_with_flags(std::env::var_os("SIERO_CORRECTED_PACK").unwrap(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let facts = real_facts(&db);
    let skill = |source: &str| facts.actors[source.split(':').next().unwrap()].skills.iter().find(|s| s.source == source).unwrap();
    // "and remove 1 buff", "Remove 1 buff." and "Remove all buffs from all foes."
    for source in ["3040026000:skill:1", "3040024000:skill:2", "3040414000:skill:3"] { assert!(skill(source).dispel, "{source}"); }
    // Only from a later cast, at a level, from a foe with a status, and one that strips the allies too.
    for (id, ix) in [("3040541000", 1), ("3040002000", 1), ("3040241000", 1), ("3040048000", 2)] {
        assert!(facts.actors[id].skills.iter().all(|s| s.source != format!("{id}:skill:{ix}") || !s.dispel), "{id}");
    }
    // Confirmed on the pages of these raids, and nothing is said about the ones without debuff checks.
    for id in ["atum-impossible", "yggdrasil-arbos-omega-impossible"] {
        assert!(facts.raids[id].is_immune("petrified") && !facts.raids[id].is_immune("blind") && !facts.raids[id].is_immune("def down"), "{id}");
    }
    assert!(facts.raids.iter().all(|(id, r)| r.immune == 0 || r.debuffs.is_some() || r.window.is_some() || panic!("{id}")));
    // Chichiri, Ami and Koku keep what they have without the Fate Episode.
    for (source, debuffs, later) in [("3040525000:skill:3", vec![], vec!["petrified"]), ("3040528000:skill:1", vec!["def down"], vec!["da down", "ta down"]),
        ("3040571000:skill:2", vec!["atk down", "def down"], vec!["debuff res. down"])] {
        assert_eq!((&skill(source).debuffs[..], &skill(source).unproven[..]), (&debuffs.iter().map(|d: &&str| d.to_string()).collect::<Vec<_>>()[..], &later.iter().map(|d| d.to_string()).collect::<Vec<_>>()[..]), "{source}");
    }
}
