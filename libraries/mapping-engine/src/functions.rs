use chrono::{Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, SecondsFormat, TimeZone};
use serde_json::{Map, Value};

use crate::path::value_to_string;
use crate::MappingError;

pub(crate) enum FnResult {
    Value(Value),
    Null,
    Omit,
}

pub(crate) fn call(name: &str, args: &Map<String, Value>) -> Result<FnResult, MappingError> {
    match name {
        "parse_date" => {
            let Some(s) = arg_str(args, "value") else {
                return Ok(FnResult::Null);
            };
            Ok(match parse_date(&s) {
                Some(formatted) => FnResult::Value(Value::String(formatted)),
                None => FnResult::Null,
            })
        }
        "local_instant" => {
            let (Some(date), Some(time)) = (arg_str(args, "date"), arg_str(args, "time")) else {
                return Ok(FnResult::Null);
            };
            Ok(match local_instant(&date, &time) {
                Some(s) => FnResult::Value(Value::String(s)),
                None => FnResult::Null,
            })
        }
        "local_instant_plus_mins" => {
            let (Some(date), Some(time)) = (arg_str(args, "date"), arg_str(args, "time")) else {
                return Ok(FnResult::Null);
            };
            let Some(mins) = arg_f64(args, "duration") else {
                return Ok(FnResult::Omit);
            };
            Ok(match local_instant_plus_mins(&date, &time, mins) {
                Some(s) => FnResult::Value(Value::String(s)),
                None => FnResult::Omit,
            })
        }
        "utc_datetime" => {
            let (Some(date), Some(time)) = (arg_str(args, "date"), arg_str(args, "time")) else {
                return Ok(FnResult::Null);
            };
            Ok(match utc_datetime(&date, &time) {
                Some(s) => FnResult::Value(Value::String(s)),
                None => FnResult::Null,
            })
        }
        "slot_start" => {
            let Some(time) = arg_str(args, "time") else {
                return Ok(FnResult::Null);
            };
            Ok(match slot_start(&time) {
                Some(s) => FnResult::Value(Value::String(s)),
                None => FnResult::Null,
            })
        }
        "slot_end" => {
            let Some(time) = arg_str(args, "time") else {
                return Ok(FnResult::Null);
            };
            let length = arg_f64(args, "length");
            Ok(match slot_end(&time, length) {
                Some(s) => FnResult::Value(Value::String(s)),
                None => FnResult::Null,
            })
        }
        "xhtml_div" => {
            let text = arg_str(args, "text").unwrap_or_default();
            Ok(FnResult::Value(Value::String(format!(
                r#"<div xmlns="http://www.w3.org/1999/xhtml">{text}</div>"#
            ))))
        }
        "lower" => Ok(match arg_str(args, "value") {
            Some(s) => FnResult::Value(Value::String(s.to_lowercase())),
            None => FnResult::Null,
        }),
        "upper" => Ok(match arg_str(args, "value") {
            Some(s) => FnResult::Value(Value::String(s.to_uppercase())),
            None => FnResult::Null,
        }),
        "trim" => Ok(match arg_str(args, "value") {
            Some(s) => FnResult::Value(Value::String(s.trim().to_string())),
            None => FnResult::Null,
        }),
        other => Err(MappingError::Eval(format!("unknown $fn: {other}"))),
    }
}

fn arg_str(args: &Map<String, Value>, key: &str) -> Option<String> {
    args.get(key).and_then(value_to_string)
}

fn arg_f64(args: &Map<String, Value>, key: &str) -> Option<f64> {
    let val = args.get(key)?;
    let n = match val {
        Value::Number(num) => num.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    if n.is_finite() {
        Some(n)
    } else {
        None
    }
}

fn parse_date(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    NaiveDate::parse_from_str(s, "%d/%m/%Y")
        .or_else(|_| NaiveDate::parse_from_str(s, "%d-%m-%Y"))
        .or_else(|_| NaiveDate::parse_from_str(s, "%Y-%m-%d"))
        .ok()
        .map(|d| d.format("%Y-%m-%d").to_string())
}

fn parse_naive_datetime(date: &str, time: &str) -> Option<NaiveDateTime> {
    let d = date.trim();
    let t = time.trim();
    if d.is_empty() || t.is_empty() {
        return None;
    }
    let combined = format!("{d} {t}");
    NaiveDateTime::parse_from_str(&combined, "%d/%m/%Y %H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(&combined, "%d/%m/%Y %H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(&combined, "%Y-%m-%d %H:%M"))
        .or_else(|_| NaiveDateTime::parse_from_str(&combined, "%Y-%m-%d %H:%M:%S"))
        .ok()
}

fn to_local_fixed_offset(naive: NaiveDateTime) -> chrono::DateTime<chrono::FixedOffset> {
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.fixed_offset())
        .unwrap_or_else(|| naive.and_utc().fixed_offset())
}

fn local_instant(date: &str, time: &str) -> Option<String> {
    let naive = parse_naive_datetime(date, time)?;
    Some(to_local_fixed_offset(naive).to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn local_instant_plus_mins(date: &str, time: &str, mins: f64) -> Option<String> {
    let naive = parse_naive_datetime(date, time)?;
    let start_dt = to_local_fixed_offset(naive);
    let delta = Duration::try_minutes(mins as i64)?;
    let end_dt = start_dt.checked_add_signed(delta)?;
    Some(end_dt.to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn utc_datetime(date: &str, time: &str) -> Option<String> {
    let naive = parse_naive_datetime(date, time)?;
    Some(naive.and_utc().to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn parse_slot_naive_datetime(time: &str) -> Option<NaiveDateTime> {
    let t = time.trim();
    if t.is_empty() {
        return None;
    }
    let parsed_time = NaiveTime::parse_from_str(t, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(t, "%H:%M:%S"))
        .ok()?;
    NaiveDate::from_ymd_opt(1970, 1, 1).map(|d| d.and_time(parsed_time))
}

fn slot_start(time: &str) -> Option<String> {
    let start = parse_slot_naive_datetime(time)?;
    Some(start.and_utc().to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn slot_end(time: &str, length_mins: Option<f64>) -> Option<String> {
    let start = parse_slot_naive_datetime(time)?;
    if let Some(mins) = length_mins {
        let secs = (mins * 60.0).round() as i64;
        if let Some(delta) = Duration::try_seconds(secs) {
            if let Some(end) = start.checked_add_signed(delta) {
                return Some(end.and_utc().to_rfc3339_opts(SecondsFormat::Secs, true));
            }
        }
    }
    Some(start.and_utc().to_rfc3339_opts(SecondsFormat::Secs, true))
}
