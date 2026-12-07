//! Contract tests: defaults, serde round trips, file migration, unknown
//! keys, fingerprint, catalogue consistency and TypeScript export.

mod samples;

use std::collections::BTreeSet;

use serde_json::{json, Value};
use ts_rs::TS;

use crate::catalog::{Catalog, FieldScope};
use crate::model::*;
use crate::result::Evaluation;
use crate::*;

const V1_FIXTURE: &str = include_str!("../../tests/fixtures/project-v1.json");
const V2_FIXTURE: &str = include_str!("../../tests/fixtures/project-v2.json");
const ARCHITECTURE: &str = include_str!("../../../../docs/architecture.md");

// ---------------------------------------------------------------------------
// Entry points and defaults
// ---------------------------------------------------------------------------

#[test]
fn version_is_set() {
    assert!(!version().is_empty());
}

#[test]
fn empty_project_round_trips_and_evaluates() {
    let project = new_project();
    let json = serde_json::to_string(&project).unwrap();
    let out = evaluate_json(&json).unwrap();
    let eval: Evaluation = serde_json::from_str(&out).unwrap();
    assert_eq!(eval.standard, STANDARD);
    assert_eq!(eval.schema_version, SCHEMA_VERSION);
    assert_eq!(eval.summary.total, 0);
    assert!(eval.elements.is_empty() && eval.devices.is_empty() && eval.nodes.is_empty());
    assert_eq!(eval.input_fingerprint, study_fingerprint(&project));
    assert_eq!(eval.study, project.study);
    assert!(eval.configurations.enumerated);
    assert_eq!(
        eval.configurations.max_enumerated_units as usize,
        MAX_ENUMERATED_UNITS
    );
    assert_eq!(eval.diagnostics.len(), 1);
    assert_eq!(eval.diagnostics[0].code, "engine-not-implemented");
}

#[test]
fn default_components_cover_every_kind_once() {
    let kinds: Vec<String> = default_components()
        .iter()
        .map(|c| {
            serde_json::to_value(c).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    let unique: BTreeSet<&String> = kinds.iter().collect();
    assert_eq!(kinds.len(), 13);
    assert_eq!(unique.len(), kinds.len());
    assert_eq!(
        kinds,
        [
            "bus",
            "grid",
            "syncGenerator",
            "asyncResource",
            "reactiveDevice",
            "load",
            "transformer2W",
            "transformer3W",
            "line",
            "breaker",
            "ct",
            "vt",
            "relay"
        ]
    );
}

/// A default must never stand in for a value a calculation needs.
#[test]
fn defaults_cannot_produce_a_pass() {
    for component in default_components() {
        match component {
            Component::Bus(bus) => assert_eq!(bus.nominal_kv, None),
            Component::Grid(grid) => assert_eq!(grid.nominal_kv, None),
            Component::SyncGenerator(g) => {
                assert_eq!(
                    (g.nameplate_mva, g.rated_pf, g.gross_mw_reported),
                    (None, None, None)
                );
                assert_eq!(g.field_forcing, None);
            }
            Component::AsyncResource(r) => {
                assert_eq!((r.unit_mva, r.rated_pf, r.reported_mva), (None, None, None));
                assert_eq!(r.unit_count, 1);
                // No curve is not a flat 1.0: Option 5b is unavailable.
                assert_eq!(r.capability_curve, None);
            }
            Component::ReactiveDevice(d) => assert_eq!(d.rated_mvar, None),
            Component::Load(load) => assert_eq!(load.mva, None),
            Component::Transformer2W(t) => {
                // No silent GSU role, no assumed tap, no assumed resistance.
                assert_eq!(t.role, None);
                assert_eq!(t.detc, None);
                assert_eq!(t.ltc, None);
                assert_eq!(t.impedance.base_mva, None);
                assert_eq!(
                    t.impedance.entry,
                    ImpedanceEntry::ZOnly {
                        z_percent: None,
                        resistance: None
                    }
                );
            }
            Component::Transformer3W(t) => {
                assert_eq!(t.role, None);
                assert_eq!(t.detc, None);
                assert_eq!(t.w1, Winding::default());
                assert_eq!(t.z12, ImpedanceData::default());
            }
            Component::Line(line) => {
                assert_eq!(line.nominal_kv, None);
                assert!(line.export_only);
            }
            Component::Breaker(b) => {
                assert!(!b.normally_open);
                assert_eq!(b.trip_unit, None);
            }
            Component::Ct(ct) => {
                assert_eq!((ct.primary_a, ct.secondary_a), (None, None));
                assert_eq!(ct.basis.source, RatioSource::Unverified);
            }
            Component::Vt(vt) => assert_eq!((vt.ratio_primary, vt.ratio_secondary), (None, None)),
            Component::Relay(relay) => {
                // Simple diagrams keep the ports `i` and `v`.
                let ids: Vec<&str> = relay.inputs.iter().map(|i| i.id.as_str()).collect();
                assert_eq!(ids, ["i", "v"]);
                assert!(
                    matches!(&relay.inputs[0].config, InputConfig::Current(c) if *c == CurrentInputConfig::default())
                );
                assert!(
                    matches!(&relay.inputs[1].config, InputConfig::Voltage(v) if v.vt_ratio.is_none())
                );
                assert!(relay.elements.is_empty());
            }
        }
    }
    assert_eq!(TripUnit::default().plug_a, None);
    assert!(!TripUnit::default().non_adjustable);
}

#[test]
fn study_defaults_follow_the_owner_decisions() {
    let study = StudySettings::default();
    assert_eq!(study.voltage_iteration, VoltageIteration::Exact);
    assert_eq!(
        study.restraint_evaluation,
        RestraintEvaluation::AtFullVoltage
    );
    assert_eq!(
        study.reactive_with_synchronous,
        ReactiveWithSynchronous::Exclude
    );
    assert_eq!(
        serde_json::to_value(&study).unwrap(),
        json!({ "voltageIteration": "exact", "restraintEvaluation": "atFullVoltage", "reactiveWithSynchronous": "exclude" })
    );
}

#[test]
fn element_templates_are_unset_and_distinct() {
    let templates = default_elements();
    let ids: BTreeSet<&str> = templates.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids.len(), 8);
    for template in &templates {
        let element = &template.element;
        assert!(element.enabled && element.trips_generator);
        assert!(element.id.is_empty());
        assert_eq!(element.exclusion, None);
        assert_eq!(element.option_override, None);
        assert_eq!(element.acceptance, None);
        match &element.function {
            ElementFunction::Distance(d) => {
                assert_eq!((d.reach, d.mta_deg), (None, None));
                assert_eq!(element.direction, Direction::TowardTransmission);
                assert_eq!(element.voltage_input.as_deref(), Some("v"));
            }
            ElementFunction::Overcurrent(o) => assert_eq!(o.pickup, None),
            ElementFunction::VoltageRestrained(v) => {
                assert_eq!((v.pickup, v.full_restraint_voltage), (None, None));
                assert_eq!(v.restraint, None);
            }
            ElementFunction::VoltageControlled(v) => assert_eq!(v.control_voltage, None),
        }
    }
    // An element as stored needs only an id and a function.
    let minimal: ProtectionElement =
        serde_json::from_value(json!({ "id": "e", "function": { "type": "overcurrent" } }))
            .unwrap();
    assert!(minimal.enabled && minimal.trips_generator);
    assert_eq!(minimal.direction, Direction::NonDirectional);
    assert_eq!(minimal.applied_on, AppliedOn::Auto);
}

// ---------------------------------------------------------------------------
// Round trips
// ---------------------------------------------------------------------------

#[test]
fn full_project_round_trips() {
    let project = samples::full_project();
    let json = serde_json::to_string_pretty(&project).unwrap();
    let loaded = load_project(&json).unwrap();
    assert_eq!(loaded.project, project);
    assert_eq!(loaded.migrated_from, None);
    assert_eq!(loaded.warnings, []);
    // Writing again gives the same JSON value: nothing is lost or reordered.
    let first: Value = serde_json::from_str(&json).unwrap();
    let second: Value = serde_json::to_value(&loaded.project).unwrap();
    assert_eq!(first, second);
    // The JSON entry points agree.
    let normalized: Value = serde_json::from_str(&normalize_project_json(&json).unwrap()).unwrap();
    assert_eq!(normalized, first);
}

/// The stored version 2 file must keep reading as the same project. When the
/// schema changes on purpose, the fixture is regenerated with
/// `PRC025_WRITE_FIXTURES=<directory> cargo test -p prc025-engine fixture`
/// and reviewed.
#[test]
fn v2_fixture_is_the_full_project() {
    let project = samples::full_project();
    if let Ok(directory) = std::env::var("PRC025_WRITE_FIXTURES") {
        let path = std::path::Path::new(&directory).join("project-v2.json");
        std::fs::write(path, serde_json::to_string_pretty(&project).unwrap() + "\n").unwrap();
    }
    let loaded = load_project(V2_FIXTURE).unwrap();
    assert_eq!(loaded.warnings, []);
    assert_eq!(loaded.migrated_from, None);
    assert_eq!(loaded.project, project);
}

#[test]
fn full_project_exercises_every_variant() {
    let text = serde_json::to_string(&samples::full_project()).unwrap();
    for needle in [
        // impedance entry forms and the required choice
        "\"rAndX\"",
        "\"zAndXOverR\"",
        "\"zOnly\"",
        "\"typicalXOverR\"",
        "\"pureReactance\"",
        // tap changers
        "\"notFitted\"",
        "\"fitted\"",
        "\"ltc\":{",
        // transformer roles
        "\"gsu\"",
        "\"uat\"",
        "\"collector\"",
        "\"interconnection\"",
        "\"other\"",
        // relay inputs
        "\"current\"",
        "\"voltage\"",
        "\"currentInputs\":[\"w2\"]",
        "\"currentInputs\":[\"w1\",\"w2\"]",
        "\"associatedUnits\":[\"g1\"]",
        // element functions and shapes
        "\"distance\"",
        "\"overcurrent\"",
        "\"voltageRestrained\"",
        "\"voltageControlled\"",
        "\"mho\"",
        "\"lens\"",
        "\"quadrilateral\"",
        "\"polygon\"",
        "\"diameterAndOffset\"",
        "\"impedanceArc\"",
        "\"resistiveReach\"",
        "\"perpendicular\"",
        // curves and tolerances
        "\"parametric\"",
        "\"custom\"",
        "\"i2t\"",
        "\"selU4\"",
        "\"percent\"",
        "\"band\"",
        // exclusions, acceptance, simulations, configurations
        "\"e3\"",
        "\"e6\"",
        "\"supervisedElement\":\"e21\"",
        "\"acceptance\":{",
        "\"covers\":[\"multi-winding-transformer\"]",
        "\"remoteEndOfLine\"",
        "\"generatorBus\"",
        "\"operatingConfigurations\":[{",
        // capability curve
        "\"capabilityCurve\":{",
        "\"logLog\"",
    ] {
        assert!(
            text.contains(needle),
            "the sample project does not contain {needle}"
        );
    }
}

#[test]
fn full_evaluation_round_trips() {
    let evaluation = samples::full_evaluation();
    let json = serde_json::to_string(&evaluation).unwrap();
    let back: Evaluation = serde_json::from_str(&json).unwrap();
    assert_eq!(back, evaluation);
    // Keys the user interface and the report rely on.
    let value: Value = serde_json::from_str(&json).unwrap();
    let element = &value["elements"][0];
    for key in [
        "status",
        "statusCode",
        "calculatedStatus",
        "derivation",
        "application",
        "applicationSource",
        "generation",
        "configurations",
        "inputs",
        "settings",
        "options",
        "governingOption",
        "governingBasis",
        "optionsMet",
        "beyondTable1",
        "acceptance",
        "exclusion",
        "assumptions",
        "missing",
        "rxPlot",
        "tccPlot",
        "diagnostics",
    ] {
        assert!(element.get(key).is_some(), "ElementResult has no {key}");
    }
    let option = &element["options"][0];
    for key in [
        "voltage",
        "configurations",
        "governingConfigurationId",
        "limit",
        "restraint",
        "characteristic",
        "marginText",
    ] {
        assert!(option.get(key).is_some(), "OptionResult has no {key}");
    }
    assert_eq!(option["voltage"]["voltageKv"]["text"], "21.896 kV");
    assert_eq!(value["devices"][0]["status"], "reviewRequired");
    assert_eq!(value["nodes"][0]["missingRequired"], 1);
    assert_eq!(value["assumptions"][0]["origin"], "standardWorkedExample");
}

// ---------------------------------------------------------------------------
// File format: partial files, versions, migration, unknown keys
// ---------------------------------------------------------------------------

#[test]
fn partial_project_is_normalised() {
    let out = normalize_project_json(r#"{"schemaVersion":2}"#).unwrap();
    let p: Project = serde_json::from_str(&out).unwrap();
    assert_eq!(p, new_project());
}

#[test]
fn newer_schema_is_rejected() {
    let mut p = new_project();
    p.schema_version = SCHEMA_VERSION + 1;
    let json = serde_json::to_string(&p).unwrap();
    assert!(matches!(
        evaluate_json(&json),
        Err(EngineError::UnsupportedSchema { found, supported }) if found == SCHEMA_VERSION + 1 && supported == SCHEMA_VERSION
    ));
}

#[test]
fn missing_or_invalid_schema_version_is_rejected() {
    for text in [
        "{}",
        r#"{"schemaVersion":0}"#,
        r#"{"schemaVersion":"2"}"#,
        r#"{"schemaVersion":1.5}"#,
        "[]",
        "not json",
    ] {
        assert!(
            matches!(load_project(text), Err(EngineError::InvalidProject(_))),
            "{text} was accepted"
        );
    }
}

#[test]
fn there_is_one_migration_step_per_older_version() {
    // Every version from 1 to the current one loads; the oldest reports the
    // version it was migrated from.
    for version in 1..=SCHEMA_VERSION {
        let loaded = load_project(&format!(r#"{{"schemaVersion":{version}}}"#)).unwrap();
        assert_eq!(loaded.project.schema_version, SCHEMA_VERSION);
        assert_eq!(
            loaded.migrated_from,
            (version < SCHEMA_VERSION).then_some(version)
        );
    }
}

#[test]
fn v1_file_is_migrated() {
    let loaded = load_project(V1_FIXTURE).unwrap();
    let project = &loaded.project;
    assert_eq!(loaded.migrated_from, Some(1));
    assert_eq!(project.schema_version, SCHEMA_VERSION);
    // Every key of the version 1 file was carried over or deliberately
    // replaced: nothing is reported as unknown.
    let unknown: Vec<&LoadWarning> = loaded
        .warnings
        .iter()
        .filter(|w| w.code == "unknown-field")
        .collect();
    assert_eq!(unknown, Vec::<&LoadWarning>::new());

    // Study: renamed value; the version 1 default of the restraint
    // comparison is kept because the file meant it.
    assert_eq!(project.study.voltage_iteration, VoltageIteration::Exact);
    assert_eq!(
        project.study.restraint_evaluation,
        RestraintEvaluation::AtCalculatedVoltage
    );
    assert!(project.operating_configurations.is_empty());

    let component = |id: &str| &project.nodes.iter().find(|n| n.id == id).unwrap().component;

    // Transformer with Z only: the resistance choice is left open (D3).
    let Component::Transformer2W(t1) = component("t1") else {
        panic!()
    };
    assert_eq!(t1.role, Some(TransformerRole::Gsu));
    assert_eq!(t1.impedance.base_mva, Some(903.0));
    assert_eq!(
        t1.impedance.entry,
        ImpedanceEntry::ZOnly {
            z_percent: Some(12.14),
            resistance: None
        }
    );
    assert!(
        matches!(&t1.detc, Some(DetcEntry::Fitted(d)) if d.winding == WindingPort::Hv && d.in_service_kv == Some(346.5))
    );
    assert_eq!(t1.ltc, None);
    assert!(loaded
        .warnings
        .iter()
        .any(|w| w.code == "migration-note"
            && w.path == "nodes[3].component.impedance.entry.resistance"));

    // Transformer with X/R and an on-load tap changer; the absent role takes
    // its version 1 default.
    let Component::Transformer2W(t2) = component("t2") else {
        panic!()
    };
    assert_eq!(t2.role, Some(TransformerRole::Gsu));
    assert_eq!(
        t2.impedance.entry,
        ImpedanceEntry::ZAndXOverR {
            z_percent: Some(8.5),
            x_over_r: Some(30.0)
        }
    );
    // Version 1 had one tap changer per transformer: whether a de-energised
    // tap changer is fitted beside the on-load one is left open, with a note.
    assert_eq!(t2.detc, None);
    assert!(loaded
        .warnings
        .iter()
        .any(|w| w.code == "migration-note" && w.path == "nodes[4].component.detc"));
    assert_eq!(
        t2.ltc,
        Some(Ltc {
            winding: WindingPort::Lv,
            min_kv: Some(31.05),
            max_kv: Some(37.95)
        })
    );

    let Component::Transformer3W(t3) = component("t3") else {
        panic!()
    };
    assert_eq!(t3.role, Some(TransformerRole::Uat));
    assert_eq!(
        t3.w1,
        Winding {
            rated_kv: Some(22.0),
            max_mva: Some(40.0)
        }
    );
    assert_eq!(
        t3.w3,
        Winding {
            rated_kv: Some(4.16),
            max_mva: None
        }
    );

    // Asynchronous resources.
    let Component::AsyncResource(pv1) = component("pv1") else {
        panic!()
    };
    let curve = pv1.capability_curve.as_ref().unwrap();
    assert_eq!(curve.points.len(), 2);
    assert_eq!(curve.reference, "");
    assert!((pv1.reported_mva.unwrap() - 47.5f64.hypot(15.6)).abs() < 1e-12);
    let Component::AsyncResource(pv2) = component("pv2") else {
        panic!()
    };
    assert_eq!(pv2.capability_curve, None);

    // Instrument transformers: absent keys take the version 1 defaults.
    let Component::Ct(ct2) = component("ct2") else {
        panic!()
    };
    assert_eq!(ct2.secondary_a, Some(5.0));
    let Component::Vt(vt1) = component("vt1") else {
        panic!()
    };
    assert_eq!(vt1.ratio_secondary, Some(1.0));

    // Relay: one input per CT named by the elements, wiring re-pointed.
    let Component::Relay(relay) = component("r1") else {
        panic!()
    };
    let ids: Vec<&str> = relay.inputs.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["i", "i2", "v"]);
    for input in &relay.inputs[..2] {
        assert!(matches!(&input.config, InputConfig::Current(c)
            if c.ct_primary_a == Some(25000.0) && c.ct_secondary_a == Some(5.0) && c.nominal_current_a == Some(4.74)));
    }
    assert!(matches!(&relay.inputs[2].config, InputConfig::Voltage(v)
        if v.vt_ratio == Some(200.0) && v.nominal_voltage == Some(110.0) && v.nominal_voltage_form == NominalVoltageForm::SecondaryVolts));
    assert_eq!((relay.base_mva, relay.base_kv), (Some(903.0), Some(22.0)));
    let port_of = |edge: &str| {
        let edge = project.edges.iter().find(|e| e.id == edge).unwrap();
        if edge.from.node == "r1" {
            edge.from.port.clone()
        } else {
            edge.to.port.clone()
        }
    };
    assert_eq!(port_of("s1"), "i");
    assert_eq!(port_of("s2"), "i2");
    assert_eq!(port_of("s3"), "v");

    let element = |id: &str| relay.elements.iter().find(|e| e.id == id).unwrap();
    let e21 = element("e21");
    assert_eq!(e21.current_inputs, ["i"]);
    assert_eq!(e21.voltage_input.as_deref(), Some("v"));
    assert_eq!(e21.option_override.as_deref(), Some("1b"));
    assert_eq!(e21.simulations.len(), 1);
    assert_eq!(e21.simulations[0].max_mvar, Some(1250.0));
    assert_eq!(e21.simulations[0].location, None);
    assert_eq!(
        e21.pickup_tolerance,
        Some(PickupTolerance::Percent {
            minus_percent: Some(5.0),
            plus_percent: Some(5.0)
        })
    );
    let ElementFunction::Distance(distance) = &e21.function else {
        panic!()
    };
    assert_eq!(distance.offset, Some(1.0));
    assert_eq!(
        distance.offset_form,
        OffsetForm::ForwardReachAndReverseOffset
    );
    // Version 1 lens angle 80 (90 = circle, more than 90 = lens) is the
    // comparator limit angle 100 of version 2.
    assert_eq!(distance.comparator_angle_deg, Some(100.0));
    assert!(loaded
        .warnings
        .iter()
        .any(|w| w.code == "migration-note"
            && w.path.ends_with("elements[0].function.comparatorAngleDeg")));
    assert!(
        matches!(&distance.load_encroachment, Some(LoadEncroachment::ImpedanceArc { reach: Some(r), .. }) if *r == 5.0)
    );
    assert_eq!(
        distance.blinders.as_ref().unwrap().measure,
        BlinderMeasure::Perpendicular
    );

    let ElementFunction::VoltageRestrained(restrained) = &element("e51v").function else {
        panic!()
    };
    let points = &restrained.restraint.as_ref().unwrap().points;
    assert_eq!(points.len(), 3);
    assert_eq!((points[1].voltage_pu, points[1].multiple), (0.25, 0.25));

    let e67 = element("e67");
    assert_eq!(e67.current_inputs, ["i2"]);
    assert_eq!(e67.voltage_input, None);
    assert!(
        matches!(&e67.function, ElementFunction::Overcurrent(o) if o.kind == OvercurrentKind::Time51)
    );
    assert!(loaded
        .warnings
        .iter()
        .any(|w| w.path.ends_with("elements[2].direction")));

    let fault_detector = element("e50fd");
    assert_eq!(fault_detector.scheme, SchemeRole::Standalone);
    assert_eq!(
        fault_detector.exclusion.as_ref().unwrap().exclusion,
        ExclusionId::E3
    );
    let overload = element("e51x").exclusion.as_ref().unwrap();
    assert_eq!(
        (overload.exclusion, overload.justification.as_str()),
        (ExclusionId::E6, "Overload element")
    );

    // Trip unit elements have no inputs.
    let Component::Breaker(breaker) = component("b1") else {
        panic!()
    };
    let long_time = &breaker.trip_unit.as_ref().unwrap().elements[0];
    assert_eq!(
        (
            long_time.current_inputs.clone(),
            long_time.pickup_tolerance.clone()
        ),
        (Vec::new(), None)
    );

    // Migrating twice changes nothing: the result is a version 2 file.
    let again = load_project(&serde_json::to_string(project).unwrap()).unwrap();
    assert_eq!(again.project, *project);
    assert_eq!(again.migrated_from, None);
    assert_eq!(again.warnings, []);
}

#[test]
fn unknown_fields_are_reported_and_do_not_stop_loading() {
    let mut value = serde_json::to_value(samples::full_project()).unwrap();
    value["futureKey"] = json!(1);
    value["info"]["plantCode"] = json!("X");
    value["nodes"][0]["component"]["nominalKV"] = json!(345);
    let relay = value["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .position(|n| n["component"]["type"] == "relay")
        .unwrap();
    value["nodes"][relay]["component"]["elements"][0]["function"]["reverseOffset"] = json!(1.0);
    let loaded = load_project(&value.to_string()).unwrap();
    assert_eq!(loaded.project, samples::full_project());
    let mut paths: Vec<String> = loaded
        .warnings
        .iter()
        .map(|w| format!("{}:{}", w.code, w.path))
        .collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            "unknown-field:futureKey".to_string(),
            "unknown-field:info.plantCode".to_string(),
            "unknown-field:nodes[0].component.nominalKV".to_string(),
            format!("unknown-field:nodes[{relay}].component.elements[0].function.reverseOffset"),
        ]
    );
    // The typed entry points ignore the unknown keys without failing.
    assert!(parse_project(&value.to_string()).is_ok());
    let report: Value =
        serde_json::from_str(&load_project_json(&value.to_string()).unwrap()).unwrap();
    assert_eq!(report["warnings"].as_array().unwrap().len(), 4);
    assert_eq!(report["migratedFrom"], Value::Null);
}

#[test]
fn wrong_types_are_errors_not_defaults() {
    // A value of the wrong type is never replaced by a default.
    for text in [
        r#"{"schemaVersion":2,"nodes":[{"id":"b","component":{"type":"bus","nominalKv":"345"}}]}"#,
        r#"{"schemaVersion":2,"nodes":[{"id":"t","component":{"type":"transformer2W","role":"main"}}]}"#,
        r#"{"schemaVersion":2,"nodes":[{"id":"x","component":{"type":"reactor"}}]}"#,
        r#"{"schemaVersion":2,"nodes":[{"component":{"type":"bus"}}]}"#,
    ] {
        assert!(
            matches!(load_project(text), Err(EngineError::InvalidProject(_))),
            "{text} was accepted"
        );
    }
}

// ---------------------------------------------------------------------------
// Fingerprint
// ---------------------------------------------------------------------------

#[test]
fn fingerprint_ignores_layout_and_follows_study_data() {
    let project = samples::full_project();
    let base = study_fingerprint(&project);
    assert_eq!(base.len(), 64);
    assert!(base.chars().all(|c| c.is_ascii_hexdigit()));

    let mut moved = project.clone();
    moved.saved_by = None;
    moved.annotations.clear();
    for node in &mut moved.nodes {
        node.x += 40.0;
        node.y -= 20.0;
        node.rotation = 90;
        node.size = Some(320.0);
        if let Component::Bus(bus) = &mut node.component {
            bus.style = BusStyle::Bar;
        }
    }
    for edge in &mut moved.edges {
        edge.waypoints.clear();
    }
    assert_eq!(study_fingerprint(&moved), base);

    let mut changed = project.clone();
    for node in &mut changed.nodes {
        if let Component::Bus(bus) = &mut node.component {
            bus.nominal_kv = bus.nominal_kv.map(|kv| kv + 1.0);
        }
    }
    assert_ne!(study_fingerprint(&changed), base);

    let mut renamed = project.clone();
    renamed.info.revision.push('A');
    assert_ne!(study_fingerprint(&renamed), base);

    let json = serde_json::to_string(&project).unwrap();
    assert_eq!(study_fingerprint_json(&json).unwrap(), base);
}

// ---------------------------------------------------------------------------
// Catalogue
// ---------------------------------------------------------------------------

fn is_kebab(code: &str) -> bool {
    !code.is_empty()
        && !code.starts_with('-')
        && !code.ends_with('-')
        && code
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[test]
fn catalog_is_complete_and_serialises() {
    let catalog = catalog();
    let back: Catalog = serde_json::from_str(&serde_json::to_string(&catalog).unwrap()).unwrap();
    assert_eq!(back, catalog);

    // Table 1: 34 options, 19 option numbers.
    assert_eq!(catalog.options.len(), 34);
    let ids: BTreeSet<&str> = catalog.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids.len(), 34);
    let numbers: BTreeSet<String> = catalog
        .options
        .iter()
        .map(|o| o.id.trim_end_matches(char::is_alphabetic).to_string())
        .collect();
    assert_eq!(numbers.len(), 19);
    // The simulation options of owner decision D7.
    let simulated: Vec<&str> = catalog
        .options
        .iter()
        .filter(|o| o.voltage_kind == result::VoltageKind::Simulated)
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(
        simulated,
        ["1c", "2c", "7c", "8c", "9c", "14b", "15b", "16b"]
    );

    assert_eq!(catalog.exclusions.len(), 8);
    assert_eq!(
        catalog
            .exclusions
            .iter()
            .map(|e| e.number)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6, 7, 8]
    );
    assert!(catalog
        .exclusions
        .iter()
        .all(|e| e.claimable != (e.id == ExclusionId::E8)));

    assert_eq!(catalog.presets.len(), 4);
    assert!(catalog
        .presets
        .iter()
        .all(|p| !p.verified && p.note.contains("instruction manual")));
    assert_eq!(catalog.element_templates.len(), 8);
    assert_eq!(catalog.max_enumerated_units as usize, MAX_ENUMERATED_UNITS);
    // The register content is written in a later step (owner decision D8).
    assert_eq!(catalog.assumptions, assumptions_register());
}

#[test]
fn codes_are_unique_kebab_case_and_documented() {
    let catalog = catalog();
    let mut seen = BTreeSet::new();
    let codes = catalog
        .diagnostics
        .iter()
        .map(|d| ("diagnostic", d.code.as_str()))
        .chain(
            catalog
                .status_codes
                .iter()
                .map(|s| ("status", s.code.as_str())),
        )
        .chain(
            catalog
                .beyond_table1
                .iter()
                .map(|b| ("beyond Table 1", b.code.as_str())),
        );
    for (kind, code) in codes {
        assert!(is_kebab(code), "{code} is not kebab-case");
        // A code may be both a status code and a diagnostic code only when
        // it names the same condition; within one list it is unique.
        assert!(
            seen.insert((kind, code)),
            "{kind} code {code} is listed twice"
        );
        assert!(
            ARCHITECTURE.contains(&format!("`{code}`")),
            "{kind} code {code} is not documented in docs/architecture.md"
        );
    }
    // Every status has at least one code.
    for status in [
        "compliant",
        "nonCompliant",
        "incomplete",
        "excluded",
        "notApplicable",
        "reviewRequired",
    ] {
        assert!(catalog
            .status_codes
            .iter()
            .any(|s| serde_json::to_value(s.status).unwrap() == status));
    }
}

#[test]
fn field_specs_name_existing_fields() {
    let components: Vec<Value> = default_components()
        .iter()
        .map(|c| serde_json::to_value(c).unwrap())
        .collect();
    let functions: Vec<Value> = default_elements()
        .iter()
        .map(|t| serde_json::to_value(&t.element).unwrap())
        .collect();
    let mut seen = BTreeSet::new();
    for spec in catalog().fields {
        assert!(
            seen.insert((spec.kind.clone(), spec.path.clone())),
            "{} {} is listed twice",
            spec.kind,
            spec.path
        );
        if let (Some(min), Some(max)) = (spec.min, spec.max) {
            assert!(min < max);
        }
        let mut segments = spec.path.split('.').map(|s| s.trim_end_matches("[]"));
        match spec.scope {
            FieldScope::Node => {
                assert_eq!(segments.next(), Some("component"));
                let component = components.iter().find(|c| c["type"] == spec.kind.as_str());
                let component =
                    component.unwrap_or_else(|| panic!("no component kind {}", spec.kind));
                let first = segments.next().unwrap();
                assert!(
                    component.get(first).is_some(),
                    "{} has no field {first}",
                    spec.kind
                );
            }
            FieldScope::Element => {
                let first = segments.next().unwrap();
                let second = segments.next();
                let candidates: Vec<&Value> = functions
                    .iter()
                    .filter(|e| spec.kind.is_empty() || e["function"]["type"] == spec.kind.as_str())
                    .collect();
                assert!(!candidates.is_empty(), "no element function {}", spec.kind);
                assert!(
                    candidates.iter().all(|e| e.get(first).is_some()),
                    "elements have no field {first}"
                );
                if let (true, Some(second)) = (first == "function", second) {
                    assert!(
                        candidates
                            .iter()
                            .any(|e| e["function"].get(second).is_some()),
                        "function {} has no field {second}",
                        spec.kind
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// TypeScript export
// ---------------------------------------------------------------------------

/// The roots of the contract generate their TypeScript declarations and
/// refer to the types the user interface imports. The declaration of every
/// single type is written by the `export_bindings_*` tests that ts-rs
/// generates for each `#[ts(export)]` type.
#[test]
fn contract_roots_export_to_typescript() {
    let cfg = ts_rs::Config::default();
    let project = Project::export_to_string(&cfg).unwrap();
    for name in [
        "schemaVersion",
        "operatingConfigurations",
        "OperatingConfiguration",
        "StudySettings",
        "Annotation",
    ] {
        assert!(project.contains(name), "Project.ts lacks {name}");
    }
    let evaluation = Evaluation::export_to_string(&cfg).unwrap();
    for name in [
        "inputFingerprint",
        "DeviceResult",
        "ElementResult",
        "NodeResult",
        "Assumption",
        "ConfigurationBasis",
    ] {
        assert!(evaluation.contains(name), "Evaluation.ts lacks {name}");
    }
    assert!(Catalog::export_to_string(&cfg)
        .unwrap()
        .contains("FieldSpec"));
    assert!(LoadedProject::export_to_string(&cfg)
        .unwrap()
        .contains("LoadWarning"));
    assert!(ExampleProject::export_to_string(&cfg)
        .unwrap()
        .contains("Project"));
    assert!(Component::export_to_string(&cfg)
        .unwrap()
        .contains("\"transformer3W\""));
    assert!(ImpedanceEntry::export_to_string(&cfg)
        .unwrap()
        .contains("zPercent"));
}
