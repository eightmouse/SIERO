//! Which summon effects the source text really states.
//!
//! The pack reads numbers out of aura texts and can lose what limits them: another kind of
//! damage cap, one group of allies, a requirement. An effect counts only if a complete clause
//! states the same number, kind and recipients with nothing attached. Everything else is
//! withheld and stays visible. Wider aura support belongs to P5.3.
use super::*;

#[derive(Debug, Clone, Serialize)]
pub struct Aura {
    pub text: AuraText,
    /// Stated without conditions for the listed elements.
    pub effects: Vec<Bonus>,
    /// Read by the pack, and not credited. Not zero, and not proven wrong either.
    pub withheld: Vec<Bonus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuraText {
    /// The pack has no text for this slot.
    NotListed,
    /// There is a text, and the pack reads no number from it.
    Unread,
    /// Numbers were read. Other clauses may still be missing.
    Read,
}

/// The auras of every summon at the uncaps the pack has them for. A main aura without a text isn't
/// known there. A missing sub aura is read as not listed.
pub(crate) fn load_stages(game: &Connection) -> crate::Result<BTreeMap<(String, u32), (Aura, Aura)>> {
    if !engine::has_table(game, "summon_auras")? { return Ok(BTreeMap::new()); }
    let mut query = game.prepare("SELECT m.id,m.uncap,m.text,COALESCE(s.text,'') FROM summon_auras m
        LEFT JOIN summon_auras s ON s.id=m.id AND s.uncap=m.uncap AND s.role='sub' WHERE m.role='main'")?;
    let rows: Vec<(String, u32, String, String)> = query.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<std::result::Result<_, _>>()?;
    rows.into_iter().map(|(id, uncap, main, sub)| {
        let main = Aura::read_main(&main, engine::summon_auras_at(game, &id, "main", uncap)?);
        let sub = Aura::read_sub(&sub, engine::summon_auras_at(game, &id, "sub", uncap)?);
        Ok(((id, uncap), (main, sub)))
    }).collect()
}

/// One aura of a summon (`main` or `sub`) with only what its text states. Generated and Proven
/// teams both evaluate this.
pub(crate) fn load(game: &Connection, summon: &str, role: &str) -> crate::Result<Aura> {
    let column = if role == "sub" { "sub_aura" } else { "aura" };
    let text: Option<String> = game.query_row(&format!("SELECT {column} FROM summons WHERE id=?1"), [summon], |r| r.get(0))?;
    Ok((if role == "sub" { Aura::read_sub } else { Aura::read_main })(&text.unwrap_or_default(), engine::summon_auras(game, summon, role)?))
}

#[derive(Debug, PartialEq)]
struct Stated {
    value: f64,
    stat: &'static str,
    group: &'static str,
    elements: Vec<Element>,
}

const NAMES: [(&str, Element); 6] = [
    ("fire", Element::Fire), ("water", Element::Water), ("earth", Element::Earth),
    ("wind", Element::Wind), ("light", Element::Light), ("dark", Element::Dark),
];

impl Aura {
    /// Recognize two independently stated, unconditional main effects as one verified pair.
    pub(super) fn read_main(text: &str, read: Vec<Bonus>) -> Self {
        let Some((elemental, hp)) = compound_main(text) else { return Self::read(text, read); };
        let amount = hp.value;
        let mut aura = Self::from_statements(text, read, &[elemental, hp]);
        let has_attack = aura.effects.iter().any(|b| b.stat == "atk" && b.group == "elemental");
        if !has_attack || aura.withheld.iter().any(|b| b.stat == "added_hp") {
            aura.withheld.append(&mut aura.effects);
            return aura;
        }
        if !aura.effects.iter().any(|b| b.stat == "added_hp") {
            // The approved pack has the elemental effect. The flat amount is stated in full.
            aura.effects.push(bonus("added_hp", "other", amount));
        }
        aura
    }

    /// Like `read`, for a sub aura. The pack leaves out "10% boost to Fire allies' damage dealt
    /// against Wind foes.", so that one comes from the text.
    pub(super) fn read_sub(text: &str, read: Vec<Bonus>) -> Self {
        let mut aura = Self::read(text, read);
        if let Some((value, element)) = advantage(text) {
            let name = NAMES.iter().find(|(_, e)| *e == element).unwrap().0;
            aura.effects.push(Bonus { condition: Some(format!("element:{name};advantage")), ..bonus("advantage", "other", value) });
            aura.text = AuraText::Read;
        }
        aura
    }

    pub(super) fn read(text: &str, read: Vec<Bonus>) -> Self {
        Self::from_statements(text, read, &statements(text))
    }

    fn from_statements(text: &str, read: Vec<Bonus>, stated: &[Stated]) -> Self {
        let status = match (text.trim().is_empty(), read.is_empty()) {
            (true, true) => AuraText::NotListed,
            (_, true) => AuraText::Unread,
            _ => AuraText::Read,
        };
        let (mut effects, mut withheld) = (Vec::new(), Vec::new());
        for mut b in read {
            let found = stated.iter().find(|s| {
                let same = (s.stat, s.group, s.value) == (b.stat.as_str(), b.group.as_str(), b.value);
                // The pack names no element for skill families, which carry their own.
                let recipients = s.stat == "aura_boost" && b.condition.is_none()
                    || NAMES.iter().all(|(_, e)| s.elements.contains(e) == engine::applies_to_element(&b, *e))
                        && b.condition.as_deref().is_none_or(|c| c.starts_with("element:") && !c.contains(';'));
                same && recipients && b.formula.is_none() && b.cap.is_none()
            });
            match found {
                Some(s) => {
                    b.condition = (s.elements.len() < NAMES.len()).then(|| {
                        let names: Vec<_> = NAMES.iter().filter(|(_, e)| s.elements.contains(e)).map(|(n, _)| *n).collect();
                        format!("element:{}", names.join("|"))
                    });
                    effects.push(b);
                }
                None => withheld.push(b),
            }
        }
        Self { text: status, effects, withheld }
    }
}

/// "<n>% boost to <element> allies' damage [dealt] against <weaker element> foes", as the whole text.
fn advantage(text: &str) -> Option<(f64, Element)> {
    let text = text.trim().to_lowercase();
    let (value, rest) = text.strip_suffix('.').unwrap_or(&text).split_once("% boost to ")?;
    let (own, rest) = rest.split_once(" allies' damage ")?;
    let foe = rest.strip_prefix("dealt ").unwrap_or(rest).strip_prefix("against ")?.strip_suffix(" foes")?;
    let of = |name: &str| NAMES.iter().find(|(n, _)| *n == name).map(|(_, e)| *e);
    let element = of(own)?;
    (element.advantage() == Some(of(foe)?)).then_some((value.parse::<u32>().ok()? as f64, element))
}

/// Every clause that says everything about itself.
fn statements(text: &str) -> Vec<Stated> {
    let mut found = Vec::new();
    let mut depth = 0i32;
    'text: for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        for part in sentences(line) {
            // A bracket right after a clause changes it: "(Boost rises by 4% per turn)".
            if part.starts_with('(') { if let Some(last) = found.last_mut() { *last = None; } }
            let outside = depth == 0;
            depth += part.matches('(').count() as i32 - part.matches(')').count() as i32;
            found.push(if outside { clause(part) } else { None });
        }
        // A heading puts a condition on what follows, and nothing marks where that ends.
        if line.ends_with(':') { break 'text; }
    }
    found.into_iter().flatten().collect()
}

/// Splits at ". ", but not inside "C.A. DMG".
fn sentences(line: &str) -> Vec<&str> {
    let (mut parts, mut start) = (Vec::new(), 0);
    for (at, _) in line.match_indices(". ") {
        let word = line[start..at].rsplit(' ').next().unwrap_or("");
        if word.len() > 1 && !word.contains('.') {
            parts.push(line[start..=at].trim());
            start = at + 2;
        }
    }
    parts.push(line[start..].trim());
    parts.retain(|p| !p.is_empty());
    parts
}

/// The whole main aura must state both effects, without trailing conditions or narrower recipients.
fn compound_main(text: &str) -> Option<(Stated, Stated)> {
    let text = text.trim().to_ascii_lowercase();
    let (atk, hp) = text.strip_suffix('.')?.split_once("% boost to all elemental atk and ")?;
    let atk = clause(&format!("{atk}% boost to all elemental atk"))?;
    let hp = hp.strip_suffix(" boost to all allies' max hp")?;
    let parts: Vec<_> = hp.split(',').collect();
    if !parts.iter().all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
        || (parts.len() > 1 && (parts[0].len() > 3 || parts[1..].iter().any(|p| p.len() != 3)))
    {
        return None;
    }
    let value = f64::from(parts.concat().parse::<u32>().ok()?);
    let flat = Stated { value, stat: "added_hp", group: "other", elements: atk.elements.clone() };
    Some((atk, flat))
}

/// The whole clause has to fit: "<n>% boost to <recipients> <stats>".
fn clause(text: &str) -> Option<Stated> {
    let text = text.to_lowercase();
    let (value, rest) = text.strip_suffix('.').unwrap_or(&text).split_once("% boost to ")?;
    let value = value.parse::<u32>().ok()? as f64;
    if let Some(list) = rest.strip_suffix(" weapon skills") {
        return families(value, list);
    }
    let (elements, stats) = if let Some(stats) = rest.strip_prefix("all allies' ") {
        (NAMES.map(|(_, e)| e).to_vec(), stats)
    } else if rest == "all elemental atk" {
        (NAMES.map(|(_, e)| e).to_vec(), "elemental atk")
    } else {
        let (mut elements, mut left) = (Vec::new(), rest);
        loop {
            let (name, after) = left.split_once(' ')?;
            elements.push(NAMES.iter().find(|(n, _)| *n == name)?.1);
            let Some(next) = after.strip_prefix("and ") else { break (elements, after.strip_prefix("allies' ").unwrap_or(after)) };
            left = next;
        }
    };
    let mut kinds = Vec::new();
    for stat in stats.split(" and ") {
        kinds.push(match stat {
            "elemental atk" => ("atk", "elemental"),
            "normal atk" => ("atk", "normal"),
            "hp" | "max hp" => ("hp", "normal"),
            "damage cap" => ("damage_cap", "other"),
            "def" => ("def", "other"),
            // "ATK" alone doesn't say which kind. Any other word means the clause isn't understood.
            _ => return None,
        });
    }
    // Two stats in one clause share the number. The pack only ever reads the first one.
    let (stat, group) = *kinds.first()?;
    Some(Stated { value, stat, group, elements })
}

/// Boosts to weapon skills. The engine boosts a whole group, so all its families must be named.
fn families(value: f64, list: &str) -> Option<Stated> {
    let named: Vec<usize> = list.replace(", and ", ", ").split(", ")
        .map(|f| engine::FAMILIES.iter().position(|known| *known == f)).collect::<Option<_>>()?;
    let omega = named.iter().all(|i| *i >= 18);
    if !omega && named.iter().any(|i| *i >= 18) { return None; }
    let elements: Vec<_> = NAMES.iter().enumerate().filter(|(n, _)| {
        if omega { named.contains(&(18 + n)) } else { (3 * n..3 * n + 3).all(|i| named.contains(&i)) }
    }).map(|(_, (_, e))| *e).collect();
    let covered = elements.len() * if omega { 1 } else { 3 };
    (covered == named.len()).then_some(Stated { value, stat: "aura_boost", group: if omega { "omega" } else { "normal" }, elements })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, stat: &str, group: &str, value: f64, condition: Option<&str>) -> bool {
        let b = Bonus { condition: condition.map(String::from), ..bonus(stat, group, value) };
        let a = Aura::read(text, vec![b]);
        assert_eq!(a.effects.len() + a.withheld.len(), 1);
        !a.effects.is_empty()
    }

    #[test]
    fn wedges_main_accepts_only_a_verified_whole_party_pair() {
        let text = "140% boost to all Elemental ATK and 25,000 boost to all allies' max HP.";
        let atk = bonus("atk", "elemental", 140.);
        let main = Aura::read_main(text, vec![atk.clone()]);
        assert_eq!(main.effects.len(), 2);
        assert_eq!(main.effects[1].stat, "added_hp");
        assert_eq!(main.effects[1].value, 25_000.);
        assert!(main.effects.iter().all(|b| b.condition.is_none()));
        assert!(main.withheld.is_empty());
        for invalid in [
            text.replace("all allies", "Water allies"),
            text.replace("25,000", "2,50,00"),
            text.replace("max HP.", "max HP if MC is at full HP."),
            format!("{text} (Only on turn one.)"),
        ] {
            assert!(Aura::read_main(&invalid, vec![atk.clone()]).effects.is_empty());
        }
        assert!(Aura::read_main(text, vec![]).effects.is_empty());
        assert!(Aura::read_main(text, vec![atk.clone(), bonus("added_hp", "other", 24_000.)]).effects.is_empty());
        assert_eq!(Aura::read_main(text, vec![atk.clone(), bonus("added_hp", "other", 25_000.)]).effects.len(), 2);
        assert!(Aura::read_sub(text, vec![atk]).effects.is_empty());
        let sub = Aura::read_sub("30% boost to Ironflame's, Oceansoul's, Lifetree's, Stormwyrm's, Knightcode's, and Mistfall's weapon skills.",
            vec![bonus("aura_boost", "omega", 30.)]);
        assert_eq!(sub.effects.len(), 1);
        assert_eq!(sub.effects[0].value, 30.);
        assert_eq!(sub.effects[0].stat, "aura_boost");
    }

    #[test]
    fn complete_clauses_count() {
        let fire = Some("element:fire");
        for (text, stat, group, value, condition) in [
            ("80% boost to Fire Elemental ATK.\n20% boost to Fire allies' HP.", "hp", "normal", 20., fire),
            ("80% boost to Fire Elemental ATK.\n20% boost to Fire allies' HP.", "atk", "elemental", 80., fire),
            ("80% boost to Light Elemental ATK. 20% boost to Light HP.", "hp", "normal", 20., Some("element:light")),
            ("60% boost to Dark and Water Elemental ATK.", "atk", "elemental", 60., Some("element:water|dark")),
            ("50% boost to all Elemental ATK. 50% boost to skill damage.", "atk", "elemental", 50., None),
            ("25% boost to Water allies' Normal ATK and HP.", "atk", "normal", 25., Some("element:water")),
            ("10% boost to Fire allies' damage cap.", "damage_cap", "other", 10., fire),
            ("140% boost to Stormwyrm's weapon skills.", "aura_boost", "omega", 140., None),
            ("150% boost to Fire's, Hellfire's, and Inferno's weapon skills.", "aura_boost", "normal", 150., None),
        ] {
            assert!(read(text, stat, group, value, condition), "{text}");
        }
    }

    #[test]
    fn a_boost_against_the_weaker_element_is_read_from_the_text() {
        for (text, element) in [
            ("10% boost to Fire allies' damage dealt against Wind foes.", Some("element:fire;advantage")),
            ("10% boost to Light allies' damage against Dark foes", Some("element:light;advantage")),
            ("10% boost to Fire allies' damage dealt against Water foes.", None),
            ("Amplify damage by 10% against non-elemental foes.", None),
            ("10% boost to Fire allies' damage dealt against Wind foes. (Only while HP is above 50%.)", None),
            ("Amplify Ami's damage dealt by 10%.", None),
        ] {
            let aura = Aura::read_sub(text, vec![]);
            assert_eq!(aura.effects.first().and_then(|b| b.condition.as_deref()), element, "{text}");
            assert!(aura.effects.iter().all(|b| (b.stat.as_str(), b.value) == ("advantage", 10.)));
        }
    }

    #[test]
    fn a_boost_to_skill_families_carries_their_element() {
        let read = |text: &str, group: &str| Aura::read(text, vec![bonus("aura_boost", group, 9.)]).effects.remove(0).condition;
        assert_eq!(read("9% boost to Fire's, Hellfire's, and Inferno's weapon skills.", "normal").unwrap(), "element:fire");
        assert_eq!(read("9% boost to Stormwyrm's weapon skills.", "omega").unwrap(), "element:wind");
        assert_eq!(read("9% boost to Ironflame's, Oceansoul's, Lifetree's, Stormwyrm's, Knightcode's, and Mistfall's weapon skills.", "omega"), None);
        assert!(Aura::read("9% boost to Fire's weapon skills.", vec![bonus("aura_boost", "normal", 9.)]).effects.is_empty());
    }

    #[test]
    fn limited_or_unclear_clauses_do_not() {
        let fire = Some("element:fire");
        for (text, stat, group, value, condition) in [
            // Another cap, another recipient, a requirement: the three reported cases.
            ("10% boost to skill damage cap.", "damage_cap", "other", 10., None),
            ("20% boost to Cinderella girls' ATK.", "atk", "normal", 20., None),
            ("40% boost to Normal ATK (Max: 200%) and 10% boost to DEF (Max: 50%) for each weapon group.", "atk", "normal", 40., None),
            // The same mistakes elsewhere.
            ("100% boost to chain burst damage cap.", "damage_cap", "other", 100., None),
            ("10% boost to Fire allies' normal attack damage cap.", "damage_cap", "other", 10., fire),
            ("30% boost to Normal ATK and 3% boost to double attack rate if both Light and Dark allies are in the front line.", "atk", "normal", 30., None),
            // The value moves, before or after a full stop or on the next line.
            ("90% boost to Fire Elemental ATK. (Boost rises by 4% per turn passed [Up to 130%].)", "atk", "elemental", 90., fire),
            ("90% boost to Fire Elemental ATK (Boost lowers).", "atk", "elemental", 90., fire),
            ("90% boost to Fire Elemental ATK.\n(Only while HP is above 50%.)", "atk", "elemental", 90., fire),
            // Conditions in front of the clause, and text inside brackets.
            ("During Defense Order: 20% boost to Fire allies' HP.", "hp", "normal", 20., fire),
            ("During Defense Order:\n20% boost to Fire allies' HP.", "hp", "normal", 20., fire),
            ("On C.A. 20% boost to Fire allies' HP.", "hp", "normal", 20., fire),
            ("MC gains a buff (Lasts 3 turns.\n20% boost to Fire allies' HP.)", "hp", "normal", 20., fire),
            // The kind of ATK or the recipient isn't named, or the pack says something else.
            ("120% boost to fire ATK", "atk", "normal", 120., fire),
            ("50% boost to all allies' ATK.", "atk", "normal", 50., None),
            ("15% boost to HP.", "hp", "normal", 15., None),
            ("20% boost to Fire allies' Fire ATK.", "atk", "normal", 20., fire),
            ("80% boost to Fire Elemental ATK.", "atk", "normal", 80., fire),
            ("80% boost to Fire Elemental ATK.", "atk", "elemental", 80., None),
            ("80% boost to Fire Elemental ATK.", "atk", "elemental", 80., Some("element:fire;advantage")),
            ("", "hp", "normal", 5., None),
        ] {
            assert!(!read(text, stat, group, value, condition), "{text}");
        }
        // One bad clause doesn't take the good one with it.
        let a = Aura::read("50% boost to all Elemental ATK. 25% boost to skill damage cap.",
            vec![bonus("atk", "elemental", 50.), bonus("damage_cap", "other", 25.)]);
        assert_eq!((a.effects[0].stat.as_str(), a.withheld[0].stat.as_str()), ("atk", "damage_cap"));
    }
}
