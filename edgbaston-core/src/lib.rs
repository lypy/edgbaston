mod client_error;
mod client_response;
mod ehr;
mod openehr;

pub use client_error::ClientError;
pub use client_response::ClientResponse;
pub use ehr::Ehr;
pub use openehr::OpenEhr;

use chrono::{NaiveDate, NaiveDateTime};
use fhir::r4b::resources as schema;
use serde::Deserialize;

#[macro_export]
macro_rules! provider_req {
    ($s:expr, $ods:expr, $func_name:ident $(, $opt:expr)*) => {
        Ok(http_response(
            async move {
                let ods_code = $ods?;

                let provider_name = $s.mapping.get(&ods_code.to_lowercase())
                    .ok_or_else(|| ClientError::MappingError(format!("ODS code '{}' not in mapping", ods_code)))?;

                let provider = $s.providers.get(provider_name)
                    .ok_or_else(|| ClientError::MappingError(format!("Provider '{}' not configured", provider_name)))?;

                provider.$func_name(ods_code, $($opt),*).await
            }
            .await
        ))
    }
}

#[macro_export]
macro_rules! openehr_req {
    ($s:expr, $ods:expr, $func_name:ident $(, $opt:expr)*) => {
        Ok(openehr_http_response(
            async move {
                let ods_code = $ods?;

                let provider_name = $s.mapping.get(&ods_code.to_lowercase())
                    .ok_or_else(|| ClientError::MappingError(format!("ODS code '{}' not in mapping", ods_code)))?;

                let provider = $s.openehr_providers.get(provider_name)
                    .ok_or_else(|| ClientError::MappingError(format!("OpenEHR provider '{}' not configured", provider_name)))?;

                provider.$func_name(ods_code, $($opt),*).await
            }
            .await
        ))
    }
}

pub fn operation_outcome_success(
    message: &String,
    uri: Option<&String>,
) -> schema::OperationOutcome {
    let mut json = serde_json::json!({
        "resourceType": "OperationOutcome",
        "id": "allok",
        "text": {
            "status": "additional",
            "div": format!("<div xmlns=\"http://www.w3.org/1999/xhtml\">{}</div>", message)
        },
        "issue": [
            {
                "severity": "information",
                "code": "informational",
                "details": {
                    "text": "All OK"
                }
            }
        ]
    });
    if let Some(uri) = uri {
        json["issue"][0]["expression"] = serde_json::json!([uri]);
    }
    serde_json::from_value(json).expect("static json payload is valid")
}

#[derive(Deserialize)]
pub struct StartRange {
    start: String,
    pub slot_type_id: Option<String>,
    pub schedule_id: Option<String>,
    pub app_site: Option<String>,
}

#[derive(Deserialize)]
pub struct ScheduleId {
    pub schedule_id: String,
}

#[derive(Deserialize)]
pub struct MatchedTerms {
    pub contains: Option<String>,
    pub start: Option<String>,
}

#[derive(Deserialize)]
pub struct Details {
    pub details: Option<String>,
}

impl StartRange {
    fn split_date(&self) -> std::result::Result<NaiveDate, ClientError> {
        if self.start.len() < 2 || !self.start.is_char_boundary(2) {
            return Err(ClientError::ApplicationError("Invalid date op".to_string()));
        }
        let (op, start) = self.start.split_at(2);
        let start = NaiveDate::parse_from_str(start, "%Y-%m-%d")?;
        if op == "lt" {
            Ok(start)
        } else if op == "le" {
            Ok(start
                .checked_add_days(chrono::Days::new(1))
                .ok_or(ClientError::ApplicationError("Invalid date bounds".into()))?)
        } else {
            Err(ClientError::ApplicationError("Invalid date op".to_string()))
        }
    }

    pub fn from_date(&self) -> std::result::Result<NaiveDateTime, ClientError> {
        let from_date = self
            .split_date()?
            .checked_sub_months(chrono::Months::new(3))
            .ok_or(ClientError::ApplicationError("Invalid date bounds".into()))?;
        Ok(from_date.into())
    }

    pub fn end_date(&self) -> std::result::Result<NaiveDateTime, ClientError> {
        Ok(self.split_date()?.into())
    }
}

impl MatchedTerms {
    fn split_date(&self) -> std::result::Result<NaiveDate, ClientError> {
        let split_start = self
            .start
            .as_ref()
            .ok_or_else(|| ClientError::ApplicationError("Missing date".to_string()))?;
        if split_start.len() < 2 || !split_start.is_char_boundary(2) {
            return Err(ClientError::ApplicationError("Invalid date op".to_string()));
        }
        let (op, start) = split_start.split_at(2);
        let start = NaiveDate::parse_from_str(start, "%Y-%m-%d")?;
        if op == "ge" {
            Ok(start)
        } else if op == "gt" {
            Ok(start
                .checked_add_days(chrono::Days::new(1))
                .ok_or(ClientError::ApplicationError("Invalid date bounds".into()))?)
        } else {
            Err(ClientError::ApplicationError("Invalid date op".to_string()))
        }
    }

    pub fn start_date(&self) -> std::result::Result<NaiveDateTime, ClientError> {
        let start_date = self.split_date()?;
        Ok(start_date.into())
    }
}
