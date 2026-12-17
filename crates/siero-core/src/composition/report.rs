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
    for (label, value) in [
        ("Normal ATK", g.normal), ("Omega ATK", g.omega), ("EX ATK", g.ex),
        ("Odious ATK", g.odious), ("Elemental ATK", g.elemental),
    ] {
        row("ATK modifiers", label, Some(value), "%", Some("Full HP, equipped auras and elemental advantage"));
    }
    for (label, value) in [("Stamina", g.stamina), ("Enmity (estimate)", g.enmity)] {
        row("Weapon skills", label, Some(value), "%", Some("Full HP · already included in ATK"));
    }
    row("Weapon skills", "Normal skill boost from weapons", Some(g.weapon_boost_normal), "%", None);
    row("Weapon skills", "Omega skill boost from weapons", Some(g.weapon_boost_omega), "%", None);
    if gear.family_count > 0 {
        if let (Some(family), Some(amount)) = (&raid.family, raid.boost) {
            row("Weapon skills", "Encounter boost", Some(amount as f64), "%", Some(&format!("{family} weapon skills")));
        }
    }
    if gear.reserve_boost > 0 {
        row("Weapon skills", "Reserve boost", Some(gear.reserve_boost as f64), "%", Some("Matching family and reserve passive"));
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
    Stat { group: "Summon auras", label, value: Some(b.value), unit: "%", condition }
}
