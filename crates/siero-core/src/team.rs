//! Building a whole team: MC class and sub-skills, grid and party together.
//!
//! The pieces depend on each other (party buffs change which weapons are worth
//! most; the MC's sub-skills depend on what the party already brings), so
//! they're refined in turns on one team score until nothing changes.

use crate::engine::{evaluate, optimize_with_keys, Breakdown, Context, GridWeapon};
use crate::party::{evaluate_party, mc_member, optimize_party, party_value, CharEffect, ClassDef, Member, PartyBreakdown};

pub struct Team {
    pub grid: Vec<GridWeapon>,
    pub grid_breakdown: Breakdown,
    /// MC first, then the characters.
    pub party: Vec<Member>,
    pub party_breakdown: PartyBreakdown,
    pub class_name: Option<String>,
    pub sub_skills: Vec<String>,
    /// Damage per turn of the whole party, weighted by survival when it matters.
    pub score: f64,
}

/// Team score: party damage, times the grid's survival weighting. The party's
/// weapon specialties decide who specialty-locked boosts reach.
pub fn team_score(grid: &[&GridWeapon], party: &[&Member], ctx: &Context) -> (f64, Breakdown) {
    let mut c = ctx.clone();
    c.party_specialties = party.iter().map(|m| m.specialty.clone()).collect();
    let gb = evaluate(grid, &c);
    let sv = if gb.per_turn > 0.0 { gb.score / gb.per_turn } else { 1.0 };
    (party_value(&evaluate_party(party, &gb, ctx.enemy_def), ctx.survival_weight, &ctx.threats) * sv, gb)
}

fn score_of(grid: &[GridWeapon], party: &[Member], ctx: &Context) -> f64 {
    let g: Vec<&GridWeapon> = grid.iter().collect();
    let p: Vec<&Member> = party.iter().collect();
    team_score(&g, &p, ctx).0
}

/// Best class and three sub-skills for this grid and these characters.
pub fn choose_mc(classes: &[ClassDef], grid: &[GridWeapon], others: &[Member], ctx: &Context) -> (Member, String, Vec<String>) {
    // The sub-skill pool: every EX skill any class can lend, by name.
    let mut pool: Vec<(String, Vec<CharEffect>)> = Vec::new();
    for c in classes {
        for (n, e) in &c.subs {
            if !e.is_empty() && !pool.iter().any(|(p, _)| p == n) {
                pool.push((n.clone(), e.clone()));
            }
        }
    }
    let mut best: Option<(f64, Member, String, Vec<String>)> = None;
    for class in classes {
        let mut subs: Vec<(String, Vec<CharEffect>)> = Vec::new();
        let mut current = {
            let mut party = vec![mc_member(class, &subs)];
            party.extend(others.iter().cloned());
            score_of(grid, &party, ctx)
        };
        for _ in 0..3 {
            let mut pick: Option<(f64, usize)> = None;
            for (i, (name, _)) in pool.iter().enumerate() {
                if subs.iter().any(|(n, _)| n == name) || class.own.iter().any(|e| e.name.starts_with(&format!("{name}:"))) {
                    continue;
                }
                let mut trial = subs.clone();
                trial.push(pool[i].clone());
                let mut party = vec![mc_member(class, &trial)];
                party.extend(others.iter().cloned());
                let s = score_of(grid, &party, ctx);
                if s > current + 1e-6 && pick.map_or(true, |(b, _)| s > b) {
                    pick = Some((s, i));
                }
            }
            match pick {
                Some((s, i)) => { current = s; subs.push(pool[i].clone()); }
                None => break,
            }
        }
        if best.as_ref().map_or(true, |(b, ..)| current > *b) {
            let names = subs.iter().map(|(n, _)| n.clone()).collect();
            best = Some((current, mc_member(class, &subs), class.name.clone(), names));
        }
    }
    let (_, m, c, s) = best.expect("at least one class");
    (m, c, s)
}

pub fn build_team(weapons: &[GridWeapon], generic_mc: &Member, members: &[Member], classes: &[ClassDef], ctx: &Context) -> Team {
    let (mut grid, gb) = optimize_with_keys(weapons, ctx);
    let (p, _) = optimize_party(generic_mc, members, &gb, ctx.enemy_def, ctx.survival_weight, &ctx.threats);
    let mut party: Vec<Member> = p.into_iter().cloned().collect();
    let (mut class_name, mut sub_skills) = (None, Vec::new());
    let mut current = score_of(&grid, &party, ctx);
    for _ in 0..4 {
        let mut improved = false;
        // The MC: best class and sub-skills for what the rest already brings.
        if !classes.is_empty() {
            let (mc, cname, subs) = choose_mc(classes, &grid, &party[1..], ctx);
            let mut trial = party.clone();
            trial[0] = mc;
            let s = score_of(&grid, &trial, ctx);
            if s > current + 1e-6 || class_name.is_none() {
                current = s;
                party = trial;
                class_name = Some(cname);
                sub_skills = subs;
                improved = true;
            }
        }
        // The grid for this party: any slot, any weapon from the pool, any key.
        for slot in 0..grid.len() {
            for cand in weapons {
                let owned = weapons.iter().filter(|w| w.id == cand.id).count();
                let used = grid.iter().enumerate().filter(|(i, w)| *i != slot && w.id == cand.id).count();
                if used >= owned {
                    continue;
                }
                let mut variants = vec![cand.clone()];
                for ks in 0..cand.key_slots.len() {
                    for opt in 0..cand.key_slots[ks].1.len() {
                        let mut c = cand.chosen.clone();
                        c[ks] = opt;
                        variants.push(cand.with_choice(c));
                    }
                }
                for v in variants {
                    let old = std::mem::replace(&mut grid[slot], v);
                    let s = score_of(&grid, &party, ctx);
                    if s > current + 1e-6 { current = s; improved = true; } else { grid[slot] = old; }
                }
            }
        }
        // The characters for this grid and MC.
        for slot in 1..party.len() {
            for cand in members {
                if party.iter().any(|m| m.id == cand.id) {
                    continue;
                }
                let old = std::mem::replace(&mut party[slot], cand.clone());
                let s = score_of(&grid, &party, ctx);
                if s > current + 1e-6 { current = s; improved = true; } else { party[slot] = old; }
            }
        }
        if !improved {
            break;
        }
    }
    let g: Vec<&GridWeapon> = grid.iter().collect();
    let p: Vec<&Member> = party.iter().collect();
    let (score, grid_breakdown) = team_score(&g, &p, ctx);
    let party_breakdown = evaluate_party(&p, &grid_breakdown, ctx.enemy_def);
    Team { grid, grid_breakdown, party, party_breakdown, class_name, sub_skills, score }
}
