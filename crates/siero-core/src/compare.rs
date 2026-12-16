//! Checks the engine against the community teams on the wiki.
//!
//! The wiki's teams are a second opinion, not the answer. For each one we score
//! it with our own formula, build our own team from the same pool of pieces,
//! and explain every difference with numbers:
//! - the wiki piece scores higher by our own math  -> the engine picked wrong;
//! - our model can't read part of the wiki piece   -> a coverage gap to close;
//! - our pick scores higher and we read everything -> we say so, with the gap.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::engine::{apply_wiki_keys, load_boss_def, load_threats, load_weapons_for, summon_auras, Context, GridWeapon};
use crate::team::{build_team, team_score};
use crate::error::Result;
use crate::model::Element;
use crate::party::{evaluate_party, load_classes, load_members, mc_member, ClassDef, Member};

#[derive(Debug, Clone, Serialize)]
pub struct PieceNote {
    pub name: String,
    pub kind: &'static str, // "weapon" | "character"
    /// Change in our score if this wiki piece replaces our best slot for it, in %.
    pub swap_delta: f64,
    /// Effects on the piece our model can't read yet.
    pub unread: u32,
    pub verdict: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TeamComparison {
    pub title: String,
    pub setup: String,
    pub clear_time: String,
    pub wiki_grid: Vec<String>,
    pub wiki_mc: String,
    pub wiki_party: Vec<String>,
    pub our_grid: Vec<String>,
    pub our_mc: String,
    pub our_party: Vec<String>,
    /// Character ids of our party (MC excluded), for usage studies.
    pub our_party_ids: Vec<String>,
    /// Where each team's score comes from (grid buckets, party buffs, damage shares).
    pub wiki_detail: Vec<String>,
    /// Effects on the wiki team (weapons and characters) we can't read yet.
    pub wiki_unread: u32,
    pub our_detail: Vec<String>,
    /// Character ids of their party.
    pub wiki_party_ids: Vec<String>,
    /// Damage per turn, ours vs theirs, both scored by our formula.
    pub wiki_score: f64,
    pub our_score: f64,
    /// Raw damage per turn by our formula (no survival weighting), for calibration
    /// against the wiki's clear times.
    pub wiki_per_turn: f64,
    pub our_per_turn: f64,
    pub notes: Vec<PieceNote>,
    /// Wiki pieces we couldn't match to the data pack.
    pub unknown: Vec<String>,
}

fn element_of(s: &str) -> Option<Element> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
}

fn json_list(s: &str) -> Vec<serde_json::Value> {
    serde_json::from_str::<serde_json::Value>(s).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

fn mc() -> Member {
    Member { id: "mc".into(), name: "MC".into(), atk: 8_000.0, base_da: 7.0, base_ta: 3.0, ougi_multiplier: 450.0, ougi_cap: 0.0, specialty: vec![], effects: vec![], unmodelled: 0 }
}

fn verdict(delta: f64, unread: u32) -> String {
    if delta > 0.5 {
        format!("Better by our own math (+{delta:.1}%): the engine should have picked it.")
    } else if unread > 0 {
        format!("Scores {delta:.1}% here, but {unread} of its effects aren't readable yet, so it's probably underrated.")
    } else if delta > -2.0 {
        format!("About the same job ({delta:.1}%): a fair swap if that's what you own.")
    } else {
        format!("{delta:.1}% weaker here by our math, with everything on it read.")
    }
}

/// A team's raw damage per turn by our formula.
fn per_turn(grid: &[&GridWeapon], party: &[&Member], ctx: &Context) -> f64 {
    let mut c = ctx.clone();
    c.party_specialties = party.iter().map(|m| m.specialty.clone()).collect();
    let g = crate::engine::evaluate(grid, &c);
    evaluate_party(party, &g, ctx.enemy_def).per_turn
}

/// Compares the engine with every wiki team for a raid.
/// A team's score taken apart: the grid's buckets, the party's buffs, each member's share.
fn explain(grid: &[&GridWeapon], party: &[&Member], ctx: &Context) -> Vec<String> {
    let mut c = ctx.clone();
    c.party_specialties = party.iter().map(|m| m.specialty.clone()).collect();
    let g = crate::engine::evaluate(grid, &c);
    let p = evaluate_party(party, &g, ctx.enemy_def);
    vec![
        format!("grid: base {:.0} · normal {:.0}% · omega {:.0}% · ex {:.0}% · elem {:.0}% · echo {:.0}% · cap +{:.0}% · amplify {:.0}% · crit {:.0}% · per turn {:.0}",
            g.base_atk, g.normal, g.omega, g.ex, g.elemental, g.echo, g.damage_cap, g.amplify, g.crit, g.per_turn),
        format!("party: per turn {:.0} · team ATK normal +{:.0}% unique +{:.0}% · DA +{:.0} TA +{:.0} · echo +{:.0}% · cap +{:.0}% · DEF down {:.0}% · unread {}",
            p.per_turn, p.team_atk_normal, p.team_atk_unique, p.team_da, p.team_ta, p.echo, p.damage_cap, p.def_down, p.unmodelled),
        format!("split: normal {:.0} · C.A. {:.0} · one hit raw {:.0} → capped {:.0} · hits/turn {:.2}", p.from_normal, p.from_ougi, p.hit_raw, p.hit_capped, p.hits),
        format!("shares: {}", party.iter().zip(&p.shares).map(|(m, s)| format!("{} {:.0}%", m.name, s * 100.0)).collect::<Vec<_>>().join(", ")),
    ]
}

pub fn compare_raid(game: &Connection, raid_id: &str) -> Result<Vec<TeamComparison>> {
    compare_raid_some(game, raid_id, usize::MAX)
}

/// Like `compare_raid`, but builds our side only for the first `per_setup` wiki
/// teams of each setup (full auto, other). Building is the slow part.
pub fn compare_raid_some(game: &Connection, raid_id: &str, per_setup: usize) -> Result<Vec<TeamComparison>> {
    let foe: Option<Element> = game
        .query_row("SELECT element FROM raids WHERE id = ?1", [raid_id], |r| r.get::<_, Option<String>>(0))?
        .and_then(|e| element_of(&e));
    let mut stmt = game.prepare(
        "SELECT title, setup, clear_time, element, characters, weapons, main_summon, support_summon, COALESCE(weapon_keys, '{}'),
                COALESCE(class, ''), COALESCE(mc_skills, '[]')
         FROM reference_teams WHERE raid_id = ?1 AND element IS NOT NULL ORDER BY id",
    )?;
    #[allow(clippy::type_complexity)]
    let refs: Vec<(String, String, String, String, String, String, String, String, String, String, String)> = stmt
        .query_map([raid_id], |r| {
            Ok((r.get::<_, Option<String>>(0)?.unwrap_or_default(), r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                r.get::<_, Option<String>>(2)?.unwrap_or_default(), r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?))
        })?
        .collect::<std::result::Result<_, _>>()?;

    let mut cache: HashMap<String, (Vec<GridWeapon>, Vec<Member>)> = HashMap::new();
    struct Resolved { title: String, setup: String, time: String, el: String, element: Element, weapons: Vec<GridWeapon>, members: Vec<Member>, main: String, support: String, unknown: Vec<String>, class: String, skills: Vec<String> }
    let classes = load_classes(game)?;
    let mut teams: Vec<Resolved> = Vec::new();
    for (title, setup, time, el, chars, weapons, main, support, keys, class, skills) in refs {
        let skills: Vec<String> = serde_json::from_str(&skills).unwrap_or_default();
        let keys: serde_json::Value = serde_json::from_str(&keys).unwrap_or_default();
        let codes = |series: &str| -> Vec<String> {
            let k = if series == "dark opus" { "opus" } else { series };
            keys[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
        };
        let Some(element) = element_of(&el) else { continue };
        if !cache.contains_key(&el) {
            cache.insert(el.clone(), (load_weapons_for(game, element, false)?, load_members(game, element)?));
        }
        let (all_weapons, all_members) = &cache[&el];
        let w_by_id: HashMap<&str, &GridWeapon> = all_weapons.iter().map(|w| (w.id.as_str(), w)).collect();
        // A character with modes has one entry per mode; keep them all.
        let mut m_by_id: HashMap<&str, Vec<&Member>> = HashMap::new();
        for m in all_members { m_by_id.entry(m.id.as_str()).or_default().push(m); }
        let mut unknown = Vec::new();
        let ws: Vec<GridWeapon> = json_list(&weapons).iter().filter_map(|w| {
            let f = w["id"].as_str().and_then(|id| w_by_id.get(id)).map(|g| {
                let c = codes(g.series.as_deref().unwrap_or(""));
                if c.is_empty() { (*g).clone() } else { apply_wiki_keys(g, &c) }
            });
            if f.is_none() { unknown.push(w["name"].as_str().unwrap_or("?").to_string()); }
            f
        }).collect();
        let ms: Vec<Member> = json_list(&chars).iter().flat_map(|c| {
            let f: Vec<Member> = c["id"].as_str().and_then(|id| m_by_id.get(id)).map(|v| v.iter().map(|m| (*m).clone()).collect()).unwrap_or_default();
            if f.is_empty() { unknown.push(c["name"].as_str().unwrap_or("?").to_string()); }
            f
        }).collect();
        teams.push(Resolved { title, setup, time, el, element, weapons: ws, members: ms, main, support, unknown, class, skills });
    }

    // The pool per element: every weapon the wiki teams use here (as many copies
    // as the team that uses the most), and every character they use.
    let mut pools: HashMap<String, (Vec<GridWeapon>, Vec<Member>)> = HashMap::new();
    for t in &teams {
        let pool = pools.entry(t.el.clone()).or_default();
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for w in &t.weapons { *counts.entry(w.id.as_str()).or_default() += 1; }
        for (id, n) in counts {
            let have = pool.0.iter().filter(|w| w.id == id).count();
            if let Some(w) = t.weapons.iter().find(|w| w.id == id) {
                for _ in have..n { pool.0.push(w.clone()); }
            }
        }
        for m in &t.members {
            if !pool.1.iter().any(|p| p.id == m.id && p.name == m.name) { pool.1.push(m.clone()); }
        }
    }

    let mut out = Vec::new();
    let mut taken: HashMap<bool, usize> = HashMap::new();
    let teams: Vec<_> = teams.into_iter().filter(|t| {
        let n = taken.entry(t.setup == "fa").or_default();
        *n += 1;
        *n <= per_setup
    }).collect();
    for t in teams {
        let Resolved { title, setup, time, el, element, weapons: wiki_weapons, members: wiki_members, main, support, unknown, class, skills } = t;
        let (pool_weapons, pool_members) = pools[&el].clone();
        let summon = |s: &str| serde_json::from_str::<serde_json::Value>(s).ok().and_then(|v| v["id"].as_str().map(String::from));
        let mut auras = Vec::new();
        if let Some(id) = summon(&main) { auras.extend(summon_auras(game, &id, "main")?); }
        if let Some(id) = summon(&support) { auras.extend(summon_auras(game, &id, "main")?); }
        // Full-auto setups need to survive; speed setups only care about damage.
        let survival_weight = if setup == "fa" { 0.35 } else { 0.0 };
        let threats = load_threats(game, raid_id);
        // SIERO_DEF overrides every boss's DEF (calibration experiments only)
        let enemy_def = std::env::var("SIERO_DEF").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| load_boss_def(game, raid_id));
        let ctx = Context { element, foe, base_atk: 9_000.0, summon_atk: 6_000.0, hp: 1.0, auras, main_types: vec![], enemy_def, survival_weight, party_specialties: vec![], threats };

        // Their team, scored our way: their MC is their class with the sub-skills they list.
        let wiki_mc = wiki_mc(&classes, &class, &skills).unwrap_or_else(mc);
        let wiki_grid_refs: Vec<&GridWeapon> = wiki_weapons.iter().collect();
        // Their characters in order, each with every mode it has.
        let mut groups: Vec<Vec<&Member>> = Vec::new();
        for m in &wiki_members {
            match groups.iter_mut().find(|g| g[0].id == m.id) {
                Some(g) => g.push(m),
                None => groups.push(vec![m]),
            }
        }
        let mut wiki_party: Vec<&Member> = vec![&wiki_mc];
        wiki_party.extend(groups.iter().take(3).map(|g| g[0]));
        // Give each of their characters its best mode for this team.
        for (k, g) in groups.iter().take(3).enumerate() {
            if g.len() < 2 { continue; }
            let mut best = (team_score(&wiki_grid_refs, &wiki_party, &ctx).0, wiki_party[k + 1]);
            for v in g.iter().skip(1) {
                let mut p = wiki_party.clone();
                p[k + 1] = v;
                let sc = team_score(&wiki_grid_refs, &p, &ctx).0;
                if sc > best.0 { best = (sc, v); }
            }
            wiki_party[k + 1] = best.1;
        }
        let (wiki_score, _) = team_score(&wiki_grid_refs, &wiki_party, &ctx);

        // Our team, built from the shared pool (MC class and sub-skills included).
        let team = build_team(&pool_weapons, &mc(), &pool_members, &classes, &ctx);
        let our_grid: Vec<&GridWeapon> = team.grid.iter().collect();
        let our_party: Vec<&Member> = team.party.iter().collect();
        let our_score = team.score;

        // Every wiki piece we left out: what if it took our best slot for it?
        let mut notes = Vec::new();
        let our_ids: Vec<&str> = our_grid.iter().map(|w| w.id.as_str()).collect();
        for w in wiki_weapons.iter().filter(|w| !our_ids.contains(&w.id.as_str())) {
            if notes.iter().any(|n: &PieceNote| n.name == w.name) { continue; }
            let mut best = f64::MIN;
            for slot in 0..our_grid.len() {
                let mut g: Vec<&GridWeapon> = our_grid.clone();
                g[slot] = w;
                best = best.max(team_score(&g, &our_party, &ctx).0);
            }
            let delta = (best / our_score - 1.0) * 100.0;
            notes.push(PieceNote { name: w.name.clone(), kind: "weapon", swap_delta: delta, unread: w.unread_skills, verdict: verdict(delta, w.unread_skills) });
        }
        for g in groups.iter().filter(|g| !our_party.iter().any(|o| o.id == g[0].id)) {
            let mut best = f64::MIN;
            for m in g {
                for slot in 1..our_party.len() {
                    let mut p = our_party.clone();
                    p[slot] = m;
                    best = best.max(team_score(&our_grid, &p, &ctx).0);
                }
            }
            let m = g[0];
            // drop the " (Mode)" suffix only for characters that have modes
            let name = if g.len() > 1 { m.name.rsplit_once(" (").map_or(m.name.clone(), |(n, _)| n.to_string()) } else { m.name.clone() };
            let delta = (best / our_score - 1.0) * 100.0;
            notes.push(PieceNote { name, kind: "character", swap_delta: delta, unread: m.unmodelled, verdict: verdict(delta, m.unmodelled) });
        }

        out.push(TeamComparison {
            title, setup, clear_time: time,
            wiki_grid: wiki_weapons.iter().map(|w| {
                let k = w.key_names();
                if k.is_empty() { w.name.clone() } else { format!("{} [{}]", w.name, k.join(", ")) }
            }).collect(),
            wiki_mc: wiki_mc.name.clone(),
            wiki_unread: wiki_grid_refs.iter().map(|w| w.unread_skills).sum::<u32>() + wiki_party.iter().map(|m| m.unmodelled).sum::<u32>(),
            wiki_detail: explain(&wiki_grid_refs, &wiki_party, &ctx),
            our_detail: explain(&our_grid, &our_party, &ctx),
            wiki_party_ids: wiki_party.iter().skip(1).map(|m| m.id.clone()).collect(),
            our_party_ids: our_party.iter().skip(1).map(|m| m.id.clone()).collect(),
            wiki_party: wiki_party.iter().skip(1).map(|m| m.name.clone()).collect(),
            our_grid: our_grid.iter().map(|w| {
                let k = w.key_names();
                if k.is_empty() { w.name.clone() } else { format!("{} [{}]", w.name, k.join(", ")) }
            }).collect(),
            our_mc: our_party[0].name.clone(),
            our_party: our_party.iter().skip(1).map(|m| m.name.clone()).collect(),
            wiki_per_turn: per_turn(&wiki_grid_refs, &wiki_party, &ctx),
            our_per_turn: per_turn(&our_grid, &our_party, &ctx),
            wiki_score, our_score, notes, unknown,
        });
    }
    Ok(out)
}

/// The MC a wiki team describes: its class plus the sub-skills it lists.
fn wiki_mc(classes: &[ClassDef], class: &str, skills: &[String]) -> Option<Member> {
    let c = classes.iter().find(|c| c.name.eq_ignore_ascii_case(class.trim()))?;
    let subs: Vec<_> = skills
        .iter()
        .filter_map(|name| classes.iter().flat_map(|c| c.subs.iter()).find(|(n, _)| n.eq_ignore_ascii_case(name.trim())).cloned())
        .collect();
    Some(mc_member(c, &subs))
}


/// Damage per turn of adapted teams, by our formula, for breaking ties between teams
/// that are equally good at working (covering the raid, staying close to a clear).
pub struct DamageScorer<'a> {
    game: &'a Connection,
    raid: String,
    foe: Option<Element>,
    classes: Vec<ClassDef>,
    cache: HashMap<Element, (Vec<GridWeapon>, Vec<Member>)>,
}

impl<'a> DamageScorer<'a> {
    pub fn new(game: &'a Connection, raid_id: &str) -> Result<Self> {
        let foe = game
            .query_row("SELECT element FROM raids WHERE id = ?1", [raid_id], |r| r.get::<_, Option<String>>(0))?
            .and_then(|e| element_of(&e));
        Ok(Self { game, raid: raid_id.to_string(), foe, classes: load_classes(game)?, cache: HashMap::new() })
    }

    /// Fills `damage` on each team, then orders by how well it works, with damage
    /// deciding between teams within a small margin of each other.
    pub fn rank(&mut self, teams: &mut [crate::proven::ProvenTeam]) -> Result<()> {
        for t in teams.iter_mut() {
            t.damage = self.per_turn(t)?;
        }
        let best = teams.iter().filter_map(|t| t.damage).fold(0.0, f64::max).max(1.0);
        // damage moves a team by at most a quarter point of the works score
        teams.sort_by(|a, b| {
            let k = |t: &crate::proven::ProvenTeam| t.score + 0.25 * t.damage.unwrap_or(0.0) / best;
            k(b).partial_cmp(&k(a)).unwrap()
        });
        Ok(())
    }

    fn per_turn(&mut self, t: &mut crate::proven::ProvenTeam) -> Result<Option<f64>> {
        t.grid_stats.clear();
        if t.built_for.is_some() { return Ok(None); }
        let chars: Vec<&str> = t.slots.iter().take(3).filter_map(|s| s.id()).collect();
        let Some(el) = chars.iter().find_map(|id| {
            self.game.query_row("SELECT element FROM characters WHERE id = ?1", [id], |r| r.get::<_, String>(0)).ok().and_then(|e| element_of(&e))
        }) else { return Ok(None) };
        if !self.cache.contains_key(&el) {
            self.cache.insert(el, (load_weapons_for(self.game, el, false)?, load_members(self.game, el)?));
        }
        let (weapons, members) = &self.cache[&el];
        // The reference adapter doesn't carry installed keys. Report the known
        // fixed effects separately and never score a made-up first option.
        let fixed: Vec<_> = t.weapons.iter().filter_map(|s| s.id())
            .filter_map(|id| weapons.iter().find(|w| w.id == id)).map(|w| w.with_choice(vec![])).collect();
        if fixed.len() < 10 || fixed.len() != t.weapons.len() { return Ok(None); }
        let grid: Vec<_> = fixed.iter().collect();
        let Some(mc) = wiki_mc(&self.classes, &t.class, &t.mc_skills) else { return Ok(None) };
        let mut party: Vec<&Member> = vec![&mc];
        // the first four (front line) fight; a character with modes counts as its first mode
        for id in chars.iter().take(3) {
            if let Some(m) = members.iter().find(|m| m.id == *id) { party.push(m); }
        }
        let mut auras = Vec::new();
        // main and support summon auras (the first two summon slots)
        for s in t.summons.iter().take(2) {
            let Some(id) = s.id() else { return Ok(None) };
            let effects = summon_auras(self.game, id, "main")?;
            if effects.is_empty() { return Ok(None); }
            auras.extend(effects);
        }
        let ctx = Context { element: el, foe: self.foe, base_atk: 9_000.0, summon_atk: 6_000.0, hp: 1.0, auras, main_types: vec![],
            enemy_def: load_boss_def(self.game, &self.raid), survival_weight: 0.0,
            party_specialties: party.iter().map(|m| m.specialty.clone()).collect(), threats: load_threats(self.game, &self.raid) };
        let g = crate::engine::evaluate(&grid, &ctx);
        // what the grid adds up to, for the Details window
        let pct = |v: f64| format!("+{:.0}%", v);
        let fill = |v: f64, full: f64| (v / full * 100.0).clamp(0.0, 100.0);
        let mut st: Vec<(String, String, String, f64)> = vec![
            ("Attack".into(), "Normal ATK".into(), pct(g.normal), fill(g.normal, 200.0)),
            ("Attack".into(), "Ω ATK".into(), pct(g.omega), fill(g.omega, 300.0)),
            ("Attack".into(), "EX ATK".into(), pct(g.ex), fill(g.ex, 150.0)),
            ("Attack".into(), "Elemental".into(), pct(g.elemental), fill(g.elemental, 300.0)),
            ("Hits".into(), "Double attack".into(), format!("{:.0}%", g.double_attack), fill(g.double_attack, 100.0)),
            ("Hits".into(), "Triple attack".into(), format!("{:.0}%", g.triple_attack), fill(g.triple_attack, 100.0)),
            ("Limits".into(), "DMG cap".into(), pct(g.damage_cap), fill(g.damage_cap, 60.0)),
        ];
        if g.echo > 0.0 { st.push(("Extra".into(), "Echo".into(), pct(g.echo), fill(g.echo, 100.0))); }
        if g.crit > 0.0 { st.push(("Extra".into(), "Critical".into(), pct(g.crit), fill(g.crit, 100.0))); }
        if g.amplify > 0.0 { st.push(("Extra".into(), "Amplify".into(), pct(g.amplify), fill(g.amplify, 50.0))); }
        if g.supplemental > 0.0 { st.push(("Extra".into(), "Supplemental".into(), format!("+{:.0}", g.supplemental), fill(g.supplemental, 300_000.0))); }
        t.grid_stats = st;
        if grid.iter().any(|w| !w.key_slots.is_empty()) || party.len() != 4 || g.unread_skills != 0 || party.iter().any(|m| m.unmodelled > 0)
            || t.summons.len() < 2 || t.summons.iter().any(|s| s.id().is_none()) {
            return Ok(None);
        }
        let ca = !t.setup.iter().any(|tag| matches!(tag.as_str(), "noca" | "caoff"));
        if ca && grid.iter().flat_map(|w| &w.bonuses).chain(&ctx.auras).any(|b| b.stat.starts_with("ougi_")) {
            return Ok(None);
        }
        let damage = crate::party::evaluate_with_settings(&party, &g, ctx.enemy_def, ca, &HashMap::new());
        Ok(Some(damage.per_turn))
    }
}
