//! Which summons a friend can lend. The catalog doesn't say, so this is a reviewed list.
//!
//! The game doesn't let players set some summons as support. gbf.wiki says so on the page of each
//! one ("Can't be set as support/friend summons") and nowhere as a list or a rule: neither a series
//! nor an aura tells. Data Engineering read the pages on 2026-12-25. It says nothing about owned
//! summons, which can be main, sub or aura summons all the same.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lending {
    /// Its page states no restriction, or a recorded team borrowed it.
    Checked,
    /// Nobody read its page. That isn't a sign of a restriction.
    NotChecked,
    /// Its page says that it can't be support.
    Never,
}

pub(super) const NEVER: [(&str, &str); 9] = [
    ("2040392000", "Tsuchinoko"),
    ("2040408000", "Beelzebub"),
    ("2040417000", "Yatima"),
    ("2040425000", "Triple Zero"),
    ("2040429000", "Beelzebub"),
    ("2040433000", "Orologia"),
    ("2040437000", "Bastet"),
    ("2040448000", "Versusia"),
    ("2040458000", "The Supreme Conqueror"),
];

pub(super) const CHECKED: [(&str, &str); 57] = [
    ("2040003000", "Bahamut"),
    ("2040020000", "Tiamat Omega"),
    ("2040027000", "Yggdrasil Omega"),
    ("2040028000", "Leviathan Omega"),
    ("2040034000", "Colossus Omega"),
    ("2040046000", "Celeste Omega"),
    ("2040047000", "Luminiera Omega"),
    ("2040056000", "Lucifer"),
    ("2040065000", "Grand Order"),
    ("2040080000", "Zeus"),
    ("2040084000", "Titan"),
    ("2040090000", "Hades"),
    ("2040094000", "Agni"),
    ("2040098000", "Zephyrus"),
    ("2040100000", "Varuna"),
    ("2040114000", "Kaguya"),
    ("2040157000", "Huanglong"),
    ("2040158000", "Qilin"),
    ("2040160000", "Ca Ong"),
    ("2040199000", "Seraphim Cradle"),
    ("2040203000", "Uriel"),
    ("2040205000", "Godsworn Alexiel"),
    ("2040237000", "The Hanged Man"),
    ("2040244000", "The Sun"),
    ("2040261000", "Grimnir"),
    ("2040274000", "Demi Hades"),
    ("2040293000", "Macula Marius"),
    ("2040323000", "Marduk, Battlefield Reaper"),
    ("2040330000", "Metatron"),
    ("2040333000", "Yggdrasil (Summer)"),
    ("2040335000", "Satyr"),
    ("2040336000", "Rose Queen"),
    ("2040347000", "Belial"),
    ("2040352000", "Nyarlathotep"),
    ("2040369000", "Athena"),
    ("2040374000", "Freyr"),
    ("2040375000", "Kaguya"),
    ("2040385000", "Zirnitra"),
    ("2040388000", "Sariel"),
    ("2040402000", "Tiamat"),
    ("2040403000", "Mandrake"),
    ("2040411000", "Belial"),
    ("2040412000", "Sleepyhead"),
    ("2040418000", "Fediel"),
    ("2040420000", "Cerberus"),
    ("2040423000", "Tyrannosaurus"),
    ("2040428000", "Mars"),
    ("2040443000", "Cassiopeia"),
    ("2040446000", "Belmervolk"),
    ("2040447000", "Nihuyvintae"),
    ("2040451000", "Narophirmidas"),
    ("2040452000", "Macutanmacar"),
    ("2040453000", "Papahlukruva"),
    ("2040454000", "Zamalvoch"),
    ("2040456000", "Alex Louis Armstrong"),
    ("2040461000", "Ms. Tart Man"),
    ("2040463000", "Poppet Hareloom"),
];

/// "Only one copy of either Beelzebub or The Supreme Conqueror can be equipped in a grid." The
/// catalog gives both the same ATK and auras. No other summon can be in a team twice, because the
/// search takes each one once.
pub(super) const RIVALS: [&str; 2] = ["2040408000", "2040458000"];

pub fn lending(id: &str) -> Lending {
    let among = |list: &[(&str, &str)]| list.iter().any(|s| s.0 == id);
    // The summons of the test catalogs are "s1" and so on.
    let made_up = cfg!(test) && id.starts_with('s');
    if among(&NEVER) { Lending::Never } else if among(&CHECKED) || made_up { Lending::Checked } else { Lending::NotChecked }
}
