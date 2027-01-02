//! Reading a project file: migration between schema versions and reporting
//! of keys this version does not know.
//!
//! A file is read in five steps (architecture 20):
//! 1. The text is parsed to a JSON value; a byte order mark at its start is
//!    skipped. `schemaVersion` must be a whole number of at least 1, and no
//!    object may hold a key twice.
//! 2. A version newer than [`SCHEMA_VERSION`] is refused. For an older
//!    version the migration steps are applied in order, one per version, to
//!    the JSON value. A step is a pure function of the value.
//! 3. Display-only values (position, rotation, size, waypoints, bus style,
//!    annotations, `savedBy`) are normalised: one that cannot be read is
//!    replaced by its default and reported as `display-value-reset`. Such a
//!    value never stops a file from opening.
//! 4. The migrated value is parsed into the typed [`Project`]. Keys that are
//!    absent take their defaults. A value of the wrong type is an error
//!    whose message begins with the JSON path of that value; a required key
//!    that is absent is reported with the path of the object that lacks it.
//! 5. The typed project is written back to a JSON value and compared with
//!    the migrated value. A value that the typed project writes as another
//!    kind of JSON value (a list where the format has an object) was read
//!    by position, not by its keys: it is a wrong type and is refused like
//!    the wrong types of step 4. Every object key of the file that the
//!    typed project does not write is reported as `unknown-field`. Unknown
//!    keys never stop a file from opening and are never kept: saving the
//!    project drops them, which the warning says.

use serde::de::{DeserializeOwned, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Map, Value};
use ts_rs::TS;

use crate::model::{Annotation, BusStyle, DiagramPoint, Project, SavedBy, SCHEMA_VERSION};
use crate::EngineError;

/// Something the user should know about a file that was opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoadWarning {
    /// `unknown-field`: a key of the file is not known to the version of
    /// the format the file is written in. It is not read and will be
    /// dropped when the project is saved. `migration-note`: a
    /// migration step could not carry a value over unchanged, or left a
    /// choice to be made. `display-value-reset`: a display-only value could
    /// not be read and was replaced by its default, or a rotation was
    /// brought to the nearest quarter turn.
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

/// Read a project file (steps 1 to 5 above).
pub fn load_project(project_json: &str) -> Result<LoadedProject, EngineError> {
    let text = project_json
        .strip_prefix('\u{feff}')
        .unwrap_or(project_json);
    let mut value = parse_value(text)?;
    let mut warnings = Vec::new();
    let migrated_from = migrate(&mut value, &mut warnings)?;
    normalise_display_values(&mut value, &mut warnings);
    let project = typed_project(&value)?;
    let written =
        serde_json::to_value(&project).map_err(|e| EngineError::Serialize(e.to_string()))?;
    let mut path = String::new();
    compare_with_written(&value, &written, &mut path, &mut warnings)
        .map_err(EngineError::InvalidProject)?;
    Ok(LoadedProject {
        project,
        migrated_from,
        warnings,
    })
}

// ---------------------------------------------------------------------------
// Step 1: text to JSON value
// ---------------------------------------------------------------------------

/// A JSON value read with the check that no object holds a key twice.
struct Checked(Value);

impl<'de> Deserialize<'de> for Checked {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CheckedVisitor;

        impl<'de> Visitor<'de> for CheckedVisitor {
            type Value = Checked;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a JSON value")
            }

            fn visit_bool<E>(self, value: bool) -> Result<Checked, E> {
                Ok(Checked(Value::Bool(value)))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Checked, E> {
                Ok(Checked(Value::Number(value.into())))
            }

            fn visit_u64<E>(self, value: u64) -> Result<Checked, E> {
                Ok(Checked(Value::Number(value.into())))
            }

            fn visit_f64<E>(self, value: f64) -> Result<Checked, E> {
                Ok(Checked(
                    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number),
                ))
            }

            fn visit_str<E>(self, value: &str) -> Result<Checked, E> {
                Ok(Checked(Value::String(value.to_string())))
            }

            fn visit_string<E>(self, value: String) -> Result<Checked, E> {
                Ok(Checked(Value::String(value)))
            }

            fn visit_unit<E>(self) -> Result<Checked, E> {
                Ok(Checked(Value::Null))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Checked, A::Error> {
                let mut items = Vec::new();
                while let Some(Checked(item)) = seq.next_element()? {
                    items.push(item);
                }
                Ok(Checked(Value::Array(items)))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Checked, A::Error> {
                let mut object = Map::new();
                while let Some(key) = map.next_key::<String>()? {
                    if object.contains_key(&key) {
                        return Err(serde::de::Error::custom(format!(
                            "the key \"{key}\" appears twice in one object"
                        )));
                    }
                    let Checked(value) = map.next_value()?;
                    object.insert(key, value);
                }
                Ok(Checked(Value::Object(object)))
            }
        }

        deserializer.deserialize_any(CheckedVisitor)
    }
}

/// Parse the text of a file. The error names the line and column and, for a
/// key that appears twice, the path of its object.
fn parse_value(text: &str) -> Result<Value, EngineError> {
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let Checked(value) = serde_path_to_error::deserialize(&mut deserializer).map_err(|e| {
        let path = segments(e.path());
        EngineError::InvalidProject(with_path(&path, &e.inner().to_string()))
    })?;
    deserializer
        .end()
        .map_err(|e| EngineError::InvalidProject(e.to_string()))?;
    Ok(value)
}

// ---------------------------------------------------------------------------
// Step 3: display-only values
// ---------------------------------------------------------------------------

fn display_warning(path: &str, message: String) -> LoadWarning {
    LoadWarning {
        code: "display-value-reset".to_string(),
        path: path.to_string(),
        message,
    }
}

/// Whether `value` can be read as a `T`: it is parsed, and written back as
/// the same kind of JSON value at every place (step 5 refuses an object
/// that was read from a list).
fn readable<T: DeserializeOwned + Serialize>(value: &Value) -> bool {
    serde_json::from_value::<T>(value.clone())
        .ok()
        .and_then(|typed| serde_json::to_value(typed).ok())
        .is_some_and(|written| {
            compare_with_written(value, &written, &mut String::new(), &mut Vec::new()).is_ok()
        })
}

/// Replace `object[key]` by the default of `T` when it cannot be read as `T`.
fn reset_unless<T: DeserializeOwned + Default + Serialize>(
    object: &mut Map<String, Value>,
    key: &str,
    path: &str,
    warnings: &mut Vec<LoadWarning>,
) {
    let Some(slot) = object.get_mut(key) else {
        return;
    };
    if !readable::<T>(slot) {
        *slot = serde_json::to_value(T::default()).unwrap_or(Value::Null);
        warnings.push(display_warning(
            path,
            format!("\"{key}\" could not be read. It only affects the drawing and was reset to its default."),
        ));
    }
}

/// Leave out the entries of the list `object[key]` that cannot be read as
/// `T`; a value that is not a list becomes an empty list.
fn retain_readable<T: DeserializeOwned + Serialize>(
    object: &mut Map<String, Value>,
    key: &str,
    path: &str,
    warnings: &mut Vec<LoadWarning>,
) {
    let Some(slot) = object.get_mut(key) else {
        return;
    };
    match slot {
        Value::Array(items) => {
            let mut index = 0;
            items.retain(|item| {
                let readable = readable::<T>(item);
                if !readable {
                    warnings.push(display_warning(
                        &format!("{path}[{index}]"),
                        format!("An entry of \"{key}\" could not be read. It only affects the drawing and was left out."),
                    ));
                }
                index += 1;
                readable
            });
        }
        _ => {
            *slot = Value::Array(Vec::new());
            warnings.push(display_warning(
                path,
                format!("\"{key}\" is not a list. It only affects the drawing and was emptied."),
            ));
        }
    }
}

/// Bring `rotation` to 0, 90, 180 or 270: the nearest quarter turn, a value
/// half-way between two to the larger.
fn normalise_rotation(node: &mut Map<String, Value>, path: &str, warnings: &mut Vec<LoadWarning>) {
    let Some(slot) = node.get_mut("rotation") else {
        return;
    };
    match slot.as_f64().filter(|degrees| degrees.is_finite()) {
        Some(degrees) => {
            let turned = degrees.rem_euclid(360.0);
            let quarter = ((turned / 90.0 + 0.5).floor() as u64 % 4) * 90;
            if turned % 90.0 != 0.0 {
                warnings.push(display_warning(
                    path,
                    format!("A rotation of {degrees} degrees is not a multiple of 90. It only affects the drawing and was read as {quarter}."),
                ));
            }
            *slot = json!(quarter);
        }
        None => {
            *slot = json!(0);
            warnings.push(display_warning(
                path,
                "\"rotation\" could not be read. It only affects the drawing and was reset to 0."
                    .to_string(),
            ));
        }
    }
}

/// Normalise the keys that are left out of the fingerprint (architecture
/// 20.1, item 6), so that none of them can stop a file from opening.
fn normalise_display_values(value: &mut Value, warnings: &mut Vec<LoadWarning>) {
    let Some(root) = value.as_object_mut() else {
        return;
    };
    reset_unless::<Option<SavedBy>>(root, "savedBy", "savedBy", warnings);
    retain_readable::<Annotation>(root, "annotations", "annotations", warnings);
    if let Some(Value::Array(nodes)) = root.get_mut("nodes") {
        for (index, node) in nodes.iter_mut().enumerate() {
            let Some(node) = node.as_object_mut() else {
                continue;
            };
            let at = |key: &str| format!("nodes[{index}].{key}");
            reset_unless::<f64>(node, "x", &at("x"), warnings);
            reset_unless::<f64>(node, "y", &at("y"), warnings);
            reset_unless::<Option<f64>>(node, "size", &at("size"), warnings);
            normalise_rotation(node, &at("rotation"), warnings);
            if let Some(Value::Object(component)) = node.get_mut("component") {
                if component.get("type").and_then(Value::as_str) == Some("bus") {
                    reset_unless::<BusStyle>(component, "style", &at("component.style"), warnings);
                }
            }
        }
    }
    if let Some(Value::Array(edges)) = root.get_mut("edges") {
        for (index, edge) in edges.iter_mut().enumerate() {
            if let Some(edge) = edge.as_object_mut() {
                let path = format!("edges[{index}].waypoints");
                retain_readable::<DiagramPoint>(edge, "waypoints", &path, warnings);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Step 4: JSON value to typed project, with the path of a refused value
// ---------------------------------------------------------------------------

/// One step of a JSON path.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    Key(String),
    Index(usize),
}

fn segments(path: &serde_path_to_error::Path) -> Vec<Segment> {
    let mut out = Vec::new();
    for segment in path.iter() {
        match segment {
            serde_path_to_error::Segment::Map { key } => out.push(Segment::Key(key.clone())),
            serde_path_to_error::Segment::Seq { index } => out.push(Segment::Index(*index)),
            // Beyond a segment that is not a key or an index the position
            // is not a JSON path any more.
            _ => break,
        }
    }
    out
}

fn path_text(path: &[Segment]) -> String {
    let mut text = String::new();
    for segment in path {
        match segment {
            Segment::Key(key) => {
                if !text.is_empty() {
                    text.push('.');
                }
                text.push_str(key);
            }
            Segment::Index(index) => text.push_str(&format!("[{index}]")),
        }
    }
    text
}

fn with_path(path: &[Segment], message: &str) -> String {
    if path.is_empty() {
        message.to_string()
    } else {
        format!("{}: {message}", path_text(path))
    }
}

/// The typed project, or the position and message of the first value that
/// was refused, as far as serde reports the position.
fn try_typed(value: &Value) -> Result<Project, (Vec<Segment>, String)> {
    serde_path_to_error::deserialize::<_, Project>(value)
        .map_err(|e| (segments(e.path()), e.inner().to_string()))
}

fn child<'a>(value: &'a Value, segment: &Segment) -> Option<&'a Value> {
    match segment {
        Segment::Key(key) => value.get(key),
        Segment::Index(index) => value.get(index),
    }
}

fn child_mut<'a>(value: &'a mut Value, segment: &Segment) -> Option<&'a mut Value> {
    match segment {
        Segment::Key(key) => value.get_mut(key),
        Segment::Index(index) => value.get_mut(index),
    }
}

/// A copy of `root` without the children `leave_out` of the value at `path`.
fn without(root: &Value, path: &[Segment], leave_out: &[&Segment]) -> Value {
    let mut copy = root.clone();
    let mut target = Some(&mut copy);
    for step in path {
        target = target.and_then(|value| child_mut(value, step));
    }
    match target {
        Some(Value::Object(object)) => {
            for segment in leave_out {
                if let Segment::Key(key) = segment {
                    object.remove(key);
                }
            }
        }
        Some(Value::Array(items)) => {
            // One item at a time: the callers never leave out two items.
            if let [Segment::Index(index)] = leave_out {
                if *index < items.len() {
                    items.remove(*index);
                }
            }
        }
        _ => {}
    }
    copy
}

/// A copy of `root` with `key` added, as `null`, to the object at `path`.
fn with_null(root: &Value, path: &[Segment], key: &str) -> Value {
    let mut copy = root.clone();
    let mut target = Some(&mut copy);
    for step in path {
        target = target.and_then(|value| child_mut(value, step));
    }
    if let Some(Value::Object(object)) = target {
        object.insert(key.to_string(), Value::Null);
    }
    copy
}

/// A copy of `root` in which the value at `path` keeps only the first
/// `keep` of its parts. The parts of a value are its children that are
/// objects or lists; a number or a text lacks no key and always stays.
fn with_first_parts(root: &Value, path: &[Segment], keep: usize) -> Value {
    let mut copy = root.clone();
    let mut target = Some(&mut copy);
    for step in path {
        target = target.and_then(|value| child_mut(value, step));
    }
    let mut seen = 0;
    let mut stays = |value: &Value| {
        if !(value.is_object() || value.is_array()) {
            return true;
        }
        seen += 1;
        seen <= keep
    };
    match target {
        Some(Value::Object(object)) => object.retain(|_, value| stays(value)),
        Some(Value::Array(items)) => items.retain(|value| stays(value)),
        _ => {}
    }
    copy
}

/// A copy of `root` in which the list at `path` keeps only its first
/// `keep` items.
fn with_first_items(root: &Value, path: &[Segment], keep: usize) -> Value {
    let mut copy = root.clone();
    let mut target = Some(&mut copy);
    for step in path {
        target = target.and_then(|value| child_mut(value, step));
    }
    if let Some(Value::Array(items)) = target {
        items.truncate(keep);
    }
    copy
}

/// The smallest number of leading parts, of `count`, with which the
/// failure is the one reported (`same`). serde reads the parts in the
/// order of the file and reports the first failure, so the failure is
/// there with every number of parts from that one on, and the number is
/// found by halving: the file is read again about ten times for a list of
/// 500 items, not once for each item. `None` where the failure is not
/// there with all the parts.
pub(crate) fn parts_needed(count: usize, same: impl Fn(usize) -> bool) -> Option<usize> {
    if !same(count) {
        return None;
    }
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        if same(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    Some(low)
}

/// The object that lacks a required key, below the position serde reports.
/// It is found on the way down: it is the first object in which the key,
/// once added, changes the failure (a key the object does not know is not
/// read). Until then the failure lies in one of the parts of the value.
/// serde reads the parts in the order of the file and reports the first
/// failure, so that part is the first one with which the failure is there
/// while every later part is left out. Several parts may lack the same key
/// (two elements of one relay): leaving out one of them changes nothing,
/// and the first is the one serde reported.
fn locate_missing(root: &Value, mut path: Vec<Segment>, key: &str, message: &str) -> Vec<Segment> {
    let reported = path.clone();
    let same = |value: Value| {
        try_typed(&value)
            .err()
            .is_some_and(|(at, text)| at == reported && text == message)
    };
    let is_part = |value: &Value| value.is_object() || value.is_array();
    loop {
        let mut here = Some(root);
        for step in &path {
            here = here.and_then(|value| child(value, step));
        }
        let parts: Vec<Segment> = match here {
            Some(Value::Object(object)) => {
                if !object.contains_key(key) && !same(with_null(root, &path, key)) {
                    return path;
                }
                object
                    .iter()
                    .filter(|(_, value)| is_part(value))
                    .map(|(key, _)| Segment::Key(key.clone()))
                    .collect()
            }
            Some(Value::Array(items)) => items
                .iter()
                .enumerate()
                .filter(|(_, value)| is_part(value))
                .map(|(index, _)| Segment::Index(index))
                .collect(),
            _ => return path,
        };
        // With every part the failure is the one reported. The smallest
        // number of parts with which it is there ends at the part that
        // holds it; with no part at all it lies in none of them.
        let needed = parts_needed(parts.len(), |keep| {
            same(with_first_parts(root, &path, keep))
        })
        .unwrap_or(parts.len());
        match needed.checked_sub(1) {
            Some(holder) => path.push(parts[holder].clone()),
            None => return path,
        }
    }
}

/// Follow a refused value below the position serde reports. serde reads an
/// object with a `type` tag as a whole and reports every failure inside it
/// at the object. In an object the refused value is found by leaving out
/// one key at a time: the failure stays the same unless the part left out
/// caused it. In a list it is in the first item with which the failure is
/// there (`parts_needed`). The one exception is the tag itself, without which the object
/// always fails; it is told apart from a required key by leaving out both,
/// because the missing tag is then reported first.
fn locate(root: &Value, mut path: Vec<Segment>, message: &str) -> Vec<Segment> {
    // A missing key is reported at the object that lacks it.
    let missing = message
        .strip_prefix("missing field `")
        .and_then(|rest| rest.strip_suffix('`'));
    if let Some(key) = missing {
        return locate_missing(root, path, key, message);
    }
    // Where serde reported the failure; it reports the same place for every
    // failure inside the same tagged object.
    let reported = path.clone();
    let absence = |segment: &Segment| match segment {
        Segment::Key(key) => format!("missing field `{key}`"),
        Segment::Index(_) => String::new(),
    };
    // The document in which the value is looked for: the lists on the way
    // down end at the item that holds it.
    let mut root = root.clone();
    loop {
        let mut here = Some(&root);
        for step in &path {
            here = here.and_then(|value| child(value, step));
        }
        let children: Vec<Segment> = match here {
            Some(Value::Object(object)) => object.keys().cloned().map(Segment::Key).collect(),
            Some(Value::Array(items)) => {
                // The first item with which the failure is there. The
                // items after it are left out from here on: one of them
                // with the same refused value would hide this one.
                let needed = parts_needed(items.len(), |keep| {
                    (try_typed(&with_first_items(&root, &path, keep)).err())
                        .is_some_and(|(at, text)| at == reported && text == message)
                });
                let Some(holder) = needed.and_then(|needed| needed.checked_sub(1)) else {
                    return path;
                };
                root = with_first_items(&root, &path, holder + 1);
                path.push(Segment::Index(holder));
                continue;
            }
            _ => return path,
        };
        // The children whose absence changes the failure, each with whether
        // the new failure is nothing but its own absence.
        let mut changed: Vec<(Segment, bool)> = Vec::new();
        for candidate in children {
            let outcome = try_typed(&without(&root, &path, &[&candidate])).err();
            let unchanged = outcome
                .as_ref()
                .is_some_and(|(at, text)| *at == reported && text == message);
            if !unchanged {
                let own_absence = outcome.is_some_and(|(_, text)| text == absence(&candidate));
                changed.push((candidate, own_absence));
            }
        }
        let cause = if let Some((segment, _)) = changed.iter().find(|(_, own)| !own) {
            Some(segment.clone())
        } else {
            match changed.as_slice() {
                [(only, _)] => Some(only.clone()),
                [(first, _), (second, _)] => {
                    let both = try_typed(&without(&root, &path, &[first, second])).err();
                    match both {
                        Some((_, text)) if text == absence(first) => Some(second.clone()),
                        Some((_, text)) if text == absence(second) => Some(first.clone()),
                        _ => None,
                    }
                }
                _ => None,
            }
        };
        match cause {
            Some(segment) => path.push(segment),
            None => return path,
        }
    }
}

fn typed_project(value: &Value) -> Result<Project, EngineError> {
    try_typed(value).map_err(|(path, message)| {
        let path = locate(value, path, &message);
        EngineError::InvalidProject(with_path(&path, &message))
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

/// The kind of a JSON value: as the typed parser names a value it found,
/// and as the file format names the value it has in that place.
fn kind(value: &Value) -> (&'static str, &'static str) {
    match value {
        Value::Null => ("null", "null"),
        Value::Bool(_) => ("boolean", "a boolean"),
        Value::Number(_) => ("number", "a number"),
        Value::String(_) => ("string", "a string"),
        Value::Array(_) => ("sequence", "a list"),
        Value::Object(_) => ("map", "an object"),
    }
}

/// Step 5: compare the value of the file with what the typed project writes.
///
/// Every object key of `file` that `written` does not have is reported as
/// `unknown-field`. A value that is written as another kind of JSON value
/// than the file holds is refused, with its path: the typed parser reads an
/// object also from a list, by the position of its values, and the value of
/// an enumeration also from an object with that one key. The file format
/// has neither form, and a selection read by position is not one the file
/// states (architecture 20.2, step 5).
fn compare_with_written(
    file: &Value,
    written: &Value,
    path: &mut String,
    out: &mut Vec<LoadWarning>,
) -> Result<(), String> {
    match (file, written) {
        (Value::Object(file), Value::Object(written)) => {
            for (key, value) in file {
                let length = path.len();
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(key);
                match written.get(key) {
                    Some(known) => compare_with_written(value, known, path, out)?,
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
                compare_with_written(value, known, path, out)?;
                path.truncate(length);
            }
        }
        _ if std::mem::discriminant(file) != std::mem::discriminant(written) => {
            let (found, expected) = (kind(file).0, kind(written).1);
            let message = format!("invalid type: {found}, expected {expected}");
            return Err(if path.is_empty() {
                message
            } else {
                format!("{path}: {message}")
            });
        }
        _ => {}
    }
    Ok(())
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

/// The voltage unit of a 51V-R and a 51V-C that version 1 read where none
/// was entered.
const V1_VOLTAGE_UNIT: &str = "secondaryVoltsLineToLine";

/// The note of architecture 20.3, item 1: the step wrote the version 1
/// default `value` for a key that the version 1 file did not hold, at
/// `path`, the path of the key in the migrated file. Without the note the
/// value would stand in the file like a value the user entered.
fn default_written(notes: &mut Vec<LoadWarning>, path: String, value: &str) {
    note(notes, path, &default_written_text(value));
}

/// The text of the note of architecture 20.3, item 1.
fn default_written_text(value: &str) -> String {
    format!("Not entered in the version 1 file; the version 1 default {value} was written.")
}

/// Remove `key` and return its value when it is present and not null.
fn take(object: &mut Map<String, Value>, key: &str) -> Option<Value> {
    object.remove(key).filter(|v| !v.is_null())
}

/// Remove the object `key` that the step consumes whole (`programmed`,
/// `tap`) and return it; empty when the key is absent or null. A value of
/// another kind is no object of version 1: nothing of it is read, and a
/// note says so, because the typed parser never sees the key.
fn take_object(
    object: &mut Map<String, Value>,
    key: &str,
    path: &str,
    notes: &mut Vec<LoadWarning>,
) -> Map<String, Value> {
    match take(object, key) {
        None => Map::new(),
        Some(Value::Object(found)) => found,
        Some(other) => {
            note(
                notes,
                format!("{path}.{key}"),
                &format!(
                    "\"{key}\" is not an object ({other}) and could not be read. Nothing of it is carried over: the values it would hold are not entered."
                ),
            );
            Map::new()
        }
    }
}

/// The keys file format 1 knew in one object: the model of the version that
/// wrote such files, which no longer changes.
struct V1Object {
    /// The keys that hold a value without keys of its own (a number, a text,
    /// a list of texts), separated by spaces.
    values: &'static str,
    /// The keys that hold objects.
    parts: &'static [(&'static str, V1Part)],
}

/// What file format 1 held under a key of [`V1Object::parts`].
enum V1Part {
    /// An object.
    Object(&'static V1Object),
    /// A list of objects.
    List(&'static V1Object),
    /// An object whose keys follow from its `type`.
    Tagged(&'static [(&'static str, V1Object)]),
}

const fn v1(values: &'static str, parts: &'static [(&'static str, V1Part)]) -> V1Object {
    V1Object { values, parts }
}

const V1_PROJECT: V1Object = v1(
    "schemaVersion",
    &[
        ("info", V1Part::Object(&V1_INFO)),
        ("study", V1Part::Object(&V1_STUDY)),
        ("nodes", V1Part::List(&V1_NODE)),
        ("edges", V1Part::List(&V1_EDGE)),
    ],
);
const V1_INFO: V1Object = v1(
    "facilityName entityName ncrId functions region transmissionPlanner capabilityReference documentNumber revision studyDate notes",
    &[
        ("preparedBy", V1Part::Object(&V1_SIGNATORY)),
        ("reviewedBy", V1Part::Object(&V1_SIGNATORY)),
        ("approvedBy", V1Part::Object(&V1_SIGNATORY)),
        ("revisionHistory", V1Part::List(&V1_REVISION)),
    ],
);
const V1_SIGNATORY: V1Object = v1("name title date", &[]);
const V1_REVISION: V1Object = v1("revision date description by", &[]);
const V1_STUDY: V1Object = v1("voltageIteration restraintEvaluation", &[]);
const V1_NODE: V1Object = v1(
    "id name x y rotation size notes",
    &[("component", V1Part::Tagged(V1_COMPONENTS))],
);
const V1_EDGE: V1Object = v1(
    "id kind",
    &[
        ("from", V1Part::Object(&V1_PORT)),
        ("to", V1Part::Object(&V1_PORT)),
    ],
);
const V1_PORT: V1Object = v1("node port", &[]);
const V1_COMPONENTS: &[(&str, V1Object)] = &[
    ("bus", v1("type nominalKv", &[])),
    ("grid", v1("type nominalKv", &[])),
    (
        "syncGenerator",
        v1(
            "type nameplateMva ratedPf ratedKv grossMwReported electedMw",
            &[("fieldForcing", V1Part::Object(&V1_SIMULATION))],
        ),
    ),
    (
        "asyncResource",
        v1(
            "type technology unitMva unitCount ratedPf ratedKv electedMw electedMvar",
            &[("capabilityCurve", V1Part::List(&V1_CURVE_POINT))],
        ),
    ),
    ("reactiveDevice", v1("type kind ratedMvar", &[])),
    ("load", v1("type mva", &[])),
    (
        "transformer2W",
        v1(
            "type role baseMva maxMva hvKv lvKv zPercent xOverR vectorGroup",
            &[
                ("tap", V1Part::Object(&V1_TAP)),
                ("uatMeasurement", V1Part::Object(&V1_UAT_MEASUREMENT)),
            ],
        ),
    ),
    ("transformer3W", v1("type role w1Kv w2Kv w3Kv maxMva", &[])),
    ("line", v1("type nominalKv exportOnly length", &[])),
    (
        "breaker",
        v1(
            "type normallyOpen",
            &[("tripUnit", V1Part::Object(&V1_TRIP_UNIT))],
        ),
    ),
    (
        "ct",
        v1(
            "type primaryA secondaryA connection",
            &[("basis", V1Part::Object(&V1_RATIO_BASIS))],
        ),
    ),
    (
        "vt",
        v1(
            "type ratioPrimary ratioSecondary connection",
            &[("basis", V1Part::Object(&V1_RATIO_BASIS))],
        ),
    ),
    (
        "relay",
        v1(
            "type manufacturer model preset settingsReference",
            &[
                ("programmed", V1Part::Object(&V1_PROGRAMMED)),
                ("elements", V1Part::List(&V1_ELEMENT)),
            ],
        ),
    ),
];
const V1_SIMULATION: V1Object = v1("maxMvar coincidentKv reference", &[]);
const V1_CURVE_POINT: V1Object = v1("timeS multiple", &[]);
const V1_TAP: V1Object = v1("kind side inServiceKv minKv maxKv", &[]);
const V1_UAT_MEASUREMENT: V1Object = v1("currentA busKv generatorMw reference", &[]);
const V1_TRIP_UNIT: V1Object = v1(
    "manufacturer model settingsReference sensorA plugA nonAdjustable",
    &[("elements", V1Part::List(&V1_ELEMENT))],
);
const V1_RATIO_BASIS: V1Object = v1("source reference", &[]);
const V1_PROGRAMMED: V1Object = v1(
    "ctPrimaryA ctSecondaryA vtRatio nominalCurrentA nominalVoltageV nominalVoltageBasis baseMva baseKv",
    &[],
);
const V1_ELEMENT: V1Object = v1(
    "id label enabled ct vt direction scheme appliedOn tripsGenerator optionOverride tolerancePercent",
    &[
        ("function", V1Part::Tagged(V1_FUNCTIONS)),
        ("exclusion", V1Part::Object(&V1_EXCLUSION)),
        ("simulation", V1Part::Object(&V1_SIMULATION)),
    ],
);
const V1_EXCLUSION: V1Object = v1("number justification", &[]);
const V1_FUNCTIONS: &[(&str, V1Object)] = &[
    (
        "distance",
        v1(
            "type shape reach reverseOffset resistiveReach unit mtaDeg lensAngleDeg",
            &[
                ("loadEncroachment", V1Part::Object(&V1_LOAD_ENCROACHMENT)),
                ("blinders", V1Part::Object(&V1_BLINDERS)),
            ],
        ),
    ),
    (
        "overcurrent",
        v1(
            "type kind pickup unit",
            &[("curve", V1Part::Object(&V1_CURVE))],
        ),
    ),
    (
        "voltageRestrained",
        v1(
            "type pickup unit fullRestraintVoltage voltageUnit minimumMultiplier",
            &[("curve", V1Part::Object(&V1_CURVE))],
        ),
    ),
    (
        "voltageControlled",
        v1(
            "type pickup unit controlVoltage voltageUnit",
            &[("curve", V1Part::Object(&V1_CURVE))],
        ),
    ),
];
const V1_LOAD_ENCROACHMENT: V1Object = v1("reach positiveAngleDeg negativeAngleDeg", &[]);
const V1_BLINDERS: V1Object = v1("resistiveReach angleDeg", &[]);
const V1_CURVE: V1Object = v1(
    "family timeDial definiteTimeS",
    &[("points", V1Part::List(&V1_CURVE_POINT))],
);

/// Remove from an object of a version 1 file every key that version 1 did
/// not know, here and in the objects below it, and report each as
/// `unknown-field` with its version 1 path (architecture 20.3, item 6).
/// Version 1 ignored such keys. Left in place, a key that version 2 reads
/// would be read with its version 2 meaning: an `elementOverride` would
/// take an element out of the study, tolerances would open Option 5b, and
/// no note would say that version 1 read none of it. The rows of the step
/// run on what is left, so they see the keys of version 1 alone.
///
/// A value that is not of the kind version 1 had in its place (an object, a
/// list, an object with a known `type`) is left as it is: the loader
/// refuses it, or the row that consumes it writes a note.
fn keep_v1_keys(value: &mut Value, known: &V1Object, path: &str, notes: &mut Vec<LoadWarning>) {
    let Value::Object(object) = value else {
        return;
    };
    let at = |key: &str| {
        if path.is_empty() {
            key.to_string()
        } else {
            format!("{path}.{key}")
        }
    };
    let unknown: Vec<String> = object
        .keys()
        .filter(|key| {
            !known.values.split(' ').any(|value| value == *key)
                && !known.parts.iter().any(|(part, _)| part == key)
        })
        .cloned()
        .collect();
    for key in unknown {
        object.remove(&key);
        notes.push(LoadWarning {
            code: "unknown-field".to_string(),
            path: at(&key),
            message: format!(
                "\"{key}\" is not a key of file format 1, which ignored it. It is not read and will not be written when the project is saved."
            ),
        });
    }
    for (key, part) in known.parts {
        let Some(child) = object.get_mut(*key) else {
            continue;
        };
        match part {
            V1Part::Object(keys) => keep_v1_keys(child, keys, &at(key), notes),
            V1Part::List(keys) => {
                if let Value::Array(items) = child {
                    for (index, item) in items.iter_mut().enumerate() {
                        keep_v1_keys(item, keys, &format!("{}[{index}]", at(key)), notes);
                    }
                }
            }
            V1Part::Tagged(variants) => {
                let tag = child.get("type").and_then(Value::as_str);
                if let Some((_, keys)) = variants.iter().find(|(name, _)| Some(*name) == tag) {
                    keep_v1_keys(child, keys, &at(key), notes);
                }
            }
        }
    }
}

/// CTs and VTs of one relay according to the signal edges of a version 1
/// file, in edge order.
#[derive(Default)]
struct Wired {
    cts: Vec<String>,
    vts: Vec<String>,
}

/// What the pass over the nodes leaves for the pass over the edges.
#[derive(Default)]
struct WiringChanges {
    /// (relay id, CT or VT id, new port): every signal edge between the two
    /// is re-pointed to the new port of the relay.
    rewires: Vec<(String, String, String)>,
    /// (CT or VT id, relay id, port): a signal edge that version 1 implied
    /// by naming the CT or VT on an element and that was not drawn.
    additions: Vec<(String, String, String)>,
    /// (path of an element, id of the CT it measures, or of its breaker for
    /// the element of a trip unit): read for the elements on a line whose
    /// statement is not carried over.
    measured: Vec<(String, String)>,
}

/// Version 1 to version 2 (architecture 20.3).
///
/// Principle: the migrated file means what version 1 read, or a note says
/// where it does not.
/// - A key that is absent from a version 1 file is given its version 1
///   default wherever version 2 has no default or a different one
///   (transformer role `gsu`, CT secondary 5 A and connection wye, VT ratio
///   secondary 1, restraint evaluation at the calculated voltage, curve
///   family IEEE very inverse, restraint minimum 0.25, voltage unit of a
///   51V-R and a 51V-C, basis of the nominal voltage of a relay, unit count
///   of an asynchronous resource). Every value written in this way is
///   reported by a note at the path of the key in the migrated file
///   ([`default_written`]), so that it never stands in the file like a
///   value the user entered.
/// - A value whose meaning changed is converted (lens angle).
/// - Where version 1 assumed a value that was not entered (pure reactance,
///   rated tap, rating plug equal to the sensor, flat capability, no
///   de-energised tap changer beside an on-load one), version 2 leaves the
///   value open, so that the options that need it report a missing input,
///   and a note is written. Nothing is assumed in its place.
/// - A statement or a selection that version 2 holds only as an override
///   with its reason (an application chosen by hand, a scheme role, "does
///   not trip the generator", a line that is not export-only) is not carried
///   over: the key is dropped and a note says so. No override is written in
///   its place, because version 1 held no reason, author or date for it.
///   The element is then evaluated until the user records the statement
///   again: a study can lose a result by migration and never gains a pass.
/// - A key whose value states nothing in version 2 is dropped without a
///   note (`voltageIteration = converged`, `appliedOn = auto`,
///   `tripsGenerator = true`, `scheme = standalone`, `exportOnly = true`).
///   Every other value of such a key is dropped with a note that quotes it,
///   also a value that version 1 did not know: a key is never removed
///   without a word unless it stated nothing.
/// - A key that version 1 did not know is not read, whatever version 2
///   would make of it ([`keep_v1_keys`]): it is removed before the rows run
///   and reported as `unknown-field`.
/// - Every `migration-note` the step reports is written into
///   `migrationNotes` of the migrated project, in the order reported (item
///   7). A migrated project has no dependence, no change of an operating
///   configuration and no confirmation (item 8): version 1 did not know
///   these keys.
fn v1_to_v2(root: &mut Value, notes: &mut Vec<LoadWarning>) {
    let first = notes.len();
    v1_to_v2_rows(root, notes);
    let written: Vec<Value> = notes[first..]
        .iter()
        .filter(|warning| warning.code == "migration-note")
        .map(|warning| json!({ "path": warning.path, "message": warning.message }))
        .collect();
    if let Some(project) = root.as_object_mut() {
        project.insert("migrationNotes".to_string(), Value::Array(written));
    }
}

/// The rows of the table of architecture 20.3.
fn v1_to_v2_rows(root: &mut Value, notes: &mut Vec<LoadWarning>) {
    keep_v1_keys(root, &V1_PROJECT, "", notes);
    let Some(project) = root.as_object_mut() else {
        return;
    };

    // Compliance choices. The three that version 1 did not have stay "not
    // entered": the defaults of the catalogue are then in effect and are
    // reported as defaults of the software. A `study` that is not an object
    // is left as it is: no row can be applied to it, and the loader refuses
    // it (steps 4 and 5), so that no file opens with the row left out.
    let study = project.entry("study").or_insert_with(|| json!({}));
    if let Some(study) = study.as_object_mut() {
        // The closed form is the only method of version 2 (architecture
        // 8.5): the setting is dropped, with a note where version 1 used
        // the iteration of the standard's example.
        match take(study, "voltageIteration") {
            None => {}
            Some(method) if method == "converged" => {}
            Some(method) if method == "standardOnePercent" => note(
                notes,
                "study".to_string(),
                "File format 1 calculated the voltage of the \"b\" options by the iteration of the standard's example, stopped below 1 % change. That method is not carried over: this version uses the closed-form solution (0.999615 against 0.999610 per unit on the standard's Option 1b example).",
            ),
            Some(other) => note(
                notes,
                "study".to_string(),
                &format!(
                    "File format 1 held a method for the voltage of the \"b\" options that it did not know ({other}). It is not carried over: this version uses the closed-form solution."
                ),
            ),
        }
        // What version 1 did is entered, so that an existing study is not
        // changed silently: the default of version 2 is the comparison at
        // full voltage, which can pass an element that version 1 failed.
        if study.get("restraintEvaluation").is_none_or(Value::is_null) {
            study.insert(
                "restraintEvaluation".to_string(),
                json!("atCalculatedVoltage"),
            );
            note(
                notes,
                "study.restraintEvaluation".to_string(),
                &format!(
                    "{} The conversion entered this compliance choice; no user selected it.",
                    default_written_text("atCalculatedVoltage")
                ),
            );
        }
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
    // Ids of the lines whose statement "not export-only" is not carried over.
    let mut not_export_only: Vec<String> = Vec::new();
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
                                    let element_path = format!("{path}.tripUnit.elements[{i}]");
                                    v2_element(element, &element_path, notes);
                                    // The breaker plays the role of the CT.
                                    changes.measured.push((element_path, node_id.clone()));
                                }
                            }
                        }
                    }
                }
                "transformer2W" => v2_transformer2w(component, &path, notes),
                "transformer3W" => v2_transformer3w(component, &path, notes),
                "asyncResource" => v2_async_resource(component, &path, notes),
                "ct" => {
                    if !component.contains_key("secondaryA") {
                        component.insert("secondaryA".to_string(), json!(5.0));
                        default_written(notes, format!("{path}.secondaryA"), "5 A");
                    }
                    // Version 2 has no default connection (architecture
                    // 20.3): the version 1 default is written out.
                    if !component.contains_key("connection") {
                        component.insert("connection".to_string(), json!("wye"));
                        default_written(notes, format!("{path}.connection"), "wye");
                    }
                }
                "line" => {
                    // `exportOnly = true` states nothing in version 2.
                    match take(component, "exportOnly") {
                        None | Some(Value::Bool(true)) => {}
                        Some(Value::Bool(false)) => {
                            note(
                                notes,
                                path,
                                "File format 1 held the statement that this line is not used exclusively to export energy from the plant, which took the relays on it out of the study. The statement is not carried over: it is now made on each relay, as the user's determination \"not subject to PRC-025\" with its reason.",
                            );
                            not_export_only.push(node_id);
                        }
                        Some(other) => note(
                            notes,
                            path,
                            &format!(
                                "File format 1 held \"exportOnly\" for this line with a value that is neither true nor false ({other}). It is not carried over: the relays on the line are evaluated. That a line is not used exclusively to export energy from the plant is now stated on each relay, as the user's determination \"not subject to PRC-025\" with its reason."
                            ),
                        ),
                    }
                }
                "vt" if !component.contains_key("ratioSecondary") => {
                    component.insert("ratioSecondary".to_string(), json!(1.0));
                    default_written(notes, format!("{path}.ratioSecondary"), "1");
                }
                _ => {}
            }
        }
    }

    // The elements that a line statement took out of the study in version 1
    // are evaluated in version 2; each is told so. An element has CTs on a
    // terminal of the line when one of its CTs, or for a trip unit its
    // breaker, has a terminal in the electrical node of port `a` or `b` of
    // the line.
    let power_edges = project
        .get("edges")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    for line in &not_export_only {
        let at_line = terminals_at_line(line, power_edges, &kind_of);
        for (element_path, device) in &changes.measured {
            let on_line = ["a", "b"]
                .iter()
                .any(|port| at_line.contains(&(device.clone(), port.to_string())));
            if on_line {
                note(
                    notes,
                    element_path.clone(),
                    &format!(
                        "File format 1 took this element out of the study because line \"{line}\" was marked as not used exclusively to export energy. That statement is not carried over: the element is evaluated until \"not subject to PRC-025\" is recorded on it."
                    ),
                );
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

/// The terminals of the electrical nodes of ports `a` and `b` of a line
/// (architecture 3.1): every terminal joined to one of the two ports,
/// directly or through other terminals, by power edges. A terminal is a
/// node id with a port; all ports of a bus are one terminal.
fn terminals_at_line(
    line: &str,
    edges: &[Value],
    kind_of: &std::collections::BTreeMap<String, String>,
) -> std::collections::BTreeSet<(String, String)> {
    let terminal = |end: &Value| {
        let node = end["node"].as_str()?;
        let is_bus = kind_of.get(node).map(String::as_str) == Some("bus");
        let port = if is_bus { "" } else { end["port"].as_str()? };
        Some((node.to_string(), port.to_string()))
    };
    let joined: Vec<_> = edges
        .iter()
        .filter(|edge| edge["kind"].as_str() == Some("power"))
        .filter_map(|edge| Some((terminal(&edge["from"])?, terminal(&edge["to"])?)))
        .collect();
    let mut reached: std::collections::BTreeSet<(String, String)> = ["a", "b"]
        .map(|port| (line.to_string(), port.to_string()))
        .into();
    loop {
        let before = reached.len();
        for (from, to) in &joined {
            if reached.contains(from) || reached.contains(to) {
                reached.insert(from.clone());
                reached.insert(to.clone());
            }
        }
        if reached.len() == before {
            return reached;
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
    let programmed = take_object(relay, "programmed", path, notes);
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
        // Version 2 has no default basis: the version 1 default is
        // written out, with one note for each voltage input.
        let basis = match value("nominalVoltageBasis") {
            Value::Null => {
                default_written(
                    notes,
                    format!("{path}.inputs[{}].config.nominalVoltageBasis", inputs.len()),
                    "lineToLine",
                );
                json!("lineToLine")
            }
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

            // Current: a list of inputs, empty when nothing was named. A
            // name that is no text names no CT of the file; the note below
            // quotes it like every other name that is not found.
            let named = take(element, "ct");
            let index = named
                .as_ref()
                .and_then(Value::as_str)
                .and_then(|id| cts.iter().position(|known| known == id));
            let named = named.map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string));
            let current = index
                .map(|index| json!([input_id("i", index)]))
                .unwrap_or(json!([]));
            element.insert("currentInputs".to_string(), current);
            // The CT the element measures in version 2: that of the input it
            // names, or that of the only current input of the relay.
            if let Some(ct) = index.or((cts.len() == 1).then_some(0)) {
                changes
                    .measured
                    .push((element_path.clone(), cts[ct].clone()));
            }
            // Voltage: one input or none.
            let named_vt = take(element, "vt");
            let vt_index = named_vt
                .as_ref()
                .and_then(Value::as_str)
                .and_then(|id| vts.iter().position(|known| known == id));
            let named_vt =
                named_vt.map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string));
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
    // An application chosen by hand is not carried over; `auto` states
    // nothing in version 2.
    if let Some(applied_on) = take(element, "appliedOn").filter(|v| v != "auto") {
        note(
            notes,
            path.to_string(),
            &format!(
                "File format 1 held an application chosen by hand for this element ({applied_on}). It is not carried over: the tool now determines the application from the position of the current transformers. Set an override with the application if another is meant."
            ),
        );
    }
    // "Does not trip the generator" is not carried over; `true` states
    // nothing in version 2.
    match take(element, "tripsGenerator") {
        None | Some(Value::Bool(true)) => {}
        Some(Value::Bool(false)) => note(
            notes,
            path.to_string(),
            "File format 1 held the statement that the operation of this element does not trip the generator. It is not carried over: the element is evaluated until \"not subject to PRC-025\" is recorded on it.",
        ),
        Some(other) => note(
            notes,
            path.to_string(),
            &format!(
                "File format 1 held \"tripsGenerator\" for this element with a value that is neither true nor false ({other}). It is not carried over: the element is evaluated. If its operation does not trip the generator, record \"not subject to PRC-025\" on it."
            ),
        ),
    }
    // The option the entity elected is the override of kind `calculation`
    // with that option alone. It needs no reason while the option lies in
    // the cell the tool derives (architecture 16.4).
    if let Some(option) = take(element, "optionOverride") {
        element.insert(
            "elementOverride".to_string(),
            json!({
                "kind": "calculation",
                "application": null,
                "option": option,
                "unitsBehind": null,
                "load": null,
                "voltageKv": null,
                "statementType": null,
                "reason": "",
                "reference": "",
                "by": "",
                "date": "",
            }),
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
    // Scheme role. `standalone` states nothing in version 2; the distance
    // supervisor is a claim of Exclusion 3; every other role (supervisory
    // element of a communication-assisted scheme) is not carried over.
    let scheme = take(element, "scheme").filter(|v| v != "standalone");
    if let Some(role) = scheme.as_ref().filter(|v| *v != "distanceSupervisor") {
        note(
            notes,
            path.to_string(),
            &format!(
                "File format 1 held a scheme role for this element ({role}). It is not carried over: the element is evaluated until \"not subject to PRC-025\" is recorded on it, which applies to the supervisory element of a scheme that cannot trip for loss of communications."
            ),
        );
    }
    if scheme.is_some_and(|v| v == "distanceSupervisor") {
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
    let mut curve_family: Option<String> = None;
    if let Some(curve) = function.get_mut("curve").and_then(Value::as_object_mut) {
        if !curve.contains_key("family") {
            curve.insert("family".to_string(), json!("ieeeVeryInverse"));
            default_written(
                notes,
                format!("{path}.function.curve.family"),
                "ieeeVeryInverse",
            );
        }
        let family = curve
            .get("family")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        curve_family = Some(family.clone());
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
            let kind = plain.unwrap_or(kind).to_string();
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
            // Version 2 ties the kind to the curve (architecture 9.1): a 50
            // is instantaneous or definite-time, a 51 is inverse-time.
            // Nothing is converted, because either the kind or the curve
            // may be the one that is wrong; the element is `Incomplete`
            // (`overcurrent-kind-contradicts-curve`) until one is changed.
            match (kind.as_str(), curve_family.as_deref()) {
                ("time51", Some("definiteTime")) => note(
                    notes,
                    format!("{path}.function.kind"),
                    "The element is entered as an inverse-time element (51) with a definite-time curve. This version enters a definite-time element as kind 50 with its delay, so the element is not evaluated until the kind or the curve is changed. Entered as a 50 at the interconnection it is evaluated under a row of Table 1 written for another relay type and carries the mark \"extends Table 1\".",
                ),
                ("instantaneous50", Some(family)) if family != "definiteTime" => note(
                    notes,
                    format!("{path}.function.kind"),
                    &format!(
                        "The element is entered as an instantaneous or definite-time element (50) with an inverse-time curve ({family}; file format 1 read a curve without a family as ieeeVeryInverse). This version requires the kind and the curve to agree, so the element is not evaluated until the kind is changed to 51 or the curve to definite time."
                    ),
                ),
                _ => {}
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
                blinders.insert("measure".to_string(), json!("perpendicular"));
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
            if !function.contains_key("voltageUnit") {
                function.insert("voltageUnit".to_string(), json!(V1_VOLTAGE_UNIT));
                default_written(
                    notes,
                    format!("{path}.function.voltageUnit"),
                    V1_VOLTAGE_UNIT,
                );
            }
        }
        "voltageRestrained" => {
            if !function.contains_key("voltageUnit") {
                function.insert("voltageUnit".to_string(), json!(V1_VOLTAGE_UNIT));
                default_written(
                    notes,
                    format!("{path}.function.voltageUnit"),
                    V1_VOLTAGE_UNIT,
                );
            }
            // An absent key is the version 1 default of 0.25; a key that is
            // present and empty stays "not entered".
            let minimum = match function.remove("minimumMultiplier") {
                None => {
                    default_written(notes, format!("{path}.function.restraint"), "0.25");
                    Some(0.25)
                }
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
    if !transformer.contains_key("role") {
        transformer.insert("role".to_string(), json!("gsu"));
        default_written(notes, format!("{path}.role"), "gsu");
    }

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
    let tap = take_object(transformer, "tap", path, notes);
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
    if !transformer.contains_key("role") {
        transformer.insert("role".to_string(), json!("gsu"));
        default_written(notes, format!("{path}.role"), "gsu");
    }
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
    if !resource.contains_key("unitCount") {
        resource.insert("unitCount".to_string(), json!(1));
        default_written(notes, format!("{path}.unitCount"), "1");
    }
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

    let mut elected = |key: &str| -> Option<f64> {
        let value = take(resource, key)?;
        let number = value.as_f64();
        if number.is_none() {
            note(
                notes,
                format!("{path}.reportedMva"),
                &format!(
                    "File format 1 held \"{key}\" with a value that is not a number ({value}). It is not carried over."
                ),
            );
        }
        number
    };
    let (mw, mvar) = (elected("electedMw"), elected("electedMvar"));
    match (mw, mvar) {
        (Some(mw), Some(mvar)) => {
            resource.insert("reportedMva".to_string(), json!(crate::calc::math::hypot(mw, mvar)));
        }
        (None, None) => {}
        _ => note(
            notes,
            format!("{path}.reportedMva"),
            "Only one of elected MW and elected Mvar was entered. Enter the reported capability in MVA.",
        ),
    }
}
