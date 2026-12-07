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

/// Report the keys of a version 1 object that the migration consumes whole
/// (`tap`, `programmed`) and that version 1 did not know: step 4 of the
/// loader never sees them.
fn unknown_keys(
    object: &Map<String, Value>,
    known: &[&str],
    path: &str,
    notes: &mut Vec<LoadWarning>,
) {
    for key in object.keys().filter(|key| !known.contains(&key.as_str())) {
        notes.push(LoadWarning {
            code: "unknown-field".to_string(),
            path: format!("{path}.{key}"),
            message: format!(
                "\"{key}\" is not known to this version of the file format. It is ignored and will not be written when the project is saved."
            ),
        });
    }
}

/// CTs and VTs of one relay according to the signal edges of a version 1
/// file, in edge order.
#[derive(Default)]
struct Wired {
    cts: Vec<String>,
    vts: Vec<String>,
}

/// What `v2_relay` asks of the edges: wires to re-point and wires to add.
#[derive(Default)]
struct WiringChanges {
    /// (relay id, CT or VT id, new port): every signal edge between the two
    /// is re-pointed to the new port of the relay.
    rewires: Vec<(String, String, String)>,
    /// (CT or VT id, relay id, port): a signal edge that version 1 implied
    /// by naming the CT or VT on an element and that was not drawn.
    additions: Vec<(String, String, String)>,
}

/// Version 1 to version 2 (architecture 20.3).
///
/// Principle: the migrated file means what version 1 read, or says where
/// it does not.
/// - A key that is absent from a version 1 file is given its version 1
///   default wherever version 2 has no default or a different one
///   (transformer role `gsu`, CT secondary 5 A, VT ratio secondary 1,
///   restraint evaluation at the calculated voltage, curve family IEEE very
///   inverse, restraint minimum 0.25, blinder reach measured
///   perpendicularly).
/// - A value whose meaning changed is converted (lens angle).
/// - Where version 1 assumed a value that was not entered (pure reactance,
///   rated tap, rating plug equal to the sensor, flat capability, no
///   de-energised tap changer beside an on-load one), version 2 leaves the
///   value open, so that the options that need it report a missing input,
///   and a note is written. Nothing is assumed in its place.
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

    // Which CTs and VTs are wired to which relay. Version 1 let an element
    // name its CT; version 2 reads the wiring only.
    let kind_of: std::collections::BTreeMap<String, String> = project
        .get("nodes")
        .and_then(Value::as_array)
        .map(|nodes| {
            nodes
                .iter()
                .filter_map(|node| {
                    Some((
                        node.get("id")?.as_str()?.to_string(),
                        node.get("component")?.get("type")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut wired: std::collections::BTreeMap<String, Wired> = Default::default();
    if let Some(edges) = project.get("edges").and_then(Value::as_array) {
        for edge in edges {
            for (relay_end, source_end) in [("from", "to"), ("to", "from")] {
                let (Some(relay), Some(source)) = (
                    edge[relay_end]["node"].as_str(),
                    edge[source_end]["node"].as_str(),
                ) else {
                    continue;
                };
                if kind_of.get(relay).map(String::as_str) != Some("relay")
                    || edge[source_end]["port"].as_str() != Some("s")
                {
                    continue;
                }
                let entry = wired.entry(relay.to_string()).or_default();
                let list = match kind_of.get(source).map(String::as_str) {
                    Some("ct") => &mut entry.cts,
                    Some("vt") => &mut entry.vts,
                    _ => continue,
                };
                if !list.iter().any(|known| known == source) {
                    list.push(source.to_string());
                }
            }
        }
    }

    let mut changes = WiringChanges::default();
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
                "relay" => {
                    let empty = Wired::default();
                    let wired = wired.get(&node_id).unwrap_or(&empty);
                    v2_relay(
                        component,
                        &node_id,
                        &path,
                        wired,
                        &kind_of,
                        &mut changes,
                        notes,
                    );
                }
                "breaker" => {
                    if let Some(trip_unit) =
                        component.get_mut("tripUnit").and_then(Value::as_object_mut)
                    {
                        let no_plug = trip_unit.get("plugA").is_none_or(Value::is_null);
                        let has_sensor = trip_unit.get("sensorA").is_some_and(Value::is_number);
                        if no_plug && has_sensor {
                            note(
                                notes,
                                format!("{path}.tripUnit.plugA"),
                                "File format 1 took the sensor rating as the rating plug when none was entered. The rating plug is now left open: enter it for settings in multiples of the plug.",
                            );
                        }
                        if let Some(elements) =
                            trip_unit.get_mut("elements").and_then(Value::as_array_mut)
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
                }
                "transformer2W" => v2_transformer2w(component, &path, notes),
                "transformer3W" => v2_transformer3w(component, &path, notes),
                "asyncResource" => v2_async_resource(component, &path, notes),
                "ct" => {
                    component.entry("secondaryA").or_insert_with(|| json!(5.0));
                    // Version 2 has no default connection (architecture
                    // 20.3): the version 1 default is written out.
                    component
                        .entry("connection")
                        .or_insert_with(|| json!("wye"));
                }
                "line" => {
                    let not_export_only =
                        component.get("exportOnly").and_then(Value::as_bool) == Some(false);
                    if not_export_only {
                        note(
                            notes,
                            format!("{path}.exportBasis"),
                            "The line is marked as not export-only and file format 1 held no basis for that statement. Relays on the line are not taken out of the study until the basis is entered.",
                        );
                    }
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

    if !changes.additions.is_empty() && !project.get("edges").is_some_and(Value::is_array) {
        project.insert("edges".to_string(), json!([]));
    }
    if let Some(edges) = project.get_mut("edges").and_then(Value::as_array_mut) {
        for (relay, source, new_port) in &changes.rewires {
            for edge in edges.iter_mut() {
                for (relay_end, source_end) in [("from", "to"), ("to", "from")] {
                    let at_relay = edge[relay_end]["node"].as_str() == Some(relay);
                    let at_source = edge[source_end]["node"].as_str() == Some(source)
                        && edge[source_end]["port"].as_str() == Some("s");
                    if at_relay && at_source {
                        edge[relay_end]["port"] = json!(new_port);
                    }
                }
            }
        }
        for (source, relay, port) in &changes.additions {
            let mut id = format!("migrated-{source}-{relay}-{port}");
            while edges.iter().any(|edge| edge["id"].as_str() == Some(&id)) {
                id.push('-');
            }
            edges.push(json!({
                "id": id,
                "kind": "signal",
                "from": { "node": source, "port": "s" },
                "to": { "node": relay, "port": port },
            }));
        }
    }
}

/// Relay: `programmed` becomes one input per CT and per VT that belongs to
/// the relay (named by an element or wired to it); elements name inputs
/// instead of CTs and VTs.
///
/// Version 1: an element measures the CT it names, or "the only CT wired
/// to the relay". It never summed CTs. Therefore every CT gets an input of
/// its own, a CT that an element named without a drawn signal edge gets the
/// edge, and an element that named nothing on a relay with several CTs is
/// left without an input (version 2 reports the missing choice).
fn v2_relay(
    relay: &mut Map<String, Value>,
    relay_id: &str,
    path: &str,
    wired: &Wired,
    kind_of: &std::collections::BTreeMap<String, String>,
    changes: &mut WiringChanges,
    notes: &mut Vec<LoadWarning>,
) {
    let programmed = take(relay, "programmed")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    unknown_keys(
        &programmed,
        &[
            "ctPrimaryA",
            "ctSecondaryA",
            "vtRatio",
            "nominalCurrentA",
            "nominalVoltageV",
            "nominalVoltageBasis",
            "baseMva",
            "baseKv",
        ],
        &format!("{path}.programmed"),
        notes,
    );
    let value = |key: &str| programmed.get(key).cloned().unwrap_or(Value::Null);

    // CTs and VTs named by the elements, in order of appearance. A name
    // that is not a CT (VT) of the file is not carried over.
    let mut cts: Vec<String> = Vec::new();
    let mut vts: Vec<String> = Vec::new();
    if let Some(elements) = relay.get("elements").and_then(Value::as_array) {
        for element in elements {
            for (key, kind, list) in [("ct", "ct", &mut cts), ("vt", "vt", &mut vts)] {
                if let Some(id) = element.get(key).and_then(Value::as_str) {
                    let exists = kind_of.get(id).map(String::as_str) == Some(kind);
                    if exists && !list.iter().any(|known| known == id) {
                        list.push(id.to_string());
                    }
                }
            }
        }
    }
    let (named_cts, named_vts) = (cts.len(), vts.len());
    // Then the CTs and VTs that are wired to the relay and named by no
    // element.
    for (list, wired) in [(&mut cts, &wired.cts), (&mut vts, &wired.vts)] {
        for id in wired {
            if !list.iter().any(|known| known == id) {
                list.push(id.clone());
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

    for (prefix, what, list, named, wired) in [
        ("i", "CT", &cts, named_cts, &wired.cts),
        ("v", "VT", &vts, named_vts, &wired.vts),
    ] {
        for (index, id) in list.iter().enumerate() {
            let port = input_id(prefix, index);
            if wired.contains(id) {
                // Every signal edge of this CT or VT goes to its own input.
                changes
                    .rewires
                    .push((relay_id.to_string(), id.clone(), port.clone()));
                if index >= named && named > 0 {
                    note(
                        notes,
                        format!("{path}.inputs"),
                        &format!(
                            "{what} \"{id}\" is wired to this relay and was named by no element. It was given its own input \"{port}\", so that it is not added to the {what} the elements named."
                        ),
                    );
                }
            } else {
                changes
                    .additions
                    .push((id.clone(), relay_id.to_string(), port.clone()));
                note(
                    notes,
                    format!("{path}.inputs"),
                    &format!(
                        "An element named {what} \"{id}\", which had no signal connection to this relay. The connection to input \"{port}\" was added; check the wiring."
                    ),
                );
            }
        }
    }

    let mut inputs = Vec::new();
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
            "More than one CT or VT belongs to this relay. One relay input was created for each, all with the ratio that was programmed for the relay as a whole; check the programmed ratio of every input.",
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
            let element_path = format!("{path}.elements[{i}]");
            let uses_voltage = matches!(
                element
                    .get("function")
                    .and_then(|f| f.get("type"))
                    .and_then(Value::as_str),
                Some("distance" | "voltageRestrained" | "voltageControlled")
            );

            // Current: a list of inputs, empty when nothing was named.
            let named = take(element, "ct").and_then(|v| v.as_str().map(str::to_string));
            let index = named
                .as_ref()
                .and_then(|id| cts.iter().position(|known| known == id));
            let current = index
                .map(|index| json!([input_id("i", index)]))
                .unwrap_or(json!([]));
            element.insert("currentInputs".to_string(), current);
            // Voltage: one input or none.
            let named_vt = take(element, "vt").and_then(|v| v.as_str().map(str::to_string));
            let vt_index = named_vt
                .as_ref()
                .and_then(|id| vts.iter().position(|known| known == id));
            let voltage = vt_index
                .map(|index| json!(input_id("v", index)))
                .unwrap_or(Value::Null);
            element.insert("voltageInput".to_string(), voltage);

            for (key, what, named, found, several, relevant) in [
                (
                    "currentInputs",
                    "CT",
                    &named,
                    index.is_some(),
                    cts.len() > 1,
                    true,
                ),
                (
                    "voltageInput",
                    "VT",
                    &named_vt,
                    vt_index.is_some(),
                    vts.len() > 1,
                    uses_voltage,
                ),
            ] {
                match named {
                    Some(id) if !found => note(
                        notes,
                        format!("{element_path}.{key}"),
                        &format!(
                            "The element named {what} \"{id}\", which is not a {what} of the file. The reference was not carried over; choose the input."
                        ),
                    ),
                    None if several && relevant => note(
                        notes,
                        format!("{element_path}.{key}"),
                        &format!(
                            "The element named no {what} and the relay has more than one. Choose the input the element measures."
                        ),
                    ),
                    _ => {}
                }
            }
            v2_element(element, &element_path, notes);
        }
    }
}

/// Protective element (relay or trip unit).
fn v2_element(element: &mut Map<String, Value>, path: &str, notes: &mut Vec<LoadWarning>) {
    // An overridden application now needs a basis.
    if element
        .get("appliedOn")
        .and_then(Value::as_str)
        .is_some_and(|applied_on| applied_on != "auto")
    {
        note(
            notes,
            format!("{path}.appliedOnBasis"),
            "The application of the element was chosen by hand and file format 1 held no basis for the choice. Enter why the application derived from the diagram is replaced.",
        );
    }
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
        let claimed = element
            .get("exclusion")
            .and_then(|claim| claim.get("exclusion"))
            .and_then(Value::as_str)
            .map(str::to_string);
        match claimed.as_deref() {
            None => {
                element.insert(
                    "exclusion".to_string(),
                    json!({ "exclusion": "e3", "justification": "", "evidenceReference": "", "supervisedElement": null }),
                );
                note(
                    notes,
                    format!("{path}.exclusion"),
                    "The scheme role \"distance supervisor\" is now a claim of Exclusion 3. Select the supervised distance element and enter the justification.",
                );
            }
            Some("e3") => note(
                notes,
                format!("{path}.exclusion"),
                "The scheme role \"distance supervisor\" no longer exists; the element keeps its claim of Exclusion 3. Select the supervised distance element.",
            ),
            Some(other) => note(
                notes,
                format!("{path}.exclusion"),
                &format!(
                    "The scheme role \"distance supervisor\" no longer exists and was not carried over, because the element already claims Exclusion {}. That claim is kept. If the element supervises a distance element, claim Exclusion 3 instead.",
                    other.trim_start_matches('e')
                ),
            ),
        }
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
    // A curve without a family was an IEEE very inverse curve in version 1
    // (the version 2 default is definite time). Version 1 also allowed a
    // definite delay added to an inverse curve; version 2 has no such term.
    if let Some(curve) = function.get_mut("curve").and_then(Value::as_object_mut) {
        let family = curve
            .entry("family")
            .or_insert_with(|| json!("ieeeVeryInverse"))
            .as_str()
            .unwrap_or_default()
            .to_string();
        let added_delay = curve
            .get("definiteTimeS")
            .and_then(Value::as_f64)
            .is_some_and(|delay| delay != 0.0);
        if added_delay && family != "definiteTime" && family != "i2t" {
            note(
                notes,
                format!("{path}.function.curve.definiteTimeS"),
                "File format 1 allowed a definite delay added to an inverse-time curve. It is not carried over: the curve is read without the added delay, which is the faster reading.",
            );
        }
    }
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
            // Version 1 read an offset that was not entered as 0. Version 2
            // does not: the value is left open (architecture 12.1, 20.3).
            let shape = function
                .get("shape")
                .and_then(Value::as_str)
                .unwrap_or("mho");
            let needs_offset = matches!(shape, "mho" | "lens" | "quadrilateral");
            if needs_offset && function.get("offset").is_none_or(Value::is_null) {
                note(
                    notes,
                    format!("{path}.function.offset"),
                    "No reverse offset was entered. File format 1 then read it as 0 (a characteristic through the origin); this version does not assume it. Enter the offset of the relay, 0 for a characteristic through the origin.",
                );
            }
            // Version 1: 90 = circle, more than 90 = lens. Version 2:
            // comparator limit angle, less than 90 = lens (architecture
            // 12.1). The two are supplementary.
            if let Some(angle) = function.remove("lensAngleDeg") {
                let converted = match angle.as_f64() {
                    Some(v1) => {
                        if v1 != 90.0 {
                            note(
                                notes,
                                format!("{path}.function.comparatorAngleDeg"),
                                &format!(
                                    "The lens angle of file format 1 ({v1} degrees; 90 = circle, more than 90 = lens) was converted to the comparator limit angle of this version ({} degrees; less than 90 = lens). Check it against the relay setting.",
                                    180.0 - v1
                                ),
                            );
                        }
                        json!(180.0 - v1)
                    }
                    None => angle,
                };
                function.insert("comparatorAngleDeg".to_string(), converted);
            }
            // Version 1 blinder reach: perpendicular distance from the
            // origin.
            if let Some(blinders) = function.get_mut("blinders").and_then(Value::as_object_mut) {
                blinders
                    .entry("measure")
                    .or_insert_with(|| json!("perpendicular"));
            }
            if let Some(load) = function
                .get_mut("loadEncroachment")
                .and_then(Value::as_object_mut)
            {
                load.insert("type".to_string(), json!("impedanceArc"));
            }
        }
        "voltageControlled" => {
            // Version 2 has no default unit: the version 1 default is
            // written out.
            function
                .entry("voltageUnit")
                .or_insert_with(|| json!("secondaryVoltsLineToLine"));
        }
        "voltageRestrained" => {
            function
                .entry("voltageUnit")
                .or_insert_with(|| json!("secondaryVoltsLineToLine"));
            // An absent key is the version 1 default of 0.25; a key that is
            // present and empty stays "not entered".
            let minimum = match function.remove("minimumMultiplier") {
                None => Some(0.25),
                Some(entered) => entered.as_f64(),
            };
            if minimum.is_none() {
                note(
                    notes,
                    format!("{path}.function.restraint"),
                    "No minimum pickup multiplier was entered. Enter the restraint characteristic of the relay.",
                );
            }
            if let Some(minimum) = minimum {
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

    let role = transformer
        .get("role")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let ratio_used = matches!(role.as_str(), "gsu" | "collector" | "interconnection");
    let tap = take(transformer, "tap")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    unknown_keys(
        &tap,
        &["kind", "side", "inServiceKv", "minKv", "maxKv"],
        &format!("{path}.tap"),
        notes,
    );
    let winding = tap
        .get("side")
        .cloned()
        .filter(|v| !v.is_null())
        .unwrap_or(json!("hv"));
    let value = |key: &str| tap.get(key).cloned().unwrap_or(Value::Null);
    if tap.get("kind").and_then(Value::as_str) == Some("ltc") {
        // Version 1 had one tap changer per transformer. Whether a
        // de-energised tap changer is fitted beside the on-load one was
        // never stated, so it is left open.
        transformer.insert("detc".to_string(), Value::Null);
        transformer.insert(
            "ltc".to_string(),
            json!({ "winding": winding, "minKv": value("minKv"), "maxKv": value("maxKv") }),
        );
        if ratio_used {
            note(
                notes,
                format!("{path}.detc"),
                "File format 1 had one tap changer per transformer, here an on-load tap changer. State whether a de-energised tap changer is fitted as well; until then the voltages that use the ratio of this transformer are not calculated.",
            );
        }
    } else {
        let detc = match value("inServiceKv") {
            Value::Null => {
                if ratio_used {
                    note(
                        notes,
                        format!("{path}.detc"),
                        "No in-service tap was entered. File format 1 then used the rated winding voltage; this version does not assume it. State whether a de-energised tap changer is fitted and its in-service tap.",
                    );
                }
                Value::Null
            }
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
    uat_measurement_note(transformer, path, notes);
}

/// Option 13b needs more in version 2 than version 1 recorded.
fn uat_measurement_note(
    transformer: &Map<String, Value>,
    path: &str,
    notes: &mut Vec<LoadWarning>,
) {
    if transformer
        .get("uatMeasurement")
        .is_some_and(|measurement| !measurement.is_null())
    {
        note(
            notes,
            format!("{path}.associatedUnits"),
            "Option 13b now needs the generating units this transformer is associated with and the date of the measurement. The generator output of the measurement is read as the sum over those units.",
        );
    }
}

/// Three-winding transformer: winding voltages become winding objects.
fn v2_transformer3w(
    transformer: &mut Map<String, Value>,
    path: &str,
    notes: &mut Vec<LoadWarning>,
) {
    transformer.entry("role").or_insert_with(|| json!("gsu"));
    if matches!(
        transformer.get("role").and_then(Value::as_str),
        Some("gsu" | "collector" | "interconnection")
    ) {
        note(
            notes,
            format!("{path}.detc"),
            "File format 1 had no tap data for three-winding transformers and used the rated winding voltages. State whether a de-energised tap changer is fitted and its in-service tap.",
        );
    }
    uat_measurement_note(transformer, path, notes);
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
    // Version 2 has no default number of units: the version 1 default is
    // written out.
    resource.entry("unitCount").or_insert_with(|| json!(1));
    let curve = match take(resource, "capabilityCurve") {
        Some(Value::Array(points)) if !points.is_empty() => {
            note(
                notes,
                format!("{path}.capabilityCurve.reference"),
                "The capability curve has no reference. Option 5b is not available until the manufacturer document is entered.",
            );
            json!({ "points": points, "interpolation": "step", "reference": "" })
        }
        _ => {
            note(
                notes,
                format!("{path}.capabilityCurve"),
                "No capability curve was entered. File format 1 then read a flat capability of 1.0 per unit; this version does not assume it, and Option 5b is not available until the manufacturer curve is entered.",
            );
            Value::Null
        }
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
