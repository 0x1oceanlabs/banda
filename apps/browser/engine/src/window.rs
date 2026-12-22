//! The step that lets the window's own Chromium have its sandbox, where the
//! window runs without it: `banda browser setup --window <AppImage>`.
//!
//! The window knows whether it runs so, as only it sees how it was started;
//! what this system asks for it is said here, beside the same step for the
//! Agents' Chromium (`chromium.rs`): a profile for the program, which
//! Ubuntu's AppArmor asks of one that uses user namespaces. It names the
//! AppImage where it is, with its version left open, as an update puts a
//! new file beside the old one. One that was moved or renamed since is
//! asked for again.

use crate::chromium::{AppArmor, allow, hashed, nameable};
use serde::Serialize;
use std::path::Path;
use std::time::UNIX_EPOCH;
use ts_rs::TS;

/// Where the step that brings back the sandbox the window's pages miss
/// stands: what `--check` prints, as JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum WindowStep {
    /// The Person runs `line` once, in a terminal.
    Needed { line: String },
    /// They ran it at `at`, in milliseconds since the epoch: Banda has
    /// only to start again. Where it did since and that did not help, they
    /// run `line` once more, which loads it anew.
    Taken {
        line: String,
        #[ts(type = "number")]
        at: u64,
    },
    /// Banda has none for this system, or for a file in such a place.
    None,
}

/// The step as a line of a terminal, for the AppImage `image`.
pub fn command(image: &Path) -> String {
    let image = image.display().to_string().replace('\'', r"'\''");
    format!("banda browser setup --window '{image}'")
}

/// Where the step stands for the window of the AppImage `image`. One moved
/// while it runs still has one: taking it says where to ([`setup`]).
pub fn step(apparmor: &AppArmor, image: &Path) -> WindowStep {
    if !apparmor.restricts() || !nameable(image) {
        return WindowStep::None;
    }
    let line = command(image);
    if !image.exists() {
        return WindowStep::Needed { line };
    }
    let Some((name, at)) = named(image) else {
        return WindowStep::None;
    };
    let Some(put) = apparmor.put(&name, &at) else {
        return WindowStep::Needed { line };
    };
    let since = put.duration_since(UNIX_EPOCH).unwrap_or_default();
    WindowStep::Taken {
        line,
        at: u64::try_from(since.as_millis()).unwrap_or(u64::MAX),
    }
}

/// Takes the step on the Person's terminal, with `sudo`; `say` gets each
/// line for the Person. One taken before is taken again, as the system may
/// have the profile's file and not have loaded it.
pub fn setup(apparmor: &AppArmor, image: &Path, mut say: impl FnMut(&str)) -> Result<(), String> {
    if !apparmor.restricts() {
        return Err("This system keeps Chromium's sandbox from no program: \
                    Banda has no step to take here."
            .to_owned());
    }
    if !image.exists() {
        return Err(format!(
            "{} is not there now. Open Banda from where it is, and run the command its \
             Settings show then.",
            image.display()
        ));
    }
    let (name, at) = named(image).ok_or_else(|| {
        format!(
            "{} is no file an AppArmor profile can name as it is.",
            image.display()
        )
    })?;
    let (file, text) = apparmor.profile(&name, &at, ABOUT);
    say(&format!(
        "This system keeps Chromium's sandbox from programs it has no profile for. \
         Banda writes one for its window, {}, with sudo.",
        file.display()
    ));
    allow(apparmor, &file, &text)
}

const ABOUT: &str = "# Lets Banda's window use user namespaces, which Chromium's sandbox needs\n\
                     # and this system keeps from programs it has no profile for. Written by\n\
                     # `banda browser setup --window`. Nothing else is changed.\n";

/// The profile's name for the AppImage `image`, and the path it is for:
/// the file where it really is, its version left open where its name holds
/// one, as each release's does. The name is the path's own, so two
/// accounts here, or two places, each keep theirs. None where there is no
/// such file, or a profile cannot name it.
fn named(image: &Path) -> Option<(String, String)> {
    let image = dunce::canonicalize(image).ok()?;
    if !image.is_file() || !nameable(&image) {
        return None;
    }
    let (folder, file) = (image.parent()?.to_str()?, image.file_name()?.to_str()?);
    let at = match released(file) {
        // A digit first: `banda-*` would be Banda Dev's files too.
        Some((app, rest)) => format!("{folder}/{app}-[0-9]*{rest}"),
        // A name the Person gave it, which an update keeps.
        None => image.to_str()?.to_owned(),
    };
    Some((hashed("banda-window", at.as_bytes()), at))
}

/// A release's file, `banda-dev-0.5189.0-x86_64.AppImage`, by what is before
/// its version and after it: `banda-dev` and `-x86_64.AppImage`. None for a
/// file of another name.
fn released(file: &str) -> Option<(&str, &str)> {
    let version = file.find(|c: char| c.is_ascii_digit())?;
    let app = file[..version].strip_suffix('-')?;
    let ours = app == "banda" || app.starts_with("banda-");
    let plain = app.chars().all(|c| c.is_ascii_lowercase() || c == '-');
    let arch = file.strip_suffix(".AppImage")?.rfind('-')?;
    (ours && plain && arch > version).then(|| (app, &file[arch..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A system whose guard of user namespaces is on or not, and a folder
    /// of a Person's with an AppImage in it.
    struct Machine {
        root: tempfile::TempDir,
        apparmor: AppArmor,
    }

    impl Machine {
        fn new(restricts: bool) -> Machine {
            let root = tempfile::tempdir().unwrap();
            let at = |name: &str| root.path().join(name);
            std::fs::create_dir_all(at("profiles")).unwrap();
            std::fs::create_dir_all(at("Apps")).unwrap();
            std::fs::write(at("restricts"), if restricts { "1\n" } else { "0\n" }).unwrap();
            let apparmor = AppArmor {
                restricts: at("restricts"),
                profiles: at("profiles"),
                ..AppArmor::default()
            };
            Machine { root, apparmor }
        }

        fn file(&self, name: &str) -> PathBuf {
            let file = self.root.path().join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, "").unwrap();
            file
        }

        /// The profile for `image` put where it goes, as the step does.
        #[cfg(target_os = "linux")]
        fn takes(&self, image: &Path) -> String {
            let (name, at) = named(image).unwrap();
            let (file, text) = self.apparmor.profile(&name, &at, ABOUT);
            std::fs::write(file, &text).unwrap();
            text
        }

        fn step(&self, image: &Path) -> WindowStep {
            step(&self.apparmor, image)
        }

        /// Whether the step is still to take for `image`, by its own line.
        #[cfg(target_os = "linux")]
        fn needs(&self, image: &Path) -> bool {
            let line = command(image);
            self.step(image) == WindowStep::Needed { line }
        }

        #[cfg(target_os = "linux")]
        fn taken(&self, image: &Path) -> bool {
            matches!(self.step(image), WindowStep::Taken { line, at } if line == command(image) && at > 0)
        }
    }

    #[test]
    fn a_release_s_file_is_known_by_its_app_whatever_its_version() {
        for (file, app, rest) in [
            (
                "banda-0.5189.0-x86_64.AppImage",
                "banda",
                "-x86_64.AppImage",
            ),
            (
                "banda-dev-0.1.0-dev.420-arm64.AppImage",
                "banda-dev",
                "-arm64.AppImage",
            ),
        ] {
            assert_eq!(released(file), Some((app, rest)), "{file}");
        }
        for file in [
            "banda.AppImage",
            "Banda-1.2.3-x86_64.AppImage",
            "bandage-1.2.3-x86_64.AppImage",
            "banda-1.2.3.AppImage",
            "banda-1.2.3-x86_64.zip",
            "1-x.AppImage",
        ] {
            assert_eq!(released(file), None, "{file}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn once_taken_it_holds_for_the_next_version_beside_it_and_for_no_other_place() {
        let machine = Machine::new(true);
        let image = machine.file("Apps/banda-0.1.0-x86_64.AppImage");
        assert!(machine.needs(&image));
        let text = machine.takes(&image);
        let folder = dunce::canonicalize(machine.root.path().join("Apps")).unwrap();
        let line = format!(
            " \"{}/banda-[0-9]*-x86_64.AppImage\" flags=(unconfined) {{\n  userns,\n",
            folder.display()
        );
        assert!(text.contains(&line), "{text}");
        assert!(machine.taken(&image));

        let next = machine.file("Apps/banda-0.2.0-x86_64.AppImage");
        assert!(machine.taken(&next));
        // Moved or renamed since, it is asked for again; so is Banda Dev's.
        for elsewhere in [
            "bin/banda-0.1.0-x86_64.AppImage",
            "Apps/mine.AppImage",
            "Apps/banda-dev-0.1.0-x86_64.AppImage",
        ] {
            assert!(machine.needs(&machine.file(elsewhere)));
        }
        // The one moved leaves the first its own, as another account's.
        let moved = machine.root.path().join("bin/banda-0.1.0-x86_64.AppImage");
        machine.takes(&moved);
        for each in [&moved, &image] {
            assert!(machine.taken(each));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_the_person_gave_it_is_named_whole() {
        let machine = Machine::new(true);
        let image = machine.file("Apps/mine.AppImage");
        let text = machine.takes(&image);
        assert!(text.contains("/Apps/mine.AppImage\" flags"), "{text}");
        assert!(text.contains("\nprofile banda-window-"), "{text}");
        assert!(machine.taken(&image));
        assert!(machine.needs(&machine.file("Apps/other.AppImage")));
        // Reached by a link, it is the same file.
        let link = machine.root.path().join("link.AppImage");
        std::os::unix::fs::symlink(&image, &link).unwrap();
        assert!(machine.taken(&link));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_path_from_the_folder_one_stands_in_is_made_whole() {
        // A test stands in its crate's folder.
        let (_, at) = named(Path::new("Cargo.toml")).unwrap();
        let whole = dunce::canonicalize("Cargo.toml").unwrap();
        assert_eq!(Path::new(&at), whole);
    }

    #[test]
    fn there_is_no_step_where_the_system_asks_none_or_a_profile_cannot_name_the_file() {
        let free = Machine::new(false);
        let image = free.file("Apps/banda-0.1.0-x86_64.AppImage");
        assert_eq!(free.step(&image), WindowStep::None);
        let said = setup(&free.apparmor, &image, |_| {}).unwrap_err();
        assert!(said.ends_with("Banda has no step to take here."), "{said}");

        #[cfg(target_os = "linux")]
        {
            let machine = Machine::new(true);
            // Moved while its window runs, it is asked for from its place.
            let gone = machine.root.path().join("gone.AppImage");
            assert!(machine.needs(&gone));
            let said = setup(&machine.apparmor, &gone, |_| {}).unwrap_err();
            assert!(said.contains("is not there now. Open Banda from"), "{said}");
            let odd = machine.file("odd'place/banda-0.1.0-x86_64.AppImage");
            assert_eq!(machine.step(&odd), WindowStep::None);
            assert_eq!(machine.step(&odd.with_file_name("gone")), WindowStep::None);
            let said = setup(&machine.apparmor, &odd, |_| {}).unwrap_err();
            assert!(said.ends_with("can name as it is."), "{said}");
        }
    }
}
