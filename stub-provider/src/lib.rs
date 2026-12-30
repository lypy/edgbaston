mod demo_data;
pub mod ehr_impl;
pub mod openehr_impl;
pub mod prelude;
pub mod stub;

pub use stub::Stub;

#[cfg(test)]
mod tests {
    use super::*;
    use edgbaston_core::{Details, Ehr, MatchedTerms, OpenEhr, ScheduleId, StartRange};
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll, Waker};

    fn block_on_ready<F: Future>(fut: F) -> F::Output {
        let mut fut = Pin::from(Box::new(fut));
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(out) => out,
            Poll::Pending => panic!("stub future unexpectedly returned Pending"),
        }
    }

    #[test]
    fn stub_deserialises_from_empty_table() {
        let stub: Stub = serde_json::from_str("{}").expect("empty object deserialises");
        assert!(stub.organization_name.is_none());
    }

    #[test]
    fn stub_serves_fhir_demo_resources() {
        let stub = Stub::default();

        let status = block_on_ready(Ehr::status(&stub, "DEMO")).expect("status");
        assert_eq!(status.response.id.as_deref(), Some("allok"));

        let org = block_on_ready(Ehr::organization(&stub, "DEMO")).expect("organization");
        assert_eq!(org.response.name.as_deref(), Some("Demo GP Practice"));

        let prac = block_on_ready(Ehr::practioner(&stub, "DEMO", "101")).expect("practitioner");
        assert_eq!(prac.response.id.as_deref(), Some("101"));

        let patient = block_on_ready(Ehr::patient(
            &stub,
            "DEMO",
            "9990000001",
            Details { details: None },
        ))
        .expect("patient");
        assert_eq!(patient.response.id.as_deref(), Some("1001"));

        let search = block_on_ready(Ehr::patient_search(
            &stub,
            "DEMO",
            MatchedTerms {
                contains: Some("Doe".to_string()),
                start: None,
            },
        ))
        .expect("patient_search");
        assert_eq!(search.response.len(), 1);

        let no_match = block_on_ready(Ehr::patient_search(
            &stub,
            "DEMO",
            MatchedTerms {
                contains: Some("Nobody".to_string()),
                start: None,
            },
        ))
        .expect("patient_search no match");
        assert!(no_match.response.is_empty());

        let range: StartRange =
            serde_json::from_str(r#"{"start":"le2026-05-02"}"#).expect("StartRange");
        let hs = block_on_ready(Ehr::health_service(&stub, "DEMO", range)).expect("hs");
        assert_eq!(hs.response.len(), 1);

        let range: StartRange =
            serde_json::from_str(r#"{"start":"le2026-05-02"}"#).expect("StartRange");
        let schedules = block_on_ready(Ehr::schedule(&stub, "DEMO", range)).expect("schedule");
        assert_eq!(schedules.response.len(), 1);

        let slots = block_on_ready(Ehr::slots(
            &stub,
            "DEMO",
            ScheduleId {
                schedule_id: "201".to_string(),
            },
        ))
        .expect("slots");
        assert_eq!(slots.response.len(), 2);

        let appts = block_on_ready(Ehr::appointments(&stub, "DEMO")).expect("appointments");
        assert_eq!(appts.response.len(), 1);
    }

    #[test]
    fn stub_serves_openehr_demo_compositions() {
        let stub = Stub::default();

        let templates = block_on_ready(OpenEhr::templates(&stub)).expect("templates");
        assert_eq!(templates.response.as_array().unwrap().len(), 7);

        let patient = block_on_ready(OpenEhr::patient(
            &stub,
            "DEMO",
            "9990000001",
            Details { details: None },
        ))
        .expect("openEHR patient");
        assert_eq!(patient.response["_type"], "COMPOSITION");
        assert_eq!(
            patient.response["archetype_details"]["template_id"]["value"],
            "edgbaston.gp_patient.v1"
        );

        let org = block_on_ready(OpenEhr::organization(&stub, "DEMO")).expect("openEHR org");
        assert_eq!(org.response["_type"], "COMPOSITION");

        let prac = block_on_ready(OpenEhr::practitioner(&stub, "DEMO", "101"))
            .expect("openEHR practitioner");
        assert_eq!(prac.response["_type"], "COMPOSITION");

        let range: StartRange =
            serde_json::from_str(r#"{"start":"le2026-05-02"}"#).expect("StartRange");
        let schedules =
            block_on_ready(OpenEhr::schedule(&stub, "DEMO", range)).expect("openEHR schedule");
        assert_eq!(schedules.response.len(), 1);
        assert_eq!(schedules.response[0]["context"]["_type"], "EVENT_CONTEXT");

        let slots = block_on_ready(OpenEhr::slots(
            &stub,
            "DEMO",
            ScheduleId {
                schedule_id: "201".to_string(),
            },
        ))
        .expect("openEHR slots");
        assert_eq!(slots.response.len(), 2);

        let appts =
            block_on_ready(OpenEhr::appointments(&stub, "DEMO")).expect("openEHR appointments");
        assert_eq!(appts.response.len(), 1);
    }
}
