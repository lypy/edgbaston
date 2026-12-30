use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

mod expr;
mod functions;
mod path;

#[derive(Debug, Error)]
pub enum MappingError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Mapping spec not found: {0}")]
    SpecNotFound(String),
    #[error("Mapping evaluation error: {0}")]
    Eval(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MappingSpec {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub value_maps: HashMap<String, HashMap<String, Value>>,
    pub root: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct OverlaySpec {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub replace: bool,
    #[serde(default)]
    pub value_maps: HashMap<String, HashMap<String, Value>>,
    #[serde(default, alias = "root_patch")]
    pub root: Option<Value>,
}

#[derive(Debug, Clone, Default)]
pub struct EvalContext {
    pub value_maps: HashMap<String, HashMap<String, Value>>,
    pub vars: HashMap<String, Value>,
}

#[derive(Debug, Clone, Default)]
pub struct MappingPack {
    specs: HashMap<String, MappingSpec>,
    aliases: HashMap<String, String>,
}

impl MappingPack {
    pub fn from_dir(dir: impl AsRef<Path>) -> Result<Self, MappingError> {
        let mut pack = Self::default();
        let mut paths = collect_json_files(dir.as_ref())?;
        paths.sort();

        for file_path in paths {
            let content = fs::read_to_string(&file_path)?;
            let spec: MappingSpec = serde_json::from_str(&content)?;
            let stem = file_path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(str::to_string);
            pack.insert_spec(spec, stem.as_deref());
        }

        Ok(pack)
    }

    pub fn from_embedded(entries: &[(&str, &str)]) -> Result<Self, MappingError> {
        let mut pack = Self::default();
        for &(alias, json_str) in entries {
            let spec: MappingSpec = serde_json::from_str(json_str)?;
            pack.insert_spec(spec, Some(alias));
        }
        Ok(pack)
    }

    pub fn apply_overlay_dir(&mut self, dir: impl AsRef<Path>) -> Result<(), MappingError> {
        let mut paths = collect_json_files(dir.as_ref())?;
        paths.sort();

        for file_path in paths {
            let content = fs::read_to_string(&file_path)?;
            let mut overlay: OverlaySpec = serde_json::from_str(&content)?;
            if overlay.name.is_empty() {
                if let Some(stem) = file_path.file_stem().and_then(|s| s.to_str()) {
                    overlay.name = stem.to_string();
                }
            }
            self.apply_overlay_spec(overlay);
        }

        Ok(())
    }

    pub fn apply_overlay_spec(&mut self, overlay: OverlaySpec) {
        let canonical_name = self
            .aliases
            .get(&overlay.name)
            .cloned()
            .unwrap_or_else(|| overlay.name.clone());

        if overlay.replace {
            let new_spec = MappingSpec {
                name: canonical_name.clone(),
                version: overlay.version.unwrap_or_default(),
                target: overlay.target.unwrap_or_default(),
                value_maps: overlay.value_maps,
                root: overlay.root.unwrap_or_else(|| Value::Object(Default::default())),
            };
            self.specs.insert(canonical_name.clone(), new_spec);
            self.aliases
                .entry(overlay.name)
                .or_insert(canonical_name);
            return;
        }

        if let Some(base) = self.specs.get_mut(&canonical_name) {
            if let Some(version) = overlay.version {
                base.version = version;
            }
            if let Some(target) = overlay.target {
                base.target = target;
            }
            for (table, entries) in overlay.value_maps {
                let target_table = base.value_maps.entry(table).or_default();
                for (k, v) in entries {
                    target_table.insert(k, v);
                }
            }
            if let Some(patch) = overlay.root {
                deep_merge(&mut base.root, patch);
            }
        } else if let Some(root) = overlay.root {
            let new_spec = MappingSpec {
                name: canonical_name.clone(),
                version: overlay.version.unwrap_or_default(),
                target: overlay.target.unwrap_or_default(),
                value_maps: overlay.value_maps,
                root,
            };
            self.specs.insert(canonical_name.clone(), new_spec);
            self.aliases
                .entry(overlay.name)
                .or_insert(canonical_name);
        }
    }

    pub fn get(&self, name: &str) -> Result<&MappingSpec, MappingError> {
        let key = self.aliases.get(name).map(String::as_str).unwrap_or(name);
        self.specs
            .get(key)
            .ok_or_else(|| MappingError::SpecNotFound(name.to_string()))
    }

    pub fn evaluate(
        &self,
        spec_name: &str,
        input: &Value,
        ctx: &EvalContext,
    ) -> Result<Value, MappingError> {
        let spec = self.get(spec_name)?;
        evaluate(spec, input, ctx)
    }

    fn insert_spec(&mut self, spec: MappingSpec, alias: Option<&str>) {
        let canonical = spec.name.clone();
        self.specs.insert(canonical.clone(), spec);
        if let Some(a) = alias {
            if a != canonical {
                self.aliases.insert(a.to_string(), canonical);
            }
        }
    }
}

pub fn evaluate(
    spec: &MappingSpec,
    input: &Value,
    ctx: &EvalContext,
) -> Result<Value, MappingError> {
    let evaluator = expr::Evaluator::new(spec, input, ctx);
    let mut scope = HashMap::new();
    Ok(evaluator.eval(&spec.root, &mut scope)?.into_value_or_null())
}

fn collect_json_files(dir: &Path) -> Result<Vec<std::path::PathBuf>, MappingError> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
            files.push(path);
        }
    }
    Ok(files)
}

fn is_directive(v: &Value) -> bool {
    const DIRECTIVES: &[&str] = &[
        "$get",
        "$template",
        "$join",
        "$map",
        "$each",
        "$concat",
        "$cond",
        "$obj",
        "$fn",
    ];
    match v {
        Value::Object(map) => DIRECTIVES.iter().any(|k| map.contains_key(*k)),
        _ => false,
    }
}

fn deep_merge(base: &mut Value, patch: Value) {
    match (base, patch) {
        (Value::Object(base_map), Value::Object(patch_map)) => {
            for (k, v) in patch_map {
                match base_map.get_mut(&k) {
                    Some(existing)
                        if existing.is_object()
                            && v.is_object()
                            && !is_directive(existing)
                            && !is_directive(&v) =>
                    {
                        deep_merge(existing, v);
                    }
                    _ => {
                        base_map.insert(k, v);
                    }
                }
            }
        }
        (slot, replacement) => {
            *slot = replacement;
        }
    }
}
