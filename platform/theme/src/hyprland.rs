//! Hyprland's own window settings, when Banda runs under it (ADR 0007,
//! decision 8): its rounding, border, gaps and dimming become a layer of
//! the look, so the tiles inside Banda look like the windows around it.
//!
//! Banda asks Hyprland over its socket, as `hyprctl getoption` does, so any
//! Hyprland config works, Lua or not, and listens on its event socket for
//! `configreloaded`. Hyprland runs on Linux only, so elsewhere Banda never
//! runs under it.

#[cfg(target_os = "linux")]
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(target_os = "linux")]
use std::os::unix::net::UnixStream;
use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::time::Duration;

/// The settings Banda takes: sizes in pixels, and how much windows
/// without the focus darken when Hyprland dims them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Windows {
    pub rounding: f64,
    pub border: f64,
    pub gaps: f64,
    /// `dim_strength`, when `dim_inactive` is on.
    pub dim: Option<f64>,
    /// `animations:enabled`: off, Banda's tiles hold still too.
    pub animations: bool,
}

/// A Hyprland instance: the one this program runs under, or the one
/// whose folder of sockets the device names.
#[cfg(target_os = "linux")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hyprland {
    folder: PathBuf,
}

/// None: Hyprland runs on Linux only.
#[cfg(not(target_os = "linux"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hyprland {}

#[cfg(not(target_os = "linux"))]
impl Hyprland {
    pub fn from_env() -> Option<Hyprland> {
        None
    }

    pub fn at(_: &Path) -> Option<Hyprland> {
        None
    }

    pub fn windows(&self) -> std::io::Result<Windows> {
        match *self {}
    }

    pub fn on_reload(&self, _: impl Fn() + Send + 'static) {
        match *self {}
    }

    pub fn ask(&self, _: &str) -> std::io::Result<String> {
        match *self {}
    }
}

#[cfg(target_os = "linux")]
impl Hyprland {
    /// From `HYPRLAND_INSTANCE_SIGNATURE` and `XDG_RUNTIME_DIR`, as
    /// `hyprctl` finds it; `None` outside Hyprland.
    pub fn from_env() -> Option<Hyprland> {
        let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
        Hyprland::at(&PathBuf::from(runtime).join("hypr").join(signature))
    }

    /// The instance whose sockets are in `folder`, as a device names it
    /// for a program with no session ([`crate::SystemFacts::hyprland`]);
    /// `None` when its socket is not there.
    pub fn at(folder: &Path) -> Option<Hyprland> {
        let folder = folder.to_owned();
        folder
            .join(".socket.sock")
            .exists()
            .then_some(Hyprland { folder })
    }

    pub fn windows(&self) -> std::io::Result<Windows> {
        let number = |option: &str| -> std::io::Result<f64> {
            let answer = self.ask(&format!("j/getoption {option}"))?;
            let value: serde_json::Value = serde_json::from_str(&answer).map_err(|e| {
                std::io::Error::other(format!("Hyprland's answer for {option} is not JSON: {e}"))
            })?;
            let first = |text: &str| text.split_whitespace().next()?.parse::<f64>().ok();
            value["int"]
                .as_f64()
                .or_else(|| value["float"].as_f64())
                .or_else(|| value["css"].as_str().and_then(first))
                .or_else(|| value["custom"].as_str().and_then(first))
                .ok_or_else(|| {
                    std::io::Error::other(format!("Hyprland has no number for {option}"))
                })
        };
        let on = |option: &str| -> std::io::Result<bool> {
            let answer = self.ask(&format!("j/getoption {option}"))?;
            let value: serde_json::Value =
                serde_json::from_str(&answer).unwrap_or(serde_json::Value::Null);
            Ok(value["bool"]
                .as_bool()
                .or_else(|| value["int"].as_i64().map(|n| n != 0))
                .unwrap_or(false))
        };
        Ok(Windows {
            rounding: number("decoration:rounding")?,
            border: number("general:border_size")?,
            gaps: number("general:gaps_in")?,
            dim: if on("decoration:dim_inactive")? {
                Some(number("decoration:dim_strength")?)
            } else {
                None
            },
            animations: on("animations:enabled")?,
        })
    }

    /// What Hyprland answers `request` on its socket, as `hyprctl` asks
    /// it: `j/clients` for its windows, as the screen asks (ADR 0155).
    pub fn ask(&self, request: &str) -> std::io::Result<String> {
        let mut socket = UnixStream::connect(self.folder.join(".socket.sock"))?;
        socket.set_read_timeout(Some(Duration::from_secs(2)))?;
        socket.write_all(request.as_bytes())?;
        let mut answer = String::new();
        socket.read_to_string(&mut answer)?;
        Ok(answer)
    }

    /// Calls `reloaded` each time Hyprland reloads its config, from a
    /// thread of its own, until the event socket closes.
    pub fn on_reload(&self, reloaded: impl Fn() + Send + 'static) {
        let events = self.folder.join(".socket2.sock");
        std::thread::spawn(move || {
            let Ok(socket) = UnixStream::connect(events) else {
                return;
            };
            for line in BufReader::new(socket).lines() {
                let Ok(line) = line else { return };
                if line.starts_with("configreloaded>>") {
                    reloaded();
                }
            }
        });
    }
}
