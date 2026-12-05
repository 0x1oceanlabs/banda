//! The session on this machine's screen, as the engine finds it (ADR 0155,
//! decision 2): its display and its compositor's socket, from one of two
//! places, taken whole so two sessions are never mixed. The engine's own
//! variables, where their sockets answer; else the ones the user manager
//! says now, where the engine started before the graphical session, or
//! the desktop started again since and its sockets are new.

use crate::windows::Compositor;
use banda_kernel::Refusal;
use std::path::{Path, PathBuf};

/// What says the session's variables as the user manager has them now
/// (the engine's `service::session_now`).
pub type Session = fn() -> Vec<(String, String)>;

/// The variables a desktop is found by.
const NAMES: [&str; 5] = [
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XDG_RUNTIME_DIR",
    "HYPRLAND_INSTANCE_SIGNATURE",
    "SWAYSOCK",
];

/// The engine's own variables, as it was started.
pub fn own(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// One session's variables, as one place says them.
pub struct Desktop {
    vars: Vec<(String, String)>,
}

impl Desktop {
    /// The session on the screen, as the engine's `own` variables say it
    /// where they answer, or else as `session` says it now; one whose
    /// compositor answers too, where `windows` are named. Or why there is
    /// none Banda can look at.
    pub async fn of(
        own: fn(&str) -> Option<String>,
        session: Option<Session>,
        windows: bool,
    ) -> Result<Self, Refusal> {
        if !cfg!(target_os = "linux") {
            return Err(crate::take::not_yet());
        }
        let mine = Self::from(NAMES.iter().filter_map(|name| Some((*name, own(name)?))));
        let live =
            |desktop: &Self| desktop.answers() && (!windows || desktop.compositor().is_some());
        if live(&mine) {
            return Ok(mine);
        }
        let lent = match session {
            Some(session) => (tokio::task::spawn_blocking(session).await).unwrap_or_default(),
            None => Vec::new(),
        };
        // The manager does not say the runtime folder: it is the engine's.
        let runtime = mine
            .said("XDG_RUNTIME_DIR")
            .map(|runtime| ("XDG_RUNTIME_DIR", runtime));
        let manager = Self::from(
            (lent.iter())
                .map(|(name, value)| (name.as_str(), value.clone()))
                .chain(runtime),
        );
        // Where neither answers, the one with most of a display, to say
        // why: the engine's own of two alike.
        let how_live = |desktop: &Self| {
            let said = |name| desktop.said(name).is_some();
            (live(desktop), said("WAYLAND_DISPLAY"), said("DISPLAY"))
        };
        let found = if how_live(&manager) > how_live(&mine) {
            manager
        } else {
            mine
        };
        if found.said("WAYLAND_DISPLAY").is_some() {
            return Ok(found);
        }
        Err(Refusal::conflict(if found.said("DISPLAY").is_some() {
            "The session on this machine's screen is X11, and Banda looks at the screen only on \
             Wayland yet."
        } else {
            "No one is signed in to a screen on this machine, as on a server: there is no \
             screen to look at."
        }))
    }

    fn from<'a>(vars: impl Iterator<Item = (&'a str, String)>) -> Self {
        let vars = (vars.filter(|(_, value)| !value.is_empty()))
            .map(|(name, value)| (name.to_owned(), value))
            .collect();
        Self { vars }
    }

    /// The session's variable `name`, where it is set.
    pub fn said(&self, name: &str) -> Option<String> {
        (self.vars.iter())
            .find(|(named, _)| named == name)
            .map(|(_, value)| value.clone())
    }

    /// Whether its Wayland display's socket is there.
    fn answers(&self) -> bool {
        let Some(display) = self.said("WAYLAND_DISPLAY") else {
            return false;
        };
        let socket = match self.said("XDG_RUNTIME_DIR") {
            _ if Path::new(&display).is_absolute() => PathBuf::from(display),
            Some(runtime) => Path::new(&runtime).join(display),
            None => return false,
        };
        socket.exists()
    }

    /// Its compositor, where it names its windows and its socket is there.
    pub fn compositor(&self) -> Option<Compositor> {
        if let (Some(signature), Some(runtime)) = (
            self.said("HYPRLAND_INSTANCE_SIGNATURE"),
            self.said("XDG_RUNTIME_DIR"),
        ) {
            let folder = Path::new(&runtime).join("hypr").join(signature);
            if let Some(hyprland) = banda_theme::hyprland::Hyprland::at(&folder) {
                return Some(Compositor::Hyprland(hyprland));
            }
        }
        let sway = PathBuf::from(self.said("SWAYSOCK")?);
        sway.exists().then_some(Compositor::Sway(sway))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    fn desktop(vars: &[(&'static str, &str)]) -> Desktop {
        Desktop::from(
            vars.iter()
                .map(|(name, value)| (*name, (*value).to_owned())),
        )
    }

    #[test]
    fn a_desktop_answers_where_its_sockets_are_there() {
        let runtime = tempfile::tempdir().unwrap();
        let at = runtime.path().to_str().unwrap();
        std::fs::write(runtime.path().join("wayland-1"), "").unwrap();
        let live = desktop(&[("WAYLAND_DISPLAY", "wayland-1"), ("XDG_RUNTIME_DIR", at)]);
        assert!(live.answers());
        let gone = desktop(&[("WAYLAND_DISPLAY", "wayland-0"), ("XDG_RUNTIME_DIR", at)]);
        assert!(!gone.answers());

        // A Hyprland that ended, whose socket is gone, is no compositor.
        let ended = desktop(&[
            ("HYPRLAND_INSTANCE_SIGNATURE", "old"),
            ("XDG_RUNTIME_DIR", at),
        ]);
        assert!(ended.compositor().is_none());
        let folder = runtime.path().join("hypr/sig");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(".socket.sock"), "").unwrap();
        let hyprland = desktop(&[
            ("HYPRLAND_INSTANCE_SIGNATURE", "sig"),
            ("XDG_RUNTIME_DIR", at),
        ]);
        assert!(matches!(
            hyprland.compositor(),
            Some(Compositor::Hyprland(_))
        ));
        let sway = runtime.path().join("sway.sock");
        std::fs::write(&sway, "").unwrap();
        let sway = desktop(&[("SWAYSOCK", sway.to_str().unwrap())]);
        assert!(matches!(sway.compositor(), Some(Compositor::Sway(_))));
    }
}
