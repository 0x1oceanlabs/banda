//! What a host is called and drawn by, the same in every window that
//! shows it: a short name and one icon (ADR 0095). The host names itself,
//! in its own `machine.toml` (ADR 0081, decision 12: a file of the
//! host's), else as Banda found it; the engine says it in its `welcome`,
//! and again on the `machine.named` stream whenever it changes.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

/// The longest a host's name is, in characters.
pub const NAME_MOST: usize = 16;

/// A host's name and icon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Named {
    /// Up to 16 characters, never empty.
    pub name: String,
    pub icon: MachineIcon,
}

/// Whether `c` does not show as itself in a line of text: a control, a
/// line or paragraph separator, a format character, as those that turn
/// the text's direction, or one a screen shows nothing for (Unicode's
/// `Cf` and `Default_Ignorable_Code_Point`: the characters of no width,
/// the variation selectors, the fillers, the tags). What is shown to a
/// Person and then trusted, as a name or a shell's line, has none.
pub fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{00AD}' | '\u{034F}' | '\u{0600}'..='\u{0605}' | '\u{061C}'
            | '\u{06DD}' | '\u{070F}' | '\u{0890}'..='\u{0891}' | '\u{08E2}'
            | '\u{115F}'..='\u{1160}' | '\u{17B4}'..='\u{17B5}' | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
            | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFFB}' | '\u{110BD}' | '\u{110CD}'
            | '\u{13430}'..='\u{1343F}' | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}' | '\u{E0000}'..='\u{E0FFF}')
}

/// A machine's name as a window cleans one it draws (ADR 0095, decision 2;
/// `cleanText` in `client/ui`): no control, format, line or paragraph
/// separator characters, at most [`NAME_MOST`] characters, trimmed.
pub fn clean_name(said: &str) -> String {
    let name: String = said
        .chars()
        .filter(|&c| !hidden(c))
        .take(NAME_MOST)
        .collect();
    name.trim().to_owned()
}

/// `named` as a `welcome` says it, read by a client that may be older
/// than the engine: an icon it has not reads as `desktop`, and what it
/// cannot read at all as none, so a newer engine's icon never stops it
/// connecting, as `banda mcp` does again after an update. `machine.toml`
/// holds to the icons Banda has.
pub(crate) fn lenient<'de, D: Deserializer<'de>>(said: D) -> Result<Option<Named>, D::Error> {
    #[derive(Deserialize)]
    struct Said {
        name: String,
        icon: serde_json::Value,
    }
    let said = Option::<serde_json::Value>::deserialize(said)?;
    let said = said.and_then(|said| serde_json::from_value::<Said>(said).ok());
    Ok(said.map(|said| Named {
        name: said.name,
        icon: serde_json::from_value(said.icon).unwrap_or(MachineIcon::Desktop),
    }))
}

/// The icons a host may take, each one of Lucide's, drawn in the text's
/// colour (ADR 0095, decision 1): ten devices, and the signs, which say
/// nothing of the host and tell two of a kind apart (#4878). None of them
/// is drawn like an account's emblem (ADR 0093), and no colour sets one
/// machine apart: colour is the account's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum MachineIcon {
    /// A laptop: Lucide's `laptop`.
    Laptop,
    /// A desktop, a Mac mini, an iMac: `monitor`.
    Desktop,
    /// A tower: `pc-case`.
    Tower,
    /// A server: `server`.
    Server,
    /// A database's server: `database`.
    Database,
    /// A NAS: `hard-drive`.
    Storage,
    /// A router, a Raspberry Pi: `router`.
    Router,
    /// A VM, a cloud host: `monitor-cloud`.
    Vm,
    /// A phone: `smartphone`.
    Phone,
    /// A tablet: `tablet`.
    Tablet,
    /// An anchor, a sign: `anchor`.
    Anchor,
    /// A sailboat, a sign: `sailboat`.
    Sailboat,
    /// A rocket, a sign: `rocket`.
    Rocket,
    /// A plane, a sign: `plane`.
    Plane,
    /// A bike, a sign: `bike`.
    Bike,
    /// A tent, a sign: `tent`.
    Tent,
    /// A mountain, a sign: `mountain`.
    Mountain,
    /// A pine, a sign: `tree-pine`.
    Pine,
    /// A palm, a sign: `tree-palm`.
    Palm,
    /// A leaf, a sign: `leaf`.
    Leaf,
    /// A flower, a sign: `flower`.
    Flower,
    /// A clover, a sign: `clover`.
    Clover,
    /// A cherry, a sign: `cherry`.
    Cherry,
    /// An apple, a sign: `apple`.
    Apple,
    /// A flame, a sign: `flame`.
    Flame,
    /// A snowflake, a sign: `snowflake`.
    Snowflake,
    /// An umbrella, a sign: `umbrella`.
    Umbrella,
    /// A cat, a sign: `cat`.
    Cat,
    /// A dog, a sign: `dog`.
    Dog,
    /// A bird, a sign: `bird`.
    Bird,
    /// A fish, a sign: `fish`.
    Fish,
    /// A rabbit, a sign: `rabbit`.
    Rabbit,
    /// A turtle, a sign: `turtle`.
    Turtle,
    /// A ghost, a sign: `ghost`.
    Ghost,
    /// A guitar, a sign: `guitar`.
    Guitar,
    /// A heart, a sign: `heart`.
    Heart,
    /// A spade, a sign: `spade`.
    Spade,
    /// A gem, a sign: `gem`.
    Gem,
    /// A feather, a sign: `feather`.
    Feather,
    /// A castle, a sign: `castle`.
    Castle,
}
