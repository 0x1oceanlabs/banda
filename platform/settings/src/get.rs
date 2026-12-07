//! What a settings file says now, key by key, and where each value comes
//! from (ADR 0149, step 4): what the window shows a Person, for an Agent
//! and `banda settings get`, which the window's rows do not show them.

use crate::Settings;
use banda_look::Places;
use banda_look::keyed::{From, Keyed};
use std::fmt::Write;

impl Settings {
    /// Each key of the file called `name` as it stands on this machine,
    /// one a line: `tile.border = 2  # your file, line 3`, or `# Banda's
    /// own` for a value no file says. With `key`, that key, or the keys of
    /// that table. Without, a file Banda only checks, as the Harness list,
    /// is given as it is written: its lists of tables are no keys. What is
    /// wrong in it follows. A key its schema has with no value now is
    /// said to have none. Refuses a file that is not one of Banda's, and a key
    /// the file has not.
    pub fn get(self, places: &Places, name: &str, key: Option<&str>) -> Result<String, String> {
        let Some(file) = self.file(name) else {
            return Err(format!("{name} is not one of Banda's settings files"));
        };
        // The look as the window has it, every file's keys with it.
        let look = banda_look::resolve(places, &|| None, &self.also(), &self.manifests()).look;
        // A module's file the look only checks, as the Harness list, has
        // lists of tables that are no keys: whole, or for a key in one of
        // them, it is given as written.
        let checked = !file.resolves() && !banda_look::FILES.iter().any(|own| own.name == name);
        let keyed = &look.settings[name];
        let table = key.map(|key| key.split('.').next().unwrap_or(key));
        let listed = table.is_none_or(|table| {
            !keyed
                .keys()
                .any(|each| each.split('.').next() == Some(table))
        });
        let mut said = if checked && listed {
            match std::fs::read_to_string(places.config.join(name)) {
                Ok(text) => text,
                Err(_) => format!("# {name} is not there yet: every key is Banda's own.\n"),
            }
        } else {
            match (lines(keyed, key, name), key) {
                // A key its schema has, with no value now: not a file's
                // that reads, nor one default of Banda's.
                (Err(_), Some(key)) if has(&file.schema().to_value(), key) => format!(
                    "# {key} has no value now: no file says one that reads, and it has no one \
                     default. `banda settings schema {name}` says at the key what holds then.\n"
                ),
                (lines, _) => lines?,
            }
        };
        let here = |path: &str| std::path::Path::new(path).file_name() == Some(name.as_ref());
        for problem in look.problems.iter().filter(|problem| here(&problem.path)) {
            let _ = writeln!(said, "# wrong: {problem}");
        }
        Ok(said.trim_end().to_owned())
    }
}

/// The keys `key` names, as a key or a table, one a line.
fn lines(keyed: &Keyed, key: Option<&str>, name: &str) -> Result<String, String> {
    let named = |each: &str| match key {
        None => true,
        Some(key) => {
            each == key
                || each
                    .strip_prefix(key)
                    .is_some_and(|rest| rest.starts_with('.'))
        }
    };
    let mut said = String::new();
    for (each, setting) in keyed.iter().filter(|(each, _)| named(each)) {
        let value = toml_of(&setting.value);
        let _ = writeln!(said, "{each} = {value}  # {}", whence(&setting.from, name));
    }
    if said.is_empty() {
        return Err(match key {
            Some(key) => {
                format!("{name} has no key {key}: `banda settings schema {name}` lists them")
            }
            None => format!("{name} has no keys"),
        });
    }
    Ok(said)
}

/// Whether a file's `schema` has `key`: a key of it or a table of it,
/// through `$ref`s and the forms a key may take (`anyOf`). A table that
/// takes the Person's own keys, as `binds` or a Harness's ID, has any key,
/// and what is under it by its values' schema.
fn has(schema: &serde_json::Value, key: &str) -> bool {
    fn under(root: &serde_json::Value, at: &serde_json::Value, parts: &[&str]) -> bool {
        let at = match at.get("$ref").and_then(|path| path.as_str()) {
            Some(path) => &root["$defs"][path.trim_start_matches("#/$defs/")],
            None => at,
        };
        let Some((part, rest)) = parts.split_first() else {
            return true;
        };
        let named = at.get("properties").and_then(|keys| keys.get(*part));
        let any = || at.get("additionalProperties").filter(|any| any.is_object());
        if let Some(next) = named.or_else(any) {
            return under(root, next, rest);
        }
        let forms = ["anyOf", "oneOf"]
            .into_iter()
            .filter_map(|of| at.get(of)?.as_array());
        forms.flatten().any(|form| under(root, form, parts))
    }
    let parts: Vec<_> = key.split('.').collect();
    !parts.contains(&"") && under(schema, schema, &parts)
}

/// Where a value comes from, in words: the Person's file and its line,
/// the theme, or Banda.
fn whence(from: &From, name: &str) -> String {
    let file = from
        .path
        .as_deref()
        .and_then(|path| std::path::Path::new(path).file_name())
        .and_then(|file| file.to_str())
        .unwrap_or(name);
    let line = from
        .line
        .map(|line| format!(", line {line}"))
        .unwrap_or_default();
    match from.layer.as_str() {
        "file" if file == name => format!("your file{line}"),
        "file" => format!("your {file}{line}"),
        "defaults" => "Banda's own".to_owned(),
        layer => format!("the {layer}{line}"),
    }
}

/// A value as TOML says it: `"glass"`, `0.6`, `["1/2", "1"]`.
fn toml_of(value: &serde_json::Value) -> String {
    use serde_json::Value as Json;
    match value {
        Json::Null => "none".to_owned(),
        Json::Array(items) => {
            let items: Vec<String> = items.iter().map(toml_of).collect();
            format!("[{}]", items.join(", "))
        }
        Json::Object(table) => {
            let pairs: Vec<String> = table
                .iter()
                .map(|(key, value)| format!("{key} = {}", toml_of(value)))
                .collect();
            format!("{{ {} }}", pairs.join(", "))
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::Settings;
    use crate::whole::WHOLE;
    use banda_look::Places;

    fn settings() -> Settings {
        WHOLE
    }

    #[test]
    fn a_key_says_its_value_and_whether_the_file_or_banda_says_it() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("look.toml"),
            "# Mine.\n[sound]\nvolume = 0.3\n",
        )
        .unwrap();
        let places = Places::at(dir.path());
        let got = settings()
            .get(&places, "look.toml", Some("sound.volume"))
            .unwrap();
        assert_eq!(got, "sound.volume = 0.3  # your file, line 3");
        let room = settings()
            .get(&places, "look.toml", Some("sound.room"))
            .unwrap();
        assert_eq!(room, "sound.room = true  # Banda's own");
    }

    #[test]
    fn a_key_the_schema_has_with_no_value_now_says_so_and_is_no_refusal() {
        let dir = tempfile::tempdir().unwrap();
        // One key the file says wrongly: it has no value either.
        std::fs::write(dir.path().join("agents.toml"), "[start]\naccount = 3\n").unwrap();
        let places = Places::at(dir.path());
        let get = |file: &str, key: &str| settings().get(&places, file, Some(key));
        // A table that takes the Person's own keys, as a Harness's ID,
        // has any key, and under it what its values have.
        let none = [
            ("agents.toml", "start"),
            ("agents.toml", "start.fallback"),
            ("agents.toml", "start.claude"),
            ("agents.toml", "start.claude.mode"),
            ("agents.toml", "models.claude"),
            ("look.toml", "theme"),
            ("look.toml", "theme.light"),
        ];
        for (file, key) in none {
            let said = get(file, key).unwrap();
            assert!(
                said.starts_with(&format!("# {key} has no value now: ")),
                "{said}"
            );
        }
        let wrong = get("agents.toml", "start.account").unwrap();
        assert!(
            wrong.starts_with("# start.account has no value now: "),
            "{wrong}"
        );
        assert!(wrong.contains("\n# wrong: "), "{wrong}");
        let no_keys = [
            ("agents.toml", "nope"),
            ("agents.toml", "instructions.more"),
            ("agents.toml", "models.claude.more"),
            ("agents.toml", "start.claude.mode.more"),
            ("agents.toml", "start."),
            ("look.toml", "theme.dusk"),
        ];
        for (file, key) in no_keys {
            let refused = get(file, key).unwrap_err();
            assert!(refused.contains(&format!("has no key {key}")), "{refused}");
        }
    }

    #[test]
    fn a_table_gives_each_of_its_keys() {
        let dir = tempfile::tempdir().unwrap();
        let places = Places::at(dir.path());
        let got = settings()
            .get(&places, "terminal.toml", Some("cursor"))
            .unwrap();
        assert!(got.contains("cursor.style = "), "{got}");
        assert!(got.contains("cursor.blink = "), "{got}");
        assert!(!got.contains("ligatures"), "{got}");
    }

    #[test]
    fn a_file_banda_only_checks_is_given_as_written() {
        let dir = tempfile::tempdir().unwrap();
        let text = "[[harness]]\nid = \"claude\"\nenabled = false\n";
        std::fs::write(dir.path().join("harnesses.toml"), text).unwrap();
        let got = settings()
            .get(&Places::at(dir.path()), "harnesses.toml", None)
            .unwrap();
        assert!(got.starts_with(text.trim_end()), "{got}");
    }

    #[test]
    fn a_key_of_a_file_banda_only_checks_says_its_value_and_whence() {
        let dir = tempfile::tempdir().unwrap();
        let text = "[[harness]]\nid = \"claude\"\n\n[limits]\nwarn = 90\n";
        std::fs::write(dir.path().join("harnesses.toml"), text).unwrap();
        let places = Places::at(dir.path());
        let warn = settings()
            .get(&places, "harnesses.toml", Some("limits.warn"))
            .unwrap();
        assert_eq!(warn, "limits.warn = 90  # your file, line 5");
        let every = settings()
            .get(&places, "harnesses.toml", Some("limits.every"))
            .unwrap();
        assert_eq!(every, "limits.every = \"15m\"  # Banda's own");
        // A Harness's entry is no key: the file as written.
        let entry = settings()
            .get(&places, "harnesses.toml", Some("harness.claude"))
            .unwrap();
        assert!(entry.starts_with("[[harness]]"), "{entry}");
        // A key that is not there is refused, not answered with the file.
        assert!(
            settings()
                .get(&places, "harnesses.toml", Some("limits.wran"))
                .is_err()
        );
        // With no table of its, each key is Banda's own.
        std::fs::write(dir.path().join("harnesses.toml"), "").unwrap();
        let read = settings()
            .get(&places, "harnesses.toml", Some("usage.read"))
            .unwrap();
        assert_eq!(read, "usage.read = true  # Banda's own");
    }

    #[test]
    fn the_look_s_own_file_whole_is_its_keys_not_its_text() {
        let dir = tempfile::tempdir().unwrap();
        let got = settings()
            .get(&Places::at(dir.path()), "look.toml", None)
            .unwrap();
        assert!(got.contains("sound.volume = "), "{got}");
    }

    #[test]
    fn a_file_or_a_key_banda_has_not_is_refused_with_where_to_look() {
        let dir = tempfile::tempdir().unwrap();
        let places = Places::at(dir.path());
        assert!(settings().get(&places, "nothing.toml", None).is_err());
        let wrong = settings()
            .get(&places, "look.toml", Some("sound.loud"))
            .unwrap_err();
        assert!(wrong.contains("banda settings schema look.toml"), "{wrong}");
    }
}
