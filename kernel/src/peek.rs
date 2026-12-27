//! What a Project's file (ADR 0184) on this machine says before it lands,
//! to a Person alone: the keys it is sealed to, and what it holds, opened
//! as its restore opens it. The file is made, and landed, by
//! [`crate::backup`].

use crate::backup::{Wrapped, contents, log_in, opened, opening, store_in};
use crate::handed;
use crate::kernel::Kernel;
use crate::project::DATABASE;
use crate::projects::{Own, banda_s_own};
use crate::{Error, Refusal};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;
use ts_rs::TS;

/// `projects.sealed_to`'s ask.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct SealedToAsk {
    /// The file, on this machine: absolute, or from the home folder.
    from: String,
}

/// What `projects.sealed_to` says of a file.
#[derive(Serialize, TS, schemars::JsonSchema)]
pub(crate) struct SealedTo {
    /// Its key as each key it was sealed to wraps it: a device tries each
    /// with its seal key, and one opens where the file was sealed to it.
    keys: Vec<Wrapped>,
}

/// `projects.peek`'s ask: a file, opened as `restore` opens it.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct PeekAsk {
    /// The file, on this machine: absolute, or from the home folder.
    from: String,
    /// The recovery phrase it was sealed to, its words as they are typed;
    /// or else `key`.
    #[serde(default)]
    #[ts(optional)]
    phrase: Option<String>,
    /// The file's own key, as a device of the Person's unwrapped it
    /// (`projects.sealed_to`).
    #[serde(default)]
    #[ts(optional)]
    key: Option<String>,
}

/// What a Project's file says it holds, before it is restored.
#[derive(Serialize, TS, schemars::JsonSchema)]
pub(crate) struct Peeked {
    /// Its Project's name where the file was made.
    name: String,
    /// When the file was made, in ms since the epoch.
    #[ts(type = "number")]
    made_at: i64,
    /// A folder it may land in, as a new Project of its name would: under
    /// Banda's root, by its name, and `-2`, `-3` on where that is there.
    folder: String,
    /// Its Project is on this machine, and the file does not come after a
    /// move that handed it on from here: it lands here only under an id of
    /// its own, as `restore` is asked.
    here: bool,
    /// The instructions it comes with, which its Agents read here only once
    /// its Person, shown them, says so (`restore`'s `instructions`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    instructions: Option<String>,
}

impl Kernel {
    /// `projects.sealed_to`: a Person's, as a restore is.
    pub(crate) async fn sealed_to(
        &self,
        ask: Own<'_>,
        asked: SealedToAsk,
    ) -> Result<SealedTo, Refusal> {
        self.persons(&ask, "opens a Project's file")?;
        let sealer = self.sealer()?;
        let file = opened(&asked.from)?;
        let keys = tokio::task::spawn_blocking(move || sealer.wrapped(Box::new(file)));
        let keys = keys.await.map_err(|_| Error::Closed)??;
        Ok(SealedTo { keys })
    }

    /// `projects.peek`: what the file `from` says it holds, opened as a
    /// restore opens it, and whether its Project is here: so that it lands
    /// only under an id of its own, unless it comes after the move that
    /// handed it on from here. Only the file's first two entries are read:
    /// what the rest holds, whole or cut short, is found as it lands. But
    /// where its epoch leaves that open, its log is read too, written aside
    /// for as long (`handed::went_past`).
    pub(crate) async fn peek(&self, ask: Own<'_>, peek: PeekAsk) -> Result<Peeked, Refusal> {
        self.persons(&ask, "opens a Project's file")?;
        let by = opening(peek.phrase, peek.key)?;
        let sealer = self.sealer()?;
        let (projects, modules) = (self.projects_data.clone(), self.runs().in_projects.clone());
        let placed = self.placed().await;
        let said = tokio::task::spawn_blocking(move || {
            let file = || sealer.open(Box::new(io::BufReader::new(opened(&peek.from)?)), &by);
            let (made_at, held, own) = contents(file()?)?;
            let here = match placed.iter().find(|(id, _)| *id == held.id) {
                None => false,
                Some((_, data)) => {
                    let at = handed::log_of(data)?;
                    let after = || -> Result<bool, Refusal> {
                        let aside = log_in(file()?, &projects)?;
                        let log = store_in(&aside.path().join(DATABASE), Some(&modules))?;
                        Ok(handed::went_past(&at, &log)?)
                    };
                    let older = handed::taken_by(&at, held.epoch)?
                        && match after() {
                            Ok(after) => after,
                            // This machine failed, or has no room to read it.
                            Err(ours) if !ours.code.is_final() => return Err(ours),
                            // Such a file does not land: its restore says why.
                            Err(_) => true,
                        };
                    !older
                }
            };
            Ok::<_, Refusal>((made_at, held.name, own, here))
        });
        let (made_at, name, own, here) = said.await.map_err(|_| Error::Closed)??;
        Ok(Peeked {
            here,
            folder: self.free_folder(&name).await.display().to_string(),
            name,
            made_at,
            instructions: Some(own.words_to_show()).filter(|words| !words.is_empty()),
        })
    }

    /// A folder under the root that is not there and is no Project's, by
    /// `name`, as `projects.create` makes one, then `-2`, `-3` on: the
    /// root's own names are passed by.
    async fn free_folder(&self, name: &str) -> PathBuf {
        let name = crate::plain_name(name).unwrap_or("Project");
        let named =
            std::iter::once(name.to_owned()).chain((2..=100).map(|n| format!("{name}-{n}")));
        for named in named.filter(|named| !banda_s_own(named)) {
            let folder = self.root.join(named);
            let gone = tokio::fs::symlink_metadata(&folder).await;
            let free = gone.is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
            if free && self.at(&folder).await.is_none() {
                return folder;
            }
        }
        self.root.join(name)
    }
}
