//! The one writer of the settings files (ADR 0016, decision 5). The
//! window, an Agent and the Person's editor all change the same files; this
//! changes one key and leaves every other line, comment and blank as it was,
//! and writes nothing the file's own check would refuse.

use crate::Settings;
use banda_look::Problem;
use banda_look::SettingsFile;
use banda_look::keyed::Moved;
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Key, TableLike, Value};

impl Settings {
    /// Sets `key`, dotted as `tile.border`, in the file called `name` in
    /// `config`, to `value`: a TOML value, or else the text as a string. A
    /// file not there yet starts from its template. Refuses, with what is
    /// wrong, a value the file would not take.
    ///
    /// In a list of tables, as `[[harness]]`, the name after the list's is an
    /// entry's `id`: `harness.codex.command`. An entry not there is added. An
    /// inline table sets each of its keys, so `harness.gemini = { name = …,
    /// command = … }` adds a whole entry at once.
    ///
    /// A key that moved to another file is written there, under either name,
    /// and the line its old file still has goes (ADR 0069 grace).
    pub fn set(
        self,
        config: &Path,
        name: &str,
        key: &str,
        value: &str,
    ) -> Result<(), Vec<Problem>> {
        let (name, key) = now_at(self, name, key);
        set_in(self, config, name, &key, value)?;
        forget_old(self, config, name, &key);
        Ok(())
    }
}

/// Where `key` of the file called `name` is now: the file it moved to and
/// its key there, or itself.
fn now_at<'a>(settings: Settings, name: &'a str, key: &str) -> (&'a str, String) {
    let dotted = dotted(key);
    (settings.files())
        .find_map(|file| {
            let was = |moved: &&Moved| moved.file == name && Some(moved.was) == dotted.as_deref();
            Some((file.name, file.moved().iter().find(was)?.now.to_owned()))
        })
        .unwrap_or((name, key.to_owned()))
}

/// Takes out what the files `key` of the file called `name` moved from
/// still say of it: this file says it now, or says nothing, so the old
/// line would only mislead. One that cannot be taken out stays, unread.
fn forget_old(settings: Settings, config: &Path, name: &str, key: &str) {
    let dotted = dotted(key);
    let moved = settings.file(name).map_or(&[][..], |file| file.moved());
    for old in moved
        .iter()
        .filter(|moved| Some(moved.now) == dotted.as_deref())
    {
        let _ = reset_in(settings, config, old.file, old.was);
    }
}

/// `key` as its parts joined by dots, however it is quoted or spaced; none
/// when it does not read as a key.
fn dotted(key: &str) -> Option<String> {
    let parts = Key::parse(key).ok()?;
    Some(parts.iter().map(Key::get).collect::<Vec<_>>().join("."))
}

fn set_in(
    settings: Settings,
    config: &Path,
    name: &str,
    key: &str,
    value: &str,
) -> Result<(), Vec<Problem>> {
    let mut open = Open::new(settings, config, name, key)?;
    let value = value
        .parse::<Value>()
        .unwrap_or_else(|_| Value::from(value));
    // The table the value goes in, and each key of it it sets. A line of
    // keys.toml keeps its call on one line: `{ action, args }`.
    let mut keys = open.tables.clone();
    let line = name == "keys.toml" && keys.first().is_some_and(|table| table.get() == "binds");
    let pairs: Vec<(String, Value)> = match value {
        Value::InlineTable(pairs) if !line => {
            keys.push(Key::new(open.leaf.clone()));
            pairs
                .into_iter()
                .map(|(leaf, mut value)| {
                    // Spaced as a key of its own, not as inside braces.
                    value.decor_mut().clear();
                    (leaf.to_string(), value)
                })
                .collect()
        }
        value => vec![(open.leaf.clone(), value)],
    };
    if name == "harnesses.toml"
        && keys.len() >= 2
        && keys[0].get() == "harness"
        && let Ok(harnesses) = banda_harnesses::Harnesses::load(&open.path)
        && let Some(harness) = harnesses.discovered(keys[1].get())
    {
        materialize(&mut open.document, &keys[..2], &open.path, &harness)?;
    }
    // A file of nothing but comments, as a template, keeps them first,
    // above what is set: its `#:schema` line stays its first.
    let only_comments = open.document.is_empty();
    // The keys alone too, for when the file was wrong before them.
    let mut alone = DocumentMut::new();
    for document in [&mut open.document, &mut alone] {
        let table = walk(document, &keys, &open.path)?;
        for (leaf, value) in &pairs {
            put(table, leaf, value.clone());
        }
    }
    if keys.is_empty() {
        under_comments(&mut open.document, &open.leaf);
    }
    if name == "keys.toml" {
        let wrong = wrong_at(
            settings,
            &open.path,
            &open.document.to_string(),
            &keys,
            &open.leaf,
        );
        if !wrong.is_empty() {
            return Err(wrong);
        }
    }
    let alone = alone.to_string();
    if only_comments {
        let mut comments = open.was.clone();
        if !comments.is_empty() && !comments.ends_with('\n') {
            comments.push('\n');
        }
        open.document = (comments + &alone)
            .parse()
            .map_err(|error| whole(&open.path, error))?;
    }
    open.save(Some(&alone))
}

/// Preserve a discovered entry's fixed start when the Person first edits
/// it: subsequent starts no longer depend on the external registry.
fn materialize(
    document: &mut DocumentMut,
    keys: &[Key],
    path: &Path,
    harness: &banda_harnesses::Harness,
) -> Result<(), Vec<Problem>> {
    let table = walk(document, keys, path)?;
    put(table, "name", Value::from(harness.name.as_str()));
    match &harness.of {
        Some(of) => {
            put(table, "of", Value::from(of.as_str()));
            let mut env = toml_edit::InlineTable::new();
            for variable in ["CLAUDE_CONFIG_DIR", "CODEX_HOME"] {
                if let Some(folder) = harness.env.get(variable) {
                    env.insert(variable, Value::from(folder.as_str()));
                }
            }
            put(table, "env", Value::InlineTable(env));
        }
        None => {
            put(table, "command", Value::from(harness.command.as_str()));
            let args: toml_edit::Array = harness
                .args
                .iter()
                .map(|s| Value::from(s.as_str()))
                .collect();
            put(table, "args", Value::Array(args));
        }
    }
    Ok(())
}

impl Settings {
    /// Names `key` in the file called `name` `to` instead, where it is, its
    /// value and comments kept: as a line of `keys.toml` takes another key.
    /// Refuses when the file has `to` already, or would then be wrong.
    pub fn rename(
        self,
        config: &Path,
        name: &str,
        key: &str,
        to: &str,
    ) -> Result<(), Vec<Problem>> {
        let mut open = Open::new(self, config, name, key)?;
        let there = written_as(&open.document, name, &open.tables, to);
        let leaf = &open.leaf;
        let table = walk(&mut open.document, &open.tables, &open.path)?;
        if !table.contains_key(leaf) {
            return Err(whole(&open.path, format!("{key} is not in {name}")));
        }
        // Another line names it already; the same line written otherwise is
        // only written as `to` now.
        if there != *leaf && table.contains_key(&there) {
            return Err(whole(&open.path, format!("{to} is in {name} already")));
        }
        // Each key from this one on goes to the end, in order, so this one is
        // back where it was under its new name; each keeps its comments.
        let names: Vec<String> = table
            .iter()
            .map(|(name, _)| name.to_owned())
            .skip_while(|name| name != leaf)
            .collect();
        for name in names {
            let Some(key) = table.key(&name).cloned() else {
                continue;
            };
            let key = if name == *leaf {
                Key::new(to).with_leaf_decor(key.leaf_decor().clone())
            } else {
                key
            };
            if let Some(item) = table.remove(&name) {
                table.entry_format(&key).or_insert(item);
            }
        }
        open.save(None)
    }
}

impl Settings {
    /// Takes `key` out of the file called `name`, so the layer under it
    /// shows; an entry of a list of tables, `harness.gemini`, goes whole. A
    /// key or file not there is already reset. A key that moved to another
    /// file goes there and where it was, under either name.
    pub fn reset(self, config: &Path, name: &str, key: &str) -> Result<(), Vec<Problem>> {
        let (name, key) = now_at(self, name, key);
        reset_in(self, config, name, &key)?;
        forget_old(self, config, name, &key);
        Ok(())
    }
}

fn reset_in(settings: Settings, config: &Path, name: &str, key: &str) -> Result<(), Vec<Problem>> {
    let mut open = Open::new(settings, config, name, key)?;
    let leaf = open.leaf.clone();
    if name == "harnesses.toml"
        && open.tables.len() == 1
        && open.tables[0].get() == "harness"
        && let Ok(harnesses) = banda_harnesses::Harnesses::load(&open.path)
        && harnesses.from_omarchy(&leaf)
    {
        if let Some(Item::ArrayOfTables(entries)) = open.document.get_mut("harness") {
            let at = entries.iter().position(|entry| id_of(entry) == Some(&leaf));
            if let Some(at) = at {
                entries.remove(at);
            }
        }
        let table = walk(&mut open.document, &[Key::new("omarchy")], &open.path)?;
        let mut excluded = table
            .get("excluded")
            .and_then(Item::as_array)
            .cloned()
            .unwrap_or_default();
        if !excluded.iter().any(|v| v.as_str() == Some(&leaf)) {
            excluded.push(leaf.as_str());
        }
        put(table, "excluded", Value::Array(excluded));
        return open.save(None);
    }
    if let Some((list, tables)) = open.tables.split_last()
        && let Ok(table) = walk(&mut open.document, tables, &open.path)
        && let Some(Item::ArrayOfTables(list)) = table.get_mut(list.get())
    {
        let Some(at) = list.iter().position(|entry| id_of(entry) == Some(&leaf)) else {
            return Ok(());
        };
        // Its comments go to the entry after it, or the file's end, as a
        // key's do: the file's own header among them, when it was first.
        let comments = (list.get(at).and_then(|entry| entry.decor().prefix()))
            .and_then(|prefix| prefix.as_str())
            .filter(|prefix| prefix.contains('#'))
            .map(str::to_owned);
        list.remove(at);
        if let Some(comments) = comments {
            match list.get_mut(at) {
                Some(next) => prepend(next.decor_mut(), &comments),
                None => {
                    let trailing = open.document.trailing().as_str().unwrap_or_default();
                    open.document.set_trailing(format!("{comments}{trailing}"));
                }
            }
        }
        return open.save(None);
    }
    let table = open.table()?;
    if !table.contains_key(&leaf) {
        return Ok(());
    }
    if let Some(comments) = remove(table, &leaf) {
        let trailing = open.document.trailing().as_str().unwrap_or_default();
        open.document.set_trailing(format!("{comments}{trailing}"));
    }
    open.save(None)
}

/// A file read to change one key of.
struct Open {
    settings: Settings,
    path: PathBuf,
    was: String,
    document: DocumentMut,
    /// The tables the key is in, and its own name.
    tables: Vec<Key>,
    leaf: String,
    /// Held from the read to the write: Banda and Banda Dev write one
    /// `harnesses.toml` (ADR 0158, decision 4), and neither loses the
    /// other's change.
    _writing: Option<std::fs::File>,
}

/// Takes the lock of the file at `path`, wherever a link leads, beside it
/// as `.<name>.lock`, and holds it till it drops; none where no lock file
/// can be made, as the write then fails as before.
pub(crate) fn writing(path: &Path) -> Option<std::fs::File> {
    let target = dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = target.parent()?;
    std::fs::create_dir_all(folder).ok()?;
    let name = target.file_name()?.to_string_lossy();
    let lock = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(format!(".{name}.lock")))
        .ok()?;
    lock.lock().ok()?;
    Some(lock)
}

impl Open {
    fn new(settings: Settings, config: &Path, name: &str, key: &str) -> Result<Open, Vec<Problem>> {
        let path = config.join(name);
        let file = (settings.file(name))
            .ok_or_else(|| whole(&path, format!("Banda reads no file called {name}")))?;
        let mut tables = Key::parse(key)
            .map_err(|error| whole(&path, format!("{key:?} is not a key: {error}")))?;
        let leaf = tables.pop().ok_or_else(|| whole(&path, "no key to set"))?;
        let _writing = writing(&path);
        let was = read(&path, file).map_err(|error| whole(&path, error))?;
        let document = was
            .parse::<DocumentMut>()
            .map_err(|error| whole(&path, error))?;
        let leaf = written_as(&document, name, &tables, leaf.get());
        Ok(Open {
            settings,
            path,
            was,
            document,
            tables,
            leaf,
            _writing,
        })
    }

    /// The table the key is in, made when it is not there.
    fn table(&mut self) -> Result<&mut dyn TableLike, Vec<Problem>> {
        walk(&mut self.document, &self.tables, &self.path)
    }

    /// Writes the file when it changed, or is not there yet: a key set is
    /// the Person's word, though it says what the template does. Refuses
    /// when it would now be wrong:
    /// when it was right before, as a whole; when it was wrong already,
    /// the key `alone`.
    fn save(self, alone: Option<&str>) -> Result<(), Vec<Problem>> {
        let text = self.document.to_string();
        if text == self.was && self.path.exists() {
            return Ok(());
        }
        let problems = self.settings.check_text(&self.path, &text);
        if !problems.is_empty() {
            if (self.settings.check_text(&self.path, &self.was)).is_empty() {
                return Err(problems);
            }
            if let Some(alone) = alone {
                let wrong: Vec<_> = (self.settings.check_text(&self.path, alone))
                    .into_iter()
                    .map(|problem| whole(&self.path, problem.message).remove(0))
                    .collect();
                if !wrong.is_empty() {
                    return Err(wrong);
                }
            }
        }
        write(&self.path, &text).map_err(|error| whole(&self.path, error))
    }
}

/// The name `leaf` has in the file. A key of `keys.toml` goes by the key
/// it names, so `Alt+K` changes the line written `alt+k`, as one file has
/// one line for a key.
fn written_as(document: &DocumentMut, name: &str, tables: &[Key], leaf: &str) -> String {
    // The table the key is in, as `[binds.composer]`.
    let binds = (name == "keys.toml")
        .then(|| {
            tables.iter().try_fold(document.as_item(), |table, name| {
                table.as_table_like()?.get(name.get())
            })
        })
        .flatten();
    let names = banda_look::keys::canonical(leaf);
    binds
        .and_then(Item::as_table_like)
        .and_then(|binds| {
            binds
                .iter()
                .map(|(written, _)| written)
                .find(|written| names.is_some() && banda_look::keys::canonical(written) == names)
        })
        .unwrap_or(leaf)
        .to_owned()
}

/// The table `tables` name in `document`, made when it is not there; in a
/// list of tables, the entry the next name is the `id` of.
fn walk<'d>(
    document: &'d mut DocumentMut,
    tables: &[Key],
    path: &Path,
) -> Result<&'d mut dyn TableLike, Vec<Problem>> {
    let not_table = |at: usize| {
        let walked: Vec<_> = tables[..=at].iter().map(Key::get).collect();
        whole(path, format!("{} is not a table", walked.join(".")))
    };
    // The comments after the root's last key are the root's, as a
    // template's keys left commented: a new table goes under them, or one
    // uncommented later would be read as the table's.
    let after = document.trailing().as_str().unwrap_or_default().to_owned();
    let mut after = (!after.trim().is_empty()).then_some(after);
    if after.is_some() && tables.last().is_some() {
        let mut there: Option<&Item> = Some(document.as_item());
        for name in tables {
            there = there.and_then(|item| item.get(name.get()));
        }
        match there {
            Some(_) => after = None,
            None => document.set_trailing(""),
        }
    } else {
        after = None;
    }
    let mut table: &mut dyn TableLike = document.as_table_mut();
    let mut names = tables.iter().enumerate();
    while let Some((at, name)) = names.next() {
        let last = at + 1 == tables.len();
        let item = table.entry(name.get()).or_insert_with(|| {
            let mut new = toml_edit::Table::new();
            // A table only for the ones in it has no header of its own.
            new.set_implicit(true);
            if let Some(after) = after.take_if(|_| last) {
                let gap = if after.ends_with('\n') { "\n" } else { "\n\n" };
                new.decor_mut().set_prefix(format!("{after}{gap}"));
            }
            Item::Table(new)
        });
        table = match item {
            Item::ArrayOfTables(list) => {
                let (at, id) = names.next().ok_or_else(|| not_table(at))?;
                entry(list, id.get()).ok_or_else(|| not_table(at))?
            }
            item => item.as_table_like_mut().ok_or_else(|| not_table(at))?,
        };
    }
    Ok(table)
}

/// The entry of `list` whose `id` is `id`, added when there is none.
fn entry<'l>(list: &'l mut toml_edit::ArrayOfTables, id: &str) -> Option<&'l mut dyn TableLike> {
    let found = list.iter().position(|entry| id_of(entry) == Some(id));
    let at = match found {
        Some(at) => at,
        None => {
            let mut new = toml_edit::Table::new();
            new.insert("id", toml_edit::value(id));
            list.push(new);
            list.len() - 1
        }
    };
    list.get_mut(at).map(|entry| entry as &mut dyn TableLike)
}

fn id_of(entry: &toml_edit::Table) -> Option<&str> {
    entry.get("id")?.as_str()
}

/// Sets `leaf` in `table`, keeping the comment beside its old value.
fn put(table: &mut dyn TableLike, leaf: &str, mut value: Value) {
    match table.get_mut(leaf) {
        Some(Item::Value(old)) => {
            *value.decor_mut() = old.decor().clone();
            *old = value;
        }
        Some(item) => *item = Item::Value(value),
        None => {
            table.insert(leaf, Item::Value(value));
        }
    }
}

/// What is wrong at the line of `leaf` in `tables` of keys.toml's `text`,
/// against every manifest's actions (ADR 0071, decision 4): a line written
/// is refused for its own fault, not for another line's, as a `none` the
/// new mod left freeing nothing until the lines move.
fn wrong_at(
    settings: Settings,
    path: &Path,
    text: &str,
    tables: &[Key],
    leaf: &str,
) -> Vec<Problem> {
    let tables: Vec<&str> = tables.iter().map(Key::get).collect();
    let at = banda_look::keyed::spans_in(text, &tables)
        .into_iter()
        .find(|(name, _)| name == leaf)
        .map(|(_, span)| text[..span.start].matches('\n').count() as u32 + 1);
    let Some(line) = at else {
        return Vec::new();
    };
    (settings.keys_in_force(path, text))
        .into_iter()
        .filter(|problem| problem.line == Some(line))
        .collect()
}

/// A key that is the first at the file's root goes under the file's own
/// comments, which were the first table's, as keys.toml's `mod` under
/// them: the `#:schema` line stays the file's first.
fn under_comments(document: &mut DocumentMut, leaf: &str) {
    let root = document.as_table_mut();
    if root.iter().filter(|(_, item)| item.is_value()).count() != 1 {
        return;
    }
    let first = root
        .iter_mut()
        .filter_map(|(_, item)| {
            let table = item.as_table_mut()?;
            Some((table.position()?, table))
        })
        .min_by_key(|(at, _)| *at)
        .map(|(_, table)| table);
    let Some(table) = first else {
        return;
    };
    let comments = table
        .decor()
        .prefix()
        .and_then(|prefix| prefix.as_str())
        .map(str::to_owned);
    let Some(comments) = comments.filter(|comments| !comments.trim().is_empty()) else {
        return;
    };
    table.decor_mut().set_prefix("\n");
    if let Some(mut key) = root.key_mut(leaf) {
        key.leaf_decor_mut().set_prefix(comments);
    }
}

/// Takes `leaf` out of `table`. The comments above it may be about more
/// than it, the file's own among them: they stay, above what comes next.
/// Returns them when nothing does, for the file's end.
fn remove(table: &mut dyn TableLike, leaf: &str) -> Option<String> {
    let next = {
        let mut names = table.iter().map(|(name, _)| name);
        names.find(|name| *name == leaf);
        names.next().map(str::to_owned)
    };
    // A key's comments are its own; a table's, as `[start.fake]`'s, its
    // header's.
    let comments = match table.get(leaf) {
        Some(Item::Table(own)) => own.decor().prefix(),
        _ => table.key(leaf).and_then(|key| key.leaf_decor().prefix()),
    };
    let comments = (comments.and_then(|prefix| prefix.as_str()))
        .filter(|prefix| prefix.contains('#'))
        .map(str::to_owned);
    table.remove(leaf);
    let comments = comments?;
    let Some(next) = next else {
        return Some(comments);
    };
    match table.get_mut(&next) {
        Some(Item::Table(next)) => prepend(next.decor_mut(), &comments),
        Some(Item::ArrayOfTables(_)) => return Some(comments),
        _ => match table.key_mut(&next) {
            Some(mut key) => prepend(key.leaf_decor_mut(), &comments),
            None => return Some(comments),
        },
    }
    None
}

fn prepend(decor: &mut toml_edit::Decor, comments: &str) {
    let had = decor.prefix().and_then(|p| p.as_str()).unwrap_or_default();
    decor.set_prefix(format!("{comments}{had}"));
}

fn whole(path: &Path, message: impl ToString) -> Vec<Problem> {
    vec![Problem::whole(path, message.to_string())]
}

/// The file's text; its template when it is not there yet.
fn read(path: &Path, file: &SettingsFile) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(file.template()),
        read => read,
    }
}

/// Writes whole or not at all, so a reader never meets half a file: into
/// a file beside it, then over it. A link is followed, so the Person's
/// dotfiles keep it.
pub(crate) fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let target = dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = target.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    std::fs::create_dir_all(&folder)?;
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let beside = folder.join(format!(".{name}.{}.new", std::process::id()));
    std::fs::write(&beside, text)?;
    banda_kernel::host::rename(&beside, &target).inspect_err(|_| {
        let _ = std::fs::remove_file(&beside);
    })
}

#[cfg(test)]
mod tests {
    use crate::whole::WHOLE;
    #[test]
    fn discovered_account_becomes_an_editable_stable_entry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("harnesses.toml");
        let mut account = banda_harnesses::Harnesses::known().find("claude").unwrap();
        account.id = "omarchy-claude-c2".into();
        account.of = Some("claude".into());
        account.name = "C2".into();
        account
            .env
            .insert("CLAUDE_CONFIG_DIR".into(), "/existing/c2".into());
        let mut doc: DocumentMut = WHOLE
            .file("harnesses.toml")
            .unwrap()
            .template()
            .parse()
            .unwrap();
        let keys = Key::parse("harness.omarchy-claude-c2").unwrap();
        materialize(&mut doc, &keys, &path, &account).unwrap();
        std::fs::write(&path, doc.to_string()).unwrap();
        WHOLE
            .set(
                dir.path(),
                "harnesses.toml",
                "harness.omarchy-claude-c2.name",
                "Work",
            )
            .unwrap();
        WHOLE
            .set(
                dir.path(),
                "harnesses.toml",
                "harness.omarchy-claude-c2.enabled",
                "false",
            )
            .unwrap();
        let list = banda_harnesses::Harnesses::load(&path).unwrap();
        let account = list.find("omarchy-claude-c2").unwrap();
        assert_eq!(account.name, "Work");
        assert!(!account.enabled);
        assert_eq!(account.env["CLAUDE_CONFIG_DIR"], "/existing/c2");
        assert_eq!(account.harness(), "claude");
        assert!(!doc.to_string().contains("command ="));
    }

    use super::*;

    fn config(look: &str) -> tempfile::TempDir {
        let config = tempfile::tempdir().unwrap();
        std::fs::write(config.path().join("look.toml"), look).unwrap();
        config
    }

    fn look(config: &tempfile::TempDir) -> String {
        std::fs::read_to_string(config.path().join("look.toml")).unwrap()
    }

    fn text_of(config: &tempfile::TempDir, name: &str) -> String {
        std::fs::read_to_string(config.path().join(name)).unwrap()
    }

    /// The Flow moved from agents.toml to tiling.toml (ADR 0127, decision
    /// 4): written under either name it lands in the Tiling's file, and
    /// the line agents.toml still had goes (ADR 0069 grace).
    #[test]
    fn a_key_that_moved_is_written_where_it_is_now_and_its_old_line_goes() {
        let config = tempfile::tempdir().unwrap();
        let agents = "# Mine.\nenter = \"queue\"\n# how I work\nflow = \"free\"\n";
        std::fs::write(config.path().join("agents.toml"), agents).unwrap();
        WHOLE
            .set(config.path(), "agents.toml", "flow", "solo")
            .unwrap();
        let tiling = text_of(&config, "tiling.toml");
        assert!(tiling.ends_with("\nflow = \"solo\"\n"), "{tiling}");
        assert!(tiling.starts_with("#:schema ./schemas/tiling.schema.json\n"));
        let agents = text_of(&config, "agents.toml");
        assert!(!agents.contains("flow ="), "{agents}");
        assert!(agents.contains("enter = \"queue\""), "{agents}");
        assert!(
            agents.contains("# how I work"),
            "its comment stays: {agents}"
        );
        assert!(
            WHOLE
                .check_text(&config.path().join("agents.toml"), &agents)
                .is_empty()
        );
        // Under its name now, the same.
        WHOLE
            .set(config.path(), "tiling.toml", "flow", "row")
            .unwrap();
        assert!(text_of(&config, "tiling.toml").contains("flow = \"row\""));
        // A value it does not take is refused, and nothing is written.
        let refused = WHOLE.set(config.path(), "agents.toml", "flow", "sideways");
        assert!(refused.is_err());
        assert!(text_of(&config, "tiling.toml").contains("flow = \"row\""));
    }

    /// The widths moved from look.toml's `[columns]` to tiling.toml's (ADR
    /// 0127, decision 4): written under the old name a width lands in the
    /// Tiling's file, the old line goes, and what is the screen's stays.
    #[test]
    fn a_width_is_written_in_the_tiling_s_file_under_look_toml_s_name_too() {
        let config = tempfile::tempdir().unwrap();
        let look = "[columns]\ndefault = \"1/3\" # narrow\nmin = 20\n";
        std::fs::write(config.path().join("look.toml"), look).unwrap();
        WHOLE
            .set(config.path(), "look.toml", "columns.default", "2/3")
            .unwrap();
        let tiling = text_of(&config, "tiling.toml");
        assert!(
            tiling.ends_with("\n[columns]\ndefault = \"2/3\"\n"),
            "{tiling}"
        );
        assert_eq!(text_of(&config, "look.toml"), "[columns]\nmin = 20\n");
        WHOLE
            .set(
                config.path(),
                "tiling.toml",
                "columns.presets",
                "[\"1/4\", \"3/4\"]",
            )
            .unwrap();
        assert!(text_of(&config, "tiling.toml").contains("presets = [\"1/4\", \"3/4\"]"));
        // What is the screen's is still written in look.toml.
        WHOLE
            .set(config.path(), "look.toml", "columns.min", "24")
            .unwrap();
        assert_eq!(text_of(&config, "look.toml"), "[columns]\nmin = 24\n");
        // A width that is no share is refused, and nothing is written.
        let refused = WHOLE.set(config.path(), "tiling.toml", "columns.alone", "wide");
        assert!(refused.is_err());
        assert!(!text_of(&config, "tiling.toml").contains("\nalone ="));
    }

    #[test]
    fn a_key_that_moved_resets_in_both_files() {
        let config = tempfile::tempdir().unwrap();
        // Only the old file says it, under either of its names there:
        // reset takes that line out.
        for old in ["workspaces = \"off\"\n", "flow = \"free\"\n"] {
            std::fs::write(config.path().join("agents.toml"), old).unwrap();
            WHOLE.reset(config.path(), "tiling.toml", "flow").unwrap();
            assert_eq!(text_of(&config, "agents.toml"), "", "{old}");
        }
        assert!(
            !config.path().join("tiling.toml").exists(),
            "nothing to reset there"
        );
        // Both say it: both lines go, by the old name too.
        std::fs::write(config.path().join("agents.toml"), "flow = \"free\"\n").unwrap();
        std::fs::write(config.path().join("tiling.toml"), "flow = \"solo\"\n").unwrap();
        WHOLE.reset(config.path(), "agents.toml", "flow").unwrap();
        assert_eq!(text_of(&config, "agents.toml"), "");
        assert_eq!(text_of(&config, "tiling.toml"), "");
    }

    #[test]
    fn a_rule_is_written_by_its_kind_and_one_of_no_kind_is_refused() {
        let config = tempfile::tempdir().unwrap();
        WHOLE
            .set(
                config.path(),
                "tiling.toml",
                "rule.terminal.terminal.width",
                "1/3",
            )
            .unwrap();
        WHOLE
            .set(
                config.path(),
                "tiling.toml",
                "rule.terminal.terminal.opens",
                "below",
            )
            .unwrap();
        let text = text_of(&config, "tiling.toml");
        assert!(
            text.contains("\n[rule.terminal.terminal]\nwidth = \"1/3\"\nopens = \"below\"\n"),
            "{text}"
        );
        assert!(
            text.contains("# flow = \"row\""),
            "the template's comments stay"
        );
        for (key, value) in [
            ("rule.terminal.shell.width", "1/3"),
            ("rule.terminal.terminal.width", "wide"),
            ("rule.terminal.terminal.opens", "sideways"),
        ] {
            let refused = WHOLE.set(config.path(), "tiling.toml", key, value);
            assert!(refused.is_err(), "{key} = {value}");
            assert_eq!(text_of(&config, "tiling.toml"), text, "{key} = {value}");
        }
        WHOLE
            .reset(config.path(), "tiling.toml", "rule.terminal.terminal")
            .unwrap();
        let text = text_of(&config, "tiling.toml");
        assert!(
            !text.lines().any(|line| line.starts_with("[rule")),
            "{text}"
        );
    }

    #[test]
    fn a_key_changes_and_every_other_line_stays() {
        let config = config("# Mine.\nradius = 4 # small\n\n[tile]\n# thick\nborder = 3\n");
        WHOLE
            .set(config.path(), "look.toml", "radius", "6")
            .unwrap();
        WHOLE
            .set(config.path(), "look.toml", "tile.border", "2.5")
            .unwrap();
        assert_eq!(
            look(&config),
            "# Mine.\nradius = 6 # small\n\n[tile]\n# thick\nborder = 2.5\n"
        );
    }

    #[test]
    fn a_new_key_makes_its_table() {
        let config = config("radius = 4\n");
        WHOLE
            .set(config.path(), "look.toml", "motion.strip.off", "true")
            .unwrap();
        WHOLE
            .set(config.path(), "look.toml", "mode", "dark")
            .unwrap();
        let text = look(&config);
        assert!(text.contains("mode = \"dark\""), "{text}");
        assert!(text.contains("[motion.strip]\noff = true"), "{text}");
        assert!(!text.contains("[motion]\n"), "{text}");
    }

    /// A template's commented keys of the root stay the root's as a new
    /// table is written: uncommented later, none is read as the table's.
    #[test]
    fn a_new_table_goes_under_the_comments_after_the_roots_keys() {
        let config = tempfile::tempdir().unwrap();
        let set = |key: &str, value: &str| {
            WHOLE
                .set(config.path(), "browser.toml", key, value)
                .unwrap();
        };
        set("tabs", "top");
        set("agents.sites.\"github.com\"", "allow");
        set("agents.sites.\"example.org\"", "deny");
        let text = text_of(&config, "browser.toml");
        let table = text.find("\n[agents.sites]\n").expect(&text);
        assert!(text.find("# search = ").expect(&text) < table, "{text}");
        assert!(text.find("tabs = \"top\"").expect(&text) < table, "{text}");
        let rules = "[agents.sites]\n\"github.com\" = \"allow\"\n\"example.org\" = \"deny\"\n";
        assert!(text.ends_with(rules), "{text}");
    }

    #[test]
    fn a_file_not_there_starts_from_its_template() {
        let config = tempfile::tempdir().unwrap();
        WHOLE
            .set(config.path(), "sidebar.toml", "sort.by", "title")
            .unwrap();
        let text = std::fs::read_to_string(config.path().join("sidebar.toml")).unwrap();
        assert!(
            text.starts_with("#:schema ./schemas/sidebar.schema.json\n"),
            "{text}"
        );
        assert!(text.contains("\n[sort]\nby = \"title\"\n"), "{text}");
        assert!(
            text.contains("# by = \"attention\""),
            "the template's comments stay"
        );
    }

    #[test]
    fn a_key_set_to_its_templates_value_writes_a_file_not_there() {
        let config = tempfile::tempdir().unwrap();
        let file = config.path().join("sharing.toml");
        WHOLE
            .set(config.path(), "sharing.toml", "problems", "false")
            .unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("\nproblems = false\n"), "{text}");
        // Once there, the same value writes nothing.
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        WHOLE
            .set(config.path(), "sharing.toml", "problems", "false")
            .unwrap();
        assert_eq!(
            std::fs::metadata(&file).unwrap().modified().unwrap(),
            before
        );
    }

    #[test]
    fn a_wrong_value_is_refused_and_nothing_written() {
        let config = config("radius = 4\n");
        let refused = WHOLE
            .set(config.path(), "look.toml", "radius", "big")
            .unwrap_err();
        assert!(refused[0].message.contains("expected f64"), "{refused:?}");
        let refused = WHOLE
            .set(config.path(), "look.toml", "nope", "1")
            .unwrap_err();
        assert!(refused[0].message.contains("nope"), "{refused:?}");
        let refused = WHOLE
            .set(config.path(), "look.toml", "radius.x", "1")
            .unwrap_err();
        assert_eq!(refused[0].message, "radius is not a table");
        assert_eq!(look(&config), "radius = 4\n");
    }

    #[test]
    fn what_was_already_wrong_does_not_stop_a_change() {
        let config = config("radius = \"big\"\n");
        WHOLE
            .set(config.path(), "look.toml", "mode", "dark")
            .unwrap();
        assert!(look(&config).contains("mode = \"dark\""));
        let refused = WHOLE
            .set(config.path(), "look.toml", "tile.border", "thick")
            .unwrap_err();
        assert!(refused[0].message.contains("expected f64"), "{refused:?}");
        assert!(!look(&config).contains("thick"));
    }

    #[test]
    fn a_key_of_keys_toml_changes_the_line_that_names_it() {
        let config = tempfile::tempdir().unwrap();
        let keys = config.path().join("keys.toml");
        std::fs::write(&keys, "[binds]\n\"alt+k\" = \"pane.new\" # mine\n").unwrap();
        WHOLE
            .set(config.path(), "keys.toml", "binds.\"Alt+K\"", "none")
            .unwrap();
        WHOLE
            .set(config.path(), "keys.toml", "binds.\"Alt+M\"", "pane.new")
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&keys).unwrap(),
            "[binds]\n\"alt+k\" = \"none\" # mine\n\"Alt+M\" = \"pane.new\"\n"
        );
    }

    #[test]
    fn a_key_set_at_the_root_goes_under_the_file_s_own_comments() {
        let config = tempfile::tempdir().unwrap();
        let keys = config.path().join("keys.toml");
        std::fs::write(
            &keys,
            "#:schema ./schemas/keys.schema.json\n# The mod.\n# mod = \"Ctrl+Alt\"\n\n[binds]\n\"Alt+M\" = \"column.maximize\"\n",
        )
        .unwrap();
        WHOLE
            .set(config.path(), "keys.toml", "mod", "Ctrl+Alt")
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&keys).unwrap(),
            "#:schema ./schemas/keys.schema.json\n# The mod.\n# mod = \"Ctrl+Alt\"\n\nmod = \"Ctrl+Alt\"\n\n[binds]\n\"Alt+M\" = \"column.maximize\"\n"
        );
    }

    #[test]
    fn a_line_of_keys_toml_keeps_its_call_on_one_line() {
        let config = tempfile::tempdir().unwrap();
        let call = r#"{ action = "browser.open", args = { address = "https://github.com" } }"#;
        WHOLE
            .set(config.path(), "keys.toml", "binds.\"Ctrl+Alt+H\"", call)
            .unwrap();
        assert!(
            std::fs::read_to_string(config.path().join("keys.toml"))
                .unwrap()
                .contains(&format!("\"Ctrl+Alt+H\" = {call}")),
        );
    }

    #[test]
    fn a_scope_s_table_has_its_own_lines() {
        let config = tempfile::tempdir().unwrap();
        let keys = config.path().join("keys.toml");
        std::fs::write(&keys, "[binds]\n\"Alt+F\" = \"pane.new\"\n").unwrap();
        let composer = "binds.composer.\"Ctrl+Return\"";
        WHOLE
            .set(config.path(), "keys.toml", composer, "agents.composer.send")
            .unwrap();
        WHOLE
            .rename(config.path(), "keys.toml", composer, "ctrl+j")
            .unwrap();
        WHOLE
            .set(
                config.path(),
                "keys.toml",
                "binds.composer.\"Return\"",
                "none",
            )
            .unwrap();
        // A line no key of Banda's needs: its key frees nothing.
        let wrong = WHOLE.set(
            config.path(),
            "keys.toml",
            "binds.composer.\"Ctrl+K\"",
            "none",
        );
        assert!(wrong.unwrap_err()[0].message.contains("frees nothing"));
        assert_eq!(
            std::fs::read_to_string(&keys).unwrap(),
            "[binds]\n\"Alt+F\" = \"pane.new\"\n\n[binds.composer]\n\"ctrl+j\" = \"agents.composer.send\"\nReturn = \"none\"\n"
        );
    }

    #[test]
    fn a_line_takes_another_key_where_it_is() {
        let config = tempfile::tempdir().unwrap();
        let keys = config.path().join("keys.toml");
        std::fs::write(
            &keys,
            "[binds]\n# close\n\"alt+j\" = \"pane.close\" # mine\n\"Alt+W\" = \"none\"\n",
        )
        .unwrap();
        WHOLE
            .rename(config.path(), "keys.toml", "binds.\"Alt+J\"", "Alt+Q")
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&keys).unwrap(),
            "[binds]\n# close\n\"Alt+Q\" = \"pane.close\" # mine\n\"Alt+W\" = \"none\"\n"
        );
        // A key the file has, or one that is no key, is refused.
        let had = WHOLE
            .rename(config.path(), "keys.toml", "binds.\"Alt+Q\"", "alt+w")
            .unwrap_err();
        assert!(had[0].message.contains("already"), "{had:?}");
        let wrong = WHOLE
            .rename(config.path(), "keys.toml", "binds.\"Alt+Q\"", "Alt+Nope")
            .unwrap_err();
        assert!(wrong[0].message.contains("Nope"), "{wrong:?}");
        let gone = WHOLE
            .rename(config.path(), "keys.toml", "binds.\"Alt+X\"", "Alt+Y")
            .unwrap_err();
        assert!(gone[0].message.contains("not in"), "{gone:?}");
        // In any file, a key there already is refused.
        let look = self::config("radius = 4 # small\ngap = 2\n");
        WHOLE
            .rename(look.path(), "look.toml", "radius", "gap")
            .unwrap_err();
    }

    #[test]
    fn reset_takes_the_key_out() {
        let config = config("radius = 4\n\n[tile]\nborder = 3\n");
        WHOLE
            .reset(config.path(), "look.toml", "tile.border")
            .unwrap();
        WHOLE
            .reset(config.path(), "look.toml", "tile.nothing")
            .unwrap();
        assert_eq!(look(&config), "radius = 4\n\n[tile]\n");
        let config = self::config("# Mine.\nradius = 4\n# thick\nborder = 3\n");
        WHOLE.reset(config.path(), "look.toml", "radius").unwrap();
        assert_eq!(look(&config), "# Mine.\n# thick\nborder = 3\n");
        let empty = tempfile::tempdir().unwrap();
        WHOLE.reset(empty.path(), "look.toml", "radius").unwrap();
        assert!(!empty.path().join("look.toml").exists());
    }

    #[test]
    fn a_file_of_only_comments_keeps_them_first() {
        let config = tempfile::tempdir().unwrap();
        WHOLE
            .set(config.path(), "agents.toml", "enter", "queue")
            .unwrap();
        let text = std::fs::read_to_string(config.path().join("agents.toml")).unwrap();
        assert!(text.starts_with("#:schema "), "{text}");
        assert!(
            text.ends_with("# enter = \"steer\"\nenter = \"queue\"\n"),
            "{text}"
        );
        let look = config.path().join("look.toml");
        std::fs::write(&look, "#:schema ./schemas/look.schema.json\n# Mine.\n").unwrap();
        WHOLE
            .set(config.path(), "look.toml", "tile.border", "3")
            .unwrap();
        let text = std::fs::read_to_string(&look).unwrap();
        assert_eq!(
            text,
            "#:schema ./schemas/look.schema.json\n# Mine.\n[tile]\nborder = 3\n"
        );
    }

    #[test]
    fn a_new_threads_start_is_a_table_of_its_harness() {
        let config = tempfile::tempdir().unwrap();
        let read = || std::fs::read_to_string(config.path().join("agents.toml")).unwrap();
        WHOLE
            .set(
                config.path(),
                "agents.toml",
                "start.fake.mode",
                "supervised",
            )
            .unwrap();
        assert!(
            read().contains("[start.fake]\nmode = \"supervised\"\n"),
            "{}",
            read()
        );
        WHOLE
            .reset(config.path(), "agents.toml", "start.fake")
            .unwrap();
        assert!(!read().contains("[start.fake]"), "{}", read());
        assert!(read().contains("# enter = \"steer\""), "the comments stay");
    }

    #[test]
    fn an_entry_taken_out_leaves_the_files_comments() {
        let config = tempfile::tempdir().unwrap();
        let read = || std::fs::read_to_string(config.path().join("harnesses.toml")).unwrap();
        WHOLE
            .set(
                config.path(),
                "harnesses.toml",
                "harness.claude.enabled",
                "false",
            )
            .unwrap();
        WHOLE
            .reset(config.path(), "harnesses.toml", "harness.claude")
            .unwrap();
        assert!(read().starts_with("#:schema "), "{}", read());
        assert!(!read().contains("id = \"claude\""), "{}", read());
    }

    #[test]
    fn a_harness_is_named_by_its_id() {
        let config = tempfile::tempdir().unwrap();
        let read = || std::fs::read_to_string(config.path().join("harnesses.toml")).unwrap();
        WHOLE
            .set(
                config.path(),
                "harnesses.toml",
                "harness.codex.enabled",
                "false",
            )
            .unwrap();
        let text = read();
        assert!(
            text.contains("id = \"claude\""),
            "the template keeps the rest: {text}"
        );
        let codex = text.find("id = \"codex\"").unwrap();
        assert!(text[codex..].contains("enabled = false"), "{text}");
        assert!(!text[..codex].contains("enabled"), "{text}");

        let refused = WHOLE.set(
            config.path(),
            "harnesses.toml",
            "harness.gemini.command",
            "gemini",
        );
        assert!(
            refused.unwrap_err()[0].message.contains("name"),
            "an entry needs its name"
        );
        WHOLE
            .set(
                config.path(),
                "harnesses.toml",
                "harness.gemini",
                r#"{ name = "Gemini CLI", command = "gemini", args = ["--acp"] }"#,
            )
            .unwrap();
        let text = read();
        assert!(
            text.ends_with("[[harness]]\nid = \"gemini\"\nname = \"Gemini CLI\"\ncommand = \"gemini\"\nargs = [\"--acp\"]\n"),
            "{text}"
        );
        WHOLE
            .set(
                config.path(),
                "harnesses.toml",
                "harness.gemini.env.KEY",
                "secret",
            )
            .unwrap();
        assert!(
            read().contains("[harness.env]\nKEY = \"secret\""),
            "{}",
            read()
        );

        WHOLE
            .reset(config.path(), "harnesses.toml", "harness.gemini")
            .unwrap();
        WHOLE
            .reset(config.path(), "harnesses.toml", "harness.nobody")
            .unwrap();
        assert!(!read().contains("gemini"), "{}", read());
        WHOLE
            .reset(config.path(), "harnesses.toml", "harness.codex.enabled")
            .unwrap();
        assert!(!read().contains("enabled"), "{}", read());
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_stays_linked() {
        let config = tempfile::tempdir().unwrap();
        let dotfiles = tempfile::tempdir().unwrap();
        let real = dotfiles.path().join("look.toml");
        std::fs::write(&real, "radius = 4\n").unwrap();
        let link = config.path().join("look.toml");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        WHOLE
            .set(config.path(), "look.toml", "radius", "6")
            .unwrap();
        assert!(link.is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "radius = 6\n");
    }
}
