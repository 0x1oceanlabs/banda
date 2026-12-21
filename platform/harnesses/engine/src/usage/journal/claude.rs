use super::{Record, Tokens, cost, number};
use serde_json::Value;

pub(super) fn read(value: &Value, offset: u64, records: &mut Vec<Record>) {
    let Some(record) = claude(value) else {
        records.extend(claude_prompt(value, offset));
        return;
    };
    // Only the advisor calls are additional to the executor's usage.
    if let Some(iterations) = value["message"]["usage"]["iterations"].as_array() {
        for (index, call) in iterations.iter().enumerate() {
            if call["type"] == "advisor_message"
                && let Some(model) = claude_model(call)
            {
                records.push(Record {
                    key: format!("{}:advisor:{index}", record.key),
                    model: model.into(),
                    recorded_cost: cost(call),
                    tokens: claude_tokens(call),
                    cache_write_long: long_writes(call),
                    ..record.clone()
                });
            }
        }
    }
    records.push(record);
}

fn claude_model(message: &Value) -> Option<&str> {
    message["model"]
        .as_str()
        .filter(|m| !m.is_empty() && *m != "<synthetic>")
}

fn long_writes(usage: &Value) -> u64 {
    number(&usage["cache_creation"], "ephemeral_1h_input_tokens")
}

fn claude_tokens(usage: &Value) -> Tokens {
    Tokens {
        input: number(usage, "input_tokens"),
        cache_read: number(usage, "cache_read_input_tokens"),
        cache_write: number(usage, "cache_creation_input_tokens"),
        output: number(usage, "output_tokens"),
    }
}

/// Claude repeats one message's usage on each content block. The store
/// upserts this key instead of adding each appearance to the totals.
fn claude(value: &Value) -> Option<Record> {
    if value["type"] != "assistant" {
        return None;
    }
    let message = value.get("message")?;
    let usage = message.get("usage").filter(|u| u.is_object())?;
    let id = message["id"].as_str()?;
    let request = value["requestId"].as_str().unwrap_or("");
    Some(Record {
        key: serde_json::to_string(&(id, request)).ok()?,
        timestamp: value["timestamp"].as_str()?.to_owned(),
        model: claude_model(message)?.to_owned(),
        session: value["sessionId"].as_str().unwrap_or("").to_owned(),
        prompt: false,
        recorded_cost: cost(value).or_else(|| cost(message)),
        cache_write_long: long_writes(usage),
        tokens: claude_tokens(usage),
    })
}

fn claude_prompt(value: &Value, offset: u64) -> Option<Record> {
    if value["type"] != "user" || value["isMeta"] == true {
        return None;
    }
    let content = &value["message"]["content"];
    if !content.is_string()
        && !content.as_array().is_some_and(|parts| {
            parts
                .iter()
                .any(|part| matches!(part["type"].as_str(), Some("text" | "image")))
        })
    {
        return None;
    }
    Some(Record {
        key: format!(
            "prompt:{}",
            value["uuid"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| offset.to_string())
        ),
        timestamp: value["timestamp"].as_str()?.to_owned(),
        model: "unknown".into(),
        session: value["sessionId"].as_str().unwrap_or("").into(),
        prompt: true,
        tokens: Tokens::default(),
        recorded_cost: None,
        cache_write_long: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_content_blocks_have_one_key_and_preserve_separate_cache_tokens() {
        let mut value = json!({"type":"assistant","timestamp":"2026-11-04T01:00:00Z","requestId":"r","message":{"id":"m","model":"claude","usage":{"input_tokens":2,"cache_read_input_tokens":10,"cache_creation_input_tokens":20,"output_tokens":7}}});
        let first = claude(&value).unwrap();
        value["message"]["content"] = json!([{"type":"text","text":"not retained"}]);
        assert_eq!(first, claude(&value).unwrap());
        assert_eq!(
            first.tokens,
            Tokens {
                input: 2,
                cache_read: 10,
                cache_write: 20,
                output: 7
            }
        );
    }
}
