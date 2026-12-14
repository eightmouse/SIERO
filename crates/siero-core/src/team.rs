//! Building a whole team: grid and party together.
//!
//! The grid and the party depend on each other (party buffs change which weapons
//! are worth most), so they're refined in turns: grid, then party for that grid,
//! then the grid again for that party, until neither changes.

use crate::engine::{evaluate, optimize_with_keys, Breakdown, Context, GridWeapon};
use crate::party::{evaluate_party, optimize_party, Member, PartyBreakdown};

pub struct Team<'a> {
    pub grid: Vec<GridWeapon>,
    pub grid_breakdown: Breakdown,
    pub party: Vec<&'a Member>,
    pub party_breakdown: PartyBreakdown,
    /// Damage per turn of the whole party, weighted by survival when it matters.
    pub score: f64,
}

/// Team score: party damage, times the grid's survival weighting.
pub fn team_score(grid: &[&GridWeapon], party: &[&Member], ctx: &Context) -> (f64, Breakdown) {
    let gb = evaluate(grid, ctx);
    let sv = if gb.per_turn > 0.0 { gb.score / gb.per_turn } else { 1.0 };
    (evaluate_party(party, &gb, ctx.enemy_def).per_turn * sv, gb)
}

pub fn build_team<'a>(weapons: &[GridWeapon], mc: &'a Member, members: &'a [Member], ctx_in: &Context) -> Team<'a> {
    let ctx_owned = ctx_in.clone();
    let (mut grid, gb) = optimize_with_keys(weapons, &ctx_owned);
    let ctx = &ctx_owned;
    let (mut party, _) = optimize_party(mc, members, &gb, ctx.enemy_def, ctx.survival_weight);
    let score_of = |g: &[GridWeapon], p: &[&Member]| {
        let mut c = ctx.clone();
        c.party_specialties = p.iter().map(|m| m.specialty.clone()).collect();
        team_score(&g.iter().collect::<Vec<_>>(), p, &c).0
    };
    let mut current = score_of(&grid, &party);
    for _ in 0..4 {
        let mut improved = false;
        // Re-tune the grid for this party: any slot, any weapon from the pool, any key.
        for slot in 0..grid.len() {
            for cand in weapons {
                let copies_owned = weapons.iter().filter(|w| w.id == cand.id).count();
                let copies_used = grid.iter().enumerate().filter(|(i, w)| *i != slot && w.id == cand.id).count();
                if copies_used >= copies_owned {
                    continue;
                }
                let variants: Vec<GridWeapon> = if cand.key_slots.is_empty() {
                    vec![cand.clone()]
                } else {
                    let mut v = vec![cand.clone()];
                    for ks in 0..cand.key_slots.len() {
                        for opt in 0..cand.key_slots[ks].1.len() {
                            let mut c = cand.chosen.clone();
                            c[ks] = opt;
                            v.push(cand.with_choice(c));
                        }
                    }
                    v
                };
                for v in variants {
                    let old = std::mem::replace(&mut grid[slot], v);
                    let s = score_of(&grid, &party);
                    if s > current + 1e-6 {
                        current = s;
                        improved = true;
                    } else {
                        grid[slot] = old;
                    }
                }
            }
        }
        // Then the party for this grid, judged by the same whole-team score.
        for slot in 1..party.len() {
            for cand in members {
                if party.iter().any(|m| m.id == cand.id) {
                    continue;
                }
                let old = std::mem::replace(&mut party[slot], cand);
                let s = score_of(&grid, &party);
                if s > current + 1e-6 {
                    current = s;
                    improved = true;
                } else {
                    party[slot] = old;
                }
            }
        }
        if !improved {
            break;
        }
    }
    let grid_refs: Vec<&GridWeapon> = grid.iter().collect();
    let mut final_ctx = ctx.clone();
    final_ctx.party_specialties = party.iter().map(|m| m.specialty.clone()).collect();
    let (score, grid_breakdown) = team_score(&grid_refs, &party, &final_ctx);
    let party_breakdown = evaluate_party(&party, &grid_breakdown, ctx.enemy_def);
    Team { grid, grid_breakdown, party, party_breakdown, score }
}
