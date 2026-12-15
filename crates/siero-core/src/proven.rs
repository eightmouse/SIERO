//! Teams that work first: start from the wiki's teams for a raid (each one a clear
//! somebody recorded), keep what the player owns, and replace what they don't with
//! the closest owned character for that job.
//!
//! "Closest" uses what players themselves wrote down (the swap map: listed
//! alternatives and near-identical teams), what the raid asks of a team (its learned
//! requirements, which a replacement should keep covered), what the character can
//! do (the ability table) and how often the wiki uses them. Every slot says why.
//!
//! This covers the party (characters and the MC's class and skills). The grid and
//! summons still come from the damage builder.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::Serialize;

use crate::Result;

#[derive(Debug, Clone, Serialize)]
pub enum Slot {
    /// The player owns the wiki's pick.
    Kept { id: String, name: String },
    /// A replacement, with what it was picked on.
    Swapped { wiki: String, id: String, name: String, why: String, confidence: f64 },
    /// Nothing owned fits; the slot is open.
    Open { wiki: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct ProvenTeam {
    pub title: String,
    pub setup: Vec<String>,
    pub class: String,
    pub mc_skills: Vec<String>,
    pub slots: Vec<Slot>,
    /// The raid's requirements this team still brings, and the ones it lost.
    pub covered: Vec<String>,
    pub missing: Vec<String>,
    /// Requirements the wiki's own team covered (for "did the swaps keep the job done?").
    pub wiki_covered: usize,
    pub comments: String,
    pub rotation: String,
    pub score: f64,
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
        let mut s = game.prepare("SELECT owner, owner_kind, ability, scope FROM character_abilities")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))? {
            let (owner, kind, a, scope) = r?;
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
        Ok(Self { names, element, abilities, class_abilities, idf, swaps, usage, max_usage })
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
            out.extend(self.of(id).into_iter().filter(|a| !a.ends_with("/self")));
        }
        for s in mc_skills {
            if let Some(a) = self.class_abilities.get(&s.trim().to_lowercase()) {
                out.extend(a.iter().filter(|a| !a.ends_with("/self")).cloned());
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
        let sim = self.similarity(&self.of(wiki), &cand_ab);
        score += 0.5 * sim;
        if sim >= 0.3 { why.push("similar kit".into()); }
        score += 0.8 * self.usage.get(cand).cloned().unwrap_or(0.0) / self.max_usage;
        (score, why)
    }
}

/// The raid's wiki teams, adapted to an owned collection, best first.
pub fn proven_teams(game: &Connection, know: &Knowledge, raid_id: &str, owned: &HashSet<String>) -> Result<Vec<ProvenTeam>> {
    let mut req: HashSet<String> = HashSet::new();
    let mut s = game.prepare("SELECT ability, scope FROM raid_requirements WHERE raid_id = ?1 AND kind = 'steady'")?;
    for r in s.query_map([raid_id], |r| Ok(format!("{}/{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        req.insert(r?);
    }
    let mut s = game.prepare(
        "SELECT COALESCE(title, ''), COALESCE(setup_tags, '[]'), COALESCE(class, ''), COALESCE(mc_skills, '[]'), characters,
                COALESCE(comments, ''), COALESCE(rotation, '') FROM reference_teams WHERE raid_id = ?1",
    )?;
    let rows: Vec<_> = s
        .query_map([raid_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?,
            r.get::<_, String>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(6)?)))?
        .collect::<std::result::Result<_, _>>()?;

    let mut out = Vec::new();
    for (title, setup, class, skills, chars, comments, rotation) in rows {
        let setup: Vec<String> = serde_json::from_str(&setup).unwrap_or_default();
        let mc_skills: Vec<String> = serde_json::from_str(&skills).unwrap_or_default();
        let wiki: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(&chars).unwrap_or_default()
            .iter().filter_map(|c| c["id"].as_str().map(str::to_string)).collect();
        if wiki.is_empty() { continue; }
        let wiki_refs: Vec<&str> = wiki.iter().map(String::as_str).collect();
        let wiki_cov = know.team_side(&wiki_refs, &mc_skills).intersection(&req).count();

        // Owned picks first, so replacements know what the rest of the team already covers.
        let mut chosen: Vec<Option<String>> = wiki.iter().map(|c| owned.contains(c).then(|| c.clone())).collect();
        let mut slots: Vec<Option<Slot>> = wiki.iter().map(|c| owned.contains(c).then(|| Slot::Kept { id: c.clone(), name: know.name(c) })).collect();
        for i in 0..wiki.len() {
            if chosen[i].is_some() { continue; }
            let others: Vec<&str> = chosen.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, c)| c.as_deref()).collect();
            let rest = know.team_side(&others, &mc_skills);
            let lost: HashSet<String> = know.of(&wiki[i]).into_iter().filter(|a| req.contains(a) && !rest.contains(a)).collect();
            let el = know.element.get(&wiki[i]).cloned().unwrap_or_default();
            let best = owned.iter()
                .filter(|c| know.element.get(*c) == Some(&el) && !chosen.iter().flatten().any(|x| x == *c))
                .map(|c| { let (sc, why) = know.replace_score(&wiki[i], c, &lost); (sc, c, why) })
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then_with(|| b.1.cmp(a.1)));
            match best {
                Some((sc, c, why)) if sc > 0.05 => {
                    let why = if why.is_empty() { "the closest owned option for this element".to_string() } else { why.join("; ") };
                    slots[i] = Some(Slot::Swapped { wiki: know.name(&wiki[i]), id: c.clone(), name: know.name(c), why, confidence: sc });
                    chosen[i] = Some(c.clone());
                }
                _ => slots[i] = Some(Slot::Open { wiki: know.name(&wiki[i]) }),
            }
        }
        let picked: Vec<&str> = chosen.iter().flatten().map(String::as_str).collect();
        let cov = know.team_side(&picked, &mc_skills);
        let mut covered: Vec<String> = req.iter().filter(|a| cov.contains(*a)).cloned().collect();
        let mut missing: Vec<String> = req.iter().filter(|a| !cov.contains(*a)).cloned().collect();
        covered.sort();
        missing.sort();
        let slots: Vec<Slot> = slots.into_iter().map(|s| s.unwrap()).collect();
        let kept = slots.iter().filter(|s| matches!(s, Slot::Kept { .. })).count() as f64;
        let open = slots.iter().filter(|s| matches!(s, Slot::Open { .. })).count() as f64;
        let conf: f64 = slots.iter().map(|s| if let Slot::Swapped { confidence, .. } = s { confidence.min(3.0) / 3.0 } else { 0.0 }).sum();
        let n = slots.len() as f64;
        let req_share = if req.is_empty() { 1.0 } else { covered.len() as f64 / req.len() as f64 };
        // works first: the raid's needs covered and the team as the wiki ran it; a speed
        // (burst) setup only ranks high when the player owns nearly all of it
        let speed = setup.iter().any(|t| t == "blue") && !setup.iter().any(|t| t == "fa");
        let mut score = 3.0 * req_share + 2.0 * (kept + 0.6 * conf) / n - 2.0 * open / n;
        if speed && kept / n < 0.8 { score -= 1.0; }
        out.push(ProvenTeam { title, setup, class, mc_skills, slots, covered, missing, wiki_covered: wiki_cov, comments, rotation, score });
    }
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    Ok(out)
}
