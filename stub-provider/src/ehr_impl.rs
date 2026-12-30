use async_trait::async_trait;
use edgbaston_core::{
    ClientError, ClientResponse, Details, Ehr, MatchedTerms, ScheduleId, StartRange,
    operation_outcome_success,
};
use fhir::r4b::resources as schema;
use mapping_engine::EvalContext;

use crate::demo_data::{
    CanonicalAppointmentSource, CanonicalHealthcareServiceSource, CanonicalOrganizationSource,
    CanonicalPatientSource, CanonicalPractitionerSource, CanonicalScheduleSource,
    CanonicalSlotSource, demo_appointments, demo_healthcare_services, demo_organization,
    demo_patient, demo_practitioner, demo_schedules, demo_slots, patient_matches_query,
};
use crate::stub::Stub;

#[async_trait]
impl Ehr for Stub {
    async fn status(
        &self,
        _ods: &str,
    ) -> Result<ClientResponse<schema::OperationOutcome>, ClientError> {
        Ok(ClientResponse {
            response: operation_outcome_success(
                &"Demo stub provider operational".to_string(),
                Some(&"stub".to_string()),
            ),
        })
    }

    async fn health_service(
        &self,
        _ods: &str,
        _start_range: StartRange,
    ) -> Result<ClientResponse<Vec<schema::HealthcareService>>, ClientError> {
        let pack = self.fhir_pack();
        let ctx = EvalContext::default();
        let items = demo_healthcare_services()
            .iter()
            .map(|hs| {
                fhir_mapper::build_healthcare_service_with_pack(
                    &CanonicalHealthcareServiceSource(hs),
                    pack,
                    &ctx,
                )
                .map_err(|e| ClientError::MappingError(e.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn organization(
        &self,
        ods: &str,
    ) -> Result<ClientResponse<schema::Organization>, ClientError> {
        let org = demo_organization(ods, self.organization_name.as_deref());
        let resource = fhir_mapper::build_organization_with_pack(
            &CanonicalOrganizationSource(&org),
            self.fhir_pack(),
            &EvalContext::default(),
        )
        .map_err(|e| ClientError::MappingError(e.to_string()))?;
        Ok(ClientResponse { response: resource })
    }

    async fn practioner(
        &self,
        _ods: &str,
        id: &str,
    ) -> Result<ClientResponse<schema::Practitioner>, ClientError> {
        let practitioner = demo_practitioner();
        if practitioner.id != id && practitioner.national_code.as_deref() != Some(id) {
            return Err(ClientError::MissingElementError(format!(
                "Practitioner '{id}' not found"
            )));
        }
        let resource = fhir_mapper::build_practitioner_with_pack(
            &CanonicalPractitionerSource(&practitioner),
            self.fhir_pack(),
            &EvalContext::default(),
        )
        .map_err(|e| ClientError::MappingError(e.to_string()))?;
        Ok(ClientResponse { response: resource })
    }

    async fn patient(
        &self,
        ods: &str,
        patient_id: &str,
        _details: Details,
    ) -> Result<ClientResponse<schema::Patient>, ClientError> {
        self.patient_nhs(ods, patient_id).await
    }

    async fn patient_nhs(
        &self,
        _ods: &str,
        patient_id: &str,
    ) -> Result<ClientResponse<schema::Patient>, ClientError> {
        let patient = demo_patient();
        if patient.nhs_number != patient_id && patient.id != patient_id {
            return Err(ClientError::MissingElementError(format!(
                "Patient '{patient_id}' not found"
            )));
        }
        let resource = fhir_mapper::build_patient_with_pack(
            &CanonicalPatientSource(&patient),
            self.fhir_pack(),
            &EvalContext::default(),
        )
        .map_err(|e| ClientError::MappingError(e.to_string()))?;
        Ok(ClientResponse { response: resource })
    }

    async fn patient_search(
        &self,
        _ods: &str,
        matched_terms: MatchedTerms,
    ) -> Result<ClientResponse<Vec<schema::Patient>>, ClientError> {
        let pack = self.fhir_pack();
        let ctx = EvalContext::default();
        let patients = [demo_patient()]
            .into_iter()
            .filter(|p| {
                matched_terms
                    .contains
                    .as_deref()
                    .is_none_or(|q| patient_matches_query(p, q))
            })
            .map(|p| {
                fhir_mapper::build_patient_with_pack(&CanonicalPatientSource(&p), pack, &ctx)
                    .map_err(|e| ClientError::MappingError(e.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: patients })
    }

    async fn patient_appointments(
        &self,
        _ods: &str,
        patient_id: &str,
        _start_range: StartRange,
    ) -> Result<ClientResponse<Vec<schema::Appointment>>, ClientError> {
        let patient = demo_patient();
        if patient.nhs_number != patient_id && patient.id != patient_id {
            return Err(ClientError::MissingElementError(format!(
                "Patient '{patient_id}' not found"
            )));
        }
        let pack = self.fhir_pack();
        let ctx = EvalContext::default();
        let items = demo_appointments()
            .iter()
            .map(|appt| {
                fhir_mapper::build_appointment_with_pack(
                    &CanonicalAppointmentSource(appt),
                    pack,
                    &ctx,
                )
                .map_err(|e| ClientError::MappingError(e.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn patient_appointment(
        &self,
        _ods: &str,
        patient_id: &str,
        id: &str,
    ) -> Result<ClientResponse<schema::Appointment>, ClientError> {
        let patient = demo_patient();
        if patient.nhs_number != patient_id && patient.id != patient_id {
            return Err(ClientError::MissingElementError(format!(
                "Patient '{patient_id}' not found"
            )));
        }
        let appointments = demo_appointments();
        let appt = appointments
            .iter()
            .find(|a| a.id == id || a.slot_id == id)
            .ok_or_else(|| {
                ClientError::MissingElementError(format!("Appointment '{id}' not found"))
            })?;
        let resource = fhir_mapper::build_appointment_with_pack(
            &CanonicalAppointmentSource(appt),
            self.fhir_pack(),
            &EvalContext::default(),
        )
        .map_err(|e| ClientError::MappingError(e.to_string()))?;
        Ok(ClientResponse { response: resource })
    }

    async fn schedule(
        &self,
        _ods: &str,
        _start_range: StartRange,
    ) -> Result<ClientResponse<Vec<schema::Schedule>>, ClientError> {
        let pack = self.fhir_pack();
        let ctx = EvalContext::default();
        let items = demo_schedules()
            .iter()
            .map(|s| {
                fhir_mapper::build_schedule_with_pack(&CanonicalScheduleSource(s), pack, &ctx)
                    .map_err(|e| ClientError::MappingError(e.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn slots(
        &self,
        _ods: &str,
        _schedule_id: ScheduleId,
    ) -> Result<ClientResponse<Vec<schema::Slot>>, ClientError> {
        let pack = self.fhir_pack();
        let ctx = EvalContext::default();
        let items = demo_slots()
            .iter()
            .map(|slot| {
                fhir_mapper::build_slot_with_pack(&CanonicalSlotSource(slot), pack, &ctx)
                    .map_err(|e| ClientError::MappingError(e.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn appointments(
        &self,
        _ods: &str,
    ) -> Result<ClientResponse<Vec<schema::Appointment>>, ClientError> {
        let pack = self.fhir_pack();
        let ctx = EvalContext::default();
        let items = demo_appointments()
            .iter()
            .map(|appt| {
                fhir_mapper::build_appointment_with_pack(
                    &CanonicalAppointmentSource(appt),
                    pack,
                    &ctx,
                )
                .map_err(|e| ClientError::MappingError(e.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ClientResponse { response: items })
    }

    async fn update_patient(
        &self,
        _ods: &str,
        patient_id: &str,
        obs: &[schema::Observation],
    ) -> Result<ClientResponse<schema::OperationOutcome>, ClientError> {
        Ok(ClientResponse {
            response: operation_outcome_success(
                &format!("Recorded {} observation(s) for patient {patient_id}", obs.len()),
                Some(&"stub".to_string()),
            ),
        })
    }

    async fn update_patient_attachment(
        &self,
        _ods: &str,
        patient_id: &str,
        docs: &[schema::DocumentReference],
    ) -> Result<ClientResponse<schema::OperationOutcome>, ClientError> {
        Ok(ClientResponse {
            response: operation_outcome_success(
                &format!("Recorded {} attachment(s) for patient {patient_id}", docs.len()),
                Some(&"stub".to_string()),
            ),
        })
    }

    async fn update_patient_appointment(
        &self,
        _ods: &str,
        patient_id: &str,
        apts: &[schema::Appointment],
    ) -> Result<ClientResponse<schema::OperationOutcome>, ClientError> {
        Ok(ClientResponse {
            response: operation_outcome_success(
                &format!("Updated {} appointment(s) for patient {patient_id}", apts.len()),
                Some(&"stub".to_string()),
            ),
        })
    }
}
