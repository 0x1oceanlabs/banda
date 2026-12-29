//! The pulls module: the GitHub pull requests linked to a Project's
//! Threads (ADR 0076).
//!
//! A Thread holds its pull requests; Banda never guesses them from a
//! branch. A link is made by Create PR, by an Agent's own `gh pr create`
//! (read from the end of its shell call), by its tool, or by the Person
//! (`link`). One reader a Project reads them all through `gh api graphql`,
//! batched, while something follows the Project (`watch`): open ones
//! every minute, or every five once none changed for half an hour; a
//! merged or closed one once more, then never; at once after a push from
//! a Thread's card. It works out what each needs and whose turn it is
//! (`judge`). Without `gh`, a sign-in or a pull request on GitHub, the
//! list says why in plain words, and holds none it could not read.
//!
//! What changed between two reads it says as its facts, once (`news`,
//! ADR 0159), about the pull request. Who waits on one the Tasks keep:
//! this asks for the wait of a Task that made one, and one a Task waits
//! on is read while it is open with no window open too. How such a one
//! stands it says too, in a few words, as they change (`stands`).

mod fact;
mod github;
mod heard;
mod issues;
pub mod judge;
pub mod model;
mod news;
mod reader;
pub mod shell;
mod stands;
mod steps;
mod store;
mod watch;

use banda_kernel::{
    Call, Error, Kind, Module, ModuleProject, Nothing, Participant, ProjectId, Refusal, Right,
    Stream,
};
use fact::Fact;
use model::{
    ActAsk, By, IssueActAsk, IssueAsk, IssuePage, LinkAsk, Listed, NamedAsk, Page, PageAsk, Pull,
    PullRef, TellAsk, ThreadAsk,
};
use reader::Live;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The kinds of Pane of this App an Agent may open: a pull request's and
/// an issue's, which only show (ADR 0154, decision 8).
pub const AGENT_PANES: [banda_tiling::agent::AgentPane; 2] = [
    banda_tiling::agent::AgentPane::shows("pulls.pull"),
    banda_tiling::agent::AgentPane::shows("pulls.issue"),
];

pub struct Pulls {
    /// The `gh` it reads GitHub with.
    gh: PathBuf,
    /// Each open Project's reader.
    lives: Lives,
}

/// Each open Project's reader, by its Project.
type Lives = Arc<Mutex<HashMap<ProjectId, Arc<Live>>>>;

/// Each Project's pull requests, as `pulls.watch` says them, for each
/// Person's inbox in the engine's own process (P4-5b, #5294): the pulls
/// part is built to be heard here ([`Pulls::heard_by`]).
#[derive(Clone, Default)]
pub struct HeardPulls(Lives);

impl HeardPulls {
    /// `project`'s pull requests, as [`Pulls`] says them in `pulls.watch`,
    /// and GitHub is read while this is held, as while that is; none
    /// before the part is built, or while the Project is not open.
    pub fn hear(&self, project: ProjectId) -> Option<Stream> {
        Some(self.0.lock().unwrap().get(&project)?.stream())
    }
}

impl Default for Pulls {
    fn default() -> Self {
        Self::new()
    }
}

impl Pulls {
    pub fn new() -> Self {
        Self {
            gh: PathBuf::from("gh"),
            lives: Lives::default(),
        }
    }

    /// Reads GitHub with the `gh` at `gh`, not the one on PATH.
    pub fn gh(self, gh: PathBuf) -> Self {
        Self { gh, ..self }
    }

    /// Keeps its readers where `heard` hears them.
    pub fn heard_by(self, heard: &HeardPulls) -> Self {
        Self {
            lives: heard.0.clone(),
            ..self
        }
    }

    fn live(&self, project: &ModuleProject) -> Arc<Live> {
        let mut lives = self.lives.lock().unwrap();
        lives
            .entry(project.id())
            .or_insert_with(|| Live::new(project, self.gh.clone()))
            .clone()
    }
}

banda_kernel::methods! {
    Pulls(Call) as "PullsMethods" in "pulls/" facts Fact {
        /// The Project's pull requests, the most urgent first: what GitHub
        /// last said of each, what it needs and whose turn it is, and the
        /// Threads that link it. One not read yet is read first.
        call list(Nothing) -> Listed, Read;
        /// The list now, and again each time it changes. GitHub is read
        /// while one of these is held.
        stream watch(Nothing) -> Listed, Read;
        /// Reads every open pull request of the Project again now.
        call refresh(Nothing) -> (), Read;
        /// Links a pull request to a Task, by its URL or `#42` in the
        /// Project's own repository on GitHub: Banda shows what it needs
        /// on the bar. An Agent links one to its own Task.
        command link(LinkAsk) -> Pull, Write, tool "link_pull_request";
        /// Lets go of a pull request in a Task; what made it does not
        /// link it again.
        command unlink(LinkAsk) -> (), Write, tool "unlink_pull_request";
        /// The pull requests a Task links, with what each needs: an
        /// Agent's own Task's when it asks. Not to check on CI: Banda
        /// watches them.
        call list_task(ThreadAsk) -> Vec<Pull>, Read, tool "list_task_pull_requests", was "list_thread_pull_requests";
        /// A pull request as its Pane shows it: what GitHub says of it now,
        /// its description and its conversation (ADR 0154, decision 4). By
        /// its URL, of any repository, or `#42` in the Project's own.
        call page(PageAsk) -> Page, Read;
        /// Says whether Banda tells the Agent of the Task that works on a
        /// pull request its news: the Person's switch in its Pane (ADR
        /// 0159, decision 4). An Agent lets go of one with `unlink`.
        command tell(TellAsk) -> (), Write;
        /// Takes a step on a pull request as the Person, with their own
        /// GitHub sign-in: merges it, closes it, comments on it… (ADR
        /// 0154, decision 5). The Person's alone: an Agent has no tool for it.
        call act(ActAsk) -> (), Run;
        /// An issue as its Pane shows it: its words and its conversation
        /// (ADR 0154, decision 6). By its URL or `#42`, of the Project's
        /// own repository: another's is a page on GitHub.
        call issue(IssueAsk) -> IssuePage, Read;
        /// The Project's repository on GitHub, as its remote says:
        /// `https://github.com/owner/name`. A link asks it whose issue it
        /// is, with nothing read of GitHub.
        call repository(Nothing) -> String, Read;
        /// The address of each number a reply writes bare, as `#42`: a
        /// pull request's or an issue's of the Project's repository, as
        /// GitHub says which (ADR 0154, decision 1); none for a number it
        /// has neither of, and where the repository is not on GitHub.
        call named(NamedAsk) -> Vec<Option<String>>, Read;
        /// Takes a step on an issue as the Person, with their own GitHub
        /// sign-in: closes it, opens it again, comments on it. The
        /// Person's alone: an Agent has no tool for it.
        call act_issue(IssueActAsk) -> (), Run;
    }
}

#[async_trait::async_trait]
impl Module for Pulls {
    fn name(&self) -> &'static str {
        "pulls"
    }

    fn manifest(&self) -> &'static str {
        include_str!("../../app.toml")
    }

    fn migrations(&self) -> &'static [&'static str] {
        store::MIGRATIONS
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    /// A link, once written, waits for GitHub's list of pull requests.
    fn runs_on(&self, method: &str) -> bool {
        method == "link"
    }

    fn tools(&self) -> Vec<banda_kernel::Tool> {
        Self::method_tools(self.name())
    }

    /// It hears the Threads' shell calls and turns, and the pushes from
    /// their cards, from where it last acked: a pull request an Agent
    /// made as the engine stopped is linked as it starts again.
    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        let live = self.live(&project);
        let links = project
            .listen(heard::LINKS, project.hears(heard::LINKS)?)
            .await?;
        tokio::spawn(heard::follow_agents(links, live.clone()));
        let pushes = project
            .listen(heard::PUSHES, project.hears(heard::PUSHES)?)
            .await?;
        tokio::spawn(heard::follow_git(pushes, live.clone()));
        let waits = project
            .listen(watch::WAITS, project.hears(watch::WAITS)?)
            .await?;
        tokio::spawn(watch::follow(waits, live.clone()));
        // A pull request watched for its Task is read with no window open,
        // from the Project's start (ADR 0159, decision 3).
        live.poke(false);
        Ok(())
    }

    async fn closing(&self, project: ModuleProject) {
        self.lives.lock().unwrap().remove(&project.id());
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}

impl Pulls {
    async fn list(&self, call: Call, _: Nothing) -> Result<Listed, Refusal> {
        Ok(self.live(call.project()).list().await?)
    }

    async fn watch(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(self.live(call.project()).stream())
    }

    async fn refresh(&self, call: Call, _: Nothing) -> Result<(), Refusal> {
        self.live(call.project()).poke(true);
        Ok(())
    }

    async fn link(&self, call: Call, ask: LinkAsk) -> Result<Pull, Refusal> {
        let thread = thread(&call, ask.thread.clone()).await?;
        let pull = pull_of(call.project(), &ask.pull).await?;
        let author = call.participant();
        let by = match author {
            Participant::Agent(_) => By::Agent,
            Participant::Person(_) => By::Person,
            // No machine's word is marked to run here (ADR 0182).
            Participant::Machine(_) => {
                return Err(Refusal::forbidden(
                    "Only a Person or an Agent links a pull request.",
                ));
            }
        };
        let linked = call.command(move |tx| {
            store::link(tx, author, &thread, &pull, by, None)?;
            // Another spelling of it may be linked since it was read.
            store::as_linked(tx.sql(), &pull)
        });
        let pull = linked.await?;
        let live = self.live(call.project());
        // Read first and the loop woken after: it finds it read (#2280).
        let listed = live.list().await;
        live.poke(false);
        listed?
            .pulls
            .into_iter()
            .find(|listed| listed.pull == pull)
            .ok_or_else(|| Refusal::not_found("The pull request was not linked."))
    }

    async fn unlink(&self, call: Call, ask: LinkAsk) -> Result<(), Refusal> {
        let thread = thread(&call, ask.thread.clone()).await?;
        let pull = pull_of(call.project(), &ask.pull).await?;
        let author = call.participant();
        let unlinked = call
            .command(move |tx| store::unlink(tx, author, &thread, &pull))
            .await?;
        if !unlinked {
            return Err(Refusal::not_found(
                "The Task does not link that pull request.",
            ));
        }
        self.live(call.project()).poke(false);
        Ok(())
    }

    async fn page(&self, call: Call, ask: PageAsk) -> Result<Page, Refusal> {
        let pull = pull_of(call.project(), &ask.pull).await?;
        if call.allowed(Right::Write).await.is_err() {
            its_own(call.project(), &pull).await?;
        }
        let now = banda_kernel::now_ms();
        match github::page(&self.gh, &pull, now).await {
            Ok(Some(page)) => {
                // What the Project's links say of it: whether its news is
                // told, and where an Agent's work goes. The page reads
                // without them.
                let (linked, agent) = (pull.clone(), page.next.agent.is_some());
                let (told, task) = call
                    .project()
                    .read(move |sql| {
                        let rows = store::links(sql)?;
                        let task = agent.then(|| reader::task_of(&rows, &linked)).flatten();
                        Ok((watch::told(&rows, &linked), task))
                    })
                    .await
                    .unwrap_or_default();
                Ok(Page { told, task, ..page })
            }
            Ok(None) => Err(Refusal::not_found(format!(
                "GitHub has no pull request #{} in {}.",
                pull.number, pull.repo
            ))),
            Err(missed) => Err(Refusal::conflict(missed.words())),
        }
    }

    async fn tell(&self, call: Call, ask: TellAsk) -> Result<(), Refusal> {
        let pull = pull_of(call.project(), &ask.pull).await?;
        let author = call.participant();
        // One merged or closed says nothing more to wait for.
        let read = pull.clone();
        let kept = call
            .project()
            .read(move |sql| store::read(sql, &read))
            .await?;
        if ask.on && kept.is_some_and(|(snapshot, _)| snapshot.state != model::State::Open) {
            return Err(Refusal::conflict(
                "It is merged or closed: nothing more comes of it.",
            ));
        }
        let linked = call
            .command(move |tx| watch::set(tx, author, &pull, ask.on))
            .await?;
        if !linked {
            return Err(Refusal::not_found("No Task links that pull request."));
        }
        Ok(())
    }

    async fn act(&self, call: Call, ask: ActAsk) -> Result<(), Refusal> {
        let pull = pull_of(call.project(), &ask.pull).await?;
        if matches!(&ask.step, model::Step::Comment { body } if body.trim().is_empty()) {
            return Err(Refusal::invalid("A comment has words."));
        }
        github::act(&self.gh, &pull, &ask.step, ask.seen.as_deref())
            .await
            .map_err(|missed| Refusal::conflict(missed.words()))?;
        self.live(call.project()).poke(false);
        Ok(())
    }

    async fn issue(&self, call: Call, ask: IssueAsk) -> Result<IssuePage, Refusal> {
        let at = issue_of(call.project(), &ask.issue).await?;
        match issues::page(&self.gh, &at, banda_kernel::now_ms()).await {
            Ok(Some(page)) => Ok(page),
            Ok(None) => Err(Refusal::not_found(format!(
                "GitHub has no issue #{} in {}.",
                at.number, at.repo
            ))),
            Err(missed) => Err(Refusal::conflict(missed.words())),
        }
    }

    async fn repository(&self, call: Call, _: Nothing) -> Result<String, Refusal> {
        let (host, repo) = remote(call.project()).await?;
        Ok(format!("https://{host}/{repo}"))
    }

    async fn named(&self, call: Call, ask: NamedAsk) -> Result<Vec<Option<String>>, Refusal> {
        // A Project with no repository on GitHub has no number to name.
        let Ok((host, repo)) = remote(call.project()).await else {
            return Ok(vec![None; ask.numbers.len()]);
        };
        github::named(&self.gh, &host, &repo, &ask.numbers)
            .await
            .map_err(|missed| Refusal::conflict(missed.words()))
    }

    async fn act_issue(&self, call: Call, ask: IssueActAsk) -> Result<(), Refusal> {
        let at = issue_of(call.project(), &ask.issue).await?;
        if matches!(&ask.step, model::IssueStep::Comment { body } if body.trim().is_empty()) {
            return Err(Refusal::invalid("A comment has words."));
        }
        issues::act(&self.gh, &at, &ask.step)
            .await
            .map_err(|missed| Refusal::conflict(missed.words()))
    }

    async fn list_task(&self, call: Call, ask: ThreadAsk) -> Result<Vec<Pull>, Refusal> {
        let thread = thread(&call, ask.thread).await?;
        let listed = self.live(call.project()).list().await?;
        Ok(listed
            .pulls
            .into_iter()
            .filter(|pull| pull.threads.contains(&thread))
            .collect())
    }
}

/// The Thread a call names, or its Agent's own.
async fn thread(call: &Call, named: Option<String>) -> Result<String, Refusal> {
    if let Some(thread) = named.filter(|thread| !thread.trim().is_empty()) {
        return Ok(thread);
    }
    let Participant::Agent(agent) = call.participant() else {
        return Err(Refusal::invalid(
            "Name the Task to link the pull request to.",
        ));
    };
    let agent = agent.to_string();
    call.project()
        .read(move |sql| store::thread_of(sql, &agent))
        .await?
        .ok_or_else(|| Refusal::invalid("Banda does not know this Agent's Task yet: name it."))
}

/// Whether `at` is of the repository `repo` on `host`, whose name GitHub
/// reads in any case.
fn of_repo(at: &PullRef, host: &str, repo: &str) -> bool {
    at.host == host && at.repo.eq_ignore_ascii_case(repo)
}

/// An issue of the Project's repository on GitHub, by its URL or `#42`.
/// Another repository's is refused: it stays a page on GitHub (ADR 0154,
/// decision 1).
async fn issue_of(project: &ModuleProject, text: &str) -> Result<PullRef, Refusal> {
    let (host, repo) = remote(project).await.map_err(|_| {
        Refusal::invalid("The Project's repository is not on GitHub: its issues open there.")
    })?;
    if let Some(at) = banda_forge::parse_issue_url(text) {
        return match of_repo(&at, &host, &repo) {
            true => Ok(at),
            false => Err(Refusal::invalid(
                "An issue of another repository opens on GitHub.",
            )),
        };
    }
    let Some(number) = shell::parse_number(text) else {
        return Err(Refusal::invalid(
            "An issue is its URL, or #42 in the Project's own repository.",
        ));
    };
    Ok(PullRef { host, repo, number })
}

/// A pull request by its URL, or by `#42` in the Project's repository on
/// GitHub, as its remote says; spelled as the Project links it.
async fn pull_of(project: &ModuleProject, text: &str) -> Result<PullRef, Refusal> {
    let pull = match (banda_forge::parse_url(text), shell::parse_number(text)) {
        (Some(pull), _) => pull,
        (None, Some(number)) => {
            let (host, repo) = remote(project).await?;
            PullRef { host, repo, number }
        }
        (None, None) => {
            return Err(Refusal::invalid(
                "A pull request is its URL, or #42 in the Project's own repository.",
            ));
        }
    };
    Ok(project
        .read(move |sql| store::as_linked(sql, &pull))
        .await?)
}

/// Refuses a pull request that is neither of the Project's repository nor
/// linked by a Task of it: for one who only reads, as another repository's
/// issue is for all.
async fn its_own(project: &ModuleProject, pull: &PullRef) -> Result<(), Refusal> {
    if (remote(project).await).is_ok_and(|(host, repo)| of_repo(pull, &host, &repo)) {
        return Ok(());
    }
    let rows = project.read(store::links).await?;
    let linked = |one: &PullRef| one.number == pull.number && of_repo(pull, &one.host, &one.repo);
    match rows.iter().any(|row| linked(&row.pull)) {
        true => Ok(()),
        false => Err(Refusal::invalid(
            "A pull request of another repository opens on GitHub.",
        )),
    }
}

/// The Project's repository on GitHub, from its `origin` remote, or the
/// first.
async fn remote(project: &ModuleProject) -> Result<(String, String), Refusal> {
    let folder = project.folder();
    let mut url = String::new();
    if let Ok(out) = git(&folder, &["remote", "get-url", "origin"]).await
        && out.status.success()
    {
        url = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    }
    if url.is_empty()
        && let Ok(out) = git(&folder, &["remote", "-v"]).await
    {
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        url = (text.split_whitespace().nth(1).unwrap_or_default()).to_owned();
    }
    github_repo(&url).ok_or_else(|| {
        Refusal::invalid(
            "The Project's repository is not on GitHub: link the pull request by its URL.",
        )
    })
}

/// Runs `git args` in `folder` as Banda's own (`banda_git_cli`), and says
/// what it printed.
async fn git(folder: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    let mut git = banda_git_cli::bookkeeping(folder, args).await?;
    banda_system::host::starting(|| git.output()).await
}

/// `github.com` and `owner/name`, from a remote's URL: HTTPS or SSH.
fn github_repo(url: &str) -> Option<(String, String)> {
    let url = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let (host, path) = if let Some(rest) = url.strip_prefix("git@") {
        rest.split_once(':')?
    } else {
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("ssh://git@"))?;
        rest.split_once('/')?
    };
    if host != "github.com" {
        return None;
    }
    let (owner, name) = path.split_once('/')?;
    let plain = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (plain(owner) && plain(name)).then(|| (host.to_owned(), format!("{owner}/{name}")))
}

#[cfg(test)]
mod tests {
    use super::github_repo;

    #[test]
    fn knows_a_repository_on_github_by_its_remote() {
        let repo = |url| github_repo(url).map(|(_, repo)| repo);
        assert_eq!(repo("https://github.com/o/r.git").as_deref(), Some("o/r"));
        assert_eq!(repo("git@github.com:o/r.git").as_deref(), Some("o/r"));
        assert_eq!(repo("ssh://git@github.com/o/r").as_deref(), Some("o/r"));
        assert_eq!(repo("https://gitlab.com/o/r.git"), None);
        assert_eq!(repo(""), None);
    }
}
