//! Report only the winning evaluation. Percentages are points, never fractions.
use super::*;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Stat {
    pub group: &'static str,
    pub label: String,
    pub value: Option<f64>,
    pub unit: &'static str,
    pub condition: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Evidence {
    Encounter { message: String },
    Strategy { message: String },
    Synergy { message: String },
    Skill { actor_id: String, actor: String, source: String, skill: String, effects: Vec<String> },
    Equipment { message: String },
    Summon { id: String, slot: usize, message: String },
}

impl Evidence {
    // Preserve the text contract of the headless review tools.
    pub(super) fn review(&self) -> String {
        match self {
            Self::Skill { actor, source, skill, effects, .. } =>
                format!("{actor} · {skill} [{source}] — {}", effects.join(", ")),
            Self::Encounter { message } | Self::Strategy { message } | Self::Synergy { message }
            | Self::Equipment { message } | Self::Summon { message, .. } => message.clone(),
        }
    }
}

pub(super) fn setup(gear: &Gear, raid: &Encounter) -> Vec<Stat> {
    let g = &gear.grid;
    let mut rows = Vec::new();
    let mut row = |group, label: &str, value, unit, condition: Option<&str>| {
        rows.push(Stat { group, label: label.into(), value, unit, condition: condition.map(str::to_owned) });
    };
    row("Setup", "Character HP", None, "", None);
    row("Setup", "Character ATK", None, "", None);
    row("Setup", "Equipment ATK", Some(g.base_atk), "", None);
    let setup = Some("Selected grid, auras and encounter");
    row("Setup", "Max HP modifier", Some(g.hp), "%", setup);
    if g.added_hp != 0. {
        row("Setup", "Flat max HP per ally", Some(g.added_hp), "HP", Some("Selected main and support auras"));
    }
    for (label, value) in [
        ("Normal ATK", g.normal), ("Omega ATK", g.omega), ("EX ATK", g.ex),
        ("Odious ATK", g.odious), ("Elemental ATK", g.elemental),
    ] {
        row("ATK modifiers", label, Some(value), "%", Some("Full HP, equipped auras and elemental advantage"));
    }
    // Normal, Omega and EX multiplied.
    for (label, all) in [("Stamina", g.stamina), ("Enmity (estimate)", g.enmity)] {
        row("Weapon skills", label, Some((all.factor() - 1.) * 100.), "%", Some("Full HP · multiplies with ATK"));
    }
    row("Weapon skills", "Normal skill boost from weapons", Some(g.weapon_boost_normal), "%", None);
    row("Weapon skills", "Omega skill boost from weapons", Some(g.weapon_boost_omega), "%", None);
    if gear.family_count > 0 {
        if let (Some(family), Some(amount)) = (&raid.family, raid.boost) {
            row("Weapon skills", "Encounter boost", Some(amount as f64), "%", Some(&format!("{family} weapon skills")));
        }
    }
    // The reviewed P4 teams only know sub allies and Omega skills.
    let names = if gear.amplified { [Some("Normal boost from characters"), Some("Omega boost from characters")] } else { [None, Some("Reserve boost")] };
    let from = if gear.amplified { "Passives of characters in the team" } else { "Matching family and reserve passive" };
    for (label, value) in names.into_iter().zip(gear.passives).filter(|(_, v)| *v > 0) {
        let Some(label) = label else { continue };
        row("Weapon skills", label, Some(value as f64), "%", Some(from));
    }
    for (label, value) in [
        ("Double attack rate incl. base", g.double_attack), ("Triple attack rate incl. base", g.triple_attack),
        ("Damage cap (estimate)", g.damage_cap), ("Amplification", g.amplify),
        ("Bonus damage (upper bound)", g.echo), ("Expected critical bonus", g.crit),
        ("DEF ignored", g.def_ignore),
    ] {
        row("Other effects", label, Some(value), "%", setup);
    }
    row("Other effects", "Supplemental damage", Some(g.supplemental), "", setup);
    rows
}

pub(super) fn aura(label: String, b: &Bonus, condition: Option<String>) -> Stat {
    let unit = if b.stat == "added_hp" { "HP" } else { "%" };
    Stat { group: "Summon auras", label, value: Some(b.value), unit, condition }
}

const ATK_FACTORS: [&str; 7] = ["Normal ATK", "Omega ATK", "EX ATK", "Odious ATK", "Elemental ATK", "Stamina", "Enmity (estimate)"];

/// Two numbers that follow from others, next to the rows they belong to. `hp` is the HP of the
/// pieces behind "Equipment ATK", or `None` if one of them isn't known.
pub(super) fn derived(rows: &mut Vec<Stat>, hp: Option<f64>) {
    let mut after = |label: &str, new: Stat| {
        if let Some(n) = rows.iter().position(|r| r.label == label) { rows.insert(n + 1, new); }
    };
    after("Equipment ATK", Stat {
        group: "Setup", label: "Equipment HP".into(), value: hp, unit: "",
        condition: Some("Ten weapons, the main summon and four stat subs. Not a character's HP".into()),
    });
    // Skills of one type add up and the types multiply. So do Stamina and Enmity.
    let factors: Vec<_> = ATK_FACTORS.iter().map(|l| rows.iter().find(|r| r.label == *l).and_then(|r| r.value)).collect();
    let product = factors.into_iter().try_fold(1., |all, v| Some(all * (1. + v? / 100.)));
    if let Some(n) = rows.iter().position(|r| r.label == "Elemental ATK") {
        rows.insert(n + 1, Stat {
            group: "ATK modifiers", label: "Combined ATK modifier".into(), value: product.map(|p| (p - 1.) * 100.), unit: "%",
            condition: Some("Normal, Omega, EX, Odious and Elemental ATK, Stamina and Enmity multiplied. No critical hits, caps, DEF or character ATK".into()),
        });
    }
}
