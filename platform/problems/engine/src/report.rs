//! A Problem's report in Markdown, for an Agent to read, an issue to
//! hold, or the Person to copy (ADR 0039, decisions 1 and 3).

use crate::model::{Report, word};
use std::fmt::Write as _;

/// The report: what broke, where, and the system. No line of a log is in
/// it, whoever asks, as what is copied or drafted is made of it (ADR 0234).
pub fn markdown(report: &Report) -> String {
    let mut out = String::new();
    // Writing to a String does not fail.
    let _ = write(&mut out, report);
    out
}

fn write(out: &mut String, report: &Report) -> std::fmt::Result {
    let problem = &report.problem;
    writeln!(out, "# Problem {}\n", problem.fingerprint)?;
    // The commit and its date (ADR 0092, decision 5), which this Banda
    // knows of its own version alone, and only a release is told: a
    // release's version names one commit.
    let built = (problem.version == banda_system::version())
        .then(banda_kernel::built_said)
        .flatten()
        .map(|built| format!(" ({built})"))
        .unwrap_or_default();
    writeln!(out, "- Banda {}{built}, {}", problem.version, report.system)?;
    writeln!(
        out,
        "- In the {}, {}, first {}, last {}\n",
        word(problem.source),
        match problem.times {
            1 => "once".to_owned(),
            times => format!("{times} times"),
        },
        utc(problem.first),
        utc(problem.last),
    )?;
    writeln!(
        out,
        "## What broke\n\n`{}`: {}",
        problem.kind, problem.message
    )?;
    if !problem.frames.is_empty() {
        writeln!(out, "\n## Where\n")?;
        for frame in &problem.frames {
            let at = frame.place();
            match frame.function.as_str() {
                "" => writeln!(out, "- `{at}`")?,
                function => writeln!(out, "- `{at}` in `{function}`")?,
            }
        }
    }
    Ok(())
}

/// `ms` since the epoch as a UTC minute: `2026-11-03 18:41 UTC`.
fn utc(ms: i64) -> String {
    let minute = ms.div_euclid(60_000).rem_euclid(1440);
    let date = banda_kernel::utc_date(ms);
    format!("{date} {:02}:{:02} UTC", minute / 60, minute % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_time_is_said_as_a_utc_minute() {
        assert_eq!(utc(0), "1970-01-01 00:00 UTC");
        // 2026-11-03 17:41:30 UTC.
        assert_eq!(utc(1_793_727_690_000), "2026-11-03 17:41 UTC");
        assert_eq!(utc(951_782_400_000), "2000-02-29 00:00 UTC");
    }

    #[test]
    fn a_report_says_what_broke_and_where_and_no_line_of_a_log() {
        let report: Report = serde_json::from_value(json!({
            "problem": {
                "fingerprint": "7f3a91c0de12", "source": "page", "kind": "TypeError",
                "message": "reading 'undefined'", "version": "0.1.0", "times": 2,
                "first": 0, "last": 0,
                "frames": [{ "file": "browser/BrowserPane.tsx", "function": "title", "line": 83 }],
            },
            "system": "linux x86_64",
            "logs": [{ "name": "engine.log", "lines": ["line 149", "line 150"] }],
            "text": "",
        }))
        .unwrap();
        let text = markdown(&report);
        assert!(text.starts_with("# Problem 7f3a91c0de12\n"));
        assert!(text.contains("- Banda 0.1.0, linux x86_64\n- In the page, 2 times"));
        assert!(text.contains("`TypeError`: reading 'undefined'"));
        assert!(text.contains("- `browser/BrowserPane.tsx:83` in `title`"));
        assert!(
            !text.contains("engine.log") && !text.contains("line 1"),
            "{text}"
        );
    }
}
