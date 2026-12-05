//! How the engine takes the screen's picture (ADR 0155, decision 4), with
//! what the system has. On Linux, in this slice, with `grim`, where the
//! compositor has wlroots' screencopy, as Hyprland and sway do. Where it
//! cannot, it says why in words: no one signed in to a screen, a session
//! that is X11, no `grim`, or a compositor that gives no screencopy, as
//! GNOME and KDE, whose desktop portal Banda does not ask yet. macOS and
//! Windows are not built yet, and say so (ADR 0090).

use crate::desktop::Desktop;
use banda_kernel::Refusal;
#[cfg(target_os = "linux")]
use std::path::Path;
#[cfg(target_os = "linux")]
use std::time::Duration;

/// How long `grim` has to take the picture.
#[cfg(target_os = "linux")]
const WITHIN: Duration = Duration::from_secs(10);

/// Which part of the screen to take.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub enum Part<'a> {
    Whole,
    Output(&'a str),
    /// A region in the layout's pixels, as `grim -g` reads it: one window's.
    Region(String),
}

/// The screen now as a PNG, whole or its one `part`, taken by the program
/// `grim` on the `desktop`'s display.
#[cfg(target_os = "linux")]
pub async fn take(grim: &Path, desktop: &Desktop, part: &Part<'_>) -> Result<Vec<u8>, Refusal> {
    let mut command = banda_kernel::host::own(grim).map_err(|error| {
        Refusal::conflict(match error.kind() {
            std::io::ErrorKind::NotFound => {
                "Banda takes the screen's picture with grim, which is not installed on this \
                 machine. Ask your Person to install the package grim."
                    .to_owned()
            }
            _ => format!("Banda could not start grim to take the screen's picture: {error}"),
        })
    })?;
    command.envs(
        desktop
            .said("WAYLAND_DISPLAY")
            .map(|display| ("WAYLAND_DISPLAY", display)),
    );
    match part {
        Part::Whole => {}
        Part::Output(output) => {
            command.args(["-o", output]);
        }
        Part::Region(region) => {
            command.args(["-g", region]);
        }
    }
    // The picture on its output, a PNG.
    command.arg("-").stdin(std::process::Stdio::null());
    let ran = match tokio::time::timeout(WITHIN, command.output()).await {
        Ok(Ok(ran)) => ran,
        Ok(Err(error)) => {
            return Err(Refusal::conflict(format!(
                "Banda could not start grim to take the screen's picture: {error}"
            )));
        }
        Err(_) => {
            return Err(Refusal::conflict(
                "grim did not take the screen's picture in 10 s. Try again.",
            ));
        }
    };
    if ran.status.success() {
        return Ok(ran.stdout);
    }
    Err(untaken(&String::from_utf8_lossy(&ran.stderr), part))
}

/// Why grim took no picture, from what it `said` as it failed.
#[cfg(target_os = "linux")]
fn untaken(said: &str, part: &Part<'_>) -> Refusal {
    let said = said.trim();
    if said.contains("doesn't support") {
        return Refusal::conflict(
            "This machine's desktop gives grim no picture of the screen: it has not wlroots' \
             screencopy, as GNOME and KDE have not. There the desktop's portal takes it, which \
             Banda does not ask yet.",
        );
    }
    if said.contains("failed to create display") {
        return Refusal::conflict(
            "No session's screen answers on this machine: the one Banda knows of has ended, or \
             no one is signed in to a screen.",
        );
    }
    if let (Part::Output(output), true) = (part, said.contains("unknown output")) {
        return Refusal::invalid(format!(
            "The screen has no output {output:?}. Take the whole screen, with no output, or \
             name one as the desktop does, as DP-1."
        ));
    }
    // Its last line says what broke.
    let last = said.lines().last().unwrap_or("it said nothing");
    Refusal::conflict(format!("grim took no picture of the screen: {last}"))
}

/// Not on macOS yet, nor on Windows (ADR 0155, plan steps 3 and 4).
#[cfg(not(target_os = "linux"))]
pub async fn take(_: &std::path::Path, _: &Desktop, _: &Part<'_>) -> Result<Vec<u8>, Refusal> {
    Err(not_yet())
}

/// Why this system takes no picture of its screen yet.
pub fn not_yet() -> Refusal {
    Refusal::conflict(if cfg!(target_os = "macos") {
        "Looking at the screen is not on macOS yet (ADR 0155, step 3)."
    } else {
        "Looking at the screen is not on Windows yet (ADR 0155, step 4)."
    })
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use banda_kernel::Code;

    /// The tests' compositor (`tests/compositor`): a program of the name.
    fn compositor(program: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/compositor")
            .join(program)
    }

    fn none(_: &str) -> Option<String> {
        None
    }

    fn wayland() -> Vec<(String, String)> {
        vec![("WAYLAND_DISPLAY".to_owned(), "wayland-1".to_owned())]
    }

    /// The picture `grim` takes of `part`, on the desktop `own` and
    /// `session` say.
    async fn take_as(
        grim: &Path,
        own: fn(&str) -> Option<String>,
        session: Option<crate::desktop::Session>,
        part: Part<'_>,
    ) -> Result<Vec<u8>, Refusal> {
        take(grim, &Desktop::of(own, session, false).await?, &part).await
    }

    #[tokio::test]
    async fn the_picture_is_taken_on_the_engine_s_display_or_the_one_the_session_lends() {
        let grim = compositor("grim");
        let own = |name: &str| (name == "WAYLAND_DISPLAY").then(|| "wayland-0".to_owned());
        let png = take_as(&grim, own, None, Part::Whole).await.unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        // An engine started before the graphical session has none.
        let lent = take_as(&grim, none, Some(wayland), Part::Output("DP-1")).await;
        assert_eq!(lent.unwrap(), png);
        let unknown = take_as(&grim, none, Some(wayland), Part::Output("DP-9")).await;
        assert_eq!(unknown.unwrap_err().code, Code::Invalid);
        // One window, by its place.
        let region = Part::Region("10,10 20x20".to_owned());
        let window = take_as(&grim, none, Some(wayland), region).await;
        assert_eq!(window.unwrap(), png);
    }

    #[tokio::test]
    async fn a_machine_that_cannot_says_why_and_takes_no_picture() {
        let grim = compositor("grim");
        // A server: no one is signed in to a screen.
        let server = take_as(&grim, none, Some(Vec::new), Part::Whole)
            .await
            .unwrap_err();
        assert_eq!(server.code, Code::Conflict);
        assert!(server.message.contains("No one is signed in to a screen"));
        let x11 = |name: &str| (name == "DISPLAY").then(|| ":0".to_owned());
        let x11 = take_as(&grim, x11, None, Part::Whole).await.unwrap_err();
        assert!(x11.message.contains("X11"), "{}", x11.message);
        // No grim on the machine.
        let missing = compositor("no-such-grim");
        let missing = take_as(&missing, none, Some(wayland), Part::Whole).await;
        assert!(missing.unwrap_err().message.contains("not installed"));
        // GNOME's and KDE's compositors.
        let portal = compositor("grim-without-screencopy");
        let portal = take_as(&portal, none, Some(wayland), Part::Whole).await;
        assert!(portal.unwrap_err().message.contains("GNOME and KDE"));
    }

    #[test]
    fn what_grim_says_as_it_fails_is_said_in_banda_s_words() {
        let none = untaken(
            "compositor doesn't support wlr-screencopy-unstable-v1\n",
            &Part::Whole,
        );
        assert_eq!(none.code, Code::Conflict);
        assert!(none.message.contains("GNOME and KDE"), "{}", none.message);
        let newer = untaken(
            "compositor doesn't support the screen capture protocol",
            &Part::Whole,
        );
        assert!(newer.message.contains("portal"));
        let gone = untaken("failed to create display", &Part::Whole);
        assert!(gone.message.contains("No session's screen"));
        let output = untaken("unknown output 'DP-9'", &Part::Output("DP-9"));
        assert_eq!(output.code, Code::Invalid);
        assert!(output.message.contains("\"DP-9\""));
        let other = untaken("line one\nfailed to write output", &Part::Whole);
        assert!(other.message.ends_with("failed to write output"));
    }
}
