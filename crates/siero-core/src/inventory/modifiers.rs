//! Which modifier groups a weapon's skills belong to, for the Inventory's filters.
//!
//! Read from the catalog each time it is loaded; nothing is stored. The engine doesn't use it.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

/// The groups a player can filter by, as the catalog's `effects.modifier_group` spells them.
/// `odious` is the game's Taboo. The catalog's remaining groups aren't offered.
const GROUPS: [&str; 4] = ["normal", "omega", "ex", "odious"];

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Modifiers {
    /// Groups of the weapon's own skills.
    pub has: Vec<&'static str>,
    /// Groups only a selectable skill would give.
    pub can_have: Vec<&'static str>,
    /// Every skill's group is known. When false, there may be more groups than listed,
    /// so an empty `has` means "none" only when this is true.
    pub complete: bool,
}

enum Reading {
    Group(&'static str),
    NoGroup,
    Unknown,
}

pub(super) fn load(game: &Connection) -> rusqlite::Result<HashMap<String, Modifiers>> {
    let mut all: HashMap<String, Modifiers> = HashMap::new();
    for (own, sql) in [
        (true, "SELECT s.weapon_id, s.icon, e.modifier_group,
                  lower(s.icon) LIKE '%blank%' AND EXISTS (SELECT 1 FROM weapon_skill_options o WHERE o.weapon_id = s.weapon_id AND o.ix = s.slot)
                FROM weapon_skills s LEFT JOIN effects e
                ON e.source_kind = 'weapon_skill' AND e.source_id = s.weapon_id || ':' || s.slot || ':' || s.unlock_level"),
        (false, "SELECT o.weapon_id, o.icon, e.modifier_group, 0 FROM weapon_skill_options o LEFT JOIN effects e
                 ON e.source_kind = 'weapon_option' AND e.source_id = o.weapon_id || ':' || o.ix || ':' || o.key || ':' || o.upgrade"),
    ] {
        let mut stmt = game.prepare(sql)?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let of = all.entry(r.get(0)?).or_insert_with(|| Modifiers { complete: true, ..Default::default() });
            let icon: Option<String> = r.get(1)?;
            let group: Option<String> = r.get(2)?;
            // A placeholder for the skill the player chooses. Its choices are read below.
            if r.get::<_, Option<bool>>(3)? == Some(true) {
                continue;
            }
            match read(icon.as_deref().unwrap_or_default(), group.as_deref()) {
                Reading::Group(g) => {
                    let list = if own { &mut of.has } else { &mut of.can_have };
                    if !list.contains(&g) {
                        list.push(g);
                    }
                }
                Reading::NoGroup => {}
                Reading::Unknown => of.complete = false,
            }
        }
    }
    for of in all.values_mut() {
        let Modifiers { has, can_have, .. } = of;
        can_have.retain(|g| !has.contains(g));
        for list in [has, can_have] {
            list.sort_by_key(|g| GROUPS.iter().position(|x| x == g));
        }
    }
    Ok(all)
}

/// The icon names Omega, EX and Taboo even for a skill that couldn't be read.
/// `normal` is also the catalog's fallback, so it counts only on an icon numbered by element.
fn read(icon: &str, group: Option<&str>) -> Reading {
    let icon = icon.to_lowercase().replace(' ', "_");
    for (mark, group) in [("_m_", "omega"), ("_a_", "ex"), ("_k_", "odious")] {
        if icon.contains(mark) {
            return Reading::Group(group);
        }
    }
    match group {
        Some("normal") if by_element(&icon) => Reading::Group("normal"),
        Some("omega") => Reading::Group("omega"),
        Some("ex") => Reading::Group("ex"),
        Some("odious") => Reading::Group("odious"),
        Some("other" | "elemental" | "unique") => Reading::NoGroup,
        _ => Reading::Unknown,
    }
}

/// `ws_skill_atk_1_2.png`: the first number is an element, 1 to 6.
fn by_element(icon: &str) -> bool {
    let Some(name) = icon.strip_prefix("ws_skill_").and_then(|i| i.strip_suffix(".png")) else { return false };
    // Here the number is a weapon type, a race or a position.
    if ["weapon_", "race_", "numbers_"].iter().any(|p| name.starts_with(p)) {
        return false;
    }
    name.split('_').find_map(|part| part.parse::<u32>().ok()).is_some_and(|n| (1..=6).contains(&n))
}
