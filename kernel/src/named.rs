//! What a host is called and drawn by, the same in every window that
//! shows it: a short name and one icon (ADR 0095). The host names itself,
//! in its own `machine.toml` (ADR 0081, decision 12: a file of the
//! host's), else as Banda found it; the engine says it in its `welcome`,
//! and again on the `machine.named` stream whenever it changes.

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
    #[serde(flatten)]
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
/// than the engine: an icon it cannot read is `desktop`, and what it
/// cannot read at all is none, so a newer engine's icon never stops it
/// connecting, as `banda mcp` does again after an update.
pub(crate) fn lenient<'de, D: Deserializer<'de>>(said: D) -> Result<Option<Named>, D::Error> {
    let Some(value) = Option::<serde_json::Value>::deserialize(said)? else {
        return Ok(None);
    };
    Ok(value["name"]
        .as_str()
        .filter(|_| value.get("icon").is_some())
        .map(|name| Named {
            name: name.to_owned(),
            icon: MachineIcon::deserialize(&value).unwrap_or_default(),
        }))
}

/// The ten words every version understands (ADR 0095).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
enum DeviceIcon {
    Laptop,
    #[default]
    Desktop,
    Tower,
    Server,
    Database,
    Storage,
    Router,
    Vm,
    Phone,
    Tablet,
}

/// The wire keeps the ten original values of `icon`. A new drawing
/// travels alongside `desktop`, so Stable still reads the whole answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MachineIcon {
    icon: DeviceIcon,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    lucide: Option<LucideName>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(try_from = "String")]
#[ts(export, rename = "MachineIcon", type = "string")]
struct LucideName(String);

impl TryFrom<String> for LucideName {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        if lucide(&name) {
            Ok(Self(name))
        } else {
            Err("an icon is a Lucide name, as sailboat")
        }
    }
}

impl TryFrom<String> for MachineIcon {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        use serde::de::value::{Error, StrDeserializer};
        match DeviceIcon::deserialize(StrDeserializer::<Error>::new(&name)) {
            Ok(icon) => Ok(Self { icon, lucide: None }),
            Err(_) => Ok(Self {
                icon: DeviceIcon::Desktop,
                lucide: Some(name.try_into()?),
            }),
        }
    }
}

impl From<&'static str> for MachineIcon {
    fn from(name: &'static str) -> Self {
        Self::try_from(name.to_owned()).expect("a built-in icon")
    }
}

/// Whether `name` has the form of a Lucide icon's, as `pen-line`.
pub(crate) fn lucide(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && (name.bytes()).all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stable_reads_every_name_and_new_windows_get_the_drawing_too() {
        for word in [
            "laptop",
            "desktop",
            "tower",
            "server",
            "database",
            "storage",
            "router",
            "vm",
            "phone",
            "tablet",
            "tree-pine",
        ] {
            let named = Named {
                name: "arc".into(),
                icon: word.into(),
            };
            let value = serde_json::to_value(&named).unwrap();
            let expected = if word == "tree-pine" {
                json!({"name":"arc","icon":"desktop","lucide":word})
            } else {
                json!({"name":"arc","icon":word})
            };
            assert_eq!(value, expected);
            assert_eq!(serde_json::from_value::<Named>(value).unwrap(), named);
        }
    }
}
