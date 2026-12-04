//! A terminal as an Agent may open it, which the engine hands the
//! workspaces (`banda_tiling::agent::AgentPane`; ADR 0151).

use banda_kernel::{ProjectId, Refusal};
use banda_tiling::agent::{AgentPane, shows_only};
use serde_json::{Value, json};

/// The kinds of Pane of this App an Agent may open: a terminal, with one
/// line typed at its new shell's prompt and never run. The Enter is the
/// Person's (ADR 0151).
pub const AGENT_PANES: [AgentPane; 1] = [AgentPane {
    kind: "terminal.terminal",
    opens: a_line,
    seen: Some(titled),
    folder: None,
}];

/// The longest line an Agent types, in characters.
const LONGEST: usize = 1000;

/// What an Agent gives a terminal, and what it does for the rest.
const SHAPE: &str = "A terminal an Agent opens has one shell line typed at its prompt, \
     which your Person runs with Enter: args {\"line\": \"<line>\"}, of one line. \
     An empty terminal is `act` with `terminal.new`.";

/// Refuses a terminal an Agent opens with anything but one line that a
/// shell only shows until Enter. Its other args are the Person's and the
/// window's: `done` and `typed` run something. A line break would run
/// what stands before it, a tab would complete, an escape would be read
/// as a key, and a character that reorders or hides text would show the
/// Person another line than the shell runs (ADR 0151, decision 2).
fn a_line(args: &Value) -> Result<(), Refusal> {
    shows_only(args, &["line"])?;
    let Some(line) = args.get("line").and_then(Value::as_str) else {
        return Err(Refusal::invalid(SHAPE));
    };
    if line.trim().is_empty() {
        return Err(Refusal::invalid(SHAPE));
    }
    if line.chars().count() > LONGEST {
        return Err(Refusal::invalid(format!(
            "A line an Agent types is {LONGEST} characters at most: put the rest in a script \
             of your Project and type the line that runs it."
        )));
    }
    if !shown_only(line) {
        return Err(Refusal::invalid(format!(
            "A line an Agent types is one line of plain text, with no line break, tab, \
             escape, or character that reorders or hides text: join steps with `&&`. {SHAPE}"
        )));
    }
    Ok(())
}

/// Whether a shell only shows `line` until Enter: it has no control
/// character and none that reorders or hides text.
pub(crate) fn shown_only(line: &str) -> bool {
    !line.chars().any(|c| c.is_control() || hides(c))
}

/// Whether `c` reorders or hides the text around it: Unicode's line and
/// paragraph separators, its characters a screen shows nothing for
/// (`Default_Ignorable_Code_Point`: the bidi controls, the characters of
/// no width, the variation selectors, the fillers, the tags), and the
/// marks of an annotation.
fn hides(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFFB}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// A terminal as an Agent of its Project sees it: its title alone. Its
/// shell's ID is no use to an Agent, which types into none that is open
/// (ADR 0151, decisions 4 and 5).
fn titled(args: &Value, _: ProjectId) -> Value {
    json!({ "title": args.get("title").cloned().unwrap_or(Value::Null) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::Code;

    fn opens(args: Value) -> Result<(), Refusal> {
        (AGENT_PANES[0].opens)(&args)
    }

    #[test]
    fn an_agent_opens_a_terminal_with_one_line_alone() {
        assert!(
            opens(json!({ "line": "sudo ufw allow from 192.168.10.174 comment WiiM" })).is_ok()
        );
        assert!(opens(json!({ "line": "cd ~/код && ls -la | grep 'a b'" })).is_ok());
        for no_line in [json!({}), json!({ "line": "  " }), json!({ "line": 1 })] {
            assert_eq!(opens(no_line).unwrap_err().code, Code::Invalid);
        }
    }

    #[test]
    fn what_runs_something_stays_the_persons() {
        for theirs in ["typed", "done", "shell", "terminal", "title", "copy"] {
            let refused = opens(json!({ "line": "ls", theirs: "x" })).unwrap_err();
            assert_eq!(refused.code, Code::Forbidden, "{theirs}");
        }
    }

    #[test]
    fn a_line_that_could_run_or_hide_something_is_refused() {
        for line in [
            "ls\nrm -rf ~",
            "ls\r",
            "ls\t",
            "ls\u{1b}[A",
            "ls\u{7f}",
            "ls \u{202e}fdp.exe",
            "l\u{200b}s",
            "ls\u{feff}",
            "ok\u{e0073}\u{e0065}\u{e0063}",
            "ls\u{fe0f}",
            "ls\u{3164}",
            "ls\u{2028}rm",
            "ls\u{1d173}",
        ] {
            assert_eq!(
                opens(json!({ "line": line })).unwrap_err().code,
                Code::Invalid,
                "{line:?}"
            );
        }
        let long = "a".repeat(LONGEST + 1);
        assert_eq!(
            opens(json!({ "line": long })).unwrap_err().code,
            Code::Invalid
        );
        assert!(opens(json!({ "line": "a".repeat(LONGEST) })).is_ok());
    }

    #[test]
    fn an_agent_sees_a_terminals_title_alone() {
        let seen = AGENT_PANES[0].seen.unwrap();
        let args = json!({ "terminal": "0b1f", "title": "Terminal", "done": [1] });
        let project = ProjectId::new();
        assert_eq!(seen(&args, project), json!({ "title": "Terminal" }));
    }
}
