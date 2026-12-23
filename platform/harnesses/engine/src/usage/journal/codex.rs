use super::{Record, Tokens, cost, number};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// State is kept beside a file's byte offset: later token counts can
/// omit the model and repeat the same cumulative total.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Codex {
    model: Option<String>,
    totals: Option<Tokens>,
    session: String,
    /// The session whose sub-agent this one is.
    root: Option<String>,
    /// The turn under way already counted its prompt, or was an Agent's.
    prompted: bool,
    /// The current turn has per-response usage. Its context snapshots
    /// are only baselines for a later turn on an older CLI.
    ledger: bool,
    last: Option<Tokens>,
    response: Option<String>,
    fork_at: Option<i64>,
    latest: Option<i64>,
}

/// The session whose sub-agent this one is, as its spawn names it.
fn spawned_by(payload: &Value) -> Option<&str> {
    payload
        .pointer("/source/subagent/thread_spawn/parent_thread_id")?
        .as_str()
}

impl Codex {
    /// Takes whose sub-agent the session is from its first line.
    pub fn rooted(&mut self, value: &Value) {
        let payload = &value["payload"];
        // Older Codex names the parent alone.
        let named = [&payload["session_id"], &payload["parent_thread_id"]];
        self.root = (named.into_iter().filter_map(Value::as_str))
            .chain(spawned_by(payload))
            .find(|root| *root != self.session)
            .map(str::to_owned);
    }

    pub fn root(&self) -> Option<(&str, &str)> {
        Some((&self.session, self.root.as_deref()?))
    }

    pub fn read(&mut self, value: &Value, offset: u64) -> Option<Record> {
        let payload = &value["payload"];
        if value["type"] == "session_meta" && self.session.is_empty() {
            if payload["forked_from_id"].is_string() || spawned_by(payload).is_some() {
                self.fork_at = value["timestamp"].as_str().and_then(super::timestamp);
            }
            self.session = payload["id"]
                .as_str()
                .or_else(|| payload["session_id"].as_str())
                .unwrap_or("")
                .into();
            self.rooted(value);
        }
        if value["type"] == "turn_context" {
            self.start_turn();
            if let Some(model) = value["payload"]["model"].as_str() {
                self.model = Some(model.into());
            }
            return None;
        }
        // Codex starts a turn for each prompt: a Person's has no parent
        // turn, an Agent it spawned has one. Older Codex also wrote a
        // `user_message` in the same turn, and Codex before turns only that.
        let started = value["type"] == "event_msg" && value["payload"]["type"] == "task_started";
        let said = value["type"] == "event_msg" && value["payload"]["type"] == "user_message";
        if said && std::mem::take(&mut self.prompted) {
            return None;
        }
        if started {
            self.start_turn();
            self.prompted = true;
            let parent = &value["payload"]["turn_attribution"]["parent_turn_id"];
            if !parent.is_null() {
                return None;
            }
        }
        let request = value["type"] == "token_usage_record";
        if !(started
            || said
            || request
            || value["type"] == "event_msg" && payload["type"] == "token_count")
        {
            return None;
        }
        let timestamp = value["timestamp"].as_str()?;
        let at = super::timestamp(timestamp)?;
        // A fork can start with an ancestor's history re-stamped in a
        // burst. Keep its baseline, but not its charges (T3 Code's rule).
        if let Some(anchor) = self.fork_at.take()
            && at - anchor < 1000
        {
            self.fork_at = Some(at.max(anchor));
            if let Some(total) = counters(&payload["info"]["total_token_usage"]) {
                self.totals = Some(total);
            }
            return None;
        }
        if started || said {
            return Some(Record {
                key: format!("prompt:{offset}"),
                timestamp: timestamp.into(),
                model: self.model.clone().unwrap_or_else(|| "unknown".into()),
                session: self.session.clone(),
                prompt: true,
                recorded_cost: None,
                cache_write_long: 0,
                tokens: Tokens::default(),
            });
        }
        let (key, tokens) = if request {
            let tokens = counters(&payload["usage"])?;
            if tokens.input == 0 && tokens.output == 0 {
                return None;
            }
            let key = if let Some(id) = payload["response_id"].as_str().filter(|id| !id.is_empty())
            {
                if self.response.as_deref() == Some(id) {
                    return None;
                }
                self.response = Some(id.into());
                format!("response:{id}")
            } else {
                // Older ledgers omit IDs. Distinct responses can have
                // identical counters, so keep their byte positions.
                format!("request:{offset}")
            };
            self.ledger = true;
            self.advance(&tokens);
            (key, tokens)
        } else {
            if self.latest.is_some_and(|latest| at < latest) {
                return None;
            }
            self.snapshot(&payload["info"], timestamp, at)?
        };
        self.latest = Some(self.latest.map_or(at, |latest| latest.max(at)));
        Some(Record {
            key,
            timestamp: timestamp.into(),
            model: self.model.clone().unwrap_or_else(|| "unknown".into()),
            tokens: separate_cache(tokens)?,
            session: self.session.clone(),
            prompt: false,
            recorded_cost: cost(payload),
            cache_write_long: 0,
        })
    }

    fn start_turn(&mut self) {
        self.ledger = false;
        self.last = None;
    }

    // A turn may have no closing snapshot. Keep the next cumulative
    // delta from billing requests already seen in the ledger.
    fn advance(&mut self, tokens: &Tokens) {
        let totals = self.totals.get_or_insert_default();
        totals.input = totals.input.saturating_add(tokens.input);
        totals.output = totals.output.saturating_add(tokens.output);
        totals.cache_read = totals.cache_read.saturating_add(tokens.cache_read);
        totals.cache_write = totals.cache_write.saturating_add(tokens.cache_write);
    }

    fn snapshot(&mut self, info: &Value, timestamp: &str, at: i64) -> Option<(String, Tokens)> {
        let last = counters(&info["last_token_usage"]);
        if info["total_token_usage"].is_null() {
            // Some old sessions report only the most recent request.
            let tokens = last?;
            if self.ledger || self.last.as_ref() == Some(&tokens) {
                return None;
            }
            self.advance(&tokens);
            self.last = Some(tokens.clone());
            return Some((serde_json::to_string(&(timestamp, &tokens)).ok()?, tokens));
        }
        let totals = counters(&info["total_token_usage"])?;
        self.latest = Some(at);
        let previous = self.totals.replace(totals.clone());
        if self.ledger || previous.as_ref() == Some(&totals) {
            return None;
        }
        // An inherited context is not a request. Prefer the actual last
        // request when present, including on a resume or compaction.
        let change = delta(&totals, previous.unwrap_or_default());
        let tokens = if info["last_token_usage"].is_null() {
            change
        } else if last.as_ref() == Some(&totals) {
            // A new process's first request can exceed the old total.
            totals.clone()
        } else {
            let tokens = last?;
            if tokens.input > change.input
                || tokens.output > change.output
                || tokens.cache_read > change.cache_read
                || tokens.cache_write > change.cache_write
            {
                return None;
            }
            tokens
        };
        self.last = Some(tokens.clone());
        Some((serde_json::to_string(&(timestamp, totals)).ok()?, tokens))
    }
}

fn counters(usage: &Value) -> Option<Tokens> {
    let input = usage["input_tokens"].as_u64()?;
    let output = usage["output_tokens"].as_u64()?;
    let cache_read = number(usage, "cached_input_tokens");
    let cache_write = number(usage, "cache_write_input_tokens");
    if cache_read.checked_add(cache_write)? > input {
        return None;
    }
    Some(Tokens {
        input,
        cache_read,
        cache_write,
        output,
    })
}

fn delta(total: &Tokens, before: Tokens) -> Tokens {
    if total.input < before.input || total.output < before.output {
        return total.clone();
    }
    Tokens {
        input: total.input - before.input,
        cache_read: total.cache_read.saturating_sub(before.cache_read),
        cache_write: total.cache_write.saturating_sub(before.cache_write),
        output: total.output - before.output,
    }
}

/// Both kinds of cache are in Codex input. Reasoning is in output.
/// A zeroed context marker isn't a request.
fn separate_cache(mut tokens: Tokens) -> Option<Tokens> {
    if tokens.input == 0 && tokens.output == 0 {
        return None;
    }
    tokens.input = tokens
        .input
        .checked_sub(tokens.cache_read)?
        .checked_sub(tokens.cache_write)?;
    Some(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn count(input: u64, cached: u64, output: u64) -> Value {
        json!({"type":"event_msg","timestamp":"2026-11-04T01:00:00Z","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":input,"cached_input_tokens":cached,"output_tokens":output,"reasoning_output_tokens":3}}}})
    }

    #[test]
    fn codex_repeated_totals_do_not_count_twice_and_cache_is_not_extra_input() {
        let mut reader = Codex::default();
        reader.read(
            &json!({"type":"turn_context","payload":{"model":"codex"}}),
            0,
        );
        let first = reader.read(&count(100, 60, 10), 1).unwrap();
        assert_eq!(
            first.tokens,
            Tokens {
                input: 40,
                cache_read: 60,
                cache_write: 0,
                output: 10
            }
        );
        assert!(reader.read(&count(100, 60, 10), 2).is_none());
        let saved = serde_json::to_string(&reader).unwrap();
        let mut reader: Codex = serde_json::from_str(&saved).unwrap();
        let next = reader.read(&count(150, 80, 20), 3).unwrap();
        assert_eq!(next.model, "codex");
        assert_eq!(
            next.tokens,
            Tokens {
                input: 30,
                cache_read: 20,
                cache_write: 0,
                output: 10
            }
        );
        assert_eq!(reader.read(&count(10, 0, 2), 4).unwrap().tokens.input, 10);
    }

    #[test]
    fn request_before_a_context_snapshot_is_never_charged_twice() {
        let mut reader = Codex::default();
        let mut request = count(100, 40, 10);
        let usage = request["payload"]["info"]["total_token_usage"].take();
        request["type"] = json!("token_usage_record");
        request["payload"] = json!({"response_id":"r","usage":usage});
        assert_eq!(reader.read(&request, 0).unwrap().tokens.input, 60);
        assert!(reader.read(&request, 1).is_none());
        reader.read(
            &json!({"type":"turn_context","payload":{"model":"next"}}),
            2,
        );
        let next = reader.read(&count(150, 70, 18), 3).unwrap();
        assert_eq!(next.tokens.input, 20);
        assert_eq!(next.tokens.output, 8);
    }

    #[test]
    fn inherited_context_and_zero_markers_do_not_inflate_spending() {
        let mut reader = Codex::default();
        let mut inherited = count(100_000, 30_000, 800);
        inherited["payload"]["info"]["total_token_usage"]["cache_write_input_tokens"] = json!(100);
        inherited["payload"]["info"]["last_token_usage"] = json!({"input_tokens":50,"cached_input_tokens":20,"cache_write_input_tokens":10,"output_tokens":2});
        let request = reader.read(&inherited, 0).unwrap();
        assert_eq!(request.tokens.input, 20);
        assert_eq!(request.tokens.output, 2);
        assert!(reader.read(&count(0, 0, 0), 1).is_none());
        assert!(reader.read(&count(10, 11, 0), 2).is_none());
        assert_eq!(reader.read(&count(20, 5, 4), 3).unwrap().tokens.input, 15);
        inherited["payload"]["info"]["total_token_usage"] = Value::Null;
        assert_eq!(reader.read(&inherited, 4).unwrap().tokens.input, 20);
        assert!(reader.read(&inherited, 5).is_none());
    }

    #[test]
    fn zero_markers_and_mixed_response_ids_across_reads() {
        let request = |id: &str, input: u64| {
            json!({"type":"token_usage_record", "timestamp":"2026-11-04T01:00:00Z",
            "payload":{"response_id":id,"usage":{"input_tokens":input,"output_tokens":0}}})
        };
        let mut reader = Codex::default();
        assert!(reader.read(&request("one", 0), 0).is_none());
        assert_eq!(
            reader.read(&request("one", 10), 1).unwrap().tokens.input,
            10
        );
        let mut reader: Codex =
            serde_json::from_value(serde_json::to_value(reader).unwrap()).unwrap();
        assert_eq!(reader.read(&request("", 20), 2).unwrap().tokens.input, 20);
        assert!(reader.read(&count(30, 0, 0), 3).is_none());
        assert_eq!(reader.read(&request("", 10), 4).unwrap().tokens.input, 10);
        assert_eq!(
            reader.read(&request("two", 20), 5).unwrap().tokens.input,
            20
        );
        assert!(reader.read(&count(60, 0, 0), 6).is_none());
    }

    #[test]
    fn impossible_last_request_keeps_the_snapshot_baseline() {
        let mut reader = Codex::default();
        reader.read(&count(100, 20, 10), 0).unwrap();
        let mut bad = count(110, 25, 11);
        bad["payload"]["info"]["last_token_usage"] = json!({"input_tokens":1000,"output_tokens":1});
        assert!(reader.read(&bad, 1).is_none());
        let next = reader.read(&count(120, 25, 12), 2).unwrap();
        assert_eq!(next.tokens.input, 10);
        let mut stale = count(5, 0, 1);
        stale["timestamp"] = json!("2026-11-04T00:59:00Z");
        assert!(reader.read(&stale, 3).is_none());
        assert_eq!(
            reader.read(&count(130, 25, 13), 4).unwrap().tokens.input,
            10
        );
    }

    #[test]
    fn larger_first_request_after_restart_and_replay_before_zero_marker() {
        let mut reader = Codex::default();
        reader.read(&count(100, 10, 10), 0).unwrap();
        let mut restart = count(140, 20, 15);
        restart["timestamp"] = json!("2026-11-04T01:00:01Z");
        restart["payload"]["info"]["last_token_usage"] =
            restart["payload"]["info"]["total_token_usage"].clone();
        assert_eq!(reader.read(&restart, 1).unwrap().tokens.input, 120);
        let mut marker = count(0, 0, 0);
        marker["timestamp"] = json!("2026-11-04T01:00:02Z");
        assert!(reader.read(&marker, 2).is_none());
        assert!(reader.read(&restart, 3).is_none());
        let mut next = count(150, 0, 4);
        next["timestamp"] = json!("2026-11-04T01:00:03Z");
        assert_eq!(reader.read(&next, 4).unwrap().tokens.input, 150);
    }

    fn event(kind: &str, payload: Value) -> Value {
        let mut payload = payload;
        payload["type"] = json!(kind);
        json!({"type":"event_msg","timestamp":"2026-11-04T01:00:00Z","payload":payload})
    }

    #[test]
    fn codex_counts_a_prompt_per_turn_a_person_started() {
        let prompts = |lines: &[Value]| {
            let mut reader = Codex::default();
            lines
                .iter()
                .enumerate()
                .filter_map(|(at, line)| reader.read(line, at as u64))
                .filter(|record| record.prompt)
                .count()
        };
        let person = || {
            event(
                "task_started",
                json!({"turn_attribution":{"parent_turn_id":null}}),
            )
        };
        let agent = || {
            event(
                "task_started",
                json!({"turn_attribution":{"parent_turn_id":"t"}}),
            )
        };
        let said = || event("user_message", json!({"message":"hi"}));
        // Codex now: turns alone, an Agent's not counted.
        assert_eq!(prompts(&[person(), agent(), person()]), 2);
        // Older Codex: a turn and its message are one prompt.
        assert_eq!(prompts(&[person(), said(), person(), said()]), 2);
        // Before turns: the message alone.
        assert_eq!(prompts(&[said(), said()]), 2);
    }
}
