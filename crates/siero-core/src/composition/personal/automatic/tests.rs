use super::super::tests::{armory, ask, enough, own, run, setup, ELEMENTS};
use super::*;
use crate::composition::personal::reply::Reply;
use crate::inventory::{Items, Store};
use serde_json::{json, Value};

fn unlocked(ids: &[&str]) -> Stated { Stated { unlocked: ids.iter().map(|i| i.to_string()).collect(), ..Stated::default() } }
fn locked(ids: &[&str]) -> Stated { Stated { locked: ids.iter().map(|i| i.to_string()).collect(), ..Stated::default() } }
fn wish(n: usize) -> Wish {
    let lend = |id: &str| Support { id: id.into(), uncap: 4 };
    Wish {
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
fn sword_skills_are_only_asked_for_when_they_would_help() {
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
    let please = ("unusable".to_string(), json!("skills_not_stated"));
    let now = ask(Progression::Current, &[]);
    assert_eq!((now(full), now(low)), (please.clone(), no_values.clone()));
    // Whether a skill level has values depends on the skills, so those come first.
    assert_eq!(now(odd), please);
    // Some of the skills, or all of them, make no difference to the uncap.
    for some in [&[(1, "a1")][..], &[(1, "a1"), (2, "a4"), (3, "a2")]] {
        assert_eq!(ask(Progression::Current, &[(low, some)])(low), no_values);
    }
    assert_eq!(ask(Progression::Current, &[(full, &[(1, "a1")])])(full).1, json!({"unsupported": [{"stated_skills": [{"not_stated": 2}, {"not_stated": 3}]}]}));
    // Raised to five stars, the lower copy works too once its skills are known.
    assert_eq!(ask(Progression::Obtainable, &[])(low), please);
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
        let mut list = offers(&rules, &w, Element::Wind, &considered);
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
