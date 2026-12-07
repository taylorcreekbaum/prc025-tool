//! Reading a project file: migration between schema versions and reporting
//! of keys this version does not know.
//!
//! A file is read in four steps (architecture 20):
//! 1. The text is parsed to a JSON value. `schemaVersion` must be a whole
//!    number of at least 1.
//! 2. A version newer than [`SCHEMA_VERSION`] is refused. For an older
//!    version the migration steps are applied in order, one per version, to
//!    the JSON value. A step is a pure function of the value.
//! 3. The migrated value is parsed into the typed [`Project`]. Keys that are
//!    absent take their defaults.
//! 4. The typed project is written back to a JSON value and compared with
//!    the migrated value: every object key of the file that the typed
//!    project does not write is reported as `unknown-field`. Unknown keys
//!    never stop a file from opening and are never kept: saving the project
//!    drops them, which the warning says.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use ts_rs::TS;

use crate::model::{Project, SCHEMA_VERSION};
use crate::EngineError;

/// Something the user should know about a file that was opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoadWarning {
    /// `unknown-field`: a key of the file is not known to this version and
    /// will be dropped when the project is saved. `migration-note`: a
    /// migration step could not carry a value over unchanged, or left a
    /// choice to be made.
    pub code: String,
    /// JSON path from the root of the file, e.g.
    /// `nodes[3].component.impedance`.
    pub path: String,
    pub message: String,
}

/// A project as read from a file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoadedProject {
    /// The project at the current schema version.
    pub project: Project,
    /// Schema version of the file when it was older than the current one.
    pub migrated_from: Option<u32>,
    pub warnings: Vec<LoadWarning>,
}

/// One migration step: rewrites a value of schema version `n` into version
/// `n + 1` and appends notes for the user.
type Step = fn(&mut Value, &mut Vec<LoadWarning>);

/// `STEPS[n - 1]` migrates version `n` to version `n + 1`. There is exactly
/// one step per version below [`SCHEMA_VERSION`].
const STEPS: &[Step] = &[v1_to_v2];

/// Read a project file (steps 1 to 4 above).
pub fn load_project(project_json: &str) -> Result<LoadedProject, EngineError> {
    let mut value: Value = serde_json::from_str(project_json)
        .map_err(|e| EngineError::InvalidProject(e.to_string()))?;
    let mut warnings = Vec::new();
    let migrated_from = migrate(&mut value, &mut warnings)?;
    let project: Project = serde_json::from_value(value.clone())
        .map_err(|e| EngineError::InvalidProject(e.to_string()))?;
    let written =
        serde_json::to_value(&project).map_err(|e| EngineError::Serialize(e.to_string()))?;
    let mut path = String::new();
    unknown_fields(&value, &written, &mut path, &mut warnings);
    Ok(LoadedProject {
        project,
        migrated_from,
        warnings,
    })
}

/// Bring a JSON value to the current schema version. Returns the version
/// the value had when it was older.
pub fn migrate(
    value: &mut Value,
    notes: &mut Vec<LoadWarning>,
) -> Result<Option<u32>, EngineError> {
    let found = value
        .as_object()
        .and_then(|o| o.get("schemaVersion"))
        .and_then(Value::as_u64)
        .filter(|v| *v >= 1)
        .ok_or_else(|| {
            EngineError::InvalidProject(
                "the file has no schemaVersion, or it is not a whole number of at least 1"
                    .to_string(),
            )
        })?;
    let found = u32::try_from(found).unwrap_or(u32::MAX);
    if found > SCHEMA_VERSION {
        return Err(EngineError::UnsupportedSchema {
            found,
            supported: SCHEMA_VERSION,
        });
    }
    if found == SCHEMA_VERSION {
        return Ok(None);
    }
    for version in found..SCHEMA_VERSION {
        STEPS[(version - 1) as usize](value, notes);
        value["schemaVersion"] = json!(version + 1);
    }
    Ok(Some(found))
}

/// Report every object key of `file` that `written` does not have.
fn unknown_fields(file: &Value, written: &Value, path: &mut String, out: &mut Vec<LoadWarning>) {
    match (file, written) {
        (Value::Object(file), Value::Object(written)) => {
            for (key, value) in file {
                let length = path.len();
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(key);
                match written.get(key) {
                    Some(known) => unknown_fields(value, known, path, out),
                    None => out.push(LoadWarning {
                        code: "unknown-field".to_string(),
                        path: path.clone(),
                        message: format!(
                            "\"{key}\" is not known to this version of the file format. It is ignored and will not be written when the project is saved."
                        ),
                    }),
                }
                path.truncate(length);
            }
        }
        (Value::Array(file), Value::Array(written)) => {
            for (index, (value, known)) in file.iter().zip(written).enumerate() {
                let length = path.len();
                path.push_str(&format!("[{index}]"));
                unknown_fields(value, known, path, out);
                path.truncate(length);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Version 1 to version 2
// ---------------------------------------------------------------------------

fn note(notes: &mut Vec<LoadWarning>, path: String, message: &str) {
    notes.push(LoadWarning {
        code: "migration-note".to_string(),
        path,
        message: message.to_string(),
    });
}

/// Remove `key` and return its value when it is present and not null.
fn take(object: &mut Map<String, Value>, key: &str) -> Option<Value> {
    object.remove(key).filter(|v| !v.is_null())
}

/// Version 1 to version 2.
///
/// A key that is absent from a version 1 file is given its version 1
/// default wherever version 2 has no default or a different one (transformer
/// role `gsu`, CT secondary 5 A, VT ratio secondary 1, restraint evaluation
/// at the calculated voltage). One exception: version 1 read an impedance
/// without X/R as a pure reactance; version 2 requires that choice from the
/// user (owner decision D3), so it is left open and a note is written.
fn v1_to_v2(root: &mut Value, notes: &mut Vec<LoadWarning>) {
    let Some(project) = root.as_object_mut() else {
        return;
    };

    // Study settings.
    let study = project.entry("study").or_insert_with(|| json!({}));
    if let Some(study) = study.as_object_mut() {
        if study.get("voltageIteration").and_then(Value::as_str) == Some("converged") {
            study.insert("voltageIteration".to_string(), json!("exact"));
        }
        study
            .entry("restraintEvaluation")
            .or_insert_with(|| json!("atCalculatedVoltage"));
    }

    // Nodes. Signal edges of relays that get more than one current or
    // voltage input are re-pointed afterwards: (relay id, CT or VT id, old
    // port, new port).
    let mut rewires: Vec<(String, String, &'static str, String)> = Vec::new();
    if let Some(nodes) = project.get_mut("nodes").and_then(Value::as_array_mut) {
        for (index, node) in nodes.iter_mut().enumerate() {
            let node_id = node
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let Some(component) = node.get_mut("component").and_then(Value::as_object_mut) else {
                continue;
            };
            let path = format!("nodes[{index}].component");
            match component
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
            {
                "relay" => v2_relay(component, &node_id, &path, &mut rewires, notes),
                "breaker" => {
                    if let Some(elements) = component
                        .get_mut("tripUnit")
                        .and_then(Value::as_object_mut)
                        .and_then(|t| t.get_mut("elements"))
                        .and_then(Value::as_array_mut)
                    {
                        for (i, element) in elements.iter_mut().enumerate() {
                            if let Some(element) = element.as_object_mut() {
                                element.remove("ct");
                                element.remove("vt");
                                v2_element(
                                    element,
                                    &format!("{path}.tripUnit.elements[{i}]"),
                                    notes,
                                );
                            }
                        }
                    }
                }
                "transformer2W" => v2_transformer2w(component, &path, notes),
                "transformer3W" => v2_transformer3w(component),
                "asyncResource" => v2_async_resource(component, &path, notes),
                "ct" => {
                    component.entry("secondaryA").or_insert_with(|| json!(5.0));
                }
                "vt" => {
                    component
                        .entry("ratioSecondary")
                        .or_insert_with(|| json!(1.0));
                }
                _ => {}
            }
        }
    }

    if let Some(edges) = project.get_mut("edges").and_then(Value::as_array_mut) {
        for (relay, source, old_port, new_port) in &rewires {
            for edge in edges.iter_mut() {
                let ends = [("from", "to"), ("to", "from")];
                for (relay_end, source_end) in ends {
                    let at_relay = edge[relay_end]["node"].as_str() == Some(relay)
                        && edge[relay_end]["port"].as_str() == Some(old_port);
                    let at_source = edge[source_end]["node"].as_str() == Some(source)
                        && edge[source_end]["port"].as_str() == Some("s");
                    if at_relay && at_source {
                        edge[relay_end]["port"] = json!(new_port);
                    }
                }
            }
        }
    }
}

/// Relay: `programmed` becomes one input per distinct CT and VT named by
/// the elements; elements name inputs instead of CTs and VTs.
fn v2_relay(
    relay: &mut Map<String, Value>,
    relay_id: &str,
    path: &str,
    rewires: &mut Vec<(String, String, &'static str, String)>,
    notes: &mut Vec<LoadWarning>,
) {
    let programmed = take(relay, "programmed")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let value = |key: &str| programmed.get(key).cloned().unwrap_or(Value::Null);

    // Distinct CTs and VTs named by the elements, in order of appearance.
    let mut cts: Vec<String> = Vec::new();
    let mut vts: Vec<String> = Vec::new();
    if let Some(elements) = relay.get("elements").and_then(Value::as_array) {
        for element in elements {
            for (key, list) in [("ct", &mut cts), ("vt", &mut vts)] {
                if let Some(id) = element.get(key).and_then(Value::as_str) {
                    if !list.iter().any(|known| known == id) {
                        list.push(id.to_string());
                    }
                }
            }
        }
    }
    let input_id = |prefix: &str, index: usize| {
        if index == 0 {
            prefix.to_string()
        } else {
            format!("{prefix}{}", index + 1)
        }
    };

    let mut inputs = Vec::new();
    // The first CT and the first VT stay on the ports `i` and `v`; the
    // wiring of every further one is moved to its own input.
    for (index, ct) in cts.iter().enumerate().skip(1) {
        rewires.push((relay_id.to_string(), ct.clone(), "i", input_id("i", index)));
    }
    for (index, vt) in vts.iter().enumerate().skip(1) {
        rewires.push((relay_id.to_string(), vt.clone(), "v", input_id("v", index)));
    }
    for index in 0..cts.len().max(1) {
        let id = input_id("i", index);
        inputs.push(json!({
            "id": id,
            "label": if index == 0 { "I".to_string() } else { format!("I{}", index + 1) },
            "config": {
                "type": "current",
                "ctPrimaryA": value("ctPrimaryA"),
                "ctSecondaryA": value("ctSecondaryA"),
                "ctConnection": null,
                "ratedCurrentA": null,
                "nominalCurrentA": value("nominalCurrentA"),
            }
        }));
    }
    for index in 0..vts.len().max(1) {
        let id = input_id("v", index);
        let basis = match value("nominalVoltageBasis") {
            Value::Null => json!("lineToLine"),
            other => other,
        };
        inputs.push(json!({
            "id": id,
            "label": if index == 0 { "V".to_string() } else { format!("V{}", index + 1) },
            "config": {
                "type": "voltage",
                "vtRatio": value("vtRatio"),
                "vtConnection": null,
                "nominalVoltage": value("nominalVoltageV"),
                "nominalVoltageForm": "secondaryVolts",
                "nominalVoltageBasis": basis,
            }
        }));
    }
    if cts.len() > 1 || vts.len() > 1 {
        note(
            notes,
            format!("{path}.inputs"),
            "The elements of this relay named more than one CT or VT. One relay input was created for each, all with the ratio that was programmed for the relay as a whole; check the programmed ratio of every input.",
        );
    }
    relay.insert("inputs".to_string(), Value::Array(inputs));
    relay.insert("baseMva".to_string(), value("baseMva"));
    relay.insert("baseKv".to_string(), value("baseKv"));

    if let Some(elements) = relay.get_mut("elements").and_then(Value::as_array_mut) {
        for (i, element) in elements.iter_mut().enumerate() {
            let Some(element) = element.as_object_mut() else {
                continue;
            };
            for (key, new_key, prefix, list) in [
                ("ct", "currentInput", "i", &cts),
                ("vt", "voltageInput", "v", &vts),
            ] {
                let named = take(element, key).and_then(|v| v.as_str().map(str::to_string));
                let index = named.and_then(|id| list.iter().position(|known| *known == id));
                // An element that named nothing keeps "no input named": with
                // one input of the kind that input is used.
                let input = index
                    .map(|index| json!(input_id(prefix, index)))
                    .unwrap_or(Value::Null);
                element.insert(new_key.to_string(), input);
            }
            v2_element(element, &format!("{path}.elements[{i}]"), notes);
        }
    }
}

/// Protective element (relay or trip unit).
fn v2_element(element: &mut Map<String, Value>, path: &str, notes: &mut Vec<LoadWarning>) {
    // Exclusion claim: number -> identifier.
    if let Some(claim) = element.get_mut("exclusion").and_then(Value::as_object_mut) {
        match take(claim, "number")
            .and_then(|n| n.as_u64())
            .filter(|n| (1..=8).contains(n))
        {
            Some(number) => {
                claim.insert("exclusion".to_string(), json!(format!("e{number}")));
            }
            None => {
                element.insert("exclusion".to_string(), Value::Null);
                note(
                    notes,
                    format!("{path}.exclusion"),
                    "The exclusion claim had no valid number and was removed.",
                );
            }
        }
    }
    // The distance-supervisor scheme role is now a claim of Exclusion 3.
    if element.get("scheme").and_then(Value::as_str) == Some("distanceSupervisor") {
        element.insert("scheme".to_string(), json!("standalone"));
        if element.get("exclusion").is_none_or(Value::is_null) {
            element.insert(
                "exclusion".to_string(),
                json!({ "exclusion": "e3", "justification": "", "evidenceReference": "", "supervisedElement": null }),
            );
        }
        note(
            notes,
            format!("{path}.exclusion"),
            "The scheme role \"distance supervisor\" is now a claim of Exclusion 3. Select the supervised distance element and enter the justification.",
        );
    }
    // One simulation result -> list.
    let simulations = take(element, "simulation")
        .map(|s| vec![s])
        .unwrap_or_default();
    element.insert("simulations".to_string(), Value::Array(simulations));
    // Symmetric tolerance -> pickup tolerance.
    if let Some(percent) = take(element, "tolerancePercent") {
        element.insert(
            "pickupTolerance".to_string(),
            json!({ "type": "percent", "minusPercent": percent, "plusPercent": percent }),
        );
    }

    let non_directional = element
        .get("direction")
        .and_then(Value::as_str)
        .unwrap_or("nonDirectional")
        == "nonDirectional";
    let Some(function) = element.get_mut("function").and_then(Value::as_object_mut) else {
        return;
    };
    match function
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
    {
        "overcurrent" => {
            let kind = function
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let plain = match kind {
                "directionalInstantaneous67" => Some("instantaneous50"),
                "directionalTime67" => Some("time51"),
                _ => None,
            };
            if let Some(plain) = plain {
                function.insert("kind".to_string(), json!(plain));
                if non_directional {
                    note(
                        notes,
                        format!("{path}.direction"),
                        "The element was a directional overcurrent element without a direction. It is read as non-directional; set the direction.",
                    );
                }
            }
        }
        "distance" => {
            if let Some(offset) = function.remove("reverseOffset") {
                function.insert("offset".to_string(), offset);
            }
            if let Some(angle) = function.remove("lensAngleDeg") {
                function.insert("comparatorAngleDeg".to_string(), angle);
            }
            if let Some(load) = function
                .get_mut("loadEncroachment")
                .and_then(Value::as_object_mut)
            {
                load.insert("type".to_string(), json!("impedanceArc"));
            }
        }
        "voltageRestrained" => {
            if let Some(minimum) = take(function, "minimumMultiplier").and_then(|m| m.as_f64()) {
                function.insert(
                    "restraint".to_string(),
                    json!({
                        "points": [
                            { "voltagePu": 0.0, "multiple": minimum },
                            { "voltagePu": minimum, "multiple": minimum },
                            { "voltagePu": 1.0, "multiple": 1.0 }
                        ],
                        "reference": format!("Migrated from file format 1: proportional to voltage, minimum {minimum}"),
                    }),
                );
            }
        }
        _ => {}
    }
}

/// Two-winding transformer: impedance entry and separate tap changers.
fn v2_transformer2w(
    transformer: &mut Map<String, Value>,
    path: &str,
    notes: &mut Vec<LoadWarning>,
) {
    transformer.entry("role").or_insert_with(|| json!("gsu"));

    let base_mva = take(transformer, "baseMva").unwrap_or(Value::Null);
    let z_percent = take(transformer, "zPercent");
    let x_over_r = take(transformer, "xOverR");
    let entry = match (z_percent, x_over_r) {
        (z, Some(x_over_r)) => json!({ "type": "zAndXOverR", "zPercent": z, "xOverR": x_over_r }),
        (Some(z), None) => {
            note(
                notes,
                format!("{path}.impedance.entry.resistance"),
                "The impedance was entered without X/R. Choose between a typical X/R for the transformer size and a pure reactance.",
            );
            json!({ "type": "zOnly", "zPercent": z, "resistance": null })
        }
        (None, None) => json!({ "type": "zOnly", "zPercent": null, "resistance": null }),
    };
    transformer.insert(
        "impedance".to_string(),
        json!({ "baseMva": base_mva, "entry": entry }),
    );

    let tap = take(transformer, "tap")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let winding = tap
        .get("side")
        .cloned()
        .filter(|v| !v.is_null())
        .unwrap_or(json!("hv"));
    let value = |key: &str| tap.get(key).cloned().unwrap_or(Value::Null);
    if tap.get("kind").and_then(Value::as_str) == Some("ltc") {
        transformer.insert("detc".to_string(), json!({ "type": "notFitted" }));
        transformer.insert(
            "ltc".to_string(),
            json!({ "winding": winding, "minKv": value("minKv"), "maxKv": value("maxKv") }),
        );
    } else {
        let detc = match value("inServiceKv") {
            Value::Null => Value::Null,
            in_service => json!({
                "type": "fitted",
                "winding": winding,
                "inServiceKv": in_service,
                "positionLabel": "",
                "evidenceReference": "",
                "evidenceDate": "",
            }),
        };
        transformer.insert("detc".to_string(), detc);
        transformer.insert("ltc".to_string(), Value::Null);
    }
}

/// Three-winding transformer: winding voltages become winding objects.
fn v2_transformer3w(transformer: &mut Map<String, Value>) {
    transformer.entry("role").or_insert_with(|| json!("gsu"));
    let max_mva = take(transformer, "maxMva").unwrap_or(Value::Null);
    for (old, new) in [("w1Kv", "w1"), ("w2Kv", "w2"), ("w3Kv", "w3")] {
        let rated_kv = take(transformer, old).unwrap_or(Value::Null);
        let winding_mva = if new == "w1" {
            max_mva.clone()
        } else {
            Value::Null
        };
        transformer.insert(
            new.to_string(),
            json!({ "ratedKv": rated_kv, "maxMva": winding_mva }),
        );
    }
}

/// Asynchronous resource: capability curve object, reported MVA.
fn v2_async_resource(resource: &mut Map<String, Value>, path: &str, notes: &mut Vec<LoadWarning>) {
    let curve = match take(resource, "capabilityCurve") {
        Some(Value::Array(points)) if !points.is_empty() => {
            note(
                notes,
                format!("{path}.capabilityCurve.reference"),
                "The capability curve has no reference. Option 5b is not available until the manufacturer document is entered.",
            );
            json!({ "points": points, "interpolation": "step", "reference": "" })
        }
        _ => Value::Null,
    };
    resource.insert("capabilityCurve".to_string(), curve);

    let mw = take(resource, "electedMw").and_then(|v| v.as_f64());
    let mvar = take(resource, "electedMvar").and_then(|v| v.as_f64());
    match (mw, mvar) {
        (Some(mw), Some(mvar)) => {
            resource.insert("reportedMva".to_string(), json!(mw.hypot(mvar)));
        }
        (None, None) => {}
        _ => note(
            notes,
            format!("{path}.reportedMva"),
            "Only one of elected MW and elected Mvar was entered. Enter the reported capability in MVA.",
        ),
    }
}
