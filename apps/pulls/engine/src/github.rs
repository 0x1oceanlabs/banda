//! Reading pull requests from GitHub (ADR 0076, decision 2): one GraphQL
//! query for every pull request a Project links on one host, signed in as
//! the Person is. Through `gh`; where the fence holds, which runs no `gh`
//! an Agent could change (ADR 0083), the engine asks GitHub's API itself,
//! with the token gh keeps ([`banda_system::gh`]).

use crate::model::{
    Check, Checks, Counted, How, LeftQueue, Page, PullRef, Ran, Review, Said, Snapshot, Spoke,
    State, Step,
};
use crate::steps;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::Duration;

/// How long one read may take.
const LIMIT: Duration = Duration::from_secs(30);

/// Why GitHub could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missed {
    /// No `gh`: the Person mends it, and the bar says nothing meanwhile.
    NoGh,
    /// No sign-in to GitHub, or one it refused, which the Person mends
    /// too, as the two below (#4396).
    SignedOut,
    /// The keyring that holds gh's sign-in is locked: unlocking it is
    /// enough.
    Locked,
    /// gh's sign-in could not be read: why, the engine's log says.
    Unread,
    /// GitHub asks Banda to wait.
    RateLimited,
    /// Anything else: the network, GitHub. It reads again later.
    Failed(String),
}

impl Missed {
    pub fn words(&self) -> String {
        match self {
            Missed::Failed(words) => words.clone(),
            Missed::NoGh => {
                "Banda reads pull requests with the GitHub CLI, gh, which is not installed.".into()
            }
            Missed::RateLimited => "GitHub asks Banda to wait before reading again.".into(),
            Missed::SignedOut => {
                "Sign in to GitHub with `gh auth login` to see pull requests.".into()
            }
            Missed::Locked => "Your GitHub sign-in is in this machine's keyring, which is \
                               locked: unlock it to see pull requests."
                .into(),
            Missed::Unread => {
                "Banda could not read your GitHub sign-in on this machine: pull requests wait for \
                 it."
                .into()
            }
        }
    }
}

/// Why `banda_system::gh::token` read no token, by its error's kind: what
/// it said besides is the engine's log's, not the Person's.
fn unsigned(error: std::io::Error) -> Missed {
    match error.kind() {
        std::io::ErrorKind::NotFound => Missed::SignedOut,
        std::io::ErrorKind::PermissionDenied => Missed::Locked,
        _ => Missed::Unread,
    }
}

/// What one read found: each pull request asked that GitHub knows, and
/// the login of the account `gh` is signed in as.
pub struct Read {
    pub pulls: HashMap<PullRef, Snapshot>,
}

/// Reads `pulls`, all on one host, with the `gh` at `gh`, at `now`; where
/// the fence holds, from GitHub's API ([`asked_api`]).
pub async fn read(gh: &Path, pulls: &[PullRef], now: i64) -> Result<Read, Missed> {
    read_where(gh, pulls, now, banda_system::host::guarded(), api).await
}

/// [`read`], with `gh` where not `guarded`, else from the API at the
/// address `at` names for a host.
async fn read_where(
    gh: &Path,
    pulls: &[PullRef],
    now: i64,
    guarded: bool,
    at: impl Fn(&str) -> String,
) -> Result<Read, Missed> {
    let Some(host) = pulls.first().map(|pull| pull.host.clone()) else {
        return Ok(Read {
            pulls: HashMap::new(),
        });
    };
    let (query, names) = query(pulls);
    let answer = asked(gh, &host, &query, guarded, at).await?;
    Ok(parse(&answer, &names, now))
}

/// What GitHub on `host` answers `query` with: through `gh`, or, where
/// `guarded`, from the API at the address `at` names.
async fn asked(
    gh: &Path,
    host: &str,
    query: &str,
    guarded: bool,
    at: impl Fn(&str) -> String,
) -> Result<Value, Missed> {
    match guarded {
        true => {
            let token = banda_system::gh::token(host).await.map_err(unsigned)?;
            asked_api(&at(host), token, query).await
        }
        false => asked_gh(gh, host, query).await,
    }
}

/// One pull request with its words and conversation (ADR 0154, decision
/// 4), at `now`. None where GitHub has no such pull request.
pub async fn page(gh: &Path, pull: &PullRef, now: i64) -> Result<Option<Page>, Missed> {
    let Some(query) = page_query(pull) else {
        return Ok(None);
    };
    let answer = ask(gh, &pull.host, &query).await?;
    Ok(parse_page(&answer, pull, now))
}

/// The query for one pull request's Pane; none for a name GitHub would
/// not take.
fn page_query(pull: &PullRef) -> Option<String> {
    let (owner, name) = owner_and_name(&pull.repo)?;
    Some(format!(
        "query {{ viewer {{ login }} repository(owner: \"{owner}\", name: \"{name}\") {{ \
         pullRequest(number: {}) {{ {} {PAGE} {COMMENTS} {} }} }} }}",
        pull.number,
        fields(),
        steps::FIELDS
    ))
}

/// Takes `step` on `pull` as the Person, with their own sign-in
/// (ADR 0154, decision 5). What GitHub refuses comes back in its words.
pub async fn act(gh: &Path, pull: &PullRef, step: &Step, seen: Option<&str>) -> Result<(), Missed> {
    let gone = || {
        Missed::Failed(format!(
            "GitHub has no pull request #{} in {}.",
            pull.number, pull.repo
        ))
    };
    let (owner, name) = owner_and_name(&pull.repo).ok_or_else(gone)?;
    let ids = ask(gh, &pull.host, &steps::ids_query(owner, name, pull)).await?;
    let node = &ids["data"]["repository"]["pullRequest"];
    let id = node["id"].as_str().ok_or_else(gone)?;
    let branch = node["headRef"]["id"].as_str();
    let mutation = steps::mutation(step, id, branch, seen)
        .ok_or_else(|| Missed::Failed("Its branch is gone already.".into()))?;
    took(&ask(gh, &pull.host, &mutation).await?)
}

/// Whether GitHub took a mutation, by its `answer`: refused, its words.
pub(crate) fn took(answer: &Value) -> Result<(), Missed> {
    match steps::refused(answer) {
        Some(words) => Err(Missed::Failed(words)),
        None => Ok(()),
    }
}

/// A repository's owner and name, as a query may hold them: none for a
/// name with a character GitHub's names have not, which would end the
/// query's string.
pub(crate) fn owner_and_name(repo: &str) -> Option<(&str, &str)> {
    let (owner, name) = repo.split_once('/')?;
    let plain = |part: &str| {
        part.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (plain(owner) && plain(name)).then_some((owner, name))
}

/// A pull request's Pane as GitHub's answer has it.
fn parse_page(answer: &Value, pull: &PullRef, now: i64) -> Option<Page> {
    let data = &answer["data"];
    let node = &data["repository"]["pullRequest"];
    let viewer = data["viewer"]["login"].as_str().unwrap_or_default();
    let snapshot = snapshot(node, viewer, now)?;
    let checks = checks(contexts(&node["commits"]["nodes"][0]["commit"]));
    let ways = steps::ways(&node["repository"]);
    let url = node["url"]
        .as_str()
        .map_or_else(|| pull.url(), str::to_owned);
    let standing = steps::Standing {
        url: &url,
        snapshot: &snapshot,
        checks: &checks,
        merge_state: node["mergeStateStatus"].as_str().unwrap_or_default(),
        ways: &ways,
        may: steps::May::of(node),
    };
    let next = steps::next(&standing);
    let more = steps::more(&standing, &next);
    Some(Page {
        pull: pull.clone(),
        url,
        author: login(node),
        body: node["body"].as_str().unwrap_or_default().to_owned(),
        created_at: time(&node["createdAt"]).unwrap_or(now),
        snapshot,
        checks,
        next,
        more,
        ways,
        head_oid: node["headRefOid"].as_str().unwrap_or_default().to_owned(),
        base_oid: node["baseRefOid"].as_str().unwrap_or_default().to_owned(),
        files: node["changedFiles"].as_u64().unwrap_or_default() as u32,
        told: None,
        // The Project's links say it, not GitHub.
        task: None,
        comments: said(node, now),
    })
}

/// The comments of `node`'s conversation, a pull request's or an issue's
/// read with [`COMMENTS`], the oldest first.
pub(crate) fn said(node: &Value, now: i64) -> Vec<Said> {
    let comments = node["comments"]["nodes"].as_array();
    comments
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|said| Said {
            author: login(said),
            body: said["body"].as_str().unwrap_or_default().to_owned(),
            at: time(&said["createdAt"]).unwrap_or(now),
        })
        .collect()
}

/// Asks `host`'s GitHub `query`, as the Person: through their `gh`, or
/// behind the fence with their token.
pub(crate) async fn ask(gh: &Path, host: &str, query: &str) -> Result<Value, Missed> {
    asked(gh, host, query, banda_system::host::guarded(), api).await
}

/// At most this many numbers are asked of GitHub in one query.
const NAMED: usize = 50;

/// The address of each of `numbers` in `repo` on `host`, a pull request's
/// or an issue's as GitHub says which; none for a number it has neither
/// of. A query asks [`NAMED`] of them, so many numbers take several.
pub(crate) async fn named(
    gh: &Path,
    host: &str,
    repo: &str,
    numbers: &[u32],
) -> Result<Vec<Option<String>>, Missed> {
    let Some((owner, name)) = owner_and_name(repo) else {
        return Ok(vec![None; numbers.len()]);
    };
    let mut found = Vec::with_capacity(numbers.len());
    for asked in numbers.chunks(NAMED) {
        let each: String = asked
            .iter()
            .map(|number| {
                format!(
                    "n{number}: issueOrPullRequest(number: {number}) \
                     {{ ... on Issue {{ url }} ... on PullRequest {{ url }} }} "
                )
            })
            .collect();
        let query =
            format!("query {{ repository(owner: \"{owner}\", name: \"{name}\") {{ {each}}} }}");
        found.extend(addresses(&ask(gh, host, &query).await?, asked));
    }
    Ok(found)
}

/// The address of each number `asked` in GitHub's `answer` to [`named`].
fn addresses(answer: &Value, asked: &[u32]) -> Vec<Option<String>> {
    let found = &answer["data"]["repository"];
    let address = |number: &u32| {
        found[format!("n{number}")]["url"]
            .as_str()
            .map(str::to_owned)
    };
    asked.iter().map(address).collect()
}

/// Who wrote `node`, by their login; empty for a deleted account.
pub(crate) fn login(node: &Value) -> String {
    node["author"]["login"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// The address of `host`'s GraphQL API: github.com's own, a GitHub
/// Enterprise Cloud's under `api.`, and a server's under `/api`.
fn api(host: &str) -> String {
    if host == banda_system::gh::GITHUB {
        return "https://api.github.com/graphql".to_owned();
    }
    match host.ends_with(".ghe.com") {
        true => format!("https://api.{host}/graphql"),
        false => format!("https://{host}/api/graphql"),
    }
}

/// What the GraphQL API at `url` answers `query` with, asked with `token`.
async fn asked_api(url: &str, token: String, query: &str) -> Result<Value, Missed> {
    let client = banda_system::https::client().map_err(Missed::Failed)?;
    let body = serde_json::json!({ "query": query }).to_string();
    let asked = client
        .post(url)
        .bearer_auth(token)
        .header("Content-Type", "application/json")
        .timeout(LIMIT)
        .body(body)
        .send();
    let answer = match asked.await {
        Ok(answer) => answer,
        Err(error) if error.is_timeout() => {
            return Err(Missed::Failed("GitHub took too long to answer.".into()));
        }
        Err(error) => {
            let cause = banda_system::https::cause(&error);
            return Err(Missed::Failed(format!("GitHub could not be read: {cause}")));
        }
    };
    let status = answer.status().as_u16();
    let text = answer.text().await.unwrap_or_default();
    let read = serde_json::from_str::<Value>(&text).ok();
    match status {
        200..=299 => read.ok_or_else(|| Missed::Failed("GitHub's answer was not JSON.".into())),
        _ => {
            let said = read.as_ref().and_then(|read| read["message"].as_str());
            let said = said.unwrap_or("it answered with an error").to_owned();
            let words = format!("GitHub could not be read: {said} ({status})");
            Err(http_error(status, words))
        }
    }
}

/// What an HTTP `status` says went wrong, from the API or from gh.
fn http_error(status: u16, words: String) -> Missed {
    match status {
        401 => Missed::SignedOut,
        429 => Missed::RateLimited,
        403 if words.to_ascii_lowercase().contains("rate limit") => Missed::RateLimited,
        _ => Missed::Failed(words),
    }
}

/// What the `gh` at `gh` answers `query` with on `host`.
async fn asked_gh(gh: &Path, host: &str, query: &str) -> Result<Value, Missed> {
    // Found on the host's PATH as it is now, as the engine finds its own.
    let mut command = banda_system::host::own(gh).map_err(|_| Missed::NoGh)?;
    command
        .args(["api", "graphql", "--hostname", host, "-f"])
        .arg(format!("query={query}"))
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .stdin(std::process::Stdio::null());
    let output = match tokio::time::timeout(
        LIMIT,
        banda_system::host::starting(|| command.output()),
    )
    .await
    {
        Err(_) => return Err(Missed::Failed("GitHub took too long to answer.".into())),
        Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(Missed::NoGh);
        }
        Ok(Err(error)) => return Err(Missed::Failed(format!("gh did not run: {error}"))),
        Ok(Ok(output)) => output,
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        // GitHub answers a pull request it does not know with an error,
        // and the others still.
        let failure = missed(&stderr, &stdout);
        if let Ok(answer) = serde_json::from_str::<Value>(&stdout) {
            if answer.get("data").is_some_and(|data| !data.is_null()) {
                return Ok(answer);
            }
            // GitHub's own words, before gh's.
            if answer.get("data").is_some() || matches!(failure, Missed::Failed(_)) {
                took(&answer)?;
            }
        }
        return Err(failure);
    }
    serde_json::from_str(&stdout)
        .map_err(|_| Missed::Failed("GitHub's answer was not JSON.".into()))
}

/// What `gh`'s words say went wrong.
fn missed(stderr: &str, stdout: &str) -> Missed {
    let line = stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("gh failed");
    let words = format!("GitHub could not be read: {line}");
    if let Some((_, code)) = line.rsplit_once("(HTTP ")
        && let Some(status) = code.strip_suffix(')').and_then(|code| code.parse().ok())
    {
        return http_error(status, words);
    }
    let said = format!("{stderr}\n{stdout}").to_ascii_lowercase();
    if said.contains("rate limit") {
        return Missed::RateLimited;
    }
    if said.contains("gh auth login") || said.contains("not logged") || said.contains("http 401") {
        return Missed::SignedOut;
    }
    Missed::Failed(words)
}

/// The fields a pull request's Pane reads besides [`FIELDS`].
const PAGE: &str = "body createdAt author { login } baseRefOid changedFiles";

/// A conversation's comments, the last 50: a pull request's and an
/// issue's.
pub(crate) const COMMENTS: &str =
    "comments(last: 50) { nodes { body createdAt author { login } } }";

/// The checks of a commit.
const CHECKS: &str = "statusCheckRollup { contexts(first: 100) { nodes { \
__typename ... on CheckRun { name status conclusion startedAt completedAt detailsUrl \
checkSuite { status workflowRun { workflow { name } } } } \
... on StatusContext { context state createdAt targetUrl } } } }";

/// The fields read of each pull request, besides its checks and those of
/// the merge queue it last left ([`fields`]).
const FIELDS: &str = "number url title state isDraft headRefName headRefOid baseRefName additions deletions \
updatedAt mergedAt closedAt mergeable reviewDecision autoMergeRequest { enabledAt } isInMergeQueue \
reviewRequests(first: 20) { nodes { requestedReviewer { ... on User { login } } } } \
said: comments(last: 20) { nodes { createdAt author { __typename login } } } \
reviews(last: 20) { nodes { submittedAt state author { login } } }";

/// What is read of each pull request.
fn fields() -> String {
    format!(
        "{FIELDS} commits(last: 1) {{ nodes {{ commit {{ {CHECKS} }} }} }} \
         left: timelineItems(last: 1, itemTypes: [REMOVED_FROM_MERGE_QUEUE_EVENT]) {{ nodes {{ \
         ... on RemovedFromMergeQueueEvent {{ createdAt reason actor {{ login }} \
         beforeCommit {{ oid {CHECKS} }} }} }} }}"
    )
}

/// One query for every pull request in `pulls`, and the alias each is
/// answered under: `r0 { p0 }`. A name GitHub would not take is left out.
fn query(pulls: &[PullRef]) -> (String, BTreeMap<(String, String), PullRef>) {
    let mut repos: BTreeMap<&str, Vec<&PullRef>> = BTreeMap::new();
    for pull in pulls {
        repos.entry(pull.repo.as_str()).or_default().push(pull);
    }
    let mut names = BTreeMap::new();
    let mut query = String::from("query { viewer { login } ");
    for (r, (repo, pulls)) in repos.into_iter().enumerate() {
        let Some((owner, name)) = owner_and_name(repo) else {
            continue;
        };
        query.push_str(&format!(
            "r{r}: repository(owner: \"{owner}\", name: \"{name}\") {{ "
        ));
        for (p, pull) in pulls.into_iter().enumerate() {
            query.push_str(&format!(
                "p{p}: pullRequest(number: {}) {{ ...Pull }} ",
                pull.number
            ));
            names.insert((format!("r{r}"), format!("p{p}")), pull.clone());
        }
        query.push_str("} ");
    }
    // Once, however many there are: gh takes the query as an argument,
    // and Windows holds a command to 32 767 characters.
    query.push_str(&format!(
        "}} fragment Pull on PullRequest {{ {} }}",
        fields()
    ));
    (query, names)
}

/// Each pull request GitHub answered, by the aliases it was asked under.
fn parse(answer: &Value, names: &BTreeMap<(String, String), PullRef>, now: i64) -> Read {
    let data = &answer["data"];
    let viewer = data["viewer"]["login"].as_str().unwrap_or_default();
    let pulls = names
        .iter()
        .filter_map(|((r, p), pull)| {
            let node = &data[r][p];
            snapshot(node, viewer, now).map(|snapshot| (pull.clone(), snapshot))
        })
        .collect();
    Read { pulls }
}

/// One pull request as GitHub's answer has it.
fn snapshot(node: &Value, viewer: &str, now: i64) -> Option<Snapshot> {
    let state = match node["state"].as_str()? {
        "MERGED" => State::Merged,
        "CLOSED" => State::Closed,
        _ => State::Open,
    };
    let text = |field: &str| node[field].as_str().unwrap_or_default().to_owned();
    let count = |field: &str| u32::try_from(node[field].as_u64().unwrap_or(0)).unwrap_or(u32::MAX);
    let contexts = contexts(&node["commits"]["nodes"][0]["commit"]);
    let (checks, counted) = rollup(contexts);
    // A suite of no workflow may stand open for ever, with nothing to run.
    let to_come = contexts.iter().any(|context| {
        let suite = &context["checkSuite"];
        !suite["workflowRun"].is_null()
            && suite["status"].as_str().is_some_and(|it| it != "COMPLETED")
    });
    let failed = failed(contexts);
    let review = match node["reviewDecision"].as_str() {
        Some("APPROVED") => Some(Review::Approved),
        Some("CHANGES_REQUESTED") => Some(Review::ChangesRequested),
        Some("REVIEW_REQUIRED") => Some(Review::Required),
        _ => None,
    };
    let asked_of_you = !viewer.is_empty()
        && node["reviewRequests"]["nodes"]
            .as_array()
            .is_some_and(|asked| {
                asked
                    .iter()
                    .any(|a| a["requestedReviewer"]["login"].as_str() == Some(viewer))
            });
    Some(Snapshot {
        spoke: spoke(node, viewer),
        state,
        draft: node["isDraft"].as_bool().unwrap_or(false),
        title: text("title"),
        head: text("headRefName"),
        commit: text("headRefOid"),
        base: text("baseRefName"),
        checks,
        counted,
        to_come,
        end_said: None,
        failed,
        review,
        checks_due: None,
        asked_of_you,
        conflicts: node["mergeable"].as_str() == Some("CONFLICTING"),
        auto_merge: !node["autoMergeRequest"].is_null(),
        queued: node["isInMergeQueue"].as_bool().unwrap_or(false),
        left_queue: left_queue(&node["left"]["nodes"][0]),
        additions: count("additions"),
        deletions: count("deletions"),
        updated_at: time(&node["updatedAt"]).unwrap_or(now),
        merged_at: time(&node["mergedAt"]),
        closed_at: time(&node["closedAt"]),
        synced_at: now,
    })
}

/// The checks of `commit`, as [`CHECKS`] reads them.
fn contexts(commit: &Value) -> &[Value] {
    let contexts = commit["statusCheckRollup"]["contexts"]["nodes"].as_array();
    contexts.map(Vec::as_slice).unwrap_or_default()
}

/// The checks that failed, by their names.
fn failed(contexts: &[Value]) -> Vec<String> {
    let checks = checks(contexts).into_iter();
    let failed = checks.filter(|check| check.ran == Ran::Failed);
    failed.map(|check| check.name).collect()
}

/// How a pull request left its merge queue, of GitHub's event of it: none
/// where it was merged, which GitHub calls a leaving too.
fn left_queue(event: &Value) -> Option<LeftQueue> {
    let why = event["reason"].as_str()?;
    if matches!(why, "merged" | "already_merged") {
        return None;
    }
    let commit = &event["beforeCommit"];
    Some(LeftQueue {
        at: time(&event["createdAt"])?,
        why: why.to_owned(),
        by: event["actor"]["login"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        commit: commit["oid"].as_str().unwrap_or_default().to_owned(),
        failed: failed(contexts(commit)),
    })
}

/// The last comment or review on `node` of someone else than `viewer`,
/// the Person's account, whose own Agents write as it. A bot's comment
/// is no one's word, as a deploy's link on every pull request; its
/// review is. None while that account is not known: Banda would tell an
/// Agent of its own words.
fn spoke(node: &Value, viewer: &str) -> Option<Spoke> {
    if viewer.is_empty() {
        return None;
    }
    let said = |list: &str, when: &'static str| {
        let nodes = node[list]["nodes"].as_array().cloned().unwrap_or_default();
        nodes.into_iter().filter_map(move |one| {
            let by = one["author"]["login"].as_str()?.to_owned();
            let how = match one["state"].as_str() {
                None if one["author"]["__typename"] == "Bot" => return None,
                None => How::Commented,
                Some("APPROVED") => How::Approved,
                Some("CHANGES_REQUESTED") => How::ChangesRequested,
                Some("COMMENTED") => How::Reviewed,
                // Pending or dismissed: no one's word yet, or no more.
                Some(_) => return None,
            };
            Some(Spoke {
                by,
                how,
                at: time(&one[when])?,
            })
        })
    };
    // Its comments by another name: the Pane's query asks for them too,
    // with their words.
    said("said", "createdAt")
        .chain(said("reviews", "submittedAt"))
        .filter(|spoke| spoke.by != viewer)
        .max_by_key(|spoke| spoke.at)
}

/// The checks summed up (ADR 0076, decision 2): any failure or cancel is
/// failing, else any still running is running, else any success is
/// passing. A check run again counts once, its newest run.
pub fn rollup(contexts: &[Value]) -> (Option<Checks>, Counted) {
    let mut counted = Counted::default();
    for check in checks(contexts) {
        counted.total += 1;
        match check.ran {
            Ran::Passed => counted.passed += 1,
            Ran::Failed => counted.failed += 1,
            Ran::Running => counted.running += 1,
            Ran::Skipped => {}
        }
    }
    let summed = if counted.failed > 0 {
        Some(Checks::Failing)
    } else if counted.running > 0 {
        Some(Checks::Running)
    } else if counted.passed > 0 {
        Some(Checks::Passing)
    } else {
        None
    };
    (summed, counted)
}

/// The checks one by one, each its newest run: the failed first, then
/// the running, the passed and the skipped, each by its name.
pub fn checks(contexts: &[Value]) -> Vec<Check> {
    // By what it is a run of, with GitHub's own time to tell the newest:
    // its text sorts as its time does. A status and a check run of one
    // name are two checks, so the key says which it is.
    let mut newest: HashMap<String, (String, Check)> = HashMap::new();
    for context in contexts {
        let text = |field: &str| context[field].as_str().map(str::to_owned);
        let (key, when, check) = if context["__typename"] == "StatusContext" {
            let ran = match context["state"].as_str() {
                Some("SUCCESS") => Ran::Passed,
                Some("FAILURE" | "ERROR") => Ran::Failed,
                _ => Ran::Running,
            };
            let check = Check {
                name: text("context").unwrap_or_default(),
                ran,
                url: text("targetUrl"),
                // GitHub says when a status was set, not when its work began.
                started_at: None,
                ended_at: time(&context["createdAt"]).filter(|_| ran != Ran::Running),
            };
            (format!("status:{}", check.name), text("createdAt"), check)
        } else {
            let ran = if context["status"].as_str() != Some("COMPLETED") {
                Ran::Running
            } else {
                match context["conclusion"].as_str() {
                    Some("SUCCESS") => Ran::Passed,
                    Some("FAILURE" | "CANCELLED" | "TIMED_OUT" | "STARTUP_FAILURE") => Ran::Failed,
                    Some("ACTION_REQUIRED") => Ran::Running,
                    _ => Ran::Skipped,
                }
            };
            let workflow = context["checkSuite"]["workflowRun"]["workflow"]["name"]
                .as_str()
                .unwrap_or_default();
            let name = context["name"].as_str().unwrap_or_default();
            let check = Check {
                // A run of no workflow, as an App's own check, has its name alone.
                name: if workflow.is_empty() {
                    name.to_owned()
                } else {
                    format!("{workflow}/{name}")
                },
                ran,
                url: text("detailsUrl"),
                started_at: time(&context["startedAt"]),
                ended_at: time(&context["completedAt"]),
            };
            (format!("{workflow}/{name}"), text("startedAt"), check)
        };
        let when = when.unwrap_or_default();
        match newest.get(&key) {
            Some((was, _)) if *was > when => {}
            _ => {
                newest.insert(key, (when, check));
            }
        }
    }
    let mut checks: Vec<Check> = newest.into_values().map(|(_, check)| check).collect();
    checks.sort_by(|a, b| (a.ran, &a.name).cmp(&(b.ran, &b.name)));
    checks
}

/// GitHub's `2026-11-06T10:00:00Z`, in ms since the epoch.
pub(crate) fn time(value: &Value) -> Option<i64> {
    let text = value.as_str()?;
    let (date, clock) = text.trim_end_matches('Z').split_once('T')?;
    let mut date = date.split('-').map(str::parse::<i64>);
    let (year, month, day) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
    let clock = clock.split('.').next()?;
    let mut clock = clock.split(':').map(str::parse::<i64>);
    let (hour, minute, second) = (
        clock.next()?.ok()?,
        clock.next()?.ok()?,
        clock.next()?.ok()?,
    );
    // Days from the civil date, as Howard Hinnant's algorithm counts them.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Turn;
    use serde_json::json;

    #[test]
    fn a_bare_number_has_the_address_github_says_and_none_where_it_has_neither() {
        let answer = json!({
            "data": {"repository": {
                "n7": {"url": "https://github.com/o/r/pull/7"},
                "n8": null,
                "n9": {"url": "https://github.com/o/r/issues/9"},
            }},
            "errors": [{"message": "Could not resolve to an issue or pull request"}],
        });
        let pull = Some("https://github.com/o/r/pull/7".to_owned());
        let issue = Some("https://github.com/o/r/issues/9".to_owned());
        assert_eq!(addresses(&answer, &[7, 8, 9]), [pull, None, issue]);
    }

    #[test]
    fn the_last_word_is_someone_elses_and_no_one_s_while_the_account_is_not_known() {
        let node = json!({
            "said": {"nodes": [
                {"createdAt": "2026-11-06T10:00:00Z", "author": {"login": "octo"}},
                {"createdAt": "2026-11-06T12:00:00Z", "author": {"login": "me"}},
                {"createdAt": "2026-11-06T14:00:00Z",
                 "author": {"__typename": "Bot", "login": "vercel"}},
            ]},
            "reviews": {"nodes": [
                {"submittedAt": "2026-11-06T11:00:00Z", "state": "CHANGES_REQUESTED",
                 "author": {"login": "kit"}},
                {"submittedAt": "2026-11-06T13:00:00Z", "state": "PENDING",
                 "author": {"login": "kit"}},
            ]},
        });
        let last = spoke(&node, "me").unwrap();
        assert_eq!((last.by.as_str(), last.how), ("kit", How::ChangesRequested));
        assert_eq!(spoke(&node, "kit").unwrap().by, "me");
        assert_eq!(spoke(&node, ""), None);
        assert_eq!(spoke(&json!({}), "me"), None);
    }

    /// GitHub may say no auto-merge while it stands in the queue (#5787).
    #[test]
    fn one_in_the_merge_queue_is_not_the_persons_turn() {
        let mut node = json!({
            "state": "OPEN", "isDraft": false, "mergeable": "MERGEABLE",
            "reviewDecision": null, "autoMergeRequest": null, "isInMergeQueue": true,
        });
        let turn = |node: &Value| {
            let read = snapshot(node, "me", 0).unwrap();
            crate::judge::turn(crate::judge::need(&read), &read, true, false)
        };
        assert_eq!(turn(&node), Turn::Waiting);
        node["isInMergeQueue"] = false.into();
        assert_eq!(turn(&node), Turn::Person);
    }

    #[test]
    fn lists_the_checks_one_by_one_the_failed_first() {
        let contexts = [
            serde_json::json!({ "__typename": "CheckRun", "name": "web", "status": "COMPLETED",
                "conclusion": "SUCCESS", "startedAt": "2026-11-06T10:00:00Z",
                "completedAt": "2026-11-06T10:04:00Z", "detailsUrl": "https://ci.test/web",
                "checkSuite": { "workflowRun": { "workflow": { "name": "ci" } } } }),
            // A run again: the newer one stands, the older is not listed.
            serde_json::json!({ "__typename": "CheckRun", "name": "window", "status": "COMPLETED",
                "conclusion": "SUCCESS", "startedAt": "2026-11-06T10:00:00Z",
                "checkSuite": { "workflowRun": { "workflow": { "name": "ci" } } } }),
            serde_json::json!({ "__typename": "CheckRun", "name": "window", "status": "COMPLETED",
                "conclusion": "FAILURE", "startedAt": "2026-11-06T11:00:00Z",
                "checkSuite": { "workflowRun": { "workflow": { "name": "ci" } } } }),
            serde_json::json!({ "__typename": "CheckRun", "name": "rust", "status": "IN_PROGRESS",
                "startedAt": "2026-11-06T10:00:00Z",
                "checkSuite": { "workflowRun": { "workflow": { "name": "ci" } } } }),
            serde_json::json!({ "__typename": "CheckRun", "name": "Preview", "status": "COMPLETED",
                "conclusion": "NEUTRAL", "startedAt": "2026-11-06T10:00:00Z" }),
            // A status and a check run of one name are two checks.
            serde_json::json!({ "__typename": "CheckRun", "name": "Vercel", "status": "COMPLETED",
                "conclusion": "FAILURE", "startedAt": "2026-11-06T09:00:00Z" }),
            serde_json::json!({ "__typename": "StatusContext", "context": "Vercel",
                "state": "SUCCESS", "createdAt": "2026-11-06T10:01:00Z",
                "targetUrl": "https://vercel.test/d" }),
        ];
        let listed = checks(&contexts);
        let said: Vec<(&str, Ran)> = listed.iter().map(|c| (c.name.as_str(), c.ran)).collect();
        assert_eq!(
            said,
            [
                ("Vercel", Ran::Failed),
                ("ci/window", Ran::Failed),
                ("ci/rust", Ran::Running),
                ("Vercel", Ran::Passed),
                ("ci/web", Ran::Passed),
                ("Preview", Ran::Skipped),
            ]
        );
        let web = &listed[4];
        assert_eq!(web.url.as_deref(), Some("https://ci.test/web"));
        assert_eq!(
            web.ended_at.unwrap() - web.started_at.unwrap(),
            4 * 60 * 1000
        );
        assert_eq!(listed[2].ended_at, None);
        assert_eq!(listed[3].url.as_deref(), Some("https://vercel.test/d"));
        assert_eq!(listed[3].started_at, None);
    }

    #[test]
    fn sums_up_the_checks_a_re_run_counted_once() {
        let run = |name: &str, started: &str, status: &str, conclusion: Value| {
            json!({"__typename": "CheckRun", "name": name, "status": status,
                   "conclusion": conclusion, "startedAt": started,
                   "checkSuite": {"workflowRun": {"workflow": {"name": "CI"}}}})
        };
        // e2e failed, then passed when run again.
        let contexts = [
            run("e2e", "2026-11-06T10:00:00Z", "COMPLETED", json!("FAILURE")),
            run("e2e", "2026-11-06T10:20:00Z", "COMPLETED", json!("SUCCESS")),
            run(
                "lint",
                "2026-11-06T10:00:00Z",
                "COMPLETED",
                json!("SUCCESS"),
            ),
            run(
                "docs",
                "2026-11-06T10:00:00Z",
                "COMPLETED",
                json!("SKIPPED"),
            ),
        ];
        let (checks, counted) = rollup(&contexts);
        assert_eq!(checks, Some(Checks::Passing));
        assert_eq!((counted.passed, counted.failed, counted.total), (2, 0, 3));

        let mut contexts = contexts.to_vec();
        contexts.push(run(
            "macos",
            "2026-11-06T10:30:00Z",
            "IN_PROGRESS",
            Value::Null,
        ));
        assert_eq!(rollup(&contexts).0, Some(Checks::Running));
        contexts.push(
            json!({"__typename": "StatusContext", "context": "ci/legacy",
                             "state": "ERROR", "createdAt": "2026-11-06T10:00:00Z"}),
        );
        assert_eq!(rollup(&contexts).0, Some(Checks::Failing));
        assert_eq!(rollup(&[]).0, None);
    }

    #[test]
    fn reads_github_s_time() {
        assert_eq!(time(&json!("1970-01-01T00:00:00Z")), Some(0));
        assert_eq!(
            time(&json!("2026-11-06T10:00:00Z")),
            Some(1_793_959_200_000)
        );
        assert_eq!(time(&json!(null)), None);
    }

    #[test]
    fn a_pull_requests_pane_reads_its_words_and_conversation() {
        let pull = PullRef {
            host: "github.com".into(),
            repo: "o/r".into(),
            number: 7,
        };
        let query = page_query(&pull).unwrap();
        assert!(query.contains("repository(owner: \"o\", name: \"r\")"));
        assert!(query.contains("pullRequest(number: 7)") && query.contains("comments(last: 50)"));
        // Asked twice with other arguments, a field needs a name of its own
        // each time, or GitHub refuses the query.
        assert_eq!(query.matches("comments(").count(), 2, "{query}");
        assert!(query.contains("said: comments(last: 20)"));
        let odd = PullRef {
            repo: "o/r\") { x".into(),
            ..pull.clone()
        };
        assert_eq!(page_query(&odd), None);

        let answer = serde_json::json!({ "data": {
            "viewer": { "login": "me" },
            "repository": { "pullRequest": {
                "state": "OPEN", "isDraft": false, "title": "A title",
                "headRefName": "feat/a", "baseRefName": "main",
                "additions": 3, "deletions": 1, "url": "https://github.com/o/r/pull/7",
                "body": "What it does.", "createdAt": "2026-12-04T10:00:00Z",
                "author": { "login": "ann" },
                "comments": { "nodes": [
                    { "body": "Looks good", "createdAt": "2026-12-04T11:00:00Z", "author": { "login": "bob" } },
                    { "body": "Gone", "createdAt": "2026-12-04T12:00:00Z", "author": null }
                ] }
            } }
        } });
        let page = parse_page(&answer, &pull, 5).unwrap();
        assert_eq!(
            (page.author.as_str(), page.body.as_str()),
            ("ann", "What it does.")
        );
        assert_eq!(page.snapshot.title, "A title");
        assert_eq!(page.comments.len(), 2);
        assert_eq!(
            (
                page.comments[0].author.as_str(),
                page.comments[1].author.as_str()
            ),
            ("bob", "")
        );
        assert!(page.comments[0].at < page.comments[1].at);

        let none = serde_json::json!({ "data": { "repository": { "pullRequest": null } } });
        assert_eq!(parse_page(&none, &pull, 5), None);
    }

    #[test]
    fn asks_for_every_pull_request_in_one_query() {
        let pull = |repo: &str, number| PullRef {
            host: "github.com".into(),
            repo: repo.into(),
            number,
        };
        let pulls = [
            pull("o/a", 1),
            pull("o/a", 2),
            pull("o/b", 3),
            pull("o/b\"x", 4),
        ];
        let (query, names) = query(&pulls);
        assert!(query.contains("r0: repository(owner: \"o\", name: \"a\")"));
        assert!(query.contains("p1: pullRequest(number: 2)"));
        assert!(
            !query.contains("b\"x"),
            "a name GitHub would not take is left out"
        );
        assert_eq!(names.len(), 3);
        assert_eq!(query.matches("isInMergeQueue").count(), 1);
    }

    #[test]
    fn tells_what_went_wrong() {
        assert_eq!(
            missed("API rate limit exceeded for user", ""),
            Missed::RateLimited
        );
        assert!(matches!(
            missed(
                "To get started with GitHub CLI, please run:  gh auth login",
                ""
            ),
            Missed::SignedOut
        ));
        assert!(matches!(
            missed("dial tcp: no route", ""),
            Missed::Failed(_)
        ));
        assert!(matches!(
            missed("gh: Forbidden (HTTP 403)", ""),
            Missed::Failed(_)
        ));
        assert!(matches!(
            missed("gh: gateway error (HTTP 502)", ""),
            Missed::Failed(_)
        ));
        assert!(matches!(
            missed("read tcp: port 4017 reset", ""),
            Missed::Failed(_)
        ));
    }

    #[test]
    fn each_host_s_api_is_where_github_serves_it() {
        assert_eq!(api("github.com"), "https://api.github.com/graphql");
        assert_eq!(api("acme.ghe.com"), "https://api.acme.ghe.com/graphql");
        assert_eq!(
            api("git.corp.example"),
            "https://git.corp.example/api/graphql"
        );
    }

    /// An API on a port of this machine that answers one request with
    /// `status` and `body`, and hands back what it was asked.
    async fn api_answering(
        status: u16,
        body: &'static str,
    ) -> (String, tokio::task::JoinHandle<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/graphql", listener.local_addr().unwrap());
        let heard = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut asked = Vec::new();
            let mut chunk = [0u8; 4096];
            // The head, then as much of the body as it says it has.
            loop {
                let read = stream.read(&mut chunk).await.unwrap();
                asked.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&asked).into_owned();
                if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                    let length = (head.lines())
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length: ")
                                .map(str::to_owned)
                        })
                        .and_then(|length| length.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if rest.len() >= length || read == 0 {
                        break;
                    }
                }
            }
            let answer = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(answer.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&asked).into_owned()
        });
        (url, heard)
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn where_the_fence_holds_github_is_asked_with_gh_s_token_and_no_gh_runs() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        // A `gh` an Agent could have written: it leaves a mark if it runs.
        let gh = folder.path().join("gh");
        let ran = folder.path().join("ran");
        let script = format!(
            "#!/bin/sh\ntouch '{}'\necho '{{\"data\":{{}}}}'\n",
            ran.display()
        );
        std::fs::write(&gh, script).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let answer =
            r#"{"data":{"viewer":{"login":"octo"},"r0":{"p0":{"state":"OPEN","title":"Fix"}}}}"#;
        let (url, heard) = api_answering(200, answer).await;
        banda_system::gh::keep("api.test", Some("t0ken".to_owned()));
        let pull = PullRef {
            host: "api.test".into(),
            repo: "o/r".into(),
            number: 7,
        };
        let read = read_where(&gh, std::slice::from_ref(&pull), 0, true, |_| url.clone()).await;
        let read = read.unwrap();
        assert_eq!(read.pulls[&pull].title, "Fix");
        let asked = heard.await.unwrap();
        assert!(
            asked.contains("authorization: Bearer t0ken")
                || asked.contains("Authorization: Bearer t0ken")
        );
        assert!(asked.contains("pullRequest(number: 7)"));
        assert!(!ran.exists(), "no gh ran where the fence holds");
        // Signed out: no request, and the Person's words.
        banda_system::gh::keep("api.test", None);
        let read = read_where(&gh, std::slice::from_ref(&pull), 0, true, |_| url.clone()).await;
        assert!(matches!(read, Err(Missed::SignedOut)));
        // Where it does not hold, the Person's gh reads them, as before.
        let read = read_where(&gh, &[pull], 0, false, |_| unreachable!()).await;
        assert!(read.is_ok());
        assert!(ran.exists());
    }

    #[tokio::test]
    async fn the_api_s_refusals_are_told_apart() {
        let (url, _) = api_answering(401, r#"{"message":"Bad credentials"}"#).await;
        let asked = asked_api(&url, "t".to_owned(), "query { viewer { login } }").await;
        assert!(matches!(asked, Err(Missed::SignedOut)));
        let (url, _) = api_answering(403, r#"{"message":"API rate limit exceeded"}"#).await;
        let asked = asked_api(&url, "t".to_owned(), "query { viewer { login } }").await;
        assert_eq!(asked, Err(Missed::RateLimited));
        let (url, _) = api_answering(502, "{}").await;
        let asked = asked_api(&url, "t".to_owned(), "query { viewer { login } }").await;
        assert!(matches!(asked, Err(Missed::Failed(_))));
        let (url, _) = api_answering(403, r#"{"message":"Forbidden"}"#).await;
        let asked = asked_api(&url, "t".to_owned(), "mutation { addComment }").await;
        assert!(matches!(asked, Err(Missed::Failed(_))));
    }

    /// Each case gh's sign-in gives no token in, by the kind of
    /// `banda_system::gh::token`'s error, reaches the Person in words of its
    /// own: a locked keyring is unlocked, not signed in to again (#4396).
    #[test]
    fn each_case_of_no_sign_in_has_words_of_its_own() {
        use std::io::{Error, ErrorKind};
        let [out, locked, unread] = [
            Error::from(ErrorKind::NotFound),
            Error::from(ErrorKind::PermissionDenied),
            Error::other("the keyring took too long to answer"),
        ]
        .map(|error| unsigned(error).words());
        assert!(out.contains("gh auth login"));
        assert!(locked.contains("keyring, which is locked") && locked.contains("unlock it"));
        assert!(!locked.contains("gh auth login"));
        assert!(unread != out && unread != locked, "{unread}");
    }
}
