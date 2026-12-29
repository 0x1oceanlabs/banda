//! Bytes sent up beside the API (P4-2, #3135): `PUT /u/<token>` by a
//! ticket a module gave, so a window sends a picture or a file as bytes,
//! not as base64 in a frame.
//!
//! A module that takes bytes asks for a ticket in its own command, with
//! the right that command asks and at most the size its own rule allows
//! ([`Bytes::ticket`]): the bytes module keeps no limit of its own. The
//! token is the whole right on the route: 256 bits, for one `PUT`, in one
//! Project, for one use. The bytes land in the Project's data, in
//! `received/`, under a name made here, whole or not at all; the module
//! then takes them once ([`Bytes::take`]), by the same Project, Person and
//! use. Bytes not taken within the hour go, and so does a file a restart
//! left there.

use crate::{Bytes, HOUR, Issued};
use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use banda_kernel::{Call, Participant, ProjectId, Refusal};
use banda_system::host;
use futures::StreamExt;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;

/// The folder of a Project's data the bytes land in.
const RECEIVED: &str = "received";

/// Where a ticket stands.
#[derive(Clone, Debug, PartialEq)]
enum Stands {
    /// Given, its bytes not sent yet.
    Waiting,
    /// Its bytes going up now, until its `until` at the latest: no second
    /// `PUT` is taken.
    Landing,
    /// Its bytes whole, at this path, for its module to take within the
    /// hour after they landed.
    Landed(PathBuf),
}

/// What a ticket lets in, and for whom.
#[derive(Debug)]
pub(crate) struct Ticket {
    project: ProjectId,
    by: Participant,
    used: &'static str,
    most: u64,
    folder: PathBuf,
    until: i64,
    stands: Stands,
}

/// The tickets given, by token.
#[derive(Default)]
pub(crate) struct Tickets {
    given: HashMap<String, Ticket>,
}

impl Tickets {
    /// Lets go of every ticket that ended by `now`: the bytes it landed go
    /// with it. A ticket landing now ends as its `PUT` does.
    fn sweep(&mut self, now: i64) -> Vec<PathBuf> {
        let mut gone = Vec::new();
        self.given.retain(|_, ticket| {
            let ended = now >= ticket.until && ticket.stands != Stands::Landing;
            if let Stands::Landed(path) = &ticket.stands
                && ended
            {
                gone.push(path.clone());
            }
            !ended
        });
        gone
    }

    /// The paths the tickets' bytes landed at.
    fn landed(&self) -> HashSet<PathBuf> {
        (self.given.values())
            .filter_map(|ticket| match &ticket.stands {
                Stands::Landed(path) => Some(path.clone()),
                _ => None,
            })
            .collect()
    }
}

/// A ticket landing: dropped before [`Landing::landed`], as when its
/// connection ends and the `PUT` with it, the ticket is spent.
struct Landing<'a> {
    tickets: &'a Mutex<Tickets>,
    token: &'a str,
}

impl Landing<'_> {
    /// Its bytes landed at `path` at `now`: its module has the hour after
    /// to take them.
    fn landed(self, path: PathBuf, now: i64) {
        if let Some(ticket) = self.tickets.lock().unwrap().given.get_mut(self.token) {
            ticket.stands = Stands::Landed(path);
            ticket.until = now + HOUR;
        }
        std::mem::forget(self);
    }
}

impl Drop for Landing<'_> {
    fn drop(&mut self) {
        self.tickets.lock().unwrap().given.remove(self.token);
    }
}

/// The folder `call`'s Project's bytes land in.
fn received(call: &Call) -> PathBuf {
    call.project().data().join(RECEIVED)
}

/// The refusal of a ticket that is not there for this call: ended, spent,
/// another's, or for another use. It says which none of them it is.
fn not_there() -> Refusal {
    Refusal::not_found("Those bytes are not there: send them again.")
}

/// Until handed to a ticket or moved into place, a completed upload
/// belongs to the operation, including when its future is cancelled.
pub(crate) struct Landed(pub(crate) PathBuf);

impl Drop for Landed {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = host::remove_left(&self.0);
        }
    }
}

impl Bytes {
    /// A ticket for `call`'s Person to send up to `most` bytes to
    /// `PUT /u/<token>` for the module's `used`, in `call`'s Project, for
    /// an hour. The module asks it in its own command, so the right and
    /// the size are that command's.
    pub async fn ticket(
        &self,
        call: &Call,
        used: &'static str,
        most: u64,
    ) -> Result<Issued, Refusal> {
        super::for_a_window(
            call,
            "Bytes go up by a token from a window: an Agent sends them in base64.",
        )?;
        let now = (self.clock)();
        let folder = received(call);
        self.let_go(now, &folder).await;
        let token = banda_kernel::secret().map_err(|_| Refusal::internal())?;
        let until = now + HOUR;
        let ticket = Ticket {
            project: call.project().id(),
            by: call.participant(),
            used,
            most,
            folder,
            until,
            stands: Stands::Waiting,
        };
        self.tickets
            .lock()
            .unwrap()
            .given
            .insert(token.clone(), ticket);
        Ok(Issued { token, until })
    }

    /// The bytes sent up by `token`, for `call`'s Project and Person and
    /// for `used` alone, once: a ticket that is another's, or for another
    /// use, is refused and stays as it was.
    pub async fn take(
        &self,
        call: &Call,
        token: &str,
        used: &'static str,
    ) -> Result<Vec<u8>, Refusal> {
        let file = self.claim(call, token, used)?;
        // Both the read and removal can block, especially on Windows.
        let read = tokio::task::spawn_blocking(move || std::fs::read(&file.0))
            .await
            .map_err(|_| not_there())?;
        self.let_go((self.clock)(), &received(call)).await;
        read.map_err(|_| not_there())
    }

    pub(crate) fn claim(
        &self,
        call: &Call,
        token: &str,
        used: &'static str,
    ) -> Result<Landed, Refusal> {
        let now = (self.clock)();
        let path = {
            let mut tickets = self.tickets.lock().unwrap();
            let path = match tickets.given.get(token) {
                Some(Ticket {
                    stands: Stands::Landed(path),
                    project,
                    by,
                    used: theirs,
                    until,
                    ..
                }) if *project == call.project().id()
                    && *by == call.participant()
                    && *theirs == used
                    && now < *until =>
                {
                    path.clone()
                }
                _ => return Err(not_there()),
            };
            tickets.given.remove(token);
            path
        };
        Ok(Landed(path))
    }

    /// Lets go of the tickets that ended and the bytes they
    /// landed, and of files in `folder` older than an hour that no ticket
    /// names, as a restart or a cut `PUT` of an engine that stopped leaves
    /// them: in one trip to the blocking pool.
    async fn let_go(&self, now: i64, folder: &Path) {
        let (gone, kept) = {
            let mut tickets = self.tickets.lock().unwrap();
            (tickets.sweep(now), tickets.landed())
        };
        let folder = folder.to_owned();
        let old = UNIX_EPOCH + Duration::from_millis((now - HOUR).max(0) as u64);
        let _ = tokio::task::spawn_blocking(move || {
            for path in gone {
                let _ = host::remove_left(&path);
            }
            let Ok(files) = std::fs::read_dir(folder) else {
                return;
            };
            for file in files.flatten() {
                let path = file.path();
                let at = file.metadata().and_then(|meta| meta.modified());
                if at.is_ok_and(|at| at < old) && !kept.contains(&path) {
                    let _ = host::remove_left(&path);
                }
            }
        })
        .await;
    }

    /// The answer at `/u/<token>`: `OPTIONS` says a page of any origin may
    /// `PUT` there, as the token is the right; `PUT` lands the bytes whole
    /// or not at all, at most the ticket's size, once, before the ticket
    /// ends.
    pub(crate) async fn receive(&self, token: &str, request: axum::extract::Request) -> Response {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        let answer = |status: StatusCode, headers: HeaderMap| (status, headers).into_response();
        let (asked, body) = request.into_parts();
        if asked.method == axum::http::Method::OPTIONS {
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_METHODS,
                HeaderValue::from_static("PUT"),
            );
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_HEADERS,
                HeaderValue::from_static("content-type"),
            );
            headers.insert(
                header::ACCESS_CONTROL_MAX_AGE,
                HeaderValue::from_static("600"),
            );
            return answer(StatusCode::NO_CONTENT, headers);
        }
        if asked.uri.query().is_some() {
            return answer(StatusCode::NOT_FOUND, headers);
        }
        let now = (self.clock)();
        // One `PUT` a ticket: it lands from here, or it is spent.
        let (folder, most, until, exact) = {
            let mut tickets = self.tickets.lock().unwrap();
            match tickets.given.get_mut(token) {
                Some(ticket) if ticket.stands == Stands::Waiting && now < ticket.until => {
                    ticket.stands = Stands::Landing;
                    (
                        ticket.folder.clone(),
                        ticket.most,
                        ticket.until,
                        ticket.used == crate::kept::KEEP,
                    )
                }
                _ => return answer(StatusCode::NOT_FOUND, headers),
            }
        };
        let landing = Landing {
            tickets: &self.tickets,
            token,
        };
        let said = (asked.headers.get(header::CONTENT_LENGTH))
            .and_then(|length| length.to_str().ok()?.parse::<u64>().ok());
        if said.is_some_and(|said| said > most) {
            return answer(StatusCode::PAYLOAD_TOO_LARGE, headers);
        }
        let left = Duration::from_millis((until - now).max(0) as u64);
        match tokio::time::timeout(left, land(folder, most, exact, body)).await {
            Ok(Ok(mut path)) => {
                landing.landed(std::mem::take(&mut path.0), (self.clock)());
                answer(StatusCode::NO_CONTENT, headers)
            }
            Ok(Err(status)) => answer(status, headers),
            Err(_) => answer(StatusCode::REQUEST_TIMEOUT, headers),
        }
    }
}

/// Writes `body` into the ticket's folder under a name made here, whole or
/// not at all ([`host::NewFile`]): nothing is left when it stops short or
/// passes the ticket's size. A Project removed since the ticket was given
/// takes nothing: its data is not made again.
async fn land(folder: PathBuf, most: u64, exact: bool, body: Body) -> Result<Landed, StatusCode> {
    fn broke<E>(_: E) -> StatusCode {
        StatusCode::INTERNAL_SERVER_ERROR
    }
    let name = banda_kernel::secret().map_err(broke)?;
    let path = folder.join(&name);
    let opened = path.clone();
    let data = folder.parent().map(Path::to_owned);
    let new = tokio::task::spawn_blocking(move || {
        if !data.is_some_and(|data| data.is_dir()) {
            return Err(StatusCode::NOT_FOUND);
        }
        host::NewFile::at(&opened).map_err(storage)
    })
    .await
    .map_err(broke)??;
    // Written in large pieces: each write is a trip to the blocking pool.
    let file = tokio::fs::File::from_std(new.writer().map_err(storage)?);
    let mut file = tokio::io::BufWriter::with_capacity(256 * 1024, file);
    let mut stream = body.into_data_stream();
    let mut size = 0u64;
    while let Some(piece) = stream.next().await {
        let piece = piece.map_err(|_| StatusCode::BAD_REQUEST)?;
        size += piece.len() as u64;
        if size > most {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        file.write_all(&piece).await.map_err(storage)?;
    }
    if exact && size != most {
        return Err(StatusCode::BAD_REQUEST);
    }
    file.flush().await.map_err(storage)?;
    file.into_inner().flush().await.map_err(storage)?;
    tokio::task::spawn_blocking(move || new.keep().map(|_| Landed(path)))
        .await
        .map_err(broke)?
        .map_err(storage)
}

fn storage(error: io::Error) -> StatusCode {
    match error.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
            StatusCode::INSUFFICIENT_STORAGE
        }
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

#[test]
fn full_disks_and_quotas_are_reported_as_insufficient_storage() {
    for kind in [io::ErrorKind::StorageFull, io::ErrorKind::QuotaExceeded] {
        assert_eq!(storage(kind.into()), StatusCode::INSUFFICIENT_STORAGE);
    }
    assert_eq!(
        storage(io::ErrorKind::PermissionDenied.into()),
        StatusCode::INTERNAL_SERVER_ERROR
    );
}
