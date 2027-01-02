use super::super::tests::{armory, ask, enough, own, pack, real, run, setup, setup_with, ELEMENTS};
use super::*;
use crate::composition::personal::reply::Reply;
use crate::inventory::{Items, Store};
use serde_json::{json, Value};

fn unlocked(ids: &[&str]) -> Stated { Stated { unlocked: ids.iter().map(|i| i.to_string()).collect(), ..Stated::default() } }
fn locked(ids: &[&str]) -> Stated { Stated { locked: ids.iter().map(|i| i.to_string()).collect(), ..Stated::default() } }
fn wish(n: usize) -> Wish {
    let lend = |id: &str| Support { id: id.into(), uncap: 4 };
    Wish {
        class_equipment: None,
        raid: ELEMENTS[n].2.into(), plan: Plan::Auto, progression: Progression::Obtainable,
        available: Available {
            classes: unlocked(&["j", "bow"]), skills: unlocked(&["j:1"]),
            supports: Some(vec![lend("s3"), lend("s8")]),
        },
        sub_aura_slots: Some(true), class: None, skills: None, support: None, required_weapons: vec![], weapon_skills: BTreeMap::new(),
    }
}
fn answer(rules: &Rules, store: &Store, wish: &Wish) -> Answer {
    recommend(rules, &store.snapshot().unwrap(), wish).unwrap()
}
fn reason(rules: &Rules, store: &Store, wish: &Wish) -> Reason {
    answer(rules, store, wish).result.map(|r| r.build.front.clone()).unwrap_err().reason
}

#[test]
fn an_automatic_team_is_the_answer_to_its_own_request() {
    let (mut store, rules) = setup(0);
    enough(&mut store);
    let a = answer(&rules, &store, &wish(0));
    // The bow class has no weapon to hold, J1 adds hits, and s8 lends the larger aura.
    assert_eq!(a.request.jobs, [Job { id: "j".into(), skills: vec!["J1".into()] }]);
    assert_eq!(a.request.support, Some(Support { id: "s8".into(), uncap: 4 }));
    let found = a.result.unwrap();
    let again = run(&rules, &store, &a.request).unwrap();
    assert_eq!((&found.build, &found.identity), (&again.build, &again.identity));
    assert_eq!(found.build, run(&rules, &store, &ask(0)).unwrap().build);
    assert_eq!((a.compared.supports_searched, a.compared.left_out), (2, false));
}

#[test]
fn only_what_is_available_is_used() {
    let (mut store, rules) = setup(1);
    enough(&mut store);
    let mut w = wish(1);
    w.available.skills = locked(&["j:1"]);
    let a = answer(&rules, &store, &w);
    assert!(a.request.jobs[0].skills.is_empty() && !a.request.unlocked.contains("j:1") && a.result.is_ok());
    // A choice doesn't stand for an unlock.
    w.class = Some("j".into());
    w.skills = Some(vec!["J1".into()]);
    let gap = vec![("j".to_string(), vec![JobGap::UnlockNotConfirmed("j:1".into())])];
    assert_eq!(reason(&rules, &store, &w), Reason::Classes(gap));
    w.available.skills = unlocked(&["j:1"]);
    assert!(answer(&rules, &store, &w).result.is_ok());
    let mut w = wish(1);
    w.available.supports.as_mut().unwrap().truncate(1);
    assert_eq!(answer(&rules, &store, &w).request.support.unwrap().id, "s3");
    w.support = Some(Support { id: "s8".into(), uncap: 4 });
    assert_eq!(answer(&rules, &store, &w).request.support.unwrap().id, "s8");
}

#[test]
fn missing_statements_are_refused_by_name() {
    let (mut store, rules) = setup(2);
    enough(&mut store);
    let refuse = |change: &dyn Fn(&mut Wish)| { let mut w = wish(2); change(&mut w); reason(&rules, &store, &w) };
    assert_eq!(refuse(&|w| w.available.classes = locked(&["j", "bow"])), Reason::NoClassGiven);
    assert_eq!(refuse(&|w| w.available.supports.as_mut().unwrap().clear()), Reason::NoSupportGiven);
    assert_eq!(refuse(&|w| w.available.supports = Some(vec![Support { id: "s8".into(), uncap: 3 }])), Reason::SupportUncap(vec![4]));
    assert_eq!(refuse(&|w| w.raid = "other".into()), Reason::UnsupportedEncounter);
    assert_eq!(refuse(&|w| w.required_weapons = vec![99]), Reason::RequiredWeapon(99));
    let unlocked = JobGap::UnlockNotConfirmed("bow:0".into());
    assert_eq!(refuse(&|w| { w.available.classes.locked.insert("bow".into()); w.class = Some("bow".into()); }), Reason::Classes(vec![("bow".into(), vec![unlocked])]));
    assert!(matches!(refuse(&|w| { w.available.classes.locked.insert("j".into()); }), Reason::NoTeam(why) if why[0].why == Shortfall::Equipment));
    let (empty, rules) = setup(2);
    assert_eq!(reason(&rules, &empty, &wish(2)), Reason::TooFew { kind: Kind::Character, usable: 0, needed: 3 });
}

#[test]
fn the_app_gets_one_answer_with_a_reason_for_every_copy() {
    let (mut store, rules) = setup(3);
    enough(&mut store);
    own(&mut store, Kind::Weapon, "k", json!({}));
    own(&mut store, Kind::Weapon, "w1", json!({"uncap": 3}));
    let mut w = wish(3);
    w.progression = Progression::Current;
    let reply = |w: &Wish| serde_json::to_value(Reply::new(&rules, answer(&rules, &store, w))).unwrap();
    let found = reply(&w);
    assert!(found["refusal"].is_null() && found["team"]["element"] == ELEMENTS[3].0 && found["team"]["selections"]["weapons"].is_array());
    let copies = found["personal"]["copies"].as_array().unwrap();
    assert_eq!(copies.len(), store.snapshot().unwrap().copies.len());
    assert!(copies.iter().all(|c| c["uid"].is_string() && c["outcome"].is_string()));
    let of = |id: &str, outcome: &str| -> Value { copies.iter().find(|c| c["item_id"] == id && c["outcome"] == outcome).unwrap_or_else(|| panic!("{id} {outcome}")).clone() };
    // Its skills can't be stated either. A sword would say `skills_not_stated`.
    assert_eq!(of("k", "unusable")["why"], json!({"unsupported": ["selectable_skills"]}));
    assert!(!of("w1", "no_current_profile")["gaps"].as_array().unwrap().is_empty());
    assert_eq!(copies.iter().filter(|c| c["outcome"] == "selected").count(), 5 + 10 + 5);
    assert_eq!(copies.iter().find(|c| c["outcome"] == "selected").unwrap()["standing"], "assumed");
    w.available.classes = locked(&["j", "bow"]);
    let refused = reply(&w);
    assert!(refused["team"].is_null() && refused["refusal"] == "no_class_given");
}

#[test]
fn choices_list_what_can_be_stated_and_nothing_about_the_account() {
    let (_, rules) = setup(4);
    let c = choices(&rules);
    assert_eq!(c.classes.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["bow", "j"]);
    assert_eq!(c.skills.iter().map(|s| (s.key.as_str(), s.name.as_str(), s.counts)).collect::<Vec<_>>(), [("j:1", "J1", true)]);
    // x has no main aura that counts.
    assert_eq!(c.supports.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8"]);
}

/// Reported by a comparison with every package: a forecast that left out what only equipment
/// gives ruled out a better package, and the answer said nothing was left out.
#[test]
fn a_forecast_is_never_below_a_real_team() {
    let (mut store, rules) = setup(5);
    enough(&mut store);
    let request = ask(5);
    let found = run(&rules, &store, &request).unwrap();
    let assets = rules.resolve(rules.catalog.resolve(&store.snapshot().unwrap())).unwrap();
    let element = rules.encounter(&request.raid).unwrap();
    let mut pool = collect(&rules, &assets, element, &request);
    let Ok(p) = packages(&rules, &request).and_then(|jobs| prepare(&rules, &mut pool, element, &request, jobs)) else { panic!() };
    let raid = &rules.facts.raids[&request.raid];
    let picks = p.catalog.candidates(&p.inventory, raid, true, Some(usize::MAX));
    let front: Vec<_> = found.build.selections.characters[..3].iter().map(|c| *picks.iter().find(|p| p.id == c.id).unwrap()).collect();
    let (_, tools) = p.catalog.package(&p.jobs[0], raid).unwrap();
    let promise = |open| Catalog::promise(raid, front.clone().try_into().ok().unwrap(), tools, Plan::Auto, open, 0).unwrap();
    let closed = Route { attack: true, charge: false, double: false };
    assert!(promise(closed)[..] >= found.build.priority[..9]);
    // Whether equipment supports the strategy is only known after a search.
    assert_eq!(promise(closed)[5], 1);
}

#[test]
fn stated_skills_never_move_to_another_item() {
    let (mut store, rules) = setup(0);
    enough(&mut store);
    let copy = store.snapshot().unwrap().copies.into_iter().find(|c| c.kind == Kind::Weapon).unwrap();
    let uid = u32::try_from(copy.uid).unwrap();
    let plain = answer(&rules, &store, &wish(0)).result.unwrap().build;
    let mut w = wish(0);
    let stated = |id: &str| StatedSkills { item_id: id.into(), skills: [(2, "a1".to_string())].into() };
    // The UID belongs to another item now, and 9999 to none.
    w.weapon_skills = [(uid, stated("k")), (9999, stated("k"))].into();
    let a = answer(&rules, &store, &w);
    assert_eq!((a.ignored_weapon_skills.clone(), a.request.weapon_skills.len()), (vec![uid, 9999], 0));
    assert_eq!(a.result.unwrap().build, plain);
    // On the right copy they are used, and this weapon has none to state.
    w.weapon_skills = [(uid, stated(&copy.item_id))].into();
    assert_eq!(reason(&rules, &store, &w), Reason::WeaponSkills(uid));
}

#[test]
fn a_sword_without_stated_skills_stays_out_only_for_another_reason() {
    let (mut store, rules) = armory();
    enough(&mut store);
    let fire = ELEMENTS.iter().position(|e| e.0 == "fire").unwrap();
    let mut add = |changes| u32::try_from(own(&mut store, Kind::Weapon, "1040011900", changes).uid).unwrap();
    let (full, low, odd) = (add(json!({})), add(json!({"uncap": 4})), add(json!({"skill_level": 17})));
    let ask = |progression, stated: &[(u32, &[(u32, &str)])]| {
        let weapon_skills = stated.iter().map(|(uid, s)| (*uid, StatedSkills {
            item_id: "1040011900".into(), skills: s.iter().map(|(slot, key)| (*slot, key.to_string())).collect(),
        })).collect();
        let w = Wish { progression, weapon_skills, ..wish(fire) };
        let reply = serde_json::to_value(Reply::new(&rules, answer(&rules, &store, &w))).unwrap();
        move |uid: u32| {
            let copies = reply["personal"]["copies"].as_array().unwrap();
            let copy = copies.iter().find(|c| c["kind"] == "weapon" && c["uid"] == uid.to_string()).unwrap();
            (copy["outcome"].as_str().unwrap().to_string(), copy.get("why").or(copy.get("gaps")).cloned().unwrap_or_default())
        }
    };
    let no_values = ("no_current_profile".to_string(), json!([{"no_values_at_uncap": 4}]));
    let now = ask(Progression::Current, &[]);
    assert_eq!((now(full).0.as_str(), now(low)), ("selected", no_values.clone()));
    // At skill level 17 it counts as at 15, so the full copy is better.
    assert_eq!(now(odd).0, "not_chosen");
    // Some of the skills, or all of them, make no difference to the uncap.
    for some in [&[(1, "a1")][..], &[(1, "a1"), (2, "a4"), (3, "a2")]] {
        assert_eq!(ask(Progression::Current, &[(low, some)])(low), no_values);
    }
    assert_eq!(ask(Progression::Current, &[(full, &[(1, "a1")])])(full).0, "selected");
    // Raised to five stars, the lower copy works too.
    assert!(["selected", "not_chosen"].contains(&ask(Progression::Obtainable, &[])(low).0.as_str()));
}

#[test]
fn without_any_statement_everything_is_considered_and_named() {
    let (mut store, rules) = setup(0);
    enough(&mut store);
    let a = answer(&rules, &store, &Wish { available: Available::default(), ..wish(0) });
    // The same team as with everything marked, and nothing passes for unlocked.
    let used = |a: &Answer| { let p = a.package.clone().unwrap(); (p.class.unlock, p.skills.into_iter().map(|s| (s.key, s.name, s.unlock)).collect::<Vec<_>>()) };
    let skill = |unlock| vec![("j:1".to_string(), "J1".to_string(), unlock)];
    let marked = answer(&rules, &store, &wish(0));
    assert_eq!(a.request.jobs, [Job { id: "j".into(), skills: vec!["J1".into()] }]);
    assert_eq!(used(&a), (Unlock::NotConfirmed, skill(Unlock::NotConfirmed)));
    assert_eq!(used(&marked), (Unlock::Confirmed, skill(Unlock::Confirmed)));
    assert_eq!(a.result.as_ref().unwrap().build, marked.result.unwrap().build);
    // The support summons that work too, without the chosen one.
    let chosen = a.request.support.clone().unwrap();
    assert!(a.other_supports.iter().any(|s| s.id == "s3") && !a.other_supports.contains(&chosen));
    // One answer never takes anything else away.
    let with = |available| answer(&rules, &store, &Wish { available, ..wish(0) });
    let bow = with(Available { classes: unlocked(&["bow"]), ..Available::default() });
    assert_eq!((bow.request.jobs, used(&a).0), (a.request.jobs.clone(), Unlock::NotConfirmed));
    let class = with(Available { classes: unlocked(&["j"]), ..Available::default() });
    assert_eq!(used(&class), (Unlock::Confirmed, skill(Unlock::NotConfirmed)));
    // What the player doesn't have is never used.
    let without = with(Available { skills: locked(&["j:1"]), ..Available::default() });
    assert_eq!(used(&without), (Unlock::NotConfirmed, vec![]));
    let slots = |sub_aura_slots| { let a = answer(&rules, &store, &Wish { sub_aura_slots, ..wish(0) }); (a.request.sub_aura_slots, a.sub_aura_slots_stated) };
    assert_eq!([slots(None), slots(Some(false)), slots(Some(true))], [(false, false), (false, true), (true, true)]);
    let reply = serde_json::to_value(Reply::new(&rules, a)).unwrap();
    assert_eq!((&reply["personal"]["support"]["origin"], &reply["personal"]["support"]["id"]), (&json!("borrowed"), &json!("s8")));
}

#[test]
fn open_places_say_what_the_player_can_do_about_the_rest() {
    let (mut store, rules) = setup(0);
    for i in 1..=3 { own(&mut store, Kind::Character, &format!("c{i}"), json!({})); }
    // Usable, usable, no values below the highest uncap, a missing uncap, and skills SIERO can't use.
    for (id, changes) in [("w1", json!({})), ("w1", json!({})), ("w2", json!({"uncap": 3})), ("w3", json!({"level": 100})), ("k", json!({}))] {
        own(&mut store, Kind::Weapon, id, changes);
    }
    for _ in 0..3 { own(&mut store, Kind::Summon, "s3", json!({})); }
    let mut w = Wish { progression: Progression::Current, ..wish(0) };
    let reply = |w: &Wish| serde_json::to_value(Reply::new(&rules, answer(&rules, &store, w))).unwrap();
    let place = |kind: &str, count: u32, to_settle: u32, not_supported: u32, spare: u32|
        json!({"kind": kind, "count": count, "why": "nothing_left", "to_settle": to_settle, "not_supported": not_supported, "spare": spare, "equip_limit": 0});
    assert_eq!(reply(&w)["personal"]["open_places"], json!([place("character", 2, 0, 0, 0), place("weapon", 8, 1, 2, 0), place("summon", 4, 0, 0, 2), place("sub_aura", 2, 0, 0, 2)]));
    // With the sub places full, `x` is left over: its sub aura is unread, which isn't the same as useless.
    let full = store.snapshot().unwrap().copies.into_iter().filter(|c| c.kind == Kind::Summon && c.item_id == "s3").nth(1).unwrap();
    store.remove(full.kind, full.uid, full.revision).unwrap();
    for id in ["s1", "s2", "s4", "s5", "x"] { own(&mut store, Kind::Summon, id, json!({})); }
    assert_eq!(serde_json::to_value(Reply::new(&rules, answer(&rules, &store, &w))).unwrap()["personal"]["open_places"][2],
        json!({"kind": "sub_aura", "count": 2, "why": "none_helps", "to_settle": 0, "not_supported": 1, "spare": 1, "equip_limit": 0}));
    let reply = |w: &Wish| serde_json::to_value(Reply::new(&rules, answer(&rules, &store, w))).unwrap();
    // A refusal repeats exactly, also the part nobody chose.
    w.available = Available { classes: locked(&["j", "bow"]), ..Available::default() };
    let first = reply(&w);
    assert!(first["team"].is_null());
    for _ in 0..5 { assert_eq!(reply(&w), first); }
}

#[test]
fn an_unlocked_twin_wins_and_a_locked_class_takes_its_skills_along() {
    let (_, mut rules) = setup(0);
    let j = rules.facts.classes["j"].clone();
    let mut twin = j.clone();
    twin.own[0].source = "k:0".into();
    rules.facts.classes.insert("k".into(), twin);
    let offer = |available| {
        let w = Wish { available, ..wish(0) };
        let considered = Considered::new(&rules, &w);
        let mut list = offers(&rules, &w, &rules.facts.raids[&w.raid], &considered, None);
        list.retain(|p| !p.job.skills.is_empty());
        (list[0].job.id.clone(), list[0].others.clone(), considered.unlocked)
    };
    assert_eq!(offer(Available::default()).0, "j");
    assert_eq!(offer(Available { classes: unlocked(&["k"]), ..Available::default() }).0, "k");
    assert_eq!(offer(Available { classes: unlocked(&["k"]), ..Available::default() }).1, ["j"]);
    let (id, others, left) = offer(Available { classes: locked(&["k"]), ..Available::default() });
    assert_eq!((id.as_str(), others.len(), left.contains("k:0"), left.contains("j:0")), ("j", 0, false, true));
}

/// Every summon of the game's own catalog: whether it can be borrowed, and that an owned one still can
/// be used.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn only_summons_that_friends_can_lend_are_borrowed() {
    use crate::composition::lending::{lending, Lending, CHECKED, NEVER, RIVALS};
    let db = rusqlite::Connection::open_with_flags(std::env::var_os("SIERO_PACK").unwrap(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let rules = Rules::load(&db).unwrap();
    // The list names summons of this catalog.
    for (id, name) in NEVER.iter().chain(&CHECKED) {
        let real: String = db.query_row("SELECT name FROM summons WHERE id=?1 AND rarity='SSR'", [id], |r| r.get(0)).unwrap();
        assert!(name.starts_with(&real), "{id} {name} {real}");
    }
    let listed = choices(&rules).supports;
    assert!(listed.iter().all(|s| s.lending == lending(&s.id) && s.lending != Lending::Never));
    let offered = |state| listed.iter().filter(|s| s.lending == state).count();
    println!("{} checked, {} not checked", offered(Lending::Checked), offered(Lending::NotChecked));
    for (element, raid) in [("fire", "tiamat-aura-omega-impossible"), ("water", "atum-impossible"), ("earth", "leviathan-mare-omega-impossible"),
        ("wind", "yggdrasil-arbos-omega-impossible"), ("light", "celeste-ater-omega-impossible"), ("dark", "luminiera-credo-omega-impossible")]
    {
        let of: Element = serde_json::from_value(json!(element)).unwrap();
        let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
        for (kind, table) in [(Kind::Character, "characters"), (Kind::Weapon, "weapons")] {
            let mut query = db.prepare(&format!("SELECT id FROM {table} WHERE rarity='SSR' AND element=?1 AND max_uncap<6 ORDER BY id LIMIT 60")).unwrap();
            for id in query.query_map([element], |r| r.get::<_, String>(0)).unwrap() { store.add(kind, &id.unwrap(), 0).unwrap(); }
        }
        // Owned, the restricted ones are main or sub summons like any other.
        for (id, _) in &NEVER { store.add(Kind::Summon, id, 0).unwrap(); }
        let restricted: Vec<_> = NEVER.iter().filter(|s| rules.catalog_element(Kind::Summon, s.0) == Some(of)).collect();
        let wish: Wish = serde_json::from_value(json!({"raid": raid, "plan": "auto", "progression": "current", "available": {}, "sub_aura_slots": true})).unwrap();
        let a = recommend(&rules, &store.snapshot().unwrap(), &wish).unwrap();
        assert!(a.other_supports.iter().all(|s| lending(&s.id) == Lending::Checked));
        if let Ok(r) = &a.result {
            assert_eq!(r.support.lending, Lending::Checked);
            let own: Vec<_> = r.build.selections.summons.iter().enumerate().filter(|(n, _)| *n != 1).map(|(_, s)| s.id.as_str()).collect();
            assert!(!own.is_empty() && own.iter().all(|id| lending(id) == Lending::Never), "{own:?}");
            assert!(!RIVALS.iter().all(|id| own.contains(id)), "{own:?}");
        } else { assert!(restricted.is_empty(), "{element} {:?}", a.result.err()); }
        for (id, _) in &restricted {
            let wish = Wish { support: Some(Support { id: id.to_string(), uncap: 4 }), ..wish.clone() };
            assert_eq!(recommend(&rules, &store.snapshot().unwrap(), &wish).unwrap().result.unwrap_err().reason, Reason::SupportNotAllowed);
        }
        // One that nobody checked can be asked for, and says so.
        let unknown = listed.iter().find(|s| s.element == of && s.lending == Lending::NotChecked).unwrap();
        let wish = Wish { support: Some(Support { id: unknown.id.clone(), uncap: unknown.uncaps[0] }), ..wish };
        if let Ok(r) = recommend(&rules, &store.snapshot().unwrap(), &wish).unwrap().result { assert_eq!(r.support.lending, Lending::NotChecked); }
    }
}

#[test]
fn a_weapon_kept_out_by_an_equip_limit_names_the_one_in_the_team() {
    // What is left out names the weapon in its place. Nothing else is left, so no weapon could help.
    let reply = |rules: &Rules, store: &Store| {
        let wish = Wish { progression: Progression::Current, ..wish(0) };
        serde_json::to_value(Reply::new(rules, answer(rules, store, &wish))).unwrap()
    };
    let (mut store, mut rules) = setup(0);
    for i in 1..=6 { own(&mut store, Kind::Character, &format!("c{i}"), json!({})); }
    for i in 1..=7 { own(&mut store, Kind::Summon, &format!("s{i}"), json!({})); }
    for (id, series) in [("w1", "draconic"), ("w2", "dark opus"), ("w3", "draconicprovenance")] { rules.set_series(id, series); }
    for id in ["w1", "w1", "w2", "w3"] { own(&mut store, Kind::Weapon, id, json!({})); }
    let r = reply(&rules, &store);
    let copies: Vec<_> = r["personal"]["copies"].as_array().unwrap().iter().filter(|c| c["kind"] == "weapon").collect();
    let team: Vec<_> = copies.iter().filter(|c| c["outcome"] == "selected").collect();
    assert!(team.iter().all(|c| c.get("equip_limit").is_none()));
    // The most weapons fit with an Opus and a Provenance. They keep each Draconic out together.
    assert_eq!(team.iter().map(|c| c["item_id"].as_str().unwrap()).collect::<Vec<_>>(), ["w2", "w3"]);
    let by = |id: &str| team.iter().find(|c| c["item_id"] == id).unwrap()["uid"].clone();
    let mut both = vec![json!({"rule": "opus_draconic", "uid": by("w2")}), json!({"rule": "provenance_draconic", "uid": by("w3")})];
    for c in copies.iter().filter(|c| c["item_id"] == "w1") {
        let mut got = c["equip_limit"].as_array().unwrap().clone();
        for list in [&mut got, &mut both] { list.sort_by_key(|v| v["rule"].to_string()); }
        assert_eq!((&c["outcome"], &got), (&json!("not_chosen"), &both));
    }
    let places = |r: &serde_json::Value| r["personal"]["open_places"].as_array().unwrap().iter().find(|p| p["kind"] == "weapon").unwrap().clone();
    assert_eq!((&places(&r)["why"], &places(&r)["equip_limit"]), (&json!("nothing_left"), &json!(2)));
    // Two Draconic weapons share both limits. It is still one weapon that is in the way.
    let (mut store, _) = setup(0);
    for i in 1..=6 { own(&mut store, Kind::Character, &format!("c{i}"), json!({})); }
    for i in 1..=7 { own(&mut store, Kind::Summon, &format!("s{i}"), json!({})); }
    for _ in 0..2 { own(&mut store, Kind::Weapon, "w1", json!({})); }
    let r = reply(&rules, &store);
    let out: Vec<_> = r["personal"]["copies"].as_array().unwrap().iter().filter_map(|c| c.get("equip_limit")).collect();
    assert_eq!(out.len(), 1);
    assert_eq!((out[0].as_array().unwrap().len(), &out[0][0]["rule"]), (1, &json!("opus_draconic")));
}

/// Who is compared may only depend on what the raid and the strategy ask for. The rank has to be the same without the rest.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn leaving_out_unused_tools_or_equal_fronts_never_changes_a_rank() {
    let rules = Rules::load(&pack()).unwrap();
    let mut seed = 5usize;
    let mut next = |n: usize| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff; (seed >> 8) % n };
    let (mut ranked, mut shorter, mut merged) = (0, 0, 0);
    for raid in rules.facts.raids.values() {
        let actors: Vec<_> = rules.facts.actors.iter().filter(|(_, a)| a.element.advantage() == Some(raid.foe)).collect();
        if actors.is_empty() { continue; }
        for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
            // Fronts of one kind rank the same with this class.
            let class = rules.facts.classes.values().nth(next(rules.facts.classes.len())).unwrap();
            let own = raid.useful(raid.tools(class.own.iter().chain(class.options.values().filter(|_| next(9) == 0))), plan);
            let mut kinds = BTreeMap::new();
            for _ in 0..400 {
                let front: [Pick; 3] = std::array::from_fn(|_| {
                    let (id, actor) = actors[next(actors.len())];
                    Pick { id, actor, tools: raid.tools(actor.skills.iter()) }
                });
                let class = rules.facts.classes.values().nth(next(rules.facts.classes.len())).unwrap();
                let mc = raid.tools(class.own.iter().chain(class.options.values().filter(|_| next(9) == 0)));
                let less = front.map(|p| Pick { tools: raid.useful(p.tools, plan), ..p });
                shorter += usize::from(front.iter().zip(&less).any(|(a, b)| a.tools != b.tools));
                for (charge, double) in [(true, true), (true, false), (false, true), (false, false)] {
                    let open = Route { attack: true, charge, double };
                    let rank = Catalog::promise(raid, front, mc, plan, open, 0);
                    let bound = front.iter().fold(mc, |all, p| all.bound_tools(p.tools)).ceiling(raid, false, plan != Plan::Normal, false, true);
                    assert!(rank.is_none_or(|r| r[..7] <= bound[..]), "{rank:?} {bound:?}");
                    let deepest = Tools::depth_bound([mc, front[0].tools, front[1].tools, front[2].tools].map(Tools::depth), plan != Plan::Normal, plan);
                    assert!(rank.is_none_or(|r| r[7] <= deepest), "{rank:?} {deepest}");
                    assert_eq!(rank, Catalog::promise(raid, less, raid.useful(mc, plan), plan, open, 0), "{:?} {plan:?}", raid.digest);
                    ranked += usize::from(rank.is_some());
                    let rank = Catalog::promise(raid, less, own, plan, open, 0);
                    match kinds.entry((Summary::kind(less, raid), charge, double)) {
                        std::collections::btree_map::Entry::Vacant(e) => { e.insert(rank); }
                        std::collections::btree_map::Entry::Occupied(e) => { assert_eq!(*e.get(), rank); merged += 1; }
                    }
                }
            }
        }
    }
    println!("{ranked} ranks agree, {shorter} fronts had something the raid doesn't ask for, {merged} were of a known kind");
    assert!(ranked > 10_000 && shorter > 1_000 && merged > 1_000);
}

/// Found on the review app: with more known dispels, Tiamat Aura Omega got a lower ranked team, although it doesn't ask
/// for any. Only 20 characters were compared, chosen by how many kinds of tools they have.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn no_class_gives_a_better_rank_than_the_automatic_one() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    let ids = |sql: &str, el: &str| -> Vec<String> { db.prepare(sql).unwrap().query_map([el], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap() };
    for (raid, element) in [("tiamat-aura-omega-impossible", "fire"), ("leviathan-mare-omega-impossible", "earth")] {
        let characters = ids("SELECT id FROM characters WHERE rarity='SSR' AND element=? ORDER BY id", element);
        let weapons = ids("SELECT id FROM weapons WHERE rarity='SSR' AND element=? ORDER BY id", element);
        let store = real(&db, element, &characters.iter().map(String::as_str).collect::<Vec<_>>(), &weapons.iter().map(String::as_str).collect::<Vec<_>>());
        let ask = |class: Option<String>| answer(&rules, &store, &Wish {
            raid: raid.into(), plan: Plan::Auto, progression: Progression::Current, available: Available::default(), sub_aura_slots: None,
            class, class_equipment: None, skills: None, support: None, required_weapons: vec![], weapon_skills: BTreeMap::new(),
        }).result.ok().map(|r| r.build.priority[..9].to_vec());
        let picked = ask(None).unwrap();
        for (id, _) in rules.facts.classes.iter().filter(|(_, c)| !c.own.is_empty()) {
            assert!(ask(Some(id.clone())).is_none_or(|p| p <= picked), "{raid} {id}");
        }
    }
}

/// This Inventory only supports charge attacks with another skill on Katana of Repudiation than the search takes first.
/// The forecast knew that, the search didn't, and every search went to classes that then had no team.
#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn another_weapon_skill_is_tried_before_a_class_has_no_team() {
    let db = pack();
    let rules = Rules::load(&db).unwrap();
    let store = real(&db, "dark", &["3040120000", "3040423000", "3040316000", "3040070000", "3040520000", "3040430000", "3040495000", "3040412000", "3040571000", "3040035000"],
        &["1040907400", "1040220100", "1040026600", "1040028100", "1040911000", "1040423600", "1040423500", "1040201900", "1040022100", "1040903400", "1040910800"]);
    for class in [None, Some("130501_wa".to_string())] {
        let a = answer(&rules, &store, &Wish {
            raid: "luminiera-credo-omega-impossible".into(), plan: Plan::Charge, progression: Progression::Current, available: Available::default(),
            sub_aura_slots: None, class: class.clone(), class_equipment: None, skills: None, support: None, required_weapons: vec![], weapon_skills: BTreeMap::new(),
        });
        let build = a.result.unwrap_or_else(|r| panic!("{class:?} {:?}", r.reason)).build;
        assert!(build.selections.weapons.iter().any(|w| w.id == "1040911000"));
    }
}

const LEVIATHAN: &str = "manatura:leviathan-mino";
const MANADIVER: &str = "130401_wa";
const ORIGIN: &str = "130501_wa";

fn manatura_fixture(element: usize) -> (Store, Rules, Wish) {
    manatura_account(setup(element), element)
}

fn manatura_account((mut store, mut rules): (Store, Rules), element: usize) -> (Store, Rules, Wish) {
    enough(&mut store);
    let class = rules.facts.classes["j"].clone();
    rules.facts.classes.insert(MANADIVER.into(), class.clone());
    rules.facts.classes.insert(ORIGIN.into(), class);
    let mut wish = wish(element);
    wish.available.classes = unlocked(&["j", MANADIVER, ORIGIN]);
    wish.support = Some(Support { id: "s8".into(), uncap: 4 });
    (store, rules, wish)
}

#[test]
fn class_equipment_explicit_empty_and_automatic_preserve_the_legacy_team_and_evidence() {
    let (mut store, rules, mut wish) = manatura_fixture(0);
    wish.class = Some(MANADIVER.into());
    store.set_class_equipment(LEVIATHAN, Some(true)).unwrap();
    store.set_class_equipment("manatura:ouroboros-mino", Some(false)).unwrap();
    let (snapshot, ownership) = store.snapshot_with_class_equipment().unwrap();
    let ask = |w: &Wish| {
        let result = recommend_with_ownership(&rules, &snapshot, w, &ownership).unwrap();
        serde_json::to_value(Reply::new(&rules, result)).unwrap()
    };
    let legacy = ask(&wish);
    assert!(legacy.get("team").is_some_and(Value::is_object));
    assert!(legacy["personal"].get("class_equipment").is_none());
    for choice in [Selection::Empty {}, Selection::Automatic {}] {
        wish.class_equipment = Some(choice.clone());
        let mut new = ask(&wish);
        let decision = new["personal"].as_object_mut().unwrap().remove("class_equipment").unwrap();
        assert_eq!(new, legacy);
        assert_eq!(decision["choice"], json!(choice));
        assert!(decision["equipped"].is_null());
        if matches!(choice, Selection::Automatic {}) {
            assert_eq!(decision["compatible"], json!([
                {"id":"manatura:agastia-simulacrum","ownership":"unknown"},
                {"id":"manatura:hexachromatic-simulacrum","ownership":"unknown"},
                {"id":LEVIATHAN,"ownership":"owned"},
                {"id":"manatura:ouroboros-mino","ownership":"absent"},
            ]));
        }
    }
}

#[test]
fn class_equipment_constrains_legal_packages_in_all_six_elements_without_scoring() {
    for element in 0..ELEMENTS.len() {
        let (mut store, rules, mut wish) = manatura_fixture(element);
        store.set_class_equipment(LEVIATHAN, Some(true)).unwrap();
        let (snapshot, ownership) = store.snapshot_with_class_equipment().unwrap();
        wish.class = Some(if element % 2 == 0 { MANADIVER } else { ORIGIN }.into());
        let legacy = recommend(&rules, &snapshot, &wish).unwrap().result.unwrap();
        wish.class_equipment = Some(Selection::Specific { id: LEVIATHAN.into(), opening: None });
        let found = recommend_with_ownership(&rules, &snapshot, &wish, &ownership).unwrap();
        let decision = serde_json::to_value(found.class_equipment.as_ref().unwrap()).unwrap();
        assert_eq!(decision["equipped"]["id"], LEVIATHAN);
        assert_eq!(decision["equipped"]["ownership"], "owned");
        assert_eq!(decision["equipped"]["effects"], "unsupported");
        let found = found.result.unwrap();
        assert_eq!((found.build, found.identity), (legacy.build, legacy.identity));
        // The other compatible class is now locked. An unconstrained class request still cannot
        // use the otherwise identical "j" package, or its equivalence list.
        let usable = wish.class.take().unwrap();
        let locked = if usable == MANADIVER { ORIGIN } else { MANADIVER };
        wish.available.classes = Stated { unlocked: [usable.clone(), "j".into()].into(), locked: [locked.into()].into() };
        let found = recommend_with_ownership(&rules, &snapshot, &wish, &ownership).unwrap();
        assert_eq!(found.package.unwrap().class.id, usable);
        assert!(found.same_classes.is_empty());
        assert!(found.result.is_ok());
    }
}

#[test]
fn class_equipment_refuses_illegal_or_unresolved_requests_before_search() {
    let (mut store, mut rules, mut wish) = manatura_fixture(0);
    wish.class = Some(MANADIVER.into());
    wish.class_equipment = Some(Selection::Specific { id: LEVIATHAN.into(), opening: None });
    let refusal = |store: &Store, rules: &Rules, wish: &Wish, problem| {
        let (snapshot, ownership) = store.snapshot_with_class_equipment().unwrap();
        let found = recommend_with_ownership(rules, &snapshot, wish, &ownership).unwrap();
        assert_eq!(found.result.unwrap_err().reason, Reason::ClassEquipment(problem));
        assert_eq!(found.compared, Compared::default());
        assert!(found.class_equipment.unwrap().equipped.is_none());
    };
    refusal(&store, &rules, &wish, Problem::OwnershipUnknown);
    store.set_class_equipment(LEVIATHAN, Some(false)).unwrap();
    refusal(&store, &rules, &wish, Problem::NotOwned);
    store.set_class_equipment(LEVIATHAN, Some(true)).unwrap();
    for class in ["110401_sw", "170401_bw"] {
        let incompatible = Wish { class: Some(class.into()), ..wish.clone() };
        refusal(&store, &rules, &incompatible, Problem::IncompatibleClass);
    }
    let available = Available { classes: locked(&[MANADIVER, ORIGIN]), ..wish.available.clone() };
    let locked = Wish { available, ..wish.clone() };
    refusal(&store, &rules, &locked, Problem::ClassLocked);
    refusal(&store, &rules, &Wish { class: None, ..locked }, Problem::NoCompatibleClass);
    let unknown = Wish { class_equipment: Some(Selection::Specific { id: "unreviewed".into(), opening: None }), ..wish.clone() };
    refusal(&store, &rules, &unknown, Problem::UnknownOption);

    // An owned familiar and an unlocked class cannot make a mainhand usable.
    rules.facts.classes.get_mut(MANADIVER).unwrap().weapons = vec!["staff".into()];
    let (snapshot, ownership) = store.snapshot_with_class_equipment().unwrap();
    let found = recommend_with_ownership(&rules, &snapshot, &wish, &ownership).unwrap();
    assert!(matches!(found.result.unwrap_err().reason, Reason::NoTeam(_)));
    assert!(found.class_equipment.unwrap().equipped.is_none());
    for invalid in [
        json!([{"mode":"specific","id":LEVIATHAN}]),
        json!({"mode":"specific","ids":[LEVIATHAN]}),
        json!({"mode":"empty","id":LEVIATHAN}),
    ] {
        assert!(serde_json::from_value::<Selection>(invalid).is_err());
    }
    assert_eq!(choices(&rules).class_equipment, class_equipment::OPTIONS);
}

const OUROBOROS: &str = "manatura:ouroboros-mino";

fn opening_fixture(raid: usize, element: Element) -> (Store, Rules, Wish) {
    let supports_normal = ["c1", "c2", "c3"].map(|id| (id, json!({"triple": true, "echo": true, "debuffs": ["atk down"]})));
    let (mut store, rules, mut wish) = manatura_account(setup_with(raid, &supports_normal, ""), raid);
    store.set_class_equipment(OUROBOROS, Some(true)).unwrap();
    wish.class = Some(ORIGIN.into());
    wish.plan = Plan::Normal;
    wish.class_equipment = Some(serde_json::from_value(json!({
        "mode": "specific", "id": OUROBOROS,
        "opening": { "action": "mc_normal_attack", "target": "single_raid_foe", "crest": { "element": element, "count": 1 } },
    })).unwrap());
    (store, rules, wish)
}

#[test]
fn class_equipment_opening_counts_one_verified_packet_in_fire_and_water() {
    for (raid, element) in [(0, Element::Fire), (1, Element::Water)] {
        let (store, rules, mut wish) = opening_fixture(raid, element);
        let (snapshot, ownership) = store.snapshot_with_class_equipment().unwrap();
        let reply = |wish: &Wish| {
            let answer = recommend_with_ownership(&rules, &snapshot, wish, &ownership).unwrap();
            serde_json::to_value(Reply::new(&rules, answer)).unwrap()
        };
        let mut scoped = reply(&wish);
        assert!(scoped["team"].is_object(), "{}", scoped["refusal"]);
        let decision = scoped["personal"].as_object_mut().unwrap().remove("class_equipment").unwrap();
        assert_eq!(decision["equipped"]["effects"], "partial");
        assert_eq!(decision["opening"], json!({
            "status": "counted", "hits": 6, "element": element,
            "recipient": "single_raid_foe", "charge_bar_cost": 0,
        }));
        wish.class_equipment = None;
        assert_eq!(scoped, reply(&wish), "only scoped decision evidence differs");
    }
}

#[test]
fn class_equipment_opening_withholds_unproven_action_target_and_crest() {
    use crate::class_equipment::{Crest, Opening, OpeningAction, OpeningAssessment, OpeningGap, OpeningTarget};
    let (store, rules, mut wish) = opening_fixture(0, Element::Fire);
    let (snapshot, ownership) = store.snapshot_with_class_equipment().unwrap();
    let assess = |wish: &Wish| {
        let answer = recommend_with_ownership(&rules, &snapshot, wish, &ownership).unwrap();
        assert!(answer.result.is_ok(), "{:?}", answer.result.err().map(|refusal| refusal.reason));
        answer.class_equipment.unwrap().opening
    };
    let check = |wish: &Wish, reason| assert_eq!(assess(wish), Some(OpeningAssessment::Withheld { reason }));
    let set_opening = |wish: &mut Wish, change: fn(&mut Opening)| {
        let Some(Selection::Specific { opening: Some(facts), .. }) = &mut wish.class_equipment else { panic!("fixture lacks an opening"); };
        change(facts);
    };
    for (change, reason) in [
        ((|facts: &mut Opening| facts.action = None) as fn(&mut Opening), OpeningGap::ActionUnknown),
        (|facts| facts.action = Some(OpeningAction::NoMcNormalAttack), OpeningGap::NoNormalAttack),
        (|facts| facts.target = Some(OpeningTarget::Other), OpeningGap::TargetUnverified),
        (|facts| facts.target = None, OpeningGap::TargetUnverified),
        (|facts| facts.crest = None, OpeningGap::CrestUnknown),
        (|facts| facts.crest = Some(Crest { element: Element::Fire, count: 0 }), OpeningGap::BelowCrestThreshold),
        (|facts| facts.crest = Some(Crest { element: Element::Water, count: 1 }), OpeningGap::CrestElementMismatch),
        (|facts| facts.crest = Some(Crest { element: Element::Fire, count: 6 }), OpeningGap::InvalidCrestCount),
    ] {
        let mut variant = wish.clone();
        set_opening(&mut variant, change);
        check(&variant, reason);
    }
    check(&Wish { plan: Plan::Auto, ..wish.clone() }, OpeningGap::NeedsNormalPlan);
    let manadiver = Wish { class: Some(MANADIVER.into()), ..wish.clone() };
    let answer = recommend_with_ownership(&rules, &snapshot, &manadiver, &ownership).unwrap();
    assert!(answer.result.is_ok());
    let decision = serde_json::to_value(answer.class_equipment.unwrap()).unwrap();
    assert!(decision.get("opening").is_none());
    assert_eq!(decision["equipped"]["effects"], "unsupported");
    let missing = Wish { class_equipment: Some(Selection::Specific { id: OUROBOROS.into(), opening: None }), ..wish.clone() };
    check(&missing, OpeningGap::ActionUnknown);
    wish.available.classes.unlocked.remove(ORIGIN);
    check(&wish, OpeningGap::ClassNotConfirmed);
}
