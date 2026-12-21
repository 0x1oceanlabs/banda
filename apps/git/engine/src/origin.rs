//! A local hint for grouping Projects. A source key is never used for
//! access or as the address of a remote.

use crate::run::{Opts, git};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Watch the repository's own config, including a worktree's shared
/// config. Follow the top-level entry too, so init and removal work.
pub(crate) fn files(top: &Path) -> Vec<PathBuf> {
    let mut files = vec![top.join(".git")];
    if let Some((local, common)) = banda_git_cli::repository_dirs(top) {
        let local = dunce::canonicalize(&local).unwrap_or(local);
        let common = dunce::canonicalize(&common).unwrap_or(common);
        files.push(local.join("commondir"));
        files.push(local.join("config.worktree"));
        files.push(common.join("config"));
    }
    files
}

pub(crate) async fn key(top: &Path) -> Option<String> {
    // A subfolder must never inherit its parent's repository.
    if !top.join(".git").exists() {
        return None;
    }
    source_of(&remote_url(top, "origin").await?)
}

/// Match hosted repositories across SSH and HTTPS. Only GitHub folds
/// case. Relative paths in personal SSH accounts belong to that user's
/// home, whereas an absolute path on the same host does not.
fn source_of(remote: &str) -> Option<String> {
    let scp = !remote.contains("://");
    let address = if scp {
        let (host, path) = remote.split_once(':')?;
        // An scp path is not a URL path. In particular a leading ".."
        // is relative to the user's home, and '?' and '#' are literal.
        if host.len() < 2
            || host.contains(['/', '\\', '?', '#'])
            || path.starts_with(':')
            || path.contains(['?', '#', '%'])
            || path.split('/').any(|p| p == ".." || p == ".")
        {
            return None;
        }
        format!("ssh://{host}/{path}")
    } else {
        remote.to_owned()
    };
    let url = url::Url::parse(&address).ok()?;
    if !matches!(url.scheme(), "https" | "ssh" | "http" | "git") {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    let port = match (url.scheme(), url.port()) {
        ("ssh", Some(22)) | ("git", Some(9418)) | (_, None) => String::new(),
        (_, Some(n)) => format!(":{n}"),
    };
    let path = url.path().trim_matches('/');
    if url.scheme() == "ssh" && path.starts_with('~') {
        return None;
    }
    let path = path.strip_suffix(".git").unwrap_or(path);
    if path.is_empty()
        || host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.to_canonical().is_loopback())
    {
        return None;
    }
    let key = if host == "github.com" && port.is_empty() {
        format!("{host}/{}", path.to_ascii_lowercase())
    } else if url.scheme() == "ssh" && url.username() != "git" {
        let relative = scp && !url.path().starts_with("//");
        if relative && url.username().is_empty() {
            // The implicit user can differ on every machine.
            return None;
        }
        format!("ssh:{}@{host}{port}/{relative}/{path}", url.username())
    } else {
        format!("{host}{port}/{path}")
    };
    Some(format!("{:x}", Sha256::digest(key)))
}

/// The address git reaches `remote` of the repository at `top` at, as the
/// config says, its `insteadOf` taken.
pub(crate) async fn remote_url(top: &Path, remote: &str) -> Option<String> {
    let ran = git(top, ["remote", "get-url", remote], Opts::default()).await;
    Some(ran.ok().filter(|ran| ran.success)?.text())
}

#[cfg(test)]
mod tests {
    use super::source_of;

    #[test]
    fn source_is_an_opaque_key_of_the_host_and_whole_namespace() {
        let key = source_of("https://example.org/group/team/repo.git").unwrap();
        for url in [
            "git@EXAMPLE.org:group/team/repo.git",
            "ssh://git@example.org:22/group/team/repo/",
            "https://user:token@example.org/group/team/repo.git?extra=secret",
        ] {
            assert_eq!(source_of(url).as_ref(), Some(&key));
        }
        assert_eq!(key.len(), 64);
        for url in [
            "file:///tmp/work",
            "../work",
            "/a/b",
            "C:/work",
            "ssh://localhost/project",
            "https://127.0.0.1/docs",
            "ssh://git@[::1]:8022/docs",
            "",
        ] {
            assert_eq!(source_of(url), None);
        }
        for url in [
            "https://example.org/group/other/repo",
            "https://example.org:8443/group/team/repo",
            "git@elsewhere.org:group/team/repo",
        ] {
            assert_ne!(source_of(url).unwrap(), key);
        }
    }

    #[test]
    fn only_github_folds_the_owner_and_repository() {
        let ssh = source_of("git@GitHub.com:Org/Banda.git").unwrap();
        assert_eq!(source_of("https://github.com/org/banda/").unwrap(), ssh);
        assert_ne!(
            source_of("https://other.example/Org/Banda"),
            source_of("git@other.example:Org/banda")
        );
    }

    #[test]
    fn private_homes_are_distinct_from_one_another_and_absolute_paths() {
        let home = source_of("alice@server:docs.git").unwrap();
        for url in [
            "bob@server:docs.git",
            "alice@server:/docs.git",
            "ssh://alice@server/docs.git",
            "git@server:docs.git",
        ] {
            assert_ne!(source_of(url).unwrap(), home);
        }
        assert_eq!(source_of("server:docs.git"), None);
        for ambiguous in [
            "alice@server:../docs.git",
            "alice@server:docs.git#other",
            "alice@server:docs.git?other",
            "ssh://server/~/docs.git",
        ] {
            assert_eq!(source_of(ambiguous), None);
        }
        assert_eq!(source_of("ssh://localhost./docs"), None);
        assert_eq!(source_of("ssh://[::ffff:127.0.0.1]/docs"), None);
    }
}
