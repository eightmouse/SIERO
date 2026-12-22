use super::*;
use crate::composition::assumptions::{Gap, POLICY};
use crate::inventory::{Change, Copy as Owned, Items, Store};
use serde_json::{json, Value};

const ELEMENTS: [(&str, &str, &str, &str); 6] = [
    ("fire", "wind", "tiamat-aura-omega-impossible", "Fire"),
    ("water", "fire", "atum-impossible", "Water"),
    ("earth", "water", "leviathan-mare-omega-impossible", "Earth"),
    ("wind", "earth", "yggdrasil-arbos-omega-impossible", "Wind"),
    ("light", "dark", "celeste-ater-omega-impossible", "Light"),
    ("dark", "light", "luminiera-credo-omega-impossible", "Dark"),
];

/// Seven characters c1 to c7, where c7 can transcend. Weapons w1 to w6 with one curve each, and k
/// with selectable skills. Summons s1 to s8, and x with a main aura that needs something.
fn game(n: usize) -> Connection {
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

fn setup(n: usize) -> (Store, Rules) {
    let db = game(n);
    (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap())
}

fn own(store: &mut Store, kind: Kind, id: &str, changes: Value) -> Owned {
    let held = store.snapshot().unwrap().copies.iter().filter(|c| c.kind == kind && c.item_id == id).count();
    let row = store.add(kind, id, held as u32).unwrap().row;
    if changes == json!({}) { return row; }
    store.update(kind, row.uid, row.revision, Change::from_json(&changes).unwrap()).unwrap()
}

/// Enough for one team: c1 to c6, two copies each of w1 to w5, and s1 to s7.
fn enough(store: &mut Store) {
    for i in 1..=6 { own(store, Kind::Character, &format!("c{i}"), json!({})); }
    for i in 0..10 { own(store, Kind::Weapon, &format!("w{}", i / 2 + 1), json!({})); }
    for i in 1..=7 { own(store, Kind::Summon, &format!("s{i}"), json!({})); }
}

fn ask(n: usize) -> Request {
    Request {
        raid: ELEMENTS[n].2.into(), plan: Plan::Auto, progression: Progression::Obtainable,
        jobs: vec![Job { id: "j".into(), skills: vec!["J1".into()] }],
        unlocked: ["j:0", "j:1"].map(String::from).into(), sub_aura_slots: true,
        support: Some(Support { id: "s8".into(), uncap: 4 }), required_weapons: vec![],
    }
}

fn run(rules: &Rules, store: &Store, request: &Request) -> std::result::Result<Box<Recommendation>, Box<Refusal>> {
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
        assert_eq!(r.build.selections.summons.len(), 8);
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
    // Transcended: no profile, not even the 5 star one.
    for stage in [json!("started"), json!(3), json!(5)] {
        let row = store.snapshot().unwrap().copies.into_iter().find(|c| c.item_id == "c7").unwrap();
        store.update(Kind::Character, c7.uid, row.revision, Change::from_json(&json!({"uncap": 5, "transcendence": stage})).unwrap()).unwrap();
        let r = run(&rules, &store, &ask(0)).unwrap();
        assert_eq!(outcome(&r.assets, Kind::Character, c7.uid), Outcome::Unusable);
        assert!(!ids(&r.build.selections.characters).contains(&"c7"));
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
    assert_eq!(refuse(&|r| r.support.as_mut().unwrap().uncap = 3), Reason::SupportUncap(4));
    // Its only main effect isn't stated on its own.
    assert_eq!(refuse(&|r| r.support.as_mut().unwrap().id = "x".into()), Reason::SupportAura);
    assert_eq!(refuse(&|r| r.required_weapons = vec![99]), Reason::RequiredWeapon(99));
    assert_eq!(refuse(&|r| r.required_weapons = vec![1, 1]), Reason::RequiredWeapon(1));
    assert_eq!(refuse(&|r| r.raid = "other".into()), Reason::UnsupportedEncounter);
    // A class that can't hold any owned weapon.
    let bow = |r: &mut Request| { r.jobs = vec![Job { id: "bow".into(), skills: vec![] }]; r.unlocked.insert("bow:0".into()); };
    assert!(matches!(refuse(&bow), Reason::NoTeam(why) if why[0].0 == "bow"));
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
    // Open slots, but only one summon left for them.
    let last = store.snapshot().unwrap().copies.into_iter().rfind(|c| c.kind == Kind::Summon).unwrap();
    store.remove(last.kind, last.uid, last.revision).unwrap();
    assert_eq!(run(&rules, &store, &ask(3)).unwrap().build.selections.summons.len(), 7);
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
    let short = Reason::TooFew { kind: Kind::Weapon, usable: 9, needed: 10 };
    let no = run(&rules, &store, &ask(0)).unwrap_err();
    assert_eq!((&no.reason, outcome(&no.assets, Kind::Weapon, k.uid)), (&short, Outcome::Unusable));
    assert!(!no.assets.iter().any(|a| matches!(a.outcome, Outcome::Selected { .. })));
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
    assert_eq!(refused(&rules, &store, &ask(1)), Reason::TooFew { kind: Kind::Character, usable: 0, needed: 5 });
    enough(&mut store);
    let remove = |store: &mut Store, kind: Kind, id: &str| {
        let row = store.snapshot().unwrap().copies.into_iter().find(|c| c.kind == kind && c.item_id == id).unwrap();
        store.remove(kind, row.uid, row.revision).unwrap();
        row.uid
    };
    for id in ["s1", "s2"] { remove(&mut store, Kind::Summon, id); }
    let uid = remove(&mut store, Kind::Summon, "s3");
    assert_eq!(refused(&rules, &store, &ask(1)), Reason::TooFew { kind: Kind::Summon, usable: 4, needed: 5 });
    store.restore(Kind::Summon, uid).unwrap();
    assert!(run(&rules, &store, &ask(1)).is_ok());
    // Five characters remain, but only two of them have a tool the engine reads.
    remove(&mut store, Kind::Character, "c3");
    assert!(matches!(refused(&rules, &store, &ask(1)), Reason::NoTeam(why) if why[0].1.contains("three eligible characters")));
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

fn pack() -> Connection {
    Connection::open_with_flags(std::env::var_os("SIERO_PACK").unwrap(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

/// The facts the search would see for one owned character.
fn seen_by_search(rules: &Rules, db: &Connection, id: &str, changes: Value, progression: Progression) -> Option<Actor> {
    let mut store = Store::temporary(Items::load(db).unwrap()).unwrap();
    own(&mut store, Kind::Character, id, changes);
    let assets = rules.resolve(rules.catalog.resolve(&store.snapshot().unwrap())).unwrap();
    let element = rules.element(Kind::Character, id).unwrap();
    let raid = ELEMENTS.iter().find(|e| serde_json::to_value(element).unwrap() == e.0).unwrap().2;
    let pool = collect(rules, &assets, element, progression);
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
        for changes in beyond.into_iter().chain([json!({"level": 130})]) {
            for progression in [Current, Obtainable] {
                assert!(seen_by_search(&rules, &db, id, changes.clone(), progression).is_none(), "{id} {changes}");
            }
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
