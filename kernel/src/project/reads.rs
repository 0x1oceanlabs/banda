//! A read of every Project of this machine (ADR 0166, decision 4), once
//! its first opening ended (#3186).

use crate::kernel::Entry;
use crate::{Project, ProjectId, Refusal};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The open Projects of `projects` but `except`, by ID and name: those an
/// Agent reads and writes to from another Project (ADR 0166, decision 4).
/// One handed on is not: it is its new machine's (ADR 0184, decision 7).
pub(crate) async fn open_projects(
    projects: &crate::kernel::Projects,
    except: Option<ProjectId>,
) -> Vec<(ProjectId, String)> {
    let projects = projects.read().await;
    let open = answering(&projects, except);
    open.map(|project| (project.id, project.manifest.lock().unwrap().name.clone()))
        .collect()
}

/// The open Projects of `projects` but `except`, handed on to none.
fn answering(
    projects: &BTreeMap<ProjectId, Entry>,
    except: Option<ProjectId>,
) -> impl Iterator<Item = &Arc<Project>> {
    projects.values().filter_map(move |entry| match entry {
        Entry::Open(project) if Some(project.id) != except && !project.store.handed_on() => {
            Some(project)
        }
        _ => None,
    })
}

/// What this machine's Projects but `except` answer `read`, once its first
/// opening ended ([`Peers::whole`](crate::peers::Peers::whole)), and which
/// gave none, each a null ([`ReadEverywhere::unanswered`](crate::ReadEverywhere)).
pub(crate) async fn read_here<F>(
    projects: &crate::kernel::Projects,
    peers: Option<&crate::peers::Peers>,
    except: Option<ProjectId>,
    read: impl Fn(ProjectId) -> F,
) -> (Vec<Value>, Vec<ProjectId>)
where
    F: std::future::Future<Output = Result<Value, Refusal>>,
{
    let whole = peers.map(crate::peers::Peers::whole);
    let untried = futures::future::OptionFuture::from(whole).await;
    // What it knows, at once: one that opens as it reads is in neither.
    let (open, gone) = {
        let known = projects.read().await;
        let open: Vec<_> = answering(&known, except).map(|open| open.id).collect();
        let missing = (known.iter())
            .filter_map(|(&id, entry)| matches!(entry, Entry::Missing { .. }).then_some(id));
        let not_yet = (untried.into_iter().flatten()).filter(|id| !known.contains_key(id));
        let gone = missing.chain(not_yet).filter(|&id| Some(id) != except);
        (open, gone.collect::<Vec<_>>())
    };
    let answers = read_each(open.iter().map(|&to| (to, read(to)))).await;
    let all: Vec<_> = (open.into_iter().zip(answers))
        .chain(gone.into_iter().map(|id| (id, None)))
        .collect();
    let unanswered = all.iter().filter(|(_, answer)| answer.is_none());
    let unanswered = unanswered.map(|&(id, _)| id).collect();
    let here = (all.into_iter()).map(|(_, answer)| answer.unwrap_or_default());
    (here.collect(), unanswered)
}

/// Runs each of `reads` at once, each within [`EACH_READS`](crate::peers::EACH_READS):
/// what each answered; none for one that refused or was late, as the log says.
async fn read_each<F>(reads: impl IntoIterator<Item = (ProjectId, F)>) -> Vec<Option<Value>>
where
    F: std::future::Future<Output = Result<Value, Refusal>>,
{
    let late = || Refusal::app_unavailable("It did not answer in time.");
    let reads = reads.into_iter().map(|(project, read)| async move {
        let read = tokio::time::timeout(crate::peers::EACH_READS, read).await;
        (read.unwrap_or_else(|_| Err(late())))
            .inspect_err(|refusal| tracing::info!(%project, %refusal, "a Project gave no answer"))
            .ok()
    });
    futures::future::join_all(reads).await
}
