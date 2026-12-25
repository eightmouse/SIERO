//! Picking characters: what each one brings, and the best three for a fight.
//!
//! A character's value is the damage the whole party deals with them in it,
//! averaged over a fight: buffs count by how often they're up (duration ÷
//! cooldown), team buffs reach all four members, self buffs only the caster,
//! and debuffs on the boss (DEF Down above all) help everyone. Survival tools
//! are scored separately, so harder fights can weigh them more.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::engine::{attack, normal_soft_cap, Breakdown, Threats, Total};
use crate::error::Result;
use crate::model::Element;

#[derive(Debug, Clone, Serialize)]
pub struct CharEffect {
    pub source: String, // "skill" | "ougi" | "support"
    pub name: String,
    pub stat: String,
    pub group: String,
    pub value: Option<f64>,
    pub rate: Option<f64>,
    pub turns: Option<f64>,
    pub cooldown: Option<f64>,
    pub target: String,
    /// The skill this comes from ("<character id>:skill:<n>"), so skill-level rules can find it.
    #[serde(default)]
    pub skill: String,
    /// Usable once per fight ("Can't recast").
    #[serde(default)]
    pub once: bool,
    /// The mode this belongs to, for characters that switch between modes.
    #[serde(default)]
    pub mode: Option<String>,
    /// For cooldown effects aimed at named skills ("skill:1"): only those skills. Empty: all.
    #[serde(default)]
    pub only: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub atk: f64,
    pub base_da: f64,
    pub base_ta: f64,
    pub ougi_multiplier: f64,
    /// Charge attack damage cap (0 = not known: estimated from the multiplier).
    #[serde(default)]
    pub ougi_cap: f64,
    /// Weapon specialties, lower-case ("sabre", "staff"...).
    pub specialty: Vec<String>,
    /// Races, lower-case. Characters can have several. Empty: not known.
    #[serde(skip)]
    pub race: Vec<String>,
    pub effects: Vec<CharEffect>,
    /// Statuses on this character the engine doesn't model yet.
    pub unmodelled: u32,
}

/// One line of "what X brings", ready for the Reasoning screen.
#[derive(Debug, Clone, Serialize)]
pub struct Contribution {
    pub label: String,
    pub value: f64,
    /// "%" for percentage effects; "" for flat amounts (shields, healing, drain).
    pub unit: &'static str,
    pub uptime: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PartyBreakdown {
    pub per_turn: f64,
    /// Of per_turn: from normal attacks (with echoes) and from charge attacks.
    pub from_normal: f64,
    pub from_ougi: f64,
    /// Average per member: one normal hit before and after the cap, and hits per turn.
    pub hit_raw: f64,
    pub hit_capped: f64,
    pub hits: f64,
    /// General survival (heals, shields, mitigation, dodges...), uptime-weighted.
    pub survival: f64,
    /// Answers to boss debuffs: cleanses, debuff duration cuts, veils, debuff resistance.
    pub anti_debuff: f64,
    /// Answers to boss dispels.
    pub anti_dispel: f64,
    pub def_down: f64,
    pub team_atk_normal: f64,
    pub team_atk_unique: f64,
    pub team_da: f64,
    pub team_ta: f64,
    pub echo: f64,
    pub damage_cap: f64,
    /// Share of party damage each member deals, in member order.
    pub shares: Vec<f64>,
    pub unmodelled: u32,
}

/// The races in the pack's list, lower-case.
pub(crate) fn races_of(list: Option<&str>) -> Vec<String> {
    list.unwrap_or("").to_lowercase().split([',', '/']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// "For the purposes of race-based game mechanics, the Main Character's race is flagged as Other."
/// (gbf.wiki, Main Character). Some skills name the MC apart from that.
pub(crate) fn mc_races() -> Vec<String> {
    vec!["other".into(), crate::skill_text::MAIN_CHARACTER.into()]
}

pub fn load_members(game: &Connection, element: Element) -> Result<Vec<Member>> {
    let el = serde_json::to_value(element).unwrap().as_str().unwrap().to_string();
    let mut stmt = game.prepare(
        "SELECT id, name, COALESCE(atk_max, 0), COALESCE(base_da, 7), COALESCE(base_ta, 3), COALESCE(specialty, ''), race FROM characters
         WHERE element = ?1 AND rarity = 'SSR'",
    )?;
    let mut members: Vec<Member> = stmt
        .query_map([&el], |r| {
            Ok(Member {
                id: r.get(0)?, name: r.get(1)?, atk: r.get::<_, i64>(2)? as f64,
                base_da: r.get(3)?, base_ta: r.get(4)?, ougi_multiplier: 450.0, ougi_cap: 0.0,
                specialty: r.get::<_, String>(5)?.to_lowercase().split(|c| c == ',' || c == '/').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
                race: races_of(r.get::<_, Option<String>>(6)?.as_deref()),
                effects: vec![], unmodelled: 0,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    let index: HashMap<String, usize> = members.iter().enumerate().map(|(i, m)| (m.id.clone(), i)).collect();

    let mut s = game.prepare(
        "SELECT source_kind, source_id, stat, modifier_group, value_json, condition, note FROM effects
         WHERE source_kind IN ('character_skill', 'ougi', 'support_skill')",
    )?;
    let rows = s.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?,
            r.get::<_, String>(4)?, r.get::<_, Option<String>>(5)?, r.get::<_, Option<String>>(6)?))
    })?;
    for row in rows {
        let (kind, src, stat, group, json, cond, note) = row?;
        let Some(&i) = index.get(src.split(':').next().unwrap_or("")) else { continue };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
        // A charge attack that needs a mode or anything else isn't the usual one. Nothing here tracks
        // when it holds, so the character keeps the common SSR values and counts as incomplete.
        if matches!(stat.as_str(), "ougi_multiplier" | "ougi_cap") && !unconditional(cond.as_deref()) {
            if stat == "ougi_multiplier" { members[i].unmodelled += 1; }
            continue;
        }
        if stat == "ougi_multiplier" {
            members[i].ougi_multiplier = v["value"].as_f64().unwrap_or(450.0);
            continue;
        }
        if stat == "ougi_cap" {
            members[i].ougi_cap = v["value"].as_f64().unwrap_or(0.0);
            continue;
        }
        if stat == "status" {
            members[i].unmodelled += 1;
            continue;
        }
        if stat == "noted" {
            continue; // read: something the damage and safety model has no part for
        }
        members[i].effects.push(CharEffect {
            source: match kind.as_str() { "ougi" => "ougi", "support_skill" => "support", _ => "skill" }.into(),
            name: note.unwrap_or_default(),
            stat, group,
            value: v["value"].as_f64(), rate: v["rate"].as_f64(), turns: v["turns"].as_f64(), cooldown: v["cooldown"].as_f64(),
            target: cond.unwrap_or_default().trim_start_matches("target:").to_string(),
            skill: src.clone(),
            once: v["once"].as_bool().unwrap_or(false),
            mode: v["mode"].as_str().map(str::to_string),
            only: v["only"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        });
    }
    Ok(with_modes(members))
}

/// Whether a condition names only whom the effect reaches.
fn unconditional(condition: Option<&str>) -> bool {
    condition.unwrap_or_default().split(';').all(|part| part.is_empty() || part.starts_with("target:"))
}

/// A character with modes becomes one option per mode (same id, so a party
/// never holds two of them): shared effects plus that mode's own.
pub fn with_modes(members: Vec<Member>) -> Vec<Member> {
    let mut out = Vec::with_capacity(members.len());
    for m in members {
        let mut modes: Vec<String> = m.effects.iter().filter_map(|e| e.mode.clone()).collect();
        modes.sort();
        modes.dedup();
        if modes.is_empty() {
            out.push(m);
            continue;
        }
        for mode in modes {
            let mut v = m.clone();
            v.name = format!("{} ({mode})", m.name);
            v.effects.retain(|e| e.mode.as_deref().map_or(true, |x| x == mode));
            out.push(v);
        }
    }
    out
}

/// The status a buff is, for stacking: "High Chaser: Bonus DMG" and "Bonus DMG" are the
/// same status; levels and use counts don't make a different one.
fn status_key(name: &str) -> String {
    let n = name.rsplit_once(": ").map_or(name, |(_, s)| s).to_lowercase();
    let n = n.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
    n.replace(" (1 time)", "").trim().to_string()
}

/// Charge attacks come round roughly every few turns on auto.
const OUGI_EVERY: f64 = 3.5;

/// The length of fight uptimes are averaged over, for skills that can't be recast.
const FIGHT_TURNS: f64 = 20.0;

/// How the rest of the party speeds up one member's skills and stretches their buffs.
#[derive(Debug, Clone, Default)]
pub struct Tempo {
    /// Extra cooldown turns removed per turn (from "N-turn cut to skill cooldowns").
    pub cd_rate: f64,
    /// Skills of this member that end cooldowns: (the resetting skill, the skills it
    /// resets, empty for all the others; how often it comes round).
    pub reset: Vec<(String, Vec<String>, f64)>,
    /// Cooldown cuts aimed at one skill: (that skill, turns removed per turn).
    pub cd_only: Vec<(String, f64)>,
    /// Extra buff turns gained per buff turn (from "N-turn extension to buffs").
    pub extension: f64,
}

/// How often a skill comes round, in turns.
fn cadence(e: &CharEffect, tempo: &Tempo) -> f64 {
    let base = match e.source.as_str() {
        "ougi" => OUGI_EVERY,
        "support" => OUGI_EVERY, // passive triggers: assume they come round like a charge attack
        _ => {
            let own: f64 = tempo.cd_only.iter().filter(|(k, _)| aims_at(e, k)).map(|(_, r)| r).sum();
            e.cooldown.unwrap_or(7.0).max(1.0) / (1.0 + (tempo.cd_rate + own).min(1.0))
        }
    };
    let mut c = base;
    for (from, only, every) in &tempo.reset {
        let hits = if only.is_empty() { *from != e.skill } else { only.iter().any(|k| aims_at(e, k)) };
        if e.source == "skill" && hits {
            c = c.min(*every);
        }
    }
    c.max(1.0)
}

/// Whether an effect comes from the named skill ("skill:1" matches "<id>:skill:1").
fn aims_at(e: &CharEffect, key: &str) -> bool {
    e.skill.ends_with(&format!(":{key}"))
}

/// Fraction of the fight an effect is active.
pub fn uptime(e: &CharEffect) -> f64 {
    uptime_with(e, &Tempo::default(), 0.0)
}

/// Uptime with the caster's tempo and the recipient's buff extensions.
pub fn uptime_with(e: &CharEffect, tempo: &Tempo, extension: f64) -> f64 {
    let turns = e.turns.unwrap_or(1.0);
    let every = if e.once { FIGHT_TURNS } else { cadence(e, tempo) };
    // Assassin-type and "(1 time)" boosts are spent by the next attack: one use per trigger.
    if e.group == "assassin" || e.name.contains("(1 time)") {
        return (1.0 / every).min(1.0);
    }
    if turns < 0.0 || (e.source == "support" && !e.once) {
        return 1.0; // indefinite, or always on
    }
    let stretched = if e.target == "foe" { turns } else { turns * (1.0 + extension) };
    (stretched.max(1.0) / every).min(1.0)
}

/// Each member's tempo, and the buff extension each one receives, from the whole party.
pub fn tempos(members: &[&Member]) -> (Vec<Tempo>, Vec<f64>) {
    let n = members.len();
    let mut t = vec![Tempo::default(); n];
    let mut ext = vec![0.0; n];
    for (c, caster) in members.iter().enumerate() {
        for e in &caster.effects {
            let per_turn = 1.0 / if e.once { FIGHT_TURNS } else { cadence(e, &Tempo::default()) };
            let reach: Vec<usize> = (0..n).filter(|&i| reaches(e, i, c)).collect();
            match e.stat.as_str() {
                "cooldown_cut" if !e.only.is_empty() => {
                    for k in &e.only {
                        t[c].cd_only.push((k.clone(), e.value.unwrap_or(1.0) * per_turn));
                    }
                }
                "cooldown_cut" => reach.iter().for_each(|&i| t[i].cd_rate += e.value.unwrap_or(1.0) * per_turn),
                "buff_extension" => reach.iter().for_each(|&i| ext[i] += e.value.unwrap_or(1.0) * per_turn),
                "cooldown_reset" => t[c].reset.push((e.skill.clone(), e.only.clone(), 1.0 / per_turn)),
                _ => {}
            }
        }
    }
    for x in &mut t {
        x.cd_rate = x.cd_rate.min(1.0); // at most twice as many casts
    }
    for x in &mut ext {
        *x = x.min(1.0);
    }
    (t, ext)
}

fn reaches(e: &CharEffect, member: usize, caster: usize) -> bool {
    match e.target.as_str() {
        "team" => true,
        "self" => member == caster,
        target => target.strip_prefix("selected:").and_then(|n| n.parse().ok()) == Some(member),
    }
}

/// Party damage per turn with these members (MC first), on top of a grid.
pub fn evaluate_party(members: &[&Member], grid: &Breakdown, enemy_def: f64) -> PartyBreakdown {
    evaluate_with_settings(members, grid, enemy_def, true, &HashMap::new())
}

/// One recipient per source skill. Without an explicit selection the buff is unavailable.
pub fn evaluate_with_settings(members: &[&Member], grid: &Breakdown, enemy_def: f64, ca: bool, targets: &HashMap<String, usize>) -> PartyBreakdown {
    let mut resolved;
    let refs;
    let members = if !ca || members.iter().any(|m| m.effects.iter().any(|e| e.target == "ally")) {
        resolved = members.iter().map(|m| (*m).clone()).collect::<Vec<_>>();
        for m in &mut resolved {
            m.effects.retain_mut(|e| {
                if !ca && e.source == "ougi" { return false; }
                if e.target != "ally" { return true; }
                // Keep the caster's cooldown and the recipient's buff extension.
                if let Some(&to) = targets.get(&e.skill).filter(|&&i| i < members.len()) {
                    e.target = format!("selected:{to}");
                    return true;
                }
                false
            });
        }
        refs = resolved.iter().collect::<Vec<_>>();
        &refs[..]
    } else { members };
    let mut b = PartyBreakdown::default();
    let n = members.len();
    let (tempo, ext) = tempos(members);
    // Debuffs on the boss: DEF Down caps at -50% in total.
    // DEF-lowering debuffs: the same status only once (its strongest), different ones add up to the cap
    let mut def_downs: HashMap<String, f64> = HashMap::new();
    for (c, m) in members.iter().enumerate() {
        for e in &m.effects {
            if e.target == "foe" && (e.stat == "def_down" || e.stat == "def_down_stack") {
                let v = e.value.unwrap_or(10.0) * uptime_with(e, &tempo[c], 0.0);
                let best = def_downs.entry(status_key(&e.name)).or_insert(0.0);
                *best = best.max(v);
            }
            if e.group == "survival" || matches!(e.stat.as_str(), "veil" | "debuff_res_up" | "dispel_cancel") {
                let v = uptime_with(e, &tempo[c], ext[c]) * if e.target == "team" { 2.0 } else { 1.0 };
                match e.stat.as_str() {
                    "cleanse" | "debuff_cut" | "veil" | "debuff_res_up" => b.anti_debuff += v,
                    "dispel_cancel" => b.anti_dispel += v,
                    _ => b.survival += v,
                }
            }
        }
        b.unmodelled += m.unmodelled;
    }
    b.def_down = def_downs.values().sum::<f64>().min(50.0);
    let def = enemy_def * (1.0 - b.def_down / 100.0) * (1.0 - grid.def_ignore / 100.0);

    let mut per_member = vec![0.0; n];
    for (i, m) in members.iter().enumerate() {
        let (mut normal, mut unique, mut assassin, mut da, mut ta, mut echo, mut cap, mut crit) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let mut guaranteed_ta = 0.0f64;
        // amplify (% on top of capped damage), flat supplemental per hit, C.A. damage %,
        // charge gain % (more charge attacks), and double strike (share of turns attacking twice)
        let (mut amplify, mut supplemental, mut ougi_up, mut charge, mut double_strike) = (0.0, 0.0, 0.0, 0.0, 0.0f64);
        // Buff stacking, as in the game: the same status never stacks with itself (only its
        // strongest copy counts), and all normal ATK Up buffs share one slot. Different
        // statuses still add up.
        let mut best: HashMap<(String, String), (f64, &CharEffect)> = HashMap::new();
        for (c, caster) in members.iter().enumerate() {
            for e in &caster.effects {
                if !reaches(e, i, c) {
                    continue;
                }
                let up = uptime_with(e, &tempo[c], ext[i]);
                let v = if e.stat == "crit_up" { e.rate.unwrap_or(50.0) / 100.0 * e.value.unwrap_or(20.0) * up }
                    else if matches!(e.stat.as_str(), "guaranteed_ta" | "double_strike") { up }
                    else { e.value.unwrap_or(0.0) * up };
                let slot = if e.stat == "atk_up" && e.group == "normal" { "normal atk".to_string() } else { status_key(&e.name) };
                let k = (format!("{}|{}", e.stat, e.group), slot);
                if best.get(&k).map_or(true, |(bv, _)| v > *bv) { best.insert(k, (v, e)); }
            }
        }
        for (v, e) in best.into_values() {
                let up = v;
                match (e.stat.as_str(), e.group.as_str()) {
                    ("atk_up", "normal") => normal += v,
                    ("atk_up", "assassin") => assassin += v,
                    ("atk_up", _) => unique += v,
                    ("da_up", _) => da += v,
                    ("ta_up", _) => ta += v,
                    ("guaranteed_ta", _) => guaranteed_ta = guaranteed_ta.max(up),
                    ("echo", _) => echo += v,
                    ("damage_cap_up", _) => cap += v,
                    ("crit_up", _) => crit += v,
                    ("damage_amplify", _) => amplify += v,
                    ("supplemental", _) => supplemental += v,
                    ("ougi_damage_up", _) => ougi_up += v,
                    ("charge_gain", _) => charge += v,
                    ("double_strike", _) => double_strike = double_strike.max(up),
                    _ => {}
                }
        }
        if i == 0 {
            b.team_atk_normal = normal;
            b.team_atk_unique = unique;
            b.team_da = da;
            b.team_ta = ta;
            b.echo = echo;
            b.damage_cap = cap;
        }
        // Grid boosts for a specialty or race: full for matching members, none for the rest
        // (the grid's buckets hold them at the share it assumed).
        let (mut g_normal, mut g_omega, mut g_odious, mut g_ex) = (grid.normal, grid.omega, grid.odious, grid.ex);
        let (mut stamina, mut enmity) = (grid.stamina, grid.enmity);
        for sb in &grid.limited {
            let reach = if sb.reaches(&m.specialty, &m.race) { 1.0 } else { 0.0 };
            let adj = sb.value * (reach - sb.share);
            *match attack(&sb.stat, &sb.group) {
                Some(Total::NormalAtk) => &mut g_normal,
                Some(Total::OmegaAtk) => &mut g_omega,
                Some(Total::OdiousAtk) => &mut g_odious,
                Some(Total::ExAtk) => &mut g_ex,
                Some(Total::NormalStamina) => &mut stamina.normal,
                Some(Total::OmegaStamina) => &mut stamina.omega,
                Some(Total::ExStamina) => &mut stamina.ex,
                Some(Total::NormalEnmity) => &mut enmity.normal,
                Some(Total::OmegaEnmity) => &mut enmity.omega,
                Some(Total::ExEnmity) => &mut enmity.ex,
                _ => continue,
            } += adj;
        }
        // Normal ATK buffs share the grid's normal bucket; the rest multiply on their own.
        let pct = |p: f64| 1.0 + p / 100.0;
        let atk = (grid.base_atk - members[0].atk + m.atk).max(1.0)
            * pct(g_normal + normal) * pct(g_omega) * pct(g_odious) * pct(g_ex) * stamina.factor() * enmity.factor() * pct(grid.elemental)
            * pct(unique) * pct(assassin) * pct(crit + grid.crit);
        let raw = atk / def.max(1.0);
        let cap = cap + grid.damage_cap;
        let capped = normal_soft_cap(raw / pct(cap)) * pct(cap) * pct(grid.amplify + amplify) + grid.supplemental + supplemental;
        let pta = ((m.base_ta + grid.triple_attack - 3.0 + ta) / 100.0).clamp(0.0, 1.0).max(guaranteed_ta);
        let pda = ((m.base_da + grid.double_attack - 6.5 + da) / 100.0).clamp(0.0, 1.0);
        let hits = 3.0 * pta + 2.0 * (1.0 - pta) * pda + (1.0 - pta) * (1.0 - pda);
        let normal_dmg = capped * hits * pct(echo + grid.echo) * (1.0 + double_strike.min(1.0));
        // Charge attacks: the raw hit times the multiplier (and any C.A. damage boosts),
        // held to the charge attack's own cap, raised by damage cap boosts. Without a known
        // cap, the classic SSR ratio holds (450% → about 635,000).
        let ougi_cap = if m.ougi_cap > 0.0 { m.ougi_cap } else { m.ougi_multiplier * (635_000.0 / 450.0) };
        let ougi_hit = (raw * (m.ougi_multiplier / 100.0) * pct(ougi_up.min(100.0))).min(ougi_cap * pct(cap));
        let ougi = if ca { ougi_hit / OUGI_EVERY * pct(charge.min(100.0)) } else { 0.0 };
        per_member[i] = normal_dmg + ougi;
        b.from_normal += normal_dmg;
        b.from_ougi += ougi;
        b.hit_raw += raw / n as f64;
        b.hit_capped += capped / n as f64;
        b.hits += hits / n as f64;
    }
    b.per_turn = per_member.iter().sum();
    b.shares = per_member.iter().map(|d| if b.per_turn > 0.0 { d / b.per_turn } else { 0.0 }).collect();
    b
}

/// What one member brings, in plain lines (for "What X brings").
pub fn contributions(m: &Member) -> Vec<Contribution> {
    let mut out: Vec<Contribution> = m
        .effects
        .iter()
        .filter(|e| e.value.is_some() || e.stat == "guaranteed_ta" || e.stat == "delay")
        .map(|e| {
            let who = match e.target.as_str() { "team" => "Team", "foe" => "Boss", "ally" => "One ally", _ => "Own" };
            let flat = e.group == "survival" || e.stat == "supplemental";
            Contribution { label: format!("{who} {}", e.name), value: e.value.unwrap_or(0.0), unit: if flat { "" } else { "%" }, uptime: uptime(e) }
        })
        .collect();
    // Percentage effects first, strongest (value × uptime) on top; flat amounts after.
    out.sort_by(|a, b| (b.unit == "%").cmp(&(a.unit == "%")).then((b.value * b.uptime).partial_cmp(&(a.value * a.uptime)).unwrap()));
    out
}

/// Best three characters (plus the main character first) for a grid.
/// What a party is worth: its damage, raised by the survival it brings when
/// staying alive matters, with each kind of survival weighted by what the raid
/// actually threatens (debuff answers count against debuff-heavy bosses, etc.).
///
/// Answers to hard debuffs (petrify, paralyze, skill seal...) count as damage kept, in
/// every setup: a disabled character loses turns, and lost turns are lost damage even
/// in a speed run. Up to 15% against the heaviest hard-debuff bosses, nothing against
/// calm ones. (Wiki teams back this: they bring debuff answers to about 44% of slots
/// against bosses with two or more hard debuffs, 28% against bosses with none.)
pub fn party_value(b: &PartyBreakdown, survival_weight: f64, threats: &Threats) -> f64 {
    let kept = 1.0 + 0.10 * threats.debuff * (b.anti_debuff.min(2.0) / 2.0);
    let s = b.survival * (0.6 + 0.4 * threats.burst) + b.anti_dispel * threats.dispel;
    b.per_turn * kept * (1.0 + survival_weight * s.min(6.0) / 6.0)
}

/// `survival_weight` turns survival tools into damage-equivalent value.
pub fn optimize_party<'a>(mc: &'a Member, owned: &'a [Member], grid: &Breakdown, enemy_def: f64, survival_weight: f64, threats: &Threats) -> (Vec<&'a Member>, PartyBreakdown) {
    let score = |team: &[&Member]| party_value(&evaluate_party(team, grid, enemy_def), survival_weight, threats);
    let mut team: Vec<&Member> = vec![mc];
    while team.len() < 4 && team.len() <= owned.len() {
        let best = owned
            .iter()
            .filter(|m| !team.iter().any(|t| t.id == m.id))
            .max_by(|a, b| {
                let mut ta = team.clone();
                ta.push(a);
                let mut tb = team.clone();
                tb.push(b);
                score(&ta).partial_cmp(&score(&tb)).unwrap()
            });
        match best {
            Some(m) => team.push(m),
            None => break,
        }
    }
    let mut current = score(&team);
    loop {
        let mut improved = false;
        for slot in 1..team.len() {
            for cand in owned {
                if team.iter().any(|t| t.id == cand.id) {
                    continue;
                }
                let old = team[slot];
                team[slot] = cand;
                let s = score(&team);
                if s > current + 1e-6 {
                    current = s;
                    improved = true;
                } else {
                    team[slot] = old;
                }
            }
        }
        if !improved {
            break;
        }
    }
    let b = evaluate_party(&team, grid, enemy_def);
    (team, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eff(stat: &str, group: &str, value: f64, turns: f64, cd: f64, target: &str) -> CharEffect {
        CharEffect { source: "skill".into(), name: stat.into(), stat: stat.into(), group: group.into(), value: Some(value),
                     rate: None, turns: Some(turns), cooldown: Some(cd), target: target.into(), skill: String::new(), once: false, mode: None, only: vec![] }
    }

    fn member(id: &str, effects: Vec<CharEffect>) -> Member {
        Member { id: id.into(), name: id.into(), atk: 10_000.0, base_da: 7.0, base_ta: 3.0, ougi_multiplier: 450.0, ougi_cap: 0.0, specialty: vec![], race: vec![], effects, unmodelled: 0 }
    }

    fn grid() -> Breakdown {
        Breakdown { base_atk: 40_000.0, normal: 50.0, omega: 150.0, elemental: 50.0, double_attack: 10.0, triple_attack: 5.0, ..Default::default() }
    }

    #[test]
    fn a_charge_attack_with_a_condition_is_not_the_usual_one() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE characters (id, name, atk_max, base_da, base_ta, specialty, race, element, rarity);
            CREATE TABLE effects (source_kind, source_id, stat, modifier_group, value_json, condition, note);
            INSERT INTO characters VALUES ('a','A',9000,7,3,'','','fire','SSR'), ('b','B',9000,7,3,'','','fire','SSR'), ('c','C',9000,7,3,'','','fire','SSR');
            INSERT INTO effects VALUES
                ('ougi','a:ougi:1','ougi_multiplier','other','{\"value\":900}','target:self;battle:Some mode','x'),
                ('ougi','a:ougi:1','ougi_cap','other','{\"value\":1685000}','target:self;battle:Some mode','x'),
                ('ougi','b:ougi:1','ougi_multiplier','other','{\"value\":500}','target:self','x'),
                ('ougi','b:ougi:1','ougi_cap','other','{\"value\":970000}','target:self','x'),
                ('ougi','b:ougi:1','ougi_multiplier','other','{\"value\":900}','target:self;battle:Some mode','x');").unwrap();
        let members = load_members(&db, Element::Fire).unwrap();
        let of = |id: &str| members.iter().find(|m| m.id == id).map(|m| (m.ougi_multiplier, m.ougi_cap, m.unmodelled)).unwrap();
        assert_eq!(of("a"), (450.0, 0.0, 1));
        // The usual one stays, whatever the order.
        assert_eq!(of("b"), (500.0, 970_000.0, 1));
        assert_eq!(of("c"), (450.0, 0.0, 0));
    }

    #[test]
    fn targeted_grants_have_one_recipient_and_ca_off_removes_charge_effects() {
        let mut buff = eff("atk_up", "normal", 50.0, 4.0, 4.0, "ally");
        buff.skill = "3040225000:skill:2".into();
        let mut echo = eff("echo", "other", 30.0, 4.0, 4.0, "team");
        echo.source = "ougi".into();
        let mut multi = eff("ta_up", "other", 30.0, 4.0, 4.0, "ally");
        multi.skill = buff.skill.clone();
        let caster = member("caster", vec![buff.clone(), multi, echo]);
        let mc = member("mc", vec![]);
        let other = member("other", vec![]);
        let party = [&mc, &caster, &other];
        let auto = evaluate_with_settings(&party, &grid(), 10.0, false, &HashMap::new());
        assert_eq!((auto.from_ougi, auto.echo, auto.team_atk_normal), (0.0, 0.0, 0.0));
        let invalid = evaluate_with_settings(&party, &grid(), 10.0, false, &HashMap::from([(buff.skill.clone(), 3)]));
        assert_eq!(invalid.per_turn, auto.per_turn);
        let manual = evaluate_with_settings(&party, &grid(), 10.0, false, &HashMap::from([(buff.skill, 2)]));
        // The MC panel stays unchanged when the last actor receives both components.
        assert_eq!(manual.team_ta, auto.team_ta);
        assert!(manual.hits > auto.hits && manual.hit_raw > auto.hit_raw);
        assert!(manual.shares[2] > manual.shares[0]);
        assert_eq!(manual.shares[0], manual.shares[1]);
    }

    /// A Proven or sample party of four. The boost has to end up with exactly the members it names.
    #[test]
    fn a_boost_for_a_race_reaches_only_its_members() {
        use crate::{engine::{evaluate, Context, GridWeapon}, model::Element};
        let weapon = |condition: Option<&str>| {
            let b = crate::engine::Bonus { stat: "atk".into(), group: "omega".into(), value: 50.0, formula: None, condition: condition.map(String::from), cap: None };
            GridWeapon { id: "w".into(), name: "w".into(), weapon_type: "sabre".into(), atk: 1000.0, skill_level: 15, bonuses: vec![b.clone()], unread_skills: 0,
                series: None, fixed: vec![b], key_slots: vec![], chosen: vec![], base_unread: 0, families: vec![] }
        };
        let ctx = Context { element: Element::Wind, foe: None, base_atk: 9000.0, summon_atk: 0.0, hp: 1.0, auras: vec![], main_types: vec![], enemy_def: 100.0,
            survival_weight: 0.0, party_specialties: vec![], party_races: vec![], threats: Default::default() };
        let of = |race: Vec<String>| Member { race, ..member("x", vec![]) };
        let races = |list: &str| super::races_of(Some(list));
        let party = [of(super::mc_races()), of(races("Primal")), of(races("Human,Erune")), of(races("other")), of(vec![])];
        let each = |w: &GridWeapon| {
            let list: Vec<&Member> = party.iter().collect();
            let b = evaluate_party(&list, &evaluate(&[w], &ctx.with_party(&list)), ctx.enemy_def);
            b.shares.iter().map(|s| s * b.per_turn).collect::<Vec<_>>()
        };
        let none = each(&weapon(Some("unclear")));
        for (condition, reached) in [("race:primal|main_character", [true, true, false, false, false]), ("race:human|geonoid|primal|other", [true, true, true, true, false]),
            ("race:harvin|wolvir", [false; 5])] {
            for ((with, without), reached) in each(&weapon(Some(condition))).iter().zip(&none).zip(reached) {
                assert!((with / without - if reached { 1.5 } else { 1.0 }).abs() < 1e-9, "{condition}: {with} {without}");
            }
        }
    }

    /// Boosts for one weapon specialty reach only its users, whichever ATK total they are in.
    #[test]
    fn stamina_for_a_specialty_reaches_only_its_users() {
        let mut sabre = member("sabre", vec![]);
        sabre.specialty = vec!["sabre".into()];
        let mc = member("mc", vec![]);
        for group in ["normal", "omega", "odious", "ex"] {
            for stat in ["atk", "stamina", "enmity"] {
                if group == "odious" && stat != "atk" { continue; }
                // Half of the party uses sabres, so the grid's total holds half of the 20%.
                let mut g = grid();
                g.limited = vec![crate::engine::LimitedBonus { types: vec!["sabre".into()], stat: stat.into(), group: group.into(), value: 20.0, share: 0.5, ..Default::default() }];
                let (mut none, mut full) = (grid(), grid());
                for (b, v) in [(&mut g, 10.0), (&mut full, 20.0), (&mut none, 0.0)] {
                    if stat == "atk" {
                        match group { "normal" => b.normal += v, "omega" => b.omega += v, "odious" => b.odious += v, _ => b.ex += v }
                    } else {
                        let all = if stat == "stamina" { &mut b.stamina } else { &mut b.enmity };
                        match group { "normal" => all.normal += v, "omega" => all.omega += v, _ => all.ex += v }
                    }
                }
                let raw = |m: &Member, g: &Breakdown| evaluate_party(&[m, m], g, 10.0).hit_raw;
                assert!((raw(&sabre, &g) - raw(&sabre, &full)).abs() < 1e-6, "{stat} {group}");
                assert!((raw(&mc, &g) - raw(&mc, &none)).abs() < 1e-6, "{stat} {group}");
            }
        }
    }

    #[test]
    fn debuff_answers_matter_more_against_debuff_heavy_raids() {
        let cleanse = eff("cleanse", "survival", 0.0, 1.0, 5.0, "team");
        let healer = member("healer", vec![cleanse]);
        let mc = member("mc", vec![]);
        let b = evaluate_party(&[&mc, &healer], &grid(), 10.0);
        assert_eq!(b.per_turn, evaluate_party(&[&mc, &mc], &grid(), 10.0).per_turn);
        assert!(b.anti_debuff > 0.0 && b.survival == 0.0);
        let calm = party_value(&b, 0.35, &Threats { debuff: 0.0, dispel: 0.0, burst: 0.0 });
        let nasty = party_value(&b, 0.35, &Threats { debuff: 1.5, dispel: 0.0, burst: 0.0 });
        assert!(nasty > calm);
        // ...and in speed setups too, where survival itself counts for nothing
        assert!(party_value(&b, 0.0, &Threats { debuff: 1.5, dispel: 0.0, burst: 0.0 }) > party_value(&b, 0.0, &Threats { debuff: 0.0, dispel: 0.0, burst: 0.0 }));
    }

    #[test]
    fn modes_become_separate_options() {
        let mut a = eff("atk_up", "normal", 20.0, 3.0, 6.0, "team");
        a.mode = Some("Blade".into());
        let mut d = eff("def_up", "survival", 20.0, 3.0, 6.0, "team");
        d.mode = Some("Shield".into());
        let shared = eff("da_up", "other", 10.0, 3.0, 6.0, "team");
        let out = with_modes(vec![member("elea", vec![shared, a, d])]);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|m| m.id == "elea" && m.effects.len() == 2));
    }

    #[test]
    fn cooldown_cuts_and_extensions_raise_uptime() {
        let atk = eff("atk_up", "normal", 20.0, 3.0, 6.0, "team");
        let mut cutter = eff("cooldown_cut", "other", 2.0, 1.0, 4.0, "team");
        cutter.skill = "b:skill:1".into();
        let a = member("a", vec![atk.clone()]);
        let b = member("b", vec![cutter]);
        let (t, _) = tempos(&[&a, &b]);
        assert!(uptime_with(&atk, &t[0], 0.0) > uptime(&atk));
        assert!(uptime_with(&atk, &Tempo::default(), 0.5) > uptime(&atk));
        let mut once = atk.clone();
        once.once = true;
        assert!(uptime(&once) < uptime(&atk));
    }

    #[test]
    fn uptime_is_duration_over_cooldown() {
        assert_eq!(uptime(&eff("atk_up", "normal", 20.0, 3.0, 6.0, "team")), 0.5);
        assert_eq!(uptime(&eff("atk_up", "normal", 20.0, -1.0, 6.0, "team")), 1.0);
    }

    #[test]
    fn team_buffs_beat_self_buffs() {
        let mc = member("mc", vec![]);
        let team_buffer = member("t", vec![eff("atk_up", "unique", 20.0, 3.0, 3.0, "team")]);
        let self_buffer = member("s", vec![eff("atk_up", "unique", 20.0, 3.0, 3.0, "self")]);
        let a = evaluate_party(&[&mc, &team_buffer], &grid(), 10.0).per_turn;
        let b = evaluate_party(&[&mc, &self_buffer], &grid(), 10.0).per_turn;
        assert!(a > b);
    }

    #[test]
    fn def_down_helps_and_caps_at_fifty() {
        let mc = member("mc", vec![]);
        let d1 = member("d1", vec![eff("def_down", "other", 40.0, 9.0, 1.0, "foe")]);
        // a different DEF-lowering status stacks with the first, up to the 50% cap...
        let mut other = eff("def_down", "other", 40.0, 9.0, 1.0, "foe");
        other.name = "Fire DEF Lowered".into();
        let d2 = member("d2", vec![other]);
        let plain = evaluate_party(&[&mc], &grid(), 10.0).per_turn;
        let both = evaluate_party(&[&mc, &d1, &d2], &grid(), 10.0);
        assert_eq!(both.def_down, 50.0);
        assert!(evaluate_party(&[&mc, &d1], &grid(), 10.0).per_turn > plain);
        // ...but the same status twice counts once
        let d3 = member("d3", vec![eff("def_down", "other", 40.0, 9.0, 1.0, "foe")]);
        assert_eq!(evaluate_party(&[&mc, &d1, &d3], &grid(), 10.0).def_down, 40.0);
    }

    #[test]
    fn a_reset_aimed_at_one_skill_only_speeds_up_that_skill() {
        let mut one = eff("atk_up", "normal", 20.0, 3.0, 9.0, "team");
        one.skill = "x:skill:1".into();
        let mut two = eff("da_up", "other", 20.0, 3.0, 9.0, "team");
        two.skill = "x:skill:2".into();
        let mut reset = eff("cooldown_reset", "other", 0.0, 1.0, 3.0, "self");
        reset.value = None;
        reset.skill = "x:skill:3".into();
        reset.only = vec!["skill:1".into()];
        let m = member("x", vec![one, two, reset]);
        let (t, _) = tempos(&[&m]);
        let (u1, u2) = (uptime_with(&m.effects[0], &t[0], 0.0), uptime_with(&m.effects[1], &t[0], 0.0));
        assert!((u1 - 1.0).abs() < 1e-9, "skill 1 comes back every 3 turns with 3 turns of buff: {u1}");
        assert!((u2 - 3.0 / 9.0).abs() < 1e-9, "skill 2 keeps its own 9-turn cooldown: {u2}");
    }

    #[test]
    fn same_buff_from_two_casters_does_not_stack() {
        let mc = member("mc", vec![]);
        let a = member("a", vec![eff("da_up", "other", 20.0, 9.0, 1.0, "team")]);
        let b = member("b", vec![eff("da_up", "other", 20.0, 9.0, 1.0, "team")]);
        assert_eq!(evaluate_party(&[&mc, &a, &b], &grid(), 10.0).team_da, evaluate_party(&[&mc, &a], &grid(), 10.0).team_da);
        // normal ATK Up shares one slot even under different names
        let mut x = eff("atk_up", "normal", 25.0, 9.0, 1.0, "team");
        x.name = "Rage".into();
        let c = member("c", vec![eff("atk_up", "normal", 20.0, 9.0, 1.0, "team")]);
        let d = member("d", vec![x]);
        assert_eq!(evaluate_party(&[&mc, &c, &d], &grid(), 10.0).team_atk_normal, 25.0);
    }

    #[test]
    fn optimizer_prefers_the_buffer() {
        let mc = member("mc", vec![]);
        let owned = vec![
            member("plain1", vec![]), member("plain2", vec![]), member("plain3", vec![]),
            member("buffer", vec![eff("atk_up", "unique", 30.0, 3.0, 3.0, "team"), eff("def_down", "other", 25.0, 9.0, 1.0, "foe")]),
        ];
        let (team, _) = optimize_party(&mc, &owned, &grid(), 10.0, 0.0, &Threats::default());
        assert!(team.iter().any(|m| m.id == "buffer"));
        assert_eq!(team.len(), 4);
    }
}

/// A class the MC can be: its own skills and passives, plus the EX skills it
/// can lend to other classes as sub-skills.
#[derive(Debug, Clone, Serialize)]
pub struct ClassDef {
    pub id: String,
    pub name: String,
    pub weapons: Vec<String>,
    /// Own skills and support passives (always on the MC).
    pub own: Vec<CharEffect>,
    /// Skills usable as sub-skills: (skill name, effects).
    pub subs: Vec<(String, Vec<CharEffect>)>,
}

pub fn load_classes(game: &Connection) -> Result<Vec<ClassDef>> {
    let mut classes: Vec<ClassDef> = game
        .prepare("SELECT id, name, COALESCE(weapons, '') FROM classes")?
        .query_map([], |r| {
            Ok(ClassDef {
                id: r.get(0)?, name: r.get(1)?,
                weapons: r.get::<_, String>(2)?.to_lowercase().split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
                own: vec![], subs: vec![],
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    let index: HashMap<String, usize> = classes.iter().enumerate().map(|(i, c)| (c.id.clone(), i)).collect();
    let mut s = game.prepare("SELECT source_id, stat, modifier_group, value_json, condition, note FROM effects WHERE source_kind = 'class_skill'")?;
    let rows = s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, Option<String>>(5)?)))?;
    for row in rows {
        let (src, stat, group, json, cond, note) = row?;
        let Some(&i) = index.get(src.split(':').next().unwrap_or("")) else { continue };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
        let (kind, skill, is_sub) = (v["kind"].as_str().unwrap_or(""), v["name"].as_str().unwrap_or("").to_string(), v["sub"].as_bool().unwrap_or(false));
        let effect = (stat != "none" && stat != "status" && stat != "noted").then(|| CharEffect {
            source: if kind == "support" { "support".into() } else { "skill".into() },
            name: note.unwrap_or_default(), stat, group,
            value: v["value"].as_f64(), rate: v["rate"].as_f64(), turns: v["turns"].as_f64(), cooldown: v["cooldown"].as_f64(),
            target: cond.unwrap_or_default().trim_start_matches("target:").to_string(),
            skill: src.clone(), once: v["once"].as_bool().unwrap_or(false), mode: None, only: vec![],
        });
        let c = &mut classes[i];
        // EX skills (and own skills marked as sub-able) can be taken by any class.
        if kind == "ex" || is_sub {
            let entry = match c.subs.iter().position(|(n, _)| *n == skill) {
                Some(p) => p,
                None => { c.subs.push((skill.clone(), vec![])); c.subs.len() - 1 }
            };
            if let Some(e) = &effect { c.subs[entry].1.push(e.clone()); }
        }
        // Own skills and support passives are always on this class's MC.
        if kind != "ex" {
            if let Some(e) = effect { c.own.push(e); }
        }
    }
    Ok(classes)
}

/// The MC as a party member: a class plus up to three sub-skills.
pub fn mc_member(class: &ClassDef, subs: &[(String, Vec<CharEffect>)]) -> Member {
    let mut effects = class.own.clone();
    for (_, e) in subs {
        effects.extend(e.iter().cloned());
    }
    Member {
        id: format!("mc:{}", class.id),
        name: format!("MC ({}{})", class.name, if subs.is_empty() { String::new() } else { format!(": {}", subs.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ")) }),
        atk: 8_000.0, base_da: 7.0, base_ta: 3.0, ougi_multiplier: 450.0, ougi_cap: 0.0,
        specialty: class.weapons.clone(), race: mc_races(), effects, unmodelled: 0,
    }
}

