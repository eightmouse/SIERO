use super::*;
use super::super::personal::tests::{ask, enough, game, run};
use super::super::assumptions::Rules;
use crate::inventory::{Items, Store};
use serde_json::{json, Value};

const RAID: &str = "raid";

fn skill(gives: Value, conditions: Value) -> Value {
    json!({ "gives": [gives], "conditions": { "state": "present", "list": conditions },
        "cooldown": { "state": "present", "steps": [{ "level": 0, "turns": 7 }, { "level": 55, "turns": 6 }] } })
}
fn debuffs(statuses: &[&str]) -> Value { json!({ "kind": "debuffs_landed", "statuses": statuses }) }
fn hits(n: u32) -> Value { json!({ "kind": "skill_hits", "amount": n }) }

fn evidence(cancel: Value, skills: Value) -> Evidence {
    let row = json!({ "version": 1, "built_at": "b", "raids": { RAID: { "state": "present", "enemies": [{ "phase": 1,
        "immunities": [{ "effect": "Blind", "state": "immune" }, { "effect": "ATK Down", "state": "not_immune" }, { "effect": "DEF Down", "state": "not_immune" }],
        "triggers": [{ "at": { "kind": "hp_pct", "value": 70 }, "special": "Big Hit" }],
        "specials": [{ "name": "Big Hit", "cancel": cancel }] }] } }, "skills": skills });
    Evidence::read(&row.to_string(), "b").expect("evidence in the agreed form")
}
fn goal(goals: Value) -> Value { json!({ "state": "present", "within": "before_next_action", "goals": goals, "text": "clause" }) }

/// The abilities `a`, `b`, `c` of three characters.
fn team() -> Vec<Has> {
    ["a", "b", "c"].into_iter().enumerate().map(|(n, key)| Has {
        key: key.into(), level: Some((80, true)), unlocked: true, assumed: true, base: None,
        source: Source { kind: SourceKind::Character, position: Some(n), id: key.into(), name: key.into(), ability: Some(key.into()) },
    }).collect()
}
fn one(e: &Evidence) -> Need {
    let (_, mut needs) = explain(Some(e), RAID, &team(), &[]);
    assert_eq!(needs.len(), 1);
    needs.remove(0)
}

#[test]
fn a_need_has_its_trigger_and_the_abilities_that_reach_it() {
    let n = one(&evidence(goal(json!([{ "kind": "debuffs_landed", "amount": 2 }])), json!({
        "a": skill(debuffs(&["atk down", "def down"]), json!([])), "b": skill(debuffs(&["atk down"]), json!([])), "c": skill(hits(9), json!([])),
    })));
    assert_eq!((n.key.as_str(), n.fit, n.triggers[0].value, n.triggers[0].phase), ("big-hit", NeedFit::EnoughListed, Some(70.), Some(1)));
    // The same status of two characters counts once.
    assert_eq!((n.goals[0].listed, n.goals[0].reached), (Some(2.), Some(true)));
    assert_eq!(n.answers.iter().map(|a| (a.source.id.as_str(), a.amount, a.essential, a.cooldown)).collect::<Vec<_>>(),
        [("a", Some(2.), Some(true), Some(6)), ("b", Some(1.), Some(false), Some(6))]);
    assert_eq!(n.spare, Some(false));
    assert_eq!(n.limits, [NeedLimit::TimingNotVerified, NeedLimit::LandingNotVerified, NeedLimit::CountingNotStated, NeedLimit::OtherWaysNotCounted]);
}

#[test]
fn spare_means_that_no_single_ability_is_needed() {
    let all = json!({ "a": skill(hits(6), json!([])), "b": skill(hits(6), json!([])), "c": skill(hits(6), json!([])) });
    let n = one(&evidence(goal(json!([{ "kind": "hit_count", "amount": 12 }])), all.clone()));
    assert_eq!((n.fit, n.spare), (NeedFit::EnoughListed, Some(true)));
    assert!(n.answers.iter().all(|a| a.essential == Some(false)));
    let n = one(&evidence(goal(json!([{ "kind": "hit_count", "amount": 20 }])), all));
    assert_eq!((n.fit, n.spare, n.goals[0].listed, n.answers[0].essential), (NeedFit::Short, None, Some(18.), None));
}

/// `spare` and `essential` follow the whole need and not one of its goals.
#[test]
fn several_goals_count_together_only_as_the_source_says() {
    let skills = json!({ "a": skill(hits(10), json!([])), "b": skill(hits(10), json!([])), "c": skill(json!({ "kind": "dispel", "amount": 1 }), json!([])) });
    let two = |combine: &str| {
        let mut c = goal(json!([{ "kind": "hit_count", "amount": 10 }, { "kind": "dispel", "amount": 1 }]));
        c["combine"] = json!(combine);
        one(&evidence(c, skills.clone()))
    };
    let of = |n: &Need, id: &str| n.answers.iter().find(|a| a.source.id == id).unwrap().essential;
    let all = two("all");
    assert_eq!((all.fit, all.spare, of(&all, "a"), of(&all, "c")), (NeedFit::EnoughListed, Some(false), Some(false), Some(true)));
    let any = two("any");
    assert_eq!((any.fit, any.spare, of(&any, "c")), (NeedFit::EnoughListed, Some(true), Some(false)));
    let open = two("not_stated");
    assert_eq!((open.fit, open.spare, of(&open, "c")), (NeedFit::EnoughListed, Some(false), Some(true)));
    assert!(open.limits.contains(&NeedLimit::CombinationNotStated));

    // A goal that isn't compared leaves the need open, unless any one is enough.
    let damage = |combine: &str| {
        let mut c = goal(json!([{ "kind": "hit_count", "amount": 10 }, { "kind": "damage", "amount": 3000000 }]));
        c["combine"] = json!(combine);
        one(&evidence(c, skills.clone())).fit
    };
    assert_eq!([damage("any"), damage("all"), damage("not_stated")], [NeedFit::EnoughListed, NeedFit::SomeListed, NeedFit::SomeListed]);
}

#[test]
fn abilities_with_a_condition_or_unread_text_never_count() {
    let costs = json!([{ "kind": "resource", "text": "Consumes 3 stacks", "amount": 3 }]);
    let ask = || goal(json!([{ "kind": "hit_count", "amount": 10 }]));
    let n = one(&evidence(ask(), json!({ "a": skill(hits(12), costs.clone()) })));
    assert_eq!((n.fit, n.with_conditions, n.goals[0].listed), (NeedFit::OnlyWithConditions, Some(true), Some(0.)));
    assert_eq!((n.answers[0].counts, n.answers[0].conditions[0].amount), (false, Some(3.)));
    let n = one(&evidence(ask(), json!({ "a": skill(hits(12), costs), "b": skill(hits(4), json!([])) })));
    assert_eq!((n.fit, n.with_conditions, n.answers[0].source.id.as_str()), (NeedFit::Short, Some(true), "b"));
    // Not read is neither "no condition" nor "no ability".
    let mut unread = skill(hits(12), json!([]));
    unread["conditions"] = json!({ "state": "not_calculated" });
    let n = one(&evidence(ask(), json!({ "a": unread })));
    assert_eq!((n.fit, n.answers[0].counts), (NeedFit::SomeListed, false));
    assert!(n.answers[0].limits.contains(&AnswerLimit::ConditionsNotRead));
}

/// "Activates twice when ..." leaves the first use without a condition. The facts read that part.
#[test]
fn an_unread_part_does_not_take_away_the_part_that_is_read() {
    let unread = |gives: Value| { let mut s = skill(gives, json!([])); s["conditions"] = json!({ "state": "not_calculated", "list": [{ "kind": "text", "text": "When X: activates twice" }] }); s };
    let mut team = team();
    team[0].base = Some(Base { hits: 6, debuffs: vec!["atk down".into()], dispel: false });
    let fit = |amount: u32, kind: &str, gives: Value| {
        let e = evidence(goal(json!([{ "kind": kind, "amount": amount }])), json!({ "a": unread(gives) }));
        let n = explain(Some(&e), RAID, &team, &[]).1.remove(0);
        assert!(n.answers[0].limits.contains(&AnswerLimit::ConditionsNotRead) && n.answers[0].conditions.len() == 1);
        (n.fit, n.answers[0].counts, n.goals[0].listed)
    };
    assert_eq!(fit(6, "hit_count", hits(12)), (NeedFit::EnoughListed, true, Some(6.)));
    // The unread part could close the gap, so it isn't said to be short.
    assert_eq!(fit(10, "hit_count", hits(12)), (NeedFit::SomeListed, true, Some(6.)));
    assert_eq!(fit(20, "hit_count", hits(12)), (NeedFit::Short, true, Some(6.)));
    assert_eq!(fit(1, "debuffs_landed", debuffs(&["ATK Lowered (Stackable)", "Poisoned"])), (NeedFit::EnoughListed, true, Some(1.)));
    assert_eq!(fit(2, "debuffs_landed", debuffs(&["ATK Lowered (Stackable)", "Poisoned"])), (NeedFit::SomeListed, true, Some(1.)));
}

/// An ability isn't called the only way while the unread part of another could be enough.
#[test]
fn no_ability_is_essential_if_unread_parts_could_replace_it() {
    let mut unread = skill(hits(12), json!([]));
    unread["conditions"] = json!({ "state": "not_calculated" });
    let of = |amount: u32| {
        let n = one(&evidence(goal(json!([{ "kind": "hit_count", "amount": amount }])), json!({ "a": skill(hits(14), json!([])), "b": unread })));
        (n.fit, n.answers[0].essential, n.spare)
    };
    assert_eq!(of(10), (NeedFit::EnoughListed, None, None));
    assert_eq!(of(14), (NeedFit::EnoughListed, Some(true), Some(false)));
}

#[test]
fn statuses_the_foe_is_immune_to_do_not_count() {
    let ask = || goal(json!([{ "kind": "debuffs_landed", "amount": 2 }]));
    let n = one(&evidence(ask(), json!({ "a": skill(debuffs(&["blind", "atk down"]), json!([])), "b": skill(debuffs(&["petrified"]), json!([])) })));
    assert_eq!((n.fit, n.answers[0].amount), (NeedFit::EnoughListed, Some(1.)));
    let a = n.answers.iter().find(|a| a.source.id == "a").unwrap();
    assert_eq!(a.immune_statuses, ["blind"]);
    // Nothing is known about Petrified. It counts, and the answer says so.
    assert!(n.answers.iter().any(|a| a.source.id == "b" && a.counts && a.limits.contains(&AnswerLimit::ImmunityNotKnown)));
    let n = one(&evidence(ask(), json!({ "a": skill(debuffs(&["blind"]), json!([])) })));
    assert_eq!((n.fit, n.answers.len(), n.answers[0].counts, n.answers[0].amount), (NeedFit::NoneListed, 1, false, Some(0.)));
}

#[test]
fn unknown_is_never_a_number() {
    let mut bare = skill(hits(12), json!([]));
    bare["cooldown"] = json!({ "state": "not_calculated" });
    let e = evidence(goal(json!([{ "kind": "hit_count", "amount": 10 }])), json!({ "a": bare, "b": skill(hits(1), json!([])) }));
    let n = one(&e);
    assert_eq!((n.answers[0].cooldown, n.answers[0].ready_in, n.answers[0].once), (None, None, None));
    assert!(n.answers[0].limits.contains(&AnswerLimit::CooldownNotKnown));
    // An unread cooldown still says what it says. A skill without a second use has none to know.
    let mut linked = skill(hits(12), json!([]));
    linked["cooldown"] = json!({ "state": "not_calculated", "linked": true });
    let mut single = skill(hits(12), json!([]));
    single["cooldown"] = json!({ "state": "present", "steps": [], "once": true });
    let n = one(&evidence(goal(json!([{ "kind": "hit_count", "amount": 10 }])), json!({ "a": linked, "b": single })));
    assert_eq!((n.answers[0].linked, n.answers[0].once), (Some(true), None));
    assert_eq!((n.answers[1].cooldown, n.answers[1].once, &n.answers[1].limits[..]), (None, Some(true), &[AnswerLimit::OneUse][..]));
    let mut low = team();
    low[1].level = Some((54, false));
    let (_, needs) = explain(Some(&e), RAID, &low, &[]);
    assert_eq!(needs[0].answers[1].cooldown, Some(7));
    assert!(needs[0].answers[1].limits.contains(&AnswerLimit::LevelAssumed));
}

/// "At level 90: Also removes 1 buff" is nothing a level 80 character has.
#[test]
fn what_comes_with_a_level_needs_that_level() {
    let mut late = skill(hits(4), json!([]));
    late["gives"].as_array_mut().unwrap().push(json!({ "kind": "dispel", "amount": 1, "level": 90 }));
    let e = evidence(goal(json!([{ "kind": "dispel", "amount": 1 }])), json!({ "a": late }));
    let fit = |level: Option<(u32, bool)>| { let mut t = team(); t[0].level = level; explain(Some(&e), RAID, &t, &[]).1[0].fit };
    assert_eq!([fit(Some((80, true))), fit(None), fit(Some((90, true)))], [NeedFit::NoneListed, NeedFit::NoneListed, NeedFit::EnoughListed]);
}

#[test]
fn linked_abilities_of_one_character_count_once() {
    let mut linked = skill(hits(6), json!([]));
    linked["cooldown"]["linked"] = json!(true);
    let e = evidence(goal(json!([{ "kind": "hit_count", "amount": 12 }])), json!({ "a": linked.clone(), "b": linked }));
    assert_eq!(one(&e).fit, NeedFit::EnoughListed);
    let mut same = team();
    same[1].source.position = Some(0);
    assert_eq!(explain(Some(&e), RAID, &same, &[]).1[0].fit, NeedFit::Short);
}

#[test]
fn needs_that_cannot_be_compared_say_so() {
    let skills = json!({ "a": skill(hits(12), json!([])) });
    let fit = |c: Value| { let n = one(&evidence(c, skills.clone())); (n.fit, n.answers.len()) };
    assert_eq!(fit(goal(json!([{ "kind": "damage", "amount": 3000000 }, { "kind": "turns", "amount": 4 }]))), (NeedFit::NotCalculated, 0));
    assert_eq!(fit(json!({ "state": "not_calculated", "text": "clause" })), (NeedFit::NotRead, 0));
}

#[test]
fn coverage_keeps_what_is_not_known_apart() {
    let skills = || json!({});
    let of = |e: Option<&Evidence>, raid: &str| { let (c, n) = explain(e, raid, &team(), &[]); (c, n.len()) };
    let read = evidence(goal(json!([{ "kind": "damage", "amount": 1 }])), skills());
    assert_eq!(of(Some(&read), RAID), (NeedsCoverage::Read, 1));
    assert_eq!(of(Some(&read), "other"), (NeedsCoverage::RaidNotRead, 0));
    assert_eq!(of(None, RAID), (NeedsCoverage::NoEvidence, 0));
    assert_eq!(of(Some(&evidence(json!({ "state": "not_calculated", "text": "x" }), skills())), RAID), (NeedsCoverage::Partial, 1));
    assert_eq!(of(Some(&evidence(json!({ "state": "unpublished" }), skills())), RAID), (NeedsCoverage::None, 0));
    let row = json!({ "version": 1, "built_at": "b", "raids": {}, "skills": {} }).to_string();
    assert!(Evidence::read(&row, "b").is_some() && Evidence::read(&row, "another build").is_none());
}

#[test]
fn phases_of_one_condition_are_one_need_and_always_open_ones_say_so() {
    let special = |hp: u32, phase: u32, immune: &str| json!({ "phase": phase, "immunities": [{ "effect": "ATK Down", "state": immune }],
        "triggers": [{ "at": { "kind": "hp_pct", "value": hp }, "special": "Big Hit" }, { "at": { "kind": "charge_full" }, "special": "Big Hit" }],
        "specials": [{ "name": "Big Hit", "cancel": goal(json!([{ "kind": "debuffs_landed", "amount": 1 }])) }] });
    let mut second = special(35, 2, "immune");
    second["standing"] = json!([{ "state": "present", "within": "one_turn", "goals": [{ "kind": "skill_hits", "amount": 10 }], "text": "s" }]);
    let row = json!({ "version": 1, "built_at": "b", "raids": { RAID: { "state": "present", "enemies": [special(70, 1, "not_immune"), second] } },
        "skills": { "a": { "gives": [debuffs(&["atk down"]), hits(10)], "conditions": { "state": "present" } } } });
    let (_, needs) = explain(Evidence::read(&row.to_string(), "b").as_ref(), RAID, &team(), &[]);
    let at: Vec<_> = needs[0].triggers.iter().map(|t| (t.kind, t.value, t.phase)).collect();
    assert_eq!(at, [(TriggerKind::HpPct, Some(70.), Some(1)), (TriggerKind::ChargeFull, None, Some(1)), (TriggerKind::HpPct, Some(35.), Some(2)), (TriggerKind::ChargeFull, None, Some(2))]);
    assert!(needs[0].answers[0].limits.contains(&AnswerLimit::ImmunityNotKnown));
    assert_eq!((needs.len(), needs[1].key.as_str(), needs[1].triggers[0].kind, &needs[1].answers_to), (2, "standing", TriggerKind::Standing, &None));
    assert_eq!((&needs[0].answers[0].also_for[..], &needs[1].answers[0].also_for[..]), (&["standing".to_string()][..], &["big-hit".to_string()][..]));
}

/// A phase without a statement doesn't lift an immunity, and doesn't confirm that there is none.
#[test]
fn a_phase_without_stated_immunities_changes_nothing_for_the_better() {
    let enemy = |phase: u32, immunities: Value| json!({ "phase": phase, "immunities": immunities, "specials": [{ "name": "Big Hit",
        "cancel": goal(json!([{ "kind": "debuffs_landed", "amount": 2 }])) }] });
    let stated = json!([{ "effect": "Petrified", "state": "immune" }, { "effect": "ATK Down", "state": "not_immune" }]);
    let row = json!({ "version": 1, "built_at": "b", "raids": { RAID: { "state": "present", "enemies": [enemy(1, stated), enemy(2, json!([]))] } },
        "skills": { "a": skill(debuffs(&["Petrified", "ATK Down"]), json!([])) } });
    let (_, needs) = explain(Evidence::read(&row.to_string(), "b").as_ref(), RAID, &team(), &[]);
    let a = &needs[0].answers[0];
    assert_eq!((needs.len(), needs[0].fit, a.amount, &a.immune_statuses[..]), (1, NeedFit::Short, Some(1.), &["Petrified".to_string()][..]));
    assert!(a.limits.contains(&AnswerLimit::ImmunityNotKnown));
}

#[test]
fn a_skill_of_another_type_is_no_answer() {
    let used = |kinds: &[&str]| json!({ "gives": kinds.iter().map(|k| json!({ "kind": "skill_use", "skill": k })).collect::<Vec<_>>(), "conditions": { "state": "present" } });
    let n = one(&evidence(goal(json!([{ "kind": "skill_use", "skill": "damage", "amount": 2 }])), json!({ "a": used(&["damage", "debuff"]), "b": used(&["buff"]) })));
    assert_eq!((n.fit, n.answers.len(), n.goals[0].listed), (NeedFit::Short, 1, Some(1.)));
}

/// The evidence explains the team and never changes it.
#[test]
fn a_team_is_the_same_with_and_without_the_evidence() {
    let answer = |with: bool| -> Value {
        let db = game(1);
        let raid = ask(1).raid;
        if with {
            let skills: serde_json::Map<String, Value> = (1..=7).flat_map(|c| (1..=2).map(move |s| (format!("c{c}:skill:{s}"), skill(hits(30), json!([]))))).collect();
            let row = json!({ "version": 1, "built_at": "fixture", "raids": { &raid: { "state": "present", "enemies": [{ "specials": [
                { "name": "Big Hit", "cancel": goal(json!([{ "kind": "hit_count", "amount": 20 }])) }] }] } }, "skills": skills });
            db.execute("INSERT INTO meta VALUES (?1,?2)", [KEY, &row.to_string()]).unwrap();
        }
        let (mut store, rules) = (Store::temporary(Items::load(&db).unwrap()).unwrap(), Rules::load(&db).unwrap());
        enough(&mut store);
        serde_json::to_value(run(&rules, &store, &ask(1)).unwrap().build.clone()).unwrap()
    };
    let (mut without, mut with) = (answer(false), answer(true));
    assert_eq!((&without["evaluation"]["needs_coverage"], &with["evaluation"]["needs_coverage"]), (&json!("no_evidence"), &json!("read")));
    assert!(!with["evaluation"]["needs"][0]["answers"].as_array().unwrap().is_empty());
    for a in [&mut without, &mut with] { for field in ["needs", "needs_coverage"] { a["evaluation"].as_object_mut().unwrap().remove(field).unwrap(); } }
    assert_eq!(without, with);
}

/// On a real catalog: the same answers without the evidence, and every need that says something else than
/// the check it links to, with its reason. The checks count what the ranking's facts read.
#[test]
#[ignore = "needs a game pack with encounter evidence in SIERO_TIMING_PACK"]
fn real_evidence_changes_no_answer_and_every_difference_to_a_check_has_a_reason() {
    use super::super::evaluation::CheckState;
    use super::super::personal::{automatic::{recommend, Wish}, tests::own};
    use crate::inventory::Kind;
    let db = rusqlite::Connection::open_with_flags(std::env::var_os("SIERO_TIMING_PACK").unwrap(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let (rules, mut plain) = (Rules::load(&db).unwrap(), Rules::load(&db).unwrap());
    plain.timing = None;
    let evidence = rules.timing.as_ref().expect("a readable row of this build");
    let list = |sql: &str, element: &str| -> Vec<String> {
        db.prepare(sql).unwrap().query_map([element], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    };
    let (mut teams, mut linked, mut differ) = (0, 0, 0);
    for (raid, _) in evidence.raids.iter().filter(|(_, r)| r.state == State::Present) {
        let Some(element) = rules.encounter(raid) else { continue };
        let element = serde_json::to_value(element).unwrap().as_str().unwrap().to_string();
        let characters = list("SELECT id FROM characters WHERE rarity='SSR' AND element=?1 ORDER BY id", &element);
        let weapons = list("SELECT id FROM weapons WHERE rarity='SSR' AND element=?1 ORDER BY id", &element);
        let summons = list("SELECT id FROM summons WHERE rarity='SSR' AND ?1<>'' ORDER BY id", &element);
        // Every fourth item, from four starts.
        for start in 0..4 {
            let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
            for (kind, ids, most) in [(Kind::Character, &characters, 20), (Kind::Weapon, &weapons, 30), (Kind::Summon, &summons, 25)] {
                for id in ids.iter().skip(start).step_by(4).take(most) { own(&mut store, kind, id, json!({})); }
            }
            let snapshot = store.snapshot().unwrap();
            for plan in ["auto", "normal", "charge"] {
                let wish: Wish = serde_json::from_value(json!({ "raid": raid, "plan": plan, "progression": "current",
                    "available": { "classes": { "unlocked": [] }, "skills": { "unlocked": [] } } })).unwrap();
                let (with, without) = (recommend(&rules, &snapshot, &wish).unwrap(), recommend(&plain, &snapshot, &wish).unwrap());
                let bare = |a: &super::super::personal::automatic::Answer| {
                    let mut v = serde_json::to_value(&a.result.as_ref().map(|r| &r.build)).unwrap();
                    if let Some(e) = v.pointer_mut("/Ok/evaluation").and_then(Value::as_object_mut) { e.remove("needs"); e.remove("needs_coverage"); }
                    v
                };
                assert_eq!(bare(&with), bare(&without), "{raid} {plan}");
                let Ok(result) = &with.result else { continue };
                let evaluation = result.build.evaluation.as_ref().unwrap();
                assert_eq!(evaluation.needs_coverage, NeedsCoverage::Read, "{raid}");
                teams += 1;
                for n in &evaluation.needs {
                    let Some(check) = n.check.map(|i| &evaluation.checks[i]) else { continue };
                    if check.available.is_none() || n.fit == NeedFit::NotCalculated { continue; }
                    linked += 1;
                    let (tools, enough) = (check.state == CheckState::ToolsAvailable, n.fit == NeedFit::EnoughListed);
                    if tools == enough { continue; }
                    differ += 1;
                    println!("{raid} {plan} {}: check {:?} of {:?}, need {:?} {:?}", n.key, check.available, check.needed, n.goals[0].listed, n.fit);
                    for a in &n.answers { println!("    {} / {:?}: {:?}, counts {}, {:?}", a.source.name, a.source.ability, a.amount, a.counts, a.limits); }
                    // The evidence reads more wordings than the facts and knows immunities. It may never read less
                    // and then call the team short.
                    let immune = n.answers.iter().any(|a| !a.immune_statuses.is_empty());
                    assert!(enough || immune || n.fit == NeedFit::SomeListed || combined(&result.build.front), "{raid} {plan} {}", n.key);
                }
            }
        }
    }
    println!("{teams} teams, {linked} needs linked to a check, {differ} differ");
    assert!(teams > 40 && linked > 40);
}

/// Characters with a status that the facts read as several debuffs and the evidence as one, and
/// four whose debuff the facts misread: Societte's is a dispel, and three come only with a Fate Episode.
fn combined(front: &[String]) -> bool {
    ["3040196000", "3040217000", "3040241000", "3040251000", "3040255000", "3040285000", "3040372000", "3040468000", "3040537000",
        "3040525000", "3040528000", "3040571000"]
        .iter().any(|id| front.iter().any(|f| f.contains(id)))
}
