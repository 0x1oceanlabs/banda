//! The Banda skill (ADR 0011): what an Agent needs to know to work in
//! Banda and to change it for its Person.
//!
//! It has two parts, as skills have:
//! - **the core**, `SKILL.md` in this crate: Banda's words, how to change
//!   it safely and where things live. It is short and always read first.
//! - **topics**, read when needed. Each part of Banda writes its own, in a
//!   `skill/` folder beside its code (`platform/look/skill/sidebar.md`), and may
//!   include the files it ships, so a topic never drifts from the code.
//!   This crate gathers them when it is built; a new part of Banda adds a
//!   topic and changes nothing here.
//!
//! The same text reaches an Agent in several ways: `banda skill` prints
//! it, `banda skill --export` writes it as an Agent Skills folder, and
//! `banda mcp` gives a brief as its instructions, which a client keeps
//! only the start of, and the core and each topic through its `skill`
//! tool (ADR 0019, ADR 0037). The brief is the core's sections marked
//! `<!-- brief -->`, up to a `<!-- brief ends -->` where only their start
//! goes in it; a session that takes a system prompt reads it there
//! (ADR 0165).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// One topic: a page of the skill an Agent reads when it needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Topic {
    /// One word, the page's file name: `sidebar`.
    pub name: &'static str,
    /// One line that says when to read it.
    pub description: &'static str,
    /// The page, without its front matter.
    pub body: &'static str,
    /// Where the page is written, from the repository's top.
    pub source: &'static str,
}

/// How an Agent reaches a topic from the core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// It runs `banda skill <topic>`.
    Command,
    /// It reads `references/<topic>.md` beside `SKILL.md`.
    Files,
    /// It calls the `skill` tool of `banda mcp` with the topic.
    Tool,
}

const CORE: &str = include_str!("../SKILL.md");
/// The line in the core that marks the section after it as the brief's,
/// and the line that ends the brief's part of it before the section does.
const BRIEF_MARK: &str = "<!-- brief -->\n";
const BRIEF_ENDS: &str = "<!-- brief ends -->\n";
/// What the brief says before the core's sections: what Banda is.
const HEAD: &str = "# Banda

Banda is a tiling workspace for working with Agents. You run in one of
its Tasks, and your Person sees your work in a Pane of Banda's window.
";
/// What the brief says after them: where the rest is.
const THE_SKILL: &str = "## The Banda skill

The `skill` tool gives the Banda skill: Banda's words, how to change it
and where things live. Read it, with no topic first, before you change
Banda, open its menu, add a Project or drive the browser's tabs, and
its topic `apps` before you write an App: what keeps records for your
Person and their Agents, with no server or database of its own.
";
const PAGES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/topics.rs"));

/// Every topic, by name.
pub fn topics() -> Vec<Topic> {
    let mut topics: Vec<Topic> = PAGES
        .iter()
        .map(|(source, text)| page(source, text))
        .collect();
    topics.sort_by_key(|topic| topic.name);
    topics
}

/// The topic `name`, if there is one.
pub fn topic(name: &str) -> Option<Topic> {
    topics().into_iter().find(|topic| topic.name == name)
}

/// The core, with every topic listed at its end and how to reach it.
pub fn core(reach: Reach) -> String {
    let unmarked = CORE.replace(BRIEF_MARK, "").replace(BRIEF_ENDS, "");
    let mut text = unmarked.trim_end().to_owned();
    text.push_str("\n\n## Topics\n\n");
    text.push_str(&list(reach));
    text
}

/// What `banda mcp` says as its `instructions`, which a client keeps only
/// the start of (Claude Code, 4,096 characters), and what a session takes
/// as its system prompt (ADR 0165): what Banda is, the rules an Agent
/// needs before it would ask, as when to show a Visual, and the `skill`
/// tool for the rest. The rules are the core's sections marked for it, in
/// the core's order (ADR 0165, decision 3).
pub fn brief() -> &'static str {
    static BRIEF: LazyLock<String> = LazyLock::new(|| {
        let mut text = HEAD.to_owned();
        for marked in CORE.split(BRIEF_MARK).skip(1) {
            let section = marked.split_once("\n## ").map_or(marked, |(own, _)| own);
            let section = section
                .split_once(BRIEF_ENDS)
                .map_or(section, |(part, _)| part);
            text.push('\n');
            text.push_str(section.trim_end());
            text.push('\n');
        }
        text.push('\n');
        text.push_str(THE_SKILL);
        text
    });
    &BRIEF
}

/// Whether the brief names `word` as code, in backticks, as it names the
/// tools it asks every Task to use: `plan`, `later`. `banda mcp` keeps
/// those loaded for a client that puts off the rest, so a backtick here
/// changes what it lists; a topic's name counts as one too.
pub fn names(word: &str) -> bool {
    brief().contains(&format!("`{word}`"))
}

/// What `banda mcp` says as its `instructions` to a session that took
/// Banda's facts as its system prompt (ADR 0165, decision 2): what Banda
/// is, the brief's head, and where the rest is, so the facts are not said
/// twice.
pub fn pointer() -> &'static str {
    static POINTER: LazyLock<String> = LazyLock::new(|| {
        format!(
            "{HEAD}\nThese tools are Banda's. What Banda tells you is in your system \
             prompt, and the `skill` tool gives the Banda skill.\n"
        )
    });
    &POINTER
}

/// A topic's page, or with no topic the core; or, for a topic there is
/// not, words that say so and list the topics there are.
pub fn read(name: Option<&str>, reach: Reach) -> Result<String, String> {
    match name {
        None => Ok(core(reach)),
        Some(name) => topic(name)
            .map(|topic| topic.body.to_owned())
            .ok_or_else(|| format!("There is no topic \"{name}\".\n\n{}", list(reach))),
    }
}

/// How to reach a topic, then every topic with when to read it.
fn list(reach: Reach) -> String {
    let mut text = match reach {
        Reach::Command => "Read one with `banda skill <topic>`.\n\n",
        Reach::Files => "Each is a file in `references/`.\n\n",
        Reach::Tool => "Read one with the `skill` tool: `{\"topic\": \"<topic>\"}`.\n\n",
    }
    .to_owned();
    for topic in topics() {
        let name = match reach {
            Reach::Command | Reach::Tool => format!("`{}`", topic.name),
            Reach::Files => format!("[{0}](references/{0}.md)", topic.name),
        };
        writeln!(text, "- {name}: {}", topic.description).unwrap();
    }
    text
}

/// The skill's name, which its folder is named too (agentskills.io).
const NAME: &str = "banda";

/// Writes the skill as an Agent Skills folder, `SKILL.md` and
/// `references/<topic>.md`, so a Person can give it to any Harness: in
/// `folder` where it is named as the skill, `.` too, else in a folder of
/// that name inside it, as the format asks (#4175). Answers the folder it
/// wrote, or what failed, by its path.
pub fn export(folder: &Path) -> Result<PathBuf, String> {
    let whole = dunce::canonicalize(folder).unwrap_or_else(|_| folder.to_owned());
    let folder = match whole.file_name().is_some_and(|name| name == NAME) {
        true => whole,
        false => whole.join(NAME),
    };
    let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
    let references = folder.join("references");
    std::fs::create_dir_all(&references).map_err(failed)?;
    std::fs::write(folder.join("SKILL.md"), core(Reach::Files)).map_err(failed)?;
    for topic in topics() {
        let page = references.join(format!("{}.md", topic.name));
        std::fs::write(page, topic.body).map_err(failed)?;
    }
    Ok(folder)
}

/// The front matter's `name` and `description`, and the page under it.
fn page(source: &'static str, text: &'static str) -> Topic {
    let wrong = |what: &str| -> ! { panic!("{source}: {what}") };
    let rest = text
        .strip_prefix("---\n")
        .unwrap_or_else(|| wrong("a topic starts with front matter, ---"));
    let (head, body) = rest
        .split_once("\n---\n")
        .unwrap_or_else(|| wrong("its front matter ends with ---"));
    let field = |key: &str| {
        head.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
            .map(str::trim)
            .unwrap_or_else(|| wrong(&format!("its front matter needs {key}")))
    };
    Topic {
        name: field("name"),
        description: field("description"),
        body: body.trim_start_matches('\n'),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_topic_is_named_as_its_file_and_says_when_to_read_it() {
        let topics = topics();
        assert!(!topics.is_empty());
        for topic in &topics {
            let file = Path::new(topic.source).file_stem().unwrap();
            assert_eq!(file, topic.name, "{}", topic.source);
            assert!(
                topic
                    .name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '-'),
                "{}",
                topic.name
            );
            assert!(
                !topic.description.is_empty() && topic.description.len() <= 200,
                "{}: a description is one line of at most 200 bytes",
                topic.source
            );
            assert!(
                !topic.body.contains("<!-- include"),
                "{}: an include was left",
                topic.source
            );
        }
        let mut names: Vec<_> = topics.iter().map(|t| t.name).collect();
        names.dedup();
        assert_eq!(names.len(), topics.len(), "two topics share a name");
    }

    #[test]
    fn the_core_lists_every_topic() {
        let text = core(Reach::Command);
        assert!(text.starts_with("---\nname: banda\n"));
        for topic in topics() {
            assert!(text.contains(&format!("- `{}`: ", topic.name)));
        }
        assert!(core(Reach::Files).contains("(references/sidebar.md)"));
        assert!(core(Reach::Tool).contains("the `skill` tool"));
        assert_eq!(read(None, Reach::Tool), Ok(core(Reach::Tool)));
        // An Agent pays for the core each time it reads it (ADR 0173,
        // decision 5): what few Tasks need is a topic. The number only
        // falls.
        let size = core(Reach::Tool).len();
        assert!(
            size <= 21_000,
            "the core is {size} bytes: move a section to a topic"
        );
        // Each of Add Project's ways has its door in the skill (#4271).
        let projects = topic("projects").unwrap().body;
        for way in ["new", "folder", "file"] {
            assert!(projects.contains(&format!("`project.add.{way}`")), "{way}");
        }
        assert_eq!(
            read(Some("look"), Reach::Command),
            Ok(topic("look").unwrap().body.into())
        );
        let none = read(Some("nope"), Reach::Command).unwrap_err();
        assert!(none.starts_with("There is no topic \"nope\".\n\nRead one with `banda skill"));
        assert!(none.contains("- `sidebar`: "));
    }

    #[test]
    fn the_brief_fits_what_a_client_keeps_and_names_the_skill() {
        // Claude Code keeps 4,096 characters of a server's instructions,
        // its own heading over them included.
        assert!(
            brief().chars().count() <= 4_000,
            "the brief is {} characters: shorten a section SKILL.md marks <!-- brief -->, \
             or end its part sooner with <!-- brief ends -->",
            brief().chars().count()
        );
        // Its rules are the core's marked sections, and the skill last.
        let headings: Vec<_> = brief().lines().filter(|l| l.starts_with("## ")).collect();
        assert_eq!(headings.len(), CORE.matches(BRIEF_MARK).count() + 1);
        assert!(headings.contains(&"## Showing, not only telling"));
        assert_eq!(headings.last(), Some(&"## The Banda skill"));
        assert!(brief().starts_with(HEAD) && !brief().contains("<!--"));
        assert!(names("plan") && names("skill") && !names("send") && !names("Plan"));
        assert!(
            !core(Reach::Tool).contains("<!--"),
            "the mark is not the skill's"
        );
    }

    #[test]
    fn a_session_told_banda_s_facts_hears_only_what_banda_is() {
        let told = pointer();
        assert!(told.starts_with("# Banda\n\nBanda is a tiling workspace"));
        assert!(!told.contains("\n## "), "no rule of the brief's: {told}");
        assert!(told.ends_with("the `skill` tool gives the Banda skill.\n"));
    }

    #[test]
    fn a_topic_shows_the_files_banda_ships() {
        let sidebar = topic("sidebar").unwrap().body;
        assert!(sidebar.contains(
            "```toml\n#:schema ./schemas/sidebar.schema.json\n# How Banda's sidebar arranges"
        ));
        let look = topic("look").unwrap().body;
        assert!(look.contains("```toml\n#:schema ./schemas/look.schema.json\n# How Banda looks."));
    }

    /// The export is an Agent Skills folder as the specification says
    /// (agentskills.io/specification, #4175): named as the skill, whose
    /// name and description are of the lengths it allows, and whose
    /// `SKILL.md` is under 500 lines.
    #[test]
    fn export_writes_an_agent_skills_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = export(dir.path()).unwrap();
        let whole = dunce::canonicalize(dir.path()).unwrap();
        assert_eq!(folder, whole.join(NAME));
        // A folder named as the skill already takes it as it is.
        assert_eq!(export(&folder).unwrap(), folder);
        let skill = std::fs::read_to_string(folder.join("SKILL.md")).unwrap();
        let core = page("SKILL.md", skill.clone().leak());
        let name = core.name;
        let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        assert!((1..=64).contains(&name.len()) && name.chars().all(allowed));
        assert!(!name.starts_with('-') && !name.ends_with('-') && !name.contains("--"));
        assert_eq!(name, NAME);
        assert!((1..=1024).contains(&core.description.chars().count()));
        let lines = skill.lines().count();
        assert!(lines < 500, "SKILL.md is {lines} lines");
        for topic in topics() {
            let page = folder.join(format!("references/{}.md", topic.name));
            assert_eq!(std::fs::read_to_string(page).unwrap(), topic.body);
        }
    }
}
