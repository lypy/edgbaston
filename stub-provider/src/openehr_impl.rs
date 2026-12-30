use async_trait::async_trait;
use canonical_model::ToCanonicalJson;
use edgbaston_core::{
    ClientError, ClientResponse, Details, MatchedTerms, OpenEhr, ScheduleId, StartRange,
};
use openehr_mapper::EvalContext;
use serde_json::Value;

use crate::demo_data::{
    demo_appointments, demo_healthcare_services, demo_organization, demo_patient,
    demo_practitioner, demo_schedules, demo_slots, patient_matches_query,
};
use crate::stub::Stub;

impl Stub {
    fn build_composition<T: ToCanonicalJson>(
        &self,
        resource_name: &str,
        canonical: &T,
    ) -> Result<Value, ClientError> {
        let json = canonical.to_json()?;
        self.openehr_registry()
            .build_composition(resource_name, &json, &EvalContext::default())
            .map_err(|e| ClientError::MappingError(e.to_string()))
    }
}

#[async_trait]
impl OpenEhr for Stub {
    async fn templates(&self) -> Result<ClientResponse<Value>, ClientError> {
        let summaries = self.openehr_registry().list_templates();
        Ok(ClientResponse {
            response: serde_json::to_value(summaries)?,
        })
    }

    async fn organization(&self, ods: &str) -> Result<ClientResponse<Value>, ClientError> {
        let org = demo_organization(ods, self.organization_name.as_deref());
        let comp = self.build_composition("organization", &org)?;
        Ok(ClientResponse { response: comp })
    }

    async fn practitioner(
        &self,
        _ods: &str,
        id: &str,
    ) -> Result<ClientResponse<Value>, ClientError> {
        let practitioner = demo_practitioner();
        if practitioner.id != id && practitioner.national_code.as_deref() != Some(id) {
            return Err(ClientError::MissingElementError(format!(
                "Practitioner '{id}' not found"
            )));
        }
        let comp = self.build_composition("practitioner", &practitioner)?;
        Ok(ClientResponse { response: comp })
    }

    async fn health_service(
        &self,
        _ods: &str,
        _start_range: StartRange,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError> {
        let items = demo_healthcare_services()
            .iter()
            .map(|hs| self.build_composition("healthcare_service", hs))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn schedule(
        &self,
        _ods: &str,
        _start_range: StartRange,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError> {
        let items = demo_schedules()
            .iter()
            .map(|s| self.build_composition("schedule", s))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn slots(
        &self,
        _ods: &str,
        _schedule_id: ScheduleId,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError> {
        let items = demo_slots()
            .iter()
            .map(|s| self.build_composition("slot", s))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn appointments(&self, _ods: &str) -> Result<ClientResponse<Vec<Value>>, ClientError> {
        let items = demo_appointments()
            .iter()
            .map(|a| self.build_composition("appointment", a))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn patient(
        &self,
        _ods: &str,
        patient_id: &str,
        _details: Details,
    ) -> Result<ClientResponse<Value>, ClientError> {
        let patient = demo_patient();
        if patient.nhs_number != patient_id && patient.id != patient_id {
            return Err(ClientError::MissingElementError(format!(
                "Patient '{patient_id}' not found"
            )));
        }
        let comp = self.build_composition("patient", &patient)?;
        Ok(ClientResponse { response: comp })
    }

    async fn patient_search(
        &self,
        _ods: &str,
        matched_terms: MatchedTerms,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError> {
        let items = [demo_patient()]
            .into_iter()
            .filter(|p| {
                matched_terms
                    .contains
                    .as_deref()
                    .is_none_or(|q| patient_matches_query(p, q))
            })
            .map(|p| self.build_composition("patient", &p))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn patient_appointments(
        &self,
        _ods: &str,
        patient_id: &str,
        _start_range: StartRange,
    ) -> Result<ClientResponse<Vec<Value>>, ClientError> {
        let patient = demo_patient();
        if patient.nhs_number != patient_id && patient.id != patient_id {
            return Err(ClientError::MissingElementError(format!(
                "Patient '{patient_id}' not found"
            )));
        }
        let items = demo_appointments()
            .iter()
            .map(|a| self.build_composition("appointment", a))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }
}
