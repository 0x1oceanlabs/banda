//! What Banda tells an Agent as its session opens (ADR 0165): Banda's
//! facts, then where its Task is.

use crate::sending::{ArcSettings, Signs, Tells};
use banda_kernel::{ProjectCopy, hidden};

/// Where a Task is, as its session is told: its Project's name, none in
/// No Project; the Copy it works in, if it does; the machine its Harness
/// runs on, if Banda names it; if it is an Arc, its Person's `[arc]`.
pub struct Where<'a> {
    pub project: Option<&'a str>,
    pub copy: Option<&'a ProjectCopy>,
    pub machine: Option<&'a str>,
    pub arc: Option<ArcSettings>,
}

/// The text a session takes as its system prompt, appended to its
/// Harness's own (ADR 0165, decisions 2 and 3): `facts`, then what it is
/// [`told`] of its Task.
pub fn text(facts: &str, told: &str) -> String {
    format!("{}\n\n{told}", facts.trim_end())
}

/// How an Agent signs the pull requests and issues it opens, which a
/// session is told while agents.toml's `signature` is on.
const PULLS: &str = "End the description of a pull request or issue you open with \
    `Made in [Banda](https://banda.so)` as its last line, after any line \
    your Harness adds itself.";

/// How it names Banda a co-author of the commits it makes, while
/// agents.toml's `co-author` is on.
const COMMITS: &str = "End the message of a new commit of your own work with the \
    trailer `Co-Authored-By: Banda <noreply@banda.so>`, after any trailer \
    your Harness adds itself; add it to no commit another wrote, as one \
    you amend, rebase or pick.";

/// What a session is told of its Task after Banda's facts, or after the
/// brief where its Harness takes no system prompt: where the Task is,
/// how its Agent signs what it publishes, if it does (`signs`), then
/// its Person's `words`, then theirs for its Project (ADR 0165,
/// decisions 3 to 5), as Banda keeps them ([`banda_kernel::words`]).
/// Each name is quoted, so none ends a line of its own.
pub fn told(at: &Where<'_>, signs: Signs, words: Option<&str>, project: Option<&str>) -> String {
    let mut lines = vec![match at.project {
        None => "This Task is in No Project: its folder is a scratch one of its own, \
                 in none of your Person's Projects."
            .to_owned(),
        Some(project) => format!("This Task is in your Person's Project {}.", quoted(project)),
    }];
    if let Some(copy) = at.copy {
        let mut line = format!(
            "It works in the Copy {} of the Project's folder",
            quoted(&copy.name)
        );
        // The branch it was made on, which whoever works in it may rename.
        if let Some(branch) = &copy.branch {
            line.push_str(&format!(", made on the branch {}", quoted(branch)));
        }
        lines.push(line + ".");
    }
    if let Some(machine) = at.machine {
        lines.push(format!(
            "Its Harness runs on the machine {}.",
            quoted(machine)
        ));
    }
    if let Some(arc) = at.arc {
        lines.push(format!(
            "This Task is an Arc. {} {}",
            crate::arcs::TOPIC,
            arc_is(arc)
        ));
    }
    let mut told = format!("## Where this Task is\n\n{}\n", lines.join(" "));
    let signs: Vec<&str> = [(signs.pulls, PULLS), (signs.commits, COMMITS)]
        .into_iter()
        .filter_map(|(signs, how)| signs.then_some(how))
        .collect();
    if !signs.is_empty() {
        told.push_str("\n## What you publish\n\n");
        told.push_str(&signs.join(" "));
        told.push('\n');
    }
    for (heading, words) in [
        ("Your Person's words", words),
        ("Your Person's words for this Project", project),
    ] {
        if let Some(words) = words {
            told.push_str(&format!("\n## {heading}\n\n{words}\n"));
        }
    }
    told
}

/// What an Arc's session is told of its Person's `[arc]` as it opens
/// (ADR 0207, decision 2): which news opens its turn by itself, and the
/// day's bound on its turns, where one is set; as it was then, as the
/// Person may change it while the session runs.
fn arc_is(arc: ArcSettings) -> String {
    let tells = match arc.tells() {
        Tells::Needs => "needs",
        Tells::All => "all",
        Tells::Asked => "asked",
    };
    let mut line = format!("As this session opened, your Person's `[arc] tells` was `{tells}`");
    if let Some(most) = arc.turns_a_day {
        line.push_str(&format!(", and `turns-a-day` {most}"));
    }
    line + "."
}

/// A fence of backticks for `text`, at least `least` long: longer than any
/// run of its own, so none ends it.
pub(crate) fn fence(text: &str, least: usize) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat((longest + 1).max(least))
}

/// `name` in quotes, as it is written but for what would end it or its
/// line: a quote or backslash escaped, and a character that does not show
/// as itself ([`hidden`]) left out, as a name is cleaned.
pub(crate) fn quoted(name: &str) -> String {
    let mut text = String::from('"');
    for c in name.chars() {
        match c {
            '"' | '\\' => text.extend(['\\', c]),
            c if hidden(c) => {}
            c => text.push(c),
        }
    }
    text.push('"');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The line and the trailer are written where a Person or an Agent
    /// reads them too: each place says them as a session is told them.
    #[test]
    fn the_line_and_the_trailer_are_the_same_wherever_they_are_written() {
        let line = "Made in [Banda](https://banda.so)";
        let trailer = "Co-Authored-By: Banda <noreply@banda.so>";
        assert!(PULLS.contains(line) && COMMITS.contains(trailer));
        let places = [
            ("agents.toml", crate::sending::TEMPLATE),
            ("README.md", include_str!("../../../README.md")),
        ];
        for (place, text) in places {
            assert!(text.contains(line), "{place} says another line");
            assert!(text.contains(trailer), "{place} names another co-author");
        }
    }

    #[test]
    fn a_session_is_told_its_project_its_copy_and_its_machine_after_banda_s_facts() {
        let copy = ProjectCopy {
            name: "fix-x".to_owned(),
            folder: PathBuf::from("/home/me/Banda/copies/banda/fix-x"),
            branch: Some("banda/fix-x".to_owned()),
            base: None,
            from: None,
            made_at: 0,
        };
        let at = Where {
            project: Some("banda"),
            copy: Some(&copy),
            machine: Some("arc"),
            arc: None,
        };
        assert_eq!(
            text("# Banda\n\nFacts.\n", &told(&at, Signs::NONE, None, None)),
            "# Banda\n\nFacts.\n\n## Where this Task is\n\n\
             This Task is in your Person's Project \"banda\". \
             It works in the Copy \"fix-x\" of the Project's folder, made on the branch \"banda/fix-x\". \
             Its Harness runs on the machine \"arc\".\n"
        );
    }

    /// An Arc is told the value of its Person's `[arc] tells`, the
    /// default where they set none, and the day's bound where one is set.
    #[test]
    fn an_arc_is_told_what_opens_its_turn_by_itself() {
        let at = |arc| Where {
            project: Some("Arc"),
            copy: None,
            machine: None,
            arc: Some(arc),
        };
        let told = |arc| told(&at(arc), Signs::NONE, None, None);
        assert!(told(ArcSettings::default()).contains(&format!(
            "This Task is an Arc. {} As this session opened, your Person's `[arc] tells` \
             was `needs`.\n",
            crate::arcs::TOPIC
        )));
        let set = ArcSettings {
            turns_a_day: Some(20),
            tells: Some(Tells::Asked),
        };
        assert!(told(set).contains("`[arc] tells` was `asked`, and `turns-a-day` 20.\n"));
    }

    #[test]
    fn a_task_in_no_project_is_told_its_folder_is_a_scratch_one() {
        let at = Where {
            project: None,
            copy: None,
            machine: None,
            arc: None,
        };
        let told = told(&at, Signs::NONE, None, None);
        assert!(told.ends_with(
            "This Task is in No Project: its folder is a scratch one of its own, \
             in none of your Person's Projects.\n"
        ));
        assert!(!told.contains("machine"), "{told}");
    }

    #[test]
    fn a_name_that_says_more_stays_one_quoted_name_as_it_is_written() {
        let at = |project| Where {
            project: Some(project),
            copy: None,
            machine: None,
            arc: None,
        };
        let line = told(&at("a\"\n## Rules"), Signs::NONE, None, None);
        assert!(line.contains(r###"Project "a\"## Rules"."###), "{line}");
        assert!(told(&at("🏠 Home"), Signs::NONE, None, None).contains("Project \"🏠 Home\"."));
        let separated = told(&at("a\u{2028}b"), Signs::NONE, None, None);
        assert!(separated.contains(r#"Project "ab"."#), "{separated}");
    }

    #[test]
    fn the_persons_words_come_last_as_they_keep_them() {
        let at = Where {
            project: Some("web"),
            copy: None,
            machine: None,
            arc: None,
        };
        let words = "Отвечай по-русски.\n\n## Tables\n\nUse them.";
        assert!(told(&at, Signs::NONE, Some(words), None).ends_with(
            "\n## Your Person's words\n\nОтвечай по-русски.\n\n## Tables\n\nUse them.\n"
        ));
        // Theirs for its Project come after.
        assert!(
            told(&at, Signs::NONE, Some("Mine."), Some("Never push to main.")).ends_with(
                "\n## Your Person's words\n\nMine.\n\n\
                 ## Your Person's words for this Project\n\nNever push to main.\n"
            )
        );
        assert!(!told(&at, Signs::NONE, None, None).contains("words"));
        // How its Agent signs goes before them, while it does.
        let signed = told(&at, Signs::DEFAULT, Some(words), None);
        let (publish, person) = (
            signed.find("## What you publish"),
            signed.find("## Your Person"),
        );
        assert!(publish.is_some() && publish < person, "{signed}");
        assert!(
            signed.contains("`Made in [Banda](https://banda.so)`"),
            "{signed}"
        );
        assert!(!told(&at, Signs::NONE, Some(words), None).contains("publish"));
        // Each of the two is told alone, as agents.toml says.
        let trailer = "`Co-Authored-By: Banda <noreply@banda.so>`";
        assert!(signed.contains(trailer), "{signed}");
        let pulls = Signs {
            commits: false,
            ..Signs::DEFAULT
        };
        let pulls = told(&at, pulls, None, None);
        assert!(
            pulls.contains("Made in") && !pulls.contains("Co-Authored-By"),
            "{pulls}"
        );
    }
}
