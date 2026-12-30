use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use chrono::Utc;
use mapping_engine::MappingPack;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use thiserror::Error;

pub use mapping_engine::EvalContext;

const EMBEDDED_OPTS: &[(&str, &str)] = &[
    (
        "edgbaston.gp_patient.v1",
        include_str!("../../../examples/mappings/openehr/opt/gp_patient.v1.opt.json"),
    ),
    (
        "edgbaston.gp_appointment.v1",
        include_str!("../../../examples/mappings/openehr/opt/gp_appointment.v1.opt.json"),
    ),
    (
        "edgbaston.gp_schedule.v1",
        include_str!("../../../examples/mappings/openehr/opt/gp_schedule.v1.opt.json"),
    ),
    (
        "edgbaston.gp_slot.v1",
        include_str!("../../../examples/mappings/openehr/opt/gp_slot.v1.opt.json"),
    ),
    (
        "edgbaston.gp_organization.v1",
        include_str!("../../../examples/mappings/openehr/opt/gp_organization.v1.opt.json"),
    ),
    (
        "edgbaston.gp_practitioner.v1",
        include_str!("../../../examples/mappings/openehr/opt/gp_practitioner.v1.opt.json"),
    ),
    (
        "edgbaston.gp_healthcare_service.v1",
        include_str!("../../../examples/mappings/openehr/opt/gp_healthcare_service.v1.opt.json"),
    ),
];

const EMBEDDED_MAPS: &[(&str, &str)] = &[
    (
        "patient",
        include_str!("../../../examples/mappings/openehr/maps/patient.json"),
    ),
    (
        "appointment",
        include_str!("../../../examples/mappings/openehr/maps/appointment.json"),
    ),
    (
        "schedule",
        include_str!("../../../examples/mappings/openehr/maps/schedule.json"),
    ),
    (
        "slot",
        include_str!("../../../examples/mappings/openehr/maps/slot.json"),
    ),
    (
        "organization",
        include_str!("../../../examples/mappings/openehr/maps/organization.json"),
    ),
    (
        "practitioner",
        include_str!("../../../examples/mappings/openehr/maps/practitioner.json"),
    ),
    (
        "healthcare_service",
        include_str!("../../../examples/mappings/openehr/maps/healthcare_service.json"),
    ),
];

#[derive(Debug, Error)]
pub enum OpenEhrMapperError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Mapping error: {0}")]
    Mapping(#[from] mapping_engine::MappingError),
    #[error("Operational template not found for resource: {0}")]
    TemplateNotFound(String),
    #[error("Unsupported openEHR RM data value type: {0}")]
    UnsupportedRmType(String),
    #[error("Expected flat-path mapping output to be a JSON object for resource: {0}")]
    InvalidMapOutput(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OptCode {
    pub value: String,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OptField {
    pub path: String,
    pub node_id: String,
    pub name: String,
    pub rm_type: String,
    #[serde(default)]
    pub terminology: Option<String>,
    #[serde(default)]
    pub codes: HashMap<String, String>,
    #[serde(default)]
    pub issuer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OptCluster {
    pub path: String,
    pub node_id: String,
    pub name: String,
    pub archetype_node_id: String,
    #[serde(default)]
    pub fields: Vec<OptField>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OptEntry {
    pub rm_type: String,
    pub archetype_id: String,
    pub node_id: String,
    pub name: String,
    #[serde(default = "default_data_node_id")]
    pub data_archetype_node_id: String,
    #[serde(default = "default_data_name")]
    pub data_name: String,
    #[serde(default)]
    pub fields: Vec<OptField>,
    #[serde(default)]
    pub clusters: Vec<OptCluster>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperationalTemplate {
    pub template_id: String,
    pub adl_version: String,
    pub rm_version: String,
    pub archetype_id: String,
    pub concept: String,
    pub language: String,
    pub territory: String,
    pub category: OptCode,
    pub setting: OptCode,
    pub entries: Vec<OptEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TemplateSummary {
    pub template_id: String,
    pub adl_version: String,
    pub rm_version: String,
    pub archetype_id: String,
    pub concept: String,
    pub resource_name: String,
}

#[derive(Debug, Clone)]
pub struct OptRegistry {
    templates: BTreeMap<String, OperationalTemplate>,
    maps: MappingPack,
}

impl OptRegistry {

    pub fn default_demo_registry() -> &'static Self {
        static DEMO: OnceLock<OptRegistry> = OnceLock::new();
        DEMO.get_or_init(|| {
            Self::from_embedded(EMBEDDED_OPTS, EMBEDDED_MAPS)
                .expect("embedded demo openEHR OPT registry must be valid")
        })
    }

    pub fn from_dirs(
        opt_dir: impl AsRef<Path>,
        map_dir: impl AsRef<Path>,
    ) -> Result<Self, OpenEhrMapperError> {
        let mut templates = BTreeMap::new();
        let mut paths = Vec::new();

        for entry in fs::read_dir(opt_dir.as_ref())? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
                paths.push(path);
            }
        }
        paths.sort();

        for file_path in paths {
            let content = fs::read_to_string(&file_path)?;
            let opt: OperationalTemplate = serde_json::from_str(&content)?;
            let file_name = file_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&opt.template_id);
            let resource_name = resource_name_from_template(file_name);
            templates.insert(resource_name, opt);
        }

        let maps = MappingPack::from_dir(map_dir)?;
        Ok(Self { templates, maps })
    }

    pub fn from_embedded(
        opt_entries: &[(&str, &str)],
        map_entries: &[(&str, &str)],
    ) -> Result<Self, OpenEhrMapperError> {
        let mut templates = BTreeMap::new();
        for &(key, json_str) in opt_entries {
            let opt: OperationalTemplate = serde_json::from_str(json_str)?;
            let resource_name = resource_name_from_template(key);
            templates.insert(resource_name, opt);
        }
        let maps = MappingPack::from_embedded(map_entries)?;
        Ok(Self { templates, maps })
    }

    pub fn apply_overlay_dir(&mut self, dir: impl AsRef<Path>) -> Result<(), OpenEhrMapperError> {
        self.maps.apply_overlay_dir(dir)?;
        Ok(())
    }

    pub fn list_templates(&self) -> Vec<TemplateSummary> {
        self.templates
            .iter()
            .map(|(resource_name, opt)| TemplateSummary {
                template_id: opt.template_id.clone(),
                adl_version: opt.adl_version.clone(),
                rm_version: opt.rm_version.clone(),
                archetype_id: opt.archetype_id.clone(),
                concept: opt.concept.clone(),
                resource_name: resource_name.clone(),
            })
            .collect()
    }

    pub fn get_template(
        &self,
        resource_name: &str,
    ) -> Result<&OperationalTemplate, OpenEhrMapperError> {
        self.templates
            .get(resource_name)
            .ok_or_else(|| OpenEhrMapperError::TemplateNotFound(resource_name.to_string()))
    }

    pub fn build_composition(
        &self,
        resource_name: &str,
        canonical_input: &Value,
        ctx: &EvalContext,
    ) -> Result<Value, OpenEhrMapperError> {
        let opt = self.get_template(resource_name)?;

        let flat_value = self.maps.evaluate(resource_name, canonical_input, ctx)?;
        let flat_map = flat_value
            .as_object()
            .ok_or_else(|| OpenEhrMapperError::InvalidMapOutput(resource_name.to_string()))?;

        let composer_name = ctx
            .vars
            .get("composer_name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("edgbaston");

        let mut comp = Map::new();
        comp.insert("_type".to_string(), json!("COMPOSITION"));
        comp.insert("archetype_node_id".to_string(), json!(opt.archetype_id));
        comp.insert("name".to_string(), dv_text(&opt.concept));
        comp.insert(
            "archetype_details".to_string(),
            json!({
                "_type": "ARCHETYPED",
                "archetype_id": {
                    "_type": "ARCHETYPE_ID",
                    "value": opt.archetype_id,
                },
                "template_id": {
                    "_type": "TEMPLATE_ID",
                    "value": opt.template_id,
                },
                "rm_version": opt.rm_version,
            }),
        );
        comp.insert("language".to_string(), code_phrase("ISO_639-1", &opt.language));
        comp.insert(
            "territory".to_string(),
            code_phrase("ISO_3166-1", &opt.territory),
        );
        comp.insert(
            "category".to_string(),
            dv_coded_text(&opt.category.value, "openehr", &opt.category.code),
        );
        comp.insert(
            "composer".to_string(),
            json!({
                "_type": "PARTY_IDENTIFIED",
                "name": composer_name,
            }),
        );

        if opt.category.code == "433" {
            let start_time = resolve_context_start_time(resource_name, flat_map, ctx);
            comp.insert(
                "context".to_string(),
                json!({
                    "_type": "EVENT_CONTEXT",
                    "start_time": {
                        "_type": "DV_DATE_TIME",
                        "value": start_time,
                    },
                    "setting": dv_coded_text(&opt.setting.value, "openehr", &opt.setting.code),
                }),
            );
        }

        let mut content = Vec::new();
        for entry in &opt.entries {
            let entry_obj = build_entry(opt, entry, flat_map)?;
            content.push(entry_obj);
        }

        if !content.is_empty() {
            comp.insert("content".to_string(), Value::Array(content));
        }

        Ok(Value::Object(comp))
    }
}

fn default_data_node_id() -> String {
    "at0001".to_string()
}

fn default_data_name() -> String {
    "Tree".to_string()
}

fn resource_name_from_template(stem_or_id: &str) -> String {
    let mut s = stem_or_id;
    if let Some(stripped) = s.strip_suffix(".opt.json") {
        s = stripped;
    } else if let Some(stripped) = s.strip_suffix(".json") {
        s = stripped;
    }
    if let Some(stripped) = s.strip_prefix("edgbaston.") {
        s = stripped;
    }

    if let Some((base, ver)) = s.rsplit_once('.')
        && let Some(digits) = ver.strip_prefix('v')
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
    {
        s = base;
    }
    if let Some(stripped) = s.strip_prefix("gp_") {
        s = stripped;
    }
    s.to_string()
}

fn code_phrase(terminology: &str, code: &str) -> Value {
    json!({
        "_type": "CODE_PHRASE",
        "terminology_id": {
            "_type": "TERMINOLOGY_ID",
            "value": terminology,
        },
        "code_string": code,
    })
}

fn dv_text(value: &str) -> Value {
    json!({
        "_type": "DV_TEXT",
        "value": value,
    })
}

fn dv_coded_text(value: &str, terminology: &str, code: &str) -> Value {
    json!({
        "_type": "DV_CODED_TEXT",
        "value": value,
        "defining_code": code_phrase(terminology, code),
    })
}

fn resolve_context_start_time(
    resource_name: &str,
    flat_map: &Map<String, Value>,
    ctx: &EvalContext,
) -> String {
    let preferred_keys = [
        format!("{resource_name}/start_time"),
        format!("{resource_name}/date"),
    ];
    for key in &preferred_keys {
        if let Some(s) = flat_map
            .get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            return s.to_string();
        }
    }
    for (k, v) in flat_map {
        if (k.ends_with("/start_time") || k.ends_with("/date"))
            && v.as_str().is_some_and(|s| !s.is_empty())
        {
            return v.as_str().unwrap_or_default().to_string();
        }
    }
    if let Some(s) = ctx
        .vars
        .get("context_start_time")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        return s.to_string();
    }
    Utc::now().to_rfc3339()
}

fn build_entry(
    opt: &OperationalTemplate,
    entry: &OptEntry,
    flat_map: &Map<String, Value>,
) -> Result<Value, OpenEhrMapperError> {
    let mut items = Vec::new();

    for field in &entry.fields {
        if let Some(val) = flat_map.get(&field.path)
            && let Some(elem) = build_element(field, val)?
        {
            items.push(elem);
        }
    }

    for cluster in &entry.clusters {
        if let Some(Value::Array(rows)) = flat_map.get(&cluster.path) {
            for row in rows {
                let Some(row_obj) = row.as_object() else {
                    continue;
                };
                let mut cluster_items = Vec::new();
                for sub_field in &cluster.fields {
                    if let Some(val) = row_obj.get(&sub_field.path)
                        && let Some(elem) = build_element(sub_field, val)?
                    {
                        cluster_items.push(elem);
                    }
                }

                if !cluster_items.is_empty() {
                    items.push(json!({
                        "_type": "CLUSTER",
                        "archetype_node_id": cluster.archetype_node_id,
                        "name": dv_text(&cluster.name),
                        "items": cluster_items,
                    }));
                }
            }
        }
    }

    let mut data = Map::new();
    data.insert("_type".to_string(), json!("ITEM_TREE"));
    data.insert(
        "archetype_node_id".to_string(),
        json!(entry.data_archetype_node_id),
    );
    data.insert("name".to_string(), dv_text(&entry.data_name));
    if !items.is_empty() {
        data.insert("items".to_string(), Value::Array(items));
    }

    Ok(json!({
        "_type": "ADMIN_ENTRY",
        "archetype_node_id": entry.archetype_id,
        "name": dv_text(&entry.name),
        "language": code_phrase("ISO_639-1", &opt.language),
        "encoding": code_phrase("IANA_character-sets", "UTF-8"),
        "subject": {
            "_type": "PARTY_SELF",
        },
        "data": Value::Object(data),
    }))
}

fn build_element(field: &OptField, raw: &Value) -> Result<Option<Value>, OpenEhrMapperError> {
    let Some(dv_value) = build_dv_value(field, raw)? else {
        return Ok(None);
    };
    Ok(Some(json!({
        "_type": "ELEMENT",
        "archetype_node_id": field.node_id,
        "name": dv_text(&field.name),
        "value": dv_value,
    })))
}

fn build_dv_value(field: &OptField, raw: &Value) -> Result<Option<Value>, OpenEhrMapperError> {
    if raw.is_null() {
        return Ok(None);
    }

    match field.rm_type.as_str() {
        "DV_TEXT" => {
            let text = value_to_non_empty_string(raw);
            Ok(text.map(|s| dv_text(&s)))
        }
        "DV_CODED_TEXT" => {
            let terminology = field.terminology.as_deref().unwrap_or("local");
            if let Some(obj) = raw.as_object() {
                let code = obj
                    .get("code")
                    .or_else(|| obj.get("code_string"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty());
                let Some(code) = code else {
                    return Ok(None);
                };
                let display = obj
                    .get("value")
                    .or_else(|| obj.get("display"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .or_else(|| field.codes.get(code).cloned())
                    .unwrap_or_else(|| code.to_string());
                return Ok(Some(dv_coded_text(&display, terminology, code)));
            }
            let Some(code) = value_to_non_empty_string(raw) else {
                return Ok(None);
            };
            let display = field
                .codes
                .get(&code)
                .cloned()
                .unwrap_or_else(|| code.clone());
            Ok(Some(dv_coded_text(&display, terminology, &code)))
        }
        "DV_DATE_TIME" => {
            let dt = value_to_non_empty_string(raw);
            Ok(dt.map(|s| {
                json!({
                    "_type": "DV_DATE_TIME",
                    "value": s,
                })
            }))
        }
        "DV_IDENTIFIER" => {
            let Some(id) = value_to_non_empty_string(raw) else {
                return Ok(None);
            };
            let mut obj = Map::new();
            obj.insert("_type".to_string(), json!("DV_IDENTIFIER"));
            obj.insert("id".to_string(), json!(id));
            if let Some(issuer) = field.issuer.as_deref().filter(|s| !s.is_empty()) {
                obj.insert("issuer".to_string(), json!(issuer));
            }
            Ok(Some(Value::Object(obj)))
        }
        "DV_COUNT" => {
            let magnitude = match raw {
                Value::Number(n) => n.as_i64().or_else(|| {
                    n.as_f64()
                        .filter(|f| f.is_finite())
                        .map(|f| f.round() as i64)
                }),
                Value::String(s) => {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        trimmed.parse::<i64>().ok().or_else(|| {
                            trimmed
                                .parse::<f64>()
                                .ok()
                                .filter(|f| f.is_finite())
                                .map(|f| f.round() as i64)
                        })
                    }
                }
                _ => None,
            };
            Ok(magnitude.map(|m| {
                json!({
                    "_type": "DV_COUNT",
                    "magnitude": m,
                })
            }))
        }
        "DV_BOOLEAN" => {
            let b = match raw {
                Value::Bool(b) => Some(*b),
                Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                    "true" | "1" | "yes" => Some(true),
                    "false" | "0" | "no" => Some(false),
                    _ => None,
                },
                _ => None,
            };
            Ok(b.map(|v| {
                json!({
                    "_type": "DV_BOOLEAN",
                    "value": v,
                })
            }))
        }
        other => Err(OpenEhrMapperError::UnsupportedRmType(other.to_string())),
    }
}

fn value_to_non_empty_string(raw: &Value) -> Option<String> {
    let s = match raw {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => return None,
    };
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn demo_mappings_dir() -> (PathBuf, PathBuf) {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/mappings/openehr");
        (base.join("opt"), base.join("maps"))
    }

    fn load_registry() -> OptRegistry {
        let (opt_dir, map_dir) = demo_mappings_dir();
        OptRegistry::from_dirs(&opt_dir, &map_dir).expect("load OPT registry")
    }

    fn find_element<'a>(comp: &'a Value, node_id: &str) -> Option<&'a Value> {
        let items = comp["content"][0]["data"]["items"].as_array()?;
        items
            .iter()
            .find(|item| item["_type"] == "ELEMENT" && item["archetype_node_id"] == node_id)
    }

    fn find_clusters<'a>(comp: &'a Value, archetype_node_id: &str) -> Vec<&'a Value> {
        comp["content"][0]["data"]["items"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter(|item| {
                        item["_type"] == "CLUSTER"
                            && item["archetype_node_id"] == archetype_node_id
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn assert_common_composition_invariants(
        comp: &Value,
        expected_template_id: &str,
        expected_cat: &str,
    ) {
        assert_eq!(comp["_type"], "COMPOSITION");
        assert!(comp["archetype_node_id"].is_string());
        assert_eq!(comp["name"]["_type"], "DV_TEXT");
        assert_eq!(comp["archetype_details"]["_type"], "ARCHETYPED");
        assert_eq!(comp["archetype_details"]["rm_version"], "1.1.0");
        assert_eq!(
            comp["archetype_details"]["template_id"]["value"],
            expected_template_id
        );
        assert_eq!(comp["language"]["code_string"], "en");
        assert_eq!(comp["territory"]["code_string"], "GB");
        assert_eq!(comp["category"]["defining_code"]["code_string"], expected_cat);
        assert_eq!(comp["composer"]["_type"], "PARTY_IDENTIFIED");
        if expected_cat == "433" {
            assert_eq!(comp["context"]["_type"], "EVENT_CONTEXT");
            assert_eq!(comp["context"]["start_time"]["_type"], "DV_DATE_TIME");
            assert!(
                comp["context"]["start_time"]["value"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty())
            );
            assert_eq!(
                comp["context"]["setting"]["defining_code"]["code_string"],
                "228"
            );
        } else {
            assert!(comp.get("context").is_none());
        }
        let content = comp["content"].as_array().expect("content array");
        assert!(!content.is_empty());
        assert_eq!(content[0]["_type"], "ADMIN_ENTRY");
        assert_eq!(content[0]["subject"]["_type"], "PARTY_SELF");
        assert_eq!(content[0]["data"]["_type"], "ITEM_TREE");
        if let Some(items) = content[0]["data"].get("items").and_then(Value::as_array) {
            for item in items {
                if item["_type"] == "CLUSTER" {
                    assert!(
                        item["items"].as_array().is_some_and(|a| !a.is_empty()),
                        "CLUSTER.items must satisfy minItems: 1"
                    );
                }
            }
        }
    }

    #[test]
    fn list_templates_returns_all_seven_sorted() {
        let reg = load_registry();
        let templates = reg.list_templates();
        assert_eq!(templates.len(), 7);
        let names: Vec<&str> = templates.iter().map(|t| t.resource_name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "appointment",
                "healthcare_service",
                "organization",
                "patient",
                "practitioner",
                "schedule",
                "slot",
            ]
        );
        for t in &templates {
            assert_eq!(t.adl_version, "1.4");
            assert_eq!(t.rm_version, "1.1.0");
            assert_eq!(t.template_id, format!("edgbaston.gp_{}.v1", t.resource_name));
        }
    }

    #[test]
    fn build_patient_composition_with_address_and_false_flag() {
        let reg = OptRegistry::default_demo_registry();
        let input = json!({
            "id": "1001",
            "nhs_number": "9990000001",
            "dob": "15/06/1985",
            "gender": "F",
            "family_name": "Doe",
            "first_names": "Jane",
            "calling_name": "Jane",
            "title": "Ms",
            "home_telephone": "020 7946 0000",
            "mobile": "07700 900123",
            "email": "jane.doe@example.org",
            "post_code": "SW1A 1AA",
            "city": "London",
            "address_lines": ["10 High Street", ""],
            "has_address": true,
            "registered_gp_id": null,
            "has_registered_gp_tag": false
        });
        let comp = reg
            .build_composition("patient", &input, &EvalContext::default())
            .expect("patient composition");
        assert_common_composition_invariants(&comp, "edgbaston.gp_patient.v1", "431");
        assert_eq!(find_element(&comp, "at0003").unwrap()["value"]["id"], "9990000001");
        assert_eq!(find_element(&comp, "at0003").unwrap()["value"]["issuer"], "NHS");
        assert_eq!(find_element(&comp, "at0004").unwrap()["value"]["value"], "1985-06-15");
        assert_eq!(
            find_element(&comp, "at0005").unwrap()["value"]["defining_code"]["code_string"],
            "female"
        );
        assert_eq!(
            find_element(&comp, "at0005").unwrap()["value"]["value"],
            "Female"
        );
        assert_eq!(find_element(&comp, "at0016").unwrap()["value"]["value"], true);

        assert!(find_element(&comp, "at0017").is_none());
        assert_eq!(find_element(&comp, "at0018").unwrap()["value"]["value"], false);
        let addr_clusters = find_clusters(&comp, "openEHR-EHR-CLUSTER.address.v1");
        assert_eq!(addr_clusters.len(), 1);
        assert_eq!(addr_clusters[0]["items"][0]["value"]["value"], "10 High Street");
    }

    #[test]
    fn build_appointment_composition_and_participants() {
        let reg = load_registry();
        let input = json!({
            "id": "401",
            "slot_id": "301",
            "session_db_id": "201",
            "date": "15/01/2026",
            "start_time": "09:30",
            "duration": "15",
            "session_name": "Morning Clinic",
            "reason": "Routine check",
            "status": "Booked",
            "slot_type_description": "Standard 15m",
            "participants": [
                { "reference": "Patient/1001", "display": "Jane Doe" },
                { "reference": "Practitioner/101", "display": null }
            ]
        });
        let comp = reg
            .build_composition("appointment", &input, &EvalContext::default())
            .expect("appointment composition");
        assert_common_composition_invariants(&comp, "edgbaston.gp_appointment.v1", "433");
        assert_eq!(find_element(&comp, "at0008").unwrap()["value"]["_type"], "DV_COUNT");
        assert_eq!(find_element(&comp, "at0008").unwrap()["value"]["magnitude"], 15);
        assert_eq!(
            find_element(&comp, "at0011").unwrap()["value"]["defining_code"]["code_string"],
            "booked"
        );
        let participants = find_clusters(&comp, "openEHR-EHR-CLUSTER.appointment_participant.v1");
        assert_eq!(participants.len(), 2);
        assert_eq!(participants[0]["items"].as_array().unwrap().len(), 2);
        assert_eq!(participants[1]["items"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn build_schedule_composition_handles_id_only_holder_and_zero_counts() {
        let reg = load_registry();
        let input = json!({
            "dbid": "201",
            "name": "Morning Clinic",
            "date": "15/01/2026",
            "start_time": "08:30",
            "end_time": "12:00",
            "site_id": "10",
            "slot_length": "10",
            "holders": [
                { "id": "101", "display": "" },
                { "id": "102", "display": "Dr Ada Lovelace" }
            ],
            "slot_types": [
                {
                    "type_id": "1",
                    "description": "Routine",
                    "total": "10",
                    "booked": "0",
                    "blocked": "1",
                    "embargoed": "0",
                    "available": "9"
                }
            ]
        });
        let comp = reg
            .build_composition("schedule", &input, &EvalContext::default())
            .expect("schedule composition");
        assert_common_composition_invariants(&comp, "edgbaston.gp_schedule.v1", "433");
        assert_eq!(
            comp["context"]["start_time"]["value"],
            "2026-01-15T08:30:00Z"
        );
        let holders = find_clusters(&comp, "openEHR-EHR-CLUSTER.person_name.v1");
        assert_eq!(holders.len(), 2);
        assert_eq!(holders[0]["items"].as_array().unwrap().len(), 1);
        assert_eq!(holders[1]["items"].as_array().unwrap().len(), 2);
        let slot_types = find_clusters(&comp, "openEHR-EHR-CLUSTER.slot_type_summary.v1");
        assert_eq!(slot_types.len(), 1);
        let booked = slot_types[0]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["archetype_node_id"] == "at0016")
            .expect("booked DV_COUNT");
        assert_eq!(booked["value"]["magnitude"], 0);
    }

    #[test]
    fn build_slot_organization_practitioner_healthcare_service() {
        let reg = load_registry();

        let slot = reg
            .build_composition(
                "slot",
                &json!({
                    "dbid": "301",
                    "ref_id": "r301",
                    "start_time": "09:00",
                    "slot_length": "15",
                    "status": "Slot Available",
                    "reason": "General",
                    "type_description": "GP Slot",
                    "notes": "Bring meds"
                }),
                &EvalContext::default(),
            )
            .expect("slot composition");
        assert_common_composition_invariants(&slot, "edgbaston.gp_slot.v1", "433");
        assert_eq!(slot["context"]["start_time"]["value"], "1970-01-01T09:00:00Z");
        assert_eq!(
            find_element(&slot, "at0007").unwrap()["value"]["defining_code"]["code_string"],
            "free"
        );

        let org = reg
            .build_composition(
                "organization",
                &json!({
                    "id": "10",
                    "name": "Demo GP Practice",
                    "national_code": "DEMO",
                    "telephone_1": "020 7946 0001",
                    "post_code": "SW1A 1AA",
                    "city": "London",
                    "address_lines": ["10 High Street"],
                    "has_address": true,
                    "sub_locations": [{ "id": "20", "name": "Branch" }]
                }),
                &EvalContext::default(),
            )
            .expect("organisation composition");
        assert_common_composition_invariants(&org, "edgbaston.gp_organization.v1", "431");
        assert_eq!(find_element(&org, "at0004").unwrap()["value"]["issuer"], "ODS");
        assert_eq!(find_clusters(&org, "openEHR-EHR-CLUSTER.organisation.v1").len(), 1);

        let prac = reg
            .build_composition(
                "practitioner",
                &json!({
                    "id": "101",
                    "family_name": "Lovelace",
                    "first_names": "Ada",
                    "title": "Dr",
                    "national_code": "SDS123"
                }),
                &EvalContext::default(),
            )
            .expect("practitioner composition");
        assert_common_composition_invariants(&prac, "edgbaston.gp_practitioner.v1", "431");
        assert_eq!(find_element(&prac, "at0006").unwrap()["value"]["value"], "Dr Ada Lovelace");
        assert_eq!(find_element(&prac, "at0007").unwrap()["value"]["issuer"], "SDS");

        let hs = reg
            .build_composition(
                "healthcare_service",
                &json!({
                    "id": "1",
                    "display": "GP Consultation",
                    "description": "Routine practice appointments",
                    "bookable": false
                }),
                &EvalContext::default(),
            )
            .expect("healthcare_service composition");
        assert_common_composition_invariants(&hs, "edgbaston.gp_healthcare_service.v1", "431");
        assert_eq!(find_element(&hs, "at0005").unwrap()["value"]["value"], false);
    }

    #[test]
    fn default_demo_registry_and_missing_template_error() {
        let reg = OptRegistry::default_demo_registry();
        assert_eq!(reg.list_templates().len(), 7);
        let err = reg
            .build_composition("nonexistent", &json!({}), &EvalContext::default())
            .unwrap_err();
        assert!(matches!(err, OpenEhrMapperError::TemplateNotFound(_)));
    }
}
