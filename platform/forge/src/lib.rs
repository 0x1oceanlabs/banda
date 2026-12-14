//! A pull request or an issue on a forge, GitHub today, and its one
//! written form: its URL. Every engine crate that reads or writes one
//! takes it from here (#3484): two spellings of one subject would never
//! meet. Pure code: no program, no file, no kernel.
//!
//! A bare `#42` is no reference of its own: it needs the Project's
//! repository, which the App that has it reads.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A pull request or an issue, by where it lives: `github.com`,
/// `owner/name`, `595`. GitHub numbers both alike.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, export_to = "forge/")]
pub struct PullRef {
    pub host: String,
    /// `owner/name`.
    pub repo: String,
    pub number: u32,
}

impl PullRef {
    /// Its page, the one written form: `https://github.com/owner/name/pull/595`.
    /// An issue's too, which [`parse_url`] reads back: GitHub sends
    /// `/pull/N` of an issue to its page. Its owner and name keep the case
    /// they were written in.
    pub fn url(&self) -> String {
        format!("https://{}/{}/pull/{}", self.host, self.repo, self.number)
    }
}

/// A pull request's URL, `https://github.com/owner/name/pull/595`, with
/// anything after its number.
pub fn parse_url(text: &str) -> Option<PullRef> {
    parse_at(text, "pull")
}

/// A pull request's or an issue's URL, either: what names a subject
/// that may be either.
pub fn parse_page(text: &str) -> Option<PullRef> {
    parse_url(text).or_else(|| parse_issue_url(text))
}

/// An issue's URL, `https://github.com/owner/name/issues/595`, with
/// anything after its number.
pub fn parse_issue_url(text: &str) -> Option<PullRef> {
    parse_at(text, "issues")
}

/// The URL of a numbered thing of a repository, under `kind` in its path.
fn parse_at(text: &str, kind: &str) -> Option<PullRef> {
    let rest = text.trim().strip_prefix("https://")?;
    let mut parts = rest.split('/');
    let host = parts.next()?;
    let owner = parts.next()?;
    let name = parts.next()?;
    if parts.next()? != kind {
        return None;
    }
    let digits: String = parts
        .next()?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let number = digits.parse().ok().filter(|n| *n > 0)?;
    let named = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    if !named(host) || !named(owner) || !named(name) {
        return None;
    }
    Some(PullRef {
        host: host.to_ascii_lowercase(),
        repo: format!("{owner}/{name}"),
        number,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_pull_request_s_url() {
        let pull = parse_url("https://github.com/0x1oceanlabs/banda/pull/595/files").unwrap();
        assert_eq!(pull.host, "github.com");
        assert_eq!(pull.repo, "0x1oceanlabs/banda");
        assert_eq!(pull.number, 595);
        assert_eq!(pull.url(), "https://github.com/0x1oceanlabs/banda/pull/595");
        assert!(parse_url("https://github.com/a/b/issues/3").is_none());
        assert!(parse_url("http://github.com/a/b/pull/3").is_none());
        assert!(parse_url("https://github.com/a/b\"){x}/pull/3").is_none());
    }

    #[test]
    fn reads_an_issue_s_url() {
        let issue = parse_issue_url("https://github.com/O/r/issues/7#note").unwrap();
        assert_eq!((issue.repo.as_str(), issue.number), ("O/r", 7));
        assert_eq!(issue.url(), "https://github.com/O/r/pull/7");
        assert_eq!(
            parse_page("https://github.com/O/r/issues/7").as_ref(),
            Some(&issue)
        );
        assert_eq!(parse_url(&issue.url()), Some(issue));
        assert!(parse_issue_url("https://github.com/o/r/pull/7").is_none());
        assert!(parse_issue_url("https://github.com/o/r/issues/0").is_none());
    }
}
