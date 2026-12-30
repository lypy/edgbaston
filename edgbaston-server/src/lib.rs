use std::collections::HashMap;
use std::sync::Arc;

use edgbaston_core::{ClientError, ClientResponse, Ehr, OpenEhr, provider_req};
use fhir::r4b::resources::{self as schema, OperationOutcome, OperationOutcomeIssue};
use serde::Deserialize;
use serde_json::{Value, from_value, to_string_pretty};
use tide::{Request, Response, StatusCode, utils::After};
use tide_tracing::TraceMiddleware;
use tracing_subscriber::EnvFilter;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct MappingConfig {
    pub fhir_dir: Option<String>,
    pub fhir_overlay_dir: Option<String>,
    pub openehr_opt_dir: Option<String>,
    pub openehr_map_dir: Option<String>,
    pub openehr_overlay_dir: Option<String>,
}

type FhirFactory =
    dyn Fn(&toml::Value, Option<&MappingConfig>) -> Result<Box<dyn Ehr>, String> + Send + Sync;
type OpenEhrFactory =
    dyn Fn(&toml::Value, Option<&MappingConfig>) -> Result<Box<dyn OpenEhr>, String> + Send + Sync;

#[derive(Default)]
pub struct ProviderRegistry {
    fhir_factories: HashMap<String, Box<FhirFactory>>,
    openehr_factories: HashMap<String, Box<OpenEhrFactory>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_fhir<F>(&mut self, name: impl Into<String>, factory: F)
    where
        F: Fn(&toml::Value, Option<&MappingConfig>) -> Result<Box<dyn Ehr>, String>
            + Send
            + Sync
            + 'static,
    {
        self.fhir_factories
            .insert(name.into().to_lowercase(), Box::new(factory));
    }

    pub fn register_openehr<F>(&mut self, name: impl Into<String>, factory: F)
    where
        F: Fn(&toml::Value, Option<&MappingConfig>) -> Result<Box<dyn OpenEhr>, String>
            + Send
            + Sync
            + 'static,
    {
        self.openehr_factories
            .insert(name.into().to_lowercase(), Box::new(factory));
    }
}

#[derive(Debug)]
pub struct ServerState {
    pub mapping: HashMap<String, String>,
    pub providers: HashMap<String, Box<dyn Ehr>>,
    pub openehr_providers: HashMap<String, Box<dyn OpenEhr>>,
}

pub fn load_server_state(
    settings_name: &str,
    registry: &ProviderRegistry,
) -> anyhow::Result<(String, ServerState)> {
    let settings = config::Config::builder()
        .add_source(config::File::with_name(settings_name))
        .build()?;

    let listen_conf = settings.get_table("listen")?;
    let ip = listen_conf
        .get("ip")
        .ok_or_else(|| anyhow::anyhow!("missing listen.ip"))?
        .to_string();
    let port = listen_conf
        .get("port")
        .ok_or_else(|| anyhow::anyhow!("missing listen.port"))?
        .to_string();
    let listen_addr = format!("{ip}:{port}");

    let mut raw: HashMap<String, toml::Value> = settings.try_deserialize()?;

    let mapping_val = raw
        .remove("mapping")
        .ok_or_else(|| anyhow::anyhow!("missing [mapping] table"))?;
    let raw_mapping: HashMap<String, String> = mapping_val.try_into()?;
    let mapping: HashMap<String, String> = raw_mapping
        .into_iter()
        .map(|(k, v)| (k.to_lowercase(), v.to_lowercase()))
        .collect();

    let mapping_config: Option<MappingConfig> = match raw.remove("mapping_config") {
        Some(val) => Some(val.try_into()?),
        None => None,
    };

    raw.remove("listen");

    let mut providers: HashMap<String, Box<dyn Ehr>> = HashMap::new();
    let mut openehr_providers: HashMap<String, Box<dyn OpenEhr>> = HashMap::new();

    for (name, value) in raw {
        let key = name.to_lowercase();
        if let Some(factory) = registry.fhir_factories.get(&key) {
            let provider = factory(&value, mapping_config.as_ref()).map_err(anyhow::Error::msg)?;
            providers.insert(key.clone(), provider);
        }
        if let Some(factory) = registry.openehr_factories.get(&key) {
            let provider = factory(&value, mapping_config.as_ref()).map_err(anyhow::Error::msg)?;
            openehr_providers.insert(key, provider);
        }
    }

    Ok((
        listen_addr,
        ServerState {
            mapping,
            providers,
            openehr_providers,
        },
    ))
}

pub fn build_app(state: Arc<ServerState>) -> tide::Server<Arc<ServerState>> {
    let mut app = tide::with_state(state);

    app.with(TraceMiddleware::new());

    app.with(After(|mut res: Response| async {
        if let Some(error) = res.error() {
            let operation_res = OperationOutcome::builder()
                .issue(vec![Some(
                    OperationOutcomeIssue::builder()
                        .severity(fhir::r4b::codes::IssueSeverity::Error)
                        .code(fhir::r4b::codes::IssueType::Invalid)
                        .diagnostics(error.to_string())
                        .build()
                        .expect("Valid OperationOutcomeIssue components provided"),
                )])
                .build();

            if let Ok(operation) = operation_res {
                res.insert_header("content-type", "application/fhir+json");
                if let Ok(body) = to_string_pretty(&operation) {
                    res.set_body(body);
                }
            }
        }
        Ok(res)
    }));

    let prefix: &str = "/IM1/:ods/FHIR/R4";

    app.at(&format!("{prefix}/Status"))
        .get(|req: Request<Arc<ServerState>>| async move {
            provider_req!(req.state(), req.param("ods"), status)
        });

    app.at(&format!("{prefix}/HealthcareService"))
        .get(|req: Request<Arc<ServerState>>| async move {
            provider_req!(req.state(), req.param("ods"), health_service, req.query()?)
        });

    app.at(&format!("{prefix}/Schedule"))
        .get(|req: Request<Arc<ServerState>>| async move {
            provider_req!(req.state(), req.param("ods"), schedule, req.query()?)
        });

    app.at(&format!("{prefix}/Appointment"))
        .get(|req: Request<Arc<ServerState>>| async move {
            provider_req!(req.state(), req.param("ods"), appointments)
        });

    app.at(&format!("{prefix}/Practitioner/:id"))
        .get(|req: Request<Arc<ServerState>>| async move {
            provider_req!(req.state(), req.param("ods"), practioner, req.param("id")?)
        });

    app.at(&format!("{prefix}/Organization"))
        .get(|req: Request<Arc<ServerState>>| async move {
            provider_req!(req.state(), req.param("ods"), organization)
        });

    app.at(&format!("{prefix}/Slot"))
        .get(|req: Request<Arc<ServerState>>| async move {
            provider_req!(req.state(), req.param("ods"), slots, req.query()?)
        });

    let patient_base = format!("{prefix}/Patient");
    app.at(&patient_base)
        .get(|req: Request<Arc<ServerState>>| async move {
            provider_req!(req.state(), req.param("ods"), patient_search, req.query()?)
        });

    let patient_prefix = format!("{prefix}/Patient/:nhsnumber");
    app.at(&patient_prefix)
        .get(|req: Request<Arc<ServerState>>| async move {
            provider_req!(
                req.state(),
                req.param("ods"),
                patient,
                req.param("nhsnumber")?,
                req.query()?
            )
        });

    app.at(&format!("{patient_prefix}/Appointment")).get(
        |req: Request<Arc<ServerState>>| async move {
            provider_req!(
                req.state(),
                req.param("ods"),
                patient_appointments,
                req.param("nhsnumber")?,
                req.query()?
            )
        },
    );

    app.at(&format!("{patient_prefix}/Appointment/:id")).get(
        |req: Request<Arc<ServerState>>| async move {
            provider_req!(
                req.state(),
                req.param("ods"),
                patient_appointment,
                req.param("nhsnumber")?,
                req.param("id")?
            )
        },
    );

    app.at(&format!("{patient_prefix}/Appointment")).patch(
        |mut req: Request<Arc<ServerState>>| async move {
            let body: Value = req.body_json().await?;
            let items: Vec<schema::Appointment> = patch_values(&body)?
                .into_iter()
                .map(|(_, _, _, o)| o)
                .collect();

            provider_req!(
                req.state(),
                req.param("ods"),
                update_patient_appointment,
                req.param("nhsnumber")?,
                &items
            )
        },
    );

    app.at(&patient_prefix)
        .patch(|mut req: Request<Arc<ServerState>>| async move {
            let body: Value = req.body_json().await?;
            let items: Vec<schema::Observation> = patch_values(&body)?
                .into_iter()
                .map(|(_, _, _, o)| o)
                .collect();

            provider_req!(
                req.state(),
                req.param("ods"),
                update_patient,
                req.param("nhsnumber")?,
                &items
            )
        });

    app.at(&format!("{prefix}PatientAttachment/:nhsnumber"))
        .patch(|mut req: Request<Arc<ServerState>>| async move {
            let body: Value = req.body_json().await?;
            let items: Vec<schema::DocumentReference> = patch_values(&body)?
                .into_iter()
                .map(|(_, _, _, o)| o)
                .collect();

            provider_req!(
                req.state(),
                req.param("ods"),
                update_patient_attachment,
                req.param("nhsnumber")?,
                &items
            )
        });

    let openehr_prefix: &str = "/IM1/:ods/openEHR/v1";

    app.at(&format!("{openehr_prefix}/Template"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let res = async {
                let ods_code = req.param("ods")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider.templates().await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app.at(&format!("{openehr_prefix}/Organization"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let res = async {
                let ods_code = req.param("ods")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider.organization(ods_code).await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app.at(&format!("{openehr_prefix}/Practitioner/:id"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let res = async {
                let ods_code = req.param("ods")?;
                let id = req.param("id")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider.practitioner(ods_code, id).await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app.at(&format!("{openehr_prefix}/HealthcareService"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let query = req.query()?;
            let res = async {
                let ods_code = req.param("ods")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider.health_service(ods_code, query).await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app.at(&format!("{openehr_prefix}/Schedule"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let query = req.query()?;
            let res = async {
                let ods_code = req.param("ods")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider.schedule(ods_code, query).await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app.at(&format!("{openehr_prefix}/Slot"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let query = req.query()?;
            let res = async {
                let ods_code = req.param("ods")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider.slots(ods_code, query).await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app.at(&format!("{openehr_prefix}/Appointment"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let res = async {
                let ods_code = req.param("ods")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider.appointments(ods_code).await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app.at(&format!("{openehr_prefix}/Patient"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let query = req.query()?;
            let res = async {
                let ods_code = req.param("ods")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider.patient_search(ods_code, query).await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app.at(&format!("{openehr_prefix}/Patient/:nhsnumber"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let query = req.query()?;
            let res = async {
                let ods_code = req.param("ods")?;
                let nhsnumber = req.param("nhsnumber")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider.patient(ods_code, nhsnumber, query).await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app.at(&format!("{openehr_prefix}/Patient/:nhsnumber/Appointment"))
        .get(|req: Request<Arc<ServerState>>| async move {
            let query = req.query()?;
            let res = async {
                let ods_code = req.param("ods")?;
                let nhsnumber = req.param("nhsnumber")?;
                let provider = lookup_openehr_provider(req.state(), ods_code)?;
                provider
                    .patient_appointments(ods_code, nhsnumber, query)
                    .await
            }
            .await;
            Ok(openehr_http_response(res))
        });

    app
}

pub async fn run_from_settings(
    settings_name: &str,
    registry: ProviderRegistry,
) -> tide::Result<()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .try_init();

    let (listen_addr, state) = load_server_state(settings_name, &registry)?;
    let app = build_app(Arc::new(state));
    app.listen(listen_addr).await?;
    Ok(())
}

pub fn lookup_openehr_provider<'a>(
    state: &'a ServerState,
    ods_code: &str,
) -> std::result::Result<&'a dyn OpenEhr, ClientError> {
    let provider_name = state
        .mapping
        .get(&ods_code.to_lowercase())
        .ok_or_else(|| {
            ClientError::MappingError(format!("ODS code '{}' not in mapping", ods_code))
        })?;

    state
        .openehr_providers
        .get(provider_name)
        .map(AsRef::as_ref)
        .ok_or_else(|| {
            ClientError::MappingError(format!(
                "OpenEHR provider '{}' not configured",
                provider_name
            ))
        })
}

pub fn openehr_http_response<T: serde::Serialize>(
    resp: std::result::Result<ClientResponse<T>, ClientError>,
) -> Response {
    match resp {
        Ok(r) => {
            let body = to_string_pretty(&r.response).unwrap_or_else(|_| "{}".to_string());
            Response::builder(200)
                .body(body)
                .header("content-type", "application/json")
                .build()
        }
        Err(error) => {
            let status = error_status(&error);
            let mut res = Response::builder(status)
                .header("content-type", "application/json")
                .build();
            res.set_error(error);
            res
        }
    }
}

pub fn http_response<T: serde::Serialize>(
    resp: std::result::Result<ClientResponse<T>, ClientError>,
) -> Response {
    match resp {
        Ok(r) => {
            let body = to_string_pretty(&r.response).unwrap_or_else(|_| "{}".to_string());
            Response::builder(200)
                .body(body)
                .header("content-type", "application/fhir+json")
                .build()
        }
        Err(error) => {
            let status = error_status(&error);
            let mut res = Response::builder(status)
                .header("content-type", "application/fhir+json")
                .build();
            res.set_error(error);
            res
        }
    }
}

fn error_status(error: &ClientError) -> StatusCode {
    match error {
        ClientError::ConnectionIoError(_) | ClientError::ConnectionRequestError(_) => {
            StatusCode::BadRequest
        }
        ClientError::MissingElementError(_) | ClientError::MappingError(_) => StatusCode::NotFound,
        _ => StatusCode::InternalServerError,
    }
}

pub fn patch_values<T: for<'de> serde::Deserialize<'de>>(
    body: &Value,
) -> std::result::Result<Vec<(&str, &str, &str, T)>, ClientError> {
    let patches = body["patches"]
        .as_array()
        .ok_or_else(|| ClientError::MappingError("missing patches block".to_string()))?;

    let mut items = vec![];

    for patch in patches {
        let op = patch["op"]
            .as_str()
            .ok_or_else(|| ClientError::MappingError("op not found".to_string()))?;
        let path = patch["path"]
            .as_str()
            .ok_or_else(|| ClientError::MappingError("path not found".to_string()))?;
        let (resource, resource_id) = path[1..]
            .split_once('/')
            .ok_or_else(|| ClientError::MappingError("incorrect resource format".to_string()))?;

        let mut value = patch["value"].clone();
        if resource.eq_ignore_ascii_case("appointment")
            && let Some(obj) = value.as_object_mut()
            && !obj.contains_key("participant")
        {
            obj.insert(
                "participant".to_string(),
                serde_json::json!([{"status": "accepted"}]),
            );
        }

        items.push((op, resource, resource_id, from_value(value)?));
    }

    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_values_injects_default_appointment_participant() {
        let body = serde_json::json!({
            "patches": [{
                "op": "replace",
                "path": "/Appointment/123",
                "value": {
                    "resourceType": "Appointment",
                    "status": "cancelled"
                }
            }]
        });

        let items: Vec<(&str, &str, &str, schema::Appointment)> = patch_values(&body).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].0, "replace");
        assert_eq!(items[0].1, "Appointment");
        assert_eq!(items[0].2, "123");
        assert_eq!(items[0].3.participant.len(), 1);
    }

    #[test]
    fn registry_lowercases_provider_names() {
        let mut reg = ProviderRegistry::new();
        reg.register_fhir("Demo", |_val, _cfg| Err("stub".into()));
        reg.register_openehr("Demo", |_val, _cfg| Err("stub".into()));
        assert!(reg.fhir_factories.contains_key("demo"));
        assert!(reg.openehr_factories.contains_key("demo"));
    }

    #[test]
    fn load_server_state_lowercases_mapping_keys_and_parses_mapping_config() {
        let dir = std::env::temp_dir().join(format!(
            "edgbaston_server_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.toml");
        std::fs::write(
            &path,
            r#"
[listen]
ip = "127.0.0.1"
port = "8080"

[mapping]
DEMO = "MockProvider"

[mockprovider]
flag = true

[unknown_section]
ignored = 1

[mapping_config]
fhir_overlay_dir = "examples/overlays"
"#,
        )
        .unwrap();

        let captured = Arc::new(std::sync::Mutex::new(None::<Option<String>>));
        let captured_clone = Arc::clone(&captured);
        let mut reg = ProviderRegistry::new();
        reg.register_fhir("mockprovider", move |_val, cfg| {
            *captured_clone.lock().unwrap() =
                Some(cfg.and_then(|c| c.fhir_overlay_dir.clone()));
            Err("intentional stop".into())
        });

        let settings_base = dir.join("settings");
        let err = load_server_state(settings_base.to_str().unwrap(), &reg)
            .unwrap_err()
            .to_string();
        assert!(err.contains("intentional stop"), "unexpected error: {err}");
        assert_eq!(
            *captured.lock().unwrap(),
            Some(Some("examples/overlays".to_string()))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
