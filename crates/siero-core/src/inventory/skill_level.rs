//! Game-legal manual skill-level observations. Team evaluation has its own supported values.
use super::*;

// Reviewed membership from the Omega and Omega Rebirth lists (r787792 and r596933),
// Dark Opus (r1062791), and the Four Symbols event's named SP examples. Curves, rarity,
// or a series name alone do not establish whether a weapon has an editable numeric field.
const OMEGA_3: [&str; 18] = [
    "1030000400", "1030000500", "1030002300", "1030100600", "1030100800",
    "1030200500", "1030202000", "1030300600", "1030300700", "1030301100",
    "1030301300", "1030400400", "1030401500", "1030500500", "1030500600",
    "1030501500", "1030600500", "1030600700",
];

const OMEGA_5: [&str; 24] = [
    "1040002200", "1040007200", "1040101400", "1040101500", "1040201500",
    "1040201900", "1040205100", "1040300900", "1040301100", "1040301400",
    "1040401400", "1040401500", "1040405900", "1040500500", "1040500600",
    "1040502600", "1040600500", "1040600700", "1040604300", "1040700600",
    "1040700700", "1040800000", "1040800100", "1040902700",
];

const REBIRTH: [&str; 18] = [
    "1040026100", "1040026300", "1040119200", "1040119500", "1040119700",
    "1040219100", "1040317400", "1040318100", "1040423100", "1040516800",
    "1040516900", "1040618800", "1040619000", "1040713400", "1040816500",
    "1040916200", "1040916300", "1040916500",
];

const DARK_OPUS: [&str; 12] = [
    "1040017000", "1040017100", "1040212500", "1040212600", "1040310600",
    "1040310700", "1040415000", "1040415100", "1040809400", "1040809500",
    "1040911000", "1040911100",
];

const SP: [&str; 2] = [
    "1040206900", "1040802300",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillLevelUnknown {
    ItemNotReviewed,
    StageNotConfirmed,
    StageNotReviewed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SkillLevelPolicy {
    Numeric { min: i64, max: i64 },
    /// An intrinsic SP marker. It has no numeric level to edit.
    Sp,
    Unknown { reason: SkillLevelUnknown },
}

impl SkillLevelPolicy {
    pub(super) fn read(item: Option<&CatalogItem>, stage: Progression, unverified: &[Field]) -> Self {
        use SkillLevelUnknown::*;
        let unknown = |reason| Self::Unknown { reason };
        let Some(item) = item else { return unknown(ItemNotReviewed); };
        let id = item.id.as_str();
        let opus = DARK_OPUS.contains(&id);
        let (series, catalog_max) = if opus { ("dark opus", 6) }
            else if OMEGA_3.contains(&id) { ("omega", 3) }
            else if OMEGA_5.contains(&id) { ("omega", 5) }
            else if REBIRTH.contains(&id) { ("omega rebirth", 4) }
            else if SP.contains(&id) { ("beast", 3) }
            else { return unknown(ItemNotReviewed); };
        if item.series.as_deref() != Some(series) || item.max_uncap != catalog_max {
            return unknown(ItemNotReviewed);
        }
        if SP.contains(&id) { return Self::Sp; }
        let Some(stars) = stage.uncap.filter(|_| !unverified.contains(&Field::Uncap)) else {
            return unknown(StageNotConfirmed);
        };
        let first = if opus { 3 } else { 0 };
        if !(first..=catalog_max.min(5)).contains(&stars) {
            return unknown(StageNotReviewed);
        }
        let max = if opus && stars == 5 {
            if unverified.contains(&Field::Transcendence) { return unknown(StageNotConfirmed); }
            match stage.transcendence {
                Some(Transcendence::None) => 20,
                Some(Transcendence::Stage(5)) => 25,
                None | Some(Transcendence::Started) => return unknown(StageNotConfirmed),
                Some(Transcendence::Stage(_)) => return unknown(StageNotReviewed),
            }
        } else if !matches!(stage.transcendence, None | Some(Transcendence::None)) {
            return unknown(StageNotReviewed);
        } else {
            match stars { 0..=3 => 10, 4 => 15, _ => 20 }
        };
        Self::Numeric { min: 1, max }
    }

    pub(super) fn permits(self, value: SkillLevel) -> bool {
        match (self, value) {
            (Self::Numeric { min, max }, SkillLevel::Level(n)) => (min..=max).contains(&n),
            (Self::Sp, SkillLevel::Sp) => true,
            _ => false,
        }
    }
}
