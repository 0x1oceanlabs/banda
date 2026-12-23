//! The journals of a Harness that keeps its sessions in its own home and
//! not in the Project, as Codex: how one goes on with another account, or
//! goes to another machine, with its Task (ADR 0150, decision 9) or in the
//! Project's file (ADR 0184, decision 2).
//!
//! The Project's file has them in its data, in `sessions/codex/`, each at
//! its place beneath the home's own sessions. There each waits, for a
//! machine may not be signed in to its Harness yet, until its Task's next
//! turn, or its move, takes it to the home ([`Harness::take_waiting`]).

use crate::kinds::CODEX;
use crate::list::{Harness, Harnesses, sessions_in};
use crate::shadow;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Whether any journal may wait in a Project's `data`.
pub fn journals_wait(data: &Path) -> bool {
    sessions_in(data, CODEX.id).is_dir()
}

impl Harness {
    /// Readies `session` to go on here, as it moves from the entry `from`,
    /// another account of its Harness: a Codex session forgets the hidden
    /// reasoning `from` sealed for itself, which this one cannot read
    /// (ADR 0078, decision 3). Nothing for the same entry, nor for another
    /// Harness's.
    pub async fn take_session(&self, from: &Harness, session: &str) -> std::io::Result<()> {
        if from.id == self.id || !self.row().is_some_and(|row| row.shadows) {
            return Ok(());
        }
        // An account's own home reaches the shared sessions through its shadow.
        let Some(home) = shadow::home(&self.env) else {
            return Ok(());
        };
        let session = session.to_owned();
        tokio::task::spawn_blocking(move || shadow::forget_reasoning(&home, &session).map(drop))
            .await?
    }

    /// The journal of `session` in its home, for a Harness that keeps
    /// its sessions there and not in the Project, as Codex: the file,
    /// and its place beneath the home's sessions, by which it goes to
    /// another machine (ADR 0150, decision 9). None for any other, and
    /// where there is none.
    pub async fn journal(&self, session: &str) -> std::io::Result<Option<(PathBuf, PathBuf)>> {
        let Some(home) = self.journals_home() else {
            return Ok(None);
        };
        self.shadowed().await;
        let session = session.to_owned();
        tokio::task::spawn_blocking(move || shadow::journal(&home.join("sessions"), &session))
            .await?
    }

    /// Takes the journal `from`, carried from another machine, to `at`
    /// in its home, so `session` goes on here ([`shadow::take_journal`]).
    /// Refused by a Harness that keeps no session in its home.
    pub async fn take_journal(&self, at: &Path, from: &Path, session: &str) -> std::io::Result<()> {
        let Some(home) = self.journals_home() else {
            return Err(std::io::Error::other("its sessions are not in its home"));
        };
        let (at, from, session) = (at.to_owned(), from.to_owned(), session.to_owned());
        tokio::task::spawn_blocking(move || shadow::take_journal(&home, &at, &from, &session))
            .await?
    }

    /// Takes the journal of `session` that waits in the Project's `data` to
    /// its home, so the session goes on here ([`shadow::take_waiting`]).
    /// Nothing where none waits, or for a Harness that keeps no session in
    /// its home. Whether the session goes on here: not where the home's own
    /// went on by now, unless the Thread `forks` it at a reply that one
    /// still has. Where it fails, the journal waits still.
    pub async fn take_waiting(
        &self,
        data: &Path,
        session: &str,
        forks: bool,
    ) -> std::io::Result<bool> {
        let Some(home) = self.journals_home() else {
            return Ok(true);
        };
        let (waiting, session) = (sessions_in(data, CODEX.id), session.to_owned());
        let look = (waiting.clone(), session.clone());
        let look = tokio::task::spawn_blocking(move || shadow::journal(&look.0, &look.1));
        if look.await??.is_none() {
            return Ok(true);
        }
        self.shadowed().await;
        tokio::task::spawn_blocking(move || shadow::take_waiting(&home, &waiting, &session, forks))
            .await?
    }

    /// Makes its home a shadow where no process of its account did yet: else
    /// what is put in its sessions, or looked for there, is not what the
    /// Harness's other accounts have.
    async fn shadowed(&self) {
        if let Err(error) = self.make_shadow().await {
            tracing::warn!(%error, account = self.id, "its home is no shadow");
        }
    }

    /// Its home, where its sessions stay in it: Codex's.
    fn journals_home(&self) -> Option<PathBuf> {
        let stays = self
            .row()
            .is_some_and(|row| row.sessions.is_none() && row.shadows);
        stays.then(|| shadow::home(&self.env)).flatten()
    }
}

impl Harnesses {
    /// The entry that is on of the Harness that keeps its journals in its
    /// home, for a session whose own entry is gone.
    pub fn keeps_journals(&self) -> Option<Harness> {
        self.keeping(CODEX.id)
    }

    /// Copies into `into`, a folder that goes in the Project's file as its
    /// `data` does, the journals of `sessions`, each with the entry it ran
    /// on: from the homes of those it shares its sessions with, or from
    /// every one here for an entry that is gone. One that waits in the data
    /// still is its session's, whatever a home here has. One that cannot be
    /// read, or is too large, stays out, and is logged.
    pub async fn pack_journals(
        &self,
        data: &Path,
        sessions: Vec<(String, String)>,
        into: &Path,
    ) -> std::io::Result<()> {
        let list = self.now();
        let mut homes: BTreeMap<PathBuf, HashSet<String>> = BTreeMap::new();
        for (entry, session) in sessions {
            let of = list.iter().find(|h| h.id == entry);
            let kin = |h: &&Harness| of.is_none_or(|of| of.shares_sessions(h));
            for home in list.iter().filter(kin).filter_map(Harness::journals_home) {
                homes.entry(home).or_default().insert(session.clone());
            }
        }
        let (waiting, into) = (sessions_in(data, CODEX.id), into.to_owned());
        let under = sessions_in(Path::new(""), CODEX.id);
        tokio::task::spawn_blocking(move || shadow::pack(&waiting, &homes, &into, &under)).await?
    }
}
