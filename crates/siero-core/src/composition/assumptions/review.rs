//! Optional, pack-bound evidence. A stale or inconsistent review never grants a level
//! or enables a partially applied filter. The ordinary pack remains usable.
use super::*;

#[derive(Default)]
pub(super) struct Review {
    pub levels: HashMap<String, HashMap<u32, u32>>,
    pub excluded: HashSet<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    built_at: String,
    levels: Vec<(String, u32, u32, u32, u32)>,
    excluded: Vec<(String, String)>,
}

impl Review {
    pub fn load(db: &Connection, facts: &Facts) -> crate::Result<Self> {
        let raw: Option<String> = db.query_row("SELECT value FROM meta WHERE key='inventory_review_v1'",
            [], |r| r.get(0)).optional()?;
        let Some(data) = raw.and_then(|s| serde_json::from_str::<Data>(&s).ok())
            .filter(|d| d.built_at == facts.built_at) else { return Ok(Self::default()) };
        let mut review = Self::default();
        let mut stats = db.prepare("SELECT 1 FROM equipment_stats e JOIN summons s ON s.id=e.id
            WHERE e.kind='summon' AND s.rarity='SSR' AND e.id=?1 AND e.uncap=?2 AND e.atk=?3 AND e.hp=?4
              AND (e.uncap<s.max_uncap OR (e.uncap=s.max_uncap AND s.atk_max=e.atk AND s.hp_max=e.hp))")?;
        for (id, stars, level, atk, hp) in data.levels {
            if !matches!((stars, level), (3, 100) | (4, 150) | (5, 200)) || atk == 0 || hp == 0
                || !stats.exists(rusqlite::params![&id, stars, atk, hp])?
                || review.levels.entry(id).or_default().insert(stars, level).is_some() {
                return Ok(Self::default());
            }
        }
        for (key, name) in data.excluded {
            let Some((id, slot)) = key.split_once(":skill:") else { return Ok(Self::default()) };
            let Some(actor) = facts.actors.get(id) else { return Ok(Self::default()) };
            let mut skills = actor.skills.iter().filter(|s| s.source == key);
            if slot.parse::<u32>().is_err() || !skills.next().is_some_and(|s| s.name == name)
                || skills.next().is_some() || !review.excluded.insert(key) {
                return Ok(Self::default());
            }
        }
        Ok(review)
    }
}
