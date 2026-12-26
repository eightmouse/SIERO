use super::*;
use crate::composition::assumptions::Rules;
use crate::composition::personal::{tests::*, Progression, Recommendation, Request};
use crate::inventory::{Items, Kind, Store};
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
            // Enmity at full HP can count, and here it adds nothing. What needs something else in
            // battle has no number.
            Status::Conditional => assert!(e.credit.is_some() || matches!((e.counted, e.reason),
                (Some(0.), Some(Reason::FullHp)) | (None, Some(Reason::DependsOnBattle))), "{e:?}"),
            Status::Inactive => assert!(e.credit.is_none() && e.reason.is_some()
                && e.counted == (e.reason != Some(Reason::NotUnlocked)).then_some(0.), "{e:?}"),
            // Never a zero.
            Status::Unsupported | Status::Unevaluated => assert!(e.credit.is_none() && e.counted.is_none() && e.reason.is_some(), "{e:?}"),
        }
        assert_eq!(e.credit == Some(Credit::Amount), e.counted.is_some() && e.reason != Some(Reason::FullHp) && e.status != Status::Inactive, "{e:?}");
        assert!(std::ptr::eq(&v.effects[e.id], e));
        // Status, conditions and mechanic say the same.
        let is = |state| e.conditions.iter().any(|c| c.state == state);
        match e.status {
            Status::Active => assert!(!is(ConditionState::NotMet) && !is(ConditionState::Unverified), "{e:?}"),
            Status::Conditional => assert!(is(ConditionState::NotMet) || is(ConditionState::Unverified) || is(ConditionState::Assumed), "{e:?}"),
            _ => {}
        }
        for (domain, kind) in [(Domain::BonusDamageOnTripleAttacks, ConditionKind::TripleAttack), (Domain::CriticalDamage, ConditionKind::CriticalRate)] {
            if e.domain == Some(domain) && e.reason != Some(Reason::UnclearText) { assert!(e.conditions.iter().any(|c| c.kind == kind), "{e:?}"); }
        }
        if let Some(d) = &e.detail {
            assert!(match d.kind {
                DetailKind::Stat => DETAIL_STATS.contains(&d.value.as_str()),
                DetailKind::Element => Element::PLAYABLE.iter().any(|x| element_code(*x).as_ref() == Some(&d.value)),
                DetailKind::Status => e.domain == Some(Domain::Debuffs),
                DetailKind::Option => e.domain == Some(Domain::ConfirmedDetail),
            }, "{e:?}");
        }
        // Whatever lost names what counts instead.
        let lost = matches!(e.reason, Some(Reason::StrongerSameKind | Reason::StackingNotEstablished
            | Reason::SideNotPublished | Reason::StackingNotEvaluated | Reason::SameStatusCountedOnce));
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
            // A limit takes away, except where penalties would go below the lowest value.
            let lowest = match d.domain { Domain::Hp => -70., Domain::DoubleAttackRate | Domain::TripleAttackRate => 0., _ => f64::INFINITY };
            assert!(total <= before + 1e-6 || total == lowest, "{d:?}");
        }
        assert_eq!(d.total.is_some(), d.unit.is_some());
        let own = || v.effects.iter().filter(|e| e.domain == Some(d.domain));
        // What isn't evaluated never makes a number, and is never lost behind one.
        if own().next().is_some() && own().all(|e| e.counted.is_none()) {
            assert!(d.total.is_none_or(|_| d.base != Some(0.)), "{d:?}");
        }
        let open = own().any(|e| matches!(e.status, Status::Unsupported | Status::Unevaluated) || e.reason == Some(Reason::DependsOnBattle));
        if d.total.is_some() { assert_eq!(d.coverage, if open { Coverage::Partial } else { Coverage::NoKnownGaps }, "{d:?}"); }
        else { assert_eq!(d.certainty, Certainty::Unverified, "{d:?}"); }
        if own().all(|e| matches!(e.status, Status::Unsupported | Status::Unevaluated)) && d.base.is_none() { assert_eq!(d.coverage, Coverage::None, "{d:?}"); }
        assert!(own().all(|e| e.credit != Some(Credit::Amount) || e.certainty <= d.certainty), "{d:?}");
    }
    let mut rows = 0;
    for d in &v.domains {
        assert_eq!((d.total.is_none(), d.over_limit.is_none()), (d.reason.is_some(), d.total.is_none()), "{d:?}");
        let Some(label) = d.label else { continue };
        let shown = build.details.iter().find(|s| s.label == label).unwrap().value;
        assert!(match (shown, d.total) { (Some(a), Some(b)) => (a - b).abs() < 1e-6, (a, b) => a == b }, "{label} {shown:?} {d:?}");
        rows += 1;
    }
    assert_eq!(rows, 13);
    // Stamina, Enmity and the combined modifier multiply the domains.
    let shown = |label: &str| build.details.iter().find(|s| s.label == label).unwrap().value;
    let factor = |list: &[Domain]| list.iter().map(|d| v.domains.iter().find(|x| x.domain == *d).unwrap().total).try_fold(1., |all, t| Some(all * (1. + t? / 100.)));
    let mut product = factor(&[Domain::NormalAtk, Domain::OmegaAtk, Domain::ExAtk, Domain::OdiousAtk, Domain::ElementalAtk]);
    for (label, list) in [("Stamina", [Domain::NormalStamina, Domain::OmegaStamina, Domain::ExStamina]),
        ("Enmity (estimate)", [Domain::NormalEnmity, Domain::OmegaEnmity, Domain::ExEnmity])] {
        let own = factor(&list);
        if let (Some(a), Some(b)) = (shown(label), own) { assert!((a - (b - 1.) * 100.).abs() < 1e-6, "{label} {a} {b}"); }
        product = product.zip(shown(label)).map(|(p, s)| p * (1. + s / 100.));
    }
    // Only personal results have the combined row.
    if let Some(row) = build.details.iter().find(|s| s.label == "Combined ATK modifier") {
        assert!(match (row.value, product) { (Some(a), Some(b)) => (a / 100. + 1. - b).abs() < 1e-6, (a, b) => a == b }, "{row:?} {product:?}");
    }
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

/// c3's skill gives ATK Down by itself, and Petrified only after a Fate Episode.
#[test]
fn a_debuff_that_needs_a_fate_episode_is_named_and_never_counted() {
    let team = |row: Option<&str>| {
        let db = game(1);
        if let Some(row) = row { db.execute("INSERT INTO meta VALUES ('unlock_requirements',?1)", [row]).unwrap(); }
        let rules = Rules::load(&db).unwrap();
        let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
        enough(&mut store);
        let build = answer(&rules, &store, &ask(1)).0.build;
        assert!(build.selections.characters[..3].iter().any(|c| c.id == "c3"));
        build
    };
    let row = |built: &str| format!(r#"{{"version":1,"built_at":"{built}","skills":{{"c3:skill:1":[{{"debuffs":["petrified","atk down"],"fate_episode":6,"item":"Yupei","level":10,"text":"After"}}]}}}}"#);
    let shown = |build: &Build| -> Vec<_> {
        find(build, SourceKind::Character, Domain::Debuffs).iter().filter(|e| e.source.id == "c3")
            .map(|e| (e.detail.as_ref().unwrap().value.clone(), e.status, e.reason, e.counted)).collect()
    };
    let counts = ("atk down".to_string(), Status::Conditional, None, Some(1.));
    let (plain, noted) = (team(None), team(Some(&row("fixture"))));
    assert_eq!(shown(&plain), [counts.clone()]);
    // What the skill has by itself keeps counting, once, and the other one is only named.
    assert_eq!(shown(&noted), [counts.clone(), ("petrified".into(), Status::Unevaluated, Some(Reason::UnlockNotProven), None)]);
    // Team and ranking are the same as without it.
    assert_eq!((&plain.selections, &plain.priority), (&noted.selections, &noted.priority));
    // A row of another build says nothing about this one.
    assert_eq!(shown(&team(Some(&row("older")))), [counts]);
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
    // Only four other summons, so x fills a sub place. Its text is about another damage cap.
    for extra in store.snapshot().unwrap().copies.into_iter().filter(|c| ["s5", "s6", "s7"].contains(&c.item_id.as_str())) {
        store.remove(extra.kind, extra.uid, extra.revision).unwrap();
    }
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

fn total(build: &Build, domain: Domain) -> &DomainCoverage {
    build.evaluation.as_ref().unwrap().domains.iter().find(|d| d.domain == domain).unwrap()
}

/// A water team with a second weapon skill next to the usual ones. Three copies of it with `more`.
fn with_second(stat: &str, value: f64, more: &str) -> Build {
    let (mut store, rules) = setup_with(1, &[
        ("c1", json!({"instant": true, "ca_up": true, "bar": 20})), ("c2", json!({"protect": true})), ("c3", json!({"debuffs": ["blind"]})),
    ], &format!("{};{more}", w6(stat, value)));
    enough(&mut store);
    let copies = if more.is_empty() { 1 } else { 3 };
    let required_weapons = (0..copies).map(|_| own(&mut store, Kind::Weapon, "w6", json!({})).uid as u32).collect();
    answer(&rules, &store, &Request { required_weapons, ..ask(1) }).0.build
}

#[test]
fn only_what_was_evaluated_makes_a_total() {
    // Nothing listed: a zero that stands for something.
    let build = with_second("supplemental", 5., "");
    let none = total(&build, Domain::DefIgnored);
    assert_eq!((none.total, none.coverage, none.certainty), (Some(0.), Coverage::NoKnownGaps, Certainty::Stated));
    let flat = total(&build, Domain::SupplementalDamage);
    assert_eq!((flat.total, flat.coverage, flat.unit), (Some(5.), Coverage::NoKnownGaps, Some(Unit::Damage)));
    // Evaluated, and it gives nothing at full HP or without critical hits.
    let build = with_second("crit_damage", 20., "");
    let [crit] = find(&build, SourceKind::Weapon, Domain::CriticalDamage)[..] else { panic!() };
    assert_eq!((crit.status, crit.counted, crit.reason), (Status::Inactive, Some(0.), Some(Reason::NoCriticalRate)));
    assert_eq!((crit.conditions.last().unwrap().kind, crit.conditions.last().unwrap().state), (ConditionKind::CriticalRate, ConditionState::NotMet));
    assert_eq!(total(&build, Domain::CriticalDamage).coverage, Coverage::NoKnownGaps);

    // The same mechanics with one more effect that no rule covers. The totals are what the
    // evaluator reported, so only the effects differ.
    let mut v = *with_second("double_attack_rate", 10., "").evaluation.unwrap();
    let unread = |domain| effect(Source { kind: SourceKind::MainSummon, position: Some(0), id: "s1".into(), name: "s1".into(), ability: None }, Some(domain), "x")
        .set(Status::Unsupported, Some(Reason::NoRule));
    for domain in [Domain::DamageCap, Domain::DoubleAttackRate, Domain::TripleAttackRate] { v.effects.push(unread(domain)); }
    v.summarize();
    v.summarize();
    let of = |domain| { let d = v.domains.iter().find(|d| d.domain == domain).unwrap(); (d.total, d.base, d.reason, d.coverage, d.certainty) };
    // Unsupported only, supported and unsupported, and a base rate with something unsupported.
    assert_eq!(of(Domain::DamageCap), (None, None, Some(Reason::NoRule), Coverage::None, Certainty::Unverified));
    assert_eq!(of(Domain::DoubleAttackRate), (Some(16.5), Some(6.5), None, Coverage::Partial, Certainty::Stated));
    assert_eq!(of(Domain::TripleAttackRate), (Some(3.), Some(3.), None, Coverage::Partial, Certainty::Stated));
}

#[test]
fn a_mechanic_is_removed_with_everything_that_could_replace_it() {
    // Every copy counts its kind of weapon. Of Vivification, one is enough for the whole amount.
    let counting = |condition: &str, value: u32, cap: u32| format!("UPDATE effects SET stat='atk_per_type',modifier_group='ex',condition='{condition}',
        value_json='{{\"value\":{value},\"cap\":{cap},\"unit\":\"%\"}}' WHERE source_id LIKE 'w%:2:0';
        UPDATE weapon_skills SET name='Ironflame''s Vivification' WHERE slot=2; UPDATE weapons SET weapon_type='sabre'");
    let build = with_second("atk", 8., &counting("family:ironflame''s", 2, 20));
    let ex = find(&build, SourceKind::Weapon, Domain::ExAtk);
    assert_eq!((ex.len(), ex.iter().filter(|e| e.credit.is_some()).count()), (3, 1));
    assert!(ex.iter().filter(|e| e.credit.is_none()).all(|e| e.reason == Some(Reason::StackingNotEvaluated)));
    assert_eq!(total(&build, Domain::ExAtk).influence, Influence::Ranking);
    // Of Voltage, every copy adds its own: three times 8% for each of ten sabres, up to 80%.
    let build = with_second("atk", 8., &counting("weapon_type:sabre", 8, 80));
    let ex = find(&build, SourceKind::Weapon, Domain::ExAtk);
    assert!(ex.len() == 3 && ex.iter().all(|e| (e.status, e.counted) == (Status::Active, Some(80.))), "{ex:?}");
    let d = total(&build, Domain::ExAtk);
    assert_eq!((d.total, d.before_limit, d.over_limit, d.coverage, d.influence), (Some(80.), Some(240.), Some(160.), Coverage::NoKnownGaps, Influence::Ranking));
    // It counts, and this strategy has no use for it.
    let build = with_second("double_attack_rate", 10., "");
    let [da] = find(&build, SourceKind::Weapon, Domain::DoubleAttackRate)[..] else { panic!() };
    assert_eq!((build.strategy.as_str(), da.status, da.influence), ("Charge Attack", Status::Active, Influence::None));
}

// Charlotta, Altair and Isaac, or Zeta, Octavia and Katalina, each with two reserves that do nothing.
const CHARLOTTA: [&str; 5] = ["3040010000", "3040001000", "3040327000", "3040064000", "3040088000"];
const ZETA: [&str; 5] = ["3040323000", "3040644000", "3040054000", "3040064000", "3040088000"];

/// Ten copies of one real weapon, all locked in.
fn ten(db: &Connection, name: &str) -> Build {
    let (rules, facts) = (Rules::load(db).unwrap(), real_facts(db));
    let id: String = db.query_row("SELECT id FROM weapons WHERE name=?1 AND rarity='SSR'", [name], |r| r.get(0)).unwrap();
    let characters: Vec<String> = db.prepare("SELECT id FROM characters WHERE rarity='SSR' AND element='water' ORDER BY id").unwrap()
        .query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    let store = real(db, "water", &characters.iter().map(String::as_str).collect::<Vec<_>>(), &[id.as_str(); 10]);
    let weapon: String = db.query_row("SELECT weapon_type FROM weapons WHERE id=?1", [&id], |r| r.get(0)).unwrap();
    let class = facts.classes.iter().find(|(_, c)| c.weapons.contains(&weapon)).unwrap().0;
    let request = Request { progression: Progression::Obtainable, ..real_request(db, &facts, "atum-impossible", "water", class, Plan::Normal, 0) };
    answer(&rules, &store, &request).0.build
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn redundant_copies_never_hide_what_a_mechanic_does() {
    let db = pack();
    // Two of three count. The third may be on the other side, so nothing rules it out.
    let build = with_second("echo", 30., "SELECT 1");
    let echo = find(&build, SourceKind::Weapon, Domain::BonusDamage);
    let (used, left): (Vec<&Effect>, Vec<&Effect>) = echo.into_iter().partition(|e| e.credit.is_some());
    assert_eq!((used.len(), left.len()), (2, 1));
    assert!(used.iter().all(|e| e.counted == Some(30.) && e.certainty == Certainty::UpperBound));
    assert_eq!((left[0].status, left[0].reason, left[0].counted), (Status::Unevaluated, Some(Reason::SideNotPublished), None));
    assert_eq!(left[0].outranked_by, [used[0].id, used[1].id]);
    let d = total(&build, Domain::BonusDamage);
    assert_eq!((d.total, d.certainty, d.coverage), (Some(60.), Certainty::UpperBound, Coverage::Partial));

    // God Incoming: 30% as the main weapon, for the main character, against a foe with Glaciate.
    let build = ten(&db, "God Incoming");
    let echo = find(&build, SourceKind::Weapon, Domain::BonusDamage);
    assert_eq!(echo.len(), 10);
    for e in echo {
        let main = e.source.position == Some(0);
        let (status, reason, counted) = if main { (Status::Conditional, Reason::DependsOnBattle, None) } else { (Status::Inactive, Reason::NotMainWeapon, Some(0.)) };
        assert_eq!((e.status, e.reason, e.counted, e.credit, e.stated.map(|a| a.value)), (status, Some(reason), counted, None, Some(30.)));
        assert_eq!((e.recipients.kind, e.recipients.members.len()), (RecipientKind::Own, 1));
        let conditions: Vec<_> = e.conditions.iter().map(|c| (c.kind, c.subject.as_deref(), c.state)).collect();
        assert_eq!(conditions, [(ConditionKind::MainWeapon, None, if main { ConditionState::Met } else { ConditionState::NotMet }),
            (ConditionKind::Text, Some("against foes with Glaciate"), ConditionState::Unverified)]);
    }
    let d = total(&build, Domain::BonusDamage);
    // The nine that do nothing are evaluated, and the main weapon keeps the total partial.
    assert_eq!((d.total, d.influence, d.coverage), (Some(0.), Influence::None, Coverage::Partial));

    let build = ten(&db, "Leviathan Gaze Mare");
    let ex = find(&build, SourceKind::Weapon, Domain::ExAtk);
    assert_eq!((ex.len(), ex.iter().filter(|e| e.credit.is_some()).count()), (10, 1));
    assert!(ex.iter().all(|e| e.credit.is_some() || (e.status, e.reason) == (Status::Unevaluated, Some(Reason::StackingNotEvaluated))));
    let d = total(&build, Domain::ExAtk);
    assert_eq!((d.total, d.influence, d.coverage), (Some(20.), Influence::Ranking, Coverage::Partial));
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn real_support_skills_are_reported_as_they_work() {
    let db = pack();
    let (rules, facts) = (Rules::load(&db).unwrap(), real_facts(&db));
    let grid: Vec<String> = db.prepare("SELECT id FROM weapons WHERE rarity='SSR' AND element='water' AND weapon_type<>'boost' ORDER BY id").unwrap()
        .query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    let grid: Vec<&str> = grid.iter().map(String::as_str).collect();
    // The number of statuses counts only ones the evaluator knows.
    assert!(facts.actors.values().flat_map(|a| &a.skills).flat_map(|s| &s.debuffs).all(|d| DEBUFFS.contains(&d.as_str())));
    let team = |party: &[&str], plan| {
        let store = real(&db, "water", party, &grid);
        let request = Request { progression: Progression::Obtainable, ..real_request(&db, &facts, "atum-impossible", "water", "100301_sw", plan, 0) };
        answer(&rules, &store, &request).0.build
    };
    // Charlotta in the front line. Her boost is counted from the reserve only.
    let build = team(&CHARLOTTA, Plan::Charge);
    let [bar] = find(&build, SourceKind::Character, Domain::StartingChargeBar)[..] else { panic!("{:?}", build.front) };
    assert_eq!((bar.source.id.as_str(), bar.stated.unwrap().value, bar.status, bar.counted), ("3040010000", 5., Status::Unsupported, None));
    let d = total(&build, Domain::StartingChargeBar);
    assert_eq!((d.total, d.reason, d.coverage, d.certainty), (None, Some(Reason::FrontLineNotCounted), Coverage::None, Certainty::Unverified));
    // Zeta's Arvess Resonance: her own triple attacks are certain, the bonus damage needs one.
    let build = team(&ZETA, Plan::Normal);
    let effects = &build.evaluation.as_ref().unwrap().effects;
    let of = |domain| effects.iter().find(|e| e.source.id == "3040323000" && e.domain == Some(domain)).unwrap();
    assert_eq!(of(Domain::GuaranteedTripleAttack).status, Status::Active);
    let bonus = of(Domain::BonusDamageOnTripleAttacks);
    assert_eq!((bonus.status, bonus.credit, bonus.recipients.kind), (Status::Conditional, Some(Credit::Presence), RecipientKind::ElementAllies));
    assert_eq!(bonus.conditions, [condition(ConditionKind::TripleAttack, "", ConditionState::Unverified)]);
}

/// Two types of Stamina, one skill whose stacking isn't published, and that skill alone.
#[test]
fn stamina_of_several_types_multiplies_and_an_unpublished_one_is_no_zero() {
    let team = |groups: &[&str]| {
        let (mut store, _) = setup(0);
        enough(&mut store);
        let db = game(0);
        for (n, group) in groups.iter().enumerate() {
            for i in 1..=5 {
                let slot = n + 2;
                db.execute_batch(&format!("INSERT INTO weapon_skills(weapon_id,slot,name,icon) VALUES ('w{i}',{slot},'Second','i');
                    INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,certainty) VALUES
                    ('weapon_skill','w{i}:{slot}:0','stamina','{group}','{{\"unit\":\"%\",\"levels\":[1,10,15],\"values\":[2,2,2]}}','documented')")).unwrap();
            }
        }
        answer(&Rules::load(&db).unwrap(), &store, &ask(0)).0
    };
    let row = |r: &Recommendation, label: &str| r.build.details.iter().find(|s| s.label == label).unwrap().value;
    // Ten weapons: 20% Normal and 20% EX, which is 44%. Normal and Elemental ATK are 145% and 280%.
    for groups in [&["normal", "ex"][..], &["normal", "ex", "odious"]] {
        let r = team(groups);
        assert!((row(&r, "Stamina").unwrap() - 44.).abs() < 1e-9);
        assert_eq!(row(&r, "Normal ATK"), Some(145.));
        assert!((row(&r, "Combined ATK modifier").unwrap() - (2.45 * 3.8 * 1.44 - 1.) * 100.).abs() < 1e-9);
        let odious = find(&r.build, SourceKind::Weapon, Domain::OdiousStamina);
        assert_eq!(odious.len(), if groups.len() == 3 { 10 } else { 0 });
        assert!(odious.iter().all(|e| (e.status, e.reason) == (Status::Unsupported, Some(Reason::StackingNotPublished))));
    }
    let r = team(&["odious"]);
    assert_eq!((row(&r, "Stamina"), row(&r, "Combined ATK modifier"), row(&r, "Enmity (estimate)")), (None, None, Some(0.)));
    assert_eq!(row(&r, "Normal ATK"), Some(145.));
}
