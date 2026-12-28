//! Reference data of the contract: Table 1 options with their families and
//! derived cells, exclusions, diagnostic, status and "not supported" codes,
//! the feature-request contact, field rules, relay presets and element
//! templates. The content of the basis record (the register of the
//! software's assumptions, the compliance choices and the inputs the record
//! lists) is in `catalog_basis.rs` and is re-exported here. The user
//! interface reads all of it through [`catalog`] so that no rule, range or
//! text is defined twice.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{
    Application, CurrentUnit, CurveFamily, Direction, DistanceSettings, ElementFunction,
    ExclusionId, ImpedanceUnit, OffsetForm, OvercurrentKind, OvercurrentSettings,
    ProtectionElement, RestraintCharacteristic, RestraintPoint, VoltageControlledSettings,
    VoltageRestrainedSettings, VoltageUnit,
};
use crate::result::{DeviceKind, FunctionCode, Severity, Status, VoltageKind};
use crate::table1_text::TABLE1_TEXTS;

pub use crate::catalog_basis::{
    assumption_topics, assumptions_register, basis_inputs, choices, Assumption, AssumptionEffect,
    AssumptionOrigin, AssumptionTopic, AssumptionTopicInfo, BasisInputInfo, BasisOrigin, ChoiceId,
    ChoiceInfo, ChoiceOption,
};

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
    /// The four columns of the row in Table 1, verbatim (the same texts as
    /// `spec/table1.json`). `OptionResult.rows` repeats them for every
    /// option of a result.
    pub application_text: String,
    pub relay_type_text: String,
    pub bus_voltage_text: String,
    pub setting_criteria_text: String,
}

/// The two families of Table 1 options by measured quantity (architecture
/// 9.2): the boundary of what an override may name for an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OptionFamily {
    /// An impedance criterion, for a distance element.
    Impedance,
    /// A current criterion, for an overcurrent element.
    Current,
}

/// One family of options (architecture 9.2, first table).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FamilyInfo {
    pub id: OptionFamily,
    /// The element types of the family.
    pub element_types: Vec<FunctionCode>,
    /// The ids of the options an override may name for every element type of
    /// the family, in the order of Table 1.
    pub options: Vec<String>,
    /// The options of the family that are open to some of its element types
    /// only: Options 3 and 6, which test the control voltage of a 51V-C.
    pub restricted_options: Vec<RestrictedOption>,
}

/// An option of a family that only some element types may be given.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RestrictedOption {
    /// The id of the option.
    pub option: String,
    /// The element types the option is open to.
    pub element_types: Vec<FunctionCode>,
}

/// One cell of the table of the derived cells (architecture 9.2, second
/// table): the options the tool evaluates for an application and a relay
/// type when no override names another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DerivedCell {
    pub application: Application,
    /// The relay types of the column of the cell.
    pub element_types: Vec<FunctionCode>,
    /// The options of the cell, in the order of Table 1. A hybrid option is
    /// named by its synchronous option, a plus sign and its asynchronous
    /// option (`7a+10`). Empty: Table 1 has no criterion for these relay
    /// types under the application, and the tool derives none.
    pub options: Vec<String>,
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
    pub code: DiagnosticCode,
    pub severity: Severity,
    /// When the diagnostic is raised.
    pub when: String,
    /// True for the nine Errors of the derivation (architecture 18, scope
    /// rule 1b; the codes of [`DERIVATION_ERRORS`]): raised while the
    /// location, the application or the configurations of an element are
    /// derived, and set aside by a self-contained override (architecture
    /// 16.4, rule 7). False for every other code.
    pub derivation: bool,
}

/// One status code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StatusCodeInfo {
    pub code: StatusCode,
    pub status: Status,
    pub when: String,
}

/// One "not supported" reason code (architecture 16.3): an arrangement
/// outside the scope of the tool, for which nothing is calculated until an
/// override of the user supplies what the reason leaves open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NotSupportedInfo {
    pub code: NotSupportedCode,
    /// Short name of the reason for lists and headings.
    pub title: String,
    /// The message to the user, word for word as in the table of
    /// architecture 1.3. A name in braces stands for the equipment the
    /// engine names in the message of a result.
    pub text: String,
    /// The second message, shown with the first: what the user can do.
    /// Word for word as in the table of architecture 1.3.
    pub way_forward: String,
    /// What an override of kind `calculation` must supply to lift the
    /// reason, as text for the dialog (architecture 16.3).
    pub lifted_by: String,
    /// True when the interface shows the feature-request sentence below the
    /// reason. False for `no-table1-criterion`, which is a property of
    /// Table 1 and not of the tool.
    pub feature_request: bool,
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
    /// The families of options by measured quantity (architecture 9.2).
    pub families: Vec<FamilyInfo>,
    /// The derived cells, row by row (architecture 9.2).
    pub derived_cells: Vec<DerivedCell>,
    pub exclusions: Vec<ExclusionInfo>,
    pub diagnostics: Vec<DiagnosticInfo>,
    pub status_codes: Vec<StatusCodeInfo>,
    pub not_supported: Vec<NotSupportedInfo>,
    /// The sentence shown below a "not supported" reason whose
    /// `featureRequest` is true, built from [`FEATURE_REQUEST_CONTACT`].
    /// Empty when no contact is set: nothing is shown then.
    pub feature_request_sentence: String,
    /// The notice on an override (architecture 16.4): shown in the dialog
    /// as soon as an override is selected, beside every overridden result
    /// and in the report beside each override that needs a reason. It is
    /// held here alone and is not repeated in a result. An election
    /// carries none.
    pub override_notice: String,
    /// The notice of the document "Recommendations" (architecture 21.4):
    /// at the top of the document and beside the limits on the screen.
    pub recommendations_notice: String,
    /// The standing notice while the plant information is not confirmed
    /// (architecture 21.3, item 4).
    pub not_confirmed_notice: String,
    /// The standing notice while a confirmation has lapsed: the inputs
    /// were changed, or the tool was updated (architecture 21.3, item 4).
    pub confirmation_lapsed_notice: String,
    pub fields: Vec<FieldSpec>,
    pub presets: Vec<RelayPreset>,
    pub element_templates: Vec<ElementTemplate>,
    /// The compliance choices (architecture 22.2).
    pub choices: Vec<ChoiceInfo>,
    /// The topics of the register, in the order of the register.
    pub assumption_topics: Vec<AssumptionTopicInfo>,
    /// The register of the software's assumptions (architecture 22.1).
    pub assumptions: Vec<Assumption>,
    /// The inputs that the basis record lists (architecture 22.3).
    pub basis_inputs: Vec<BasisInputInfo>,
    /// [`MAX_GROUP_UNITS`]: the largest number of units that dependences
    /// join into one group (architecture 7, item 2).
    pub max_group_units: u32,
    /// [`MAX_COMBINATIONS`]: the largest number of combinations of operating
    /// configurations evaluated for one element (architecture 7, item 9).
    pub max_combinations: u32,
}

/// The catalogue.
pub fn catalog() -> Catalog {
    Catalog {
        options: options(),
        families: families(),
        derived_cells: derived_cells(),
        exclusions: exclusions(),
        diagnostics: diagnostics(),
        status_codes: status_codes(),
        not_supported: not_supported(),
        feature_request_sentence: feature_request_sentence(FEATURE_REQUEST_CONTACT),
        override_notice: OVERRIDE_NOTICE.to_string(),
        recommendations_notice: RECOMMENDATIONS_NOTICE.to_string(),
        not_confirmed_notice: NOT_CONFIRMED_NOTICE.to_string(),
        confirmation_lapsed_notice: CONFIRMATION_LAPSED_NOTICE.to_string(),
        fields: field_specs(),
        presets: relay_presets(),
        element_templates: default_elements(),
        choices: choices(),
        assumption_topics: assumption_topics(),
        assumptions: assumptions_register(),
        basis_inputs: basis_inputs(),
        max_group_units: MAX_GROUP_UNITS as u32,
        max_combinations: MAX_COMBINATIONS as u32,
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
        .zip(TABLE1_TEXTS.iter())
        .map(
            |(
                &(
                    id,
                    precision_rank,
                    application,
                    voltage_kind,
                    voltage_pu,
                    margin_percent,
                    reactive_percent,
                ),
                &(text_id, application_text, relay_type_text, bus_voltage_text, criteria_text),
            )| {
                debug_assert_eq!(id, text_id);
                OptionInfo {
                    id: id.to_string(),
                    precision_rank,
                    application,
                    voltage_kind,
                    voltage_pu,
                    margin_percent,
                    reactive_percent,
                    application_text: application_text.to_string(),
                    relay_type_text: relay_type_text.to_string(),
                    bus_voltage_text: bus_voltage_text.to_string(),
                    setting_criteria_text: criteria_text.to_string(),
                }
            },
        )
        .collect()
}

// ---------------------------------------------------------------------------
// Families and derived cells (architecture 9.2)
// ---------------------------------------------------------------------------

use FunctionCode as F;

/// The element types of the two families.
const IMPEDANCE_TYPES: &[F] = &[F::Distance];
const CURRENT_TYPES: &[F] = &[
    F::Instantaneous,
    F::TimeOvercurrent,
    F::DirectionalInstantaneous,
    F::DirectionalTimeOvercurrent,
    F::VoltageRestrained,
    F::VoltageControlled,
    F::TripUnitLongTime,
    F::TripUnitShortTime,
    F::TripUnitInstantaneous,
];

fn ids(options: &[&str]) -> Vec<String> {
    options.iter().map(|id| id.to_string()).collect()
}

/// The two families of options (architecture 9.2, first table). Every option
/// of Table 1 is in exactly one family.
pub fn families() -> Vec<FamilyInfo> {
    vec![
        FamilyInfo {
            id: OptionFamily::Impedance,
            element_types: IMPEDANCE_TYPES.to_vec(),
            options: ids(&[
                "1a", "1b", "1c", "4", "7a", "7b", "7c", "10", "14a", "14b", "17",
            ]),
            restricted_options: Vec::new(),
        },
        FamilyInfo {
            id: OptionFamily::Current,
            element_types: CURRENT_TYPES.to_vec(),
            options: ids(&[
                "2a", "2b", "2c", "5a", "5b", "8a", "8b", "8c", "9a", "9b", "9c", "11", "12",
                "13a", "13b", "15a", "15b", "16a", "16b", "18", "19",
            ]),
            restricted_options: ["3", "6"]
                .iter()
                .map(|option| RestrictedOption {
                    option: option.to_string(),
                    element_types: vec![F::VoltageControlled],
                })
                .collect(),
        },
    ]
}

/// The relay types of the four columns of the table of the derived cells:
/// 21; 50, 51, 51V-R and the trip unit elements; 67; 51V-C.
const CELL_COLUMNS: [&[F]; 4] = [
    &[F::Distance],
    &[
        F::Instantaneous,
        F::TimeOvercurrent,
        F::VoltageRestrained,
        F::TripUnitLongTime,
        F::TripUnitShortTime,
        F::TripUnitInstantaneous,
    ],
    &[F::DirectionalInstantaneous, F::DirectionalTimeOvercurrent],
    &[F::VoltageControlled],
];

/// The derived cells (architecture 9.2, second table), row by row: nine
/// applications, four columns each.
pub fn derived_cells() -> Vec<DerivedCell> {
    use Application as A;
    type Row = (A, [&'static [&'static str]; 4]);
    #[rustfmt::skip]
    const ROWS: [Row; 9] = [
        (A::SyncGenerator, [&["1a", "1b", "1c"], &["2a", "2b", "2c"], &["2a", "2b", "2c"], &["3"]]),
        (A::AsyncGenerator, [&["4"], &["5a", "5b"], &["5a", "5b"], &["6"]]),
        (A::GsuSync, [&["7a", "7b", "7c"], &["8a", "8b", "8c"], &["9a", "9b", "9c"], &["3"]]),
        (A::GsuAsync, [&["10"], &["11"], &["12"], &["6"]]),
        (A::GsuHybrid, [&["7a+10", "7b+10", "7c+10"], &["8a+11", "8b+11", "8c+11"], &["9a+12", "9b+12", "9c+12"], &["3"]]),
        (A::Uat, [&[], &["13a", "13b"], &["13a", "13b"], &[]]),
        (A::InterconnectionSync, [&["14a", "14b"], &["15a", "15b"], &["16a", "16b"], &[]]),
        (A::InterconnectionAsync, [&["17"], &["18"], &["19"], &[]]),
        (A::InterconnectionHybrid, [&["14a+17", "14b+17"], &["15a+18", "15b+18"], &["16a+19", "16b+19"], &[]]),
    ];
    ROWS.iter()
        .flat_map(|&(application, cells)| {
            CELL_COLUMNS
                .iter()
                .zip(cells)
                .map(move |(element_types, options)| DerivedCell {
                    application,
                    element_types: element_types.to_vec(),
                    options: ids(options),
                })
        })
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

/// Declares one closed set of codes: the enum that the result types and the
/// TypeScript bindings use, and the rows of the catalogue table, from one
/// list, so that a code cannot exist in one and not in the other. Each row is
/// `Variant = "kebab-case-code", value, "text";`.
macro_rules! code_table {
    (
        $(#[$meta:meta])*
        $name:ident, $extra:ty, $rows:ident;
        $($variant:ident = $code:tt, $value:expr, $text:tt;)*
    ) => {
        $(#[$meta])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS,
        )]
        #[ts(export)]
        pub enum $name {
            $(
                #[serde(rename = $code)]
                $variant,
            )*
        }

        impl $name {
            /// Every code, in the order of the catalogue table.
            pub const ALL: &'static [$name] = &[$($name::$variant,)*];

            /// The code as it is written in JSON and in the architecture.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $code,)*
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        const $rows: &[($name, $extra, &str)] = &[
            $(($name::$variant, $value, $text),)*
        ];
    };
}
pub(crate) use code_table;

code_table! {
    /// Diagnostic codes with their severity and the condition that raises
    /// each (the same table as architecture 18). The JSON form of a code is
    /// its kebab-case text, for example `ct-ratio-mismatch`.
    DiagnosticCode, Severity, DIAGNOSTIC_ROWS;
    // Evaluation as a whole
    EngineNotImplemented = "engine-not-implemented", Severity::Info, "The calculation engine is not implemented in this build; no element is evaluated.";
    // Identity and values
    DuplicateId = "duplicate-id", Severity::Error, "Two nodes, two edges, two inputs of one relay, two protective elements or two assumptions of the user of the project have the same id, or two notes of the user are written for the same entry of the basis record.";
    DuplicateName = "duplicate-name", Severity::Warning, "Two nodes have the same non-empty name.";
    ValueOutOfRange = "value-out-of-range", Severity::Error, "A value is outside the hard range of its field; it is treated as not usable.";
    ValueUnusual = "value-unusual", Severity::Warning, "A value is outside the usual range of its field; it is used as entered.";
    ElectedBelowReported = "elected-below-reported", Severity::Error, "The elected MW of a synchronous unit is lower than the reported gross MW.";
    ReportedBelowNameplate = "reported-below-nameplate", Severity::Info, "The reported MVA of an asynchronous resource is lower than its aggregate nameplate; the nameplate is used.";
    // Diagram
    EdgeDangling = "edge-dangling", Severity::Error, "An edge names a node or a port that does not exist; no other edge diagnostic is raised for that edge.";
    EdgeKindMismatch = "edge-kind-mismatch", Severity::Error, "The kind of an edge differs from the kind of a port it joins, or the edge joins a power port to a signal port; raised only when both ends of the edge exist.";
    SignalWiringInvalid = "signal-wiring-invalid", Severity::Error, "A signal edge between two existing signal ports does not join a CT secondary to a current input or a VT secondary to a voltage input of a relay, or a second VT is wired to a voltage input.";
    RelayInputUnknown = "relay-input-unknown", Severity::Error, "An element names a relay input that does not exist or is of the wrong kind, or names one current input twice.";
    ElementKindInvalidForDevice = "element-kind-invalid-for-device", Severity::Error, "A trip unit carries an element that is not a trip unit overcurrent element, or a relay carries a trip unit element.";
    CtNotInSeries = "ct-not-in-series", Severity::Error, "A CT has a primary terminal that is not connected, or both primary terminals on the same electrical node, or is connected to the neutral port of a generating unit together with something other than CTs. A neutral-side CT of a generating unit may have one terminal that is not connected.";
    GeneratingUnitNotConnected = "generating-unit-not-connected", Severity::Error, "A generating unit reaches no grid symbol, with the unit auxiliary transformers joined or not: it has no branch connected to its terminal port, or a device drawn open or a connection that is not drawn separates it from every grid symbol; raised on every enabled element, and the message names the devices drawn open and the ways out (take the unit out of service with an operating configuration, close the device, or remove the unit).";
    SummedCtRatioMismatch = "summed-ct-ratio-mismatch", Severity::Error, "CTs wired to one current input differ in primary rating, secondary rating or connection, or the CTs of the inputs summed by one element differ in connection.";
    SummedCtsDifferentVoltageLevel = "summed-cts-different-voltage-level", Severity::Error, "The CTs of the inputs summed by one element lie in different voltage levels (a transformer lies between them); their sum is not the current of any Element.";
    CtVtDifferentVoltageLevel = "ct-vt-different-voltage-level", Severity::Error, "The VT of an element that uses voltage is not in the voltage level of its CTs: a transformer lies between them, or the primary of the VT is connected to nothing.";
    VtOnOtherBus = "vt-on-other-bus", Severity::Info, "The VT of an element is in the voltage level of its CTs and not at a terminal of its CTs.";
    NoGridNode = "no-grid-node", Severity::Error, "The project has protective elements and no grid symbol.";
    NoPathToTransmission = "no-path-to-transmission", Severity::Error, "Neither side of the element's current transformers reaches a grid symbol, with the unit auxiliary transformers joined or not.";
    NoGsuOnPath = "no-gsu-on-path", Severity::Error, "Generating units behind the element reach the grid without passing a transformer of role GSU.";
    TwoGsuInSeries = "two-gsu-in-series", Severity::Error, "Two transformers of role GSU lie in series between the element or its generation and the grid.";
    TransformerRoleMissing = "transformer-role-missing", Severity::Error, "A transformer has no role; the location of every element whose cut is connected to it, through any equipment, is not known until the role is entered.";
    TransformerRoleSuspect = "transformer-role-suspect", Severity::Warning, "The role of a transformer contradicts its position (generation behind a transformer of role other, a collector transformer on the system side of the GSU, a GSU whose high-voltage side does not lead to the grid).";
    TransformerWindingOrder = "transformer-winding-order", Severity::Error, "The rated voltage of port hv of a two-winding transformer is lower than that of port lv, or winding w1 of a three-winding transformer does not have the highest rated voltage; the high-voltage side is taken from the port names and the elements that depend on the transformer are not evaluated.";
    AssociatedUnitInvalid = "associated-unit-invalid", Severity::Error, "A unit auxiliary transformer names an associated unit that does not exist or is not a generating unit, or names one twice.";
    TapWindingInvalid = "tap-winding-invalid", Severity::Error, "A tap changer names a winding port that the transformer does not have.";
    DetcAndLtcSameWinding = "detc-and-ltc-same-winding", Severity::Info, "A de-energised and an on-load tap changer act on the same winding; the on-load range is used.";
    VoltageLevelInconsistent = "voltage-level-inconsistent", Severity::Warning, "The nominal voltage of the bus, the line or the grid symbol that gives the nominal voltage of an element differs by more than 10 % from the rated voltage of a transformer winding or generating unit at its voltage level.";
    NominalVoltageConflict = "nominal-voltage-conflict", Severity::Warning, "Two sources of nominal voltage at one electrical node differ; the order of precedence decides.";
    OpenDeviceBoundsElement = "open-device-bounds-element", Severity::Warning, "A breaker drawn open that is not a device of the element's own cut has one terminal in the part behind the element and the other outside it; the state with that device closed is not evaluated.";
    AggregateExceedsDeviceRating = "aggregate-exceeds-device-rating", Severity::Warning, "The current of the generation behind a trip unit, without margin, exceeds its sensor rating.";
    ReactiveDeviceNotInSynchronousCriterion = "reactive-device-not-in-synchronous-criterion", Severity::Info, "Reactive devices are behind an element with synchronous generation only and are left out of the criterion, under the option exclude of the compliance choice for reactive devices with synchronous generation; the devices are named.";
    // Operating configurations
    UnitDependenceInvalid = "unit-dependence-invalid", Severity::Error, "An entry \"runs only when at least one of these units is in service\" names a node that is not a synchronous generating unit, names its own unit, is the second entry for one unit, or joins more than 8 units into one group; no operating configuration is generated.";
    ConfigurationEntryNotApplied = "configuration-entry-not-applied", Severity::Warning, "A stored change of an operating configuration names no generated configuration or is the second for one configuration, and is not applied; or one of its Real Power entries names a unit that is not a synchronous unit in service in that configuration, or names a unit twice, and that entry of a Real Power is not applied. What is not applied is kept in the file.";
    NoConfigurationWithUnitBehind = "no-configuration-with-unit-behind", Severity::Error, "No operating configuration that is evaluated has a generating unit behind the element in service.";
    UnitNeverInService = "unit-never-in-service", Severity::Warning, "A generating unit is in service in none of the operating configurations that are evaluated; raised on every element that has the unit behind it.";
    AggregateConfigurationNotEvaluated = "aggregate-configuration-not-evaluated", Severity::Warning, "None of the operating configurations evaluated for the element has every generating unit behind it in service at its full Real Power basis, because configurations are de-selected or a Real Power was entered by the user; the message says which.";
    // Element set-up
    DirectionInvalidForLocation = "direction-invalid-for-location", Severity::Error, "An element directed toward the auxiliary load is not at a unit auxiliary transformer.";
    OvercurrentKindContradictsCurve = "overcurrent-kind-contradicts-curve", Severity::Error, "An overcurrent element of kind 50 (instantaneous or definite-time) has an inverse-time curve, or one of kind 51 (inverse-time) has a definite-time curve; kind and curve state the same fact and must agree.";
    DistanceOrientationNotStated = "distance-orientation-not-stated", Severity::Info, "A distance element has no stated direction; its characteristic is tested as entered and turned by 180 degrees, and the larger reach along the load ray decides.";
    OverrideInvalid = "override-invalid", Severity::Error, "The override of the element cannot be applied: a field is entered that does not belong to its kind, no field of a calculation is entered, the option is not an option of the family of the element and of the application in effect, entered fields exclude each other or lack the option or the application they need, a named unit is not a generating unit or does not fit the application, or an own evaluation is recorded where the status the tool determines is neither incomplete nor not supported.";
    OverrideLessRestrictive = "override-less-restrictive", Severity::Warning, "A value entered in an override gives a less restrictive limit than the value the tool determines for the same option: a smaller criterion, for a distance element a criterion at a smaller angle, a higher voltage, or generating units that are only a part of those behind the element.";
    StatementOnOnlyPath = "statement-on-only-path", Severity::Warning, "The user states that the element is on a Transmission line not used exclusively to export energy, and without that statement the element is the only connection of generating units to the Transmission system; the units are named.";
    SupervisedElementInvalid = "supervised-element-invalid", Severity::Error, "An Exclusion 3 claim names a supervised element that does not exist, is the claiming element itself, is not a distance element or is not fed from the same current transformers as the claiming element.";
    Exclusion8NotClaimable = "exclusion-8-not-claimable", Severity::Error, "Exclusion 8 is claimed on an element; it is stated on the trip unit as non-adjustable.";
    ExclusionNotApplicableToElement = "exclusion-not-applicable-to-element", Severity::Error, "The claimed exclusion cannot apply to this type of element, to its time curve or to its location.";
    ExclusionCheckFailed = "exclusion-check-failed", Severity::Warning, "The conditions of the claimed exclusion were checked and do not hold; the element is evaluated.";
    ExclusionNotVerified = "exclusion-not-verified", Severity::Info, "The claimed exclusion cannot be checked by the tool; it rests on the entity's justification and evidence.";
    Exclusion3SupervisionNotVerified = "exclusion-3-supervision-not-verified", Severity::Info, "Exclusion 3 holds: the tool checked that the supervised distance element is fed from the same current transformers and is compliant; that the element is employed to supervise it rests on the entity's justification.";
    // Settings and ratios
    CtRatioMismatch = "ct-ratio-mismatch", Severity::Warning, "The CT ratio programmed for an input differs from the installed ratio.";
    VtRatioMismatch = "vt-ratio-mismatch", Severity::Warning, "The VT ratio programmed for an input differs from the installed ratio.";
    CtConnectionMismatch = "ct-connection-mismatch", Severity::Warning, "The CT connection programmed in the relay differs from the installed connection.";
    DeltaCtConversionEntered = "delta-ct-conversion-entered", Severity::Info, "A distance or voltage-dependent element is fed from delta-connected CTs; its settings are converted with the factor and angle entered for it, which the tool does not verify.";
    DeltaCtConversionNotUsed = "delta-ct-conversion-not-used", Severity::Info, "A delta CT conversion is entered on an element that does not need one (wye CTs, or a plain overcurrent element); it is not read.";
    RatioMismatchUnverified = "ratio-mismatch-unverified", Severity::Warning, "A programmed ratio differs from an installed ratio whose source is not verified; the verdict uses the installed ratio as entered.";
    RatioBasisUnverified = "ratio-basis-unverified", Severity::Info, "An installed ratio used by the element has no verified basis and does not differ from the programmed ratio.";
    CtProgrammedEqualsFullRatio = "ct-programmed-equals-full-ratio", Severity::Warning, "The programmed CT ratio equals the full ratio of a multi-ratio CT that is connected on a lower tap.";
    CtRatioImplausible = "ct-ratio-implausible", Severity::Warning, "The installed CT primary rating is less than one fifth or more than twenty times the current of the generation behind it.";
    VtRatioImplausible = "vt-ratio-implausible", Severity::Warning, "The installed VT ratio gives less than 80 V or more than 150 V line-to-line at the relay for the nominal voltage of its bus.";
    VoltageBasisInconsistent = "voltage-basis-inconsistent", Severity::Error, "A line-to-neutral voltage setting is entered for an input fed by an open-delta VT.";
    CharacteristicReshaped = "characteristic-reshaped", Severity::Warning, "A distance element meets the governing option only by its offset, lens angle, blinders or load encroachment, or has a quadrilateral or polygon shape; the standard cautions that other load levels must be checked.";
    CapabilityCurveInvalid = "capability-curve-invalid", Severity::Error, "A capability curve does not start at time 0, has times that do not increase, multiples that increase or fall below 1.0, or no reference.";
    CustomCurveStartsAbovePickup = "custom-curve-starts-above-pickup", Severity::Warning, "The first point of a custom time curve is above 1.1 times pickup; between pickup and that point the time of the first point is used.";
    CustomCurveTooShort = "custom-curve-too-short", Severity::Warning, "A test needed the operating time of a custom time curve above its last point; the element is taken to operate without delay there.";
    // Options and verdict
    MorePreciseOptionFails = "more-precise-option-fails", Severity::Warning, "An available option of higher precision is not met while a simpler option is met.";
    ElectedOptionNotMetOtherOptionMet = "elected-option-not-met-other-option-met", Severity::Warning, "The elected option is not met while another available option is met.";
    ChoiceChangesOutcome = "choice-changes-outcome", Severity::Warning, "The outcome of an available option of the element, met or not met, differs between the two readings of a compliance choice (the voltage at which a 51V-R pickup is compared; the sum of the capability under Option 5b); the verdict is that of the reading in effect and the message gives the outcome under each.";
    RestraintDataNotEntered = "restraint-data-not-entered", Severity::Info, "A 51V-R element is compared at full restraint voltage and its full restraint voltage or its restraint characteristic is not entered; it is evaluated like a 51 and its pickup at the voltage of the option was not checked.";
    SimulationNotUsable = "simulation-not-usable", Severity::Warning, "A simulation result is entered but cannot be used: its location is not the place of the relay, the initial MW is below the Real Power of the configuration, its Reactive Power is 0 while a synchronous unit is in service, or it names a configuration that is unknown or that is not evaluated for the element.";
    MeasurementNotUsable = "measurement-not-usable", Severity::Warning, "A unit auxiliary transformer measurement is entered but was taken below the Real Power basis of the associated units.";
    TypicalXrOutOfRange = "typical-xr-out-of-range", Severity::Warning, "The MVA used to read the typical X/R curve is outside 2.5 to 500 MVA; the end value is held.";
    VoltageSolutionInfeasible = "voltage-solution-infeasible", Severity::Warning, "The calculated-voltage equations give no voltage for the load of the option: the load is at or beyond the largest the transformer can carry at 0.85 per unit on its high-voltage side, or so close to it that the voltage cannot be calculated reliably. The option is not available.";
    ParallelFlowNotDetermined = "parallel-flow-not-determined", Severity::Warning, "Several GSU transformers with equal in-service ratios serve the generator bus of the element; the options with a calculated voltage are not evaluated, because the tool does not divide the flow between the transformers, and the other options are.";
    VoltageSolutionNotConverged = "voltage-solution-not-converged", Severity::Warning, "The voltage calculation for the three-winding transformer did not reach a result: the load is at or beyond the largest the transformer can carry at 0.85 per unit at its terminals toward the grid, or close to it. The option is not available.";
    // Basis record
    BasisNoteStale = "basis-note-stale", Severity::Warning, "A note of the user on an entry of the basis record was written for another state of that entry, or its entry is no longer in effect; the note is kept and is printed with what it was written for, never as current.";
    UserAssumptionIncomplete = "user-assumption-incomplete", Severity::Warning, "An assumption of the user has no statement, no author or no date; it is printed as incomplete.";
}

/// The Errors of the derivation (architecture 18, scope rule 1b), in the
/// order of the table there. Each is raised while the location, the
/// application or the configurations of an element are derived; a
/// self-contained override sets them aside (architecture 16.4, rule 7). An
/// Error on the element's own record is never one of them.
pub const DERIVATION_ERRORS: [DiagnosticCode; 9] = [
    DiagnosticCode::GeneratingUnitNotConnected,
    DiagnosticCode::NoGridNode,
    DiagnosticCode::NoPathToTransmission,
    DiagnosticCode::NoGsuOnPath,
    DiagnosticCode::TwoGsuInSeries,
    DiagnosticCode::TransformerRoleMissing,
    DiagnosticCode::TransformerWindingOrder,
    DiagnosticCode::UnitDependenceInvalid,
    DiagnosticCode::NoConfigurationWithUnitBehind,
];

/// Every diagnostic code with its severity and the condition that raises it
/// (the same table as architecture 18).
pub fn diagnostics() -> Vec<DiagnosticInfo> {
    DIAGNOSTIC_ROWS
        .iter()
        .map(|&(code, severity, when)| DiagnosticInfo {
            code,
            severity,
            when: when.to_string(),
            derivation: DERIVATION_ERRORS.contains(&code),
        })
        .collect()
}

code_table! {
    /// Status codes: the condition that decided the status of an element
    /// (architecture 16.2, in the order of the table there).
    StatusCode, Status, STATUS_ROWS;
    MeetsOption = "meets-option", Status::Compliant, "The setting meets the governing option.";
    DoesNotMeetElectedOption = "does-not-meet-elected-option", Status::NonCompliant, "The setting does not meet the elected option.";
    MeetsNoOption = "meets-no-option", Status::NonCompliant, "No option is elected and the setting meets none of the available options.";
    InputsMissing = "inputs-missing", Status::Incomplete, "No option can be calculated, or the elected option cannot be calculated, because inputs are missing or not usable; a current input cannot be resolved or has no CT; or a required statement of an exclusion claim or a required field of the override is empty.";
    ModelError = "model-error", Status::Incomplete, "An Error diagnostic concerns the element, an invalid override included; its code is the first entry of the element's diagnostics.";
    Exclusion1 = "exclusion-1", Status::Excluded, "Exclusion 1 claimed with justification and evidence.";
    Exclusion2 = "exclusion-2", Status::Excluded, "Exclusion 2 claimed with justification and evidence.";
    Exclusion3 = "exclusion-3", Status::Excluded, "Exclusion 3: the supervised distance element is fed from the same current transformers and is Compliant.";
    Exclusion4 = "exclusion-4", Status::Excluded, "Exclusion 4 claimed with justification and evidence.";
    Exclusion5 = "exclusion-5", Status::Excluded, "Exclusion 5 claimed with justification and evidence.";
    Exclusion6 = "exclusion-6", Status::Excluded, "Exclusion 6: the checks hold.";
    Exclusion7 = "exclusion-7", Status::Excluded, "Exclusion 7: the check holds.";
    Exclusion8 = "exclusion-8", Status::Excluded, "The trip unit is marked non-adjustable.";
    ElementDisabled = "element-disabled", Status::NotApplicable, "The element is not enabled.";
    NotSubjectByStatement = "not-subject-by-statement", Status::NotApplicable, "The user states, with a reason, that the element is not subject to PRC-025; the tool does not verify the statement.";
    NoGeneratingUnitBehind = "no-generating-unit-behind", Status::NotApplicable, "No generating unit is behind the element.";
    LowSideUat = "low-side-uat", Status::NotApplicable, "The element is on the low-voltage side of a unit auxiliary transformer.";
    DirectionalTowardGeneration = "directional-toward-generation", Status::NotApplicable, "The element is directional toward the generating units; a distance element only when its characteristic cannot operate on the load ray.";
    DirectionalAwayFromUat = "directional-away-from-uat", Status::NotApplicable, "The element is at a unit auxiliary transformer and is directional away from it.";
    NotSupported = "not-supported", Status::NotSupported, "The arrangement is outside the scope of the tool: at least one reason of the closed set of not supported reasons is not lifted; nothing is calculated.";
    OwnEvaluation = "own-evaluation", Status::EntityEvaluated, "The tool gives no verdict of its own and the user records an evaluation made outside the tool.";
}

/// Every status code with the status it belongs to (architecture 16.2).
pub fn status_codes() -> Vec<StatusCodeInfo> {
    STATUS_ROWS
        .iter()
        .map(|&(code, status, when)| StatusCodeInfo {
            code,
            status,
            when: when.to_string(),
        })
        .collect()
}

/// What the catalogue holds for a "not supported" reason beside its message.
struct NotSupportedRow {
    title: &'static str,
    feature_request: bool,
    way_forward: &'static str,
    lifted_by: &'static str,
}

code_table! {
    /// Codes of the "not supported" reasons: the arrangements outside the
    /// scope of the tool (architecture 16.3, in the order of the table
    /// there). Every reason is raised on elements. The value of a row holds
    /// the title of the reason, the mark for the feature-request sentence,
    /// the way forward of architecture 1.3 and the text of what lifts the
    /// reason; the text of a row is the message to the user of architecture
    /// 1.3.
    NotSupportedCode, NotSupportedRow, NOT_SUPPORTED_ROWS;
    ParallelPaths = "parallel-paths",
    NotSupportedRow {
        title: "Parallel paths around the element",
        feature_request: true,
        way_forward: "Set an override with the application and the generating units to evaluate it for, or with the criterion entered in full: the application, the option, the criterion and the voltage. On one of several export lines: set the compliance choice for parallel export paths to all connected generation. Every such element is then evaluated for all the generation connected to it. If the relay is on a Transmission line that is not used exclusively to export energy, record that it is not subject to PRC-025.",
        lifted_by: "The application and the generating units of the criterion. A generator-side application also needs the option and the voltage. Or an override that enters every quantity of the limit: the application, the option, the criterion and the voltage (for Options 3 and 6: the application, the option and the voltage).",
    },
    "With the current transformers of this element removed, both sides still reach the Transmission system. The tool does not decide which generation this element carries.";
    ParallelGsu = "parallel-gsu",
    NotSupportedRow {
        title: "GSU transformers in parallel with different ratios",
        feature_request: true,
        way_forward: "Draw them as one equivalent transformer (the impedance of the parallel combination on one MVA base, the ratio in service) and record this as an assumption, or set an override with the option and the voltage at the relay location.",
        lifted_by: "The option and the voltage at the relay location.",
    },
    "The GSU transformers that serve the generator bus of this element have different ratios in service. The tool refers a voltage through one ratio.";
    NoTable1Criterion = "no-table1-criterion",
    NotSupportedRow {
        title: "No criterion in Table 1",
        feature_request: false,
        way_forward: "Set an override with the application and the option to use and, where they cannot be derived, the criterion and the voltage; or record your own evaluation.",
        lifted_by: "The application and the option, both entered and admissible for the element (design rules, section 16.4, rule 1). The generation and the voltage are entered where the tool derives none.",
    },
    "Table 1 has no criterion for this relay type at this location.";
    SharedUatFeeder = "shared-uat-feeder",
    NotSupportedRow {
        title: "UAT feeder that supplies other equipment",
        feature_request: true,
        way_forward: "Set an override with Option 13a and the criterion to use; or, where the current was measured at these current transformers, with Option 13b and that statement as the reason; or record your own evaluation.",
        lifted_by: "Option 13a and the criterion. Or Option 13b, where every unit auxiliary transformer of the element has a usable measurement (design rules, section 9.4). The reason of the override then states that the current was measured at the current transformers of the element.",
    },
    "These current transformers supply more than the unit auxiliary transformer. Option 13 is written for the current of the unit auxiliary transformer alone.";
    SummedInputsDifferentRatio = "summed-inputs-different-ratio",
    NotSupportedRow {
        title: "Summed current inputs with different CT ratios",
        feature_request: true,
        way_forward: "Enter the element on one current input with the ratio the relay scales the sum to and record this as an assumption, or record your own evaluation.",
        lifted_by: "Nothing: no override lifts this reason. The element is entered on one current input and this is recorded as an assumption (design rules, section 11.4), or an own evaluation is recorded.",
    },
    "This element sums current inputs with different CT ratios. The tool converts a setting through one ratio.";
    GenerationBehindUat = "generation-behind-uat",
    NotSupportedRow {
        title: "Generating unit behind a UAT",
        feature_request: true,
        way_forward: "Remove the unit if it is not a generating unit of the study and record this as an assumption, or give the transformer the role GSU if the unit exports through it.",
        lifted_by: "An override that enters every quantity of the limit: the application, the option, the criterion and the voltage (for Options 3 and 6: the application, the option and the voltage).",
    },
    "Generating unit {name} is connected on the low-voltage side of unit auxiliary transformer {name}. The tool treats a unit auxiliary transformer as a load and does not place this unit.";
}

/// Every "not supported" reason code with its texts (architecture 16.3).
pub fn not_supported() -> Vec<NotSupportedInfo> {
    NOT_SUPPORTED_ROWS
        .iter()
        .map(|(code, row, text)| NotSupportedInfo {
            code: *code,
            title: row.title.to_string(),
            text: text.to_string(),
            way_forward: row.way_forward.to_string(),
            lifted_by: row.lifted_by.to_string(),
            feature_request: row.feature_request,
        })
        .collect()
}

/// Where a user asks for an arrangement to be supported: the Issues page of
/// the repository of the project. The one place the contact is written
/// (architecture 16.3). No e-mail address is written anywhere.
pub const FEATURE_REQUEST_CONTACT: &str = "https://github.com/taylorcreekbaum/prc025-tool/issues";

/// The feature-request sentence for a contact (architecture 16.3). An empty
/// contact gives an empty sentence, and the interface then shows nothing.
pub(crate) fn feature_request_sentence(contact: &str) -> String {
    let contact = contact.trim();
    if contact.is_empty() {
        return String::new();
    }
    format!(
        "To ask for this arrangement to be supported, open an issue at {contact}. Issues are public: leave out plant names and plant data."
    )
}

/// The notice on an override (architecture 16.4), word for word as the
/// owner accepted it. Held once: the dialog, the results on the screen and
/// the report show these words, read from the catalogue.
pub const OVERRIDE_NOTICE: &str = "This result rests on a determination made by the user, not by the tool. The tool does not judge the reason given. An override is made at the user's own compliance risk.";

/// The notice of the document "Recommendations" (architecture 21.4), word
/// for word as the owner accepted it.
pub const RECOMMENDATIONS_NOTICE: &str = "These values are limits for relay loadability under PRC-025-2 only. They do not consider coordination with other protection, protection of the equipment, fault detection or any other standard. Check a setting against those before applying it.";

/// The standing notice of the interface while the plant information is not
/// confirmed (architecture 21.3, item 4). The state is read from the
/// project; it is no diagnostic and no part of an evaluation.
pub const NOT_CONFIRMED_NOTICE: &str = "The plant information is not confirmed. The results are shown. No report and no recommendations are issued until the user confirms it.";

/// The standing notice of the interface while a confirmation has lapsed
/// (architecture 21.3, item 4).
pub const CONFIRMATION_LAPSED_NOTICE: &str = "The plant information was confirmed for other inputs or with another version of the tool. The results are shown. No report and no recommendations are issued until the user confirms it again.";

/// The largest number of units that dependences join into one group
/// (architecture 7, item 2): a group has at most 255 states with a unit in
/// service.
pub const MAX_GROUP_UNITS: usize = 8;

/// The largest number of combinations of operating configurations that is
/// evaluated for one element (architecture 7, item 9).
pub const MAX_COMBINATIONS: usize = 256;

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

    /// Value must be greater than `min`.
    fn above(mut self, min: f64) -> Self {
        self.0.min = Some(min);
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
///
/// Every field has both bounds of its hard range or a list of the only
/// allowed values (architecture 19.3, item 11): a voltage of the plant
/// from 1 V to 10 000 kV, a rating from 1 VA to 100 000 MVA, a primary
/// current from 1 mA to 1 000 000 A. The bounds lie far outside any
/// plant and any relay; their purpose is the arithmetic. With them every
/// value the engine forms from entries alone (a ratio, a base, a factor
/// to primary ohms, a full-load current, a limit) is a finite number
/// greater than zero, and no calculation holds a path of its own for an
/// entry that cannot be represented: a value outside its range is
/// refused at its own field (`value-out-of-range`).
pub fn field_specs() -> Vec<FieldSpec> {
    let n = Spec::node;
    let e = Spec::element;
    #[rustfmt::skip]
    let mut specs = vec![
        n("bus", "component.nominalKv", "Nominal voltage", "kV").at_least(0.001).at_most(10_000.0).usual(0.2, 800.0),
        n("grid", "component.nominalKv", "Nominal voltage", "kV").at_least(0.001).at_most(10_000.0).usual(34.5, 800.0),
        n("syncGenerator", "component.nameplateMva", "Nameplate rating", "MVA").at_least(0.000_001).at_most(100_000.0),
        n("syncGenerator", "component.ratedPf", "Rated power factor", "").at_least(0.01).at_most(1.0).usual(0.8, 1.0),
        n("syncGenerator", "component.ratedKv", "Rated voltage", "kV").at_least(0.001).at_most(10_000.0).usual(0.4, 30.0),
        n("syncGenerator", "component.grossMwReported", "Reported gross capability", "MW").at_least(0.000_001).at_most(100_000.0),
        n("syncGenerator", "component.electedMw", "Elected capability", "MW").at_least(0.000_001).at_most(100_000.0),
        n("syncGenerator", "component.fieldForcing.maxMvar", "Highest Reactive Power during field forcing", "Mvar").at_least(0.000_001).at_most(100_000.0),
        n("syncGenerator", "component.fieldForcing.coincidentKv", "Coincident voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("syncGenerator", "component.fieldForcing.initialMw", "Real Power before field forcing", "MW").at_least(0.000_001).at_most(100_000.0),
        n("asyncResource", "component.unitMva", "Unit nameplate rating", "MVA").at_least(0.000_001).at_most(100_000.0),
        n("asyncResource", "component.unitCount", "Number of units", "").at_least(1.0).at_most(10_000_000.0),
        n("asyncResource", "component.ratedPf", "Rated power factor", "").at_least(0.01).at_most(1.0).usual(0.8, 1.0),
        n("asyncResource", "component.ratedKv", "Rated voltage", "kV").at_least(0.001).at_most(10_000.0).usual(0.2, 36.0),
        n("asyncResource", "component.reportedMva", "Reported capability", "MVA").at_least(0.000_001).at_most(100_000.0),
        n("asyncResource", "component.capabilityCurve.points[].timeS", "Time", "s").non_negative().at_most(1_000_000.0),
        n("asyncResource", "component.capabilityCurve.points[].multiple", "Current multiple", "x").at_least(1.0).at_most(1000.0).usual(1.0, 3.0),
        n("reactiveDevice", "component.ratedMvar", "Rated Reactive Power", "Mvar").non_negative().at_most(100_000.0),
        n("load", "component.mva", "Load", "MVA").non_negative().at_most(100_000.0),
        n("transformer2W", "component.maxMva", "Maximum nameplate rating", "MVA").at_least(0.000_001).at_most(100_000.0),
        n("transformer2W", "component.hvKv", "HV rated voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer2W", "component.lvKv", "LV rated voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer2W", "component.detc.inServiceKv", "In-service tap voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer2W", "component.ltc.minKv", "Lowest tap voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer2W", "component.ltc.maxKv", "Highest tap voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer2W", "component.uatMeasurement.currentA", "Measured current", "A").at_least(0.001).at_most(1_000_000.0),
        n("transformer2W", "component.uatMeasurement.busKv", "Coincident bus voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer2W", "component.uatMeasurement.generatorMw", "Output of the associated units at measurement", "MW").at_least(0.000_001).at_most(100_000.0),
        n("transformer3W", "component.detc.inServiceKv", "In-service tap voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer3W", "component.ltc.minKv", "Lowest tap voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer3W", "component.ltc.maxKv", "Highest tap voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer3W", "component.uatMeasurement.currentA", "Measured current", "A").at_least(0.001).at_most(1_000_000.0),
        n("transformer3W", "component.uatMeasurement.busKv", "Coincident bus voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("transformer3W", "component.uatMeasurement.generatorMw", "Output of the associated units at measurement", "MW").at_least(0.000_001).at_most(100_000.0),
        n("line", "component.nominalKv", "Nominal voltage", "kV").at_least(0.001).at_most(10_000.0).usual(0.4, 800.0),
        n("breaker", "component.tripUnit.sensorA", "Sensor rating", "A").at_least(0.001).at_most(1_000_000.0),
        n("breaker", "component.tripUnit.plugA", "Rating plug", "A").at_least(0.001).at_most(1_000_000.0),
        n("breaker", "component.tripUnit.longTimePickupA", "Long-time pickup", "A").at_least(0.001).at_most(1_000_000.0),
        n("ct", "component.primaryA", "Connected primary rating", "A").at_least(0.001).at_most(1_000_000.0),
        n("ct", "component.secondaryA", "Secondary rating", "A").allowed(&[1.0, 5.0]),
        n("ct", "component.fullRatioPrimaryA", "Full-winding primary rating", "A").at_least(0.001).at_most(1_000_000.0),
        n("vt", "component.ratioPrimary", "Ratio, primary", "").at_least(0.001).at_most(10_000_000.0),
        n("vt", "component.ratioSecondary", "Ratio, secondary", "").at_least(0.001).at_most(10_000_000.0),
        n("relay", "component.inputs[].config.ctPrimaryA", "Programmed CT primary", "A").at_least(0.001).at_most(1_000_000.0),
        n("relay", "component.inputs[].config.ctSecondaryA", "Programmed CT secondary", "A").at_least(0.001).at_most(1000.0),
        n("relay", "component.inputs[].config.ratedCurrentA", "Input rated current", "A").allowed(&[1.0, 5.0]),
        n("relay", "component.inputs[].config.nominalCurrentA", "Nominal current", "A sec").at_least(0.001).at_most(1000.0),
        n("relay", "component.inputs[].config.vtRatio", "Programmed VT ratio", "").at_least(0.001).at_most(1_000_000.0),
        n("relay", "component.inputs[].config.nominalVoltage", "Nominal voltage", "V or kV").at_least(0.001).at_most(10_000_000.0),
        n("relay", "component.baseMva", "Base power", "MVA").at_least(0.000_001).at_most(100_000.0),
        n("relay", "component.baseKv", "Base voltage", "kV").at_least(0.001).at_most(10_000.0),
        n("relay", "component.baseCurrentA", "Base current", "A").at_least(0.001).at_most(1_000_000.0),
        // Hard ranges of the distance fields (architecture 19.3, item 10):
        // every reach from 0.000001 to 1000000 in the unit of the setting,
        // every signed length within the same magnitude, every angle of a
        // line at least 1 degree from the R axis. `calc::distance` refuses
        // exactly what lies outside them and holds no path for a value
        // beyond them.
        e("distance", "function.reach", "Reach or diameter", "").at_least(0.000_001).at_most(1_000_000.0),
        // The sign rule depends on the shape and on the offset form: a rule
        // between fields (architecture 19.3, item 4).
        e("distance", "function.offset", "Offset", "").at_least(-1_000_000.0).at_most(1_000_000.0),
        e("distance", "function.polygon[].r", "Polygon point, R", "").at_least(-1_000_000.0).at_most(1_000_000.0),
        e("distance", "function.polygon[].x", "Polygon point, X", "").at_least(-1_000_000.0).at_most(1_000_000.0),
        e("distance", "function.resistiveReach", "Resistive reach", "").at_least(0.000_001).at_most(1_000_000.0),
        e("distance", "function.mtaDeg", "Maximum torque angle", "deg").at_least(1.0).at_most(90.0).usual(60.0, 90.0),
        e("distance", "function.comparatorAngleDeg", "Comparator limit angle", "deg").at_least(1.0).at_most(179.0).usual(60.0, 120.0),
        e("distance", "function.blinders.resistiveReach", "Blinder reach", "").at_least(0.000_001).at_most(1_000_000.0),
        e("distance", "function.blinders.angleDeg", "Blinder angle", "deg").at_least(1.0).at_most(90.0),
        e("distance", "function.loadEncroachment.reach", "Load impedance reach", "").at_least(0.000_001).at_most(1_000_000.0),
        e("distance", "function.loadEncroachment.positiveAngleDeg", "Positive load angle", "deg").positive().at_most(90.0),
        e("distance", "function.loadEncroachment.negativeAngleDeg", "Negative load angle", "deg").at_least(-90.0).at_most(0.0),
        e("distance", "function.loadEncroachment.resistiveReach", "Load resistive reach", "").at_least(0.000_001).at_most(1_000_000.0),
        e("distance", "function.loadEncroachment.angleDeg", "Load angle", "deg").positive().at_most(90.0),
        e("overcurrent", "function.pickup", "Pickup", "").positive().at_most(1_000_000.0),
        e("voltageRestrained", "function.pickup", "Pickup at full voltage", "").positive().at_most(1_000_000.0),
        e("voltageRestrained", "function.fullRestraintVoltage", "Full restraint voltage", "").at_least(0.001).at_most(10_000_000.0),
        e("voltageRestrained", "function.restraint.points[].voltagePu", "Voltage", "pu").non_negative().at_most(1.5),
        e("voltageRestrained", "function.restraint.points[].multiple", "Pickup multiplier", "").positive().at_most(1.0),
        e("voltageControlled", "function.pickup", "Pickup", "").positive().at_most(1_000_000.0),
        e("voltageControlled", "function.controlVoltage", "Control voltage", "").at_least(0.001).at_most(10_000_000.0),
        e("", "deltaCtConversion.factor", "Delta CT conversion factor", "").at_least(0.001).at_most(1000.0).usual(0.5, 2.0),
        e("", "deltaCtConversion.angleDeg", "Delta CT conversion angle", "deg").at_least(-180.0).at_most(180.0),
        // Hard ranges of architecture 19.3, item 9: every field of a time
        // curve and of the tolerances has an upper bound far outside any
        // relay, and the exponent a lower one, so that the operating time
        // of every curve that is accepted is a finite number at every
        // current above pickup. That `definiteTimeS` of an `i2t` curve is
        // greater than 0 is a rule between fields (item 4).
        e("", "function.curve.timeDial", "Time dial", "").non_negative().at_most(10_000.0),
        e("", "function.curve.definiteTimeS", "Time delay", "s").non_negative().at_most(1_000_000.0),
        e("", "function.curve.referenceMultiple", "Reference multiple", "x").positive().at_most(1000.0),
        e("", "function.curve.equation.a", "Curve constant a", "s").positive().at_most(100_000.0),
        e("", "function.curve.equation.b", "Curve constant b", "s").non_negative().at_most(100_000.0),
        e("", "function.curve.equation.p", "Curve exponent p", "").at_least(0.001).at_most(100.0),
        e("", "function.curve.points[].timeS", "Operating time", "s").positive().at_most(1_000_000.0),
        e("", "function.curve.points[].multiple", "Multiple of pickup", "x").above(1.0).at_most(1000.0),
        e("", "function.curve.pointsLower[].timeS", "Fastest operating time", "s").positive().at_most(1_000_000.0),
        e("", "function.curve.pointsLower[].multiple", "Multiple of pickup", "x").above(1.0).at_most(1000.0),
        e("", "simulations[].maxMvar", "Simulated highest Reactive Power", "Mvar").non_negative().at_most(100_000.0),
        e("", "simulations[].coincidentKv", "Simulated coincident voltage", "kV").at_least(0.001).at_most(10_000.0),
        e("", "simulations[].initialMw", "Real Power before field forcing", "MW").non_negative().at_most(100_000.0),
        e("", "pickupTolerance.minusPercent", "Pickup tolerance, minus", "%").non_negative().below(50.0),
        e("", "pickupTolerance.plusPercent", "Pickup tolerance, plus", "%").non_negative().below(50.0),
        e("", "pickupTolerance.noTripMultiple", "No-trip multiple", "x").positive().at_most(10.0).usual(0.8, 1.2),
        e("", "pickupTolerance.mustTripMultiple", "Must-trip multiple", "x").positive().at_most(10.0).usual(1.0, 1.5),
        e("", "timeTolerance.minusPercent", "Time tolerance, minus", "%").non_negative().below(50.0),
        e("", "timeTolerance.minusSeconds", "Time tolerance, minus", "s").non_negative().at_most(1_000_000.0),
        // The numbers of an override (architecture 16.4, rule 9, and 19.3,
        // item 6). The Reactive Power of the criterion may have either
        // sign; that the two components are not both 0 is a rule between
        // fields.
        e("", "elementOverride.load.criterionMw", "Criterion entered by the user, Real Power", "MW").non_negative().at_most(100_000.0),
        e("", "elementOverride.load.criterionMvar", "Criterion entered by the user, Reactive Power", "Mvar").at_least(-100_000.0).at_most(100_000.0),
        e("", "elementOverride.voltageKv", "Voltage entered by the user", "kV").at_least(0.001).at_most(10_000.0),
    ];
    // Impedance entry of two-winding transformers and of each winding pair.
    for (kind, prefix) in [
        ("transformer2W", "component.impedance"),
        ("transformer3W", "component.z12"),
        ("transformer3W", "component.z13"),
        ("transformer3W", "component.z23"),
    ] {
        // Hard ranges of architecture 19.3, item 8. The MVA base is bounded
        // on both sides and the X/R ratio from above, far outside any
        // transformer, so that every value that sections 8.4 and 8.6 form
        // from the impedance entries alone is a finite number.
        specs.push(
            n(kind, &format!("{prefix}.baseMva"), "Impedance base", "MVA")
                .at_least(0.001)
                .at_most(100_000.0),
        );
        specs.push(
            n(kind, &format!("{prefix}.entry.zPercent"), "Impedance", "%")
                .positive()
                .at_most(200.0)
                .usual(2.0, 25.0),
        );
        specs.push(
            n(kind, &format!("{prefix}.entry.xPercent"), "Reactance", "%")
                .positive()
                .at_most(200.0)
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
                .at_most(10_000.0)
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
            .at_least(0.001)
            .at_most(10_000.0),
        );
        specs.push(
            n(
                "transformer3W",
                &format!("component.{winding}.maxMva"),
                "Maximum nameplate rating",
                "MVA",
            )
            .at_least(0.000_001)
            .at_most(100_000.0),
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
            exclusion: None,
            element_override: None,
            simulations: Vec::new(),
            pickup_tolerance: None,
            time_tolerance: None,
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
