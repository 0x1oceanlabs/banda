//! Local journal usage (ADR 0043, step 5). Only counters and metadata are
//! kept. Provider calls and model requests are never made by this reader.
mod files;
mod journal;
mod model;
mod prices;
mod runs;
mod store;

use crate::kinds::{Journal, Kind, Row};
use crate::{Harness, Harnesses};
use banda_kernel::{Error, ModuleProject};
pub use model::{UsageNow, UsageRead, UsageRow, UsageTask, UsageTokens, UsageTotal};
pub(crate) use runs::RUNS;
pub use runs::Ran;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
pub(crate) use store::{HOURS, REREAD_CODEX, TABLES, session_key};

/// The name of its listener of the accounts, which it hears only to end
/// as the machine's Project closes: the kernel keeps its place by it.
const LISTENER: &str = "usage";

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
const KEEP: i64 = 92 * DAY;

/// What one round of a scan reads before it is kept: so many bytes or
/// files, whichever comes first.
const ROUND: (u64, usize) = (64 * 1024 * 1024, 500);
/// How often a long scan says what it counted so far.
const SAY: Duration = Duration::from_secs(5);
/// How long an answer waits for a scan it asked for. One that takes
/// longer goes on, and `usage_changed` says when there is more.
const WAIT: Duration = Duration::from_secs(1);

#[derive(Clone)]
struct Source {
    id: String,
    /// The enabled entries whose journals are here, by ID and name.
    entries: Vec<(String, String)>,
    root: PathBuf,
    format: Journal,
    provider: &'static str,
}

/// Entries pointing to one journal directory share its history: adding an
/// alias must never double the totals.
fn sources(harnesses: &[Harness]) -> Vec<Source> {
    let mut sources: Vec<Source> = Vec::new();
    for h in harnesses.iter().filter(|h| h.enabled) {
        let Some((id, root, row, format)) = journals(h) else {
            continue;
        };
        let entry = (h.id.clone(), h.name.clone());
        match sources.iter_mut().find(|source| source.id == id) {
            Some(source) => source.entries.push(entry),
            None => sources.push(Source {
                id,
                entries: vec![entry],
                root,
                format,
                provider: row.id,
            }),
        }
    }
    sources
}

fn journals(h: &Harness) -> Option<(String, PathBuf, &'static Row, Journal)> {
    let row = Kind::of(h)?.row();
    let (journals, format) = row.journals?;
    let home = h.env.get("HOME").map(PathBuf::from).or_else(dirs::home_dir);
    let root = row.home(&h.env, home.as_deref())?.join(journals);
    let root = dunce::canonicalize(&root).unwrap_or(root);
    Some((format!("{}:{}", row.id, root.display()), root, row, format))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Error> {
    let done = tokio::task::spawn_blocking(work).await;
    Ok(done.map_err(std::io::Error::from)?)
}

/// What a scan changed and has not said yet. The log keeps each fact, so
/// a scan that changed nothing says none (#2922).
#[derive(Default)]
struct Said {
    changed: bool,
    at: Option<Instant>,
}
impl Said {
    /// A round of a longer scan was kept.
    async fn more(&mut self, project: &ModuleProject) -> Result<(), Error> {
        if self.changed && self.at.is_none_or(|at| at.elapsed() > SAY) {
            store::say(project).await?;
            *self = Self {
                changed: false,
                at: Some(Instant::now()),
            };
        }
        Ok(())
    }
}

/// What an answer's rows are apart by, beside the day, the entry and the
/// model.
pub(crate) enum By {
    Nothing,
    Task,
    /// By Task and session, and the records of these alone by record.
    Session(Vec<String>),
}

#[derive(Clone)]
pub(crate) struct Reader {
    harnesses: Harnesses,
    scanning: Arc<tokio::sync::Mutex<()>>,
    /// The scan that runs takes longer than an answer waits.
    behind: Arc<AtomicBool>,
}
impl Reader {
    pub fn new(harnesses: Harnesses) -> Self {
        Self {
            harnesses,
            scanning: Arc::default(),
            behind: Arc::default(),
        }
    }

    pub async fn start(&self, project: ModuleProject) -> Result<(), Error> {
        // The listener keeps only a weak Project, so closing the machine
        // releases its database even while the timer is idle.
        let mut lifetime = project.listen(LISTENER, crate::account_changed()).await?;
        let reader = self.clone();
        tokio::spawn(async move {
            let mut timer = tokio::time::interval(Duration::from_secs(60));
            loop {
                tokio::select! {
                    event=lifetime.next()=>{
                        let Ok(Some(event)) = event else { break };
                        if let Err(error) = lifetime.ack_through(event.seq).await {
                            tracing::warn!(%error, "usage's place in the log was not kept");
                        }
                    }
                    _=timer.tick()=>{
                        let Some(project)=lifetime.project() else {break;};
                        if !project.window_open(banda_kernel::Can::Act, None) {
                            reader.hear(&project).await;
                        } else if let Err(error)=reader.scan(&project).await {
                            tracing::warn!(%error,"usage journals could not be counted");
                        }
                    }
                }
            }
        });
        Ok(())
    }

    /// Counts what is new, for an answer that waits a moment at most.
    /// Whether it ended.
    async fn look(&self, project: &ModuleProject) -> Result<bool, Error> {
        let (reader, project) = (self.clone(), project.clone());
        let scan = tokio::spawn(async move { reader.scan(&project).await });
        let Ok(done) = tokio::time::timeout(WAIT, scan).await else {
            return Ok(false);
        };
        done.map_err(std::io::Error::from)??;
        Ok(true)
    }

    /// Keeps what the parts that ran sessions said of them, or leaves it
    /// for the next time. Whether a view can say more by it.
    async fn hear(&self, project: &ModuleProject) -> bool {
        let (harnesses, _) = self.harnesses.usage();
        let said = self.harnesses.said_ran();
        match runs::keep(project, &harnesses, &said).await {
            Ok(news) => news,
            Err(error) => {
                tracing::warn!(%error, "whose sessions ran was not kept");
                said.into_iter().for_each(|ran| self.harnesses.ran(ran));
                false
            }
        }
    }

    async fn scan(&self, project: &ModuleProject) -> Result<(), Error> {
        let _guard = self.scanning.lock().await;
        let mut said = Said::default();
        let done = {
            let mut work = std::pin::pin!(self.scan_all(project, &mut said));
            match tokio::time::timeout(WAIT, &mut work).await {
                Ok(done) => done,
                Err(_) => {
                    self.behind.store(true, Ordering::Relaxed);
                    work.await
                }
            }
        };
        // Who was told that it still counts hears that it ended.
        if self.behind.swap(false, Ordering::Relaxed) || said.changed {
            store::say(project).await?;
        }
        done
    }

    async fn scan_all(&self, project: &ModuleProject, said: &mut Said) -> Result<(), Error> {
        said.changed |= self.hear(project).await;
        // First, so that what is carried over is priced once.
        said.changed |= store::price(project).await?;
        let cutoff = banda_kernel::now_ms() - KEEP;
        while store::carry(project, cutoff).await? {
            said.changed = true;
            said.more(project).await?;
        }
        let (harnesses, settings) = self.harnesses.usage();
        if !settings.read {
            return Ok(());
        }
        store::prune(project, cutoff).await?;
        for source in sources(&harnesses) {
            let Some(problems) = self.scan_source(project, &source, cutoff, said).await? else {
                break;
            };
            said.changed |= store::read_done(project, source.id, problems).await?;
        }
        Ok(())
    }

    /// Reads what is new in the source's journals: what stood in its way,
    /// or none where reading was turned off meanwhile.
    async fn scan_source(
        &self,
        project: &ModuleProject,
        source: &Source,
        cutoff: i64,
        said: &mut Said,
    ) -> Result<Option<Vec<String>>, Error> {
        let mut cursors = store::cursors(project, source.id.clone()).await?;
        let root = source.root.clone();
        let found = match blocking(move || files::discover(&root)).await? {
            Ok(found) => found,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Some(vec!["No session journals found.".into()]));
            }
            Err(error) => {
                let why = format!("Cannot list session journals: {}", error.kind());
                return Ok(Some(vec![why]));
            }
        };
        let mut problems = BTreeSet::new();
        let skipped = |cursor: &files::Cursor| {
            (cursor.skipped > 0)
                .then(|| format!("{} malformed journal lines skipped.", cursor.skipped))
        };
        // The newest first, so that a first count shows the last days soon.
        let mut left = Vec::new();
        for file in found {
            let cursor = (cursors.remove(&*file.path.to_string_lossy())).unwrap_or_default();
            if file.read_by(&cursor, source.format) {
                problems.extend(skipped(&cursor));
            } else {
                left.push((file, cursor));
            }
        }
        left.sort_by_key(|(file, _)| file.modified);
        while !left.is_empty() {
            if !self.harnesses.usage().1.read {
                return Ok(None);
            }
            let format = source.format;
            let (rest, round) = blocking(move || files::round(left, format)).await?;
            left = rest;
            let mut batches = Vec::new();
            for (path, read) in round {
                match read {
                    Ok(batch) => {
                        problems.extend(skipped(&batch.cursor));
                        batches.push((path.to_string_lossy().into_owned(), batch));
                    }
                    Err(error) => {
                        problems.insert(format!(
                            "A session journal could not be read: {}",
                            error.kind()
                        ));
                    }
                }
            }
            said.changed |= store::keep(project, source, batches, cutoff).await?;
            if !left.is_empty() {
                said.more(project).await?;
            }
        }
        Ok(Some(problems.into_iter().take(20).collect()))
    }

    /// The counters kept, with `read` once what is new was looked for.
    pub async fn now(
        &self,
        project: &ModuleProject,
        since: i64,
        until: i64,
        by: By,
        read: bool,
    ) -> Result<UsageNow, Error> {
        let counting = read && !self.look(project).await?;
        let (harnesses, settings) = self.harnesses.usage();
        let sources = sources(&harnesses);
        let (at, ((total, rows, reads), owes)) = project
            .view(move |sql| {
                let view = store::view(sql, &sources, since, until, &by)?;
                Ok((view, store::owes(sql)?))
            })
            .await?;
        Ok(UsageNow {
            at,
            counting: counting || owes || self.behind.load(Ordering::Relaxed),
            reading: settings.read,
            since,
            until,
            price_revision: prices::revision(),
            total,
            rows,
            reads,
        })
    }
}
