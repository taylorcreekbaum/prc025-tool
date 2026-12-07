//! Reference data of the contract: Table 1 options, exclusions, diagnostic
//! and status codes, field rules, relay presets, element templates and the
//! assumptions register. The user interface reads all of it through
//! [`catalog`] so that no rule, range or text is defined twice.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{
    CurrentUnit, CurveFamily, Direction, DistanceSettings, ElementFunction, ExclusionId,
    ImpedanceUnit, OffsetForm, OvercurrentKind, OvercurrentSettings, ProtectionElement,
    RestraintCharacteristic, RestraintPoint, VoltageControlledSettings, VoltageRestrainedSettings,
    VoltageUnit, MAX_ENUMERATED_UNITS,
};
use crate::result::{Application, DeviceKind, Severity, Status, VoltageKind};

// ---------------------------------------------------------------------------
// Assumptions register (owner decision D8)
// ---------------------------------------------------------------------------

/// Where an assumption or method choice comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AssumptionOrigin {
    /// Text of the requirement, Attachment 1 or Table 1.
    StandardText,
    /// A worked example of the standard.
    StandardWorkedExample,
    /// Engineering judgement where the standard is silent.
    EngineeringJudgement,
    /// A choice the user made in the project.
    UserChoice,
}

/// Effect of an assumption on the result, relative to the alternatives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AssumptionEffect {
    /// Gives the more restrictive setting limit or withholds a pass.
    Conservative,
    Neutral,
    /// Gives the less restrictive setting limit.
    LessConservative,
}

/// One entry of the assumptions register.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Assumption {
    /// Stable kebab-case id, never reused for another statement.
    pub id: String,
    /// Short title for lists.
    pub title: String,
    /// The assumption or method choice, in full.
    pub statement: String,
    pub origin: AssumptionOrigin,
    /// Citation of the standard, or of the document the judgement rests on.
    pub reference: String,
    pub effect: AssumptionEffect,
    /// How the user can change it (which input or study setting), or a
    /// statement that it cannot be changed.
    pub how_to_change: String,
}

/// The assumptions register. The content is written in a later step of the
/// project; the types and the places where ids are reported are fixed here.
pub fn assumptions_register() -> Vec<Assumption> {
    Vec::new()
}

// ---------------------------------------------------------------------------
// Catalogue types
// ---------------------------------------------------------------------------

/// One Table 1 option.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OptionInfo {
    /// `1a` to `19`.
    pub id: String,
    /// 1 = simplest; orders the report only.
    pub precision_rank: u8,
    pub application: Application,
    pub voltage_kind: VoltageKind,
    /// Per-unit factor of the bus voltage column (0.95, 0.85, 1.0), when the
    /// option has one.
    pub voltage_pu: Option<f64>,
    /// Margin applied to the apparent power or current: 115, 130 or 150.
    /// `None` for Options 3, 6 and 5b.
    pub margin_percent: Option<f64>,
    /// Synchronous options: Reactive Power as a percentage of the
    /// nameplate-derived MW (150 or 120). `None` where the Reactive Power is
    /// simulated or the option is not synchronous.
    pub reactive_percent: Option<f64>,
}

/// One Attachment 1 exclusion and how the engine treats it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExclusionInfo {
    pub id: ExclusionId,
    pub number: u8,
    /// Text of the exclusion, verbatim.
    pub text: String,
    /// True when the engine checks the conditions of the exclusion.
    pub checked_by_engine: bool,
    /// False for Exclusion 8, which is stated on the trip unit.
    pub claimable: bool,
}

/// One diagnostic code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiagnosticInfo {
    pub code: String,
    pub severity: Severity,
    /// When the diagnostic is raised.
    pub when: String,
}

/// One status code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StatusCodeInfo {
    pub code: String,
    pub status: Status,
    pub when: String,
}

/// One beyond-Table-1 reason code (owner decision D6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BeyondTable1Info {
    pub code: String,
    pub text: String,
    /// False when no calculation is possible for the case.
    pub calculated: bool,
}

/// The object a field specification applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FieldScope {
    /// A node; `kind` is the component `type`.
    Node,
    /// A protective element; `kind` is the function `type`, or empty for
    /// fields common to all elements.
    Element,
}

/// Rule for one numeric input field. Values outside the hard range raise
/// `value-out-of-range` (Error) and are not used; values outside the usual
/// range raise `value-unusual` (Warning) and are used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FieldSpec {
    pub scope: FieldScope,
    pub kind: String,
    /// Field path in the grammar of `InputRef.path`. `[]` stands for every
    /// index of a list.
    pub path: String,
    pub label: String,
    /// Unit as printed next to the field.
    pub unit: String,
    /// Hard lower bound, and whether the bound itself is allowed.
    pub min: Option<f64>,
    pub min_inclusive: bool,
    /// Hard upper bound, and whether the bound itself is allowed.
    pub max: Option<f64>,
    pub max_inclusive: bool,
    /// Usual range.
    pub usual_min: Option<f64>,
    pub usual_max: Option<f64>,
    /// When not empty: the only values allowed.
    pub allowed: Vec<f64>,
}

/// Entry forms and characteristics typical of a relay family. A preset is a
/// convenience: the user interface copies its values into the relay and its
/// elements, where they can be changed. Every preset is labelled "verify
/// against the instruction manual" (owner decision D9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RelayPreset {
    pub id: String,
    pub vendor: String,
    pub family: String,
    pub label: String,
    /// Always shown with the preset.
    pub note: String,
    /// False until the values have been checked against the manufacturer's
    /// instruction manual by the owner of the tool.
    pub verified: bool,
    pub offset_form: OffsetForm,
    pub impedance_unit: ImpedanceUnit,
    pub current_unit: CurrentUnit,
    pub voltage_unit: VoltageUnit,
    /// 51V-R restraint characteristic of the family.
    pub restraint: Option<RestraintCharacteristic>,
    /// Curve families the relay offers.
    pub curve_families: Vec<CurveFamily>,
}

/// A default-valued protective element of one type. The user interface
/// assigns the id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ElementTemplate {
    pub id: String,
    pub label: String,
    pub device: DeviceKind,
    pub element: ProtectionElement,
}

/// All reference data of the contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Catalog {
    pub options: Vec<OptionInfo>,
    pub exclusions: Vec<ExclusionInfo>,
    pub diagnostics: Vec<DiagnosticInfo>,
    pub status_codes: Vec<StatusCodeInfo>,
    pub beyond_table1: Vec<BeyondTable1Info>,
    pub fields: Vec<FieldSpec>,
    pub presets: Vec<RelayPreset>,
    pub element_templates: Vec<ElementTemplate>,
    pub assumptions: Vec<Assumption>,
    /// `MAX_ENUMERATED_UNITS`.
    pub max_enumerated_units: u32,
}

/// The catalogue.
pub fn catalog() -> Catalog {
    Catalog {
        options: options(),
        exclusions: exclusions(),
        diagnostics: diagnostics(),
        status_codes: status_codes(),
        beyond_table1: beyond_table1(),
        fields: field_specs(),
        presets: relay_presets(),
        element_templates: default_elements(),
        assumptions: assumptions_register(),
        max_enumerated_units: MAX_ENUMERATED_UNITS as u32,
    }
}

// ---------------------------------------------------------------------------
// Table 1 options
// ---------------------------------------------------------------------------

/// The 34 options of Table 1 in table order.
pub fn options() -> Vec<OptionInfo> {
    use Application as A;
    use VoltageKind as V;
    // (id, rank, application, voltage kind, voltage pu, margin %, reactive %)
    type Row = (
        &'static str,
        u8,
        A,
        V,
        Option<f64>,
        Option<f64>,
        Option<f64>,
    );
    #[rustfmt::skip]
    const ROWS: [Row; 34] = [
        ("1a", 1, A::SyncGenerator, V::TurnsRatio, Some(0.95), Some(115.0), Some(150.0)),
        ("1b", 2, A::SyncGenerator, V::CalculatedTwoWinding, Some(0.85), Some(115.0), Some(150.0)),
        ("1c", 3, A::SyncGenerator, V::Simulated, None, Some(115.0), None),
        ("2a", 1, A::SyncGenerator, V::TurnsRatio, Some(0.95), Some(115.0), Some(150.0)),
        ("2b", 2, A::SyncGenerator, V::CalculatedTwoWinding, Some(0.85), Some(115.0), Some(150.0)),
        ("2c", 3, A::SyncGenerator, V::Simulated, None, Some(115.0), None),
        ("3", 1, A::SyncGenerator, V::TurnsRatio, Some(1.0), None, None),
        ("4", 1, A::AsyncGenerator, V::TurnsRatio, Some(1.0), Some(130.0), None),
        ("5a", 1, A::AsyncGenerator, V::TurnsRatio, Some(1.0), Some(130.0), None),
        ("5b", 2, A::AsyncGenerator, V::TurnsRatio, Some(1.0), None, None),
        ("6", 1, A::AsyncGenerator, V::TurnsRatio, Some(1.0), None, None),
        ("7a", 1, A::GsuSync, V::TurnsRatio, Some(0.95), Some(115.0), Some(150.0)),
        ("7b", 2, A::GsuSync, V::CalculatedTwoWinding, Some(0.85), Some(115.0), Some(150.0)),
        ("7c", 3, A::GsuSync, V::Simulated, None, Some(115.0), None),
        ("8a", 1, A::GsuSync, V::TurnsRatio, Some(0.95), Some(115.0), Some(150.0)),
        ("8b", 2, A::GsuSync, V::CalculatedTwoWinding, Some(0.85), Some(115.0), Some(150.0)),
        ("8c", 3, A::GsuSync, V::Simulated, None, Some(115.0), None),
        ("9a", 1, A::GsuSync, V::TurnsRatio, Some(0.95), Some(115.0), Some(150.0)),
        ("9b", 2, A::GsuSync, V::CalculatedTwoWinding, Some(0.85), Some(115.0), Some(150.0)),
        ("9c", 3, A::GsuSync, V::Simulated, None, Some(115.0), None),
        ("10", 1, A::GsuAsync, V::TurnsRatio, Some(1.0), Some(130.0), None),
        ("11", 1, A::GsuAsync, V::TurnsRatio, Some(1.0), Some(130.0), None),
        ("12", 1, A::GsuAsync, V::TurnsRatio, Some(1.0), Some(130.0), None),
        ("13a", 1, A::Uat, V::UatWindingNominal, Some(1.0), Some(150.0), None),
        ("13b", 2, A::Uat, V::NotUsed, None, Some(150.0), None),
        ("14a", 1, A::InterconnectionSync, V::LineNominal, Some(0.85), Some(115.0), Some(120.0)),
        ("14b", 2, A::InterconnectionSync, V::Simulated, None, Some(115.0), None),
        ("15a", 1, A::InterconnectionSync, V::LineNominal, Some(0.85), Some(115.0), Some(120.0)),
        ("15b", 2, A::InterconnectionSync, V::Simulated, None, Some(115.0), None),
        ("16a", 1, A::InterconnectionSync, V::LineNominal, Some(0.85), Some(115.0), Some(120.0)),
        ("16b", 2, A::InterconnectionSync, V::Simulated, None, Some(115.0), None),
        ("17", 1, A::InterconnectionAsync, V::LineNominal, Some(1.0), Some(130.0), None),
        ("18", 1, A::InterconnectionAsync, V::LineNominal, Some(1.0), Some(130.0), None),
        ("19", 1, A::InterconnectionAsync, V::LineNominal, Some(1.0), Some(130.0), None),
    ];
    ROWS.iter()
        .map(
            |&(
                id,
                precision_rank,
                application,
                voltage_kind,
                voltage_pu,
                margin_percent,
                reactive_percent,
            )| {
                OptionInfo {
                    id: id.to_string(),
                    precision_rank,
                    application,
                    voltage_kind,
                    voltage_pu,
                    margin_percent,
                    reactive_percent,
                }
            },
        )
        .collect()
}

// ---------------------------------------------------------------------------
// Exclusions
// ---------------------------------------------------------------------------

/// The eight exclusions of Attachment 1, verbatim.
pub fn exclusions() -> Vec<ExclusionInfo> {
    use ExclusionId as E;
    const ROWS: [(ExclusionId, &str, bool, bool); 8] = [
        (E::E1, "Any relay elements that are in service only during start up.", false, true),
        (
            E::E2,
            "Load-responsive protective relay elements that are armed only when the generator is disconnected from the system, (e.g., non-directional overcurrent elements used in conjunction with inadvertent energization schemes, and open breaker flashover schemes).",
            false,
            true,
        ),
        (
            E::E3,
            "Phase fault detector relay elements employed to supervise other load-responsive phase distance elements (e.g., in order to prevent false operation in the event of a loss of potential) provided the distance element is set in accordance with the criteria outlined in the standard.",
            true,
            true,
        ),
        (
            E::E4,
            "Protective relay elements that are only enabled when other protection elements fail (e.g., overcurrent elements that are only enabled during loss of potential conditions).",
            false,
            true,
        ),
        (
            E::E5,
            "Protective relay elements used only for Remedial Action Schemes that are subject to one or more requirements in a NERC or Regional Reliability Standard.",
            false,
            true,
        ),
        (
            E::E6,
            "Protection systems that detect generator overloads that are designed to coordinate with the generator short time capability by utilizing an extremely inverse characteristic set to operate no faster than 7 seconds at 218% of full load current (e.g., rated armature current), and prevent operation below 115% of full-load current.",
            true,
            true,
        ),
        (
            E::E7,
            "Protection systems that detect overloads and are designed only to respond in time periods which allow an operator 15 minutes or greater to respond to overload conditions.",
            true,
            true,
        ),
        (E::E8, "Low voltage protection devices that do not have adjustable settings.", true, false),
    ];
    ROWS.iter()
        .enumerate()
        .map(
            |(i, &(id, text, checked_by_engine, claimable))| ExclusionInfo {
                id,
                number: (i + 1) as u8,
                text: text.to_string(),
                checked_by_engine,
                claimable,
            },
        )
        .collect()
}

// ---------------------------------------------------------------------------
// Codes
// ---------------------------------------------------------------------------

/// Every diagnostic code with its severity and the condition that raises it
/// (the same table as architecture 18).
pub fn diagnostics() -> Vec<DiagnosticInfo> {
    use Severity::{Error as E, Info as I, Warning as W};
    const ROWS: &[(&str, Severity, &str)] = &[
        // Evaluation as a whole
        ("engine-not-implemented", I, "The calculation engine is not implemented in this build; no element is evaluated."),
        // Identity and values
        ("duplicate-id", E, "Two nodes, two edges, two operating configurations, two inputs of one relay or two protective elements of the project have the same id."),
        ("duplicate-name", W, "Two nodes have the same non-empty name."),
        ("value-out-of-range", E, "A value is outside the hard range of its field; it is treated as not usable."),
        ("value-unusual", W, "A value is outside the usual range of its field; it is used as entered."),
        ("elected-below-reported", E, "The elected MW of a synchronous unit is lower than the reported gross MW."),
        ("reported-below-nameplate", I, "The reported MVA of an asynchronous resource is lower than its aggregate nameplate; the nameplate is used."),
        // Diagram
        ("edge-dangling", E, "An edge names a node or a port that does not exist."),
        ("edge-kind-mismatch", E, "The kind of an edge differs from the kind of a port it joins, or the edge joins a power port to a signal port."),
        ("signal-wiring-invalid", E, "A signal edge does not join a CT secondary to a current input or a VT secondary to a voltage input of a relay."),
        ("relay-input-unknown", E, "An element names a relay input that does not exist or is of the wrong kind, or names one current input twice."),
        ("element-kind-invalid-for-device", E, "A trip unit carries an element that is not a trip unit overcurrent element, or a relay carries a trip unit element."),
        ("ct-not-in-series", E, "A CT has a primary terminal that is not connected, or both primary terminals on the same electrical node, or is connected to the neutral port of a generating unit together with something other than CTs. A neutral-side CT of a generating unit may have one terminal that is not connected."),
        ("generating-unit-not-connected", E, "A generating unit has no branch connected to its terminal port; the generation behind every element is unknown until the unit is connected or removed."),
        ("summed-ct-ratio-mismatch", E, "CTs wired to one current input differ in ratio or connection, or the CTs of the inputs summed by one element differ in connection."),
        ("summed-cts-different-voltage-level", E, "The CTs of the inputs summed by one element lie in different voltage levels (a transformer lies between them); their sum is not the current of any Element."),
        ("ct-vt-different-voltage-level", E, "A transformer lies between the VT and the CTs of an element that uses voltage."),
        ("vt-on-other-bus", I, "The VT of an element is at the same voltage level as its CTs but separated from them by a breaker or a line."),
        ("no-grid-node", E, "The project has protective elements and no grid symbol."),
        ("no-path-to-transmission", E, "Neither side of the element's current transformers reaches a grid symbol."),
        ("no-gsu-on-path", E, "Generating units behind the element reach the grid without passing a transformer of role GSU."),
        ("two-gsu-in-series", E, "Two transformers of role GSU lie in series between the element or its generation and the grid."),
        ("transformer-role-missing", E, "A transformer on which the classification or the voltage of an element depends has no role."),
        ("transformer-role-suspect", W, "The role of a transformer contradicts its position (generation behind a transformer of role other, a collector transformer on the system side of the GSU, a GSU whose high-voltage side does not lead to the grid)."),
        ("transformer-winding-order", E, "The rated voltage of port hv of a two-winding transformer is lower than that of port lv, or winding w1 of a three-winding transformer does not have the highest rated voltage; the high-voltage side is taken from the port names and the elements that depend on the transformer are not evaluated."),
        ("generation-behind-uat", W, "A generating unit reaches the grid only through a unit auxiliary transformer; with the basis entered on the unit and a nameplate not above the rating of that transformer it is not counted."),
        ("generation-behind-uat-no-basis", E, "A generating unit reaches the grid only through a unit auxiliary transformer and no basis for leaving it out is entered, or its nameplate exceeds the rating of that transformer; the elements that have it behind them are not evaluated."),
        ("associated-unit-invalid", E, "A unit auxiliary transformer names an associated unit that does not exist or is not a generating unit, or names one twice."),
        ("non-export-line-without-bus", W, "The CTs of the element are between a transformer or a generating unit and a line that is not marked export-only, with no bus drawn between them; the element is evaluated as applied on the transformer or unit."),
        ("line-declared-not-export-only", I, "The element is on a line that the entity declares not to be export-only; it is outside PRC-025 by that statement, which is printed and is not verified by the tool."),
        ("non-export-line-is-only-path", W, "A line declared not export-only is the only connection between generating units and the grid; such a line carries the output of those units."),
        ("line-on-generator-side", I, "A line symbol lies on the generator side of the GSU; it is treated as a series conductor, the element is evaluated as applied on the equipment beyond it, and the export-only statement of the line is not read."),
        ("tap-winding-invalid", E, "A tap changer names a winding port that the transformer does not have."),
        ("detc-and-ltc-same-winding", I, "A de-energised and an on-load tap changer act on the same winding; the on-load range is used."),
        ("voltage-level-inconsistent", W, "The nominal voltage of a bus differs by more than 10 % from the rated voltage of a transformer winding or generating unit connected to it."),
        ("nominal-voltage-conflict", W, "Two sources of nominal voltage at one electrical node differ; the order of precedence decides."),
        ("alternate-configuration-not-evaluated", W, "Closing a normally open breaker would change the generation behind the element; only the studied switching state is evaluated."),
        ("generation-behind-open-device", E, "Closing a device marked normally open would put a generating unit behind an element that has none in the studied state, and no basis is entered on that device; the element cannot be declared outside the standard."),
        ("multiple-export-lines", I, "A plant bus has lines to two grid symbols that are both marked export-only."),
        ("aggregate-exceeds-device-rating", W, "The current of the generation behind a trip unit, without margin, exceeds its sensor rating."),
        ("synchronous-condenser-not-addressed", W, "A reactive device of kind synchronous condenser is behind the element; the standard does not address it and it is treated as a static device."),
        ("reactive-device-not-in-synchronous-criterion", I, "Reactive devices are behind an element with synchronous generation only and are left out of the criterion (study setting)."),
        // Operating configurations
        ("configuration-unknown-unit", E, "An operating configuration names a node that is not a generating unit."),
        ("configuration-empty", W, "An operating configuration has no unit in service; it is ignored."),
        ("configuration-enumeration-limit", E, "No operating configuration is entered and more than 8 generating units interact with the element; configurations must be entered."),
        ("no-configuration-with-unit-behind", E, "No entered operating configuration has a generating unit behind the element in service."),
        ("unit-never-in-service", W, "A generating unit is in service in none of the entered operating configurations; raised on every element that has the unit behind it."),
        ("aggregate-configuration-not-evaluated", W, "Operating configurations are entered and none of those evaluated for the element has every generating unit behind it in service; the units left out are named."),
        // Element set-up
        ("direction-invalid-for-location", E, "An element directed toward the auxiliary load is not at a unit auxiliary transformer."),
        ("distance-orientation-not-stated", I, "A distance element has no stated direction; its characteristic is tested as entered and turned by 180 degrees, and the larger reach along the load ray decides."),
        ("applied-on-contradicts-location", E, "The application chosen for the element is not admissible for its location."),
        ("application-overridden", I, "The application derived from the relay location is replaced by the entity's choice; the entered basis is printed."),
        ("option-override-invalid", E, "The elected option is not an option of the element's application and relay type."),
        ("scheme-role-ignored", I, "A communication scheme role is set on an element where Table 1 does not use it."),
        ("trips-generator-flag-ignored", I, "The element is marked as not tripping the generator but is not at a unit auxiliary transformer; the mark has no effect."),
        ("not-load-responsive-claimed", I, "The entity states that the element is not load-responsive; the statement and its evidence are printed and are not verified by the tool."),
        ("supervised-element-invalid", E, "An Exclusion 3 claim names a supervised element that does not exist or is not a distance element."),
        ("exclusion-8-not-claimable", E, "Exclusion 8 is claimed on an element; it is stated on the trip unit as non-adjustable."),
        ("exclusion-not-applicable-to-element", E, "The claimed exclusion cannot apply to this type of element or location."),
        ("exclusion-check-failed", W, "The conditions of the claimed exclusion were checked and do not hold; the element is evaluated."),
        ("exclusion-not-verified", I, "The claimed exclusion cannot be checked by the tool; it rests on the entity's justification and evidence."),
        ("acceptance-incomplete", W, "An acceptance is recorded with an empty field; it has no effect."),
        ("acceptance-does-not-cover", W, "An acceptance does not name every beyond-Table-1 reason now reported; it has no effect."),
        ("acceptance-not-needed", I, "An acceptance is recorded on an element that Table 1 addresses directly."),
        // Settings and ratios
        ("ct-ratio-mismatch", W, "The CT ratio programmed for an input differs from the installed ratio."),
        ("vt-ratio-mismatch", W, "The VT ratio programmed for an input differs from the installed ratio."),
        ("ct-connection-mismatch", W, "The CT connection programmed in the relay differs from the installed connection."),
        ("delta-ct-conversion-entered", I, "A distance or voltage-dependent element is fed from delta-connected CTs; its settings are converted with the factor and angle entered for it, which the tool does not verify."),
        ("delta-ct-conversion-not-used", I, "A delta CT conversion is entered on an element that does not need one (wye CTs, or a plain overcurrent element); it is not read."),
        ("ratio-mismatch-unverified", W, "A programmed ratio differs from an installed ratio that has no verified basis."),
        ("ratio-basis-unverified", I, "An installed ratio used by the element has no verified basis."),
        ("summed-inputs-different-ratio", I, "An element sums current inputs whose programmed CT ratios differ; every input is taken to be scaled by the relay to the ratio of the first input named."),
        ("ct-programmed-equals-full-ratio", W, "The programmed CT ratio equals the full ratio of a multi-ratio CT that is connected on a lower tap."),
        ("ct-ratio-implausible", W, "The installed CT primary rating is less than one fifth or more than twenty times the current of the generation behind it."),
        ("vt-ratio-implausible", W, "The installed VT ratio gives less than 80 V or more than 150 V line-to-line at the relay for the nominal voltage of its bus."),
        ("voltage-basis-inconsistent", E, "A line-to-neutral voltage setting is entered for an input fed by an open-delta VT."),
        ("restrained-pickup-below-limit", W, "A 51V-R element meets the limit at full restraint voltage but its pickup at the option's voltage is below the limit."),
        ("characteristic-reshaped", W, "A distance element meets the governing option only by its offset, lens angle, blinders or load encroachment, or has a quadrilateral or polygon shape; the standard cautions that other load levels must be checked."),
        ("capability-curve-invalid", E, "A capability curve does not start at time 0, has times that do not increase, multiples that increase or fall below 1.0, or no reference."),
        ("custom-curve-starts-above-pickup", W, "The first point of a custom time curve is above 1.1 times pickup; between pickup and that point the time of the first point is used."),
        ("custom-curve-too-short", W, "A test needed the operating time of a custom time curve above its last point; the element is taken to operate without delay there."),
        // Options and verdict
        ("more-precise-option-fails", W, "An available option of higher precision is not met while a simpler option is met."),
        ("elected-option-not-met-other-option-met", W, "The elected option is not met while another available option is met."),
        ("simulation-not-usable", W, "A simulation result is entered but cannot be used: its location is not the place of the relay, the case is not described, the initial MW is below the Real Power basis, or it names an unknown configuration."),
        ("measurement-not-usable", W, "A unit auxiliary transformer measurement is entered but was taken below the Real Power basis of the associated units."),
        ("typical-xr-out-of-range", W, "The MVA used to read the typical X/R curve is outside 2.5 to 500 MVA; the end value is held."),
        ("voltage-iteration-exact-used", I, "The standard's 1 % iteration is selected but the transformer impedance has resistance; the exact solution is used."),
        ("voltage-solution-infeasible", W, "The calculated-voltage equations have no solution for the load of the option; the option is not available."),
        ("parallel-flow-not-determined", W, "The generating units reach the grid through several GSU transformers that are not one parallel group (different end nodes or different ratios); the flow through each is not determined and the calculated-voltage options are not available."),
        ("voltage-solution-not-converged", E, "The three-winding voltage iteration did not converge within 200 iterations."),
    ];
    ROWS.iter()
        .map(|&(code, severity, when)| DiagnosticInfo {
            code: code.to_string(),
            severity,
            when: when.to_string(),
        })
        .collect()
}

/// Every status code with the status it belongs to (architecture 16.2).
pub fn status_codes() -> Vec<StatusCodeInfo> {
    use Status as S;
    const ROWS: &[(&str, Status, &str)] = &[
        ("meets-option", S::Compliant, "The setting meets the governing option."),
        ("does-not-meet-elected-option", S::NonCompliant, "The setting does not meet the elected option."),
        ("meets-no-option", S::NonCompliant, "No option is elected and the setting meets none of the available options."),
        ("inputs-missing", S::Incomplete, "No option can be calculated, or the elected option cannot be calculated, because inputs are missing or not usable."),
        ("model-error", S::Incomplete, "An Error diagnostic concerns the element; its code is the first entry of the element's diagnostics."),
        ("exclusion-1", S::Excluded, "Exclusion 1 claimed with justification and evidence."),
        ("exclusion-2", S::Excluded, "Exclusion 2 claimed with justification and evidence."),
        ("exclusion-3", S::Excluded, "Exclusion 3: the supervised distance element is Compliant."),
        ("exclusion-4", S::Excluded, "Exclusion 4 claimed with justification and evidence."),
        ("exclusion-5", S::Excluded, "Exclusion 5 claimed with justification and evidence."),
        ("exclusion-6", S::Excluded, "Exclusion 6: the checks hold."),
        ("exclusion-7", S::Excluded, "Exclusion 7: the check holds."),
        ("exclusion-8", S::Excluded, "The trip unit is marked non-adjustable."),
        ("element-disabled", S::NotApplicable, "The element is not enabled."),
        ("not-load-responsive", S::NotApplicable, "The entity states, with evidence, that the element is not load-responsive."),
        ("no-generating-unit-behind", S::NotApplicable, "No generating unit is behind the element."),
        ("transmission-line-prc-023", S::NotApplicable, "The element is applied on a line that the entity declares, with a basis, not to be used exclusively to export energy (PRC-023)."),
        ("low-side-uat", S::NotApplicable, "The element is on the low-voltage side of a unit auxiliary transformer."),
        ("does-not-trip-generator", S::NotApplicable, "The element is at a unit auxiliary transformer and its operation does not trip the generator."),
        ("directional-toward-generation", S::NotApplicable, "The element is directional toward the generating units; a distance element only when its characteristic cannot operate on the load ray."),
        ("directional-away-from-uat", S::NotApplicable, "The element is at a unit auxiliary transformer and is directional away from it."),
        ("comm-supervisor-no-trip-on-loss", S::NotApplicable, "The element supervises a communication-assisted scheme that cannot trip for loss of communications."),
        ("beyond-table1", S::ReviewRequired, "A result is calculated for a case Table 1 does not directly address and no effective acceptance is recorded."),
        ("beyond-table1-not-calculated", S::ReviewRequired, "Table 1 has no criterion for the case and none can be derived; the tool calculates nothing and no effective acceptance is recorded."),
        ("accepted-entity-evaluation", S::EntityEvaluated, "Table 1 has no criterion for the case and the tool calculated nothing; an effective acceptance records the entity's own evaluation."),
        ("ratio-mismatch-unverified", S::ReviewRequired, "A programmed ratio differs from an unverified installed ratio and the verdict depends on which is right."),
    ];
    ROWS.iter()
        .map(|&(code, status, when)| StatusCodeInfo {
            code: code.to_string(),
            status,
            when: when.to_string(),
        })
        .collect()
}

/// Every beyond-Table-1 reason code (architecture 16.3).
pub fn beyond_table1() -> Vec<BeyondTable1Info> {
    const ROWS: &[(&str, &str, bool)] = &[
        ("multi-winding-transformer", "A three-winding transformer of role GSU or collector lies between the element and the Transmission system.", true),
        ("multiple-lines", "The element is on the high side of the GSU and removing its current transformers does not separate the generation from the grid (several lines or a meshed connection).", true),
        ("parallel-paths", "The element is on the generator side and its generation reaches the grid through more than one path.", true),
        ("no-table1-row", "Table 1 has no row for this relay type at this location; the row of the nearest relay type at the same location is used.", true),
        ("hybrid-not-at-gsu", "Synchronous and asynchronous generation are both behind an element that is not on the GSU or its connecting Elements; the hybrid rule is applied by analogy.", true),
        ("uat-feeder-shared", "The current transformers of a unit auxiliary transformer element also carry the current of other transformers or of loads; Option 13a is calculated over every transformer supplied and Option 13b is not available.", true),
        ("no-table1-criterion", "Table 1 has no row for this relay type at this location and no criterion can be derived from another row.", false),
    ];
    ROWS.iter()
        .map(|&(code, text, calculated)| BeyondTable1Info {
            code: code.to_string(),
            text: text.to_string(),
            calculated,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Field rules
// ---------------------------------------------------------------------------

struct Spec(FieldSpec);

impl Spec {
    fn node(kind: &str, path: &str, label: &str, unit: &str) -> Self {
        Self::new(FieldScope::Node, kind, path, label, unit)
    }

    fn element(kind: &str, path: &str, label: &str, unit: &str) -> Self {
        Self::new(FieldScope::Element, kind, path, label, unit)
    }

    fn new(scope: FieldScope, kind: &str, path: &str, label: &str, unit: &str) -> Self {
        Self(FieldSpec {
            scope,
            kind: kind.to_string(),
            path: path.to_string(),
            label: label.to_string(),
            unit: unit.to_string(),
            min: None,
            min_inclusive: false,
            max: None,
            max_inclusive: false,
            usual_min: None,
            usual_max: None,
            allowed: Vec::new(),
        })
    }

    /// Value must be greater than zero.
    fn positive(mut self) -> Self {
        self.0.min = Some(0.0);
        self.0.min_inclusive = false;
        self
    }

    /// Value must be zero or greater.
    fn non_negative(mut self) -> Self {
        self.0.min = Some(0.0);
        self.0.min_inclusive = true;
        self
    }

    /// Lower bound, inclusive.
    fn at_least(mut self, min: f64) -> Self {
        self.0.min = Some(min);
        self.0.min_inclusive = true;
        self
    }

    /// Upper bound, inclusive.
    fn at_most(mut self, max: f64) -> Self {
        self.0.max = Some(max);
        self.0.max_inclusive = true;
        self
    }

    /// Upper bound, exclusive.
    fn below(mut self, max: f64) -> Self {
        self.0.max = Some(max);
        self.0.max_inclusive = false;
        self
    }

    fn usual(mut self, min: f64, max: f64) -> Self {
        self.0.usual_min = Some(min);
        self.0.usual_max = Some(max);
        self
    }

    fn allowed(mut self, values: &[f64]) -> Self {
        self.0.allowed = values.to_vec();
        self
    }
}

/// Rules for the numeric input fields (architecture 19.3).
pub fn field_specs() -> Vec<FieldSpec> {
    let n = Spec::node;
    let e = Spec::element;
    #[rustfmt::skip]
    let mut specs = vec![
        n("bus", "component.nominalKv", "Nominal voltage", "kV").positive().usual(0.2, 800.0),
        n("grid", "component.nominalKv", "Nominal voltage", "kV").positive().usual(34.5, 800.0),
        n("syncGenerator", "component.nameplateMva", "Nameplate rating", "MVA").positive(),
        n("syncGenerator", "component.ratedPf", "Rated power factor", "").positive().at_most(1.0).usual(0.8, 1.0),
        n("syncGenerator", "component.ratedKv", "Rated voltage", "kV").positive().usual(0.4, 30.0),
        n("syncGenerator", "component.grossMwReported", "Reported gross capability", "MW").positive(),
        n("syncGenerator", "component.electedMw", "Elected capability", "MW").positive(),
        n("asyncResource", "component.unitMva", "Unit nameplate rating", "MVA").positive(),
        n("asyncResource", "component.unitCount", "Number of units", "").at_least(1.0),
        n("asyncResource", "component.ratedPf", "Rated power factor", "").positive().at_most(1.0).usual(0.8, 1.0),
        n("asyncResource", "component.ratedKv", "Rated voltage", "kV").positive().usual(0.2, 36.0),
        n("asyncResource", "component.reportedMva", "Reported capability", "MVA").positive(),
        n("asyncResource", "component.capabilityCurve.points[].timeS", "Time", "s").non_negative(),
        n("asyncResource", "component.capabilityCurve.points[].multiple", "Current multiple", "x").at_least(1.0).usual(1.0, 3.0),
        n("reactiveDevice", "component.ratedMvar", "Rated Reactive Power", "Mvar").non_negative(),
        n("load", "component.mva", "Load", "MVA").non_negative(),
        n("transformer2W", "component.maxMva", "Maximum nameplate rating", "MVA").positive(),
        n("transformer2W", "component.hvKv", "HV rated voltage", "kV").positive(),
        n("transformer2W", "component.lvKv", "LV rated voltage", "kV").positive(),
        n("transformer2W", "component.detc.inServiceKv", "In-service tap voltage", "kV").positive(),
        n("transformer2W", "component.ltc.minKv", "Lowest tap voltage", "kV").positive(),
        n("transformer2W", "component.ltc.maxKv", "Highest tap voltage", "kV").positive(),
        n("transformer2W", "component.uatMeasurement.currentA", "Measured current", "A").positive(),
        n("transformer2W", "component.uatMeasurement.busKv", "Coincident bus voltage", "kV").positive(),
        n("transformer2W", "component.uatMeasurement.generatorMw", "Output of the associated units at measurement", "MW").positive(),
        n("line", "component.nominalKv", "Nominal voltage", "kV").positive().usual(0.4, 800.0),
        n("breaker", "component.tripUnit.sensorA", "Sensor rating", "A").positive(),
        n("breaker", "component.tripUnit.plugA", "Rating plug", "A").positive(),
        n("breaker", "component.tripUnit.longTimePickupA", "Long-time pickup", "A").positive(),
        n("ct", "component.primaryA", "Connected primary rating", "A").positive(),
        n("ct", "component.secondaryA", "Secondary rating", "A").allowed(&[1.0, 5.0]),
        n("ct", "component.fullRatioPrimaryA", "Full-winding primary rating", "A").positive(),
        n("vt", "component.ratioPrimary", "Ratio, primary", "").positive(),
        n("vt", "component.ratioSecondary", "Ratio, secondary", "").positive(),
        n("relay", "component.inputs[].config.ctPrimaryA", "Programmed CT primary", "A").positive(),
        n("relay", "component.inputs[].config.ctSecondaryA", "Programmed CT secondary", "A").positive(),
        n("relay", "component.inputs[].config.ratedCurrentA", "Input rated current", "A").allowed(&[1.0, 5.0]),
        n("relay", "component.inputs[].config.nominalCurrentA", "Nominal current", "A sec").positive(),
        n("relay", "component.inputs[].config.vtRatio", "Programmed VT ratio", "").positive(),
        n("relay", "component.inputs[].config.nominalVoltage", "Nominal voltage", "V or kV").positive(),
        n("relay", "component.baseMva", "Base power", "MVA").positive(),
        n("relay", "component.baseKv", "Base voltage", "kV").positive(),
        n("relay", "component.baseCurrentA", "Base current", "A").positive(),
        e("distance", "function.reach", "Reach or diameter", "").positive(),
        e("distance", "function.resistiveReach", "Resistive reach", "").positive(),
        e("distance", "function.mtaDeg", "Maximum torque angle", "deg").positive().at_most(90.0).usual(60.0, 90.0),
        e("distance", "function.comparatorAngleDeg", "Comparator limit angle", "deg").positive().below(180.0).usual(60.0, 120.0),
        e("distance", "function.blinders.resistiveReach", "Blinder reach", "").positive(),
        e("distance", "function.blinders.angleDeg", "Blinder angle", "deg").positive().at_most(90.0),
        e("distance", "function.loadEncroachment.reach", "Load impedance reach", "").positive(),
        e("distance", "function.loadEncroachment.positiveAngleDeg", "Positive load angle", "deg").positive().below(90.0),
        e("distance", "function.loadEncroachment.negativeAngleDeg", "Negative load angle", "deg").at_most(0.0),
        e("distance", "function.loadEncroachment.resistiveReach", "Load resistive reach", "").positive(),
        e("distance", "function.loadEncroachment.angleDeg", "Load angle", "deg").positive().below(90.0),
        e("overcurrent", "function.pickup", "Pickup", "").positive(),
        e("voltageRestrained", "function.pickup", "Pickup at full voltage", "").positive(),
        e("voltageRestrained", "function.fullRestraintVoltage", "Full restraint voltage", "").positive(),
        e("voltageRestrained", "function.restraint.points[].voltagePu", "Voltage", "pu").non_negative().at_most(1.5),
        e("voltageRestrained", "function.restraint.points[].multiple", "Pickup multiplier", "").positive().at_most(1.0),
        e("voltageControlled", "function.pickup", "Pickup", "").positive(),
        e("voltageControlled", "function.controlVoltage", "Control voltage", "").positive(),
        e("", "deltaCtConversion.factor", "Delta CT conversion factor", "").positive().usual(0.5, 2.0),
        e("", "deltaCtConversion.angleDeg", "Delta CT conversion angle", "deg").at_least(-180.0).at_most(180.0),
        e("", "function.curve.timeDial", "Time dial", "").positive(),
        e("", "function.curve.definiteTimeS", "Time delay", "s").non_negative(),
        e("", "function.curve.referenceMultiple", "Reference multiple", "x").positive(),
        e("", "pickupTolerance.minusPercent", "Pickup tolerance, minus", "%").non_negative().below(50.0),
        e("", "pickupTolerance.plusPercent", "Pickup tolerance, plus", "%").non_negative().below(50.0),
        e("", "pickupTolerance.noTripMultiple", "No-trip multiple", "x").positive().usual(0.8, 1.2),
        e("", "pickupTolerance.mustTripMultiple", "Must-trip multiple", "x").positive().usual(1.0, 1.5),
        e("", "timeTolerance.minusPercent", "Time tolerance, minus", "%").non_negative().below(50.0),
        e("", "timeTolerance.minusSeconds", "Time tolerance, minus", "s").non_negative(),
    ];
    // Impedance entry of two-winding transformers and of each winding pair.
    for (kind, prefix) in [
        ("transformer2W", "component.impedance"),
        ("transformer3W", "component.z12"),
        ("transformer3W", "component.z13"),
        ("transformer3W", "component.z23"),
    ] {
        specs.push(n(kind, &format!("{prefix}.baseMva"), "Impedance base", "MVA").positive());
        specs.push(
            n(kind, &format!("{prefix}.entry.zPercent"), "Impedance", "%")
                .positive()
                .at_most(50.0)
                .usual(2.0, 25.0),
        );
        specs.push(
            n(kind, &format!("{prefix}.entry.xPercent"), "Reactance", "%")
                .positive()
                .at_most(50.0)
                .usual(2.0, 25.0),
        );
        specs.push(
            n(kind, &format!("{prefix}.entry.rPercent"), "Resistance", "%")
                .non_negative()
                .at_most(10.0),
        );
        specs.push(
            n(kind, &format!("{prefix}.entry.xOverR"), "X/R ratio", "")
                .positive()
                .usual(3.0, 100.0),
        );
    }
    for winding in ["w1", "w2", "w3"] {
        specs.push(
            n(
                "transformer3W",
                &format!("component.{winding}.ratedKv"),
                "Rated voltage",
                "kV",
            )
            .positive(),
        );
        specs.push(
            n(
                "transformer3W",
                &format!("component.{winding}.maxMva"),
                "Maximum nameplate rating",
                "MVA",
            )
            .positive(),
        );
    }
    specs.into_iter().map(|s| s.0).collect()
}

// ---------------------------------------------------------------------------
// Relay presets
// ---------------------------------------------------------------------------

const PRESET_NOTE: &str = "Verify against the instruction manual.";

fn restraint(points: &[(f64, f64)], reference: &str) -> Option<RestraintCharacteristic> {
    Some(RestraintCharacteristic {
        points: points
            .iter()
            .map(|&(voltage_pu, multiple)| RestraintPoint {
                voltage_pu,
                multiple,
            })
            .collect(),
        reference: reference.to_string(),
    })
}

/// Presets for the relay families named in owner decision D9. None has been
/// verified against the manufacturer's instruction manual yet.
pub fn relay_presets() -> Vec<RelayPreset> {
    use CurveFamily as F;
    let ieee = [
        F::IeeeModeratelyInverse,
        F::IeeeVeryInverse,
        F::IeeeExtremelyInverse,
    ];
    let iec = [
        F::IecStandardInverse,
        F::IecVeryInverse,
        F::IecExtremelyInverse,
        F::IecLongTimeInverse,
        F::IecShortTimeInverse,
    ];
    let sel = [F::SelU1, F::SelU2, F::SelU3, F::SelU4, F::SelU5];
    let iac = [
        F::GeIacInverse,
        F::GeIacVeryInverse,
        F::GeIacExtremelyInverse,
        F::GeIacShortInverse,
    ];
    let ansi = [
        F::GeAnsiModeratelyInverse,
        F::GeAnsiNormallyInverse,
        F::GeAnsiVeryInverse,
        F::GeAnsiExtremelyInverse,
    ];
    vec![
        RelayPreset {
            id: "sel".to_string(),
            vendor: "SEL".to_string(),
            family: "SEL-300G, SEL-700G, SEL-400G".to_string(),
            label: "SEL generator relays".to_string(),
            note: PRESET_NOTE.to_string(),
            verified: false,
            offset_form: OffsetForm::ForwardReachAndReverseOffset,
            impedance_unit: ImpedanceUnit::SecondaryOhms,
            current_unit: CurrentUnit::SecondaryAmps,
            voltage_unit: VoltageUnit::SecondaryVoltsLineToLine,
            restraint: restraint(
                &[(0.0, 0.125), (0.125, 0.125), (1.0, 1.0)],
                "Pickup proportional to voltage, minimum 12.5 %",
            ),
            curve_families: [F::DefiniteTime]
                .iter()
                .chain(&sel)
                .chain(&iec)
                .copied()
                .collect(),
        },
        RelayPreset {
            id: "ge-ur".to_string(),
            vendor: "GE Multilin".to_string(),
            family: "UR (G60, G30, D60, T60)".to_string(),
            label: "GE Multilin UR".to_string(),
            note: PRESET_NOTE.to_string(),
            verified: false,
            offset_form: OffsetForm::ForwardReachAndReverseOffset,
            impedance_unit: ImpedanceUnit::SecondaryOhms,
            current_unit: CurrentUnit::MultipleOfCtRating,
            voltage_unit: VoltageUnit::PerUnitOfNominal,
            restraint: restraint(
                &[(0.0, 0.1), (0.1, 0.1), (0.9, 0.9), (0.9, 1.0)],
                "Multiplier equal to voltage between 0.1 and 0.9 per unit, 1.0 above",
            ),
            curve_families: [F::DefiniteTime, F::I2t]
                .iter()
                .chain(&ieee)
                .chain(&iec)
                .chain(&iac)
                .copied()
                .collect(),
        },
        RelayPreset {
            id: "ge-sr".to_string(),
            vendor: "GE Multilin".to_string(),
            family: "SR (489, 745, 750)".to_string(),
            label: "GE Multilin SR".to_string(),
            note: PRESET_NOTE.to_string(),
            verified: false,
            offset_form: OffsetForm::ForwardReachAndReverseOffset,
            impedance_unit: ImpedanceUnit::SecondaryOhms,
            current_unit: CurrentUnit::MultipleOfCtRating,
            voltage_unit: VoltageUnit::PerUnitOfNominal,
            restraint: restraint(
                &[(0.0, 0.1), (0.1, 0.1), (0.9, 0.9), (0.9, 1.0)],
                "Multiplier equal to voltage between 0.1 and 0.9 per unit, 1.0 above",
            ),
            curve_families: [F::DefiniteTime]
                .iter()
                .chain(&ansi)
                .chain(&iac)
                .chain(&iec)
                .copied()
                .collect(),
        },
        RelayPreset {
            id: "beckwith".to_string(),
            vendor: "Beckwith Electric".to_string(),
            family: "M-3425A, M-3430".to_string(),
            label: "Beckwith generator relays".to_string(),
            note: PRESET_NOTE.to_string(),
            verified: false,
            offset_form: OffsetForm::DiameterAndOffset,
            impedance_unit: ImpedanceUnit::SecondaryOhms,
            current_unit: CurrentUnit::SecondaryAmps,
            voltage_unit: VoltageUnit::SecondaryVoltsLineToLine,
            restraint: restraint(
                &[(0.0, 0.25), (0.25, 0.25), (1.0, 1.0)],
                "Pickup proportional to voltage, minimum 25 %",
            ),
            curve_families: [F::DefiniteTime]
                .iter()
                .chain(&iec)
                .chain(&ieee)
                .copied()
                .collect(),
        },
    ]
}

// ---------------------------------------------------------------------------
// Element templates
// ---------------------------------------------------------------------------

fn template(
    id: &str,
    label: &str,
    device: DeviceKind,
    direction: Direction,
    function: ElementFunction,
) -> ElementTemplate {
    let on_relay = device == DeviceKind::Relay;
    let uses_voltage = !matches!(function, ElementFunction::Overcurrent(_));
    ElementTemplate {
        id: id.to_string(),
        label: label.to_string(),
        device,
        element: ProtectionElement {
            id: String::new(),
            label: label.to_string(),
            enabled: true,
            setting_group: String::new(),
            function,
            current_inputs: if on_relay {
                vec!["i".to_string()]
            } else {
                Vec::new()
            },
            voltage_input: (on_relay && uses_voltage).then(|| "v".to_string()),
            direction,
            scheme: Default::default(),
            scheme_basis: String::new(),
            applied_on: Default::default(),
            applied_on_basis: String::new(),
            trips_generator: true,
            trips_generator_basis: String::new(),
            not_load_responsive: String::new(),
            not_load_responsive_reference: String::new(),
            exclusion: None,
            option_override: None,
            simulations: Vec::new(),
            pickup_tolerance: None,
            time_tolerance: None,
            acceptance: None,
            delta_ct_conversion: None,
            notes: String::new(),
        },
    }
}

/// One default-valued element of every type, relay elements first. No
/// setting has a value; a distance element is directional toward the
/// Transmission system because a distance element has a direction.
pub fn default_elements() -> Vec<ElementTemplate> {
    use DeviceKind::{Relay, TripUnit};
    let oc = |kind: OvercurrentKind, unit: CurrentUnit| {
        ElementFunction::Overcurrent(OvercurrentSettings {
            kind,
            pickup: None,
            unit,
            curve: None,
        })
    };
    vec![
        template(
            "distance",
            "21",
            Relay,
            Direction::TowardTransmission,
            ElementFunction::Distance(DistanceSettings::default()),
        ),
        template(
            "instantaneous",
            "50",
            Relay,
            Direction::NonDirectional,
            oc(OvercurrentKind::Instantaneous50, CurrentUnit::SecondaryAmps),
        ),
        template(
            "timeOvercurrent",
            "51",
            Relay,
            Direction::NonDirectional,
            oc(OvercurrentKind::Time51, CurrentUnit::SecondaryAmps),
        ),
        template(
            "voltageRestrained",
            "51V-R",
            Relay,
            Direction::NonDirectional,
            ElementFunction::VoltageRestrained(VoltageRestrainedSettings::default()),
        ),
        template(
            "voltageControlled",
            "51V-C",
            Relay,
            Direction::NonDirectional,
            ElementFunction::VoltageControlled(VoltageControlledSettings::default()),
        ),
        template(
            "tripUnitLongTime",
            "L",
            TripUnit,
            Direction::NonDirectional,
            oc(
                OvercurrentKind::TripUnitLongTime,
                CurrentUnit::MultipleOfPlug,
            ),
        ),
        template(
            "tripUnitShortTime",
            "S",
            TripUnit,
            Direction::NonDirectional,
            oc(
                OvercurrentKind::TripUnitShortTime,
                CurrentUnit::MultipleOfLongTimePickup,
            ),
        ),
        template(
            "tripUnitInstantaneous",
            "I",
            TripUnit,
            Direction::NonDirectional,
            oc(
                OvercurrentKind::TripUnitInstantaneous,
                CurrentUnit::MultipleOfPlug,
            ),
        ),
    ]
}
