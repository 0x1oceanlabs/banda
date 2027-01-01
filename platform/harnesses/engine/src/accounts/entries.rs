//! What is an Account's in the Harness list (ADR 0167, decision 3): what
//! its entry's own keys may say, the Harness it is an account of, its mark
//! and colour among the others, Omarchy's accounts over the file's, the
//! folder Banda made for it, and what the list answers about Accounts.
//! `list.rs` keeps what a Harness is and how it starts.

use super::Omarchy;
use crate::kinds::Kind;
use crate::list::{Harness, Harnesses, known};
use crate::model::{AccountKind, HarnessView, Icon};
use banda_kernel::Refusal;
use std::path::{Path, PathBuf};

/// How many colours the accounts take in turn, after their Harness's own
/// (ADR 0093, decision 3).
pub const COLOURS: usize = 4;

/// The keys of an entry that are an Account's.
pub(crate) struct Keys<'a> {
    pub id: &'a str,
    pub of: Option<&'a str>,
    pub kind: AccountKind,
    pub url: Option<&'a str>,
    pub mark: Option<&'a str>,
    pub colour: Option<u8>,
    pub icon: Option<Icon>,
}

/// Refuses what an entry's Account keys may not say.
pub(crate) fn checked(keys: Keys) -> Result<(), String> {
    let account = keys.of.is_some();
    if let Some(mark) = keys.mark
        && !(1..=2).contains(&mark.chars().count())
    {
        return Err(format!("`mark` is one or two letters, not {mark:?}"));
    }
    if let Some(colour) = keys.colour
        && colour > COLOURS as u8
    {
        return Err(format!("`colour` is 0 to {COLOURS}, not {colour}"));
    }
    if keys.url.is_some() && (keys.kind != AccountKind::Gateway || !account) {
        return Err("only a gateway's account, `of` a Harness, takes a `url`".to_owned());
    }
    // An account is of a Harness, never of another account.
    let of = keys.of.unwrap_or(keys.id);
    if let Some(icon) = keys.icon
        && let Some(owner) = icon.harness()
        && owner != of
    {
        let icon = serde_json::to_string(&icon).unwrap_or_default();
        return Err(format!(
            "`icon` {icon} is {owner}'s: an account of {of} takes its own or a neutral one"
        ));
    }
    Ok(())
}

/// The Harness `of` that the entry `id` is an account of: one above it in
/// the file, else Banda's own. It must be a Harness, not an account.
pub(crate) fn account_of(of: &str, id: &str, earlier: &[Harness]) -> Result<Harness, String> {
    if of == id {
        return Err(format!("{id:?} cannot be an account of itself"));
    }
    let found = (earlier.iter().find(|h| h.id == of).cloned())
        .or_else(|| known().into_iter().find(|known| known.id == of));
    match found {
        Some(harness) if harness.of.is_some() => Err(format!(
            "`of` names {of:?}, an account: an account is of a Harness"
        )),
        Some(harness) => Ok(harness),
        None => Err(format!(
            "`of` names {of:?}: no Harness Banda knows, nor one above in this file"
        )),
    }
}

/// Each entry's mark and colour among the others (ADR 0078, decisions 9
/// and 10). The mark is the first letter of its name; where another
/// account of the same Harness starts with that letter too, the first
/// two; where those match as well, the letter and its count. A Harness's
/// own entry takes its own colour, 0, and its accounts the four in turn
/// (ADR 0093, decision 3). What an entry names wins, and is taken from the
/// turn of those that name none.
fn looks(list: &[Harness]) -> Vec<(String, u8)> {
    let letters = |name: &str, n: usize| -> String {
        let mut chars = name.chars().filter(|c| c.is_alphanumeric());
        let first: String = chars
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .collect();
        let rest: String = chars.take(n - 1).flat_map(char::to_lowercase).collect();
        first + &rest
    };
    // Each entry's mark with one letter, and with two: what it names, else
    // its name's.
    let marks = |n| -> Vec<String> {
        (list.iter())
            .map(|h| h.mark.clone().unwrap_or_else(|| letters(&h.name, n)))
            .collect()
    };
    let (ones, twos) = (marks(1), marks(2));
    // Whether another account of the same Harness has the mark `place` has.
    let shared = |marks: &[String], place: usize| {
        (list.iter().enumerate()).any(|(at, other)| {
            at != place && other.harness() == list[place].harness() && marks[at] == marks[place]
        })
    };
    // The colours a Harness's accounts name are theirs: one that names
    // none takes, in turn, the four the others left, so an account added
    // before it repaints nothing that names its own. All four named, it
    // takes them all in turn.
    let mut named: std::collections::HashMap<&str, Vec<u8>> = Default::default();
    for one in list.iter().filter(|one| one.of.is_some()) {
        let colours = named.entry(one.harness()).or_default();
        colours.extend(
            one.colour
                .filter(|colour| (1..=COLOURS as u8).contains(colour)),
        );
    }
    let free: std::collections::HashMap<&str, Vec<u8>> = (list.iter())
        .map(|one| {
            let taken = named.get(one.harness()).map_or(&[][..], Vec::as_slice);
            let left: Vec<u8> = (1..=COLOURS as u8).filter(|c| !taken.contains(c)).collect();
            let left = if left.is_empty() {
                (1..=COLOURS as u8).collect()
            } else {
                left
            };
            (one.harness(), left)
        })
        .collect();
    (list.iter().enumerate())
        .map(|(place, harness)| {
            let unnamed_before = (list[..place].iter())
                .filter(|other| {
                    other.of.is_some()
                        && other.colour.is_none()
                        && other.harness() == harness.harness()
                })
                .count();
            let colour = harness.colour.unwrap_or(match harness.of {
                None => 0,
                Some(_) => {
                    let free = &free[harness.harness()];
                    free[unnamed_before % free.len()]
                }
            });
            let mark = if harness.mark.is_some() || !shared(&ones, place) {
                ones[place].clone()
            } else if !shared(&twos, place) {
                twos[place].clone()
            } else {
                let before = (0..place).filter(|&at| {
                    list[at].harness() == harness.harness() && twos[at] == twos[place]
                });
                format!("{}{}", ones[place], before.count() + 1)
            };
            (mark, colour)
        })
        .collect()
}

/// The entries of the file with Omarchy's accounts over them, where it has
/// any: one `excluded` is left out, unless the file lists it itself.
pub(crate) fn resolved(
    listed: &[Harness],
    omarchy: Option<&Omarchy>,
    excluded: &[String],
    accounts: bool,
) -> Vec<Harness> {
    let Some(omarchy) = omarchy else {
        return listed.to_vec();
    };
    (omarchy.merge_with(listed.to_vec(), accounts).into_iter())
        .filter(|h| !excluded.contains(&h.id) || listed.iter().any(|own| own.id == h.id))
        .collect()
}

/// `folder`, resolved, where the engine made it for an Account: it is
/// exactly the child of `root`, one of the engine's own folders, so that a
/// symlink elsewhere opens no hole. Its name is its Account's ID.
pub(crate) fn made_in(folder: &Path, root: &Path) -> Option<PathBuf> {
    let folder = dunce::canonicalize(folder).ok()?;
    let root = dunce::canonicalize(root).ok()?;
    (folder.parent() == Some(&*root)).then_some(folder)
}

/// The folder Banda made for `harness` under `root`, the engine's own
/// Account folders: its process writes there behind the fence. It is called
/// after `harness`, or after a removed Account of `listed`, whose folder
/// was connected since under a new ID.
pub(crate) fn own_folder(harness: &Harness, root: &Path, listed: &[Harness]) -> Option<PathBuf> {
    let variable = (harness.of.as_deref())
        .and_then(Kind::named)
        .and_then(|kind| kind.row().home)?;
    let removed = |id: &str| (listed.iter()).any(|one| one.id == id && one.retired.is_some());
    made_in(Path::new(harness.env.get(variable)?), root).filter(|own| {
        let name = own.file_name().and_then(|name| name.to_str());
        name.is_some_and(|name| name == harness.id || removed(name))
    })
}

/// The vendor's ID of the login `harness` was signed in as, where Banda
/// kept it.
fn holds(harness: &Harness) -> Option<&str> {
    harness.login.as_ref().map(|kept| kept.id.as_str())
}

/// Append only to a list already using built-ins. An explicit ID (even
/// retired), a separate profile or an existing native entry takes precedence.
pub(super) fn missing(list: &[Harness], candidate: &Harness) -> bool {
    !list.iter().any(|entry| {
        entry.id == candidate.id
            || entry.harness() == candidate.id
            || (candidate.carried.is_none()
                && entry.command == candidate.command
                && entry.args == candidate.args)
    })
}

pub(crate) fn include_installed<'a>(
    list: &mut Vec<Harness>,
    installed: impl IntoIterator<Item = &'a Harness>,
) {
    if !list.iter().any(|entry| {
        entry.enabled
            && entry.retired.is_none()
            && entry.of.is_none()
            && Kind::named(&entry.id).is_some_and(|kind| {
                entry
                    .cli
                    .as_ref()
                    .is_some_and(|cli| cli.program == kind.row().program)
            })
    }) {
        return;
    }
    for entry in installed {
        if missing(list, entry) {
            list.push(entry.clone());
        }
    }
}

impl Harnesses {
    /// Detect programs only. Running them and checking sign-in stays in setup.
    pub(super) fn discover(&self) {
        let installed: Vec<_> = known()
            .into_iter()
            .filter(|entry| {
                entry
                    .cli
                    .as_ref()
                    .is_some_and(|cli| crate::cli::located(&cli.program).is_some())
            })
            .collect();
        let legacy = !installed
            .iter()
            .any(|entry| entry.id == crate::kinds::ANTIGRAVITY.id)
            && crate::cli::located("gemini").is_some();
        let mut list = self.0.lock().unwrap();
        list.legacy_gemini = legacy;
        if list.installed != installed {
            list.installed = installed;
            let entries = std::mem::take(&mut list.listed);
            list.list(entries);
        }
    }

    /// Whether removing this entry would reveal an Omarchy entry underneath.
    /// Built-in primary Accounts retain the normal settings reset behaviour.
    pub fn from_omarchy(&self, id: &str) -> bool {
        let list = self.0.lock().unwrap();
        list.discover_omarchy
            && list.omarchy.as_ref().is_some_and(|omarchy| {
                omarchy.merge(known()).iter().any(|h| h.id == id)
                    && !known().iter().any(|h| h.id == id)
            })
    }

    /// The Accounts Omarchy keeps that this machine uses in place, not yet
    /// in its list: what the engine adopts once, each keeping its ID and
    /// folder, before Omarchy's are only offered (ADR 0158, decision 2).
    pub(crate) fn omarchy_entries(&self) -> Vec<Harness> {
        self.followed();
        let list = self.0.lock().unwrap();
        let listed = |id: &str| list.listed.iter().any(|h| h.id == id);
        (list.harnesses.iter())
            .filter(|h| h.of.is_some() && h.id.starts_with("omarchy-") && !listed(&h.id))
            .cloned()
            .collect()
    }

    /// The Accounts Omarchy keeps that no entry uses, once they are only
    /// offered: each as its entry would be, beside its look among the
    /// list's (ADR 0158, decision 2).
    pub fn omarchy_offers(&self) -> Vec<(Harness, HarnessView)> {
        let listed = self.now();
        let list = self.0.lock().unwrap();
        if !list.omarchy_offered || !list.discover_omarchy {
            return vec![];
        }
        // From the file's list, as the list itself is made: the one made
        // already names Omarchy's primary folder, which takes its Harness
        // out of Omarchy's hands.
        let all = resolved(
            &list.listed,
            list.omarchy.as_ref(),
            &list.excluded_omarchy,
            true,
        );
        drop(list);
        let looks = looks(&all);
        (all.into_iter().zip(looks))
            .filter(|(h, _)| h.of.is_some() && !listed.iter().any(|own| own.id == h.id))
            .map(|(harness, (mark, colour))| {
                let view = HarnessView::of(&harness, mark, colour);
                (harness, view)
            })
            .collect()
    }

    /// Takes Omarchy's Accounts off the list from now on: its programs and
    /// its primary folder stay (ADR 0158, decision 2).
    pub(crate) fn offer_omarchy(&self) {
        let mut list = self.0.lock().unwrap();
        list.omarchy_offered = true;
        let listed = list.listed.clone();
        list.list(listed);
    }

    /// An entry supplied by host discovery rather than the settings file.
    /// The settings writer materializes it before its first explicit edit.
    pub fn discovered(&self, id: &str) -> Option<Harness> {
        self.followed();
        let list = self.0.lock().unwrap();
        if list.listed.iter().any(|h| h.id == id) {
            return None;
        }
        // Older engines sharing the file need the full launch on first edit.
        if matches!(
            Kind::named(id),
            Some(Kind::Grok | Kind::OpenCode | Kind::Goose)
        ) {
            return known().into_iter().find(|entry| entry.id == id);
        }
        list.harnesses.iter().find(|h| h.id == id).cloned()
    }

    /// The entry that is on whose sessions live in `sessions`
    /// ([`Harness::sessions`]), for a Thread that comes from another
    /// machine, where its account had another ID (ADR 0116, decision 5):
    /// the Harness itself before an account of it, then as the file lists
    /// them.
    pub fn keeping(&self, sessions: &str) -> Option<Harness> {
        let list = self.now();
        let on = |h: &&Harness| h.enabled && h.retired.is_none() && h.sessions() == sessions;
        (list.iter().filter(on).find(|h| h.of.is_none()))
            .or_else(|| list.iter().find(on))
            .cloned()
    }

    /// The entry that is on a Thread that ran on entry `id`, signed in as
    /// `login`, on another machine goes on with here (ADR 0167, decision
    /// 4): the one of its Harness signed in as the same login; else one of
    /// its Harness, the entry of the same ID first, then the Harness
    /// itself, then as the file lists them, one known to hold another
    /// login last. Never one of another Harness.
    pub fn matching(
        &self,
        sessions: &str,
        id: &str,
        login: Option<&super::Login>,
    ) -> Option<Harness> {
        let list = self.now();
        let on: Vec<&Harness> = (list.iter())
            .filter(|h| h.enabled && h.retired.is_none() && h.sessions() == sessions)
            .collect();
        if let Some(login) = login
            && let Some(same) = on.iter().find(|h| holds(h) == Some(login.id.as_str()))
        {
            return Some((*same).clone());
        }
        let another =
            |h: &Harness| login.is_some_and(|login| holds(h).is_some_and(|kept| kept != login.id));
        (on.into_iter())
            .min_by_key(|h| (another(h), h.id != id, h.of.is_some()))
            .cloned()
    }

    /// Removed Accounts keep their source metadata for old sessions.
    pub fn retired(&self) -> Vec<Harness> {
        self.now()
            .iter()
            .filter(|h| h.retired.is_some())
            .cloned()
            .collect()
    }

    /// Follow later removals too, refusing a malformed cycle or destination.
    pub fn replacement(
        &self,
        id: &str,
    ) -> Result<Option<(String, banda_kernel::Participant)>, String> {
        let mut seen = std::collections::HashSet::new();
        let mut next = id.to_owned();
        let mut by = None;
        loop {
            if !seen.insert(next.clone()) {
                return Err("Account removal destinations form a cycle.".into());
            }
            let harness = self
                .find(&next)
                .ok_or_else(|| format!("Account {next} is missing."))?;
            if let Some(retired) = harness.retired {
                by.get_or_insert(retired.by);
                next = retired.to;
            } else {
                return match by {
                    Some(_) if !harness.enabled => Err(format!(
                        "Account {next} is turned off; enable it to finish moving Tasks."
                    )),
                    Some(by) => Ok(Some((next, by))),
                    None => Ok(None),
                };
            }
        }
    }

    pub fn views(&self) -> Vec<HarnessView> {
        let list = self.now();
        let looks = looks(&list);
        (list.iter().zip(looks))
            .filter(|(harness, _)| harness.retired.is_none())
            .map(|(harness, (mark, colour))| HarnessView::of(harness, mark, colour))
            .collect()
    }
}

/// Whether a new Account can be `id`, or why none can: it is a Harness's
/// own, which its entry may come to have; an entry of `list` has it, a
/// removed Account's too, as the list holds it still; or something of that
/// name is in `owned`, where Banda makes an Account's folder: one left with
/// no entry may hold a login (#3789).
fn may_take(list: &[Harness], owned: Option<&Path>, id: &str) -> Result<(), String> {
    let programs = super::omarchy::PROGRAMS;
    if Kind::named(id).is_some() || programs.iter().any(|(own, ..)| *own == id) {
        return Err(format!("The ID {id} is a Harness's own."));
    }
    if list.iter().any(|one| one.id == id) {
        return Err("That Account ID is already registered.".into());
    }
    match owned.map(|owned| owned.join(id)) {
        Some(folder) if folder.symlink_metadata().is_ok() => Err(format!(
            "{} is there already: take another ID.",
            folder.display()
        )),
        _ => Ok(()),
    }
}

impl Harnesses {
    /// Refuses `id` for a new Account where none [`may_take`] it, and any
    /// while `harnesses.toml` does not read: which IDs it has is not known
    /// then, and what is added would not show.
    pub(super) fn check_free(&self, owned: Option<&Path>, id: &str) -> Result<(), Refusal> {
        let list = (self.read())
            .map_err(|error| Refusal::conflict(format!("Correct harnesses.toml first: {error}")))?;
        may_take(&list, owned, id).map_err(Refusal::conflict)
    }
}

/// The first of `base`, `base-2`, `base-3`… that an Account [`may_take`].
pub(super) fn free_id(list: &[Harness], owned: Option<&Path>, base: &str) -> String {
    (std::iter::once(base.to_owned()))
        .chain((2..).map(|n| format!("{base}-{n}")))
        .find(|id| may_take(list, owned, id).is_ok())
        .expect("the numbers do not run out")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::listed_in;

    #[test]
    fn a_free_id_is_one_no_entry_has_nor_a_removed_one() {
        let text = concat!(
            "[[harness]]\nid = \"claude\"\n[[harness]]\nid = \"codex\"\n",
            "[[harness]]\nid = \"claude-2\"\nof = \"claude\"\n",
            "[[harness]]\nid = \"claude-4\"\nof = \"claude\"\n",
        );
        let mut list = listed_in(Path::new("h"), text).unwrap();
        let removed = list.iter_mut().find(|one| one.id == "claude-2").unwrap();
        removed.retired = Some(crate::accounts::Retirement {
            to: "claude".into(),
            by: banda_kernel::Participant::Person(banda_kernel::PersonId::new()),
        });
        let free = |base| free_id(&list, None, base);
        assert_eq!(free("z-ai"), "z-ai");
        assert_eq!(free("codex"), "codex-2");
        assert_eq!(free("claude"), "claude-3");
        // A Harness's own, though the list has no entry of it.
        assert_eq!(free_id(&[], None, "codex"), "codex-2");
        assert_eq!(free_id(&[], None, "opencode"), "opencode-2");
    }

    /// The border ADR 0167 draws: `list.rs` is what a Harness is and how it
    /// starts, and asks this module for what is an Account's.
    #[test]
    fn a_task_from_another_machine_goes_on_with_its_login_else_its_harness() {
        let login = |id: &str| format!("login = {{ id = {id:?} }}\n");
        let text = [
            "[[harness]]\nid = \"claude\"\n".to_owned(),
            format!(
                "[[harness]]\nid = \"c2\"\nof = \"claude\"\n{}",
                login("roma")
            ),
            format!(
                "[[harness]]\nid = \"c3\"\nof = \"claude\"\n{}",
                login("close")
            ),
            "[[harness]]\nid = \"codex\"\n".to_owned(),
        ]
        .concat();
        let list = Harnesses::new(listed_in(Path::new("h"), &text).unwrap());
        let said = |id: &str, login: Option<&str>| {
            let login = login.map(|id| super::super::Login {
                id: id.into(),
                email: None,
            });
            (list.matching("claude", id, login.as_ref())).map(|h| h.id)
        };
        // Its login here under another ID, not the entry of its own ID.
        assert_eq!(said("c2", Some("close")).as_deref(), Some("c3"));
        // No entry holds its login: its own ID, unless that holds another.
        assert_eq!(said("c3", Some("other")).as_deref(), Some("claude"));
        assert_eq!(said("c2", None).as_deref(), Some("c2"));
        // An ID this machine has not: the Harness itself.
        assert_eq!(said("c9", None).as_deref(), Some("claude"));
        assert_eq!(list.matching("gemini", "g", None), None);
    }

    #[test]
    fn native_acp_programs_work_without_omarchy_and_respect_explicit_entries() {
        let all = known();
        for id in ["opencode", "goose"] {
            let mut list = vec![all[0].clone()];
            include_installed(&mut list, &all);
            let entry = list.iter().find(|h| h.id == id).unwrap();
            assert_eq!(entry.command, id);
            assert_eq!(entry.args, ["acp"]);
            assert_eq!(entry.cli.as_ref().unwrap().program, id);
            assert!(entry.carried.is_none());
            let text = format!(
                "[[harness]]\nid='claude'\n[[harness]]\nid='{id}'\n\
                    enabled=false\ncommand='custom'\nargs=['acp']"
            );
            let mut list = listed_in(Path::new("h"), &text).unwrap();
            include_installed(&mut list, &all);
            let mut entries = list.iter().filter(|h| h.id == id);
            let entry = entries.next().unwrap();
            assert!(!entry.enabled);
            assert_eq!(entry.command, "custom");
            assert!(entries.next().is_none());
        }
    }

    #[test]
    fn opencode_keeps_an_old_omarchy_opt_out() {
        let root = tempfile::tempdir().unwrap();
        let list = Harnesses::new(vec![known().remove(0)]);
        let mut state = list.0.lock().unwrap();
        state.omarchy = Some(Omarchy::fixture(
            root.path().join("home"),
            root.path().join("state"),
        ));
        state.installed = known();
        state.excluded_omarchy.push("opencode".into());
        drop(state);
        assert!(list.find("opencode").is_none());
        list.0.lock().unwrap().excluded_omarchy.clear();
        assert!(list.find("opencode").is_some());
        list.0.lock().unwrap().discover_omarchy = false;
        assert!(list.find("opencode").is_none());
    }

    #[test]
    fn discovery_respects_entries_and_custom_only_lists() {
        let all = known();
        let mut list = vec![all[1].clone(), all[0].clone()];
        list[1].enabled = false;
        include_installed(&mut list, &all);
        include_installed(&mut list, &all);
        assert_eq!(list.len(), all.len());
        assert_eq!(list[0].id, "codex");
        assert!(!list[1].enabled);
        let mut custom = listed_in(
            Path::new("h"),
            "[[harness]]\nid = \"fake\"\nname = \"Fake\"\ncommand = \"fake\"",
        )
        .unwrap();
        include_installed(&mut custom, &all);
        assert_eq!(custom.len(), 1);
    }

    #[test]
    fn the_list_works_out_nothing_of_an_account_itself() {
        let list = include_str!("../list.rs");
        let (list_code, _tests) = list.split_once("#[cfg(test)]\nmod tests").unwrap();
        let files = [
            ("list.rs", list_code),
            ("list/file.rs", include_str!("../list/file.rs")),
            ("list/limits.rs", include_str!("../list/limits.rs")),
            ("list/native.rs", include_str!("../list/native.rs")),
        ];
        for (file, code) in files {
            for own in [
                "fn account_of",
                "fn looks",
                "fn views",
                "fn keeping",
                "fn retired",
                "fn free_id",
                "fn may_take",
                "fn replacement",
                "fn from_omarchy",
                "fn discovered",
                ".merge(",
                "COLOURS",
            ] {
                assert!(
                    !code.contains(own),
                    "`{own}` in {file} is an Account's: accounts/entries.rs"
                );
            }
        }
    }

    #[test]
    fn omarchy_accounts_follow_metadata_and_explicit_removal() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let state = root.path().join("accounts");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(state.join("claude/c2")).unwrap();
        let registry = state.join("claude.json");
        std::fs::write(&registry, r#"{"accounts":[{"id":"c2","label":"C2"}]}"#).unwrap();
        let list = Harnesses::known();
        list.0.lock().unwrap().omarchy = Some(crate::accounts::Omarchy::fixture(home, state));
        let account = list.find("omarchy-claude-c2").unwrap();
        assert!(list.from_omarchy(&account.id));
        assert!(list.discovered(&account.id).is_some());
        list.0
            .lock()
            .unwrap()
            .excluded_omarchy
            .push(account.id.clone());
        assert!(list.find(&account.id).is_none());
        list.0.lock().unwrap().listed.push(account.clone());
        assert!(
            list.find(&account.id).is_some(),
            "an explicit entry overrides exclusion"
        );
        list.0.lock().unwrap().listed.pop();
        list.0.lock().unwrap().excluded_omarchy.clear();
        list.0.lock().unwrap().discover_omarchy = false;
        assert!(list.find(&account.id).is_none());
        list.0.lock().unwrap().discover_omarchy = true;
        std::fs::write(&registry, r#"{"accounts":[]}"#).unwrap();
        assert!(list.find(&account.id).is_none());
        assert!(!root.path().join("harnesses.toml").exists());
    }

    #[test]
    fn omarchy_s_accounts_are_adopted_as_they_are_then_only_offered() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let state = root.path().join("accounts");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        for id in ["c2", "c3"] {
            std::fs::create_dir_all(state.join("claude").join(id)).unwrap();
        }
        let registry = state.join("claude.json");
        let accounts =
            r#"{"accounts":[{"id":"c1","label":"C1","primary":true},{"id":"c2","label":"C2"}]}"#;
        std::fs::write(&registry, accounts).unwrap();
        let list = Harnesses::known();
        list.0.lock().unwrap().omarchy = Some(crate::accounts::Omarchy::fixture(home, state));
        // Used in place today: the engine writes it into its list as it is.
        let today = list.omarchy_entries();
        assert_eq!(
            today.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(),
            ["omarchy-claude-c2"]
        );
        list.0.lock().unwrap().listed.push(today[0].clone());
        assert!(list.omarchy_entries().is_empty(), "a listed one is adopted");
        list.offer_omarchy();
        assert!(list.find("omarchy-claude-c2").is_some(), "it keeps its ID");
        // One Omarchy adds later is no entry here.
        let both = r#"{"accounts":[{"id":"c1","label":"C1","primary":true},{"id":"c2","label":"C2"},{"id":"c3","label":"C3"}]}"#;
        std::fs::write(&registry, both).unwrap();
        assert!(list.find("omarchy-claude-c3").is_none());
        assert!(list.omarchy_entries().is_empty());
        // It is offered instead, with its look; the adopted one is not.
        let offers = list.omarchy_offers();
        assert_eq!(
            offers
                .iter()
                .map(|(h, v)| (h.id.as_str(), v.name.as_str()))
                .collect::<Vec<_>>(),
            [("omarchy-claude-c3", "C3")]
        );
    }

    #[test]
    fn of_names_a_harness_above_or_banda_s() {
        let wrong = |text: &str| listed_in(Path::new("h"), text).unwrap_err().message;
        assert!(wrong("[[harness]]\nid = \"a\"\nof = \"gemini\"\n").contains("no Harness"));
        assert!(wrong("[[harness]]\nid = \"claude\"\nof = \"claude\"\n").contains("itself"));
        let chained =
            "[[harness]]\nid = \"a\"\nof = \"claude\"\n[[harness]]\nid = \"b\"\nof = \"a\"\n";
        assert!(wrong(chained).contains("an account is of a Harness"));
        let mine = "[[harness]]\nid = \"gemini\"\nname = \"Gemini\"\ncommand = \"gemini-acp\"\n\
                    [[harness]]\nid = \"g2\"\nof = \"gemini\"\nname = \"Work\"\n";
        let mine = listed_in(Path::new("h"), mine).unwrap();
        assert_eq!(
            (mine[1].command.as_str(), mine[1].harness()),
            ("gemini-acp", "gemini")
        );
        assert!(
            wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\nmark = \"ABC\"\n").contains("`mark`")
        );
        assert!(
            wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\ncolour = 5\n").contains("`colour`")
        );
        assert!(
            wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\nkind = \"free\"\n")
                .contains("`subscription`")
        );
    }

    #[test]
    fn an_account_that_names_its_colour_repaints_none_of_the_others() {
        let colours = |text: &str| -> Vec<u8> {
            let list = Harnesses::new(listed_in(Path::new("h"), text).unwrap());
            (list.views().into_iter()).map(|view| view.colour).collect()
        };
        let found = "[[harness]]\nid = \"c2\"\nof = \"claude\"\n\
                     [[harness]]\nid = \"c3\"\nof = \"claude\"\n";
        let before = colours(&format!("[[harness]]\nid = \"claude\"\n{found}"));
        // Added in the window, which names its colour, before the found two.
        let after = colours(&format!(
            "[[harness]]\nid = \"claude\"\n\
             [[harness]]\nid = \"c4\"\nof = \"claude\"\ncolour = 3\n{found}"
        ));
        assert_eq!(before, [0, 1, 2]);
        assert_eq!(after, [0, 3, 1, 2]);
    }

    #[test]
    fn marks_are_first_letters_and_accounts_take_the_four_colours_in_turn() {
        let entry = |id: &str, of: &str, name: &str| {
            format!("[[harness]]\nid = {id:?}\nof = {of:?}\nname = {name:?}\n")
        };
        let text = [
            "[[harness]]\nid = \"claude\"\n".to_owned(),
            entry("work", "claude", "Work"),
            entry("wild", "claude", "wild one"),
            "[[harness]]\nid = \"codex\"\n".to_owned(),
            entry("api", "claude", "API"),
            entry("work-2", "codex", "Work"),
            entry("again", "claude", "Wild"),
            entry("fifth", "claude", "Fifth"),
            "[[harness]]\nid = \"own\"\nof = \"claude\"\nname = \"Ж\"\nmark = \"Я\"\ncolour = 2\n"
                .to_owned(),
        ]
        .concat();
        let list = Harnesses::new(listed_in(Path::new("h"), &text).unwrap());
        let looks: Vec<_> = (list.views().into_iter())
            .map(|view| (view.mark, view.colour))
            .collect();
        assert_eq!(
            looks,
            [
                ("C".into(), 0),  // Claude Code's own entry: its own colour
                ("Wo".into(), 1), // Work and wild one share W
                ("W1".into(), 3), // wild one and Wild share Wi too; 2 is Я's
                ("C".into(), 0),  // Codex's own entry
                ("A".into(), 4),  // Claude's third account, whatever lies between
                ("W".into(), 1),  // Codex's first account: alone among Codex's
                ("W2".into(), 1), // the three free colours begin again
                ("F".into(), 3),
                ("Я".into(), 2), // what its entry names
            ]
        );
        let views = list.views();
        assert_eq!(views[1].harness, "claude");
        assert_eq!(views[0].harness, "claude");
        assert_eq!(views[5].harness, "codex");
    }

    #[test]
    fn an_account_takes_its_kinds_icon_unless_its_entry_names_one() {
        let text = concat!(
            "[[harness]]\nid = \"claude\"\n",
            "[[harness]]\nid = \"api\"\nof = \"claude\"\nkind = \"api\"\n",
            "[[harness]]\nid = \"router\"\nof = \"codex\"\nkind = \"gateway\"\n",
            "[[harness]]\nid = \"codex\"\n",
            "[[harness]]\nid = \"work\"\nof = \"codex\"\nicon = \"chatgpt\"\ncolour = 0\n",
            "[[harness]]\nid = \"home\"\nof = \"codex\"\nicon = \"personal\"\n",
            "[[harness]]\nid = \"other\"\nname = \"Other\"\ncommand = \"other-acp\"\n",
        );
        let list = Harnesses::new(listed_in(Path::new("h"), text).unwrap());
        let icons: Vec<_> = (list.views().into_iter())
            .map(|view| (view.icon, view.colour))
            .collect();
        assert_eq!(
            icons,
            [
                (Some(Icon::ClaudeCode), 0),
                (Some(Icon::Key), 1),
                (Some(Icon::Gateway), 1), // a gateway's models may be anyone's
                (Some(Icon::Codex), 0),
                (Some(Icon::Chatgpt), 0),
                (Some(Icon::Personal), 2), // the second of Codex's that name no colour
                (None, 0),                 // no icons for it: its letters
            ]
        );
    }

    #[test]
    fn an_icon_of_another_harness_or_a_sixth_colour_is_refused() {
        let wrong = |text: &str| listed_in(Path::new("h"), text).unwrap_err().message;
        let codex_on_claude = "[[harness]]\nid = \"a\"\nof = \"claude\"\nicon = \"codex\"\n";
        assert!(wrong(codex_on_claude).contains("`icon` \"codex\" is codex's"));
        let claude_on_other =
            "[[harness]]\nid = \"o\"\nname = \"O\"\ncommand = \"o\"\nicon = \"claude\"\n";
        assert!(wrong(claude_on_other).contains("`icon`"));
        let pony = wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\nicon = \"pony\"\n");
        assert!(
            pony.contains("`pony`, expected one of `claude-code`"),
            "{pony}"
        );
        assert!(wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\ncolour = 5\n").contains("0 to 4"));
    }
}
