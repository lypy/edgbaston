use super::client_error::ClientError;
use super::client_response::ClientResponse;
use super::{Details, MatchedTerms, ScheduleId, StartRange};
use async_trait::async_trait;
use fhir::r4b::resources as schema;

#[async_trait]
pub trait Ehr: Send + Sync + std::fmt::Debug {
    async fn status(
        &self,
        ods: &str,
    ) -> std::result::Result<ClientResponse<schema::OperationOutcome>, ClientError>;

    async fn health_service(
        &self,
        ods: &str,
        start_range: StartRange,
    ) -> std::result::Result<ClientResponse<Vec<schema::HealthcareService>>, ClientError>;

    async fn appointments(
        &self,
        ods: &str,
    ) -> std::result::Result<ClientResponse<Vec<schema::Appointment>>, ClientError>;

    async fn schedule(
        &self,
        ods: &str,
        start_range: StartRange,
    ) -> std::result::Result<ClientResponse<Vec<schema::Schedule>>, ClientError>;

    async fn slots(
        &self,
        ods: &str,
        schedule_id: ScheduleId,
    ) -> std::result::Result<ClientResponse<Vec<schema::Slot>>, ClientError>;

    async fn organization(
        &self,
        ods: &str,
    ) -> std::result::Result<ClientResponse<schema::Organization>, ClientError>;

    async fn practioner(
        &self,
        ods: &str,
        id: &str,
    ) -> std::result::Result<ClientResponse<schema::Practitioner>, ClientError>;

    async fn patient(
        &self,
        ods: &str,
        patient_id: &str,
        details: Details,
    ) -> std::result::Result<ClientResponse<schema::Patient>, ClientError>;

    async fn patient_nhs(
        &self,
        ods: &str,
        patient_id: &str,
    ) -> std::result::Result<ClientResponse<schema::Patient>, ClientError>;

    async fn patient_search(
        &self,
        ods: &str,
        matched_terms: MatchedTerms,
    ) -> std::result::Result<ClientResponse<Vec<schema::Patient>>, ClientError>;

    async fn patient_appointments(
        &self,
        ods: &str,
        patient_id: &str,
        start_range: StartRange,
    ) -> std::result::Result<ClientResponse<Vec<schema::Appointment>>, ClientError>;

    async fn patient_appointment(
        &self,
        ods: &str,
        patient_id: &str,
        id: &str,
    ) -> std::result::Result<ClientResponse<schema::Appointment>, ClientError>;

    async fn update_patient(
        &self,
        ods: &str,
        patient_id: &str,
        obs: &[schema::Observation],
    ) -> std::result::Result<ClientResponse<schema::OperationOutcome>, ClientError>;

    async fn update_patient_attachment(
        &self,
        ods: &str,
        patient_id: &str,
        docs: &[schema::DocumentReference],
    ) -> std::result::Result<ClientResponse<schema::OperationOutcome>, ClientError>;

    async fn update_patient_appointment(
        &self,
        ods: &str,
        patient_id: &str,
        apts: &[schema::Appointment],
    ) -> std::result::Result<ClientResponse<schema::OperationOutcome>, ClientError>;
}
