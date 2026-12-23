use super::*;
use crate::composition::assumptions::Rules;
use crate::composition::personal::{tests::*, Progression, Recommendation, Request};
use crate::inventory::{Kind, Store};
use serde_json::json;

type Seen = BTreeSet<(Status, Option<Reason>)>;

/// What has to hold for any result, checked against its Details and selections.
fn audit(build: &Build) -> Seen {
    let v = build.evaluation.as_ref().expect("an evaluation");
    let mut seen = Seen::new();
    for e in &v.effects {
        seen.insert((e.status, e.reason));
        let used = matches!(e.credit, Some(Credit::Amount | Credit::Presence));
        match e.status {
            Status::Active => assert!(used, "{e:?}"),
            // Enmity at full HP: it can count, and here it adds nothing.
            Status::Conditional => assert!(e.credit.is_some() || (e.counted == Some(0.) && e.reason == Some(Reason::FullHp)), "{e:?}"),
            Status::Inactive => assert!(e.credit.is_none() && e.reason.is_some()
                && e.counted == (e.reason != Some(Reason::NotUnlocked)).then_some(0.), "{e:?}"),
            // Never a zero.
            Status::Unsupported | Status::Unevaluated => assert!(e.credit.is_none() && e.counted.is_none() && e.reason.is_some(), "{e:?}"),
        }
        assert_eq!(e.credit == Some(Credit::Amount), e.counted.is_some() && e.reason != Some(Reason::FullHp) && e.status != Status::Inactive, "{e:?}");
        assert!(std::ptr::eq(&v.effects[e.id], e));
        if let Some(d) = &e.detail {
            assert!(match d.kind {
                DetailKind::Stat => DETAIL_STATS.contains(&d.value.as_str()),
                DetailKind::Element => Element::PLAYABLE.iter().any(|x| element_code(*x).as_ref() == Some(&d.value)),
                DetailKind::Status => e.domain == Some(Domain::Debuffs),
                DetailKind::Option => e.domain == Some(Domain::ConfirmedDetail),
            }, "{e:?}");
        }
        // Whatever lost names what counts instead.
        let lost = matches!(e.reason, Some(Reason::StrongerSameKind | Reason::StackingNotEstablished | Reason::SameStatusCountedOnce));
        assert_eq!(lost, !e.outranked_by.is_empty(), "{e:?}");
        assert!(e.outranked_by.iter().all(|&n| v.effects[n].domain == e.domain && v.effects[n].credit.is_some()));
        assert!(used || e.influence == Influence::None, "{e:?}");
        assert!(v.assets.iter().any(|a| (a.kind, a.position) == (e.source.kind, e.source.position)) || e.source.kind == SourceKind::Encounter);
    }
    assert_eq!(v.notices.len(), build.limits.len());
    assert!(!v.list_complete && v.reference.hp == 100.);
    for c in &v.checks {
        // What a check counts is what its effects supply.
        if matches!(c.unit, Some(Unit::Hits | Unit::Skills | Unit::Statuses)) && c.available.is_some() {
            assert_eq!(c.available, Some(c.effects.iter().filter_map(|&n| v.effects[n].counted).sum()), "{c:?}");
        }
        if c.state == CheckState::ToolsAvailable { assert!(!c.effects.is_empty(), "{c:?}"); }
    }
    // Every number of the evaluator is made of exactly the listed effects.
    for d in &v.domains {
        let sum: f64 = v.effects.iter().filter(|e| e.domain == Some(d.domain)).filter_map(|e| e.counted).sum();
        if let (Some(total), Some(base), Some(before)) = (d.total, d.base, d.before_limit) {
            assert!((base + sum - before).abs() < 1e-6, "{d:?} {sum}");
            assert!(total <= before + 1e-6, "{d:?}");
        }
        assert_eq!(d.total.is_some(), d.unit.is_some());
    }
    let mut rows = 0;
    for d in &v.domains {
        assert_eq!((d.total.is_none(), d.over_limit.is_none()), (d.reason.is_some(), d.total.is_none()), "{d:?}");
        let Some(label) = d.label else { continue };
        let shown = build.details.iter().find(|s| s.label == label).unwrap().value.unwrap();
        assert!((shown - d.total.unwrap()).abs() < 1e-6, "{label} {shown} {d:?}");
        rows += 1;
    }
    assert_eq!(rows, 13);
    let s = &build.selections;
    let of = |kinds: &[SourceKind]| v.assets.iter().filter(|a| kinds.contains(&a.kind)).map(|a| a.id.clone()).collect::<Vec<_>>();
    let ids = |list: &[Selection]| list.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
    assert_eq!(of(&[SourceKind::Character, SourceKind::Reserve]), ids(&s.characters));
    assert_eq!(of(&[SourceKind::Weapon]), ids(&s.weapons));
    assert_eq!(of(&[SourceKind::MainSummon, SourceKind::SupportSummon, SourceKind::SubSummon]), ids(&s.summons));
    let c = v.counts;
    assert_eq!(c.active + c.inactive + c.conditional + c.unsupported + c.unevaluated, v.effects.len());
    assert!(!v.outside.is_empty());
    seen
}

fn answer(rules: &Rules, store: &Store, request: &Request) -> (Recommendation, Seen) {
    let r = *run(rules, store, request).unwrap_or_else(|e| panic!("{:?}", e.reason));
    let seen = audit(&r.build);
    (r, seen)
}
fn find<'a>(build: &'a Build, kind: SourceKind, domain: Domain) -> Vec<&'a Effect> {
    build.evaluation.as_ref().unwrap().effects.iter().filter(|e| e.source.kind == kind && e.domain == Some(domain)).collect()
}

#[test]
fn a_fixture_team_accounts_for_everything_it_was_given() {
    for n in 0..6 {
        let (mut store, rules) = setup(n);
        enough(&mut store);
        let (r, _) = answer(&rules, &store, &ask(n));
        let atk = find(&r.build, SourceKind::Weapon, Domain::NormalAtk);
        assert_eq!(atk.len(), 10);
        assert!(atk.iter().all(|e| e.status == Status::Active && e.stated == Some(Amount { value: 14.5, unit: Unit::Percent })
            && e.counted == Some(14.5) && e.source.ability.as_deref() == Some("Might") && e.influence != Influence::None));
        // Without a listed sub aura nothing is claimed about one.
        let v = r.build.evaluation.as_ref().unwrap();
        let sub = v.assets.iter().find(|a| a.kind == SourceKind::SubSummon).unwrap();
        assert_eq!((sub.gaps.as_slice(), sub.counts), (&[AssetGap::SubAuraNotListed][..], Counts::default()));
    }
}

#[test]
fn unsupported_stated_and_effective_values_stay_apart() {
    // One copy of w6 is locked in, first with something no rule covers.
    let team = |stat: &str, value: f64, plan: Plan| {
        let (mut store, rules) = setup_with(1, &[
            ("c1", json!({"instant": true, "ca_up": true, "bar": 20, "starting_bar": 10})), ("c2", json!({"protect": true})), ("c3", json!({"echo": true, "multi": true, "debuffs": ["blind", "slow"]})),
        ], &w6(stat, value));
        enough(&mut store);
        let second = own(&mut store, Kind::Weapon, "w6", json!({})).uid as u32;
        let mut request = Request { required_weapons: vec![second], ..ask(1) };
        request.plan = plan;
        answer(&rules, &store, &request)
    };
    let (r, _) = team("skill_damage_cap", 8., Plan::Auto);
    let [cap] = find(&r.build, SourceKind::Weapon, Domain::SkillDamageCap)[..] else { panic!() };
    assert_eq!((cap.status, cap.reason, cap.counted, cap.influence), (Status::Unsupported, Some(Reason::NoRule), None, Influence::None));
    assert_eq!((cap.stated.unwrap().value, cap.source.ability.as_deref()), (8., Some("Second")));
    let v = r.build.evaluation.as_ref().unwrap();
    let d = v.domains.iter().find(|d| d.domain == Domain::SkillDamageCap).unwrap();
    assert_eq!((d.total, d.coverage), (None, Coverage::None));
    // Only its presence is known, so there is a source value and no contribution.
    let (r, _) = team("ougi_damage", 9., Plan::Charge);
    let [ca] = find(&r.build, SourceKind::Weapon, Domain::ChargeAttackDamage)[..] else { panic!() };
    assert_eq!((ca.status, ca.credit, ca.counted, ca.stated.unwrap().value), (Status::Active, Some(Credit::Presence), None, 9.));
    // A reserve passive on someone in the front line isn't "zero" either.
    let front = r.build.selections.characters.iter().position(|c| c.id == "c1").unwrap() < 3;
    let bar = find(&r.build, if front { SourceKind::Character } else { SourceKind::Reserve }, Domain::StartingChargeBar);
    assert_eq!((bar[0].status == Status::Unsupported, bar[0].counted.is_none()), (front, front));
    assert!(find(&r.build, SourceKind::Character, Domain::Debuffs).iter().all(|e| match e.detail.as_ref().map(|d| d.value.as_str()) {
        Some("slow") => e.reason == Some(Reason::NoRule), _ => e.status == Status::Conditional,
    }));
    // The same tools with charge attacks off: evaluated, and nothing.
    let (r, seen) = team("double_attack_rate", 10., Plan::Normal);
    assert!(seen.contains(&(Status::Inactive, Some(Reason::ChargeAttacksOff))));
    let [da] = find(&r.build, SourceKind::Weapon, Domain::DoubleAttackRate)[..] else { panic!() };
    assert_eq!((da.counted, da.status), (Some(10.), Status::Active));
}

#[test]
fn locked_abilities_and_unclear_auras_say_so() {
    let (mut store, rules) = setup(1);
    enough(&mut store);
    own(&mut store, Kind::Character, "c7", json!({}));
    own(&mut store, Kind::Summon, "x", json!({}));
    let (r, _) = answer(&rules, &store, &ask(1));
    let v = r.build.evaluation.as_ref().unwrap();
    let unproven = v.effects.iter().find(|e| e.source.id == "c7" && e.source.ability.as_deref() == Some("S2")).expect("c7 is in the team");
    assert_eq!((unproven.status, unproven.reason, unproven.counted), (Status::Unevaluated, Some(Reason::UnlockNotProven), None));
    // The same members the sentence names, and the copies they are.
    let notice = v.notices.iter().find(|n| n.code == NoticeCode::TranscendenceNotRecorded).unwrap();
    let c7 = v.assets.iter().find(|a| a.id == "c7").unwrap();
    assert_eq!(notice.subjects, [Subject { kind: c7.kind, position: c7.position }]);
    assert!(c7.standing == Some(Standing::Assumed) && c7.copy_uid.is_some());
    assert!(v.assets.iter().all(|a| a.copy_uid.is_some() != matches!(a.kind, SourceKind::Class | SourceKind::SupportSummon)));
    assert!(v.assets.iter().any(|a| a.id == "c7" && a.gaps.contains(&AssetGap::TranscendenceNotRecorded)));
    // c2 is at level 40 for certain, and its second skill needs level 45.
    let (mut other, _) = setup(1);
    own(&mut other, Kind::Character, "c2", json!({"level": 40}));
    for i in [1, 3, 4, 5] { own(&mut other, Kind::Character, &format!("c{i}"), json!({})); }
    for i in 0..10 { own(&mut other, Kind::Weapon, &format!("w{}", i / 2 + 1), json!({})); }
    for i in 1..=7 { own(&mut other, Kind::Summon, &format!("s{i}"), json!({})); }
    let (r, _) = answer(&rules, &other, &Request { progression: Progression::Current, ..ask(1) });
    let v = r.build.evaluation.as_ref().unwrap();
    let locked = v.effects.iter().find(|e| e.source.id == "c2" && e.reason == Some(Reason::NotUnlocked)).expect("a locked skill");
    assert_eq!((locked.status, &locked.detail, locked.counted), (Status::Inactive, &None, None));
    let [level] = &locked.conditions[..] else { panic!() };
    assert_eq!((level.kind, level.operator, level.threshold, level.state), (ConditionKind::Level, Some(Operator::AtLeast), Some(45.), ConditionState::NotMet));
    // Only seven summons, so x fills a sub slot. Its text is about another damage cap.
    let extra = store.snapshot().unwrap().copies.into_iter().find(|c| c.item_id == "s7").unwrap();
    store.remove(extra.kind, extra.uid, extra.revision).unwrap();
    let (r, _) = answer(&rules, &store, &ask(1));
    let [aura] = find(&r.build, SourceKind::SubSummon, Domain::DamageCap)[..] else { panic!() };
    assert_eq!((aura.status, aura.reason, aura.counted), (Status::Unevaluated, Some(Reason::UnclearText), None));
    assert_eq!((aura.stated.unwrap().value, aura.recipients.kind, aura.certainty), (90., RecipientKind::Unknown, Certainty::Unverified));
}

#[test]
fn influence_is_what_the_evaluator_does_without_a_mechanic() {
    // Skill hits are far out of reach and nobody has any. Charge attacks are the only way.
    let (mut store, rules) = setup_with(1, &[
        ("c1", json!({"instant": true, "ca_up": true, "bar": 20})), ("c2", json!({"protect": true})), ("c3", json!({"debuffs": ["blind"]})),
    ], "");
    enough(&mut store);
    let (r, _) = answer(&rules, &store, &ask(1));
    let v = r.build.evaluation.as_ref().unwrap();
    let of = |domain| v.domains.iter().find(|d| d.domain == domain).unwrap().influence;
    assert_eq!(of(Domain::NormalAtk), Influence::Required);
    assert_eq!(of(Domain::ElementalAtk), Influence::Ranking);
    assert_eq!(of(Domain::OdiousAtk), Influence::None);
    // No rule exists for it, and that shows without any such skill in the grid.
    let odious = v.domains.iter().find(|d| d.domain == Domain::OdiousSkillBoost).unwrap();
    assert_eq!((odious.total, odious.reason, odious.coverage), (None, Some(Reason::NoRule), Coverage::None));
}

#[test]
fn the_contract_file_is_current() {
    let file = include_str!("../../../../../src/lib/evaluation.contract.ts").replace("\r\n", "\n");
    assert!(file == contract(), "write src/lib/evaluation.contract.ts again, see docs/p5-contract.md");
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn every_stat_of_the_pack_has_a_name() {
    let db = pack();
    let mut query = db.prepare("SELECT DISTINCT stat,modifier_group FROM effects WHERE source_kind IN ('weapon_skill','weapon_option','summon_aura')").unwrap();
    let stats: Vec<(String, String)> = query.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    assert!(stats.len() > 20);
    let unnamed: Vec<_> = stats.iter().filter(|(stat, group)| named(stat, group) == Domain::Other).collect();
    assert!(unnamed.is_empty(), "{unnamed:?}");
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn real_teams_account_for_everything_in_every_encounter() {
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    let json: String = db.query_row("SELECT value FROM meta WHERE key='composition'", [], |r| r.get(0)).unwrap();
    let (mut seen, mut teams) = (Seen::new(), 0);
    for (element, raid) in ELEMENTS.iter().map(|e| (e.0, e.2)).chain([("water", "colossus-ira-omega-impossible")]) {
        let ids = |sql: &str| -> Vec<String> {
            db.prepare(sql).unwrap().query_map([element], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
        };
        let characters = ids("SELECT id FROM characters WHERE rarity='SSR' AND element=?1 ORDER BY id");
        let weapons = ids("SELECT id FROM weapons WHERE rarity='SSR' AND element=?1 AND weapon_type<>'boost' ORDER BY id");
        // Different parts of the catalog, so that more than the strongest pieces are covered.
        for part in 0..3 {
            let some = |list: &[String]| list.iter().skip(part).step_by(3).cloned().collect::<Vec<_>>();
            let (c, w) = (some(&characters), some(&weapons));
            let store = real(&db, element, &c.iter().map(String::as_str).collect::<Vec<_>>(), &w.iter().map(String::as_str).collect::<Vec<_>>());
            for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
                let request = Request { progression: Progression::Obtainable, ..real_request(&db, &facts, raid, element, "100301_sw", plan, 0) };
                if let Ok(r) = run(&rules, &store, &request) {
                    seen.append(&mut audit(&r.build));
                    teams += 1;
                }
            }
        }
        for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
            if let Ok(r) = desktop::recommend(&db, &json, raid, plan) {
                seen.append(&mut audit(&r.build));
                teams += 1;
            }
        }
    }
    println!("{teams} teams, {seen:?}");
    assert!(teams >= 40);
    for case in [
        (Status::Active, None), (Status::Conditional, None), (Status::Conditional, Some(Reason::FullHp)), (Status::Inactive, Some(Reason::ChargeAttacksOff)),
        (Status::Unsupported, Some(Reason::NoRule)), (Status::Unevaluated, Some(Reason::NothingRead)),
        (Status::Unevaluated, Some(Reason::StackingNotEstablished)), (Status::Unevaluated, Some(Reason::SameStatusCountedOnce)),
    ] {
        assert!(seen.contains(&case), "{case:?}");
    }
}

#[test]
#[ignore = "needs the pinned game.sqlite and profiles.json in SIERO_P4_DIR"]
fn configured_copies_account_for_everything_too() {
    let dir = std::path::PathBuf::from(std::env::var_os("SIERO_P4_DIR").unwrap());
    let db = Connection::open_with_flags(dir.join("game.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let bundle: Vec<serde_json::Value> = serde_json::from_slice(&std::fs::read(dir.join("profiles.json")).unwrap()).unwrap();
    let raids: BTreeSet<_> = bundle.iter().map(|v| v["request"]["raid"].as_str().unwrap()).collect();
    for raid in raids {
        for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
            audit(&desktop::preview(&db, &bundle, raid, plan).unwrap().build);
        }
    }
}
