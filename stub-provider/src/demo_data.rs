use canonical_model::{
    CanonicalAppointment, CanonicalHealthcareService, CanonicalHolder, CanonicalOrganization,
    CanonicalParticipant, CanonicalPatient, CanonicalPractitioner, CanonicalSchedule,
    CanonicalScheduleSlotType, CanonicalSlot, CanonicalSubLocation,
};
use fhir_mapper::{
    AppointmentDataSource, HealthcareServiceDataSource, OrganizationDataSource,
    PatientDataSource, PractitionerDataSource, ScheduleDataSource, ScheduleSlotType,
    SlotDataSource,
};

pub fn demo_patient() -> CanonicalPatient {
    CanonicalPatient {
        id: "1001".to_string(),
        nhs_number: "9990000001".to_string(),
        dob: "15/06/1985".to_string(),
        gender: Some("F".to_string()),
        family_name: Some("Doe".to_string()),
        first_names: Some("Jane".to_string()),
        calling_name: Some("Jane".to_string()),
        title: Some("Ms".to_string()),
        home_telephone: Some("020 7946 0001".to_string()),
        mobile: Some("07700 900001".to_string()),
        email: Some("jane.doe@example.org".to_string()),
        post_code: Some("SW1A 1AA".to_string()),
        city: Some("London".to_string()),
        address_lines: vec!["10 High Street".to_string()],
        has_address: true,
        registered_gp_id: Some("Practitioner/101".to_string()),
        has_registered_gp_tag: true,
    }
}

pub fn demo_organization(ods: &str, name_override: Option<&str>) -> CanonicalOrganization {
    CanonicalOrganization {
        id: "1".to_string(),
        name: name_override.unwrap_or("Demo GP Practice").to_string(),
        national_code: Some(ods.to_uppercase()),
        telephone_1: Some("020 7946 0000".to_string()),
        post_code: Some("SW1A 1AA".to_string()),
        city: Some("London".to_string()),
        address_lines: vec!["1 Demo Square".to_string(), "Westminster".to_string()],
        has_address: true,
        sub_locations: vec![CanonicalSubLocation {
            id: "10".to_string(),
            name: "Main Surgery".to_string(),
        }],
    }
}

pub fn demo_practitioner() -> CanonicalPractitioner {
    CanonicalPractitioner {
        id: "101".to_string(),
        family_name: Some("Lovelace".to_string()),
        first_names: Some("Ada".to_string()),
        title: Some("Dr".to_string()),
        national_code: Some("P101".to_string()),
    }
}

pub fn demo_healthcare_services() -> Vec<CanonicalHealthcareService> {
    vec![CanonicalHealthcareService {
        id: "1".to_string(),
        description: "GP Consultation".to_string(),
        display: "GP Consultation".to_string(),
        bookable: true,
    }]
}

pub fn demo_schedules() -> Vec<CanonicalSchedule> {
    vec![CanonicalSchedule {
        dbid: "201".to_string(),
        name: "Morning Clinic".to_string(),
        date: "02/05/2026".to_string(),
        start_time: "09:00".to_string(),
        end_time: "12:00".to_string(),
        site_id: "10".to_string(),
        slot_length: "15".to_string(),
        holders: vec![CanonicalHolder {
            id: "101".to_string(),
            display: "Dr Ada Lovelace".to_string(),
        }],
        slot_types: vec![CanonicalScheduleSlotType {
            type_id: "1".to_string(),
            description: "GP Consultation".to_string(),
            total: "12".to_string(),
            booked: "1".to_string(),
            blocked: "0".to_string(),
            embargoed: "0".to_string(),
            available: "11".to_string(),
        }],
    }]
}

pub fn demo_slots() -> Vec<CanonicalSlot> {
    vec![
        CanonicalSlot {
            dbid: "301".to_string(),
            ref_id: "301".to_string(),
            start_time: "09:00".to_string(),
            slot_length: "15".to_string(),
            status: "Slot Available".to_string(),
            reason: String::new(),
            type_description: "GP Consultation".to_string(),
            notes: "Morning slot".to_string(),
        },
        CanonicalSlot {
            dbid: "302".to_string(),
            ref_id: "302".to_string(),
            start_time: "09:15".to_string(),
            slot_length: "15".to_string(),
            status: "Booked".to_string(),
            reason: "Follow-up".to_string(),
            type_description: "GP Consultation".to_string(),
            notes: "Booked consultation".to_string(),
        },
    ]
}

pub fn demo_appointments() -> Vec<CanonicalAppointment> {
    vec![CanonicalAppointment {
        id: "401".to_string(),
        slot_id: "302".to_string(),
        session_db_id: Some("201".to_string()),
        date: "02/05/2026".to_string(),
        start_time: "09:15".to_string(),
        duration: Some("15".to_string()),
        session_name: "Morning Clinic".to_string(),
        reason: "Follow-up".to_string(),
        status: "booked".to_string(),
        slot_type_description: "GP Consultation".to_string(),
        participants: vec![
            CanonicalParticipant {
                reference: "Practitioner/101".to_string(),
                display: Some("Dr Ada Lovelace".to_string()),
            },
            CanonicalParticipant {
                reference: "Patient/1001".to_string(),
                display: Some("9990000001".to_string()),
            },
        ],
    }]
}

pub fn patient_matches_query(patient: &CanonicalPatient, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    patient.id.to_lowercase().contains(&q)
        || patient.nhs_number.to_lowercase().contains(&q)
        || patient
            .family_name
            .as_deref()
            .is_some_and(|v| v.to_lowercase().contains(&q))
        || patient
            .first_names
            .as_deref()
            .is_some_and(|v| v.to_lowercase().contains(&q))
}

pub struct CanonicalPatientSource<'a>(pub &'a CanonicalPatient);

impl PatientDataSource for CanonicalPatientSource<'_> {
    fn id(&self) -> &str {
        &self.0.id
    }
    fn nhs_number(&self) -> Option<&str> {
        Some(self.0.nhs_number.as_str()).filter(|s| !s.is_empty())
    }
    fn dob(&self) -> &str {
        &self.0.dob
    }
    fn gender(&self) -> Option<&str> {
        self.0.gender.as_deref()
    }
    fn family_name(&self) -> Option<&str> {
        self.0.family_name.as_deref()
    }
    fn first_names(&self) -> Option<&str> {
        self.0.first_names.as_deref()
    }
    fn calling_name(&self) -> Option<&str> {
        self.0.calling_name.as_deref()
    }
    fn title(&self) -> Option<&str> {
        self.0.title.as_deref()
    }
    fn home_telephone(&self) -> Option<&str> {
        self.0.home_telephone.as_deref()
    }
    fn mobile(&self) -> Option<&str> {
        self.0.mobile.as_deref()
    }
    fn email(&self) -> Option<&str> {
        self.0.email.as_deref()
    }
    fn post_code(&self) -> Option<String> {
        self.0.post_code.clone()
    }
    fn city(&self) -> Option<String> {
        self.0.city.clone()
    }
    fn address_lines(&self) -> Vec<String> {
        self.0.address_lines.clone()
    }
    fn has_registered_gp(&self) -> bool {
        self.0.has_registered_gp_tag
    }
    fn registered_gp_id(&self) -> Option<&str> {
        self.0.registered_gp_id.as_deref()
    }
}

pub struct CanonicalOrganizationSource<'a>(pub &'a CanonicalOrganization);

impl OrganizationDataSource for CanonicalOrganizationSource<'_> {
    fn id(&self) -> &str {
        &self.0.id
    }
    fn name(&self) -> Option<&str> {
        Some(self.0.name.as_str()).filter(|s| !s.is_empty())
    }
    fn national_code(&self) -> Option<&str> {
        self.0.national_code.as_deref()
    }
    fn telephone_1(&self) -> Option<&str> {
        self.0.telephone_1.as_deref()
    }
    fn has_address(&self) -> bool {
        self.0.has_address
    }
    fn post_code(&self) -> Option<&str> {
        self.0.post_code.as_deref()
    }
    fn city(&self) -> Option<String> {
        self.0.city.clone()
    }
    fn address_lines(&self) -> Vec<String> {
        self.0.address_lines.clone()
    }
    fn sub_locations(&self) -> Vec<(Option<String>, Option<String>)> {
        self.0
            .sub_locations
            .iter()
            .map(|l| (Some(l.id.clone()), Some(l.name.clone())))
            .collect()
    }
}

pub struct CanonicalPractitionerSource<'a>(pub &'a CanonicalPractitioner);

impl PractitionerDataSource for CanonicalPractitionerSource<'_> {
    fn id(&self) -> &str {
        &self.0.id
    }
    fn family_name(&self) -> Option<&str> {
        self.0.family_name.as_deref()
    }
    fn first_names(&self) -> Option<&str> {
        self.0.first_names.as_deref()
    }
    fn title(&self) -> Option<&str> {
        self.0.title.as_deref()
    }
    fn national_code(&self) -> Option<&str> {
        self.0.national_code.as_deref()
    }
}

pub struct CanonicalHealthcareServiceSource<'a>(pub &'a CanonicalHealthcareService);

impl HealthcareServiceDataSource for CanonicalHealthcareServiceSource<'_> {
    fn id(&self) -> &str {
        &self.0.id
    }
    fn description(&self) -> &str {
        &self.0.description
    }
    fn display(&self) -> &str {
        &self.0.display
    }
    fn bookable(&self) -> bool {
        self.0.bookable
    }
}

pub struct CanonicalScheduleSource<'a>(pub &'a CanonicalSchedule);

impl ScheduleDataSource for CanonicalScheduleSource<'_> {
    fn dbid(&self) -> &str {
        &self.0.dbid
    }
    fn name(&self) -> &str {
        &self.0.name
    }
    fn date(&self) -> &str {
        &self.0.date
    }
    fn start_time(&self) -> &str {
        &self.0.start_time
    }
    fn end_time(&self) -> &str {
        &self.0.end_time
    }
    fn site_id(&self) -> &str {
        &self.0.site_id
    }
    fn slot_length(&self) -> &str {
        &self.0.slot_length
    }
    fn holders(&self) -> Vec<(String, String)> {
        self.0
            .holders
            .iter()
            .map(|h| (h.id.clone(), h.display.clone()))
            .collect()
    }
    fn slot_types(&self) -> Vec<ScheduleSlotType> {
        self.0
            .slot_types
            .iter()
            .map(|t| ScheduleSlotType {
                type_id: t.type_id.clone(),
                description: t.description.clone(),
                total: t.total.clone(),
                booked: t.booked.clone(),
                blocked: t.blocked.clone(),
                embargoed: t.embargoed.clone(),
                available: t.available.clone(),
            })
            .collect()
    }
}

pub struct CanonicalSlotSource<'a>(pub &'a CanonicalSlot);

impl SlotDataSource for CanonicalSlotSource<'_> {
    fn dbid(&self) -> &str {
        &self.0.dbid
    }
    fn ref_id(&self) -> &str {
        &self.0.ref_id
    }
    fn start_time(&self) -> &str {
        &self.0.start_time
    }
    fn slot_length(&self) -> &str {
        &self.0.slot_length
    }
    fn status(&self) -> &str {
        &self.0.status
    }
    fn reason(&self) -> &str {
        &self.0.reason
    }
    fn type_description(&self) -> &str {
        &self.0.type_description
    }
    fn notes(&self) -> &str {
        &self.0.notes
    }
}

pub struct CanonicalAppointmentSource<'a>(pub &'a CanonicalAppointment);

impl AppointmentDataSource for CanonicalAppointmentSource<'_> {
    fn id(&self) -> &str {
        &self.0.id
    }
    fn slot_id(&self) -> &str {
        &self.0.slot_id
    }
    fn session_db_id(&self) -> Option<&str> {
        self.0.session_db_id.as_deref()
    }
    fn date(&self) -> &str {
        &self.0.date
    }
    fn start_time(&self) -> &str {
        &self.0.start_time
    }
    fn duration(&self) -> Option<&str> {
        self.0.duration.as_deref()
    }
    fn session_name(&self) -> Option<&str> {
        Some(self.0.session_name.as_str()).filter(|s| !s.is_empty())
    }
    fn reason(&self) -> Option<&str> {
        Some(self.0.reason.as_str()).filter(|s| !s.is_empty())
    }
    fn status(&self) -> &str {
        &self.0.status
    }
    fn slot_type_description(&self) -> Option<&str> {
        Some(self.0.slot_type_description.as_str()).filter(|s| !s.is_empty())
    }
    fn participants(&self) -> Vec<(String, Option<String>)> {
        self.0
            .participants
            .iter()
            .map(|p| (p.reference.clone(), p.display.clone()))
            .collect()
    }
}
