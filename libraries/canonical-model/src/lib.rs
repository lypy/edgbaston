use serde::{Deserialize, Serialize};

pub trait ToCanonicalJson: Serialize {
    fn to_json(&self) -> Result<serde_json::Value, serde_json::Error> {
        serde_json::to_value(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalPatient {
    pub id: String,
    pub nhs_number: String,
    pub dob: String,
    pub gender: Option<String>,
    pub family_name: Option<String>,
    pub first_names: Option<String>,
    pub calling_name: Option<String>,
    pub title: Option<String>,
    pub home_telephone: Option<String>,
    pub mobile: Option<String>,
    pub email: Option<String>,
    pub post_code: Option<String>,
    pub city: Option<String>,
    pub address_lines: Vec<String>,
    pub has_address: bool,
    pub registered_gp_id: Option<String>,
    pub has_registered_gp_tag: bool,
}

impl ToCanonicalJson for CanonicalPatient {}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalSubLocation {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalOrganization {
    pub id: String,
    pub name: String,
    pub national_code: Option<String>,
    pub telephone_1: Option<String>,
    pub post_code: Option<String>,
    pub city: Option<String>,
    pub address_lines: Vec<String>,
    pub has_address: bool,
    pub sub_locations: Vec<CanonicalSubLocation>,
}

impl ToCanonicalJson for CanonicalOrganization {}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalPractitioner {
    pub id: String,
    pub family_name: Option<String>,
    pub first_names: Option<String>,
    pub title: Option<String>,
    pub national_code: Option<String>,
}

impl ToCanonicalJson for CanonicalPractitioner {}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalHealthcareService {
    pub id: String,
    pub description: String,
    pub display: String,
    pub bookable: bool,
}

impl ToCanonicalJson for CanonicalHealthcareService {}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalSlot {
    pub dbid: String,
    pub ref_id: String,
    pub start_time: String,
    pub slot_length: String,
    pub status: String,
    pub reason: String,
    pub type_description: String,
    pub notes: String,
}

impl ToCanonicalJson for CanonicalSlot {}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalHolder {
    pub id: String,
    pub display: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalScheduleSlotType {
    pub type_id: String,
    pub description: String,
    pub total: String,
    pub booked: String,
    pub blocked: String,
    pub embargoed: String,
    pub available: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalSchedule {
    pub dbid: String,
    pub name: String,
    pub date: String,
    pub start_time: String,
    pub end_time: String,
    pub site_id: String,
    pub slot_length: String,
    pub holders: Vec<CanonicalHolder>,
    pub slot_types: Vec<CanonicalScheduleSlotType>,
}

impl ToCanonicalJson for CanonicalSchedule {}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalParticipant {
    pub reference: String,
    pub display: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CanonicalAppointment {
    pub id: String,
    pub slot_id: String,
    pub session_db_id: Option<String>,
    pub date: String,
    pub start_time: String,
    pub duration: Option<String>,
    pub session_name: String,
    pub reason: String,
    pub status: String,
    pub slot_type_description: String,
    pub participants: Vec<CanonicalParticipant>,
}

impl ToCanonicalJson for CanonicalAppointment {}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_roundtrip<T>(value: &T, expected_keys: &[&str])
    where
        T: ToCanonicalJson + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug,
    {
        let json = value.to_json().expect("to_json should succeed");
        let obj = json.as_object().expect("canonical JSON must be an object");
        for key in expected_keys {
            assert!(obj.contains_key(*key), "missing expected key `{key}` in {json}");
        }
        assert_eq!(
            obj.len(),
            expected_keys.len(),
            "unexpected key count in {json}"
        );

        let serialized = serde_json::to_string(&json).expect("serialise JSON string");
        let decoded: T = serde_json::from_str(&serialized).expect("deserialise back to struct");
        assert_eq!(&decoded, value);
    }

    #[test]
    fn patient_roundtrip_and_optional_flags() {
        let full = CanonicalPatient {
            id: "100001".into(),
            nhs_number: "9990000001".into(),
            dob: "15/06/1985".into(),
            gender: Some("F".into()),
            family_name: Some("Doe".into()),
            first_names: Some("Jane".into()),
            calling_name: Some("Jay".into()),
            title: Some("Ms".into()),
            home_telephone: Some("020 7946 0000".into()),
            mobile: Some("07700 900000".into()),
            email: Some("jane.doe@example.test".into()),
            post_code: Some("SW1A 1AA".into()),
            city: Some("London".into()),
            address_lines: vec!["10 High Street".into(), "Westminster".into()],
            has_address: true,
            registered_gp_id: Some("101".into()),
            has_registered_gp_tag: true,
        };
        assert_roundtrip(
            &full,
            &[
                "id",
                "nhs_number",
                "dob",
                "gender",
                "family_name",
                "first_names",
                "calling_name",
                "title",
                "home_telephone",
                "mobile",
                "email",
                "post_code",
                "city",
                "address_lines",
                "has_address",
                "registered_gp_id",
                "has_registered_gp_tag",
            ],
        );

        let gp_tag_only = CanonicalPatient {
            id: "1".into(),
            has_registered_gp_tag: true,
            registered_gp_id: None,
            has_address: false,
            ..Default::default()
        };
        let json = gp_tag_only.to_json().unwrap();
        assert_eq!(json["has_registered_gp_tag"], serde_json::json!(true));
        assert_eq!(json["registered_gp_id"], serde_json::Value::Null);
        assert_eq!(json["has_address"], serde_json::json!(false));
        let decoded: CanonicalPatient = serde_json::from_value(json).unwrap();
        assert_eq!(decoded, gp_tag_only);
    }

    #[test]
    fn organization_roundtrip_and_sub_locations() {
        let org = CanonicalOrganization {
            id: "1001".into(),
            name: "Demo GP Practice".into(),
            national_code: Some("DEMO".into()),
            telephone_1: Some("020 7946 0100".into()),
            post_code: Some("SW1A 1AA".into()),
            city: Some("London".into()),
            address_lines: vec!["10 Practice Lane".into()],
            has_address: true,
            sub_locations: vec![CanonicalSubLocation {
                id: "2001".into(),
                name: "Branch Surgery".into(),
            }],
        };
        assert_roundtrip(
            &org,
            &[
                "id",
                "name",
                "national_code",
                "telephone_1",
                "post_code",
                "city",
                "address_lines",
                "has_address",
                "sub_locations",
            ],
        );

        let no_addr = CanonicalOrganization::default();
        assert!(!no_addr.has_address);
        let decoded: CanonicalOrganization =
            serde_json::from_value(no_addr.to_json().unwrap()).unwrap();
        assert_eq!(decoded, no_addr);
    }

    #[test]
    fn practitioner_roundtrip_and_optional_names() {
        let prac = CanonicalPractitioner {
            id: "101".into(),
            family_name: Some("Lovelace".into()),
            first_names: Some("Ada".into()),
            title: Some("Dr".into()),
            national_code: Some("G1234567".into()),
        };
        assert_roundtrip(
            &prac,
            &["id", "family_name", "first_names", "title", "national_code"],
        );

        let id_only = CanonicalPractitioner {
            id: "102".into(),
            ..Default::default()
        };
        let json = id_only.to_json().unwrap();
        assert_eq!(json["family_name"], serde_json::Value::Null);
        assert_eq!(json["first_names"], serde_json::Value::Null);
        assert_eq!(json["title"], serde_json::Value::Null);
        let decoded: CanonicalPractitioner = serde_json::from_value(json).unwrap();
        assert_eq!(decoded, id_only);
    }

    #[test]
    fn healthcare_service_roundtrip() {
        let hs = CanonicalHealthcareService {
            id: "1".into(),
            description: "Routine GP consultation".into(),
            display: "GP Consultation".into(),
            bookable: true,
        };
        assert_roundtrip(&hs, &["id", "description", "display", "bookable"]);
    }

    #[test]
    fn slot_roundtrip() {
        let slot = CanonicalSlot {
            dbid: "301".into(),
            ref_id: "301".into(),
            start_time: "09:30".into(),
            slot_length: "10".into(),
            status: "Slot Available".into(),
            reason: "".into(),
            type_description: "Routine".into(),
            notes: "Morning clinic".into(),
        };
        assert_roundtrip(
            &slot,
            &[
                "dbid",
                "ref_id",
                "start_time",
                "slot_length",
                "status",
                "reason",
                "type_description",
                "notes",
            ],
        );
    }

    #[test]
    fn schedule_roundtrip_including_id_only_holder() {
        let schedule = CanonicalSchedule {
            dbid: "201".into(),
            name: "Morning Clinic".into(),
            date: "01/01/2025".into(),
            start_time: "09:00".into(),
            end_time: "12:00".into(),
            site_id: "2001".into(),
            slot_length: "10".into(),
            holders: vec![
                CanonicalHolder {
                    id: "101".into(),
                    display: "Dr Ada Lovelace".into(),
                },
                CanonicalHolder {
                    id: "102".into(),
                    display: "".into(),
                },
            ],
            slot_types: vec![CanonicalScheduleSlotType {
                type_id: "1".into(),
                description: "Routine".into(),
                total: "12".into(),
                booked: "5".into(),
                blocked: "1".into(),
                embargoed: "0".into(),
                available: "6".into(),
            }],
        };
        assert_roundtrip(
            &schedule,
            &[
                "dbid",
                "name",
                "date",
                "start_time",
                "end_time",
                "site_id",
                "slot_length",
                "holders",
                "slot_types",
            ],
        );
    }

    #[test]
    fn appointment_roundtrip_and_optional_participant_display() {
        let appt = CanonicalAppointment {
            id: "401".into(),
            slot_id: "301".into(),
            session_db_id: Some("201".into()),
            date: "01/01/2025".into(),
            start_time: "09:30".into(),
            duration: Some("10".into()),
            session_name: "Morning Clinic".into(),
            reason: "Follow-up".into(),
            status: "booked".into(),
            slot_type_description: "Routine".into(),
            participants: vec![
                CanonicalParticipant {
                    reference: "Practitioner/101".into(),
                    display: None,
                },
                CanonicalParticipant {
                    reference: "Patient/100001".into(),
                    display: Some("9990000001".into()),
                },
            ],
        };
        assert_roundtrip(
            &appt,
            &[
                "id",
                "slot_id",
                "session_db_id",
                "date",
                "start_time",
                "duration",
                "session_name",
                "reason",
                "status",
                "slot_type_description",
                "participants",
            ],
        );
    }
}
