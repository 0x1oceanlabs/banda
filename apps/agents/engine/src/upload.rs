//! A picture or a file sent up beside the API for `attach` and `keep`
//! (P4-2, #3135): `agents.upload` gives a window a token for at most what
//! the taking command allows, the window sends the bytes to
//! `PUT /u/<token>`, and the command takes them by the token in place of
//! base64. The bytes module keeps the tickets and the bytes until then.
//! Down, `agents.image` gives a window a token for an image's bytes at
//! `GET /b/<token>`.

use crate::ImageData;
use banda_bytes::{Bytes, Issued};
use banda_kernel::{Call, Refusal};
use schemars::JsonSchema;
use serde::Deserialize;
use std::path::PathBuf;
use ts_rs::TS;

/// What `agents.upload` is asked: the command that takes the bytes, and
/// how many there are.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct Upload {
    #[serde(rename = "use")]
    used: Uploaded,
    #[ts(type = "number")]
    size: u64,
}

/// The command bytes sent up are for.
#[derive(Clone, Copy, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "agents/")]
pub(crate) enum Uploaded {
    Attach,
    Keep,
}

/// What a call sent: bytes in base64, or bytes sent up and taken.
pub(crate) enum Came {
    Base64(String),
    Up(Vec<u8>),
}

/// The use a ticket for `attach`'s bytes is for.
const ATTACH: &str = "attach";

/// A token for `call`'s window to send up to `size` bytes for `used`, at
/// most what that command takes: `keep`'s is `bytes.upload`'s, as
/// `bytes.keep` takes them (#4600).
pub(crate) async fn ticket(
    bytes: &Bytes,
    call: &Call,
    Upload { used, size }: Upload,
) -> Result<Issued, Refusal> {
    match used {
        Uploaded::Attach => {
            crate::rules::message::may_upload(size)?;
            bytes.ticket(call, ATTACH, size).await
        }
        Uploaded::Keep => bytes.keep_ticket(call, size).await,
    }
}

/// What `call` sends for `attach`: bytes in base64 as `data`, or sent up
/// by the token `token`, taken here. One of them.
pub(crate) async fn sent(
    bytes: &Bytes,
    call: &Call,
    data: Option<String>,
    token: Option<String>,
) -> Result<Came, Refusal> {
    match (data, token) {
        (Some(data), None) => Ok(Came::Base64(data)),
        (None, Some(token)) => Ok(Came::Up(bytes.take(call, &token, ATTACH).await?)),
        _ => Err(Refusal::invalid(
            "The bytes come in base64 as `data`, or sent up as `bytes`: one of them.",
        )),
    }
}

/// The image of `kind` at `path`, as a token for a window to read its
/// bytes by at `/b/` for an hour, its kind said as the file has no
/// extension. An Agent is refused one: it reads them in base64.
pub(crate) async fn down(
    bytes: &Bytes,
    call: &Call,
    path: PathBuf,
    kind: &'static str,
) -> Result<ImageData, Refusal> {
    Ok(ImageData {
        mime: kind.to_owned(),
        data: None,
        token: Some(bytes.file(call, path, kind).await?),
    })
}
