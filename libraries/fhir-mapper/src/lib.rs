use std::path::Path;
use std::sync::OnceLock;

use canonical_model::{
    CanonicalAppointment, CanonicalHealthcareService, CanonicalHolder, CanonicalOrganization,
    CanonicalParticipant, CanonicalPatient, CanonicalPractitioner, CanonicalSchedule,
    CanonicalScheduleSlotType, CanonicalSlot, CanonicalSubLocation, ToCanonicalJson,
};
use fhir::r4b::resources as schema;
use mapping_engine::{EvalContext, MappingError, MappingPack};
use serde::de::DeserializeOwned;
use thiserror::Error;

pub mod date_utils;

pub use mapping_engine;

#[derive(Error, Debug)]
pub enum FhirMapperError {
    #[error("Missing required field: `{0}`")]
    MissingField(String),
    #[error("Value conversion failed: `{0}`")]
    ConversionError(String),
    #[error("Mapping engine error: {0}")]
    MappingEngine(#[from] MappingError),
}

impl From<String> for FhirMapperError {
    fn from(error: String) -> Self {
        FhirMapperError::ConversionError(error)
    }
}

const EMBEDDED_FHIR_SPECS: &[(&str, &str)] = &[
    (
        "patient",
        include_str!("../../../examples/mappings/fhir/r4b/patient.json"),
    ),
    (
        "organization",
        include_str!("../../../examples/mappings/fhir/r4b/organization.json"),
    ),
    (
        "practitioner",
        include_str!("../../../examples/mappings/fhir/r4b/practitioner.json"),
    ),
    (
        "healthcare_service",
        include_str!("../../../examples/mappings/fhir/r4b/healthcare_service.json"),
    ),
    (
        "slot",
        include_str!("../../../examples/mappings/fhir/r4b/slot.json"),
    ),
    (
        "schedule",
        include_str!("../../../examples/mappings/fhir/r4b/schedule.json"),
    ),
    (
        "appointment",
        include_str!("../../../examples/mappings/fhir/r4b/appointment.json"),
    ),
];

pub fn default_fhir_pack() -> &'static MappingPack {
    static DEFAULT_PACK: OnceLock<MappingPack> = OnceLock::new();
    DEFAULT_PACK.get_or_init(|| {
        MappingPack::from_embedded(EMBEDDED_FHIR_SPECS)
            .expect("embedded FHIR R4B mapping specs must be valid JSON")
    })
}

pub fn load_fhir_pack_from_embedded(
    entries: &[(&str, &str)],
    base_dir: Option<&Path>,
    overlay_dir: Option<&Path>,
) -> Result<MappingPack, FhirMapperError> {
    let mut pack = match base_dir {
        Some(dir) => MappingPack::from_dir(dir)?,
        None => MappingPack::from_embedded(entries)?,
    };
    if let Some(dir) = overlay_dir {
        pack.apply_overlay_dir(dir)?;
    }
    Ok(pack)
}

pub fn load_fhir_pack(
    base_dir: Option<&Path>,
    overlay_dir: Option<&Path>,
) -> Result<MappingPack, FhirMapperError> {
    load_fhir_pack_from_embedded(EMBEDDED_FHIR_SPECS, base_dir, overlay_dir)
}

fn eval_resource<T, R>(
    spec_name: &str,
    canonical: &T,
    pack: &MappingPack,
    ctx: &EvalContext,
) -> Result<R, FhirMapperError>
where
    T: ToCanonicalJson,
    R: DeserializeOwned,
{
    let input = canonical
        .to_json()
        .map_err(|e| FhirMapperError::ConversionError(e.to_string()))?;
    let mapped = pack.evaluate(spec_name, &input, ctx)?;
    serde_json::from_value(mapped).map_err(|e| FhirMapperError::ConversionError(e.to_string()))
}

pub trait PatientDataSource {
    fn id(&self) -> &str;
    fn nhs_number(&self) -> Option<&str>;
    fn dob(&self) -> &str;
    fn gender(&self) -> Option<&str> {
        None
    }
    fn family_name(&self) -> Option<&str>;
    fn first_names(&self) -> Option<&str>;
    fn calling_name(&self) -> Option<&str>;
    fn title(&self) -> Option<&str>;
    fn home_telephone(&self) -> Option<&str>;
    fn mobile(&self) -> Option<&str>;
    fn email(&self) -> Option<&str>;
    fn post_code(&self) -> Option<String>;
    fn address_lines(&self) -> Vec<String>;
    fn city(&self) -> Option<String> {
        None
    }
    fn has_registered_gp(&self) -> bool {
        self.registered_gp_id().is_some()
    }
    fn registered_gp_id(&self) -> Option<&str>;
}

pub fn to_canonical_patient<T: PatientDataSource>(data: &T) -> CanonicalPatient {
    CanonicalPatient {
        id: data.id().to_string(),
        nhs_number: data.nhs_number().unwrap_or("").to_string(),
        dob: data.dob().to_string(),
        gender: data.gender().map(str::to_string),
        family_name: data.family_name().map(str::to_string),
        first_names: data.first_names().map(str::to_string),
        calling_name: data.calling_name().map(str::to_string),
        title: data.title().map(str::to_string),
        home_telephone: data.home_telephone().map(str::to_string),
        mobile: data.mobile().map(str::to_string),
        email: data.email().map(str::to_string),
        post_code: data.post_code(),
        city: data.city(),
        address_lines: data.address_lines(),
        has_address: true,
        registered_gp_id: data.registered_gp_id().map(str::to_string),
        has_registered_gp_tag: data.has_registered_gp(),
    }
}

pub fn build_patient<T: PatientDataSource>(data: &T) -> Result<schema::Patient, FhirMapperError> {
    build_patient_with_pack(data, default_fhir_pack(), &EvalContext::default())
}

pub fn build_patient_with_pack<T: PatientDataSource>(
    data: &T,
    pack: &MappingPack,
    ctx: &EvalContext,
) -> Result<schema::Patient, FhirMapperError> {
    let canonical = to_canonical_patient(data);
    eval_resource("patient", &canonical, pack, ctx)
}

pub trait AppointmentHolderDataSource {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
}

pub trait AppointmentDataSource {
    fn id(&self) -> &str;
    fn slot_id(&self) -> &str;
    fn session_db_id(&self) -> Option<&str>;
    fn date(&self) -> &str;
    fn start_time(&self) -> &str;
    fn duration(&self) -> Option<&str>;
    fn session_name(&self) -> Option<&str>;
    fn reason(&self) -> Option<&str>;
    fn status(&self) -> &str;
    fn slot_type_description(&self) -> Option<&str>;
    fn participants(&self) -> Vec<(String, Option<String>)>;
}

pub fn to_canonical_appointment<T: AppointmentDataSource>(data: &T) -> CanonicalAppointment {
    CanonicalAppointment {
        id: data.id().to_string(),
        slot_id: data.slot_id().to_string(),
        session_db_id: data.session_db_id().map(str::to_string),
        date: data.date().to_string(),
        start_time: data.start_time().to_string(),
        duration: data.duration().map(str::to_string),
        session_name: data.session_name().unwrap_or("").to_string(),
        reason: data.reason().unwrap_or("").to_string(),
        status: data.status().to_string(),
        slot_type_description: data.slot_type_description().unwrap_or("").to_string(),
        participants: data
            .participants()
            .into_iter()
            .map(|(reference, display)| CanonicalParticipant { reference, display })
            .collect(),
    }
}

pub fn build_appointment<T: AppointmentDataSource>(
    data: &T,
) -> Result<schema::Appointment, FhirMapperError> {
    build_appointment_with_pack(data, default_fhir_pack(), &EvalContext::default())
}

pub fn build_appointment_with_pack<T: AppointmentDataSource>(
    data: &T,
    pack: &MappingPack,
    ctx: &EvalContext,
) -> Result<schema::Appointment, FhirMapperError> {
    let canonical = to_canonical_appointment(data);
    eval_resource("appointment", &canonical, pack, ctx)
}

pub trait OrganizationDataSource {
    fn id(&self) -> &str;
    fn name(&self) -> Option<&str>;
    fn national_code(&self) -> Option<&str>;
    fn telephone_1(&self) -> Option<&str>;
    fn has_address(&self) -> bool {
        true
    }
    fn post_code(&self) -> Option<&str>;
    fn address_lines(&self) -> Vec<String>;
    fn city(&self) -> Option<String> {
        None
    }
    fn sub_locations(&self) -> Vec<(Option<String>, Option<String>)>;
}

pub fn to_canonical_organization<T: OrganizationDataSource>(data: &T) -> CanonicalOrganization {
    CanonicalOrganization {
        id: data.id().to_string(),
        name: data.name().unwrap_or("").to_string(),
        national_code: data.national_code().map(str::to_string),
        telephone_1: data.telephone_1().map(str::to_string),
        post_code: data.post_code().map(str::to_string),
        city: data.city(),
        address_lines: data.address_lines(),
        has_address: data.has_address(),
        sub_locations: data
            .sub_locations()
            .into_iter()
            .map(|(id, name)| CanonicalSubLocation {
                id: id.unwrap_or_default(),
                name: name.unwrap_or_default(),
            })
            .collect(),
    }
}

pub fn build_organization<T: OrganizationDataSource>(
    data: &T,
) -> Result<schema::Organization, FhirMapperError> {
    build_organization_with_pack(data, default_fhir_pack(), &EvalContext::default())
}

pub fn build_organization_with_pack<T: OrganizationDataSource>(
    data: &T,
    pack: &MappingPack,
    ctx: &EvalContext,
) -> Result<schema::Organization, FhirMapperError> {
    let canonical = to_canonical_organization(data);
    eval_resource("organization", &canonical, pack, ctx)
}

pub trait PractitionerDataSource {
    fn id(&self) -> &str;
    fn family_name(&self) -> Option<&str>;
    fn first_names(&self) -> Option<&str>;
    fn title(&self) -> Option<&str>;
    fn national_code(&self) -> Option<&str>;
}

pub fn to_canonical_practitioner<T: PractitionerDataSource>(data: &T) -> CanonicalPractitioner {
    CanonicalPractitioner {
        id: data.id().to_string(),
        family_name: data.family_name().map(str::to_string),
        first_names: data.first_names().map(str::to_string),
        title: data.title().map(str::to_string),
        national_code: data.national_code().map(str::to_string),
    }
}

pub fn build_practitioner<T: PractitionerDataSource>(
    data: &T,
) -> Result<schema::Practitioner, FhirMapperError> {
    build_practitioner_with_pack(data, default_fhir_pack(), &EvalContext::default())
}

pub fn build_practitioner_with_pack<T: PractitionerDataSource>(
    data: &T,
    pack: &MappingPack,
    ctx: &EvalContext,
) -> Result<schema::Practitioner, FhirMapperError> {
    let canonical = to_canonical_practitioner(data);
    eval_resource("practitioner", &canonical, pack, ctx)
}

pub trait SlotDataSource {
    fn dbid(&self) -> &str;
    fn ref_id(&self) -> &str;
    fn start_time(&self) -> &str;
    fn slot_length(&self) -> &str;
    fn status(&self) -> &str;
    fn reason(&self) -> &str;
    fn type_description(&self) -> &str;
    fn notes(&self) -> &str;
}

pub fn to_canonical_slot<T: SlotDataSource>(data: &T) -> CanonicalSlot {
    CanonicalSlot {
        dbid: data.dbid().to_string(),
        ref_id: data.ref_id().to_string(),
        start_time: data.start_time().to_string(),
        slot_length: data.slot_length().to_string(),
        status: data.status().to_string(),
        reason: data.reason().to_string(),
        type_description: data.type_description().to_string(),
        notes: data.notes().to_string(),
    }
}

pub fn build_slot<T: SlotDataSource>(data: &T) -> Result<schema::Slot, FhirMapperError> {
    build_slot_with_pack(data, default_fhir_pack(), &EvalContext::default())
}

pub fn build_slot_with_pack<T: SlotDataSource>(
    data: &T,
    pack: &MappingPack,
    ctx: &EvalContext,
) -> Result<schema::Slot, FhirMapperError> {
    let canonical = to_canonical_slot(data);
    eval_resource("slot", &canonical, pack, ctx)
}

pub struct ScheduleSlotType {
    pub type_id: String,
    pub description: String,
    pub total: String,
    pub booked: String,
    pub blocked: String,
    pub embargoed: String,
    pub available: String,
}

pub trait ScheduleDataSource {
    fn dbid(&self) -> &str;
    fn name(&self) -> &str;
    fn date(&self) -> &str;
    fn start_time(&self) -> &str;
    fn end_time(&self) -> &str;
    fn site_id(&self) -> &str;
    fn slot_length(&self) -> &str;
    fn holders(&self) -> Vec<(String, String)>;
    fn slot_types(&self) -> Vec<ScheduleSlotType>;
}

pub fn to_canonical_schedule<T: ScheduleDataSource>(data: &T) -> CanonicalSchedule {
    CanonicalSchedule {
        dbid: data.dbid().to_string(),
        name: data.name().to_string(),
        date: data.date().to_string(),
        start_time: data.start_time().to_string(),
        end_time: data.end_time().to_string(),
        site_id: data.site_id().to_string(),
        slot_length: data.slot_length().to_string(),
        holders: data
            .holders()
            .into_iter()
            .map(|(id, display)| CanonicalHolder { id, display })
            .collect(),
        slot_types: data
            .slot_types()
            .into_iter()
            .map(|st| CanonicalScheduleSlotType {
                type_id: st.type_id,
                description: st.description,
                total: st.total,
                booked: st.booked,
                blocked: st.blocked,
                embargoed: st.embargoed,
                available: st.available,
            })
            .collect(),
    }
}

pub fn build_schedule<T: ScheduleDataSource>(
    data: &T,
) -> Result<schema::Schedule, FhirMapperError> {
    build_schedule_with_pack(data, default_fhir_pack(), &EvalContext::default())
}

pub fn build_schedule_with_pack<T: ScheduleDataSource>(
    data: &T,
    pack: &MappingPack,
    ctx: &EvalContext,
) -> Result<schema::Schedule, FhirMapperError> {
    let canonical = to_canonical_schedule(data);
    eval_resource("schedule", &canonical, pack, ctx)
}

pub trait HealthcareServiceDataSource {
    fn id(&self) -> &str;
    fn description(&self) -> &str;
    fn display(&self) -> &str;
    fn bookable(&self) -> bool;
}

pub fn to_canonical_healthcare_service<T: HealthcareServiceDataSource>(
    data: &T,
) -> CanonicalHealthcareService {
    CanonicalHealthcareService {
        id: data.id().to_string(),
        description: data.description().to_string(),
        display: data.display().to_string(),
        bookable: data.bookable(),
    }
}

pub fn build_healthcare_service<T: HealthcareServiceDataSource>(
    data: &T,
) -> Result<schema::HealthcareService, FhirMapperError> {
    build_healthcare_service_with_pack(data, default_fhir_pack(), &EvalContext::default())
}

pub fn build_healthcare_service_with_pack<T: HealthcareServiceDataSource>(
    data: &T,
    pack: &MappingPack,
    ctx: &EvalContext,
) -> Result<schema::HealthcareService, FhirMapperError> {
    let canonical = to_canonical_healthcare_service(data);
    eval_resource("healthcare_service", &canonical, pack, ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fhir::r4b::{
        codes,
        resources::{Appointment, AppointmentParticipant},
    };

    struct TestPatient;
    impl PatientDataSource for TestPatient {
        fn id(&self) -> &str {
            "42"
        }
        fn nhs_number(&self) -> Option<&str> {
            Some("9990000001")
        }
        fn dob(&self) -> &str {
            "15/06/1985"
        }
        fn gender(&self) -> Option<&str> {
            Some("X")
        }
        fn family_name(&self) -> Option<&str> {
            Some("Doe")
        }
        fn first_names(&self) -> Option<&str> {
            Some("Jane")
        }
        fn calling_name(&self) -> Option<&str> {
            None
        }
        fn title(&self) -> Option<&str> {
            Some("Ms")
        }
        fn home_telephone(&self) -> Option<&str> {
            None
        }
        fn mobile(&self) -> Option<&str> {
            None
        }
        fn email(&self) -> Option<&str> {
            None
        }
        fn post_code(&self) -> Option<String> {
            Some("SW1A 1AA".into())
        }
        fn address_lines(&self) -> Vec<String> {
            vec!["10 High Street".into()]
        }
        fn city(&self) -> Option<String> {
            Some("London".into())
        }
        fn registered_gp_id(&self) -> Option<&str> {
            Some("101")
        }
    }

    #[test]
    fn print_participant_builder() {
        let participant = AppointmentParticipant::builder()
            .status(codes::ParticipationStatus::Accepted)
            .build()
            .unwrap();
        let app = Appointment::builder()
            .participant(vec![Some(participant)])
            .status(codes::AppointmentStatus::Booked)
            .build();
        assert!(app.is_ok());
    }

    #[test]
    fn default_pack_loads_all_seven_specs() {
        let pack = default_fhir_pack();
        for name in [
            "patient",
            "organization",
            "practitioner",
            "healthcare_service",
            "slot",
            "schedule",
            "appointment",
        ] {
            assert!(pack.get(name).is_ok(), "missing embedded spec `{name}`");
        }
    }

    #[test]
    fn example_partner_overlay_adds_meta_tag_and_sex_override() {
        let overlay_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/mappings/fhir/overlays/example_partner");
        let pack = load_fhir_pack(None, Some(&overlay_dir)).expect("overlay pack should load");
        let p = build_patient_with_pack(&TestPatient, &pack, &EvalContext::default())
            .expect("patient should map");
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(json["gender"], "other");
        assert_eq!(json["meta"]["tag"][0]["code"], "example_partner");
    }

    #[test]
    fn load_fhir_pack_from_embedded_accepts_custom_entries() {
        let overlay_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/mappings/fhir/overlays/example_partner");
        let pack = load_fhir_pack_from_embedded(EMBEDDED_FHIR_SPECS, None, Some(&overlay_dir))
            .expect("custom embedded pack should load");
        assert!(pack.get("patient").is_ok());
        assert!(pack.get("appointment").is_ok());
    }
}
