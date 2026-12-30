//! Everything a result can contain, for the check that nothing reaches a player unnoticed.
use super::*;
use serde_json::{json, Value};

fn need() -> needs::Need {
    let text = || Some("text".to_string());
    needs::Need {
        key: "key".into(), within: Within::OneTurn, answers_to: text(), clause: text(), combine: Combine::Any, check: Some(0), fit: NeedFit::Short,
        with_conditions: Some(true), spare: Some(true), limits: vec![NeedLimit::TimingNotVerified],
        triggers: vec![needs::Trigger { kind: TriggerKind::Other, value: Some(1.), from: Some(1.), to: Some(1.), phase: Some(1), text: text() }],
        goals: vec![needs::Goal {
            kind: GoalKind::Other, skill: text(), amount: Some(1.), unit: Some(Unit::Hits), times: Some(1.), status: text(), listed: Some(1.), reached: Some(true),
        }],
        answers: vec![needs::Answer {
            key: String::new(),
            source: Source { kind: SourceKind::Character, position: Some(0), id: "id".into(), name: "name".into(), ability: text() },
            amount: Some(1.), unit: Some(Unit::Hits), cooldown: Some(1), ready_in: Some(1), once: Some(true), linked: Some(true),
            conditions: vec![needs::NeedCondition { kind: NeedConditionKind::Text, text: text(), amount: Some(1.) }],
            counts: true, essential: Some(true), also_for: vec!["key".into()], immune_statuses: vec!["text".into()], limits: vec![AnswerLimit::OneUse],
        }],
    }
}

/// One of everything. A new field doesn't compile until it is added here.
fn sample() -> desktop::Recommendation {
    let source = Source { kind: SourceKind::Weapon, position: Some(0), id: "id".into(), name: "name".into(), ability: Some("skill".into()) };
    let amount = Some(1.);
    let subject = Subject { kind: SourceKind::Class, position: Some(0) };
    let evaluation = Evaluation {
        version: VERSION,
        reference: Reference { hp: 100., moment: Moment::WholeKit, elemental_advantage: true, charge_attacks: true },
        effects: vec![Effect {
            id: 0, outranked_by: vec![1], source, domain: Some(Domain::Hp), detail: detail(DetailKind::Stat, DETAIL_STATS[0]), status: Status::Active, reason: Some(Reason::NoRule),
            stated: Some(Amount { value: 1., unit: Unit::Percent }), counted: amount, credit: Some(Credit::Amount),
            recipients: Recipients { kind: RecipientKind::Named, members: vec![subject] },
            conditions: vec![Condition {
                subject: Some("text".into()), ..threshold(ConditionKind::Hp, Operator::Is, 100., ConditionState::Met)
            }],
            timing: Timing::Passive, certainty: Certainty::Stated, influence: Influence::None, key: String::new(),
        }],
        domains: vec![DomainCoverage {
            domain: Domain::Hp, unit: Some(Unit::Percent), total: amount, base: amount, before_limit: amount, over_limit: amount,
            reason: Some(Reason::NoRule), label: label(Domain::Hp), certainty: Certainty::Stated,
            influence: Influence::None, coverage: Coverage::Partial, counts: Counts::default(), number: None,
        }],
        assets: vec![AssetCoverage {
            kind: SourceKind::Weapon, position: Some(0), id: "id".into(), name: "name".into(), copy_uid: Some("1".into()),
            standing: Some(Standing::Confirmed), coverage: Coverage::Partial,
            counts: Counts::default(), gaps: vec![AssetGap::SubAuraNotListed],
        }],
        checks: vec![Check {
            kind: CheckKind::Guard, needed: amount, available: amount, unit: Some(Unit::Hits), state: CheckState::NotEvaluated,
            required: true, clause: Some("clause".into()), effects: vec![0], by: vec![],
        }],
        needs_coverage: NeedsCoverage::Read, needs: vec![need()],
        coverage: Coverage::Partial, counts: Counts::default(), unassigned: 0, list_complete: false,
        notices: vec![Notice { code: NoticeCode::LimitedUtility, subjects: vec![subject], value: amount }], outside: vec![Outside::CharacterHp],
    };
    let text = || "text".to_string();
    let selection = || vec![Selection { copy_uid: Some(1), ..Selection::new("id", "name") }];
    desktop::Recommendation {
        element: Element::Water,
        inventory_label: Some("label"),
        build: Build {
            ranked: Default::default(),
            selections: Selections { characters: selection(), weapons: selection(), summons: selection() },
            details: vec![Stat { group: "group", label: text(), value: amount, unit: "%", condition: Some(text()) }],
            evidence: vec![
                Evidence::Encounter { message: text() }, Evidence::Strategy { message: text() }, Evidence::Synergy { message: text() },
                Evidence::Skill { actor_id: text(), actor: text(), source: text(), skill: text(), effects: vec![text()] },
                Evidence::Equipment { message: text() }, Evidence::Summon { id: text(), slot: 0, message: text() },
            ],
            raid_id: text(), class_id: text(), encounter_digest: text(), strategy: text(), class: text(), skills: vec![text()],
            front: vec![text()], reserves: vec![text()], weapons: vec![text()], summons: vec![text()], reasons: vec![text()],
            limits: vec![text()], evaluated: 1, priority: vec![1], evaluation: Some(Box::new(evaluation)),
        },
    }
}

fn paths(value: &Value, at: &str, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => for (key, value) in map {
            paths(value, &if at.is_empty() { key.clone() } else { format!("{at}.{key}") }, found);
        },
        Value::Array(list) => for value in list { paths(value, &format!("{at}[]"), found); },
        _ => { found.insert(at.into()); }
    }
}

/// The Details rows without a name in their label, made by the code that makes them.
fn labels() -> BTreeSet<String> {
    let raid = |focus: &str| -> Encounter {
        serde_json::from_value(json!({
            "foe": "fire", "digest": "", "party_pressure": true, "hits": 1, "debuffs": 1, "family": "x", "boost": 1,
            "window": { "focus": focus, "clause": "x", "target": 1 },
        })).expect("a complete encounter")
    };
    let gear = Gear {
        hand_and_subs: vec![], summons: vec![], reserve: [""; 2], reserve_names: [""; 2],
        grid: engine::Breakdown { added_hp: 25_000., ..Default::default() }, ca_weapon: false, no_bar: false,
        family_count: 1, starting_bar: 0, passives: [1; 2], front: [""; 3], sub_cap: 0., sub_hp: 0., advantage: 0., sub_boosts: [0.; 2], amplified: false, dominion: None,
    };
    let mut rows = Vec::new();
    for focus in ["skill_damage", "charge_or_skill", "debuff", "normal_or_skill", "dispel"] {
        let raid = raid(focus);
        rows.extend(report::setup(&gear, &raid));
        rows.extend(report::setup(&Gear { amplified: true, ..gear.clone() }, &raid));
        interactions::encounter(&raid, Summary::default(), &mut rows);
    }
    report::derived(&mut rows, None);
    rows.into_iter().map(|r| r.label).collect()
}

/// Every field, code and fixed Details label of a result. The interface's presentation list has
/// to have an entry for each. `named_labels` shows one example of each label with a name in it.
pub fn contract() -> String {
    let mut fields = BTreeSet::new();
    paths(&serde_json::to_value(sample()).expect("plain data"), "", &mut fields);
    let mut codes = vocabulary();
    let personal = personal::reply::codes();
    // The same values as in the reply, where the compiler checks that none is missing.
    codes.insert("Standing", personal["Standing"].iter().map(|code| json!(code)).collect());
    let contract = json!({
        "version": VERSION,
        "fields": fields,
        "codes": codes,
        // What a team from the registered Inventory adds. See `personal::reply`.
        "personal": personal,
        // The closed sets behind an open text.
        "values": { "stat": DETAIL_STATS, "element": Element::PLAYABLE.map(element_code) },
        "labels": labels(),
        "named_labels": [
            "Main · Name · omega weapon skill boost", "Support · Name · normal weapon skill boost", "Main · Name · elemental ATK",
            "Support · Name · normal ATK", "Main · Name · normal HP", "Main · Name · other damage cap", "Main · Name · flat max HP per ally",
            "Sub · Name · hp", "Sub · Name · damage cap", "Sub · Name · advantage",
            "Sub · Name · normal weapon skills", "Sub · Name · omega weapon skills",
            "Name #1 SL15 · atk", "Name #1 SL15 · hp", "Name #1 SL15 · double attack rate", "Name #1 SL15 · triple attack rate",
            "Name #1 SL15 · critical rate", "Name #1 SL15 · sabre atk", "Name #1 SL15 · sabre hp", "Name #1 SL15 · dagger atk", "Name #1 SL15 · dagger hp", "Name #1 SL15 · chain cap",
            "Name · primal normal atk", "Name · human/geonoid/primal/other ex atk", "Name · dagger ex atk", "Name · dagger elemental atk",
            "Name · Skill · Listed hits",
        ],
    });
    format!("// Written by the engine. Don't edit it. See docs/p5-contract.md.\nexport default {} as const;\n",
        serde_json::to_string_pretty(&contract).expect("plain data"))
}
