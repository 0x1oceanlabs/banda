//! Whether an App fits where it is to be installed: beside what runs, by
//! its id and its tools' names, and in the place of the one of its id, by
//! the events that one published (ADR 0147, decision 4).

use crate::folder::{Folder, METHODS};
use crate::installed::Install as Kept;
use crate::server::Listed;
use crate::{Apps, screen, served};
use banda_kernel::Refusal;
use serde_json::Value;

impl Apps {
    /// Refuses an App whose id one of Banda's own has, or whose tools
    /// another App that runs has, in words for its author, before
    /// anything is copied; and an installed App that would stop the
    /// engine's start. The kernel holds the same as it takes one. An
    /// installed App is installed again over itself. `listed` are the
    /// tools its MCP server said, once it was asked.
    pub(crate) fn fits(&self, app: &Folder, listed: &[Listed]) -> Result<(), Refusal> {
        if self.own.iter().any(|run| run.app.id == app.id) {
            return Err(Refusal::conflict(format!(
                "The id {} is taken on this machine: pick another in app.toml.",
                app.id
            )));
        }
        let served = self.serving.apps.lock().unwrap();
        let tools: Vec<&str> = (self.own.iter().chain(served.iter()))
            .filter(|run| run.app.id != app.id)
            .flat_map(|run| run.methods.iter().filter_map(|method| method.tool))
            .collect();
        for tool in served::tools(app, listed) {
            let taken = tools.contains(&tool.name.as_str());
            // The tool Banda gives an App for its screens is no method of
            // the folder's to rename.
            if taken
                && tool.method == format!("{}.{}", app.id, screen::METHOD)
                && app.reads_screens()
            {
                return Err(Refusal::conflict(format!(
                    "An Agent's tool is named {} already, and Banda names the tool that reads this App's screens so: pick another id in app.toml.",
                    tool.name
                )));
            }
            if taken {
                return Err(Refusal::conflict(format!(
                    "An Agent's tool is named {} already: name the method {} otherwise, or give it \"tool\": false.",
                    tool.name, tool.method
                )));
            }
        }
        Ok(())
    }

    /// The App installed here that `app` would take the place of, if any;
    /// refused where `app` does not fit beside what runs ([`Apps::fits`]),
    /// or says less than that one published ([`keeps`]). One put back to an
    /// earlier version says what that version said.
    pub(crate) fn replaces(&self, app: &Folder) -> Result<Option<Kept>, Refusal> {
        self.fits(app, &[])?;
        let before = self.installed.get(&app.id).ok();
        if let Some(before) = &before
            && !goes_back(&before.app.version, &app.version)
        {
            keeps(&before.app, app)?;
        }
        Ok(before)
    }
}

/// Refuses `now`, to be installed in the place of `before`, where an event
/// `before` published would say less under the same major: whoever reads it
/// was told that within a major a payload only gains fields. One it says
/// no more, or publishes no more, ends that promise in the open.
pub(crate) fn keeps(before: &Folder, now: &Folder) -> Result<(), Refusal> {
    for was in before.events.iter().filter(|event| event.published) {
        let Some(event) = now.event(&was.name) else {
            continue;
        };
        let name = &was.name;
        if event.major < was.major {
            return Err(Refusal::conflict(format!(
                "{METHODS}: {name}: its major was {} and is {}: a major only rises, as what was written under one is read by it for good.",
                was.major, event.major
            )));
        }
        if event.major == was.major
            && let Err(why) = says_as_much(&was.payload, &event.payload, "payload")
        {
            return Err(Refusal::conflict(format!(
                "{METHODS}: {name}: {why}. {name} is published, and within a major its payload only gains fields: put that back, or raise its \"major\" to {}.",
                was.major + 1
            )));
        }
    }
    Ok(())
}

/// Whether the version `now` is an earlier one than `was`, each read as
/// numbers with dots between; not known of any other.
fn goes_back(was: &str, now: &str) -> bool {
    let numbers = |version: &str| {
        let numbers: Result<Vec<u64>, _> = version.split('.').map(str::parse).collect();
        let mut numbers = numbers.ok()?;
        while numbers.last() == Some(&0) {
            numbers.pop();
        }
        Some(numbers)
    };
    numbers(was)
        .zip(numbers(now))
        .is_some_and(|(was, now)| now < was)
}

/// Whether all that fits the schema `now` has what one who read `was`
/// counts on, by the words of JSON Schema the engine reads
/// ([`crate::params`]); an `enum` may grow.
fn says_as_much(was: &Value, now: &Value, at: &str) -> Result<(), String> {
    if let Some(had) = types(was) {
        let has = types(now);
        let had_it =
            |kind: &&str| had.contains(kind) || (*kind == "integer" && had.contains(&"number"));
        if !has.as_ref().is_some_and(|has| has.iter().all(had_it)) {
            let has = has.map_or("of any type".to_owned(), |has| has.join(" or "));
            return Err(format!("{at} was {} and is {has}", had.join(" or ")));
        }
    }
    let fields = |schema: &Value| schema.get("properties").and_then(Value::as_object).cloned();
    let has = fields(now).unwrap_or_default();
    for (name, was) in fields(was).unwrap_or_default() {
        let at = format!("{at}.{name}");
        let now = has.get(&name).ok_or_else(|| format!("{at} is gone"))?;
        says_as_much(&was, now, &at)?;
    }
    let must = names(now, "required");
    if let Some(name) = (names(was, "required").into_iter()).find(|name| !must.contains(name)) {
        return Err(format!("{at}.{name} was required and may be left out now"));
    }
    match was.get("items") {
        Some(each) => {
            let now = now.get("items").unwrap_or(&Value::Null);
            says_as_much(each, now, &format!("{at}[]"))
        }
        None => Ok(()),
    }
}

/// The types `schema` names, or those of the values its `enum` lists; none
/// where it says neither, so that any fits.
fn types(schema: &Value) -> Option<Vec<&str>> {
    match schema.get("type") {
        Some(Value::String(one)) => Some(vec![one]),
        Some(Value::Array(_)) => Some(names(schema, "type")),
        _ => {
            let among = schema.get("enum")?.as_array()?;
            Some(among.iter().map(crate::params::kind).collect())
        }
    }
}

/// The words of the list `schema` holds under `key`.
fn names<'a>(schema: &'a Value, key: &str) -> Vec<&'a str> {
    let listed = schema.get(key).and_then(Value::as_array);
    (listed.into_iter().flatten())
        .filter_map(Value::as_str)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{goes_back, says_as_much};
    use serde_json::{Value, json};

    fn object(properties: Value, required: Value) -> Value {
        json!({ "type": "object", "properties": properties, "required": required })
    }

    #[test]
    fn a_version_goes_back_by_its_numbers() {
        for (was, now) in [("1.1", "1.0"), ("1.10.0", "1.9.3"), ("2", "1.9")] {
            assert!(goes_back(was, now), "{was} to {now}");
        }
        for (was, now) in [
            ("1.0", "1.0.0"),
            ("1.0.0", "1.0"),
            ("1.9", "1.10"),
            ("1.1", "1.0-beta"),
        ] {
            assert!(!goes_back(was, now), "{was} to {now}");
        }
    }

    #[test]
    fn a_payload_that_only_gains_says_as_much() {
        let was = object(
            json!({
                "text": { "type": "string" },
                "count": { "type": "number" },
                "stage": { "enum": ["lead", "won"] },
                "by": { "type": ["string", "null"] },
                "free": {},
                "items": { "type": "array", "items": object(json!({ "id": { "type": "integer" } }), json!(["id"])) },
            }),
            json!(["text"]),
        );
        let now = object(
            json!({
                "text": { "type": "string", "enum": ["a"] },
                "count": { "type": "integer" },
                "stage": { "enum": ["lead", "won", "lost"] },
                "by": { "type": "string" },
                "free": { "type": "string" },
                "items": { "type": "array", "items": object(json!({ "id": { "type": "integer" }, "new": {} }), json!(["id", "new"])) },
                "new": { "type": "string" },
            }),
            json!(["text", "new"]),
        );
        assert_eq!(says_as_much(&was, &was, "payload"), Ok(()));
        assert_eq!(says_as_much(&was, &now, "payload"), Ok(()));
    }

    #[test]
    fn a_payload_that_lost_what_was_read_says_where() {
        let one = |schema: Value| object(json!({ "text": schema }), json!([]));
        let list = |schema: Value| one(json!({ "type": "array", "items": schema }));
        let string = || json!({ "type": "string" });
        for (was, now, why) in [
            (
                one(string()),
                object(json!({}), json!([])),
                "payload.text is gone",
            ),
            (
                one(string()),
                one(json!({ "type": "integer" })),
                "payload.text was string and is integer",
            ),
            (
                one(string()),
                one(json!({ "type": ["string", "null"] })),
                "payload.text was string and is string or null",
            ),
            (
                one(json!({ "type": "integer" })),
                one(json!({ "type": "number" })),
                "payload.text was integer and is number",
            ),
            (
                one(string()),
                one(json!({})),
                "payload.text was string and is of any type",
            ),
            (
                one(json!({ "enum": ["a"] })),
                one(json!({ "enum": ["a", 2] })),
                "payload.text was string and is string or integer",
            ),
            (
                object(json!({ "text": string() }), json!(["text"])),
                one(string()),
                "payload.text was required and may be left out now",
            ),
            (
                list(one(string())),
                list(one(json!({ "type": "boolean" }))),
                "payload.text[].text was string and is boolean",
            ),
            (
                list(string()),
                one(json!({ "type": "array" })),
                "payload.text[] was string and is of any type",
            ),
        ] {
            assert_eq!(says_as_much(&was, &now, "payload"), Err(why.to_owned()));
        }
    }
}
