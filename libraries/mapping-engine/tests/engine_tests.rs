use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use chrono::{Local, NaiveDateTime, SecondsFormat, TimeZone};
use mapping_engine::{evaluate, EvalContext, MappingError, MappingPack, MappingSpec, OverlaySpec};
use serde_json::{json, Value};

fn spec(root: Value) -> MappingSpec {
    MappingSpec {
        name: "test".into(),
        version: "1.0".into(),
        target: "test".into(),
        value_maps: HashMap::new(),
        root,
    }
}

#[test]
fn path_resolution_and_get_semantics() {
    let input = json!({
        "id": "42",
        "empty": "",
        "nothing": null,
        "nested": { "arr": [ { "x": "hello" }, { "x": "world" } ] },
        "with-dash": { "k": 7 }
    });
    let mut ctx = EvalContext::default();
    ctx.vars.insert("org".into(), json!("DEMO"));

    let s = spec(json!({
        "id": { "$get": "$.id" },
        "arr_first": { "$get": "$.nested.arr[0].x" },
        "arr_second": { "$get": "$.nested.arr[1].x" },
        "quoted_key": { "$get": "$['with-dash'].k" },
        "ctx_var": { "$get": "$ctx.org" },
        "missing_default": { "$get": "$.missing", "default": "fallback" },
        "missing_default_expr": { "$get": "$.missing", "default": { "$get": "$.id" } },
        "missing_null": { "$get": "$.missing" },
        "missing_omitted": { "$get": "$.missing", "omit_if_null": true },
        "null_omitted": { "$get": "$.nothing", "omit_if_null": true },
        "empty_kept_on_omit_null": { "$get": "$.empty", "omit_if_null": true },
        "empty_omitted": { "$get": "$.empty", "omit_if_empty": true },
        "missing_omitted_by_empty": { "$get": "$.missing", "omit_if_empty": true },
        "oob_omitted": { "$get": "$.nested.arr[99].x", "omit_if_null": true }
    }));

    let out = evaluate(&s, &input, &ctx).unwrap();
    assert_eq!(
        out,
        json!({
            "id": "42",
            "arr_first": "hello",
            "arr_second": "world",
            "quoted_key": 7,
            "ctx_var": "DEMO",
            "missing_default": "fallback",
            "missing_default_expr": "42",
            "missing_null": null,
            "empty_kept_on_omit_null": ""
        })
    );
}

#[test]
fn template_and_join() {
    let input = json!({
        "first": "Alice",
        "middle": "",
        "last": "Smith",
        "missing": null,
        "count": 3
    });
    let ctx = EvalContext::default();
    let s = spec(json!({
        "greeting": { "$template": "Dr {$.first} {$.last} ({$.count})" },
        "with_missing": { "$template": "{$.missing} {$.last}" },
        "empty_kept": { "$template": "{$.missing}" },
        "empty_omitted": { "$template": "{$.missing}", "omit_if_empty": true },
        "literal_brace": { "$template": "open {unclosed" },
        "joined": { "$join": ["$.first", "$.middle", "$.missing", "$.last"], "sep": " " },
        "joined_dash": { "$join": ["$.first", { "$template": "#{$.count}" }], "sep": "-" },
        "joined_empty_omitted": { "$join": ["$.middle", "$.missing"], "omit_if_empty": true }
    }));

    let out = evaluate(&s, &input, &ctx).unwrap();
    assert_eq!(
        out,
        json!({
            "greeting": "Dr Alice Smith (3)",
            "with_missing": " Smith",
            "empty_kept": "",
            "literal_brace": "open {unclosed",
            "joined": "Alice Smith",
            "joined_dash": "Alice-#3"
        })
    );
}

#[test]
fn map_lookup_precedence_and_partner_override() {
    let mut base_table = HashMap::new();
    base_table.insert("Slot Available".into(), json!("free"));
    base_table.insert("booked".into(), json!("busy"));
    base_table.insert("_default".into(), json!("busy-unavailable"));

    let mut s = spec(json!({
        "free": { "$map": "$.status_a", "table": "slot_status" },
        "lower": { "$map": "$.status_b", "table": "slot_status", "lowercase": true },
        "fallback": { "$map": "$.status_c", "table": "slot_status" },
        "dir_default": { "$map": "$.status_c", "table": "other", "default": "unknown" },
        "omit_unmapped": { "$map": "$.status_c", "table": "other", "omit_if_unmapped": true }
    }));
    s.value_maps.insert("slot_status".into(), base_table);

    let input = json!({
        "status_a": "Slot Available",
        "status_b": "BOOKED",
        "status_c": "SomethingElse"
    });

    let out = evaluate(&s, &input, &EvalContext::default()).unwrap();
    assert_eq!(
        out,
        json!({
            "free": "free",
            "lower": "busy",
            "fallback": "busy-unavailable",
            "dir_default": "unknown"
        })
    );

    let mut ctx = EvalContext::default();
    let mut partner_table = HashMap::new();
    partner_table.insert("Slot Available".into(), json!("tentative"));
    partner_table.insert("_default".into(), json!("busy-tentative"));
    ctx.value_maps.insert("slot_status".into(), partner_table);

    let out = evaluate(&s, &input, &ctx).unwrap();
    assert_eq!(
        out,
        json!({
            "free": "tentative",
            "lower": "busy",
            "fallback": "busy-tentative",
            "dir_default": "unknown"
        })
    );
}

#[test]
fn each_concat_nested_and_limits() {
    let input = json!({
        "holders": [
            { "id": "1", "display": "Dr A" },
            { "id": "2", "display": "" },
            { "id": "3", "display": "Dr C" }
        ],
        "tags": ["", "gp", "urgent", "extra"],
        "site_id": "S9"
    });
    let s = spec(json!({
        "actors": {
            "$concat": [
                {
                    "$each": "$.holders",
                    "as": "h",
                    "template": {
                        "reference": { "$template": "Practitioner/{$h.id}" },
                        "display": { "$get": "$h.display", "omit_if_empty": true }
                    }
                },
                { "reference": { "$template": "Location/{$.site_id}" } },
                null,
                { "$get": "$.missing", "omit_if_null": true }
            ]
        },
        "clean_tags": {
            "$each": "$.tags",
            "template": { "$get": "$item" },
            "filter_non_empty": true,
            "limit": 2
        },
        "empty_each_omitted": {
            "$each": "$.missing",
            "template": { "$get": "$item" },
            "omit_if_empty": true
        },
        "empty_each_kept": {
            "$each": "$.missing",
            "template": { "$get": "$item" }
        },
        "empty_concat_omitted": {
            "$concat": [null, { "$get": "$.missing", "omit_if_null": true }],
            "omit_if_empty": true
        }
    }));

    let out = evaluate(&s, &input, &EvalContext::default()).unwrap();
    assert_eq!(
        out,
        json!({
            "actors": [
                { "reference": "Practitioner/1", "display": "Dr A" },
                { "reference": "Practitioner/2" },
                { "reference": "Practitioner/3", "display": "Dr C" },
                { "reference": "Location/S9" }
            ],
            "clean_tags": ["gp", "urgent"],
            "empty_each_kept": []
        })
    );

    let bad = spec(json!({ "$each": "$.site_id", "template": { "$get": "$item" } }));
    assert!(matches!(
        evaluate(&bad, &input, &EvalContext::default()),
        Err(MappingError::Eval(_))
    ));
}

#[test]
fn cond_predicates_and_obj_omission() {
    let input = json!({
        "a": "ok",
        "b": "",
        "c": null,
        "flag": true,
        "zero": 0,
        "status": "cancelled",
        "items": [1]
    });
    let s = spec(json!({
        "present_yes": { "$cond": { "if": { "present": "$.a" }, "then": "yes" } },
        "present_empty": { "$cond": { "if": { "present": "$.b" }, "then": "yes" } },
        "present_null": { "$cond": { "if": { "present": "$.c" }, "then": "yes" } },
        "non_empty_no": { "$cond": { "if": { "non_empty": "$.b" }, "then": "yes", "else": "no" } },
        "non_empty_arr": { "$cond": { "if": { "non_empty": "$.items" }, "then": "has_items" } },
        "truthy_flag": { "$cond": { "if": { "truthy": "$.flag" }, "then": 1, "else": 0 } },
        "truthy_zero": { "$cond": { "if": { "truthy": "$.zero" }, "then": 1, "else": 0 } },
        "eq_yes": { "$cond": { "if": { "eq": ["$.status", "cancelled"] }, "then": "cancelled" } },
        "not_yes": { "$cond": { "if": { "not": { "non_empty": "$.b" } }, "then": "is_empty" } },
        "any_yes": { "$cond": { "if": { "any": [{ "present": "$.c" }, { "truthy": "$.flag" }] }, "then": "hit" } },
        "all_no": { "$cond": { "if": { "all": [{ "present": "$.a" }, { "non_empty": "$.b" }] }, "then": "hit" } },
        "obj_omitted": {
            "$obj": {
                "x": { "$get": "$.c", "omit_if_null": true },
                "y": { "$get": "$.b", "omit_if_empty": true }
            },
            "omit_if_empty": true
        },
        "obj_kept": {
            "$obj": {
                "x": { "$get": "$.c", "omit_if_null": true }
            }
        },
        "plain_array_drops_omits": [
            "keep",
            { "$get": "$.c", "omit_if_null": true },
            "also_keep"
        ]
    }));

    let out = evaluate(&s, &input, &EvalContext::default()).unwrap();
    assert_eq!(
        out,
        json!({
            "present_yes": "yes",
            "present_empty": "yes",
            "non_empty_no": "no",
            "non_empty_arr": "has_items",
            "truthy_flag": 1,
            "truthy_zero": 0,
            "eq_yes": "cancelled",
            "not_yes": "is_empty",
            "any_yes": "hit",
            "obj_kept": {},
            "plain_array_drops_omits": ["keep", "also_keep"]
        })
    );
}

#[test]
fn builtin_clinical_functions() {
    let input = json!({
        "d_uk": "15/03/1985",
        "d_dash": "15-03-1985",
        "d_iso": "1985-03-15",
        "d_bad": "not-a-date",
        "appt_date": "21/08/2024",
        "appt_time": "10:20",
        "appt_dur": "15",
        "sched_date": "02/04/2024",
        "sched_start": "09:00",
        "sched_end": "16:00:30",
        "slot_time": "09:00",
        "slot_len": "10",
        "slot_frac": "7.5",
        "slot_bad_len": "abc",
        "notes": "Bring meds",
        "text": "  Mixed Case  "
    });

    let expected_naive = NaiveDateTime::parse_from_str("21/08/2024 10:20", "%d/%m/%Y %H:%M").unwrap();
    let expected_local = Local
        .from_local_datetime(&expected_naive)
        .earliest()
        .map(|dt| dt.fixed_offset())
        .unwrap_or_else(|| expected_naive.and_utc().fixed_offset());
    let expected_start = expected_local.to_rfc3339_opts(SecondsFormat::Secs, true);
    let expected_end = (expected_local + chrono::Duration::try_minutes(15).unwrap())
        .to_rfc3339_opts(SecondsFormat::Secs, true);

    let s = spec(json!({
        "d_uk": { "$fn": "parse_date", "args": { "value": { "$get": "$.d_uk" } } },
        "d_dash": { "$fn": "parse_date", "args": { "value": { "$get": "$.d_dash" } } },
        "d_iso": { "$fn": "parse_date", "args": { "value": { "$get": "$.d_iso" } } },
        "d_bad_omitted": { "$fn": "parse_date", "args": { "value": { "$get": "$.d_bad" } }, "omit_if_null": true },
        "d_bad_null": { "$fn": "parse_date", "args": { "value": { "$get": "$.d_bad" } } },
        "appt_start": {
            "$fn": "local_instant",
            "args": { "date": { "$get": "$.appt_date" }, "time": { "$get": "$.appt_time" } }
        },
        "appt_end": {
            "$fn": "local_instant_plus_mins",
            "args": {
                "date": { "$get": "$.appt_date" },
                "time": { "$get": "$.appt_time" },
                "duration": { "$get": "$.appt_dur" }
            }
        },
        "appt_end_num": {
            "$fn": "local_instant_plus_mins",
            "args": {
                "date": { "$get": "$.appt_date" },
                "time": { "$get": "$.appt_time" },
                "duration": 15
            }
        },
        "appt_end_missing_dur": {
            "$fn": "local_instant_plus_mins",
            "args": {
                "date": { "$get": "$.appt_date" },
                "time": { "$get": "$.appt_time" },
                "duration": { "$get": "$.missing", "omit_if_null": true }
            }
        },
        "appt_end_bad_dur": {
            "$fn": "local_instant_plus_mins",
            "args": {
                "date": { "$get": "$.appt_date" },
                "time": { "$get": "$.appt_time" },
                "duration": "oops"
            }
        },
        "sched_start": {
            "$fn": "utc_datetime",
            "args": { "date": { "$get": "$.sched_date" }, "time": { "$get": "$.sched_start" } }
        },
        "sched_end": {
            "$fn": "utc_datetime",
            "args": { "date": { "$get": "$.sched_date" }, "time": { "$get": "$.sched_end" } }
        },
        "slot_start": { "$fn": "slot_start", "args": { "time": { "$get": "$.slot_time" } } },
        "slot_end": {
            "$fn": "slot_end",
            "args": { "time": { "$get": "$.slot_time" }, "length": { "$get": "$.slot_len" } }
        },
        "slot_end_frac": {
            "$fn": "slot_end",
            "args": { "time": { "$get": "$.slot_time" }, "length": { "$get": "$.slot_frac" } }
        },
        "slot_end_fallback": {
            "$fn": "slot_end",
            "args": { "time": { "$get": "$.slot_time" }, "length": { "$get": "$.slot_bad_len" } }
        },
        "div_notes": { "$fn": "xhtml_div", "args": { "text": { "$get": "$.notes" } } },
        "div_empty": { "$fn": "xhtml_div", "args": { "text": { "$get": "$.missing", "omit_if_null": true } } },
        "lower": { "$fn": "lower", "args": { "value": { "$get": "$.text" } } },
        "upper": { "$fn": "upper", "args": { "value": { "$get": "$.text" } } },
        "trim": { "$fn": "trim", "args": { "value": { "$get": "$.text" } } }
    }));

    let out = evaluate(&s, &input, &EvalContext::default()).unwrap();
    assert_eq!(
        out,
        json!({
            "d_uk": "1985-03-15",
            "d_dash": "1985-03-15",
            "d_iso": "1985-03-15",
            "d_bad_null": null,
            "appt_start": expected_start,
            "appt_end": expected_end,
            "appt_end_num": expected_end,
            "sched_start": "2024-04-02T09:00:00Z",
            "sched_end": "2024-04-02T16:00:30Z",
            "slot_start": "1970-01-01T09:00:00Z",
            "slot_end": "1970-01-01T09:10:00Z",
            "slot_end_frac": "1970-01-01T09:07:30Z",
            "slot_end_fallback": "1970-01-01T09:00:00Z",
            "div_notes": "<div xmlns=\"http://www.w3.org/1999/xhtml\">Bring meds</div>",
            "div_empty": "<div xmlns=\"http://www.w3.org/1999/xhtml\"></div>",
            "lower": "  mixed case  ",
            "upper": "  MIXED CASE  ",
            "trim": "Mixed Case"
        })
    );

    let unknown_fn = spec(json!({ "$fn": "does_not_exist", "args": {} }));
    assert!(matches!(
        evaluate(&unknown_fn, &input, &EvalContext::default()),
        Err(MappingError::Eval(_))
    ));
}

#[test]
fn pack_loading_embedded_and_partner_overlays() {
    let base_json = r#"{
        "name": "patient_v1",
        "version": "1.0.0",
        "target": "fhir-r4b",
        "value_maps": {
            "sex": { "M": "male", "F": "female", "_default": "unknown" }
        },
        "root": {
            "resourceType": "Patient",
            "id": { "$get": "$.id" },
            "gender": { "$map": "$.sex", "table": "sex" },
            "meta": { "source": "edgbaston" }
        }
    }"#;

    let mut pack = MappingPack::from_embedded(&[("patient", base_json)]).unwrap();
    assert!(pack.get("patient").is_ok());
    assert!(pack.get("patient_v1").is_ok());
    assert!(matches!(pack.get("nope"), Err(MappingError::SpecNotFound(_))));

    pack.apply_overlay_spec(OverlaySpec {
        name: "patient".into(),
        version: Some("1.0.1".into()),
        target: None,
        replace: false,
        value_maps: HashMap::from([(
            "sex".into(),
            HashMap::from([("M".into(), json!("other"))]),
        )]),
        root: Some(json!({
            "meta": { "tag": [{ "code": "partner-a" }] },
            "gender": { "$map": "$.sex", "table": "sex", "lowercase": false }
        })),
    });

    let input = json!({ "id": "p1", "sex": "M" });
    let out_by_stem = pack.evaluate("patient", &input, &EvalContext::default()).unwrap();
    let out_by_name = pack.evaluate("patient_v1", &input, &EvalContext::default()).unwrap();
    assert_eq!(out_by_stem, out_by_name);
    assert_eq!(
        out_by_stem,
        json!({
            "resourceType": "Patient",
            "id": "p1",
            "gender": "other",
            "meta": {
                "source": "edgbaston",
                "tag": [{ "code": "partner-a" }]
            }
        })
    );

    pack.apply_overlay_spec(OverlaySpec {
        name: "patient_v1".into(),
        replace: false,
        root: Some(json!({
            "gender": { "$get": "$.custom_gender", "default": "unknown" }
        })),
        ..Default::default()
    });
    let out_replaced_dir = pack
        .evaluate(
            "patient",
            &json!({ "id": "p2", "sex": "M", "custom_gender": "non-binary" }),
            &EvalContext::default(),
        )
        .unwrap();
    assert_eq!(out_replaced_dir["gender"], json!("non-binary"));

    pack.apply_overlay_spec(OverlaySpec {
        name: "patient".into(),
        replace: true,
        target: Some("custom".into()),
        root: Some(json!({ "replaced": true })),
        ..Default::default()
    });
    assert_eq!(
        pack.evaluate("patient_v1", &input, &EvalContext::default())
            .unwrap(),
        json!({ "replaced": true })
    );

    let tmp_base: PathBuf = std::env::temp_dir().join(format!(
        "mapping_engine_test_{}",
        std::process::id()
    ));
    let specs_dir = tmp_base.join("specs");
    let overlay_dir = tmp_base.join("overlays");
    fs::create_dir_all(&specs_dir).unwrap();
    fs::create_dir_all(&overlay_dir).unwrap();

    fs::write(specs_dir.join("patient.json"), base_json).unwrap();
    fs::write(specs_dir.join("README.txt"), "ignore me").unwrap();
    fs::write(
        overlay_dir.join("patient.json"),
        r#"{
            "value_maps": { "sex": { "F": "custom-female" } },
            "root": { "meta": { "tag": [{ "code": "from-dir" }] } }
        }"#,
    )
    .unwrap();

    let mut dir_pack = MappingPack::from_dir(&specs_dir).unwrap();
    dir_pack.apply_overlay_dir(&overlay_dir).unwrap();
    let dir_out = dir_pack
        .evaluate("patient", &json!({ "id": "p9", "sex": "F" }), &EvalContext::default())
        .unwrap();
    assert_eq!(
        dir_out,
        json!({
            "resourceType": "Patient",
            "id": "p9",
            "gender": "custom-female",
            "meta": {
                "source": "edgbaston",
                "tag": [{ "code": "from-dir" }]
            }
        })
    );

    let _ = fs::remove_dir_all(&tmp_base);
}
