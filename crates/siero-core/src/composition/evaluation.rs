//! What the evaluation of a chosen team counted, what it didn't, and what it can't say.
//!
//! The weapon and aura part is followed from inside `engine::trace`, and the rest goes through
//! the same `Tools`, `Summary` and rank functions as the search. Nothing here has its own
//! version of a rule. Missing knowledge is always `null`, never zero. See docs/p5-contract.md.
use super::assumptions::{AbilityGap, Limit};
use super::aura::{Aura, AuraText, TranceGate, Wings};
use super::personal::Standing;
use super::*;
use crate::engine::{Applied, Gate, Off, Total};
use std::collections::HashMap;

mod contract;
#[cfg(test)]
mod tests;
pub use contract::contract;

/// Raise this when a field or code changes meaning, is renamed or is removed.
pub const VERSION: u32 = 4;

/// Enums with a list of all their codes, so the contract file can't miss one.
macro_rules! codes {
    ($($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $code:ident),+ $(,)? })+) => {
        $($(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$about])* $code),+ })+
        /// Every code by enum name.
        fn vocabulary() -> BTreeMap<&'static str, Vec<serde_json::Value>> {
            BTreeMap::from([$((stringify!($name), vec![$(serde_json::json!($name::$code)),+])),+])
        }
    };
}

codes! {
    Status {
        /// Evaluated, and it counts in this setup.
        Active,
        /// Evaluated, and the setup itself rules it out, whatever happens in battle.
        Inactive,
        /// It depends on something that changes in battle, such as HP or using a skill. The
        /// numbers stand for the result's `reference`.
        Conditional,
        /// Known, and no rule evaluates it.
        Unsupported,
        /// Something is there or could be, and what it does here wasn't established.
        Unevaluated,
    }
    /// What the status rests on.
    Reason {
        OtherElement,
        NoElementalAdvantage,
        /// The boost to weapon skills is below what the skill asks for.
        SkillBoostTooLow,
        /// By a documented rule only the strongest of its kind applies.
        StrongerSameKind,
        NothingToCount,
        /// Evaluated at full HP, where it gives nothing.
        FullHp,
        NoCriticalRate,
        ChargeAttacksOff,
        NoRecipient,
        /// The copy's level doesn't unlock it.
        NotUnlocked,
        NoRule,
        /// Used, but only for being there.
        AmountNotEvaluated,
        /// Counted from the reserve only. It may work in the front line too.
        FrontLineNotCounted,
        /// SIERO counts one of these. Whether they stack in game isn't established.
        StackingNotEstablished,
        /// Only the strongest on each side applies, and the source doesn't say which side this one
        /// is on. SIERO counts the two strongest, the best case, and can't rule this one out.
        SideNotPublished,
        /// SIERO counts only the strongest skill of this kind. The source doesn't say whether copies
        /// add up.
        StackingNotEvaluated,
        /// No source says how it combines with the other boosts to ATK, so SIERO doesn't count it.
        StackingNotPublished,
        /// Works only from the main weapon slot, and this one is elsewhere.
        NotMainWeapon,
        /// Reaches only the main character, and SIERO's totals stand for the whole party.
        MainCharacterOnly,
        /// Depends on something in battle that SIERO doesn't evaluate, such as a status of the foe.
        DependsOnBattle,
        /// Another member brings the same status, and each status is counted once.
        SameStatusCountedOnce,
        /// The foe of this raid is confirmed immune to it.
        FoeImmune,
        /// The source names a number, but not clearly enough who or what it applies to.
        UnclearText,
        /// There is a text, and nothing was read from it.
        NothingRead,
        /// The skill also takes something away that SIERO can't evaluate, so what it gives isn't counted.
        CostNotEvaluated,
        /// Reaches only some allies, and SIERO can't tell which.
        RecipientsNotSupported,
        UnlockNotProven,
        AmbiguousSource,
        /// Not available when the battle starts.
        DelayedAtStart,
    }
    SourceKind { Class, Character, Reserve, Weapon, MainSummon, SupportSummon, SubSummon, Encounter }
    /// The mechanic an effect belongs to.
    Domain {
        NormalAtk, OmegaAtk, ExAtk, OdiousAtk, ElementalAtk,
        /// Stamina and Enmity multiply with ATK of their type. The Details rows multiply the types.
        NormalStamina, OmegaStamina, ExStamina, OdiousStamina, NormalEnmity, OmegaEnmity, ExEnmity, OdiousEnmity, Hp, AddedHp, DoubleAttackRate, TripleAttackRate,
        CriticalRate, CriticalDamage, DamageCap, BonusDamage, SupplementalDamage, DamageAmplified, DefIgnored,
        NormalSkillBoost, OmegaSkillBoost,
        /// A stronger elemental advantage, from a sub aura.
        ElementalAdvantage,
        SpecialtyAtk, SpecialtyHp,
        /// ATK for characters of some races. No total for the whole party has it.
        RaceAtk,
        StartingChargeBar,
        SkillHits, Dispel, Debuffs, PartyChargeBar, PartyChargeAttackDamage, OwnChargeAttackDamage, InstantCharge,
        PartyMultiattack, GuaranteedTripleAttack, MultiHitAttacks, PartyBonusDamage, OwnBonusDamage,
        BonusDamageOnTripleAttacks, Protection, PartyHealing,
        ChargeAttackDamage, ChargeAttackDamageCap, ChargeAttackSupplemental, ChargeAttackBonusDamage, ChainBurstCap,
        SkillDamageCap, SkillDamageAmplified, HealingCap, Defense, DebuffResistance, ChargeBarGain, SkillReuse,
        OdiousSkillBoost,
        /// A stated number for the confirmed state of a skill.
        ConfirmedDetail,
        /// The pack uses a name the evaluation doesn't know.
        Other,
    }
    Unit { Percent, PercentPerWeapon, Coefficient, Damage, Hp, Hits, Skills, Statuses, Activations, Uses, Buffs, Weapons, Allies }
    /// How the evaluation used an effect.
    Credit {
        Amount,
        /// Only that it exists. Its strength isn't evaluated.
        Presence,
        /// Shown with the result, and not part of any comparison.
        Reported,
    }
    RecipientKind { ElementAllies, Party, Own, Named, Foe, Unknown }
    ConditionKind {
        Element, ElementalAdvantage, Hp, SkillBoost, WeaponType, SkillFamily,
        /// Copies of the same skill don't add up.
        SameSkillOnce,
        /// Auras and weapons that boost weapon skills don't raise this one.
        NotBoosted,
        Specialty,
        /// Any of these races, separated by "|". `main_character` is the MC, whatever their race.
        Race,
        SkillUse,
        /// Works only from the main weapon slot.
        MainWeapon,
        /// The copy's own level.
        Level,
        /// Works only on triple attacks.
        TripleAttack,
        /// Works only with a critical rate above 0.
        CriticalRate,
        /// The value on the first turn. It grows each turn, which nothing counts.
        FirstTurn,
        /// As worded in the source or the confirmed input.
        Text,
    }
    ConditionState {
        Met, NotMet,
        /// Taken as given for the evaluation, such as full HP.
        Assumed,
        Unverified,
    }
    Timing { Passive, SkillUse, BattleStart, Unknown }
    Certainty {
        /// As the source states it.
        Stated,
        Estimate, UpperBound,
        /// The number or tool is listed. Whether it applies, lands or lasts isn't verified.
        Unverified,
    }
    /// What the evaluator does without the whole mechanic, including what would otherwise take the
    /// place of the effects that count. Only those carry an influence. It never compares single
    /// pieces and never says that one effect decided the choice.
    Influence {
        /// It would refuse this team.
        Required,
        /// It would rank this team differently.
        Ranking,
        /// Nothing changes for this team.
        None,
    }
    Coverage {
        /// Everything that was read is evaluated. The source may still say more.
        NoKnownGaps,
        Partial,
        None,
    }
    Operator { Is, AtLeast, Below }
    /// What a `detail` names.
    DetailKind {
        /// A stat of the pack. The contract lists the ones in use.
        Stat,
        /// The contract lists them.
        Element,
        /// A status effect, as the source writes it.
        Status,
        /// A confirmed skill detail, as the input writes it.
        Option,
    }
    /// The moment a status and its numbers stand for.
    Moment {
        /// Everything the kit lists, with no particular turn.
        WholeKit,
    }
    /// One code for every sentence in `limits`.
    NoticeCode {
        ToolAvailabilityOnly, RaidConditionUnverified, RaidConditionNotRead, RaidEffectsNotEvaluated, SkillsDelayed,
        FrontLinesNotAllCompared, EquipmentNotAllCompared, CandidatesLeftOut, SkillHitsShort, DebuffsShort,
        ChargeAttackDamageUnverified, ChargeAttackCheckUnavailable, LimitedUtility, NoPartyChargeSupplier, OneTripleAttacker,
        NoAttackPairing, OutsideMechanics, FriendSummonNeeded, BaseAbilitiesOnly, SubSummonsShortlisted, NoReadableSkill,
        ReservesShortlisted, TranscendenceNotRecorded, TranscendenceLeftOut, AuraTextUnclear, SubAuraSlotsEmpty, WeaponCostNotEvaluated,
        /// Weapons that count without the drawback their copy has.
        CopyDrawbackNotStated,
        WikiTestInventory,
        ConfirmedTestInventory,
        /// Free text that came with a confirmed test inventory.
        StatedWithInput,
    }
    /// Something missing about a piece as a whole.
    AssetGap {
        /// The pack lists no passives for classes.
        ClassPassivesNotListed,
        AuraNotListed,
        /// The pack has no sub aura text. It doesn't say whether the summon has one.
        SubAuraNotListed,
        TranscendenceNotRecorded, TranscendenceLeftOut,
        /// The skill an anklet gives, unless the player states it.
        AnkletSkillLeftOut,
        /// A weapon skill without values that only adds something. Its effect is `nothing_read`.
        SkillLeftOut,
        /// The drawback this copy was rolled with. SIERO doesn't know which it is.
        CopyDrawbackNotStated,
        PlusMarksNotEvaluated, AwakeningNotEvaluated, ExtrasNotEvaluated,
    }
    CheckKind {
        Guard, SkillHits, Debuffs, ChargeAttackDamage, SkillDamageReduced, WeaponSkillBoost,
        SkillHitsInOneTurn, ChargeAttacksOrSkillsInOneTurn, DebuffsInOneTurn, NormalOrSkillHitsInOneTurn, DispelsInOneTurn,
        UnreadRequirement, OtherRaidEffect,
    }
    CheckState {
        /// The team lists enough tools. Timing and success aren't verified.
        ToolsAvailable,
        ToolsShort,
        NotEvaluated,
        /// Charge attacks are off, so it can't be met.
        Unavailable,
        /// Not a requirement. The raid changes how something works.
        RaidEffect,
    }
    /// How much of the raid's conditions `needs` holds.
    NeedsCoverage {
        Read,
        /// Some condition wasn't understood.
        Partial,
        /// The source was read and names no condition.
        None,
        RaidNotRead,
        /// This catalog has none for any raid, or the team is a sample.
        NoEvidence,
    }
    /// Whether the abilities of the team fit a need, if each is used once and works.
    NeedFit {
        EnoughListed, Short,
        /// There are abilities, and it can't be said whether they are enough.
        SomeListed,
        OnlyWithConditions, NoneListed,
        /// No goal is of a kind that is compared with abilities.
        NotCalculated,
        /// Only the wording is known.
        NotRead,
    }
    GoalKind {
        HitCount, SkillDamage, CaDamage, Damage, CaCount, ChainBurst, FatedChain, DebuffsLanded, MultiattackCount, SkillUse, Dispel,
        SpecificDebuff, SkillHits, NormalHits, Turns,
        /// That much with a single hit, `times` times.
        OneHitDamage,
        Other,
    }
    TriggerKind {
        BattleStart, HpPct, HpRange, OnCancel, ChargeFull,
        /// Always open.
        Standing,
        Other,
    }
    Within { BeforeNextAction, OneTurn, NotStated }
    Combine { Any, All, NotStated }
    NeedConditionKind { Resource, ChargeBar, Hp, Status, Form, Turn, Position, Chance, Text }
    NeedLimit {
        /// Whether anything is ready when it is needed isn't known. Always there.
        TimingNotVerified,
        LandingNotVerified, TriggerNotStated,
        /// Whether one goal is enough or all are needed.
        CombinationNotStated,
        /// What exactly the raid counts, such as normal attacks for hits.
        CountingNotStated,
        /// Normal and charge attacks, summon calls and sub allies.
        OtherWaysNotCounted,
    }
    AnswerLimit {
        CooldownNotKnown, DelayedAtStart, OneUse, LinkedCooldown, HasCondition, ConditionsNotRead, LevelAssumed, UnlockNotConfirmed,
        FoeImmune, ImmunityNotKnown,
    }
    /// Mechanics no result covers.
    Outside {
        CharacterAtk, CharacterHp, DamageForecast, EnemyDefense, EnemyActions, SummonCalls, ChargeAttackEffects,
        SkillTiming, Position,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Source {
    pub kind: SourceKind,
    /// Place in the result's characters, weapons or summons.
    pub position: Option<usize>,
    pub id: String,
    pub name: String,
    /// The skill, where the source names one.
    pub ability: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Amount {
    pub value: f64,
    pub unit: Unit,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recipients {
    pub kind: RecipientKind,
    /// The MC and front line members it stands for. Empty for the foe and if nobody is known.
    pub members: Vec<Subject>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Detail {
    pub kind: DetailKind,
    pub value: String,
}

/// A piece of the result.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Subject {
    pub kind: SourceKind,
    pub position: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Notice {
    pub code: NoticeCode,
    pub subjects: Vec<Subject>,
    /// The number in the sentence, where there is one.
    pub value: Option<f64>,
}
impl Notice {
    pub(super) fn new(code: NoticeCode, subjects: &[(SourceKind, usize)], value: Option<f64>) -> Self {
        Self { code, subjects: subjects.iter().map(|&(kind, n)| Subject { kind, position: Some(n) }).collect(), value }
    }
}

/// What "active" and "inactive" refer to.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Reference {
    /// Percent.
    pub hp: f64,
    pub moment: Moment,
    pub elemental_advantage: bool,
    pub charge_attacks: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Condition {
    pub kind: ConditionKind,
    /// An element, weapon type, skill family or skill. For `Text`, the wording itself.
    pub subject: Option<String>,
    pub operator: Option<Operator>,
    pub threshold: Option<f64>,
    pub unit: Option<Unit>,
    pub state: ConditionState,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Effect {
    /// Its place in `effects`. Only valid within this result.
    pub id: usize,
    pub source: Source,
    /// `None` if nothing about it was read.
    pub domain: Option<Domain>,
    /// Which one this is, where the domain has several.
    pub detail: Option<Detail>,
    pub status: Status,
    pub reason: Option<Reason>,
    /// The effects that count in place of this one.
    pub outranked_by: Vec<usize>,
    /// The number in the source, before anything changes it.
    pub stated: Option<Amount>,
    /// What it added to its mechanic, in the unit of the domain and before a limit on the total.
    /// 0 means evaluated with nothing to add. `None` means there is no such number.
    pub counted: Option<f64>,
    pub credit: Option<Credit>,
    pub recipients: Recipients,
    pub conditions: Vec<Condition>,
    pub timing: Timing,
    pub certainty: Certainty,
    pub influence: Influence,
    /// Source key of a character or class skill, or the pack's stat and group.
    #[serde(skip)]
    pub(super) key: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub active: usize,
    pub inactive: usize,
    pub conditional: usize,
    pub unsupported: usize,
    pub unevaluated: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssetCoverage {
    pub kind: SourceKind,
    pub position: Option<usize>,
    pub id: String,
    pub name: String,
    /// The Inventory copy, as text because it can exceed a JavaScript number.
    pub copy_uid: Option<String>,
    /// Whether the player confirmed the state it counts with. `None` outside personal results.
    pub standing: Option<Standing>,
    pub coverage: Coverage,
    pub counts: Counts,
    pub gaps: Vec<AssetGap>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DomainCoverage {
    pub domain: Domain,
    /// Only with a `total`.
    pub unit: Option<Unit>,
    /// What the evaluation uses. 0 only if nothing is listed for this mechanic, or if something
    /// was evaluated and gives nothing. `None` if there is no number: effects that weren't
    /// evaluated never make a zero. With partial `coverage` it stands for the evaluated part.
    pub total: Option<f64>,
    /// What every team has before its effects: base rates and elemental advantage.
    pub base: Option<f64>,
    /// `base` and everything counted, before the limit. Higher than `total` if a limit applied, and
    /// lower only where penalties went below the lowest value: 0 for DA and TA, -70 for max HP.
    pub before_limit: Option<f64>,
    /// How much of `before_limit` the limit takes away.
    pub over_limit: Option<f64>,
    /// Why there is no `total`.
    pub reason: Option<Reason>,
    /// The Details row with the same number.
    pub label: Option<&'static str>,
    /// The least certain of the evaluator's own rule and the effects that count.
    pub certainty: Certainty,
    pub influence: Influence,
    pub coverage: Coverage,
    pub counts: Counts,
    /// Base and sum, limited value and unit, as the evaluator reported them.
    #[serde(skip)]
    number: Option<(f64, f64, f64, Unit)>,
}

impl DomainCoverage {
    fn new(domain: Domain, number: Option<(f64, f64, f64, Unit)>) -> Self {
        Self {
            domain, unit: None, total: None, base: None, before_limit: None, over_limit: None, reason: None, label: label(domain),
            certainty: Certainty::Unverified, influence: Influence::None, coverage: Coverage::None, counts: Counts::default(), number,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    pub kind: CheckKind,
    pub needed: Option<f64>,
    pub available: Option<f64>,
    pub unit: Option<Unit>,
    pub state: CheckState,
    /// Whether SIERO refuses teams without a tool for it.
    pub required: bool,
    /// The raid's own wording, if it was kept.
    pub clause: Option<String>,
    /// The effects that supply it.
    pub effects: Vec<usize>,
    #[serde(skip)]
    by: Vec<Domain>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evaluation {
    pub version: u32,
    pub reference: Reference,
    pub effects: Vec<Effect>,
    pub domains: Vec<DomainCoverage>,
    pub assets: Vec<AssetCoverage>,
    pub checks: Vec<Check>,
    /// What the raid asks for and when. Only an explanation. See docs/encounter-needs.md.
    pub needs_coverage: NeedsCoverage,
    pub needs: Vec<super::needs::Need>,
    /// Over the selected pieces. `outside` always comes on top.
    pub coverage: Coverage,
    pub counts: Counts,
    /// Effects without a domain. Any of them may belong to any mechanic, so while there are some,
    /// no domain is known to be complete, whatever its own coverage says.
    pub unassigned: usize,
    /// Whether `effects` is known to hold everything the pieces do. The pack never proves that.
    pub list_complete: bool,
    /// One for each sentence in `limits`, in the same order.
    pub notices: Vec<Notice>,
    pub outside: Vec<Outside>,
}

impl Counts {
    fn add(&mut self, status: Status) {
        *match status {
            Status::Active => &mut self.active,
            Status::Inactive => &mut self.inactive,
            Status::Conditional => &mut self.conditional,
            Status::Unsupported => &mut self.unsupported,
            Status::Unevaluated => &mut self.unevaluated,
        } += 1;
    }
}

/// Counts and coverage of some effects. An effect used without its amount is a gap too, and so is
/// one that depends on the battle and has no number.
fn cover<'a>(effects: impl Iterator<Item = &'a Effect>, gaps: usize) -> (Counts, Coverage) {
    let (mut counts, mut open) = (Counts::default(), gaps);
    for e in effects {
        counts.add(e.status);
        open += usize::from(matches!(e.status, Status::Unsupported | Status::Unevaluated) || e.credit == Some(Credit::Presence)
            || (e.status == Status::Conditional && e.counted.is_none()));
    }
    let known = counts.active + counts.inactive + counts.conditional;
    (counts, match (open, known) { (0, _) => Coverage::NoKnownGaps, (_, 0) => Coverage::None, _ => Coverage::Partial })
}

fn domain(total: Total) -> Domain {
    match total {
        Total::NormalAtk => Domain::NormalAtk,
        Total::OmegaAtk => Domain::OmegaAtk,
        Total::ExAtk => Domain::ExAtk,
        Total::OdiousAtk => Domain::OdiousAtk,
        Total::NormalStamina => Domain::NormalStamina,
        Total::OmegaStamina => Domain::OmegaStamina,
        Total::ExStamina => Domain::ExStamina,
        Total::NormalEnmity => Domain::NormalEnmity,
        Total::OmegaEnmity => Domain::OmegaEnmity,
        Total::ExEnmity => Domain::ExEnmity,
        Total::Elemental => Domain::ElementalAtk,
        Total::Hp => Domain::Hp,
        Total::AddedHp => Domain::AddedHp,
        Total::DoubleAttack => Domain::DoubleAttackRate,
        Total::TripleAttack => Domain::TripleAttackRate,
        Total::CriticalRate => Domain::CriticalRate,
        Total::CriticalDamage => Domain::CriticalDamage,
        Total::DamageCap => Domain::DamageCap,
        Total::BonusDamage => Domain::BonusDamage,
        Total::Supplemental => Domain::SupplementalDamage,
        Total::Amplify => Domain::DamageAmplified,
        Total::DefIgnore => Domain::DefIgnored,
        Total::NormalBoost => Domain::NormalSkillBoost,
        Total::OmegaBoost => Domain::OmegaSkillBoost,
    }
}

/// Where a stat of the pack belongs. Used for naming only, never to decide whether it counts.
fn named(stat: &str, group: &str) -> Domain {
    match (stat, group) {
        ("atk", "elemental") => Domain::ElementalAtk,
        ("atk_per_type", "ex") => Domain::ExAtk,
        ("stamina", "odious") => Domain::OdiousStamina,
        ("enmity", "odious") => Domain::OdiousEnmity,
        ("atk" | "stamina" | "enmity", _) => engine::attack(stat, group).map_or(Domain::Other, domain),
        ("hp" | "hp_per_type", _) => Domain::Hp,
        ("double_attack_rate" | "da_per_type", _) => Domain::DoubleAttackRate,
        ("triple_attack_rate" | "ta_per_type", _) => Domain::TripleAttackRate,
        ("critical_rate", _) => Domain::CriticalRate,
        ("crit_damage", _) => Domain::CriticalDamage,
        ("damage_cap" | "cap_per_type", _) => Domain::DamageCap,
        ("echo", _) => Domain::BonusDamage,
        ("supplemental", _) => Domain::SupplementalDamage,
        ("normal_amp" | "damage_amp", _) => Domain::DamageAmplified,
        ("def_ignore", _) => Domain::DefIgnored,
        ("aura_boost", "normal") => Domain::NormalSkillBoost,
        ("aura_boost", "omega") => Domain::OmegaSkillBoost,
        ("aura_boost", _) => Domain::OdiousSkillBoost,
        ("advantage", _) => Domain::ElementalAdvantage,
        ("ougi_damage", _) => Domain::ChargeAttackDamage,
        ("ougi_damage_cap", _) => Domain::ChargeAttackDamageCap,
        ("ougi_supplemental", _) => Domain::ChargeAttackSupplemental,
        ("ougi_echo", _) => Domain::ChargeAttackBonusDamage,
        ("chain_cap", _) => Domain::ChainBurstCap,
        ("skill_damage_cap", _) => Domain::SkillDamageCap,
        ("skill_amp", _) => Domain::SkillDamageAmplified,
        ("healing", _) => Domain::HealingCap,
        ("def" | "defense", _) => Domain::Defense,
        ("debuff_resistance", _) => Domain::DebuffResistance,
        ("charge_gain", _) => Domain::ChargeBarGain,
        // "dagger_atk": only for users of the weapon type.
        (s, _) if s.ends_with("_atk") => Domain::SpecialtyAtk,
        (s, _) if s.ends_with("_hp") => Domain::SpecialtyHp,
        _ => Domain::Other,
    }
}

/// How sure the evaluator's own number is, as `report.rs` labels it.
fn certainty(domain: Domain) -> Certainty {
    match domain {
        Domain::DamageCap => Certainty::Estimate,
        Domain::BonusDamage => Certainty::UpperBound,
        _ => Certainty::Stated,
    }
}

/// The Details row that shows a domain's total.
fn label(domain: Domain) -> Option<&'static str> {
    Some(match domain {
        Domain::NormalAtk => "Normal ATK",
        Domain::OmegaAtk => "Omega ATK",
        Domain::ExAtk => "EX ATK",
        Domain::OdiousAtk => "Odious ATK",
        Domain::ElementalAtk => "Elemental ATK",
        Domain::Hp => "Max HP modifier",
        Domain::AddedHp => "Flat max HP per ally",
        Domain::DoubleAttackRate => "Double attack rate incl. base",
        Domain::TripleAttackRate => "Triple attack rate incl. base",
        Domain::DamageCap => "Damage cap (estimate)",
        Domain::DamageAmplified => "Amplification",
        Domain::BonusDamage => "Bonus damage (upper bound)",
        Domain::DefIgnored => "DEF ignored",
        Domain::SupplementalDamage => "Supplemental damage",
        _ => return None,
    })
}

impl SourceKind {
    pub(super) fn summon(slot: usize) -> Self {
        match slot { 0 => Self::MainSummon, 1 => Self::SupportSummon, _ => Self::SubSummon }
    }
    /// Pieces of one group compete for the same place.
    fn group(self) -> u8 {
        match self {
            Self::Weapon | Self::MainSummon | Self::SupportSummon => 0,
            Self::SubSummon => 1,
            Self::Reserve => 2,
            Self::Class | Self::Character => 3,
            Self::Encounter => 4,
        }
    }
}

pub(super) fn unit(domain: Domain) -> Unit {
    match domain {
        Domain::SupplementalDamage | Domain::ChargeAttackSupplemental => Unit::Damage,
        Domain::SkillHits | Domain::MultiHitAttacks => Unit::Hits,
        Domain::Dispel => Unit::Skills,
        Domain::Debuffs => Unit::Statuses,
        Domain::AddedHp => Unit::Hp,
        _ => Unit::Percent,
    }
}

fn stated(b: &Bonus) -> Amount {
    let unit = if b.formula.is_some() { Unit::Coefficient }
        else if b.stat.ends_with("_per_type") { Unit::PercentPerWeapon }
        else if b.stat == "added_hp" { Unit::Hp }
        else { unit(named(&b.stat, &b.group)) };
    Amount { value: b.value, unit }
}

fn why(off: Off) -> Reason {
    match off {
        Off::Element => Reason::OtherElement,
        Off::Advantage => Reason::NoElementalAdvantage,
        Off::SkillBoost => Reason::SkillBoostTooLow,
        Off::Weaker => Reason::StrongerSameKind,
        Off::SideUnknown => Reason::SideNotPublished,
        Off::OthersNotRead => Reason::StackingNotEvaluated,
        Off::StackingNotPublished => Reason::StackingNotPublished,
        Off::NothingCounted => Reason::NothingToCount,
        Off::FullHp => Reason::FullHp,
        Off::NoCritical => Reason::NoCriticalRate,
        Off::NotMainWeapon => Reason::NotMainWeapon,
        Off::MainCharacterOnly => Reason::MainCharacterOnly,
        Off::Battle => Reason::DependsOnBattle,
        Off::Unclear => Reason::UnclearText,
        Off::Cost => Reason::CostNotEvaluated,
        Off::Recipients => Reason::RecipientsNotSupported,
    }
}

fn recipients(kind: RecipientKind) -> Recipients {
    let party = [Subject { kind: SourceKind::Class, position: None }].into_iter()
        .chain((0..3).map(|n| Subject { kind: SourceKind::Character, position: Some(n) }));
    let members = if matches!(kind, RecipientKind::ElementAllies | RecipientKind::Party) { party.collect() } else { vec![] };
    Recipients { kind, members }
}

fn condition(kind: ConditionKind, detail: &str, state: ConditionState) -> Condition {
    let subject = (!detail.is_empty()).then(|| detail.to_string());
    let operator = (subject.is_some() && kind != ConditionKind::Text).then_some(Operator::Is);
    Condition { kind, subject, operator, threshold: None, unit: None, state }
}

fn detail(kind: DetailKind, value: &str) -> Option<Detail> {
    Some(Detail { kind, value: value.into() })
}
fn element_code(element: Element) -> Option<String> {
    serde_json::to_value(element).ok()?.as_str().map(str::to_string)
}
fn element_detail(element: Element) -> Option<Detail> {
    detail(DetailKind::Element, &element_code(element)?)
}
/// The stats a `detail` can name. A new one has to be added here, or a test fails.
const DETAIL_STATS: [&str; 11] = ["stamina", "enmity", "chain_damage", "fire_damage_reduction", "water_damage_reduction", "earth_damage_reduction",
    "wind_damage_reduction", "light_damage_reduction", "dark_damage_reduction", "added_hp", "non_elemental_foe_amp"];

fn threshold(kind: ConditionKind, operator: Operator, threshold: f64, state: ConditionState) -> Condition {
    Condition { kind, subject: None, operator: Some(operator), threshold: Some(threshold), unit: Some(Unit::Percent), state }
}

/// The conditions of a weapon skill or aura, checked with the evaluator's own gate.
fn conditions(b: &Bonus, element: Element, gate: Option<&Gate>, off: Option<Off>) -> Vec<Condition> {
    use ConditionKind as K;
    let state = |met: bool| if met { ConditionState::Met } else { ConditionState::NotMet };
    let checked = |part: &str| gate.map_or(ConditionState::Unverified, |g| state(g.fails(part).is_none()));
    let mut list: Vec<_> = b.condition.as_deref().unwrap_or("").split(';')
        // Who receives it, and a number the text doesn't state, are no conditions.
        .filter(|p| !p.is_empty() && !matches!(*p, "mc_only" | "unclear")).map(|part| {
        let (name, rest) = part.split_once(':').unwrap_or((part, ""));
        match name {
            "element" => condition(K::Element, rest, state(engine::applies_to_element(b, element))),
            "advantage" => condition(K::ElementalAdvantage, "", checked(part)),
            "boost_at_least" => match rest.parse() {
                Ok(n) => threshold(K::SkillBoost, Operator::AtLeast, n, checked(part)),
                Err(_) => condition(K::Text, part, checked(part)),
            },
            "weapon_type" => condition(K::WeaponType, rest, state(off != Some(Off::NothingCounted))),
            "family" => condition(K::SkillFamily, rest, state(off != Some(Off::NothingCounted))),
            "unique" => condition(K::SameSkillOnce, rest, state(off != Some(Off::Weaker))),
            "fixed" => condition(K::NotBoosted, "", ConditionState::Met),
            "first_turn" => condition(K::FirstTurn, "", ConditionState::Met),
            "specialty" | "users" => condition(K::Specialty, rest, ConditionState::Unverified),
            "main_weapon" => condition(K::MainWeapon, "", gate.map_or(ConditionState::Unverified, |_| state(off != Some(Off::NotMainWeapon)))),
            "race" => condition(K::Race, rest, ConditionState::Unverified),
            "battle" | "recipients" | "cost" => condition(K::Text, rest, ConditionState::Unverified),
            // The confirmed input states these. The evaluator takes them as they are.
            _ => condition(K::Text, part, ConditionState::Assumed),
        }
    }).collect();
    match b.stat.as_str() {
        "stamina" => list.push(threshold(K::Hp, Operator::Is, 100., ConditionState::Assumed)),
        "enmity" => list.push(threshold(K::Hp, Operator::Below, 100., ConditionState::NotMet)),
        _ => {}
    }
    list
}

/// Whether an effect has the free text limits, such as a cost, that this skill's text gives.
fn same_limits(e: &Effect, b: &Option<Bonus>, text: Option<&String>) -> bool {
    let Some(mut b) = b.clone() else { return false };
    engine::limit(&mut b, text);
    let of = |list: &[Condition]| -> Vec<Option<String>> {
        list.iter().filter(|c| c.kind == ConditionKind::Text).map(|c| c.subject.clone()).collect()
    };
    of(&conditions(&b, Element::Any, None, None)) == of(&e.conditions)
}

/// An effect of which nothing is evaluated yet.
fn effect(source: Source, domain: Option<Domain>, key: impl Into<String>) -> Effect {
    Effect {
        id: 0, source, domain, detail: None, status: Status::Unevaluated, reason: None, outranked_by: vec![], stated: None, counted: None, credit: None,
        recipients: recipients(RecipientKind::Unknown), conditions: vec![], timing: Timing::Unknown,
        certainty: Certainty::Unverified, influence: Influence::None, key: key.into(),
    }
}

impl Effect {
    fn set(mut self, status: Status, reason: Option<Reason>) -> Self {
        (self.status, self.reason) = (status, reason);
        self
    }
    /// Evaluated, with nothing to add.
    fn nothing(mut self, reason: Reason) -> Self {
        self.counted = Some(0.);
        self.set(Status::Inactive, Some(reason))
    }
    fn counts(mut self, amount: f64) -> Self {
        (self.counted, self.credit) = (Some(amount), Some(Credit::Amount));
        self.set(Status::Active, None)
    }
}

/// ATK for some members belongs to their race or their specialty.
fn limited(b: &Bonus) -> Domain {
    if members_with(b, "users:").is_empty() { Domain::RaceAtk } else { Domain::SpecialtyAtk }
}
fn members_with<'a>(b: &'a Bonus, what: &str) -> Vec<&'a str> {
    b.condition.as_deref().and_then(|c| c.split(';').find_map(|p| p.strip_prefix(what))).map_or(vec![], |list| list.split('|').collect())
}

/// A weapon skill or aura, with what the evaluator did with it.
fn passive(source: Source, b: &Bonus, element: Element, gate: Option<&Gate>, what: Option<Applied>) -> Effect {
    let off = match what { Some(Applied::Off(off)) => Some(off), _ => None };
    let own = named(&b.stat, &b.group);
    let d = match what { Some(Applied::Added(total, _)) => domain(total), Some(Applied::Limited(..)) => limited(b), _ => own };
    let mut e = effect(source, Some(d), format!("{}:{}", b.stat, b.group));
    if d == Domain::Other || matches!(b.stat.as_str(), "stamina" | "enmity") { e.detail = detail(DetailKind::Stat, &b.stat); }
    e.stated = Some(stated(b));
    let has = |part: &str| b.condition.as_deref().is_some_and(|c| c.split(';').any(|p| p == part));
    e.recipients = if has("mc_only") {
        Recipients { kind: RecipientKind::Own, members: vec![Subject { kind: SourceKind::Class, position: None }] }
    } else if d == Domain::AddedHp {
        recipients(RecipientKind::Party)
    } else { recipients(if has("unclear") { RecipientKind::Unknown } else { RecipientKind::ElementAllies }) };
    if off == Some(Off::Recipients) { e.recipients = recipients(RecipientKind::Unknown); }
    e.conditions = conditions(b, element, gate, off);
    if b.stat == "crit_damage" {
        e.conditions.push(condition(ConditionKind::CriticalRate, "", match what {
            Some(Applied::Added(..)) => ConditionState::Met,
            Some(Applied::Off(Off::NoCritical)) => ConditionState::NotMet,
            _ => ConditionState::Unverified,
        }));
    }
    e.timing = Timing::Passive;
    e.certainty = if b.stat == "enmity" { Certainty::Estimate } else { certainty(d) };
    match what {
        // Current HP is an input here, not something the evaluator knows.
        Some(Applied::Added(_, v) | Applied::Limited(_, v)) if matches!(b.stat.as_str(), "stamina" | "enmity") => e.counts(v).set(Status::Conditional, None),
        Some(Applied::Added(_, v) | Applied::Limited(_, v)) => e.counts(v),
        // At another HP it would count.
        Some(Applied::Off(Off::FullHp)) => e.nothing(Reason::FullHp).set(Status::Conditional, Some(Reason::FullHp)),
        // Left out by the evaluator, not by the game.
        Some(Applied::Off(off @ (Off::SideUnknown | Off::OthersNotRead | Off::Unclear | Off::Cost))) => e.set(Status::Unevaluated, Some(why(off))),
        Some(Applied::Off(Off::Battle)) => e.set(Status::Conditional, Some(Reason::DependsOnBattle)),
        Some(Applied::Off(off @ (Off::StackingNotPublished | Off::Recipients))) => e.set(Status::Unsupported, Some(why(off))),
        Some(Applied::Off(Off::MainCharacterOnly)) => e.set(Status::Unsupported, Some(Reason::MainCharacterOnly)),
        Some(Applied::Off(off)) => e.nothing(why(off)),
        Some(Applied::NoRule) | None => e.set(Status::Unsupported, Some(Reason::NoRule)),
    }
}

/// Records what the evaluator did, in its own words.
#[derive(Default)]
struct Log {
    weapons: HashMap<(usize, usize), Applied>,
    auras: HashMap<usize, Applied>,
    totals: Vec<(Total, f64, f64, f64)>,
    gate: Option<Gate>,
}
impl engine::Trace for Log {
    fn weapon(&mut self, weapon: usize, effect: usize, what: Applied) {
        let old = self.weapons.insert((weapon, effect), what);
        debug_assert!(old.is_none(), "reported twice: {old:?} and {what:?}");
    }
    fn aura(&mut self, aura: usize, what: Applied) {
        let old = self.auras.insert(aura, what);
        debug_assert!(old.is_none(), "reported twice: {old:?} and {what:?}");
    }
    fn total(&mut self, total: Total, base: f64, sum: f64, value: f64) {
        self.totals.push((total, base, sum, value));
    }
    fn gate(&mut self, gate: Gate) { self.gate = Some(gate); }
}

/// The team the search chose, with everything its rank came from.
pub(super) struct Chosen<'a> {
    pub raid: &'a Encounter,
    pub job: &'a Job,
    pub class: &'a Class,
    pub mc: Tools,
    pub front: [Pick<'a>; 3],
    pub reserve: [&'a str; 2],
    pub gear: &'a Gear<'a>,
    pub ca: bool,
    pub plan: Plan,
    pub strategy: Strategy,
    /// As the search ranked it.
    pub rank: Priority,
    pub notices: Vec<Notice>,
}

/// Tools of the party that a mechanic can be removed from.
type Kit = [Tools; 4];

/// A tool: its mechanic, whether the evaluator reads it, its amount, and who receives it.
pub(super) struct Tool {
    pub domain: Domain,
    pub found: bool,
    pub amount: Option<f64>,
    to: RecipientKind,
    charge: bool,
}

pub(super) fn tools(t: &Tools) -> [Tool; 13] {
    use RecipientKind::*;
    let tool = |domain, found, amount: Option<u16>, to, charge| Tool { domain, found, amount: amount.map(f64::from), to, charge };
    [
        tool(Domain::SkillHits, t.hits > 0, Some(t.hits), Foe, false),
        tool(Domain::Dispel, t.dispels > 0, Some(t.dispels), Foe, false),
        tool(Domain::PartyChargeBar, t.bar > 0, Some(t.bar), Party, true),
        tool(Domain::PartyChargeAttackDamage, t.ca_up, None, Party, true),
        tool(Domain::OwnChargeAttackDamage, t.ca_self, None, Own, true),
        tool(Domain::InstantCharge, t.instant, None, Own, true),
        tool(Domain::PartyMultiattack, t.multi, None, Party, false),
        tool(Domain::GuaranteedTripleAttack, t.triple, None, Own, false),
        tool(Domain::MultiHitAttacks, t.split > 1, Some(t.split), Own, false),
        tool(Domain::PartyBonusDamage, t.echo, None, Party, false),
        tool(Domain::OwnBonusDamage, t.personal_echo, None, Own, false),
        tool(Domain::BonusDamageOnTripleAttacks, t.triple_echo, None, ElementAllies, false),
        tool(Domain::PartyHealing, t.heal, None, Party, false),
    ]
}

/// These tools without one mechanic.
fn without(mut t: Tools, domain: Domain) -> Tools {
    match domain {
        Domain::SkillHits => t.hits = 0,
        Domain::Dispel => t.dispels = 0,
        Domain::Debuffs => t.debuffs = 0,
        Domain::PartyChargeBar => t.bar = 0,
        Domain::PartyChargeAttackDamage => t.ca_up = false,
        Domain::OwnChargeAttackDamage => t.ca_self = false,
        Domain::InstantCharge => t.instant = false,
        Domain::PartyMultiattack => t.multi = false,
        Domain::GuaranteedTripleAttack => t.triple = false,
        Domain::MultiHitAttacks => t.split = 0,
        Domain::PartyBonusDamage => t.echo = false,
        Domain::OwnBonusDamage => t.personal_echo = false,
        Domain::BonusDamageOnTripleAttacks => t.triple_echo = false,
        Domain::Protection => t.protect = false,
        Domain::PartyHealing => t.heal = false,
        _ => {}
    }
    t
}

impl Catalog {
    /// Everything that is known about how this team was evaluated.
    pub(super) fn explain(&self, c: &Chosen) -> Evaluation {
        let weapons: Vec<&GridWeapon> = c.gear.hand_and_subs.iter().map(|x| x.1).collect();
        let (auras, places) = self.auras(c.raid, c.gear);
        let ctx = self.context(c.raid, c.class, self.summon_atk(&c.gear.summons), auras);
        let mut log = Log::default();
        let grid = engine::trace(&weapons, &ctx, &mut log);
        // Anything the evaluator didn't report would look unsupported.
        debug_assert_eq!(log.weapons.len(), weapons.iter().map(|w| w.bonuses.len()).sum::<usize>());
        debug_assert_eq!(log.auras.len(), ctx.auras.len());
        debug_assert!((grid.raw_per_hit - c.gear.grid.raw_per_hit).abs() <= 1e-6 * grid.raw_per_hit.abs(), "not the setup the search ranked");

        debug_assert_eq!(self.influence(c, &weapons, &ctx, &log, &[c.mc, c.front[0].tools, c.front[1].tools, c.front[2].tools], Domain::Other), Influence::None);
        let mut influence = BTreeMap::new();
        let mut effects = Vec::new();
        let gate = log.gate.as_ref();
        for (i, (copy, w)) in c.gear.hand_and_subs.iter().enumerate() {
            let source = Source { kind: SourceKind::Weapon, position: Some(i), id: copy.id.clone(), name: w.name.clone(), ability: None };
            let chosen = w.key_slots.iter().zip(&w.chosen).filter_map(|((_, options), n)| options.get(*n));
            let selected: Vec<_> = chosen.clone().flat_map(|o| o.bonuses.iter().map(|_| o.name.clone())).collect();
            for (j, b) in w.bonuses.iter().enumerate() {
                let mut e = passive(source.clone(), b, self.element, gate, log.weapons.get(&(i, j)).copied());
                if self.charge_skill(b, i == 0) {
                    // The search only asks whether there is one.
                    e = if c.ca { e.set(Status::Active, None) } else { e.nothing(Reason::ChargeAttacksOff) };
                    if c.ca { e.credit = Some(Credit::Presence); }
                }
                if matches!(log.weapons.get(&(i, j)), Some(Applied::Limited(..))) { e = self.reaching(c, e, b); }
                // The effects of selected skills come after those of the fixed ones.
                e.source.ability = selected.get(j.wrapping_sub(w.fixed.len())).cloned();
                effects.push(e);
            }
            for option in chosen.filter(|o| o.bonuses.is_empty() && o.key != super::weapon_stages::NO_KEY) {
                let source = Source { ability: Some(option.name.clone()), ..source.clone() };
                effects.push(effect(source, None, "").set(Status::Unevaluated, Some(Reason::NothingRead)));
            }
            if let Some(configured) = self.configured.get(&copy.uid) {
                // Its skills were chosen by the player, so the pack's list doesn't describe them.
                for e in effects.iter_mut().filter(|e: &&mut Effect| e.source.position == Some(i)) { e.key.insert_str(0, "configured:"); }
                effects.extend(self.configured_effects(c, &source, configured));
            }
        }
        for (i, (b, place)) in ctx.auras.iter().zip(&places).enumerate() {
            let Some(slot) = *place else { continue };
            let mut what = log.auras.get(&i).copied();
            // HP auras are added next to the grid's own total.
            if self.adds_hp(b) { what = Some(Applied::Added(Total::Hp, b.value)); }
            effects.push(passive(self.summon_source(c, slot), b, self.element, gate, what));
        }
        self.sub_auras(c, gate, &mut effects);
        self.encounter_boost(c, &mut effects);
        self.party(c, &mut effects);

        let mut domains: Vec<_> = log.totals.iter().map(|&(total, base, mut sum, mut value)| {
            if total == Total::Hp { (sum, value) = (sum + c.gear.grid.hp - value, c.gear.grid.hp); }
            let domain = domain(total);
            DomainCoverage::new(domain, Some((base, sum + 0., value + 0., unit(domain))))
        }).collect();
        let kit = [c.mc, c.front[0].tools, c.front[1].tools, c.front[2].tools];
        let summary = Summary::new(c.front, c.mc);
        let charge = |n: u16| if c.ca { f64::from(n) } else { 0. };
        for (domain, total) in [
            (Domain::ElementalAdvantage, c.gear.advantage),
            (Domain::SkillHits, summary.hits.into()), (Domain::Dispel, summary.dispels.into()), (Domain::Debuffs, summary.debuffs as f64),
            (Domain::PartyChargeBar, charge(summary.bar)), (Domain::StartingChargeBar, charge(c.gear.starting_bar)),
            (Domain::MultiHitAttacks, summary.split.into()),
        ] {
            if effects.iter().any(|e: &Effect| e.domain == Some(domain)) {
                domains.push(DomainCoverage::new(domain, Some((0., total, total, unit(domain)))));
            }
        }
        for e in &mut effects {
            let (Some(domain), Some(Credit::Amount | Credit::Presence)) = (e.domain, e.credit) else { continue };
            e.influence = *influence.entry(domain).or_insert_with(|| self.influence(c, &weapons, &ctx, &log, &kit, domain));
        }
        for d in &mut domains {
            d.influence = *influence.entry(d.domain).or_insert_with(|| self.influence(c, &weapons, &ctx, &log, &kit, d.domain));
        }

        let mut result = Evaluation {
            version: VERSION,
            reference: Reference {
                hp: ctx.hp * 100., moment: Moment::WholeKit, elemental_advantage: gate.is_some_and(|g| g.fails("advantage").is_none()),
                charge_attacks: c.ca,
            },
            effects, domains, assets: self.pieces(c), checks: checks(c, &summary),
            needs_coverage: NeedsCoverage::NoEvidence, needs: vec![],
            coverage: Coverage::None, counts: Counts::default(), unassigned: 0, list_complete: false,
            notices: c.notices.clone(),
            outside: vec![
                Outside::CharacterAtk, Outside::CharacterHp, Outside::DamageForecast, Outside::EnemyDefense, Outside::EnemyActions,
                Outside::SummonCalls, Outside::ChargeAttackEffects, Outside::SkillTiming, Outside::Position,
            ],
        };
        result.summarize();
        result
    }

    /// What a setup's equipment adds up to, as `explain` lists it. Boosts for some members count if
    /// they reach anyone here.
    pub(super) fn totals(&self, raid: &Encounter, class: &Class, gear: &Gear, team: &[Who; 4]) -> Vec<(Domain, f64)> {
        let weapons: Vec<&GridWeapon> = gear.hand_and_subs.iter().map(|x| x.1).collect();
        let mut log = Log::default();
        engine::trace(&weapons, &self.context(raid, class, self.summon_atk(&gear.summons), self.auras(raid, gear).0), &mut log);
        let mut list: Vec<(Domain, f64)> = log.totals.iter().map(|&(total, _, _, value)| (domain(total), if total == Total::Hp { gear.grid.hp } else { value })).collect();
        let (users, atk, hp) = gear.dominion.unwrap_or_default();
        let (mut specialty, mut race) = (0., 0.);
        for b in gear.grid.limited.iter().filter(|b| team.iter().any(|who| b.reaches(who.types, who.races))) {
            *(if b.types.is_empty() { &mut race } else { &mut specialty }) += b.value;
        }
        if team.iter().any(|who| who.uses(users)) {
            specialty += atk;
            list.push((Domain::SpecialtyHp, hp));
        }
        list.extend([(Domain::SpecialtyAtk, specialty), (Domain::RaceAtk, race), (Domain::ElementalAdvantage, gear.advantage)]);
        for t in &mut list { t.1 = super::worth::round(t.1); }
        list
    }

    /// The auras in the order the search gives them to the evaluator, and the summon each is from.
    fn auras(&self, raid: &Encounter, gear: &Gear) -> (Vec<Bonus>, Vec<Option<usize>>) {
        let (mut auras, mut places) = (Vec::new(), Vec::new());
        for slot in 0..2 {
            for b in &self.slot(gear.summons[slot], slot).main {
                auras.push(b.clone());
                places.push(Some(slot));
            }
        }
        auras.extend(self.shared_auras(raid, gear.sub_cap, gear.sub_boosts, gear.family_count, gear.passives));
        places.resize(auras.len(), None);
        (auras, places)
    }

    fn summon_source(&self, c: &Chosen, slot: usize) -> Source {
        let kind = SourceKind::summon(slot);
        let id = c.gear.summons[slot];
        Source { kind, position: Some(slot), id: id.into(), name: self.slot(id, slot).name.clone(), ability: None }
    }

    fn sub_auras<'c>(&'c self, c: &Chosen, gate: Option<&Gate>, effects: &mut Vec<Effect>) {
        let used = |b: &Bonus| if b.stat == "aura_boost" {
            SUB_BOOSTS.iter().position(|g| self.personal && *g == b.group).map(|n| c.gear.sub_boosts[n])
        } else {
            SUB_AURAS.iter().position(|s| *s == b.stat).map(|n| [c.gear.sub_cap, c.gear.sub_hp, c.gear.advantage][n])
        };
        let kind = |b: &'c Bonus| (b.stat.as_str(), if b.stat == "aura_boost" { b.group.as_str() } else { "" });
        let subs: Vec<(usize, &Bonus)> = (2..c.gear.summons.len())
            .flat_map(|slot| self.summons[c.gear.summons[slot]].sub.iter().map(move |b| (slot, b))).collect();
        // The first effect of each kind that has the value the search used.
        let mut taken: BTreeMap<_, &Bonus> = BTreeMap::new();
        for &(_, b) in subs.iter().filter(|(_, b)| engine::applies_to_element(b, self.element) && used(b) == Some(b.value)) {
            taken.entry(kind(b)).or_insert(b);
        }
        for (slot, b) in subs {
            let e = passive(self.summon_source(c, slot), b, self.element, gate, None);
            effects.push(match taken.get(&kind(b)) {
                _ if !engine::applies_to_element(b, self.element) => e.nothing(Reason::OtherElement),
                None => e,
                Some(w) if std::ptr::eq(*w, b) => e.counts(b.value),
                // "Same sub aura effects don't stack. Only the aura with the greatest effect will take
                // effect." (gbf.wiki, Summons). An effect for other recipients may be another one.
                Some(w) if w.condition == b.condition && w.group == b.group => e.nothing(Reason::StrongerSameKind),
                Some(_) => e.set(Status::Unevaluated, Some(Reason::StackingNotEstablished)),
            });
        }
    }

    fn encounter_boost(&self, c: &Chosen, effects: &mut Vec<Effect>) {
        let (Some(family), Some(amount)) = (&c.raid.family, c.raid.boost) else { return };
        let source = Source { kind: SourceKind::Encounter, position: None, id: String::new(), name: String::new(), ability: None };
        let mut e = effect(source, Some(Domain::OmegaSkillBoost), "encounter");
        e.stated = Some(Amount { value: amount.into(), unit: Unit::Percent });
        e.recipients = recipients(RecipientKind::ElementAllies);
        e.timing = Timing::Passive;
        e.certainty = Certainty::Stated;
        let counts = c.gear.family_count > 0;
        e.conditions = vec![condition(ConditionKind::SkillFamily, family, if counts { ConditionState::Met } else { ConditionState::NotMet })];
        effects.push(if counts { e.counts(amount.into()) } else { e.nothing(Reason::NothingToCount) });
    }

    /// Class, front line and reserve skills.
    fn party(&self, c: &Chosen, effects: &mut Vec<Effect>) {
        let mut taken = BTreeSet::new();
        let best = Summary::new(c.front, c.mc);
        let class = Source { kind: SourceKind::Class, position: None, id: c.job.id.clone(), name: c.class.name.clone(), ability: None };
        let class_skills = c.class.own.iter().chain(c.job.skills.iter().map(|s| &c.class.options[s])).map(|s| (&class, s));
        let members = [0, 1, 2].map(|i| Source {
            kind: SourceKind::Character, position: Some(i), id: c.front[i].id.into(), name: c.front[i].actor.name.clone(), ability: None,
        });
        let front_skills = members.iter().zip(&c.front).flat_map(|(source, p)| p.actor.skills.iter().map(move |s| (source, s)));
        for (source, s) in class_skills.chain(front_skills) {
            self.skill(c, &best, source, s, &mut taken, effects);
        }
        for (n, id) in c.reserve.iter().enumerate() {
            let Some(actor) = self.facts.actors.get(*id) else { continue };
            for s in &actor.skills {
                let source = Source {
                    kind: SourceKind::Reserve, position: Some(3 + n), id: (*id).into(), name: actor.name.clone(), ability: Some(s.name.clone()),
                };
                let new = |domain, value: u16, timing| Effect {
                    stated: Some(Amount { value: value.into(), unit: Unit::Percent }), recipients: recipients(RecipientKind::Party),
                    timing, certainty: Certainty::Stated, ..effect(source.clone(), Some(domain), s.source.clone())
                };
                // The strongest of each counts. Two of the same strength count once.
                let count = |e: Effect, value: u16, used: u16, first: bool| if value == used && first { e.counts(value.into()) }
                    else { e.set(Status::Unevaluated, Some(Reason::StackingNotEstablished)) };
                if s.starting_bar > 0 {
                    let e = new(Domain::StartingChargeBar, s.starting_bar, Timing::BattleStart);
                    effects.push(if !c.ca { e.nothing(Reason::ChargeAttacksOff) } else {
                        let first = s.starting_bar == c.gear.starting_bar && taken.insert("starting bar".into());
                        count(e, s.starting_bar, c.gear.starting_bar, first)
                    });
                }
                self.boosts(c, id, s, effects, &new);
            }
        }
    }

    /// A passive that raises weapon skills, once for Normal and once for Omega skills.
    fn boosts(&self, c: &Chosen, id: &str, s: &Skill, effects: &mut Vec<Effect>, new: &dyn Fn(Domain, u16, Timing) -> Effect) {
        if s.family_passive == 0 { return; }
        let raised = self.raised(s);
        let weapons: Vec<_> = c.gear.hand_and_subs.iter().map(|(_, w)| *w).collect();
        let counted = self.counted_passives(c.gear.reserve.into_iter().chain(c.gear.front), &weapons);
        let add = |domain, families: &str, met: bool| {
            let mut e = new(domain, s.family_passive, Timing::Passive);
            e.recipients = recipients(RecipientKind::ElementAllies);
            e.conditions = vec![condition(ConditionKind::SkillFamily, families, if met { ConditionState::Met } else { ConditionState::NotMet })];
            e
        };
        if raised.iter().all(Vec::is_empty) {
            let e = add(Domain::OmegaSkillBoost, &s.families.join("|"), false);
            effects.push(e.nothing(Reason::OtherElement));
        }
        for ((families, domain), counted) in raised.iter().zip([Domain::NormalSkillBoost, Domain::OmegaSkillBoost]).zip(&counted) {
            if families.is_empty() { continue; }
            let held = weapons.iter().any(|w| w.families.iter().any(|f| families.contains(&f.as_str())));
            let e = add(domain, &families.join("|"), held);
            effects.push(if !held { e.nothing(Reason::NothingToCount) }
                else if counted.iter().any(|(other, _)| *other == id) { e.counts(s.family_passive.into()) }
                else { e.set(Status::Unevaluated, Some(Reason::StackingNotEstablished)) });
        }
    }

    /// One skill of the class or a front line member, read with the search's own `Tools::read`.
    fn skill(&self, c: &Chosen, best: &Summary, source: &Source, s: &Skill, taken: &mut BTreeSet<String>, effects: &mut Vec<Effect>) {
        let before = effects.len();
        let source = Source { ability: Some(s.name.clone()), ..source.clone() };
        let support = s.source.contains(":support:");
        let new = |domain, to| {
            let mut e = effect(source.clone(), Some(domain), s.source.clone());
            e.recipients = recipients(to);
            if to == RecipientKind::Own { e.recipients.members.push(Subject { kind: source.kind, position: source.position }); }
            if support {
                (e.timing, e.certainty) = (Timing::Passive, Certainty::Stated);
            } else {
                e.timing = Timing::SkillUse;
                e.conditions = vec![condition(ConditionKind::SkillUse, "", ConditionState::Unverified)];
            }
            e
        };
        let usable = |mut e: Effect, amount: Option<f64>| {
            e.stated = amount.map(|value| Amount { value, unit: unit(e.domain.unwrap()) });
            e.counted = amount;
            e.credit = Some(if amount.is_some() { Credit::Amount } else { Credit::Presence });
            e.set(if support { Status::Active } else { Status::Conditional }, None)
        };
        let read = c.raid.tools(std::iter::once(s));
        for tool in tools(&read).into_iter().filter(|t| t.found) {
            let mut e = usable(new(tool.domain, tool.to), tool.amount);
            let most = match tool.domain {
                Domain::PartyChargeBar => Some(best.bar),
                Domain::MultiHitAttacks => Some(best.split),
                _ => None,
            };
            if tool.charge && !c.ca {
                e.credit = None;
                e = e.nothing(Reason::ChargeAttacksOff);
            } else if most.is_some_and(|most| tool.amount != Some(most.into()) || !taken.insert(format!("{:?}", tool.domain))) {
                (e.credit, e.counted) = (None, None);
                e = e.set(Status::Unevaluated, Some(Reason::StackingNotEstablished));
            }
            effects.push(e);
        }
        if s.triple_echo {
            // Nobody knows how often allies land one, guaranteed or not.
            let e = effects.iter_mut().skip(before).find(|e| e.domain == Some(Domain::BonusDamageOnTripleAttacks)).unwrap();
            e.conditions.push(condition(ConditionKind::TripleAttack, "", ConditionState::Unverified));
            (e.status, e.certainty) = (Status::Conditional, Certainty::Unverified);
        }
        if read.protect {
            let mut e = usable(new(Domain::Protection, RecipientKind::Party), None);
            if !s.protect { e.detail = element_detail(c.raid.foe); }
            effects.push(e);
        }
        for cut in s.cuts.iter().filter(|cut| **cut != c.raid.foe) {
            let mut e = new(Domain::Protection, RecipientKind::Party);
            e.detail = element_detail(*cut);
            effects.push(e.nothing(Reason::OtherElement));
        }
        for name in &s.debuffs {
            let mut e = new(Domain::Debuffs, RecipientKind::Foe);
            e.detail = detail(DetailKind::Status, name);
            effects.push(if !DEBUFFS.contains(&name.as_str()) { e.set(Status::Unsupported, Some(Reason::NoRule)) }
                else if c.raid.is_immune(name) { e.nothing(Reason::FoeImmune) }
                else if taken.insert(format!("debuff {name}")) { usable(e, Some(1.)) }
                else { e.set(Status::Unevaluated, Some(Reason::SameStatusCountedOnce)) });
        }
        for name in &s.unproven {
            let mut e = new(Domain::Debuffs, RecipientKind::Foe);
            e.detail = detail(DetailKind::Status, name);
            effects.push(e.set(Status::Unevaluated, Some(Reason::UnlockNotProven)));
        }
        // The front row's passives count once the team is known. The reviewed P4 teams leave them out.
        let front = source.position.filter(|_| source.kind == SourceKind::Character).map(|n| c.gear.front[n]).filter(|id| !id.is_empty());
        if let Some(id) = front {
            self.boosts(c, id, s, effects, &|domain, value, timing| Effect {
                stated: Some(Amount { value: value.into(), unit: Unit::Percent }), timing, certainty: Certainty::Stated, ..new(domain, RecipientKind::Party)
            });
        }
        let boost = if front.is_some() { 0 } else { s.family_passive };
        for (domain, value) in [(Domain::StartingChargeBar, s.starting_bar), (Domain::OmegaSkillBoost, boost)] {
            if value > 0 {
                let mut e = new(domain, RecipientKind::Party);
                e.stated = Some(Amount { value: value.into(), unit: Unit::Percent });
                effects.push(e.set(Status::Unsupported, Some(Reason::FrontLineNotCounted)));
            }
        }
        if let Some(grant) = &s.grant {
            let target = c.front.iter().position(|p| p.id == grant.target);
            for (domain, counts) in grant.gives() {
                let mut e = new(domain, RecipientKind::Named);
                e.recipients.members.extend(target.map(|n| Subject { kind: SourceKind::Character, position: Some(n) }));
                e.conditions = vec![condition(ConditionKind::Text, &grant.condition, ConditionState::Assumed)];
                let charge = domain != Domain::GuaranteedTripleAttack;
                effects.push(if !counts { e.set(Status::Unsupported, Some(Reason::NoRule)) }
                    else if charge && !c.ca { e.nothing(Reason::ChargeAttacksOff) }
                    else { usable(e, None).set(Status::Conditional, None) });
            }
        }
        for o in &s.observations {
            let mut e = new(Domain::ConfirmedDetail, RecipientKind::Unknown);
            e.detail = detail(DetailKind::Option, &o.label);
            e.stated = Some(Amount { value: o.value, unit: match o.unit.as_str() {
                "hits" => Unit::Hits, "damage" => Unit::Damage, "activations" => Unit::Activations, "use" => Unit::Uses, "buff" => Unit::Buffs, _ => Unit::Percent,
            } });
            e.credit = Some(Credit::Reported);
            e.conditions = vec![condition(ConditionKind::Text, &o.condition, ConditionState::Assumed)];
            effects.push(e.set(Status::Conditional, None));
        }
        if effects.len() == before {
            effects.push(effect(source, None, s.source.clone()).set(Status::Unevaluated, Some(Reason::NothingRead)));
        }
    }

    /// An effect for some races or one specialty, with the members it reaches in this team.
    fn reaching(&self, c: &Chosen, mut e: Effect, b: &Bonus) -> Effect {
        let (races, users) = (members_with(b, "race:"), members_with(b, "users:"));
        let members: Vec<_> = self.team(c.class, &c.front).iter().enumerate().filter(|(_, who)|
            (races.is_empty() || who.races.iter().any(|r| races.contains(&r.as_str()))) && (users.is_empty() || who.types.iter().any(|t| users.contains(&t.as_str()))))
            .map(|(n, _)| if n == 0 { Subject { kind: SourceKind::Class, position: None } } else { Subject { kind: SourceKind::Character, position: Some(n - 1) } }).collect();
        let met = !members.is_empty();
        for condition in e.conditions.iter_mut().filter(|c| matches!(c.kind, ConditionKind::Race | ConditionKind::Specialty)) {
            condition.state = if met { ConditionState::Met } else { ConditionState::NotMet };
        }
        e.recipients = Recipients { kind: RecipientKind::Named, members };
        if met { e } else { e.credit = None; e.nothing(Reason::NoRecipient) }
    }

    /// Selected options of a configured copy that sit next to the grid's totals.
    fn configured_effects(&self, c: &Chosen, source: &Source, configured: &progression::Configured) -> Vec<Effect> {
        let users = configured.dominion().map_or("", |d| d.0);
        let (mc, places) = self.users(users, c.class, &c.front);
        let mut members: Vec<_> = places.into_iter().map(|n| Subject { kind: SourceKind::Character, position: Some(n) }).collect();
        if mc { members.insert(0, Subject { kind: SourceKind::Class, position: None }); }
        // On a stated sword, everything in the first slot is for users of its type.
        let first = configured.skills.get(&format!("{users}_atk"));
        configured.effects.iter().filter(|(stat, _)| self.personal || !progression::GRID_STATS.contains(&stat.as_str())).map(|(stat, &value)| {
            let source = Source { ability: configured.skills.get(stat).cloned(), ..source.clone() };
            let own = configured.for_users(stat);
            let limited = own || (first.is_some() && source.ability.as_ref() == first);
            let mut b = bonus(stat, "other", value);
            // Only Ars has it, against the weaker element.
            if stat == "critical_rate" { b.condition = Some("advantage".into()); }
            let mut e = passive(source, &b, self.element, None, None);
            if !limited { return e; }
            let met = !members.is_empty();
            e.recipients = Recipients { kind: RecipientKind::Named, members: members.clone() };
            e.conditions.push(condition(ConditionKind::Specialty, users, if met { ConditionState::Met } else { ConditionState::NotMet }));
            if !met { e.nothing(Reason::NoRecipient) } else if own { e.counts(value) } else { e }
        }).collect()
    }

    /// Asks the evaluator for this team's rank again, without anything of one mechanic. What lost to
    /// a stronger effect goes too, or it would take over and hide what the mechanic does.
    fn influence(&self, c: &Chosen, weapons: &[&GridWeapon], ctx: &Context, log: &Log, kit: &Kit, removed: Domain) -> Influence {
        let rank = |gear: &Gear, kit: &Kit| {
            let mut front = c.front;
            for (p, t) in front.iter_mut().zip(&kit[1..]) { p.tools = *t; }
            self.rank(c.raid, c.class, &front, &Summary::new(front, kit[0]), self.paired(&front, kit[0], c.ca), gear, c.ca, c.plan)
        };
        let mut gear = c.gear.clone();
        let mut changed = kit.map(|t| without(t, removed));
        match removed {
            Domain::StartingChargeBar => gear.starting_bar = 0,
            Domain::ElementalAdvantage => gear.advantage = 0.,
            Domain::ChargeAttackDamage => gear.ca_weapon = false,
            Domain::SpecialtyAtk => {
                gear.dominion = gear.dominion.map(|(users, _, hp)| (users, 0., hp));
                gear.grid.limited.retain(|b| b.types.is_empty());
            }
            Domain::RaceAtk => gear.grid.limited.retain(|b| b.races.is_empty()),
            Domain::SpecialtyHp => gear.dominion = gear.dominion.map(|(users, atk, _)| (users, atk, 0.)),
            _ => if let Some(total) = log.totals.iter().map(|t| t.0).find(|t| domain(*t) == removed) {
                changed = *kit;
                let advantage = log.gate.as_ref().is_some_and(|g| g.fails("advantage").is_none());
                let kept = |b: &Bonus, what: Option<&Applied>| {
                    let own = match what { Some(Applied::Added(t, _)) => domain(*t), Some(Applied::Limited(..)) => limited(b), _ => named(&b.stat, &b.group) };
                    let mut b = (own != removed).then(|| b.clone())?;
                    // The foe's element stays a fact for everything else.
                    if total == Total::Elemental && advantage {
                        b.condition = b.condition.map(|c| c.split(';').filter(|p| *p != "advantage").collect::<Vec<_>>().join(";"));
                    }
                    Some(b)
                };
                let weapons: Vec<GridWeapon> = weapons.iter().enumerate().map(|(i, w)| GridWeapon {
                    bonuses: w.bonuses.iter().enumerate().filter_map(|(j, b)| kept(b, log.weapons.get(&(i, j)))).collect(),
                    ..(*w).clone()
                }).collect();
                let auras = ctx.auras.iter().enumerate().filter_map(|(i, b)| kept(b, log.auras.get(&i))).collect();
                let foe = ctx.foe.filter(|_| total != Total::Elemental);
                gear.grid = engine::evaluate(&weapons.iter().collect::<Vec<_>>(), &Context { auras, foe, ..ctx.clone() });
                gear.grid.hp = if total == Total::Hp { 0. } else { gear.grid.hp + self.extra_hp(&ctx.auras, gear.sub_hp) };
            },
        }
        match rank(&gear, &changed).filter(|_| has_attack(&gear.grid)) {
            None => Influence::Required,
            Some(after) if after != (c.strategy, c.rank) => Influence::Ranking,
            _ => Influence::None,
        }
    }

    /// The selected pieces, in the order of the result.
    fn pieces(&self, c: &Chosen) -> Vec<AssetCoverage> {
        let piece = |kind, position, id: &str, name: &str| AssetCoverage {
            kind, position, id: id.into(), name: name.into(), copy_uid: None, standing: None, coverage: Coverage::None, counts: Counts::default(), gaps: vec![],
        };
        let mut list = vec![piece(SourceKind::Class, None, &c.job.id, &c.class.name)];
        list[0].gaps.push(AssetGap::ClassPassivesNotListed);
        list.extend(c.front.iter().enumerate().map(|(i, p)| piece(SourceKind::Character, Some(i), p.id, &p.actor.name)));
        list.extend(c.reserve.iter().enumerate().filter(|(_, id)| !id.is_empty()).map(|(i, id)| piece(SourceKind::Reserve, Some(3 + i), id, &self.facts.actors[*id].name)));
        list.extend(c.gear.hand_and_subs.iter().enumerate().map(|(i, (copy, w))| AssetCoverage {
            copy_uid: (self.facts.interactions || self.personal).then(|| copy.uid.to_string()),
            gaps: super::worth::drawbacks(w).contains(&super::worth::Drawback::CopyDrawbackNotStated).then_some(AssetGap::CopyDrawbackNotStated).into_iter().collect(),
            ..piece(SourceKind::Weapon, Some(i), &copy.id, &w.name)
        }));
        list.extend((0..c.gear.summons.len()).map(|slot| {
            let s = self.summon_source(c, slot);
            piece(s.kind, s.position, &s.id, &s.name)
        }));
        list
    }
}

fn checks(c: &Chosen, summary: &Summary) -> Vec<Check> {
    let raid = c.raid;
    let mut list = Vec::new();
    let mut add = |kind, needed: Option<f64>, available: Option<f64>, unit, state, required, clause: Option<&String>| list.push(Check {
        kind, needed, available, unit, state, required, clause: clause.cloned(), effects: vec![],
        by: match kind {
            CheckKind::Guard => vec![Domain::Protection, Domain::PartyHealing],
            CheckKind::SkillHits | CheckKind::SkillHitsInOneTurn => vec![Domain::SkillHits],
            CheckKind::Debuffs | CheckKind::DebuffsInOneTurn => vec![Domain::Debuffs],
            CheckKind::DispelsInOneTurn => vec![Domain::Dispel],
            // The same choice `window_tool` makes.
            CheckKind::ChargeAttacksOrSkillsInOneTurn if c.strategy == Strategy::Charge => vec![
                Domain::PartyChargeBar, Domain::PartyChargeAttackDamage, Domain::OwnChargeAttackDamage, Domain::InstantCharge,
            ],
            CheckKind::NormalOrSkillHitsInOneTurn if c.strategy == Strategy::Normal => vec![
                Domain::PartyMultiattack, Domain::GuaranteedTripleAttack, Domain::MultiHitAttacks, Domain::PartyBonusDamage,
                Domain::OwnBonusDamage, Domain::BonusDamageOnTripleAttacks,
            ],
            CheckKind::ChargeAttacksOrSkillsInOneTurn | CheckKind::NormalOrSkillHitsInOneTurn => vec![Domain::SkillHits],
            _ => vec![],
        },
    });
    let tools = |needed: f64, available: f64| if available >= needed { CheckState::ToolsAvailable } else { CheckState::ToolsShort };
    if raid.party_pressure {
        // The search refuses a front line with neither, so there is always one here.
        let state = if summary.protection || summary.heal { CheckState::ToolsAvailable } else { CheckState::ToolsShort };
        add(CheckKind::Guard, None, None, None, state, true, None);
    }
    if let Some(w) = &raid.window {
        let (hits, dispels, debuffs) = (f64::from(summary.hits), f64::from(summary.dispels), summary.debuffs as f64);
        let (kind, available, unit) = match w.focus {
            Focus::SkillDamage => (CheckKind::SkillHitsInOneTurn, Some(hits), Some(Unit::Hits)),
            Focus::Debuff => (CheckKind::DebuffsInOneTurn, Some(debuffs), Some(Unit::Statuses)),
            Focus::Dispel => (CheckKind::DispelsInOneTurn, Some(dispels), Some(Unit::Skills)),
            // Either of two things meets these, and they have no common unit.
            Focus::ChargeOrSkill => (CheckKind::ChargeAttacksOrSkillsInOneTurn, None, None),
            Focus::NormalOrSkill => (CheckKind::NormalOrSkillHitsInOneTurn, None, None),
        };
        let needed = w.target.map(f64::from);
        // The search asked for at least one fitting tool.
        let state = match (needed, available) { (Some(n), Some(a)) => tools(n, a), _ => CheckState::ToolsAvailable };
        add(kind, needed, available, unit, state, true, Some(&w.clause));
    }
    if let Some(clause) = &raid.unverified_window {
        add(CheckKind::UnreadRequirement, None, None, None, CheckState::NotEvaluated, false, Some(clause));
    }
    if let Some(n) = raid.hits {
        add(CheckKind::SkillHits, Some(n.into()), Some(summary.hits.into()), Some(Unit::Hits), tools(n.into(), summary.hits.into()), false, None);
    }
    if let Some(n) = raid.debuffs {
        add(CheckKind::Debuffs, Some(n as f64), Some(summary.debuffs as f64), Some(Unit::Statuses), tools(n as f64, summary.debuffs as f64), false, None);
    }
    if let Some(n) = raid.ca_damage {
        let state = if c.ca { CheckState::NotEvaluated } else { CheckState::Unavailable };
        add(CheckKind::ChargeAttackDamage, Some(n as f64), None, Some(Unit::Damage), state, false, None);
    }
    if let Some(n) = raid.skill_reduction {
        add(CheckKind::SkillDamageReduced, Some(n.into()), None, Some(Unit::Percent), CheckState::RaidEffect, false, None);
    }
    if let (Some(family), Some(_)) = (&raid.family, raid.boost) {
        add(CheckKind::WeaponSkillBoost, None, Some(c.gear.family_count as f64), Some(Unit::Weapons), CheckState::RaidEffect, false, Some(family));
    }
    for risk in &raid.unmodelled {
        add(CheckKind::OtherRaidEffect, None, None, None, CheckState::NotEvaluated, false, Some(risk));
    }
    list
}

/// What the pack lists for characters and weapons beyond what reaches the evaluator.
#[derive(Default)]
pub struct Index {
    characters: HashMap<String, Vec<Listed>>,
    /// Skill name with one of its effects, or without any if none was read.
    weapons: HashMap<String, Vec<(String, Option<Bonus>)>>,
    /// What the text of each weapon's skills says, by skill name.
    texts: HashMap<String, HashMap<String, String>>,
}

struct Listed {
    pub(super) key: String,
    name: String,
    support: bool,
    charge_attack: bool,
    delayed: bool,
}

impl Index {
    /// Lists reviewed skills instead of the pack's.
    pub(super) fn replace(&mut self, weapon: &str, skills: Vec<(&str, Bonus)>) {
        self.weapons.insert(weapon.into(), skills.into_iter().map(|(name, b)| (name.to_string(), Some(b))).collect());
    }

    /// Puts reviewed effects in the place of the one skill the pack couldn't read.
    pub(super) fn fill(&mut self, weapon: &str, effects: &[Bonus]) {
        let Some(list) = self.weapons.get_mut(weapon) else { return };
        let Some(n) = list.iter().position(|(_, b)| b.is_none()) else { return };
        let name = list.remove(n).0;
        list.extend(effects.iter().map(|b| (name.clone(), Some(b.clone()))));
    }

    /// For the given items, or for all of them.
    pub(super) fn load(game: &Connection, only: Option<&[String]>) -> crate::Result<Self> {
        let mut index = Self::default();
        let ids: Vec<Option<&String>> = only.map_or(vec![None], |ids| ids.iter().map(Some).collect());
        // Support skill 0 is the placeholder for extended masteries.
        // One comparison per statement, so that a single item is looked up and not searched for.
        let of = |column: &str| if only.is_some() { format!("{column}=?1") } else { "?1 IS NULL".into() };
        let mut query = game.prepare(&format!("SELECT character_id,kind,ix,name,COALESCE(cooldown,'') FROM character_skills
            WHERE NOT (kind='support' AND ix=0) AND {} ORDER BY character_id,kind DESC,ix,variant", of("character_id")))?;
        for id in &ids {
            let mut rows = query.query([id])?;
            while let Some(r) = rows.next()? {
                let (id, kind): (String, String) = (r.get(0)?, r.get(1)?);
                let list = index.characters.entry(id.clone()).or_default();
                let charge_attack = kind == "ougi";
                let key = format!("{id}:{kind}:{}", r.get::<_, i64>(2)?);
                // The first row of a slot is the one the facts are made from.
                if list.iter().any(|l| l.key == key || (charge_attack && l.charge_attack)) { continue; }
                list.push(Listed {
                    key, name: r.get(3)?, support: kind == "support", charge_attack,
                    delayed: r.get::<_, String>(4)?.to_lowercase().contains("cooldown at start of battle"),
                });
            }
        }
        for id in &ids { index.read_weapons(game, id.map(String::as_str), None)?; }
        Ok(index)
    }

    /// The weapons as they are at a lower uncap, next to those at the highest.
    pub(super) fn add_stage(&mut self, game: &Connection, uncap: u32) -> crate::Result<()> { self.read_weapons(game, None, Some(uncap)) }

    pub(super) fn weapon_key(id: &str, uncap: Option<u32>) -> String { uncap.map_or(id.into(), |n| format!("{id}@{n}")) }

    fn read_weapons(&mut self, game: &Connection, only: Option<&str>, uncap: Option<u32>) -> crate::Result<()> {
        // The latest skill of each slot, as the evaluator takes them. Selectable slots replace theirs.
        let mut query = game.prepare(&format!("SELECT s.weapon_id,s.slot,s.name,e.stat,e.modifier_group,e.value_json,e.condition,w.max_uncap,s.description
            FROM weapon_skills s JOIN weapons w ON w.id=s.weapon_id LEFT JOIN effects e ON e.source_kind='weapon_skill'
            AND e.source_id=s.weapon_id||':'||s.slot||':'||s.unlock_level
            WHERE {} AND lower(COALESCE(s.icon,'')) NOT LIKE '%blank%'
            AND NOT EXISTS(SELECT 1 FROM weapon_skill_options o WHERE o.weapon_id=s.weapon_id AND o.ix=s.slot)
            AND s.unlock_level=(SELECT max(o.unlock_level) FROM weapon_skills o WHERE o.weapon_id=s.weapon_id AND o.slot=s.slot AND o.unlock_level<=?2)
            AND (?3 IS NULL OR w.max_uncap>?3 AND NOT EXISTS(SELECT 1 FROM weapon_skill_options c WHERE c.weapon_id=s.weapon_id AND c.ix=s.slot))
            ORDER BY s.weapon_id,s.slot,e.id", if only.is_some() { "s.weapon_id=?1" } else { "?1 IS NULL" }))?;
        {
            let mut rows = query.query(rusqlite::params![only, uncap.map_or(i64::MAX, engine::max_level), uncap])?;
            while let Some(r) = rows.next()? {
                let key = Self::weapon_key(&r.get::<_, String>(0)?, uncap);
                let level = engine::skill_level_for_uncap(match uncap { Some(n) => n, None => r.get(7)? });
                let b = match r.get::<_, Option<String>>(3)? {
                    Some(stat) => engine::bonus_from_json(&stat, &r.get::<_, String>(4)?, &r.get::<_, String>(5)?, level, r.get(6)?),
                    None => None,
                };
                let list: &mut Vec<(String, Option<Bonus>)> = self.weapons.entry(key.clone()).or_default();
                let name: String = r.get(2)?;
                if let Some(text) = r.get::<_, Option<String>>(8)? {
                    self.texts.entry(key).or_default().insert(name.clone(), text);
                }
                // What its text states comes with the first effect, unless the pack has it.
                if b.is_some() && !list.iter().any(|(n, _)| *n == name) {
                    for mut new in engine::penalties(r.get(8).ok().as_ref()) {
                        new.condition = r.get::<_, Option<String>>(6)?.and_then(|c| c.split(';').find(|p| p.starts_with("element:")).map(str::to_string));
                        list.push((name.clone(), Some(new)));
                    }
                    let ex = b.as_ref().and_then(|b| engine::ex_atk(r.get(8).ok().as_ref(), b));
                    list.extend(ex.map(|b| (name.clone(), Some(b))));
                }
                if let Some(b) = b.as_ref().filter(|b| b.value < 0.) {
                    list.retain(|(n, old)| *n != name || !old.as_ref().is_some_and(|o| o.stat == b.stat && o.group == "other" && o.value < 0.));
                }
                list.push((name, b));
            }
        }
        Ok(())
    }
}

impl Evaluation {
    /// Names the skills of a weapon whose reviewed values at this skill level are known.
    pub(super) fn name_skills(&mut self, position: usize, skills: &[(&str, Bonus)]) {
        let mut left: Vec<_> = skills.iter().collect();
        for e in self.effects.iter_mut().filter(|e| e.source.kind == SourceKind::Weapon && e.source.position == Some(position)) {
            let found = left.iter().position(|(_, b)| e.key == format!("{}:{}", b.stat, b.group) && e.stated.map(|s| s.value) == Some(b.value));
            if let Some(n) = found { e.source.ability = Some(left.remove(n).0.to_string()); }
        }
    }

    /// Names weapon skills, and lists what the pack has for these pieces that never reached the
    /// evaluator. `withheld` are abilities a copy's state doesn't grant. `lower` has the uncap of
    /// weapons below their highest, by position.
    pub(super) fn complete(&mut self, index: &Index, element: Element, withheld: &BTreeMap<String, Vec<(String, AbilityGap)>>, lower: &BTreeMap<usize, u32>) {
        for piece in &self.assets {
            let source = |ability: &str| Source {
                kind: piece.kind, position: piece.position, id: piece.id.clone(), name: piece.name.clone(), ability: Some(ability.into()),
            };
            match piece.kind {
                SourceKind::Weapon => {
                    let key = Index::weapon_key(&piece.id, piece.position.and_then(|n| lower.get(&n)).copied());
                    let Some(listed) = index.weapons.get(&key) else { continue };
                    if self.effects.iter().any(|e| (e.source.kind, e.source.position) == (piece.kind, piece.position) && e.key.starts_with("configured:")) { continue; }
                    let texts = index.texts.get(&key);
                    let mut named = vec![false; listed.len()];
                    for e in self.effects.iter_mut().filter(|e| (e.source.kind, e.source.position) == (piece.kind, piece.position) && e.source.ability.is_none()) {
                        let same: Vec<_> = listed.iter().enumerate().filter(|(n, (_, b))| !named[*n] && b.as_ref().is_some_and(|b|
                            engine::applies_to_element(b, element) && e.key == format!("{}:{}", b.stat, b.group))).collect();
                        // A copy with a lower skill level has another value, and then only one skill can be meant.
                        let equal = |b: &Option<Bonus>| b.as_ref().map(|b| b.value) == e.stated.map(|s| s.value);
                        // Two skills can give the same amount, and only one of them has a cost.
                        let found = same.iter().find(|(_, (name, b))| equal(b) && same_limits(e, b, texts.and_then(|t| t.get(name))))
                            .or_else(|| same.iter().find(|(_, (_, b))| equal(b)))
                            .or_else(|| same.first().filter(|_| same.len() == 1));
                        if let Some((n, (name, _))) = found {
                            named[*n] = true;
                            e.source.ability = Some(name.clone());
                        }
                    }
                    for (name, b) in listed {
                        self.effects.push(match b {
                            None => effect(source(name), None, "").set(Status::Unevaluated, Some(Reason::NothingRead)),
                            // A second skill for another element. The evaluator isn't even given these.
                            Some(b) if !engine::applies_to_element(b, element) => passive(source(name), b, element, None, Some(Applied::Off(Off::Element))),
                            Some(_) => continue,
                        });
                    }
                }
                SourceKind::Character | SourceKind::Reserve => {
                    let known = |key: &str| self.effects.iter().any(|e| e.key == key && e.source.position == piece.position && e.source.kind == piece.kind);
                    let gaps = withheld.get(&piece.id);
                    let new: Vec<_> = index.characters.get(&piece.id).into_iter().flatten()
                        // Out of the front line only support skills can do anything.
                        .filter(|l| (piece.kind == SourceKind::Character || l.support) && !known(&l.key))
                        .map(|l| {
                            let gap = gaps.and_then(|g| g.iter().find(|(key, _)| *key == l.key)).map(|g| g.1);
                            let mut e = effect(source(&l.name), None, l.key.clone());
                            e.timing = if l.support { Timing::Passive } else if l.charge_attack { Timing::Unknown } else { Timing::SkillUse };
                            match gap {
                                Some(AbilityGap::Locked(level)) => {
                                    e.conditions = vec![Condition { unit: None, ..threshold(ConditionKind::Level, Operator::AtLeast, level.into(), ConditionState::NotMet) }];
                                    e.set(Status::Inactive, Some(Reason::NotUnlocked))
                                }
                                Some(AbilityGap::UnlockNotProven) => e.set(Status::Unevaluated, Some(Reason::UnlockNotProven)),
                                Some(AbilityGap::Ambiguous) => e.set(Status::Unevaluated, Some(Reason::AmbiguousSource)),
                                None if l.delayed => e.set(Status::Unevaluated, Some(Reason::DelayedAtStart)),
                                None => e.set(Status::Unevaluated, Some(Reason::NothingRead)),
                            }
                        }).collect();
                    self.effects.extend(new);
                }
                _ => {}
            }
        }
        self.summarize();
    }

    /// Adds what the aura text of a summon has beyond the credited effects.
    pub(super) fn add_aura(&mut self, slot: usize, aura: &Aura, element: Element, plan: Option<Plan>) {
        let Some(piece) = self.assets.iter_mut().find(|a| a.position == Some(slot)
            && matches!(a.kind, SourceKind::MainSummon | SourceKind::SupportSummon | SourceKind::SubSummon)) else { return };
        let source = Source { kind: piece.kind, position: piece.position, id: piece.id.clone(), name: piece.name.clone(), ability: None };
        for b in &aura.withheld {
            let mut e = passive(source.clone(), b, element, None, None).set(Status::Unevaluated, Some(Reason::UnclearText));
            e.certainty = Certainty::Unverified;
            // What it applies to is exactly what isn't clear.
            e.recipients = recipients(RecipientKind::Unknown);
            e.conditions.clear();
            self.effects.push(e);
        }
        if let Some(wings) = aura.wings {
            let at_start = wings == Wings::Main;
            let source = Source { ability: Some("Wings of Promise".into()), ..source.clone() };
            let mut e = effect(source, Some(Domain::DamageAmplified), "wings_of_promise");
            e.stated = Some(Amount { value: 10., unit: Unit::Percent });
            e.recipients = recipients(RecipientKind::Party);
            e.certainty = Certainty::Stated;
            e.timing = if at_start { Timing::BattleStart } else { Timing::Unknown };
            e.conditions.push(condition(ConditionKind::Text, wings.trigger(), if at_start { ConditionState::Met } else { ConditionState::Unverified }));
            e.conditions.push(condition(ConditionKind::Text, "Applies at 12 Wings. Wings are lost if MC is knocked out.", ConditionState::Unverified));
            self.effects.push(e.set(Status::Conditional, Some(Reason::DependsOnBattle)));
        }
        let trance = aura.trance.zip(plan).filter(|_| slot != 1);
        if let Some((trance, plan)) = trance {
            let gate = trance.gate(plan);
            let (state, status, reason, timing) = match gate {
                TranceGate::BattleStart => (ConditionState::Met, Status::Unsupported, Reason::MainCharacterOnly, Timing::BattleStart),
                TranceGate::ChargeAttacksOff => (ConditionState::NotMet, Status::Inactive, Reason::ChargeAttacksOff, Timing::Unknown),
                TranceGate::AfterChargeAttacks => (ConditionState::Unverified, Status::Conditional, Reason::DependsOnBattle, Timing::Unknown),
            };
            let source = Source { ability: Some("Trance".into()), ..source.clone() };
            let mut e = effect(source, Some(Domain::Other), "trance");
            e.recipients = Recipients { kind: RecipientKind::Own, members: vec![Subject { kind: SourceKind::Class, position: None }] };
            e.timing = timing;
            e.certainty = Certainty::Stated;
            e.conditions.push(condition(ConditionKind::Text, gate.description(), state));
            self.effects.push(e.set(status, Some(reason)));
        }
        match aura.text {
            AuraText::Unread if trance.is_some() => {},
            AuraText::Unread => self.effects.push(effect(source, None, "").set(Status::Unevaluated, Some(Reason::NothingRead))),
            AuraText::NotListed => piece.gaps.push(if slot < 2 { AssetGap::AuraNotListed } else { AssetGap::SubAuraNotListed }),
            AuraText::Read => {}
        }
        self.summarize();
    }

    /// Marks counted auras whose text doesn't plainly support them. Only the wiki sample counts these.
    pub(super) fn review_aura(&mut self, slot: usize, aura: &Aura) {
        for e in self.effects.iter_mut().filter(|e| e.source.position == Some(slot)
            && matches!(e.source.kind, SourceKind::MainSummon | SourceKind::SupportSummon | SourceKind::SubSummon)) {
            if aura.withheld.iter().any(|b| e.key == format!("{}:{}", b.stat, b.group) && e.stated.is_some_and(|s| s.value == b.value)) {
                e.certainty = Certainty::Unverified;
                e.reason = e.reason.or(Some(Reason::UnclearText));
            }
        }
        self.add_aura(slot, &Aura { text: aura.text, effects: vec![], withheld: vec![], wings: None, trance: None }, Element::Any, None);
    }

    /// Adds which copy it is, how its state is known, and what its profile leaves out.
    pub(super) fn add_limits(&mut self, kinds: &[SourceKind], position: usize, uid: i64, standing: Standing, limits: &[Limit]) {
        let Some(piece) = self.assets.iter_mut().find(|a| a.position == Some(position) && kinds.contains(&a.kind)) else { return };
        (piece.copy_uid, piece.standing) = (Some(uid.to_string()), Some(standing));
        piece.gaps.extend(limits.iter().filter_map(|l| match l {
            Limit::TranscendenceUnknown => Some(AssetGap::TranscendenceNotRecorded),
            Limit::TranscendenceLeftOut => Some(AssetGap::TranscendenceLeftOut),
            Limit::AnkletSkillLeftOut => Some(AssetGap::AnkletSkillLeftOut),
            Limit::SkillLeftOut => Some(AssetGap::SkillLeftOut),
            Limit::PlusMarksNotModelled => Some(AssetGap::PlusMarksNotEvaluated),
            Limit::AwakeningNotModelled => Some(AssetGap::AwakeningNotEvaluated),
            Limit::ExtrasNotModelled => Some(AssetGap::ExtrasNotEvaluated),
            // These say how something is known. They leave nothing of this copy out.
            Limit::TranscendenceNotSupported | Limit::LevelNotStated | Limit::SkillsAssumed => None,
        }));
        self.summarize();
    }

    /// Names the effects that count instead of others, and those behind each check.
    fn link(&mut self) {
        let used = |e: &Effect| matches!(e.credit, Some(Credit::Amount | Credit::Presence));
        // Copies of one skill, or skills that count the same weapons.
        let same = |a: &Effect, b: &Effect| {
            let of = |e: &Effect| e.conditions.iter().filter(|c| matches!(c.kind, ConditionKind::SameSkillOnce | ConditionKind::WeaponType
                | ConditionKind::SkillFamily)).map(|c| (c.kind, c.subject.clone())).collect::<Vec<_>>();
            let stat = |e: &Effect| e.key.trim_start_matches("configured:").split(':').next().map(str::to_string);
            stat(a) == stat(b) && of(a) == of(b)
        };
        let links: Vec<Vec<usize>> = self.effects.iter().map(|e| {
            if !matches!(e.reason, Some(Reason::StrongerSameKind | Reason::StackingNotEstablished
                | Reason::SideNotPublished | Reason::StackingNotEvaluated | Reason::SameStatusCountedOnce)) { return vec![]; }
            self.effects.iter().filter(|w| used(w) && w.domain == e.domain && w.detail == e.detail && w.source.kind.group() == e.source.kind.group()
                && (!matches!(e.reason, Some(Reason::StrongerSameKind | Reason::StackingNotEvaluated)) || same(w, e))).map(|w| w.id).collect()
        }).collect();
        for (e, link) in self.effects.iter_mut().zip(links) { e.outranked_by = link; }
        for check in &mut self.checks {
            check.effects = self.effects.iter().filter(|e| if check.kind == CheckKind::WeaponSkillBoost { e.source.kind == SourceKind::Encounter }
                else { used(e) && e.domain.is_some_and(|d| check.by.contains(&d)) }).map(|e| e.id).collect();
        }
    }

    /// Brings order, counts and coverage in line with the effects.
    fn summarize(&mut self) {
        self.effects.sort_by(|a, b| (a.source.kind, a.source.position).cmp(&(b.source.kind, b.source.position)).then_with(|| {
            // The catalog gives weapon skills in no fixed order. Everything else keeps its own.
            if a.source.kind != SourceKind::Weapon { return std::cmp::Ordering::Equal; }
            let value = |e: &Effect| e.stated.map_or(0., |s| s.value);
            (&a.source.ability, &a.key).cmp(&(&b.source.ability, &b.key)).then(value(a).total_cmp(&value(b)))
        }));
        for (n, e) in self.effects.iter_mut().enumerate() { e.id = n; }
        self.link();
        for piece in &mut self.assets {
            let own = self.effects.iter().filter(|e| (e.source.kind, e.source.position) == (piece.kind, piece.position));
            let gaps = piece.gaps.iter().filter(|g| **g != AssetGap::SubAuraNotListed).count();
            (piece.counts, piece.coverage) = cover(own, gaps);
        }
        let mut known: BTreeSet<_> = self.domains.iter().map(|d| d.domain).collect();
        // Boosts to odious skills have no rule, and that is worth saying without any such skill too.
        for domain in self.effects.iter().filter_map(|e| e.domain).chain([Domain::OdiousSkillBoost]) {
            if known.insert(domain) {
                let influence = self.effects.iter().filter(|e| e.domain == Some(domain)).map(|e| e.influence).min().unwrap_or(Influence::None);
                self.domains.push(DomainCoverage { influence, ..DomainCoverage::new(domain, None) });
            }
        }
        for d in &mut self.domains {
            let own = || self.effects.iter().filter(|e| e.domain == Some(d.domain));
            (d.counts, d.coverage) = cover(own(), 0);
            // Nothing evaluated and nothing given: a 0 would only stand for what isn't known.
            let number = d.number.filter(|(base, sum, ..)| *base != 0. || *sum != 0. || own().next().is_none() || own().any(|e| e.counted.is_some()));
            (d.base, d.before_limit, d.total) = (number.map(|n| n.0), number.map(|n| n.1), number.map(|n| n.2));
            d.unit = number.map(|n| n.3);
            d.over_limit = number.map(|(_, sum, value, _)| (sum - value).max(0.));
            d.reason = None;
            d.certainty = if number.is_none() { Certainty::Unverified } else {
                own().filter(|e| e.credit == Some(Credit::Amount)).map(|e| e.certainty).fold(certainty(d.domain), Ord::max)
            };
            // The base rates are evaluated, whatever comes on top.
            if number.is_some() && d.coverage == Coverage::None { d.coverage = Coverage::Partial; }
            if number.is_none() {
                let used = own().any(|e| e.credit.is_some());
                d.reason = if used { Some(Reason::AmountNotEvaluated) } else { own().find_map(|e| e.reason).or(Some(Reason::NoRule)) };
                if own().next().is_none() { d.coverage = Coverage::None; }
            }
        }
        self.domains.sort_by_key(|d| d.domain);
        let gaps = self.assets.iter().flat_map(|a| &a.gaps).filter(|g| **g != AssetGap::SubAuraNotListed).count();
        (self.counts, self.coverage) = cover(self.effects.iter(), gaps);
        self.unassigned = self.effects.iter().filter(|e| e.domain.is_none()).count();
    }
}
