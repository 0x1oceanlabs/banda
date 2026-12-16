use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a caller is told when a call is not done: a stable code to act on
/// and plain words to show. Callers read `code`, never `message`.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error, schemars::JsonSchema,
)]
#[error("{code}: {message}")]
#[ts(export)]
pub struct Refusal {
    pub code: Code,
    pub message: String,
    /// The method, or the parameters, the engine does not take, by name,
    /// as it refuses them `invalid` (ADR 0183, decision 4): a client that
    /// knows the engine is older says so, and what to update. An engine
    /// from before says none, and an older client reads past it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unknown: Option<String>,
    /// What the call should have been, where it was refused `invalid` for
    /// its form (P4-3, #3387): a client acts on this, never on the words.
    /// An engine from before says none, and one newer may say what this
    /// one does not know: that is read as none, so its refusal still reads.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "known"
    )]
    #[ts(optional)]
    pub wants: Option<Wants>,
}

/// `wants` as this build knows it: a value it does not know is none.
fn known<'de, D: serde::Deserializer<'de>>(said: D) -> Result<Option<Wants>, D::Error> {
    let said = Option::<serde_json::Value>::deserialize(said)?;
    Ok(said.and_then(|said| serde_json::from_value(said).ok()))
}

/// What a call refused for its form should have been: a closed list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Wants {
    /// The method is a stream: hear it, do not call it.
    Stream,
    /// The method is a command: send it with a command ID, as a Banda as
    /// new as this machine's does.
    Command,
}

/// Why a call was not done. A caller decides what to do by this alone. A
/// newer Banda may say a code that is not here: whoever reads one takes it
/// as `may_have_run`, and shows the message (#3588).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Code {
    /// The call is malformed: a missing field, a wrong type, an unknown
    /// method. Sending it again changes nothing.
    Invalid,
    NotFound,
    /// The access decision said no.
    Forbidden,
    /// The state does not allow it now: read again, then decide.
    Conflict,
    /// No answer came in time, and what was asked may have been done:
    /// look before asking again, as a second click may click twice.
    MayHaveRun,
    /// A command came past its `not_after`, by this machine's clock, and
    /// did not run (ADR 0105): what waited for this machine was kept too
    /// long. Sending it again changes nothing.
    Expired,
    /// The method's App does not run where it was called, and the message
    /// says why: it is turned off in that Project, its tables there not
    /// having come up to date, or the program that runs its code did not
    /// start. Nothing of the call ran. The other Apps go on (the
    /// architecture vision, D4; ADR 0126, decision 7).
    AppUnavailable,
    /// The window and the engine speak different protocol versions.
    Protocol,
    /// The device was removed from this machine: its sessions end, and it
    /// opens none until it is paired again (ADR 0124, decision 6).
    Revoked,
    /// A session's bound, named (P2-4): nothing ran; send it again later.
    Busy,
    /// Something broke inside the engine, and the details are in its log;
    /// or in the code of an App from a folder, and the message says what.
    Internal,
    /// A code of a newer Banda that this build does not know, by its word
    /// (#3588). No engine says one of its own; one that passes a refusal
    /// on says the word as it came.
    #[serde(untagged)]
    #[ts(skip)]
    #[schemars(skip)]
    Unknown(#[serde(deserialize_with = "word")] String),
}

/// A code as every code is written, in snake case: no line of its own, as
/// a door signs a goodbye's code and its message a line each.
fn word<'de, D: serde::Deserializer<'de>>(said: D) -> Result<String, D::Error> {
    let said = String::deserialize(said)?;
    let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    match !said.is_empty() && said.chars().all(fits) {
        true => Ok(said),
        false => Err(serde::de::Error::custom("a code is a word in snake case")),
    }
}

impl Code {
    /// Whether a command's receipt keeps a refusal with this code as its
    /// answer, as long as it would keep a value (ADR 0082, decision 4). A
    /// passing one is not kept, so a resend may go through. `may_have_run`
    /// is kept: a resend must not run again what may have run; so is
    /// `expired`, so a resend past its time gets it too, and a code not
    /// known here, as it [may have run](Code::is_unsure). A new code
    /// decides here.
    pub fn is_final(&self) -> bool {
        match self {
            Code::Invalid | Code::NotFound | Code::Forbidden | Code::Conflict => true,
            Code::MayHaveRun | Code::Unknown(_) | Code::Expired => true,
            // The call ran nothing, and an App put right answers the resend.
            Code::AppUnavailable | Code::Protocol | Code::Internal | Code::Busy => false,
            // It ends a session, and answers no command.
            Code::Revoked => false,
        }
    }

    /// Whether what was asked may have been done all the same: the code
    /// says so, or this build does not know what it says.
    pub fn is_unsure(&self) -> bool {
        matches!(self, Code::MayHaveRun | Code::Unknown(_))
    }
}

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Code::Invalid => "invalid",
            Code::NotFound => "not_found",
            Code::Forbidden => "forbidden",
            Code::Conflict => "conflict",
            Code::MayHaveRun => "may_have_run",
            Code::Expired => "expired",
            Code::AppUnavailable => "app_unavailable",
            Code::Protocol => "protocol",
            Code::Revoked => "revoked",
            Code::Busy => "busy",
            Code::Internal => "internal",
            Code::Unknown(word) => word,
        })
    }
}

impl Refusal {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            unknown: None,
            wants: None,
        }
    }

    /// This refusal, naming what the engine does not take.
    pub fn unknown(self, unknown: impl Into<String>) -> Self {
        Self {
            unknown: Some(unknown.into()),
            ..self
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(Code::Invalid, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(Code::NotFound, message)
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(Code::Forbidden, message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(Code::Conflict, message)
    }

    pub fn may_have_run(message: impl Into<String>) -> Self {
        Self::new(Code::MayHaveRun, message)
    }

    pub fn app_unavailable(message: impl Into<String>) -> Self {
        Self::new(Code::AppUnavailable, message)
    }

    pub fn internal() -> Self {
        Self::new(Code::Internal, "Something went wrong inside the engine.")
    }
}

/// Reads a method's parameters. Unknown fields are ignored, so an older
/// engine accepts a newer window's call (ADR 0002, decision 8).
pub fn decode<T: serde::de::DeserializeOwned>(params: serde_json::Value) -> Result<T, Refusal> {
    serde_json::from_value(params).map_err(unfit)
}

/// Reads a method's parameters for a caller a hand wrote, the CLI or an
/// Agent's tool, which asks so (ADR 0171, decision 4): a field the method
/// does not take is refused by its name, where [`decode`] would pass a
/// mistyped one over. A method that takes nothing still reads `null` and
/// `{}`.
pub fn decode_strictly<T: serde::de::DeserializeOwned>(
    params: serde_json::Value,
) -> Result<T, Refusal> {
    let nothing = match &params {
        serde_json::Value::Null => true,
        serde_json::Value::Object(fields) => fields.is_empty(),
        _ => false,
    };
    let mut unknown = Vec::new();
    let read = serde_ignored::deserialize(params, |path| unknown.push(named(&path)));
    // The whole value passed over is a method that takes nothing.
    unknown.retain(|name| !(nothing && name.is_none()));
    let error = match read {
        Ok(read) if unknown.is_empty() => return Ok(read),
        Ok(_) => None,
        Err(error) if unknown.is_empty() => return Err(unfit(error)),
        // A mistyped field that must be there reads as a missing one: both
        // are said.
        Err(error) => Some(format!("{error}; ")),
    };
    let names: Vec<String> = unknown.into_iter().flatten().collect();
    let takes = match names.is_empty() {
        true => "none".to_owned(),
        false => format!("no `{}`", names.join("`, `")),
    };
    let error = error.unwrap_or_default();
    let refusal = unfit(format!("{error}the method takes {takes}"));
    match names.is_empty() {
        true => Err(refusal),
        false => Err(refusal.unknown(names.join(", "))),
    }
}

/// A field passed over, by its names from the top, as `inner.more`; `None`
/// for the whole value.
fn named(path: &serde_ignored::Path<'_>) -> Option<String> {
    use serde_ignored::Path;
    let (parent, name) = match path {
        Path::Root => return None,
        Path::Seq { parent, index } => (parent, index.to_string()),
        Path::Map { parent, key } => (parent, key.clone()),
        // A field that may be left out, and a type around one, add no name.
        Path::Some { parent }
        | Path::NewtypeStruct { parent }
        | Path::NewtypeVariant { parent } => return named(parent),
    };
    Some(match named(parent) {
        Some(above) => format!("{above}.{name}"),
        None => name,
    })
}

/// The refusal of parameters that do not fit, and why: one wording for
/// every strict read.
pub fn unfit(why: impl std::fmt::Display) -> Refusal {
    Refusal::invalid(format!("The call's parameters do not fit: {why}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use serde_json::json;

    /// A `wants` a newer engine says that this build does not know reads
    /// as none, and the refusal still reads (ADR 0183, decision 6).
    #[test]
    fn a_wants_this_build_does_not_know_reads_as_none() {
        let read = |said| serde_json::from_value::<Refusal>(said).unwrap().wants;
        let said = json!({"code": "invalid", "message": "No.", "wants": "stream"});
        assert_eq!(read(said), Some(Wants::Stream));
        assert_eq!(
            read(json!({"code": "invalid", "message": "No.", "wants": "later"})),
            None
        );
        assert_eq!(read(json!({"code": "invalid", "message": "No."})), None);
    }

    /// A code a newer engine says that this build does not know reads as
    /// its word and is said on as it came, and the refusal still reads
    /// (#3588). One it knows is never read so.
    #[test]
    fn a_code_this_build_does_not_know_keeps_its_word() {
        let said = json!({"code": "asleep", "message": "It sleeps."});
        let read: Refusal = serde_json::from_value(said.clone()).unwrap();
        assert_eq!(read.code, Code::Unknown("asleep".to_owned()));
        assert_eq!(read.to_string(), "asleep: It sleeps.");
        assert!(read.code.is_unsure() && read.code.is_final());
        assert_eq!(serde_json::to_value(&read).unwrap(), said);
        let known: Code = serde_json::from_value(json!("may_have_run")).unwrap();
        assert_eq!(known, Code::MayHaveRun);
        for no_word in [json!(7), json!(""), json!("revoked\nThis device")] {
            assert!(serde_json::from_value::<Code>(no_word).is_err());
        }
    }

    #[derive(Debug, Deserialize)]
    struct Listing {
        #[serde(default)]
        scope: Option<String>,
        #[serde(default)]
        inner: Option<Inner>,
    }

    #[derive(Debug, Deserialize)]
    struct Inner {
        #[allow(dead_code)]
        id: u32,
    }

    #[test]
    fn a_mistyped_field_passes_a_window_and_is_refused_by_name_when_asked_strictly() {
        let params = json!({ "scpe": "person" });
        let read: Listing = decode(params.clone()).unwrap();
        assert_eq!(read.scope, None);
        let refused = decode_strictly::<Listing>(params).unwrap_err();
        assert_eq!(refused.code, Code::Invalid);
        assert!(refused.message.contains("takes no `scpe`"), "{refused}");
        // By name too, for a client to say which Banda to update (ADR
        // 0183, decision 4); a refusal of another kind names none.
        assert_eq!(refused.unknown.as_deref(), Some("scpe"));
        let unfit = decode_strictly::<Listing>(json!({ "scope": 1 })).unwrap_err();
        assert_eq!(unfit.unknown, None);
        let said = serde_json::to_value(&unfit).unwrap();
        assert_eq!(said, json!({ "code": "invalid", "message": unfit.message }));
    }

    #[test]
    fn a_strict_read_names_a_field_inside_another_and_passes_what_fits() {
        let params = json!({ "scope": "person", "inner": { "id": 1, "more": 2 } });
        let refused = decode_strictly::<Listing>(params).unwrap_err();
        assert!(refused.message.contains("`inner.more`"), "{refused}");
        let read: Listing = decode_strictly(json!({ "scope": "person" })).unwrap();
        assert_eq!(read.scope.as_deref(), Some("person"));
        assert!(read.inner.is_none());
    }

    #[test]
    fn a_mistyped_field_that_must_be_there_is_named_beside_the_missing_one() {
        #[derive(Debug, Deserialize)]
        struct Read {
            #[allow(dead_code)]
            task: String,
        }
        let refused = decode_strictly::<Read>(json!({ "tsak": "x" })).unwrap_err();
        assert!(
            refused.message.contains("missing field `task`"),
            "{refused}"
        );
        assert!(refused.message.contains("takes no `tsak`"), "{refused}");
        // A key that is a `?` or empty is a name as any other.
        let refused = decode_strictly::<Listing>(json!({ "?": 1 })).unwrap_err();
        assert!(refused.message.contains("takes no `?`"), "{refused}");
    }

    #[test]
    fn a_method_that_takes_nothing_reads_null_and_an_empty_object_only() {
        use serde::de::IgnoredAny;
        assert!(decode_strictly::<IgnoredAny>(json!(null)).is_ok());
        assert!(decode_strictly::<IgnoredAny>(json!({})).is_ok());
        let refused = decode_strictly::<IgnoredAny>(json!({ "extra": 1 })).unwrap_err();
        assert!(refused.message.contains("takes none"), "{refused}");
        assert!(decode_strictly::<IgnoredAny>(json!("x")).is_err());
    }
}
