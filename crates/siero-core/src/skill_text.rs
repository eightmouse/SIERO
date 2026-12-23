//! Limits that a weapon skill's text states and the pack's effects leave out.
//!
//! The pack reads numbers out of these texts, and some numbers from the skill's name. It can lose
//! that they need the main weapon slot, reach only the main character or depend on something in
//! battle. Each limit becomes a part of the effect's condition:
//!
//! - `main_weapon`: only from the main weapon slot.
//! - `mc_only`: reaches only the main character.
//! - `battle:<wording>`: depends on something in battle.
//! - `unclear`: the text doesn't state this number for this stat.

/// Words in the same sentence as a number that make it hold only sometimes.
const SOMETIMES: [&str; 28] = [
    "against ", "to a foe with", "when foe", "when the foe", "when mc ", "when the mc ", "when not", "when under", "when double", "when hp",
    "while ", "upon ", "after ", "chance to", "for the first", "based on", "number of", "turns passed", "to critical hits",
    "critical hit damage cap", "critical hit dmg cap", "on one-foe attack", "one-foe attack", "on multiattacks", "triple attacks.",
    "single attacks", "every turn", "allies with ",
];

/// The words a stat goes by. Several stats share a phrase, and then all of them fit.
fn names(stat: &str) -> &'static [&'static str] {
    match stat {
        "double_attack_rate" => &["double attack rate", "multiattack rate"],
        "triple_attack_rate" => &["triple attack rate", "multiattack rate"],
        "damage_cap" => &["damage cap", "dmg cap"],
        "skill_damage_cap" => &["skill damage cap", "skill dmg cap"],
        "ougi_damage" => &["charge attack damage", "charge attack dmg", "c.a. damage", "c.a. dmg"],
        "ougi_damage_cap" => &["charge attack damage cap", "charge attack dmg cap", "c.a. damage cap", "c.a. dmg cap"],
        "charge_gain" => &["charge bar gain"],
        "critical_rate" => &["critical hit rate"],
        "echo" => &["bonus"],
        "defense" => &["def"],
        "normal_amp" => &["amplify normal attack"],
        "hp" => &["hp"],
        "atk" => &["atk"],
        _ => &[],
    }
}

/// "25px|link=GlaciateGlaciateMultiattack rate is ..." is an icon, its link, the name, and the
/// name's explanation without anything between them. Keeps the name and drops the rest.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for (n, part) in text.split("25px|link=").enumerate() {
        if n == 0 { out.push_str(part); continue; }
        let part = part.strip_prefix("Status Effects").unwrap_or(part);
        let chars: Vec<char> = part.chars().collect();
        let end = (1..chars.len()).find(|&i| chars[i - 1].is_lowercase() && chars[i].is_uppercase()).unwrap_or(chars.len());
        let name: String = chars[..end].iter().collect();
        // "Charmed" followed by the icon of "Charm" is one status.
        if !out.trim_end().rsplit(' ').next().is_some_and(|word| word.starts_with(&name)) { out.push_str(&name); }
        // The explanation ends with the line.
        if let Some(rest) = part.split_once('\n') { out.push(' '); out.push_str(rest.1); }
    }
    out
}

/// Where the next percentage starts.
fn next_number(text: &str) -> usize {
    let Some(percent) = text.find('%') else { return text.len() };
    percent - text[..percent].bytes().rev().take_while(|b| b.is_ascii_digit() || *b == b'.').count()
}

/// "25% boost to Fire MC's ATK." names no other recipient. Its further sentences don't either.
fn only_mcs(lower: &str) -> bool {
    !lower.contains("allies") && lower.match_indices(" mc's ").any(|(at, _)| {
        lower[..at].rsplit_once("boost to").is_some_and(|(_, element)| element.split_whitespace().count() <= 1)
    })
}

/// The limits on one effect, as condition parts.
pub(crate) fn limits(text: &str, stat: &str, value: f64) -> Vec<String> {
    let lower = text.to_lowercase();
    let main = lower.contains("when main weapon");
    let mc = lower.contains("(mc only)") || lower.trim_start().starts_with("mc only") || only_mcs(&lower);
    let mut parts = Vec::new();
    if main { parts.push("main_weapon".to_string()); }
    if mc { parts.push("mc_only".to_string()); }
    // These carry their own condition: HP, or the weapons they count.
    if matches!(stat, "stamina" | "enmity" | "aura_boost") || (stat.ends_with("_per_type") && !main && !mc) { return parts; }

    let number = format!("{value}%");
    // A rate that grows with every turn has no single number.
    let mut sometimes = lower.contains("based on turns passed").then(|| "based on turns passed".to_string());
    let (mut heading, mut found) = (None, sometimes.is_some());
    for line in plain(text).lines().map(str::trim) {
        for sentence in line.split_inclusive(". ") {
            // The slot and the recipient are known by now. Same length, so that places still match.
            let mut low = sentence.to_ascii_lowercase();
            for known in ["when main weapon", "(mc only)", "mc only:"] { low = low.replace(known, &" ".repeat(known.len())); }
            let stated = low.match_indices(&number).any(|(at, _)| {
                // Up to the next number. A skill can state several.
                let (before, after) = (&low[..at], &low[at + number.len()..]);
                let own = &after[..next_number(after)];
                !before.ends_with(|c: char| c.is_ascii_digit() || c == '.')
                    && names(stat).iter().any(|n| own.contains(n) || (stat == "normal_amp" && before.contains(n)))
                    && !(stat == "damage_cap" && ["skill damage cap", "skill dmg cap", "attack damage cap", "c.a. damage cap"].iter()
                        .any(|n| own.contains(n) && !own.contains("normal attack") && !own.contains("one-foe attack")))
            });
            if !stated { continue; }
            found = true;
            if let Some(at) = SOMETIMES.iter().filter_map(|w| low.find(w)).min() {
                sometimes = Some(sentence[at..].trim().trim_end_matches(['.', ' ']).to_string());
            } else if heading.is_some() {
                sometimes = heading.clone();
            }
        }
        // "In order, for each sabre:" puts a condition on everything below. A needed boost to
        // weapon skills is one the pack keeps.
        let low = line.to_ascii_lowercase();
        if low.ends_with(':') && !low.ends_with("or above:") && !low.replace("(mc only)", "").trim_end_matches([':', ' ']).ends_with("when main weapon") {
            heading = Some(line.trim_end_matches(':').to_string());
        }
    }
    if let Some(wording) = sometimes {
        parts.push(format!("battle:{}", wording.replace(';', ",")));
    } else if !found && (main || mc) {
        parts.push("unclear".into());
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_limits_its_numbers() {
        let of = |text: &str, stat: &str, value: f64| limits(text, stat, value).join(";");
        // Every example is a skill of the pack.
        let tuna = "When main weapon (MC only): 30% Bonus Water DMG effect against foes with 25px|link=GlaciateGlaciateMultiattack rate is lowered based on lvl (Max: 10 / Can't be removed)\n.";
        assert_eq!(of(tuna, "echo", 30.), "main_weapon;mc_only;battle:against foes with Glaciate");
        let artistry = "When main weapon (MC only): 20% boost to double attack rate and 10% boost to triple attack rate.";
        assert_eq!(of(artistry, "double_attack_rate", 20.), "main_weapon;mc_only");
        assert_eq!(of(artistry, "triple_attack_rate", 10.), "main_weapon;mc_only");
        // The pack read this one as Voltage, because of its name.
        let excess = "When main weapon (MC only): Chance to gain 25px|link=Status EffectsDA Up (Stackable)Double attack rate is boosted (Stackable) / Duration: Indefinite upon one-foe attacks.";
        assert_eq!(of(excess, "atk_per_type", 4.), "main_weapon;mc_only;unclear");
        assert_eq!(of("When main weapon: 10% boost to Earth allies' charge attack damage.", "ougi_damage", 10.), "main_weapon");
        assert_eq!(of("When main weapon: 5% boost to all allies' critical hit DMG cap.", "damage_cap", 5.), "main_weapon;battle:critical hit DMG cap");
        assert_eq!(of("10% Bonus Wind DMG effect to wind allies against foes with Bounty effect", "echo", 10.), "battle:against foes with Bounty effect");
        assert_eq!(of("Boost to wind allies' multiattack rate based on turns passed.", "double_attack_rate", 0.25), "battle:based on turns passed");
    }

    #[test]
    fn a_boost_to_the_main_character_stays_with_them() {
        let of = |text: &str, stat: &str, value: f64| limits(text, stat, value).join(";");
        let first = "25% boost to Fire MC's ATKMultiplier: EX. \n15% Bonus Destruction DMG effect.";
        assert_eq!(of(first, "atk", 25.), "mc_only");
        // No recipient of its own, in a skill that names only the main character.
        assert_eq!(of(first, "echo", 15.), "mc_only");
        assert_eq!(of("7% boost to MC's charge bar gain.", "charge_gain", 7.), "mc_only");
        let godstrike = |who: &str| format!("10% boost to Water {who} normal attack damage cap, supplement normal attack damage (Damage cap: 20,000).");
        assert_eq!(of(&godstrike("MC's"), "damage_cap", 10.), "mc_only");
        assert_eq!(of(&godstrike("allies'"), "damage_cap", 10.), "");
        // The main character's HP decides the size here, and everyone gets it.
        assert_eq!(of("Big boost to all allies' ATK based on how low MC's HP is.", "atk", 18.), "");
    }

    #[test]
    fn unlimited_skills_stay_as_they_are() {
        for (text, stat, value) in [
            ("Big boost to water allies' ATK", "atk", 18.),
            ("Big boost to wind allies' ATK / Take DMG worth 20% of max HP at battle start", "atk", 18.),
            ("Big boost to dark allies' ATK\nTake 5% damageBased on max HP. every turn", "atk", 18.),
            ("Medium boost to dark allies' ATK based on how high HP is", "stamina", 65.),
            ("Boost to all allies' ATK based on how many sabres are equipped", "atk_per_type", 8.),
            ("When any of Fire Omega, Fire Taboo, or Fire Optimus weapon skills have a boost of 280% or above: \n20% boost to Fire allies' ATK and 15% boost to Fire allies' DEF.", "defense", 15.),
        ] {
            assert!(limits(text, stat, value).is_empty(), "{text}");
        }
    }

    /// Looks for the same limits with plain SQL, over every SSR weapon skill of the pack.
    #[test]
    #[ignore = "needs SIERO_PACK"]
    fn no_skill_of_the_pack_loses_a_limit() {
        let db = rusqlite::Connection::open(std::env::var("SIERO_PACK").unwrap()).unwrap();
        for (like, part, least) in [("%when main weapon%", "main_weapon", 190), ("%(mc only)%", "mc_only", 150), ("%bonus%effect%against foes with%", "battle:", 10)] {
            let mut query = db.prepare("SELECT s.description,e.stat,e.modifier_group,e.value_json,w.max_uncap FROM weapon_skills s JOIN weapons w ON w.id=s.weapon_id
                JOIN effects e ON e.source_kind='weapon_skill' AND e.source_id=s.weapon_id||':'||s.slot||':'||s.unlock_level
                WHERE w.rarity='SSR' AND lower(s.description) LIKE ?1").unwrap();
            let mut rows = query.query([like]).unwrap();
            let mut seen = 0;
            while let Some(r) = rows.next().unwrap() {
                let (text, stat, group, json, top): (String, String, String, String, u32) =
                    (r.get(0).unwrap(), r.get(1).unwrap(), r.get(2).unwrap(), r.get(3).unwrap(), r.get(4).unwrap());
                let b = crate::engine::bonus_from_json(&stat, &group, &json, crate::engine::skill_level_for_uncap(top), None).unwrap();
                assert!(limits(&text, &stat, b.value).iter().any(|p| p.starts_with(part)), "{part}: {text}");
                seen += 1;
            }
            assert!(seen >= least, "{like}: {seen}");
        }
    }

    /// The effects of "when main weapon" skills one by one, so that none is lost or invented.
    #[test]
    #[ignore = "needs SIERO_PACK"]
    fn main_weapon_skills_give_the_effects_their_text_states() {
        use std::collections::BTreeSet;
        let list: serde_json::Value = serde_json::from_str(include_str!("../fixtures/main_weapon_effects.json")).unwrap();
        let text = |v: &serde_json::Value| v.as_str().unwrap().to_string();
        let expected: BTreeSet<(String, String)> = list["expected"].as_object().unwrap().iter()
            .flat_map(|(id, stats)| stats.as_array().unwrap().iter().map(|s| (id.clone(), text(s)))).collect();
        let misread: BTreeSet<(String, String)> = list["misread"].as_array().unwrap().iter().map(|r| (text(&r["skill"]), text(&r["stat"]))).collect();
        assert_eq!((expected.len(), misread.len()), (181, 14));
        let db = rusqlite::Connection::open(std::env::var("SIERO_PACK").unwrap()).unwrap();
        let mut query = db.prepare("SELECT e.source_id,e.stat,e.modifier_group,e.value_json,s.description FROM weapon_skills s JOIN weapons w ON w.id=s.weapon_id
            JOIN effects e ON e.source_kind='weapon_skill' AND e.source_id=s.weapon_id||':'||s.slot||':'||s.unlock_level
            WHERE w.rarity='SSR' AND lower(s.description) LIKE '%when main weapon%'").unwrap();
        let (mut found, mut wrong) = (BTreeSet::new(), BTreeSet::new());
        let mut rows = query.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let (id, stat, group, json, words): (String, String, String, String, String) =
                (r.get(0).unwrap(), r.get(1).unwrap(), r.get(2).unwrap(), r.get(3).unwrap(), r.get(4).unwrap());
            let key = (id, stat);
            if !misread.contains(&key) { assert!(found.insert(key)); continue; }
            // Until it is replaced, a misread number must not reach a total, not even from the main weapon.
            let mut b = crate::engine::bonus_from_json(&key.1, &group, &json, 15, None).unwrap();
            b.condition = Some(limits(&words, &key.1, b.value).join(";"));
            assert!(crate::engine::placed(&b, 0).is_some() || key.1 == "debuff_resistance", "{key:?}");
            wrong.insert(key);
        }
        assert_eq!(found, expected);
        // The approved catalog still has all 14. A corrected one has none, and one that has some lost its correction.
        // Once the corrected equipment data is integrated, only "none" may stay here.
        assert!(wrong.is_empty() || wrong == misread, "misread effects are back: {wrong:?}");
    }
}
