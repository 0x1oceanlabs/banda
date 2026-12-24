//! How the engine takes the screen's picture (ADR 0155, decision 4), with
//! what the system has. On Linux with `grim`, where the compositor has
//! wlroots' screencopy, as Hyprland and sway do; else, of the whole
//! screen, from the desktop's portal ([`crate::portal`]), as on GNOME and
//! KDE. Where it cannot, it says why in words: no one signed in to a
//! screen, a session that is X11, neither `grim` nor a portal. macOS and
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

/// Why `grim` cannot take the picture on this machine, where the portal
/// may.
#[cfg(target_os = "linux")]
enum Without {
    /// It is not installed.
    Grim,
    /// The compositor has no screencopy for it, as GNOME's and KDE's.
    Screencopy,
}

/// The screen now as a PNG, whole or its one `part`: taken by the program
/// `grim` on the `desktop`'s display, or else, of the whole screen, by the
/// desktop's portal.
#[cfg(target_os = "linux")]
pub async fn take(grim: &Path, desktop: &Desktop, part: &Part<'_>) -> Result<Vec<u8>, Refusal> {
    let without = match by_grim(grim, desktop, part).await? {
        Ok(png) => return Ok(png),
        Err(without) => without,
    };
    if !matches!(part, Part::Whole) {
        return Err(without.whole_only());
    }
    crate::portal::take()
        .await?
        .ok_or_else(|| without.nor_portal())
}

#[cfg(target_os = "linux")]
impl Without {
    /// Why no picture is taken where no portal answers either.
    fn nor_portal(self) -> Refusal {
        Refusal::conflict(match self {
            Without::Grim => {
                "Banda takes the screen's picture with grim, which is not installed on this \
                 machine, and no desktop portal takes it either. Ask your Person to install the \
                 package grim."
            }
            Without::Screencopy => {
                "This machine's desktop gives grim no picture of the screen, as GNOME and KDE do \
                 not, and no desktop portal with Screenshot answers. Ask your Person to install \
                 xdg-desktop-portal and their desktop's part of it, as xdg-desktop-portal-gnome \
                 or -kde."
            }
        })
    }

    /// Why one output or one window is not taken: the portal takes the
    /// whole screen only.
    fn whole_only(self) -> Refusal {
        Refusal::conflict(match self {
            Without::Grim => {
                "Banda takes one output or one window with grim, which is not installed on this \
                 machine. Take the whole screen, or ask your Person to install the package grim."
            }
            Without::Screencopy => {
                "This machine's desktop gives a picture of the whole screen only, by its portal, \
                 as GNOME and KDE do: take it with no output and no window."
            }
        })
    }
}

/// The screen now as a PNG, by `grim`; or, where it cannot here, why.
#[cfg(target_os = "linux")]
async fn by_grim(
    grim: &Path,
    desktop: &Desktop,
    part: &Part<'_>,
) -> Result<Result<Vec<u8>, Without>, Refusal> {
    let mut command = match banda_system::host::own(grim) {
        Ok(command) => command,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Err(Without::Grim));
        }
        Err(error) => return Err(unstarted(error)),
    };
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
    let ran = match tokio::time::timeout(WITHIN, banda_system::host::starting(|| command.output()))
        .await
    {
        Ok(Ok(ran)) => ran,
        Ok(Err(error)) => return Err(unstarted(error)),
        Err(_) => {
            return Err(Refusal::conflict(
                "grim did not take the screen's picture in 10 s. Try again.",
            ));
        }
    };
    if ran.status.success() {
        return Ok(Ok(ran.stdout));
    }
    let said = String::from_utf8_lossy(&ran.stderr);
    if said.contains("doesn't support") {
        return Ok(Err(Without::Screencopy));
    }
    Err(untaken(&said, part))
}

#[cfg(target_os = "linux")]
fn unstarted(error: std::io::Error) -> Refusal {
    Refusal::conflict(format!(
        "Banda could not start grim to take the screen's picture: {error}"
    ))
}

/// Why grim took no picture, from what it `said` as it failed.
#[cfg(target_os = "linux")]
fn untaken(said: &str, part: &Part<'_>) -> Refusal {
    let said = said.trim();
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
        // No grim on the machine: one output or window is grim's alone.
        // (The whole screen goes to the desktop's portal, which a test does
        // not ask.)
        let missing = compositor("no-such-grim");
        let desktop = Desktop::of(none, Some(wayland), false).await.unwrap();
        let by = by_grim(&missing, &desktop, &Part::Whole).await.unwrap();
        assert!(matches!(by, Err(Without::Grim)));
        let one = take(&missing, &desktop, &Part::Output("DP-1")).await;
        assert!(one.unwrap_err().message.contains("not installed"));
        // GNOME's and KDE's compositors.
        let portal = compositor("grim-without-screencopy");
        let by = by_grim(&portal, &desktop, &Part::Whole).await.unwrap();
        assert!(matches!(by, Err(Without::Screencopy)));
        let one = take(&portal, &desktop, &Part::Region("0,0 1x1".to_owned())).await;
        assert!(one.unwrap_err().message.contains("whole screen only"));
    }

    #[test]
    fn what_grim_says_as_it_fails_is_said_in_banda_s_words() {
        let gone = untaken("failed to create display", &Part::Whole);
        assert!(gone.message.contains("No session's screen"));
        let output = untaken("unknown output 'DP-9'", &Part::Output("DP-9"));
        assert_eq!(output.code, Code::Invalid);
        assert!(output.message.contains("\"DP-9\""));
        let other = untaken("line one\nfailed to write output", &Part::Whole);
        assert!(other.message.ends_with("failed to write output"));
    }
}
