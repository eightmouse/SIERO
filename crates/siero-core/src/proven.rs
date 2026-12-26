//! Teams that work first: start from the wiki's teams for a raid (each one a clear
//! somebody recorded), keep what the player owns, and replace what they don't with
//! the closest owned character for that job.
//!
//! "Closest" uses what players themselves wrote down (the swap map: listed
//! alternatives and near-identical teams), what the raid asks of a team (its learned
//! requirements, which a replacement should keep covered), what the character can
//! do (the ability table) and how often the wiki uses them. Every slot says why.
//!
//! The grid and summons are adapted the same way: the wiki's weapon kept where owned,
//! otherwise the closest owned weapon (listed alternatives, shared skills, same series
//! and weapon type); sub summons likewise. The support summon is a friend's, so it
//! stays as the wiki ran it.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::Serialize;

use crate::Result;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "how")]
pub enum Slot {
    /// The player owns the wiki's pick.
    Kept { id: String, name: String },
    /// A replacement, with what it was picked on.
    Swapped { wiki: String, id: String, name: String, why: String, confidence: f64 },
    /// Nothing owned fits; the slot is open.
    Open { wiki: String },
}

impl Slot {
    /// The owned piece in this slot, if any.
    pub fn id(&self) -> Option<&str> {
        match self {
            Slot::Kept { id, .. } | Slot::Swapped { id, .. } => Some(id),
            Slot::Open { .. } => None,
        }
    }
}

/// Another owned piece that could fill a slot, and why.
#[derive(Debug, Clone, Serialize)]
pub struct Alt {
    pub id: String,
    pub name: String,
    pub why: String,
}

/// What a player owns: characters, weapons (with copies) and summons.
#[derive(Debug, Clone, Default)]
pub struct Collection {
    pub characters: HashSet<String>,
    pub weapons: HashMap<String, usize>,
    pub summons: HashSet<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProvenTeam {
    pub title: String,
    pub element: String,
    pub setup: Vec<String>,
    pub class: String,
    pub mc_skills: Vec<String>,
    pub slots: Vec<Slot>,
    /// The grid, main hand first, and the summons: main, support, then subs.
    pub weapons: Vec<Slot>,
    pub summons: Vec<Slot>,
    /// The raid's requirements this team still brings, and the ones it lost.
    pub covered: Vec<String>,
    pub missing: Vec<String>,
    /// Requirements the wiki's own team covered (for "did the swaps keep the job done?").
    pub wiki_covered: usize,
    pub comments: String,
    pub rotation: String,
    /// How well the team works: the raid's needs covered, close to a recorded clear.
    pub score: f64,
    /// Damage per turn by our formula, filled by the damage scorer (tie-breaker only).
    pub damage: Option<f64>,
    /// Each party character's job in a few words ("Charge attack DPS", "Support"),
    /// and whether a passive of theirs works from the back row, by character id.
    pub roles: HashMap<String, (String, bool)>,
    /// Other good owned options for each party slot, grid slot and summon slot (same
    /// order as slots, weapons, summons), best first.
    pub slot_options: Vec<Vec<Alt>>,
    pub weapon_options: Vec<Vec<Alt>>,
    pub summon_options: Vec<Vec<Alt>>,
    /// Origin of a borrowed example. Suitability for this fight is unknown.
    pub built_for: Option<String>,
    /// Each weapon's and summon's own element (a Light summon can sit in an Earth team).
    pub elements: HashMap<String, String>,
    /// What the grid adds up to, for the Details window: (group, label, value, fill 0-100).
    pub grid_stats: Vec<(String, String, String, f64)>,
    /// Each party character's kit lines behind their job (for Reasoning), by id.
    pub kit: HashMap<String, Vec<String>>,
    /// Weapons of the team and of `weapon_options` with a drawback that no number here has.
    pub drawbacks: Vec<Drawbacks>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Drawbacks {
    pub code: crate::composition::worth::Drawback,
    /// Item IDs, each once.
    pub weapons: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borrowed_slots_and_legacy_targets_are_not_coverage() {
        let db = crate::Database::open_in_memory().unwrap();
        let game = db.game();
        game.execute_batch(r#"
            INSERT INTO raids(id,name,category,sort_order,element) VALUES
                ('from','Other fight','test',1,'fire'), ('to','Requested','test',2,'fire');
            INSERT INTO classes(id,name,weapons) VALUES ('j','Class','sabre');
            INSERT INTO characters(id,name,rarity,element) VALUES ('a','Actor','SSR','water');
            INSERT INTO weapons(id,name,rarity,element,weapon_type) VALUES ('w','Bow','SSR','water','bow');
            INSERT INTO character_abilities VALUES ('a','character','atk_buff','team','a:skill:2: buff',NULL);
            INSERT INTO effects(source_kind,source_id,stat,modifier_group,value_json,condition,certainty)
                VALUES ('character_skill','a:skill:2','atk_up','normal','{}','target:ally','documented');
            INSERT INTO raid_requirements VALUES ('to','steady','atk_buff','team',1,1,1);
            INSERT INTO reference_teams(raid_id,class,characters,weapons,main_summon,support_summon,subs)
                VALUES ('from','Class','[{"id":"a"},{"name":"Open"},{"id":"a"}]',
                        '[{"id":"w","main":true}]','{}','{}','[]');
        "#).unwrap();
        let own = Collection { characters: HashSet::from(["a".into()]), weapons: HashMap::from([("w".into(), 1)]), summons: HashSet::new() };
        let k = Knowledge::load(game).unwrap();
        let t = proven_teams(game, &k, "to", &own).unwrap().remove(0);
        assert_eq!(t.built_for.as_deref(), Some("Other fight"));
        assert_eq!(t.slots.iter().map(Slot::id).collect::<Vec<_>>(), vec![Some("a"), None, None]);
        assert_eq!(t.weapons[0].id(), None);
        assert_eq!(t.summons.len(), 2);
        assert!(t.covered.is_empty());
        assert_eq!(t.missing, ["atk_buff/team"]);
    }
}

/// Everything the builder looks up, loaded once.
pub struct Knowledge {
    names: HashMap<String, String>,
    element: HashMap<String, String>,
    abilities: HashMap<String, HashSet<String>>,
    class_abilities: HashMap<String, HashSet<String>>,
    idf: HashMap<String, f64>,
    swaps: HashMap<(String, String), (f64, f64, f64)>,
    usage: HashMap<String, f64>,
    max_usage: f64,
    /// Role scores (support, healer, defender, debuffer, NA, CA, skill), roles, back-row passive.
    roles: HashMap<String, (Vec<f64>, Vec<String>, bool)>,
    /// The kit lines behind each character's main job (from their role profile).
    kit: HashMap<String, Vec<String>>,
    items: HashMap<String, Item>,
    /// (wiki item, alternative, team element) -> times listed
    item_swaps: HashMap<(String, String, String), f64>,
    item_usage: HashMap<String, f64>,
}

/// A weapon or summon, for finding replacements.
struct Item {
    name: String,
    element: String,
    series: String,
    kind: String,
    skills: HashSet<String>,
}

impl Knowledge {
    pub fn load(game: &Connection) -> Result<Self> {
        let mut names = HashMap::new();
        let mut element = HashMap::new();
        let mut s = game.prepare("SELECT id, name, COALESCE(title, ''), element FROM characters")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))? {
            let (id, name, _title, el) = r?;
            names.insert(id.clone(), name);
            element.insert(id, el);
        }
        let mut abilities: HashMap<String, HashSet<String>> = HashMap::new();
        let mut class_abilities: HashMap<String, HashSet<String>> = HashMap::new();
        // Existing schema-8 packs flattened single-target grants into team scope.
        // Recover those selectors from the original skill until the next rebuild.
        let mut s = game.prepare("SELECT DISTINCT source_id FROM effects WHERE condition='target:ally'")?;
        let targeted = s.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<HashSet<_>>>()?;
        let mut s = game.prepare("SELECT owner, owner_kind, ability, scope, COALESCE(source, '') FROM character_abilities")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?)))? {
            let (owner, kind, a, scope, source) = r?;
            if scope == "team" && source.split_once(": ").is_some_and(|(id, _)| targeted.contains(id)) { continue; }
            let key = format!("{a}/{scope}");
            if kind == "character" { abilities.entry(owner).or_default().insert(key); } else { class_abilities.entry(owner).or_default().insert(key); }
        }
        // rare abilities say more about a character's job than ones nearly everyone has
        let n = abilities.len().max(1) as f64;
        let mut df: HashMap<String, f64> = HashMap::new();
        for set in abilities.values() {
            for a in set { *df.entry(a.clone()).or_default() += 1.0; }
        }
        let idf = df.into_iter().map(|(a, c)| (a, (n / (1.0 + c)).ln())).collect();
        let mut swaps = HashMap::new();
        let mut s = game.prepare("SELECT character, replacement, from_lists, from_teams, raids FROM character_swaps")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?, r.get::<_, f64>(3)?, r.get::<_, f64>(4)?)))? {
            let (a, b, l, t, raids) = r?;
            swaps.insert((a, b), (l, t, raids));
        }
        let mut usage: HashMap<String, f64> = HashMap::new();
        let mut s = game.prepare("SELECT characters FROM reference_teams")?;
        for r in s.query_map([], |r| r.get::<_, String>(0))? {
            for c in serde_json::from_str::<Vec<serde_json::Value>>(&r?).unwrap_or_default() {
                if let Some(id) = c["id"].as_str() { *usage.entry(id.to_string()).or_default() += 1.0; }
            }
        }
        let max_usage = usage.values().cloned().fold(1.0, f64::max);
        let mut roles = HashMap::new();
        let mut kit = HashMap::new();
        if let Ok(mut s) = game.prepare("SELECT character_id, scores, roles, backline, why FROM character_roles") {
            for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?)))? {
                let (id, sc, rl, back, why) = r?;
                let w: serde_json::Value = serde_json::from_str(&why).unwrap_or_default();
                let sv: serde_json::Value = serde_json::from_str(&sc).unwrap_or_default();
                let main = ["support", "healer", "defender", "debuffer", "dps_na", "dps_ca", "dps_skill"].iter()
                    .max_by(|a, b| sv[**a].as_f64().unwrap_or(0.0).partial_cmp(&sv[**b].as_f64().unwrap_or(0.0)).unwrap()).cloned().unwrap_or("support");
                let lines: Vec<String> = w[main].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.replace("(text) ", ""))).take(4).collect()).unwrap_or_default();
                kit.insert(id.clone(), lines);
                let v: serde_json::Value = serde_json::from_str(&sc).unwrap_or_default();
                let vec = ["support", "healer", "defender", "debuffer", "dps_na", "dps_ca", "dps_skill"].iter().map(|k| v[k].as_f64().unwrap_or(0.0)).collect();
                let rl: Vec<String> = serde_json::from_str(&rl).unwrap_or_default();
                let back = serde_json::from_str::<Vec<serde_json::Value>>(&back).map(|b| !b.is_empty()).unwrap_or(false);
                roles.insert(id, (vec, rl, back));
            }
        }

        // weapons and summons: what they are, which skills they carry
        let mut items: HashMap<String, Item> = HashMap::new();
        let mut s = game.prepare("SELECT id, name, COALESCE(series, ''), element, COALESCE(weapon_type, '') FROM weapons")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?)))? {
            let (id, name, series, el, kind) = r?;
            items.insert(id, Item { name, element: el, series, kind, skills: HashSet::new() });
        }
        let mut s = game.prepare("SELECT weapon_id, name FROM weapon_skills")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, name) = r?;
            if let Some(it) = items.get_mut(&id) { it.skills.insert(name.to_lowercase()); }
        }
        let mut s = game.prepare("SELECT id, name, COALESCE(series, ''), element FROM summons")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))? {
            let (id, name, series, el) = r?;
            items.insert(id, Item { name, element: el, series, kind: "summon".into(), skills: HashSet::new() });
        }
        // listed alternatives for weapon and summon slots, paired with the wiki's item there
        let mut item_swaps: HashMap<(String, String, String), f64> = HashMap::new();
        let mut item_usage: HashMap<String, f64> = HashMap::new();
        let mut s = game.prepare("SELECT weapons, main_summon, support_summon, subs, COALESCE(swaps, '[]'), COALESCE(element, '') FROM reference_teams")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?)))? {
            let (weapons, main, support, subs, swaps, el) = r?;
            let ids = |v: &str| -> Vec<Option<String>> {
                serde_json::from_str::<Vec<serde_json::Value>>(v).unwrap_or_default().iter().map(|x| x["id"].as_str().map(str::to_string)).collect()
            };
            let one = |v: &str| serde_json::from_str::<serde_json::Value>(v).ok().and_then(|x| x["id"].as_str().map(str::to_string));
            let ws = ids(&weapons);
            let ss = ids(&subs);
            for id in ws.iter().chain(ss.iter()).flatten().chain(one(&main).iter()) { *item_usage.entry(id.clone()).or_default() += 1.0; }
            for sw in serde_json::from_str::<Vec<serde_json::Value>>(&swaps).unwrap_or_default() {
                let slot = sw["slot"].as_str().unwrap_or("");
                let at: Option<String> = match slot {
                    "mh" => ws.first().cloned().flatten(),
                    "main" => one(&main),
                    "support" => one(&support),
                    s if s.starts_with("sub") => ss.get(4 + s[3..].parse::<usize>().unwrap_or(1) - 1).cloned().flatten(),
                    s if s.starts_with('s') => ss.get(s[1..].parse::<usize>().unwrap_or(1) - 1).cloned().flatten(),
                    s => s.parse::<usize>().ok().and_then(|n| ws.get(n).cloned().flatten()),
                };
                let Some(at) = at else { continue };
                for p in sw["picks"].as_array().into_iter().flatten() {
                    if let Some(id) = p["id"].as_str() {
                        *item_swaps.entry((at.clone(), id.to_string(), el.clone())).or_default() += 1.0;
                        *item_swaps.entry((id.to_string(), at.clone(), el.clone())).or_default() += 1.0;
                    }
                }
            }
        }
        Ok(Self { names, element, abilities, class_abilities, idf, swaps, usage, max_usage, roles, kit, items, item_swaps, item_usage })
    }

    /// A character's job in a few words, from their role profile.
    fn role_label(&self, id: &str) -> (String, bool) {
        let Some((v, roles, back)) = self.roles.get(id) else { return (String::new(), false) };
        let label = if roles.iter().any(|r| r == "attacker") {
            // v: support, healer, defender, debuffer, NA, CA, skill
            let styles = [("Normal attack", v[4]), ("Charge attack", v[5]), ("Skill", v[6])];
            let best = styles.iter().cloned().fold(("", 0.0), |a, b| if b.1 > a.1 { b } else { a });
            format!("{} DPS", best.0)
        } else if let Some(r) = roles.first() {
            let mut c = r.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        } else { String::new() };
        (label, *back)
    }

    fn name(&self, id: &str) -> String {
        self.names.get(id).cloned().unwrap_or_else(|| id.to_string())
    }

    fn of(&self, id: &str) -> HashSet<String> {
        self.abilities.get(id).cloned().unwrap_or_default()
    }

    /// Abilities that help the team or hit the boss (self-only ones don't cover a raid's needs).
    fn team_side(&self, ids: &[&str], mc_skills: &[String]) -> HashSet<String> {
        let mut out = HashSet::new();
        for id in ids {
            out.extend(self.of(id).into_iter().filter(|a| a.ends_with("/team") || a.ends_with("/foe")));
        }
        for s in mc_skills {
            if let Some(a) = self.class_abilities.get(&s.trim().to_lowercase()) {
                out.extend(a.iter().filter(|a| a.ends_with("/team") || a.ends_with("/foe")).cloned());
            }
        }
        out
    }

    fn similarity(&self, a: &HashSet<String>, b: &HashSet<String>) -> f64 {
        let w = |s: &mut dyn Iterator<Item = &String>| s.map(|x| self.idf.get(x).cloned().unwrap_or(0.0)).sum::<f64>();
        let den = w(&mut a.union(b));
        if den > 0.0 { w(&mut a.intersection(b)) / den } else { 0.0 }
    }

    /// How well `cand` replaces `wiki` in a team that still needs `lost` (requirements
    /// only `wiki` covered). Returns the score and the reasons, best first.
    fn replace_score(&self, wiki: &str, cand: &str, lost: &HashSet<String>) -> (f64, Vec<String>) {
        let mut why = Vec::new();
        let mut score = 0.0;
        if let Some(&(lists, teams, raids)) = self.swaps.get(&(wiki.to_string(), cand.to_string())) {
            score += (1.0 + lists + teams).ln() + 0.5 * raids;
            let mut parts = Vec::new();
            if lists > 0.0 { parts.push(format!("listed as an alternative {}×", lists)); }
            if teams > 0.0 { parts.push(format!("swapped in {} near-identical team{}", teams, if teams == 1.0 { "" } else { "s" })); }
            why.push(format!("wiki teams use them for the same slot ({}, {} raid{})", parts.join(", "), raids, if raids == 1.0 { "" } else { "s" }));
        }
        let cand_ab = self.of(cand);
        let kept: Vec<&String> = lost.iter().filter(|a| cand_ab.contains(*a)).collect();
        if !lost.is_empty() {
            score += 1.5 * kept.len() as f64 / lost.len() as f64;
            if !kept.is_empty() {
                let mut k: Vec<String> = kept.iter().map(|a| a.split('/').next().unwrap_or("").replace('_', " ")).collect();
                k.sort();
                why.push(format!("keeps what this raid needs: {}", k.join(", ")));
            }
        }
        // the same job: role scores alike (and both, or neither, working from the back row)
        if let (Some(a), Some(b)) = (self.roles.get(wiki), self.roles.get(cand)) {
            let dot: f64 = a.0.iter().zip(&b.0).map(|(x, y)| x * y).sum();
            let n = |v: &Vec<f64>| v.iter().map(|x| x * x).sum::<f64>().sqrt();
            let cos = if n(&a.0) > 0.0 && n(&b.0) > 0.0 { dot / (n(&a.0) * n(&b.0)) } else { 0.0 };
            score += cos + if a.2 == b.2 { 0.2 } else { 0.0 };
            let shared: Vec<&String> = a.1.iter().filter(|r| b.1.contains(r)).collect();
            if cos >= 0.8 && !shared.is_empty() {
                why.push(format!("same role ({})", shared.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
            }
        }
        let sim = self.similarity(&self.of(wiki), &cand_ab);
        score += 0.5 * sim;
        if sim >= 0.3 { why.push("similar kit".into()); }
        score += 0.8 * self.usage.get(cand).cloned().unwrap_or(0.0) / self.max_usage;
        (score, why)
    }
}

impl Knowledge {
    fn item_name(&self, id: &str) -> String {
        self.items.get(id).map(|i| i.name.clone()).unwrap_or_else(|| id.to_string())
    }

    /// How well an owned weapon or summon stands in for the wiki's, and why.
    fn item_score(&self, wiki: &str, cand: &str, team_el: &str) -> (f64, Vec<String>) {
        let (Some(w), Some(c)) = (self.items.get(wiki), self.items.get(cand)) else { return (0.0, vec![]) };
        let mut score = 0.0;
        let mut why = Vec::new();
        // alternatives count only when listed by teams of the same element
        if let Some(n) = self.item_swaps.get(&(wiki.to_string(), cand.to_string(), team_el.to_string())) {
            score += 1.0 + n.ln_1p();
            why.push("listed by wiki teams as an alternative".to_string());
        }
        let shared: Vec<&String> = w.skills.intersection(&c.skills).collect();
        if !w.skills.is_empty() && !shared.is_empty() {
            score += 1.2 * shared.len() as f64 / w.skills.len() as f64;
            let mut names: Vec<String> = shared.iter().map(|s| s.to_string()).collect();
            names.sort();
            why.push(format!("same skill{}: {}", if names.len() == 1 { "" } else { "s" }, names.join(", ")));
        }
        if !w.series.is_empty() && w.series == c.series {
            score += 0.6;
            why.push(format!("same series ({})", c.series));
        }
        if w.kind != "summon" && w.kind == c.kind {
            score += 0.3;
        }
        score += 0.5 * self.item_usage.get(cand).cloned().unwrap_or(0.0).min(20.0) / 20.0;
        (score, why)
    }

    /// The grid laid out the way players set it: the main hand first; then rows of three
    /// with copies of the same weapon first (the biggest set on the top row), regular
    /// weapons, Opus, Celestial, and Ultima / Destroyer / Seraphic in the last slots.
    /// Extra-slot weapons (past the first ten) keep their place. Options move with
    /// their weapon.
    fn grid_order(&self, weapons: Vec<Slot>, options: Vec<Vec<Alt>>) -> (Vec<Slot>, Vec<Vec<Alt>>) {
        if weapons.len() < 3 {
            return (weapons, options);
        }
        let core = weapons.len().min(10);
        let mut copies: HashMap<String, usize> = HashMap::new();
        for s in &weapons[1..core] { if let Some(id) = s.id() { *copies.entry(id.to_string()).or_default() += 1; } }
        let series = |s: &Slot| s.id().and_then(|id| self.items.get(id)).map(|x| x.series.as_str()).unwrap_or("");
        let tier = |s: &Slot| -> usize {
            let n = s.id().and_then(|id| copies.get(id)).cloned().unwrap_or(0);
            match series(s) {
                "ultima" | "destroyer" | "seraphic" => 4,
                "celestial" => 3,
                "dark opus" => 2,
                _ if n >= 2 => 0,
                _ => 1,
            }
        };
        let mut idx: Vec<usize> = (1..core).collect();
        idx.sort_by_key(|&i| {
            let s = &weapons[i];
            let n = s.id().and_then(|id| copies.get(id)).cloned().unwrap_or(0);
            (tier(s), std::cmp::Reverse(n), s.id().unwrap_or("").to_string(), i)
        });
        let order: Vec<usize> = std::iter::once(0).chain(idx).chain(core..weapons.len()).collect();
        let w: Vec<Slot> = order.iter().map(|&i| weapons[i].clone()).collect();
        let o: Vec<Vec<Alt>> = order.iter().map(|&i| options.get(i).cloned().unwrap_or_default()).collect();
        (w, o)
    }

    /// Whether an owned piece can stand in for the wiki's: from the team's element; when
    /// the wiki runs an off-element piece on purpose (a Water Yatima in a Fire team),
    /// another off-element piece only from the same series.
    fn fits(&self, wiki: &str, cand: &str, team_el: &str) -> bool {
        let w = self.items.get(wiki);
        let Some(x) = self.items.get(cand) else { return false };
        let off = w.map(|w| w.element != team_el && !team_el.is_empty()).unwrap_or(false);
        if x.element == team_el || team_el.is_empty() && w.map(|w| w.element == x.element).unwrap_or(false) { return true; }
        off && w.map(|w| !w.series.is_empty() && w.series == x.series).unwrap_or(false)
    }

    /// The next best owned weapons or summons for each slot, besides what the slot holds:
    /// pieces with copies to spare (not already used up elsewhere in the same list).
    fn item_options(&self, wiki: &[String], chosen: &[Slot], owned: &HashMap<String, usize>, team_el: &str, main_types: &[String]) -> Vec<Vec<Alt>> {
        let mut used: HashMap<&str, usize> = HashMap::new();
        for s in chosen { if let Some(id) = s.id() { *used.entry(id).or_default() += 1; } }
        wiki.iter().zip(chosen).enumerate().map(|(i, (w, s))| {
            let wieldable = |c: &str| i > 0 || main_types.is_empty() || self.items.get(c).map(|x| main_types.contains(&x.kind)).unwrap_or(false);
            let mut alts: Vec<(f64, Alt)> = owned.iter()
                .filter(|(c, n)| Some(c.as_str()) != s.id() && **n > used.get(c.as_str()).cloned().unwrap_or(0) && self.fits(w, c, team_el) && wieldable(c))
                .map(|(c, _)| {
                    let (sc, why) = if c == w { (9.0, vec!["the wiki's own pick".to_string()]) } else { self.item_score(w, c, team_el) };
                    (sc, Alt { id: c.clone(), name: self.item_name(c), why: if why.is_empty() { "same element".into() } else { why.join("; ") } })
                })
                // summons have no skills to compare, so their bar is lower
                .filter(|(sc, _)| *sc > if self.items.get(w).map(|x| x.kind == "summon").unwrap_or(false) { 0.3 } else { 0.6 })
                .collect();
            alts.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then_with(|| a.1.id.cmp(&b.1.id)));
            alts.into_iter().take(3).map(|(_, a)| a).collect()
        }).collect()
    }

    /// The wiki's weapons or summons, kept where owned (copies counted) and otherwise
    /// replaced by the best owned stand-in of the same element.
    /// `main_types`: the weapon types the MC's class can wield; a stand-in for the main
    /// hand (slot 0) must be one of them (empty: no limit, e.g. summons).
    fn adapt_items(&self, wiki: &[String], owned: &HashMap<String, usize>, team_el: &str, main_types: &[String]) -> Vec<Slot> {
        let mut left = owned.clone();
        let mut out: Vec<Option<Slot>> = vec![None; wiki.len()];
        for (i, id) in wiki.iter().enumerate() {
            if !self.items.contains_key(id) || (i == 0 && !main_types.is_empty()
                && !main_types.contains(&self.items[id].kind)) {
                out[i] = Some(Slot::Open { wiki: self.item_name(id) });
                continue;
            }
            if let Some(n) = left.get_mut(id) {
                if *n > 0 {
                    *n -= 1;
                    out[i] = Some(Slot::Kept { id: id.clone(), name: self.item_name(id) });
                }
            }
        }
        for (i, id) in wiki.iter().enumerate() {
            if out[i].is_some() { continue; }
            // A stand-in comes from the team's element. When the wiki runs an off-element
            // piece on purpose (a Water Yatima in a Fire team), another off-element piece
            // only qualifies from the same series.
            let wieldable = |c: &str| i > 0 || main_types.is_empty() || self.items.get(c).map(|x| main_types.contains(&x.kind)).unwrap_or(false);
            let best = left.iter()
                .filter(|(c, n)| **n > 0 && self.fits(id, c, team_el) && wieldable(c))
                .map(|(c, _)| { let (sc, why) = self.item_score(id, c, team_el); (sc, c.clone(), why) })
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then_with(|| b.1.cmp(&a.1)));
            out[i] = Some(match best {
                Some((sc, c, why)) if sc > 0.3 => {
                    *left.get_mut(&c).unwrap() -= 1;
                    let why = if why.is_empty() { "the closest owned option".to_string() } else { why.join("; ") };
                    Slot::Swapped { wiki: self.item_name(id), id: c.clone(), name: self.item_name(&c), why, confidence: sc }
                }
                _ => Slot::Open { wiki: self.item_name(id) },
            });
        }
        out.into_iter().map(|s| s.unwrap()).collect()
    }
}

/// The raid's teams adapted to an owned collection, best first. A raid with no teams of
/// its own borrows them from the closest raid against a boss of the same element (the
/// same boss line first, e.g. Tiamat from Tiamat Aura Omega), marked with `built_for`.
pub fn proven_teams(game: &Connection, know: &Knowledge, raid_id: &str, have: &Collection) -> Result<Vec<ProvenTeam>> {
    let own = teams_for(game, know, raid_id, have)?;
    if !own.is_empty() {
        return Ok(own);
    }
    let (el, line): (String, String) = game
        .query_row("SELECT COALESCE(element, ''), id FROM raids WHERE id = ?1", [raid_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap_or_default();
    let boss = line.split('-').next().unwrap_or("").to_string();
    let mut s = game.prepare(
        "SELECT r.id, r.name, COUNT(t.id) FROM raids r JOIN reference_teams t ON t.raid_id = r.id
         WHERE COALESCE(r.element, '') = ?1 AND r.id != ?2 GROUP BY r.id",
    )?;
    let mut donors: Vec<(i64, String, String)> = s
        .query_map([&el, &raid_id.to_string()], |r| {
            let id: String = r.get(0)?;
            let same_line = (id.split('-').next() == Some(boss.as_str())) as i64;
            Ok((same_line * 1000 + r.get::<_, i64>(2)?, id, r.get(1)?))
        })?
        .collect::<std::result::Result<_, _>>()?;
    donors.sort_by(|a, b| b.0.cmp(&a.0));
    let Some((_, donor, name)) = donors.into_iter().next() else { return Ok(vec![]) };
    let mut teams = teams_for(game, know, &donor, have)?;
    for t in &mut teams {
        t.built_for = Some(name.clone());
        let ids = t.slots.iter().filter_map(|s| s.id().map(str::to_string)).collect::<Vec<_>>();
        (t.covered, t.missing) = check_needs(game, know, raid_id, &ids, &t.mc_skills)?;
        t.wiki_covered = 0;
    }
    Ok(teams)
}

fn teams_for(game: &Connection, know: &Knowledge, raid_id: &str, have: &Collection) -> Result<Vec<ProvenTeam>> {
    let owned = &have.characters;
    let mut req: HashSet<String> = HashSet::new();
    let mut s = game.prepare("SELECT ability, scope FROM raid_requirements WHERE raid_id = ?1 AND kind = 'steady'")?;
    for r in s.query_map([raid_id], |r| Ok(format!("{}/{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        req.insert(r?);
    }
    let mut s = game.prepare(
        "SELECT COALESCE(title, ''), COALESCE(setup_tags, '[]'), COALESCE(class, ''), COALESCE(mc_skills, '[]'), characters,
                COALESCE(comments, ''), COALESCE(rotation, ''), weapons, main_summon, support_summon, subs, COALESCE(element, '') FROM reference_teams WHERE raid_id = ?1",
    )?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, String, String, String, String, String, String, String, String, String, String)> = s
        .query_map([raid_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let ids = |v: &str| -> Vec<String> {
        serde_json::from_str::<Vec<serde_json::Value>>(v).unwrap_or_default().iter()
            .map(|x| x["id"].as_str().or_else(|| x["name"].as_str()).unwrap_or("Unknown").to_string()).collect()
    };
    let one = |v: &str| serde_json::from_str::<serde_json::Value>(v).ok().and_then(|x| x["id"].as_str().map(str::to_string));
    let owned_summons: HashMap<String, usize> = have.summons.iter().map(|s| (s.clone(), 1)).collect();

    let mut out = Vec::new();
    for (title, setup, class, skills, chars, comments, rotation, weapons_json, main_json, support_json, subs_json, team_el) in rows {
        let setup: Vec<String> = serde_json::from_str(&setup).unwrap_or_default();
        let mc_skills: Vec<String> = serde_json::from_str(&skills).unwrap_or_default();
        let wiki = ids(&chars);
        if wiki.is_empty() { continue; }
        let wiki_refs: Vec<&str> = wiki.iter().map(String::as_str).collect();
        let wiki_cov = know.team_side(&wiki_refs, &mc_skills).intersection(&req).count();

        // Owned picks first, so replacements know what the rest of the team already covers.
        let mut seen = HashSet::new();
        let mut chosen: Vec<Option<String>> = wiki.iter().map(|c| (owned.contains(c) && seen.insert(know.name(c))).then(|| c.clone())).collect();
        let mut slots: Vec<Option<Slot>> = chosen.iter().map(|c| c.as_ref().map(|c| Slot::Kept { id: c.clone(), name: know.name(c) })).collect();
        for i in 0..wiki.len() {
            if chosen[i].is_some() { continue; }
            let others: Vec<&str> = chosen.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, c)| c.as_deref()).collect();
            let rest = know.team_side(&others, &mc_skills);
            let lost: HashSet<String> = know.of(&wiki[i]).into_iter().filter(|a| req.contains(a) && !rest.contains(a)).collect();
            let el = know.element.get(&wiki[i]).cloned().unwrap_or_default();
            let best = owned.iter()
                .filter(|c| know.element.get(*c) == Some(&el) && !seen.contains(&know.name(c)))
                .map(|c| { let (sc, why) = know.replace_score(&wiki[i], c, &lost); (sc, c, why) })
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then_with(|| b.1.cmp(a.1)));
            match best {
                Some((sc, c, why)) if sc > 0.05 => {
                    let why = if why.is_empty() { "the closest owned option for this element".to_string() } else { why.join("; ") };
                    slots[i] = Some(Slot::Swapped { wiki: know.name(&wiki[i]), id: c.clone(), name: know.name(c), why, confidence: sc });
                    seen.insert(know.name(c));
                    chosen[i] = Some(c.clone());
                }
                _ => slots[i] = Some(Slot::Open { wiki: know.name(&wiki[i]) }),
            }
        }
        // other good owned characters for each slot, scored the way the pick was
        let slot_options: Vec<Vec<Alt>> = (0..wiki.len()).map(|i| {
            let others: Vec<&str> = chosen.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, c)| c.as_deref()).collect();
            let rest = know.team_side(&others, &mc_skills);
            let lost: HashSet<String> = know.of(&wiki[i]).into_iter().filter(|a| req.contains(a) && !rest.contains(a)).collect();
            let el = know.element.get(&wiki[i]).cloned().unwrap_or_default();
            let mut alts: Vec<(f64, Alt)> = owned.iter()
                .filter(|c| know.element.get(*c) == Some(&el) && !seen.contains(&know.name(c)))
                .map(|c| {
                    let (sc, why) = if *c == wiki[i] { (9.0, vec!["the wiki's own pick".to_string()]) } else { know.replace_score(&wiki[i], c, &lost) };
                    let (job, _) = know.role_label(c);
                    let mut why = why;
                    if why.is_empty() && !job.is_empty() { why.push(job.to_lowercase()); }
                    (sc, Alt { id: c.clone(), name: know.name(c), why: why.join("; ") })
                })
                .filter(|(sc, _)| *sc > 0.8)
                .collect();
            alts.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then_with(|| a.1.id.cmp(&b.1.id)));
            alts.into_iter().take(3).map(|(_, a)| a).collect()
        }).collect();
        let picked: Vec<&str> = chosen.iter().flatten().map(String::as_str).collect();
        let cov = know.team_side(&picked, &mc_skills);
        let mut covered: Vec<String> = req.iter().filter(|a| cov.contains(*a)).cloned().collect();
        let mut missing: Vec<String> = req.iter().filter(|a| !cov.contains(*a)).cloned().collect();
        covered.sort();
        missing.sort();
        let slots: Vec<Slot> = slots.into_iter().map(|s| s.unwrap()).collect();
        let mut wiki_weapons = ids(&weapons_json);
        if !serde_json::from_str::<serde_json::Value>(&weapons_json).unwrap_or_default()[0]["main"].as_bool().unwrap_or(false) {
            wiki_weapons.insert(0, "Unknown main hand".into());
        }
        // the main hand must be a weapon type the MC's class can wield
        let main_types: Vec<String> = game
            .query_row("SELECT weapons FROM classes WHERE lower(name) = lower(?1)", [class.trim()], |r| r.get::<_, String>(0))
            .map(|w| w.split(',').map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()).collect())
            .unwrap_or_default();
        let weapons = know.adapt_items(&wiki_weapons, &have.weapons, &team_el, &main_types);
        let weapon_options = know.item_options(&wiki_weapons, &weapons, &have.weapons, &team_el, &main_types);
        let (weapons, weapon_options) = know.grid_order(weapons, weapon_options);
        // main summon and subs from the collection; the support is a friend's
        let mut own_summons = vec![one(&main_json).unwrap_or_else(|| "Unknown main".into())];
        own_summons.extend(ids(&subs_json));
        let mut summons = know.adapt_items(&own_summons, &owned_summons, &team_el, &[]);
        let mut summon_options = know.item_options(&own_summons, &summons, &owned_summons, &team_el, &[]);
        let support = one(&support_json).map(|sup| Slot::Kept {
            id: sup.clone(), name: format!("{} (friend summon)", know.item_name(&sup))
        }).unwrap_or_else(|| Slot::Open { wiki: "Unknown support".into() });
        summons.insert(1, support);
        summon_options.insert(1, vec![]);
        let kept = slots.iter().filter(|s| matches!(s, Slot::Kept { .. })).count() as f64;
        let open = slots.iter().filter(|s| matches!(s, Slot::Open { .. })).count() as f64;
        let conf: f64 = slots.iter().map(|s| if let Slot::Swapped { confidence, .. } = s { confidence.min(3.0) / 3.0 } else { 0.0 }).sum();
        let n = slots.len() as f64;
        let req_share = if req.is_empty() { 1.0 } else { covered.len() as f64 / req.len() as f64 };
        // works first: the raid's needs covered and the team as the wiki ran it; a speed
        // (burst) setup only ranks high when the player owns nearly all of it
        let speed = setup.iter().any(|t| t == "blue") && !setup.iter().any(|t| t == "fa");
        // the grid matters too: kept or well-replaced weapons, few open slots
        let wn = weapons.len().max(1) as f64;
        let wkept = weapons.iter().filter(|s| matches!(s, Slot::Kept { .. })).count() as f64;
        let wopen = weapons.iter().filter(|s| matches!(s, Slot::Open { .. })).count() as f64;
        let mut score = 3.0 * req_share + 2.0 * (kept + 0.6 * conf) / n - 2.0 * open / n + 1.0 * wkept / wn - 1.0 * wopen / wn;
        if speed && kept / n < 0.8 { score -= 1.0; }
        // fewer than four characters is a support or honors setup (joining someone
        // else's raid), not a team that clears the fight
        if wiki.len() < 4 { score -= 2.0; }
        let elements: HashMap<String, String> = weapons.iter().chain(summons.iter()).filter_map(|s| s.id())
            .chain(weapon_options.iter().chain(summon_options.iter()).flatten().map(|a| a.id.as_str()))
            .filter_map(|id| know.items.get(id).map(|x| (id.to_string(), x.element.clone()))).collect();
        out.push(ProvenTeam { title, element: team_el.clone(), setup, class, mc_skills, slots, weapons, summons, covered, missing, wiki_covered: wiki_cov, comments, rotation, score, damage: None,
            roles: picked.iter().map(|id| (id.to_string(), know.role_label(id)))
                .chain(slot_options.iter().flatten().map(|a| (a.id.clone(), know.role_label(&a.id)))).collect(),
            elements, grid_stats: vec![],
            kit: picked.iter().map(|id| (id.to_string(), know.kit.get(*id).cloned().unwrap_or_default())).collect(),
            slot_options, weapon_options, summon_options, built_for: None, drawbacks: vec![] });
    }
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    Ok(out)
}

/// A stand-in collection until the player's own can be imported: a mid-level account
/// that owns everything in the pack except about half of what wiki teams use (the
/// same half every time), with three copies of each weapon.
pub fn sample_collection(game: &Connection) -> Result<Collection> {
    fn keep(id: &str) -> bool {
        let mut h: u64 = 1469598103934665603 ^ 7;
        for b in id.bytes() { h = (h ^ b as u64).wrapping_mul(1099511628211); }
        h % 100 >= 50
    }
    let list = |sql: &str| -> Result<Vec<String>> {
        Ok(game.prepare(sql)?.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?)
    };
    let mut used: HashSet<String> = HashSet::new();
    // Packs without reference teams have no exclusions for the sample account.
    let sql = if game.table_exists(None, "reference_teams")? {
        "SELECT characters, weapons, subs, main_summon FROM reference_teams"
    } else {
        "SELECT NULL, NULL, NULL, NULL WHERE 0"
    };
    let mut s = game.prepare(sql)?;
    for r in s.query_map([], |r| Ok([r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?]))? {
        for col in r? {
            let v: serde_json::Value = serde_json::from_str(&col).unwrap_or_default();
            let items = if let Some(a) = v.as_array() { a.clone() } else { vec![v] };
            used.extend(items.iter().filter_map(|x| x["id"].as_str().map(str::to_string)));
        }
    }
    let pick = |all: Vec<String>| all.into_iter().filter(|c| !used.contains(c) || keep(c)).collect::<Vec<_>>();
    Ok(Collection {
        characters: pick(list("SELECT id FROM characters WHERE rarity = 'SSR'")?).into_iter().collect(),
        weapons: pick(list("SELECT id FROM weapons WHERE rarity = 'SSR'")?).into_iter().map(|w| (w, 3)).collect(),
        summons: pick(list("SELECT id FROM summons WHERE rarity = 'SSR'")?).into_iter().collect(),
    })
}

/// The raid's needs a party covers and misses, for rechecking after the player swaps a
/// character in: characters by id, the MC's skills by name.
pub fn check_needs(game: &Connection, know: &Knowledge, raid_id: &str, characters: &[String], mc_skills: &[String]) -> Result<(Vec<String>, Vec<String>)> {
    let mut req: Vec<String> = Vec::new();
    let mut s = game.prepare("SELECT ability, scope FROM raid_requirements WHERE raid_id = ?1 AND kind = 'steady'")?;
    for r in s.query_map([raid_id], |r| Ok(format!("{}/{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        req.push(r?);
    }
    let ids: Vec<&str> = characters.iter().map(String::as_str).collect();
    let cov = know.team_side(&ids, mc_skills);
    let (mut covered, mut missing): (Vec<String>, Vec<String>) = req.into_iter().partition(|a| cov.contains(a));
    covered.sort();
    missing.sort();
    Ok((covered, missing))
}
