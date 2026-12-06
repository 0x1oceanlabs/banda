//! Who looks at this machine's screen (ADR 0155, decision 5): the
//! Person's `~/.config/banda/screen.toml`, over Banda's defaults, by
//! which every Agent may. The engine reads the file at each call
//! ([`read`]), so a change counts at once.

use banda_look::OneFile;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::Path;
use ts_rs::TS;

/// The file as Banda writes it first, every default named.
pub const TEMPLATE: &str = include_str!("../screen.toml");

/// What Agents may do with the screen.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct AgentsSettings {
    /// Whether Agents may take a picture of this machine's screen.
    /// Everything on the screen is in it. Turning this off refuses new
    /// calls, including from Tasks already open. On when left out.
    #[schemars(title = "Agents look at the screen", extend("x-person" = true))]
    pub enabled: Option<bool>,
}

/// Who looks at this machine's screen. Every key is optional.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ScreenSettings {
    /// What Agents may do with the screen.
    pub agents: Option<AgentsSettings>,
}

/// Who looks at the screen, every key resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "screen/")]
pub struct Looks {
    /// Whether Agents may take a picture of the screen.
    pub agents: bool,
}

impl OneFile for ScreenSettings {
    const NAME: &'static str = "screen.toml";
    const TEMPLATE: &'static str = TEMPLATE;
    type Resolved = Looks;

    fn defaults() -> Self {
        ScreenSettings {
            agents: Some(AgentsSettings {
                enabled: Some(true),
            }),
        }
    }

    fn over(self, under: Self) -> Self {
        ScreenSettings {
            agents: match (self.agents, under.agents) {
                (Some(mine), Some(base)) => Some(AgentsSettings {
                    enabled: mine.enabled.or(base.enabled),
                }),
                (mine, base) => mine.or(base),
            },
        }
    }

    fn resolved(self) -> Looks {
        Looks {
            agents: self
                .agents
                .and_then(|agents| agents.enabled)
                .unwrap_or(true),
        }
    }
}

/// Who looks at the screen, as the file at `file` says now, over Banda's
/// defaults. A file that is there and does not read whole lets no Agent
/// look: the Person who wrote it meant to say something, and a switch
/// that keeps the screen from Agents never fails open.
pub fn read(file: &Path) -> Looks {
    let Ok(text) = std::fs::read_to_string(file) else {
        return ScreenSettings::defaults().resolved();
    };
    let mut problems = Vec::new();
    let said = banda_look::file::read::<ScreenSettings>(file, &text, &mut problems);
    for problem in &problems {
        tracing::warn!(%problem, file = ScreenSettings::NAME);
    }
    match said {
        Some(said) if problems.is_empty() => said.over(ScreenSettings::defaults()).resolved(),
        _ => Looks { agents: false },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agents_look_unless_the_file_says_they_do_not() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("screen.toml");
        assert!(read(&file).agents, "with no file");
        std::fs::write(&file, TEMPLATE).unwrap();
        assert!(read(&file).agents, "as Banda writes it first");
        std::fs::write(&file, "[agents]\nenabled = false\n").unwrap();
        assert!(!read(&file).agents);
        // A file that does not read keeps the screen from Agents.
        for wrong in [
            "[agents]\nenabled = \"false\"\n",
            "[agents\n",
            "agent = 1\n",
        ] {
            std::fs::write(&file, wrong).unwrap();
            assert!(!read(&file).agents, "{wrong}");
        }
    }
}
