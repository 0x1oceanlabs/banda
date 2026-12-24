//! What Banda's Problems send anywhere, beside the words of a search
//! (`found.rs`): an issue the Person sends
//! to Banda on GitHub, as an Agent drafted it (ADR 0039, decisions 1 and
//! 3). With `gh` signed in, it is filed, or its comment on the issue that
//! has the fingerprint; without, it goes to Banda's team as the fact
//! `issue.handed`, which `sharing` sends (ADR 0172); and from a Banda that
//! never sends, the window opens GitHub's page that sends it from the
//! browser, filled in. Where the fence holds, GitHub's
//! API files it with the Person's token, which Banda reads where `gh`
//! keeps it, and no `gh` runs (ADR 0083).

use banda_kernel::Refusal;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use ts_rs::TS;

/// Banda's repository on GitHub.
pub(crate) const REPO: &str = "0x1oceanlabs/banda";

/// Its issues on GitHub's site.
pub(crate) const ISSUES: &str = "https://github.com/0x1oceanlabs/banda/issues";

/// An issue as the Person sends it: about a Problem, or about none, with
/// an empty fingerprint. It is also the fact `issue.handed`, which the
/// `sharing` module hears (ADR 0172).
#[derive(Clone, Debug, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "problems/")]
pub struct Issue {
    /// The Problem's fingerprint, whole, as `problems` lists it; empty,
    /// or left out, for an issue about no Problem.
    #[serde(default)]
    #[ts(optional, as = "Option<String>")]
    pub fingerprint: String,
    pub title: String,
    pub body: String,
    /// The issue that has the fingerprint already, to comment on instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub comment_on: Option<u32>,
}

/// Where it went: filed by `gh`, given to Banda's team, or a page for the
/// window to open.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "problems/")]
pub struct Sent {
    pub url: String,
    /// `gh` filed it; else, unless `handed`, `url` sends it from the
    /// browser.
    pub filed: bool,
    /// Not filed, it went to Banda's team instead, through `sharing`
    /// (ADR 0172): the Person has nothing to open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub handed: bool,
}

/// GitHub's own limits: a title's, and a body's.
const TITLE_MOST: usize = 256;
const BODY_MOST: usize = 65_536;

/// Whether an issue may be sent as it is.
pub fn may_send(issue: &Issue) -> Result<(), Refusal> {
    let Issue { title, body, .. } = issue;
    if title.trim().is_empty() || title.len() > TITLE_MOST * 4 || title.chars().count() > TITLE_MOST
    {
        return Err(Refusal::invalid(format!(
            "An issue's title is 1 to {TITLE_MOST} characters."
        )));
    }
    if body.len() > BODY_MOST || body.trim().is_empty() {
        return Err(Refusal::invalid(format!(
            "An issue's body is 1 to {BODY_MOST} bytes."
        )));
    }
    Ok(())
}

/// Files `issue` with the `gh` at `gh`, or where the fence holds through
/// GitHub's API ([`filed_api`]); without one signed in, the page that
/// sends it from the browser.
pub async fn send(gh: &Path, issue: &Issue) -> Sent {
    let filed = match banda_system::host::guarded() {
        true => {
            let token = banda_system::gh::token(banda_system::gh::GITHUB).await.ok();
            filed_api(API, token, issue).await
        }
        false => filed(gh, issue).await,
    };
    let (url, filed) = match filed {
        Some(url) => (url, true),
        None => (page(issue), false),
    };
    Sent {
        url,
        filed,
        handed: false,
    }
}

/// How long `gh` may take to file it.
const GH_WAIT: Duration = Duration::from_secs(30);

/// What `gh` prints as it files it: the issue's address, or the
/// comment's; none when it could not.
async fn filed(gh: &Path, issue: &Issue) -> Option<String> {
    // Found on the host's PATH as it is now, as the engine finds its own.
    let mut command = banda_system::host::own(gh).ok()?;
    match issue.comment_on {
        Some(number) => command.args(["issue", "comment", &number.to_string()]),
        None => command.args(["issue", "create", "--title", &issue.title]),
    };
    command
        .args(["--repo", REPO, "--body-file", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = banda_system::host::starting(|| command.spawn()).ok()?;
    let mut stdin = child.stdin.take()?;
    let body = issue.body.clone();
    // The body is written while `gh` runs, within its wait: a `gh` that
    // reads nothing does not hold it.
    let written = async move {
        let wrote = stdin.write_all(body.as_bytes()).await;
        drop(stdin);
        wrote
    };
    let (wrote, out) = tokio::time::timeout(GH_WAIT, async {
        tokio::join!(written, child.wait_with_output())
    })
    .await
    .ok()?;
    let out = out.ok()?;
    wrote.ok()?;
    let printed = String::from_utf8_lossy(&out.stdout);
    let url = printed
        .lines()
        .rev()
        .find(|line| line.starts_with("https://"))?;
    out.status.success().then(|| url.trim().to_owned())
}

/// GitHub's REST API.
pub(crate) const API: &str = "https://api.github.com";

/// What GitHub's API at `api` answers as it files `issue`, asked with
/// `token` over Banda's own https client: the issue's address, or the
/// comment's; none when it could not, or with no token.
async fn filed_api(api: &str, token: Option<String>, issue: &Issue) -> Option<String> {
    let token = token?;
    let (url, body) = match issue.comment_on {
        Some(number) => (
            format!("{api}/repos/{REPO}/issues/{number}/comments"),
            serde_json::json!({ "body": issue.body }),
        ),
        None => (
            format!("{api}/repos/{REPO}/issues"),
            serde_json::json!({ "title": issue.title, "body": issue.body }),
        ),
    };
    let client = banda_system::https::client().ok()?;
    let answer = client
        .post(url)
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .header("Content-Type", "application/json")
        .timeout(GH_WAIT)
        .body(body.to_string())
        .send()
        .await
        .ok()?;
    if !answer.status().is_success() {
        return None;
    }
    let read: serde_json::Value = serde_json::from_str(&answer.text().await.ok()?).ok()?;
    let url = read["html_url"].as_str()?;
    url.starts_with("https://").then(|| url.to_owned())
}

/// The most of an address a browser takes well.
const ADDRESS_MOST: usize = 7000;

/// What an address's query keeps as it is: letters, digits and `-._~`.
const QUERY: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

pub(crate) fn encoded(text: &str) -> String {
    utf8_percent_encode(text, QUERY).to_string()
}

/// GitHub's page that sends it from the browser: the bug form filled in
/// for a Problem, the idea form for an issue about none, or the issue to
/// comment on.
fn page(issue: &Issue) -> String {
    let issues = ISSUES;
    if let Some(number) = issue.comment_on {
        return format!("{issues}/{number}");
    }
    let fingerprint = &issue.fingerprint;
    let title = encoded(&issue.title);
    // Where the rest of a text too long for an address is.
    let (head, rest) = match fingerprint.is_empty() {
        true => (
            format!("{issues}/new?template=idea.yml&title={title}&what="),
            "\n\n…the rest is in the Task that drafted this: copy it from its card.".to_owned(),
        ),
        false => (
            format!(
                "{issues}/new?template=bug.yml&title={title}&fingerprint={}&what=",
                encoded(fingerprint)
            ),
            format!("\n\n…the rest: `banda problems report {fingerprint}`."),
        ),
    };
    let body = &issue.body;
    let whole = encoded(body);
    if head.len() + whole.len() <= ADDRESS_MOST {
        return head + &whole;
    }
    // Too long for an address: as much of its start as fits, and where
    // the rest is.
    let rest = encoded(&rest);
    let room = ADDRESS_MOST.saturating_sub(head.len() + rest.len());
    let mut used = 0;
    let cut = body
        .char_indices()
        .find(|&(_, c)| {
            used += match c {
                'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '.' | '_' | '~' => 1,
                _ => 3 * c.len_utf8(),
            };
            used > room
        })
        .map_or(body.len(), |(at, _)| at);
    head + &encoded(&body[..cut]) + &rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue(title: &str, body: &str, comment_on: Option<u32>) -> Issue {
        Issue {
            fingerprint: "3124".to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            comment_on,
        }
    }

    #[test]
    fn the_browser_gets_the_bug_form_filled_in_or_the_issue_to_comment_on() {
        assert_eq!(
            page(&issue("Tabs break", "a & b\nc", None)),
            "https://github.com/0x1oceanlabs/banda/issues/new?template=bug.yml\
             &title=Tabs%20break&fingerprint=3124&what=a%20%26%20b%0Ac"
        );
        assert_eq!(
            page(&issue("t", "b", Some(398))),
            "https://github.com/0x1oceanlabs/banda/issues/398"
        );
        let long = page(&issue("t", &"й".repeat(5000), None));
        assert!(long.len() <= ADDRESS_MOST, "{}", long.len());
        assert!(long.ends_with(&encoded("…the rest: `banda problems report 3124`.")));
    }

    #[test]
    fn an_issue_about_no_problem_gets_the_idea_form_and_names_no_report() {
        let about_none = |body: &str| Issue {
            fingerprint: String::new(),
            ..issue("Add a machine", body, None)
        };
        assert_eq!(
            page(&about_none("What I asked for")),
            "https://github.com/0x1oceanlabs/banda/issues/new?template=idea.yml\
             &title=Add%20a%20machine&what=What%20I%20asked%20for"
        );
        let long = page(&about_none(&"й".repeat(5000)));
        assert!(long.len() <= ADDRESS_MOST, "{}", long.len());
        assert!(!long.contains("problems"), "{long}");
        assert!(long.ends_with(&encoded("copy it from its card.")));
    }

    /// An API on a port of this machine that answers one request with
    /// `status` and `body`, and hands back what it was asked.
    async fn api_answering(
        status: u16,
        body: &'static str,
    ) -> (String, tokio::task::JoinHandle<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let heard = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut asked = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let read = stream.read(&mut chunk).await.unwrap();
                asked.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&asked).into_owned();
                if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                    let length = (head.lines())
                        .find_map(|line| {
                            let line = line.to_ascii_lowercase();
                            line.strip_prefix("content-length: ").map(str::to_owned)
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

    #[tokio::test]
    async fn github_s_api_files_the_issue_or_its_comment_with_the_persons_token() {
        let filed = r#"{"html_url":"https://github.com/0x1oceanlabs/banda/issues/9"}"#;
        let (api, heard) = api_answering(201, filed).await;
        let sent = filed_api(&api, Some("t0ken".to_owned()), &issue("T", "B", None)).await;
        assert_eq!(
            sent.as_deref(),
            Some("https://github.com/0x1oceanlabs/banda/issues/9")
        );
        let asked = heard.await.unwrap();
        assert!(asked.starts_with("POST /repos/0x1oceanlabs/banda/issues HTTP/1.1"));
        assert!(
            asked
                .to_ascii_lowercase()
                .contains("authorization: bearer t0ken")
        );
        assert!(asked.contains(r#""title":"T""#) && asked.contains(r#""body":"B""#));
        let comment =
            r#"{"html_url":"https://github.com/0x1oceanlabs/banda/issues/3#issuecomment-1"}"#;
        let (api, heard) = api_answering(201, comment).await;
        let sent = filed_api(&api, Some("t".to_owned()), &issue("T", "B", Some(3))).await;
        assert!(sent.unwrap().ends_with("#issuecomment-1"));
        let asked = heard.await.unwrap();
        assert!(asked.starts_with("POST /repos/0x1oceanlabs/banda/issues/3/comments "));
        // Refused, or signed out: none, and the browser's page instead.
        let (api, _) = api_answering(401, r#"{"message":"Bad credentials"}"#).await;
        assert_eq!(
            filed_api(&api, Some("t".to_owned()), &issue("T", "B", None)).await,
            None
        );
        assert_eq!(
            filed_api("http://127.0.0.1:1", None, &issue("T", "B", None)).await,
            None
        );
    }

    #[test]
    fn an_issue_needs_a_title_and_a_body() {
        assert!(may_send(&issue("Tabs break", "body", None)).is_ok());
        assert!(may_send(&issue(" ", "body", None)).is_err());
        assert!(may_send(&issue(&"t".repeat(257), "body", None)).is_err());
        assert!(may_send(&issue("t", "", None)).is_err());
    }
}
