//! An App's repository, fetched with the machine's git (ADR 0148,
//! decision 1): one commit of it, in a folder of its own, for an install
//! to copy the App from.
//!
//! git runs as Banda's own bookkeeping does (`banda_git_cli`): no hook,
//! no filter and no program the repository names, behind the fence where
//! it holds, with the Person's own ssh and credential helpers. It fetches
//! one commit and no tag, and looks into no submodule.

use banda_kernel::Refusal;
use std::path::Path;
use std::time::Duration;

/// The longest a repository is waited for.
const WITHIN: Duration = Duration::from_secs(120);

/// Fetches `rev` of the repository at `address` into the folder `into`,
/// which is made: a branch, a tag or a commit, or what the repository
/// calls HEAD when none is named. Answers the commit that is there.
pub async fn fetch(into: &Path, address: &str, rev: Option<&str>) -> Result<String, Refusal> {
    named("address", address)?;
    if let Some(rev) = rev {
        named("rev", rev)?;
    }
    let fetching = async {
        std::fs::create_dir_all(into)?;
        git(into, &["init", "--quiet"]).await?;
        let rev = rev.unwrap_or("HEAD");
        let fetch = ["fetch", "--quiet", "--depth=1", "--no-tags", "--"];
        git(into, &[&fetch[..], &[address, rev]].concat()).await?;
        git(into, &["checkout", "--quiet", "--detach", "FETCH_HEAD"]).await?;
        git(into, &["rev-parse", "HEAD"]).await
    };
    let fetched = tokio::time::timeout(WITHIN, fetching).await;
    let commit = fetched
        .map_err(|_| "it did not answer in two minutes".to_owned())
        .and_then(|ran| ran.map_err(|error| error.to_string()))
        .map_err(|why| Refusal::invalid(format!("git did not fetch {address}: {why}.")))?;
    Ok(commit.trim().to_owned())
}

/// Refuses a name git would read as an option, or one that is no single
/// word.
fn named(what: &str, name: &str) -> Result<(), Refusal> {
    let whole = !name.is_empty() && !name.contains(|c: char| c.is_whitespace() || c.is_control());
    if whole && !name.starts_with('-') {
        return Ok(());
    }
    Err(Refusal::invalid(format!(
        "{name:?} is no git {what}: it is one word, and does not start with a dash."
    )))
}

/// Runs `git args` in `folder`, and answers what it printed; what it said
/// of an error is the error.
async fn git(folder: &Path, args: &[&str]) -> std::io::Result<String> {
    let mut git = banda_git_cli::bookkeeping(folder, args).await?;
    // It asks no one for a name or a password: there is no terminal.
    git.env("GIT_TERMINAL_PROMPT", "0");
    git.stdin(std::process::Stdio::null());
    git.kill_on_drop(true);
    let ran = git.output().await?;
    if ran.status.success() {
        return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&ran.stderr);
    let said = said.lines().last().unwrap_or("git failed").trim();
    let said = said.strip_prefix("fatal: ").unwrap_or(said);
    Err(std::io::Error::other(said.trim_end_matches('.').to_owned()))
}
