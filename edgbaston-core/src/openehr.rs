use super::client_error::ClientError;
use super::client_response::ClientResponse;
use super::{Details, MatchedTerms, ScheduleId, StartRange};
use async_trait::async_trait;
use serde_json::Value;

#[async_trait]
pub trait OpenEhr: Send + Sync + std::fmt::Debug {
    async fn templates(&self) -> Result<ClientResponse<Value>, ClientError>;

    async fn organization(&self, ods: &str) -> Result<ClientResponse<Value>, ClientError>;

    async fn practitioner(
        &self,
        ods: &str,
        id: &str,
    ) -> Result<ClientResponse<Value>, ClientError>;

    async fn health_service(
        &self,
        ods: &str,
        start_range: StartRange,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError>;

    async fn schedule(
        &self,
        ods: &str,
        start_range: StartRange,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError>;

    async fn slots(
        &self,
        ods: &str,
        schedule_id: ScheduleId,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError>;

    async fn appointments(&self, ods: &str) -> Result<ClientResponse<Vec<Value>>, ClientError>;

    async fn patient(
        &self,
        ods: &str,
        patient_id: &str,
        details: Details,
    ) -> Result<ClientResponse<Value>, ClientError>;

    async fn patient_search(
        &self,
        ods: &str,
        matched_terms: MatchedTerms,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError>;

    async fn patient_appointments(
        &self,
        ods: &str,
        patient_id: &str,
        start_range: StartRange,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError>;
}
