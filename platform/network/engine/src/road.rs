//! The road a machine was reached by, and how it is said to a Banda from
//! before one of them (#3380).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The road a machine was reached by; on the wire as [`RoadSaid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(from = "RoadSaid", into = "RoadSaid")]
pub enum Road {
    /// Its door on the tailnet.
    Door,
    /// Its relay, by its host key.
    Relay,
    /// This machine's own ssh, to its door there (#3380): a move's, and a
    /// window's that brings a row of `hosts.toml` (`network.bring`).
    Ssh,
}

/// A [`Road`] in words a Banda from before `ssh` reads too (ADR 0183,
/// decision 7): it knows two, and calls each that is no door a relay.
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema, TS)]
pub struct RoadSaid {
    /// The road a machine was reached by.
    road: RoadWord,
    /// It is this machine's own ssh, though `road` says relay.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    ssh: bool,
}

/// The road a machine was reached by, in a word.
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "network/", rename = "Road")]
pub enum RoadWord {
    /// Its door on the tailnet.
    Door,
    /// Its relay, by its host key; or, with `ssh`, this machine's own ssh.
    Relay,
}

/// As [`RoadSaid`]: what `#[ts(as)]` gives is never flattened.
impl TS for Road {
    type WithoutGenerics = RoadSaid;
    type OptionInnerType = Self;

    fn name(cfg: &ts_rs::Config) -> String {
        RoadSaid::name(cfg)
    }

    fn inline(cfg: &ts_rs::Config) -> String {
        RoadSaid::inline(cfg)
    }

    fn inline_flattened(cfg: &ts_rs::Config) -> String {
        RoadSaid::inline_flattened(cfg)
    }

    fn visit_dependencies(visits: &mut impl ts_rs::TypeVisitor)
    where
        Self: 'static,
    {
        RoadSaid::visit_dependencies(visits);
    }
}

impl From<Road> for RoadSaid {
    fn from(road: Road) -> RoadSaid {
        RoadSaid {
            road: match road {
                Road::Door => RoadWord::Door,
                Road::Relay | Road::Ssh => RoadWord::Relay,
            },
            ssh: road == Road::Ssh,
        }
    }
}

impl From<RoadSaid> for Road {
    fn from(said: RoadSaid) -> Road {
        match said.road {
            _ if said.ssh => Road::Ssh,
            RoadWord::Door => Road::Door,
            RoadWord::Relay => Road::Relay,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Reach;
    use serde_json::json;

    /// A road by ssh is one a Banda from before it reads as well.
    #[test]
    fn a_road_by_ssh_says_relay_and_ssh_beside_it() {
        let said = [
            (Road::Door, json!({ "state": "live", "road": "door" })),
            (Road::Relay, json!({ "state": "live", "road": "relay" })),
            (
                Road::Ssh,
                json!({ "state": "live", "road": "relay", "ssh": true }),
            ),
        ];
        for (road, said) in said {
            let live = Reach::Live { road };
            assert_eq!(serde_json::to_value(&live).unwrap(), said);
            assert_eq!(serde_json::from_value::<Reach>(said).unwrap(), live);
        }
    }
}
