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

/// Fetches `rev` of the repository at `address` into the empty folder
/// `into`: a branch, a tag or a commit, or what the repository calls HEAD
/// when none is named. Answers the commit that is there. `remote` holds
/// the address to one over https or ssh, as an Agent's is.
pub async fn fetch(
    into: &Path,
    address: &str,
    rev: Option<&str>,
    remote: bool,
) -> Result<String, Refusal> {
    addressed(address, remote)?;
    if rev.is_some_and(|rev| !word(rev) || rev.contains(char::is_whitespace)) {
        return Err(Refusal::invalid(
            "A rev is a branch, a tag or a commit: one word, with no dash before it.",
        ));
    }
    let fetching = async {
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

/// Whether git reads `name` as a name and not as an option.
fn word(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && !name.contains(char::is_control)
}

/// Refuses an address git would read as an option, one that carries a
/// password or a token, which Banda would keep and show with the App, and,
/// when it must be `remote`, one that is a folder of this machine.
fn addressed(address: &str, remote: bool) -> Result<(), Refusal> {
    if !word(address) {
        return Err(Refusal::invalid(
            "A git address is not empty, and does not start with a dash.",
        ));
    }
    let url = address.split_once("://");
    let user = url.and_then(|(_, rest)| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        host.rsplit_once('@').map(|(user, _)| user)
    });
    let web = url.is_some_and(|(scheme, _)| scheme.starts_with("http"));
    if user.is_some_and(|user| web || user.contains(':')) {
        return Err(Refusal::invalid(
            "The address carries a name or a token, and Banda keeps an App's address where its Agents read it: leave it out, and let git's credential helper or ssh sign in.",
        ));
    }
    let reaches =
        matches!(url, Some(("https" | "ssh", _))) || (url.is_none() && is_address(address));
    if remote && !reaches {
        return Err(Refusal::invalid(
            "An Agent installs from a repository by its https or ssh address, or from a folder of its own Project.",
        ));
    }
    Ok(())
}

/// Whether `from` is a git repository's address and not a folder of this
/// machine: a URL, or `user@host:path` as ssh takes it.
pub fn is_address(from: &str) -> bool {
    let scp = from.split_once(':').is_some_and(|(host, path)| {
        host.contains('@') && !host.contains(['/', '\\']) && !path.is_empty()
    });
    from.contains("://") || scp
}

/// Runs `git args` in `folder`, and answers what it printed; what it said
/// of an error is the error.
async fn git(folder: &Path, args: &[&str]) -> std::io::Result<String> {
    let mut git = banda_git_cli::bookkeeping(folder, args).await?;
    git.stdin(std::process::Stdio::null());
    let ran = banda_system::host::starting(|| git.output()).await?;
    if ran.status.success() {
        return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&ran.stderr);
    let said = said.lines().last().unwrap_or("git failed").trim();
    let said = said.strip_prefix("fatal: ").unwrap_or(said);
    Err(std::io::Error::other(said.trim_end_matches('.').to_owned()))
}
