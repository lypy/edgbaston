use std::collections::HashMap;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment<'a> {
    Key(&'a str),
    Index(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Root<'a> {
    Input,
    Ctx,
    Var(&'a str),
}

pub(crate) fn resolve<'a>(
    path: &str,
    input: &'a Value,
    ctx_vars: &'a HashMap<String, Value>,
    scope: &'a HashMap<String, Value>,
) -> Option<&'a Value> {
    let trimmed = path.trim();
    if !trimmed.starts_with('$') {
        return None;
    }

    let rest = &trimmed[1..];
    if rest.is_empty() {
        return Some(input);
    }

    let (root, tail) = if rest.starts_with('.') || rest.starts_with('[') {
        (Root::Input, rest)
    } else {
        let split_at = rest
            .find(|c| c == '.' || c == '[')
            .unwrap_or(rest.len());
        let name = &rest[..split_at];
        let tail = &rest[split_at..];
        if name == "ctx" {
            (Root::Ctx, tail)
        } else {
            (Root::Var(name), tail)
        }
    };

    let mut segments = Vec::new();
    if !parse_tail(tail, &mut segments) {
        return None;
    }

    let mut current: &Value = match root {
        Root::Input => input,
        Root::Ctx => {
            if let Some(Segment::Key(first)) = segments.first() {
                let first_val = ctx_vars.get(*first)?;
                return traverse(first_val, &segments[1..]);
            }
            return None;
        }
        Root::Var(name) => scope.get(name)?,
    };

    current = traverse(current, &segments)?;
    Some(current)
}

fn traverse<'a>(mut current: &'a Value, segments: &[Segment<'_>]) -> Option<&'a Value> {
    for seg in segments {
        match seg {
            Segment::Key(k) => {
                current = current.as_object()?.get(*k)?;
            }
            Segment::Index(idx) => {
                current = current.as_array()?.get(*idx)?;
            }
        }
    }
    Some(current)
}

fn parse_tail<'a>(mut s: &'a str, out: &mut Vec<Segment<'a>>) -> bool {
    while !s.is_empty() {
        if let Some(after_dot) = s.strip_prefix('.') {
            let end = after_dot
                .find(|c| c == '.' || c == '[')
                .unwrap_or(after_dot.len());
            if end == 0 {
                return false;
            }
            out.push(Segment::Key(&after_dot[..end]));
            s = &after_dot[end..];
        } else if let Some(after_bracket) = s.strip_prefix('[') {
            let close = match after_bracket.find(']') {
                Some(pos) => pos,
                None => return false,
            };
            let inner = after_bracket[..close].trim();
            if let Some(quoted) = inner
                .strip_prefix('"')
                .and_then(|q| q.strip_suffix('"'))
                .or_else(|| inner.strip_prefix('\'').and_then(|q| q.strip_suffix('\'')))
            {
                out.push(Segment::Key(quoted));
            } else if let Ok(idx) = inner.parse::<usize>() {
                out.push(Segment::Index(idx));
            } else {
                return false;
            }
            s = &after_bracket[close + 1..];
        } else {
            return false;
        }
    }
    true
}

pub(crate) fn value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        other => serde_json::to_string(other).ok(),
    }
}

pub(crate) fn is_empty_value(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(m) => m.is_empty(),
        Value::Bool(_) | Value::Number(_) => false,
    }
}
