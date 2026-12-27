//! `banda problems`: what broke in Banda, and one Problem's report for an
//! Agent or an issue (ADR 0039, decision 1). The problems module gives the
//! report; this adds the channel and the workspaces by their Panes' kinds,
//! which are not the module's, and, for an admin, the log's last lines,
//! which the report's text never holds (ADR 0234).

use crate::Failure;
use crate::client::Client;
use crate::places::{FOLDER, Places};
use banda_kernel::{Code, CommandId};
use banda_problems::Listed;
use banda_problems::model::Report;
use banda_workspaces::model::Arrangement;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Prints each Problem, the newest first, one JSON object per line.
pub async fn list(places: &Places) -> Result<(), Failure> {
    let mut client = Client::connect(places).await?;
    let listed: Listed = ask(&mut client, "problems.list", json!({})).await?;
    for problem in listed.problems {
        crate::say!("{}", json!(problem));
    }
    Ok(())
}

/// Prints the report of the Problem whose fingerprint starts with `start`.
pub async fn report(places: &Places, start: &str) -> Result<(), Failure> {
    let mut client = Client::connect(places).await?;
    let report = ask(
        &mut client,
        "problems.problem",
        json!({ "fingerprint": start }),
    );
    let report: Report = report.await?;
    // An Agent's pass sees the workspaces only through its tools: its
    // report is the module's alone, as the `problem` tool's is.
    let workspaces = match ask::<Value>(&mut client, "workspaces.list", json!({})).await {
        Ok(mut arranged) => Some(
            serde_json::from_value::<Arrangement>(arranged["workspaces"].take())
                .map_err(Failure::broken)?,
        ),
        Err(Failure::Refused(refusal)) if refusal.code == Code::Forbidden => None,
        Err(failure) => return Err(failure),
    };
    crate::said::text(text(&report, workspaces.as_ref()));
    Ok(())
}

async fn ask<T: DeserializeOwned>(
    client: &mut Client,
    method: &str,
    params: Value,
) -> Result<T, Failure> {
    let answer = client.call(method, None, CommandId::new(), params).await?;
    serde_json::from_value(answer).map_err(Failure::broken)
}

/// The module's report, and after it the workspaces by their Panes'
/// kinds, which are not the module's, when they were seen. A Pane's args
/// are left out: they hold the Person's work. Last, the log's lines, which
/// only an admin is given, with a word that they are no part of an issue.
fn text(report: &Report, workspaces: Option<&Arrangement>) -> String {
    let lines: String = (report.logs.iter())
        .map(|log| {
            format!(
                "\n## The last lines of {}\n\n```text\n{}\n```\n",
                log.name,
                log.lines.join("\n")
            )
        })
        .collect();
    // An engine from before ADR 0234 ends the text with these very words:
    // they are said once, below the word about them.
    let mut out = (report.text.strip_suffix(&lines))
        .unwrap_or(&report.text)
        .to_owned();
    if let Some(workspaces) = workspaces {
        out.push_str(&by_kind(workspaces));
    }
    if !lines.is_empty() {
        out.push_str(
            "\n# For you alone: the logs' last lines\n\n\
             They may hold something private. Leave them out of an issue.\n",
        );
        out.push_str(&lines);
    }
    out
}

/// The workspaces, each by its Panes' kinds.
fn by_kind(workspaces: &Arrangement) -> String {
    let mut out = format!("\n## The workspaces of {FOLDER}, by their Panes' kinds\n\n");
    for (n, workspace) in workspaces.iter().enumerate() {
        let columns: Vec<String> = workspace
            .columns
            .iter()
            .map(|column| {
                let kinds: Vec<&str> = column.panes.iter().map(|p| p.shows.kind.as_str()).collect();
                kinds.join(", ")
            })
            .collect();
        let shown = match columns.is_empty() {
            true => "empty".to_owned(),
            false => columns.join(" | "),
        };
        out.push_str(&format!("{}. {shown}\n", n + 1));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_followed_by_the_workspaces_by_kind_and_an_admins_log_lines() {
        let mut report: Report = serde_json::from_value(json!({
            "problem": {
                "fingerprint": "7f3a91c0de12", "source": "page", "kind": "TypeError",
                "message": "reading 'undefined'", "version": "0.1.0", "times": 2,
                "first": 0, "last": 0, "frames": [],
            },
            "system": "linux x86_64",
            "logs": [],
            "text": "# Problem 7f3a91c0de12\n",
        }))
        .unwrap();
        let project = "01a19cce-59ae-71ca-98ff-62c04d57d3df";
        let pane = |kind: &str, args: Value| json!({ "id": "01a19d18-1bf4-7259-aa2f-4dd6e8fadf0d", "project": project, "kind": kind, "args": args });
        let workspaces: Arrangement = serde_json::from_value(json!([
            { "id": "01a19cce-59f6-7e98-9259-00f0078ee133", "columns": [
                { "id": "01a19d18-1bf4-7259-aa2f-4dd7408c298e",
                  "panes": [pane("agents.task", json!({ "thread": "secret" }))] },
                { "id": "01a19d18-1bf4-7259-aa2f-4dd7408c298f",
                  "panes": [pane("browser.browser", json!({ "url": "https://secret.test" }))] },
            ] },
            { "id": "01a19ccd-ce5f-76e0-9d59-a96c5cb41bc5", "columns": [] },
        ]))
        .unwrap();
        assert_eq!(text(&report, None), report.text, "the module's alone");
        let whole = text(&report, Some(&workspaces));
        assert!(whole.starts_with("# Problem 7f3a91c0de12\n"));
        assert!(whole.contains("1. agents.task | browser.browser\n2. empty"));
        assert!(!whole.contains("secret"), "no Pane's args: {whole}");
        assert!(!whole.contains("last lines"), "none given: {whole}");
        // Two logs, as an engine from before gives: each line once, in
        // order, below the word about them.
        report.logs = serde_json::from_value(json!([
            { "name": "engine.log", "lines": ["one", "two"] },
            { "name": "window.log", "lines": ["three"] },
        ]))
        .unwrap();
        let whole = text(&report, Some(&workspaces));
        let at = |words: &str| {
            assert_eq!(whole.matches(words).count(), 1, "{words}: {whole}");
            whole.find(words).unwrap()
        };
        let order = [
            "2. empty",
            "They may hold something private",
            "of engine.log",
            "one\ntwo\n",
            "of window.log",
            "three\n",
        ];
        assert!(order.map(at).is_sorted(), "{whole}");
        // The same from an engine from before, whose text ends with them.
        report.text += "\n## The last lines of engine.log\n\n```text\none\ntwo\n```\n\
                        \n## The last lines of window.log\n\n```text\nthree\n```\n";
        assert_eq!(text(&report, Some(&workspaces)), whole);
        // What only looks like them stays.
        report.text += "more\n";
        assert!(text(&report, None).starts_with(&report.text));
    }
}
