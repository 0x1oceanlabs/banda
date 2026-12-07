//! The Tiling's file, `~/.config/banda/tiling.toml`: how the Tiling
//! behaves, as the Person chooses (ADR 0127, decision 4). It holds the
//! Flow, a column's widths, and rules by kind of Pane: how wide a new
//! column for one opens, and where it opens when no one named a place.
//!
//! The engine reads it as a Pane opens ([`read`]), so a key, an Agent and
//! `banda` get the same answer, and `placing` decides by it. A client that
//! draws ahead takes the same file from the look, as `files["tiling.toml"]`,
//! and gives the rule the same.
//!
//! The file says how the engine places: free, or the row. Solo is a view
//! of the row, each device's own, kept with that device's view and
//! written nowhere here (ADR 0127, decision 3). `flow = "solo"` stays a
//! value of the file: the row, and the Person's default for a device that
//! has not chosen.

use banda_look::columns::{Widths, WidthsSettings, no_width};
use banda_look::keyed::spans_in;
use banda_look::{OneFile, Problem};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use toml::Spanned;
use ts_rs::TS;

use banda_tiling::columns::share;
use banda_tiling::placing::Via;
pub use banda_tiling::rule::{Flow, Front, Opens, Rule, When};

/// The file's name in the config folder.
pub const NAME: &str = "tiling.toml";

/// The file as Banda writes it first, every default named.
pub const TEMPLATE: &str = include_str!("../tiling.toml");

/// A rule for one kind of Pane, as the file says it. Every key is
/// optional: what a rule leaves out is as the kind's App and the Flow say.
#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RuleSettings {
    /// A new column's width for a Pane of this kind: a share of the
    /// screen, such as "1/3", or "1" for all of it.
    #[schemars(with = "Option<String>")]
    pub width: Option<Spanned<String>>,
    /// Where a Pane of this kind opens when no one named a place: "beside",
    /// right of the Pane in front; "below", under it, in its column;
    /// "group", in its Group; or "project", last on its Project's
    /// workspace, in the row. With no Pane in front, and in the row from a
    /// workspace of another Project, it opens as the Flow says. Also
    /// "beside-group", right of the whole Group of the Pane in front;
    /// "project-start", first on its Project's workspace, in the row; and
    /// "here", last on the workspace on screen.
    pub opens: Option<Opens>,
    /// Lines that say where it opens by how it is asked for and from what,
    /// each `[[rule.<app>.<kind>.when]]`, with `via`, `from` and `opens`.
    /// They go before the rule's own `opens`, the first that holds first.
    pub when: Option<Vec<WhenSettings>>,
}

/// A line of a rule, as the file says it. It is read whatever it holds
/// and checked after (`check`), so a line with a wrong word, a key no line
/// has or no `opens` is named and left out whole: with the wrong part
/// alone left out, as the look leaves a key out, it would hold for more
/// than its writer meant.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct WhenSettings {
    /// How you asked: "click", in the Pane in front, a path or a link; or
    /// "key", a key, a menu, the sidebar or banda.
    #[schemars(with = "Option<Via>")]
    pub via: Option<Spanned<toml::Value>>,
    /// What is in front: "pane", any Pane; or "group", a Task or a Pane
    /// in a Group.
    #[schemars(with = "Option<Front>")]
    pub from: Option<Spanned<toml::Value>>,
    /// Where it opens then, as the rule's `opens` says a place.
    #[schemars(with = "Opens")]
    pub opens: Option<Spanned<toml::Value>>,
    /// Keys no line has.
    #[serde(flatten)]
    #[schemars(skip)]
    pub other: BTreeMap<String, toml::Value>,
}

/// Where in the file a line is wrong, where it is known, and what to say.
type Wrong = (Option<std::ops::Range<usize>>, String);

/// The word `written` as one of `T`'s, or where it is and what to say.
fn word<T: serde::de::DeserializeOwned>(written: &Spanned<toml::Value>) -> Result<T, Wrong> {
    (written.get_ref().clone().try_into())
        .map_err(|error: toml::de::Error| (Some(written.span()), error.message().to_owned()))
}

impl WhenSettings {
    /// The line it says, or the first thing wrong in it.
    fn line(&self) -> Result<When, Wrong> {
        let said = [&self.via, &self.from, &self.opens];
        let here = said.into_iter().flatten().next().map(Spanned::span);
        if let Some(key) = self.other.keys().next() {
            let says = format!("a line of a rule has `via`, `from` and `opens`, not `{key}`");
            return Err((here, says));
        }
        let Some(opens) = &self.opens else {
            let says = "a line of a rule says where it opens: `opens`".to_owned();
            return Err((here, says));
        };
        Ok(When {
            via: self.via.as_ref().map(word).transpose()?,
            from: self.from.as_ref().map(word).transpose()?,
            opens: word(opens)?,
        })
    }
}

/// How Panes stand: the Flow, the widths, and rules by kind of Pane. A
/// key, an Agent and banda get the same answer.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TilingSettings {
    /// Where a Pane opens. Solo here is the start for a device that has
    /// not chosen: its key and the Flow on the bar turn it on one device.
    #[schemars(extend("x-person" = true))]
    pub flow: Option<Flow>,
    /// A column's widths and a Pane's heights.
    pub columns: Option<WidthsSettings>,
    /// Rules by kind of Pane, each a table named by the kind:
    /// `[rule.terminal.terminal]` is the rule of `terminal.terminal`.
    pub rule: Option<BTreeMap<String, BTreeMap<String, RuleSettings>>>,
}

/// How the Tiling behaves, every key resolved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct Tiling {
    pub flow: Flow,
    /// A column's widths and a Pane's heights.
    pub columns: Widths,
    /// The rules, by kind of Pane: `terminal.terminal`.
    pub rules: BTreeMap<String, Rule>,
}

impl OneFile for TilingSettings {
    const NAME: &'static str = NAME;
    const TEMPLATE: &'static str = TEMPLATE;
    type Resolved = Tiling;

    fn defaults() -> Self {
        TilingSettings {
            flow: Some(Flow::default()),
            columns: Some(WidthsSettings::defaults()),
            rule: None,
        }
    }

    fn over(self, under: Self) -> Self {
        TilingSettings {
            flow: self.flow.or(under.flow),
            // Key by key: a file may say one width and leave the rest.
            columns: match (self.columns, under.columns) {
                (Some(mine), Some(under)) => Some(mine.over(under)),
                (mine, under) => mine.or(under),
            },
            rule: self.rule.or(under.rule),
        }
    }

    fn resolved(self) -> Tiling {
        let rules = (self.rule.into_iter().flatten())
            .flat_map(|(app, panes)| {
                panes.into_iter().map(move |(pane, rule)| {
                    let rule = Rule {
                        width: rule.width.map(Spanned::into_inner),
                        opens: rule.opens,
                        // `check` has named and left out what is no line.
                        when: (rule.when.iter().flatten())
                            .filter_map(|line| line.line().ok())
                            .collect(),
                    };
                    (format!("{app}.{pane}"), rule)
                })
            })
            .filter(|(_, rule)| *rule != Rule::default())
            .collect();
        Tiling {
            flow: self.flow.unwrap_or_default(),
            columns: self.columns.unwrap_or_default().resolve(),
            rules,
        }
    }

    /// A width that is no share of the screen is named and left out; the
    /// rest of its rule, and of the widths, still holds.
    fn check(&mut self, path: &Path, text: &str, problems: &mut Vec<Problem>) {
        for (span, message) in self.columns.iter().flat_map(WidthsSettings::problems) {
            problems.push(Problem::at(path, text, span, message));
        }
        let rules = self.rule.iter_mut().flatten();
        for rule in rules.flat_map(|(_, panes)| panes.values_mut()) {
            if let Some(width) = rule.width.take_if(|width| share(width.get_ref()).is_none()) {
                let says = no_width(width.get_ref());
                problems.push(Problem::at(path, text, Some(width.span()), says));
            }
            // What is no line is named and left out whole.
            if let Some(when) = &mut rule.when {
                when.retain(|line| match line.line() {
                    Ok(_) => true,
                    Err((span, says)) => {
                        problems.push(Problem::at(path, text, span, says));
                        false
                    }
                });
            }
        }
    }
}

/// How the Tiling behaves on this machine, as the `tiling.toml` in
/// `config` says now, read when asked, so a change holds from the next
/// Pane with nothing to follow. A file that is not there says nothing; a
/// wrong key is logged and left out, as the look leaves it out.
pub fn read(config: &Path) -> Tiling {
    banda_look::file::resolved_at::<TilingSettings>(&config.join(NAME))
}

/// What is wrong in `text`, the file at `path`, that the file alone cannot
/// say: a rule of a kind of Pane that none of `kinds` is. The rule does
/// nothing, as no such Pane opens.
pub fn unknown_kinds(path: &Path, text: &str, kinds: &BTreeSet<String>) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (app, _) in spans_in(text, &["rule"]) {
        for (pane, span) in spans_in(text, &["rule", &app]) {
            let kind = format!("{app}.{pane}");
            if kinds.contains(&kind) {
                continue;
            }
            let says = format!("rule.{kind}: no kind of Pane here is called {kind}");
            problems.push(Problem {
                key: Some(format!("rule.{kind}")),
                ..Problem::at(path, text, Some(span), says)
            });
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_look::Places;
    use banda_look::keyed::Keyed;

    fn resolved(tiling: Option<&str>) -> (Tiling, Keyed, Vec<Problem>) {
        let folder = tempfile::tempdir().unwrap();
        if let Some(text) = tiling {
            std::fs::write(folder.path().join(NAME), text).unwrap();
        }
        let (mut problems, mut watched) = (Vec::new(), Vec::new());
        let (tiling, keyed) = banda_look::file::resolve::<TilingSettings>(
            &Places::at(folder.path()),
            &mut problems,
            &mut watched,
        );
        assert_eq!(tiling, read(folder.path()), "the engine reads the same");
        (tiling, keyed, problems)
    }

    #[test]
    fn the_flow_is_the_row_unless_the_file_says_another() {
        let (tiling, keyed, problems) = resolved(None);
        assert_eq!(tiling, Tiling::default());
        assert_eq!(tiling.flow, Flow::Row);
        assert_eq!(keyed["flow"].from.layer, "defaults");
        assert!(problems.is_empty());
        let (tiling, _, problems) = resolved(Some(TEMPLATE));
        assert_eq!(tiling, Tiling::default(), "the template says the defaults");
        assert!(problems.is_empty(), "{problems:?}");
        let (tiling, keyed, _) = resolved(Some("\nflow = \"solo\"\n"));
        assert_eq!(tiling.flow, Flow::Solo);
        assert_eq!(keyed["flow"].from.line, Some(2));
    }

    #[test]
    fn the_template_s_rule_reads_once_its_lines_are_said() {
        let said: String = TEMPLATE
            .lines()
            .map(|line| line.strip_prefix("# ").unwrap_or(line).to_owned() + "\n")
            .filter(|line| line.starts_with('[') || line.contains(" = "))
            .collect();
        let (tiling, _, problems) = resolved(Some(&said));
        assert!(problems.is_empty(), "{problems:?}\n{said}");
        let rule = Rule {
            width: Some("1/3".to_owned()),
            opens: Some(Opens::Beside),
            when: vec![When {
                via: Some(Via::Click),
                from: Some(Front::Group),
                opens: Opens::Below,
            }],
        };
        assert_eq!(
            tiling.rules,
            BTreeMap::from([("terminal.terminal".to_owned(), rule)])
        );
    }

    #[test]
    fn a_width_that_is_no_share_is_named() {
        let text = "[columns]\ndefault = \"wide\"\npresets = []\nalone = \"1/2\"\n";
        let (tiling, _, problems) = resolved(Some(text));
        let lines: Vec<_> = problems.iter().map(|problem| problem.line).collect();
        assert_eq!(lines, [None, Some(2)], "{problems:?}");
        assert_eq!(tiling.columns.default, "1/2", "Banda's");
        assert_eq!(tiling.columns.presets, Widths::default().presets);
        assert_eq!(tiling.columns.alone, "1/2", "the rest holds");
    }

    #[test]
    fn a_rule_holds_a_width_and_where_its_kind_opens() {
        let text = "[rule.terminal.terminal]\nwidth = \"1/3\"\n\n\
                    [rule.git.diff]\nopens = \"group\"\nwidth = \" 2/3 \"\n\n\
                    [rule.files.tree]\n";
        let (tiling, keyed, problems) = resolved(Some(text));
        assert!(problems.is_empty(), "{problems:?}");
        let kinds: Vec<_> = tiling.rules.keys().map(String::as_str).collect();
        assert_eq!(
            kinds,
            ["git.diff", "terminal.terminal"],
            "one that sets nothing is none"
        );
        assert_eq!(
            tiling.rules["terminal.terminal"].width.as_deref(),
            Some("1/3")
        );
        assert_eq!(tiling.rules["terminal.terminal"].opens, None);
        assert_eq!(tiling.rules["git.diff"].opens, Some(Opens::Group));
        assert_eq!(keyed["rule.git.diff.opens"].from.line, Some(5));
    }

    #[test]
    fn a_wrong_value_is_named_and_left_out_and_the_rest_holds() {
        let text = "[rule.terminal.terminal]\nwidth = \"wide\"\nopens = \"beside\"\n\n\
                    [rule.git.diff]\nopens = \"sideways\"\nwidth = \"1/2\"\n";
        let (tiling, _, problems) = resolved(Some(text));
        let said: Vec<_> = (problems.iter())
            .map(|problem| (problem.key.as_deref(), problem.line))
            .collect();
        assert_eq!(
            said,
            [
                (Some("rule.git.diff.opens"), Some(6)),
                (Some("rule.terminal.terminal.width"), Some(2)),
            ]
        );
        let terminal = &tiling.rules["terminal.terminal"];
        assert_eq!(
            (terminal.width.as_deref(), terminal.opens),
            (None, Some(Opens::Beside))
        );
        let diff = &tiling.rules["git.diff"];
        assert_eq!((diff.width.as_deref(), diff.opens), (Some("1/2"), None));
        // A key no rule has is named too.
        let (_, _, problems) = resolved(Some("[rule.git.diff]\nheight = \"1/2\"\n"));
        assert_eq!(problems.len(), 1, "{problems:?}");
    }

    #[test]
    fn a_rule_s_lines_say_where_its_kind_opens_by_how_it_is_asked_for() {
        let text = "[rule.git.diff]\nopens = \"beside-group\"\n\n\
                    [[rule.git.diff.when]]\nvia = \"key\"\nfrom = \"group\"\nopens = \"group\"\n\n\
                    [[rule.git.diff.when]]\nopens = \"here\"\n\n\
                    [[rule.files.tree.when]]\nfrom = \"pane\"\nopens = \"project-start\"\n";
        let (tiling, _, problems) = resolved(Some(text));
        assert!(problems.is_empty(), "{problems:?}");
        let diff = &tiling.rules["git.diff"];
        assert_eq!(diff.opens, Some(Opens::BesideGroup));
        let line = |via, from, opens| When { via, from, opens };
        assert_eq!(
            diff.when,
            [
                line(Some(Via::Key), Some(Front::Group), Opens::Group),
                line(None, None, Opens::Here),
            ]
        );
        // A rule of lines alone is a rule.
        let tree = &tiling.rules["files.tree"].when;
        assert_eq!(*tree, [line(None, Some(Front::Pane), Opens::ProjectStart)]);
        // A line with a wrong word, a key no line has, a value that is no
        // word or no `opens` is named and left out whole: with the wrong
        // part alone left out it would hold for more than was meant. The
        // rest of its rule, and of the file, holds.
        for bad in [
            "via = \"mouse\"\nopens = \"here\"",
            "from = \"thread\"\nopens = \"here\"",
            "opens = \"left\"",
            "fron = \"group\"\nopens = \"here\"",
            "via = 1\nopens = \"here\"",
            "via = \"key\"",
        ] {
            let text = format!(
                "flow = \"free\"\n[rule.git.diff]\nwidth = \"1/3\"\n\
                 [[rule.git.diff.when]]\n{bad}\n\
                 [[rule.git.diff.when]]\nopens = \"below\"\n"
            );
            let (tiling, _, problems) = resolved(Some(&text));
            assert_eq!(problems.len(), 1, "{bad}: {problems:?}");
            assert_eq!(tiling.flow, Flow::Free, "{bad}");
            let rule = &tiling.rules["git.diff"];
            assert_eq!(rule.width.as_deref(), Some("1/3"), "{bad}");
            assert_eq!(rule.when, [line(None, None, Opens::Below)], "{bad}");
        }
    }

    #[test]
    fn a_rule_of_a_kind_no_app_has_is_named_at_its_line() {
        let kinds = BTreeSet::from(["terminal.terminal".to_owned()]);
        let path = Path::new("/c/tiling.toml");
        let text = "flow = \"row\"\n\n[rule.terminal.terminal]\nwidth = \"1/3\"\n\n\
                    [rule.terminal.shell]\nwidth = \"1/3\"\n\n[rule.nobody]\n";
        let problems = unknown_kinds(path, text, &kinds);
        let said: Vec<_> = (problems.iter())
            .map(|problem| (problem.key.as_deref(), problem.line))
            .collect();
        assert_eq!(said, [(Some("rule.terminal.shell"), Some(6))]);
        assert!(problems[0].message.contains("terminal.shell"));
        assert!(
            unknown_kinds(path, "rule = \n", &kinds).is_empty(),
            "not TOML"
        );
    }
}
