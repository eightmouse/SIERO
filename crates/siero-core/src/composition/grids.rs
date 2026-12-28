//! Compares many grids for one encounter. Each weapon's texts are read once, and the numbers
//! come from the same `engine::add_up` as every other evaluation.

use super::*;
use crate::engine::{Fight, LimitedAt, Open, Ready, ReadyAura, Work};

/// A weapon with everything a comparison of grids asks of it.
pub(super) struct Known<'a> {
    pub piece: Piece<'a>,
    pub ready: Ready<'a>,
    /// The main aura can switch a team-wide damage amplifier on.
    pub threshold_amplification: bool,
    /// Its equip limits, one bit each.
    limits: u32,
    /// The families of this element that it has, one bit each. The last is the Omega family.
    families: u8,
    /// Whether it supports charge attacks as the main weapon and in another slot.
    charge: [bool; 2],
    stops_bar: bool,
    dominion: Option<(&'a str, f64, f64)>,
}

/// Everything of a setup but its weapons.
pub(super) struct Setting {
    auras: Vec<ReadyAura>,
    /// Boosts to weapon skills from sub summons. They come after those that depend on the weapons.
    subs: Vec<ReadyAura>,
    fight: Fight,
    /// HP from auras.
    hp: f64,
    advantage: f64,
    starting_bar: u16,
}

/// What passives of some characters add, by the families in the grid. Filled when asked for.
pub(super) struct Passives<'a> { ids: Vec<&'a str>, any: bool, known: [Option<[u16; 2]>; 16] }

/// A grid as the ranking sees it.
pub(super) struct Offer<'a> {
    pub figures: Figures,
    pub grid: engine::Breakdown,
    advantage: f64,
    dominion: Option<(&'a str, f64, f64)>,
}

pub(super) struct Grids<'a, 'r> {
    catalog: &'a Catalog,
    raid: &'r Encounter,
    /// The fight without auras.
    ctx: Context,
    families: Vec<&'static str>,
    /// The boost this encounter gives to grids with its family, if it is this element's.
    boost: Option<ReadyAura>,
    pub work: Work,
}

impl<'a, 'r> Grids<'a, 'r> {
    pub(super) fn new(catalog: &'a Catalog, raid: &'r Encounter) -> Self {
        let ctx = catalog.fight(raid);
        let omega = engine::omega_family(catalog.element);
        let families = engine::normal_families(catalog.element).iter().copied().chain(omega).collect();
        let boost = raid.family.as_deref().filter(|f| Some(*f) == omega)
            .map(|_| ReadyAura::read(&bonus("aura_boost", "omega", raid.boost.unwrap_or(0) as f64), &ctx));
        Self { catalog, raid, families, boost, ctx, work: Work::default() }
    }

    pub(super) fn know(&self, piece: Piece<'a>) -> Known<'a> {
        let (copy, w) = piece;
        Known {
            piece, ready: Ready::lean(w, &self.ctx),
            threshold_amplification: w.bonuses.iter().any(|b| b.stat == "damage_amp" && needs_skill_boost(b)),
            limits: equip_limits(w).iter().fold(0, |bits, l| bits | 1 << *l as u32),
            families: self.families.iter().enumerate().filter(|(_, f)| w.families.iter().any(|own| own == *f)).fold(0, |bits, (n, _)| bits | 1 << n),
            charge: [true, false].map(|main| self.catalog.supports_ca(w, main)), stops_bar: stops_bar(w),
            dominion: self.catalog.configured.get(&copy.uid).and_then(|c| c.dominion()),
        }
    }

    /// `main` and `support` are the auras of the first two summons.
    pub(super) fn setting(&self, main: &Summon, atk: f64, sub_cap: f64, sub_hp: f64, advantage: f64, sub_boosts: [f64; 2], starting_bar: u16, support: &Summon) -> Setting {
        let auras: Vec<_> = main.main.iter().chain(&support.main).collect();
        let hp = self.catalog.extra_hp(auras.iter().copied(), sub_hp);
        let read = |a: &Bonus| ReadyAura::read(a, &self.ctx);
        Setting {
            auras: auras.into_iter().map(read).chain([read(&bonus("damage_cap", "other", sub_cap))]).collect(),
            subs: sub_boosts_of(sub_boosts).map(|a| read(&a)).collect(),
            fight: Fight::of(&self.ctx).with_atk(atk), hp, advantage, starting_bar,
        }
    }

    pub(super) fn passives(&self, ids: impl Iterator<Item = &'a str>) -> Passives<'a> {
        let ids: Vec<_> = ids.filter(|id| self.catalog.facts.actors.get(*id).is_some_and(|a| a.skills.iter().any(|s| s.family_passive > 0))).collect();
        Passives { any: !ids.is_empty(), ids, known: [None; 16] }
    }

    /// What passives of these characters add to this grid.
    pub(super) fn added(&self, p: &mut Passives<'a>, grid: &[&Known]) -> [u16; 2] {
        self.passive(p, grid.iter().fold(0, |bits, k| bits | k.families))
    }

    fn passive(&self, p: &mut Passives<'a>, families: u8) -> [u16; 2] {
        if !p.any { return [0; 2]; }
        *p.known[families as usize].get_or_insert_with(|| {
            let has = |f: &str| self.families.iter().position(|own| *own == f).is_some_and(|n| families & 1 << n != 0);
            self.catalog.counted_among(p.ids.iter().copied(), has).map(|list| list.iter().map(|(_, value)| value).sum())
        })
    }

    /// What the grid adds up to when passives add this much.
    pub(super) fn read(&mut self, grid: &[&Known<'a>], setting: &mut Setting, added: [u16; 2]) -> engine::Breakdown {
        let families = grid.iter().fold(0, |bits, k| bits | k.families);
        let known = setting.auras.len();
        self.finish_auras(&mut setting.auras, &setting.subs, families, added);
        let mut ready = [&grid[0].ready; 10];
        for (place, k) in ready.iter_mut().zip(grid) { *place = &k.ready; }
        let mut g = engine::add_up(&ready[..grid.len()], &setting.auras, &setting.fight, &mut (), &mut self.work);
        setting.auras.truncate(known);
        g.hp += setting.hp;
        g
    }

    /// Adds what depends on the weapons, and then the sub summons.
    fn finish_auras(&self, auras: &mut Vec<ReadyAura>, subs: &[ReadyAura], families: u8, added: [u16; 2]) {
        let omega = 1u8 << (self.families.len().max(1) - 1);
        auras.extend(self.boost.filter(|_| families & omega != 0));
        if added != [0; 2] { auras.extend(sub_boosts_of(added.map(f64::from)).map(|a| ReadyAura::read(&a, &self.ctx))); }
        auras.extend(subs);
    }

    /// The boosts for some members that the last grid had.
    pub(super) fn limited(&self, grid: &[&Known]) -> Vec<engine::LimitedBonus> {
        self.work.limited.iter().map(|l| engine::LimitedBonus::at(grid[l.weapon].piece.1, l)).collect()
    }

    pub(super) fn charge(grid: &[&Known]) -> bool { grid.iter().enumerate().any(|(n, k)| k.charge[usize::from(n != 0)]) }

    /// What `Catalog::with_weapons` finds for this grid, or `None` for the same reasons.
    pub(super) fn offer(&mut self, grid: &[&Known<'a>], setting: &mut Setting, passives: &mut Passives<'a>) -> Option<Offer<'a>> {
        let mut limits = 0;
        for k in grid {
            if limits & k.limits != 0 { return None; }
            limits |= k.limits;
        }
        let added = self.added(passives, grid);
        let g = self.read(grid, setting, added);
        if !g.raw_per_hit.is_finite() || !has_attack(&g) { return None; }
        let figures = Figures::of(&g, Self::charge(grid), grid.iter().any(|k| k.stops_bar), setting.starting_bar, self.catalog.personal);
        Some(Offer { figures, grid: g, advantage: setting.advantage, dominion: grid.iter().find_map(|k| k.dominion) })
    }

    /// The rank of the grid that `offer` just read, for one team.
    pub(super) fn rank(&self, grid: &[&Known<'a>], offer: &Offer, routes: &mut Routes, team: &[Who; 4]) -> Option<(Strategy, [i64; 11])> {
        rank(self.raid, grid, offer, &self.work.limited, routes, team)
    }

    /// This grid without the weapon in one place, to try others there with `may_beat`.
    pub(super) fn open(&self, grid: &[&Known<'a>], slot: usize) -> Place {
        let mut place = Place { slot, limits: 0, families: 0, charge: false, stops_bar: false, known: Default::default() };
        for (n, k) in grid.iter().enumerate().filter(|(n, _)| *n != slot) {
            place.limits |= k.limits;
            place.families |= k.families;
            place.charge |= k.charge[usize::from(n != 0)];
            place.stops_bar |= k.stops_bar;
        }
        place
    }

    /// Whether the grid with this weapon in the open place could rank above `top`. `false` is certain. After `true`,
    /// `offer` and `rank` give the exact answer.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn may_beat(&self, grid: &[&Known<'a>], place: &mut Place, setting: &Setting, passives: &mut Passives<'a>, routes: &mut Routes, team: &[Who; 4], top: &[i64; 11]) -> bool {
        let new = grid[place.slot];
        if new.limits & place.limits != 0 { return false; }
        let families = place.families | new.families;
        let mut ready = [&grid[0].ready; 10];
        for (at, k) in ready.iter_mut().zip(grid) { *at = &k.ready; }
        let ready = &mut ready[..grid.len()];
        let (auras, open) = place.known[families as usize].get_or_insert_with(|| {
            let mut auras = setting.auras.clone();
            let added = self.passive(passives, families);
            self.finish_auras(&mut auras, &setting.subs, families, added);
            let nothing = Ready::nothing();
            let mut others: Vec<&Ready> = ready.to_vec();
            others[place.slot] = &nothing;
            let open = Open::new(&others, place.slot, &auras, &setting.fight);
            (auras, open)
        });
        let Some((mut g, limited)) = open.with(ready, auras, &setting.fight) else { return true };
        g.hp += setting.hp;
        // Rounding can only matter right at a limit. Then it is worked out in full.
        let near = |rate: f64, base: f64| rate != base && (rate - base).abs() < 1e-6;
        if near(g.double_attack, BASE_DOUBLE_ATTACK) || near(g.triple_attack, 3.) || !g.raw_per_hit.is_finite() || !has_attack(&g) { return true; }
        let figures = Figures::of(&g, place.charge || new.charge[usize::from(place.slot != 0)], place.stops_bar || new.stops_bar, setting.starting_bar, self.catalog.personal);
        let offer = Offer { figures, grid: g, advantage: setting.advantage, dominion: grid.iter().find_map(|k| k.dominion) };
        let Some((_, found)) = rank(self.raid, grid, &offer, limited, routes, team) else { return false };
        match found[..9].cmp(&top[..9]) {
            std::cmp::Ordering::Equal => found[9] + 2 + top[9].abs() / 1_000_000_000 >= top[9],
            order => order.is_gt(),
        }
    }
}

/// A grid with one open place.
pub(super) struct Place {
    slot: usize,
    /// What the other weapons have, as in `Known`.
    limits: u32,
    families: u8,
    charge: bool,
    stops_bar: bool,
    /// By the families of the whole grid, which decide what encounter and passives add.
    known: [Option<(Vec<ReadyAura>, Open)>; 16],
}

fn rank(raid: &Encounter, grid: &[&Known], offer: &Offer, limited: &[LimitedAt], routes: &mut Routes, team: &[Who; 4]) -> Option<(Strategy, [i64; 11])> {
    let (strategy, mut rank) = routes.rank(raid, &offer.figures)?;
    if offer.dominion.is_some() || offer.advantage > 0. || !limited.is_empty() {
        let shares = team.each_ref().map(|who| {
            let uses = offer.dominion.is_some_and(|(users, ..)| who.uses(users));
            let gain = if limited.is_empty() { 1. } else {
                let own = limited.iter().filter(|l| grid[l.weapon].ready.reaches(l.effect, who.types, who.races))
                    .map(|l| (grid[l.weapon].ready.limited_total(l.effect), l.value));
                offer.grid.gain_of(own, offer.dominion.filter(|_| uses).map_or(0., |d| d.1))
            };
            Share { gain, uses }
        });
        (rank[9], rank[10]) = Adjustment::new(offer.advantage, offer.dominion, offer.grid.ex, !limited.is_empty(), &shares).apply(rank[9], rank[10]);
    }
    Some((strategy, rank))
}

/// The attack routes of one front line. They depend on only three things about the equipment, so each
/// combination is worked out once.
pub(super) struct Routes<'t> {
    pub summary: &'t Summary,
    pub paired: [bool; 2],
    pub interactions: bool,
    pub ca: bool,
    pub plan: Plan,
    known: [Option<Option<(Strategy, [i64; 11])>>; 8],
}

impl<'t> Routes<'t> {
    pub(super) fn new(summary: &'t Summary, paired: [bool; 2], interactions: bool, ca: bool, plan: Plan) -> Self {
        Self { summary, paired, interactions, ca, plan, known: [None; 8] }
    }

    /// The rank before what `Adjustment` changes.
    pub(super) fn rank(&mut self, raid: &Encounter, f: &Figures) -> Option<(Strategy, [i64; 11])> {
        let at = usize::from(f.ca_weapon) | usize::from(f.no_bar) << 1 | usize::from(f.double()) << 2;
        let (strategy, mut rank) = (*self.known[at].get_or_insert_with(|| {
            let (strategy, mut rank) = self.summary.route(raid, f, self.ca, self.plan)?;
            if self.interactions {
                let pair = match strategy {
                    Strategy::Charge => self.paired[0],
                    Strategy::Normal => self.paired[1],
                    Strategy::Mixed => false,
                };
                rank[3] = rank[3] * 2 + i64::from(pair);
            }
            Some((strategy, rank))
        }))?;
        f.fill(strategy, &mut rank);
        Some((strategy, rank))
    }
}
