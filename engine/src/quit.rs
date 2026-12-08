//! What Quit Banda asks while Agents work, or terminals where a command
//! runs (ADR 0086, decision 3; ADR 0175, decision 9), in one set of words
//! everywhere: `banda stop` in a terminal, and through the contract
//! (`sdk/contract/src/quit.ts`) the window's page, macOS's dialog and the
//! menu bar. Cancel is the default: a stray Quit leaves them working.
//! With none at work, Quit asks nothing.

use serde::Serialize;

/// What is at work, one and more of each: `{n}` is how many. The first
/// that is at work begins the title with a capital.
const AGENTS: Counted = Counted {
    one: "an Agent",
    many: "{n} Agents",
};
const TERMINALS: Counted = Counted {
    one: "a terminal",
    many: "{n} terminals",
};
/// What joins the two, as "an Agent and a terminal".
const AND: &str = " and ";
/// The rest of the title, for one at work and for more, where `{here}`
/// is this machine; and the line under it.
const WORK: Counted = Counted {
    one: "works on {here}",
    many: "work on {here}",
};
const STOPS: Counted = Counted {
    one: "Quitting Banda stops it too.",
    many: "Quitting Banda stops them too.",
};

/// The button that quits anyway; the other, the default, is Cancel.
pub const QUIT: &str = "Quit anyway";

/// What Restart now says under Quit's title, for one Agent and for more,
/// and its button (ADR 0119, decision 3): the engine's restart onto a new
/// copy stops them as Quit does.
const RESTARTS: Counted = Counted {
    one: "Restarting Banda's engine stops it too.",
    many: "Restarting Banda's engine stops them too.",
};
pub const RESTART: &str = "Restart anyway";

/// This machine, as the words name it: a Mac, or any other computer.
const MAC: &str = "this Mac";
const ELSEWHERE: &str = "this computer";

/// Words for one, and for more.
#[derive(Clone, Copy, Serialize)]
struct Counted {
    one: &'static str,
    many: &'static str,
}

impl Counted {
    fn of(&self, n: usize) -> &'static str {
        if n == 1 { self.one } else { self.many }
    }
}

/// What Quit asks while `agents` Agents work and a command runs in
/// `terminals` terminals, on a Mac (`mac`) or not: a title and the line
/// under it; nothing with none at work.
pub fn asks(agents: usize, terminals: usize, mac: bool) -> Option<(String, &'static str)> {
    let at_work = agents + terminals;
    if at_work == 0 {
        return None;
    }
    let parts: Vec<String> = [(agents, AGENTS), (terminals, TERMINALS)]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, words)| words.of(n).replace("{n}", &n.to_string()))
        .collect();
    let mut who = parts.join(AND);
    if let Some(first) = who.chars().next() {
        who.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
    }
    let here = if mac { MAC } else { ELSEWHERE };
    let title = format!("{who} {}", WORK.of(at_work).replace("{here}", here));
    Some((title, STOPS.of(at_work)))
}

/// What Restart now asks while `agents` Agents work: Quit's title, and
/// that the restart stops them; nothing with none at work. A terminal in
/// its holder goes on across it (ADR 0175, decision 10).
pub fn restart_asks(agents: usize, mac: bool) -> Option<(String, &'static str)> {
    let (title, _) = asks(agents, 0, mac)?;
    Some((title, RESTARTS.of(agents)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words as the contract carries them, for TypeScript.
    #[derive(Serialize)]
    struct Words {
        agents: Counted,
        terminals: Counted,
        and: &'static str,
        work: Counted,
        stops: Counted,
        quit: &'static str,
        cancel: &'static str,
        mac: &'static str,
        elsewhere: &'static str,
    }

    const WORDS: Words = Words {
        agents: AGENTS,
        terminals: TERMINALS,
        and: AND,
        work: WORK,
        stops: STOPS,
        quit: QUIT,
        cancel: "Cancel",
        mac: MAC,
        elsewhere: ELSEWHERE,
    };

    #[test]
    fn quit_asks_in_one_set_of_words_how_many_agents_work_here() {
        assert_eq!(asks(0, 0, true), None, "none at work: no question");
        assert_eq!(
            asks(1, 0, true),
            Some((
                "An Agent works on this Mac".to_owned(),
                "Quitting Banda stops it too."
            ))
        );
        assert_eq!(
            asks(2, 0, true),
            Some((
                "2 Agents work on this Mac".to_owned(),
                "Quitting Banda stops them too."
            ))
        );
        assert_eq!(
            asks(3, 0, false),
            Some((
                "3 Agents work on this computer".to_owned(),
                "Quitting Banda stops them too."
            ))
        );
        assert_eq!(QUIT, "Quit anyway");
    }

    #[test]
    fn quit_counts_the_terminals_where_a_command_runs_beside_the_agents() {
        assert_eq!(
            asks(0, 1, true),
            Some((
                "A terminal works on this Mac".to_owned(),
                "Quitting Banda stops it too."
            ))
        );
        assert_eq!(
            asks(1, 1, true),
            Some((
                "An Agent and a terminal work on this Mac".to_owned(),
                "Quitting Banda stops them too."
            ))
        );
        assert_eq!(
            asks(2, 3, false),
            Some((
                "2 Agents and 3 terminals work on this computer".to_owned(),
                "Quitting Banda stops them too."
            ))
        );
        assert_eq!(
            asks(0, 2, false).map(|(title, _)| title).as_deref(),
            Some("2 terminals work on this computer")
        );
    }

    #[test]
    fn restart_now_asks_under_quits_title() {
        assert_eq!(restart_asks(0, false), None);
        assert_eq!(
            restart_asks(1, false),
            Some((
                "An Agent works on this computer".to_owned(),
                "Restarting Banda's engine stops it too."
            ))
        );
        assert_eq!(
            restart_asks(2, true),
            Some((
                "2 Agents work on this Mac".to_owned(),
                "Restarting Banda's engine stops them too."
            ))
        );
    }

    /// Writes the words beside the generated types, as ts-rs writes them,
    /// so the window, macOS's dialog and the menu bar read them from here.
    #[test]
    fn export_the_quit_words() {
        let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") else {
            return;
        };
        let file = std::path::Path::new(&dir).join("QUIT.ts");
        let words = serde_json::to_string_pretty(&WORDS).unwrap();
        let text = format!(
            "// Written by engine/src/quit.rs. Do not edit this file manually.\n\n\
             /** What Quit Banda asks while Agents work or a command runs in a\n \
             * terminal, the same everywhere (ADR 0086, decision 3; ADR 0175,\n \
             * decision 9): `{{n}}` is how many, `{{here}}` this machine; the first\n \
             * at work begins the title with a capital. */\n\
             export const QUIT_WORDS = {words} as const\n"
        );
        if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
        }
    }
}
