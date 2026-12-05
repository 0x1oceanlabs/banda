//! The screen's picture from the desktop's portal (ADR 0155, decision 4),
//! where the compositor gives `grim` none, as GNOME's and KDE's: the
//! `org.freedesktop.portal.Screenshot` of xdg-desktop-portal, asked on
//! the session's bus, with no program started for it. The desktop asks
//! the Person the first time, in a dialog of its own, and says in its
//! answer whether they allowed it. It takes the whole screen only.

use banda_kernel::Refusal;
use futures::StreamExt as _;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use zbus::zvariant::{OwnedValue, Value};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const DESKTOP: &str = "/org/freedesktop/portal/desktop";

/// How long the portal has to take the ask.
const ASKING: Duration = Duration::from_secs(10);

/// How long the portal has to answer: the Person may be asked first, in
/// its dialog.
const WITHIN: Duration = Duration::from_secs(60);

/// What the Agent is told where its Person was not asked in time.
const UNANSWERED: &str = "The desktop asked your Person, in a dialog on the screen, whether Banda \
                          may take a picture of the screen, and they did not answer in 60 s. Ask \
                          them to press Allow (Share, on KDE) when it shows again, as you call \
                          again.";

/// The whole screen now as a PNG, from the portal on the session's bus;
/// none where no portal with Screenshot answers.
pub async fn take() -> Result<Option<Vec<u8>>, Refusal> {
    let asked = async {
        let bus = (zbus::Connection::session().await).map_err(unasked)?;
        Ok::<_, Refusal>(ask(&bus).await?.map(|asked| (bus, asked)))
    };
    let Some((bus, mut asked)) = (tokio::time::timeout(ASKING, asked).await).map_err(|_| {
        Refusal::conflict(
            "The desktop's portal did not take the ask for the screen's picture in 10 s.",
        )
    })??
    else {
        return Ok(None);
    };
    let file = match tokio::time::timeout(WITHIN, asked.answer()).await {
        Ok(file) => file?,
        Err(_) => {
            // Its dialog goes: no picture is taken once no one waits for it.
            let close = bus.call_method(
                Some(PORTAL),
                asked.request.as_str(),
                Some("org.freedesktop.portal.Request"),
                "Close",
                &(),
            );
            let _ = tokio::time::timeout(ASKING, close).await;
            return Err(Refusal::conflict(UNANSWERED));
        }
    };
    let read = tokio::fs::read(&file).await;
    // The file was made for this ask alone: it is not left behind, as in
    // the Person's Pictures, one for each picture an Agent takes.
    let _ = tokio::fs::remove_file(&file).await;
    let picture = read.map_err(|error| {
        Refusal::conflict(format!(
            "The desktop's portal took the screen's picture to {}, which Banda could not read: \
             {error}",
            file.display()
        ))
    })?;
    png(picture).await.map(Some)
}

/// The portal's picture as a PNG: a portal may write another format.
async fn png(picture: Vec<u8>) -> Result<Vec<u8>, Refusal> {
    if picture.starts_with(b"\x89PNG") {
        return Ok(picture);
    }
    let made = tokio::task::spawn_blocking(move || {
        let image = image::load_from_memory(&picture)?;
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png)?;
        Ok::<_, image::ImageError>(png.into_inner())
    });
    (made.await.map_err(|_| Refusal::internal())?).map_err(|error| {
        Refusal::conflict(format!(
            "The desktop's portal took the screen's picture in a form Banda cannot read: {error}"
        ))
    })
}

/// A request the portal took: its path, the portal's name on the bus, and
/// the answers on that path.
struct Asked {
    request: String,
    portal: Option<zbus::names::UniqueName<'static>>,
    answers: zbus::MessageStream,
}

/// Asks the portal for the screen's picture on `bus`, without a dialog of
/// its own, so only the Person's permission is asked, the first time; none
/// where no portal with Screenshot answers.
async fn ask(bus: &zbus::Connection) -> Result<Option<Asked>, Refusal> {
    // The request's path is known before it is asked, so its answer is
    // never missed (the portal's Request documentation).
    static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let asked = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let token = format!("banda_{}_{asked}", std::process::id());
    let request = request_path(bus.unique_name().map(|name| name.as_str()), &token);
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.freedesktop.portal.Request")
        .and_then(|rule| rule.member("Response"))
        .and_then(|rule| rule.path(request.as_str()))
        .map_err(unasked)?
        .build();
    let answers =
        (zbus::MessageStream::for_match_rule(rule, bus, Some(1)).await).map_err(unasked)?;
    let options: HashMap<&str, Value<'_>> = HashMap::from([
        ("handle_token", Value::from(token.as_str())),
        ("interactive", Value::from(false)),
        ("modal", Value::from(false)),
    ]);
    let called = bus
        .call_method(
            Some(PORTAL),
            DESKTOP,
            Some("org.freedesktop.portal.Screenshot"),
            "Screenshot",
            &("", options),
        )
        .await;
    match called {
        // The reply is the portal's own, from its name on the bus.
        Ok(reply) => Ok(Some(Asked {
            request,
            portal: reply.header().sender().map(|portal| portal.to_owned()),
            answers,
        })),
        Err(zbus::Error::MethodError(name, ..))
            if NO_PORTAL.iter().any(|no| name.as_str().ends_with(no)) =>
        {
            Ok(None)
        }
        Err(error) => Err(unasked(error)),
    }
}

/// The D-Bus errors that say no portal with Screenshot answers: none on
/// the bus, none that starts, or one without the interface.
const NO_PORTAL: [&str; 6] = [
    "ServiceUnknown",
    "UnknownInterface",
    "UnknownMethod",
    "UnknownObject",
    "NoSuchUnit",
    "Spawn.Failed",
];

impl Asked {
    /// The file the portal's answer names, or why there is none. An
    /// answer any other program sends on the request's path is not its.
    async fn answer(&mut self) -> Result<PathBuf, Refusal> {
        loop {
            let Some(Ok(answer)) = self.answers.next().await else {
                return Err(Refusal::conflict(
                    "The desktop's portal gave no answer for the screen's picture.",
                ));
            };
            if answer.header().sender() != self.portal.as_ref() {
                continue;
            }
            let (response, results): (u32, HashMap<String, OwnedValue>) =
                answer.body().deserialize().map_err(unasked)?;
            return responded(response, &results);
        }
    }
}

/// The path the portal answers a request on, by the asker's name on the
/// bus and its token: `:1.42` as `1_42`. A connection to a peer, as a
/// test's, has no name on a bus.
fn request_path(unique: Option<&str>, token: &str) -> String {
    let sender = unique.map_or_else(
        || "peer".to_owned(),
        |name| name.trim_start_matches(':').replace('.', "_"),
    );
    format!("{DESKTOP}/request/{sender}/{token}")
}

/// What the portal's `response` and its `results` say: the picture's file,
/// or why there is none.
fn responded(response: u32, results: &HashMap<String, OwnedValue>) -> Result<PathBuf, Refusal> {
    match response {
        0 => {
            let uri = (results.get("uri"))
                .and_then(|uri| uri.downcast_ref::<String>().ok())
                .unwrap_or_default();
            banda_theme::path_of(&uri).ok_or_else(|| {
                Refusal::conflict(format!(
                    "The desktop's portal took the screen's picture, but named no file of it: {uri:?}."
                ))
            })
        }
        1 => Err(Refusal::forbidden(
            "Your Person did not allow Banda to take a picture of the screen, in the desktop's \
             dialog. Only they allow it: if they want to, they press Allow (Share, on KDE) when it \
             shows again, as you call again.",
        )),
        _ => Err(Refusal::conflict(
            "The desktop's portal took no picture of the screen: it ended the request itself.",
        )),
    }
}

fn unasked(error: impl std::fmt::Display) -> Refusal {
    Refusal::conflict(format!(
        "Banda could not ask the desktop's portal for the screen's picture: {error}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::Code;

    #[test]
    fn what_the_portal_answers_is_said_in_banda_s_words() {
        let uri = Value::from("file:///home/person/Pictures/Screenshot%20from%20now.png");
        let results = HashMap::from([("uri".to_owned(), uri.try_into().unwrap())]);
        let file = responded(0, &results).unwrap();
        assert_eq!(
            file,
            PathBuf::from("/home/person/Pictures/Screenshot from now.png")
        );
        let refused = responded(1, &HashMap::new()).unwrap_err();
        assert_eq!(refused.code, Code::Forbidden);
        assert!(refused.message.contains("press Allow"));
        assert!(responded(2, &HashMap::new()).is_err());
        assert!(
            responded(0, &HashMap::new())
                .unwrap_err()
                .message
                .contains("no file")
        );
    }

    /// A portal on the far end of a pair of sockets, which answers each
    /// request on its path with the file `uri`.
    struct Fake {
        uri: String,
    }

    #[zbus::interface(name = "org.freedesktop.portal.Screenshot")]
    impl Fake {
        async fn screenshot(
            &self,
            #[zbus(connection)] bus: &zbus::Connection,
            parent: &str,
            options: HashMap<String, OwnedValue>,
        ) -> zbus::zvariant::OwnedObjectPath {
            assert_eq!(parent, "");
            let interactive = options["interactive"].downcast_ref::<bool>().unwrap();
            assert!(!interactive, "no dialog of the portal's own");
            let token = options["handle_token"].downcast_ref::<String>().unwrap();
            let request = request_path(None, &token);
            let results = HashMap::from([("uri", Value::from(self.uri.as_str()))]);
            bus.emit_signal(
                None::<&str>,
                request.as_str(),
                "org.freedesktop.portal.Request",
                "Response",
                &(0u32, results),
            )
            .await
            .unwrap();
            request.try_into().unwrap()
        }
    }

    #[tokio::test]
    async fn the_portal_is_asked_and_its_answer_waited_for() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("Screenshot from now.png");
        let uri = format!("file://{}", file.display()).replace(' ', "%20");
        let (ours, theirs) = tokio::net::UnixStream::pair().unwrap();
        let serving = zbus::connection::Builder::unix_stream(theirs)
            .server(zbus::Guid::generate())
            .unwrap()
            .p2p()
            .serve_at(DESKTOP, Fake { uri })
            .unwrap()
            .build();
        let asking = zbus::connection::Builder::unix_stream(ours).p2p().build();
        let (_serving, asking) = tokio::try_join!(serving, asking).unwrap();
        let mut asked = ask(&asking).await.unwrap().expect("a portal");
        assert_eq!(asked.answer().await.unwrap(), file);
    }

    /// Asks the desktop's real portal, as the Person's session runs it:
    /// by hand, on a desktop with one (`cargo test -p banda-screen --
    /// --ignored portal`).
    #[tokio::test]
    #[ignore = "asks the desktop's real portal"]
    async fn the_real_portal_takes_the_whole_screen() {
        let png = take().await.unwrap().expect("a portal");
        assert!(png.starts_with(b"\x89PNG"), "a PNG");
    }
}
