//! The `[limits]` table of `harnesses.toml`: how Banda reads the usage
//! limits of each Harness's account (ADR 0043).

use crate::model::LimitsLook;
use banda_look::Problem;
use schemars::JsonSchema;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

/// The `[limits]` table. Every key is optional.
#[derive(Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct LimitsEntry {
    /// Whether Banda reads them: off, it reads no Harness's sign-in and
    /// asks for no limits.
    #[schemars(extend("default" = true))]
    read: Option<bool>,
    /// How often it reads them while a window is open, such as `"15m"` or
    /// `"1h"`: 5 minutes or more. With none, 15 minutes or more, and only
    /// while Agents work.
    #[schemars(extend("default" = "15m"))]
    #[schemars(with = "Option<String>")]
    every: Option<toml::Spanned<String>>,
    /// The share spent, out of 100, from which an Arc is woken, and the
    /// bar's widget warns if the limit runs out before it resets.
    #[schemars(extend("default" = 80), range(min = 1, max = 100))]
    warn: Option<u8>,
    /// How the bar's widget shows the room left.
    #[schemars(title = "Shows", extend("default" = "ring"))]
    #[schemars(with = "Option<LimitsLook>")]
    look: Option<toml::Spanned<String>>,
}

/// How Banda reads the limits, every key of `[limits]` resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitsSettings {
    pub read: bool,
    pub every: Duration,
    pub warn: u8,
    pub look: LimitsLook,
}

impl Default for LimitsSettings {
    fn default() -> Self {
        Self {
            read: true,
            every: Duration::from_secs(15 * 60),
            warn: 80,
            look: LimitsLook::default(),
        }
    }
}

/// The least `every`: Anthropic answers a closer read with 429.
const LEAST_EVERY: Duration = Duration::from_secs(5 * 60);

/// A time such as `"15m"`: a whole number of seconds, minutes or hours.
fn every(text: &str) -> Option<Duration> {
    let text = text.trim();
    let (number, unit) = text.split_at(text.find(|c: char| !c.is_ascii_digit())?);
    let seconds = match unit.trim() {
        "s" => 1,
        "m" => 60,
        "h" => 60 * 60,
        _ => return None,
    };
    let every = Duration::from_secs(number.parse::<u64>().ok()?.checked_mul(seconds)?);
    (every >= LEAST_EVERY).then_some(every)
}

impl LimitsEntry {
    pub(super) fn limits(self, path: &Path, text: &str) -> Result<LimitsSettings, Problem> {
        let base = LimitsSettings::default();
        let every = match self.every {
            None => base.every,
            Some(said) => every(said.get_ref()).ok_or_else(|| {
                let message = "`every` is a time such as \"15m\" or \"1h\", of 5 minutes or more";
                Problem::at(path, text, Some(said.span()), message.to_owned())
            })?,
        };
        let look = match self.look {
            None => base.look,
            Some(said) => LimitsLook::named(said.get_ref()).ok_or_else(|| {
                let message =
                    "`look` is \"ring\", \"icon\", \"meter\", \"number\" or \"providers\"";
                Problem::at(path, text, Some(said.span()), message.to_owned())
            })?,
        };
        Ok(LimitsSettings {
            read: self.read.unwrap_or(base.read),
            every,
            warn: self.warn.unwrap_or(base.warn).clamp(1, 100),
            look,
        })
    }
}
