//! `banda --help`: the commands in groups, a line each, on one screen
//! (ADR 0171; #2412, step 6). The words of a line are the first paragraph
//! of the command's own `///`, and each command's help ends with the
//! example its line here has. A command in no group fails the test below.

use clap::Command;
use std::fmt::Write as _;

/// The groups, each with its commands and an example of each.
const GROUPS: [(&str, &[(&str, &str)]); 4] = [
    (
        "Ask Banda, as an Agent or as its Person",
        &[
            ("call", "banda call agents.tasks --project <id>"),
            ("methods", "banda methods agents.send"),
            ("follow", "banda follow --project <id>"),
            ("skill", "banda skill"),
            ("problems", "banda problems"),
        ],
    ),
    (
        "Banda's window, its keys and its settings",
        &[
            ("act", "banda act overview.toggle"),
            ("menu", "banda menu actions"),
            ("files", "banda files ."),
            ("keys", "banda keys bind Alt+M column.maximize"),
            ("settings", "banda settings check"),
            ("look", "banda look themes"),
            ("modules", "banda modules"),
        ],
    ),
    (
        "This machine, for its Person",
        &[
            ("status", "banda status"),
            ("start", "banda start"),
            ("stop", "banda stop"),
            ("update", "banda update --check"),
            ("machine", "banda machine"),
            ("project", "banda project add ~/code/app"),
            ("app", "banda app list"),
            ("export", "banda export --app agents --project <id>"),
            ("account", "banda account list"),
            ("harness", "banda harness setup claude"),
            ("secret", "banda secret get <account>"),
            ("browser", "banda browser setup"),
            ("devices", "banda devices list"),
            ("pair", "banda pair arc"),
        ],
    ),
    (
        "Run by Banda itself",
        &[("serve", "banda serve"), ("mcp", "banda mcp")],
    ),
];

/// The line of an Agent's tools, which are commands by their names and
/// no subcommand of clap's.
const TOOL: (&str, &str) = (
    "<tool>",
    "An Agent's tool by its name: `banda tasks`, `banda send --task <id> --text hi`",
);

/// `command`, `banda` whole, with its help in groups and an example at
/// the end of each command's own.
pub fn grouped(mut command: Command) -> Command {
    for (name, example) in GROUPS.iter().flat_map(|(_, commands)| commands.iter()) {
        command =
            command.mut_subcommand(name, |own| own.after_help(format!("Example:\n  {example}")));
    }
    let help = whole(&command);
    command.override_help(help)
}

/// What `banda --help` prints.
fn whole(command: &Command) -> String {
    let about = command.get_about().map(ToString::to_string);
    let mut help = format!(
        "{}\n\nUsage: banda [--host <machine>] <command>\n",
        about.unwrap_or_default()
    );
    for (at, (title, commands)) in GROUPS.iter().enumerate() {
        write!(help, "\n{title}:\n").ok();
        let about = |name: &str| {
            let own = command.find_subcommand(name)?;
            Some(own.get_about()?.to_string())
        };
        let lines = commands
            .iter()
            .map(|(name, _)| (*name, about(name).unwrap_or_default()));
        // The tools' line goes with the methods they ask.
        let tools = (at == 0).then_some((TOOL.0, TOOL.1.to_owned()));
        for (name, about) in lines.chain(tools) {
            writeln!(help, "  {name:<9} {about}").ok();
        }
    }
    help.push_str(
        "\n`banda <command> --help` says the whole, with an example.\n\n\
         Options:\n  \
           --host <machine>  Asks another machine of hosts.toml, for status, call and follow\n  \
           -h, --help        Prints this\n  \
           -V, --version     Prints which Banda this is",
    );
    help
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn every_command_is_in_one_group_and_the_help_fits_a_screen() {
        let command = grouped(crate::Cli::command());
        let mut grouped: Vec<&str> = (GROUPS.iter())
            .flat_map(|(_, commands)| commands.iter().map(|(name, _)| *name))
            .collect();
        grouped.sort_unstable();
        let mut shown: Vec<&str> = (command.get_subcommands())
            .filter(|own| !own.is_hide_set())
            .map(Command::get_name)
            .collect();
        shown.sort_unstable();
        assert_eq!(grouped, shown, "a command is in one group of `help.rs`");

        let help = whole(&command);
        assert!(help.lines().count() <= 50, "{}", help.lines().count());
        for line in help.lines() {
            assert!(line.chars().count() <= 100, "too wide: {line}");
        }
        // Each example is of its own command.
        for (name, example) in GROUPS.iter().flat_map(|(_, commands)| commands.iter()) {
            assert!(example.starts_with(&format!("banda {name}")), "{example}");
        }
    }
}
