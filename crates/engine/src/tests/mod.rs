//! Contract tests: defaults, serde round trips, file migration, unknown
//! keys, fingerprint, catalogue consistency and TypeScript export.

mod acceptance;
mod alterations;
mod basis;
mod basis_doc;
mod configurations;
mod confirmation;
mod contract;
mod limits;
mod location;
mod samples;
mod settings;

use std::collections::BTreeSet;

use serde_json::{json, Value};
use ts_rs::TS;

use crate::catalog::{Catalog, FieldScope};
use crate::model::*;
use crate::result::{ConfigurationBasis, Evaluation};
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
    // No unit and no dependence: no state is generated (architecture 7,
    // item 16).
    assert_eq!(eval.configurations, ConfigurationBasis::default());
    assert_eq!(eval.diagnostics.len(), 1);
    assert_eq!(
        eval.diagnostics[0].code,
        crate::catalog::DiagnosticCode::EngineNotImplemented
    );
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
                // No silent count of 1 (finding V-08).
                assert_eq!(r.unit_count, None);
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
            Component::Line(line) => assert_eq!(line.nominal_kv, None),
            Component::Breaker(b) => {
                assert!(!b.normally_open);
                assert_eq!(b.trip_unit, None);
            }
            Component::Ct(ct) => {
                assert_eq!((ct.primary_a, ct.secondary_a), (None, None));
                // No silent wye connection (finding V-08).
                assert_eq!(ct.connection, None);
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
                    matches!(&relay.inputs[1].config, InputConfig::Voltage(v) if v.vt_ratio.is_none() && v.nominal_voltage_basis.is_none())
                );
                assert!(relay.elements.is_empty());
            }
        }
    }
    assert_eq!(TripUnit::default().plug_a, None);
    assert!(!TripUnit::default().non_adjustable);

    // Finding V-08: five values that a calculation reads had a default that
    // could turn a fail into a pass. A file that does not hold them is read
    // as "not entered": never as wye CTs, a line-to-line voltage, one unit
    // or an offset of zero.
    let ct: Ct = serde_json::from_value(json!({ "primaryA": 25000.0, "secondaryA": 5.0 })).unwrap();
    assert_eq!(ct.connection, None);
    let resource: AsyncResource = serde_json::from_value(json!({ "unitMva": 2.5 })).unwrap();
    assert_eq!(resource.unit_count, None);
    let input: VoltageInputConfig =
        serde_json::from_value(json!({ "nominalVoltage": 66.4 })).unwrap();
    assert_eq!(input.nominal_voltage_basis, None);
    let controlled: VoltageControlledSettings =
        serde_json::from_value(json!({ "controlVoltage": 50.0 })).unwrap();
    assert_eq!(controlled.voltage_unit, None);
    let restrained: VoltageRestrainedSettings =
        serde_json::from_value(json!({ "fullRestraintVoltage": 115.0 })).unwrap();
    assert_eq!(restrained.voltage_unit, None);
    let distance: DistanceSettings =
        serde_json::from_value(json!({ "shape": "mho", "reach": 8.3, "mtaDeg": 85.0 })).unwrap();
    assert_eq!(distance.offset, None);
    // An explicit zero is an entry.
    let through_origin: DistanceSettings =
        serde_json::from_value(json!({ "reach": 8.3, "offset": 0.0 })).unwrap();
    assert_eq!(through_origin.offset, Some(0.0));

    // What the user determines has no default, and a conversion the
    // tool cannot derive has no default value. An element as stored holds
    // no override; an override has no kind until it is given one; an
    // override with its kind alone enters nothing; a criterion entered
    // with one component holds "not entered" in the other, never zero.
    let element: ProtectionElement =
        serde_json::from_value(json!({ "id": "e", "function": { "type": "distance" } })).unwrap();
    assert_eq!(element.element_override, None);
    assert_eq!(element.exclusion, None);
    assert_eq!(element.delta_ct_conversion, None);
    assert!(serde_json::from_value::<ElementOverride>(json!({})).is_err());
    let bare: ElementOverride = serde_json::from_value(json!({ "kind": "calculation" })).unwrap();
    assert_eq!(
        bare,
        ElementOverride {
            kind: OverrideKind::Calculation,
            application: None,
            option: None,
            units_behind: None,
            load: None,
            voltage_kv: None,
            statement_type: None,
            reason: String::new(),
            reference: String::new(),
            by: String::new(),
            date: String::new(),
        }
    );
    let load: EnteredLoad = serde_json::from_value(json!({ "criterionMw": 805.0 })).unwrap();
    assert_eq!(
        (load.criterion_mw, load.criterion_mvar),
        (Some(805.0), None)
    );
    assert_eq!(
        DeltaCtConversion::default(),
        DeltaCtConversion {
            factor: None,
            angle_deg: None,
            reference: String::new()
        }
    );
    let simulation = SimulationResult::default();
    assert!(simulation.case.is_empty() && simulation.location.is_none());

    // Finding V-20: the tolerances on the side that favours Option 5b and
    // the checks of Exclusions 6 and 7 have no default. A tolerance entered
    // without its low-side value, or a time tolerance with one of its two
    // terms, holds "not entered" there, never zero.
    let percent: PickupTolerance =
        serde_json::from_value(json!({ "type": "percent", "plusPercent": 5.0 })).unwrap();
    assert_eq!(
        percent,
        PickupTolerance::Percent {
            minus_percent: None,
            plus_percent: Some(5.0)
        }
    );
    let band: PickupTolerance =
        serde_json::from_value(json!({ "type": "band", "mustTripMultiple": 1.2 })).unwrap();
    assert_eq!(
        band,
        PickupTolerance::Band {
            no_trip_multiple: None,
            must_trip_multiple: Some(1.2),
            curve_multiples_of: None,
        }
    );
    let time: TimeTolerance = serde_json::from_value(json!({ "minusPercent": 5.0 })).unwrap();
    assert_eq!((time.minus_percent, time.minus_seconds), (Some(5.0), None));
    assert_eq!(
        TimeTolerance::default(),
        TimeTolerance {
            minus_percent: None,
            minus_seconds: None
        }
    );
    // An explicit zero is an entry and states "no tolerance".
    let none: TimeTolerance =
        serde_json::from_value(json!({ "minusPercent": 0.0, "minusSeconds": 0.0 })).unwrap();
    assert_eq!(
        (none.minus_percent, none.minus_seconds),
        (Some(0.0), Some(0.0))
    );
    for template in default_elements() {
        assert_eq!(template.element.pickup_tolerance, None, "{}", template.id);
        assert_eq!(template.element.time_tolerance, None, "{}", template.id);
    }
}

/// The defaults of the four compliance choices are decisions of the owner:
/// the answers of 2026-12-13 to questions 1 to 4 ("the defaults stand as
/// written") and of 2026-12-20 ("Vector sum as default"). They are held
/// here by name against `catalog().choices`, the one place a default is
/// stored: the model holds none
/// (`compliance_choices_are_null_until_entered`), and the rules are held
/// against the catalogue word for word (`choices_match_the_architecture`),
/// so that without this test a default could be changed in both together
/// and no test would say whose decision it was.
///
/// Fails when a default of the catalogue differs from the owner's
/// decision, when a choice is added, removed or moved to another field
/// without a decision recorded here, when a default is no option of its
/// choice or carries no reason, when the other option is not described
/// for the reader, or when the record of a new project states another
/// option for a choice or marks the default as a selection of the user.
#[test]
fn study_defaults_follow_the_owner_decisions() {
    use crate::result::{BasisKind, BasisSource};
    let decided = [
        (
            "restrained-overcurrent-voltage",
            "study.restraintEvaluation",
            "atFullVoltage",
        ),
        (
            "capability-sum",
            "study.capabilitySum",
            "vectorAtRatedPowerFactor",
        ),
        (
            "reactive-devices-with-synchronous",
            "study.reactiveWithSynchronous",
            "exclude",
        ),
        (
            "parallel-export-paths",
            "study.parallelExportPaths",
            "allConnectedGeneration",
        ),
    ];
    let catalog = catalog();
    let defaults: Vec<(String, &str, &str)> = (catalog.choices.iter())
        .map(|choice| {
            (
                choice.id.to_string(),
                choice.field.as_str(),
                choice.default_option.as_str(),
            )
        })
        .collect();
    assert_eq!(
        defaults,
        decided.map(|(id, field, option)| (id.to_string(), field, option))
    );

    // Nothing is entered in a new project: the record states each default,
    // as a default of the software and never as a selection.
    let project = new_project();
    let entered = serde_json::to_value(&project.study).unwrap();
    let record = evaluate(&project).basis;
    for (choice, (id, field, option)) in catalog.choices.iter().zip(decided) {
        let stored = field.strip_prefix("study.").unwrap();
        assert!(entered[stored].is_null(), "{id}: the model holds a default");
        let defaults = choice.options.iter().filter(|o| o.id == option).count();
        assert_eq!(
            defaults, 1,
            "{id}: {option} is not one option of the choice"
        );
        assert!(!choice.default_reason.trim().is_empty(), "{id}");
        // The reader is told what the other option changes.
        assert_eq!(choice.options.len(), 2, "{id}");
        assert!(!choice.conservative_note.trim().is_empty(), "{id}");
        let key = format!("choice:{id}");
        let stated: Vec<_> = record.iter().filter(|entry| entry.key == key).collect();
        assert_eq!(stated.len(), 1, "{key}");
        assert_eq!(stated[0].kind, BasisKind::Choice, "{key}");
        assert_eq!(stated[0].state, option, "{key}");
        assert_eq!(stated[0].source, BasisSource::SoftwareDefault, "{key}");
    }
}

/// Architecture 22.2, 19.3 (item 7) and 20.1: each of the four compliance
/// choices is one typed field of the study settings that is `null` until
/// the user enters it. The model holds no default of its own: the
/// default is that of the catalogue, and "not entered" stays distinct from
/// the same option entered.
#[test]
fn compliance_choices_are_null_until_entered() {
    let study = StudySettings::default();
    assert_eq!(
        (
            study.restraint_evaluation,
            study.capability_sum,
            study.reactive_with_synchronous,
            study.parallel_export_paths
        ),
        (None, None, None, None)
    );
    let written = json!({ "restraintEvaluation": null, "capabilitySum": null, "reactiveWithSynchronous": null, "parallelExportPaths": null });
    assert_eq!(serde_json::to_value(&study).unwrap(), written);
    assert_eq!(new_project().study, study);
    // Absent and `null` both read as "not entered".
    assert_eq!(
        serde_json::from_value::<StudySettings>(json!({})).unwrap(),
        study
    );
    assert_eq!(
        serde_json::from_value::<StudySettings>(written).unwrap(),
        study
    );

    let catalog = catalog();
    assert_eq!(catalog.choices.len(), 4);
    for choice in &catalog.choices {
        let key = choice.field.strip_prefix("study.").unwrap();
        // The option that is the default of the catalogue, entered, is not
        // the field left open: the record tells the two apart.
        let text =
            json!({ "schemaVersion": SCHEMA_VERSION, "study": { key: choice.default_option } })
                .to_string();
        let loaded = load_project(&text).unwrap();
        assert_eq!(loaded.warnings, [], "{key}");
        assert_ne!(loaded.project.study, study, "{key}");
        let saved = serde_json::to_value(&loaded.project).unwrap();
        assert_eq!(saved["study"][key], json!(choice.default_option));
        let others = saved["study"].as_object().unwrap();
        assert!(others.iter().all(|(k, v)| k == key || v.is_null()));
        assert_ne!(
            study_fingerprint(&loaded.project),
            study_fingerprint(&new_project())
        );
        // A value that is no option of the choice does not load: no state
        // exists in which a selection is replaced by a default.
        let wrong = json!({ "schemaVersion": SCHEMA_VERSION, "study": { key: "notAnOption" } });
        let message = invalid_project(&wrong.to_string());
        assert!(
            message.starts_with(&format!("{}: unknown variant", choice.field)),
            "{message}"
        );
    }

    // The setting of the voltage iteration is no part of the model: the
    // closed form is the only method (architecture 8.5). A file that still
    // holds the key loads, and the key is reported and not kept.
    let old = json!({ "schemaVersion": SCHEMA_VERSION, "study": { "voltageIteration": "exact" } });
    let loaded = load_project(&old.to_string()).unwrap();
    assert_eq!(loaded.project, new_project());
    assert!(has_warning(
        &loaded,
        "unknown-field",
        "study.voltageIteration"
    ));
}

#[test]
fn element_templates_are_unset_and_distinct() {
    let templates = default_elements();
    let ids: BTreeSet<&str> = templates.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids.len(), 8);
    for template in &templates {
        let element = &template.element;
        assert!(element.enabled);
        assert!(element.id.is_empty());
        assert_eq!(element.exclusion, None);
        assert_eq!(element.element_override, None);
        match &element.function {
            ElementFunction::Distance(d) => {
                assert_eq!((d.reach, d.mta_deg, d.offset), (None, None, None));
                assert_eq!(element.direction, Direction::TowardTransmission);
                assert_eq!(element.voltage_input.as_deref(), Some("v"));
            }
            ElementFunction::Overcurrent(o) => assert_eq!(o.pickup, None),
            ElementFunction::VoltageRestrained(v) => {
                assert_eq!((v.pickup, v.full_restraint_voltage), (None, None));
                assert_eq!(v.restraint, None);
                assert_eq!(v.voltage_unit, None);
            }
            ElementFunction::VoltageControlled(v) => {
                assert_eq!((v.control_voltage, v.voltage_unit), (None, None))
            }
        }
    }
    // An element as stored needs only an id and a function.
    let minimal: ProtectionElement =
        serde_json::from_value(json!({ "id": "e", "function": { "type": "overcurrent" } }))
            .unwrap();
    assert!(minimal.enabled);
    assert_eq!(minimal.direction, Direction::NonDirectional);
    // It states nothing about its application and claims nothing: the
    // override and the exclusion claim are written as `null`.
    let written = serde_json::to_value(&minimal).unwrap();
    assert_eq!(written["elementOverride"], Value::Null);
    assert_eq!(written["exclusion"], Value::Null);
    let keys: Vec<&str> = written
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "currentInputs",
            "deltaCtConversion",
            "direction",
            "elementOverride",
            "enabled",
            "exclusion",
            "function",
            "id",
            "label",
            "notes",
            "pickupTolerance",
            "settingGroup",
            "simulations",
            "timeTolerance",
            "voltageInput"
        ]
    );
}

// ---------------------------------------------------------------------------
// The user's determination, assumptions and notes
// ---------------------------------------------------------------------------

/// The values of a TypeScript union of string literals, in the order
/// declared: the closed list of a plain enumeration of the contract.
fn union_values(declaration: &str) -> Vec<String> {
    let body = declaration.rsplit_once(" = ").expect("a type alias").1;
    body.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The rows of the table of the rules that begins with `header`.
fn rows_under(section: &'static str, header: &str) -> Vec<Vec<&'static str>> {
    assert!(section.contains(header), "the rules have no table {header}");
    section
        .lines()
        .skip_while(|line| !line.starts_with(header))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .map(cells)
        .collect()
}

/// The names in code form of the first cell of every row, in order.
fn first_names(rows: &[Vec<&'static str>]) -> Vec<String> {
    rows.iter()
        .flat_map(|row| code_names(row[0]))
        .map(str::to_string)
        .collect()
}

/// The keys of the JSON form of a value, in the order the type declares
/// them.
fn keys_in_order<T: serde::Serialize>(value: &T) -> Vec<String> {
    let text = serde_json::to_string(value).unwrap();
    let object = serde_json::to_value(value).unwrap();
    let mut keys: Vec<(usize, String)> = object
        .as_object()
        .unwrap()
        .keys()
        .map(|key| {
            let at = text.find(&format!("\"{key}\":")).unwrap();
            (at, key.clone())
        })
        .collect();
    keys.sort();
    keys.into_iter().map(|(_, key)| key).collect()
}

/// Architecture 16.4: the override record of the model has the fields, the
/// kinds and the statement types of the rules, under their names and in
/// their order, and the nine applications of section 6.
#[test]
fn override_model_matches_the_architecture() {
    let section = rules_between(
        "### 16.4 The user's determination",
        "## 17. Result contract",
    );
    let cfg = ts_rs::Config::default();

    let kinds = first_names(&rows_under(section, "| `kind` | The user determines |"));
    assert_eq!(kinds, ["calculation", "notSubject", "ownEvaluation"]);
    assert_eq!(
        union_values(&OverrideKind::export_to_string(&cfg).unwrap()),
        kinds
    );

    let statements = first_names(&rows_under(
        section,
        "| `statementType` | Statement | Passage |",
    ));
    assert_eq!(
        statements,
        [
            "notLoadResponsive",
            "transmissionLine",
            "doesNotTripGenerator",
            "schemeCannotTripOnLossOfComms"
        ]
    );
    assert_eq!(
        union_values(&StatementType::export_to_string(&cfg).unwrap()),
        statements
    );

    let fields = first_names(&rows_under(section, "| Field | Kind | Content |"));
    let entered = ElementOverride {
        kind: OverrideKind::Calculation,
        application: Some(Application::GsuHybrid),
        option: Some("7a".to_string()),
        units_behind: Some(vec!["g1".to_string()]),
        load: Some(EnteredLoad {
            criterion_mw: Some(805.0),
            criterion_mvar: Some(-12.5),
        }),
        voltage_kv: Some(20.81),
        statement_type: Some(StatementType::TransmissionLine),
        reason: "r".to_string(),
        reference: "d".to_string(),
        by: "b".to_string(),
        date: "2026-01-15".to_string(),
    };
    assert_eq!(keys_in_order(&entered), fields);
    assert_eq!(fields.len(), 11);
    let load = entered.load.clone().unwrap();
    assert_eq!(keys_in_order(&load), ["criterionMw", "criterionMvar"]);
    for name in ["EnteredLoad", "criterionMw", "criterionMvar"] {
        assert!(section.contains(&format!("`{name}`")), "{name}");
    }
    // The record round trips as entered, a negative Reactive Power included.
    let back: ElementOverride =
        serde_json::from_value(serde_json::to_value(&entered).unwrap()).unwrap();
    assert_eq!(back, entered);

    let applications = union_values(&Application::export_to_string(&cfg).unwrap());
    assert_eq!(
        applications,
        [
            "syncGenerator",
            "asyncGenerator",
            "gsuSync",
            "gsuAsync",
            "gsuHybrid",
            "uat",
            "interconnectionSync",
            "interconnectionAsync",
            "interconnectionHybrid"
        ]
    );
    let location = rules_between(
        "## 6. Application by location",
        "## 7. Operating configurations",
    );
    for application in &applications {
        assert!(
            location.contains(&format!("`{application}`")),
            "section 6 does not name {application}"
        );
    }
}

/// Architecture 16.4, 20.1 and 20.2 (step 4): an override is stored as
/// entered. "Not entered" is `null` and differs from zero, from an empty
/// list and from an empty criterion; a value outside a closed list, a wrong
/// type or an override without its kind does not load.
#[test]
fn element_override_is_stored_as_entered() {
    const AT: &str = "nodes[0].component.elements[0].elementOverride";
    let project = |element_override: Value| {
        json!({ "schemaVersion": SCHEMA_VERSION, "nodes": [{ "id": "r", "component": {
            "type": "relay",
            "elements": [{ "id": "e", "function": { "type": "overcurrent" }, "elementOverride": element_override }]
        }}]})
        .to_string()
    };
    let read = |element_override: Value| -> Option<ElementOverride> {
        let loaded = load_project(&project(element_override)).unwrap();
        assert_eq!(loaded.warnings, []);
        let Component::Relay(relay) = &loaded.project.nodes[0].component else {
            panic!()
        };
        relay.elements[0].element_override.clone()
    };

    // Nothing determined by the user.
    assert_eq!(read(Value::Null), None);

    // The kind alone: nothing else is entered, and every key is written.
    let bare = read(json!({ "kind": "ownEvaluation" })).unwrap();
    assert_eq!(
        serde_json::to_value(&bare).unwrap(),
        json!({ "kind": "ownEvaluation", "application": null, "option": null, "unitsBehind": null,
                "load": null, "voltageKv": null, "statementType": null,
                "reason": "", "reference": "", "by": "", "date": "" })
    );

    // A criterion is entered when the object is present, also without its
    // components; a list of units is entered when it is present, also
    // empty. Zero is a value and not "not entered".
    let entered = read(json!({ "kind": "calculation", "load": {}, "unitsBehind": [] })).unwrap();
    assert_eq!(entered.load, Some(EnteredLoad::default()));
    assert_eq!(entered.units_behind, Some(Vec::new()));
    let zero = read(json!({ "kind": "calculation", "voltageKv": 0.0,
                            "load": { "criterionMw": 0.0, "criterionMvar": null } }))
    .unwrap();
    assert_eq!(zero.voltage_kv, Some(0.0));
    assert_eq!(
        zero.load,
        Some(EnteredLoad {
            criterion_mw: Some(0.0),
            criterion_mvar: None
        })
    );

    // An override without its kind does not load.
    assert_eq!(
        invalid_project(&project(json!({}))),
        format!("{AT}: missing field `kind`")
    );

    for (value, path, message) in [
        (json!("notSubject"), AT.to_string(), "invalid type: string"),
        (
            json!({ "kind": null }),
            format!("{AT}.kind"),
            "invalid type: null",
        ),
        (
            json!({ "kind": "election" }),
            format!("{AT}.kind"),
            "unknown variant `election`",
        ),
        (
            json!({ "kind": "calculation", "application": "gsu" }),
            format!("{AT}.application"),
            "unknown variant `gsu`",
        ),
        (
            json!({ "kind": "notSubject", "statementType": "notLoadResponsiv" }),
            format!("{AT}.statementType"),
            "unknown variant `notLoadResponsiv`",
        ),
        (
            json!({ "kind": "calculation", "voltageKv": "20.81" }),
            format!("{AT}.voltageKv"),
            "invalid type: string",
        ),
        (
            json!({ "kind": "calculation", "load": { "criterionMw": "805" } }),
            format!("{AT}.load.criterionMw"),
            "invalid type: string",
        ),
        (
            json!({ "kind": "calculation", "unitsBehind": "g1" }),
            format!("{AT}.unitsBehind"),
            "invalid type: string",
        ),
        (
            json!({ "kind": "calculation", "reason": null }),
            format!("{AT}.reason"),
            "invalid type: null",
        ),
    ] {
        let text = invalid_project(&project(value));
        assert!(text.starts_with(&format!("{path}: {message}")), "{text}");
    }

    // A key the record does not have is reported and not kept.
    let loaded = load_project(&project(
        json!({ "kind": "calculation", "option": "1a", "acceptedBy": "B. Reviewer" }),
    ))
    .unwrap();
    assert_eq!(loaded.warnings.len(), 1);
    assert!(has_warning(
        &loaded,
        "unknown-field",
        &format!("{AT}.acceptedBy")
    ));
}

/// Architecture 22.4 and 20.1: the assumptions and the notes of the
/// user are two lists of the project, empty until an entry is made,
/// with the fields of the rules under their names.
#[test]
fn assumptions_and_notes_are_lists_of_the_project() {
    let empty = serde_json::to_value(new_project()).unwrap();
    assert_eq!(empty["assumptions"], json!([]));
    assert_eq!(empty["basisNotes"], json!([]));

    let section = rules_between(
        "### 22.4 Assumptions and notes of the user",
        "### 22.5 What the report prints",
    );
    let assumption = UserAssumption {
        id: "ua-1".to_string(),
        title: "t".to_string(),
        statement: "s".to_string(),
        applies_to: vec!["e21".to_string()],
        reference: "d".to_string(),
        by: "b".to_string(),
        date: "2026-01-15".to_string(),
    };
    assert_eq!(
        keys_in_order(&assumption),
        first_names(&rows_under(
            section,
            "| Field of `UserAssumption` (`Project.assumptions`) |"
        ))
    );
    let note = BasisNote {
        entry: "choice:capability-sum".to_string(),
        text: "t".to_string(),
        written_for: "vectorAtRatedPowerFactor".to_string(),
        by: "b".to_string(),
        date: "2026-01-20".to_string(),
    };
    assert_eq!(
        keys_in_order(&note),
        first_names(&rows_under(
            section,
            "| Field of `BasisNote` (`Project.basisNotes`) |"
        ))
    );

    // An entry holds what was entered and nothing else; what makes an
    // assumption incomplete is decided by the evaluation, not by the file.
    let text = json!({ "schemaVersion": SCHEMA_VERSION,
        "assumptions": [{ "id": "ua-1", "statement": "The tie breaker stays open." }],
        "basisNotes": [{ "entry": "assumption:switching-state-as-drawn", "text": "Interlock K-12." }] })
    .to_string();
    let loaded = load_project(&text).unwrap();
    assert_eq!(loaded.warnings, []);
    assert_eq!(
        loaded.project.assumptions,
        [UserAssumption {
            id: "ua-1".to_string(),
            statement: "The tie breaker stays open.".to_string(),
            ..UserAssumption::default()
        }]
    );
    assert_eq!(
        loaded.project.basis_notes,
        [BasisNote {
            entry: "assumption:switching-state-as-drawn".to_string(),
            text: "Interlock K-12.".to_string(),
            ..BasisNote::default()
        }]
    );
    let saved = serde_json::to_value(&loaded.project).unwrap();
    assert_eq!(
        saved["assumptions"][0],
        json!({ "id": "ua-1", "title": "", "statement": "The tie breaker stays open.",
                "appliesTo": [], "reference": "", "by": "", "date": "" })
    );
    assert_eq!(
        saved["basisNotes"][0],
        json!({ "entry": "assumption:switching-state-as-drawn", "text": "Interlock K-12.",
                "writtenFor": "", "by": "", "date": "" })
    );

    // A wrong type is refused with its path; an unknown key is reported.
    let wrong = json!({ "schemaVersion": SCHEMA_VERSION, "assumptions": [{ "id": "ua-1", "appliesTo": "e21" }] });
    let message = invalid_project(&wrong.to_string());
    assert!(
        message.starts_with("assumptions[0].appliesTo: invalid type: string"),
        "{message}"
    );
    let wrong = json!({ "schemaVersion": SCHEMA_VERSION, "basisNotes": { "entry": "x" } });
    let message = invalid_project(&wrong.to_string());
    assert!(
        message.starts_with("basisNotes: invalid type: map"),
        "{message}"
    );
    let unknown = json!({ "schemaVersion": SCHEMA_VERSION, "basisNotes": [{ "entry": "x", "current": true }] });
    let loaded = load_project(&unknown.to_string()).unwrap();
    assert_eq!(loaded.warnings.len(), 1);
    assert!(has_warning(
        &loaded,
        "unknown-field",
        "basisNotes[0].current"
    ));
}

/// The statements and selections that left the model with the
/// simplification of the rules (plan, section 6.1): the typed project does
/// not hold them. A file of the current format that still has such a key
/// loads, the key is reported as unknown and is not kept, and the element
/// or component reads as one without it: nothing is taken out of the study
/// and no option is elected by a key the model does not know.
#[test]
fn removed_statements_are_not_read() {
    let text = json!({ "schemaVersion": SCHEMA_VERSION,
        "study": { "voltageIteration": "standardOnePercent" },
        "nodes": [
            { "id": "g", "component": { "type": "syncGenerator", "notCountedBasis": "Emergency diesel" } },
            { "id": "pv", "component": { "type": "asyncResource", "notCountedBasis": "Test unit" } },
            { "id": "l", "component": { "type": "line", "exportOnly": false, "exportBasis": "Networked" } },
            { "id": "b", "component": { "type": "breaker", "normallyOpen": true, "normallyOpenBasis": "Interlock" } },
            { "id": "r", "component": { "type": "relay", "elements": [{
                "id": "e", "function": { "type": "overcurrent" },
                "scheme": "commSchemeSupervisorNoTripOnLoss", "schemeBasis": "Blocking scheme",
                "appliedOn": "uat", "appliedOnBasis": "Feeder",
                "tripsGenerator": false, "tripsGeneratorBasis": "Feeder trip only",
                "notLoadResponsive": "Ground element", "notLoadResponsiveReference": "Settings file",
                "optionOverride": "13a",
                "acceptance": { "acceptedBy": "B. Reviewer", "covers": ["multi-winding-transformer"] }
            }] } }
        ] })
    .to_string();
    let loaded = load_project(&text).unwrap();
    let mut unknown: Vec<&str> = loaded
        .warnings
        .iter()
        .inspect(|w| assert_eq!(w.code, "unknown-field", "{w:?}"))
        .map(|w| w.path.as_str())
        .collect();
    unknown.sort_unstable();
    let mut expected = vec![
        "study.voltageIteration",
        "nodes[0].component.notCountedBasis",
        "nodes[1].component.notCountedBasis",
        "nodes[2].component.exportOnly",
        "nodes[2].component.exportBasis",
        "nodes[3].component.normallyOpenBasis",
        "nodes[4].component.elements[0].scheme",
        "nodes[4].component.elements[0].schemeBasis",
        "nodes[4].component.elements[0].appliedOn",
        "nodes[4].component.elements[0].appliedOnBasis",
        "nodes[4].component.elements[0].tripsGenerator",
        "nodes[4].component.elements[0].tripsGeneratorBasis",
        "nodes[4].component.elements[0].notLoadResponsive",
        "nodes[4].component.elements[0].notLoadResponsiveReference",
        "nodes[4].component.elements[0].optionOverride",
        "nodes[4].component.elements[0].acceptance",
    ];
    expected.sort_unstable();
    assert_eq!(unknown, expected);

    let project = &loaded.project;
    assert_eq!(project.study, StudySettings::default());
    let component = |index: usize| &project.nodes[index].component;
    assert_eq!(
        *component(0),
        Component::SyncGenerator(SyncGenerator::default())
    );
    assert_eq!(
        *component(1),
        Component::AsyncResource(AsyncResource::default())
    );
    assert_eq!(*component(2), Component::Line(Line::default()));
    // The device is still drawn open: that is the drawing, not a statement.
    assert_eq!(
        *component(3),
        Component::Breaker(Breaker {
            normally_open: true,
            trip_unit: None
        })
    );
    let Component::Relay(relay) = component(4) else {
        panic!()
    };
    let plain: ProtectionElement =
        serde_json::from_value(json!({ "id": "e", "function": { "type": "overcurrent" } }))
            .unwrap();
    assert_eq!(relay.elements, [plain]);
    assert_eq!(relay.elements[0].element_override, None);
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
        // exclusions, simulations, configurations
        "\"e3\"",
        "\"e6\"",
        "\"supervisedElement\":\"e21\"",
        "\"remoteEndOfLine\"",
        "\"generatorBus\"",
        "\"operatingConfigurations\":{\"dependences\":[{",
        "\"runsOnlyWith\":[\"g1\"]",
        "\"changes\":[{",
        "\"evaluated\":false",
        "\"realPower\":[{",
        "\"confirmation\":{",
        "\"migrationNotes\":[{",
        // capability curve
        "\"capabilityCurve\":{",
        "\"logLog\"",
        // compliance choices: entered, entered with the default of the
        // catalogue, and not entered
        "\"restraintEvaluation\":\"atCalculatedVoltage\"",
        "\"capabilitySum\":\"vectorAtRatedPowerFactor\"",
        "\"reactiveWithSynchronous\":\"addAt130Percent\"",
        "\"parallelExportPaths\":null",
        // the user's determination: none, the three kinds, every field
        // of a calculation, an election, the statements
        "\"elementOverride\":null",
        "\"kind\":\"calculation\"",
        "\"kind\":\"notSubject\"",
        "\"kind\":\"ownEvaluation\"",
        "\"application\":\"syncGenerator\"",
        "\"option\":\"1c\"",
        "\"unitsBehind\":[\"g1\"]",
        "\"load\":{\"criterionMw\":805.0,\"criterionMvar\":1151.3}",
        "\"voltageKv\":20.81",
        "\"elementOverride\":{\"kind\":\"calculation\",\"application\":null,\"option\":\"15a\",\"unitsBehind\":null,\"load\":null,\"voltageKv\":null,\"statementType\":null,\"reason\":\"\",\"reference\":\"\",\"by\":\"\",\"date\":\"\"}",
        "\"statementType\":\"notLoadResponsive\"",
        "\"statementType\":\"transmissionLine\"",
        "\"statementType\":\"doesNotTripGenerator\"",
        "\"statementType\":\"schemeCannotTripOnLossOfComms\"",
        "\"statementType\":null",
        // assumptions and notes of the user
        "\"assumptions\":[{",
        "\"appliesTo\":[\"sst\",\"e51u\"]",
        "\"appliesTo\":[]",
        "\"basisNotes\":[{",
        "\"entry\":\"choice:capability-sum\"",
        // a device drawn open, conversion on delta CTs
        "\"normallyOpen\":true",
        "\"deltaCtConversion\":{",
        "\"connection\":\"delta\"",
        "\"unitCount\":20",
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
    for key in [
        "engineVersion",
        "standard",
        "schemaVersion",
        "inputFingerprint",
        "projectInfo",
        "study",
        "configurations",
        "summary",
        "devices",
        "elements",
        "nodes",
        "basis",
        "orphanNotes",
        "diagnostics",
    ] {
        assert!(value.get(key).is_some(), "Evaluation has no {key}");
    }
    let element = sample_element(&value, "g1-21");
    for key in [
        "status",
        "statusCode",
        "statusReason",
        "extendsTable1",
        "notSupported",
        "overrideResult",
        "derivation",
        "application",
        "generation",
        "uats",
        "configurations",
        "inputs",
        "settings",
        "options",
        "governingOption",
        "governingBasis",
        "optionsMet",
        "electedOption",
        "exclusion",
        "basis",
        "missing",
        "rxPlot",
        "tccPlot",
        "diagnostics",
    ] {
        assert!(element.get(key).is_some(), "ElementResult has no {key}");
    }
    let option = &element["options"][1];
    assert_eq!(option["option"], "1b");
    for key in [
        "voltage",
        "configurations",
        "governingConfigurationId",
        "limit",
        "characteristic",
        "marginPercent",
        "enteredCriterion",
        "basis",
    ] {
        assert!(option.get(key).is_some(), "OptionResult has no {key}");
    }
    assert_eq!(option["voltage"]["voltageKv"]["text"], "21.896 kV");
    // The margin is a quantity with its sign.
    assert_eq!(option["marginPercent"]["text"], "+18.8 %");
    let outcome = &option["configurations"][0];
    assert_eq!(outcome["marginPercent"]["unit"], "percent");
    assert_eq!(outcome["transformerFlows"][0]["transformer"]["id"], "t1");
    // A 51V-R reports the restraint voltage, the multiplier and the
    // effective pickup per configuration.
    let restrained = &sample_element(&value, "g1-51v")["options"][0]["configurations"][0];
    for key in [
        "restraintVoltagePu",
        "restraintMultiplier",
        "effectivePickup",
        "marginAtFullVoltage",
        "marginAtCalculatedVoltage",
    ] {
        assert!(
            restrained["restraint"][key]["text"].is_string(),
            "ConfigurationOutcome.restraint has no {key}"
        );
    }
}

/// The result of one element of the evaluation sample, as JSON.
fn sample_element<'a>(evaluation: &'a Value, id: &str) -> &'a Value {
    evaluation["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|element| element["elementId"] == id)
        .unwrap_or_else(|| panic!("the sample has no element {id}"))
}

/// Architecture 17.4: every number of an evaluation is a `Quantity`, except
/// whole numbers that are printed as they are, the raw values behind a
/// calculation step, plot data and the echo of the project.
#[test]
fn displayed_numbers_are_quantities() {
    const WHOLE: &[&str] = &[
        "schemaVersion",
        "total",
        "compliant",
        "compliantByOverride",
        "nonCompliant",
        "nonCompliantByOverride",
        "incomplete",
        "excluded",
        "notApplicable",
        "notSupported",
        "entityEvaluated",
        "disabled",
        "notApplicableByStatement",
        "extendedBeyondTable1",
        "byOverride",
        "applicationRule",
        "errors",
        "warnings",
        "infos",
        "missingRequired",
        "missingOptional",
        "precisionRank",
        "unitCount",
        "iterations",
        "number",
    ];
    fn walk(value: &Value, path: &str, bare: &mut Vec<String>) {
        match value {
            Value::Object(object) => {
                let quantity = object.len() == 3
                    && object.contains_key("value")
                    && object.contains_key("unit")
                    && object.contains_key("text");
                let step = object.contains_key("formula") && object.contains_key("substitution");
                for (key, child) in object {
                    let at = format!("{path}.{key}");
                    if ["rxPlot", "tccPlot", "projectInfo", "study"].contains(&key.as_str()) {
                        continue;
                    }
                    if child.is_number() {
                        let raw = (quantity && key == "value")
                            || (step && ["value", "angleDeg"].contains(&key.as_str()));
                        let whole = WHOLE.contains(&key.as_str()) && child.as_u64().is_some();
                        if !raw && !whole {
                            bare.push(at);
                        }
                    } else {
                        walk(child, &at, bare);
                    }
                }
            }
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    let at = format!("{path}[{index}]");
                    if item.is_number() {
                        bare.push(at);
                    } else {
                        walk(item, &at, bare);
                    }
                }
            }
            _ => {}
        }
    }
    let value = serde_json::to_value(samples::full_evaluation()).unwrap();
    let mut bare = Vec::new();
    walk(&value, "evaluation", &mut bare);
    assert_eq!(bare, Vec::<String>::new(), "numbers without text");
    // The sample fills the fields this rule was written for.
    for (id, pointers) in [
        (
            "g1-21",
            &[
                "/derivation/transformers/0/ratio",
                "/derivation/transformers/0/impedance/xPu",
                "/generation/synchronous/0/mwBasis",
                "/settings/0/angleDeg",
                "/options/1/voltage/perUnit",
                "/options/1/voltage/ratioProduct",
                "/options/1/limit/loadAngleDeg",
                "/options/1/configurations/0/voltagePu",
                "/options/1/configurations/0/transformerFlows/0/mvar",
                "/options/1/characteristic/operatingIntervals/0/to",
            ][..],
        ),
        (
            "pv-51",
            &[
                "/generation/asynchronous/0/mvaBasis",
                "/generation/reactiveDevices/0/ratedMvar",
                "/options/1/characteristic/clearancePercent",
                "/options/1/characteristic/limitingTimeS",
            ][..],
        ),
        ("u1-51", &["/uats/0/maxMva"][..]),
        (
            "t1-21",
            &[
                "/overrideResult/fields/2/ratio",
                "/overrideResult/withoutOverride/marginPercent",
            ][..],
        ),
    ] {
        let element = sample_element(&value, id);
        for pointer in pointers {
            assert!(
                element
                    .pointer(pointer)
                    .is_some_and(|q| q["text"].is_string()),
                "{id}{pointer} is not a quantity"
            );
        }
    }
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

    // Study: the version 1 default of the restraint comparison is entered
    // because the file meant it (architecture 20.3). The choices version 1
    // did not have stay "not entered". The converged iteration of version 1
    // is the closed form of version 2: dropped without a note.
    assert_eq!(
        project.study,
        StudySettings {
            restraint_evaluation: Some(RestraintEvaluation::AtCalculatedVoltage),
            capability_sum: None,
            reactive_with_synchronous: None,
            parallel_export_paths: None,
        }
    );
    assert_eq!(notes_at(&loaded, "study"), Vec::<&str>::new());
    // Item 8: no dependence, no change and no confirmation.
    assert_eq!(
        project.operating_configurations,
        OperatingConfigurations::default()
    );
    assert_eq!(project.confirmation, None);
    // Item 7: every note of the step is in the project, in the order
    // reported.
    assert_eq!(project.migration_notes, migration_notes_of(&loaded));
    assert!(!project.migration_notes.is_empty());
    // `exportOnly = true` states nothing in version 2: dropped, no note.
    assert_eq!(notes_at(&loaded, "nodes[2].component"), Vec::<&str>::new());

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
    // No reference is invented for the curve: Option 5b stays unavailable
    // until it is entered, and a note says so.
    assert_eq!(curve.reference, "");
    assert_eq!(
        notes_at(&loaded, "nodes[7].component.capabilityCurve.reference").len(),
        1
    );
    assert!((pv1.reported_mva.unwrap() - crate::calc::math::hypot(47.5, 15.6)).abs() < 1e-12);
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
    // The elected option is an override of kind `calculation` with that
    // option and nothing else (architecture 20.3); no other element has an
    // override. `scheme = standalone`, `appliedOn = auto` and
    // `tripsGenerator = true` state nothing: dropped without a note.
    assert_eq!(e21.element_override, Some(elected("1b")));
    assert_eq!(
        relay
            .elements
            .iter()
            .filter(|e| e.element_override.is_some())
            .count(),
        1
    );
    assert_eq!(
        notes_at(&loaded, "nodes[12].component.elements[0]"),
        Vec::<&str>::new()
    );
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
    assert!(loaded.warnings.iter().any(|w| w.code == "migration-note"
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

fn invalid_project(text: &str) -> String {
    match load_project(text) {
        Err(EngineError::InvalidProject(message)) => message,
        other => panic!("{text} gave {other:?}"),
    }
}

/// A refused value in a long list is found by halving the list
/// (architecture 20.2, step 4: the message begins with the path of the
/// value that was refused): the file is read again about ten times for
/// 500 elements, not once for every element, and the first of two
/// elements with the same wrong value is the one named.
#[test]
fn a_refused_value_in_a_long_list_is_found_by_halving() {
    // The number of readings.
    for (count, holder) in [(500, 499), (500, 0), (1, 0), (7, 3)] {
        let readings = std::cell::Cell::new(0);
        let needed = crate::migrate::parts_needed(count, |keep| {
            readings.set(readings.get() + 1);
            keep > holder
        });
        assert_eq!(needed, Some(holder + 1));
        assert!(readings.get() <= 11, "{count}: {} readings", readings.get());
    }
    // The failure is not in the parts, or not there at all.
    assert_eq!(crate::migrate::parts_needed(5, |_| true), Some(0));
    assert_eq!(crate::migrate::parts_needed(5, |_| false), None);

    // A relay of 500 elements with a wrong value in the last, and in the
    // last two.
    let mut project = serde_json::to_value(samples::full_project()).unwrap();
    let relay = (project["nodes"].as_array().unwrap().iter())
        .position(|node| node["component"]["type"] == json!("relay"))
        .expect("a relay");
    let element = project["nodes"][relay]["component"]["elements"][0].clone();
    let many: Vec<Value> = (0..500)
        .map(|index| {
            let mut copy = element.clone();
            copy["id"] = json!(format!("e{index}"));
            copy
        })
        .collect();
    project["nodes"][relay]["component"]["elements"] = json!(many);
    for first in [499, 498] {
        for index in first..500 {
            project["nodes"][relay]["component"]["elements"][index]["direction"] = json!("upward");
        }
        let message = invalid_project(&project.to_string());
        assert!(
            message.starts_with(&format!(
                "nodes[{relay}].component.elements[{first}].direction: unknown variant `upward`"
            )),
            "{message}"
        );
    }
    // A missing key in the last of them.
    let mut lacking = project.clone();
    for index in 498..500 {
        lacking["nodes"][relay]["component"]["elements"][index]["direction"] =
            element["direction"].clone();
    }
    (lacking["nodes"][relay]["component"]["elements"][499].as_object_mut())
        .unwrap()
        .remove("function");
    assert_eq!(
        invalid_project(&lacking.to_string()),
        format!("nodes[{relay}].component.elements[499]: missing field `function`")
    );
}

/// Architecture 20.2, step 4: an object is read by its keys. The typed
/// parser would read one from a list, by the position of the values, and a
/// value of an enumeration from an object; the loader refuses both, in a
/// file of either version, so that no selection is entered by position and
/// no row of the migration is passed over.
#[test]
fn a_list_is_not_read_as_an_object() {
    let element = |extra: Value| {
        let mut element = json!({ "id": "e", "function": { "type": "overcurrent" } });
        for (key, value) in extra.as_object().unwrap() {
            element[key] = value.clone();
        }
        json!([{ "id": "r", "component": { "type": "relay", "elements": [element] } }])
    };
    for version in [1, 2] {
        let file = |key: &str, value: Value| {
            let mut file = json!({ "schemaVersion": version });
            file[key] = value;
            file.to_string()
        };
        for (key, value, path) in [
            ("study", json!([]), "study"),
            ("study", json!(["atFullVoltage"]), "study"),
            ("info", json!([]), "info"),
            (
                "nodes",
                json!([["n", "", 0, 0, 0, null, "", { "type": "bus" }]]),
                "nodes[0]",
            ),
            (
                "nodes",
                json!([{ "id": "n", "component": ["bus"] }]),
                "nodes[0].component",
            ),
            (
                "nodes",
                element(json!({ "function": ["overcurrent"] })),
                "nodes[0].component.elements[0].function",
            ),
            (
                "edges",
                json!([{ "id": "e", "kind": "power", "from": ["a", "t"], "to": { "node": "b", "port": "t" } }]),
                "edges[0].from",
            ),
        ] {
            assert_eq!(
                invalid_project(&file(key, value)),
                format!("{path}: invalid type: sequence, expected an object"),
                "version {version}"
            );
        }
        // An enumeration is a text, not an object that holds the text as
        // its key.
        assert_eq!(
            invalid_project(&file(
                "study",
                json!({ "restraintEvaluation": { "atFullVoltage": null } })
            )),
            "study.restraintEvaluation: invalid type: map, expected a string",
            "version {version}"
        );
    }
    // The keys that only file format 2 has.
    let file = |key: &str, value: Value| {
        let mut file = json!({ "schemaVersion": 2 });
        file[key] = value;
        file.to_string()
    };
    for (key, value, path) in [
        (
            "nodes",
            element(json!({ "elementOverride": ["notSubject"] })),
            "nodes[0].component.elements[0].elementOverride",
        ),
        (
            "nodes",
            element(json!({ "elementOverride": { "kind": "calculation", "load": [100.0, 20.0] } })),
            "nodes[0].component.elements[0].elementOverride.load",
        ),
        (
            "assumptions",
            json!([["ua-1", "", "A statement"]]),
            "assumptions[0]",
        ),
        (
            "basisNotes",
            json!([["choice:capability-sum", "A note"]]),
            "basisNotes[0]",
        ),
        // The object of the operating configurations written as a list
        // without an entry, as the list it was before the states were
        // generated, or as a list of its two lists; an entry of each of
        // its lists; the record of the confirmation; a migration note.
        (
            "operatingConfigurations",
            json!([]),
            "operatingConfigurations",
        ),
        (
            "operatingConfigurations",
            json!([[], []]),
            "operatingConfigurations",
        ),
        (
            "operatingConfigurations",
            json!({ "dependences": [["g2", ["g1"]]] }),
            "operatingConfigurations.dependences[0]",
        ),
        (
            "operatingConfigurations",
            json!({ "changes": [[["g1"], [], false, "A reason", []]] }),
            "operatingConfigurations.changes[0]",
        ),
        (
            "operatingConfigurations",
            json!({ "changes": [{ "inService": ["g1"], "realPower": [["g1", 650.0, "A reference"]] }] }),
            "operatingConfigurations.changes[0].realPower[0]",
        ),
        (
            "confirmation",
            json!(["A. Reviewer", "2026-02-01", "", "", []]),
            "confirmation",
        ),
        (
            "migrationNotes",
            json!([["study", "A note"]]),
            "migrationNotes[0]",
        ),
    ] {
        assert_eq!(
            invalid_project(&file(key, value)),
            format!("{path}: invalid type: sequence, expected an object")
        );
    }
    assert_eq!(
        invalid_project(&file(
            "study",
            json!({ "capabilitySum": { "arithmetic": null } })
        )),
        "study.capabilitySum: invalid type: map, expected a string"
    );
    // The list of entered configurations that file format 2 held before
    // the states were generated (architecture 20.1, item 3: the format is
    // changed in place until its first release). Its first entry is not a
    // list of dependences, and the file is refused at that entry: none of
    // the old configurations is read as a dependence or a change.
    assert_eq!(
        invalid_project(&file(
            "operatingConfigurations",
            json!([{ "id": "all", "name": "All units", "inService": ["g1"], "basis": "" }])
        )),
        "operatingConfigurations[0]: invalid type: map, expected a sequence"
    );
}

/// Architecture 20.2, step 4: the message of a refused value begins with
/// its JSON path, also inside the tagged objects that serde reads as a
/// whole.
#[test]
fn load_errors_name_the_path_of_the_value() {
    let bus =
        r#"{"schemaVersion":2,"nodes":[{"id":"b","component":{"type":"bus","nominalKv":"345"}}]}"#;
    assert!(
        invalid_project(bus).starts_with("nodes[0].component.nominalKv: invalid type: string"),
        "{}",
        invalid_project(bus)
    );
    // A key that sorts after `type`, two tagged objects deep.
    let mut value = serde_json::to_value(samples::full_project()).unwrap();
    let relay = value["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .position(|n| n["component"]["type"] == "relay")
        .unwrap();
    let elements = value["nodes"][relay]["component"]["elements"]
        .as_array()
        .unwrap()
        .len();
    assert!(elements > 1);
    let last = elements - 1;
    value["nodes"][relay]["component"]["elements"][last]["function"]["unit"] = json!(7);
    let message = invalid_project(&value.to_string());
    assert!(
        message.starts_with(&format!(
            "nodes[{relay}].component.elements[{last}].function.unit: "
        )),
        "{message}"
    );
    // An unknown type is reported at the tag, a missing key at its object.
    let reactor = r#"{"schemaVersion":2,"nodes":[{"id":"x","component":{"type":"reactor"}}]}"#;
    assert!(
        invalid_project(reactor).starts_with("nodes[0].component.type: unknown variant"),
        "{}",
        invalid_project(reactor)
    );
    let no_id = r#"{"schemaVersion":2,"nodes":[{"component":{"type":"bus"}}]}"#;
    assert_eq!(invalid_project(no_id), "nodes[0]: missing field `id`");
    // Also inside a tagged object: the object that lacks the key is named,
    // not the component that holds it.
    let relay = |element: Value| {
        json!({ "schemaVersion": 2, "nodes": [{ "id": "r", "component": {
            "type": "relay",
            "elements": [{ "id": "first", "function": { "type": "overcurrent" } }, element]
        } }] })
        .to_string()
    };
    for (element, expected) in [
        (
            json!({ "function": { "type": "distance" } }),
            "nodes[0].component.elements[1]: missing field `id`",
        ),
        (
            json!({ "id": "e", "function": { "reach": 7.0 } }),
            "nodes[0].component.elements[1].function: missing field `type`",
        ),
        (
            json!({ "id": "e", "function": { "type": "distance" }, "exclusion": { "justification": "x" } }),
            "nodes[0].component.elements[1].exclusion: missing field `exclusion`",
        ),
        (
            json!({ "id": "e" }),
            "nodes[0].component.elements[1]: missing field `function`",
        ),
    ] {
        assert_eq!(invalid_project(&relay(element)), expected);
    }
    // Several parts lack the same key: the first in the order of the file
    // is named, not the list or the object that holds them.
    let relay = |elements: Value| {
        json!({ "schemaVersion": 2, "nodes": [{ "id": "r", "component": {
            "type": "relay", "elements": elements
        } }] })
        .to_string()
    };
    let no_kind = |id: &str| json!({ "id": id, "function": { "type": "overcurrent" }, "elementOverride": {} });
    let complete = json!({ "id": "ok", "function": { "type": "overcurrent" } });
    assert_eq!(
        invalid_project(&relay(json!([no_kind("a"), no_kind("b")]))),
        "nodes[0].component.elements[0].elementOverride: missing field `kind`"
    );
    assert_eq!(
        invalid_project(&relay(json!([complete, no_kind("a"), no_kind("b")]))),
        "nodes[0].component.elements[1].elementOverride: missing field `kind`"
    );
    assert_eq!(
        invalid_project(&relay(json!([{ "function": { "type": "distance" } }, {}]))),
        "nodes[0].component.elements[0]: missing field `id`"
    );
    let two_keys = r#"{"schemaVersion":2,"nodes":[{"id":"t","component":{"type":"transformer2W","impedance":{"entry":{}},"detc":{}}}]}"#;
    assert_eq!(
        invalid_project(two_keys),
        "nodes[0].component.detc: missing field `type`"
    );
    let no_config = r#"{"schemaVersion":2,"nodes":[{"id":"r","component":{"type":"relay","inputs":[{"id":"i"}]}}]}"#;
    assert_eq!(
        invalid_project(no_config),
        "nodes[0].component.inputs[0]: missing field `config`"
    );
    let no_tag = r#"{"schemaVersion":2,"nodes":[{"id":"x","component":{"nominalKv":345}}]}"#;
    assert_eq!(
        invalid_project(no_tag),
        "nodes[0].component: missing field `type`"
    );
    // `null` is a value only of fields that can be "not entered".
    let null_name = r#"{"schemaVersion":2,"nodes":[{"id":"b","name":null,"component":{"type":"bus","nominalKv":null}}]}"#;
    assert!(
        invalid_project(null_name).starts_with("nodes[0].name: invalid type: null"),
        "{}",
        invalid_project(null_name)
    );
    // Not JSON: line and column.
    assert!(invalid_project("{\"schemaVersion\":2,\n \"nodes\": [}").contains("line 2 column"));
}

/// Architecture 20.2, step 1.
#[test]
fn byte_order_mark_is_skipped_and_repeated_keys_are_refused() {
    let project = samples::full_project();
    let text = format!("\u{feff}{}", serde_json::to_string(&project).unwrap());
    let loaded = load_project(&text).unwrap();
    assert_eq!(loaded.project, project);
    assert_eq!(loaded.warnings, []);

    let twice = r#"{"schemaVersion":2,"nodes":[{"id":"b","component":{"type":"bus","nominalKv":345,"nominalKv":22}}]}"#;
    let message = invalid_project(twice);
    assert!(
        message.starts_with("nodes[0].component: the key \"nominalKv\" appears twice"),
        "{message}"
    );
    assert!(message.contains("line 1 column"), "{message}");
    assert!(invalid_project(r#"{"schemaVersion":2,"schemaVersion":2}"#).contains("appears twice"));
}

/// Architecture 20.2, step 3: a display-only value never stops a file from
/// opening and never changes the study.
#[test]
fn display_only_values_never_stop_a_file() {
    let node = |rotation: Value| {
        json!({"schemaVersion": 2, "nodes": [{"id": "b", "rotation": rotation, "component": {"type": "bus"}}]})
            .to_string()
    };
    // Any number of degrees is brought to the nearest quarter turn; only a
    // value that is not a multiple of 90 is reported.
    for (entered, read, reported) in [
        (json!(0), 0, false),
        (json!(270), 270, false),
        (json!(-90), 270, false),
        (json!(450), 90, false),
        (json!(360.0), 0, false),
        (json!(22.5), 0, true),
        (json!(45), 90, true),
        (json!(-45), 0, true),
        (json!(134.9), 90, true),
        (json!("up"), 0, true),
        (Value::Null, 0, true),
    ] {
        let loaded = load_project(&node(entered.clone())).unwrap();
        assert_eq!(loaded.project.nodes[0].rotation, read, "{entered}");
        let warned = has_warning(&loaded, "display-value-reset", "nodes[0].rotation");
        assert_eq!(warned, reported, "{entered}");
        assert_eq!(loaded.warnings.len(), usize::from(reported), "{entered}");
    }

    let mut value = serde_json::to_value(samples::full_project()).unwrap();
    let bus = value["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .position(|n| n["component"]["type"] == "bus")
        .unwrap();
    value["savedBy"] = json!("PRC-025 Loadability Studio 9.9");
    value["annotations"] = json!([{"id": 7}, "note"]);
    value["nodes"][bus]["x"] = Value::Null;
    value["nodes"][bus]["y"] = json!("12");
    value["nodes"][bus]["size"] = json!("wide");
    value["nodes"][bus]["component"]["style"] = json!("zigzag");
    value["edges"][0]["waypoints"] = json!([{"x": 1.0, "y": 2.0}, {"x": "a"}, 5]);
    value["edges"][1]["waypoints"] = json!("none");
    let loaded = load_project(&value.to_string()).unwrap();
    let mut paths: Vec<&str> = loaded
        .warnings
        .iter()
        .inspect(|w| assert_eq!(w.code, "display-value-reset", "{w:?}"))
        .map(|w| w.path.as_str())
        .collect();
    paths.sort_unstable();
    let mut expected = vec![
        "savedBy".to_string(),
        "annotations[0]".to_string(),
        "annotations[1]".to_string(),
        format!("nodes[{bus}].x"),
        format!("nodes[{bus}].y"),
        format!("nodes[{bus}].size"),
        format!("nodes[{bus}].component.style"),
        "edges[0].waypoints[1]".to_string(),
        "edges[0].waypoints[2]".to_string(),
        "edges[1].waypoints".to_string(),
    ];
    expected.sort_unstable();
    assert_eq!(paths, expected);
    assert_eq!(loaded.project.edges[0].waypoints.len(), 1);
    assert_eq!(loaded.project.saved_by, None);
    assert!(loaded.project.annotations.is_empty());
    // None of it is study data.
    assert_eq!(
        study_fingerprint(&loaded.project),
        study_fingerprint(&samples::full_project())
    );

    // A display-only object written as a list of its values is not read
    // by position (step 5 would refuse it): it cannot be read, and like
    // every display-only value it is reset or left out with a warning.
    let mut value = serde_json::to_value(samples::full_project()).unwrap();
    value["savedBy"] = json!(["PRC-025 Loadability Studio", "9.9"]);
    value["annotations"] = json!([["a1", 10.0, 20.0, "A note"]]);
    value["nodes"][bus]["component"]["style"] = json!({ "bar": null });
    value["edges"][0]["waypoints"] = json!([[1.0, 2.0], {"x": 3.0, "y": 4.0}]);
    let loaded = load_project(&value.to_string()).unwrap();
    let mut paths: Vec<&str> = loaded
        .warnings
        .iter()
        .inspect(|w| assert_eq!(w.code, "display-value-reset", "{w:?}"))
        .map(|w| w.path.as_str())
        .collect();
    paths.sort_unstable();
    let mut expected = vec![
        "savedBy".to_string(),
        "annotations[0]".to_string(),
        format!("nodes[{bus}].component.style"),
        "edges[0].waypoints[0]".to_string(),
    ];
    expected.sort_unstable();
    assert_eq!(paths, expected);
    assert_eq!(
        loaded.project.edges[0].waypoints,
        [DiagramPoint { x: 3.0, y: 4.0 }]
    );
    assert_eq!(
        study_fingerprint(&loaded.project),
        study_fingerprint(&samples::full_project())
    );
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

    // An edge has no direction and all ports of a bus are one terminal
    // (architecture 3.1): redrawing a connection changes no result and
    // leaves the fingerprint as it is (finding VB-19).
    let bus_ids: BTreeSet<&str> = project
        .nodes
        .iter()
        .filter(|node| matches!(node.component, Component::Bus(_)))
        .map(|node| node.id.as_str())
        .collect();
    let mut redrawn = project.clone();
    let mut bus_ends = 0;
    for edge in &mut redrawn.edges {
        std::mem::swap(&mut edge.from, &mut edge.to);
        for end in [&mut edge.from, &mut edge.to] {
            if bus_ids.contains(end.node.as_str()) {
                end.port = format!("other-{}", end.port);
                bus_ends += 1;
            }
        }
    }
    assert!(bus_ends > 0, "the sample has edges on a bus");
    assert_eq!(study_fingerprint(&redrawn), base);

    // The port of any other component is a different terminal, and the id
    // and the order of the edges stay part of the fingerprint.
    let mut other_terminal = project.clone();
    let end = other_terminal
        .edges
        .iter_mut()
        .flat_map(|edge| [&mut edge.from, &mut edge.to])
        .find(|end| end.port == "hv")
        .expect("the sample has an edge on a high-voltage port");
    end.port = "lv".to_string();
    assert_ne!(study_fingerprint(&other_terminal), base);
    let mut reordered = project.clone();
    reordered.edges.reverse();
    assert_ne!(study_fingerprint(&reordered), base);
    let mut other_edge_id = project.clone();
    other_edge_id.edges[0].id.push('x');
    assert_ne!(study_fingerprint(&other_edge_id), base);

    let json = serde_json::to_string(&project).unwrap();
    assert_eq!(study_fingerprint_json(&json).unwrap(), base);
}

/// Architecture 21.2: everything the user chose or determined is part
/// of the fingerprint, so that a report is tied to the basis it prints.
///
/// The test walks the written sample and makes every change it can, one at
/// a time: each value replaced by another one, each entered value taken
/// back to "not entered", each list shortened by one entry. The fingerprint
/// follows every change, except in the display-only keys (architecture
/// 20.1, item 6) and in the port of an edge end on a bus (architecture
/// 3.1), where it stays. A field that drops out of the fingerprint fails
/// here, whichever it is.
#[test]
fn fingerprint_follows_what_the_user_chose_or_determined() {
    use serde::Deserialize;

    let project = samples::full_project();
    let base = study_fingerprint(&project);
    let written = serde_json::to_value(&project).unwrap();

    // Every place of the written project with its JSON pointer.
    fn places<'a>(value: &'a Value, at: &str, out: &mut Vec<(String, &'a Value)>) {
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    places(child, &format!("{at}/{key}"), out);
                }
            }
            Value::Array(items) => {
                for (index, child) in items.iter().enumerate() {
                    places(child, &format!("{at}/{index}"), out);
                }
            }
            _ => {}
        }
        if !at.is_empty() {
            out.push((at.to_string(), value));
        }
    }
    let mut all = Vec::new();
    places(&written, "", &mut all);
    fn is_index(part: &str) -> bool {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())
    }
    // The key a place is written under; for an entry of a list, the key of
    // the list.
    fn key_of(at: &str) -> &str {
        at.rsplit('/').find(|part| !is_index(part)).unwrap()
    }
    // The place with its indices left out: `/assumptions/*/title`.
    let field_of = |at: &str| -> String {
        let parts = at
            .split('/')
            .map(|part| if is_index(part) { "*" } else { part });
        parts.collect::<Vec<_>>().join("/")
    };
    // The values the sample holds under each key: what a value is replaced
    // by when it is an option of an enumeration or is not entered.
    let mut held: std::collections::BTreeMap<&str, Vec<&Value>> = Default::default();
    for (at, value) in &all {
        let values = held.entry(key_of(at)).or_default();
        if !value.is_null() && !values.contains(value) {
            values.push(value);
        }
    }
    // Another option of each enumeration of which the sample holds one
    // option only under its key.
    let other_options = [
        "atFullVoltage",
        "arithmetic",
        "exclude",
        "remoteEndOfLine",
        "step",
        "windType4",
        "capacitorBank",
        "delta",
        "openDelta",
        "lineToNeutral",
        "secondaryVolts",
        "pickupCurrent",
    ]
    .map(Value::from);
    // The keys left out of the fingerprint: the display-only keys and the
    // record of the confirmation, which is no display-only key and holds
    // the fingerprint itself (architecture 20.1, items 6 and 7).
    let display_only = |at: &str| -> bool {
        let is_bus = |node: &Value| node["component"]["type"] == "bus";
        let parts: Vec<&str> = at.split('/').skip(1).collect();
        match parts.as_slice() {
            ["savedBy", ..] | ["annotations", ..] | ["confirmation", ..] => true,
            ["nodes", _, "x" | "y" | "rotation" | "size"] => true,
            ["nodes", node, "component", "style"] => {
                is_bus(&written["nodes"][node.parse::<usize>().unwrap()])
            }
            ["edges", _, "waypoints", ..] => true,
            ["edges", edge, end @ ("from" | "to"), "port"] => {
                let node = &written["edges"][edge.parse::<usize>().unwrap()][*end]["node"];
                let nodes = written["nodes"].as_array().unwrap();
                nodes.iter().any(|n| n["id"] == *node && is_bus(n))
            }
            _ => false,
        }
    };
    // One change at `at`: another value in its place or, with `None`, the
    // entry of a list removed. False when the file is then not read, or is
    // read as the project it was; otherwise the fingerprint was checked.
    let mut work = written.clone();
    let mut change = |at: &str, what: &str, value: Option<&Value>| -> bool {
        let (list, index) = at.rsplit_once('/').unwrap();
        let changed = match value {
            Some(value) => {
                let place = work.pointer_mut(at).unwrap();
                let before = std::mem::replace(place, value.clone());
                let changed = Project::deserialize(&work);
                *work.pointer_mut(at).unwrap() = before;
                changed
            }
            None => {
                let index: usize = index.parse().unwrap();
                let entries = work.pointer_mut(list).unwrap().as_array_mut().unwrap();
                let before = entries.remove(index);
                let changed = Project::deserialize(&work);
                let entries = work.pointer_mut(list).unwrap().as_array_mut().unwrap();
                entries.insert(index, before);
                changed
            }
        };
        let Ok(changed) = changed else {
            return false;
        };
        if study_fingerprint(&changed) != base {
            assert!(!display_only(at), "{at}: {what} changes the fingerprint");
            return true;
        }
        let same = serde_json::to_value(&changed).unwrap() == written;
        assert!(
            same || display_only(at),
            "{at}: {what} does not change the fingerprint"
        );
        !same
    };

    let mut replaced = BTreeSet::new();
    let mut taken_back = BTreeSet::new();
    let mut shortened = BTreeSet::new();
    let mut no_other_value = Vec::new();
    for (at, value) in &all {
        let leaf = match value {
            Value::Object(map) => map.is_empty(),
            Value::Array(items) => items.is_empty(),
            _ => true,
        };
        if leaf {
            let mut candidates = Vec::new();
            match value {
                Value::Bool(flag) => candidates.push(json!(!flag)),
                Value::Number(number) => candidates.push(match number.as_u64() {
                    Some(whole) => json!(whole + 1),
                    None => json!(number.as_f64().unwrap() + 1.0),
                }),
                Value::String(text) => candidates.push(json!(format!("{text}x"))),
                _ => {}
            }
            candidates.extend(held[key_of(at)].iter().map(|other| (*other).clone()));
            candidates.extend(other_options.iter().cloned());
            let mut others = candidates.iter().filter(|other| other != value);
            if others.any(|other| change(at, "another value", Some(other))) {
                replaced.insert(field_of(at));
            } else if value.is_string() && key_of(at) == "type" {
                // The tag of a record whose other forms need other fields:
                // no file differs from this one in the tag alone, and the
                // fields are walked.
            } else if value.is_boolean() || value.is_number() || value.is_string() {
                no_other_value.push(format!("{at} = {value}"));
            }
            // A value that is not entered and of which the sample holds no
            // example is not walked; the lists below name the fields that
            // must have been.
        }
        if is_index(at.rsplit('/').next().unwrap()) {
            if change(at, "the entry removed", None) {
                shortened.insert(field_of(at));
            }
        } else if !value.is_null() && change(at, "the value taken back", Some(&Value::Null)) {
            taken_back.insert(field_of(at));
        }
    }
    assert!(
        no_other_value.is_empty(),
        "no other value that the format reads was found for {no_other_value:#?}"
    );

    // What the walk must have reached. An override, a claim, an assumption,
    // a note and a configuration with every field of theirs, and the
    // choices of the study:
    let element = "/nodes/*/component/elements/*";
    let mut fields: Vec<String> = Vec::new();
    for field in [
        "kind",
        "application",
        "option",
        "unitsBehind/*",
        "load/criterionMw",
        "load/criterionMvar",
        "voltageKv",
        "statementType",
        "reason",
        "reference",
        "by",
        "date",
    ] {
        fields.push(format!("{element}/elementOverride/{field}"));
    }
    for field in [
        "exclusion",
        "justification",
        "evidenceReference",
        "supervisedElement",
    ] {
        fields.push(format!("{element}/exclusion/{field}"));
    }
    for field in [
        "id",
        "title",
        "statement",
        "appliesTo/*",
        "reference",
        "by",
        "date",
    ] {
        fields.push(format!("/assumptions/*/{field}"));
    }
    for field in ["entry", "writtenFor", "text", "by", "date"] {
        fields.push(format!("/basisNotes/*/{field}"));
    }
    // A dependence, a de-selection with its reason, an entered Real Power
    // with its reference, and a note of a conversion.
    for field in [
        "dependences/*/unit",
        "dependences/*/runsOnlyWith/*",
        "changes/*/inService/*",
        "changes/*/outOfService/*",
        "changes/*/evaluated",
        "changes/*/reason",
        "changes/*/realPower/*/unit",
        "changes/*/realPower/*/mw",
        "changes/*/realPower/*/reference",
    ] {
        fields.push(format!("/operatingConfigurations/{field}"));
    }
    for field in ["path", "message"] {
        fields.push(format!("/migrationNotes/*/{field}"));
    }
    for field in [
        "restraintEvaluation",
        "capabilitySum",
        "reactiveWithSynchronous",
    ] {
        fields.push(format!("/study/{field}"));
    }
    for field in &fields {
        assert!(replaced.contains(field), "{field}: no value was replaced");
    }
    // A choice, an override, a criterion, a claim and a tolerance taken
    // back, and each entered where none was (`null` replaced by the record
    // of another element):
    for field in [
        "/study/restraintEvaluation".to_string(),
        "/study/capabilitySum".to_string(),
        "/study/reactiveWithSynchronous".to_string(),
        format!("{element}/elementOverride"),
        format!("{element}/elementOverride/load"),
        format!("{element}/elementOverride/option"),
        format!("{element}/exclusion"),
        format!("{element}/pickupTolerance"),
        format!("{element}/timeTolerance"),
    ] {
        assert!(taken_back.contains(&field), "{field}: not taken back");
        if !field.starts_with("/study/") {
            assert!(replaced.contains(&field), "{field}: entered nowhere");
        }
    }
    // An entry of each list of the record removed:
    for field in [
        "/assumptions/*",
        "/basisNotes/*",
        "/operatingConfigurations/dependences/*",
        "/operatingConfigurations/dependences/*/runsOnlyWith/*",
        "/operatingConfigurations/changes/*",
        "/operatingConfigurations/changes/*/inService/*",
        "/operatingConfigurations/changes/*/outOfService/*",
        "/operatingConfigurations/changes/*/realPower/*",
        "/migrationNotes/*",
        "/nodes/*",
        "/edges/*",
        "/nodes/*/component/elements/*",
    ] {
        assert!(shortened.contains(field), "{field}: no entry removed");
    }

    // The record of the confirmation was walked like every other key, and
    // no change of it changed the fingerprint (the walk asserts that for
    // every place under `confirmation`): each of its fields replaced, an
    // id of its list of states removed, the record taken back.
    for field in ["by", "date", "fingerprint", "engineVersion", "states/*"] {
        let field = format!("/confirmation/{field}");
        assert!(replaced.contains(&field), "{field}: no value was replaced");
    }
    assert!(shortened.contains("/confirmation/states/*"));
    assert!(taken_back.contains("/confirmation"));
    let mut not_confirmed = project.clone();
    not_confirmed.confirmation = None;
    assert_eq!(study_fingerprint(&not_confirmed), base);
    // The record of the sample holds the fingerprint of the inputs it was
    // written for.
    assert_eq!(
        project
            .confirmation
            .as_ref()
            .map(|c| c.fingerprint.as_str()),
        Some(base.as_str())
    );

    // The one case the walk cannot make, because the sample holds no
    // example of the value: a choice entered with the option that is the
    // default of the catalogue differs from the choice not entered
    // (architecture 22.2).
    let mut entered = project.clone();
    assert_eq!(entered.study.parallel_export_paths, None);
    entered.study.parallel_export_paths = Some(ParallelExportPaths::AllConnectedGeneration);
    assert_ne!(study_fingerprint(&entered), base);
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

    // The tables of architecture 9.2 and the content of the basis record
    // (architecture 22.1 to 22.3; owner decision D8). `tests/basis.rs` holds
    // each of them against the rules.
    assert_eq!(catalog.families.len(), 2);
    assert_eq!(catalog.derived_cells.len(), 36);
    assert_eq!(catalog.not_supported.len(), 6);
    assert_eq!(catalog.choices.len(), 4);
    assert_eq!(catalog.assumption_topics.len(), 9);
    assert_eq!(catalog.assumptions.len(), 51);
    assert_eq!(catalog.assumptions, assumptions_register());
    assert_eq!(catalog.basis_inputs.len(), 10);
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
                .not_supported
                .iter()
                .map(|n| ("not supported", n.code.as_str())),
        );
    for (kind, code) in codes {
        assert!(is_kebab(code), "{code} is not kebab-case");
        // Within one list a code is unique. Across the lists the texts are
        // distinct as well (`codes_are_closed_sets`).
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
        "notSupported",
        "entityEvaluated",
    ] {
        assert!(catalog
            .status_codes
            .iter()
            .any(|s| serde_json::to_value(s.status).unwrap() == status));
    }
}

/// Hard ranges that keep a value from producing a pass (architecture 14.3,
/// 11.2 and 16.4, rule 9): a capability multiple is never below 1.0, the
/// factor of a delta CT conversion is greater than 0 (from 0.001), and
/// the numbers of an override have the ranges of architecture 19.3,
/// item 6.
#[test]
fn hard_ranges_exclude_values_that_would_pass() {
    let fields = catalog().fields;
    let spec = |path: &str| {
        fields
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("no field rule for {path}"))
    };
    let multiple = spec("component.capabilityCurve.points[].multiple");
    assert_eq!((multiple.min, multiple.min_inclusive), (Some(1.0), true));
    let factor = spec("deltaCtConversion.factor");
    assert_eq!(
        (factor.min, factor.min_inclusive, factor.max),
        (Some(0.001), true, Some(1000.0))
    );
    assert!(factor.min.unwrap() > 0.0);
    let angle = spec("deltaCtConversion.angleDeg");
    assert_eq!((angle.min, angle.max), (Some(-180.0), Some(180.0)));
    assert!(angle.min_inclusive && angle.max_inclusive);

    // The table of architecture 19.3, item 6, row by row: path, unit and
    // hard range; no usual range; scope `element`, every element type.
    let section = rules_between("### 19.3 Field rules", "## 20. File format and migration");
    let rows: Vec<Vec<&str>> = section
        .lines()
        .filter(|line| line.starts_with("| `elementOverride."))
        .map(cells)
        .collect();
    assert_eq!(rows.len(), 3);
    let of_override: Vec<&str> = fields
        .iter()
        .filter(|f| f.path.starts_with("elementOverride"))
        .map(|f| f.path.as_str())
        .collect();
    let listed: Vec<&str> = rows.iter().map(|row| code_names(row[0])[0]).collect();
    assert_eq!(of_override, listed);
    for row in rows {
        let rule = spec(code_names(row[0])[0]);
        assert_eq!(rule.scope, FieldScope::Element, "{}", rule.path);
        assert_eq!(rule.kind, "", "{}", rule.path);
        assert_eq!(rule.unit, row[1], "{}", rule.path);
        // "A to B": both bounds allowed.
        let (min, max) = row[2]
            .split_once(" to ")
            .unwrap_or_else(|| panic!("{}: the range \"{}\"", rule.path, row[2]));
        let number = |text: &str| -> f64 {
            text.parse()
                .unwrap_or_else(|_| panic!("\"{text}\" is not a number"))
        };
        assert_eq!(
            (rule.min, rule.min_inclusive, rule.max, rule.max_inclusive),
            (Some(number(min)), true, Some(number(max)), true),
            "{}",
            rule.path
        );
        assert_eq!(row[3], "none", "{}", rule.path);
        assert_eq!((rule.usual_min, rule.usual_max), (None, None));
        assert!(rule.allowed.is_empty());
    }
    // The bounds of an override are those of every power and every
    // voltage of the plant (item 6), and the Real Power of a criterion is
    // not below 0, its Reactive Power of either sign (16.4, rule 9).
    let range = |path: &str| (spec(path).min.unwrap(), spec(path).max.unwrap());
    assert_eq!(range("elementOverride.load.criterionMw"), (0.0, 100_000.0));
    assert_eq!(
        range("elementOverride.load.criterionMvar"),
        (-100_000.0, 100_000.0)
    );
    assert_eq!(
        range("elementOverride.voltageKv"),
        range("component.baseKv")
    );
    assert_eq!(range("component.nameplateMva").1, 100_000.0);
}

/// The field rules of an impedance entry are those of the table of
/// architecture 19.3, item 8, for the entry of a two-winding transformer
/// and for each winding pair of a three-winding transformer: path, unit,
/// hard range and usual range. Every hard range has an upper bound, so
/// that no value formed from an impedance entry leaves double precision
/// (architecture 8.4 and 8.6).
#[test]
fn impedance_field_rules_are_those_of_the_rules() {
    let fields = catalog().fields;
    let section = rules_between("### 19.3 Field rules", "## 20. File format and migration");
    let rows: Vec<Vec<&str>> = section
        .lines()
        .filter(|line| line.starts_with("| `baseMva`") || line.starts_with("| `entry."))
        .map(cells)
        .collect();
    assert_eq!(rows.len(), 5);
    let number = |text: &str| -> f64 {
        text.parse()
            .unwrap_or_else(|_| panic!("\"{text}\" is not a number"))
    };
    // "A to B": both bounds allowed. "above A, at most B": A not allowed.
    let hard = |text: &str| -> (f64, bool, f64) {
        if let Some(rest) = text.strip_prefix("above ") {
            let (min, max) = rest
                .split_once(", at most ")
                .unwrap_or_else(|| panic!("the test does not know the range \"{text}\""));
            (number(min), false, number(max))
        } else {
            let (min, max) = text
                .split_once(" to ")
                .unwrap_or_else(|| panic!("the test does not know the range \"{text}\""));
            (number(min), true, number(max))
        }
    };
    let entries = [
        ("transformer2W", "component.impedance"),
        ("transformer3W", "component.z12"),
        ("transformer3W", "component.z13"),
        ("transformer3W", "component.z23"),
    ];
    for (kind, prefix) in entries {
        // The numeric fields below the entry are those of the table, in
        // its order.
        let below = format!("{prefix}.");
        let of_entry: Vec<&str> = fields
            .iter()
            .filter(|f| f.kind == kind && f.path.starts_with(&below))
            .map(|f| &f.path[below.len()..])
            .collect();
        let listed: Vec<&str> = rows.iter().map(|row| code_names(row[0])[0]).collect();
        assert_eq!(of_entry, listed, "{kind} {prefix}");
        for row in &rows {
            let path = format!("{prefix}.{}", code_names(row[0])[0]);
            let rule = fields
                .iter()
                .find(|f| f.kind == kind && f.path == path)
                .unwrap_or_else(|| panic!("no field rule for {path}"));
            assert_eq!(rule.scope, FieldScope::Node, "{path}");
            assert_eq!(
                rule.unit,
                if row[1] == "none" { "" } else { row[1] },
                "{path}"
            );
            let (min, min_inclusive, max) = hard(row[2]);
            assert_eq!(
                (rule.min, rule.min_inclusive, rule.max, rule.max_inclusive),
                (Some(min), min_inclusive, Some(max), true),
                "{path}"
            );
            let usual = match row[3] {
                "none" => (None, None),
                text => {
                    let (low, high) = text.split_once(" to ").expect("usual range");
                    (Some(number(low)), Some(number(high)))
                }
            };
            assert_eq!((rule.usual_min, rule.usual_max), usual, "{path}");
            assert!(rule.allowed.is_empty(), "{path}");
        }
    }
    // The bounds that keep the arithmetic finite, as the text of item 8
    // states them: the factor of a change of base is at most 10^8.
    let base = fields
        .iter()
        .find(|f| f.path == "component.z12.baseMva")
        .expect("field rule");
    assert_eq!(base.max.unwrap() / base.min.unwrap(), 1e8);
    assert!(section.contains("at most `10^8`"));
}

/// The pickup of an overcurrent element, the fields of a time curve and
/// the fields of the tolerances carry in the catalogue the ranges of the
/// table of architecture 19.3, item 9, and the table lists every one of
/// them.
#[test]
fn curve_field_rules_are_those_of_the_rules() {
    let fields = catalog().fields;
    let section = rules_between("### 19.3 Field rules", "## 20. File format and migration");
    let starts = [
        "| `function.pickup`",
        "| `function.curve.",
        "| `pickupTolerance.",
        "| `timeTolerance.",
    ];
    let rows: Vec<Vec<&str>> = section
        .lines()
        .filter(|line| starts.iter().any(|start| line.starts_with(start)))
        .map(cells)
        .collect();
    assert_eq!(rows.len(), 17);
    let number = |text: &str| -> f64 {
        text.parse()
            .unwrap_or_else(|_| panic!("\"{text}\" is not a number"))
    };
    // "A to B": both bounds allowed. "A to below B": B not allowed.
    // "above A, at most B": A not allowed.
    let hard = |text: &str| -> (f64, bool, f64, bool) {
        if let Some(rest) = text.strip_prefix("above ") {
            let (min, max) = rest
                .split_once(", at most ")
                .unwrap_or_else(|| panic!("the test does not know the range \"{text}\""));
            (number(min), false, number(max), true)
        } else if let Some((min, max)) = text.split_once(" to below ") {
            (number(min), true, number(max), false)
        } else {
            let (min, max) = text
                .split_once(" to ")
                .unwrap_or_else(|| panic!("the test does not know the range \"{text}\""));
            (number(min), true, number(max), true)
        }
    };
    // The table holds the fields of the catalogue below these paths, all
    // of them and no other.
    let of_item = |path: &str| {
        path == "function.pickup"
            || ["function.curve.", "pickupTolerance.", "timeTolerance."]
                .iter()
                .any(|prefix| path.starts_with(prefix))
    };
    let listed: BTreeSet<&str> = rows.iter().map(|row| code_names(row[0])[0]).collect();
    let in_catalogue: BTreeSet<&str> = fields
        .iter()
        .filter(|f| f.scope == FieldScope::Element && of_item(&f.path))
        .map(|f| f.path.as_str())
        .collect();
    assert_eq!(listed, in_catalogue);
    for row in &rows {
        let path = code_names(row[0])[0];
        let rules: Vec<_> = fields
            .iter()
            .filter(|f| f.scope == FieldScope::Element && f.path == path)
            .collect();
        // The pickup is a field of three element types; the others are
        // the same for every type.
        let kinds: Vec<&str> = rules.iter().map(|f| f.kind.as_str()).collect();
        if path == "function.pickup" {
            assert_eq!(
                kinds,
                ["overcurrent", "voltageRestrained", "voltageControlled"]
            );
        } else {
            assert_eq!(kinds, [""], "{path}");
        }
        for rule in rules {
            assert_eq!(
                rule.unit,
                if row[1] == "none" { "" } else { row[1] },
                "{path}"
            );
            let (min, min_inclusive, max, max_inclusive) = hard(row[2]);
            assert_eq!(
                (rule.min, rule.min_inclusive, rule.max, rule.max_inclusive),
                (Some(min), min_inclusive, Some(max), max_inclusive),
                "{path}"
            );
            let usual = match row[3] {
                "none" => (None, None),
                text => {
                    let (low, high) = text.split_once(" to ").expect("usual range");
                    (Some(number(low)), Some(number(high)))
                }
            };
            assert_eq!((rule.usual_min, rule.usual_max), usual, "{path}");
            assert!(rule.allowed.is_empty(), "{path}");
        }
    }
    // The bound that keeps the arithmetic finite, as the text of item 9
    // states it: the largest operating time is that of a parametric curve
    // at the first multiple above 1, where `M^p - 1` is `p` times the
    // distance of that multiple from 1, 2.2 x 10^-16.
    let bound = |path: &str, upper: bool| -> f64 {
        let rule = fields
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("no field rule for {path}"));
        if upper { rule.max } else { rule.min }.expect("a bound")
    };
    let largest = bound("function.curve.timeDial", true) * bound("function.curve.equation.a", true)
        / (bound("function.curve.equation.p", false) * f64::EPSILON);
    assert!(largest > 4.4e27 && largest < 4.6e27, "{largest}");
    let text = flat(section);
    assert!(text.contains("`10^4 x 10^5 / (0.001 x 2.2 x 10^-16)`, about `4.5 x 10^27` s"));
}

/// The settings of a distance element carry in the catalogue the ranges of
/// the table of architecture 19.3, item 10, and the table lists every one
/// of them, in the order of the catalogue. Every hard range has both
/// bounds, so that every characteristic can be built (architecture 12.1).
#[test]
fn distance_field_rules_are_those_of_the_rules() {
    let fields = catalog().fields;
    let section = rules_between("### 19.3 Field rules", "## 20. File format and migration");
    let starts = [
        "| `function.reach`",
        "| `function.offset`",
        "| `function.polygon[]",
        "| `function.resistiveReach`",
        "| `function.mtaDeg`",
        "| `function.comparatorAngleDeg`",
        "| `function.blinders.",
        "| `function.loadEncroachment.",
    ];
    let rows: Vec<Vec<&str>> = section
        .lines()
        .filter(|line| starts.iter().any(|start| line.starts_with(start)))
        .map(cells)
        .collect();
    assert_eq!(rows.len(), 14);
    let number = |text: &str| -> f64 {
        text.parse()
            .unwrap_or_else(|_| panic!("\"{text}\" is not a number"))
    };
    // "A to B": both bounds allowed. "above A, at most B": A not allowed.
    let hard = |text: &str| -> (f64, bool, f64, bool) {
        if let Some(rest) = text.strip_prefix("above ") {
            let (min, max) = rest
                .split_once(", at most ")
                .unwrap_or_else(|| panic!("the test does not know the range \"{text}\""));
            (number(min), false, number(max), true)
        } else {
            let (min, max) = text
                .split_once(" to ")
                .unwrap_or_else(|| panic!("the test does not know the range \"{text}\""));
            (number(min), true, number(max), true)
        }
    };
    // The table holds the fields of the element type `distance`, all of
    // them and no other, in the order of the catalogue.
    let listed: Vec<&str> = rows.iter().map(|row| code_names(row[0])[0]).collect();
    let in_catalogue: Vec<&str> = fields
        .iter()
        .filter(|f| f.kind == "distance")
        .map(|f| f.path.as_str())
        .collect();
    assert_eq!(listed, in_catalogue);
    for row in &rows {
        let path = code_names(row[0])[0];
        let rule = fields
            .iter()
            .find(|f| f.kind == "distance" && f.path == path)
            .unwrap_or_else(|| panic!("no field rule for {path}"));
        assert_eq!(rule.scope, FieldScope::Element, "{path}");
        assert_eq!(
            rule.unit,
            if row[1] == "none" { "" } else { row[1] },
            "{path}"
        );
        let (min, min_inclusive, max, max_inclusive) = hard(row[2]);
        assert_eq!(
            (rule.min, rule.min_inclusive, rule.max, rule.max_inclusive),
            (Some(min), min_inclusive, Some(max), max_inclusive),
            "{path}"
        );
        let usual = match row[3] {
            "none" => (None, None),
            text => {
                let (low, high) = text.split_once(" to ").expect("usual range");
                (Some(number(low)), Some(number(high)))
            }
        };
        assert_eq!((rule.usual_min, rule.usual_max), usual, "{path}");
        assert!(rule.allowed.is_empty(), "{path}");
    }
    // What the text of item 10 says of the ranges: every reach is greater
    // than 0, no inclined side and no blinder is parallel to the R axis,
    // and the load region holds the R axis, with 90 degrees a setting of
    // its upper limits.
    for rule in fields.iter().filter(|f| f.kind == "distance") {
        if rule.path.ends_with("each") {
            assert!(rule.min.unwrap() > 0.0, "{}", rule.path);
        }
    }
    for path in ["function.mtaDeg", "function.blinders.angleDeg"] {
        let rule = fields
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("no field rule for {path}"));
        assert_eq!((rule.min, rule.max), (Some(1.0), Some(90.0)), "{path}");
    }
    let range = |path: &str| {
        let rule = fields
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("no field rule for {path}"));
        (rule.min, rule.min_inclusive, rule.max, rule.max_inclusive)
    };
    for path in [
        "function.loadEncroachment.positiveAngleDeg",
        "function.loadEncroachment.angleDeg",
    ] {
        assert_eq!(range(path), (Some(0.0), false, Some(90.0), true), "{path}");
    }
    assert_eq!(
        range("function.loadEncroachment.negativeAngleDeg"),
        (Some(-90.0), true, Some(0.0), true)
    );
    let text = flat(section);
    assert!(text.contains("no inclined side and no blinder is parallel to the R axis"));
    // The range the kernel calculates a characteristic in is the one the
    // rules name.
    assert!(text.contains("it lies within `10^-50` to `10^50`"));
    assert_eq!(crate::calc::distance::MAGNITUDE_RANGE, (1.0e-50, 1.0e50));
}

/// Every numeric field of the catalogue has both bounds of a hard range,
/// or a list of its only values, and is in one of the tables of
/// architecture 19.3: items 6, 8, 9 and 10 (held by the four tests
/// above) or item 11, whose table this test holds against the catalogue
/// row by row: scope, type, path, unit, hard range and usual range, in
/// the order of the catalogue.
#[test]
fn every_field_has_both_bounds_and_is_in_a_table_of_the_rules() {
    let fields = catalog().fields;
    for rule in &fields {
        let both = rule.min.is_some() && rule.max.is_some();
        assert!(
            both != !rule.allowed.is_empty(),
            "{} {}: both bounds or a list of the only values",
            rule.kind,
            rule.path
        );
        if both {
            assert!(rule.min.unwrap() < rule.max.unwrap(), "{}", rule.path);
            assert!(rule.min.unwrap().is_finite() && rule.max.unwrap().is_finite());
        }
    }

    // The fields of the other tables.
    let in_another_table = |f: &crate::catalog::FieldSpec| {
        let path = f.path.as_str();
        path.starts_with("elementOverride.")
            || (f.scope == FieldScope::Node
                && [".impedance.", ".z12.", ".z13.", ".z23."]
                    .iter()
                    .any(|entry| path.contains(entry)))
            || (f.scope == FieldScope::Element
                && (path == "function.pickup"
                    || ["function.curve.", "pickupTolerance.", "timeTolerance."]
                        .iter()
                        .any(|prefix| path.starts_with(prefix))))
            || f.kind == "distance"
    };

    let section = rules_between("### 19.3 Field rules", "## 20. File format and migration");
    let rows: Vec<Vec<&str>> = section
        .lines()
        .filter(|line| line.starts_with("| `node` | ") || line.starts_with("| `element` | "))
        .map(cells)
        .collect();
    assert_eq!(rows.len(), 60);
    let number = |text: &str| -> f64 {
        text.parse()
            .unwrap_or_else(|_| panic!("\"{text}\" is not a number"))
    };
    // One row of the table for each field of the catalogue it names: a
    // row with several types stands for the same rule in each.
    let mut written: Vec<(FieldScope, String, String)> = Vec::new();
    for row in &rows {
        assert_eq!(row.len(), 6, "{row:?}");
        let scope = match code_names(row[0])[0] {
            "node" => FieldScope::Node,
            "element" => FieldScope::Element,
            other => panic!("scope {other}"),
        };
        let kinds: Vec<&str> = if row[1] == "every type" {
            vec![""]
        } else {
            code_names(row[1])
        };
        assert!(!kinds.is_empty(), "{row:?}");
        let path = code_names(row[2])[0];
        for kind in kinds {
            let rule = fields
                .iter()
                .find(|f| f.scope == scope && f.kind == kind && f.path == path)
                .unwrap_or_else(|| panic!("no field rule for {kind} {path}"));
            assert_eq!(
                rule.unit,
                if row[3] == "none" { "" } else { row[3] },
                "{kind} {path}"
            );
            // "A or B": the only values. "A to B": both bounds allowed.
            // "above A, at most B": A not allowed.
            if let Some((first, second)) = row[4].split_once(" or ") {
                assert_eq!(rule.allowed, [number(first), number(second)], "{path}");
                assert_eq!((rule.min, rule.max), (None, None), "{path}");
            } else {
                let (min, min_inclusive, max) = match row[4].strip_prefix("above ") {
                    Some(rest) => {
                        let (min, max) = rest.split_once(", at most ").expect("range");
                        (number(min), false, number(max))
                    }
                    None => {
                        let (min, max) = row[4].split_once(" to ").expect("range");
                        (number(min), true, number(max))
                    }
                };
                assert_eq!(
                    (rule.min, rule.min_inclusive, rule.max, rule.max_inclusive),
                    (Some(min), min_inclusive, Some(max), true),
                    "{kind} {path}"
                );
            }
            let usual = match row[5] {
                "none" => (None, None),
                text => {
                    let (low, high) = text.split_once(" to ").expect("usual range");
                    (Some(number(low)), Some(number(high)))
                }
            };
            assert_eq!((rule.usual_min, rule.usual_max), usual, "{kind} {path}");
            written.push((scope, kind.to_string(), path.to_string()));
        }
    }
    // The table names every field that no other table holds, each once,
    // and no field of another table.
    let mut expected: Vec<(FieldScope, String, String)> = fields
        .iter()
        .filter(|f| !in_another_table(f))
        .map(|f| (f.scope, f.kind.clone(), f.path.clone()))
        .collect();
    assert_eq!(written.len(), expected.len());
    let key = |entry: &(FieldScope, String, String)| {
        (
            entry.0 == FieldScope::Element,
            entry.1.clone(),
            entry.2.clone(),
        )
    };
    written.sort_by_key(key);
    expected.sort_by_key(key);
    assert_eq!(written, expected);
    // The rows follow the order of the catalogue: each row stands where
    // the first of its fields stands.
    let position = |row: &Vec<&str>| {
        let kind = if row[1] == "every type" {
            ""
        } else {
            code_names(row[1])[0]
        };
        let path = code_names(row[2])[0];
        fields
            .iter()
            .position(|f| f.kind == kind && f.path == path)
            .expect("a field of the catalogue")
    };
    let positions: Vec<usize> = rows.iter().map(position).collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
}

/// The factor that converts a distance setting to primary ohms
/// (architecture 11.2) is formed from ratios and bases whose fields have
/// hard ranges (architecture 19.3, item 11). Whatever is entered inside
/// those ranges, in every unit of the settings, the factor is an argument
/// the distance kernel accepts: it lies between `10^-44` and
/// `5 x 10^42`, inside the range `10^-50` to `10^50` of the kernel, and a
/// characteristic is built with both ends.
#[test]
fn the_factor_of_values_in_range_is_an_argument_the_kernel_accepts() {
    use crate::calc::distance::{characteristic, MAGNITUDE_RANGE};
    let fields = catalog().fields;
    // Smallest and largest value of a field: the ends of its hard range
    // or of its list of values.
    let ends = |kind: &str, path: &str| -> (f64, f64) {
        let rule = fields
            .iter()
            .find(|f| f.kind == kind && f.path == path)
            .unwrap_or_else(|| panic!("no field rule for {kind} {path}"));
        if rule.allowed.is_empty() {
            (
                rule.min.expect("a lower bound"),
                rule.max.expect("an upper bound"),
            )
        } else {
            let least = rule.allowed.iter().copied().fold(f64::INFINITY, f64::min);
            let most = rule.allowed.iter().copied().fold(0.0, f64::max);
            (least, most)
        }
    };
    // Quotient and product of two ranges of numbers greater than 0.
    let over = |a: (f64, f64), b: (f64, f64)| (a.0 / b.1, a.1 / b.0);
    let times = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0, a.1 * b.1);
    let input = |name: &str| ends("relay", &format!("component.inputs[].config.{name}"));

    // The symbols of architecture 11.1.
    let ctr_i = over(
        ends("ct", "component.primaryA"),
        ends("ct", "component.secondaryA"),
    );
    let vtr_i = over(
        ends("vt", "component.ratioPrimary"),
        ends("vt", "component.ratioSecondary"),
    );
    let ctr_p = over(input("ctPrimaryA"), input("ctSecondaryA"));
    let vtr_p = input("vtRatio");
    let base_kv = ends("relay", "component.baseKv");
    let z_base = over(times(base_kv, base_kv), ends("relay", "component.baseMva"));
    let k = ends("", "deltaCtConversion.factor");
    for range in [ctr_i, vtr_i, ctr_p, vtr_p, z_base, k] {
        assert!(range.0 > 0.0 && range.1.is_finite() && range.0 <= range.1);
    }

    // Architecture 11.2: relay ohms to primary ohms, then each unit of
    // the settings to relay ohms.
    let secondary_ohms = times(k, over(vtr_i, ctr_i));
    let primary_ohms = times(over(ctr_p, vtr_p), secondary_ohms);
    let per_unit = times(z_base, primary_ohms);
    let percent = (per_unit.0 / 100.0, per_unit.1 / 100.0);
    let close = |value: f64, expected: f64| (value / expected - 1.0).abs() < 1e-9;
    assert!(close(secondary_ohms.0, 1e-19) && close(secondary_ohms.1, 5e16));
    assert!(close(primary_ohms.0, 1e-31) && close(primary_ohms.1, 5e28));
    assert!(close(per_unit.0, 1e-42) && close(per_unit.1, 5e42));
    assert!(close(percent.0, 1e-44) && close(percent.1, 5e40));
    let least = percent.0;
    let most = per_unit.1;
    assert!(MAGNITUDE_RANGE.0 < least && most < MAGNITUDE_RANGE.1);
    let text = flat(rules_between(
        "### 19.3 Field rules",
        "## 20. File format and migration",
    ));
    assert!(text.contains("(between `10^-44` and `5 x 10^42`)"));

    // The kernel builds a characteristic with either end, at both ends of
    // the range of a reach.
    let reach = ends("distance", "function.reach");
    for factor in [least, most, 1.0] {
        for reach in [reach.0, reach.1] {
            let settings = DistanceSettings {
                shape: DistanceShape::Mho,
                offset_form: OffsetForm::ForwardReachAndReverseOffset,
                reach: Some(reach),
                offset: Some(0.0),
                mta_deg: Some(85.0),
                ..Default::default()
            };
            let built = characteristic(&settings, factor)
                .unwrap_or_else(|error| panic!("factor {factor}, reach {reach}: {error:?}"));
            let ray = built
                .ray_test(crate::calc::distance::TestRay::as_entered(85.0))
                .expect("a ray");
            assert!(
                (ray.reach / (reach * factor) - 1.0).abs() < 1e-12,
                "factor {factor}, reach {reach}: {}",
                ray.reach
            );
        }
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
    // An override with every field entered: the paths below
    // `elementOverride` are followed to their end.
    let entered_override = serde_json::to_value(ElementOverride {
        kind: OverrideKind::Calculation,
        application: Some(Application::Uat),
        option: Some(String::new()),
        units_behind: Some(Vec::new()),
        load: Some(EnteredLoad::default()),
        voltage_kv: Some(1.0),
        statement_type: Some(StatementType::NotLoadResponsive),
        reason: String::new(),
        reference: String::new(),
        by: String::new(),
        date: String::new(),
    })
    .unwrap();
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
                if first == "elementOverride" {
                    let pointer = spec.path["elementOverride".len()..].replace('.', "/");
                    assert!(
                        entered_override.pointer(&pointer).is_some(),
                        "an override has no field {}",
                        spec.path
                    );
                }
            }
        }
    }
}

/// One step of the address of a value inside a JSON document.
#[derive(Clone)]
enum Step {
    Key(String),
    Index(usize),
}

fn value_at<'a>(root: &'a mut Value, pointer: &[Step]) -> &'a mut Value {
    pointer.iter().fold(root, |value, step| match step {
        Step::Key(key) => &mut value[key.as_str()],
        Step::Index(index) => &mut value[*index],
    })
}

/// Field path of the contract (architecture 19.1) with `[]` for an index.
fn spec_path(pointer: &[Step]) -> String {
    let mut path = String::new();
    for step in pointer {
        match step {
            Step::Key(key) => {
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(key);
            }
            Step::Index(_) => path.push_str("[]"),
        }
    }
    path
}

/// `root` with the value at `pointer` replaced, read as a `T` and written
/// again, so that every key of the type is present. `None` when `T` does
/// not accept the replacement.
fn probed<T>(root: &Value, pointer: &[Step], replacement: Value) -> Option<Value>
where
    T: serde::de::DeserializeOwned + serde::Serialize,
{
    let mut probe = root.clone();
    *value_at(&mut probe, pointer) = replacement;
    let typed: T = serde_json::from_value(probe).ok()?;
    Some(serde_json::to_value(&typed).unwrap())
}

/// Collects the paths of every numeric value that a `T` can hold at or
/// below `pointer`: numbers that are entered, values that are not entered
/// (`null`) and accept a number, the items of lists, and the fields of
/// every variant of a tagged object. The type is explored through its
/// deserialiser, so a field added to the model is found without being
/// listed here.
fn numeric_leaves<T>(
    root: &Value,
    pointer: &mut Vec<Step>,
    tags: &BTreeSet<String>,
    skip: &[&str],
    switch_variants: bool,
    out: &mut BTreeSet<String>,
) where
    T: serde::de::DeserializeOwned + serde::Serialize,
{
    assert!(pointer.len() < 16, "the model is not that deep");
    let path = spec_path(pointer);
    if skip.contains(&path.as_str()) {
        return;
    }
    let mut copy = root.clone();
    let value = value_at(&mut copy, pointer).clone();
    let number = |replacement: Value, text: Value| {
        probed::<T>(root, pointer, replacement).is_some()
            && probed::<T>(root, pointer, text).is_none()
    };
    match value {
        Value::Number(_) => {
            out.insert(path);
        }
        Value::Null => {
            if number(json!(2), json!("x")) {
                out.insert(path);
            } else if let Some(expanded) = probed::<T>(root, pointer, json!({})) {
                if !value_at(&mut expanded.clone(), pointer).is_null() {
                    numeric_leaves::<T>(&expanded, pointer, tags, skip, false, out);
                }
            } else {
                for tag in tags {
                    if let Some(expanded) = probed::<T>(root, pointer, json!({ "type": tag })) {
                        numeric_leaves::<T>(&expanded, pointer, tags, skip, false, out);
                    }
                }
            }
        }
        Value::Object(map) => {
            if let (true, Some(Value::String(current))) = (switch_variants, map.get("type")) {
                for tag in tags.iter().filter(|tag| *tag != current) {
                    if let Some(expanded) = probed::<T>(root, pointer, json!({ "type": tag })) {
                        numeric_leaves::<T>(&expanded, pointer, tags, skip, false, out);
                    }
                }
            }
            for key in map.keys() {
                pointer.push(Step::Key(key.clone()));
                numeric_leaves::<T>(root, pointer, tags, skip, true, out);
                pointer.pop();
            }
        }
        Value::Array(items) if items.is_empty() => {
            if number(json!([2]), json!(["x"])) {
                out.insert(format!("{path}[]"));
                return;
            }
            let mut candidates = vec![json!([{}])];
            candidates.extend(tags.iter().map(|tag| json!([{ "type": tag }])));
            for candidate in candidates {
                if let Some(expanded) = probed::<T>(root, pointer, candidate) {
                    pointer.push(Step::Index(0));
                    numeric_leaves::<T>(&expanded, pointer, tags, skip, false, out);
                    pointer.pop();
                }
            }
        }
        Value::Array(items) => {
            for index in 0..items.len() {
                pointer.push(Step::Index(index));
                numeric_leaves::<T>(root, pointer, tags, skip, true, out);
                pointer.pop();
            }
        }
        _ => {}
    }
}

fn type_tags(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(tag)) = map.get("type") {
                out.insert(tag.clone());
            }
            map.values().for_each(|v| type_tags(v, out));
        }
        Value::Array(items) => items.iter().for_each(|v| type_tags(v, out)),
        _ => {}
    }
}

/// Finding VB-17: `catalog().fields` holds a rule for every numeric input
/// (architecture 19.3). The numeric values are found by exploring the model
/// types themselves: every node and element of the sample project and of
/// the case fixtures, every default component and element template, with
/// every value that is not entered, every list and every variant opened.
/// A numeric field added to the model without a rule fails here.
#[test]
fn every_numeric_input_has_a_field_spec() {
    let catalog = catalog();
    let mut projects = vec![serde_json::to_value(samples::full_project()).unwrap()];
    for (_, text) in CASES {
        let case: Value = serde_json::from_str(text).unwrap();
        let project = load_project(&case["project"].to_string()).unwrap().project;
        projects.push(serde_json::to_value(project).unwrap());
    }
    let mut nodes: Vec<Value> = projects
        .iter()
        .flat_map(|project| project["nodes"].as_array().unwrap().clone())
        .collect();
    for (index, component) in default_components().iter().enumerate() {
        nodes.push(json!({ "id": format!("default-{index}"), "component": component }));
    }
    let mut elements: Vec<Value> = catalog
        .element_templates
        .iter()
        .map(|template| serde_json::to_value(&template.element).unwrap())
        .collect();
    for node in &nodes {
        for list in [
            &node["component"]["elements"],
            &node["component"]["tripUnit"]["elements"],
        ] {
            elements.extend(list.as_array().cloned().unwrap_or_default());
        }
    }
    // An override that is not entered cannot be opened by the exploration,
    // because it has no kind until the user gives it one: every
    // template is explored once more with an override.
    let with_override: Vec<Value> = catalog
        .element_templates
        .iter()
        .map(|template| {
            let mut element = serde_json::to_value(&template.element).unwrap();
            element["elementOverride"] = json!({ "kind": "calculation" });
            element
        })
        .collect();
    elements.extend(with_override);
    let mut tags = BTreeSet::new();
    nodes.iter().for_each(|node| type_tags(node, &mut tags));
    elements
        .iter()
        .for_each(|element| type_tags(element, &mut tags));
    // The same content under another id or name is explored once.
    let distinct = |values: &mut Vec<Value>| {
        let mut seen = BTreeSet::new();
        values.retain(|value| {
            let mut content = value.clone();
            for key in ["id", "name", "label", "x", "y", "notes"] {
                content.as_object_mut().unwrap().remove(key);
            }
            seen.insert(content.to_string())
        });
    };
    distinct(&mut nodes);
    distinct(&mut elements);

    // Numbers that are not inputs of the study: the place of the symbol on
    // the drawing (display-only keys, architecture 20.1). The protective
    // elements of a node are explored as elements.
    let node_skip = [
        "x",
        "y",
        "rotation",
        "size",
        "component.elements",
        "component.tripUnit.elements",
    ];
    // (true for a node and false for an element, kind, path)
    let mut found: BTreeSet<(bool, String, String)> = BTreeSet::new();
    for node in &nodes {
        let node = probed::<Node>(node, &[], node.clone()).expect("a node of the contract");
        let kind = node["component"]["type"].as_str().unwrap().to_string();
        let mut leaves = BTreeSet::new();
        for key in node.as_object().unwrap().keys() {
            // The variant of `component` is the kind and is not switched.
            let mut pointer = vec![Step::Key(key.clone())];
            numeric_leaves::<Node>(&node, &mut pointer, &tags, &node_skip, false, &mut leaves);
        }
        found.extend(leaves.into_iter().map(|path| (true, kind.clone(), path)));
    }
    for element in &elements {
        let element = probed::<ProtectionElement>(element, &[], element.clone())
            .expect("an element of the contract");
        let kind = element["function"]["type"].as_str().unwrap().to_string();
        let mut leaves = BTreeSet::new();
        for key in element.as_object().unwrap().keys() {
            let mut pointer = vec![Step::Key(key.clone())];
            numeric_leaves::<ProtectionElement>(
                &element,
                &mut pointer,
                &tags,
                &[],
                false,
                &mut leaves,
            );
        }
        found.extend(leaves.into_iter().map(|path| (false, kind.clone(), path)));
    }
    assert!(
        found.len() > 100,
        "the exploration found {} values",
        found.len()
    );
    // The exploration opens values that are not entered, lists that are
    // empty and variants that are not selected.
    for expected in [
        (true, "syncGenerator", "component.fieldForcing.maxMvar"),
        (true, "transformer3W", "component.ltc.minKv"),
        (
            true,
            "asyncResource",
            "component.capabilityCurve.points[].timeS",
        ),
        (false, "distance", "function.polygon[].r"),
        (false, "overcurrent", "pickupTolerance.noTripMultiple"),
        (false, "overcurrent", "simulations[].coincidentKv"),
        (false, "distance", "elementOverride.load.criterionMw"),
        (
            false,
            "voltageControlled",
            "elementOverride.load.criterionMvar",
        ),
        (false, "voltageRestrained", "elementOverride.voltageKv"),
    ] {
        assert!(
            found.contains(&(expected.0, expected.1.to_string(), expected.2.to_string())),
            "the exploration did not reach {expected:?}"
        );
    }
    let missing: Vec<String> = found
        .iter()
        .filter(|(node, kind, path)| {
            !catalog.fields.iter().any(|spec| {
                (spec.scope == FieldScope::Node) == *node
                    && spec.path == *path
                    && (spec.kind == *kind || (!*node && spec.kind.is_empty()))
            })
        })
        .map(|(node, kind, path)| {
            format!("{} {kind} {path}", if *node { "node" } else { "element" })
        })
        .collect();
    assert!(
        missing.is_empty(),
        "numeric inputs without a FieldSpec:\n{}",
        missing.join("\n")
    );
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
        "OperatingConfigurations",
        "confirmation",
        "Confirmation",
        "migrationNotes",
        "MigrationNote",
        "StudySettings",
        "Annotation",
        "assumptions",
        "UserAssumption",
        "basisNotes",
        "BasisNote",
    ] {
        assert!(project.contains(name), "Project.ts lacks {name}");
    }
    // A value that is not entered is `null` in the declarations as well.
    let study = StudySettings::export_to_string(&cfg).unwrap();
    for field in [
        "restraintEvaluation: RestraintEvaluation | null",
        "capabilitySum: CapabilitySum | null",
        "reactiveWithSynchronous: ReactiveWithSynchronous | null",
        "parallelExportPaths: ParallelExportPaths | null",
    ] {
        assert!(study.contains(field), "StudySettings.ts lacks {field}");
    }
    let element = ProtectionElement::export_to_string(&cfg).unwrap();
    assert!(element.contains("elementOverride: ElementOverride | null"));
    let determination = ElementOverride::export_to_string(&cfg).unwrap();
    for field in [
        "kind: OverrideKind",
        "application: Application | null",
        "option: string | null",
        "unitsBehind: Array<string> | null",
        "load: EnteredLoad | null",
        "voltageKv: number | null",
        "statementType: StatementType | null",
    ] {
        assert!(
            determination.contains(field),
            "ElementOverride.ts lacks {field}"
        );
    }
    let evaluation = Evaluation::export_to_string(&cfg).unwrap();
    for name in [
        "inputFingerprint",
        "DeviceResult",
        "ElementResult",
        "NodeResult",
        "BasisEntry",
        "orphanNotes",
        "BasisNote",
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

// ---------------------------------------------------------------------------
// Case fixtures
// ---------------------------------------------------------------------------

macro_rules! fixtures {
    ($directory:literal: $($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../tests/fixtures/", $directory, "/", $name, ".json")))),*]
    };
}

/// Review cases with the result the rules of docs/architecture.md give for
/// them. Each file holds `id`, `title`, `source`, `notes`, a version 2
/// `project` and `expected`: `elements`, keyed by element id, and where
/// the case is about them `basis` and `anywhere` (see `check_case`). The
/// expected numbers were calculated by script when the files were written;
/// they are the acceptance values for the calculation engine. Until the
/// engine exists `check_case` keeps the files inside the contract and the
/// rules: the projects must load without a warning, every expected name,
/// code and path must exist, and what an expectation states about the
/// application, the override, the basis and the mark "extends Table 1"
/// must agree with the project and with itself.
const CASES: &[(&str, &str)] = fixtures!("cases":
    "figure3-line-relays-two-grids",
    "t10c-paralleled-uats",
    "t11-neutral-side-ct",
    "t12-summed-inputs-different-installed-ratios",
    "t14-three-winding-gsu",
    "t16-gsu-high-side-with-bus",
    "v01-custom-curve-above-last-point",
    "v01-custom-curve-below-first-point",
    "v01-custom-curve-exclusion-7",
    "v02-uat-measurement-below-unit-basis",
    "v02-uat-measurement-no-association",
    "v02-uat-measurement-usable",
    "v03-remote-end-relay",
    "v04-parallel-gsu-different-taps",
    "v04-parallel-gsu-ratios-0-43-percent-apart",
    "v04-parallel-gsu-ratios-equal-within-one-part-in-a-million",
    "v04-parallel-gsu-ratios-just-apart",
    "v04-parallel-gsu-transformers",
    "v05-figure5-unit-terminal-with-tap",
    "v06-relay-between-unit-and-gsu",
    "v07-distance-toward-generation",
    "v08-unit-count-not-entered",
    "v08-values-without-default",
    "v09-option-5b-arithmetic-sum",
    "v09-option-5b-vector-sum",
    "v10-capability-below-rated",
    "v11-generating-unit-not-connected",
    "v11-open-device-and-unit-behind-uat",
    "v12-shared-uat-feeder",
    "v14-no-criterion-and-delta-cts",
    "v15-configurations-without-aggregate",
    "v15-compliant-on-the-configurations-left-selected",
    "v16-option-5b-on-the-gsu",
    "v17-statements-need-a-basis",
    "v18-exclusion-7-at-a-generator",
    "vb05-summed-cts-in-two-voltage-levels",
    "vb06-neutral-side-cts-in-series",
    "vb07-load-at-the-unit-terminals",
    "vb07-two-units-on-one-node",
    "vb07-walk-toward-the-gsu",
    "vb11-uat-high-voltage-winding-on-the-wrong-port",
    "vb12-51vr-at-calculated-voltage",
    "vb12-51vr-at-full-voltage",
    "v19-two-unverified-ratios",
    "v20-tolerance-not-entered",
    "v21-negative-offset",
    "v21-polygon-that-encloses-no-area",
    "v24-kind-and-curve-at-the-interconnection",
    "v25-two-plants-on-one-grid",
    "v26-supervised-element",
    "vb18-twelve-feeders",
    "vb21-diagnostic-scope",
    "scope-a-single-unit",
    "scope-b-1x1-shared-bus",
    "scope-c-1x1-separate-gsu",
    "scope-d-common-hv-bus",
    "scope-e-separate-interconnections",
    "scope-f-2x1",
    "scope-g-asynchronous-one-symbol",
    "scope-g-asynchronous-by-feeder",
    "scope-h-hybrid-shared-bus",
    "scope-h-hybrid-separate-gsu",
    "scope-three-winding-gsu-two-units",
    "m01-two-export-lines-all-generation",
    "m02-two-export-lines-override",
    "m03-self-contained-override-without-gsu",
    "m04-override-21-at-uat",
    "m05-override-across-families",
    "m06-own-evaluation",
    "m07-not-subject-on-only-path",
    "m08-unit-behind-open-breaker",
    "m09-basis-record",
    "m10-reactive-devices-choice-exclude",
    "m10-reactive-devices-choice-add-at-130-percent",
    "m11-lower-real-power-in-the-1x1-states",
    "m12-setting-equal-to-its-limit",
    "m13-override-less-restrictive",
    "m14-reach-set-in-the-wrong-configuration",
    "m15-auxiliary-transformer-of-a-synchronous-condenser",
    "m16-hybrid-pairs-with-a-simulated-option",
    "m17-load-beyond-the-largest-load-of-the-gsu",
    "m18-typical-x-over-r-read-from-the-curve",
    "m19-typical-x-over-r-beyond-the-end-of-the-curve",
    "m20-impedance-base-beyond-its-hard-range",
);

/// The scope fixtures: one plant for each supported arrangement of
/// architecture 1.3, in the order of that section. They are the built-in
/// examples as well (`example_projects`).
const SCOPE_CASES: [&str; 11] = [
    "scope-a-single-unit",
    "scope-b-1x1-shared-bus",
    "scope-c-1x1-separate-gsu",
    "scope-d-common-hv-bus",
    "scope-e-separate-interconnections",
    "scope-f-2x1",
    "scope-g-asynchronous-one-symbol",
    "scope-g-asynchronous-by-feeder",
    "scope-h-hybrid-shared-bus",
    "scope-h-hybrid-separate-gsu",
    "scope-three-winding-gsu-two-units",
];

/// A stored case by its name.
fn stored_case(name: &str) -> Value {
    let (_, text) = (CASES.iter())
        .find(|(case, _)| *case == name)
        .unwrap_or_else(|| panic!("{name} is not stored"));
    serde_json::from_str(text).unwrap()
}

/// Version 1 files, one per case of the migration (architecture 20.3).
const V1_CASES: &[(&str, &str)] = fixtures!("v1":
    "a-lens-angle",
    "b-blinder",
    "c-unnamed-ct",
    "d-unwired-reference",
    "e-defaults",
    "f-tap-changers",
    "g-unknown-keys",
    "h-supervisor",
    "i-no-silent-defaults",
    "j-kind-and-curve",
    "k-statements-not-carried-over",
    "l-line-not-export-only",
    "m-study-choices",
    "n-keys-of-version-2",
    "o-configurations-and-confirmation",
);

/// The keys of a case fixture.
const CASE_KEYS: [&str; 6] = ["id", "title", "source", "notes", "project", "expected"];

fn parse<T: serde::de::DeserializeOwned>(value: &Value, what: &str) -> T {
    serde_json::from_value(value.clone())
        .unwrap_or_else(|e| panic!("{what}: {value} is not a value of the contract ({e})"))
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|v| v.as_str().expect("a string").to_string())
        .collect()
}

/// The decimals with which a value of a unit is printed (architecture
/// 17.4, table of the units). A margin or a clearance, a percentage printed
/// with its sign, has one decimal and is not read from this function.
fn decimals_of(unit: crate::result::Unit, value: f64) -> usize {
    use crate::result::Unit as U;
    match unit {
        U::Kv | U::ASecondary | U::OhmSecondary => 3,
        U::VSecondaryLineToLine | U::VSecondaryLineToNeutral => 2,
        U::APrimary if value.abs() < 10_000.0 => 1,
        U::APrimary => 0,
        U::OhmPrimary | U::Dimensionless => 4,
        U::Mva | U::Mw | U::Mvar | U::Percent | U::Degree => 2,
        U::PerUnit => 5,
        U::Second if value.abs() < 10.0 => 3,
        U::Second => 1,
    }
}

/// The decimals of a margin or a clearance (architecture 17.4).
const MARGIN_DECIMALS: usize = 1;

/// The role of a transformer, as entered.
fn transformer_role(node: &Node) -> Option<TransformerRole> {
    match &node.component {
        Component::Transformer2W(transformer) => transformer.role,
        Component::Transformer3W(transformer) => transformer.role,
        _ => None,
    }
}

/// A stated `ImpedanceUsed` of a two-winding transformer (architecture 8.4
/// and 17): the transformer by its id, and of the impedance that the
/// kernel `calc::xfmr::transformer_impedance` gives for its entry the
/// source, the MVA of the lookup, the X/R, R and X in per unit and whether
/// the end value of the typical curve was held. Every number has the
/// decimals of its unit and is the number of the kernel, rounded; a number
/// that the kernel does not give (no lookup, no X/R) is not stated.
fn check_impedance_used(at: &str, project: &Project, used: &Value) {
    use crate::calc::xfmr::transformer_impedance;
    use crate::result::Unit;
    const KEYS: [&str; 7] = [
        "transformer",
        "source",
        "lookupMva",
        "xOverR",
        "rPu",
        "xPu",
        "outOfRange",
    ];
    for stated in used.as_object().unwrap().keys() {
        assert!(
            KEYS.contains(&stated.as_str()),
            "{at}: impedanceUsed.{stated}"
        );
    }
    let id = used["transformer"]
        .as_str()
        .unwrap_or_else(|| panic!("{at}: impedanceUsed names no transformer"));
    let entry = (project.nodes.iter())
        .find_map(|node| match &node.component {
            Component::Transformer2W(transformer) if node.id == id => Some(&transformer.impedance),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{at}: impedanceUsed: {id} is no two-winding transformer"));
    let kernel = transformer_impedance(entry)
        .unwrap_or_else(|error| panic!("{at}: impedanceUsed of {id}: {error}"));
    assert_eq!(
        used["source"],
        serde_json::to_value(kernel.source).unwrap(),
        "{at}: impedanceUsed.source of {id}"
    );
    assert_eq!(
        used["outOfRange"],
        json!(kernel.out_of_range()),
        "{at}: impedanceUsed.outOfRange of {id}"
    );
    let number = |key: &str, unit: Unit, value: Option<f64>| {
        let what = format!("impedanceUsed.{key} of {id}");
        match (used.get(key), value) {
            (None, None) => {}
            (Some(stated), Some(value)) => {
                let decimals = decimals_of(unit, value);
                let stated = stated_number(at, &what, stated, decimals);
                assert_eq!(
                    format!("{stated:.decimals$}"),
                    format!("{value:.decimals$}"),
                    "{at}: {what} is not the value of the kernel, {value}"
                );
            }
            (stated, value) => {
                panic!("{at}: {what}: stated {stated:?}, and the kernel gives {value:?}")
            }
        }
    };
    number("lookupMva", Unit::Mva, kernel.lookup_mva());
    number("xOverR", Unit::Dimensionless, kernel.x_over_r);
    number("rPu", Unit::PerUnit, Some(kernel.r_pu));
    number("xPu", Unit::PerUnit, Some(kernel.x_pu));
}

/// A number that a fixture states for a `Quantity` of the result. It is
/// written as the engine prints that quantity: rounded half away from zero
/// to `decimals` decimals (architecture 17.4), so that it can be compared
/// with the number in `Quantity.text` digit for digit. A number with more
/// decimals fails here.
fn stated_number(at: &str, what: &str, value: &Value, decimals: usize) -> f64 {
    let number = value
        .as_f64()
        .unwrap_or_else(|| panic!("{at}: {what} is not a number"));
    assert!(
        format!("{number:.decimals$}").parse::<f64>() == Ok(number),
        "{at}: {what} {number} is not rounded to the {decimals} decimals of its unit (architecture 17.4)"
    );
    number
}

/// Whether `path` (architecture 19.1) names a key that `target` writes:
/// every key of the path exists in the object before it, and every index in
/// its list. Below a value that is not entered (`null`) the target writes
/// nothing, and the rest of the path is not checked there: the path of a
/// missing input is used also while its object is `null`
/// (`elementOverride.reason`).
fn path_is_written(target: &Value, path: &str) -> bool {
    let mut value = target;
    for segment in path.split('.').filter(|segment| !segment.is_empty()) {
        let mut parts = segment.split('[');
        let key = parts.next().unwrap();
        if value.is_null() {
            return true;
        }
        let Some(next) = value.get(key) else {
            return false;
        };
        value = next;
        for index in parts {
            if value.is_null() {
                return true;
            }
            let position = index.trim_end_matches(']').parse::<usize>().ok();
            let Some(next) = position.and_then(|position| value.get(position)) else {
                return false;
            };
            value = next;
        }
    }
    true
}

/// `path` with `[]` in place of every index.
fn path_shape(path: &str) -> String {
    let mut shape = String::new();
    let mut in_index = false;
    for character in path.chars() {
        match character {
            '[' => {
                in_index = true;
                shape.push_str("[]");
            }
            ']' => in_index = false,
            _ if in_index => {}
            _ => shape.push(character),
        }
    }
    shape
}

/// Every key path that `value` writes, with `[]` for the items of a list.
/// A key whose value is not entered (`null`) is a path as well.
fn collect_paths(value: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                collect_paths(value, &path, out);
                out.insert(path);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_paths(item, &format!("{prefix}[]"), out);
            }
        }
        _ => {}
    }
}

/// The key paths that the projects of the case fixtures write: by a
/// project, by a node of each component type and by a protective element.
/// `path_is_written` cannot follow a path below a value that is not
/// entered; such a path is held against these.
#[derive(Default)]
struct WrittenPaths {
    project: BTreeSet<String>,
    /// By the `type` of the component.
    nodes: std::collections::BTreeMap<String, BTreeSet<String>>,
    elements: BTreeSet<String>,
}

fn written_paths() -> WrittenPaths {
    let mut paths = WrittenPaths::default();
    for (_, text) in CASES {
        let case: Value = serde_json::from_str(text).unwrap();
        let project = load_project(&case["project"].to_string()).unwrap().project;
        collect_paths(
            &serde_json::to_value(&project).unwrap(),
            "",
            &mut paths.project,
        );
        for node in &project.nodes {
            let written = serde_json::to_value(node).unwrap();
            let kind = written["component"]["type"].as_str().unwrap().to_string();
            collect_paths(&written, "", paths.nodes.entry(kind).or_default());
            for element in protective_elements(&node.component) {
                let written = serde_json::to_value(element).unwrap();
                collect_paths(&written, "", &mut paths.elements);
            }
        }
    }
    paths
}

/// Whether a path stated by a fixture is a path of the model: the target
/// writes it as far as its values are entered, and one project of the
/// fixtures writes the whole of it. A path below a value that is not
/// entered (`deltaCtConversion.factor` while the object is `null`) is
/// therefore not accepted unseen.
fn path_is_known(target: &Value, path: &str, examples: &BTreeSet<String>) -> bool {
    path_is_written(target, path) && (path.is_empty() || examples.contains(&path_shape(path)))
}

/// The protective elements a node holds: those of a relay, or of the trip
/// unit of a breaker.
fn protective_elements(component: &Component) -> &[ProtectionElement] {
    match component {
        Component::Relay(relay) => relay.elements.as_slice(),
        Component::Breaker(breaker) => breaker
            .trip_unit
            .as_ref()
            .map_or(&[][..], |trip_unit| trip_unit.elements.as_slice()),
        _ => &[],
    }
}

/// The relay type an element is reported as (architecture 9.1).
fn relay_type(element: &ProtectionElement) -> crate::result::FunctionCode {
    use crate::result::FunctionCode as F;
    let directional = element.direction != Direction::NonDirectional;
    match &element.function {
        ElementFunction::Distance(_) => F::Distance,
        ElementFunction::VoltageRestrained(_) => F::VoltageRestrained,
        ElementFunction::VoltageControlled(_) => F::VoltageControlled,
        ElementFunction::Overcurrent(settings) => match settings.kind {
            OvercurrentKind::Instantaneous50 if directional => F::DirectionalInstantaneous,
            OvercurrentKind::Instantaneous50 => F::Instantaneous,
            OvercurrentKind::Time51 if directional => F::DirectionalTimeOvercurrent,
            OvercurrentKind::Time51 => F::TimeOvercurrent,
            OvercurrentKind::TripUnitLongTime => F::TripUnitLongTime,
            OvercurrentKind::TripUnitShortTime => F::TripUnitShortTime,
            OvercurrentKind::TripUnitInstantaneous => F::TripUnitInstantaneous,
        },
    }
}

/// The options of the derived cell of an application and a relay type
/// (architecture 9.2), each option of a hybrid pair by itself.
fn cell_options(
    catalog: &Catalog,
    application: Application,
    relay_type: crate::result::FunctionCode,
) -> Vec<&str> {
    (catalog.derived_cells.iter())
        .filter(|cell| cell.application == application && cell.element_types.contains(&relay_type))
        .flat_map(|cell| cell.options.iter().flat_map(|option| option.split('+')))
        .collect()
}

/// The text of a status and whether the status rests on an override
/// (architecture 21.1, table of the status texts, and 17.2). `kind` is the
/// kind of the `overrideResult` of the element, `same_without` whether the
/// run without the override ends in the same status. `None` for a
/// combination the rules do not have.
fn status_text(
    status: crate::result::Status,
    kind: Option<OverrideKind>,
    same_without: bool,
) -> Option<(&'static str, bool)> {
    use crate::result::Status as S;
    use OverrideKind as K;
    Some(match (status, kind) {
        (S::Compliant, None) => ("Compliant", false),
        (S::Compliant, Some(K::Calculation)) => ("Compliant (override)", true),
        (S::NonCompliant, None) => ("Non-compliant", false),
        (S::NonCompliant, Some(K::Calculation)) => ("Non-compliant (override)", true),
        (S::NotApplicable, Some(K::NotSubject)) => ("Not applicable (user's statement)", true),
        (S::NotApplicable, Some(K::Calculation)) if !same_without => {
            ("Not applicable (override)", true)
        }
        (S::NotApplicable, None | Some(K::Calculation)) => ("Not applicable", false),
        (S::EntityEvaluated, Some(K::OwnEvaluation)) => ("Evaluated by the user", true),
        (S::Incomplete, _) => ("Incomplete", false),
        (S::NotSupported, _) => ("Not supported", false),
        (S::Excluded, Some(K::Calculation)) if !same_without => ("Excluded (override)", true),
        (S::Excluded, None | Some(K::Calculation)) => ("Excluded", false),
        _ => return None,
    })
}

/// Part and position of a key of `ElementResult.basis` in the order of the
/// record (architecture 22, parts 1 to 5): the choices in the order of the
/// catalogue, `configurations`, the register in its order, the inputs in
/// the order of their list, then the elected option or the override of the
/// element and its exclusion claim. `None` for a key the record cannot hold
/// for the element: an id that the catalogue does not have, the entry of
/// another element, an assumption of the user (`user:<id>`, part 6,
/// which a fixture does not state).
fn basis_rank(catalog: &Catalog, key: &str, element_id: &str) -> Option<(u8, usize)> {
    if key == "configurations" {
        return Some((2, 0));
    }
    let (kind, id) = key.split_once(':')?;
    match kind {
        "choice" => (catalog.choices.iter())
            .position(|choice| choice.id.to_string() == id)
            .map(|position| (1, position)),
        "assumption" => (catalog.assumptions.iter())
            .position(|assumption| assumption.id == id)
            .map(|position| (3, position)),
        "input" => (catalog.basis_inputs.iter())
            .position(|input| input.id == id)
            .map(|position| (4, position)),
        "elected" | "override" if id == element_id => Some((5, 0)),
        "exclusion" if id == element_id => Some((5, 1)),
        _ => None,
    }
}

/// The expectation `overrideResult` of an element against the override as
/// the project holds it (architecture 16.4, `OverrideResult`). It states
/// `kind`, `statementType` where the override has one, `selfContained`,
/// `fields` (the names of the entered calculation fields, in the order of
/// the contract) and `withoutOverride`: the status of the run without the
/// override with its code, the application, the governing option with its
/// margin where that run ends in a verdict, and the codes of its "not
/// supported" reasons and of its Errors. The governing option of that run
/// is an option of the cell of its application and the relay type of the
/// element: the run has no election. Returns the kind and the status of
/// the run without the override.
///
/// `compared` is stated where the run without the override has its own
/// value beside an entered `load` or `voltageKv` (rule 10 of architecture
/// 16.4, the self-check): by the name of the field the numbers behind
/// `OverriddenField.entered`, `.determined` and `.ratio`. `entered` is the
/// magnitude of the entered criterion in MVA, or the entered voltage in
/// kV; `determined` the value of the tool in the same unit; `ratio`
/// entered over determined. The Warning `override-less-restrictive` is
/// held against the ratio, at the field concerned: a smaller criterion or
/// a higher voltage gives a less restrictive limit. `expectation` is the
/// expectation of the element, which lists the diagnostics.
fn check_override_result(
    at: &str,
    catalog: &Catalog,
    result: &Value,
    entered: &ElementOverride,
    relay_type: crate::result::FunctionCode,
    expectation: &Value,
) -> (OverrideKind, crate::result::Status) {
    use crate::result::{OverrideField, Status, Unit};
    let keys = |value: &Value, allowed: &[&str], required: &[&str], what: &str| {
        let object = value
            .as_object()
            .unwrap_or_else(|| panic!("{at}: {what} is not an object"));
        for key in object.keys() {
            assert!(
                allowed.contains(&key.as_str()),
                "{at}: {what}.{key} is not a key"
            );
        }
        for key in required {
            assert!(
                object.contains_key(*key),
                "{at}: {what}.{key} is not stated"
            );
        }
    };
    keys(
        result,
        &[
            "kind",
            "statementType",
            "selfContained",
            "fields",
            "compared",
            "withoutOverride",
        ],
        &["kind", "selfContained", "fields", "withoutOverride"],
        "overrideResult",
    );
    let kind: OverrideKind = parse(&result["kind"], at);
    assert_eq!(kind, entered.kind, "{at}: overrideResult.kind");
    assert_eq!(
        result.get("statementType").cloned().unwrap_or(Value::Null),
        serde_json::to_value(entered.statement_type).unwrap(),
        "{at}: overrideResult.statementType is not that of the override"
    );
    // The entered calculation fields, in the order of the contract.
    let mut fields = Vec::new();
    if kind == OverrideKind::Calculation {
        for (field, is_entered) in [
            (OverrideField::Application, entered.application.is_some()),
            (OverrideField::Option, entered.option.is_some()),
            (OverrideField::UnitsBehind, entered.units_behind.is_some()),
            (OverrideField::Load, entered.load.is_some()),
            (OverrideField::VoltageKv, entered.voltage_kv.is_some()),
        ] {
            if is_entered {
                fields.push(serde_json::to_value(field).unwrap());
            }
        }
    }
    assert_eq!(
        result["fields"],
        Value::Array(fields.clone()),
        "{at}: overrideResult.fields are not the entered calculation fields"
    );
    // Self-contained (architecture 16.4, table of the words used): an
    // override of kind `calculation` in which every quantity of the limit
    // of its option is entered. Options 3 and 6 have a limit with the
    // voltage alone; Options 5b and 13b are never self-contained; every
    // other option needs the criterion as well.
    let self_contained = result["selfContained"]
        .as_bool()
        .unwrap_or_else(|| panic!("{at}: overrideResult.selfContained"));
    let every_quantity = kind == OverrideKind::Calculation
        && entered.application.is_some()
        && entered.voltage_kv.is_some()
        && match entered.option.as_deref() {
            None | Some("5b" | "13b") => false,
            Some("3" | "6") => true,
            Some(_) => entered.load.is_some(),
        };
    assert_eq!(
        self_contained, every_quantity,
        "{at}: overrideResult.selfContained: an override is self-contained when every quantity of the limit of its option is entered, and only then (architecture 16.4)"
    );

    // The self-check (architecture 16.4, rule 10).
    let raised = expectation.get("diagnostics").map_or(Vec::new(), strings);
    let warned_at = |field: &str| {
        let path = format!("elementOverride.{field}");
        raised
            .iter()
            .any(|code| code == "override-less-restrictive")
            && (expectation.get("diagnosticsAt"))
                .and_then(|located| located.get("override-less-restrictive"))
                .is_some_and(|paths| strings(paths).contains(&path))
    };
    let impedance = (catalog.families.iter()).any(|family| {
        family.id == crate::catalog::OptionFamily::Impedance
            && family.element_types.contains(&relay_type)
    });
    let compared = result.get("compared").map(|compared| {
        compared
            .as_object()
            .filter(|compared| !compared.is_empty())
            .unwrap_or_else(|| panic!("{at}: overrideResult.compared states no field"))
    });
    for (field, values) in compared.into_iter().flatten() {
        let what = format!("overrideResult.compared.{field}");
        let all = ["entered", "determined", "ratio"];
        keys(values, &all, &all, &what);
        // The entered value, read from the project.
        let (of_project, unit) = match field.as_str() {
            "load" => {
                let load = entered.load.as_ref();
                let part = |part: Option<f64>| {
                    part.unwrap_or_else(|| panic!("{at}: {what}: the criterion is not entered"))
                };
                let mw = part(load.and_then(|load| load.criterion_mw));
                let mvar = part(load.and_then(|load| load.criterion_mvar));
                (crate::calc::math::hypot(mw, mvar), Unit::Mva)
            }
            "voltageKv" => (
                (entered.voltage_kv)
                    .unwrap_or_else(|| panic!("{at}: {what}: the voltage is not entered")),
                Unit::Kv,
            ),
            other => panic!("{at}: overrideResult.compared.{other}: a ratio is given for load and voltageKv alone"),
        };
        let number = |key: &str, decimals: usize| {
            stated_number(at, &format!("{what}.{key}"), &values[key], decimals)
        };
        let decimals = decimals_of(unit, of_project);
        let stated = number("entered", decimals);
        assert!(
            format!("{of_project:.decimals$}").parse::<f64>() == Ok(stated),
            "{at}: {what}.entered {stated} is not the value {of_project} that the override enters"
        );
        let determined = number("determined", decimals);
        assert!(determined > 0.0, "{at}: {what}.determined");
        let ratio = number("ratio", decimals_of(Unit::Dimensionless, 1.0));
        assert!(
            (ratio - of_project / determined).abs() < 1e-4,
            "{at}: {what}.ratio {ratio} is not {of_project} over {determined}"
        );
        // A smaller criterion and a higher voltage give a less restrictive
        // limit. For a distance element a criterion at a smaller angle
        // does so as well, which the ratio does not show.
        let less_restrictive = match unit {
            Unit::Mva => ratio < 1.0,
            _ => ratio > 1.0,
        };
        if less_restrictive {
            assert!(
                warned_at(field),
                "{at}: {what}: the entered value gives a less restrictive limit than that of the tool: override-less-restrictive is raised at elementOverride.{field} (architecture 16.4, rule 10)"
            );
        } else if unit == Unit::Kv || !impedance {
            assert!(
                !warned_at(field),
                "{at}: {what}: override-less-restrictive at elementOverride.{field}, and the entered value does not give a less restrictive limit"
            );
        }
    }
    // The Warning is raised at a field that is entered, and at `load` or
    // `voltageKv` only beside the value of the tool.
    for (field, is_entered) in [
        ("load", entered.load.is_some()),
        ("voltageKv", entered.voltage_kv.is_some()),
        ("unitsBehind", entered.units_behind.is_some()),
    ] {
        if warned_at(field) {
            assert!(
                kind == OverrideKind::Calculation && is_entered,
                "{at}: override-less-restrictive at elementOverride.{field}, which the override does not enter"
            );
            assert!(
                field == "unitsBehind" || compared.is_some_and(|compared| compared.contains_key(field)),
                "{at}: override-less-restrictive at elementOverride.{field} without the value of the tool beside the entered one (overrideResult.compared.{field})"
            );
        }
    }
    if raised
        .iter()
        .any(|code| code == "override-less-restrictive")
    {
        assert!(
            ["load", "voltageKv", "unitsBehind"].into_iter().any(warned_at),
            "{at}: override-less-restrictive is raised at the field concerned (diagnosticsAt; architecture 16.4, rule 10)"
        );
    }

    let without = &result["withoutOverride"];
    keys(
        without,
        &[
            "status",
            "statusCode",
            "application",
            "governingOption",
            "marginPercent",
            "notSupported",
            "errors",
        ],
        &["status", "statusCode", "notSupported", "errors"],
        "overrideResult.withoutOverride",
    );
    let status: Status = parse(&without["status"], at);
    let code = without["statusCode"].as_str().unwrap_or_default();
    assert!(
        catalog
            .status_codes
            .iter()
            .any(|info| info.code.as_str() == code && info.status == status),
        "{at}: withoutOverride: status code {code} is not a code of {status:?}"
    );
    let application =
        (without.get("application")).map(|application| parse::<Application>(application, at));
    let reasons = strings(&without["notSupported"]);
    for code in &reasons {
        assert!(
            (catalog.not_supported.iter()).any(|reason| reason.code.as_str() == code),
            "{at}: withoutOverride: \"not supported\" code {code}"
        );
    }
    // As for the element itself (architecture 16.1): not supported has a
    // reason, and a verdict is reached only when none is left.
    match status {
        Status::NotSupported => assert!(
            !reasons.is_empty(),
            "{at}: withoutOverride: not supported without a reason"
        ),
        Status::Compliant | Status::NonCompliant => assert!(
            reasons.is_empty(),
            "{at}: withoutOverride: a reason beside a verdict"
        ),
        _ => {}
    }
    for code in strings(&without["errors"]) {
        assert!(
            catalog.diagnostics.iter().any(|diagnostic| {
                diagnostic.code.as_str() == code
                    && diagnostic.severity == crate::result::Severity::Error
            }),
            "{at}: withoutOverride: {code} is not an Error of the catalogue"
        );
    }
    // The governing option and its margin are those of a verdict.
    let verdict = matches!(status, Status::Compliant | Status::NonCompliant);
    for key in ["governingOption", "marginPercent"] {
        assert_eq!(
            without.get(key).is_some(),
            verdict,
            "{at}: withoutOverride.{key}: governing option and margin are stated for a verdict, and only for one"
        );
    }
    if verdict {
        let option = without["governingOption"].as_str().unwrap_or_default();
        assert!(
            catalog.options.iter().any(|info| info.id == option),
            "{at}: withoutOverride: option {option}"
        );
        // The run without the override has no election: its governing
        // option is one of the cell that the tool derives.
        let application = application.unwrap_or_else(|| {
            panic!("{at}: withoutOverride.application is not stated beside the governing option")
        });
        assert!(
            cell_options(catalog, application, relay_type).contains(&option),
            "{at}: withoutOverride: option {option} is not in the cell of {application:?} for {relay_type:?}"
        );
        let margin = stated_number(
            at,
            "withoutOverride.marginPercent",
            &without["marginPercent"],
            MARGIN_DECIMALS,
        );
        assert_eq!(
            margin > 0.0,
            status == Status::Compliant,
            "{at}: withoutOverride: margin {margin} beside {status:?}"
        );
    }
    (kind, status)
}

/// What the project itself shows of the exclusion claim of an element
/// (architecture 15): each reason for which the claim cannot make the
/// element `Excluded`, whatever an expectation states for it.
#[derive(Default)]
struct ClaimReading {
    /// Errors on the claim, each with the code of its diagnostic and what
    /// raises it: the exclusion is not open to the type of the element
    /// (column "Applies to" and rule 2), the supervised element that is
    /// named cannot be one (row 3 and rule 8), Exclusion 8 is claimed on an
    /// element (row 8). The element is `Incomplete`, `model-error`.
    errors: Vec<(&'static str, String)>,
    /// The paths of the required statements and of the inputs of the check
    /// that are not entered (rules 1 and 4; the tolerances: architecture
    /// 14.2). Each is a missing input and the element is `Incomplete`.
    lacking: Vec<String>,
    /// Why the claim cannot be taken to hold where neither list says it:
    /// whether the exclusion is open to the element cannot be read from
    /// what is entered, or the supervised element is not evaluated.
    open: Option<String>,
    /// Exclusion 3: the id of the supervised element, where the claim
    /// names an element that can be one.
    supervised: Option<String>,
}

/// The exclusion claim of an element as the project holds it, read by the
/// table and the rules of architecture 15. `elements` holds every
/// protective element of the project by id. What needs the derivation is
/// not read here: the application of Exclusion 6 (`check_case` reads it
/// where the expectation states it), the current transformers of the
/// element that Exclusion 3 names, the available option of Exclusion 7.
fn read_claim(
    element: &ProtectionElement,
    elements: &std::collections::BTreeMap<&str, &ProtectionElement>,
) -> ClaimReading {
    use crate::result::FunctionCode as F;
    let mut reading = ClaimReading::default();
    let Some(claim) = &element.exclusion else {
        return reading;
    };
    let relay_type = relay_type(element);
    let not_open = |to: &str| {
        (
            "exclusion-not-applicable-to-element",
            format!(
                "Exclusion {} is open to {to}, and the element is reported as {relay_type:?}",
                serde_json::to_value(claim.exclusion)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .trim_start_matches('e')
            ),
        )
    };
    if claim.exclusion == ExclusionId::E8 {
        reading.errors.push((
            "exclusion-8-not-claimable",
            "Exclusion 8 is stated on the trip unit, not claimed on an element".to_string(),
        ));
        return reading;
    }
    // Rule 1: the justification for every claim, the evidence for the
    // exclusions that the tool cannot check.
    if claim.justification.trim().is_empty() {
        reading.lacking.push("exclusion.justification".to_string());
    }
    let curve = match &element.function {
        ElementFunction::Overcurrent(settings) => settings.curve.as_ref(),
        _ => None,
    };
    // Whether the checks of Exclusions 6 and 7 can be made: they read the
    // curve, the low side of the pickup tolerance and both terms of the
    // time tolerance, and none of them has a default.
    let inputs_of_the_check = |reading: &mut ClaimReading| {
        if curve.is_none() {
            reading.lacking.push("function.curve".to_string());
        }
        let low_side = match &element.pickup_tolerance {
            None => Some("pickupTolerance"),
            Some(PickupTolerance::Percent { minus_percent, .. }) => minus_percent
                .is_none()
                .then_some("pickupTolerance.minusPercent"),
            Some(PickupTolerance::Band {
                no_trip_multiple, ..
            }) => no_trip_multiple
                .is_none()
                .then_some("pickupTolerance.noTripMultiple"),
        };
        reading.lacking.extend(low_side.map(str::to_string));
        match &element.time_tolerance {
            None => reading.lacking.push("timeTolerance".to_string()),
            Some(tolerance) => {
                for (term, entered) in [
                    ("timeTolerance.minusPercent", tolerance.minus_percent),
                    ("timeTolerance.minusSeconds", tolerance.minus_seconds),
                ] {
                    if entered.is_none() {
                        reading.lacking.push(term.to_string());
                    }
                }
            }
        }
    };
    match claim.exclusion {
        ExclusionId::E1 | ExclusionId::E2 | ExclusionId::E4 | ExclusionId::E5 => {
            if claim.evidence_reference.trim().is_empty() {
                reading
                    .lacking
                    .push("exclusion.evidenceReference".to_string());
            }
        }
        ExclusionId::E3 if relay_type != F::Instantaneous => {
            (reading.errors).push(not_open("an instantaneous overcurrent element (50)"));
        }
        ExclusionId::E3 => {
            let code = "supervised-element-invalid";
            match claim.supervised_element.as_deref() {
                None => reading
                    .lacking
                    .push("exclusion.supervisedElement".to_string()),
                Some(name) if name.trim().is_empty() => reading
                    .lacking
                    .push("exclusion.supervisedElement".to_string()),
                Some(name) if name == element.id => reading.errors.push((
                    code,
                    "the supervised element that is named is the claiming element itself"
                        .to_string(),
                )),
                Some(name) => match elements.get(name) {
                    None => reading
                        .errors
                        .push((code, format!("the supervised element {name} is no element"))),
                    Some(named) if !matches!(named.function, ElementFunction::Distance(_)) => {
                        reading.errors.push((
                            code,
                            format!("the supervised element {name} is no distance element"),
                        ))
                    }
                    Some(named) => {
                        // A disabled element is not evaluated and holds no
                        // exclusion (rule 9).
                        if !named.enabled {
                            reading.open =
                                Some(format!("the supervised element {name} is not enabled"));
                        }
                        reading.supervised = Some(name.to_string());
                    }
                },
            }
        }
        ExclusionId::E6 if relay_type != F::TimeOvercurrent => {
            reading.errors.push(not_open("a 51 element"));
        }
        ExclusionId::E6 => {
            // The extremely inverse families of the row; a parametric
            // curve with the exponent 2.
            let extremely_inverse = curve.and_then(|curve| match curve.family {
                CurveFamily::IeeeExtremelyInverse
                | CurveFamily::IecExtremelyInverse
                | CurveFamily::SelU4
                | CurveFamily::GeIacExtremelyInverse
                | CurveFamily::GeAnsiExtremelyInverse => Some(true),
                CurveFamily::Parametric => (curve.equation)
                    .and_then(|equation| equation.p)
                    .map(|exponent| exponent == 2.0),
                _ => Some(false),
            });
            match (curve, extremely_inverse) {
                (Some(curve), Some(false)) => reading.errors.push((
                    "exclusion-not-applicable-to-element",
                    format!(
                        "Exclusion 6 is open to an extremely inverse curve, and the family is {:?}",
                        curve.family
                    ),
                )),
                (Some(_), None) => {
                    reading.open =
                        Some("the exponent of the parametric curve is not entered".to_string());
                    inputs_of_the_check(&mut reading);
                }
                _ => inputs_of_the_check(&mut reading),
            }
        }
        ExclusionId::E7 => {
            // A time-delayed overcurrent element: 51, 67 time, long-time,
            // short-time, and a 50 or 67 instantaneous with a definite time
            // delay above 0. Without a curve such an element operates in
            // 0 s (architecture 14.1).
            let time_delayed = match relay_type {
                F::TimeOvercurrent
                | F::DirectionalTimeOvercurrent
                | F::TripUnitLongTime
                | F::TripUnitShortTime => Ok(true),
                F::Instantaneous | F::DirectionalInstantaneous => match curve {
                    None => Ok(false),
                    Some(curve) if curve.family == CurveFamily::DefiniteTime => curve
                        .definite_time_s
                        .map(|delay| delay > 0.0)
                        .ok_or("the definite time delay of the element is not entered"),
                    // An Error of its own (architecture 9.1).
                    Some(_) => Err("kind and curve of the element contradict each other"),
                },
                _ => Ok(false),
            };
            match time_delayed {
                Ok(true) => inputs_of_the_check(&mut reading),
                Ok(false) => reading.errors.push(not_open(
                    "a time-delayed overcurrent element (a 50 or 67 instantaneous only with a definite time delay above 0)",
                )),
                Err(why) => reading.open = Some(why.to_string()),
            }
        }
        ExclusionId::E8 => {}
    }
    reading
}

/// `Evaluation.configurations` in the form in which a case states it under
/// `expected.configurations`: every unit by its id, and the Real Power of a
/// unit in a state as the number the engine prints (architecture 7, item
/// 16, and 17.4).
fn stated_configurations(basis: &crate::result::ConfigurationBasis) -> Value {
    let ids = |units: &[crate::result::NodeRef]| -> Vec<String> {
        units.iter().map(|unit| unit.id.clone()).collect()
    };
    let dependences: Vec<Value> = (basis.dependences.iter())
        .map(|dependence| {
            json!({
                "unit": dependence.unit.id,
                "runsOnlyWith": ids(&dependence.runs_only_with),
            })
        })
        .collect();
    let groups: Vec<Value> = (basis.groups.iter())
        .map(|group| {
            let states: Vec<Value> = (group.states.iter())
                .map(|state| {
                    let real_power: Vec<Value> = (state.real_power.iter())
                        .map(|power| {
                            let mw = power.mw.as_ref().map(|mw| {
                                let printed = mw.text.trim_end_matches(" MW");
                                printed.parse::<f64>().unwrap_or_else(|_| {
                                    panic!("the Real Power \"{}\" is not a number of MW", mw.text)
                                })
                            });
                            json!({
                                "unit": power.unit.id,
                                "mw": mw,
                                "entered": power.entered,
                                "reference": power.reference,
                            })
                        })
                        .collect();
                    json!({
                        "id": state.id,
                        "name": state.name,
                        "inService": ids(&state.in_service),
                        "evaluated": state.evaluated,
                        "reason": state.reason,
                        "realPower": real_power,
                    })
                })
                .collect();
            json!({ "units": ids(&group.units), "states": states })
        })
        .collect();
    json!({ "dependences": dependences, "groups": groups })
}

/// The configurations that the expectation of an element states
/// (`ElementResult.configurations`) against those that
/// `element_configurations` forms for the units behind it and its relevant
/// units as the expectation states them (architecture 7, items 7 to 9):
/// the same configurations in the same order, each with its id, its name,
/// the relevant units in service and the combinations it also stands for.
fn check_stated_configurations(at: &str, project: &Project, expectation: &Value) {
    use crate::configurations::{element_configurations, generate, ElementConfigurations};
    let Some(stated) = expectation.get("configurations") else {
        return;
    };
    let units = |key: &str| {
        let stated = expectation
            .get(key)
            .unwrap_or_else(|| panic!("{at}: configurations are stated without {key}"));
        strings(stated)
    };
    let (behind, relevant) = (units("unitsBehind"), units("relevantUnits"));
    for unit in &behind {
        assert!(
            relevant.contains(unit),
            "{at}: the unit {unit} behind the element is not among its relevant units"
        );
    }
    let behind: Vec<&str> = behind.iter().map(String::as_str).collect();
    let relevant: Vec<&str> = relevant.iter().map(String::as_str).collect();
    let generated = generate(project);
    let formed = match element_configurations(&generated, &behind, &relevant) {
        ElementConfigurations::Formed { configurations, .. } => configurations,
        other => panic!("{at}: no configuration is formed for the units stated: {other:?}"),
    };
    let formed: Vec<Value> = (formed.iter())
        .map(|configuration| {
            let summary = &configuration.summary;
            let in_service: Vec<&str> = (summary.in_service.iter())
                .map(|unit| unit.id.as_str())
                .collect();
            let also: Vec<Value> = (summary.also_stands_for.iter())
                .map(|other| json!({ "id": other.id, "name": other.name }))
                .collect();
            json!({
                "id": summary.id,
                "name": summary.name,
                "inService": in_service,
                "alsoStandsFor": also,
            })
        })
        .collect();
    assert_eq!(
        *stated,
        json!(formed),
        "{at}: the configurations are not those that the units behind and the relevant units give (architecture 7)"
    );
}

/// The margin that an option or an outcome states: `clearancePercent` for
/// Option 5b, `marginPercent` for every other.
fn stated_margin(outcome: &Value) -> Option<f64> {
    (outcome.get("marginPercent"))
        .or_else(|| outcome.get("clearancePercent"))
        .and_then(Value::as_f64)
}

/// The outcomes by configuration that an option states (`outcomes`, the
/// `ConfigurationOutcome`s of `OptionResult.configurations`) against the
/// option and against the configurations of the element (architecture 7,
/// item 13, and 10.2): one outcome for every configuration in their order,
/// the numbers with the decimals of their units, the option met when every
/// outcome is, and the governing outcome the one with the smallest margin,
/// whose limit, margin and configuration the option carries.
fn check_outcomes(at: &str, option: &str, outcome: &Value, expectation: &Value) {
    use crate::result::Unit;
    let Some(outcomes) = outcome.get("outcomes") else {
        return;
    };
    let at = format!("{at}: option {option}");
    let outcomes = outcomes.as_array().unwrap();
    let configurations = expectation
        .get("configurations")
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("{at}: outcomes without the configurations of the element"));
    let ids = |list: &[Value], key: &str| -> Vec<String> {
        (list.iter())
            .map(|entry| entry[key].as_str().expect("an id").to_string())
            .collect()
    };
    assert_eq!(
        ids(outcomes, "configurationId"),
        ids(configurations, "id"),
        "{at}: one outcome for every configuration of the element, in their order"
    );
    let unit = outcome.get("unit").map(|unit| parse::<Unit>(unit, &at));
    for stated in outcomes {
        let of = format!("{at}, configuration {}", stated["configurationId"]);
        for (key, value) in stated.as_object().unwrap() {
            let number = value.as_f64().unwrap_or_default();
            match key.as_str() {
                "configurationId" => {}
                "met" | "governing" => assert!(value.is_boolean(), "{of}: {key}"),
                "voltageKv" => {
                    stated_number(&of, key, value, decimals_of(Unit::Kv, number));
                }
                "voltagePu" => {
                    stated_number(&of, key, value, decimals_of(Unit::PerUnit, number));
                }
                "limit" => {
                    let unit = unit.unwrap_or_else(|| panic!("{of}: limit without its unit"));
                    stated_number(&of, key, value, decimals_of(unit, number));
                }
                "marginPercent" | "clearancePercent" => {
                    let margin = stated_number(&of, key, value, MARGIN_DECIMALS);
                    assert_eq!(
                        stated["met"],
                        json!(margin > 0.0),
                        "{of}: {key} {margin} does not have the sign of the outcome"
                    );
                    assert_eq!(key == "clearancePercent", option == "5b", "{of}: {key}");
                }
                // `LoadPoint`: the criterion of the option, margins included.
                "load" => {
                    let mut point = [0.0; 4];
                    let parts = [
                        ("pMw", Unit::Mw),
                        ("qMvar", Unit::Mvar),
                        ("sMva", Unit::Mva),
                        ("angleDeg", Unit::Degree),
                    ];
                    assert_eq!(value.as_object().unwrap().len(), parts.len(), "{of}: load");
                    for (index, (part, unit)) in parts.into_iter().enumerate() {
                        let stated = value
                            .get(part)
                            .unwrap_or_else(|| panic!("{of}: load without {part}"));
                        let number = stated.as_f64().unwrap_or_default();
                        point[index] = stated_number(&of, part, stated, decimals_of(unit, number));
                    }
                    // The apparent power is that of the two parts, within
                    // the rounding of the three numbers.
                    assert!(
                        (crate::calc::math::hypot(point[0], point[1]) - point[2]).abs() < 0.02,
                        "{of}: load: {} MVA is not the apparent power of {} MW and {} Mvar",
                        point[2],
                        point[0],
                        point[1]
                    );
                }
                other => panic!("{of}: unknown key \"{other}\" of an outcome"),
            }
        }
        // The limit is that of the criterion and the voltage stated beside
        // it (architecture 9.4): `1000 S / (sqrt(3) V)` in primary amperes,
        // `V^2 / S` in primary ohms, and `0.75 V` for the control voltage
        // of Options 3 and 6. The three numbers are stated rounded, so the
        // limit is held within the range that their last decimals leave.
        let half = |value: &Value, unit: Unit| {
            let number = value.as_f64().unwrap_or_default();
            // Half a unit of the last decimal stated: 0.5 / 10^decimals.
            let scale = (0..decimals_of(unit, number)).fold(1.0, |scale, _| scale * 10.0);
            (number, 0.5 / scale)
        };
        if let (Some(unit), Some(limit), Some(voltage)) =
            (unit, stated.get("limit"), stated.get("voltageKv"))
        {
            let (v, dv) = half(voltage, Unit::Kv);
            let s = (stated.get("load")).map(|load| half(&load["sMva"], Unit::Mva));
            let range = match (unit, s) {
                (Unit::APrimary, Some((s, ds))) if option != "5b" => Some((
                    1000.0 * (s - ds) / (3f64.sqrt() * (v + dv)),
                    1000.0 * (s + ds) / (3f64.sqrt() * (v - dv)),
                )),
                (Unit::OhmPrimary, Some((s, ds))) => Some((
                    (v - dv) * (v - dv) / (s + ds),
                    (v + dv) * (v + dv) / (s - ds),
                )),
                (Unit::Kv, None) => Some((0.75 * (v - dv), 0.75 * (v + dv))),
                _ => None,
            };
            if let Some((low, high)) = range {
                let (limit, dl) = half(limit, unit);
                assert!(
                    limit + dl >= low * (1.0 - 1e-12) && limit - dl <= high * (1.0 + 1e-12),
                    "{of}: the limit {limit} is not that of the criterion and the voltage stated beside it, which give {low:.6} to {high:.6} (architecture 9.4)"
                );
            }
        }
    }
    let governing: Vec<&Value> = (outcomes.iter())
        .filter(|stated| stated["governing"] == json!(true))
        .collect();
    assert_eq!(governing.len(), 1, "{at}: one outcome governs the option");
    let governing = governing[0];
    let margins: Vec<f64> = outcomes.iter().filter_map(stated_margin).collect();
    assert_eq!(
        margins.len(),
        outcomes.len(),
        "{at}: every outcome has a margin"
    );
    let smallest = margins.iter().copied().fold(f64::INFINITY, f64::min);
    assert_eq!(
        stated_margin(governing),
        Some(smallest),
        "{at}: the governing outcome is that with the smallest margin (architecture 7, item 13)"
    );
    let all_met = outcomes.iter().all(|stated| stated["met"] == json!(true));
    assert_eq!(
        outcome["met"],
        json!(all_met),
        "{at}: the option is met when it is met in every configuration"
    );
    assert_eq!(
        stated_margin(outcome),
        stated_margin(governing),
        "{at}: the margin of the option is that of its governing outcome"
    );
    if let Some(limit) = governing.get("limit") {
        assert_eq!(
            outcome.get("limit"),
            Some(limit),
            "{at}: the limit of the option is that of its governing outcome"
        );
    }
    if let Some(id) = outcome.get("governingConfigurationId") {
        assert_eq!(
            *id, governing["configurationId"],
            "{at}: governingConfigurationId is the configuration of the governing outcome"
        );
    }
}

/// The verdict as the expectation of an element states it against its
/// options (architecture 10.3): the options met, the governing option and
/// why it governs, the option that allows the most, and the bound on the
/// setting against the setting that is entered. Each part is held where it
/// is stated; an element with an override is decided by section 16.4 and
/// is not read here.
fn check_determination(at: &str, element: &ProtectionElement, expectation: &Value) {
    use crate::result::{GoverningBasis, Status};
    let Some(options) = expectation.get("options").and_then(Value::as_object) else {
        return;
    };
    let available = |outcome: &Value| outcome["availability"] == json!("available");
    for (option, outcome) in options {
        check_outcomes(at, option, outcome, expectation);
        // `Limit.inSettingUnit`: the bound on the setting that is tested,
        // in the unit in which it is entered. A pickup meets the option
        // from the bound upwards, a reach or a control voltage up to it.
        if let Some(bound) = outcome.get("limitInSettingUnit") {
            let bound = bound
                .as_f64()
                .unwrap_or_else(|| panic!("{at}: option {option}: limitInSettingUnit"));
            let setting = match &element.function {
                ElementFunction::Distance(settings) => settings.reach.map(|reach| reach <= bound),
                ElementFunction::VoltageControlled(settings) => {
                    settings.control_voltage.map(|voltage| voltage <= bound)
                }
                ElementFunction::Overcurrent(settings) => {
                    settings.pickup.map(|pickup| pickup >= bound)
                }
                ElementFunction::VoltageRestrained(settings) => {
                    settings.pickup.map(|pickup| pickup >= bound)
                }
            };
            let meets = setting
                .unwrap_or_else(|| panic!("{at}: option {option}: the setting is not entered"));
            assert_eq!(
                outcome["met"],
                json!(meets),
                "{at}: option {option}: the entered setting against the bound {bound} in its unit does not give the outcome stated"
            );
        }
    }
    if element.element_override.is_some() {
        return;
    }
    let margin_of = |option: &str| stated_margin(&options[option]);
    let largest = |among: &dyn Fn(&Value) -> bool| {
        (options.values())
            .filter(|outcome| among(outcome))
            .filter_map(stated_margin)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let met = |outcome: &Value| outcome["met"] == json!(true);
    let flagged = |flag: &str| -> Vec<&str> {
        (options.iter())
            .filter(|(_, outcome)| outcome[flag] == json!(true))
            .map(|(option, _)| option.as_str())
            .collect()
    };
    if let Some(stated) = expectation.get("optionsMet") {
        let mut stated = strings(stated);
        stated.sort();
        let mut follows: Vec<&str> = (options.iter())
            .filter(|(_, outcome)| met(outcome))
            .map(|(option, _)| option.as_str())
            .collect();
        follows.sort_unstable();
        assert_eq!(
            stated, follows,
            "{at}: optionsMet are the options stated met"
        );
        let status = expectation
            .get("status")
            .map(|status| parse::<Status>(status, at));
        if let Some(status @ (Status::Compliant | Status::NonCompliant)) = status {
            assert_eq!(
                status == Status::Compliant,
                !follows.is_empty(),
                "{at}: Compliant with an option met, NonCompliant with none (architecture 10.3)"
            );
        }
    }
    if let Some(governing) = expectation.get("governingOption") {
        let governing = governing.as_str().expect("an option id");
        let outcome = options
            .get(governing)
            .unwrap_or_else(|| panic!("{at}: the governing option {governing} is not stated"));
        assert!(
            available(outcome),
            "{at}: the governing option {governing} is not available"
        );
        assert_eq!(
            flagged("governing"),
            [governing],
            "{at}: the governing option and no other is marked governing"
        );
        let basis: GoverningBasis = parse(&expectation["governingBasis"], at);
        let (expected_basis, best) = if met(outcome) {
            (GoverningBasis::LargestMargin, largest(&met))
        } else {
            (GoverningBasis::SmallestShortfall, largest(&available))
        };
        assert!(
            options.values().any(met) == met(outcome),
            "{at}: an option is met and the governing option {governing} is not"
        );
        assert_eq!(basis, expected_basis, "{at}: governingBasis");
        assert_eq!(
            margin_of(governing),
            Some(best),
            "{at}: the governing option {governing} has the largest margin of the options met, or the smallest shortfall where none is met (architecture 10.3)"
        );
    }
    // `OptionResult.leastRestrictive`: the available option that allows
    // the most, where the options state it.
    if options
        .values()
        .any(|outcome| outcome.get("leastRestrictive").is_some())
    {
        let least = flagged("leastRestrictive");
        assert_eq!(least.len(), 1, "{at}: one option is the least restrictive");
        assert_eq!(
            margin_of(least[0]),
            Some(largest(&available)),
            "{at}: the least restrictive option {} has the largest margin of the available options",
            least[0]
        );
    }
}

/// The counts of `Evaluation.summary` that a case states against the
/// statuses it states for its elements (architecture 17.2).
fn check_summary(
    name: &str,
    summary: &Value,
    expected: &serde_json::Map<String, Value>,
    elements: &std::collections::BTreeMap<&str, &ProtectionElement>,
) {
    use crate::result::{Status, Summary};
    let stated: Summary = parse(summary, name);
    let keys = |counts: &Value| -> BTreeSet<String> {
        counts.as_object().unwrap().keys().cloned().collect()
    };
    assert_eq!(
        keys(summary),
        keys(&serde_json::to_value(Summary::default()).unwrap()),
        "{name}: expected.summary states every count of the summary and no other key"
    );
    let mut counted = Summary::default();
    for (id, element) in elements {
        if !element.enabled {
            counted.disabled += 1;
            continue;
        }
        counted.total += 1;
        let expectation = &expected[*id];
        let at = format!("{name}, element {id}");
        let status: Status = parse(&expectation["status"], &at);
        let by_override = expectation.get("byOverride") == Some(&json!(true));
        let count = match (status, by_override) {
            (Status::Compliant, false) => &mut counted.compliant,
            (Status::Compliant, true) => &mut counted.compliant_by_override,
            (Status::NonCompliant, false) => &mut counted.non_compliant,
            (Status::NonCompliant, true) => &mut counted.non_compliant_by_override,
            (Status::Incomplete, _) => &mut counted.incomplete,
            (Status::NotSupported, _) => &mut counted.not_supported,
            (Status::EntityEvaluated, _) => &mut counted.entity_evaluated,
            (Status::Excluded, _) => &mut counted.excluded,
            (Status::NotApplicable, _) => &mut counted.not_applicable,
        };
        *count += 1;
        if expectation["statusCode"] == json!("not-subject-by-statement") {
            counted.not_applicable_by_statement += 1;
        }
        let verdict = matches!(status, Status::Compliant | Status::NonCompliant);
        if verdict && expectation.get("extendsTable1") == Some(&json!(true)) {
            counted.extended_beyond_table1 += 1;
        }
    }
    assert_eq!(
        stated, counted,
        "{name}: expected.summary is not the count of the statuses stated for the elements (architecture 17.2)"
    );
}

/// One case fixture against the contract and the rules. It panics with the
/// place of the first fault.
///
/// A case holds `id`, `title`, `source`, `notes`, `project` and `expected`
/// and no other key. The project must load without a warning.
/// `expected.elements` holds one expectation for every protective element
/// of the project, keyed by the element id. An expectation states what the
/// fixture is about and no more, with these exceptions: the keys of
/// `ElementResult.basis` are stated for every element (architecture 22,
/// rule 11), the application is stated wherever options are, and what the
/// project itself decides is stated (below). Its keys:
///
/// - `status` with `statusCode`; `statusText`, the text of architecture
///   21.1, and `byOverride`, whether the element is counted in
///   `DeviceResult.byOverride` (architecture 17.2): both are stated with
///   `overrideResult` and follow from it, they are not fields of the result;
///   `extendsTable1`, `notSupported`, `missing`; `notSupportedLifted`, the
///   codes of `notSupported` whose reason is lifted
///   (`NotSupportedReason.lifted`);
/// - of `Derivation`: `split`, `locationClass`, `applicationRule`,
///   `zoneUnitIds`, `cutDeviceIds`, `relayLocationNodeIds`,
///   `simulationLocation`, `inputs`; `impedanceUsed`, the
///   `TransformerOnPath.impedance` of a two-winding transformer named by
///   its id (`check_impedance_used`);
/// - `application`, `unitsBehind`, `uats`, `measurement`, `options` by
///   option id (with `enteredCriterion` on an option whose criterion an
///   override enters), `orientation`, `reachAtLoadAngle`,
///   `capabilityCurrent`, `exclusion`, `supervisedElement`;
/// - `overrideResult` (see `check_override_result`);
/// - `basis`: the keys of `ElementResult.basis`, in the order of the record;
/// - `diagnostics`, `diagnosticsAbsent`, `diagnosticsAt`.
///
/// `expected.basis` states entries of `Evaluation.basis` by key, each with
/// its `source` and, where the rules fix it, its `state`; an assumption of
/// the user by its key `user:<id>`. `expected.notes` states, by the key of
/// the entry, whether the note of the user on it is current, and
/// `expected.orphanNotes` the entries of the notes that the record does not
/// hold (architecture 22.4). `expected.anywhere` holds diagnostics expected
/// somewhere in the evaluation, or nowhere.
///
/// *Numbers.* A stated number is the number that the engine prints for the
/// `Quantity` it stands for: the value rounded half away from zero to the
/// decimals of its unit (architecture 17.4; `decimals_of`). The engine will
/// be held against it by rounding `Quantity.value` in the same way and
/// comparing the two for equality; no tolerance is applied, and pass or
/// fail of an option is stated by `met`, never read from a rounded number.
/// The units: `limit` in the `unit` stated beside it, a `Unit` of the
/// contract (`aPrimary`, `ohmPrimary`, `kv`); `effectivePickup` and the two
/// sums of `capabilityCurrent` in primary amperes; `reachAtLoadAngle` in
/// relay ohms; `restraintVoltagePu` per unit; `restraintMultiplier` without
/// unit; `capabilityCurrent.limitingTimeS` in seconds; `marginPercent` and
/// `clearancePercent` with one decimal.
///
/// *What the project decides* is held against the expectation, because a
/// status that contradicts the project would otherwise be taken as the
/// acceptance value (architecture 16.1):
///
/// - rule 2: an override that needs a reason and lacks a required field
///   (architecture 16.4, rule 5) leaves the element `Incomplete`, code
///   `inputs-missing`, with a missing input at `elementOverride.<field>`;
/// - rule 5: an overcurrent element whose kind contradicts the family of
///   its curve (architecture 9.1) is `Incomplete`, code `model-error`, and
///   lists `overcurrent-kind-contradicts-curve`;
/// - rules 8 and 9: the codes `low-side-uat` and `no-generating-unit-behind`
///   are those of rows 1 and 5 of architecture 6;
/// - rule 11: `Excluded` is the status of an element whose claim (or
///   non-adjustable trip unit) is in the project, with the exclusion result
///   of that claim stated, effective, its check not failed, and the code
///   `exclusion-<n>` of that exclusion; an exclusion result that is
///   effective belongs to no other status;
/// - rule 11 and architecture 15: a claim that cannot hold as the project
///   holds it never gives `Excluded` (`read_claim`). The exclusion is not
///   open to the type of the element, the supervised element that is named
///   cannot be one, or Exclusion 8 is claimed on an element: the Error is
///   listed and the element is `Incomplete`, `model-error` (rule 5). A
///   required statement or an input of the check is not entered: the
///   element has no verdict, and where rule 13 gives the status, each is a
///   stated missing input at its path. The supervised element is not
///   enabled or is expected otherwise than `Compliant`, or Exclusion 6 is
///   claimed under a stated application other than `syncGenerator`: the
///   element is not `Excluded`.
///   `supervisedElement` names the element of the claim, with the status
///   expected of it;
/// - rule 14 (architecture 10.3): with the code `meets-no-option` no stated
///   option is met, an elected option decides alone, a margin and a
///   clearance have the sign of the outcome.
///
/// The row of architecture 6 is held against the types of the units of the
/// generator zone, and the compliance choices `capability-sum` and
/// `restrained-overcurrent-voltage` against the calculated options they act
/// on (architecture 22.2). The register entry `verdict-by-any-met-option`
/// is listed exactly where a verdict was formed in the run whose basis the
/// element lists (architecture 22, rule 9): the status of the element is a
/// verdict, or the result holds the parts of the run without the override
/// (a statement, an own evaluation, an override that is not applied) and
/// that run ended in one.
///
/// *The override.* A reason is stated as lifted exactly where the applied
/// override supplies what the table of architecture 16.3 asks for; a
/// verdict is reached only with every reason lifted, and `NotSupported`
/// stands while one is not. An element evaluated without a split (row 3
/// with `parallel-paths` lifted) states the class of the selected
/// application (architecture 8.1). An own evaluation recorded where the
/// tool has a status of its own other than `NotSupported` or `Incomplete`
/// leaves the element `Incomplete`, `model-error`, with `override-invalid`.
///
/// *The connectivity pass* (architecture 4.1, item 5, and 5.4, item 2) is
/// read from the project (`unplaced_units`): a generating unit that
/// reaches no grid symbol, because nothing is connected to its terminal or
/// because a breaker drawn open cuts it off, raises
/// `generating-unit-not-connected` on every enabled element, and an
/// element without an override and without an exclusion claim is then
/// `Incomplete`, `model-error`; a unit that reaches a grid symbol only with
/// the UATs joined gives the reason `generation-behind-uat` once on every
/// such element. Neither is stated where every unit is connected.
///
/// *The keys of the basis* are held, for every enabled element of every
/// case, against the rules that say on which elements an entry is listed
/// (`check_basis_keys`).
fn check_case(name: &str, case: &Value, paths: &WrittenPaths) {
    use crate::result::{
        Availability, BasisSource, CharacteristicOrientation, ExclusionCheck, InputUse,
        LocationClass, MeasurementUse, SplitOutcome, Status, Unit,
    };
    let catalog = catalog();
    let diagnostic = |code: &str| catalog.diagnostics.iter().any(|d| d.code.as_str() == code);

    // A case holds these six keys and no other: a key beside them (a
    // second `expected` under another name, a block left over from an
    // earlier form) would be read by nothing.
    let stated: BTreeSet<&str> = (case.as_object())
        .unwrap_or_else(|| panic!("{name}: the case is not an object"))
        .keys()
        .map(String::as_str)
        .collect();
    for key in &stated {
        assert!(
            CASE_KEYS.contains(key),
            "{name}: unknown key \"{key}\" of the case"
        );
    }
    for key in CASE_KEYS {
        assert!(stated.contains(key), "{name}: the case has no {key}");
    }
    assert_eq!(case["id"], json!(name));
    for key in ["title", "source", "notes"] {
        assert!(
            case[key].as_str().is_some_and(|text| !text.is_empty()),
            "{name}: {key} is empty"
        );
    }
    let loaded = load_project(&case["project"].to_string()).unwrap();
    assert_eq!(loaded.warnings, [], "{name}");
    assert_eq!(loaded.migrated_from, None, "{name}");
    let project = &loaded.project;
    // The placeholder engine must accept the project. It forms the part of
    // the basis record that needs no calculation: every choice with the
    // option in effect, the entry of the configurations and the register.
    let record = evaluate(project).basis;

    let node_ids: BTreeSet<&str> = project.nodes.iter().map(|n| n.id.as_str()).collect();
    let mut input_ids = BTreeSet::new();
    // Every protective element of the project, by id; as the project
    // writes it; and the elements of a trip unit stated non-adjustable.
    let mut elements = std::collections::BTreeMap::new();
    // The generating units the connectivity pass does not place.
    let unplaced = unplaced_units(project);
    let mut owners = std::collections::BTreeMap::new();
    let mut written_elements = std::collections::BTreeMap::new();
    let mut non_adjustable = BTreeSet::new();
    for node in &project.nodes {
        for element in protective_elements(&node.component) {
            elements.insert(element.id.as_str(), element);
            owners.insert(element.id.as_str(), node);
            written_elements.insert(element.id.as_str(), serde_json::to_value(element).unwrap());
        }
        match &node.component {
            Component::Relay(relay) => {
                input_ids.extend(relay.inputs.iter().map(|i| i.id.as_str()));
                for element in &relay.elements {
                    for input in &element.current_inputs {
                        assert!(
                            relay.inputs.iter().any(|i| i.id == *input),
                            "{name}: element {} names input {input}",
                            element.id
                        );
                    }
                }
            }
            Component::Breaker(breaker) => {
                if let Some(trip_unit) = breaker.trip_unit.as_ref().filter(|t| t.non_adjustable) {
                    non_adjustable.extend(trip_unit.elements.iter().map(|e| e.id.as_str()));
                }
            }
            _ => {}
        }
    }
    let generating_unit = |id: &str| {
        project.nodes.iter().any(|n| {
            n.id == id
                && matches!(
                    n.component,
                    Component::SyncGenerator(_) | Component::AsyncResource(_)
                )
        })
    };
    let synchronous_unit = |id: &str| {
        (project.nodes.iter())
            .any(|n| n.id == id && matches!(n.component, Component::SyncGenerator(_)))
    };

    for key in case["expected"].as_object().unwrap().keys() {
        assert!(
            [
                "basis",
                "anywhere",
                "elements",
                "summary",
                "configurations",
                "diagnostics",
                "notes",
                "orphanNotes",
            ]
            .contains(&key.as_str()),
            "{name}: {key}"
        );
    }
    // The notes of the user on entries the software made (architecture
    // 22.4, rules 6 to 12). `expected.notes` holds, by the key of the
    // entry, whether the note is current; `expected.orphanNotes` the keys
    // that the notes without an entry were written for, in file order. The
    // placeholder engine attaches the notes without a calculation, so both
    // are held against it, and a case whose project holds a note states
    // them. The placeholder forms every choice and the whole register; the
    // record of the calculation holds an entry only where it applies. A
    // note is therefore stated as attached only on an entry that the
    // expectation itself puts into the record: `configurations`, a choice
    // the user selected, or an entry that an element lists.
    {
        let evaluation = evaluate(project);
        let mut attached = serde_json::Map::new();
        for entry in &evaluation.basis {
            if let Some(note) = &entry.note {
                attached.insert(entry.key.clone(), json!({ "current": note.current }));
            }
        }
        let orphans: Vec<&str> = (evaluation.orphan_notes.iter())
            .map(|note| note.entry.as_str())
            .collect();
        let stated = |key: &str, empty: Value| case["expected"].get(key).cloned().unwrap_or(empty);
        assert_eq!(
            stated("notes", json!({})),
            Value::Object(attached.clone()),
            "{name}: expected.notes is not the notes of the user that the record attaches to its entries, each with its state (architecture 22.4, rules 8 and 9)"
        );
        assert_eq!(
            stated("orphanNotes", json!([])),
            json!(orphans),
            "{name}: expected.orphanNotes is not the notes of the user whose entry is not in the record (architecture 22.4, rule 10)"
        );
        for key in attached.keys() {
            let in_record = key == "configurations"
                || case["expected"]["basis"].get(key).is_some_and(|entry| {
                    key.starts_with("choice:") && entry["source"] == json!("userSelected")
                })
                || (case["expected"]["elements"].as_object().unwrap().values()).any(|element| {
                    (element["basis"].as_array())
                        .is_some_and(|keys| keys.iter().any(|listed| listed.as_str() == Some(key)))
                });
            assert!(
                in_record,
                "{name}: expected.notes: the note on {key} is attached to an entry that no element lists and the user did not select; the record of the calculation does not hold that entry"
            );
        }
    }
    // `Evaluation.configurations` (architecture 7, item 16): the placeholder
    // engine forms it without a calculation, so the stated list is held
    // against it.
    if let Some(stated) = case["expected"].get("configurations") {
        assert_eq!(
            *stated,
            stated_configurations(&evaluate(project).configurations),
            "{name}: expected.configurations is not the list that the units and their dependences give (architecture 7)"
        );
    }
    // The codes of `Evaluation.diagnostics`, all of them. What the
    // placeholder engine raises there needs no calculation and is in the
    // list, but for the notice that nothing is calculated.
    if let Some(stated) = case["expected"].get("diagnostics") {
        let stated = strings(stated);
        for code in &stated {
            assert!(diagnostic(code), "{name}: diagnostic {code}");
        }
        for raised in &evaluate(project).diagnostics {
            let code = serde_json::to_value(raised.code).unwrap();
            let code = code.as_str().unwrap();
            assert!(
                code == "engine-not-implemented" || stated.iter().any(|stated| stated == code),
                "{name}: expected.diagnostics lacks {code}, which the project raises without a calculation"
            );
        }
    }
    // Diagnostics expected somewhere in the evaluation, on an element
    // or in `Evaluation.diagnostics`, and diagnostics expected nowhere.
    let mut nowhere = Vec::new();
    if let Some(anywhere) = case["expected"].get("anywhere") {
        for (key, codes) in anywhere.as_object().unwrap() {
            assert!(
                ["diagnostics", "diagnosticsAbsent"].contains(&key.as_str()),
                "{name}"
            );
            for code in strings(codes) {
                assert!(diagnostic(&code), "{name}: diagnostic {code}");
            }
        }
        // A code is not expected somewhere and nowhere at once.
        nowhere = anywhere
            .get("diagnosticsAbsent")
            .map_or(Vec::new(), strings);
        for code in anywhere.get("diagnostics").map_or(Vec::new(), strings) {
            assert!(
                !nowhere.contains(&code),
                "{name}: diagnostic {code} is expected and expected absent"
            );
        }
    }
    // Entries of `Evaluation.basis` (architecture 22, table of the kinds).
    if let Some(entries) = case["expected"].get("basis") {
        for (key, entry) in entries.as_object().unwrap() {
            let at = format!("{name}, basis entry {key}");
            for stated in entry.as_object().unwrap().keys() {
                assert!(
                    ["source", "state"].contains(&stated.as_str()),
                    "{at}: {stated}"
                );
            }
            let source: BasisSource = parse(&entry["source"], &at);
            let state = entry
                .get("state")
                .map(|state| state.as_str().expect("a text"));
            let (kind, id) = key.split_once(':').unwrap_or((key.as_str(), ""));
            // An entry of the register or of an input is in the record when
            // at least one element lists it, and a choice when it affected
            // an element or the user selected it (architecture 22.1, rule 2,
            // 22.2 and 22.3): a default that no element lists is no entry.
            // The placeholder engine cannot tell and forms every choice.
            let listed =
                (case["expected"]["elements"].as_object().unwrap().values()).any(|element| {
                    (element["basis"].as_array())
                        .is_some_and(|keys| keys.iter().any(|listed| listed.as_str() == Some(key)))
                });
            let selected_choice = kind == "choice" && source == BasisSource::UserSelected;
            if ["choice", "assumption", "input"].contains(&kind) && !selected_choice {
                assert!(listed, "{at}: no element lists the entry");
            }
            match kind {
                // Formed without a calculation: source and state are those
                // of the record of this project.
                "choice" | "configurations" | "assumption" | "user" => {
                    let formed = (record.iter())
                        .find(|formed| formed.key == *key)
                        .unwrap_or_else(|| panic!("{at}: the record has no such entry"));
                    assert_eq!(source, formed.source, "{at}: source");
                    if let Some(state) = state {
                        assert_eq!(state, formed.state, "{at}: state");
                    }
                }
                // Formed by the calculation. All are selections of the
                // user; the state of two of them is in the project.
                "input" => {
                    assert!(
                        catalog.basis_inputs.iter().any(|input| input.id == id),
                        "{at}: no input of the list of architecture 22.3"
                    );
                    assert_eq!(source, BasisSource::UserSelected, "{at}: source");
                    // The role of a transformer: one item for each
                    // transformer of the role that an element uses, its
                    // id, `=` and the role, in file order (architecture
                    // 22.3, rule 2, and the table of the inputs). Role
                    // `uat`: the UATs of the elements that list the entry.
                    // Role `other`: the transformers of that role with a
                    // winding in the part behind of such an element.
                    let role = match id {
                        "transformer-role-uat" => Some(TransformerRole::Uat),
                        "transformer-role-other" => Some(TransformerRole::Other),
                        _ => None,
                    };
                    if let Some(role) = role {
                        let mut used = BTreeSet::new();
                        for element in case["expected"]["elements"].as_object().unwrap().values() {
                            let lists = (element["basis"].as_array()).is_some_and(|keys| {
                                keys.iter().any(|listed| listed.as_str() == Some(key))
                            });
                            if !lists {
                                continue;
                            }
                            if role == TransformerRole::Uat {
                                used.extend(element.get("uats").map_or(Vec::new(), strings));
                            } else if let Some(part) = (element.get("cutDeviceIds"))
                                .and_then(|cut| part_behind(project, &strings(cut)))
                            {
                                used.extend(part.into_iter().map(|(node, _)| node));
                            }
                        }
                        let value = serde_json::to_value(role).unwrap();
                        let items: Vec<String> = (project.nodes.iter())
                            .filter(|n| transformer_role(n) == Some(role) && used.contains(&n.id))
                            .map(|n| format!("{}={}", n.id, value.as_str().unwrap()))
                            .collect();
                        assert_eq!(
                            state,
                            Some(items.join("; ").as_str()),
                            "{at}: state: one item for each transformer of the role that an element uses, in file order (architecture 22.3, rule 2)"
                        );
                    }
                    // The stated source of an installed ratio: one item for
                    // each CT or VT, its id, `=` and the source as the
                    // project holds it (architecture 22.3, rule 2).
                    if let (Some(state), "installed-ratio-source") = (state, id) {
                        for item in state.split("; ") {
                            let (node, value) = item
                                .split_once('=')
                                .unwrap_or_else(|| panic!("{at}: state item {item}"));
                            let stored = (project.nodes.iter())
                                .find(|n| n.id == node)
                                .and_then(|n| match &n.component {
                                    Component::Ct(ct) => Some(&ct.basis),
                                    Component::Vt(vt) => Some(&vt.basis),
                                    _ => None,
                                })
                                .unwrap_or_else(|| panic!("{at}: {node} is no CT or VT"));
                            assert_eq!(
                                json!(value),
                                serde_json::to_value(stored.source).unwrap(),
                                "{at}: the stated source of the installed ratio of {node}"
                            );
                        }
                    }
                }
                "elected" | "override" | "exclusion" => {
                    let element = elements
                        .get(id)
                        .unwrap_or_else(|| panic!("{at}: no element {id}"));
                    assert_eq!(source, BasisSource::UserSelected, "{at}: source");
                    let entered = match kind {
                        "exclusion" => (element.exclusion.as_ref())
                            .map(|claim| serde_json::to_value(claim.exclusion).unwrap()),
                        _ => {
                            (element.element_override.as_ref()).map(|entered| json!(entered.option))
                        }
                    };
                    let entered = entered.unwrap_or_else(|| panic!("{at}: nothing is entered"));
                    if let (Some(state), true) = (state, kind != "override") {
                        assert_eq!(json!(state), entered, "{at}: state");
                    }
                }
                _ => panic!("{at}: not a key of the basis record"),
            }
        }
    }

    let expected = case["expected"]["elements"].as_object().unwrap();
    assert!(!expected.is_empty(), "{name}");
    for element_id in elements.keys() {
        assert!(
            expected.contains_key(*element_id),
            "{name}, element {element_id}: no expectation (architecture 22, rule 11)"
        );
    }
    if let Some(summary) = case["expected"].get("summary") {
        check_summary(name, summary, expected, &elements);
    }
    for (element_id, expectation) in expected {
        let at = format!("{name}, element {element_id}");
        let element = *elements
            .get(element_id.as_str())
            .unwrap_or_else(|| panic!("{at}: unknown"));
        let mut status = None;
        let mut reasons: Option<Vec<String>> = None;
        let mut lifted: Option<Vec<String>> = None;
        let mut extends = None;
        let mut basis: Option<Vec<String>> = None;
        for (key, value) in expectation.as_object().unwrap() {
            match key.as_str() {
                "status" => status = Some(parse::<Status>(value, &at)),
                "statusCode" => {}
                // Checked together below.
                "statusText" | "byOverride" | "overrideResult" => {}
                "simulationLocation" => {
                    let _: SimulationLocation = parse(value, &at);
                }
                "orientation" => {
                    let _: CharacteristicOrientation = parse(value, &at);
                }
                // `CharacteristicOutcome.reachAtLoadAngle`, relay ohms.
                "reachAtLoadAngle" => {
                    let decimals = decimals_of(Unit::OhmSecondary, 0.0);
                    stated_number(&at, key, value, decimals);
                }
                // Of the test of Option 5b: `capabilityArithmetic` and
                // `capabilityVector`, primary amperes, and `limitingTimeS`.
                "capabilityCurrent" => {
                    for stated in value.as_object().unwrap().keys() {
                        assert!(
                            ["arithmetic", "vector", "limitingTimeS"].contains(&stated.as_str()),
                            "{at}: capabilityCurrent.{stated}"
                        );
                    }
                    let number = |key: &str| {
                        let what = format!("capabilityCurrent.{key}");
                        let stated = &value[key];
                        let number = stated.as_f64().unwrap_or_default();
                        let unit = match key {
                            "limitingTimeS" => Unit::Second,
                            _ => Unit::APrimary,
                        };
                        stated_number(&at, &what, stated, decimals_of(unit, number))
                    };
                    // The arithmetic sum is never below the vector sum.
                    assert!(number("arithmetic") >= number("vector"), "{at}");
                    assert!(number("limitingTimeS") > 0.0, "{at}");
                }
                "missing" => {
                    for missing in value.as_array().unwrap() {
                        for stated in missing.as_object().unwrap().keys() {
                            assert!(["at", "path"].contains(&stated.as_str()), "{at}: {stated}");
                        }
                        let id = missing["at"].as_str().unwrap();
                        // The path names a key that the target writes
                        // (architecture 19.1 and 19.2): a path into a
                        // field that the model no longer has fails, also
                        // below a value that is not entered.
                        let path = missing["path"].as_str().unwrap();
                        let (target, examples) = if id == "project" {
                            (serde_json::to_value(project).unwrap(), &paths.project)
                        } else if let Some(node) = project.nodes.iter().find(|n| n.id == id) {
                            let target = serde_json::to_value(node).unwrap();
                            let kind = target["component"]["type"].as_str().unwrap();
                            let examples = &paths.nodes[kind];
                            (target, examples)
                        } else if let Some(element) = written_elements.get(id) {
                            (element.clone(), &paths.elements)
                        } else {
                            panic!("{at}: missing input at {id}")
                        };
                        assert!(
                            path_is_known(&target, path, examples),
                            "{at}: missing input path {path} at {id}"
                        );
                    }
                }
                "locationClass" => {
                    let _: LocationClass = parse(value, &at);
                }
                "application" => {
                    let _: Application = parse(value, &at);
                }
                "split" => {
                    let _: SplitOutcome = parse(value, &at);
                }
                // The row of the table of architecture 6 that decided.
                "applicationRule" => assert!(
                    value.as_u64().is_some_and(|rule| (1..=11).contains(&rule)),
                    "{at}: applicationRule {value}"
                ),
                "measurement" => {
                    let _: MeasurementUse = parse(value, &at);
                }
                "options" => {
                    for (option, outcome) in value.as_object().unwrap() {
                        // An option of Table 1, or a hybrid pair as a
                        // derived cell names it (architecture 9.2, note 2).
                        assert!(
                            catalog.options.iter().any(|o| o.id == *option)
                                || (catalog.derived_cells.iter())
                                    .any(|cell| cell.options.contains(option)),
                            "{at}: option {option}"
                        );
                        let availability: Availability = parse(&outcome["availability"], &at);
                        for (key, expected) in outcome.as_object().unwrap() {
                            let what = format!("option {option}: {key}");
                            assert!(
                                [
                                    "availability",
                                    "limit",
                                    "unit",
                                    "met",
                                    "clearancePercent",
                                    "marginPercent",
                                    "restraintVoltagePu",
                                    "restraintMultiplier",
                                    "effectivePickup",
                                    "configurations",
                                    "rows",
                                    "governing",
                                    "leastRestrictive",
                                    "voltageKv",
                                    "limitSecondary",
                                    "limitInSettingUnit",
                                    "governingConfigurationId",
                                    "outcomes",
                                    "enteredCriterion",
                                ]
                                .contains(&key.as_str()),
                                "{at}: option key {key}"
                            );
                            match key.as_str() {
                                // The number of configuration outcomes.
                                "configurations" => assert!(expected.is_u64(), "{at}"),
                                // Ids of `OptionResult.rows`: the row of
                                // the option, the two rows of a pair.
                                "rows" => {
                                    for row in strings(expected) {
                                        assert!(
                                            catalog.options.iter().any(|o| o.id == row),
                                            "{at}: Table 1 row {row}"
                                        );
                                    }
                                    if option.contains('+') {
                                        let pair: Vec<&str> = option.split('+').collect();
                                        assert_eq!(
                                            strings(expected),
                                            pair,
                                            "{at}: the rows of the pair {option}, the synchronous row first"
                                        );
                                    }
                                }
                                // Held against each other and against the
                                // element below (`check_determination`).
                                // `enteredCriterion` is held against the
                                // override below.
                                "governing" | "leastRestrictive" | "enteredCriterion" => {
                                    assert!(expected.is_boolean(), "{at}: {what}")
                                }
                                "governingConfigurationId" => {
                                    assert!(expected.is_string(), "{at}: {what}")
                                }
                                "outcomes" => assert!(expected.is_array(), "{at}: {what}"),
                                // The voltage of an option that is
                                // evaluated without a configuration.
                                "voltageKv" => {
                                    let decimals = decimals_of(Unit::Kv, 0.0);
                                    stated_number(&at, &what, expected, decimals);
                                }
                                // `Limit.secondary`: the limit at the
                                // relay terminals, in the unit that
                                // belongs to the unit of the limit.
                                "limitSecondary" => {
                                    let unit = outcome
                                        .get("unit")
                                        .unwrap_or_else(|| panic!("{at}: {what} without the unit"));
                                    let unit = match parse::<Unit>(unit, &at) {
                                        Unit::APrimary => Unit::ASecondary,
                                        Unit::OhmPrimary => Unit::OhmSecondary,
                                        Unit::Kv => Unit::VSecondaryLineToLine,
                                        other => panic!("{at}: {what} beside a limit in {other:?}"),
                                    };
                                    let limit = expected.as_f64().unwrap_or_default();
                                    stated_number(&at, &what, expected, decimals_of(unit, limit));
                                }
                                // `Limit.inSettingUnit` as a number.
                                "limitInSettingUnit" => {
                                    assert!(expected.is_number(), "{at}: {what}");
                                    assert!(
                                        outcome.get("met").is_some(),
                                        "{at}: {what} without the outcome"
                                    );
                                }
                                // Only a calculated option has an outcome
                                // (architecture 10.1).
                                "met" => {
                                    assert!(expected.is_boolean(), "{at}: {what}");
                                    assert_eq!(
                                        availability,
                                        Availability::Available,
                                        "{at}: {what} of an option that is not available"
                                    );
                                }
                                // The limit with its unit, a `Unit` of
                                // the contract (architecture 17.4).
                                "unit" => {
                                    let _: Unit = parse(expected, &at);
                                    assert!(
                                        outcome.get("limit").is_some(),
                                        "{at}: {what} without the limit"
                                    );
                                }
                                "limit" => {
                                    let unit = outcome
                                        .get("unit")
                                        .unwrap_or_else(|| panic!("{at}: {what} without its unit"));
                                    let unit: Unit = parse(unit, &at);
                                    let limit = expected.as_f64().unwrap_or_default();
                                    stated_number(&at, &what, expected, decimals_of(unit, limit));
                                }
                                // The margin has the sign of the outcome
                                // (architecture 10.2). The clearance is
                                // the margin of Option 5b and of no other.
                                "marginPercent" | "clearancePercent" => {
                                    let margin =
                                        stated_number(&at, &what, expected, MARGIN_DECIMALS);
                                    assert_eq!(
                                        outcome["met"],
                                        json!(margin > 0.0),
                                        "{at}: {what} {margin} does not have the sign of the outcome"
                                    );
                                    assert!(
                                        key == "marginPercent" || option == "5b",
                                        "{at}: {what}: the clearance is that of Option 5b"
                                    );
                                }
                                "effectivePickup" => {
                                    let pickup = expected.as_f64().unwrap_or_default();
                                    let decimals = decimals_of(Unit::APrimary, pickup);
                                    stated_number(&at, &what, expected, decimals);
                                }
                                "restraintVoltagePu" => {
                                    let decimals = decimals_of(Unit::PerUnit, 0.0);
                                    stated_number(&at, &what, expected, decimals);
                                }
                                "restraintMultiplier" => {
                                    let decimals = decimals_of(Unit::Dimensionless, 0.0);
                                    stated_number(&at, &what, expected, decimals);
                                }
                                _ => {}
                            }
                        }
                    }
                }
                "diagnostics" | "diagnosticsAbsent" => {
                    for code in strings(value) {
                        assert!(diagnostic(&code), "{at}: diagnostic {code}");
                    }
                }
                // Diagnostics located at fields of the element, by code.
                "diagnosticsAt" => {
                    for (code, located) in value.as_object().unwrap() {
                        assert!(diagnostic(code), "{at}: diagnostic {code}");
                        for path in strings(located) {
                            assert!(
                                path_is_known(
                                    &written_elements[element_id.as_str()],
                                    &path,
                                    &paths.elements
                                ),
                                "{at}: path {path} of diagnostic {code}"
                            );
                        }
                    }
                }
                // Codes of `ElementResult.notSupported` in the order of
                // the list: one entry for each reason, lifted or not.
                "notSupported" => {
                    reasons = Some(strings(value));
                    for code in reasons.iter().flatten() {
                        assert!(
                            catalog
                                .not_supported
                                .iter()
                                .any(|n| n.code.as_str() == code),
                            "{at}: \"not supported\" code {code}"
                        );
                    }
                }
                // The codes of the reasons that are lifted
                // (`NotSupportedReason.lifted`, architecture 16.3, rule 4).
                // Held against the override below.
                "notSupportedLifted" => lifted = Some(strings(value)),
                // The mark "extends Table 1" beside the status of an
                // element with a verdict (architecture 17.1).
                "extendsTable1" => {
                    assert!(value.is_boolean(), "{at}: {key}");
                    extends = value.as_bool();
                }
                "uats" | "cutDeviceIds" | "relayLocationNodeIds" => {
                    for id in strings(value) {
                        assert!(node_ids.contains(id.as_str()), "{at}: node {id}");
                    }
                }
                // The impedance that a calculated voltage used, held
                // against the kernel (architecture 8.4).
                "impedanceUsed" => {
                    let used = value.as_array().unwrap();
                    assert!(!used.is_empty(), "{at}: impedanceUsed is empty");
                    for used in used {
                        check_impedance_used(&at, project, used);
                    }
                }
                // `Derivation.currentInputs`, with the keys of the contract.
                "inputs" => {
                    let contract = serde_json::to_value(InputUse::default()).unwrap();
                    for input in value.as_array().unwrap() {
                        for stated in input.as_object().unwrap().keys() {
                            assert!(contract.get(stated).is_some(), "{at}: inputs: {stated}");
                        }
                        let id = input["inputId"].as_str().unwrap();
                        assert!(input_ids.contains(id), "{at}: input {id}");
                        {
                            let _: InputUse = parse(input, &at);
                        };
                    }
                }
                "exclusion" => {
                    for stated in value.as_object().unwrap().keys() {
                        assert!(
                            ["exclusion", "check", "effective"].contains(&stated.as_str()),
                            "{at}: exclusion.{stated}"
                        );
                    }
                    {
                        let _: ExclusionId = parse(&value["exclusion"], &at);
                    };
                    {
                        let _: ExclusionCheck = parse(&value["check"], &at);
                    };
                    assert!(value["effective"].is_boolean(), "{at}");
                }
                // The counted generating units behind the element, the
                // units of its generator zone (`Derivation.zoneUnitIds`)
                // and its relevant units (architecture 7, item 7).
                "unitsBehind" | "zoneUnitIds" | "relevantUnits" => {
                    for id in strings(value) {
                        assert!(generating_unit(&id), "{at}: {id} is not a generating unit");
                    }
                }
                // `ExclusionResult.supervisedElement` (architecture 15).
                "supervisedElement" => {
                    for stated in value.as_object().unwrap().keys() {
                        assert!(
                            ["elementId", "valid", "status"].contains(&stated.as_str()),
                            "{at}: supervisedElement.{stated}"
                        );
                    }
                    let id = value["elementId"].as_str().unwrap();
                    assert!(value["valid"].is_boolean(), "{at}");
                    if value["valid"] == json!(true) {
                        assert!(elements.contains_key(id), "{at}: element {id}");
                        let _: Status = parse(&value["status"], &at);
                    } else {
                        assert!(value.get("status").is_none(), "{at}");
                    }
                }
                // The keys of `ElementResult.basis`, in the order of the
                // record; none twice.
                "basis" => {
                    let keys = strings(value);
                    let mut last = None;
                    for key in &keys {
                        let rank = basis_rank(&catalog, key, element_id);
                        assert!(
                            rank.is_some(),
                            "{at}: basis key {key} is not a key of the record for this element"
                        );
                        assert!(
                            last < rank,
                            "{at}: basis key {key} is repeated or not in the order of the record"
                        );
                        last = rank;
                    }
                    basis = Some(keys);
                }
                // `ElementResult.configurations`; held against the
                // configurations that the units give, below.
                "configurations" => {
                    for configuration in value.as_array().unwrap() {
                        let stated: BTreeSet<&str> = (configuration.as_object().unwrap().keys())
                            .map(String::as_str)
                            .collect();
                        assert_eq!(
                            stated,
                            BTreeSet::from(["alsoStandsFor", "id", "inService", "name"]),
                            "{at}: the keys of a configuration"
                        );
                    }
                }
                // Held against the options, below (`check_determination`).
                "governingOption" => assert!(value.is_string(), "{at}: {key}"),
                "governingBasis" => {
                    let _: crate::result::GoverningBasis = parse(value, &at);
                }
                "optionsMet" => {
                    for option in strings(value) {
                        assert!(
                            expectation["options"].get(&option).is_some(),
                            "{at}: optionsMet names {option}, which is not stated"
                        );
                    }
                }
                // `ElementResult.settings` by the id of the setting that
                // is tested: the value at the relay terminals, and in
                // primary through the installed and through the programmed
                // ratios (architecture 11).
                "settings" => {
                    for (setting, stated) in value.as_object().unwrap() {
                        let (secondary, primary) = match setting.as_str() {
                            "pickup" => (Unit::ASecondary, Unit::APrimary),
                            "reach" => (Unit::OhmSecondary, Unit::OhmPrimary),
                            "controlVoltage" => (Unit::VSecondaryLineToLine, Unit::Kv),
                            other => panic!("{at}: settings: unknown setting \"{other}\""),
                        };
                        for (key, number) in stated.as_object().unwrap() {
                            let what = format!("settings.{setting}.{key}");
                            let unit = match key.as_str() {
                                "relaySecondary" => secondary,
                                "actualPrimary" | "programmedPrimary" => primary,
                                other => panic!("{at}: settings.{setting}: \"{other}\""),
                            };
                            let value = number.as_f64().unwrap_or_default();
                            stated_number(&at, &what, number, decimals_of(unit, value));
                        }
                    }
                }
                // The list `diagnostics` is every diagnostic of the element.
                "diagnosticsComplete" => {
                    assert_eq!(*value, json!(true), "{at}: {key}");
                    assert!(
                        expectation.get("diagnostics").is_some(),
                        "{at}: diagnosticsComplete without the list"
                    );
                }
                other => panic!("{at}: unknown expectation \"{other}\""),
            }
        }
        check_stated_configurations(&at, project, expectation);
        check_determination(&at, element, expectation);
        // The register entry `installed-ratios-used` is listed where a
        // tested setting stands for another primary value through the
        // installed ratio than through the programmed one (architecture
        // 11.2), and only there.
        if let Some(settings) = expectation.get("settings").and_then(Value::as_object) {
            let differs = (settings.values())
                .any(|setting| setting["actualPrimary"] != setting["programmedPrimary"]);
            let listed = strings(&expectation["basis"])
                .iter()
                .any(|key| key == "assumption:installed-ratios-used");
            assert_eq!(
                listed, differs,
                "{at}: installed-ratios-used is listed where the installed ratio gives the setting another primary value than the programmed one"
            );
        }
        if let Some(code) = expectation.get("statusCode").and_then(Value::as_str) {
            let info = catalog
                .status_codes
                .iter()
                .find(|s| s.code.as_str() == code)
                .unwrap_or_else(|| panic!("{at}: status code {code}"));
            assert_eq!(Some(info.status), status, "{at}: status of {code}");
        }
        // The status and its code are given together.
        assert_eq!(
            status.is_some(),
            expectation.get("statusCode").is_some(),
            "{at}: status without code, or code without status"
        );
        // Architecture 16.1. `NotSupported` (rules 7 and 12) has at least
        // one reason that is not lifted, and its reasons are asserted. A
        // verdict (rule 14) is reached only when no reason is left that is
        // not lifted. A lifted reason stays in the list (section 16.3,
        // rule 4): `notSupportedLifted` names it, and which reasons the
        // override of the element lifts is held below. The rules before
        // rule 12 decide whatever reasons are listed (section 16.3): the
        // other statuses are not bound.
        let lifted = lifted.unwrap_or_default();
        for code in &lifted {
            assert!(
                reasons.iter().flatten().any(|reason| reason == code),
                "{at}: notSupportedLifted names {code}, which is no reason of the element"
            );
        }
        let left: Vec<&String> = (reasons.iter().flatten())
            .filter(|reason| !lifted.contains(reason))
            .collect();
        if let Some(status) = status {
            match status {
                Status::NotSupported => assert!(
                    !left.is_empty(),
                    "{at}: not supported without a reason that is not lifted"
                ),
                Status::Compliant | Status::NonCompliant => assert!(
                    left.is_empty(),
                    "{at}: a reason that is not lifted beside a verdict"
                ),
                _ => {}
            }
            // Nothing is calculated for an arrangement that is not
            // supported (architecture 10.1 and 16.3, rule 3): no option
            // is available and none carries a number.
            if status == Status::NotSupported {
                if let Some(options) = expectation.get("options") {
                    for (option, outcome) in options.as_object().unwrap() {
                        assert_eq!(
                            outcome,
                            &json!({ "availability": "notAvailable" }),
                            "{at}: option {option} of an element that is not supported"
                        );
                    }
                }
            }
        }

        // The basis of the element (architecture 22, rules 7 to 11).
        let basis = basis.unwrap_or_else(|| {
            panic!("{at}: the keys of the basis are not stated (architecture 22, rule 11)")
        });
        let listed = |key: &str| basis.iter().any(|listed| listed == key);
        if !element.enabled {
            assert!(
                basis.is_empty(),
                "{at}: basis of an element that is not enabled"
            );
        }

        // The override: an election has the entry `elected:<id>` and no
        // `overrideResult`; every other override needs a reason, has the
        // entry `override:<id>` and an `overrideResult` (architecture 16.4).
        let elected = listed(&format!("elected:{element_id}"));
        let overridden = listed(&format!("override:{element_id}"));
        let override_result = expectation.get("overrideResult");
        let entered = element
            .element_override
            .as_ref()
            .filter(|_| element.enabled);
        assert_eq!(
            entered.is_some(),
            elected || overridden,
            "{at}: the override of the element and the basis keys elected:/override: do not agree"
        );
        let mut without = None;
        if let Some(entered) = entered {
            // An election enters the option and no other calculation field.
            let option_alone = entered.kind == OverrideKind::Calculation
                && entered.option.is_some()
                && entered.application.is_none()
                && entered.units_behind.is_none()
                && entered.load.is_none()
                && entered.voltage_kv.is_none();
            assert!(
                !elected || option_alone,
                "{at}: elected:{element_id} for an override that needs a reason"
            );
        }
        match (entered, override_result) {
            (Some(entered), Some(result)) if overridden => {
                let relay_type = relay_type(element);
                without = Some(check_override_result(
                    &at,
                    &catalog,
                    result,
                    entered,
                    relay_type,
                    expectation,
                ));
            }
            (_, None) if !overridden => {}
            _ => panic!(
                "{at}: overrideResult is stated for an override that needs a reason (basis key override:{element_id}), and only for one"
            ),
        }
        // The text of the status and the count by override follow from the
        // status and the override (architecture 21.1 and 17.2). They are
        // stated wherever an override needs a reason.
        let kind = without.map(|(kind, _)| kind);
        match status {
            Some(status) => {
                let same_without = without.is_some_and(|(_, without)| without == status);
                let (text, by_override) =
                    status_text(status, kind, same_without).unwrap_or_else(|| {
                        panic!("{at}: {status:?} with an override of kind {kind:?}")
                    });
                for (key, follows) in [
                    ("statusText", json!(text)),
                    ("byOverride", json!(by_override)),
                ] {
                    match expectation.get(key) {
                        Some(stated) => assert_eq!(
                            *stated, follows,
                            "{at}: {key} does not follow from the status and the override"
                        ),
                        None => assert!(kind.is_none(), "{at}: {key} is not stated"),
                    }
                }
                let by_statement = expectation["statusCode"] == json!("not-subject-by-statement");
                assert_eq!(
                    by_statement,
                    status == Status::NotApplicable && kind == Some(OverrideKind::NotSubject),
                    "{at}: the code not-subject-by-statement and the statement do not agree"
                );
                // An own evaluation is admissible only where the tool
                // gives no verdict of its own (architecture 16.4).
                if status == Status::EntityEvaluated {
                    assert!(
                        matches!(
                            without,
                            Some((_, Status::NotSupported | Status::Incomplete))
                        ),
                        "{at}: an own evaluation beside a status of the tool that it cannot replace"
                    );
                }
                // Recorded where the tool has a status of its own that is
                // neither of the two, it raises `override-invalid` and rule
                // 2 of architecture 16.1 decides: the element is
                // `Incomplete`, `model-error`, never "Evaluated by the
                // user" and never the verdict of the run without it.
                if let Some((OverrideKind::OwnEvaluation, tool)) = without {
                    if !matches!(tool, Status::NotSupported | Status::Incomplete) {
                        assert!(
                            status == Status::Incomplete
                                && expectation["statusCode"] == json!("model-error")
                                && (expectation.get("diagnostics").map_or(Vec::new(), strings))
                                    .iter()
                                    .any(|code| code == "override-invalid"),
                            "{at}: an own evaluation where the tool determines {tool:?} raises override-invalid, and the element is Incomplete, model-error (architecture 16.4 and 16.1, rule 2)"
                        );
                    }
                }
            }
            None => assert!(
                override_result.is_none()
                    && expectation.get("statusText").is_none()
                    && expectation.get("byOverride").is_none(),
                "{at}: statusText, byOverride or overrideResult without the status"
            ),
        }

        // Rule 2 of architecture 16.1 and rule 5 of 16.4: an override that
        // needs a reason and lacks a required field is not applied. The
        // element is `Incomplete` with the code `inputs-missing`
        // (`model-error` where `override-invalid` is raised as well), and
        // each empty field is a missing input at `elementOverride.<field>`.
        // The count by override is then false: it follows from the status,
        // above. An election has no required field.
        let raised = expectation.get("diagnostics").map_or(Vec::new(), strings);
        let raises = |code: &str| raised.iter().any(|raised| raised == code);
        let mut empty = Vec::new();
        if let Some(entered) = entered.filter(|_| overridden) {
            let with_reference = entered.kind != OverrideKind::Calculation
                || entered.load.is_some()
                || entered.voltage_kv.is_some();
            for (field, text, required) in [
                ("reason", &entered.reason, true),
                ("reference", &entered.reference, with_reference),
                ("by", &entered.by, true),
                ("date", &entered.date, true),
            ] {
                if required && text.trim().is_empty() {
                    empty.push(field);
                }
            }
        }
        let unfinished = !empty.is_empty() && !raises("override-invalid");
        if !empty.is_empty() {
            let code = if unfinished {
                "inputs-missing"
            } else {
                "model-error"
            };
            assert!(
                status == Some(Status::Incomplete) && expectation["statusCode"] == json!(code),
                "{at}: the override lacks {empty:?}: the element is Incomplete, {code} (architecture 16.1, rule 2)"
            );
        }
        for field in ["reason", "reference", "by", "date"] {
            let path = format!("elementOverride.{field}");
            let missing =
                (expectation.get("missing").and_then(Value::as_array)).is_some_and(|missing| {
                    missing
                        .iter()
                        .any(|m| m["at"] == json!(element_id) && m["path"] == json!(path))
                });
            if empty.contains(&field) {
                assert!(
                    missing || !unfinished,
                    "{at}: the empty field {path} of the override is not stated as a missing input"
                );
            } else {
                assert!(
                    !missing,
                    "{at}: {path} is stated as a missing input, and it is entered or not required"
                );
            }
        }

        // An Error on the element's own record (architecture 16.1, rule 5)
        // gives `Incomplete`, `model-error`, unless rule 2 decided before
        // it. With a statement or an own evaluation of the user (rules
        // 3 and 4) the run without the override shows it.
        let own_error_decides = |code: &str| match kind {
            Some(OverrideKind::NotSubject | OverrideKind::OwnEvaluation) => {
                let without = &expectation["overrideResult"]["withoutOverride"];
                without["status"] == json!("incomplete")
                    && without["statusCode"] == json!("model-error")
                    && strings(&without["errors"])
                        .iter()
                        .any(|error| error == code)
            }
            _ => {
                status == Some(Status::Incomplete)
                    && (unfinished || expectation["statusCode"] == json!("model-error"))
            }
        };

        // Kind and curve of an overcurrent element (architecture 9.1). A
        // contradiction is an Error on the element's own record: the
        // diagnostic is listed, and the Error decides as above.
        if let ElementFunction::Overcurrent(settings) = &element.function {
            let family = settings.curve.as_ref().map(|curve| curve.family);
            let contradicts = element.enabled
                && match settings.kind {
                    OvercurrentKind::Instantaneous50 => {
                        family.is_some_and(|family| family != CurveFamily::DefiniteTime)
                    }
                    OvercurrentKind::Time51 => family == Some(CurveFamily::DefiniteTime),
                    _ => false,
                };
            let code = "overcurrent-kind-contradicts-curve";
            assert_eq!(
                raises(code),
                contradicts,
                "{at}: {code} is raised where the kind {:?} and the curve family {family:?} contradict each other, and only there",
                settings.kind
            );
            if contradicts {
                assert!(
                    own_error_decides(code),
                    "{at}: {code}: the element is Incomplete, model-error (architecture 16.1, rule 5)"
                );
            }
        }

        // A diagnostic is not expected on the element and absent at once.
        let located = expectation
            .get("diagnosticsAt")
            .and_then(Value::as_object)
            .map_or(Vec::new(), |located| located.keys().cloned().collect());
        let absent = expectation
            .get("diagnosticsAbsent")
            .map_or(Vec::new(), strings);
        for code in raised.iter().chain(&located) {
            assert!(
                !absent.contains(code) && !nowhere.contains(code),
                "{at}: diagnostic {code} is expected and expected absent"
            );
        }

        let located_at = |code: &str, path: &str| {
            (expectation.get("diagnosticsAt"))
                .and_then(|located| located.get(code))
                .is_some_and(|paths| strings(paths).iter().any(|stated| stated == path))
        };

        // The self-check of a statement (architecture 16.4, kind
        // `notSubject`, rule 3): `statement-on-only-path` is raised at
        // `elementOverride.statementType` when the statement is
        // `transmissionLine` and, in the run without the override, the cut
        // of the element splits with units behind it. It uses the split
        // and `B` and nothing else. The split is stated, or follows from
        // rows 7 to 11 of section 6, or from row 6 where the element is not
        // one on several export paths.
        {
            let on_line = entered.is_some_and(|entered| {
                entered.kind == OverrideKind::NotSubject
                    && entered.statement_type == Some(StatementType::TransmissionLine)
            });
            let units_behind =
                (expectation.get("unitsBehind")).is_some_and(|units| !strings(units).is_empty());
            let row = expectation.get("applicationRule").and_then(Value::as_u64);
            let splits = match expectation.get("split") {
                Some(split) => {
                    parse::<crate::result::SplitOutcome>(split, &at)
                        == crate::result::SplitOutcome::Split
                }
                None => {
                    matches!(row, Some(7..=11))
                        || (row == Some(6) && !listed("choice:parallel-export-paths"))
                }
            };
            let code = "statement-on-only-path";
            if on_line && units_behind && splits && expectation.get("diagnostics").is_some() {
                assert!(
                    raises(code) && located_at(code, "elementOverride.statementType"),
                    "{at}: {code} is raised at elementOverride.statementType: the element is stated to be on a Transmission line, and its cut splits with generating units behind it (architecture 16.4)"
                );
            }
            assert!(
                on_line || !raises(code),
                "{at}: {code} without the statement transmissionLine"
            );
        }

        // The verdict and the outcomes of the options (architecture 10.3):
        // with the code `meets-no-option` no option is met, and an elected
        // option decides alone.
        let code = expectation.get("statusCode").and_then(Value::as_str);
        let options = expectation.get("options").and_then(Value::as_object);
        for (option, outcome) in options.into_iter().flatten() {
            let met = outcome.get("met").and_then(Value::as_bool);
            assert!(
                !(code == Some("meets-no-option") && met == Some(true)),
                "{at}: option {option} is met beside the code meets-no-option"
            );
            let is_elected =
                elected && entered.is_some_and(|entered| entered.option.as_deref() == Some(option));
            if let (true, Some(met), Some(Status::Compliant | Status::NonCompliant)) =
                (is_elected, met, status)
            {
                assert_eq!(
                    met,
                    status == Some(Status::Compliant),
                    "{at}: the elected option {option} decides the verdict"
                );
            }
        }

        // What the override lifts (architecture 16.3, last column but one
        // of the table of the reasons, and 16.4, rule 7). An override is
        // applied when it is of kind `calculation`, needs a reason, lacks
        // no required field and is not invalid. A reason of the element is
        // lifted exactly where the applied override supplies what the
        // reason left open: the rule is written here from the table, and
        // `notSupportedLifted` is held against it in both directions.
        let applied = entered.filter(|entered| {
            overridden
                && entered.kind == OverrideKind::Calculation
                && empty.is_empty()
                && !raises("override-invalid")
        });
        let self_contained = applied.is_some()
            && override_result.is_some_and(|result| result["selfContained"] == json!(true));
        let supplies = |code: &str| -> bool {
            use Application as A;
            let Some(entered) = applied else {
                return false;
            };
            let generator_side = matches!(
                entered.application,
                Some(
                    A::SyncGenerator | A::AsyncGenerator | A::GsuSync | A::GsuAsync | A::GsuHybrid
                )
            );
            let with_voltage = entered.option.is_some() && entered.voltage_kv.is_some();
            match code {
                "summed-inputs-different-ratio" => false,
                _ if self_contained => true,
                "parallel-paths" => {
                    entered.application.is_some()
                        && entered.units_behind.is_some()
                        && (!generator_side || with_voltage)
                }
                "parallel-gsu" => with_voltage,
                "no-table1-criterion" => entered.application.is_some() && entered.option.is_some(),
                "shared-uat-feeder" => match entered.option.as_deref() {
                    Some("13a") => entered.load.is_some(),
                    Some("13b") => true,
                    _ => false,
                },
                // `generation-behind-uat`: a self-contained override alone.
                _ => false,
            }
        };
        for code in reasons.iter().flatten() {
            assert_eq!(
                lifted.contains(code),
                supplies(code),
                "{at}: the reason {code} is lifted where the override of the element supplies what the reason left open, and only there (architecture 16.3)"
            );
        }
        // Every reason that the run without the override found is a reason
        // of the element: a reason stays in the list, lifted or not
        // (architecture 16.3, rules 2 and 4).
        if let (Some(result), Some(reasons)) = (override_result, &reasons) {
            for code in strings(&result["withoutOverride"]["notSupported"]) {
                assert!(
                    reasons.contains(&code),
                    "{at}: the reason {code} of the run without the override is not listed on the element"
                );
            }
        }
        // The outcome of the run without the override (architecture 16.4,
        // result, rules 2 and 3). Where the override is not applied to the
        // calculation (a statement, an own evaluation, or a calculation
        // that rule 2 of section 16.1 decides), the options of the element
        // are those of that run. Its verdict then follows from them by
        // section 10.3: compliant with an option met, and the governing
        // option and the margin are those of the met option with the
        // largest margin, or of the smallest shortfall where none is met.
        // A run that ends in no verdict states neither.
        if let (Some(result), Some(options), None) = (override_result, options, applied) {
            let without = &result["withoutOverride"];
            let available: Vec<(&String, &Value)> = (options.iter())
                .filter(|(_, outcome)| outcome["availability"] == json!("available"))
                .collect();
            let met = |outcome: &Value| outcome["met"] == json!(true);
            let verdict = match without["status"].as_str() {
                Some("compliant") => Some(true),
                Some("nonCompliant") => Some(false),
                _ => None,
            };
            match verdict {
                Some(compliant) => {
                    assert!(
                        !available.is_empty()
                            && available.iter().any(|(_, outcome)| met(outcome)) == compliant,
                        "{at}: withoutOverride.status is {} and the options of that run, which the element lists, do not give it (architecture 10.3 and 16.4)",
                        without["status"]
                    );
                    assert_eq!(
                        without["statusCode"],
                        json!(if compliant { "meets-option" } else { "meets-no-option" }),
                        "{at}: withoutOverride.statusCode"
                    );
                    let best = (available.iter())
                        .filter(|(_, outcome)| !compliant || met(outcome))
                        .filter_map(|(_, outcome)| stated_margin(outcome))
                        .fold(f64::NEG_INFINITY, f64::max);
                    assert_eq!(
                        without.get("marginPercent").and_then(Value::as_f64),
                        Some(best),
                        "{at}: withoutOverride.marginPercent is the margin of the option that governs the run without the override"
                    );
                    let governing = without["governingOption"].as_str().unwrap_or_default();
                    assert!(
                        available.iter().any(|(option, outcome)| {
                            option.as_str() == governing
                                && stated_margin(outcome) == Some(best)
                                && met(outcome) == compliant
                        }),
                        "{at}: withoutOverride.governingOption {governing:?} is not the option that governs the run without the override"
                    );
                }
                None => assert!(
                    without.get("governingOption").is_none()
                        && without.get("marginPercent").is_none(),
                    "{at}: withoutOverride states a governing option or a margin, and that run ends in no verdict"
                ),
            }
        }
        // `OptionResult.enteredCriterion` (architecture 9.4, item 2, and
        // 16.4, rule 10): true on the option that an applied override
        // names when it enters `load`, and on no other option. The report
        // labels that option "criterion entered by the user".
        let with_load = applied
            .filter(|entered| entered.load.is_some())
            .and_then(|entered| entered.option.as_deref());
        for (option, outcome) in options.into_iter().flatten() {
            let named = with_load.is_some_and(|named| option.split('+').next() == Some(named));
            let stated = outcome.get("enteredCriterion").and_then(Value::as_bool);
            assert!(
                named || stated != Some(true),
                "{at}: option {option}: enteredCriterion without a criterion that an applied override enters for this option"
            );
            if named && outcome["availability"] == json!("available") {
                assert_eq!(
                    stated,
                    Some(true),
                    "{at}: option {option} is calculated from the criterion that the override enters: enteredCriterion is stated"
                );
            }
            // With the criterion and the voltage entered the limit does not
            // depend on the configuration: the option is evaluated once
            // (architecture 9.4, item 5).
            if named && applied.is_some_and(|entered| entered.voltage_kv.is_some()) {
                assert!(
                    outcome.get("outcomes").is_none()
                        && outcome.get("governingConfigurationId").is_none(),
                    "{at}: option {option} is evaluated once, from the entered criterion and the entered voltage, and has no outcome per configuration"
                );
            }
        }

        // The connectivity pass (architecture 4.1, item 5, and 5.4, item
        // 2), read from the project: a generating unit that reaches no
        // grid symbol, the UATs joined or not, raises
        // `generating-unit-not-connected` on every enabled element,
        // whether nothing is connected to its terminal or a breaker drawn
        // open cuts it off; a unit that reaches one only with the UATs
        // joined raises the reason `generation-behind-uat` on every
        // enabled element, once for each such unit. Neither is stated
        // where every unit is connected. An element without an override
        // and without an exclusion claim is then `Incomplete` with the
        // code `model-error` (architecture 16.1, rules 6 and 7).
        if element.enabled {
            let (cut_off, behind_uat) = &unplaced;
            let own_determination = entered.is_none() && element.exclusion.is_none();
            let listed_reasons = reasons.as_deref().unwrap_or_default();
            let of_uat = (listed_reasons.iter())
                .filter(|reason| *reason == "generation-behind-uat")
                .count();
            assert!(
                !cut_off.is_empty() || !raises("generating-unit-not-connected"),
                "{at}: generating-unit-not-connected is stated and every generating unit of the project reaches a grid symbol"
            );
            assert!(
                !behind_uat.is_empty() || of_uat == 0,
                "{at}: generation-behind-uat is stated and no generating unit of the project is behind a unit auxiliary transformer"
            );
            if own_determination && !cut_off.is_empty() {
                assert!(
                    raises("generating-unit-not-connected")
                        && status == Some(Status::Incomplete)
                        && code == Some("model-error"),
                    "{at}: {} reaches no grid symbol: generating-unit-not-connected is raised on every enabled element, which is Incomplete with the code model-error",
                    cut_off.join(", ")
                );
            }
            if own_determination && reasons.is_some() {
                assert_eq!(
                    of_uat,
                    behind_uat.len(),
                    "{at}: the reason generation-behind-uat is listed once for each unit that reaches a grid symbol only with the UATs joined ({})",
                    behind_uat.join(", ")
                );
            }
        }

        // The Errors (architecture 16.1, rules 5 and 6, and 16.4, rule 7).
        // The code `model-error` stands beside at least one Error where
        // the list holds every diagnostic of the element. An Error that
        // decided the run without the override stays in the diagnostics of
        // the element. A verdict beside an Error of the derivation is that
        // of a self-contained override, which sets those Errors aside, and
        // of no other element.
        let is_error = |code: &str| {
            catalog
                .diagnostics
                .iter()
                .any(|info| info.code.as_str() == code && info.severity == Severity::Error)
        };
        let of_derivation = |code: &str| {
            (catalog.diagnostics.iter()).any(|info| info.code.as_str() == code && info.derivation)
        };
        if expectation.get("diagnosticsComplete").is_some()
            && expectation["statusCode"] == json!("model-error")
        {
            assert!(
                raised.iter().any(|code| is_error(code)),
                "{at}: the code model-error without an Error among the diagnostics of the element (architecture 16.2)"
            );
        }
        if let Some(result) = override_result.filter(|_| expectation.get("diagnostics").is_some()) {
            for error in strings(&result["withoutOverride"]["errors"]) {
                assert!(
                    raises(&error),
                    "{at}: the Error {error} of the run without the override is not in the diagnostics of the element (architecture 16.4, rule 7: it stays there)"
                );
            }
        }
        if matches!(status, Some(Status::Compliant | Status::NonCompliant)) {
            let self_contained =
                override_result.is_some_and(|result| result["selfContained"] == json!(true));
            for code in raised.iter().filter(|code| of_derivation(code)) {
                assert!(
                    self_contained,
                    "{at}: a verdict beside the Error {code} of the derivation, which only a self-contained override sets aside (architecture 16.4, rule 7)"
                );
            }
        }

        // The compliance choices that act on a calculated option are part
        // of the basis of the element (architecture 22.2, table of the
        // elements a choice affected): `capability-sum` with a calculated
        // Option 5b, `restrained-overcurrent-voltage` on a 51V-R with a
        // calculated current option other than Option 5b.
        for choice in &catalog.choices {
            let restrained = match choice.id {
                crate::catalog::ChoiceId::CapabilitySum => false,
                crate::catalog::ChoiceId::RestrainedOvercurrentVoltage => true,
                _ => continue,
            };
            let key = format!("choice:{}", choice.id);
            let of_type =
                !restrained || matches!(element.function, ElementFunction::VoltageRestrained(_));
            let acted_on = |availability: &str| {
                options.into_iter().flatten().any(|(option, outcome)| {
                    choice.affects.contains(option)
                        && (outcome["availability"] == json!("available"))
                            == (availability == "available")
                })
            };
            if of_type && acted_on("available") {
                assert!(
                    listed(&key),
                    "{at}: {key} is not listed although an option it acts on is calculated"
                );
            }
            if listed(&key) {
                assert!(of_type, "{at}: {key} on an element that is no 51V-R");
                // Option 5b is the one option `capability-sum` acts on.
                assert!(
                    restrained || !acted_on("other"),
                    "{at}: {key} is listed although Option 5b is not calculated"
                );
            }
        }

        // The exclusion claim, or the trip unit stated non-adjustable
        // (architecture 15 and 16.1, rule 11). `Excluded` is the status of
        // an element whose claim holds, and of no other: the exclusion
        // result is then stated, it is that of the claim in the project,
        // its check did not fail and the status code names it.
        let claimed = if non_adjustable.contains(element_id.as_str()) {
            Some(ExclusionId::E8)
        } else {
            element.exclusion.as_ref().map(|claim| claim.exclusion)
        }
        .filter(|_| element.enabled);
        assert_eq!(
            listed(&format!("exclusion:{element_id}")),
            claimed.is_some(),
            "{at}: the exclusion of the element and the basis key exclusion:{element_id} do not agree"
        );
        let excluded = status == Some(Status::Excluded);
        let exclusion = expectation.get("exclusion");
        if let Some(stated) = exclusion {
            let claimed = claimed.unwrap_or_else(|| {
                panic!("{at}: an exclusion result is stated and the element claims no exclusion")
            });
            assert_eq!(
                parse::<ExclusionId>(&stated["exclusion"], &at),
                claimed,
                "{at}: exclusion.exclusion is not the exclusion that the element claims"
            );
            // The tool checks Exclusions 3, 6 and 7 and no other.
            let check: ExclusionCheck = parse(&stated["check"], &at);
            let checked = matches!(claimed, ExclusionId::E3 | ExclusionId::E6 | ExclusionId::E7);
            assert_eq!(
                check != ExclusionCheck::NotCheckable,
                checked,
                "{at}: exclusion.check {check:?} is not a check of {claimed:?}"
            );
            let effective = stated["effective"] == json!(true);
            assert!(
                !(effective && check == ExclusionCheck::Failed),
                "{at}: exclusion.effective beside a failed check"
            );
            assert_eq!(
                effective, excluded,
                "{at}: exclusion.effective and the status Excluded do not agree"
            );
        }
        if excluded {
            let claimed = claimed.unwrap_or_else(|| {
                panic!(
                    "{at}: Excluded without an exclusion claim (basis key exclusion:{element_id})"
                )
            });
            assert!(
                exclusion.is_some(),
                "{at}: the exclusion result of an excluded element is not stated"
            );
            let stored = serde_json::to_value(claimed).unwrap();
            let number = stored.as_str().unwrap().trim_start_matches('e');
            assert_eq!(
                expectation["statusCode"],
                json!(format!("exclusion-{number}")),
                "{at}: the status code of an element excluded under {claimed:?}"
            );
        }
        // What the project shows of the claim (architecture 15) is held
        // against the expectation: a claim that cannot hold never gives
        // `Excluded`, whatever the expected block states.
        let mut reading = match claimed {
            Some(_) => read_claim(element, &elements),
            None => ClaimReading::default(),
        };
        if non_adjustable.contains(element_id.as_str()) {
            // The statement on the trip unit excludes the element (rule 11
            // of architecture 16.1) before a statement or an input of a
            // claim of its own is asked for (rule 13). An Error on the
            // claim still decides (rule 5).
            reading.lacking.clear();
            reading.open = None;
            reading.supervised = None;
        }
        // Exclusion 3 holds only while the supervised element is
        // `Compliant` (architecture 15, rule 9): its status is read from
        // its own expectation, where that states one.
        let supervised_status = (reading.supervised.as_ref())
            .and_then(|name| expected.get(name))
            .and_then(|of_supervised| of_supervised.get("status"))
            .map(|status| parse::<Status>(status, &at));
        let cannot_hold = (reading.errors.first())
            .map(|(code, why)| format!("{why} ({code})"))
            .or_else(|| (reading.lacking.first()).map(|path| format!("{path} is not entered")))
            .or_else(|| reading.open.clone())
            .or_else(|| {
                (supervised_status.filter(|status| *status != Status::Compliant)).map(|status| {
                    format!("the supervised element is expected {status:?}, not Compliant")
                })
            })
            .or_else(|| {
                // Exclusion 6 is that of a synchronous generating unit:
                // the application is read where the expectation states it.
                (expectation.get("application"))
                    .map(|application| parse::<Application>(application, &at))
                    .filter(|application| {
                        claimed == Some(ExclusionId::E6)
                            && *application != Application::SyncGenerator
                    })
                    .map(|application| {
                        format!(
                            "Exclusion 6 is open under the application syncGenerator, and the application is {application:?}"
                        )
                    })
            });
        if let Some(why) = &cannot_hold {
            assert!(
                !excluded,
                "{at}: Excluded although the claim cannot hold: {why} (architecture 15)"
            );
        }
        // An Error on the claim is listed and decides (architecture 15,
        // rules 2 and 8; 16.1, rule 5).
        for (code, why) in &reading.errors {
            assert!(
                raises(code),
                "{at}: {code} is raised: {why} (architecture 15)"
            );
            assert!(
                own_error_decides(code),
                "{at}: {code}: the element is Incomplete, model-error (architecture 16.1, rule 5)"
            );
        }
        // A required statement or an input of the check that is not
        // entered leaves the element without a verdict (architecture 15,
        // rules 1 and 4; 16.1, rule 13). It is a missing input at its own
        // path, stated where that rule gives the status: `Incomplete`,
        // `inputs-missing`, with no empty field of an override before it.
        // The three fields of the claim are a missing input in no other
        // case.
        if !reading.lacking.is_empty() {
            assert!(
                !matches!(status, Some(Status::Compliant | Status::NonCompliant)),
                "{at}: a verdict although the exclusion claim lacks {:?}: the element is Incomplete (architecture 16.1, rule 13)",
                reading.lacking
            );
        }
        let asked = status == Some(Status::Incomplete)
            && code == Some("inputs-missing")
            && empty.is_empty();
        let stated_missing = |path: &str| {
            (expectation.get("missing").and_then(Value::as_array)).is_some_and(|missing| {
                missing
                    .iter()
                    .any(|m| m["at"] == json!(element_id) && m["path"] == json!(path))
            })
        };
        for path in &reading.lacking {
            assert!(
                stated_missing(path) || !asked,
                "{at}: {path}, which the exclusion claim needs, is not stated as a missing input"
            );
        }
        for field in ["justification", "evidenceReference", "supervisedElement"] {
            let path = format!("exclusion.{field}");
            assert!(
                reading.lacking.contains(&path) || !stated_missing(&path),
                "{at}: {path} is stated as a missing input, and it is entered or not required"
            );
        }
        // `ExclusionResult.supervisedElement`: the element that the claim
        // of Exclusion 3 names, not valid where the project shows that it
        // cannot be one, and with the status expected of that element.
        if let Some(stated) = expectation.get("supervisedElement") {
            let named = (element.exclusion.as_ref())
                .filter(|claim| claim.exclusion == ExclusionId::E3)
                .and_then(|claim| claim.supervised_element.as_deref());
            assert_eq!(
                stated["elementId"].as_str(),
                named,
                "{at}: supervisedElement.elementId is not the element that the claim of Exclusion 3 names"
            );
            let invalid =
                (reading.errors.iter()).any(|(code, _)| *code == "supervised-element-invalid");
            assert!(
                !(invalid && stated["valid"] == json!(true)),
                "{at}: supervisedElement.valid for an element that cannot be the supervised one"
            );
            if let (Some(status), Some(of_element)) = (stated.get("status"), supervised_status) {
                assert_eq!(
                    parse::<Status>(status, &at),
                    of_element,
                    "{at}: supervisedElement.status is not the status expected of that element"
                );
            }
        }

        // The register entry of the verdict (architecture 22.1) is listed
        // exactly where a verdict was formed by section 10.3 in the run
        // whose basis the element lists (architecture 22, rule 9): the
        // status of the element, or the status of the run without the
        // override where the result holds the parts of that run. It does
        // for a statement and an own evaluation, and for a calculation
        // that rule 2 of architecture 16.1 decides (16.4, result rule 3).
        if let Some(status) = status {
            let is_verdict =
                |status: Status| matches!(status, Status::Compliant | Status::NonCompliant);
            let run_without = match kind {
                Some(OverrideKind::Calculation) => !empty.is_empty() || raises("override-invalid"),
                Some(_) => true,
                None => false,
            };
            let formed = is_verdict(status)
                || (run_without && without.is_some_and(|(_, without)| is_verdict(without)));
            assert_eq!(
                listed("assumption:verdict-by-any-met-option"),
                formed,
                "{at}: verdict-by-any-met-option is listed where a verdict was formed, by the element or by the run without its override, and only there"
            );
        }

        // The mark "extends Table 1": a verdict whose basis names an entry
        // that extends Table 1 carries it, and no other element does
        // (architecture 22.1, rule 5).
        let extending = basis.iter().any(|key| {
            record
                .iter()
                .any(|entry| entry.key == *key && entry.extends_table1)
        });
        let verdict = matches!(status, Some(Status::Compliant | Status::NonCompliant));
        match extends {
            Some(stated) => assert_eq!(
                stated,
                verdict && extending,
                "{at}: the mark \"extends Table 1\" is that of a verdict whose basis names an entry that extends Table 1"
            ),
            None => assert!(
                !(verdict && extending),
                "{at}: the mark \"extends Table 1\" is not stated"
            ),
        }

        // The row of the table of architecture 6, the class, the derived
        // application, the split and the generator zone agree.
        let rule = expectation.get("applicationRule").and_then(Value::as_u64);
        let application = (expectation.get("application"))
            .map(|application| parse::<Application>(application, &at));
        let zone = expectation.get("zoneUnitIds").map(strings);
        let selected = override_result.is_some_and(|result| {
            strings(&result["fields"])
                .iter()
                .any(|f| f == "application")
        });
        if let Some(rule) = rule {
            use Application as A;
            // Row 3 gives no class. Where an override lifts the reason
            // `parallel-paths` the element is evaluated without a split,
            // and the class is that of the selected application
            // (architecture 8.1 and 16.4, rule 8): it is then stated.
            let without_split = rule == 3 && lifted.iter().any(|code| code == "parallel-paths");
            let class = match rule {
                1 => Some(LocationClass::UatLowSide),
                3 if without_split => application.map(|application| match application {
                    A::InterconnectionSync | A::InterconnectionAsync | A::InterconnectionHybrid => {
                        LocationClass::Interconnection
                    }
                    A::Uat => LocationClass::Uat,
                    _ => LocationClass::GeneratorSide,
                }),
                2 | 3 => None,
                4 => Some(LocationClass::Uat),
                5 => Some(LocationClass::NoGeneration),
                6 => Some(LocationClass::Interconnection),
                _ => Some(LocationClass::GeneratorSide),
            };
            if without_split {
                assert!(
                    class.is_some() && expectation.get("locationClass").is_some(),
                    "{at}: an element evaluated without a split states its application and the class that the application gives"
                );
            }
            if let Some(stated) = expectation.get("locationClass") {
                assert_eq!(
                    Some(parse::<LocationClass>(stated, &at)),
                    class,
                    "{at}: class of row {rule}"
                );
            }
            // A 67 at a synchronous unit that is the only unit on its GSU
            // is decided by row 8 and evaluated as `gsuSync` (rule 2).
            let directional = element.direction != Direction::NonDirectional
                && matches!(element.function, ElementFunction::Overcurrent(_));
            let applications: &[Application] = match rule {
                4 => &[A::Uat],
                6 => &[
                    A::InterconnectionSync,
                    A::InterconnectionAsync,
                    A::InterconnectionHybrid,
                ],
                7 => &[A::GsuHybrid],
                8 if directional => &[A::SyncGenerator, A::GsuSync],
                8 => &[A::SyncGenerator],
                9 => &[A::GsuSync],
                10 => &[A::AsyncGenerator],
                11 => &[A::GsuAsync],
                _ => &[],
            };
            // Where an override selects the application, the derived one
            // is that of the run without the override.
            let derived = if selected {
                (override_result.and_then(|result| result["withoutOverride"].get("application")))
                    .map(|application| parse::<Application>(application, &at))
            } else {
                application
            };
            if let Some(derived) = derived {
                assert!(
                    applications.contains(&derived),
                    "{at}: application {derived:?} is not that of row {rule}"
                );
            }
            if let Some(split) = expectation.get("split") {
                let outcomes: &[SplitOutcome] = match rule {
                    1 | 2 => &[SplitOutcome::NeitherSideReachesGrid],
                    3 => &[SplitOutcome::BothSidesReachGrid],
                    5 | 6 => &[SplitOutcome::Split, SplitOutcome::BothSidesReachGrid],
                    _ => &[SplitOutcome::Split],
                };
                assert!(
                    outcomes.contains(&parse::<SplitOutcome>(split, &at)),
                    "{at}: split of row {rule}"
                );
            }
            // Rows 7 to 11 compare the units behind, `B`, with the units
            // of the generator zone, `Z`: the zone is stated for them.
            assert_eq!(
                zone.is_some(),
                rule >= 7,
                "{at}: zoneUnitIds is stated for rows 7 to 11, and only for them"
            );
            if let Some(zone) = &zone {
                let least = if matches!(rule, 7 | 10) { 2 } else { 1 };
                assert!(
                    zone.len() >= least,
                    "{at}: row {rule} needs a generator zone of at least {least} units"
                );
                // The types of the units: `B` is synchronous in rows 8 and
                // 9, asynchronous in rows 10 and 11 and holds both types
                // in row 7. `B` is a part of `Z`, and all of it in rows 9
                // and 11.
                let synchronous =
                    |units: &[String]| units.iter().filter(|unit| synchronous_unit(unit)).count();
                let of_row = |units: &[String], all: bool| {
                    let synchronous = synchronous(units);
                    let asynchronous = units.len() - synchronous;
                    match rule {
                        7 => synchronous > 0 && asynchronous > 0,
                        8 | 9 if all => asynchronous == 0,
                        8 | 9 => synchronous > 0,
                        _ if all => synchronous == 0,
                        _ => asynchronous > 0,
                    }
                };
                assert!(
                    of_row(zone, matches!(rule, 9 | 11)),
                    "{at}: the generator zone does not hold the units of row {rule}"
                );
                let entered_units = entered.is_some_and(|entered| entered.units_behind.is_some());
                if let (Some(behind), false) = (expectation.get("unitsBehind"), entered_units) {
                    let behind = strings(behind);
                    assert!(
                        behind.iter().all(|unit| zone.contains(unit)),
                        "{at}: a unit behind that is not in the generator zone"
                    );
                    assert!(
                        of_row(&behind, true),
                        "{at}: the units behind are not those of row {rule}"
                    );
                    match rule {
                        9 | 11 => {
                            assert_eq!(behind.len(), zone.len(), "{at}: B equals Z in row {rule}")
                        }
                        10 => assert!(
                            behind.len() < zone.len(),
                            "{at}: B is smaller than Z in row 10"
                        ),
                        _ => {}
                    }
                }
            }
        } else {
            assert!(zone.is_none(), "{at}: zoneUnitIds without applicationRule");
        }
        // The codes of rows 1 and 5 (architecture 16.1, rules 8 and 9):
        // where the row or the class is stated it is that of the code, and
        // the element lists the register entry that takes it out of the
        // study (architecture 6). Without an override no other element
        // lists that entry.
        let by_location = [
            ("low-side-uat", 1, LocationClass::UatLowSide),
            ("no-generating-unit-behind", 5, LocationClass::NoGeneration),
        ]
        .into_iter()
        .find(|(of_row, _, _)| code == Some(*of_row));
        if let Some((code, row, class)) = by_location {
            assert!(
                rule.is_none_or(|rule| rule == row),
                "{at}: the code {code} is that of row {row}"
            );
            if let Some(stated) = expectation.get("locationClass") {
                assert_eq!(
                    parse::<LocationClass>(stated, &at),
                    class,
                    "{at}: class of the code {code}"
                );
            }
        }
        let outside = listed("assumption:outside-table-1-by-location");
        assert!(
            outside || by_location.is_none(),
            "{at}: outside-table-1-by-location is listed with the codes low-side-uat and no-generating-unit-behind"
        );
        if entered.is_none() && status.is_some() {
            assert!(
                !outside || by_location.is_some(),
                "{at}: outside-table-1-by-location without the code low-side-uat or no-generating-unit-behind"
            );
        }
        // `application-by-ct-position` is listed where rows 8 to 11 decide
        // and no override selects the application (architecture 22.1).
        let by_position = listed("assumption:application-by-ct-position");
        let rows_8_to_11 = rule.is_some_and(|rule| rule >= 8);
        assert!(
            !by_position || rows_8_to_11,
            "{at}: application-by-ct-position without one of the rows 8 to 11"
        );
        if entered.is_none() && element.enabled {
            assert_eq!(
                by_position, rows_8_to_11,
                "{at}: application-by-ct-position is listed where rows 8 to 11 decide"
            );
        }
        // `larger-of-nameplate-and-reported-mva` is listed with an
        // asynchronous resource among the relevant units (architecture
        // 22.1): `B` holds one in rows 7, 10 and 11. The condition is read
        // from the drawing, so it holds also while an input of the
        // resource is missing. An override can replace the MVA basis; the
        // rule is held where none is entered.
        if let (Some(rule @ (7 | 10 | 11)), true) = (rule, entered.is_none() && element.enabled) {
            assert!(
                listed("assumption:larger-of-nameplate-and-reported-mva"),
                "{at}: larger-of-nameplate-and-reported-mva is listed where row {rule} decides"
            );
        }

        // Every option stated is an option of the cell of the application
        // and the relay type (architecture 9.2), or the option that the
        // override names. Option 5b is thereby in the cell of
        // `asyncGenerator` and in no other.
        // The options are those of a cell, so the application is stated
        // with them. An election lies inside the cell (architecture 10.3,
        // rule 2); an option named outside it is an override that needs a
        // reason.
        assert!(
            options.is_none() || application.is_some(),
            "{at}: options are stated without the application"
        );
        if let Some(application) = application {
            let relay_type = relay_type(element);
            let mut cell = cell_options(&catalog, application, relay_type);
            // A hybrid option is stated by the id of the pair.
            let pairs: Vec<&str> = (catalog.derived_cells.iter())
                .filter(|cell| {
                    cell.application == application && cell.element_types.contains(&relay_type)
                })
                .flat_map(|cell| cell.options.iter().map(String::as_str))
                .filter(|option| option.contains('+'))
                .collect();
            let hybrid = !pairs.is_empty();
            let named = entered.and_then(|entered| entered.option.as_deref());
            if let (true, Some(named)) = (elected, named) {
                assert!(
                    cell.contains(&named),
                    "{at}: the elected option {named} is not in the cell of {application:?} for {relay_type:?}"
                );
            }
            cell.extend(named);
            for option in options.into_iter().flatten().map(|(option, _)| option) {
                let in_cell = if hybrid && named != Some(option.as_str()) {
                    pairs.contains(&option.as_str())
                } else {
                    cell.contains(&option.as_str())
                };
                assert!(
                    in_cell,
                    "{at}: option {option} is not in the cell of {application:?} for {relay_type:?}"
                );
            }
        }

        // The boundary of an override (architecture 16.4, rule 1, and 10.3,
        // rule 1): the option that an override names lies in the family of
        // the element, Options 3 and 6 for a 51V-C only, and is an option
        // of the application in effect, under a hybrid application the
        // synchronous option of a pair. An option that fails one of the
        // tests is `override-invalid` at `elementOverride.option`: the
        // override is not applied, the element is `Incomplete` with the
        // code `model-error`, it does not rest on the override and no
        // option governs. The application in effect is that of the
        // override, otherwise the one the tool derives, which the
        // expectation states.
        if let Some(named) = entered
            .filter(|entered| entered.kind == OverrideKind::Calculation)
            .and_then(|entered| entered.option.as_deref())
        {
            let relay_type = relay_type(element);
            let in_family = catalog.families.iter().any(|family| {
                family.element_types.contains(&relay_type)
                    && (family.options.iter().any(|option| option == named)
                        || family.restricted_options.iter().any(|restricted| {
                            restricted.option == named
                                && restricted.element_types.contains(&relay_type)
                        }))
            });
            let in_effect = entered.and_then(|entered| entered.application).or_else(|| {
                (expectation.get("application"))
                    .or_else(|| {
                        override_result
                            .and_then(|result| result["withoutOverride"].get("application"))
                    })
                    .map(|application| parse::<Application>(application, &at))
            });
            let of_application = in_effect.is_none_or(|application| {
                (catalog.derived_cells.iter())
                    .filter(|cell| cell.application == application)
                    .flat_map(|cell| cell.options.iter())
                    .any(|option| option.split('+').next() == Some(named))
            });
            if status.is_some() && !(in_family && of_application) {
                let outside = if in_family {
                    "is no option of the application in effect"
                } else {
                    "lies outside the family of the element"
                };
                assert!(
                    status == Some(Status::Incomplete)
                        && expectation["statusCode"] == json!("model-error")
                        && raises("override-invalid")
                        && located_at("override-invalid", "elementOverride.option")
                        && expectation.get("byOverride") != Some(&json!(true))
                        && expectation.get("governingOption").is_none(),
                    "{at}: the option {named} that the override names {outside}: override-invalid is raised at elementOverride.option, the element is Incomplete with the code model-error, it does not rest on the override and no option governs (architecture 16.4, rule 1)"
                );
            }
        }

        if element.enabled {
            let stated = StatedElement {
                at: &at,
                element,
                owner: owners[element_id.as_str()],
                expectation,
                basis: &basis,
                status,
                tool_status: without.map(|(_, status)| status),
                rule,
                application,
                applied,
                claimed,
            };
            check_basis_keys(&catalog, project, &record, &stated);
        }
    }
}

/// What `check_basis_keys` reads of one element of a case: the element and
/// its node in the project, its expectation with the keys of the basis, and
/// what `check_case` has read of both.
struct StatedElement<'a> {
    at: &'a str,
    element: &'a ProtectionElement,
    owner: &'a Node,
    expectation: &'a Value,
    basis: &'a [String],
    status: Option<crate::result::Status>,
    /// The status of the run without the override, where the element has
    /// an override that needs a reason.
    tool_status: Option<crate::result::Status>,
    /// `Derivation.applicationRule`, where it is stated.
    rule: Option<u64>,
    /// The application in effect, where it is stated.
    application: Option<Application>,
    /// The override of kind `calculation` that is applied.
    applied: Option<&'a ElementOverride>,
    /// The exclusion claimed, or Exclusion 8 of a non-adjustable trip unit.
    claimed: Option<ExclusionId>,
}

/// A terminal of the diagram: a node and one of its ports. Every port of a
/// bus is one terminal.
type Terminal = (String, String);

/// The branches of architecture 3.1 as pairs of terminals that conduct: the
/// power edges, and inside a symbol the line, the CT, the breaker that is
/// not drawn open and the transformer. A transformer of role `uat` joins
/// its windings only with `uats_joined` (architecture 5.4, item 1). The
/// devices of `cut` join nothing: they are the CTs of a cut, removed
/// (architecture 5.2).
fn branches(project: &Project, uats_joined: bool, cut: &[String]) -> Vec<[Terminal; 2]> {
    let kind = |id: &str| {
        project
            .nodes
            .iter()
            .find(|n| n.id == id)
            .map(|n| &n.component)
    };
    let terminal = |end: &PortRef| {
        let port = match kind(&end.node) {
            Some(Component::Bus(_)) => String::new(),
            _ => end.port.clone(),
        };
        (end.node.clone(), port)
    };
    let mut joined: Vec<[Terminal; 2]> = (project.edges.iter())
        .filter(|edge| edge.kind == EdgeKind::Power)
        .map(|edge| [terminal(&edge.from), terminal(&edge.to)])
        .collect();
    for node in (project.nodes.iter()).filter(|node| !cut.contains(&node.id)) {
        let conducts =
            |role: Option<TransformerRole>| role != Some(TransformerRole::Uat) || uats_joined;
        let ports: &[&str] = match &node.component {
            Component::Line(_) | Component::Ct(_) => &["a", "b"],
            Component::Breaker(breaker) if !breaker.normally_open => &["a", "b"],
            Component::Transformer2W(transformer) if conducts(transformer.role) => &["hv", "lv"],
            Component::Transformer3W(transformer) if conducts(transformer.role) => {
                &["w1", "w2", "w3"]
            }
            _ => &[],
        };
        for pair in ports.windows(2) {
            joined.push([
                (node.id.clone(), pair[0].to_string()),
                (node.id.clone(), pair[1].to_string()),
            ]);
        }
    }
    joined
}

/// The terminals of the grid symbols.
fn grid_terminals(project: &Project) -> BTreeSet<Terminal> {
    (project.nodes.iter())
        .filter(|n| matches!(n.component, Component::Grid(_)))
        .map(|n| (n.id.clone(), "t".to_string()))
        .collect()
}

/// Every terminal that the branches connect to one of `start`.
fn reached_from(joined: &[[Terminal; 2]], start: BTreeSet<Terminal>) -> BTreeSet<Terminal> {
    let mut reached = start;
    loop {
        let before = reached.len();
        for [a, b] in joined {
            if reached.contains(a) || reached.contains(b) {
                reached.insert(a.clone());
                reached.insert(b.clone());
            }
        }
        if reached.len() == before {
            return reached;
        }
    }
}

/// The part behind a cut (architecture 5.3), read from the project: with
/// the devices of the cut removed from the study network, the terminals
/// that are connected to a terminal of a cut device and reach no grid
/// symbol. `None` where the cut does not split: every terminal of the cut
/// devices reaches a grid symbol, or none does (the CTs on the neutral lead
/// of a unit, which measure that unit alone by architecture 5.2, are of
/// the second kind).
fn part_behind(project: &Project, cut: &[String]) -> Option<BTreeSet<Terminal>> {
    let joined = branches(project, false, cut);
    let toward_grid = reached_from(&joined, grid_terminals(project));
    let ends: Vec<Terminal> = (cut.iter())
        .flat_map(|id| ["a", "b"].map(|port| (id.clone(), port.to_string())))
        .collect();
    let away: BTreeSet<Terminal> = (ends.iter())
        .filter(|end| !toward_grid.contains(*end))
        .cloned()
        .collect();
    if away.is_empty() || away.len() == ends.len() {
        return None;
    }
    Some(reached_from(&joined, away))
}

/// The connectivity pass of architecture 5.4, item 2, read from the
/// project (the branches of architecture 3.1): the generating units that
/// reach no grid symbol also with the UATs joined, and those that reach one
/// only with the UATs joined; each in file order.
fn unplaced_units(project: &Project) -> (Vec<String>, Vec<String>) {
    let connected = |uats_joined: bool| -> BTreeSet<String> {
        let joined = branches(project, uats_joined, &[]);
        (reached_from(&joined, grid_terminals(project)).into_iter())
            .filter(|(_, port)| port == "t")
            .map(|(node, _)| node)
            .collect()
    };
    let (study, with_uats) = (connected(false), connected(true));
    let units = project.nodes.iter().filter(|n| {
        matches!(
            n.component,
            Component::SyncGenerator(_) | Component::AsyncResource(_)
        )
    });
    let mut cut_off = Vec::new();
    let mut behind_uat = Vec::new();
    for unit in units {
        if !with_uats.contains(&unit.id) {
            cut_off.push(unit.id.clone());
        } else if !study.contains(&unit.id) {
            behind_uat.push(unit.id.clone());
        }
    }
    (cut_off, behind_uat)
}

/// The neutral-side CTs of the project (architecture 5.2, item 2): the CTs
/// of the neutral chain of a generating unit, where that chain holds
/// nothing but port `n` of the unit and primary terminals of CTs.
fn neutral_side_cts(project: &Project) -> BTreeSet<String> {
    let is_ct = |id: &str| {
        (project.nodes.iter()).any(|n| n.id == id && matches!(n.component, Component::Ct(_)))
    };
    let mut found = BTreeSet::new();
    for unit in project.nodes.iter().filter(|n| {
        matches!(
            n.component,
            Component::SyncGenerator(_) | Component::AsyncResource(_)
        )
    }) {
        // The terminals of the chain: what the power edges join to port
        // `n`, and from a primary terminal of a CT its other one.
        let mut chain = vec![(unit.id.clone(), "n".to_string())];
        let mut next = 0;
        while next < chain.len() {
            let (node, port) = chain[next].clone();
            next += 1;
            let mut joined = Vec::new();
            for edge in (project.edges.iter()).filter(|edge| edge.kind == EdgeKind::Power) {
                for (here, there) in [(&edge.from, &edge.to), (&edge.to, &edge.from)] {
                    if here.node == node && here.port == port {
                        joined.push((there.node.clone(), there.port.clone()));
                    }
                }
            }
            if is_ct(&node) && (port == "a" || port == "b") {
                let other = if port == "a" { "b" } else { "a" };
                joined.push((node.clone(), other.to_string()));
            }
            for terminal in joined {
                if !chain.contains(&terminal) {
                    chain.push(terminal);
                }
            }
        }
        let cts_alone = chain.iter().all(|(node, port)| {
            (*node == unit.id && port == "n") || (is_ct(node) && (port == "a" || port == "b"))
        });
        if cts_alone {
            found.extend(
                (chain.iter())
                    .filter(|(node, _)| is_ct(node))
                    .map(|(node, _)| node.clone()),
            );
        }
    }
    found
}

/// The keys of `ElementResult.basis` of an enabled element against the
/// rules that say on which elements an entry is listed: the column "Listed
/// on every element" of the register (architecture 22.1), the table of the
/// elements a choice affected (22.2), the table of the elements that use an
/// input (22.3) and rules 8 and 9 of section 22. The conditions are written
/// here from those tables. Nothing is taken from the expected blocks but
/// what the conditions read: the options that are calculated, the status,
/// the row of section 6, the units and the UATs. What the project itself
/// decides is read from the project: the relay type, the preset and the
/// curve, the tolerances and conversions entered, the simulation results,
/// the CTs wired to the inputs of the element and whether one of them is a
/// neutral-side CT (`neutral_side_cts`).
///
/// A condition is held in both directions where the expectation states all
/// that it reads. Three limits follow from the fixtures and the missing
/// derivation:
///
/// - A fixture of the older form states the options its case is about, not
///   every option of the cell. An entry that rests on a calculated option is
///   then required for the options that are stated (forward), and refused
///   only where the stated options are the whole cell, where an applied
///   override names the one option that decides, or where nothing is
///   calculated (`NotSupported`).
/// - What needs the part behind the CTs (a load, a reactive device, a
///   transformer of the ratio chain) is held against the project as a whole:
///   the entry is refused where the project holds no such equipment.
/// - An entry that an applied override replaced is not listed (section 22,
///   rule 9): the generation, the voltage and what belongs to them where the
///   override enters the criterion and the voltage.
fn check_basis_keys(
    catalog: &Catalog,
    project: &Project,
    record: &[crate::result::BasisEntry],
    stated: &StatedElement,
) {
    use crate::result::{FunctionCode as F, LocationClass, SplitOutcome, Status, VoltageKind};
    use Application as A;
    let StatedElement {
        at,
        element,
        owner,
        expectation,
        basis,
        status,
        tool_status,
        rule,
        application,
        applied,
        claimed,
    } = *stated;
    let listed = |key: &str| basis.iter().any(|listed| listed == key);
    // The key of a register entry; the id must be one of the register.
    let entry = |id: &str| {
        assert!(
            catalog.assumptions.iter().any(|entry| entry.id == id),
            "{at}: {id} is no entry of the register"
        );
        format!("assumption:{id}")
    };
    let input = |id: &str| {
        assert!(
            catalog.basis_inputs.iter().any(|input| input.id == id),
            "{at}: {id} is no input of the list of architecture 22.3"
        );
        format!("input:{id}")
    };
    let choice_state = |id: &str| {
        let key = format!("choice:{id}");
        (record.iter())
            .find(|entry| entry.key == key)
            .map(|entry| entry.state.clone())
            .unwrap_or_else(|| panic!("{at}: the record has no entry {key}"))
    };
    // Both directions of a condition that the expectation states in full.
    let exactly = |key: &str, condition: bool, when: &str| {
        assert_eq!(
            listed(key),
            condition,
            "{at}: {key} is listed on an element {when}, and on no other (architecture 22.1 to 22.3)"
        );
    };
    let required = |key: &str, condition: bool, when: &str| {
        assert!(
            !condition || listed(key),
            "{at}: {key} is not listed, and it is listed on an element {when} (architecture 22.1 to 22.3)"
        );
    };
    let refused = |key: &str, condition: bool, why: &str| {
        assert!(
            !(condition && listed(key)),
            "{at}: {key} is listed, and {why} (architecture 22.1 to 22.3)"
        );
    };

    let relay_type = relay_type(element);
    let distance = relay_type == F::Distance;
    let options = expectation.get("options").and_then(Value::as_object);
    // The calculated options that are stated, each option of a pair by
    // itself.
    let available: Vec<&str> = (options.into_iter().flatten())
        .filter(|(_, outcome)| outcome["availability"] == json!("available"))
        .flat_map(|(option, _)| option.split('+'))
        .collect();
    let named = applied.and_then(|entered| entered.option.as_deref());
    // Whether the stated options are all the options that are evaluated.
    let complete = match (options, application) {
        (Some(options), Some(application)) => {
            let stated: BTreeSet<&str> = (options.keys())
                .flat_map(|option| option.split('+'))
                .collect();
            match named {
                Some(named) => stated.contains(named),
                None => {
                    let cell = cell_options(catalog, application, relay_type);
                    !cell.is_empty() && cell.iter().all(|option| stated.contains(option))
                }
            }
        }
        _ => false,
    };
    // Nothing is calculated for an arrangement that is not supported
    // (architecture 16.3, rule 3), by the element or by the run without
    // its override whose parts the result holds.
    let nothing_calculated = status == Some(Status::NotSupported)
        || (applied.is_none() && tool_status == Some(Status::NotSupported));
    let decided = complete || nothing_calculated;
    let voltage_entered = applied.is_some_and(|entered| entered.voltage_kv.is_some());
    let load_entered = applied.is_some_and(|entered| entered.load.is_some());
    let calculated_voltage = |option: &str| {
        catalog.options.iter().any(|info| {
            info.id == option
                && matches!(
                    info.voltage_kind,
                    VoltageKind::CalculatedTwoWinding | VoltageKind::CalculatedThreeWinding
                )
        })
    };
    let any = |test: &dyn Fn(&str) -> bool| available.iter().any(|option| test(option));

    // 1. The entries that rest on a calculated option.
    let by_option: [(&str, bool, &str); 11] = [
        (
            "strict-comparison",
            any(&|_| true),
            "with at least one calculated option",
        ),
        (
            "time-delay-not-credited",
            any(&|_| true),
            "with at least one calculated option",
        ),
        (
            "setting-compared-as-set",
            any(&|option| option != "5b"),
            "with a calculated option other than Option 5b",
        ),
        (
            "limit-from-criterion-and-voltage",
            any(&|option| !["3", "5b", "6", "13a", "13b"].contains(&option)),
            "with a calculated option other than Options 3, 5b, 6, 13a and 13b",
        ),
        (
            "nominal-voltage-is-system-nominal",
            !voltage_entered && any(&|option| !["13a", "13b"].contains(&option)),
            "with a calculated option other than Options 13a and 13b whose voltage no override enters",
        ),
        (
            "in-service-units-at-full-criterion",
            any(&|option| {
                !["3", "6", "13a", "13b"].contains(&option)
                    && (!load_entered || (calculated_voltage(option) && !voltage_entered))
            }),
            "with a calculated option whose criterion or calculated voltage is formed from the units in service",
        ),
        (
            "calculated-voltage-per-unit-convention",
            !voltage_entered && any(&calculated_voltage),
            "with an option whose voltage is calculated",
        ),
        (
            "calculated-voltage-flow-of-the-zone",
            !voltage_entered && any(&calculated_voltage),
            "with an option whose voltage is calculated",
        ),
        (
            "distance-tested-along-load-ray",
            distance && any(&|_| true),
            "of type 21 with at least one calculated option",
        ),
        (
            "option-5b-test-at-tolerance-limits",
            any(&|option| option == "5b"),
            "with a calculated Option 5b",
        ),
        (
            "capability-in-multiples-of-basis-current",
            any(&|option| option == "5b"),
            "with a calculated Option 5b",
        ),
    ];
    for (id, follows, when) in by_option {
        let key = entry(id);
        required(&key, follows, when);
        refused(
            &key,
            decided && !follows,
            &format!("it is listed on an element {when}; the expectation states no such option"),
        );
    }

    // The entries and the inputs that rest on a calculated option of one
    // kind: an asynchronous criterion, a simulation result, the measured
    // current of a UAT, the capability curves (architecture 22.1 and the
    // table of the elements that use an input, 22.3).
    let simulated = |option: &str| {
        (catalog.options.iter())
            .any(|info| info.id == option && info.voltage_kind == VoltageKind::Simulated)
    };
    let asynchronous = matches!(
        application,
        Some(
            Application::AsyncGenerator
                | Application::GsuAsync
                | Application::GsuHybrid
                | Application::InterconnectionAsync
                | Application::InterconnectionHybrid
        )
    );
    let of_resources = ["4", "5a", "10", "11", "12", "17", "18", "19"];
    let unbound = (element.simulations.iter()).filter(|result| result.configuration_id.is_none());
    let every_result_unbound =
        !element.simulations.is_empty() && unbound.clone().count() == element.simulations.len();
    let by_kind: [(String, bool, bool, &str); 5] = [
        (
            entry("asynchronous-criterion-at-rated-power-factor"),
            !load_entered && asynchronous && any(&|option| of_resources.contains(&option)),
            true,
            "with an asynchronous resource among the units of the criterion of a calculated option",
        ),
        (
            entry("simulation-at-real-power-basis"),
            !load_entered && any(&simulated),
            true,
            "with an option calculated from a simulation result, which is compared with the Real Power basis",
        ),
        (
            entry("uat-measurement-at-real-power-basis"),
            any(&|option| option == "13b"),
            // The measurement is compared also where it is found not
            // usable and Option 13b is not calculated.
            false,
            "with a calculated Option 13b, whose measurement is compared with the Real Power basis",
        ),
        (
            input("capability-curve-interpolation"),
            any(&|option| option == "5b"),
            true,
            "with a calculated Option 5b, whose test reads the capability curves",
        ),
        (
            input("simulation-bounds-every-configuration"),
            !load_entered && every_result_unbound && any(&simulated),
            // A result without a configuration beside results that name
            // one is used where a configuration has no result of its own.
            unbound.count() == 0 || !any(&simulated),
            "whose simulation results name no configuration, with an option calculated from them",
        ),
    ];
    for (key, follows, only_there, when) in by_kind {
        required(&key, follows, when);
        refused(
            &key,
            decided && only_there && !follows,
            &format!("it is listed on an element {when}; the expectation states no such option"),
        );
    }
    refused(
        &entry("uat-measurement-at-real-power-basis"),
        !project.nodes.iter().any(|n| match &n.component {
            Component::Transformer2W(transformer) => transformer.uat_measurement.is_some(),
            Component::Transformer3W(transformer) => transformer.uat_measurement.is_some(),
            _ => false,
        }),
        "no transformer of the project holds a measurement",
    );

    // 2. The cut and the configurations.
    let cut = entry("switching-state-as-drawn");
    let derived = [
        "split",
        "applicationRule",
        "locationClass",
        "unitsBehind",
        "application",
    ]
    .iter()
    .any(|key| expectation.get(key).is_some())
        || !available.is_empty();
    required(&cut, derived, "whose cut is made");
    let role_of = |node: &Node| match &node.component {
        Component::Transformer2W(transformer) => transformer.role,
        Component::Transformer3W(transformer) => transformer.role,
        _ => None,
    };
    let holds_role = |role: TransformerRole| project.nodes.iter().any(|n| role_of(n) == Some(role));
    exactly(
        &entry("uat-is-a-load"),
        listed(&cut) && holds_role(TransformerRole::Uat),
        "whose cut is made, when the project holds a transformer of role uat",
    );
    exactly(
        &entry("most-restrictive-configuration-governs"),
        listed("configurations"),
        "that lists the entry configurations: at least one configuration is evaluated for it",
    );
    let per_configuration = (options.into_iter().flatten()).any(|(_, outcome)| {
        outcome["availability"] == json!("available")
            && (outcome.get("outcomes").is_some()
                || outcome.get("governingConfigurationId").is_some())
    });
    required(
        "configurations",
        per_configuration,
        "with an option evaluated per configuration",
    );
    // An option evaluated once is evaluated for no configuration: Options
    // 13a and 13b, and the option of an override that enters the criterion
    // and the voltage (architecture 7, items 12 and 17, and 9.4, item 5).
    let once = |option: &str| {
        ["13a", "13b"].contains(&option)
            || (load_entered && voltage_entered && Some(option) == named)
    };
    refused(
        "configurations",
        decided && available.iter().all(|option| once(option)),
        "no option of the element is evaluated for a configuration",
    );

    // 3. What the place of the element gives.
    let code = expectation.get("statusCode").and_then(Value::as_str);
    if element.element_override.is_none() {
        exactly(
            &entry("outside-table-1-by-direction"),
            (code == Some("directional-toward-generation") && !distance)
                || code == Some("directional-away-from-uat"),
            "of a type other than 21 with the code directional-toward-generation, or with the code directional-away-from-uat",
        );
    }
    let class = (expectation.get("locationClass"))
        .map(|class| parse::<LocationClass>(class, at))
        .or(match rule {
            Some(1) => Some(LocationClass::UatLowSide),
            Some(4) => Some(LocationClass::Uat),
            Some(5) => Some(LocationClass::NoGeneration),
            Some(6) => Some(LocationClass::Interconnection),
            Some(7..) => Some(LocationClass::GeneratorSide),
            _ => None,
        });
    let oriented = distance
        && matches!(
            element.direction,
            Direction::TowardGeneration | Direction::NonDirectional
        );
    let orientation = entry("distance-orientation-tested");
    refused(
        &orientation,
        !oriented,
        "the element is no 21 directed toward the generation or without a direction",
    );
    if let Some(class) = class {
        exactly(
            &orientation,
            oriented
                && matches!(
                    class,
                    LocationClass::GeneratorSide | LocationClass::Interconnection
                ),
            "of type 21 and class generatorSide or interconnection whose direction is towardGeneration or nonDirectional",
        );
    }
    let units_of = |key: &str| expectation.get(key).map(strings);
    let resource = |id: &str| {
        (project.nodes.iter())
            .any(|n| n.id == id && matches!(n.component, Component::AsyncResource(_)))
    };
    if let Some(relevant) = units_of("relevantUnits") {
        let resources = relevant.iter().filter(|unit| resource(unit)).count();
        exactly(
            &entry("larger-of-nameplate-and-reported-mva"),
            resources > 0,
            "with an asynchronous resource among its relevant units",
        );
        exactly(
            &entry("asynchronous-resources-in-service-together"),
            resources >= 2,
            "whose relevant units hold two or more resource symbols",
        );
    }
    let behind = units_of("unitsBehind");
    let zone = units_of("zoneUnitIds");
    let away = entry("hybrid-sum-away-from-gsu");
    match (rule, &behind, &zone) {
        (Some(7), Some(behind), Some(zone)) => exactly(
            &away,
            behind.len() < zone.len(),
            "that row 7 decides with B smaller than Z",
        ),
        (Some(7), _, _) => {}
        _ => refused(
            &away,
            true,
            "row 7 of section 6 does not decide the element",
        ),
    }
    // The role uat is on record on the elements it decides (architecture
    // 4.2 and 22.3).
    if let Some(class) = expectation.get("locationClass") {
        exactly(
            &input("transformer-role-uat"),
            class == "uat",
            "of the location class uat",
        );
    }
    // The role other is on record on the elements with a winding of such
    // a transformer in their part behind (architecture 22.3).
    if let Some(part) = units_of("cutDeviceIds").and_then(|cut| part_behind(project, &cut)) {
        let other_behind = project.nodes.iter().any(|n| {
            transformer_role(n) == Some(TransformerRole::Other)
                && part.iter().any(|(node, _)| *node == n.id)
        });
        exactly(
            &input("transformer-role-other"),
            other_behind,
            "with a winding of a transformer of role other in its part behind",
        );
    }
    // The voltage of the synchronous option in a configuration without a
    // synchronous unit (register entry
    // `hybrid-voltage-of-synchronous-option`).
    let hybrid_voltage = entry("hybrid-voltage-of-synchronous-option");
    let hybrid = matches!(application, Some(A::GsuHybrid | A::InterconnectionHybrid));
    let synchronous = |id: &str| {
        (project.nodes.iter())
            .any(|n| n.id == id && matches!(n.component, Component::SyncGenerator(_)))
    };
    let stated_configurations = expectation.get("configurations").and_then(Value::as_array);
    if let (Some(configurations), Some(behind)) = (stated_configurations, &behind) {
        let without_synchronous = configurations.iter().any(|configuration| {
            !strings(&configuration["inService"])
                .iter()
                .any(|unit| behind.contains(unit) && synchronous(unit))
        });
        if hybrid && !available.is_empty() && !voltage_entered {
            exactly(
                &hybrid_voltage,
                without_synchronous,
                "under a hybrid application for which a configuration with no synchronous unit of the criterion in service is evaluated",
            );
        }
    }
    refused(
        &hybrid_voltage,
        application.is_some() && !hybrid,
        "the application of the element is not hybrid",
    );
    let uats = units_of("uats");
    if let Some(uats) = &uats {
        exactly(
            &entry("uat-limits-summed"),
            application == Some(A::Uat) && uats.len() >= 2,
            "under the application uat with two or more UATs of the element",
        );
    }
    let trip_unit = matches!(owner.component, Component::Breaker(_));
    let in_column = entry("trip-units-in-overcurrent-column");
    required(
        &in_column,
        trip_unit && options.is_some_and(|options| !options.is_empty()),
        "of a trip unit whose evaluated cell holds at least one option",
    );
    refused(
        &in_column,
        !trip_unit,
        "the element is no element of a trip unit",
    );
    // The table of the rows written for another relay type (architecture
    // 9.2).
    let interconnection = matches!(
        application,
        Some(A::InterconnectionSync | A::InterconnectionAsync | A::InterconnectionHybrid)
    );
    let at_gsu = matches!(application, Some(A::GsuSync | A::GsuAsync | A::GsuHybrid));
    let at_unit = matches!(application, Some(A::SyncGenerator | A::AsyncGenerator));
    let other_type = match relay_type {
        F::DirectionalTimeOvercurrent => at_unit || application == Some(A::Uat),
        F::DirectionalInstantaneous => at_unit || application == Some(A::Uat) || interconnection,
        F::VoltageRestrained => at_gsu || application == Some(A::Uat) || interconnection,
        F::VoltageControlled => at_gsu,
        F::TripUnitLongTime | F::TripUnitShortTime | F::TripUnitInstantaneous => interconnection,
        F::Instantaneous => interconnection,
        _ => false,
    };
    let nearest = entry("row-of-nearest-relay-type");
    required(
        &nearest,
        other_type && !available.is_empty(),
        "whose evaluated cell is a row written for another relay type",
    );
    refused(
        &nearest,
        !other_type,
        "the cell of its application and relay type is no row written for another relay type",
    );

    // 4. The settings, the ratios and the curve.
    let relay = match &owner.component {
        Component::Relay(relay) => Some(relay),
        _ => None,
    };
    // The current inputs of the element: those it names, or the one
    // current input of its relay.
    let current_inputs: Vec<&RelayInput> = relay.map_or(Vec::new(), |relay| {
        let current: Vec<&RelayInput> = (relay.inputs.iter())
            .filter(|input| matches!(input.config, InputConfig::Current(_)))
            .collect();
        if element.current_inputs.is_empty() && current.len() == 1 {
            current
        } else {
            (current.into_iter())
                .filter(|input| element.current_inputs.contains(&input.id))
                .collect()
        }
    });
    // The installed CTs of the element, and whether one of them is a
    // neutral-side CT of a generating unit (architecture 5.2, item 2).
    let neutral_side = neutral_side_cts(project);
    let on_neutral = project.edges.iter().any(|edge| {
        edge.kind == EdgeKind::Signal
            && edge.to.node == owner.id
            && current_inputs.iter().any(|input| input.id == edge.to.port)
            && neutral_side.contains(&edge.from.node)
    });
    exactly(
        &entry("neutral-side-ct-measures-its-unit"),
        on_neutral && listed(&cut),
        "whose cut is made and holds a neutral-side CT",
    );
    let written = serde_json::to_value(&element.function).unwrap();
    let not_rated = current_inputs.iter().any(|input| {
        matches!(&input.config, InputConfig::Current(config) if config.rated_current_a.is_none())
    });
    exactly(
        &entry("ct-rating-multiple-of-programmed-secondary"),
        written["unit"] == json!("multipleOfCtRating") && not_rated,
        "with a setting in the unit multipleOfCtRating on an input whose ratedCurrentA is not entered",
    );
    // The installed CTs of the element: those wired to its inputs.
    let delta = project.edges.iter().any(|edge| {
        edge.kind == EdgeKind::Signal
            && edge.to.node == owner.id
            && current_inputs.iter().any(|input| input.id == edge.to.port)
            && project.nodes.iter().any(|n| {
                n.id == edge.from.node
                    && matches!(&n.component, Component::Ct(ct) if ct.connection == Some(CtConnection::Delta))
            })
    });
    let phase_overcurrent = matches!(
        relay_type,
        F::Instantaneous
            | F::TimeOvercurrent
            | F::DirectionalInstantaneous
            | F::DirectionalTimeOvercurrent
    );
    exactly(
        &entry("delta-ct-overcurrent-by-sqrt3"),
        phase_overcurrent && delta,
        "of type 50, 51 or 67 whose installed CTs are delta-connected",
    );
    refused(
        &input("delta-ct-conversion"),
        element.delta_ct_conversion.is_none() || !delta,
        "the element enters no conversion, or its installed CTs are not delta-connected",
    );
    exactly(
        &input("installed-ratio-source"),
        listed(&entry("installed-ratios-used")),
        "that uses a mismatched ratio: the entry installed-ratios-used is listed with the stated source of that ratio",
    );
    let curve = match &element.function {
        ElementFunction::Overcurrent(settings) => settings.curve.as_ref(),
        ElementFunction::VoltageRestrained(settings) => settings.curve.as_ref(),
        ElementFunction::VoltageControlled(settings) => settings.curve.as_ref(),
        ElementFunction::Distance(_) => None,
    };
    let family = curve.map(|curve| serde_json::to_value(curve.family).unwrap());
    let family = family.as_ref().and_then(Value::as_str).unwrap_or_default();
    let manufacturer = ["selU", "geIac", "geAnsi"]
        .iter()
        .any(|prefix| family.starts_with(prefix));
    let check_made = |exclusions: &[ExclusionId]| {
        claimed.is_some_and(|claimed| exclusions.contains(&claimed))
            && expectation.get("exclusion").is_some_and(|exclusion| {
                ["verified", "failed"].contains(&exclusion["check"].as_str().unwrap_or_default())
            })
    };
    let option_5b = available.contains(&"5b");
    let preset = relay.is_some_and(|relay| !relay.preset.trim().is_empty());
    let constants = entry("manufacturer-curve-constants");
    required(&constants, preset, "of a relay whose preset is entered");
    required(
        &constants,
        manufacturer && (option_5b || check_made(&[ExclusionId::E6, ExclusionId::E7])),
        "whose test of Option 5b or check of Exclusion 6 or 7 read a curve of a manufacturer's family",
    );
    refused(
        &constants,
        !preset && !manufacturer,
        "its relay has no preset and its curve is of no manufacturer's family",
    );
    let custom = entry("custom-curve-not-slower-than-points");
    required(
        &custom,
        family == "custom" && (option_5b || check_made(&[ExclusionId::E7])),
        "whose test of Option 5b or check of Exclusion 7 read a curve of family custom",
    );
    refused(
        &custom,
        family != "custom",
        "its curve is not of family custom",
    );

    // 5. The exclusions.
    exactly(
        &entry("exclusions-claimed-not-verified"),
        status == Some(Status::Excluded)
            && claimed.is_some_and(|claimed| {
                [
                    ExclusionId::E1,
                    ExclusionId::E2,
                    ExclusionId::E4,
                    ExclusionId::E5,
                    ExclusionId::E8,
                ]
                .contains(&claimed)
            }),
        "that is Excluded under Exclusion 1, 2, 4, 5 or 8",
    );
    for (exclusion, id) in [
        (ExclusionId::E3, "exclusion-3-check"),
        (ExclusionId::E6, "exclusion-6-check"),
        (ExclusionId::E7, "exclusion-7-check"),
    ] {
        let key = entry(id);
        if claimed != Some(exclusion) {
            refused(&key, true, "the element does not claim that exclusion");
        } else if expectation.get("exclusion").is_some() {
            exactly(
                &key,
                check_made(&[exclusion]),
                "that claims the exclusion and whose check was made",
            );
        }
    }

    // 6. The equipment the entry speaks of is in the project.
    let holds =
        |test: &dyn Fn(&Component) -> bool| project.nodes.iter().any(|n| test(&n.component));
    let transformer_ltc = |component: &Component| match component {
        Component::Transformer2W(transformer) => Some(transformer.ltc.is_some()),
        Component::Transformer3W(transformer) => Some(transformer.ltc.is_some()),
        _ => None,
    };
    let z_only = |component: &Component, typical: bool| {
        let entries: Vec<&ImpedanceEntry> = match component {
            Component::Transformer2W(transformer) => vec![&transformer.impedance.entry],
            Component::Transformer3W(transformer) => vec![
                &transformer.z12.entry,
                &transformer.z13.entry,
                &transformer.z23.entry,
            ],
            _ => Vec::new(),
        };
        entries.iter().any(|entry| match entry {
            ImpedanceEntry::ZOnly { resistance, .. } => {
                !typical || matches!(resistance, Some(ResistanceAssumption::TypicalXOverR { .. }))
            }
            _ => false,
        })
    };
    let reactive_device = holds(&|c| matches!(c, Component::ReactiveDevice(_)));
    for (key, in_project, what) in [
        (
            entry("loads-not-subtracted"),
            holds(&|c| matches!(c, Component::Load(_))) || holds_role(TransformerRole::Uat),
            "a load or a transformer of role uat",
        ),
        (
            entry("reactive-devices-in-every-configuration"),
            reactive_device,
            "a reactive device",
        ),
        (
            entry("synchronous-condenser-as-static-device"),
            holds(
                &|c| matches!(c, Component::ReactiveDevice(device) if device.kind == ReactiveKind::SynchronousCondenser),
            ),
            "a synchronous condenser",
        ),
        (
            entry("ltc-at-lowest-voltage-end"),
            holds(&|c| transformer_ltc(c) == Some(true)),
            "a transformer with a load tap changer",
        ),
        (
            entry("no-ltc-unless-entered"),
            holds(&|c| transformer_ltc(c) == Some(false)),
            "a transformer without a load tap changer",
        ),
        (
            entry("three-winding-star-equivalent"),
            (project.nodes.iter()).any(|n| {
                matches!(n.component, Component::Transformer3W(_))
                    && matches!(
                        role_of(n),
                        Some(TransformerRole::Gsu | TransformerRole::Collector)
                    )
            }),
            "a three-winding transformer of role gsu or collector",
        ),
        (
            entry("typical-x-over-r-curve"),
            holds(&|c| z_only(c, true)),
            "an impedance entered as Z only with the typical X/R",
        ),
        (
            input("impedance-resistance"),
            holds(&|c| z_only(c, false)),
            "an impedance entered as Z only",
        ),
        (
            input("transformer-role-uat"),
            holds_role(TransformerRole::Uat),
            "a transformer of role uat",
        ),
        (
            input("transformer-role-other"),
            holds_role(TransformerRole::Other),
            "a transformer of role other",
        ),
        (
            input("simulation-bounds-every-configuration"),
            (element.simulations.iter()).any(|simulation| simulation.configuration_id.is_none()),
            "a simulation result of the element without a configuration",
        ),
    ] {
        refused(
            &key,
            !in_project,
            &format!("the project holds no such equipment or entry: {what}"),
        );
    }
    // The entries of the generation and of the voltage, and those of the
    // ratio chain, are replaced where an applied override enters the
    // criterion and the voltage (architecture 22, rule 9).
    if load_entered && voltage_entered {
        for id in [
            "loads-not-subtracted",
            "reactive-devices-in-every-configuration",
            "synchronous-condenser-as-static-device",
            "larger-of-nameplate-and-reported-mva",
            "asynchronous-criterion-at-rated-power-factor",
            "ratio-chain-through-every-transformer",
            "ltc-at-lowest-voltage-end",
            "no-ltc-unless-entered",
            "closed-form-calculated-voltage",
            "three-winding-star-equivalent",
            "typical-x-over-r-curve",
        ] {
            refused(
                &entry(id),
                true,
                "the override enters the criterion and the voltage, which take the place of the entry",
            );
        }
    }
    // A calculated voltage uses an impedance, and the closed form is the
    // method of a two-winding transformer.
    refused(
        &entry("closed-form-calculated-voltage"),
        decided && !listed(&entry("calculated-voltage-per-unit-convention")),
        "no option of the element has a calculated voltage",
    );
    refused(
        &input("impedance-resistance"),
        decided && !listed(&entry("calculated-voltage-per-unit-convention")),
        "no option of the element has a calculated voltage that could use the impedance",
    );
    // A unit of the relevant units, or of the UATs of the element, whose
    // elected Real Power or reported capability is entered (architecture
    // 22.3, table of the elements that use an input).
    let mut units = units_of("relevantUnits").unwrap_or_default();
    for uat in uats.iter().flatten() {
        if let Some(node) = project.nodes.iter().find(|n| n.id == *uat) {
            match &node.component {
                Component::Transformer2W(transformer) => {
                    units.extend(transformer.associated_units.iter().cloned())
                }
                Component::Transformer3W(transformer) => {
                    units.extend(transformer.associated_units.iter().cloned())
                }
                _ => {}
            }
        }
    }
    let entered_for = |test: &dyn Fn(&Component) -> bool| {
        (project.nodes.iter()).any(|n| units.contains(&n.id) && test(&n.component))
    };
    if expectation.get("relevantUnits").is_some() || uats.is_some() {
        exactly(
            &input("elected-mw"),
            entered_for(&|c| matches!(c, Component::SyncGenerator(unit) if unit.elected_mw.is_some())),
            "with a unit whose elected Real Power is entered among its relevant units or the associated units of its UATs",
        );
        exactly(
            &input("reported-mva"),
            entered_for(&|c| matches!(c, Component::AsyncResource(unit) if unit.reported_mva.is_some())),
            "with a resource whose reported capability is entered among its relevant units or the associated units of its UATs",
        );
    }
    required(
        &entry("simulation-place-of-the-relay"),
        !load_entered && any(&|option| ["14b", "15b", "16b"].contains(&option)),
        "with Option 14b, 15b or 16b calculated from a simulation result",
    );
    required(
        &entry("loads-not-subtracted"),
        !load_entered
            && !available.is_empty()
            && uats.as_ref().is_some_and(|uats| !uats.is_empty()),
        "with a transformer of role uat in its part behind and a calculated option",
    );
    refused(
        &entry("loads-not-subtracted"),
        decided && available.is_empty(),
        "no option of the element is calculated",
    );

    // 7. The choices (architecture 22.2, table of the elements a choice
    // affected).
    let split = (expectation.get("split")).map(|split| parse::<SplitOutcome>(split, at));
    let paths = "choice:parallel-export-paths";
    if listed(paths) {
        assert!(
            matches!(rule, None | Some(3 | 6))
                && split.is_none_or(|split| split == SplitOutcome::BothSidesReachGrid),
            "{at}: {paths} is listed on an element on one of several export paths: its cut does not split, and row 3 or row 6 of section 6 decides"
        );
        let state = choice_state("parallel-export-paths");
        match rule {
            Some(6) => assert_eq!(
                state, "allConnectedGeneration",
                "{at}: row 6 decides an element on one of several export paths under the option allConnectedGeneration"
            ),
            Some(3) => assert!(
                state == "notEvaluated"
                    && strings(&expectation["notSupported"])
                        .iter()
                        .any(|code| code == "parallel-paths"),
                "{at}: row 3 decides an element on one of several export paths under the option notEvaluated, with the reason parallel-paths"
            ),
            _ => {}
        }
    }
    required(
        paths,
        rule == Some(6) && split == Some(SplitOutcome::BothSidesReachGrid),
        "that row 6 decides although its cut does not split: it is on one of several export paths",
    );
    // The outcome of the cut is what makes the element one on several
    // export paths: it is stated with the choice.
    assert!(
        !listed(paths) || split.is_some(),
        "{at}: {paths} is listed, and the outcome of the cut is not stated (split; architecture 5.3)"
    );

    // What the drawing shows of the part behind the element (architecture
    // 5.3 and 5.4): the cut is that of the devices the expectation states,
    // otherwise of the CTs wired to the current inputs of the element.
    let cut_devices: Vec<String> = match expectation.get("cutDeviceIds") {
        Some(stated) => strings(stated),
        None => (project.edges.iter())
            .filter(|edge| {
                edge.kind == EdgeKind::Signal
                    && edge.to.node == owner.id
                    && current_inputs.iter().any(|input| input.id == edge.to.port)
            })
            .map(|edge| edge.from.node.clone())
            .collect(),
    };
    let part = Some(&cut_devices)
        .filter(|cut| !cut.is_empty())
        .and_then(|cut| part_behind(project, cut));
    let raised = expectation.get("diagnostics").map(strings);
    let raises = |code: &str| raised.iter().flatten().any(|raised| raised == code);
    let every_diagnostic = expectation.get("diagnosticsComplete") == Some(&json!(true));

    // `open-device-bounds-element` (architecture 5.4, item 3): a breaker
    // drawn open that is no device of the cut, with one terminal in the
    // part behind and the other outside it.
    if let Some(part) = &part {
        let on_boundary: Vec<&str> = (project.nodes.iter())
            .filter(|n| {
                matches!(&n.component, Component::Breaker(breaker) if breaker.normally_open)
                    && !cut_devices.contains(&n.id)
                    && (["a", "b"].iter())
                        .filter(|port| part.contains(&(n.id.clone(), port.to_string())))
                        .count()
                        == 1
            })
            .map(|n| n.id.as_str())
            .collect();
        let code = "open-device-bounds-element";
        assert!(
            on_boundary.is_empty() || !every_diagnostic || raises(code),
            "{at}: {code} is raised: {} is drawn open with one terminal in the part behind the element and the other outside it (architecture 5.4, item 3)",
            on_boundary.join(", ")
        );
        assert!(
            !on_boundary.is_empty() || !raises(code),
            "{at}: {code} is stated, and no breaker drawn open has one terminal in the part behind the element and the other outside it"
        );
    }

    // `ct-ratio-mismatch` (architecture 11.3, item 1): the ratio
    // programmed for a current input of the element differs from that of a
    // CT wired to it, by more than one part in a million of the larger.
    // The Warning stays on an element that is evaluated on the installed
    // ratio, and is stated on no element whose ratios are equal.
    let ratio = |primary: Option<f64>, secondary: Option<f64>| match (primary, secondary) {
        (Some(primary), Some(secondary)) if secondary > 0.0 => Some(primary / secondary),
        _ => None,
    };
    let mut ratios_known = true;
    let mut ct_mismatch = false;
    for input in &current_inputs {
        let InputConfig::Current(config) = &input.config else {
            continue;
        };
        let programmed = ratio(config.ct_primary_a, config.ct_secondary_a);
        let wired = (project.edges.iter())
            .filter(|edge| {
                edge.kind == EdgeKind::Signal
                    && edge.to.node == owner.id
                    && edge.to.port == input.id
            })
            .filter_map(|edge| project.nodes.iter().find(|n| n.id == edge.from.node));
        for node in wired {
            let Component::Ct(ct) = &node.component else {
                continue;
            };
            match (programmed, ratio(ct.primary_a, ct.secondary_a)) {
                (Some(programmed), Some(installed)) => {
                    ct_mismatch |=
                        (programmed - installed).abs() > 1e-6 * programmed.max(installed);
                }
                _ => ratios_known = false,
            }
        }
    }
    let verdict = matches!(status, Some(Status::Compliant | Status::NonCompliant));
    assert!(
        !(ct_mismatch && every_diagnostic && verdict) || raises("ct-ratio-mismatch"),
        "{at}: ct-ratio-mismatch is raised: the CT ratio programmed for an input of the element is not that of the CT wired to it (architecture 11.3)"
    );
    assert!(
        ct_mismatch || !ratios_known || !raises("ct-ratio-mismatch"),
        "{at}: ct-ratio-mismatch is stated, and the CT ratio programmed for every input of the element is that of the CT wired to it"
    );

    // `reactive-devices-with-synchronous` (architecture 22.2, table of the
    // elements a choice affected): an element with a reactive device in its
    // part behind and an evaluated configuration in which only synchronous
    // units are in service behind it. Where every unit behind is
    // synchronous, each of its configurations is one; with resources
    // behind as well it depends on the states that are evaluated, and the
    // key is then held only by the conditions below. The key is required
    // and refused where the drawing gives the part behind and no applied
    // override replaces the generation.
    let devices = "choice:reactive-devices-with-synchronous";
    let synchronous = |id: &String| {
        (project.nodes.iter())
            .any(|n| n.id == *id && matches!(n.component, Component::SyncGenerator(_)))
    };
    let device_behind = part.as_ref().map(|part| {
        project.nodes.iter().any(|n| {
            matches!(n.component, Component::ReactiveDevice(_))
                && part.iter().any(|(node, _)| *node == n.id)
        })
    });
    let synchronous_alone = (behind.as_ref())
        .is_some_and(|behind| !behind.is_empty() && behind.iter().all(synchronous));
    if applied.is_none() {
        required(
            devices,
            device_behind == Some(true) && synchronous_alone && listed("configurations"),
            "with a reactive device in its part behind and an evaluated configuration in which only synchronous units are in service behind it",
        );
        refused(
            devices,
            device_behind == Some(false),
            "no reactive device is in the part behind the element",
        );
    }
    if listed(devices) {
        assert!(
            reactive_device && listed("configurations"),
            "{at}: {devices} is listed on an element with a reactive device in its part behind and an evaluated configuration"
        );
        assert!(
            behind.as_ref().is_none_or(|behind| behind.iter().any(synchronous)),
            "{at}: {devices} is listed on an element with a configuration in which only synchronous units are in service behind it"
        );
        let state = choice_state("reactive-devices-with-synchronous");
        let only_synchronous = behind
            .as_ref()
            .is_some_and(|behind| behind.iter().all(synchronous));
        let in_criterion = entry("reactive-devices-in-every-configuration");
        let acted_on = (catalog.choices.iter())
            .find(|choice| choice.id.to_string() == "reactive-devices-with-synchronous")
            .is_some_and(|choice| any(&|option| choice.affects.iter().any(|o| o == option)));
        let info = "reactive-device-not-in-synchronous-criterion";
        match state.as_str() {
            // Left out: no criterion of an element with synchronous units
            // alone behind it includes the device, and the Info names it.
            "exclude" if only_synchronous => {
                refused(
                    &in_criterion,
                    true,
                    "under the option exclude the device is in no criterion of an element with only synchronous units behind it",
                );
                assert!(
                    raised.is_none() || raises(info),
                    "{at}: under the option exclude {info} names the devices that were left out (architecture 22.2, rule 5)"
                );
            }
            "addAt130Percent" => {
                required(
                    &in_criterion,
                    acted_on,
                    "with a calculated option whose criterion includes the device under the option addAt130Percent",
                );
                assert!(
                    !raises(info),
                    "{at}: {info} is raised under the option exclude alone"
                );
            }
            _ => {}
        }
    }
}

#[test]
fn case_fixtures_follow_the_contract() {
    // The check of the paths can fail.
    let written = json!({ "component": { "detc": null, "inputs": [{ "config": {} }] } });
    for (path, known) in [
        ("", true),
        ("component", true),
        ("component.detc", true),
        ("component.detc.inServiceKv", true),
        ("component.inputs[0].config", true),
        ("component.exportBasis", false),
        ("component.inputs[1].config", false),
        ("component.inputs[0].ratio", false),
        ("exportBasis", false),
    ] {
        assert_eq!(path_is_written(&written, path), known, "{path}");
    }
    // Below a value that is not entered the path must be one that a
    // project of the fixtures writes.
    let mut examples = BTreeSet::new();
    collect_paths(
        &json!({ "component": { "detc": { "inServiceKv": 1.0 }, "inputs": [{ "config": {} }] } }),
        "",
        &mut examples,
    );
    for (path, known) in [
        ("component.detc.inServiceKv", true),
        ("component.inputs[0].config", true),
        ("component.detc.tapKv", false),
        ("component.inputs[1].config", false),
    ] {
        assert_eq!(path_is_known(&written, path, &examples), known, "{path}");
    }

    assert_eq!(CASES.len(), 84);
    // The list and the directory are in step: a case file that the list
    // does not name would be read by no test.
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cases");
    let on_disk: BTreeSet<String> = (std::fs::read_dir(&directory).unwrap())
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    let listed: BTreeSet<String> = (CASES.iter())
        .map(|(name, _)| format!("{name}.json"))
        .collect();
    assert_eq!(on_disk, listed, "the case files and the list of the tests");
    let paths = written_paths();
    for (name, text) in CASES {
        let case: Value = serde_json::from_str(text).unwrap();
        check_case(name, &case, &paths);
    }
}

/// One element of a scope fixture as architecture 5, 6 and 9 give it: its
/// id, the row of the table of section 6 that decides its place, the
/// generating units behind its CTs in file order, the application of its
/// relay location, the options of its cell that are calculated and those
/// that lack an input.
type ScopeElement = (
    &'static str,
    u64,
    &'static [&'static str],
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

/// The elements of the scope fixtures, relay by relay. The table is
/// written from the drawings of the plants and from the rules, not from the
/// expected blocks: the units on the side of the CTs away from the grid and
/// the row of architecture 6 for the place of the CTs (a relay on the
/// neutral-side CTs of a unit, or with the unit alone behind it, row 8; a
/// relay that carries all that enters the GSU, row 9, 11 or, with both
/// types, 7; a feeder of resources, row 10; the feeder of a UAT, row 4; a
/// relay that reaches the grid without passing a GSU, row 6), the
/// cell of architecture 9.2 for the relay type, and an option that lacks an
/// input where no simulation (architecture 8.7), no measurement of the UAT
/// (9.5) or no tolerance (14) is entered. The simulations are entered in
/// `scope-a-single-unit` alone; the measurement of the UAT in (a), (d) and
/// (f).
#[rustfmt::skip]
const SCOPE_ELEMENTS: [(&str, &[ScopeElement]); 11] = [
    ("scope-a-single-unit", &[
        // Unit terminals: the unit alone behind the CTs (row 8).
        ("r-g1-21", 8, &["g1"], "syncGenerator", &["1a", "1b", "1c"], &[]),
        ("r-g1-51v", 8, &["g1"], "syncGenerator", &["2a", "2b", "2c"], &[]),
        // Low-voltage side of the GSU, the UAT tap behind it (row 9).
        ("r-gsu-l-21", 9, &["g1"], "gsuSync", &["7a", "7b", "7c"], &[]),
        ("r-gsu-l-51", 9, &["g1"], "gsuSync", &["8a", "8b", "8c"], &[]),
        ("r-gsu-l-67", 9, &["g1"], "gsuSync", &["9a", "9b", "9c"], &[]),
        // Feeder of the UAT (row 4).
        ("r-uat-50", 4, &[], "uat", &["13a", "13b"], &[]),
        ("r-uat-51", 4, &[], "uat", &["13a", "13b"], &[]),
        // High-voltage side of the GSU and both ends of the line (row 6).
        ("r-gsu-h-21", 6, &["g1"], "interconnectionSync", &["14a", "14b"], &[]),
        ("r-gsu-h-51", 6, &["g1"], "interconnectionSync", &["15a", "15b"], &[]),
        ("r-line-67", 6, &["g1"], "interconnectionSync", &["16a", "16b"], &[]),
        ("r-rem-21", 6, &["g1"], "interconnectionSync", &["14a", "14b"], &[]),
    ]),
    ("scope-b-1x1-shared-bus", &[
        // One unit of two behind the CTs (row 8); the CTG on neutral CTs.
        ("r-ctg-21", 8, &["ctg"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-ctg-51v", 8, &["ctg"], "syncGenerator", &["3"], &[]),
        ("r-stg-21", 8, &["stg"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-stg-51v", 8, &["stg"], "syncGenerator", &["2a", "2b"], &["2c"]),
        // Both units behind the CTs (row 9).
        ("r-gsu-l-21", 9, &["ctg", "stg"], "gsuSync", &["7a", "7b"], &["7c"]),
        ("r-gsu-l-51", 9, &["ctg", "stg"], "gsuSync", &["8a", "8b"], &["8c"]),
        ("r-uat-51", 4, &[], "uat", &["13a"], &["13b"]),
        ("r-gsu-h-51", 6, &["ctg", "stg"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-line-21", 6, &["ctg", "stg"], "interconnectionSync", &["14a"], &["14b"]),
        ("r-line-67", 6, &["ctg", "stg"], "interconnectionSync", &["16a"], &["16b"]),
    ]),
    ("scope-c-1x1-separate-gsu", &[
        ("r-ctg-21", 8, &["ctg"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-ctg-51v", 8, &["ctg"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-gsu1-l-51", 9, &["ctg"], "gsuSync", &["8a", "8b"], &["8c"]),
        ("r-gsu1-l-67", 9, &["ctg"], "gsuSync", &["9a", "9b"], &["9c"]),
        ("r-uat-51", 4, &[], "uat", &["13a"], &["13b"]),
        // The STG alone on its GSU (row 8): the 67 takes the rows of the
        // GSU (architecture 6, rule 2), the others keep the unit rows.
        ("r-stg-21", 8, &["stg"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-stg-51v", 8, &["stg"], "syncGenerator", &["3"], &[]),
        ("r-stg-67", 8, &["stg"], "gsuSync", &["9a", "9b"], &["9c"]),
        ("r-gsu1-h-51", 6, &["ctg"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-gsu2-h-51", 6, &["stg"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-line-21", 6, &["ctg", "stg"], "interconnectionSync", &["14a"], &["14b"]),
        ("r-line-67", 6, &["ctg", "stg"], "interconnectionSync", &["16a"], &["16b"]),
    ]),
    ("scope-d-common-hv-bus", &[
        ("r-g1-21", 8, &["g1"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-g1-51v", 8, &["g1"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-t1-l-51", 9, &["g1"], "gsuSync", &["8a", "8b"], &["8c"]),
        ("r-uat-50", 4, &[], "uat", &["13a", "13b"], &[]),
        ("r-uat-51", 4, &[], "uat", &["13a", "13b"], &[]),
        ("r-g2-21", 8, &["g2"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-g2-51v", 8, &["g2"], "syncGenerator", &["3"], &[]),
        ("r-g3-21", 8, &["g3"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-g3-51", 8, &["g3"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-t1-h-51", 6, &["g1"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-t2-h-51", 6, &["g2"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-t3-h-51", 6, &["g3"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-line-21", 6, &["g1", "g2", "g3"], "interconnectionSync", &["14a"], &["14b"]),
        ("r-line-67", 6, &["g1", "g2", "g3"], "interconnectionSync", &["16a"], &["16b"]),
    ]),
    ("scope-e-separate-interconnections", &[
        ("r-g1-21", 8, &["g1"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-g1-51v", 8, &["g1"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-gsu1-l-21", 9, &["g1"], "gsuSync", &["7a", "7b"], &["7c"]),
        ("r-gsu1-l-51", 9, &["g1"], "gsuSync", &["8a", "8b"], &["8c"]),
        ("r-uat1-51", 4, &[], "uat", &["13a"], &["13b"]),
        ("r-gsu1-h-51", 6, &["g1"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-l1-21", 6, &["g1"], "interconnectionSync", &["14a"], &["14b"]),
        ("r-l1-67", 6, &["g1"], "interconnectionSync", &["16a"], &["16b"]),
        ("r-g2-21", 8, &["g2"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-g2-51v", 8, &["g2"], "syncGenerator", &["3"], &[]),
        ("r-gsu2-h-51", 6, &["g2"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-l2-21", 6, &["g2"], "interconnectionSync", &["14a"], &["14b"]),
        ("r-l2-67", 6, &["g2"], "interconnectionSync", &["16a"], &["16b"]),
    ]),
    ("scope-f-2x1", &[
        ("r-ctg1-21", 8, &["ctg1"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-ctg1-51v", 8, &["ctg1"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-ctg2-21", 8, &["ctg2"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-ctg2-51v", 8, &["ctg2"], "syncGenerator", &["3"], &[]),
        ("r-stg-21", 8, &["stg"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-stg-51v", 8, &["stg"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-gsua-l-51", 9, &["ctg1", "ctg2"], "gsuSync", &["8a", "8b"], &["8c"]),
        ("r-gsua-l-67", 9, &["ctg1", "ctg2"], "gsuSync", &["9a", "9b"], &["9c"]),
        ("r-gsua-h-51", 6, &["ctg1", "ctg2"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-gsub-l-51", 9, &["stg"], "gsuSync", &["8a", "8b"], &["8c"]),
        ("r-gsub-h-51", 6, &["stg"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-tie-21", 6, &["ctg1", "ctg2", "stg"], "interconnectionSync", &["14a"], &["14b"]),
        ("r-tie-67", 6, &["ctg1", "ctg2", "stg"], "interconnectionSync", &["16a"], &["16b"]),
        ("r-uat-51", 4, &[], "uat", &["13a", "13b"], &[]),
    ]),
    ("scope-g-asynchronous-one-symbol", &[
        // With one symbol every relay on the generator side carries the
        // whole zone (row 11): no Option 5b.
        ("r-f-51", 11, &["wtg"], "gsuAsync", &["11"], &[]),
        ("r-mt-l-21", 11, &["wtg"], "gsuAsync", &["10"], &[]),
        ("r-mt-l-51", 11, &["wtg"], "gsuAsync", &["11"], &[]),
        ("r-mt-l-67", 11, &["wtg"], "gsuAsync", &["12"], &[]),
        ("r-mt-h-51", 6, &["wtg"], "interconnectionAsync", &["18"], &[]),
        ("r-line-21", 6, &["wtg"], "interconnectionAsync", &["17"], &[]),
        ("r-line-67", 6, &["wtg"], "interconnectionAsync", &["19"], &[]),
    ]),
    ("scope-g-asynchronous-by-feeder", &[
        // A feeder relay carries one symbol of three (row 10). Option 5b
        // needs the tolerances, which the 50 of feeder 3 does not have.
        ("r-f1-51", 10, &["wtg1"], "asyncGenerator", &["5a", "5b"], &[]),
        ("r-f1-51v", 10, &["wtg1"], "asyncGenerator", &["6"], &[]),
        ("r-f2-21", 10, &["wtg2"], "asyncGenerator", &["4"], &[]),
        ("r-f2-51", 10, &["wtg2"], "asyncGenerator", &["5a", "5b"], &[]),
        ("r-f3-50", 10, &["wtg3"], "asyncGenerator", &["5a"], &["5b"]),
        ("r-f3-51", 10, &["wtg3"], "asyncGenerator", &["5a", "5b"], &[]),
        ("r-mt-l-21", 11, &["wtg1", "wtg2", "wtg3"], "gsuAsync", &["10"], &[]),
        ("r-mt-l-51", 11, &["wtg1", "wtg2", "wtg3"], "gsuAsync", &["11"], &[]),
        ("r-mt-l-67", 11, &["wtg1", "wtg2", "wtg3"], "gsuAsync", &["12"], &[]),
        ("r-mt-h-51", 6, &["wtg1", "wtg2", "wtg3"], "interconnectionAsync", &["18"], &[]),
        ("r-line-21", 6, &["wtg1", "wtg2", "wtg3"], "interconnectionAsync", &["17"], &[]),
        ("r-line-67", 6, &["wtg1", "wtg2", "wtg3"], "interconnectionAsync", &["19"], &[]),
    ]),
    ("scope-h-hybrid-shared-bus", &[
        ("r-g1-21", 8, &["g1"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-g1-51v", 8, &["g1"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-bess-51", 10, &["bess"], "asyncGenerator", &["5a", "5b"], &[]),
        // Both types behind the CTs (row 7): the pairs.
        ("r-gsu-l-21", 7, &["g1", "bess"], "gsuHybrid", &["7a+10", "7b+10"], &["7c+10"]),
        ("r-gsu-l-51", 7, &["g1", "bess"], "gsuHybrid", &["8a+11", "8b+11"], &["8c+11"]),
        ("r-gsu-l-67", 7, &["g1", "bess"], "gsuHybrid", &["9a+12", "9b+12"], &["9c+12"]),
        ("r-uat-51", 4, &[], "uat", &["13a"], &["13b"]),
        ("r-gsu-h-51", 6, &["g1", "bess"], "interconnectionHybrid", &["15a+18"], &["15b+18"]),
        ("r-line-21", 6, &["g1", "bess"], "interconnectionHybrid", &["14a+17"], &["14b+17"]),
        ("r-line-67", 6, &["g1", "bess"], "interconnectionHybrid", &["16a+19"], &["16b+19"]),
    ]),
    ("scope-h-hybrid-separate-gsu", &[
        ("r-g1-21", 8, &["g1"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-g1-51v", 8, &["g1"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-gsu1-l-51", 9, &["g1"], "gsuSync", &["8a", "8b"], &["8c"]),
        ("r-uat-51", 4, &[], "uat", &["13a"], &["13b"]),
        ("r-gsu2-l-51", 11, &["pv"], "gsuAsync", &["11"], &[]),
        ("r-gsu2-l-67", 11, &["pv"], "gsuAsync", &["12"], &[]),
        // One type behind each transformer relay, both behind the line.
        ("r-gsu1-h-51", 6, &["g1"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-gsu2-h-51", 6, &["pv"], "interconnectionAsync", &["18"], &[]),
        ("r-line-21", 6, &["g1", "pv"], "interconnectionHybrid", &["14a+17"], &["14b+17"]),
        ("r-line-67", 6, &["g1", "pv"], "interconnectionHybrid", &["16a+19"], &["16b+19"]),
    ]),
    ("scope-three-winding-gsu-two-units", &[
        ("r-g1-21", 8, &["g1"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-g1-51v", 8, &["g1"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-g2-21", 8, &["g2"], "syncGenerator", &["1a", "1b"], &["1c"]),
        ("r-g2-51", 8, &["g2"], "syncGenerator", &["2a", "2b"], &["2c"]),
        ("r-g2-51v", 8, &["g2"], "syncGenerator", &["3"], &[]),
        // Between the bus of G1, with its UAT tap, and the winding of the
        // GSU: all that enters the winding (row 9).
        ("r-t-l1-21", 9, &["g1"], "gsuSync", &["7a", "7b"], &["7c"]),
        ("r-t-l1-51", 9, &["g1"], "gsuSync", &["8a", "8b"], &["8c"]),
        ("r-uat-51", 4, &[], "uat", &["13a"], &["13b"]),
        ("r-t-h-51", 6, &["g1", "g2"], "interconnectionSync", &["15a"], &["15b"]),
        ("r-line-21", 6, &["g1", "g2"], "interconnectionSync", &["14a"], &["14b"]),
        ("r-line-67", 6, &["g1", "g2"], "interconnectionSync", &["16a"], &["16b"]),
    ]),
];

/// The rows of the table of architecture 6 that the relay locations of each
/// scope fixture reach (architecture 1.3: relays at the generating units,
/// on either side of the GSU, on the high-voltage side of a UAT and on the
/// Elements that connect the GSU to the Transmission system). With one
/// symbol for the whole wind plant no relay carries less than the generator
/// zone, so that drawing has no row 10.
const SCOPE_ROWS: [(&str, &[u64]); 11] = [
    ("scope-a-single-unit", &[4, 6, 8, 9]),
    ("scope-b-1x1-shared-bus", &[4, 6, 8, 9]),
    ("scope-c-1x1-separate-gsu", &[4, 6, 8, 9]),
    ("scope-d-common-hv-bus", &[4, 6, 8, 9]),
    ("scope-e-separate-interconnections", &[4, 6, 8, 9]),
    ("scope-f-2x1", &[4, 6, 8, 9]),
    ("scope-g-asynchronous-one-symbol", &[6, 11]),
    ("scope-g-asynchronous-by-feeder", &[6, 10, 11]),
    ("scope-h-hybrid-shared-bus", &[4, 6, 7, 8, 10]),
    ("scope-h-hybrid-separate-gsu", &[4, 6, 8, 9, 11]),
    ("scope-three-winding-gsu-two-units", &[4, 6, 8, 9]),
];

/// Architecture 1.3, check of the scope: every supported arrangement is
/// evaluated as it is drawn. For every element of every scope fixture: the
/// project enters no override and no exclusion claim, the expected result
/// is a verdict with no "not supported" reason and no Error, and the row of
/// section 6, the units behind, the application and the options are those
/// of `SCOPE_ELEMENTS`, the whole cell of the application and the relay
/// type. Every fixture has relays at every location that section 1.3 names:
/// the rows of `SCOPE_ROWS`, among them an Element toward the Transmission
/// system (row 6) and a relay that carries what enters the GSU (row 7, 9 or
/// 11), and in every plant with a synchronous unit the feeder of a UAT (row
/// 4). The two plants of arrangement (g) have no UAT: the loss of the
/// station service of an asynchronous plant takes no generating unit out of
/// service (architecture 1.3 and 4.2).
#[test]
fn scope_arrangements_need_no_flag_and_no_override() {
    let catalog = catalog();
    assert_eq!(SCOPE_ELEMENTS.map(|(name, _)| name), SCOPE_CASES);
    let mut not_compliant = Vec::new();
    for (name, rows) in SCOPE_ELEMENTS {
        let case = stored_case(name);
        let project = parse_project(&case["project"].to_string()).unwrap();
        // The project: every element is enabled and is evaluated as it is
        // drawn, and nothing but the notice of this build is raised before
        // the calculation.
        let mut elements = std::collections::BTreeMap::new();
        for node in &project.nodes {
            for element in protective_elements(&node.component) {
                let at = format!("{name}, element {}", element.id);
                assert!(element.enabled, "{at}: not enabled");
                assert!(element.element_override.is_none(), "{at}: an override");
                assert!(element.exclusion.is_none(), "{at}: an exclusion claim");
                elements.insert(element.id.as_str(), element);
            }
        }
        for raised in &evaluate(&project).diagnostics {
            assert_eq!(
                raised.code,
                crate::catalog::DiagnosticCode::EngineNotImplemented,
                "{name}: {}",
                raised.message
            );
        }
        assert_eq!(case["expected"]["diagnostics"], json!([]), "{name}");

        // The table names every element of the plant and no other.
        let listed: Vec<&str> = rows.iter().map(|row| row.0).collect();
        assert_eq!(
            listed.iter().copied().collect::<BTreeSet<_>>(),
            elements.keys().copied().collect::<BTreeSet<_>>(),
            "{name}: the elements of the table and of the project"
        );
        assert_eq!(listed.len(), elements.len(), "{name}: an element twice");

        let mut reached = BTreeSet::new();
        for (id, row, behind, application, calculated, lacking) in rows {
            let at = format!("{name}, element {id}");
            let expectation = &case["expected"]["elements"][*id];
            // The place of the CTs as the drawing gives it.
            assert_eq!(
                expectation["applicationRule"],
                json!(row),
                "{at}: the row of section 6"
            );
            assert_eq!(
                expectation["unitsBehind"],
                json!(behind),
                "{at}: the units behind the CTs"
            );
            assert!(
                (project.nodes.iter())
                    .filter(|node| behind.contains(&node.id.as_str()))
                    .all(|node| {
                        matches!(
                            node.component,
                            Component::SyncGenerator(_) | Component::AsyncResource(_)
                        )
                    })
                    && (behind.iter())
                        .all(|unit| project.nodes.iter().any(|node| node.id == *unit)),
                "{at}: the units behind are generating units of the project"
            );
            reached.insert(*row);
            let status = expectation["status"].as_str().unwrap_or_default();
            assert!(
                ["compliant", "nonCompliant"].contains(&status),
                "{at}: the status {status} is no verdict"
            );
            if status != "compliant" {
                not_compliant.push((name, *id, expectation["statusCode"].clone()));
            }
            assert_eq!(expectation["notSupported"], json!([]), "{at}");
            assert!(expectation.get("overrideResult").is_none(), "{at}");
            for key in strings(&expectation["basis"]) {
                let kind = key.split(':').next().unwrap_or_default();
                assert!(
                    !["override", "elected", "exclusion"].contains(&kind),
                    "{at}: the basis key {key}"
                );
            }
            // Every diagnostic of the element is stated, and none is an
            // Error.
            assert_eq!(expectation["diagnosticsComplete"], json!(true), "{at}");
            for code in strings(&expectation["diagnostics"]) {
                let info = (catalog.diagnostics.iter())
                    .find(|info| json!(info.code) == json!(code))
                    .unwrap_or_else(|| panic!("{at}: diagnostic {code}"));
                assert_ne!(info.severity, Severity::Error, "{at}: the Error {code}");
            }

            assert_eq!(expectation["application"], json!(application), "{at}");
            let options = expectation["options"].as_object().unwrap();
            let with = |availability: &str| -> BTreeSet<&str> {
                (options.iter())
                    .filter(|(_, outcome)| outcome["availability"] == json!(availability))
                    .map(|(option, _)| option.as_str())
                    .collect()
            };
            let set =
                |options: &[&'static str]| -> BTreeSet<&str> { options.iter().copied().collect() };
            assert_eq!(with("available"), set(calculated), "{at}: calculated");
            assert_eq!(
                with("missingInputs"),
                set(lacking),
                "{at}: missing an input"
            );
            assert_eq!(options.len(), calculated.len() + lacking.len(), "{at}");
            // The two lists are the cell of the application and the relay
            // type (architecture 9.2), all of it.
            let application: Application = parse(&json!(application), &at);
            let relay_type = relay_type(elements[id]);
            let cell: BTreeSet<&str> = (catalog.derived_cells.iter())
                .filter(|cell| {
                    cell.application == application && cell.element_types.contains(&relay_type)
                })
                .flat_map(|cell| cell.options.iter().map(String::as_str))
                .collect();
            let stated: BTreeSet<&str> = options.keys().map(String::as_str).collect();
            assert_eq!(
                stated, cell,
                "{at}: the cell of {application:?}, {relay_type:?}"
            );
        }

        // Relays at every location named in architecture 1.3.
        let (_, locations) = (SCOPE_ROWS.iter())
            .find(|(fixture, _)| fixture == &name)
            .unwrap_or_else(|| panic!("{name}: no rows are stated for the fixture"));
        assert_eq!(
            reached,
            locations.iter().copied().collect::<BTreeSet<_>>(),
            "{name}: the rows of section 6 that the relay locations reach"
        );
        assert!(
            reached.contains(&6) && [7, 9, 11].iter().any(|row| reached.contains(row)),
            "{name}: a relay on an Element toward the Transmission system and one that carries what enters the GSU"
        );
        let synchronous = (case["project"]["nodes"].as_array().unwrap().iter())
            .any(|node| node["component"]["type"] == json!("syncGenerator"));
        assert_eq!(
            reached.contains(&4),
            synchronous,
            "{name}: a relay at a UAT in every plant with a synchronous unit, and in no plant of asynchronous resources alone (architecture 1.3)"
        );
        assert!(
            reached.contains(&8)
                || reached.contains(&10)
                || name == "scope-g-asynchronous-one-symbol",
            "{name}: a relay at a generating unit or on a feeder of resources"
        );

        // Nothing rests on the user's determination and nothing is left
        // without a verdict.
        let summary = &case["expected"]["summary"];
        assert_eq!(summary["total"], json!(rows.len()), "{name}");
        for count in [
            "compliantByOverride",
            "nonCompliantByOverride",
            "incomplete",
            "notSupported",
            "entityEvaluated",
            "excluded",
            "notApplicable",
            "notApplicableByStatement",
            "disabled",
        ] {
            assert_eq!(summary[count], json!(0), "{name}: {count}");
        }
    }
    // The fixtures are the starting templates of `example_projects()`: every
    // element is Compliant. A setting that meets no option and a programmed
    // ratio that is not the installed one are subjects of mechanism fixtures
    // (`m14-reach-set-in-the-wrong-configuration`, `m09-basis-record`).
    assert_eq!(not_compliant, Vec::<(&str, &str, Value)>::new());

    // The wind plant drawn with one symbol and drawn by feeder (architecture
    // 6, checks): the elements at the main transformer and on the line have
    // the same application and the same limits in both drawings.
    let one = stored_case("scope-g-asynchronous-one-symbol");
    let by_feeder = stored_case("scope-g-asynchronous-by-feeder");
    let mut compared = 0;
    for (id, in_one) in one["expected"]["elements"].as_object().unwrap() {
        if id.starts_with("r-f-") {
            continue;
        }
        assert!(!in_one["options"].as_object().unwrap().is_empty(), "{id}");
        let in_other = &by_feeder["expected"]["elements"][id];
        assert_eq!(in_one["application"], in_other["application"], "{id}");
        for (option, outcome) in in_one["options"].as_object().unwrap() {
            assert_eq!(
                outcome["availability"], in_other["options"][option]["availability"],
                "{id}, option {option}: availability in the two drawings"
            );
            if outcome["availability"] != json!("available") {
                continue;
            }
            for key in [
                "limit",
                "unit",
                "limitSecondary",
                "limitInSettingUnit",
                "met",
            ] {
                assert!(!outcome[key].is_null(), "{id}, option {option}: {key}");
                assert_eq!(
                    outcome[key], in_other["options"][option][key],
                    "{id}, option {option}: {key} in the two drawings"
                );
            }
            compared += 1;
        }
    }
    // The calculated options of the three elements at the main transformer,
    // of the element on its high-voltage side and of the two on the line.
    assert_eq!(compared, 6);
}

/// The configurations in the expected block of every element of
/// `scope-f-2x1` and of `vb18-twelve-feeders` are those that
/// `element_configurations` gives for the units behind and the relevant
/// units the fixture states (architecture 7), and for the 2x1 they are
/// those of the table of the worked plants.
#[test]
fn expected_configurations_are_those_the_units_give() {
    // "Name [also name, name]" for every configuration an element states.
    fn lines(expectation: &Value) -> Vec<String> {
        (expectation["configurations"].as_array().unwrap().iter())
            .map(|configuration| {
                let name = configuration["name"].as_str().unwrap();
                let also: Vec<&str> = (configuration["alsoStandsFor"].as_array().unwrap().iter())
                    .map(|other| other["name"].as_str().unwrap())
                    .collect();
                if also.is_empty() {
                    name.to_string()
                } else {
                    format!("{name} [also {}]", also.join(", "))
                }
            })
            .collect()
    }
    for name in ["scope-f-2x1", "vb18-twelve-feeders"] {
        let case = stored_case(name);
        let project = parse_project(&case["project"].to_string()).unwrap();
        let mut checked = 0;
        for (id, expectation) in case["expected"]["elements"].as_object().unwrap() {
            let at = format!("{name}, element {id}");
            // Options 13a and 13b are evaluated once, without a
            // configuration (architecture 7, item 12).
            if expectation["application"] == json!("uat") {
                assert!(expectation.get("configurations").is_none(), "{at}");
                continue;
            }
            assert!(
                (expectation["configurations"].as_array()).is_some_and(|list| !list.is_empty()),
                "{at}: no configuration is stated"
            );
            check_stated_configurations(&at, &project, expectation);
            checked += 1;
        }
        assert!(checked >= 2, "{name}");
    }

    // The 2x1 (architecture 7, worked plants): STG runs only with CTG1 or
    // CTG2, nothing else is entered.
    let case = stored_case("scope-f-2x1");
    assert_eq!(
        case["project"]["operatingConfigurations"],
        json!({
            "dependences": [{ "unit": "stg", "runsOnlyWith": ["ctg1", "ctg2"] }],
            "changes": [],
        })
    );
    let states: Vec<&str> = (case["expected"]["configurations"]["groups"][0]["states"]
        .as_array()
        .unwrap()
        .iter())
    .map(|state| {
        assert_eq!(state["evaluated"], json!(true));
        state["name"].as_str().unwrap()
    })
    .collect();
    assert_eq!(
        states,
        [
            "Simple cycle CTG1",
            "Simple cycle CTG2",
            "Simple cycle CTG1 + CTG2",
            "1x1 with CTG1",
            "1x1 with CTG2",
            "2x1",
        ]
    );
    let at_ctg1 = [
        "Simple cycle CTG1 + CTG2 [also 2x1]",
        "Simple cycle CTG1 [also 1x1 with CTG1]",
    ];
    let at_stg = ["1x1 with CTG1 [also 1x1 with CTG2, 2x1]"];
    let at_gsu_a = [
        "Simple cycle CTG1 + CTG2 [also 2x1]",
        "Simple cycle CTG1 [also 1x1 with CTG1]",
        "Simple cycle CTG2 [also 1x1 with CTG2]",
    ];
    let tie_line = [
        "2x1",
        "Simple cycle CTG1 + CTG2",
        "1x1 with CTG1",
        "1x1 with CTG2",
        "Simple cycle CTG1",
        "Simple cycle CTG2",
    ];
    let table: [(&str, &[&str]); 7] = [
        ("r-ctg1-21", &at_ctg1),
        ("r-ctg1-51v", &at_ctg1),
        // Option 3 reads the unit behind the element alone.
        (
            "r-ctg2-51v",
            &["Simple cycle CTG2 [also Simple cycle CTG1 + CTG2, 1x1 with CTG2, 2x1]"],
        ),
        ("r-stg-21", &at_stg),
        ("r-gsub-h-51", &at_stg),
        ("r-gsua-l-51", &at_gsu_a),
        ("r-tie-21", &tie_line),
    ];
    for (id, list) in table {
        let expectation = &case["expected"]["elements"][id];
        assert_eq!(lines(expectation), list, "scope-f-2x1, element {id}");
    }
    // On the tie line the 2x1 governs.
    let tie = &case["expected"]["elements"]["r-tie-67"]["options"]["16a"];
    assert_eq!(tie["governingConfigurationId"], json!("ctg1+ctg2+stg"));

    // Twelve feeder symbols: one configuration, every feeder in service.
    let case = stored_case("vb18-twelve-feeders");
    for id in ["rt-51", "rt-21", "rt-21-load-encroachment"] {
        let expectation = &case["expected"]["elements"][id];
        assert_eq!(lines(expectation), ["Asynchronous resources"], "{id}");
        assert_eq!(
            expectation["configurations"][0]["inService"]
                .as_array()
                .unwrap()
                .len(),
            12,
            "{id}"
        );
    }
}

/// Architecture 2: the built-in examples are the projects of the scope
/// fixtures, one starting template for each supported arrangement, read
/// from the files of those fixtures. Each loads without a warning and
/// carries no confirmation record.
#[test]
fn example_projects_are_the_scope_fixtures() {
    let examples = example_projects();
    let ids: Vec<&str> = examples.iter().map(|example| example.id.as_str()).collect();
    assert_eq!(ids, SCOPE_CASES);
    let mut titles = BTreeSet::new();
    for example in &examples {
        let id = &example.id;
        // The project is that of the fixture, key for key as the file
        // holds it: the file is a complete project of the current version.
        let case = stored_case(id);
        assert_eq!(
            serde_json::to_value(&example.project).unwrap(),
            case["project"],
            "{id}: the example is not the project of the fixture as the file writes it"
        );
        // It loads as the interface loads it: no warning, no migration.
        let loaded = load_project(&serde_json::to_string(&example.project).unwrap()).unwrap();
        assert_eq!(loaded.warnings, [], "{id}");
        assert_eq!(loaded.migrated_from, None, "{id}");
        assert_eq!(loaded.project, example.project, "{id}");
        assert!(example.project.migration_notes.is_empty(), "{id}");
        // A template is not a confirmed plant.
        assert!(example.project.confirmation.is_none(), "{id}");
        assert_eq!(
            confirmation_state(&example.project),
            ConfirmationState::NotConfirmed,
            "{id}"
        );
        // What the user sees in the list: a name of its own and one line,
        // which ends with the sentence that the values are examples.
        assert!(!example.title.trim().is_empty(), "{id}: no name");
        assert!(
            titles.insert(example.title.as_str()),
            "{id}: the name is used twice"
        );
        let description = example.description.trim();
        assert!(
            !description.is_empty() && !description.contains('\n'),
            "{id}: the description is one line"
        );
        let own = description
            .strip_suffix(crate::EXAMPLE_VALUES_NOTICE)
            .unwrap_or_else(|| {
                panic!("{id}: the description does not end with the notice on example values")
            });
        assert!(
            !own.trim().is_empty(),
            "{id}: the description says nothing of the plant"
        );

        // The name stands on the plant it names: the generating units, the
        // GSU transformers and the grid symbols of the project are those
        // of the plant that `EXAMPLE_PLANTS` gives for the name.
        let count = |test: &dyn Fn(&Component) -> bool| {
            example
                .project
                .nodes
                .iter()
                .filter(|node| test(&node.component))
                .count()
        };
        let drawn = (
            count(&|c| matches!(c, Component::SyncGenerator(_))),
            count(&|c| matches!(c, Component::AsyncResource(_))),
            count(
                &|c| matches!(c, Component::Transformer2W(t) if t.role == Some(TransformerRole::Gsu)),
            ),
            count(
                &|c| matches!(c, Component::Transformer3W(t) if t.role == Some(TransformerRole::Gsu)),
            ),
            count(&|c| matches!(c, Component::Grid(_))),
        );
        let (_, plant) = (EXAMPLE_PLANTS.iter())
            .find(|(name, _)| *name == example.title)
            .unwrap_or_else(|| panic!("{id}: no plant is stated for the name {:?}", example.title));
        assert_eq!(
            drawn, *plant,
            "{id}: the name {:?} is not that of this plant (synchronous units, resource symbols, two-winding GSUs, three-winding GSUs, grid symbols)",
            example.title
        );
    }
    assert_eq!(titles.len(), EXAMPLE_PLANTS.len());
}

/// What [`EXAMPLE_PLANTS`] counts in a plant, in this order: synchronous
/// units, resource symbols, two-winding and three-winding transformers of
/// role `gsu`, grid symbols.
type PlantCounts = (usize, usize, usize, usize, usize);

/// The plant behind each name of the list of examples, written from the
/// names and from architecture 1.3: the synchronous units, the resource
/// symbols, the two-winding and the three-winding transformers of role
/// `gsu`, and the grid symbols. No two plants are alike in all five.
const EXAMPLE_PLANTS: [(&str, PlantCounts); 11] = [
    ("One synchronous unit", (1, 0, 1, 0, 1)),
    ("1x1 combined cycle on one generator bus", (2, 0, 1, 0, 1)),
    ("1x1 combined cycle with two GSUs", (2, 0, 2, 0, 1)),
    ("Several units on one high-voltage bus", (3, 0, 3, 0, 1)),
    ("Two units with separate lines", (2, 0, 2, 0, 2)),
    ("2x1 combined cycle", (3, 0, 2, 0, 1)),
    ("Wind plant, one symbol", (0, 1, 1, 0, 1)),
    ("Wind plant, by collector feeder", (0, 3, 1, 0, 1)),
    ("Hybrid plant on one generator bus", (1, 1, 1, 0, 1)),
    ("Hybrid plant with two GSUs", (1, 1, 2, 0, 1)),
    ("Two units on a three-winding GSU", (2, 0, 0, 1, 1)),
];

/// The decimals that the check of the case fixtures asks of a stated
/// number are those of the table of architecture 17.4, unit by unit.
#[test]
fn stated_numbers_have_the_decimals_of_the_rules() {
    use crate::result::Unit;
    let section = rules_between("### 17.4 Displayed numbers", "## 18. Diagnostics");
    let mut units = Vec::new();
    for row in rows_under(section, "| Unit | Decimals") {
        // "3", "2 (margins and clearances: 1, ...)", "1 below 10 000,
        // otherwise 0": the decimals below a threshold and from it on.
        let first = |text: &str| -> usize {
            let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
            digits
                .parse()
                .unwrap_or_else(|_| panic!("decimals of {}", row[0]))
        };
        let (threshold, from_there) = match row[1].split_once(" below ") {
            Some((_, rest)) => {
                let (threshold, decimals) = rest.split_once(", otherwise ").unwrap();
                let threshold: f64 = threshold.replace(' ', "").parse().unwrap();
                (Some(threshold), first(decimals))
            }
            None => (None, first(row[1])),
        };
        for name in code_names(row[0]) {
            let unit: Unit = parse(&json!(name), "architecture 17.4");
            assert_eq!(decimals_of(unit, 1.0), first(row[1]), "{name}");
            assert_eq!(decimals_of(unit, 1.0e9), from_there, "{name}");
            if let Some(threshold) = threshold {
                assert_eq!(
                    decimals_of(unit, threshold - 0.001),
                    first(row[1]),
                    "{name}"
                );
                assert_eq!(decimals_of(unit, threshold), from_there, "{name}");
                assert_eq!(decimals_of(unit, -threshold), from_there, "{name}");
            }
            units.push(name.to_string());
        }
        if row[1].contains("margins and clearances") {
            assert!(row[1].contains(&format!("margins and clearances: {MARGIN_DECIMALS},")));
        }
    }
    let cfg = ts_rs::Config::default();
    assert_eq!(units, union_values(&Unit::export_to_string(&cfg).unwrap()));

    // A number is stated with the decimals of its unit or fewer.
    let stated = |number: f64, decimals: usize| {
        std::panic::catch_unwind(|| stated_number("here", "limit", &json!(number), decimals))
    };
    assert_eq!(stated(42991.0, 0).ok(), Some(42991.0));
    assert_eq!(stated(4.0, 3).ok(), Some(4.0));
    assert_eq!(stated(64.6388, 4).ok(), Some(64.6388));
    assert_eq!(stated(-5.3, 1).ok(), Some(-5.3));
    assert!(stated(42991.2, 0).is_err());
    assert!(stated(64.63877, 4).is_err());
}

/// The check of the case fixtures can fail. Each row alters one fixture
/// the way a stale or wrong fixture would look and names a part of the
/// message the check must give for it.
#[test]
fn case_fixture_check_finds_stale_and_wrong_expectations() {
    type Alter = fn(&mut Value);
    fn element<'a>(case: &'a mut Value, id: &str) -> &'a mut Value {
        let element = &mut case["expected"]["elements"][id];
        assert!(element.is_object(), "the fixture has no element {id}");
        element
    }
    fn remove(value: &mut Value, key: &str) {
        assert!(
            value.as_object_mut().unwrap().remove(key).is_some(),
            "no key {key}"
        );
    }
    fn basis(value: &mut Value) -> &mut Vec<Value> {
        value["basis"].as_array_mut().unwrap()
    }
    /// The element as the project of the case holds it.
    fn entered<'a>(case: &'a mut Value, id: &str) -> &'a mut Value {
        (case["project"]["nodes"].as_array_mut().unwrap().iter_mut())
            .filter_map(|node| {
                node.get_mut("component")?
                    .get_mut("elements")?
                    .as_array_mut()
            })
            .flatten()
            .find(|element| element["id"] == json!(id))
            .unwrap_or_else(|| panic!("the project has no element {id}"))
    }
    /// The expectation of an element as a stale block would state it:
    /// excluded under the exclusion of that number, with the check named
    /// and without a missing input.
    fn exclude(case: &mut Value, id: &str, number: u8, check: &str) {
        let element = element(case, id);
        element["status"] = json!("excluded");
        element["statusCode"] = json!(format!("exclusion-{number}"));
        element["exclusion"] = json!({
            "exclusion": format!("e{number}"),
            "check": check,
            "effective": true,
        });
        element.as_object_mut().unwrap().remove("missing");
    }
    /// A key of the basis taken off an element, and a key put on it at
    /// its place in the order of the record.
    fn unlist(case: &mut Value, id: &str, key: &str) {
        let keys = basis(element(case, id));
        assert!(keys.contains(&json!(key)), "{id} does not list {key}");
        keys.retain(|listed| listed != key);
    }
    fn list(case: &mut Value, id: &str, key: &str) {
        let catalog = catalog();
        let keys = basis(element(case, id));
        assert!(!keys.contains(&json!(key)), "{id} lists {key}");
        keys.push(json!(key));
        keys.sort_by_key(|key| basis_rank(&catalog, key.as_str().unwrap(), id));
    }
    const VERDICT: &str = "assumption:verdict-by-any-met-option";
    fn unlist_verdict(case: &mut Value, id: &str) {
        let keys = basis(element(case, id));
        assert!(
            keys.contains(&json!(VERDICT)),
            "{id} does not list {VERDICT}"
        );
        keys.retain(|key| key != VERDICT);
    }
    let rows: &[(&str, Alter, &str)] = &[
        // A key of the derivation that the contract no longer has.
        (
            "v06-relay-between-unit-and-gsu",
            |case| element(case, "r1-51")["onGsu"] = json!(false),
            "unknown expectation \"onGsu\"",
        ),
        // A path that the model does not have, at a written object and
        // below an object that is not entered.
        (
            "v08-unit-count-not-entered",
            |case| element(case, "rf-51")["missing"][0]["path"] = json!("component.units"),
            "missing input path component.units",
        ),
        (
            "v14-no-criterion-and-delta-cts",
            |case| element(case, "rg-21")["missing"][0]["path"] = json!("deltaCtConversion.ratio"),
            "missing input path deltaCtConversion.ratio",
        ),
        (
            "v21-negative-offset",
            |case| {
                element(case, "r1-21-negative-reverse-offset")["diagnosticsAt"]
                    ["value-out-of-range"] = json!(["function.reverseOffset"])
            },
            "path function.reverseOffset",
        ),
        // The basis: not stated, an element left out, a key the register
        // does not have, a wrong order, a key that contradicts the project.
        (
            "t11-neutral-side-ct",
            |case| remove(element(case, "rd-51"), "basis"),
            "the keys of the basis are not stated",
        ),
        (
            "t11-neutral-side-ct",
            |case| remove(&mut case["expected"]["elements"], "rd-51"),
            "no expectation",
        ),
        (
            "t11-neutral-side-ct",
            |case| {
                basis(element(case, "rd-51")).push(json!("assumption:units-at-gross-capability"))
            },
            "is not a key of the record",
        ),
        (
            "t11-neutral-side-ct",
            |case| basis(element(case, "rd-51")).swap(0, 1),
            "not in the order of the record",
        ),
        (
            "v26-supervised-element",
            |case| basis(element(case, "r1-50-fd")).retain(|key| key != "exclusion:r1-50-fd"),
            "the exclusion of the element",
        ),
        (
            "v19-two-unverified-ratios",
            |case| {
                let keys = basis(element(case, "r1-21"));
                *keys.last_mut().unwrap() = json!("override:r1-21");
            },
            "overrideResult is stated for an override that needs a reason",
        ),
        (
            "v06-relay-between-unit-and-gsu",
            |case| {
                basis(element(case, "r1-51"))
                    .retain(|key| key != "assumption:application-by-ct-position")
            },
            "application-by-ct-position is listed",
        ),
        // The application of the rules before this revision: the rows of
        // the GSU for a relay that carries one unit alone, and Option 5b
        // for a relay that carries the whole plant.
        (
            "t11-neutral-side-ct",
            |case| element(case, "rd-51")["application"] = json!("gsuSync"),
            "is not that of row 8",
        ),
        (
            "v08-unit-count-not-entered",
            |case| {
                element(case, "rf-51")["options"] =
                    json!({ "5b": { "availability": "missingInputs" } })
            },
            "option 5b is not in the cell of GsuAsync",
        ),
        (
            "v09-option-5b-arithmetic-sum",
            |case| element(case, "rf-50")["zoneUnitIds"] = json!(["res"]),
            "row 10 needs a generator zone of at least 2 units",
        ),
        // The override: its result left out, a wrong text, a wrong count,
        // a field that is not the entered one, a verdict without margin.
        (
            "v16-option-5b-on-the-gsu",
            |case| remove(element(case, "rt-51-override"), "overrideResult"),
            "overrideResult is stated for an override that needs a reason",
        ),
        (
            "v16-option-5b-on-the-gsu",
            |case| element(case, "rt-51-override")["statusText"] = json!("Compliant"),
            "statusText does not follow",
        ),
        (
            "v17-statements-need-a-basis",
            |case| element(case, "r2-51")["byOverride"] = json!(true),
            "byOverride does not follow",
        ),
        (
            "vb07-walk-toward-the-gsu",
            |case| element(case, "rt-51-unit")["overrideResult"]["fields"] = json!([]),
            "overrideResult.fields are not the entered calculation fields",
        ),
        (
            "figure3-line-relays-two-grids",
            |case| {
                remove(
                    &mut element(case, "r2-51")["overrideResult"]["withoutOverride"],
                    "marginPercent",
                )
            },
            "governing option and margin are stated for a verdict",
        ),
        // The mark "extends Table 1": left out, and stated without an entry.
        (
            "v24-kind-and-curve-at-the-interconnection",
            |case| remove(element(case, "rh-50-supervisor"), "extendsTable1"),
            "the mark \"extends Table 1\" is not stated",
        ),
        (
            "v24-kind-and-curve-at-the-interconnection",
            |case| element(case, "rh-51-inverse")["extendsTable1"] = json!(true),
            "the mark \"extends Table 1\" is that of a verdict",
        ),
        // The record of the study: the source and the state of an entry.
        (
            "v09-option-5b-vector-sum",
            |case| {
                case["expected"]["basis"]["choice:capability-sum"]["source"] = json!("userSelected")
            },
            "basis entry choice:capability-sum: source",
        ),
        (
            "v11-open-device-and-unit-behind-uat",
            |case| {
                case["expected"]["basis"]["assumption:switching-state-as-drawn"]["state"] =
                    json!("52-x")
            },
            "basis entry assumption:switching-state-as-drawn: state",
        ),
        // A key inside an expectation that the check does not know.
        (
            "v01-custom-curve-exclusion-7",
            |case| element(case, "e51")["exclusion"]["claimed"] = json!(true),
            "exclusion.claimed",
        ),
        // A key of the case that nothing reads.
        (
            "t11-neutral-side-ct",
            |case| case["expectedResult"] = json!({}),
            "unknown key \"expectedResult\" of the case",
        ),
        // Kind and curve (architecture 9.1 and 16.1, rule 5): a definite
        // time delay entered on a 51 is an Error of the element, whatever
        // the expectation claims for it. The first row is the fixture as
        // it was written before the rule was held against the project.
        (
            "v18-exclusion-7-at-a-generator",
            |case| entered(case, "rg-51")["function"]["kind"] = json!("time51"),
            "overcurrent-kind-contradicts-curve is raised where the kind",
        ),
        (
            "v24-kind-and-curve-at-the-interconnection",
            |case| remove(element(case, "rh-50-inverse"), "diagnostics"),
            "overcurrent-kind-contradicts-curve is raised where the kind",
        ),
        (
            "v24-kind-and-curve-at-the-interconnection",
            |case| {
                let element = element(case, "rh-51-definite-time");
                element["status"] = json!("nonCompliant");
                element["statusCode"] = json!("meets-no-option");
            },
            "the element is Incomplete, model-error",
        ),
        // The override that lacks a required field (architecture 16.1,
        // rule 2): applied all the same, its missing input left out, and
        // a missing input at a field that is entered.
        (
            "v17-statements-need-a-basis",
            |case| {
                let element = element(case, "r2-51");
                element["status"] = json!("notApplicable");
                element["statusCode"] = json!("not-subject-by-statement");
                element["statusText"] = json!("Not applicable (user's statement)");
                element["byOverride"] = json!(true);
            },
            "the override lacks [\"reason\"]",
        ),
        (
            "v17-statements-need-a-basis",
            |case| remove(element(case, "r0-claimed-no-evidence"), "missing"),
            "the empty field elementOverride.reference of the override is not stated",
        ),
        (
            "v17-statements-need-a-basis",
            |case| {
                element(case, "r1-51")["missing"] =
                    json!([{ "at": "r1-51", "path": "elementOverride.reason" }])
            },
            "elementOverride.reason is stated as a missing input",
        ),
        // The exclusion (architecture 16.1, rule 11): Excluded without a
        // claim in the project, without the exclusion result, beside a
        // result that is not effective, under another exclusion or code
        // than the one claimed; a result that is effective beside another
        // status or beside a failed check.
        (
            "v20-tolerance-not-entered",
            |case| {
                let element = element(case, "rf-51-zero");
                element["status"] = json!("excluded");
                element["statusCode"] = json!("exclusion-7");
            },
            "Excluded without an exclusion claim",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| remove(element(case, "rg-51"), "exclusion"),
            "the exclusion result of an excluded element is not stated",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| element(case, "rg-51")["exclusion"]["effective"] = json!(false),
            "exclusion.effective and the status Excluded do not agree",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| element(case, "rg-51")["exclusion"]["exclusion"] = json!("e6"),
            "is not the exclusion that the element claims",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| element(case, "rg-51")["statusCode"] = json!("exclusion-6"),
            "the status code of an element excluded under E7",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| element(case, "rg-51")["exclusion"]["check"] = json!("notCheckable"),
            "is not a check of E7",
        ),
        (
            "v01-custom-curve-exclusion-7",
            |case| {
                element(case, "e51")["exclusion"] =
                    json!({ "exclusion": "e7", "check": "verified", "effective": true })
            },
            "exclusion.effective and the status Excluded do not agree",
        ),
        (
            "v26-supervised-element",
            |case| element(case, "r1-50-fd-long")["exclusion"]["effective"] = json!(true),
            "exclusion.effective beside a failed check",
        ),
        // The claim as the project holds it (architecture 15): `Excluded`
        // is refused where the claim cannot hold. A required statement or
        // an input of the check is not entered (rules 1 and 4): the low
        // side of the pickup tolerance in both of its forms and as a
        // whole, the time tolerance and one of its terms, the curve, the
        // justification, the evidence of an exclusion that the tool cannot
        // check, the name of the supervised element.
        (
            "v20-tolerance-not-entered",
            |case| exclude(case, "rf-51-e7", 7, "verified"),
            "Excluded although the claim cannot hold: pickupTolerance.minusPercent is not entered",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| {
                entered(case, "rg-51")["pickupTolerance"] =
                    json!({ "type": "band", "mustTripMultiple": 1.2 })
            },
            "Excluded although the claim cannot hold: pickupTolerance.noTripMultiple is not entered",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| remove(entered(case, "rg-51"), "pickupTolerance"),
            "Excluded although the claim cannot hold: pickupTolerance is not entered",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| remove(entered(case, "rg-51"), "timeTolerance"),
            "Excluded although the claim cannot hold: timeTolerance is not entered",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| remove(&mut entered(case, "rg-51")["timeTolerance"], "minusSeconds"),
            "Excluded although the claim cannot hold: timeTolerance.minusSeconds is not entered",
        ),
        (
            "v01-custom-curve-exclusion-7",
            |case| {
                remove(&mut entered(case, "e51")["function"], "curve");
                exclude(case, "e51", 7, "verified");
            },
            "Excluded although the claim cannot hold: function.curve is not entered",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| entered(case, "rg-51")["exclusion"]["justification"] = json!(" "),
            "Excluded although the claim cannot hold: exclusion.justification is not entered",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| {
                let claim = &mut entered(case, "rg-51")["exclusion"];
                claim["exclusion"] = json!("e1");
                claim["evidenceReference"] = json!("");
                exclude(case, "rg-51", 1, "notCheckable");
            },
            "Excluded although the claim cannot hold: exclusion.evidenceReference is not entered",
        ),
        (
            "v26-supervised-element",
            |case| remove(&mut entered(case, "r1-50-fd")["exclusion"], "supervisedElement"),
            "Excluded although the claim cannot hold: exclusion.supervisedElement is not entered",
        ),
        // The exclusion is not open to the element (rule 2): Exclusion 7
        // to a 50 without a delay or with a delay of 0, Exclusion 6 to a
        // 50 and to a 51 whose curve is not extremely inverse, Exclusion 3
        // to a 51 and to a 67, Exclusion 8 to a claim on an element. A
        // delay that is not entered does not show that the 50 is
        // time-delayed. Exclusion 6 is not open under a stated application
        // other than that of the synchronous generating unit.
        (
            "v18-exclusion-7-at-a-generator",
            |case| remove(&mut entered(case, "rg-51")["function"], "curve"),
            "Excluded although the claim cannot hold: Exclusion 7 is open to a time-delayed overcurrent element",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| entered(case, "rg-51")["function"]["curve"]["definiteTimeS"] = json!(0.0),
            "and the element is reported as Instantaneous (exclusion-not-applicable-to-element)",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| remove(&mut entered(case, "rg-51")["function"]["curve"], "definiteTimeS"),
            "Excluded although the claim cannot hold: the definite time delay of the element is not entered",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| {
                entered(case, "rg-51")["exclusion"]["exclusion"] = json!("e6");
                exclude(case, "rg-51", 6, "verified");
            },
            "Excluded although the claim cannot hold: Exclusion 6 is open to a 51 element",
        ),
        (
            "v01-custom-curve-exclusion-7",
            |case| {
                entered(case, "e51")["exclusion"]["exclusion"] = json!("e6");
                exclude(case, "e51", 6, "verified");
            },
            "Excluded although the claim cannot hold: Exclusion 6 is open to an extremely inverse curve, and the family is Custom",
        ),
        (
            "v01-custom-curve-exclusion-7",
            |case| {
                let entered = entered(case, "e51");
                entered["exclusion"]["exclusion"] = json!("e6");
                entered["function"]["curve"] =
                    json!({ "family": "ieeeExtremelyInverse", "timeDial": 5.0 });
                exclude(case, "e51", 6, "verified");
            },
            "Excluded although the claim cannot hold: Exclusion 6 is open under the application syncGenerator, and the application is Uat",
        ),
        (
            "v26-supervised-element",
            |case| entered(case, "r1-50-fd")["function"]["kind"] = json!("time51"),
            "Excluded although the claim cannot hold: Exclusion 3 is open to an instantaneous overcurrent element (50), and the element is reported as TimeOvercurrent",
        ),
        (
            "v26-supervised-element",
            |case| entered(case, "r1-50-fd")["direction"] = json!("towardTransmission"),
            "Exclusion 3 is open to an instantaneous overcurrent element (50), and the element is reported as DirectionalInstantaneous",
        ),
        (
            "v18-exclusion-7-at-a-generator",
            |case| {
                entered(case, "rg-51")["exclusion"]["exclusion"] = json!("e8");
                exclude(case, "rg-51", 8, "notCheckable");
            },
            "Excluded although the claim cannot hold: Exclusion 8 is stated on the trip unit",
        ),
        // The supervised element of Exclusion 3 (rules 8 and 9): the
        // claiming element itself, no element, no distance element, an
        // element that is not enabled, an element expected otherwise than
        // Compliant.
        (
            "v26-supervised-element",
            |case| {
                entered(case, "r1-50-fd")["exclusion"]["supervisedElement"] = json!("r1-50-fd")
            },
            "Excluded although the claim cannot hold: the supervised element that is named is the claiming element itself",
        ),
        (
            "v26-supervised-element",
            |case| entered(case, "r1-50-fd")["exclusion"]["supervisedElement"] = json!("r1-99"),
            "Excluded although the claim cannot hold: the supervised element r1-99 is no element",
        ),
        (
            "v26-supervised-element",
            |case| entered(case, "r1-50-fd")["exclusion"]["supervisedElement"] = json!("r1-51"),
            "Excluded although the claim cannot hold: the supervised element r1-51 is no distance element",
        ),
        (
            "v26-supervised-element",
            |case| {
                entered(case, "r1-21")["enabled"] = json!(false);
                *element(case, "r1-21") = json!({
                    "status": "notApplicable",
                    "statusCode": "element-disabled",
                    "basis": [],
                });
            },
            "Excluded although the claim cannot hold: the supervised element r1-21 is not enabled",
        ),
        (
            "v26-supervised-element",
            |case| exclude(case, "r1-50-fd-long", 3, "verified"),
            "Excluded although the claim cannot hold: the supervised element is expected NonCompliant, not Compliant",
        ),
        // What follows from the claim besides: an Error on it is listed
        // and decides; a claim that lacks an input gives no verdict, and
        // the input is stated as missing; a field of the claim that is
        // entered or not required is no missing input.
        (
            "v26-supervised-element",
            |case| remove(element(case, "r1-50-self"), "diagnostics"),
            "supervised-element-invalid is raised: the supervised element that is named is the claiming element itself",
        ),
        (
            "v26-supervised-element",
            |case| element(case, "r1-50-names-51")["statusCode"] = json!("inputs-missing"),
            "supervised-element-invalid: the element is Incomplete, model-error",
        ),
        (
            "v20-tolerance-not-entered",
            |case| {
                let element = element(case, "rf-51-e7");
                element["status"] = json!("nonCompliant");
                element["statusCode"] = json!("meets-no-option");
            },
            "a verdict although the exclusion claim lacks [\"pickupTolerance.minusPercent\"]",
        ),
        (
            "v20-tolerance-not-entered",
            |case| remove(element(case, "rf-51-e7"), "missing"),
            "pickupTolerance.minusPercent, which the exclusion claim needs, is not stated as a missing input",
        ),
        (
            "v20-tolerance-not-entered",
            |case| {
                element(case, "rf-51-e7")["missing"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({ "at": "rf-51-e7", "path": "exclusion.evidenceReference" }))
            },
            "exclusion.evidenceReference is stated as a missing input, and it is entered or not required",
        ),
        // `supervisedElement` of the expectation against the claim and
        // against the expectation of the element it names.
        (
            "v26-supervised-element",
            |case| element(case, "r1-50-fd")["supervisedElement"]["elementId"] = json!("r1-21-long"),
            "supervisedElement.elementId is not the element that the claim of Exclusion 3 names",
        ),
        (
            "v26-supervised-element",
            |case| {
                element(case, "r1-50-names-51")["supervisedElement"] =
                    json!({ "elementId": "r1-51", "valid": true, "status": "compliant" })
            },
            "supervisedElement.valid for an element that cannot be the supervised one",
        ),
        (
            "v26-supervised-element",
            |case| {
                element(case, "r1-50-fd-long")["supervisedElement"]["status"] = json!("compliant")
            },
            "supervisedElement.status is not the status expected of that element",
        ),
        // The register entry of the verdict (architecture 22.1 and 22,
        // rule 9): left out beside a verdict, beside a statement whose run
        // without the override ended in a verdict, and beside an override
        // that is not applied; listed where no verdict was formed.
        (
            "t11-neutral-side-ct",
            |case| unlist_verdict(case, "rd-51"),
            "verdict-by-any-met-option is listed where a verdict was formed",
        ),
        (
            "t16-gsu-high-side-with-bus",
            |case| unlist_verdict(case, "r2-51"),
            "element r2-51: verdict-by-any-met-option is listed where a verdict was formed",
        ),
        (
            "v16-option-5b-on-the-gsu",
            |case| unlist_verdict(case, "rt-51-no-basis"),
            "element rt-51-no-basis: verdict-by-any-met-option is listed where a verdict was formed",
        ),
        (
            "v26-supervised-element",
            |case| {
                let keys = basis(element(case, "r1-50-fd"));
                let next = (keys.iter())
                    .position(|key| key == "assumption:setting-compared-as-set")
                    .unwrap();
                keys.insert(next, json!(VERDICT));
            },
            "element r1-50-fd: verdict-by-any-met-option is listed where a verdict was formed, by the element or by the run without its override, and only there",
        ),
        // The codes of rows 1 and 5 of architecture 6.
        (
            "t10c-paralleled-uats",
            |case| element(case, "rla-51")["statusCode"] = json!("no-generating-unit-behind"),
            "the code no-generating-unit-behind is that of row 5",
        ),
        (
            "t10c-paralleled-uats",
            |case| {
                basis(element(case, "rla-51"))
                    .retain(|key| key != "assumption:outside-table-1-by-location")
            },
            "outside-table-1-by-location is listed with the codes",
        ),
        // The application and the cell (architecture 9.2 and 10.3):
        // options without the application, a governing option of the run
        // without the override outside its cell, an election outside the
        // derived cell.
        (
            "v06-relay-between-unit-and-gsu",
            |case| remove(element(case, "r1-51"), "application"),
            "options are stated without the application",
        ),
        (
            "v16-option-5b-on-the-gsu",
            |case| {
                element(case, "rt-51-override")["overrideResult"]["withoutOverride"]
                    ["governingOption"] = json!("5a")
            },
            "withoutOverride: option 5a is not in the cell of GsuAsync",
        ),
        (
            "v19-two-unverified-ratios",
            |case| {
                entered(case, "r1-21")["elementOverride"]["option"] = json!("7a");
                case["expected"]["basis"]["elected:r1-21"]["state"] = json!("7a");
            },
            "the elected option 7a is not in the cell of SyncGenerator",
        ),
        // The verdict and the outcomes (architecture 10.2 and 10.3).
        (
            "v01-custom-curve-above-last-point",
            |case| element(case, "e51")["options"]["5a"]["met"] = json!(true),
            "option 5a is met beside the code meets-no-option",
        ),
        (
            "v09-option-5b-vector-sum",
            |case| element(case, "rf-50")["options"]["5b"]["clearancePercent"] = json!(-3.8),
            "clearancePercent -3.8 does not have the sign of the outcome",
        ),
        (
            "v20-tolerance-not-entered",
            |case| element(case, "rf-51-no-minus")["options"]["5b"]["met"] = json!(true),
            "met of an option that is not available",
        ),
        // The row and the types of the units of the generator zone.
        (
            "v20-tolerance-not-entered",
            |case| element(case, "rf-51-e7")["applicationRule"] = json!(9),
            "the generator zone does not hold the units of row 9",
        ),
        // The compliance choices and the options they act on
        // (architecture 22.2).
        (
            "v20-tolerance-not-entered",
            |case| basis(element(case, "rf-51-zero")).retain(|key| key != "choice:capability-sum"),
            "choice:capability-sum is not listed although an option it acts on is calculated",
        ),
        (
            "v20-tolerance-not-entered",
            |case| basis(element(case, "rf-51-no-minus")).insert(0, json!("choice:capability-sum")),
            "choice:capability-sum is listed although Option 5b is not calculated",
        ),
        (
            "v06-relay-between-unit-and-gsu",
            |case| {
                basis(element(case, "r1-51vr"))
                    .retain(|key| key != "choice:restrained-overcurrent-voltage")
            },
            "choice:restrained-overcurrent-voltage is not listed although",
        ),
        (
            "v06-relay-between-unit-and-gsu",
            |case| {
                basis(element(case, "r1-51"))
                    .insert(0, json!("choice:restrained-overcurrent-voltage"))
            },
            "choice:restrained-overcurrent-voltage on an element that is no 51V-R",
        ),
        // The register entry of the MVA basis of an asynchronous resource
        // is listed also while an input of the resource is missing.
        (
            "v08-unit-count-not-entered",
            |case| {
                basis(element(case, "rf-51"))
                    .retain(|key| key != "assumption:larger-of-nameplate-and-reported-mva")
            },
            "larger-of-nameplate-and-reported-mva is listed where row 11 decides",
        ),
        // A diagnostic expected and expected absent.
        (
            "v26-supervised-element",
            |case| {
                element(case, "r1-50-fd-long")["diagnosticsAbsent"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("exclusion-check-failed"))
            },
            "diagnostic exclusion-check-failed is expected and expected absent",
        ),
        // Numbers and units (architecture 17.4): a unit that is no `Unit`
        // of the contract, a limit with more decimals than its unit
        // prints, a limit without its unit.
        (
            "t11-neutral-side-ct",
            |case| element(case, "rd-51")["options"]["2a"]["unit"] = json!("A primary"),
            "is not a value of the contract",
        ),
        (
            "t11-neutral-side-ct",
            |case| element(case, "rd-51")["options"]["2a"]["limit"] = json!(42991.2),
            "limit 42991.2 is not rounded to the 0 decimals of its unit",
        ),
        (
            "t16-gsu-high-side-with-bus",
            |case| element(case, "r1-21")["options"]["14a"]["limit"] = json!(64.63877),
            "limit 64.63877 is not rounded to the 4 decimals of its unit",
        ),
        (
            "t11-neutral-side-ct",
            |case| remove(&mut element(case, "rd-51")["options"]["2a"], "unit"),
            "limit without its unit",
        ),
        (
            "vb18-twelve-feeders",
            |case| element(case, "rt-21")["reachAtLoadAngle"] = json!(5.6697),
            "reachAtLoadAngle 5.6697 is not rounded to the 3 decimals of its unit",
        ),
        // A reason that an override lifts (architecture 16.3 and 16.4,
        // rule 7): the mark is stated where the override supplies what the
        // reason left open, and nowhere else; the reason stays listed; a
        // verdict is reached only with every reason lifted; the class of
        // an element evaluated without a split is that of the selected
        // application.
        (
            "m02-two-export-lines-override",
            |case| remove(element(case, "r-l2-51"), "notSupportedLifted"),
            "a reason that is not lifted beside a verdict",
        ),
        (
            "m02-two-export-lines-override",
            |case| element(case, "r-l1-21")["notSupportedLifted"] = json!(["parallel-paths"]),
            "not supported without a reason that is not lifted",
        ),
        (
            "m04-override-21-at-uat",
            |case| {
                remove(&mut case["expected"], "summary");
                let element = element(case, "r-uat-21-z2");
                element["notSupportedLifted"] = json!(["no-table1-criterion"]);
                element["status"] = json!("incomplete");
                element["statusCode"] = json!("inputs-missing");
            },
            "the reason no-table1-criterion is lifted where the override of the element supplies what the reason left open",
        ),
        (
            "m06-own-evaluation",
            |case| {
                element(case, "r-gsu-h-51vc")["notSupportedLifted"] =
                    json!(["no-table1-criterion"])
            },
            "the reason no-table1-criterion is lifted where the override of the element supplies what the reason left open",
        ),
        // The connectivity pass: a unit that a breaker drawn open cuts off
        // from every grid symbol, or with nothing on its terminal, raises
        // its Error on every enabled element, and a unit that is connected
        // raises none.
        (
            "m08-unit-behind-open-breaker",
            |case| {
                let element = element(case, "r-gsu-h-51");
                let raised = element["diagnostics"].as_array_mut().unwrap();
                raised.retain(|code| code != "generating-unit-not-connected");
            },
            "g2 reaches no grid symbol: generating-unit-not-connected is raised on every enabled element",
        ),
        (
            "v11-generating-unit-not-connected",
            |case| {
                let element = element(case, "r1-51");
                element["status"] = json!("compliant");
                element["statusCode"] = json!("meets-option");
            },
            "g2 reaches no grid symbol: generating-unit-not-connected is raised on every enabled element",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| {
                let element = element(case, "r-l2-51");
                element["diagnostics"] = json!(["generating-unit-not-connected"]);
            },
            "generating-unit-not-connected is stated and every generating unit of the project reaches a grid symbol",
        ),
        (
            "v11-open-device-and-unit-behind-uat",
            |case| {
                element(case, "rx-51")["notSupported"] = json!(["generation-behind-uat"]);
            },
            "the reason generation-behind-uat is listed once for each unit that reaches a grid symbol only with the UATs joined (dg-a, dg-b)",
        ),
        // What lifts a reason is the table of architecture 16.3: the
        // application alone does not lift `parallel-paths`, a
        // generator-side application needs the option and the voltage as
        // well, and `no-table1-criterion` needs the option.
        (
            "m02-two-export-lines-override",
            |case| {
                entered(case, "r-l2-51")["elementOverride"]["unitsBehind"] = Value::Null;
                element(case, "r-l2-51")["overrideResult"]["fields"] = json!(["application"]);
            },
            "the reason parallel-paths is lifted where the override of the element supplies what the reason left open",
        ),
        (
            "m02-two-export-lines-override",
            |case| entered(case, "r-l2-51")["elementOverride"]["application"] = json!("gsuSync"),
            "the reason parallel-paths is lifted where the override of the element supplies what the reason left open",
        ),
        (
            "m04-override-21-at-uat",
            |case| {
                entered(case, "r-uat-21")["elementOverride"]["option"] = Value::Null;
                let result = &mut element(case, "r-uat-21")["overrideResult"];
                result["fields"] = json!(["application", "load", "voltageKv"]);
                result["selfContained"] = json!(false);
            },
            "the reason no-table1-criterion is lifted where the override of the element supplies what the reason left open",
        ),
        (
            "m02-two-export-lines-override",
            |case| element(case, "r-l2-51")["notSupportedLifted"] = json!(["parallel-gsu"]),
            "notSupportedLifted names parallel-gsu, which is no reason of the element",
        ),
        (
            "m02-two-export-lines-override",
            |case| {
                let element = element(case, "r-l2-51");
                element["notSupported"] = json!([]);
                element["notSupportedLifted"] = json!([]);
            },
            "the reason parallel-paths of the run without the override is not listed on the element",
        ),
        (
            "m02-two-export-lines-override",
            |case| element(case, "r-l2-51")["locationClass"] = json!("generatorSide"),
            "class of row 3",
        ),
        (
            "m02-two-export-lines-override",
            |case| remove(element(case, "r-l2-51"), "locationClass"),
            "an element evaluated without a split states its application and the class",
        ),
        (
            "m02-two-export-lines-override",
            |case| element(case, "r-l1-21")["locationClass"] = json!("interconnection"),
            "class of row 3",
        ),
        // The criterion entered by an override (architecture 9.4, items 2
        // and 5): the option is marked, no other option is, and it is
        // evaluated once.
        (
            "m03-self-contained-override-without-gsu",
            |case| remove(&mut element(case, "r-g1-21")["options"]["1a"], "enteredCriterion"),
            "enteredCriterion is stated",
        ),
        (
            "m04-override-21-at-uat",
            |case| element(case, "r-uat-21")["options"]["1a"]["enteredCriterion"] = json!(false),
            "enteredCriterion is stated",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| element(case, "r-l2-51")["options"]["15a"]["enteredCriterion"] = json!(true),
            "enteredCriterion without a criterion that an applied override enters",
        ),
        (
            "m02-two-export-lines-override",
            |case| element(case, "r-l2-51")["options"]["15a"]["enteredCriterion"] = json!(true),
            "enteredCriterion without a criterion that an applied override enters",
        ),
        (
            "m03-self-contained-override-without-gsu",
            |case| {
                element(case, "r-g1-21")["options"]["1a"]["governingConfigurationId"] = json!("g1")
            },
            "is evaluated once",
        ),
        // An own evaluation where the tool has a verdict (architecture
        // 16.4): it is neither "Evaluated by the user" nor left standing
        // without the Error.
        (
            "m06-own-evaluation",
            |case| {
                remove(&mut case["expected"], "summary");
                let element = element(case, "r-gsu-h-51");
                element["status"] = json!("entityEvaluated");
                element["statusCode"] = json!("own-evaluation");
                element["statusText"] = json!("Evaluated by the user");
                element["byOverride"] = json!(true);
            },
            "an own evaluation beside a status of the tool that it cannot replace",
        ),
        (
            "m06-own-evaluation",
            |case| element(case, "r-gsu-h-51")["diagnostics"] = json!([]),
            "raises override-invalid, and the element is Incomplete, model-error",
        ),
        (
            "m06-own-evaluation",
            |case| element(case, "r-gsu-h-51")["statusCode"] = json!("inputs-missing"),
            "raises override-invalid, and the element is Incomplete, model-error",
        ),
        // The notes of the user and the assumption of the user in the
        // record (architecture 22.4).
        (
            "m09-basis-record",
            |case| remove(&mut case["expected"], "notes"),
            "expected.notes is not the notes of the user that the record attaches",
        ),
        (
            "m09-basis-record",
            |case| case["expected"]["notes"]["choice:capability-sum"]["current"] = json!(true),
            "expected.notes is not the notes of the user that the record attaches",
        ),
        (
            "m09-basis-record",
            |case| remove(&mut case["expected"], "orphanNotes"),
            "expected.orphanNotes is not the notes of the user whose entry is not in the record",
        ),
        (
            "m09-basis-record",
            |case| {
                case["project"]["basisNotes"][0]["entry"] = json!("assumption:uat-is-a-load");
                case["expected"]["notes"] = json!({
                    "assumption:uat-is-a-load": { "current": false },
                    "choice:capability-sum": { "current": false },
                });
            },
            "the record of the calculation does not hold that entry",
        ),
        (
            "m09-basis-record",
            |case| case["expected"]["diagnostics"] = json!([]),
            "expected.diagnostics lacks basis-note-stale",
        ),
        (
            "m09-basis-record",
            |case| case["expected"]["basis"]["user:ua-line-outage"]["state"] = json!("R-L1"),
            "basis entry user:ua-line-outage: state",
        ),
        (
            "m09-basis-record",
            |case| {
                case["expected"]["basis"]["user:ua-other"] = json!({ "source": "userSelected" })
            },
            "basis entry user:ua-other: the record has no such entry",
        ),
        (
            "m09-basis-record",
            |case| {
                case["expected"]["basis"]["input:installed-ratio-source"]["state"] =
                    json!("ct-l2=fieldVerified")
            },
            "the stated source of the installed ratio of ct-l2",
        ),
        (
            "m08-unit-behind-open-breaker",
            |case| {
                case["expected"]["basis"]["assumption:switching-state-as-drawn"]["state"] =
                    json!("")
            },
            "basis entry assumption:switching-state-as-drawn: state",
        ),
        (
            "m11-lower-real-power-in-the-1x1-states",
            |case| {
                case["expected"]["basis"]["configurations"]["state"] = json!("dep:stg=ctg1+ctg2")
            },
            "basis entry configurations: state",
        ),
        // The keys of the basis by the rules of architecture 22.1 to 22.3
        // (`check_basis_keys`): an entry that a calculated option rests on
        // is listed, and it is not listed where nothing rests on it.
        (
            "m01-two-export-lines-all-generation",
            |case| unlist(case, "r-l2-51", "assumption:strict-comparison"),
            "assumption:strict-comparison is not listed",
        ),
        (
            "m07-not-subject-on-only-path",
            |case| unlist(case, "r-line-51", "assumption:setting-compared-as-set"),
            "assumption:setting-compared-as-set is not listed",
        ),
        (
            "m11-lower-real-power-in-the-1x1-states",
            |case| unlist(case, "r-gsub-h-21", "assumption:distance-tested-along-load-ray"),
            "assumption:distance-tested-along-load-ray is not listed",
        ),
        (
            "m10-reactive-devices-choice-exclude",
            |case| unlist(case, "r-gsu-l-51", "assumption:calculated-voltage-flow-of-the-zone"),
            "assumption:calculated-voltage-flow-of-the-zone is not listed",
        ),
        (
            "scope-g-asynchronous-one-symbol",
            |case| unlist(case, "r-mt-l-51", "assumption:in-service-units-at-full-criterion"),
            "assumption:in-service-units-at-full-criterion is not listed",
        ),
        (
            "m02-two-export-lines-override",
            |case| list(case, "r-l1-21", "assumption:strict-comparison"),
            "assumption:strict-comparison is listed, and it is listed on an element with at least one calculated option",
        ),
        (
            "m06-own-evaluation",
            |case| list(case, "r-gsu-h-51vc", "assumption:time-delay-not-credited"),
            "assumption:time-delay-not-credited is listed, and",
        ),
        (
            "m04-override-21-at-uat",
            |case| list(case, "r-uat-21", "assumption:nominal-voltage-is-system-nominal"),
            "assumption:nominal-voltage-is-system-nominal is listed, and",
        ),
        (
            "m03-self-contained-override-without-gsu",
            |case| list(case, "r-g1-21", "assumption:in-service-units-at-full-criterion"),
            "assumption:in-service-units-at-full-criterion is listed, and",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:calculated-voltage-per-unit-convention"),
            "assumption:calculated-voltage-per-unit-convention is listed, and",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:closed-form-calculated-voltage"),
            "no option of the element has a calculated voltage",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:distance-tested-along-load-ray"),
            "assumption:distance-tested-along-load-ray is listed, and",
        ),
        (
            "scope-b-1x1-shared-bus",
            |case| list(case, "r-ctg-51v", "assumption:limit-from-criterion-and-voltage"),
            "assumption:limit-from-criterion-and-voltage is listed, and",
        ),
        // The cut, the configurations and the place of the element.
        (
            "m04-override-21-at-uat",
            |case| unlist(case, "r-uat-21-z2", "assumption:uat-is-a-load"),
            "assumption:uat-is-a-load is listed on an element whose cut is made, when the project holds a transformer of role uat",
        ),
        // The transformer the user entered as a UAT: on record on every
        // element at its high-voltage terminals, and on no other.
        (
            "m15-auxiliary-transformer-of-a-synchronous-condenser",
            |case| unlist(case, "r-aux-b-51", "input:transformer-role-uat"),
            "input:transformer-role-uat is listed on an element of the location class uat, and on no other",
        ),
        (
            "m15-auxiliary-transformer-of-a-synchronous-condenser",
            |case| list(case, "r-sst-51", "input:transformer-role-uat"),
            "input:transformer-role-uat is listed on an element of the location class uat, and on no other",
        ),
        (
            "m08-unit-behind-open-breaker",
            |case| unlist(case, "r-gsu-h-51", "assumption:switching-state-as-drawn"),
            "assumption:switching-state-as-drawn is not listed",
        ),
        // The entries and inputs that rest on a calculated option of one
        // kind, and the neutral-side CT.
        (
            "v09-option-5b-vector-sum",
            |case| unlist(case, "rf-50", "input:capability-curve-interpolation"),
            "input:capability-curve-interpolation is not listed, and it is listed on an element with a calculated Option 5b",
        ),
        (
            "v09-option-5b-vector-sum",
            |case| list(case, "rt-51", "input:capability-curve-interpolation"),
            "input:capability-curve-interpolation is listed, and it is listed on an element with a calculated Option 5b",
        ),
        (
            "v09-option-5b-vector-sum",
            |case| unlist(case, "rt-51", "assumption:asynchronous-criterion-at-rated-power-factor"),
            "assumption:asynchronous-criterion-at-rated-power-factor is not listed",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:asynchronous-criterion-at-rated-power-factor"),
            "assumption:asynchronous-criterion-at-rated-power-factor is listed, and",
        ),
        (
            "v03-remote-end-relay",
            |case| unlist(case, "rp-21", "input:simulation-bounds-every-configuration"),
            "input:simulation-bounds-every-configuration is not listed, and it is listed on an element whose simulation results name no configuration",
        ),
        (
            "v03-remote-end-relay",
            |case| unlist(case, "rp-21", "assumption:simulation-at-real-power-basis"),
            "assumption:simulation-at-real-power-basis is not listed",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:simulation-at-real-power-basis"),
            "assumption:simulation-at-real-power-basis is listed, and",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:uat-measurement-at-real-power-basis"),
            "no transformer of the project holds a measurement",
        ),
        (
            "vb06-neutral-side-cts-in-series",
            |case| unlist(case, "rb-51", "assumption:neutral-side-ct-measures-its-unit"),
            "assumption:neutral-side-ct-measures-its-unit is listed on an element whose cut is made and holds a neutral-side CT",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:neutral-side-ct-measures-its-unit"),
            "assumption:neutral-side-ct-measures-its-unit is listed on an element whose cut is made and holds a neutral-side CT",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| unlist(case, "r-l1-21", "configurations"),
            "assumption:most-restrictive-configuration-governs is listed on an element that lists the entry configurations",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| {
                unlist(case, "r-l1-21", "configurations");
                unlist(case, "r-l1-21", "assumption:most-restrictive-configuration-governs");
            },
            "configurations is not listed, and it is listed on an element with an option evaluated per configuration",
        ),
        (
            "m03-self-contained-override-without-gsu",
            |case| {
                list(case, "r-g1-21", "configurations");
                list(case, "r-g1-21", "assumption:most-restrictive-configuration-governs");
            },
            "no option of the element is evaluated for a configuration",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l1-21", "assumption:distance-orientation-tested"),
            "the element is no 21 directed toward the generation or without a direction",
        ),
        (
            "m05-override-across-families",
            |case| list(case, "r-gsu-h-51", "assumption:row-of-nearest-relay-type"),
            "is no row written for another relay type",
        ),
        (
            "m08-unit-behind-open-breaker",
            |case| list(case, "r-gsu-l-51", "assumption:hybrid-sum-away-from-gsu"),
            "row 7 of section 6 does not decide the element",
        ),
        (
            "m11-lower-real-power-in-the-1x1-states",
            |case| list(case, "r-tie-51", "assumption:larger-of-nameplate-and-reported-mva"),
            "with an asynchronous resource among its relevant units",
        ),
        (
            "m11-lower-real-power-in-the-1x1-states",
            |case| list(case, "r-gsub-h-51", "input:elected-mw"),
            "input:elected-mw is listed on an element with a unit whose elected Real Power is entered",
        ),
        (
            "m08-unit-behind-open-breaker",
            |case| list(case, "r-gsu-h-51", "assumption:loads-not-subtracted"),
            "the project holds no such equipment or entry: a load or a transformer of role uat",
        ),
        (
            "m04-override-21-at-uat",
            |case| list(case, "r-uat-21", "assumption:loads-not-subtracted"),
            "the override enters the criterion and the voltage, which take the place of the entry",
        ),
        (
            "m09-basis-record",
            |case| {
                remove(&mut case["expected"]["basis"], "input:installed-ratio-source");
                unlist(case, "r-l2-51", "input:installed-ratio-source");
            },
            "input:installed-ratio-source is listed on an element that uses a mismatched ratio",
        ),
        (
            "m09-basis-record",
            |case| list(case, "r-l1-21", "input:installed-ratio-source"),
            "input:installed-ratio-source is listed on an element that uses a mismatched ratio",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:manufacturer-curve-constants"),
            "its relay has no preset and its curve is of no manufacturer's family",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:exclusion-7-check"),
            "the element does not claim that exclusion",
        ),
        // The choices on the elements they affected (architecture 22.2).
        (
            "m01-two-export-lines-all-generation",
            |case| element(case, "r-l1-21")["split"] = json!("split"),
            "choice:parallel-export-paths is listed on an element on one of several export paths",
        ),
        (
            "m11-lower-real-power-in-the-1x1-states",
            |case| element(case, "r-tie-51")["split"] = json!("bothSidesReachGrid"),
            "choice:parallel-export-paths is not listed",
        ),
        (
            "m10-reactive-devices-choice-exclude",
            |case| {
                list(case, "r-gsu-l-51", "assumption:reactive-devices-in-every-configuration")
            },
            "under the option exclude the device is in no criterion",
        ),
        (
            "m10-reactive-devices-choice-exclude",
            |case| element(case, "r-gsu-l-51")["diagnostics"] = json!([]),
            "names the devices that were left out",
        ),
        (
            "m10-reactive-devices-choice-add-at-130-percent",
            |case| {
                unlist(case, "r-gsu-l-51", "assumption:reactive-devices-in-every-configuration")
            },
            "with a calculated option whose criterion includes the device under the option addAt130Percent",
        ),
        (
            "m10-reactive-devices-choice-add-at-130-percent",
            |case| {
                element(case, "r-gsu-l-51")["diagnostics"] =
                    json!(["reactive-device-not-in-synchronous-criterion"])
            },
            "is raised under the option exclude alone",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "choice:reactive-devices-with-synchronous"),
            "is listed on an element with a reactive device in its part behind",
        ),
        // The trace of the choice on reactive devices cannot leave the
        // element: the default decides the verdict of the one case and the
        // other option that of the other (architecture 22.2).
        (
            "m10-reactive-devices-choice-exclude",
            |case| {
                unlist(case, "r-gsu-l-51", "choice:reactive-devices-with-synchronous");
                remove(&mut case["expected"]["basis"], "choice:reactive-devices-with-synchronous");
            },
            "choice:reactive-devices-with-synchronous is not listed",
        ),
        (
            "m10-reactive-devices-choice-add-at-130-percent",
            |case| {
                unlist(case, "r-gsu-l-51", "choice:reactive-devices-with-synchronous");
                remove(&mut case["expected"]["basis"], "choice:reactive-devices-with-synchronous");
            },
            "choice:reactive-devices-with-synchronous is not listed",
        ),
        // An override across the families is never a verdict (architecture
        // 16.4, rule 1): the distance element with an overcurrent option,
        // stated as if the override had been applied.
        (
            "m05-override-across-families",
            |case| {
                let stated = element(case, "r-gsu-h-21");
                stated["status"] = json!("compliant");
                stated["statusCode"] = json!("meets-option");
                stated["statusText"] = json!("Compliant (override)");
                stated["byOverride"] = json!(true);
                stated["diagnostics"] = json!([]);
                remove(stated, "diagnosticsAt");
                stated["options"]["14a"]["governing"] = json!(true);
                stated["governingOption"] = json!("14a");
                stated["governingBasis"] = json!("elected");
                case["expected"]["summary"]["compliantByOverride"] = json!(1);
                case["expected"]["summary"]["incomplete"] = json!(1);
            },
            "the option 15a that the override names lies outside the family of the element",
        ),
        (
            "m05-override-across-families",
            |case| remove(element(case, "r-gsu-h-51"), "diagnosticsAt"),
            "override-invalid is raised at elementOverride.option",
        ),
        // The self-check of a statement and the outcome without it
        // (architecture 16.4).
        (
            "m07-not-subject-on-only-path",
            |case| {
                let stated = element(case, "r-line-51");
                stated["diagnostics"] = json!([]);
                remove(stated, "diagnosticsAt");
            },
            "statement-on-only-path is raised at elementOverride.statementType",
        ),
        (
            "m07-not-subject-on-only-path",
            |case| remove(element(case, "r-line-51"), "diagnosticsAt"),
            "statement-on-only-path is raised at elementOverride.statementType",
        ),
        (
            "m07-not-subject-on-only-path",
            |case| {
                let without = &mut element(case, "r-line-51")["overrideResult"]["withoutOverride"];
                without["status"] = json!("compliant");
                without["statusCode"] = json!("meets-option");
                without["marginPercent"] = json!(8.4);
            },
            "the options of that run, which the element lists, do not give it",
        ),
        (
            "m07-not-subject-on-only-path",
            |case| {
                element(case, "r-line-51")["overrideResult"]["withoutOverride"]["marginPercent"] =
                    json!(-3.0)
            },
            "withoutOverride.marginPercent is the margin of the option that governs",
        ),
        // A self-contained override and the Errors it sets aside
        // (architecture 16.4, rule 7).
        (
            "m03-self-contained-override-without-gsu",
            |case| element(case, "r-g1-21")["overrideResult"]["selfContained"] = json!(false),
            "overrideResult.selfContained",
        ),
        (
            "m03-self-contained-override-without-gsu",
            |case| element(case, "r-g1-21")["diagnostics"] = json!([]),
            "the Error no-gsu-on-path of the run without the override is not in the diagnostics",
        ),
        (
            "m03-self-contained-override-without-gsu",
            |case| element(case, "r-g1-51")["diagnostics"] = json!([]),
            "the code model-error without an Error among the diagnostics",
        ),
        (
            "m03-self-contained-override-without-gsu",
            |case| {
                let stated = element(case, "r-g1-51");
                stated["status"] = json!("compliant");
                stated["statusCode"] = json!("meets-option");
                case["expected"]["summary"]["compliant"] = json!(1);
                case["expected"]["summary"]["incomplete"] = json!(0);
            },
            "a verdict beside the Error no-gsu-on-path of the derivation",
        ),
        // What the project shows and the expectation must state
        // (architecture 11.3, 5.4 and 5.3).
        (
            "m09-basis-record",
            |case| element(case, "r-l2-51")["diagnostics"] = json!([]),
            "ct-ratio-mismatch is raised",
        ),
        (
            "m09-basis-record",
            |case| element(case, "r-l1-21")["diagnostics"] = json!(["ct-ratio-mismatch"]),
            "ct-ratio-mismatch is stated",
        ),
        (
            "m08-unit-behind-open-breaker",
            |case| {
                element(case, "r-gsu-h-51")["diagnostics"] =
                    json!(["generating-unit-not-connected"])
            },
            "open-device-bounds-element is raised: brk-g2 is drawn open",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| remove(element(case, "r-l1-21"), "split"),
            "the outcome of the cut is not stated",
        ),
        // A limit that the criterion and the voltage beside it do not give
        // (architecture 9.4), restated with its secondary value and margin.
        (
            "m10-reactive-devices-choice-exclude",
            |case| {
                let option = &mut element(case, "r-gsu-l-51")["options"]["8b"];
                option["limit"] = json!(40000.0);
                option["limitSecondary"] = json!(8.0);
                option["limitInSettingUnit"] = json!(8.001);
                option["marginPercent"] = json!(2.5);
                option["outcomes"][0]["limit"] = json!(40000.0);
                option["outcomes"][0]["marginPercent"] = json!(2.5);
            },
            "is not that of the criterion and the voltage stated beside it",
        ),
        (
            "m12-setting-equal-to-its-limit",
            |case| {
                element(case, "r-g1a-51v")["options"]["3"]["outcomes"][0]["limit"] = json!(10.36)
            },
            "is not that of the criterion and the voltage stated beside it",
        ),
        // A setting equal to its limit does not pass (architecture 10.2):
        // the margin is 0 and the option is not met.
        (
            "m12-setting-equal-to-its-limit",
            |case| {
                let option = &mut element(case, "r-g1a-51v")["options"]["3"];
                option["met"] = json!(true);
                option["outcomes"][0]["met"] = json!(true);
            },
            "does not have the sign of the outcome",
        ),
        (
            "m12-setting-equal-to-its-limit",
            |case| element(case, "r-g1a-51v")["options"]["3"]["limitInSettingUnit"] = json!(86.25),
            "the entered setting against the bound 86.25 in its unit does not give the outcome stated",
        ),
        // The self-check of a calculation override (architecture 16.4, rule
        // 10): the Warning beside a value that relaxes the limit.
        (
            "m13-override-less-restrictive",
            |case| {
                let stated = element(case, "r-gsu-h-51");
                stated["diagnostics"] = json!([]);
                remove(stated, "diagnosticsAt");
            },
            "override-less-restrictive is raised at elementOverride.load",
        ),
        (
            "m13-override-less-restrictive",
            |case| {
                element(case, "r-gsu-h-21")["overrideResult"]["compared"]["voltageKv"]["ratio"] =
                    json!(0.9)
            },
            "overrideResult.compared.voltageKv.ratio",
        ),
        // The role of a transformer: listed by the part behind, and the
        // state by the role that the project holds (architecture 22.3).
        (
            "m15-auxiliary-transformer-of-a-synchronous-condenser",
            |case| list(case, "r-aux-a-51", "input:transformer-role-other"),
            "input:transformer-role-other is listed on an element with a winding of a transformer of role other in its part behind, and on no other",
        ),
        (
            "m15-auxiliary-transformer-of-a-synchronous-condenser",
            |case| {
                unlist(case, "r-sst-51", "input:transformer-role-other");
                remove(&mut case["expected"]["basis"], "input:transformer-role-other");
            },
            "input:transformer-role-other is listed on an element with a winding of a transformer of role other in its part behind, and on no other",
        ),
        (
            "m15-auxiliary-transformer-of-a-synchronous-condenser",
            |case| {
                case["expected"]["basis"]["input:transformer-role-uat"]["state"] = json!("sst=uat")
            },
            "state: one item for each transformer of the role that an element uses",
        ),
        (
            "scope-a-single-unit",
            |case| remove(&mut case["expected"]["basis"]["input:transformer-role-uat"], "state"),
            "state: one item for each transformer of the role that an element uses",
        ),
        // The voltage of the synchronous option where no synchronous unit
        // is in service (architecture 9.4).
        (
            "m16-hybrid-pairs-with-a-simulated-option",
            |case| unlist(case, "r-gsu-l-51", "assumption:hybrid-voltage-of-synchronous-option"),
            "assumption:hybrid-voltage-of-synchronous-option is listed on an element under a hybrid application",
        ),
        (
            "m01-two-export-lines-all-generation",
            |case| list(case, "r-l2-51", "assumption:hybrid-voltage-of-synchronous-option"),
            "the application of the element is not hybrid",
        ),
        // The impedance used: the X/R of a reading that is linear in the
        // MVA, the 100 MVA point without a reading between two points, a
        // pure reactance, and the end of the curve not reported.
        (
            "m18-typical-x-over-r-read-from-the-curve",
            |case| element(case, "r-g1-51")["impedanceUsed"][0]["xOverR"] = json!(32.3176),
            "impedanceUsed.xOverR of gsu is not the value of the kernel",
        ),
        (
            "m18-typical-x-over-r-read-from-the-curve",
            |case| element(case, "r-g1-51")["impedanceUsed"][0]["xOverR"] = json!(32.3),
            "impedanceUsed.xOverR of gsu is not the value of the kernel",
        ),
        (
            "m18-typical-x-over-r-read-from-the-curve",
            |case| element(case, "r-g1-51")["impedanceUsed"][0]["source"] = json!("pureReactance"),
            "impedanceUsed.source of gsu",
        ),
        (
            "m19-typical-x-over-r-beyond-the-end-of-the-curve",
            |case| element(case, "r-g1-51")["impedanceUsed"][0]["outOfRange"] = json!(false),
            "impedanceUsed.outOfRange of gsu",
        ),
        (
            "m18-typical-x-over-r-read-from-the-curve",
            |case| {
                let entry = &mut case["project"]["nodes"][2]["component"]["impedance"]["entry"];
                entry["resistance"]["coolingClass"] = json!("ofaf");
            },
            "impedanceUsed.lookupMva of gsu is not the value of the kernel",
        ),
    ];
    let paths = written_paths();
    // Every row is tried, and the rows that do not fail as named are
    // reported together.
    let mut wrong = Vec::new();
    for (name, alter, message) in rows {
        let text = CASES.iter().find(|(case, _)| case == name).unwrap().1;
        let mut case: Value = serde_json::from_str(text).unwrap();
        alter(&mut case);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_case(name, &case, &paths)
        }));
        let Err(payload) = outcome else {
            wrong.push(format!("{name}: the altered fixture passes ({message})"));
            continue;
        };
        let failure = payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string()))
            .unwrap_or_default();
        if !failure.contains(message) {
            wrong.push(format!(
                "{name}: the altered fixture fails with\n  {failure}\ninstead of\n  {message}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// A case of the list, as a value and with its project loaded.
fn loaded_case(name: &str) -> (Value, Project) {
    let text = (CASES.iter())
        .find(|(case, _)| *case == name)
        .unwrap_or_else(|| panic!("no case {name}"))
        .1;
    let case: Value = serde_json::from_str(text).unwrap();
    let project = load_project(&case["project"].to_string()).unwrap().project;
    (case, project)
}

/// The cases of the calculated voltage of a two-winding GSU, read by the
/// kernels of `calc::xfmr` (architecture 8.4 and 8.5): the impedance of
/// the entry, the closed form on the flow of the unit, and from the
/// voltage the limit of Option 2b. The contract of the cases holds their
/// form; this holds their numbers, their Warning and their Error.
#[test]
fn the_cases_of_the_calculated_voltage_are_those_of_the_kernels() {
    use crate::calc::xfmr::{
        low_side_voltage_exact, per_unit_power, transformer_impedance, ExactVoltageError,
        FieldProblem, ImpedanceField,
    };
    use crate::result::Unit;
    enum Outcome {
        Voltage,
        NoSolution,
        Refused,
    }
    for (name, outcome) in [
        (
            "m17-load-beyond-the-largest-load-of-the-gsu",
            Outcome::NoSolution,
        ),
        ("m18-typical-x-over-r-read-from-the-curve", Outcome::Voltage),
        (
            "m19-typical-x-over-r-beyond-the-end-of-the-curve",
            Outcome::Voltage,
        ),
        ("m20-impedance-base-beyond-its-hard-range", Outcome::Refused),
    ] {
        let (case, project) = loaded_case(name);
        let component = |id: &str| {
            &(project.nodes.iter())
                .find(|n| n.id == id)
                .unwrap_or_else(|| panic!("{name}: no node {id}"))
                .component
        };
        let (Component::Grid(grid), Component::Transformer2W(gsu), Component::SyncGenerator(unit)) =
            (component("grid"), component("gsu"), component("g1"))
        else {
            panic!("{name}: the plant is not a unit behind a two-winding GSU");
        };
        let expected = &case["expected"]["elements"]["r-g1-51"];
        let option = &expected["options"]["2b"];
        let raised = strings(&expected["diagnostics"]);
        // The flow of the unit without margin: its Real Power and 150 %
        // of its nameplate Real Power as Reactive Power (architecture 8.5).
        let p = unit.gross_mw_reported.unwrap();
        let q = 1.5 * unit.nameplate_mva.unwrap() * unit.rated_pf.unwrap();
        let impedance = transformer_impedance(&gsu.impedance);
        if let Outcome::Refused = outcome {
            let error = impedance.unwrap_err();
            assert!(error.missing.is_empty(), "{name}");
            let [invalid] = error.invalid[..] else {
                panic!("{name}: {error}");
            };
            assert_eq!(invalid.field, ImpedanceField::BaseMva, "{name}");
            assert!(
                matches!(invalid.problem, FieldProblem::OutOfRange { .. }),
                "{name}"
            );
            assert_eq!(option["availability"], "invalidInputs", "{name}");
            assert_eq!(raised, ["value-out-of-range"], "{name}");
            assert!(expected.get("impedanceUsed").is_none(), "{name}");
            continue;
        }
        let impedance = impedance.unwrap();
        let flow = per_unit_power(p, q, impedance.base_mva).unwrap();
        let voltage = low_side_voltage_exact(flow, impedance.z_pu());
        if let Outcome::NoSolution = outcome {
            assert!(
                matches!(voltage, Err(ExactVoltageError::Infeasible { .. })),
                "{name}: {voltage:?}"
            );
            assert_eq!(option["availability"], "notAvailable", "{name}");
            assert_eq!(raised, ["voltage-solution-infeasible"], "{name}");
            continue;
        }
        let voltage = voltage.unwrap().v_ls_abs_pu;
        let Some(DetcEntry::Fitted(detc)) = &gsu.detc else {
            panic!("{name}: the tap in service");
        };
        let kv =
            voltage * grid.nominal_kv.unwrap() * gsu.lv_kv.unwrap() / detc.in_service_kv.unwrap();
        let limit = 1000.0 * 1.15 * (p * p + q * q).sqrt() / (3.0_f64.sqrt() * kv);
        assert_eq!(option["availability"], "available", "{name}");
        let stated = &option["outcomes"][0];
        for (key, unit, value) in [
            ("voltagePu", Unit::PerUnit, voltage),
            ("voltageKv", Unit::Kv, kv),
            ("limit", Unit::APrimary, limit),
        ] {
            let decimals = decimals_of(unit, value);
            assert_eq!(
                format!("{:.decimals$}", stated[key].as_f64().unwrap()),
                format!("{value:.decimals$}"),
                "{name}: {key} of Option 2b"
            );
        }
        assert_eq!(option["limit"], stated["limit"], "{name}");
        // The Warning of the end of the curve, exactly where the kernel
        // held the end value.
        assert_eq!(
            raised.iter().any(|code| code == "typical-xr-out-of-range"),
            impedance.out_of_range(),
            "{name}"
        );
        // The case states the impedance used; `check_case` holds it
        // against the same kernel.
        assert_eq!(expected["impedanceUsed"][0]["transformer"], "gsu", "{name}");
    }
}

/// The case of the condenser auxiliary transformer shows the rule it is
/// cited for (architecture 9.4): a complete measurement is entered, no
/// generating unit can be named, and Option 13b is `missingInputs` at
/// `component.associatedUnits`. Calculated from the measurement alone,
/// Option 13b would be met by both relays.
#[test]
fn the_condenser_case_enters_a_measurement_and_names_no_unit() {
    let (case, project) = loaded_case("m15-auxiliary-transformer-of-a-synchronous-condenser");
    let transformer = (project.nodes.iter())
        .find_map(|n| match &n.component {
            Component::Transformer2W(transformer) if n.id == "aux-sc" => Some(transformer),
            _ => None,
        })
        .unwrap();
    assert_eq!(transformer.role, Some(TransformerRole::Uat));
    assert!(transformer.associated_units.is_empty());
    let measurement = transformer.uat_measurement.as_ref().unwrap();
    let current = measurement.current_a.unwrap();
    assert!(measurement.generator_mw.is_some());
    assert!(!measurement.reference.is_empty() && !measurement.date.is_empty());
    for (id, status) in [("r-aux-a-51", "compliant"), ("r-aux-b-51", "nonCompliant")] {
        let expected = &case["expected"]["elements"][id];
        assert_eq!(expected["status"], status, "{id}");
        assert_eq!(expected["measurement"], "incomplete", "{id}");
        assert_eq!(
            expected["missing"],
            json!([{ "at": "aux-sc", "path": "component.associatedUnits" }]),
            "{id}"
        );
        assert_eq!(
            expected["options"]["13b"]["availability"], "missingInputs",
            "{id}"
        );
        // 150 % of the measured current is below the pickup: a tool that
        // calculated Option 13b without a named unit would pass both.
        let pickup = expected["settings"]["pickup"]["actualPrimary"]
            .as_f64()
            .unwrap();
        assert!(pickup > 1.5 * current, "{id}");
    }
}

/// The two rules for a simulation result that the owner decided on
/// 2026-12-24, each on its unfavourable side (architecture 8.7). m11: a
/// result that started from the lower Real Power of the 1x1 is entered
/// for the 2x1 and makes Option 15b `invalidInputs`. m16: the result used
/// for the resources alone started from 0 MW, below the Real Power of the
/// synchronous unit, and holds 0 Mvar; it is checked against the sum of
/// its own configuration.
#[test]
fn the_simulation_cases_hold_the_unfavourable_side() {
    let simulations = |project: &Project, element: &str| -> Vec<SimulationResult> {
        (project.nodes.iter())
            .flat_map(|n| protective_elements(&n.component))
            .find(|e| e.id == element)
            .unwrap_or_else(|| panic!("no element {element}"))
            .simulations
            .clone()
    };
    let (case, project) = loaded_case("m11-lower-real-power-in-the-1x1-states");
    let entries = simulations(&project, "r-gsub-hb-51");
    let for_2x1 = (entries.iter())
        .find(|entry| entry.configuration_id.as_deref() == Some("ctg1+ctg2+stg"))
        .unwrap();
    let expected = &case["expected"]["elements"]["r-gsub-hb-51"];
    // The 2x1 of the element holds the steam turbine at its full basis.
    let full = (project.nodes.iter())
        .find_map(|n| match &n.component {
            Component::SyncGenerator(unit) if n.id == "stg" => unit.gross_mw_reported,
            _ => None,
        })
        .unwrap();
    assert_eq!(strings(&expected["unitsBehind"]), ["stg"]);
    assert!(for_2x1.initial_mw.unwrap() < full);
    assert_eq!(expected["options"]["15b"]["availability"], "invalidInputs");
    assert_eq!(strings(&expected["diagnostics"]), ["simulation-not-usable"]);
    assert_eq!(expected["governingOption"], "15a");
    // The same result is used where it belongs, on the other relay.
    let used = &case["expected"]["elements"]["r-gsub-h-51"]["options"]["15b"];
    assert_eq!(used["availability"], "available");

    let (case, project) = loaded_case("m16-hybrid-pairs-with-a-simulated-option");
    let unit_mw = (project.nodes.iter())
        .find_map(|n| match &n.component {
            Component::SyncGenerator(unit) if n.id == "g1" => unit.gross_mw_reported,
            _ => None,
        })
        .unwrap();
    for (id, expected) in case["expected"]["elements"].as_object().unwrap() {
        let entries = simulations(&project, id);
        let alone: Vec<&SimulationResult> = (entries.iter())
            .filter(|entry| entry.configuration_id.as_deref() == Some("bess"))
            .collect();
        let [alone] = alone[..] else {
            panic!("{id}: one result for the resources alone");
        };
        assert_eq!(
            (alone.max_mvar, alone.initial_mw),
            (Some(0.0), Some(0.0)),
            "{id}"
        );
        assert!(alone.initial_mw.unwrap() < unit_mw, "{id}");
        // The option with the simulated voltage is calculated for that
        // configuration, at the voltage of that entry.
        let simulated = (expected["options"].as_object().unwrap().iter())
            .find(|(option, _)| {
                let first = option.split('+').next().unwrap();
                ["7c", "8c", "9c", "14b", "15b", "16b"].contains(&first)
            })
            .unwrap_or_else(|| panic!("{id}: no simulated pair"))
            .1;
        let outcome = (simulated["outcomes"].as_array().unwrap().iter())
            .find(|outcome| outcome["configurationId"] == "bess")
            .unwrap_or_else(|| panic!("{id}: no outcome for the resources alone"));
        let decimals = decimals_of(crate::result::Unit::Kv, alone.coincident_kv.unwrap());
        assert_eq!(
            format!("{:.decimals$}", outcome["voltageKv"].as_f64().unwrap()),
            format!("{:.decimals$}", alone.coincident_kv.unwrap()),
            "{id}"
        );
    }
    // The field rules accept the 0 of such a result on an element, and
    // not on the result of one synchronous unit; the rules say what an
    // entry with 0 Mvar is used for.
    let fields = catalog().fields;
    let least = |path: &str| {
        let rule = (fields.iter()).find(|f| f.path == path).unwrap();
        (rule.min, rule.min_inclusive)
    };
    assert_eq!(least("simulations[].maxMvar"), (Some(0.0), true));
    assert_eq!(least("simulations[].initialMw"), (Some(0.0), true));
    assert!(least("component.fieldForcing.maxMvar").0.unwrap() > 0.0);
    assert!(least("component.fieldForcing.initialMw").0.unwrap() > 0.0);
    let rule = rules_between(
        "### 8.7 Simulated voltage and Reactive Power",
        "### 8.8 Voltage of every option",
    );
    let rule = rule.split_whitespace().collect::<Vec<_>>().join(" ");
    for sentence in [
        "`maxMvar` is above 0 where a synchronous unit behind is in service in the configuration",
        "A result simulated with the resources alone in service holds 0 in `maxMvar` and 0 in `initialMw`",
        "An entry whose `maxMvar` is 0 is used for no configuration with a synchronous unit behind in service",
    ] {
        assert!(rule.contains(sentence), "architecture 8.7: {sentence}");
    }
    // The list of decisions says the same: its point 68 read "simulated
    // Reactive Power, coincident voltage and initial Real Power above 0"
    // after the field rules had come to accept 0 on an element.
    assert!(least("simulations[].coincidentKv").0.unwrap() > 0.0);
    let decisions = flat(ARCHITECTURE);
    assert!(decisions.contains(
        "the Reactive Power and the initial Real Power of a simulation at a synchronous unit above 0, \
         those of a simulation entered at an element from 0, because a case with the asynchronous \
         resources alone in service holds 0 in both (8.7), and the coincident voltage above 0"
    ));
    assert!(!decisions
        .contains("simulated Reactive Power, coincident voltage and initial Real Power above 0"));
}

/// The version 1 file of a migration case, loaded.
fn v1_case(name: &str) -> LoadedProject {
    let text = V1_CASES
        .iter()
        .find(|(case, _)| *case == name)
        .unwrap_or_else(|| panic!("no version 1 case {name}"))
        .1;
    let loaded = load_project(text).unwrap();
    assert_eq!(loaded.migrated_from, Some(1), "{name}");
    // The migrated project is a version 2 file that loads without a word.
    let again = load_project(&serde_json::to_string(&loaded.project).unwrap()).unwrap();
    assert_eq!(again.project, loaded.project, "{name}");
    assert_eq!(again.warnings, [], "{name}");
    loaded
}

/// Path and message of every migration note, in the order written.
fn migration_notes(loaded: &LoadedProject) -> Vec<(&str, &str)> {
    loaded
        .warnings
        .iter()
        .filter(|w| w.code == "migration-note")
        .map(|w| (w.path.as_str(), w.message.as_str()))
        .collect()
}

/// The notes of the step as the migrated project must hold them
/// (architecture 20.3, item 7): every `migration-note` that was reported,
/// in the order reported, and nothing else.
fn migration_notes_of(loaded: &LoadedProject) -> Vec<MigrationNote> {
    (loaded.warnings.iter())
        .filter(|warning| warning.code == "migration-note")
        .map(|warning| MigrationNote {
            path: warning.path.clone(),
            message: warning.message.clone(),
        })
        .collect()
}

/// The messages of the migration notes at one path.
fn notes_at<'a>(loaded: &'a LoadedProject, path: &str) -> Vec<&'a str> {
    migration_notes(loaded)
        .into_iter()
        .filter(|(at, _)| *at == path)
        .map(|(_, message)| message)
        .collect()
}

/// The note of architecture 20.3, item 1, word for word: the step wrote
/// the version 1 default `value` for a key that the file did not hold.
fn default_note(value: &str) -> String {
    format!("Not entered in the version 1 file; the version 1 default {value} was written.")
}

/// Whether a warning is a note of architecture 20.3, item 1.
fn is_default_note(warning: &LoadWarning) -> bool {
    warning.code == "migration-note"
        && (warning.message)
            .starts_with("Not entered in the version 1 file; the version 1 default ")
}

/// Path and message of the notes of architecture 20.3, item 1, sorted.
fn defaults_written(loaded: &LoadedProject) -> Vec<(&str, &str)> {
    let mut notes: Vec<(&str, &str)> = (loaded.warnings.iter())
        .filter(|warning| is_default_note(warning))
        .map(|warning| (warning.path.as_str(), warning.message.as_str()))
        .collect();
    notes.sort_unstable();
    notes
}

/// What the load said beside the notes of architecture 20.3, item 1.
fn beside_defaults(loaded: &LoadedProject) -> Vec<&LoadWarning> {
    (loaded.warnings.iter())
        .filter(|warning| !is_default_note(warning))
        .collect()
}

/// The note that the step leaves where it enters the comparison of the
/// restraint that version 1 made (architecture 20.3, row of
/// `study.restraintEvaluation`).
fn restraint_default_note() -> String {
    default_note("atCalculatedVoltage")
        + " The conversion entered this compliance choice; no user selected it."
}

/// The override that an option elected in version 1 becomes (architecture
/// 20.3): kind `calculation`, the option, nothing else, the four texts
/// empty.
fn elected(option: &str) -> ElementOverride {
    ElementOverride {
        kind: OverrideKind::Calculation,
        application: None,
        option: Some(option.to_string()),
        units_behind: None,
        load: None,
        voltage_kv: None,
        statement_type: None,
        reason: String::new(),
        reference: String::new(),
        by: String::new(),
        date: String::new(),
    }
}

fn has_warning(loaded: &LoadedProject, code: &str, path: &str) -> bool {
    loaded
        .warnings
        .iter()
        .any(|w| w.code == code && w.path == path)
}

fn relay_of<'a>(loaded: &'a LoadedProject, id: &str) -> &'a Relay {
    match &loaded
        .project
        .nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .component
    {
        Component::Relay(relay) => relay,
        _ => panic!("{id} is not a relay"),
    }
}

fn transformer_of<'a>(loaded: &'a LoadedProject, id: &str) -> &'a Transformer2W {
    match &loaded
        .project
        .nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .component
    {
        Component::Transformer2W(transformer) => transformer,
        _ => panic!("{id} is not a two-winding transformer"),
    }
}

#[test]
fn every_v1_case_is_tested() {
    // One test below per file; a file added without a test fails here.
    let tested = [
        "a-lens-angle",
        "b-blinder",
        "c-unnamed-ct",
        "d-unwired-reference",
        "e-defaults",
        "f-tap-changers",
        "g-unknown-keys",
        "h-supervisor",
        "i-no-silent-defaults",
        "j-kind-and-curve",
        "k-statements-not-carried-over",
        "l-line-not-export-only",
        "m-study-choices",
        "n-keys-of-version-2",
        "o-configurations-and-confirmation",
    ];
    let files: Vec<&str> = V1_CASES.iter().map(|(name, _)| *name).collect();
    assert_eq!(files, tested);
    for name in tested {
        let loaded = v1_case(name);
        // Every key of version 1 is carried over, converted or dropped by
        // the step: nothing but a note is left. Reported as unknown are
        // only the keys that version 1 did not know: two that version 2
        // does not know either, and the keys of version 2 that the last
        // two cases hold, eight and three.
        let unknown = loaded
            .warnings
            .iter()
            .filter(|w| w.code == "unknown-field")
            .count();
        let expected = match name {
            "g-unknown-keys" => 2,
            "n-keys-of-version-2" => 8,
            "o-configurations-and-confirmation" => 3,
            _ => 0,
        };
        assert_eq!(unknown, expected, "{name}: {:?}", loaded.warnings);
        assert_eq!(
            loaded.warnings.len() - unknown,
            migration_notes(&loaded).len(),
            "{name}"
        );
    }
}

#[test]
fn v1_lens_angle_is_converted() {
    let loaded = v1_case("a-lens-angle");
    let angles: Vec<Option<f64>> = relay_of(&loaded, "r1")
        .elements
        .iter()
        .map(|e| match &e.function {
            ElementFunction::Distance(d) => d.comparator_angle_deg,
            _ => panic!(),
        })
        .collect();
    // Version 1: 90 = circle, more than 90 = lens. Version 2: less than 90 =
    // lens. A version 1 lens of 120 degrees stays a lens.
    assert_eq!(angles, [Some(60.0), Some(120.0), Some(90.0)]);
    let path = |i: usize| format!("nodes[0].component.elements[{i}].function.comparatorAngleDeg");
    assert!(has_warning(&loaded, "migration-note", &path(0)));
    assert!(has_warning(&loaded, "migration-note", &path(1)));
    assert!(!has_warning(&loaded, "migration-note", &path(2)));
}

#[test]
fn v1_blinder_reach_stays_perpendicular() {
    let loaded = v1_case("b-blinder");
    let ElementFunction::Distance(distance) = &relay_of(&loaded, "r1").elements[0].function else {
        panic!()
    };
    let blinders = distance.blinders.as_ref().unwrap();
    assert_eq!(blinders.measure, BlinderMeasure::Perpendicular);
    assert_eq!(
        (blinders.resistive_reach, blinders.angle_deg),
        (Some(4.0), Some(60.0))
    );
}

#[test]
fn v1_cts_are_never_summed_by_migration() {
    let loaded = v1_case("c-unnamed-ct");
    let relay = relay_of(&loaded, "r1");
    let currents: Vec<&str> = relay
        .inputs
        .iter()
        .filter(|i| matches!(i.config, InputConfig::Current(_)))
        .map(|i| i.id.as_str())
        .collect();
    assert_eq!(currents, ["i", "i2"]);
    let port = |edge: &str| {
        let edge = loaded.project.edges.iter().find(|e| e.id == edge).unwrap();
        (edge.from.node.clone(), edge.to.port.clone())
    };
    // Each CT on its own input: the named one on `i`, the other on `i2`.
    assert_eq!(port("s1"), ("ct1".to_string(), "i".to_string()));
    assert_eq!(port("s2"), ("ct2".to_string(), "i2".to_string()));
    assert_eq!(relay.elements[0].current_inputs, ["i"]);
    // The element that named nothing gets no input: with two inputs version
    // 2 reports the missing choice instead of guessing.
    assert!(relay.elements[1].current_inputs.is_empty());
    assert!(has_warning(
        &loaded,
        "migration-note",
        "nodes[2].component.elements[1].currentInputs"
    ));
    assert!(loaded
        .warnings
        .iter()
        .any(|w| w.path == "nodes[2].component.inputs" && w.message.contains("\"ct2\"")));
    // Every input carries the one ratio that version 1 held for the relay.
    assert!(notes_at(&loaded, "nodes[2].component.inputs")
        .iter()
        .any(|m| m.contains("More than one CT or VT belongs to this relay")));
}

#[test]
fn v1_references_without_wiring_are_reported() {
    let loaded = v1_case("d-unwired-reference");
    let relay = relay_of(&loaded, "r1");
    let inputs = |id: &str| {
        relay
            .elements
            .iter()
            .find(|e| e.id == id)
            .unwrap()
            .current_inputs
            .clone()
    };
    assert_eq!(inputs("wired"), ["i"]);
    // The CT that the element named is wired by the migration, with a note.
    assert_eq!(inputs("unwired"), ["i2"]);
    let added = loaded
        .project
        .edges
        .iter()
        .find(|e| e.from.node == "ct9")
        .expect("a signal edge for the named CT");
    assert_eq!(added.kind, EdgeKind::Signal);
    assert_eq!(
        (
            added.from.port.as_str(),
            added.to.node.as_str(),
            added.to.port.as_str()
        ),
        ("s", "r1", "i2")
    );
    assert!(loaded
        .warnings
        .iter()
        .any(|w| w.path == "nodes[3].component.inputs" && w.message.contains("\"ct9\"")));
    // A name that is not a CT of the file is dropped, with a note.
    for (index, id) in [(2, "ghost"), (3, "wrong-kind")] {
        assert!(inputs(id).is_empty());
        assert!(has_warning(
            &loaded,
            "migration-note",
            &format!("nodes[3].component.elements[{index}].currentInputs")
        ));
    }
}

#[test]
fn v1_defaults_are_written_or_left_open_with_a_note() {
    let loaded = v1_case("e-defaults");
    let relay = relay_of(&loaded, "r1");
    let ElementFunction::Overcurrent(no_family) = &relay.elements[0].function else {
        panic!()
    };
    assert_eq!(
        no_family.curve.as_ref().unwrap().family,
        CurveFamily::IeeeVeryInverse
    );
    assert!(has_warning(
        &loaded,
        "migration-note",
        "nodes[0].component.elements[1].function.curve.definiteTimeS"
    ));
    let restraint = |index: usize| match &relay.elements[index].function {
        ElementFunction::VoltageRestrained(r) => r.restraint.clone(),
        _ => panic!(),
    };
    let points = restraint(2).expect("the version 1 default of 0.25").points;
    assert_eq!((points[1].voltage_pu, points[1].multiple), (0.25, 0.25));
    assert_eq!(restraint(3), None);
    assert!(has_warning(
        &loaded,
        "migration-note",
        "nodes[0].component.elements[3].function.restraint"
    ));
    // Assumptions of version 1 are left open and reported.
    let Component::Breaker(breaker) = &loaded.project.nodes[1].component else {
        panic!()
    };
    assert_eq!(breaker.trip_unit.as_ref().unwrap().plug_a, None);
    assert!(has_warning(
        &loaded,
        "migration-note",
        "nodes[1].component.tripUnit.plugA"
    ));
    let Component::AsyncResource(resource) = &loaded.project.nodes[2].component else {
        panic!()
    };
    assert_eq!(resource.capability_curve, None);
    assert!(has_warning(
        &loaded,
        "migration-note",
        "nodes[2].component.capabilityCurve"
    ));
}

/// Architecture 20.3, items 1 and 7: every value that the step writes for
/// a key the version 1 file did not hold is reported with the note of item
/// 1, word for word, at the path of the key in the migrated file, and
/// every note of the step is in `migrationNotes` of the migrated project.
/// The expected notes of the stored version 1 files were worked out by
/// reading each file against the ten rows of the table, not taken from the
/// output of the step.
///
/// Fails when the step writes one of the ten defaults without the note or
/// with another text or path, when it leaves the note for a key that the
/// file holds, when the path of a note names no value of the migrated
/// project or another value than the note says, when the note of the
/// comparison of the restraint lacks the sentence that no user selected
/// it, and when a note that was reported is not in `migrationNotes`.
#[test]
fn v1_defaults_written_by_the_step_are_noted() {
    let voltage_input = |node: usize, input: usize| {
        (
            format!("nodes[{node}].component.inputs[{input}].config.nominalVoltageBasis"),
            "lineToLine",
        )
    };
    let at = |node: usize, key: &str, value: &'static str| {
        (format!("nodes[{node}].component.{key}"), value)
    };
    let study = || {
        (
            "study.restraintEvaluation".to_string(),
            "atCalculatedVoltage",
        )
    };
    // For each file: the keys of the ten rows that it does not hold. A
    // relay has one current input for each of its CTs and at least one,
    // then one voltage input for each of its VTs and at least one.
    let expected: Vec<(&str, Vec<(String, &str)>)> = vec![
        ("a-lens-angle", vec![study(), voltage_input(0, 1)]),
        ("b-blinder", vec![study(), voltage_input(0, 1)]),
        (
            // Two CTs without a connection; the relay has both.
            "c-unnamed-ct",
            vec![
                study(),
                at(0, "connection", "wye"),
                at(1, "connection", "wye"),
                voltage_input(2, 2),
            ],
        ),
        (
            // The relay has `ct1` by its wire and `ct9` by the name an
            // element gives; the VT is named as a CT and is not one of it.
            "d-unwired-reference",
            vec![
                study(),
                at(0, "connection", "wye"),
                at(1, "connection", "wye"),
                at(2, "ratioSecondary", "1"),
                voltage_input(3, 2),
            ],
        ),
        (
            // A curve without a family; two 51V-R without a voltage unit,
            // the first also without `minimumMultiplier` (the second holds
            // the key, empty: not entered, with another note).
            "e-defaults",
            vec![
                study(),
                voltage_input(0, 1),
                at(0, "elements[0].function.curve.family", "ieeeVeryInverse"),
                at(
                    0,
                    "elements[2].function.voltageUnit",
                    "secondaryVoltsLineToLine",
                ),
                at(0, "elements[2].function.restraint", "0.25"),
                at(
                    0,
                    "elements[3].function.voltageUnit",
                    "secondaryVoltsLineToLine",
                ),
            ],
        ),
        // Every transformer holds its role.
        ("f-tap-changers", vec![study()]),
        ("g-unknown-keys", vec![study(), voltage_input(1, 1)]),
        ("h-supervisor", vec![study(), voltage_input(0, 1)]),
        (
            // A 51V-C without a voltage unit; a CT without secondary
            // current and connection, one without secondary current; a
            // resource without its number of units.
            "i-no-silent-defaults",
            vec![
                study(),
                voltage_input(0, 1),
                at(
                    0,
                    "elements[2].function.voltageUnit",
                    "secondaryVoltsLineToLine",
                ),
                at(1, "secondaryA", "5 A"),
                at(1, "connection", "wye"),
                at(2, "secondaryA", "5 A"),
                at(3, "unitCount", "1"),
            ],
        ),
        (
            "j-kind-and-curve",
            vec![
                study(),
                voltage_input(0, 1),
                at(0, "elements[1].function.curve.family", "ieeeVeryInverse"),
            ],
        ),
        (
            "k-statements-not-carried-over",
            vec![study(), voltage_input(0, 1)],
        ),
        (
            // Two CTs without a connection; `r1` has both, `r2` one.
            "l-line-not-export-only",
            vec![
                study(),
                at(3, "connection", "wye"),
                at(5, "connection", "wye"),
                voltage_input(7, 2),
                voltage_input(8, 1),
            ],
        ),
        // The comparison is entered and the file has no node.
        ("m-study-choices", vec![]),
        (
            "n-keys-of-version-2",
            vec![study(), at(1, "connection", "wye"), voltage_input(2, 1)],
        ),
        // Two generating units and nothing else.
        ("o-configurations-and-confirmation", vec![study()]),
    ];
    let files: Vec<&str> = V1_CASES.iter().map(|(name, _)| *name).collect();
    let listed: Vec<&str> = expected.iter().map(|(name, _)| *name).collect();
    assert_eq!(listed, files);
    // The value at the path of a note in the project as it is written.
    let written_at = |loaded: &LoadedProject, path: &str| -> Value {
        let pointer: String = path
            .split(['.', '[', ']'])
            .filter(|part| !part.is_empty())
            .map(|part| format!("/{part}"))
            .collect();
        (serde_json::to_value(&loaded.project).unwrap())
            .pointer(&pointer)
            .unwrap_or_else(|| panic!("{path} names no value of the migrated project"))
            .clone()
    };
    let check = |name: &str, loaded: &LoadedProject, expected: &[(String, &str)]| {
        let mut expected: Vec<(String, String)> = expected
            .iter()
            .map(|(path, value)| {
                let message = match path.as_str() {
                    "study.restraintEvaluation" => restraint_default_note(),
                    _ => default_note(value),
                };
                (path.clone(), message)
            })
            .collect();
        expected.sort();
        let noted: Vec<(String, String)> = defaults_written(loaded)
            .into_iter()
            .map(|(path, message)| (path.to_string(), message.to_string()))
            .collect();
        assert_eq!(noted, expected, "{name}");
        // Item 7: the notes of the step are in the project, in the order
        // reported, and nothing else is.
        assert_eq!(
            loaded.project.migration_notes,
            migration_notes_of(loaded),
            "{name}"
        );
    };
    for (name, notes) in &expected {
        let loaded = v1_case(name);
        check(name, &loaded, notes);
        // Each note stands at a value that the migrated project holds.
        for (path, _) in notes {
            assert_ne!(written_at(&loaded, path), Value::Null, "{name}: {path}");
        }
    }

    // The ten rows, each in a file that holds none of the keys, and in a
    // file that holds every one of them with another value.
    let file = |study: Value, keys: [Value; 10]| {
        let [ct, vt, two, three, resource, programmed, curve, controlled, restrained, minimum] =
            keys;
        let with = |mut object: Value, keys: &[&Value]| {
            for entered in keys {
                for (key, value) in entered.as_object().unwrap() {
                    object[key.as_str()] = value.clone();
                }
            }
            object
        };
        json!({ "schemaVersion": 1, "study": study, "nodes": [
            { "id": "ct", "component": with(json!({ "type": "ct", "primaryA": 1200.0 }), &[&ct]) },
            { "id": "vt", "component": with(json!({ "type": "vt", "ratioPrimary": 100.0 }), &[&vt]) },
            { "id": "t2", "component": with(json!({ "type": "transformer2W" }), &[&two]) },
            { "id": "t3", "component": with(json!({ "type": "transformer3W" }), &[&three]) },
            { "id": "res", "component": with(json!({ "type": "asyncResource" }), &[&resource]) },
            { "id": "r", "component": {
                "type": "relay",
                "programmed": programmed,
                "elements": [
                    { "id": "e51", "function": {
                        "type": "overcurrent",
                        "curve": with(json!({ "timeDial": 1.0 }), &[&curve])
                    } },
                    { "id": "e51c", "function": with(json!({ "type": "voltageControlled" }), &[&controlled]) },
                    { "id": "e51r", "function": with(json!({ "type": "voltageRestrained" }), &[&restrained, &minimum]) },
                ]
            } },
        ] })
        .to_string()
    };
    let nothing = || json!({});
    let absent = load_project(&file(
        nothing(),
        [
            nothing(),
            nothing(),
            nothing(),
            nothing(),
            nothing(),
            nothing(),
            nothing(),
            nothing(),
            nothing(),
            nothing(),
        ],
    ))
    .unwrap();
    let rows: Vec<(String, &str, Value)> = vec![
        (
            "study.restraintEvaluation".to_string(),
            "atCalculatedVoltage",
            json!("atCalculatedVoltage"),
        ),
        (
            "nodes[0].component.secondaryA".to_string(),
            "5 A",
            json!(5.0),
        ),
        (
            "nodes[0].component.connection".to_string(),
            "wye",
            json!("wye"),
        ),
        (
            "nodes[1].component.ratioSecondary".to_string(),
            "1",
            json!(1.0),
        ),
        ("nodes[2].component.role".to_string(), "gsu", json!("gsu")),
        ("nodes[3].component.role".to_string(), "gsu", json!("gsu")),
        ("nodes[4].component.unitCount".to_string(), "1", json!(1)),
        (
            "nodes[5].component.inputs[1].config.nominalVoltageBasis".to_string(),
            "lineToLine",
            json!("lineToLine"),
        ),
        (
            "nodes[5].component.elements[0].function.curve.family".to_string(),
            "ieeeVeryInverse",
            json!("ieeeVeryInverse"),
        ),
        (
            "nodes[5].component.elements[1].function.voltageUnit".to_string(),
            "secondaryVoltsLineToLine",
            json!("secondaryVoltsLineToLine"),
        ),
        (
            "nodes[5].component.elements[2].function.voltageUnit".to_string(),
            "secondaryVoltsLineToLine",
            json!("secondaryVoltsLineToLine"),
        ),
        (
            "nodes[5].component.elements[2].function.restraint.points[0].multiple".to_string(),
            "0.25",
            json!(0.25),
        ),
    ];
    let notes: Vec<(String, &str)> = rows
        .iter()
        .map(|(path, value, _)| {
            let path = path.trim_end_matches(".points[0].multiple");
            (path.to_string(), *value)
        })
        .collect();
    check("no key of the ten rows", &absent, &notes);
    for (path, _, written) in &rows {
        assert_eq!(written_at(&absent, path), *written, "{path}");
    }
    let entered = load_project(&file(
        json!({ "restraintEvaluation": "atFullVoltage" }),
        [
            json!({ "secondaryA": 1.0, "connection": "delta" }),
            json!({ "ratioSecondary": 2.0 }),
            json!({ "role": "uat" }),
            json!({ "role": "collector" }),
            json!({ "unitCount": 4 }),
            json!({ "nominalVoltageBasis": "lineToNeutral" }),
            json!({ "family": "ieeeExtremelyInverse" }),
            json!({ "voltageUnit": "secondaryVoltsLineToNeutral" }),
            json!({ "voltageUnit": "secondaryVoltsLineToNeutral" }),
            json!({ "minimumMultiplier": 0.3 }),
        ],
    ))
    .unwrap();
    check("every key of the ten rows", &entered, &[]);
    for ((path, _, _), kept) in rows.iter().zip([
        json!("atFullVoltage"),
        json!(1.0),
        json!("delta"),
        json!(2.0),
        json!("uat"),
        json!("collector"),
        json!(4),
        json!("lineToNeutral"),
        json!("ieeeExtremelyInverse"),
        json!("secondaryVoltsLineToNeutral"),
        json!("secondaryVoltsLineToNeutral"),
        json!(0.3),
    ]) {
        assert_eq!(written_at(&entered, path), kept, "{path}");
    }
}

/// Finding V-08: where version 2 dropped a default, the migration writes
/// the version 1 default out (a file-format default the version 1 study
/// was calculated with) or leaves the value open with a note (a value
/// version 1 assumed when nothing was entered).
#[test]
fn v1_values_without_default_are_written_or_left_open() {
    let loaded = v1_case("i-no-silent-defaults");
    let nodes = &loaded.project.nodes;
    let relay = relay_of(&loaded, "r1");
    let offset = |index: usize| match &relay.elements[index].function {
        ElementFunction::Distance(d) => d.offset,
        _ => panic!(),
    };
    // No offset in the file: left open, with a note. Zero in the file: kept.
    assert_eq!(offset(0), None);
    assert!(has_warning(
        &loaded,
        "migration-note",
        "nodes[0].component.elements[0].function.offset"
    ));
    assert_eq!(offset(1), Some(0.0));
    assert!(!has_warning(
        &loaded,
        "migration-note",
        "nodes[0].component.elements[1].function.offset"
    ));
    // Voltage unit: the version 1 default is written, an entered unit kept.
    let ElementFunction::VoltageControlled(controlled) = &relay.elements[2].function else {
        panic!()
    };
    assert_eq!(
        controlled.voltage_unit,
        Some(VoltageUnit::SecondaryVoltsLineToLine)
    );
    let ElementFunction::VoltageRestrained(restrained) = &relay.elements[3].function else {
        panic!()
    };
    assert_eq!(
        restrained.voltage_unit,
        Some(VoltageUnit::SecondaryVoltsLineToNeutral)
    );
    // An application chosen by hand is not carried over and no override
    // is written in its place (architecture 20.3). The note is on the
    // element and says what to do if another application is meant.
    assert!(relay.elements.iter().all(|e| e.element_override.is_none()));
    let by_hand = notes_at(&loaded, "nodes[0].component.elements[2]");
    assert_eq!(by_hand.len(), 1);
    assert!(by_hand[0].contains("\"generatingUnit\""), "{by_hand:?}");
    assert!(by_hand[0].contains("position of the current transformers"));
    assert!(by_hand[0].contains("override with the application"));
    assert_eq!(
        notes_at(&loaded, "nodes[0].component.elements[3]"),
        Vec::<&str>::new()
    );
    // The programmed nominal voltage basis of version 1 is written out.
    let basis: Vec<Option<VoltageBasisKind>> = relay
        .inputs
        .iter()
        .filter_map(|input| match &input.config {
            InputConfig::Voltage(v) => Some(v.nominal_voltage_basis),
            _ => None,
        })
        .collect();
    assert_eq!(basis, [Some(VoltageBasisKind::LineToLine)]);
    // CT connection and number of units: the version 1 defaults.
    let connection = |index: usize| match &nodes[index].component {
        Component::Ct(ct) => ct.connection,
        _ => panic!(),
    };
    assert_eq!(connection(1), Some(CtConnection::Wye));
    assert_eq!(connection(2), Some(CtConnection::Delta));
    let count = |index: usize| match &nodes[index].component {
        Component::AsyncResource(r) => r.unit_count,
        _ => panic!(),
    };
    assert_eq!((count(3), count(4)), (Some(1), Some(20)));
    // The statement that a line is not export-only is not carried over,
    // with a note at the line. No element has a CT on this line, so no
    // element is told. An export-only line states nothing.
    let line = notes_at(&loaded, "nodes[5].component");
    assert_eq!(line.len(), 1);
    assert!(line[0].contains("now made on each relay"), "{line:?}");
    assert_eq!(notes_at(&loaded, "nodes[6].component"), Vec::<&str>::new());
    assert!(migration_notes(&loaded)
        .iter()
        .all(|(_, message)| !message.contains("line \"l1\"")));
}

/// Architecture 20.3, item 4: a statement that version 2 holds only as an
/// override with its reason is dropped with a note on the element, and no
/// override is written in its place. The element is then evaluated: nothing
/// in the migrated file takes it out of the study.
#[test]
fn v1_statements_are_not_carried_over() {
    let loaded = v1_case("k-statements-not-carried-over");
    let relay = relay_of(&loaded, "r1");
    let Component::Breaker(breaker) = &loaded.project.nodes[1].component else {
        panic!()
    };
    let trip_unit_element = &breaker.trip_unit.as_ref().unwrap().elements[0];
    // The only overrides are the two elected options; none is a statement.
    let overrides: Vec<Option<ElementOverride>> = relay
        .elements
        .iter()
        .chain([trip_unit_element])
        .map(|e| e.element_override.clone())
        .collect();
    assert_eq!(
        overrides,
        [None, None, None, Some(elected("8a")), Some(elected("13a"))]
    );
    assert!(relay
        .elements
        .iter()
        .chain([trip_unit_element])
        .all(|e| e.enabled && e.exclusion.is_none()));

    let at = |index: usize| notes_at(&loaded, &format!("nodes[0].component.elements[{index}]"));
    // `standalone`, `auto` and `true` state nothing: no note.
    assert_eq!(at(0), Vec::<&str>::new());
    // Supervisory element of a communication-assisted scheme.
    assert_eq!(at(1).len(), 1);
    assert!(at(1)[0].contains("\"commSchemeSupervisorNoTripOnLoss\""));
    assert!(at(1)[0].contains("evaluated until \"not subject to PRC-025\" is recorded"));
    // "Does not trip the generator".
    assert_eq!(at(2).len(), 1);
    assert!(at(2)[0].contains("does not trip the generator"));
    assert!(at(2)[0].contains("evaluated until \"not subject to PRC-025\" is recorded"));
    // Three statements on one element: three notes, and the elected option
    // is kept beside them.
    let three = at(3);
    assert_eq!(three.len(), 3, "{three:?}");
    assert!(three.iter().any(|m| m.contains("\"gsu\"")));
    assert!(three
        .iter()
        .any(|m| m.contains("\"commSchemeSupervisorTripsOnLoss\"")));
    assert!(three
        .iter()
        .any(|m| m.contains("does not trip the generator")));
    // The element of a trip unit is migrated by the same rows.
    let trip_unit = notes_at(&loaded, "nodes[1].component.tripUnit.elements[0]");
    assert_eq!(trip_unit.len(), 1);
    assert!(trip_unit[0].contains("does not trip the generator"));
    // Nothing else is said about this file but the two defaults that the
    // step wrote (architecture 20.3, item 1): the comparison of the
    // restraint, and the voltage basis of the one voltage input of the
    // relay, which follows its one current input.
    assert_eq!(beside_defaults(&loaded).len(), 6, "{:?}", loaded.warnings);
    assert_eq!(
        defaults_written(&loaded),
        [
            (
                "nodes[0].component.inputs[1].config.nominalVoltageBasis",
                default_note("lineToLine").as_str()
            ),
            (
                "study.restraintEvaluation",
                restraint_default_note().as_str()
            ),
        ]
    );
}

/// Architecture 20.3, row of the line that is not export-only: the
/// statement is dropped with a note at the line, and every element with CTs
/// on a terminal of the line is told that it is now evaluated.
#[test]
fn v1_line_statement_is_not_carried_over() {
    let loaded = v1_case("l-line-not-export-only");
    let mut notes: Vec<&str> = migration_notes(&loaded)
        .into_iter()
        .filter(|(_, message)| message.contains("export"))
        .map(|(path, _)| path)
        .collect();
    notes.sort_unstable();
    assert_eq!(
        notes,
        [
            // The two lines; the export-only line `l2` (nodes[6]) has none.
            "nodes[10].component",
            "nodes[1].component",
            // `ct1` has port `a` in the node of port `b` of `l1`, through
            // the bus `tap`. `ct2` lies beyond `ct1`: elements[1] has none.
            "nodes[7].component.elements[0]",
            // An element that names no CT measures the only CT of its relay.
            "nodes[8].component.elements[0]",
            // The breaker of a trip unit plays the role of the CT: its port
            // `b` is in the node of port `a` of the cable.
            "nodes[9].component.tripUnit.elements[0]",
        ]
    );
    for path in ["nodes[1].component", "nodes[10].component"] {
        let at_line = notes_at(&loaded, path);
        assert_eq!(at_line.len(), 1, "{path}");
        assert!(at_line[0].contains("now made on each relay"), "{path}");
    }
    // Each element is told once, with the line it is on.
    for (path, line) in [
        ("nodes[7].component.elements[0]", "line \"l1\""),
        ("nodes[8].component.elements[0]", "line \"l1\""),
        ("nodes[9].component.tripUnit.elements[0]", "line \"cable\""),
    ] {
        let told = notes_at(&loaded, path);
        assert_eq!(told.len(), 1, "{path}");
        assert!(told[0].contains(line), "{told:?}");
        assert!(told[0].contains("evaluated until \"not subject to PRC-025\" is recorded"));
    }
    // No element is taken out of the study by the migration.
    let Component::Breaker(breaker) = &loaded.project.nodes[9].component else {
        panic!()
    };
    assert!(relay_of(&loaded, "r1")
        .elements
        .iter()
        .chain(&relay_of(&loaded, "r2").elements)
        .chain(&breaker.trip_unit.as_ref().unwrap().elements)
        .all(|e| e.enabled && e.element_override.is_none() && e.exclusion.is_none()));
    // The line carries no statement any more.
    assert_eq!(
        loaded.project.nodes[1].component,
        Component::Line(Line {
            nominal_kv: Some(345.0),
            length: String::new()
        })
    );
}

/// Architecture 20.3, rows of the study: the iteration of the standard's
/// example is not carried over, with a note; a choice that version 1 held
/// is kept as entered; the choices it did not have stay "not entered".
#[test]
fn v1_study_choices_are_entered_or_left_open() {
    let loaded = v1_case("m-study-choices");
    assert_eq!(
        loaded.project.study,
        StudySettings {
            restraint_evaluation: Some(RestraintEvaluation::AtFullVoltage),
            capability_sum: None,
            reactive_with_synchronous: None,
            parallel_export_paths: None,
        }
    );
    let notes = migration_notes(&loaded);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].0, "study");
    assert!(notes[0].1.contains("closed-form solution"));
    assert!(notes[0].1.contains("0.999615 against 0.999610 per unit"));
    // The comparison is entered in the file: the step wrote nothing in its
    // place and leaves no note of a default.
    assert_eq!(loaded.warnings.len(), 1);
    // A restraint comparison that is absent or empty is the one version 1
    // made: the default of version 2 could pass an element version 1
    // failed. The step enters it and says that it did, so that the choice
    // does not stand in the file like one a user made (architecture 20.3,
    // item 1 and the row of the key).
    for study in ["{}", r#"{"restraintEvaluation":null}"#] {
        let loaded = load_project(&format!(r#"{{"schemaVersion":1,"study":{study}}}"#)).unwrap();
        assert_eq!(
            loaded.project.study.restraint_evaluation,
            Some(RestraintEvaluation::AtCalculatedVoltage),
            "{study}"
        );
        assert_eq!(
            loaded.warnings,
            [LoadWarning {
                code: "migration-note".to_string(),
                path: "study.restraintEvaluation".to_string(),
                message: restraint_default_note(),
            }],
            "{study}"
        );
        assert_eq!(
            loaded.project.migration_notes,
            migration_notes_of(&loaded),
            "{study}"
        );
    }
}

#[test]
fn v1_tap_changers_assert_nothing() {
    let loaded = v1_case("f-tap-changers");
    let detc_note = |index: usize| {
        has_warning(
            &loaded,
            "migration-note",
            &format!("nodes[{index}].component.detc"),
        )
    };
    // On-load tap changer: whether a de-energised one is fitted is open.
    let ltc = transformer_of(&loaded, "ltc");
    assert_eq!(ltc.detc, None);
    assert!(ltc.ltc.is_some());
    assert!(detc_note(0));
    // No tap entered: version 1 used the rated voltage; left open.
    assert_eq!(transformer_of(&loaded, "no-tap").detc, None);
    assert!(detc_note(1));
    // An entered tap is carried over without a note.
    assert!(matches!(
        &transformer_of(&loaded, "detc").detc,
        Some(DetcEntry::Fitted(d)) if d.in_service_kv == Some(337.8)
    ));
    assert!(!detc_note(2));
    // A UAT: its ratio is not used, no note on the tap; Option 13b needs
    // the association.
    let uat = transformer_of(&loaded, "uat");
    assert!(!detc_note(3));
    assert!(uat.uat_measurement.is_some());
    assert!(uat.associated_units.is_empty());
    assert!(has_warning(
        &loaded,
        "migration-note",
        "nodes[3].component.associatedUnits"
    ));
    assert!(detc_note(4));
    // Keys that version 1 left out take their version 1 defaults: a tap
    // changer acts on the high-voltage winding, a transformer is a GSU.
    let loaded = load_project(
        &json!({ "schemaVersion": 1, "nodes": [
            { "id": "t2", "component": { "type": "transformer2W", "tap": { "kind": "detc", "inServiceKv": 337.8 } } },
            { "id": "t3", "component": { "type": "transformer3W" } },
        ] })
        .to_string(),
    )
    .unwrap();
    assert!(matches!(
        &transformer_of(&loaded, "t2").detc,
        Some(DetcEntry::Fitted(d)) if d.winding == WindingPort::Hv
    ));
    let Component::Transformer3W(t3) = &loaded.project.nodes[1].component else {
        panic!()
    };
    assert_eq!(t3.role, Some(TransformerRole::Gsu));
}

#[test]
fn v1_unknown_keys_of_consumed_objects_are_reported() {
    let loaded = v1_case("g-unknown-keys");
    assert!(has_warning(
        &loaded,
        "unknown-field",
        "nodes[0].component.tap.position"
    ));
    assert!(has_warning(
        &loaded,
        "unknown-field",
        "nodes[1].component.programmed.frequencyHz"
    ));
}

/// Architecture 20.3, item 6: a key that version 1 did not know is not read,
/// whatever version 2 would make of it. Version 1 ignored such keys, so a
/// version 1 file cannot take an element out of the study by an override,
/// open Option 5b by tolerances, or enter a choice, a configuration, an
/// assumption or a note.
#[test]
fn v1_keys_of_version_2_are_not_read() {
    let loaded = v1_case("n-keys-of-version-2");
    let mut unknown: Vec<&str> = loaded
        .warnings
        .iter()
        .filter(|w| w.code == "unknown-field")
        .inspect(|w| assert!(w.message.contains("not a key of file format 1"), "{w:?}"))
        .map(|w| w.path.as_str())
        .collect();
    unknown.sort_unstable();
    assert_eq!(
        unknown,
        [
            "assumptions",
            "basisNotes",
            "nodes[0].component.reportedMva",
            "nodes[2].component.elements[0].elementOverride",
            "nodes[2].component.elements[1].pickupTolerance",
            "nodes[2].component.elements[1].timeTolerance",
            "operatingConfigurations",
            "study.capabilitySum",
        ]
    );
    let project = &loaded.project;
    // The list of entered configurations that the file holds, the form of
    // the key before the configurations were generated, is not read.
    assert_eq!(
        project.operating_configurations,
        OperatingConfigurations::default()
    );
    assert!(project.assumptions.is_empty());
    assert!(project.basis_notes.is_empty());
    // The rows of the step still apply: the comparison version 1 made is
    // entered, the choices it did not have stay "not entered".
    assert_eq!(
        project.study,
        StudySettings {
            restraint_evaluation: Some(RestraintEvaluation::AtCalculatedVoltage),
            ..Default::default()
        }
    );
    // No element leaves the study and none gains Option 5b.
    for element in &relay_of(&loaded, "r1").elements {
        assert!(element.enabled, "{}", element.id);
        assert_eq!(element.element_override, None, "{}", element.id);
        assert_eq!(element.pickup_tolerance, None, "{}", element.id);
        assert_eq!(element.time_tolerance, None, "{}", element.id);
        assert_eq!(element.current_inputs, ["i"], "{}", element.id);
    }
    let Component::AsyncResource(resource) = &project.nodes[0].component else {
        panic!()
    };
    assert_eq!(resource.reported_mva, None);
    // The same holds for a value that is no object: the key is not read.
    let by_position = json!({ "schemaVersion": 1, "nodes": [{ "id": "r", "component": {
        "type": "relay",
        "elements": [{
            "id": "e",
            "function": { "type": "overcurrent" },
            "elementOverride": ["notSubject"]
        }]
    } }] });
    let loaded = load_project(&by_position.to_string()).unwrap();
    assert_eq!(relay_of(&loaded, "r").elements[0].element_override, None);
    assert!(has_warning(
        &loaded,
        "unknown-field",
        "nodes[0].component.elements[0].elementOverride"
    ));
}

/// Architecture 20.3, items 6 and 8, for the keys of the owner's additions:
/// a version 1 file that holds dependences and changes of operating
/// configurations, a confirmation record and migration notes, written into
/// it by hand in the form of version 2, has none of them read.
///
/// Fails when a dependence, a de-selection or a Real Power of such a file
/// reaches the configurations of the migrated project, when the project is
/// confirmed by a record the conversion did not write, and when a note
/// that the step did not report stands among its notes.
#[test]
fn v1_configurations_confirmation_and_notes_are_not_read() {
    let loaded = v1_case("o-configurations-and-confirmation");
    let mut unknown: Vec<&str> = loaded
        .warnings
        .iter()
        .filter(|w| w.code == "unknown-field")
        .inspect(|w| assert!(w.message.contains("not a key of file format 1"), "{w:?}"))
        .map(|w| w.path.as_str())
        .collect();
    unknown.sort_unstable();
    assert_eq!(
        unknown,
        ["confirmation", "migrationNotes", "operatingConfigurations"]
    );
    let project = &loaded.project;
    assert_eq!(
        project.operating_configurations,
        OperatingConfigurations::default()
    );
    // Not confirmed, whatever record the file held.
    assert_eq!(project.confirmation, None);
    assert_eq!(confirmation_state(project), ConfirmationState::NotConfirmed);
    // The notes are those of the step alone: the one of the comparison of
    // the restraint, which the file does not hold.
    assert_eq!(project.migration_notes, migration_notes_of(&loaded));
    assert_eq!(
        migration_notes(&loaded),
        [(
            "study.restraintEvaluation",
            restraint_default_note().as_str()
        )]
    );
    // Every unit is independent and every state is evaluated, each unit at
    // its Real Power basis (item 8): the dependence of the STG, the
    // de-selection of the CTG alone and the 20 MW of the STG are not read.
    let evaluation = evaluate(project);
    let list = &evaluation.configurations;
    assert!(list.dependences.is_empty());
    let states: Vec<(&str, bool, Vec<bool>)> = (list.groups.iter())
        .flat_map(|group| &group.states)
        .map(|state| {
            let entered = state.real_power.iter().map(|power| power.entered);
            (state.name.as_str(), state.evaluated, entered.collect())
        })
        .collect();
    assert_eq!(
        states,
        [
            ("CTG", true, vec![false]),
            ("CTG out of service", true, vec![]),
            ("STG", true, vec![false]),
            ("STG out of service", true, vec![]),
        ]
    );
}

/// Architecture 20.3, last paragraph: a version 1 file stays as it is once
/// it is there. A new case is a new file; what a file is expected to load
/// as may change, the file may not.
///
/// Fails when a stored version 1 file is edited, and when a file is added
/// without its digest here.
#[test]
fn v1_files_stay_as_they_are() {
    // SHA-256 of each file as it was stored, and its name.
    const STORED: &str = "\
7d92686ab28742a1accbd761641c17edff3be653f85c4c9e559f5231cdce0a98 project-v1
200813a85e57bb5dd7c698653800601b571ee28a2620457953810674867bb389 a-lens-angle
71676a2cf0b9967b066fc53ee0fefe556624be6c6d5c385022ecd7297494dad2 b-blinder
1423b2b15eb5a9dc4d4454271e7c46ae652012479064908bee58027c4d45c7bd c-unnamed-ct
2a63c653d6968d6496188f7f09839ed2c3b7f9511b2b5752da8b375f8a2ad9f5 d-unwired-reference
d65f4c980000291d832af26eaa74274b3b8c5538a8f10be152ec81dcc08abc47 e-defaults
a87157b18740c6b6999f16242d2577837a8df662c052caaca3f3418284e60d39 f-tap-changers
a3b7cafd4db8536e248e854c0f007bcc016c73eb1ab0a4294f366a393b24ec98 g-unknown-keys
015ff403c44c3f4f2584763a14c47137fedbf6df65196789779ed1d8e2c3a082 h-supervisor
a177f5a6776b5aa4c8bf83ded517f32674ee9238a5cb74116c0d0a75713a2d1c i-no-silent-defaults
60592f1c196503d25d5f4528212a9f57b14bbbf3fc78ae2401e21c4f35e2be3b j-kind-and-curve
5a6d2f3622681b543e4203ebee7a9fa2232811aa809adc20c5092c8cdfc5b9a1 k-statements-not-carried-over
6c4c20b630eee8e952d9388540a069d793b98c4047dfea23c99712986e7a76e9 l-line-not-export-only
03224994f39c7c761f6a75ef2930ef0eac47de18754bbf030bd7a98a200d7033 m-study-choices
15362f6c990d82e3bb9b766de79cb98917f46efc6afc19d5d28362b55c0f2d97 n-keys-of-version-2
1c0dc04a2e6dcbb29fe32865b78aca200d3810f71f6dc6de2f0ebebef1460e1b o-configurations-and-confirmation";
    let files: Vec<String> = ([("project-v1", V1_FIXTURE)].iter())
        .chain(V1_CASES)
        .map(|(name, text)| {
            let digest = crate::fingerprint::sha256(text.as_bytes());
            format!("{} {name}", crate::fingerprint::hex(&digest))
        })
        .collect();
    let stored: Vec<&str> = STORED.lines().collect();
    assert_eq!(files, stored);
}

/// Architecture 20.3, item 5: a dropped key goes without a note only when
/// its value states nothing. Every other value is quoted in a note, also
/// one that version 1 did not know.
#[test]
fn v1_dropped_keys_never_go_without_a_word() {
    let file = |study: Value, element: Value, line: Value| {
        let mut relay_element = json!({ "id": "e", "function": { "type": "overcurrent" } });
        for (key, value) in element.as_object().unwrap() {
            relay_element[key] = value.clone();
        }
        let mut line_component = json!({ "type": "line" });
        for (key, value) in line.as_object().unwrap() {
            line_component[key] = value.clone();
        }
        json!({ "schemaVersion": 1, "study": study, "nodes": [
            { "id": "r", "component": { "type": "relay", "elements": [relay_element] } },
            { "id": "l", "component": line_component },
        ] })
        .to_string()
    };
    // What states nothing, and a key that is absent or empty.
    for (study, element, line) in [
        (json!({}), json!({}), json!({})),
        (
            json!({ "voltageIteration": "converged" }),
            json!({ "tripsGenerator": true, "appliedOn": "auto", "scheme": "standalone" }),
            json!({ "exportOnly": true }),
        ),
        (
            json!({ "voltageIteration": null }),
            json!({ "tripsGenerator": null, "appliedOn": null, "scheme": null }),
            json!({ "exportOnly": null }),
        ),
    ] {
        let loaded = load_project(&file(study.clone(), element, line)).unwrap();
        assert_eq!(
            beside_defaults(&loaded),
            Vec::<&LoadWarning>::new(),
            "{study}"
        );
        // The two defaults that the step wrote into this file are another
        // matter (item 1): the comparison of the restraint and the voltage
        // basis of the voltage input of the relay.
        assert_eq!(
            defaults_written(&loaded),
            [
                (
                    "nodes[0].component.inputs[1].config.nominalVoltageBasis",
                    default_note("lineToLine").as_str()
                ),
                (
                    "study.restraintEvaluation",
                    restraint_default_note().as_str()
                ),
            ],
            "{study}"
        );
    }
    // A value that version 1 did not know, one key at a time: one note,
    // at the place of the row, with the value.
    let nothing = || json!({});
    for (study, element, line, path, value) in [
        (
            json!({ "voltageIteration": 7 }),
            nothing(),
            nothing(),
            "study",
            "7",
        ),
        (
            json!({ "voltageIteration": "bogus" }),
            nothing(),
            nothing(),
            "study",
            "\"bogus\"",
        ),
        (
            nothing(),
            json!({ "tripsGenerator": "false" }),
            nothing(),
            "nodes[0].component.elements[0]",
            "\"false\"",
        ),
        (
            nothing(),
            json!({ "tripsGenerator": 0 }),
            nothing(),
            "nodes[0].component.elements[0]",
            "(0)",
        ),
        (
            nothing(),
            nothing(),
            json!({ "exportOnly": "false" }),
            "nodes[1].component",
            "\"false\"",
        ),
        (
            nothing(),
            nothing(),
            json!({ "exportOnly": 0 }),
            "nodes[1].component",
            "(0)",
        ),
    ] {
        let loaded = load_project(&file(study, element, line)).unwrap();
        let said = beside_defaults(&loaded);
        assert_eq!(said.len(), 1, "{path} {value}: {:?}", loaded.warnings);
        assert_eq!(said[0].code, "migration-note", "{path} {value}");
        assert_eq!(said[0].path, path);
        assert!(said[0].message.contains(value), "{}", said[0].message);
        assert!(
            said[0].message.contains("not carried over"),
            "{}",
            said[0].message
        );
        // The element is evaluated: nothing takes it out of the study.
        let element = &relay_of(&loaded, "r").elements[0];
        assert!(element.enabled && element.element_override.is_none());
    }
    // An object that the step consumes whole and that is no object: the
    // typed parser never sees the key, so the step says that nothing of it
    // was read.
    let consumed = json!({ "schemaVersion": 1, "nodes": [
        { "id": "r", "component": { "type": "relay", "programmed": [5000, 5] } },
        { "id": "t", "component": { "type": "transformer2W", "role": "uat", "tap": "detc" } },
    ] });
    let loaded = load_project(&consumed.to_string()).unwrap();
    for path in ["nodes[0].component.programmed", "nodes[1].component.tap"] {
        let told = notes_at(&loaded, path);
        assert_eq!(told.len(), 1, "{path}: {:?}", loaded.warnings);
        assert!(told[0].contains("is not an object"), "{told:?}");
    }
    assert_eq!(beside_defaults(&loaded).len(), 2, "{:?}", loaded.warnings);
    // A value that a row converts and that is not of the kind version 1
    // had: the name of a CT or VT that is no text, an elected power that is
    // no number. Each is quoted in a note and nothing is made of it.
    let converted = json!({ "schemaVersion": 1, "nodes": [
        { "id": "5", "component": { "type": "ct" } },
        { "id": "r", "component": { "type": "relay", "elements": [
            { "id": "e", "function": { "type": "overcurrent" }, "ct": 5, "vt": ["v"] },
        ] } },
        { "id": "res", "component": { "type": "asyncResource",
            "capabilityCurve": [{ "timeS": 0.0, "multiple": 1.0 }],
            "electedMw": "100", "electedMvar": "20" } },
    ], "edges": [
        { "id": "s", "kind": "signal", "from": { "node": "5", "port": "s" },
          "to": { "node": "r", "port": "i" } },
    ] });
    let loaded = load_project(&converted.to_string()).unwrap();
    let element = "nodes[1].component.elements[0]";
    for (path, value) in [
        (format!("{element}.currentInputs"), "CT \"5\""),
        (format!("{element}.voltageInput"), "VT \"[\"v\"]\""),
    ] {
        let told = notes_at(&loaded, &path);
        assert_eq!(told.len(), 1, "{path}: {:?}", loaded.warnings);
        assert!(told[0].contains(value), "{told:?}");
        assert!(told[0].contains("not carried over"), "{told:?}");
    }
    // The number 5 is not the name of the CT with the id "5".
    assert_eq!(
        relay_of(&loaded, "r").elements[0].current_inputs,
        Vec::<String>::new()
    );
    let told = notes_at(&loaded, "nodes[2].component.reportedMva");
    assert_eq!(told.len(), 2, "{:?}", loaded.warnings);
    assert!(told[0].contains("\"electedMw\"") && told[0].contains("(\"100\")"));
    assert!(told[1].contains("\"electedMvar\"") && told[1].contains("(\"20\")"));
    let Component::AsyncResource(resource) = &loaded.project.nodes[2].component else {
        panic!("an asynchronous resource");
    };
    assert_eq!(resource.reported_mva, None);
}

#[test]
fn v1_supervisor_note_matches_the_claim() {
    let loaded = v1_case("h-supervisor");
    let relay = relay_of(&loaded, "r1");
    let claims: Vec<ExclusionId> = relay
        .elements
        .iter()
        .map(|e| e.exclusion.as_ref().unwrap().exclusion)
        .collect();
    assert_eq!(claims, [ExclusionId::E3, ExclusionId::E5, ExclusionId::E3]);
    assert!(relay.elements.iter().all(|e| e.element_override.is_none()));
    let message = |index: usize| {
        loaded
            .warnings
            .iter()
            .find(|w| w.path == format!("nodes[0].component.elements[{index}].exclusion"))
            .unwrap()
            .message
            .clone()
    };
    assert!(message(0).contains("is now a claim of Exclusion 3"));
    assert!(message(1).contains("already claims Exclusion 5"));
    assert!(!message(1).contains("is now a claim"));
    assert!(message(2).contains("keeps its claim of Exclusion 3"));
}

/// Findings V-24 and VB-20: version 2 ties the kind of an overcurrent
/// element to its curve (architecture 9.1). The migration converts
/// neither, because it cannot know which of the two is wrong; it says that
/// the element is no longer evaluated as entered, and why.
#[test]
fn v1_kind_and_curve_that_disagree_are_reported() {
    let loaded = v1_case("j-kind-and-curve");
    let relay = relay_of(&loaded, "r1");
    let entered = |index: usize| match &relay.elements[index].function {
        ElementFunction::Overcurrent(o) => (o.kind, o.curve.as_ref().map(|c| c.family)),
        _ => panic!(),
    };
    // Kind and curve are carried over as they were read by version 1.
    assert_eq!(
        entered(0),
        (OvercurrentKind::Time51, Some(CurveFamily::DefiniteTime))
    );
    assert_eq!(
        entered(1),
        (
            OvercurrentKind::Instantaneous50,
            Some(CurveFamily::IeeeVeryInverse)
        )
    );
    assert_eq!(
        entered(2),
        (
            OvercurrentKind::Instantaneous50,
            Some(CurveFamily::IeeeExtremelyInverse)
        )
    );
    let note = |index: usize| {
        loaded
            .warnings
            .iter()
            .find(|w| {
                w.code == "migration-note"
                    && w.path == format!("nodes[0].component.elements[{index}].function.kind")
            })
            .map(|w| w.message.as_str())
    };
    assert!(note(0)
        .unwrap()
        .contains("definite-time element as kind 50"));
    assert!(note(0).unwrap().contains("extends Table 1"));
    assert!(migration_notes(&loaded)
        .iter()
        .all(|(_, message)| !message.contains("review")));
    assert!(note(1).unwrap().contains("ieeeVeryInverse"));
    assert!(note(2).unwrap().contains("ieeeExtremelyInverse"));
    // Entries that agree are not commented on.
    assert_eq!(
        entered(3),
        (OvercurrentKind::Time51, Some(CurveFamily::IeeeVeryInverse))
    );
    assert_eq!(
        entered(4),
        (
            OvercurrentKind::Instantaneous50,
            Some(CurveFamily::DefiniteTime)
        )
    );
    assert_eq!(entered(5), (OvercurrentKind::Instantaneous50, None));
    for index in 3..6 {
        assert_eq!(note(index), None, "element {index}");
    }
}

/// Finding V-28: the catalogue carries the four text columns of every row
/// of Table 1 exactly as `spec/table1.json` holds them, and an option
/// result carries them as rows, so that the evidence shows the row applied.
#[test]
fn table1_texts_match_the_specification() {
    let spec: Value = serde_json::from_str(include_str!("../../../../spec/table1.json")).unwrap();
    let rows = spec["options"].as_array().unwrap();
    let options = catalog().options;
    assert_eq!(rows.len(), options.len());
    for (row, option) in rows.iter().zip(&options) {
        assert_eq!(row["id"], json!(option.id));
        assert_eq!(
            row["application"],
            json!(option.application_text),
            "{}",
            option.id
        );
        assert_eq!(
            row["relay_type_text"],
            json!(option.relay_type_text),
            "{}",
            option.id
        );
        assert_eq!(
            row["bus_voltage_text"],
            json!(option.bus_voltage_text),
            "{}",
            option.id
        );
        assert_eq!(
            row["setting_criteria_text"],
            json!(option.setting_criteria_text),
            "{}",
            option.id
        );
        assert!(!option.application_text.is_empty() && !option.relay_type_text.is_empty());
    }
    // Options 15a and 18 name the instantaneous element only as the
    // supervisory element of a communication-assisted scheme (architecture
    // 9.3 rests on this wording).
    for id in ["15a", "15b", "18"] {
        let option = options.iter().find(|o| o.id == id).unwrap();
        assert!(option.relay_type_text.starts_with(
            "Phase instantaneous overcurrent supervisory element (e.g., 50) – associated with current-based, communication-assisted schemes"
        ));
        // Option 18 prints "Phase" with a capital letter.
        assert!(option
            .relay_type_text
            .contains("hase time overcurrent relay (e.g., 51)"));
    }
    // The sample result carries the row of its option, all four columns.
    let evaluation = samples::full_evaluation();
    let of = |id: &str| {
        evaluation
            .elements
            .iter()
            .find(|element| element.element_id == id)
            .unwrap()
    };
    // A hybrid pair carries two rows, the synchronous row first.
    let pair = &of("l1-21").options[0];
    assert_eq!(pair.option, "14a+17");
    assert_eq!(
        pair.rows
            .iter()
            .map(|row| row.option.as_str())
            .collect::<Vec<_>>(),
        ["14a", "17"]
    );
    let option = &of("g1-21").options[0];
    assert_eq!(option.rows.len(), 1);
    let row = &option.rows[0];
    let info = options.iter().find(|o| o.id == option.option).unwrap();
    assert_eq!(row.option, info.id);
    assert_eq!(
        (
            &row.application_text,
            &row.relay_type_text,
            &row.bus_voltage_text,
            &row.setting_criteria_text
        ),
        (
            &info.application_text,
            &info.relay_type_text,
            &info.bus_voltage_text,
            &info.setting_criteria_text
        )
    );
}

/// Finding V-29: the workspace declares the MIT licence (owner decision D9)
/// and the licence text is in the repository beside the manifest.
#[test]
fn licence_file_accompanies_the_declared_licence() {
    let manifest = include_str!("../../../../Cargo.toml");
    assert!(manifest.contains("license = \"MIT\""));
    let licence = include_str!("../../../../LICENSE");
    assert!(licence.starts_with("MIT License"));
    assert!(licence.contains("Permission is hereby granted, free of charge"));
    assert!(
        licence.contains("The above copyright notice and this permission notice shall be included")
    );
}

/// Codes that left the closed sets with the simplification of the rules:
/// 25 diagnostic codes, 7 status codes and the old name of an eighth, and the
/// 5 reason codes for cases beyond Table 1 that did not become "not
/// supported" codes. No type accepts them and the rules do not name them.
const REMOVED_DIAGNOSTIC_CODES: [&str; 25] = [
    "generation-behind-uat",
    "generation-behind-uat-no-basis",
    "non-export-line-without-bus",
    "line-declared-not-export-only",
    "non-export-line-is-only-path",
    "line-on-generator-side",
    "alternate-configuration-not-evaluated",
    "generation-behind-open-device",
    "multiple-export-lines",
    "synchronous-condenser-not-addressed",
    "configuration-enumeration-limit",
    "all-units-configuration-only",
    "applied-on-contradicts-location",
    "application-overridden",
    "option-override-invalid",
    "scheme-role-ignored",
    "trips-generator-flag-ignored",
    "not-load-responsive-claimed",
    "acceptance-incomplete",
    "acceptance-does-not-cover",
    "acceptance-code-unknown",
    "acceptance-not-needed",
    "summed-inputs-different-ratio",
    "voltage-iteration-exact-used",
    "restrained-pickup-below-limit",
];
const REMOVED_STATUS_CODES: [&str; 8] = [
    "beyond-table1",
    "beyond-table1-not-calculated",
    "ratio-mismatch-unverified",
    "not-load-responsive",
    "transmission-line-prc-023",
    "does-not-trip-generator",
    "comm-supervisor-no-trip-on-loss",
    // Renamed `own-evaluation`.
    "accepted-entity-evaluation",
];
const REMOVED_REASON_CODES: [&str; 5] = [
    "multi-winding-transformer",
    "multiple-lines",
    "no-table1-row",
    "hybrid-not-at-gsu",
    "uat-feeder-shared",
];

/// Finding VB-16: every code is a value of a closed, exported type, and the
/// type and the catalogue table come from one list.
#[test]
fn codes_are_closed_sets() {
    use crate::catalog::{DiagnosticCode, NotSupportedCode, StatusCode};
    use crate::result::Status;
    let catalog = catalog();
    let listed: Vec<DiagnosticCode> = catalog.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(listed, DiagnosticCode::ALL);
    let listed: Vec<StatusCode> = catalog.status_codes.iter().map(|s| s.code).collect();
    assert_eq!(listed, StatusCode::ALL);
    let listed: Vec<NotSupportedCode> = catalog.not_supported.iter().map(|n| n.code).collect();
    assert_eq!(listed, NotSupportedCode::ALL);
    // The sizes of the three sets (architecture 18, 16.2 and 16.3).
    assert_eq!(DiagnosticCode::ALL.len(), 77);
    assert_eq!(StatusCode::ALL.len(), 21);
    assert_eq!(NotSupportedCode::ALL.len(), 6);
    // The JSON form is the kebab-case code, and nothing else is accepted.
    assert_eq!(
        serde_json::to_value(DiagnosticCode::CtRatioMismatch).unwrap(),
        json!("ct-ratio-mismatch")
    );
    assert_eq!(
        DiagnosticCode::CtRatioMismatch.to_string(),
        "ct-ratio-mismatch"
    );
    assert_eq!(
        serde_json::from_value::<StatusCode>(json!("not-supported")).unwrap(),
        StatusCode::NotSupported
    );
    assert_eq!(
        serde_json::from_value::<StatusCode>(json!("own-evaluation")).unwrap(),
        StatusCode::OwnEvaluation
    );
    assert_eq!(
        serde_json::from_value::<NotSupportedCode>(json!("shared-uat-feeder")).unwrap(),
        NotSupportedCode::SharedUatFeeder
    );
    assert!(serde_json::from_value::<DiagnosticCode>(json!("not-a-code")).is_err());
    assert!(serde_json::from_value::<StatusCode>(json!("ct-ratio-mismatch")).is_err());
    for code in DiagnosticCode::ALL {
        assert_eq!(serde_json::to_value(code).unwrap(), json!(code.as_str()));
    }
    // A text is a code of one set only: a "not supported" reason is no
    // diagnostic, and no diagnostic is a status code.
    let mut texts = BTreeSet::new();
    let all = (DiagnosticCode::ALL.iter().map(|c| c.as_str()))
        .chain(StatusCode::ALL.iter().map(|c| c.as_str()))
        .chain(NotSupportedCode::ALL.iter().map(|c| c.as_str()));
    for code in all {
        assert!(texts.insert(code), "{code} is a code of two sets");
    }
    // The codes that left are values of no type. A programmed ratio that
    // differs from an unverified installed ratio is a Warning and no longer
    // a status.
    for code in REMOVED_DIAGNOSTIC_CODES {
        assert!(
            serde_json::from_value::<DiagnosticCode>(json!(code)).is_err(),
            "{code}"
        );
    }
    for code in REMOVED_STATUS_CODES {
        assert!(
            serde_json::from_value::<StatusCode>(json!(code)).is_err(),
            "{code}"
        );
    }
    for code in REMOVED_REASON_CODES {
        assert!(
            serde_json::from_value::<NotSupportedCode>(json!(code)).is_err(),
            "{code}"
        );
    }
    assert_eq!(
        serde_json::from_value::<DiagnosticCode>(json!("ratio-mismatch-unverified")).unwrap(),
        DiagnosticCode::RatioMismatchUnverified
    );
    // Seven statuses: `reviewRequired` left and `notSupported` came.
    assert!(serde_json::from_value::<Status>(json!("reviewRequired")).is_err());
    assert_eq!(
        serde_json::from_value::<Status>(json!("notSupported")).unwrap(),
        Status::NotSupported
    );
    let statuses: BTreeSet<String> = catalog
        .status_codes
        .iter()
        .map(|s| format!("{:?}", s.status))
        .collect();
    assert_eq!(statuses.len(), 7);
    // The TypeScript side sees the same closed sets.
    let cfg = ts_rs::Config::default();
    let declaration = DiagnosticCode::decl(&cfg);
    assert!(
        declaration.contains("\"override-invalid\""),
        "{declaration}"
    );
    assert!(!declaration.contains("\"all-units-configuration-only\""));
    assert!(StatusCode::decl(&cfg).contains("\"not-subject-by-statement\""));
    assert!(!StatusCode::decl(&cfg).contains("\"ratio-mismatch-unverified\""));
    assert!(NotSupportedCode::decl(&cfg).contains("\"generation-behind-uat\""));
    assert!(Status::decl(&cfg).contains("\"notSupported\""));
    assert!(!Status::decl(&cfg).contains("\"reviewRequired\""));
    // The typed fields of the result.
    let evaluation = samples::full_evaluation();
    let of = |id: &str| {
        evaluation
            .elements
            .iter()
            .find(|element| element.element_id == id)
            .unwrap()
    };
    let element = of("g2-51");
    assert_eq!(element.status, Status::NotSupported);
    assert_eq!(element.status_code, StatusCode::NotSupported);
    assert_eq!(element.not_supported[0].code, NotSupportedCode::ParallelGsu);
    let text = serde_json::to_value(element).unwrap();
    assert_eq!(text["status"], json!("notSupported"));
    assert_eq!(text["statusCode"], json!("not-supported"));
    assert_eq!(text["notSupported"][0]["code"], json!("parallel-gsu"));
    assert_eq!(text["notSupported"][0]["lifted"], json!(false));
    assert_eq!(
        serde_json::to_value(of("pv-51")).unwrap()["generation"]["reactiveDevices"][0]["kind"],
        json!("statcom")
    );
}

/// The text of the rules from one heading to the next.
fn rules_between(start: &str, end: &str) -> &'static str {
    let from = ARCHITECTURE
        .find(start)
        .unwrap_or_else(|| panic!("the rules have no heading {start}"));
    let to = ARCHITECTURE[from..]
        .find(end)
        .unwrap_or_else(|| panic!("the rules have no heading {end} after {start}"));
    &ARCHITECTURE[from..from + to]
}

/// The cells of one row of a table of the rules.
fn cells(line: &str) -> Vec<&str> {
    line.trim()
        .trim_matches('|')
        .split(" | ")
        .map(str::trim)
        .collect()
}

/// The names written in code form in a cell, in the order written.
fn code_names(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

/// A text of the rules with every run of white space, line ends included,
/// as one space.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Section 18 of the architecture and `catalog().diagnostics` are the same
/// table: same codes, same order, same severities, same conditions.
#[test]
fn diagnostics_table_matches_the_architecture() {
    let section = rules_between("## 18. Diagnostics", "## 19. Field paths");
    let rows: Vec<(String, String, String)> = section
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            let cells = cells(line);
            assert_eq!(cells.len(), 3, "{line}");
            (
                cells[0].trim_matches('`').to_string(),
                cells[1].to_string(),
                cells[2].to_string(),
            )
        })
        .collect();
    let catalog: Vec<(String, String, String)> = catalog()
        .diagnostics
        .into_iter()
        .map(|d| (d.code.to_string(), format!("{:?}", d.severity), d.when))
        .collect();
    assert_eq!(rows.len(), catalog.len());
    for (row, entry) in rows.iter().zip(&catalog) {
        assert_eq!(row, entry);
    }
    // The number the section states.
    assert!(
        flat(section).contains(&format!("The table holds {} codes.", rows.len())),
        "section 18 does not state that its table holds {} codes",
        rows.len()
    );
}

/// Section 18 of the architecture gives every Error exactly one scope, and
/// `DiagnosticInfo.derivation` marks the Errors of the derivation (scope
/// rule 1b) and no other code.
#[test]
fn error_scopes_match_the_architecture() {
    use crate::catalog::{DiagnosticCode, DERIVATION_ERRORS};
    use crate::result::Severity;
    let section = rules_between("## 18. Diagnostics", "## 19. Field paths");
    let scope = |title: &str| -> Vec<&str> {
        let rows: Vec<&str> = section
            .lines()
            .filter(|line| line.starts_with(&format!("| {title}")))
            .collect();
        assert_eq!(rows.len(), 1, "scope row \"{title}\"");
        let cells = cells(rows[0]);
        assert_eq!(cells.len(), 3, "{}", rows[0]);
        code_names(cells[1])
    };
    let own_record = scope("The element's own record (rule 1a)");
    let derivation = scope("The derivation (rule 1b)");
    let some_options = scope("A value that only some options use (rule 2)");
    let by_place = scope("By the place of the input named in `at`");
    assert_eq!(scope("Warnings and Infos"), Vec::<&str>::new());

    let catalog = catalog();
    let mut scoped = BTreeSet::new();
    for code in own_record
        .iter()
        .chain(&derivation)
        .chain(&some_options)
        .chain(&by_place)
    {
        assert!(scoped.insert(*code), "{code} has two scopes");
    }
    let errors: BTreeSet<&str> = catalog
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.as_str())
        .collect();
    assert_eq!(scoped, errors, "the codes with a scope are the Errors");

    // The Errors of the derivation: the scope row, the table "Raised by" of
    // scope rule 1 and the catalogue name the same nine codes.
    let expected: Vec<&str> = DERIVATION_ERRORS.iter().map(|c| c.as_str()).collect();
    assert_eq!(derivation, expected);
    let raised_by: Vec<&str> = section
        .lines()
        .filter(|line| line.starts_with("   | section"))
        .map(|line| {
            let cells = cells(line);
            assert_eq!(cells.len(), 3, "{line}");
            cells[1].trim_matches('`')
        })
        .collect();
    assert_eq!(raised_by, expected);
    let marked: Vec<DiagnosticCode> = catalog
        .diagnostics
        .iter()
        .filter(|d| d.derivation)
        .map(|d| d.code)
        .collect();
    let mut in_table_order = DERIVATION_ERRORS.to_vec();
    in_table_order.sort();
    assert_eq!(marked, in_table_order);
    assert!(flat(section).contains("true for these nine codes and for no other"));
    // An invalid override is an Error on the element's own record: a
    // self-contained override never sets it aside.
    assert!(own_record.contains(&"override-invalid"));
}

/// Section 16.2 of the architecture and `catalog().statusCodes` hold the
/// same codes with the same statuses, in the same order, and every rule of
/// the procedure of section 16.1 names codes of that table.
#[test]
fn status_codes_match_the_architecture() {
    let catalog: Vec<(String, String)> = catalog()
        .status_codes
        .into_iter()
        .map(|s| (s.code.to_string(), format!("{:?}", s.status)))
        .collect();

    // The table of section 16.2. One row stands for the eight exclusions.
    let section = rules_between("### 16.2 Status codes", "### 16.3 Not supported");
    let mut rows: Vec<(String, String)> = Vec::new();
    let lines = section
        .lines()
        .filter(|line| line.starts_with("| `") && !line.starts_with("| `statusCode`"));
    for line in lines {
        let cells = cells(line);
        assert_eq!(cells.len(), 3, "{line}");
        let status = cells[1].trim_matches('`').to_string();
        if cells[0] == "`exclusion-1` ... `exclusion-8`" {
            rows.extend((1..=8).map(|n| (format!("exclusion-{n}"), status.clone())));
        } else {
            rows.push((cells[0].trim_matches('`').to_string(), status));
        }
    }
    assert_eq!(rows, catalog);
    assert!(
        flat(section).contains(&format!("The catalogue holds {} status codes.", rows.len())),
        "section 16.2 does not state that the catalogue holds {} status codes",
        rows.len()
    );

    // The procedure of section 16.1: 14 rules, numbered, the first that
    // applies. Every code a rule names is a code of the catalogue under a
    // status the rule names, and every code of the catalogue is named by a
    // rule.
    let procedure = rules_between("### 16.1 Procedure", "### 16.2 Status codes");
    let rules: Vec<Vec<&str>> = procedure
        .lines()
        .filter(|line| {
            line.starts_with("| ") && line[2..].starts_with(|c: char| c.is_ascii_digit())
        })
        .map(cells)
        .collect();
    assert_eq!(rules.len(), 14);
    let mut named = BTreeSet::new();
    for (index, rule) in rules.iter().enumerate() {
        assert_eq!(rule.len(), 4, "rule {}", index + 1);
        assert_eq!(rule[0], (index + 1).to_string());
        let statuses = code_names(rule[2]);
        let mut codes: Vec<String> = code_names(rule[3]).iter().map(|c| c.to_string()).collect();
        if rule[3].contains("`exclusion-1` to `exclusion-7`") {
            codes.extend((2..=6).map(|n| format!("exclusion-{n}")));
        }
        assert!(!codes.is_empty(), "rule {} names no code", index + 1);
        for code in codes {
            let status = &catalog
                .iter()
                .find(|(listed, _)| *listed == code)
                .unwrap_or_else(|| panic!("rule {}: {code} is no status code", index + 1))
                .1;
            assert!(
                statuses.contains(&status.as_str()),
                "rule {}: {code} belongs to {status}",
                index + 1
            );
            named.insert(code);
        }
    }
    let listed: BTreeSet<String> = catalog.iter().map(|(code, _)| code.clone()).collect();
    assert_eq!(named, listed);
}

/// Section 16.3 of the architecture, the table "Outside the scope" of
/// section 1.3 and `catalog().notSupported` hold the same reasons in the
/// same order, with the same title, the same message, the same way forward,
/// the same text of what lifts the reason and the same mark for the
/// feature-request sentence, word for word.
#[test]
fn not_supported_table_matches_the_architecture() {
    let catalog = catalog().not_supported;

    // The table of the reasons has five cells, the table of the titles and
    // of the texts of `liftedBy` three.
    let section = rules_between("### 16.3 Not supported", "### 16.4 ");
    let rows: Vec<Vec<&str>> = section
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(cells)
        .collect();
    assert!(rows.iter().all(|row| row.len() == 5 || row.len() == 3));
    let texts: Vec<[String; 3]> = rows
        .iter()
        .filter(|row| row.len() == 3)
        .map(|row| {
            [
                row[0].trim_matches('`').to_string(),
                row[1].to_string(),
                row[2].to_string(),
            ]
        })
        .collect();
    let listed: Vec<[String; 3]> = catalog
        .iter()
        .map(|n| [n.code.to_string(), n.title.clone(), n.lifted_by.clone()])
        .collect();
    assert_eq!(texts, listed);
    // The fields of an entry, as the type holds them.
    let entry = serde_json::to_value(&catalog[0]).unwrap();
    for key in entry.as_object().unwrap().keys() {
        assert!(
            section.contains(&format!("`{key}`")),
            "section 16.3 does not name the field {key}"
        );
    }
    let reasons: Vec<(String, bool)> = rows
        .iter()
        .filter(|row| row.len() == 5)
        .map(|cells| {
            let line = cells.join(" | ");
            let mark = cells[4];
            assert!(
                mark.starts_with("true") != mark.starts_with("false"),
                "{line}"
            );
            (
                cells[0].trim_matches('`').to_string(),
                mark.starts_with("true"),
            )
        })
        .collect();
    let listed: Vec<(String, bool)> = catalog
        .iter()
        .map(|n| (n.code.to_string(), n.feature_request))
        .collect();
    assert_eq!(reasons, listed);

    let section = rules_between("### 1.3 Supported arrangements", "## 2. Layout");
    let messages: Vec<(String, String, String, bool)> = section
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            let cells = cells(line);
            assert_eq!(cells.len(), 5, "{line}");
            // The message and the way forward are written in quotation marks.
            let quoted = |cell: &str| {
                assert!(
                    cell.len() > 2 && cell.starts_with('"') && cell.ends_with('"'),
                    "{line}"
                );
                cell[1..cell.len() - 1].to_string()
            };
            let mark = cells[4];
            assert!(mark.starts_with("yes") != mark.starts_with("no"), "{line}");
            (
                cells[0].trim_matches('`').to_string(),
                quoted(cells[2]),
                quoted(cells[3]),
                mark.starts_with("yes"),
            )
        })
        .collect();
    let listed: Vec<(String, String, String, bool)> = catalog
        .into_iter()
        .map(|n| (n.code.to_string(), n.text, n.way_forward, n.feature_request))
        .collect();
    assert_eq!(messages, listed);
    // The only reason without the sentence is the one that is a property of
    // Table 1 and not of the tool.
    let without: Vec<&str> = listed
        .iter()
        .filter(|(_, _, _, sentence)| !sentence)
        .map(|(code, _, _, _)| code.as_str())
        .collect();
    assert_eq!(without, ["no-table1-criterion"]);
}

/// The rules name no code that left the closed sets: a removed code is not
/// documented as if it could still appear in a result.
#[test]
fn rules_name_no_removed_code() {
    let live: BTreeSet<&str> = {
        use crate::catalog::{DiagnosticCode, NotSupportedCode, StatusCode};
        (DiagnosticCode::ALL.iter().map(|c| c.as_str()))
            .chain(StatusCode::ALL.iter().map(|c| c.as_str()))
            .chain(NotSupportedCode::ALL.iter().map(|c| c.as_str()))
            .collect()
    };
    let removed = REMOVED_DIAGNOSTIC_CODES
        .iter()
        .chain(&REMOVED_STATUS_CODES)
        .chain(&REMOVED_REASON_CODES);
    for code in removed {
        // A text that left one set and is a code of another is still named.
        if live.contains(code) {
            continue;
        }
        assert!(
            !ARCHITECTURE.contains(&format!("`{code}`")),
            "docs/architecture.md still names the removed code {code}"
        );
    }
    for name in ["ReviewRequired", "reviewRequired", "BeyondTable1Code"] {
        assert!(
            !ARCHITECTURE.contains(&format!("`{name}`")),
            "docs/architecture.md still names {name}"
        );
    }
}

/// Architecture 7, items 1, 2, 5 and 6, and 20.2, step 4: a file of
/// format 2 states its dependences, its changes, the record of the
/// confirmation and the notes of a migration with the keys of the rules.
/// A change that holds nothing but its units is evaluated and has no
/// reason and no Real Power; the Real Power of an item is a required
/// number.
///
/// Fails when a key of the rules is not read or is read under another
/// name, when a change without `evaluated` is read as de-selected (a
/// state would leave the evaluation by a key the file does not hold),
/// and when an item of `realPower` without `mw`, or with an empty one,
/// loads: the Real Power basis of a unit would be replaced by a number
/// that the file does not state.
#[test]
fn configuration_entries_are_read_as_the_file_states_them() {
    let file = |configurations: Value| {
        json!({
            "schemaVersion": 2,
            "operatingConfigurations": configurations,
            "confirmation": {
                "by": "A. Reviewer",
                "date": "2026-02-01",
                "fingerprint": "0f",
                "engineVersion": "0.1.0",
                "states": ["g1", "out:g1"]
            },
            "migrationNotes": [{ "path": "study", "message": "A note" }]
        })
        .to_string()
    };
    let loaded = load_project(&file(json!({
        "dependences": [{ "unit": "g3", "runsOnlyWith": ["g1", "g2"] }],
        "changes": [
            { "inService": ["g1"], "outOfService": ["g2", "g3"] },
            {
                "inService": ["g1", "g3"],
                "outOfService": ["g2"],
                "evaluated": false,
                "reason": "A reason",
                "realPower": [{ "unit": "g3", "mw": 20.0, "reference": "A reference" }]
            }
        ]
    })))
    .unwrap();
    assert_eq!(loaded.warnings, []);
    let text = |texts: &[&str]| -> Vec<String> { texts.iter().map(|t| t.to_string()).collect() };
    assert_eq!(
        loaded.project.operating_configurations,
        OperatingConfigurations {
            dependences: vec![UnitDependence {
                unit: "g3".to_string(),
                runs_only_with: text(&["g1", "g2"]),
            }],
            changes: vec![
                ConfigurationChange {
                    in_service: text(&["g1"]),
                    out_of_service: text(&["g2", "g3"]),
                    evaluated: true,
                    reason: String::new(),
                    real_power: Vec::new(),
                },
                ConfigurationChange {
                    in_service: text(&["g1", "g3"]),
                    out_of_service: text(&["g2"]),
                    evaluated: false,
                    reason: "A reason".to_string(),
                    real_power: vec![UnitRealPower {
                        unit: "g3".to_string(),
                        mw: 20.0,
                        reference: "A reference".to_string(),
                    }],
                },
            ],
        }
    );
    assert_eq!(
        loaded.project.confirmation,
        Some(Confirmation {
            by: "A. Reviewer".to_string(),
            date: "2026-02-01".to_string(),
            fingerprint: "0f".to_string(),
            engine_version: "0.1.0".to_string(),
            states: text(&["g1", "out:g1"]),
        })
    );
    assert_eq!(
        loaded.project.migration_notes,
        [MigrationNote {
            path: "study".to_string(),
            message: "A note".to_string(),
        }]
    );
    // A project without the keys has no entry, no record and no note; the
    // change that `Default` gives is evaluated, like one read from a file.
    let empty = load_project(r#"{"schemaVersion":2}"#).unwrap().project;
    assert_eq!(
        empty.operating_configurations,
        OperatingConfigurations::default()
    );
    assert!(empty.operating_configurations.dependences.is_empty());
    assert!(empty.operating_configurations.changes.is_empty());
    assert_eq!(empty.confirmation, None);
    assert!(empty.migration_notes.is_empty());
    assert!(ConfigurationChange::default().evaluated);

    // The Real Power of an item is required.
    let item = "operatingConfigurations.changes[0].realPower[0]";
    for (real_power, message) in [
        (
            json!({ "unit": "g3", "reference": "A reference" }),
            format!("{item}: missing field `mw`"),
        ),
        (
            json!({ "unit": "g3", "mw": null, "reference": "A reference" }),
            format!("{item}.mw: invalid type: null, expected f64"),
        ),
        (
            json!({ "unit": "g3", "mw": "20", "reference": "A reference" }),
            format!("{item}.mw: invalid type: string \"20\", expected f64"),
        ),
    ] {
        let refused = invalid_project(&file(json!({
            "changes": [{ "inService": ["g1", "g3"], "realPower": [real_power] }]
        })));
        assert_eq!(refused, message);
    }
}

/// Words used (architecture, before statement 1; owner's addition of
/// 2026-12-20): the tool does not assume that the user is an engineer, and
/// every text it shows says "the user". The word stands only in
/// "engineering" and in the one sentence of the generated document that
/// says so.
///
/// Fails when a text of the catalogue, a message of the migration, a
/// declaration or a comment of a generated TypeScript binding (a type
/// name, a field name, a doc comment), or the generated document calls
/// the person at the tool an engineer; and when a type that is exported
/// to TypeScript is not reached from the roots this test reads.
#[test]
fn the_tool_says_the_user_and_not_the_engineer() {
    // Every place where the word stands outside "engineering", with its
    // line. `EngineError`, the error type of the engine, holds the letters
    // without the word.
    fn found(text: &str) -> Vec<String> {
        let lower = text.to_ascii_lowercase();
        (lower.match_indices("engineer"))
            .filter(|(at, word)| {
                !lower[at + word.len()..].starts_with("ing")
                    && !text[*at..].starts_with("EngineError")
            })
            .map(|(at, _)| {
                let from = text[..at].rfind('\n').map_or(0, |start| start + 1);
                let to = text[at..].find('\n').map_or(text.len(), |end| at + end);
                text[from..to].trim().to_string()
            })
            .collect()
    }
    let none = Vec::<String>::new();
    // The check finds the word where it stands, also with a capital, and
    // passes the three forms that are not the word.
    assert_eq!(
        found("selected by the engineer;\nthe Engineer's own").len(),
        2
    );
    assert_eq!(
        found("engineeringJudgement, Engineering basis, EngineError"),
        none
    );

    // The catalogue, as the interface receives it.
    assert_eq!(found(&serde_json::to_string(&catalog()).unwrap()), none);

    // The built-in examples with their names, their descriptions and
    // every text of their projects.
    assert_eq!(
        found(&serde_json::to_string(&example_projects()).unwrap()),
        none
    );

    // The migration: every message that a stored version 1 file gives,
    // and the source of the step with the messages no stored file gives.
    for (name, file) in V1_CASES.iter().chain([("project-v1", V1_FIXTURE)].iter()) {
        let loaded = load_project(file).unwrap();
        for warning in &loaded.warnings {
            assert_eq!(found(&warning.message), none, "{name}: {}", warning.path);
        }
        for note in &loaded.project.migration_notes {
            assert_eq!(found(&note.message), none, "{name}: {}", note.path);
        }
    }
    assert_eq!(found(include_str!("../migrate.rs")), none);

    // The TypeScript bindings: every declaration that is reached from the
    // roots of the contract, with its comments.
    struct Declarations {
        cfg: ts_rs::Config,
        seen: BTreeSet<std::any::TypeId>,
        texts: Vec<(String, String)>,
    }
    impl ts_rs::TypeVisitor for Declarations {
        fn visit<T: TS + 'static + ?Sized>(&mut self) {
            if T::output_path().is_none() || !self.seen.insert(std::any::TypeId::of::<T>()) {
                return;
            }
            let declaration = T::export_to_string(&self.cfg).unwrap();
            self.texts.push((T::name(&self.cfg), declaration));
            T::visit_dependencies(self);
        }
    }
    let mut declarations = Declarations {
        cfg: ts_rs::Config::default(),
        seen: BTreeSet::new(),
        texts: Vec::new(),
    };
    {
        use ts_rs::TypeVisitor;
        declarations.visit::<Project>();
        declarations.visit::<Evaluation>();
        declarations.visit::<Catalog>();
        declarations.visit::<LoadedProject>();
        declarations.visit::<ExampleProject>();
        declarations.visit::<ConfirmationState>();
    }
    for (name, declaration) in &declarations.texts {
        assert_eq!(found(name), none);
        assert_eq!(found(declaration), none, "the binding of {name}");
    }
    // No exported type is left out: every type that the sources of the
    // engine mark for export is among those the roots reach.
    let reached: BTreeSet<&str> = (declarations.texts.iter())
        .map(|(name, _)| name.as_str())
        .collect();
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut marked = 0;
    for directory in [sources.clone(), sources.join("model")] {
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            for (at, _) in source.match_indices("#[ts(export") {
                let name = (source[at..].lines())
                    .find_map(|line| {
                        let line = line.trim_start();
                        (line.strip_prefix("pub struct "))
                            .or_else(|| line.strip_prefix("pub enum "))
                    })
                    .and_then(|rest| rest.split([' ', '{', '(', '<', ';']).next())
                    .unwrap_or_else(|| panic!("{}: a mark without a type", path.display()));
                // The mark inside the macro of the code tables stands for
                // the enumerations of the codes, which the catalogue names.
                if name.starts_with('$') {
                    continue;
                }
                assert!(
                    reached.contains(name),
                    "{name} is exported and not read here"
                );
                marked += 1;
            }
        }
    }
    assert!(marked > 200, "{marked} types are marked for export");

    // The generated document holds the word once: in the sentence that
    // says what the tool does not assume.
    let document = found(&engineering_basis_markdown());
    assert_eq!(document.len(), 1, "{document:?}");
    assert!(
        document[0].ends_with("The tool does not assume that the user is an engineer."),
        "{document:?}"
    );
}
