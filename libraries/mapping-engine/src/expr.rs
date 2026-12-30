use std::collections::HashMap;
use serde_json::{Map, Value};

use crate::functions::{self, FnResult};
use crate::path::{is_empty_value, resolve, value_to_string};
use crate::{EvalContext, MappingError, MappingSpec};

#[derive(Debug, Clone)]
pub(crate) enum EvalValue {
    Value(Value),
    Omit,
}

impl EvalValue {
    pub(crate) fn into_value_or_null(self) -> Value {
        match self {
            EvalValue::Value(v) => v,
            EvalValue::Omit => Value::Null,
        }
    }
}

pub(crate) struct Evaluator<'a> {
    spec: &'a MappingSpec,
    input: &'a Value,
    ctx: &'a EvalContext,
}

impl<'a> Evaluator<'a> {
    pub(crate) fn new(spec: &'a MappingSpec, input: &'a Value, ctx: &'a EvalContext) -> Self {
        Self { spec, input, ctx }
    }

    pub(crate) fn eval(
        &self,
        expr: &Value,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        match expr {
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {
                Ok(EvalValue::Value(expr.clone()))
            }
            Value::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    if let EvalValue::Value(v) = self.eval(item, scope)? {
                        out.push(v);
                    }
                }
                Ok(EvalValue::Value(Value::Array(out)))
            }
            Value::Object(map) => {
                if map.contains_key("$get") {
                    self.eval_get(map, scope)
                } else if map.contains_key("$template") {
                    self.eval_template(map, scope)
                } else if map.contains_key("$join") {
                    self.eval_join(map, scope)
                } else if map.contains_key("$map") {
                    self.eval_map(map, scope)
                } else if map.contains_key("$each") {
                    self.eval_each(map, scope)
                } else if map.contains_key("$concat") {
                    self.eval_concat(map, scope)
                } else if map.contains_key("$cond") {
                    self.eval_cond(map, scope)
                } else if map.contains_key("$obj") {
                    self.eval_obj(map, scope)
                } else if map.contains_key("$fn") {
                    self.eval_fn(map, scope)
                } else {
                    self.eval_plain_object(map, scope)
                }
            }
        }
    }

    fn eval_plain_object(
        &self,
        map: &Map<String, Value>,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let mut out = Map::with_capacity(map.len());
        for (k, v) in map {
            if let EvalValue::Value(ev) = self.eval(v, scope)? {
                out.insert(k.clone(), ev);
            }
        }
        Ok(EvalValue::Value(Value::Object(out)))
    }

    fn eval_get(
        &self,
        map: &Map<String, Value>,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let path = map
            .get("$get")
            .and_then(Value::as_str)
            .ok_or_else(|| MappingError::Eval("$get must be a path string".into()))?;
        let omit_if_null = bool_opt(map, "omit_if_null");
        let omit_if_empty = bool_opt(map, "omit_if_empty");

        let resolved = resolve(path, self.input, &self.ctx.vars, scope)
            .filter(|v| !v.is_null())
            .cloned();

        let val = match resolved {
            Some(v) => v,
            None => {
                if let Some(default_expr) = map.get("default") {
                    match self.eval(default_expr, scope)? {
                        EvalValue::Value(dv) => dv,
                        EvalValue::Omit => return Ok(EvalValue::Omit),
                    }
                } else if omit_if_null || omit_if_empty {
                    return Ok(EvalValue::Omit);
                } else {
                    return Ok(EvalValue::Value(Value::Null));
                }
            }
        };

        if omit_if_null && val.is_null() {
            return Ok(EvalValue::Omit);
        }
        if omit_if_empty && is_empty_value(&val) {
            return Ok(EvalValue::Omit);
        }

        Ok(EvalValue::Value(val))
    }

    fn eval_template(
        &self,
        map: &Map<String, Value>,
        scope: &HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let tmpl = map
            .get("$template")
            .and_then(Value::as_str)
            .ok_or_else(|| MappingError::Eval("$template must be a string".into()))?;
        let omit_if_empty = bool_opt(map, "omit_if_empty");

        let mut out = String::with_capacity(tmpl.len());
        let mut rest = tmpl;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after_open = &rest[open + 1..];
            if let Some(close) = after_open.find('}') {
                let placeholder = after_open[..close].trim();
                if let Some(val) = resolve(placeholder, self.input, &self.ctx.vars, scope) {
                    if let Some(s) = value_to_string(val) {
                        out.push_str(&s);
                    }
                }
                rest = &after_open[close + 1..];
            } else {
                out.push('{');
                out.push_str(after_open);
                rest = "";
                break;
            }
        }
        out.push_str(rest);

        if omit_if_empty && out.is_empty() {
            Ok(EvalValue::Omit)
        } else {
            Ok(EvalValue::Value(Value::String(out)))
        }
    }

    fn eval_join(
        &self,
        map: &Map<String, Value>,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let items = map
            .get("$join")
            .and_then(Value::as_array)
            .ok_or_else(|| MappingError::Eval("$join must be an array".into()))?;
        let sep = map.get("sep").and_then(Value::as_str).unwrap_or(" ");
        let omit_if_empty = bool_opt(map, "omit_if_empty");

        let mut parts = Vec::with_capacity(items.len());
        for item in items {
            let s_opt = if let Some(p) = item.as_str() {
                if p.starts_with('$') {
                    resolve(p, self.input, &self.ctx.vars, scope).and_then(value_to_string)
                } else {
                    Some(p.to_string())
                }
            } else {
                match self.eval(item, scope)? {
                    EvalValue::Value(v) => value_to_string(&v),
                    EvalValue::Omit => None,
                }
            };
            if let Some(s) = s_opt {
                if !s.is_empty() {
                    parts.push(s);
                }
            }
        }

        let joined = parts.join(sep);
        if omit_if_empty && joined.is_empty() {
            Ok(EvalValue::Omit)
        } else {
            Ok(EvalValue::Value(Value::String(joined)))
        }
    }

    fn eval_map(
        &self,
        map: &Map<String, Value>,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let table = map
            .get("table")
            .and_then(Value::as_str)
            .ok_or_else(|| MappingError::Eval("$map requires a string 'table' field".into()))?;
        let lowercase = bool_opt(map, "lowercase");
        let omit_if_unmapped = bool_opt(map, "omit_if_unmapped");

        let source_val = match map.get("$map") {
            Some(Value::String(p)) if p.starts_with('$') => {
                resolve(p, self.input, &self.ctx.vars, scope).cloned()
            }
            Some(expr) => match self.eval(expr, scope)? {
                EvalValue::Value(v) => Some(v),
                EvalValue::Omit => None,
            },
            None => return Err(MappingError::Eval("$map directive missing source".into())),
        };

        let key = source_val
            .as_ref()
            .and_then(value_to_string)
            .map(|k| if lowercase { k.to_lowercase() } else { k });

        let ctx_table = self.ctx.value_maps.get(table);
        let spec_table = self.spec.value_maps.get(table);

        let mapped = key
            .as_deref()
            .and_then(|k| {
                ctx_table
                    .and_then(|t| t.get(k))
                    .or_else(|| spec_table.and_then(|t| t.get(k)))
            })
            .or_else(|| {
                ctx_table
                    .and_then(|t| t.get("_default"))
                    .or_else(|| spec_table.and_then(|t| t.get("_default")))
            })
            .cloned();

        if let Some(v) = mapped {
            return Ok(EvalValue::Value(v));
        }

        if let Some(default_expr) = map.get("default") {
            return self.eval(default_expr, scope);
        }

        if omit_if_unmapped {
            Ok(EvalValue::Omit)
        } else {
            Ok(EvalValue::Value(Value::Null))
        }
    }

    fn eval_each(
        &self,
        map: &Map<String, Value>,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let path = map
            .get("$each")
            .and_then(Value::as_str)
            .ok_or_else(|| MappingError::Eval("$each must be a path string".into()))?;
        let template = map
            .get("template")
            .ok_or_else(|| MappingError::Eval("$each requires a 'template' field".into()))?;
        let as_name = map.get("as").and_then(Value::as_str).unwrap_or("item");
        let omit_if_empty = bool_opt(map, "omit_if_empty");
        let filter_non_empty = bool_opt(map, "filter_non_empty");
        let limit = map
            .get("limit")
            .and_then(Value::as_u64)
            .map(|n| n as usize);

        let items = match resolve(path, self.input, &self.ctx.vars, scope) {
            None | Some(Value::Null) => {
                return if omit_if_empty {
                    Ok(EvalValue::Omit)
                } else {
                    Ok(EvalValue::Value(Value::Array(Vec::new())))
                };
            }
            Some(Value::Array(arr)) => arr.clone(),
            Some(_) => {
                return Err(MappingError::Eval(format!(
                    "$each path '{path}' did not resolve to an array"
                )));
            }
        };

        let mut out = Vec::with_capacity(items.len());
        let prev_binding = scope.get(as_name).cloned();

        for item in items {
            if let Some(max) = limit {
                if out.len() >= max {
                    break;
                }
            }
            scope.insert(as_name.to_string(), item);
            if let EvalValue::Value(v) = self.eval(template, scope)? {
                if !filter_non_empty || !is_empty_value(&v) {
                    out.push(v);
                }
            }
        }

        match prev_binding {
            Some(prev) => {
                scope.insert(as_name.to_string(), prev);
            }
            None => {
                scope.remove(as_name);
            }
        }

        if omit_if_empty && out.is_empty() {
            Ok(EvalValue::Omit)
        } else {
            Ok(EvalValue::Value(Value::Array(out)))
        }
    }

    fn eval_concat(
        &self,
        map: &Map<String, Value>,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let items = map
            .get("$concat")
            .and_then(Value::as_array)
            .ok_or_else(|| MappingError::Eval("$concat must be an array".into()))?;
        let omit_if_empty = bool_opt(map, "omit_if_empty");

        let mut out = Vec::new();
        for item in items {
            match self.eval(item, scope)? {
                EvalValue::Omit | EvalValue::Value(Value::Null) => {}
                EvalValue::Value(Value::Array(arr)) => {
                    for elem in arr {
                        if !elem.is_null() {
                            out.push(elem);
                        }
                    }
                }
                EvalValue::Value(v) => out.push(v),
            }
        }

        if omit_if_empty && out.is_empty() {
            Ok(EvalValue::Omit)
        } else {
            Ok(EvalValue::Value(Value::Array(out)))
        }
    }

    fn eval_cond(
        &self,
        map: &Map<String, Value>,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let spec = map
            .get("$cond")
            .and_then(Value::as_object)
            .ok_or_else(|| MappingError::Eval("$cond must be an object".into()))?;
        let pred = spec
            .get("if")
            .ok_or_else(|| MappingError::Eval("$cond requires an 'if' predicate".into()))?;

        if self.eval_pred(pred, scope)? {
            match spec.get("then") {
                Some(then_expr) => self.eval(then_expr, scope),
                None => Ok(EvalValue::Omit),
            }
        } else {
            match spec.get("else") {
                Some(else_expr) => self.eval(else_expr, scope),
                None => Ok(EvalValue::Omit),
            }
        }
    }

    fn eval_pred(
        &self,
        pred: &Value,
        scope: &mut HashMap<String, Value>,
    ) -> Result<bool, MappingError> {
        let obj = pred
            .as_object()
            .ok_or_else(|| MappingError::Eval("predicate must be an object".into()))?;

        if let Some(p) = obj.get("present").and_then(Value::as_str) {
            return Ok(resolve(p, self.input, &self.ctx.vars, scope)
                .map(|v| !v.is_null())
                .unwrap_or(false));
        }
        if let Some(p) = obj.get("non_empty").and_then(Value::as_str) {
            return Ok(resolve(p, self.input, &self.ctx.vars, scope)
                .map(|v| !is_empty_value(v))
                .unwrap_or(false));
        }
        if let Some(p) = obj.get("truthy").and_then(Value::as_str) {
            return Ok(resolve(p, self.input, &self.ctx.vars, scope)
                .map(is_truthy)
                .unwrap_or(false));
        }
        if let Some(pair) = obj.get("eq").and_then(Value::as_array) {
            if pair.len() != 2 {
                return Err(MappingError::Eval("'eq' predicate requires [path, value]".into()));
            }
            let lhs = match &pair[0] {
                Value::String(p) if p.starts_with('$') => {
                    resolve(p, self.input, &self.ctx.vars, scope).cloned()
                }
                other => match self.eval(other, scope)? {
                    EvalValue::Value(v) => Some(v),
                    EvalValue::Omit => None,
                },
            };
            return Ok(lhs.as_ref() == Some(&pair[1]));
        }
        if let Some(inner) = obj.get("not") {
            return Ok(!self.eval_pred(inner, scope)?);
        }
        if let Some(list) = obj.get("any").and_then(Value::as_array) {
            for item in list {
                if self.eval_pred(item, scope)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        if let Some(list) = obj.get("all").and_then(Value::as_array) {
            for item in list {
                if !self.eval_pred(item, scope)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }

        Err(MappingError::Eval(format!("unknown predicate: {pred}")))
    }

    fn eval_obj(
        &self,
        map: &Map<String, Value>,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let inner = map
            .get("$obj")
            .and_then(Value::as_object)
            .ok_or_else(|| MappingError::Eval("$obj must be an object".into()))?;
        let omit_if_empty = bool_opt(map, "omit_if_empty");

        let mut out = Map::with_capacity(inner.len());
        for (k, v) in inner {
            if let EvalValue::Value(ev) = self.eval(v, scope)? {
                out.insert(k.clone(), ev);
            }
        }

        if omit_if_empty && out.is_empty() {
            Ok(EvalValue::Omit)
        } else {
            Ok(EvalValue::Value(Value::Object(out)))
        }
    }

    fn eval_fn(
        &self,
        map: &Map<String, Value>,
        scope: &mut HashMap<String, Value>,
    ) -> Result<EvalValue, MappingError> {
        let name = map
            .get("$fn")
            .and_then(Value::as_str)
            .ok_or_else(|| MappingError::Eval("$fn must be a function name string".into()))?;
        let omit_if_null = bool_opt(map, "omit_if_null");

        let mut eval_args = Map::new();
        if let Some(args_obj) = map.get("args").and_then(Value::as_object) {
            for (k, v) in args_obj {
                if let EvalValue::Value(ev) = self.eval(v, scope)? {
                    if !ev.is_null() {
                        eval_args.insert(k.clone(), ev);
                    }
                }
            }
        }

        let res = functions::call(name, &eval_args)?;
        match res {
            FnResult::Value(v) => Ok(EvalValue::Value(v)),
            FnResult::Omit => Ok(EvalValue::Omit),
            FnResult::Null => {
                if omit_if_null {
                    Ok(EvalValue::Omit)
                } else {
                    Ok(EvalValue::Value(Value::Null))
                }
            }
        }
    }
}

fn bool_opt(map: &Map<String, Value>, key: &str) -> bool {
    map.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn is_truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(m) => !m.is_empty(),
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Value::Null => false,
    }
}
