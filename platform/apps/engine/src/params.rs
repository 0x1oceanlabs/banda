//! A method's params, held to the JSON Schema its App declares for them
//! before the method runs, so an App's code is handed what it said it
//! takes; an event's payload is held so too, before it is written, and two
//! schemas of one are compared by the same words ([`says_as_much`]). The
//! engine reads the words an App's Form is made from too:
//! `type`, `enum`, `required`, `properties`, `additionalProperties:
//! false` and `items`. The rest of JSON Schema (a pattern, a range, a
//! format, `oneOf`) it lets through: the App checks that itself.

use serde_json::Value;

/// What goes wrong first in `value` by `schema`, with where: `params.name
/// is required`. `Ok` for one that fits what the engine reads.
pub(crate) fn check(schema: &Value, value: &Value) -> Result<(), String> {
    fits(schema, value, "params")
}

/// As [`check`], for a value named `at` in what is said of it.
pub(crate) fn fits(schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    if let Some(wanted) = schema.get("type") {
        let one = std::slice::from_ref(wanted);
        let wanted = wanted.as_array().map_or(one, Vec::as_slice);
        if !wanted
            .iter()
            .filter_map(Value::as_str)
            .any(|kind| is(kind, value))
        {
            let kinds: Vec<&str> = wanted.iter().filter_map(Value::as_str).collect();
            return Err(format!(
                "{at} is {}, not {}",
                named(value),
                kinds.join(" or ")
            ));
        }
    }
    if let Some(among) = schema.get("enum").and_then(Value::as_array)
        && !among.contains(value)
    {
        let among: Vec<String> = among.iter().map(Value::to_string).collect();
        return Err(format!("{at} is {value}, not one of {}", among.join(", ")));
    }
    if let Some(fields) = value.as_object() {
        if let Some(name) = names(schema, "required")
            .into_iter()
            .find(|name| !fields.contains_key(*name))
        {
            return Err(format!("{at}.{name} is required"));
        }
        let declared = schema.get("properties").and_then(Value::as_object);
        let closed = schema.get("additionalProperties") == Some(&Value::Bool(false));
        for (name, field) in fields {
            match declared.and_then(|declared| declared.get(name)) {
                Some(schema) => fits(schema, field, &format!("{at}.{name}"))?,
                None if closed => return Err(format!("{at}.{name} is not one it declares")),
                None => {}
            }
        }
    }
    if let (Some(items), Some(each)) = (value.as_array(), schema.get("items")) {
        for (index, item) in items.iter().enumerate() {
            fits(each, item, &format!("{at}[{index}]"))?;
        }
    }
    Ok(())
}

/// Whether all that fits the schema `now` has what one who read `was`
/// counts on, by the words of JSON Schema the engine reads; an `enum`
/// may grow.
pub(crate) fn says_as_much(was: &Value, now: &Value, at: &str) -> Result<(), String> {
    if let Some(had) = types(was) {
        let has = types(now);
        let had_it =
            |kind: &&str| had.contains(kind) || (*kind == "integer" && had.contains(&"number"));
        if !has.as_ref().is_some_and(|has| has.iter().all(had_it)) {
            let has = has.map_or("of any type".to_owned(), |has| has.join(" or "));
            return Err(format!("{at} was {} and is {has}", had.join(" or ")));
        }
    }
    for (name, was) in was["properties"].as_object().into_iter().flatten() {
        let at = format!("{at}.{name}");
        let now = (now["properties"].get(name)).ok_or_else(|| format!("{at} is gone"))?;
        says_as_much(was, now, &at)?;
    }
    let must = names(now, "required");
    if let Some(name) = (names(was, "required").into_iter()).find(|name| !must.contains(name)) {
        return Err(format!("{at}.{name} was required and may be left out now"));
    }
    if let Some(each) = was.get("items") {
        says_as_much(each, &now["items"], &format!("{at}[]"))?;
    }
    Ok(())
}

/// The types `schema` names, or those of the values its `enum` lists; none
/// where it says neither, so that any fits.
fn types(schema: &Value) -> Option<Vec<&str>> {
    match schema.get("type") {
        Some(Value::String(one)) => Some(vec![one]),
        Some(Value::Array(_)) => Some(names(schema, "type")),
        _ => {
            let among = schema.get("enum")?.as_array()?;
            Some(among.iter().map(kind).collect())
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

/// Whether `value` is of the JSON Schema type `kind`; one the engine does
/// not know fits.
fn is(kind: &str, value: &Value) -> bool {
    match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        // 2.0 is an integer, as JSON Schema says.
        "integer" => value.as_f64().is_some_and(|number| number.fract() == 0.0),
        _ => true,
    }
}

/// The JSON Schema type of `value`: the narrowest, so 2 is an integer.
fn kind(value: &Value) -> &'static str {
    let kinds = ["null", "boolean", "integer", "number", "string", "array"];
    (kinds.into_iter().find(|kind| is(kind, value))).unwrap_or("object")
}

/// What `value` is, in JSON Schema's words.
fn named(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

#[cfg(test)]
mod tests {
    use super::{check, says_as_much};
    use serde_json::{Value, json};

    #[test]
    fn params_are_held_to_the_words_of_the_schema_the_engine_reads() {
        let schema = json!({
            "type": "object",
            "required": ["name"],
            "additionalProperties": false,
            "properties": {
                "name": { "type": "string" },
                "stage": { "enum": ["lead", "won"] },
                "worth": { "type": ["integer", "null"] },
                "tags": { "type": "array", "items": { "type": "string" } },
                "site": { "type": "string", "format": "uri", "pattern": "^https" },
            },
        });
        let fits =
            json!({ "name": "Ada", "stage": "won", "worth": 2.0, "tags": ["a"], "site": "x" });
        assert_eq!(check(&schema, &fits), Ok(()));
        for (params, why) in [
            (json!({}), "params.name is required"),
            (json!([]), "params is an array, not object"),
            (json!({ "name": 1 }), "params.name is a number, not string"),
            (
                json!({ "name": "Ada", "stage": "lost" }),
                "params.stage is \"lost\", not one of \"lead\", \"won\"",
            ),
            (
                json!({ "name": "Ada", "worth": 1.5 }),
                "params.worth is a number, not integer or null",
            ),
            (
                json!({ "name": "Ada", "tags": ["a", 2] }),
                "params.tags[1] is a number, not string",
            ),
            (
                json!({ "name": "Ada", "more": 1 }),
                "params.more is not one it declares",
            ),
        ] {
            assert_eq!(check(&schema, &params), Err(why.to_owned()), "{params}");
        }
        // An object that does not close itself takes what it does not name.
        let open = json!({ "type": "object", "properties": {} });
        assert_eq!(check(&open, &json!({ "more": 1 })), Ok(()));
    }
    fn object(properties: Value, required: Value) -> Value {
        json!({ "type": "object", "properties": properties, "required": required })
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
