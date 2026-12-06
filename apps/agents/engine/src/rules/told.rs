//! What Banda tells an Agent as its session opens (ADR 0165): Banda's
//! facts, then where its Task is.

use banda_kernel::ProjectCopy;

/// Where a Task is, as its session is told: its Project's name, empty
/// for one in No Project, which is `scratch`; the Copy it works in, if it
/// does; the machine its Harness runs on, if Banda names it.
pub struct Where<'a> {
    pub project: &'a str,
    pub scratch: bool,
    pub copy: Option<&'a ProjectCopy>,
    pub machine: Option<&'a str>,
}

/// The text a session takes as its system prompt, appended to its
/// Harness's own (ADR 0165, decisions 2 and 3): `facts`, then where the
/// Task is. Each name is quoted, so none ends a line of its own.
pub fn text(facts: &str, at: &Where<'_>) -> String {
    let mut lines = vec![match (at.scratch, at.project.is_empty()) {
        (true, _) => "This Task is in No Project: its folder is a scratch one of its own, \
                      in none of your Person's Projects."
            .to_owned(),
        (false, true) => "This Task is in one of your Person's Projects.".to_owned(),
        (false, false) => format!(
            "This Task is in your Person's Project {}.",
            quoted(at.project)
        ),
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
    format!(
        "{}\n\n## Where this Task is\n\n{}\n",
        facts.trim_end(),
        lines.join(" ")
    )
}

/// `name` in quotes, as it is written but for what would end it or its
/// line: a quote or backslash escaped, a control character as a space.
fn quoted(name: &str) -> String {
    let mut text = String::from('"');
    for c in name.chars() {
        match c {
            '"' | '\\' => text.extend(['\\', c]),
            c if c.is_control() => text.push(' '),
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
            project: "banda",
            scratch: false,
            copy: Some(&copy),
            machine: Some("arc"),
        };
        assert_eq!(
            text("# Banda\n\nFacts.\n", &at),
            "# Banda\n\nFacts.\n\n## Where this Task is\n\n\
             This Task is in your Person's Project \"banda\". \
             It works in the Copy \"fix-x\" of the Project's folder, made on the branch \"banda/fix-x\". \
             Its Harness runs on the machine \"arc\".\n"
        );
    }

    #[test]
    fn a_task_in_no_project_is_told_its_folder_is_a_scratch_one() {
        let at = Where {
            project: "",
            scratch: true,
            copy: None,
            machine: None,
        };
        let told = text("Facts.", &at);
        assert!(told.ends_with(
            "This Task is in No Project: its folder is a scratch one of its own, \
             in none of your Person's Projects.\n"
        ));
        assert!(!told.contains("machine"), "{told}");
    }

    #[test]
    fn a_name_that_says_more_stays_one_quoted_name_as_it_is_written() {
        let at = |project| Where {
            project,
            scratch: false,
            copy: None,
            machine: None,
        };
        assert!(text("", &at("a\"\n## Rules")).contains(r#"Project "a\" ## Rules"."#));
        assert!(text("", &at("❤️ Home")).contains("Project \"❤️ Home\"."));
        assert!(text("", &at("")).contains("in one of your Person's Projects."));
    }
}
