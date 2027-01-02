//! Relays, trip units, their inputs and their protective elements as set,
//! with what the user determines for an element in place of the tool
//! ([`ElementOverride`]).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::equipment::{CtConnection, SimulationResult, VtConnection};

// ---------------------------------------------------------------------------
// Relay and trip unit
// ---------------------------------------------------------------------------

/// A protective relay: identification, inputs as programmed, and elements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Relay {
    /// Documentation only.
    pub manufacturer: String,
    /// Documentation only.
    pub model: String,
    /// Id of the relay preset the entry forms were taken from (see
    /// `catalog().presets`), or empty. A preset is a convenience and is
    /// labelled "verify against the instruction manual"; the engine reads
    /// only the values stored on the relay and its elements.
    pub preset: String,
    /// Functional entity or company responsible for the relay.
    /// Documentation only.
    pub responsible_entity: String,
    /// Settings document (setting sheet, calculation) the values were taken
    /// from. Documentation only; printed as Measure M1 evidence.
    pub settings_reference: String,
    /// Settings file read from the relay, with its name. Documentation only.
    pub settings_file: String,
    /// Revision of the settings. Documentation only.
    pub settings_revision: String,
    /// Date the settings were applied or last verified as left, ISO
    /// `YYYY-MM-DD`. Documentation only.
    pub settings_date: String,
    /// Analog inputs of the relay with the ratios programmed for each. The
    /// id of an input is the name of the relay's signal port; the CTs or
    /// VTs wired to that port feed the input.
    pub inputs: Vec<RelayInput>,
    /// Base power for per-unit and percent settings, MVA.
    pub base_mva: Option<f64>,
    /// Base voltage for per-unit and percent settings, line-to-line kV
    /// (primary).
    pub base_kv: Option<f64>,
    /// Base current for per-unit and percent current settings, primary
    /// amperes. When entered it takes precedence over the current derived
    /// from `base_mva` and `base_kv`.
    pub base_current_a: Option<f64>,
    pub elements: Vec<ProtectionElement>,
}

impl Default for Relay {
    /// One current input `i` and one voltage input `v`, no elements.
    fn default() -> Self {
        Self {
            manufacturer: String::new(),
            model: String::new(),
            preset: String::new(),
            responsible_entity: String::new(),
            settings_reference: String::new(),
            settings_file: String::new(),
            settings_revision: String::new(),
            settings_date: String::new(),
            inputs: vec![
                RelayInput {
                    id: "i".to_string(),
                    label: "I".to_string(),
                    config: InputConfig::Current(CurrentInputConfig::default()),
                },
                RelayInput {
                    id: "v".to_string(),
                    label: "V".to_string(),
                    config: InputConfig::Voltage(VoltageInputConfig::default()),
                },
            ],
            base_mva: None,
            base_kv: None,
            base_current_a: None,
            elements: Vec::new(),
        }
    }
}

/// One three-phase analog input of a relay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RelayInput {
    /// Port name on the relay symbol; unique within the relay, made of
    /// letters, digits, `-` and `_`.
    pub id: String,
    /// Name of the input in the relay (e.g. `IW1`, `VY`).
    #[serde(default)]
    pub label: String,
    pub config: InputConfig,
}

/// What an input measures, with the values programmed in the relay for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum InputConfig {
    Current(CurrentInputConfig),
    Voltage(VoltageInputConfig),
}

/// Values programmed in the relay for a current input.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CurrentInputConfig {
    /// Programmed CT primary, amperes. A relay that takes a single ratio
    /// (`CTR = 5000`) is entered as primary 5000 and secondary 1.
    pub ct_primary_a: Option<f64>,
    /// Programmed CT secondary, amperes.
    pub ct_secondary_a: Option<f64>,
    /// CT connection as programmed in the relay, when the relay has such a
    /// setting. `None` means the relay has no such setting.
    pub ct_connection: Option<CtConnection>,
    /// Rated current of the input hardware, amperes (1 or 5). Settings in
    /// multiples of the CT rating refer to it; when it is not entered they
    /// refer to the programmed CT secondary. Enter it whenever the
    /// programmed CT is entered as a single ratio (secondary 1) on a 5 A
    /// input.
    pub rated_current_a: Option<f64>,
    /// Nominal current setting of the relay for this input (for example
    /// generator rated current in secondary amperes), amperes secondary.
    /// Used by settings in multiples of nominal current.
    pub nominal_current_a: Option<f64>,
}

/// Values programmed in the relay for a voltage input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct VoltageInputConfig {
    /// Programmed VT ratio, primary / secondary (for example 200).
    pub vt_ratio: Option<f64>,
    /// VT connection as programmed in the relay, when the relay has such a
    /// setting.
    pub vt_connection: Option<VtConnection>,
    /// Nominal voltage setting of the relay, in the form given by
    /// `nominal_voltage_form` and `nominal_voltage_basis`. Used by voltage
    /// settings in per unit or percent of nominal.
    pub nominal_voltage: Option<f64>,
    pub nominal_voltage_form: NominalVoltageForm,
    /// Whether `nominal_voltage` is a line-to-line or a line-to-neutral
    /// value. No default: the two differ by sqrt(3), so a setting in per
    /// unit or percent of nominal is a missing input until it is entered.
    pub nominal_voltage_basis: Option<VoltageBasisKind>,
}

impl Default for VoltageInputConfig {
    fn default() -> Self {
        Self {
            vt_ratio: None,
            vt_connection: None,
            nominal_voltage: None,
            nominal_voltage_form: NominalVoltageForm::SecondaryVolts,
            nominal_voltage_basis: None,
        }
    }
}

/// Unit of a relay's nominal voltage setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NominalVoltageForm {
    /// Volts at the relay terminals.
    SecondaryVolts,
    /// Primary kV; converted to relay volts with the programmed VT ratio.
    PrimaryKv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VoltageBasisKind {
    LineToLine,
    LineToNeutral,
}

/// Integral trip unit of a low-voltage breaker. Its elements are evaluated
/// like relay elements at the breaker's location. A trip unit has no
/// programmed ratio: sensor and plug are physical parts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TripUnit {
    /// Documentation only.
    pub manufacturer: String,
    /// Documentation only.
    pub model: String,
    /// Documentation only; printed as Measure M1 evidence.
    pub settings_reference: String,
    /// Date the settings were applied or last verified, ISO `YYYY-MM-DD`.
    /// Documentation only.
    pub settings_date: String,
    /// Installed current sensor rating, primary amperes.
    pub sensor_a: Option<f64>,
    /// Installed rating plug, primary amperes. Not entered is a missing
    /// input for settings in multiples of the plug; the sensor rating is
    /// not assumed.
    pub plug_a: Option<f64>,
    /// Long-time pickup (Ir), primary amperes, for devices whose long-time
    /// element is not entered as an element. Settings in multiples of the
    /// long-time pickup use the enabled long-time element of this trip unit
    /// when there is one, otherwise this value.
    pub long_time_pickup_a: Option<f64>,
    /// True when the device has no adjustable settings. This is the only
    /// way to state Exclusion 8: every element of the device is `Excluded`
    /// and the statement is an entry of the basis record (architecture 15).
    pub non_adjustable: bool,
    /// Elements of a trip unit have no relay inputs: `current_inputs` and
    /// `voltage_input` are ignored.
    pub elements: Vec<ProtectionElement>,
}

// ---------------------------------------------------------------------------
// Protective elements
// ---------------------------------------------------------------------------

/// One load-responsive protective element of a relay or trip unit.
///
/// The element carries its settings and what it measures. Where it is
/// applied, which rows of Table 1 it falls under and which generation it
/// carries are derived from the diagram. The user replaces any of
/// these, or takes the element out of the study, with `element_override`
/// and its reason; no other field of the element states an application, a
/// scheme or an exemption.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProtectionElement {
    /// Unique across the project.
    pub id: String,
    /// Name of the element in the relay (e.g. `21P1`, `51V`).
    #[serde(default)]
    pub label: String,
    /// False: the element is listed in the result but not evaluated.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Setting group the values were read from. Documentation only: every
    /// enabled element is evaluated whatever its group.
    #[serde(default)]
    pub setting_group: String,
    pub function: ElementFunction,
    /// Ids of the relay's current inputs this element measures. One id is
    /// the usual case. Several ids state that the relay sums those inputs
    /// for this element (a line or transformer relay fed from the CTs of
    /// two breakers, each on its own input with its own programmed ratio):
    /// the cut is made by the CTs of all of them and the first id is the
    /// reference input for settings in secondary amperes (architecture 5.1,
    /// 11.4). Empty on a relay with exactly one current input means that
    /// input; otherwise the element is `Incomplete`. Ids must be distinct.
    #[serde(default)]
    pub current_inputs: Vec<String>,
    /// Id of the relay's voltage input this element measures, with the same
    /// rule. Needed by distance, voltage-restrained and voltage-controlled
    /// elements and by voltage settings.
    #[serde(default)]
    pub voltage_input: Option<String>,
    #[serde(default)]
    pub direction: Direction,
    /// Claim of one of the Attachment 1 exclusions. `None`: no claim.
    #[serde(default)]
    pub exclusion: Option<ExclusionClaim>,
    /// What the user determines for this element in place of the tool:
    /// another calculation, the statement that the element is not subject
    /// to PRC-025, or an evaluation made outside the tool (architecture
    /// 16.4). `None` (`null` in the file) when nothing is determined by the
    /// user. Field paths name its fields also while it is `None`
    /// (`elementOverride.unitsBehind`).
    #[serde(default)]
    pub element_override: Option<ElementOverride>,
    /// Simulation results for the generation seen by this element at the
    /// relay location (Options 1c, 2c, 7c, 8c, 9c, 14b, 15b, 16b; D7).
    #[serde(default)]
    pub simulations: Vec<SimulationResult>,
    /// Manufacturer tolerance of the pickup. Needed by Option 5b and the
    /// checks of Exclusions 6 and 7; not applied to the other options, which
    /// compare the setting itself.
    #[serde(default)]
    pub pickup_tolerance: Option<PickupTolerance>,
    /// Manufacturer tolerance of the operating time. Needed by Option 5b
    /// and the checks of Exclusions 6 and 7.
    #[serde(default)]
    pub time_tolerance: Option<TimeTolerance>,
    /// Conversion of the settings of a distance, 51V-R or 51V-C element fed
    /// from delta-connected CTs (architecture 11.2). Required there; not
    /// read for other elements or on wye CTs.
    #[serde(default)]
    pub delta_ct_conversion: Option<DeltaCtConversion>,
    /// Documentation only.
    #[serde(default)]
    pub notes: String,
}

fn yes() -> bool {
    true
}

/// How the settings of an element fed from delta-connected CTs relate to
/// primary quantities under balanced conditions. The tool does not derive
/// this from the relay type: it depends on how the relay forms its
/// measuring loops and is taken from the instruction manual.
///
/// Distance element: the characteristic in relay ohms is multiplied by
/// `factor`, turned by `angle_deg` (counter-clockwise) and then converted
/// with the installed ratios, `Z_pri = factor x Z_sec x VTR / CTR`. A
/// relay that measures a delta current against a line-to-neutral voltage
/// has `factor = sqrt(3)` and an angle of +30 or -30 degrees; one that
/// measures a delta current against the matching line-to-line voltage has
/// `factor = 1` and angle 0.
///
/// 51V-R and 51V-C element: `I_pri = factor x I_sec x CTR`; `factor` is
/// `1/sqrt(3)` for a relay whose pickup is set in amperes of delta
/// current. `angle_deg` is not read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DeltaCtConversion {
    /// Greater than 0. No default.
    pub factor: Option<f64>,
    /// Degrees, -180 to 180; 0 is a valid entry. Required for a distance
    /// element.
    pub angle_deg: Option<f64>,
    /// Instruction manual or calculation the values were taken from.
    /// Required.
    pub reference: String,
}

/// Forward direction of an element.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Direction {
    /// Overcurrent: operates for current in either direction. Distance:
    /// the orientation of the characteristic is not stated; it is tested as
    /// entered and turned by 180 degrees, and the larger reach along the
    /// load ray decides (architecture 12.1).
    #[default]
    NonDirectional,
    /// Looks from the relay toward the Transmission system.
    TowardTransmission,
    /// Looks from the relay toward the generating units. An overcurrent
    /// element is outside the standard: `NotApplicable`, reason
    /// `directional-toward-generation`. A distance element is tested with
    /// its characteristic turned by 180 degrees (a reverse offset reaches
    /// into the load direction) and is `NotApplicable` only when the
    /// turned operating region, its boundary included, has no point with
    /// R > 0 and X >= 0 (architecture 12.1).
    TowardGeneration,
    /// Unit auxiliary transformer class only: looks into the transformer,
    /// toward the auxiliary load.
    TowardAuxiliaryLoad,
}

/// The eight exclusions of Attachment 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ExclusionId {
    /// In service only during start up.
    E1,
    /// Armed only when the generator is disconnected from the system.
    E2,
    /// Phase fault detector supervising a compliant distance element.
    E3,
    /// Enabled only when other protection elements fail.
    E4,
    /// Used only for Remedial Action Schemes.
    E5,
    /// Generator overload protection coordinated with the short time
    /// capability (7 s at 218 %, no operation below 115 %).
    E6,
    /// Overload protection that leaves an operator 15 minutes or more.
    E7,
    /// Low-voltage protection devices without adjustable settings. Not
    /// claimable here: stated by [`TripUnit::non_adjustable`].
    E8,
}

/// Claim of an Attachment 1 exclusion (architecture 15). The engine checks
/// what the model lets it check; for the rest the claim is reported as
/// "claimed, not verified by the tool". Every claim is an entry of the
/// basis record (`exclusion:<elementId>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExclusionClaim {
    pub exclusion: ExclusionId,
    /// Why the exclusion applies. Required for every exclusion.
    #[serde(default)]
    pub justification: String,
    /// Document that supports the claim (logic diagram, setting sheet,
    /// scheme description). Required for the exclusions the engine cannot
    /// check (1, 2, 4, 5).
    #[serde(default)]
    pub evidence_reference: String,
    /// Exclusion 3: id of the distance element this fault detector
    /// supervises. It must name another element that is a distance element
    /// and is fed from the same current transformers as this one
    /// (`supervised-element-invalid` otherwise). The exclusion holds only
    /// while that element is enabled and its status is `Compliant`, by the
    /// tool or by an override (architecture 15); that this element is
    /// employed to supervise it rests on `justification`.
    #[serde(default)]
    pub supervised_element: Option<String>,
}

// ---------------------------------------------------------------------------
// The user's determination
// ---------------------------------------------------------------------------

/// What the user determines for one element in place of the tool
/// (architecture 16.4). Whatever the tool determines, the user can
/// replace, with a reason.
///
/// Which fields belong to which kind: `application`, `option`,
/// `units_behind`, `load` and `voltage_kv` to `calculation`;
/// `statement_type` to `notSubject`; the four texts to every kind. A field
/// is *entered* when it is not `None`; `load` is entered when the object is
/// present, also with a component that is not entered. A field that does
/// not belong to the kind and is entered raises `override-invalid` (Error):
/// no entered value is ignored silently. A text is empty when it holds no
/// character other than white space.
///
/// A calculation in which `option` alone is entered, naming an option of
/// the cell the tool derives, is the *election* of owner decision D1: it
/// needs no reason and is not counted as an override. Every other override
/// needs `reason`, `by` and `date`; `reference` is required for the kinds
/// `notSubject` and `ownEvaluation` and whenever `load` or `voltage_kv` is
/// entered. A required text that is empty is a missing input and makes the
/// element `Incomplete`.
///
/// `kind` has no default: an override that is present always states what
/// it is, and a file that holds an override without it does not load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ElementOverride {
    /// What the user determines.
    pub kind: OverrideKind,
    /// Kind `calculation`: the rows of Table 1 to use. Any of the nine
    /// applications; with it the location no longer decides the status.
    #[serde(default)]
    pub application: Option<Application>,
    /// Kind `calculation`: the Table 1 option that decides, for example
    /// `1b`. Under a hybrid application the synchronous option of the pair.
    /// It must be an option of the family of the element and of the
    /// application in effect.
    #[serde(default)]
    pub option: Option<String>,
    /// Kind `calculation`: the generating units of the criterion, node ids
    /// of `syncGenerator` and `asyncResource` symbols. At least one, none
    /// twice. Excludes `load`.
    #[serde(default)]
    pub units_behind: Option<Vec<String>>,
    /// Kind `calculation`: the criterion, entered. Requires `option`;
    /// excludes `units_behind`.
    #[serde(default)]
    pub load: Option<EnteredLoad>,
    /// Kind `calculation`: the voltage of the option, entered, line-to-line
    /// kV, above 0. Used as it is: no per-unit factor, ratio or tap is
    /// applied to it. Requires `option`.
    #[serde(default)]
    pub voltage_kv: Option<f64>,
    /// Kind `notSubject`: which of the four statements the standard knows
    /// is made. `None`: another reason, given in `reason`.
    #[serde(default)]
    pub statement_type: Option<StatementType>,
    /// Why. The tool requires the reason and does not judge it.
    #[serde(default)]
    pub reason: String,
    /// The evidence: the document the determination rests on.
    #[serde(default)]
    pub reference: String,
    /// Who made the determination.
    #[serde(default)]
    pub by: String,
    /// When, ISO date `YYYY-MM-DD`.
    #[serde(default)]
    pub date: String,
}

/// The three kinds of an [`ElementOverride`] (architecture 16.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OverrideKind {
    /// Another calculation: the application, the option that decides, the
    /// generating units of the criterion or the criterion itself, the
    /// voltage. The status is that of the procedure with the override; a
    /// verdict reads "Compliant (override)" or "Non-compliant (override)".
    Calculation,
    /// The element is not subject to PRC-025: `NotApplicable`,
    /// `not-subject-by-statement`. The statement is accepted on any element
    /// and is never verified; the result shows what the tool determines
    /// without it.
    NotSubject,
    /// An evaluation made outside the tool, admissible where the tool gives
    /// no verdict of its own (`NotSupported` or `Incomplete` without the
    /// override): `EntityEvaluated`, `own-evaluation`. Never `Compliant`.
    OwnEvaluation,
}

/// Table 1 application of an element (architecture 6): the rows of Table 1
/// it falls under. Derived from the location of the CTs, or selected by the
/// user in [`ElementOverride::application`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Application {
    /// Synchronous generating unit (Options 1 to 3).
    SyncGenerator,
    /// Asynchronous generating unit or aggregation Element (Options 4 to 6).
    AsyncGenerator,
    /// Generator side of the GSU, synchronous (Options 7 to 9).
    GsuSync,
    /// Generator side of the GSU, asynchronous only (Options 10 to 12).
    GsuAsync,
    /// Generator side of the GSU, both types (hybrid rule).
    GsuHybrid,
    /// Unit auxiliary transformer (Option 13).
    Uat,
    /// High side of the GSU or remote end of the line, synchronous
    /// (Options 14 to 16).
    InterconnectionSync,
    /// The same, asynchronous only (Options 17 to 19).
    InterconnectionAsync,
    /// The same, both types (hybrid rule).
    InterconnectionHybrid,
}

/// The criterion `S_c` of an option as the user enters it
/// ([`ElementOverride::load`]): `S_c = criterion_mw + j criterion_mvar`,
/// with the 115 %, 130 % or 150 % of the Table 1 row included. It is used
/// in every configuration and no factor of Table 1 is applied to it. A
/// component that is not entered is a missing input and is never read as
/// 0; the two are not both 0.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct EnteredLoad {
    /// Real Power of the criterion, MW, not below 0.
    pub criterion_mw: Option<f64>,
    /// Reactive Power of the criterion, Mvar, of either sign.
    pub criterion_mvar: Option<f64>,
}

/// The four statements the standard knows by which an element is not
/// subject to PRC-025 ([`ElementOverride::statement_type`]). The tool makes
/// no admissibility check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StatementType {
    /// The element is not load-responsive (Requirement R1 applies to
    /// load-responsive protective relays).
    NotLoadResponsive,
    /// The relay is on a Transmission line that is not used exclusively to
    /// export energy from the plant: it is subject to PRC-023
    /// (Applicability 4.2 and Figure 3). Self-check
    /// `statement-on-only-path` (Warning) when the element is the only
    /// connection of generating units to the Transmission system.
    TransmissionLine,
    /// A unit auxiliary transformer relay whose operation does not trip the
    /// generator (Option 13 is limited to relays whose operation does).
    DoesNotTripGenerator,
    /// The supervisory element of a communication-assisted scheme that
    /// cannot trip for loss of communications (Options 15, 16, 18 and 19
    /// name the supervisory element of a scheme that can).
    SchemeCannotTripOnLossOfComms,
}

/// Manufacturer pickup tolerance (architecture 14.2).
///
/// The value on the low side (`minus_percent`, `no_trip_multiple`) decides
/// Option 5b and the checks of Exclusions 6 and 7. It has no default: while
/// it is not entered those tests have a missing input, and it is never read
/// as "no tolerance". An entered 0 (`percent`) or 1 (`band`) states that
/// the element has no tolerance on the low side. The value on the high side
/// (`plus_percent`, `must_trip_multiple`) is read only by the upper
/// tolerance series of the time-current plot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum PickupTolerance {
    /// Symmetric or asymmetric percentage of the setting. The lowest
    /// current at which the element can pick up is
    /// `setting * (1 - minus_percent / 100)`.
    #[serde(rename_all = "camelCase")]
    Percent {
        #[serde(default)]
        minus_percent: Option<f64>,
        #[serde(default)]
        plus_percent: Option<f64>,
    },
    /// Band stated as multiples of the setting, as on trip units: no trip
    /// below `no_trip_multiple`, certain trip above `must_trip_multiple`
    /// (for example 1.05 and 1.20). The lowest current at which the
    /// element can pick up is `setting * no_trip_multiple`. With a
    /// `no_trip_multiple` of 1 or less the curve moves down with the
    /// pickup, as with a percentage. With a `no_trip_multiple` above 1
    /// the element operates only above that current, and
    /// `curve_multiples_of` says what the multiples of the published time
    /// curve are counted from (architecture 14.2).
    #[serde(rename_all = "camelCase")]
    Band {
        #[serde(default)]
        no_trip_multiple: Option<f64>,
        #[serde(default)]
        must_trip_multiple: Option<f64>,
        /// What the published time curve is drawn against where the band
        /// lies above the setting (`no_trip_multiple` above 1): multiples
        /// of the setting, or multiples of the current at which the unit
        /// picks up. It depends on the manufacturer and has no default
        /// (architecture 14.2, 19.3 item 3 and 22.3): where a time is read
        /// from the curve of such an element and the entry is not made,
        /// it is a missing input at `pickupTolerance.curveMultiplesOf`.
        /// It is not read where the band does not lie above the setting,
        /// nor for an element whose operating time does not depend on the
        /// current.
        #[serde(default)]
        curve_multiples_of: Option<CurveMultiplesOf>,
    },
}

/// What the multiples of a published time curve are counted from, for an
/// element whose pickup band lies above its setting (architecture 14.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CurveMultiplesOf {
    /// The curve is drawn against multiples of the setting: at the
    /// current `M x setting` the element operates in the time the curve
    /// gives at `M`.
    Setting,
    /// The curve is drawn against multiples of the current at which the
    /// unit picks up: the curve starts where the unit picks up, and the
    /// lowest such current, `setting x no_trip_multiple`, gives the
    /// fastest time at every current.
    PickupCurrent,
}

/// Manufacturer tolerance of the operating time, on the fast side. The
/// shortest operating time is
/// `t * (1 - minus_percent / 100) - minus_seconds`. Both terms are required
/// wherever the tolerance is read (Option 5b, Exclusions 6 and 7): a term
/// that is not entered is a missing input and is never read as zero; 0 is
/// a valid entry for a term the manufacturer does not state (architecture
/// 14.2). The tolerance is applied to the time of every curve, a time read
/// from `points_lower` of a `custom` curve included.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TimeTolerance {
    pub minus_percent: Option<f64>,
    pub minus_seconds: Option<f64>,
}

/// Element type with its settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ElementFunction {
    /// Phase distance (21).
    Distance(DistanceSettings),
    /// Phase overcurrent (50, 51, 67 when directional, trip unit L / S / I).
    Overcurrent(OvercurrentSettings),
    /// Voltage-restrained phase overcurrent (51V-R).
    VoltageRestrained(VoltageRestrainedSettings),
    /// Voltage-controlled phase overcurrent (51V-C).
    VoltageControlled(VoltageControlledSettings),
}

// ---------------------------------------------------------------------------
// Distance
// ---------------------------------------------------------------------------

/// Phase distance element settings. All impedances are in `unit`. The
/// geometry is defined in the element's own forward direction; results are
/// plotted with power flowing toward the Transmission system as +R
/// (architecture 12). The characteristic is converted to primary ohms and
/// tested there (architecture 12.1 and 12.2). Every number has the hard
/// range of architecture 19.3, item 10: a reach from 0.000001 to 1000000,
/// a signed length within the same magnitude.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DistanceSettings {
    pub shape: DistanceShape,
    /// How `reach` and `offset` are to be read.
    pub offset_form: OffsetForm,
    /// `forwardReachAndReverseOffset`: forward reach along the maximum
    /// torque angle. `diameterAndOffset`: diameter of the circle.
    /// Quadrilateral: forward reactive reach (ohms on the X axis).
    pub reach: Option<f64>,
    /// `forwardReachAndReverseOffset`: reach behind the origin along the
    /// maximum torque angle, >= 0; 0 states that the characteristic passes
    /// through the origin. `diameterAndOffset`: signed displacement of the
    /// near end of the diameter from the origin along the maximum torque
    /// angle; negative values include the origin (reverse reach = -offset,
    /// forward reach = diameter + offset), positive values give a circle
    /// that does not include the origin. Quadrilateral: reverse reactive
    /// reach, >= 0. A negative value where >= 0 is required raises
    /// `value-out-of-range` (architecture 19.3): read as entered it would
    /// take the origin out of the characteristic and shorten the tested
    /// reach. Required for the shapes `mho`, `lens` and
    /// `quadrilateral`: a reverse offset enlarges the reach along the load
    /// ray, so a value that is not entered is a missing input and is never
    /// read as 0.
    pub offset: Option<f64>,
    /// Quadrilateral only: resistive reach, the R-axis intercept of the
    /// right-hand side; the left-hand side is its mirror image through the
    /// origin. Both sides are inclined at `mta_deg`.
    pub resistive_reach: Option<f64>,
    pub unit: ImpedanceUnit,
    /// Maximum torque angle (characteristic angle), degrees from the +R
    /// axis, 1 to 90.
    pub mta_deg: Option<f64>,
    /// Lens only: comparator limit angle in degrees, 1 to 179. 90 gives
    /// the circle, less than 90 a lens, more than 90 a tomato. The element
    /// operates for Z where the angle between (Z_forward - Z) and
    /// (Z - Z_reverse) is not larger than this value: the boundary belongs
    /// to the operating region (architecture 12.1).
    pub comparator_angle_deg: Option<f64>,
    /// Polygon only: corners of the operating characteristic in order, in
    /// `unit`, closed automatically. At least three points that enclose an
    /// area; no two edges cross, touch or lie on each other (architecture
    /// 19.3, item 4).
    pub polygon: Vec<ImpedancePoint>,
    /// Load-encroachment function that blocks the element.
    pub load_encroachment: Option<LoadEncroachment>,
    /// Blinders: the element operates only between them.
    pub blinders: Option<Blinders>,
}

impl Default for DistanceSettings {
    fn default() -> Self {
        Self {
            shape: DistanceShape::Mho,
            offset_form: OffsetForm::ForwardReachAndReverseOffset,
            reach: None,
            offset: None,
            resistive_reach: None,
            unit: ImpedanceUnit::SecondaryOhms,
            mta_deg: None,
            comparator_angle_deg: None,
            polygon: Vec::new(),
            load_encroachment: None,
            blinders: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DistanceShape {
    /// Circle whose diameter lies on the maximum torque angle line.
    Mho,
    /// Lens or tomato between the same two points as the mho.
    Lens,
    /// Quadrilateral with horizontal reactance lines and inclined sides.
    Quadrilateral,
    /// Any other characteristic, entered as a closed polygon.
    Polygon,
}

/// How a relay states the size and position of a mho circle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OffsetForm {
    /// Forward reach and a non-negative reverse offset.
    ForwardReachAndReverseOffset,
    /// Circle diameter and a signed offset.
    DiameterAndOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ImpedanceUnit {
    /// Ohms at the relay terminals.
    SecondaryOhms,
    /// Primary ohms as the relay understands them, that is, through its
    /// programmed CT and VT ratios.
    PrimaryOhms,
    /// Per unit of the relay base impedance `base_kv^2 / base_mva`.
    PerUnit,
    /// Percent of the same base impedance.
    Percent,
}

/// A point in the R-X plane, in the unit of the element it belongs to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ImpedancePoint {
    pub r: f64,
    pub x: f64,
}

/// Load-encroachment function, forward (export) load region only. The
/// distance element is blocked while the measured impedance is inside the
/// load region. Lengths are in the unit of the distance element. The
/// limits of the load region do not belong to it: an impedance exactly on
/// its near boundary or on one of its angle limits is not blocked
/// (architecture 12.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum LoadEncroachment {
    /// Load region: |Z| > `reach` and `negative_angle_deg` < angle(Z) <
    /// `positive_angle_deg`.
    #[serde(rename_all = "camelCase")]
    ImpedanceArc {
        #[serde(default)]
        reach: Option<f64>,
        /// Upper angle limit, degrees from +R: above 0, at most 90.
        #[serde(default)]
        positive_angle_deg: Option<f64>,
        /// Lower angle limit, degrees from +R: -90 to 0.
        #[serde(default)]
        negative_angle_deg: Option<f64>,
    },
    /// Load region: R > `resistive_reach` and |angle(Z)| < `angle_deg`
    /// (above 0, at most 90 degrees).
    #[serde(rename_all = "camelCase")]
    ResistiveReach {
        #[serde(default)]
        resistive_reach: Option<f64>,
        #[serde(default)]
        angle_deg: Option<f64>,
    },
}

/// A pair of parallel straight blinders, symmetrical about the origin.
/// The two lines belong to the operating region (architecture 12.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Blinders {
    /// Distance of each blinder from the origin, measured as `measure`
    /// says, in the unit of the distance element.
    pub resistive_reach: Option<f64>,
    /// Inclination of the blinders, degrees from the +R axis, 1 to 90.
    pub angle_deg: Option<f64>,
    pub measure: BlinderMeasure,
}

impl Default for Blinders {
    fn default() -> Self {
        Self {
            resistive_reach: None,
            angle_deg: None,
            measure: BlinderMeasure::RAxisIntercept,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BlinderMeasure {
    /// `resistive_reach` is where the blinder crosses the R axis.
    RAxisIntercept,
    /// `resistive_reach` is the perpendicular distance from the origin.
    Perpendicular,
}

// ---------------------------------------------------------------------------
// Overcurrent
// ---------------------------------------------------------------------------

/// Phase overcurrent element settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct OvercurrentSettings {
    /// Kind of element. Directionality is stated once, by
    /// [`ProtectionElement::direction`]: a directional element is reported
    /// as 67.
    pub kind: OvercurrentKind,
    /// Pickup in `unit`.
    pub pickup: Option<f64>,
    pub unit: CurrentUnit,
    /// Operating time characteristic. Needed for the time-current plot,
    /// Option 5b and the checks of Exclusions 6 and 7; the pickup
    /// comparison of the other options does not need it.
    pub curve: Option<TimeCurve>,
}

impl Default for OvercurrentSettings {
    fn default() -> Self {
        Self {
            kind: OvercurrentKind::Time51,
            pickup: None,
            unit: CurrentUnit::SecondaryAmps,
            curve: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OvercurrentKind {
    /// Instantaneous or definite-time element (50): its operating time does
    /// not depend on the current. `curve` is absent (no intentional delay)
    /// or has the family `definiteTime`, whose `definite_time_s` is the
    /// delay.
    Instantaneous50,
    /// Inverse-time element (51): `curve` is absent or has any family other
    /// than `definiteTime`. A definite-time element is never entered as a
    /// 51: the kind and the curve state the same fact, and an entry in
    /// which they disagree raises `overcurrent-kind-contradicts-curve`
    /// (architecture 9.1).
    Time51,
    /// Long-time element of a low-voltage trip unit (L).
    TripUnitLongTime,
    /// Short-time element of a low-voltage trip unit (S).
    TripUnitShortTime,
    /// Instantaneous element of a low-voltage trip unit (I).
    TripUnitInstantaneous,
}

/// Unit of a current setting (conversion rules: architecture 11.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CurrentUnit {
    /// Amperes at the relay terminals.
    SecondaryAmps,
    /// Primary amperes as the relay understands them (through its
    /// programmed CT ratio).
    PrimaryAmps,
    /// Multiple of the CT secondary rating ("x CT", "pu of CT"): the rated
    /// current of the input, else the programmed CT secondary.
    MultipleOfCtRating,
    /// Multiple of the relay's nominal current setting.
    MultipleOfNominal,
    /// Per unit of the relay base current.
    PerUnitOfBase,
    /// Percent of the relay base current.
    PercentOfBase,
    /// Trip unit: multiple of the sensor rating.
    MultipleOfSensor,
    /// Trip unit: multiple of the rating plug.
    MultipleOfPlug,
    /// Trip unit: multiple of the long-time pickup (Ir).
    MultipleOfLongTimePickup,
}

/// Operating time characteristic (equations: architecture 14.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TimeCurve {
    pub family: CurveFamily,
    /// Time dial or time multiplier of an equation family.
    pub time_dial: Option<f64>,
    /// `definiteTime`: operating time in seconds (0 for instantaneous).
    /// `i2t`: operating time in seconds at `reference_multiple`, greater
    /// than 0: an `i2t` curve is a time curve, and a time of 0 s is
    /// refused, never read as an instantaneous element (architecture
    /// 14.1).
    pub definite_time_s: Option<f64>,
    /// `i2t`: multiple of the pickup at which `definite_time_s` is stated
    /// (for example 6).
    pub reference_multiple: Option<f64>,
    /// `parametric`: constants of `t = TD * (a / (M^p - 1) + b)`.
    pub equation: Option<CurveEquation>,
    /// `custom`: nominal operating time versus multiple of pickup, times
    /// decreasing as multiples increase. The points are all that is known
    /// of the curve and it is never read as slower than they state
    /// (architecture 14.1): between pickup and the first point the time of
    /// the first point is used (never "no operation"), above the last point
    /// the element is taken to operate without delay. The first point
    /// should therefore be at or just above pickup and the last point above
    /// the largest current of interest; `custom-curve-starts-above-pickup`
    /// and `custom-curve-too-short` say when this matters.
    pub points: Vec<CurvePoint>,
    /// `custom`: fastest operating time versus multiple of pickup (lower
    /// edge of the tolerance band), read by the same rules. The list is
    /// nowhere slower than `points` over the multiples both cover; a
    /// slower list is refused (architecture 14.1, rule 3).
    /// `time_tolerance` of the element is required beside this list and
    /// is applied to the time read from it as to every other time; a list
    /// that already states the fastest times of the relay has both terms
    /// of the tolerance entered as 0 (architecture 14.2). When empty, no
    /// fastest points are entered and the tolerance is applied to
    /// `points`.
    pub points_lower: Vec<CurvePoint>,
}

impl Default for TimeCurve {
    fn default() -> Self {
        Self {
            family: CurveFamily::DefiniteTime,
            time_dial: None,
            definite_time_s: None,
            reference_multiple: None,
            equation: None,
            points: Vec::new(),
            points_lower: Vec::new(),
        }
    }
}

/// Curve equations known to the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CurveFamily {
    DefiniteTime,
    IeeeModeratelyInverse,
    IeeeVeryInverse,
    IeeeExtremelyInverse,
    IecStandardInverse,
    IecVeryInverse,
    IecExtremelyInverse,
    IecLongTimeInverse,
    IecShortTimeInverse,
    /// SEL US curves U1 (moderately inverse) to U5 (short-time inverse).
    SelU1,
    SelU2,
    SelU3,
    SelU4,
    SelU5,
    /// GE IAC curves.
    GeIacInverse,
    GeIacVeryInverse,
    GeIacExtremelyInverse,
    GeIacShortInverse,
    /// GE ANSI curves (SR and UR families).
    GeAnsiModeratelyInverse,
    GeAnsiNormallyInverse,
    GeAnsiVeryInverse,
    GeAnsiExtremelyInverse,
    /// Constant I squared t: `t = definite_time_s * (reference_multiple / M)^2`.
    I2t,
    /// `t = TD * (a / (M^p - 1) + b)` with the constants in `equation`.
    Parametric,
    /// Points entered by the user.
    Custom,
}

/// Constants of a parametric inverse-time equation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CurveEquation {
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub p: Option<f64>,
}

/// A point of a time-current curve: a time in seconds and a multiple of the
/// base current of the curve it belongs to (the pickup for a relay curve,
/// the resource current for a capability curve).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CurvePoint {
    pub time_s: f64,
    pub multiple: f64,
}

// ---------------------------------------------------------------------------
// Voltage-dependent overcurrent
// ---------------------------------------------------------------------------

/// Unit of a voltage setting (conversion rules: architecture 11.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VoltageUnit {
    SecondaryVoltsLineToLine,
    SecondaryVoltsLineToNeutral,
    /// Primary kV as the relay understands them (through its programmed VT
    /// ratio).
    PrimaryKvLineToLine,
    /// Per unit of the relay's nominal voltage setting.
    PerUnitOfNominal,
    /// Percent of the relay's nominal voltage setting.
    PercentOfNominal,
}

/// Voltage-restrained overcurrent (51V-R) settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct VoltageRestrainedSettings {
    /// Pickup at full restraint voltage, in `unit`.
    pub pickup: Option<f64>,
    pub unit: CurrentUnit,
    /// Voltage at and above which the pickup is not reduced (1.0 on the
    /// voltage axis of the restraint characteristic), in `voltage_unit`. No
    /// fallback to a rated voltage: when not entered, the comparison at the
    /// option's voltage is not made. Under the choice `atFullVoltage` the
    /// element is then evaluated like a 51 (`restraint-data-not-entered`,
    /// Info); under `atCalculatedVoltage` the option is `missingInputs`
    /// (architecture 13.1).
    pub full_restraint_voltage: Option<f64>,
    /// Unit of `full_restraint_voltage`. No default: a line-to-neutral value
    /// read as line-to-line is sqrt(3) too low. Not entered is a missing
    /// input wherever the voltage is used.
    pub voltage_unit: Option<VoltageUnit>,
    /// Pickup multiplier versus voltage. `None` means not entered, with
    /// the same consequence as for `full_restraint_voltage`.
    pub restraint: Option<RestraintCharacteristic>,
    pub curve: Option<TimeCurve>,
}

impl Default for VoltageRestrainedSettings {
    fn default() -> Self {
        Self {
            pickup: None,
            unit: CurrentUnit::SecondaryAmps,
            full_restraint_voltage: None,
            voltage_unit: None,
            restraint: None,
            curve: None,
        }
    }
}

/// Restraint characteristic of a 51V-R element: the factor applied to the
/// pickup as a function of voltage, piecewise linear through `points` and
/// held flat outside them. Two points with the same voltage form a step; at
/// the step voltage the lower multiple applies. A single point is no
/// characteristic and is refused; a list without a point is not entered
/// (architecture 13.1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RestraintCharacteristic {
    /// At least two points, voltages not decreasing.
    pub points: Vec<RestraintPoint>,
    /// Instruction manual the characteristic was taken from. Documentation
    /// only.
    pub reference: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RestraintPoint {
    /// Voltage in per unit of the full restraint voltage.
    pub voltage_pu: f64,
    /// Pickup multiplier at that voltage, 0 < multiple <= 1.
    pub multiple: f64,
}

/// Voltage-controlled overcurrent (51V-C) settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct VoltageControlledSettings {
    /// Overcurrent pickup, in `unit`. Reported for information: Options 3
    /// and 6 test the control voltage only. Under a current option that an
    /// override elects for the element it is the tested setting
    /// (architecture 13.2).
    pub pickup: Option<f64>,
    pub unit: CurrentUnit,
    /// Voltage below which the overcurrent element is enabled, in
    /// `voltage_unit`.
    pub control_voltage: Option<f64>,
    /// Unit of `control_voltage`. No default: a line-to-neutral value read
    /// as line-to-line is sqrt(3) too low and can turn a fail into a pass.
    /// Not entered is a missing input of Options 3 and 6.
    pub voltage_unit: Option<VoltageUnit>,
    pub curve: Option<TimeCurve>,
}

impl Default for VoltageControlledSettings {
    fn default() -> Self {
        Self {
            pickup: None,
            unit: CurrentUnit::SecondaryAmps,
            control_voltage: None,
            voltage_unit: None,
            curve: None,
        }
    }
}
