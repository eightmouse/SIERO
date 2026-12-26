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
//! - `race:<a>|<b>`: reaches only characters of these races. `main_character` stands for the MC
//!   where a source says so apart from the race.
//! - `recipients:<wording>`: reaches only some allies, and nothing here can tell which.
//! - `cost:<wording>`: the skill also takes something away that no rule evaluates.
//!
//! What a text takes away with a known rule comes from [`penalties`]. [`ex_atk`] reads the one gain
//! that the pack leaves out of texts whose other effect it has.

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

/// Races as the texts write them. Two names of a race in the pack never share one here.
const RACES: [(&str, &str); 9] = [
    ("human", "human"), ("geonoid", "geonoid"), ("erune", "erune"), ("levleath", "levleath"), ("draph", "draph"),
    ("grokkle", "grokkle"), ("harvin", "harvin"), ("wolvir", "wolvir"), ("primal", "primal"),
];
/// The MC in a list of races. Their own race is flagged as Other (gbf.wiki, Main Character).
pub(crate) const MAIN_CHARACTER: &str = "main_character";

/// The words of a text without spaces, punctuation and the ending of a possessive or plural.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.strip_suffix('s').unwrap_or(w))
}

/// The sentences of a text. The pack writes some line breaks as " / ".
fn sentences(text: &str) -> impl Iterator<Item = &str> {
    text.lines().flat_map(|l| l.split(" / ")).flat_map(|l| l.split(". ")).map(str::trim).filter(|s| !s.is_empty())
}

/// Who an effect on this stat reaches, if the text limits it to some allies.
fn recipients(text: &str, stat: &str) -> Option<String> {
    let stats: &[&str] = if matches!(stat, "stamina" | "enmity") { &["atk"] } else { names(stat) };
    let low = plain(text).to_lowercase();
    let mut limited = false;
    let mut races: Vec<&str> = Vec::new();
    for sentence in sentences(&low) {
        let named: Vec<_> = words(sentence).filter_map(|w| RACES.iter().find(|r| r.0 == w)).map(|r| r.1).collect();
        // "a fire ally in second position", "male light allies' DEF", "healing type allies"
        let other = ["ally in ", " position", "male ", "type allies"].iter().any(|w| sentence.contains(w)) && sentence.contains(" all");
        if named.is_empty() && !other { continue; }
        limited = true;
        if !stats.is_empty() && !stats.iter().any(|s| sentence.contains(s)) { continue; }
        // The number of characters of a race decides the amount. Nothing here counts them.
        if other || sentence.contains("number of") || !sentence.contains("boost to") {
            return Some(format!("recipients:{}", sentence.trim().trim_end_matches('.').replace(';', ",")));
        }
        races.extend(named);
    }
    if races.is_empty() {
        // Another stat is limited, or the pack read this one out of a text that doesn't have it.
        let own = sentences(&low).any(|s| stats.iter().any(|n| s.contains(n)));
        return (limited && !own).then(|| "unclear".into());
    }
    if low.contains("also affects primal and other allies") {
        races.extend(["primal", "other"]);
    } else if races == ["primal"] {
        // "The Main Character is also affected by Essence weapon skills. Does not affect Other race
        // characters other than the Main Character." (gbf.wiki, Template:WpnSkillEssence)
        races.push(MAIN_CHARACTER);
    }
    Some(format!("race:{}", races.join("|")))
}

/// Part of a sentence like "10% cut to": the number before it and what comes after it.
fn taken<'a>(clause: &'a str, verb: &str) -> Option<(f64, &'a str)> {
    let (before, after) = clause.split_once(verb)?;
    let number = before.rsplit(|c: char| !c.is_ascii_digit() && c != '.').next()?;
    Some((number.parse().ok()?, after.trim().trim_end_matches('.')))
}

/// The clauses of a text that apply in every battle. Some skills have more in Arcarum.
fn clauses(text: &str) -> Vec<String> {
    // The explanation of "damage" in these texts ends with a full stop of its own.
    let text = plain(text).replace("damageBased on max HP.", "damage (based on max HP)");
    let lower = text.to_ascii_lowercase();
    let end = lower.find("(in arcarum").unwrap_or(text.len());
    sentences(&text[..end]).map(str::to_string).collect()
}

/// What a clause takes away by a published rule: a stat of the pack and its percent.
fn penalty(clause: &str) -> Option<(&'static str, f64)> {
    let low = clause.to_ascii_lowercase();
    // "10% cut to HP for each Tyranny weapon skill equipped", static and unaffected by auras
    // (gbf.wiki, Template:Weapon Skills/Tyranny). It lowers max HP, unlike damage at battle start.
    if let Some((n, rest)) = taken(&low, "% cut to ") {
        if rest.ends_with("allies' max hp") { return Some(("hp", -n)); }
    }
    // "The 10% hit to double attack rate is unaffected by auras" (Template:Weapon Skills/Haunt).
    if let Some((n, rest)) = taken(&low, "% hit to ") {
        if rest == "double attack rate" { return Some(("double_attack_rate", -n)); }
    }
    None
}

/// Whether everything a text says is a gain for the party, in words that leave no doubt. A weapon
/// can do without such a skill: its other skills then understate it and never overstate it.
pub(crate) fn only_adds(text: &str) -> bool {
    const DOUBTS: [&str; 21] = ["lower", "cut", "hit to", "reduc", "decreas", "consum", "lose", "loss", "less", "can't", "cannot", "unable", "take",
        "drain", "disab", "sacrific", "penalt", "down", "but ", "cost", "foe"];
    let gains = |clause: &str| {
        let what = if clause.starts_with("when ") { clause.split_once(": ").map_or("", |x| x.1) } else { clause };
        let what = what.split_once("% ").filter(|(n, _)| n.parse::<f64>().is_ok()).map_or(what, |x| x.1);
        let what = ["small ", "medium ", "big ", "massive "].iter().find_map(|size| what.strip_prefix(size)).unwrap_or(what);
        ["supplement ", "boost to ", "amplify "].iter().any(|verb| what.starts_with(verb))
    };
    let low = plain(text).to_lowercase().replace("c.a. ", "ca ");
    let minus = low.as_bytes().windows(2).any(|w| w[0] == b'-' && w[1].is_ascii_digit());
    !minus && !DOUBTS.iter().any(|word| low.contains(word)) && sentences(&low).next().is_some() && sentences(&low).all(gains)
}

/// What a skill takes away that a published rule covers, for a skill that works from every slot.
pub(crate) fn penalties(text: &str) -> Vec<(&'static str, f64)> {
    let low = text.to_lowercase();
    if low.contains("when main weapon") || low.contains("mc only") { return vec![]; }
    clauses(text).iter().filter_map(|c| penalty(c)).collect()
}

/// "20% ATKMultiplier: EX boost to Earth allies' ATK and 15% boost to Earth allies' DEF." The pack
/// has only the DEF. The ATK comes in the same sentence, so what limits one limits the other.
pub(crate) fn ex_atk(text: &str) -> Option<f64> {
    let low = text.to_lowercase();
    let (n, rest) = taken(&low, "% atkmultiplier: ex boost to ")?;
    let (who, _) = rest.split_once(" allies' atk and ")?;
    (who.split_whitespace().count() == 1).then_some(n)
}

/// What a skill takes away that nothing here evaluates, in its own words.
pub(crate) fn cost(text: &str) -> Option<String> {
    let everywhere = !penalties(text).is_empty();
    clauses(text).into_iter().find(|clause| {
        let low = clause.to_ascii_lowercase();
        let harms = |rest: &str| !["foe", "cooldown", "taken", "hostility", "consumption"].iter().any(|w| rest.contains(w));
        let damage = low.strip_prefix("take ").or_else(|| low.split_once(" allies take ").filter(|(before, _)| !before.contains("when")).map(|x| x.1))
            .is_some_and(|rest| rest.contains("dmg") || rest.contains("damage"));
        let less = ["% cut to ", "% hit to "].iter().filter_map(|verb| taken(&low, verb)).any(|(_, rest)| harms(rest));
        damage || (less && !(everywhere && penalty(clause).is_some())) || low.starts_with('-') && low.contains('%')
    })
}

/// The limits on one effect, as condition parts.
pub(crate) fn limits(text: &str, stat: &str, value: f64) -> Vec<String> {
    let mut parts = state_limits(text, stat, value);
    for part in recipients(text, stat).into_iter().chain(cost(text).map(|c| format!("cost:{}", c.replace(';', ",")))) {
        if !parts.contains(&part) { parts.push(part); }
    }
    parts
}

fn state_limits(text: &str, stat: &str, value: f64) -> Vec<String> {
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
    fn a_skill_can_be_left_out_only_if_it_just_adds() {
        // Every example is a skill of the pack.
        for text in ["Supplement dark allies' DMG", "10% boost to Water allies' Special C.A. DMG Cap.", "Supplement earth allies' DMG based on how high their HP is",
            "When 15 or more weapon skill types are active: Boost to Wind allies' ATK, DEF, and DMG cap (Special)",
            "Boost to light allies' multiattack rate / Amplify normal attack DMG (Special) (Boost to specs when any of light Omega, light Taboo, or light Optimus weapon skills have a boost of 280% or above)"] {
            assert!(only_adds(text), "{text}");
        }
        for text in ["", "A gate to the summits of power locked within ultima weapons.",
            "Massive boost to all allies' ATKMultiplier: EX. 10% cut to HP for each Tyranny weapon skill equipped",
            "Boost to all allies' ATK. Allies take 1000 damage", "Supplement dark allies' DMG but consume HP", "Boost to ATK. -10% DEF",
            "When main weapon (MC only):\nGuaranteed triple attacks, 35% hit to charge bar gain, and normal attacks deal 3-hit damage to random foes."] {
            assert!(!only_adds(text), "{text}");
        }
    }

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
        for (like, part, least) in [("%when main weapon%", "main_weapon", 156), ("%(mc only)%", "mc_only", 133), ("%bonus%effect%against foes with%", "battle:", 10)] {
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
        let removed = |kind: &str| list[kind].as_array().unwrap().iter().map(|r| (text(&r["skill"]), text(&r["stat"]))).collect::<BTreeSet<_>>();
        let (misread, withdrawn) = (removed("misread"), removed("withdrawn"));
        assert_eq!((expected.len(), misread.len(), withdrawn.len()), (156, 14, 25));
        let db = rusqlite::Connection::open(std::env::var("SIERO_PACK").unwrap()).unwrap();
        let mut query = db.prepare("SELECT e.source_id,e.stat FROM weapon_skills s JOIN weapons w ON w.id=s.weapon_id
            JOIN effects e ON e.source_kind='weapon_skill' AND e.source_id=s.weapon_id||':'||s.slot||':'||s.unlock_level
            WHERE w.rarity='SSR' AND lower(s.description) LIKE '%when main weapon%'").unwrap();
        let mut found = BTreeSet::new();
        let mut rows = query.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let key: (String, String) = (r.get(0).unwrap(), r.get(1).unwrap());
            assert!(!misread.contains(&key) && !withdrawn.contains(&key), "{key:?} is back");
            assert!(found.insert(key));
        }
        assert_eq!(found, expected);
    }

    /// Every text is a skill of the pack.
    #[test]
    fn a_text_says_whose_atk_it_raises() {
        let of = |text: &str, stat: &str| limits(text, stat, 14.5).join(";");
        assert_eq!(of("Medium boost to fire primal allies' ATK", "atk"), "race:primal|main_character");
        assert_eq!(of("Medium boost to earth Primal allies' ATK", "atk"), "race:primal|main_character");
        // Here Other is named, and that is the MC's own race.
        assert_eq!(of("Boost to Humans' and Geonoids' ATK. (Also affects Primal and Other allies.)", "atk"), "race:human|geonoid|primal|other");
        assert_eq!(of("Boost to Erunes', Levleaths', Harvins', and Wolvirs' ATK and HP. (Also affects Primal and Other allies.)", "hp"),
            "race:erune|levleath|harvin|wolvir|primal|other");
        // The pack gives this one ATK.
        assert_eq!(of("Boost to Humans' and Geonoids' HP. (Also affects Primal and Other allies.)", "atk"), "unclear");
        // These reach some allies in ways nothing here can check.
        assert_eq!(of("Boost to all allies' ATK based on number of Humans and Geonoids in party. (Also counts Primal and Other allies.)", "atk"),
            "recipients:boost to all allies' atk based on number of humans and geonoids in party");
        assert_eq!(of("Big boost to ATK for a fire ally in second position. Take damage every turn (5% of max HP).", "atk"),
            "recipients:big boost to atk for a fire ally in second position;cost:Take damage every turn (5% of max HP).");
        for all in ["Medium boost to fire allies' ATK", "Boost to all allies' ATK", "20% boost to max HP for all allies"] {
            assert_eq!((of(all, "atk"), of(all, "hp")), Default::default(), "{all}");
        }
    }

    #[test]
    fn ex_atk_is_only_read_beside_another_effect_with_its_number() {
        let of = |text: &str| ex_atk(text);
        assert_eq!(of("When any of Earth Omega, Earth Taboo, or Earth Optimus weapon skills have a boost of 280% or above: \n20% ATKMultiplier: EX boost to Earth allies' ATK and 15% boost to Earth allies' DEF."), Some(20.));
        // The pack has this one, and the others state no number or reach someone else.
        for text in ["25% boost to Fire allies' ATKMultiplier: EX. 15% Bonus Destruction DMG effect.", "Big boost to all allies' ATKMultiplier: EX.",
            "Massive boost to all allies' ATKMultiplier: EX and small boost to HP.", "20% ATKMultiplier: EX boost to Earth MC's ATK and 15% boost to Earth MC's DEF."] {
            assert_eq!(of(text), None, "{text}");
        }
    }

    #[test]
    fn three_kinds_of_downside_stay_apart() {
        let of = |text: &str| (penalties(text), cost(text));
        assert_eq!(of("Big boost to dark allies' ATK / 10% cut to dark allies' max HP"), (vec![("hp", -10.)], None));
        assert_eq!(of("Medium boost to earth allies' ATK / 10% hit to double attack rate"), (vec![("double_attack_rate", -10.)], None));
        // Guivre Rod and Red Sun cut less than the rest.
        assert_eq!(of("Big boost to dark allies' ATK / 7% cut to dark allies' max HP"), (vec![("hp", -7.)], None));
        // Damage takes current HP away and never max HP.
        for text in ["Take DMG worth 20% of max HP at battle start", "Take DMG every turn"] {
            assert_eq!(of(&format!("Big boost to dark allies' ATK / {text}")), (vec![], Some(text.into())));
        }
        assert_eq!(of("Big boost to earth allies' ATK / Take 5% damageBased on max HP. every turn."), (vec![], Some("Take 5% damage (based on max HP) every turn.".into())));
        assert_eq!(of("Medium boost to earth allies' ATK and critical hit rate / -10% DEF"), (vec![], Some("-10% DEF".into())));
        // Not in every battle, not about the party, or good for it.
        for text in ["3% boost to light allies' normal attack damage cap. / (In Arcarum: 10% boost to light allies' normal attack damage cap. / Light allies take DMG worth 40% of max HP at battle start.)",
            "When main weapon (MC only): 1-turn cut to skill cooldowns.", "20% boost to charge bar gain when all allies take DMG", "10% cut to DMG taken", "Big boost to dark allies' ATK"] {
            assert_eq!(of(text), (vec![], None), "{text}");
        }
    }

    /// The weapons of the pack that this changes, counted by hand from their texts.
    #[test]
    #[ignore = "needs SIERO_PACK"]
    fn every_limited_or_costly_boost_of_the_pack_is_known() {
        use std::collections::BTreeMap;
        let db = rusqlite::Connection::open(std::env::var("SIERO_PACK").unwrap()).unwrap();
        let mut query = db.prepare("SELECT DISTINCT w.name,s.name,s.description,e.stat FROM weapon_skills s JOIN weapons w ON w.id=s.weapon_id
            JOIN effects e ON e.source_kind='weapon_skill' AND e.source_id=s.weapon_id||':'||s.slot||':'||s.unlock_level WHERE w.rarity='SSR'").unwrap();
        let mut found: BTreeMap<&str, std::collections::BTreeSet<String>> = BTreeMap::new();
        let mut rows = query.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let (weapon, skill, text, stat): (String, String, String, String) = (r.get(0).unwrap(), r.get(1).unwrap(), r.get(2).unwrap(), r.get(3).unwrap());
            let low = text.to_lowercase();
            let parts = limits(&text, &stat, 0.);
            let mc = parts.iter().any(|p| p == "mc_only");
            let mut add = |kind| { found.entry(kind).or_default().insert(weapon.clone()); };
            if parts.iter().any(|p| p == "race:primal|main_character") {
                // The source about the MC is about this skill.
                assert!(skill.contains("Essence"), "{weapon} {skill}");
                add("essence");
            }
            assert_eq!(low.contains("primal allies'"), parts.iter().any(|p| p == "race:primal|main_character"), "{weapon}");
            if parts.iter().any(|p| p.starts_with("recipients:")) { add("some"); }
            let start = parts.iter().any(|p| p.starts_with("cost:") && p.ends_with("battle start"));
            if start { add("start"); } else if !mc && parts.iter().any(|p| p.starts_with("cost:")) { add("cost"); }
            for (stat, _) in penalties(&text) { add(stat); }
        }
        let names = |kind: &str| found[kind].iter().map(String::as_str).collect::<Vec<_>>();
        assert_eq!(names("essence"), ["Duskwing Staff", "Froststar Staff", "Galvanic Lance", "Last Storm Blade", "Medusiana Floatie"]);
        // The pack withholds the healing of Asclepius Rod, whose picture gives no size.
        assert_eq!(names("some"), ["Dandelion", "Zhuque Lyrewings"]);
        assert_eq!(names("start"), ["Black Dragon's Maw", "Blossom Axe", "Clapotis Douleur", "Destiny Knuckles", "Forbidden Agastia", "Forbidden Agastia Mk II",
            "Fugaku Vista Bow", "Ignition Bandages", "Incomplete Polarsector", "Jackknife", "Lourde et Courte", "Mystique", "Tahar Masala", "Tiamat Arc Aura"]);
        assert_eq!(names("cost"), ["Ereshkigal", "Fang of the Dragonslayer", "Fang of the Dragonslayer Mk II", "Fire of Prometheus", "Float of Loving Bonds",
            "Heldenhymne", "Hraesvelgr", "Marionette Machete", "Mixing Spoon", "Siwar Al-Laahabi", "Uralter Nagel", "Zhuque Lyrewings"]);
        assert_eq!(names("double_attack_rate"), ["Ain Soph", "Ancient Perseus", "Perseus", "Syringe or Treat", "Yyrkoon"]);
        assert_eq!(names("hp"), ["Ancient Cortana", "Ancient Nalakuvara", "Buddysaurus Rex", "Cortana", "Erichthonius", "Freikugel", "Gridarvor", "Huanglong Katana",
            "Le Fay", "Machinahand of Knowledge Verboten", "Metal Hand", "Nalakuvara", "Qilin Bow", "Spymur's Vision", "Two-by-Four", "Wilhelm"]);
    }
}
