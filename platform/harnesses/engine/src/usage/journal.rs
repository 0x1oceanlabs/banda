//! Provider journal records, without retaining conversation text.
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod claude;
mod codex;
use super::model::UsageTokens as Tokens;
use crate::kinds::Journal;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Record {
    pub key: String,
    pub timestamp: String,
    pub model: String,
    pub tokens: Tokens,
    pub session: String,
    pub prompt: bool,
    pub recorded_cost: Option<f64>,
    pub cache_write_long: u64,
}

fn number(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// The scanner knows about byte offsets and complete lines. Only this
/// decoder knows which lines represent requests and how to identify them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Decoder {
    codex: Option<codex::Codex>,
}

impl Decoder {
    pub fn read(
        &mut self,
        format: Journal,
        value: &Value,
        offset: u64,
        fallback: &str,
        records: &mut Vec<Record>,
    ) {
        let start = records.len();
        match format {
            Journal::Claude => claude::read(value, offset, records),
            Journal::Codex => {
                records.extend(self.codex.get_or_insert_default().read(value, offset))
            }
        }
        for record in &mut records[start..] {
            if record.session.is_empty() {
                record.session = fallback.to_owned();
            }
            record.key =
                serde_json::to_string(&(&record.session, &record.key)).expect("strings serialize");
        }
    }
}

/// Only an explicit per-request cost is accepted; never a session total.
fn cost(value: &Value) -> Option<f64> {
    value
        .get("costUSD")
        .or_else(|| value.get("cost_usd"))?
        .as_f64()
        .filter(|n| n.is_finite() && *n >= 0.0)
}

/// Accept only a well-formed provider timestamp before using the shared
/// RFC3339 conversion; malformed numbers cannot overflow its arithmetic.
pub(super) fn timestamp(text: &str) -> Option<i64> {
    let (date, rest) = text.split_once('T')?;
    let (clock, zone) = rest.split_at(rest.find(['Z', '+', '-'])?);
    let date: Vec<u32> = date
        .split('-')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let time: Vec<u32> = clock
        .split('.')
        .next()?
        .split(':')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if date.len() != 3
        || time.len() != 3
        || !(1..=9999).contains(&date[0])
        || !(1..=12).contains(&date[1])
        || !(1..=31).contains(&date[2])
        || time[0] > 23
        || time[1] > 59
        || time[2] > 59
    {
        return None;
    }
    let leap =
        date[0].is_multiple_of(4) && (!date[0].is_multiple_of(100) || date[0].is_multiple_of(400));
    let days = match date[1] {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if date[2] > days
        || clock
            .split_once('.')
            .is_some_and(|(_, f)| f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    if zone != "Z" {
        let parts: Vec<u32> = zone
            .get(1..)?
            .split(':')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        if parts.len() != 2 || parts[0] > 23 || parts[1] > 59 {
            return None;
        }
    }
    crate::limits::instant(text)
}

#[cfg(test)]
mod tests {
    use super::timestamp;

    #[test]
    fn damaged_timestamps_do_not_overflow_or_become_another_day() {
        for value in [
            "999999999999999999-01-01T00:00:00Z",
            "2026-02-29T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2026-11-04T24:00:00Z",
            "2026-11-04T00:00:00.123oopsZ",
            "2026-11-04T00:00:00+99:00",
        ] {
            assert_eq!(timestamp(value), None, "{value}");
        }
        assert_eq!(timestamp("2024-02-29T00:00:00Z"), Some(1_709_164_800_000));
    }
}
