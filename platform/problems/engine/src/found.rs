//! Banda's issues on GitHub, found by words (`find_issues`, ADR 0160,
//! decision 2): what an Agent looks for before it drafts one, so a thing
//! filed already gets a comment, not a second issue. The engine asks
//! GitHub's search, with the Person's `gh` token where there is one, so
//! it works in every Project, trusted or not. It searches Banda's issues
//! alone, whatever the words say, and answers nothing but their numbers,
//! titles, states, addresses and how many comments each has.

use crate::issue::{ISSUES, REPO, encoded};
use banda_kernel::Refusal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use ts_rs::TS;

/// What `find_issues` is asked.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "problems/")]
pub struct FindIssues {
    /// A few words of what you met, as an issue's title would say them:
    /// "read answers too much", "add a machine".
    pub words: String,
}

/// What `find_issues` answers.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "problems/")]
pub struct Found {
    /// The issues that match, the best first, open and closed.
    pub issues: Vec<FoundIssue>,
    /// The same search on GitHub's site, for your Person.
    pub search: String,
}

/// One issue as the search found it: what it is called and how it stands,
/// not what it says, which is its writer's.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "problems/")]
pub struct FoundIssue {
    pub number: u32,
    pub title: String,
    /// `open` or `closed`.
    pub state: String,
    pub url: String,
    /// How many comments it has.
    pub comments: u32,
}

/// How many issues an answer holds at most.
const MOST: usize = 10;

/// How long GitHub may take to answer.
const WAIT: Duration = Duration::from_secs(15);

/// Banda's issues that match `words`, asked of GitHub's API at `api`, with
/// `token` when there is one.
pub async fn find(api: &str, token: Option<String>, words: &str) -> Result<Found, Refusal> {
    let words = plain(words);
    if words.is_empty() {
        return Err(Refusal::invalid("Give the words to look for."));
    }
    let search = site(&words);
    let unreached = |why: String| {
        Refusal::conflict(format!(
            "GitHub did not answer the search ({why}): your Person can look at {search}"
        ))
    };
    let client = banda_kernel::https::client().map_err(unreached)?;
    let cause = |error: &(dyn std::error::Error + 'static)| banda_kernel::https::cause(error);
    let ask = async |token: Option<&str>| {
        let mut asked = (client.get(address(api, &words)))
            .header("Accept", "application/vnd.github+json")
            .timeout(WAIT);
        if let Some(token) = token {
            asked = asked.bearer_auth(token);
        }
        let answer = asked
            .send()
            .await
            .map_err(|error| unreached(cause(&error)))?;
        let status = answer.status().as_u16();
        let text = answer
            .text()
            .await
            .map_err(|error| unreached(cause(&error)))?;
        Ok::<_, Refusal>((status, text))
    };
    let mut answered = ask(token.as_deref()).await?;
    // A token GitHub takes no more: the search is public, so ask without.
    if token.is_some() && answered.0 == 401 {
        answered = ask(None).await?;
    }
    let (status, text) = answered;
    if !(200..300).contains(&status) {
        // GitHub says why in `message`: a rate it limits, most often.
        let said: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let why = (said["message"].as_str()).map_or_else(|| status.to_string(), str::to_owned);
        return Err(unreached(why));
    }
    let issues = read(&text).ok_or_else(|| unreached("an answer it could not read".into()))?;
    Ok(Found { issues, search })
}

/// `words` on one line, each in quotes: GitHub reads a qualifier in
/// quotes (`"repo:x"`) as words, so the words cannot widen the search
/// past Banda's issues.
fn plain(words: &str) -> String {
    (words.split_whitespace())
        .map(|word| word.replace('"', ""))
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{word}\""))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The API's search for `words` among Banda's issues, pull requests not.
fn address(api: &str, words: &str) -> String {
    let query = encoded(&format!("{words} repo:{REPO} is:issue"));
    format!("{api}/search/issues?q={query}&per_page={MOST}")
}

/// The same search on GitHub's site.
fn site(words: &str) -> String {
    format!("{ISSUES}?q={}", encoded(&format!("is:issue {words}")))
}

/// The issues of the search's answer; none when it is not one.
fn read(text: &str) -> Option<Vec<FoundIssue>> {
    let answer: serde_json::Value = serde_json::from_str(text).ok()?;
    let issues = answer["items"].as_array()?;
    let ours = format!("{ISSUES}/");
    let one = |item: &serde_json::Value| {
        let url = item["html_url"].as_str()?;
        // Banda's issues alone, whatever GitHub answered.
        if !url.starts_with(&ours) {
            return None;
        }
        Some(FoundIssue {
            number: u32::try_from(item["number"].as_u64()?).ok()?,
            title: title(item["title"].as_str()?),
            state: item["state"].as_str()?.to_owned(),
            url: url.to_owned(),
            comments: u32::try_from(item["comments"].as_u64().unwrap_or(0)).unwrap_or(u32::MAX),
        })
    };
    Some(issues.iter().filter_map(one).take(MOST).collect())
}

/// How many characters of an issue's title an answer keeps.
const TITLE: usize = 200;

/// An issue's title on one line, with no control character, and so long
/// at most: anyone on GitHub writes one.
fn title(title: &str) -> String {
    let line = (title.split(char::is_control))
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ");
    match line.char_indices().nth(TITLE) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_asks_for_banda_s_issues_alone_and_gives_the_person_the_same_search() {
        assert_eq!(
            address("https://api.github.com", "read too much"),
            "https://api.github.com/search/issues?q=read%20too%20much%20repo%3A0x1oceanlabs%2Fbanda%20is%3Aissue&per_page=10"
        );
        assert_eq!(
            site("read too much"),
            "https://github.com/0x1oceanlabs/banda/issues?q=is%3Aissue%20read%20too%20much"
        );
    }

    #[test]
    fn it_reads_each_issue_s_number_title_state_and_address() {
        let answer = r#"{"total_count": 2, "items": [
            {"number": 331, "title": "read is unbounded", "state": "closed",
             "html_url": "https://github.com/0x1oceanlabs/banda/issues/331",
             "comments": 4, "body": "not read"},
            {"number": 2082, "title": "Let an Agent add machines", "state": "open",
             "html_url": "https://github.com/0x1oceanlabs/banda/issues/2082"}
        ]}"#;
        assert_eq!(
            read(answer).unwrap(),
            [
                FoundIssue {
                    number: 331,
                    title: "read is unbounded".into(),
                    state: "closed".into(),
                    url: "https://github.com/0x1oceanlabs/banda/issues/331".into(),
                    comments: 4,
                },
                FoundIssue {
                    number: 2082,
                    title: "Let an Agent add machines".into(),
                    state: "open".into(),
                    url: "https://github.com/0x1oceanlabs/banda/issues/2082".into(),
                    comments: 0,
                },
            ]
        );
        assert_eq!(read(r#"{"message": "API rate limit exceeded"}"#), None);
        // Another repository's goes; a title comes on one line, and cut.
        let other = r#"{"items": [
            {"number": 1, "title": "x", "state": "open",
             "html_url": "https://github.com/someone/private/issues/1"},
            {"number": 2, "title": "a\u0007\nb", "state": "open",
             "html_url": "https://github.com/0x1oceanlabs/banda/issues/2"}
        ]}"#;
        let found = read(other).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "a b");
        assert_eq!(title(&"t".repeat(300)).chars().count(), TITLE + 1);
    }

    #[test]
    fn the_words_cannot_widen_the_search() {
        assert_eq!(
            plain("secret  repo:roma/private \"org:x\"\nis:pr tabs"),
            r#""secret" "repo:roma/private" "org:x" "is:pr" "tabs""#
        );
    }

    #[tokio::test]
    async fn no_words_are_refused_and_github_unreached_says_where_to_look() {
        let blank = find("http://127.0.0.1:1", None, "  ").await.unwrap_err();
        assert_eq!(blank.code, banda_kernel::Code::Invalid);
        let away = find("http://127.0.0.1:1", None, "tabs").await.unwrap_err();
        assert!(away.message.contains("issues?q="), "{}", away.message);
    }
}
