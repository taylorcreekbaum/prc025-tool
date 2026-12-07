//! Relays, trip units, their inputs and their protective elements as set.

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
    /// Installed rating plug, primary amperes. Not entered means
    /// `MissingInputs` for settings in multiples of the plug; the sensor
    /// rating is not assumed.
    pub plug_a: Option<f64>,
    /// Long-time pickup (Ir), primary amperes, for devices whose long-time
    /// element is not entered as an element. Settings in multiples of the
    /// long-time pickup use the enabled long-time element of this trip unit
    /// when there is one, otherwise this value.
    pub long_time_pickup_a: Option<f64>,
    /// True when the device has no adjustable settings. This is the only
    /// way to state Exclusion 8: every element of the device is `Excluded`.
    pub non_adjustable: bool,
    /// Elements of a trip unit have no relay inputs: `current_inputs` and
    /// `voltage_input` are ignored.
    pub elements: Vec<ProtectionElement>,
}

// ---------------------------------------------------------------------------
// Protective elements
// ---------------------------------------------------------------------------

/// One load-responsive protective element of a relay or trip unit.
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
    /// Role in a communication-assisted scheme. Read only for instantaneous
    /// overcurrent elements of the interconnection class (Options 15, 16,
    /// 18, 19); ignored elsewhere with `scheme-role-ignored` (Info).
    #[serde(default)]
    pub scheme: SchemeRole,
    /// Why the scheme role applies (required for
    /// `commSchemeSupervisorNoTripOnLoss`).
    #[serde(default)]
    pub scheme_basis: String,
    /// Override of the derived application (architecture 6).
    #[serde(default)]
    pub applied_on: AppliedOn,
    /// Why the derived application is replaced. Required for every value of
    /// `applied_on` other than `auto`; empty makes the element `Incomplete`.
    /// It is printed with the result (`application-overridden`, Info).
    #[serde(default)]
    pub applied_on_basis: String,
    /// False states that operation of the element does not trip the
    /// associated generator. Read only for elements of the unit auxiliary
    /// transformer class, where Option 13 is limited to relays whose
    /// operation trips the generator; ignored elsewhere with
    /// `trips-generator-flag-ignored` (Info).
    #[serde(default = "yes")]
    pub trips_generator: bool,
    /// Why operation does not trip the generator. Required when
    /// `trips_generator` is false; otherwise the element is `Incomplete`.
    #[serde(default)]
    pub trips_generator_basis: String,
    /// A non-empty justification states that the element is not
    /// load-responsive (for example a differential or a ground element
    /// entered by mistake). With `not_load_responsive_reference` the element
    /// is `NotApplicable`, reason `not-load-responsive`; the claim is not
    /// verified by the tool, is printed and raises
    /// `not-load-responsive-claimed` (Info).
    #[serde(default)]
    pub not_load_responsive: String,
    /// Evidence for that statement (settings file, instruction manual,
    /// drawing). Required with it: a statement without evidence makes the
    /// element `Incomplete`.
    #[serde(default)]
    pub not_load_responsive_reference: String,
    /// Claim of one of the Attachment 1 exclusions.
    #[serde(default)]
    pub exclusion: Option<ExclusionClaim>,
    /// Table 1 option the entity elects for this element (for example
    /// `1b`). When set it alone decides the verdict (owner decision D1). For
    /// a hybrid application the synchronous option of the pair is named.
    #[serde(default)]
    pub option_override: Option<String>,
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
    /// Acceptance of a result that Table 1 does not directly address (D6).
    #[serde(default)]
    pub acceptance: Option<Acceptance>,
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
    /// into the load direction) and is `NotApplicable` only when it cannot
    /// operate anywhere on the load ray (architecture 12.1).
    TowardGeneration,
    /// Unit auxiliary transformer class only: looks into the transformer,
    /// toward the auxiliary load.
    TowardAuxiliaryLoad,
}

/// Role of an overcurrent element of kind 50 (instantaneous or
/// definite-time, directional or not) in a communication-assisted scheme
/// (Options 15, 16, 18, 19; architecture 9.3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SchemeRole {
    /// The element trips by itself.
    #[default]
    Standalone,
    /// Supervisory element of a current-based communication-assisted scheme
    /// that can trip for loss of communications: covered by Table 1.
    CommSchemeSupervisorTripsOnLoss,
    /// Supervisory element of a scheme that cannot trip for loss of
    /// communications: outside the Table 1 rows. `NotApplicable`, reason
    /// `comm-supervisor-no-trip-on-loss`; `scheme_basis` is required.
    CommSchemeSupervisorNoTripOnLoss,
}

/// Override of the application derived from the diagram.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppliedOn {
    /// Derived from the relay location. Default.
    #[default]
    Auto,
    /// Generating unit or aggregation Element (Options 1 to 6). Accepted
    /// only for a generator-side location.
    GeneratingUnit,
    /// Generator side of the GSU (Options 7 to 12). Accepted only for a
    /// generator-side location.
    Gsu,
    /// Accepted only where the derived class is already interconnection.
    Interconnection,
    /// Accepted only where the derived class is already unit auxiliary
    /// transformer.
    Uat,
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

/// Claim of an Attachment 1 exclusion (architecture 15).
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
    /// while that element is enabled and its status is `Compliant`
    /// (architecture 15); that this element is employed to supervise it
    /// rests on `justification`.
    #[serde(default)]
    pub supervised_element: Option<String>,
}

/// Acceptance by the entity of a result that Table 1 does not directly
/// address (owner decision D6). It takes effect only when all four text
/// fields are filled in and `covers` names every beyond-Table-1 reason
/// currently reported for the element.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Acceptance {
    /// Person who accepts the result.
    pub accepted_by: String,
    /// ISO `YYYY-MM-DD`.
    pub date: String,
    /// Why the calculated result is an adequate basis.
    pub justification: String,
    /// The entity's analysis or simulation that supports it.
    pub reference: String,
    /// Codes of the beyond-Table-1 reasons the acceptance was given for
    /// (architecture 16.3; the codes of `catalog().beyondTable1`). A reason
    /// that appears later is not covered. An entry that is not such a code
    /// covers nothing and raises `acceptance-code-unknown`.
    pub covers: Vec<String>,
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
    /// (for example 1.05 and 1.20).
    #[serde(rename_all = "camelCase")]
    Band {
        #[serde(default)]
        no_trip_multiple: Option<f64>,
        #[serde(default)]
        must_trip_multiple: Option<f64>,
    },
}

/// Manufacturer tolerance of the operating time, on the fast side. The
/// shortest operating time is
/// `t * (1 - minus_percent / 100) - minus_seconds`. Both terms are required
/// wherever the tolerance is read (Option 5b, Exclusions 6 and 7): a term
/// that is not entered is a missing input and is never read as zero; 0 is
/// a valid entry for a term the manufacturer does not state (architecture
/// 14.2).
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
/// (architecture 12).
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
    /// axis, 0 < angle <= 90.
    pub mta_deg: Option<f64>,
    /// Lens only: comparator limit angle in degrees. 90 gives the circle,
    /// less than 90 a lens, more than 90 a tomato. The element operates for
    /// Z where the angle between (Z_forward - Z) and (Z - Z_reverse) is
    /// smaller than this value.
    pub comparator_angle_deg: Option<f64>,
    /// Polygon only: corners of the operating characteristic in order, in
    /// `unit`, closed automatically.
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
/// load region. Lengths are in the unit of the distance element.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum LoadEncroachment {
    /// Load region: |Z| > `reach` and `negative_angle_deg` <= angle(Z) <=
    /// `positive_angle_deg`.
    #[serde(rename_all = "camelCase")]
    ImpedanceArc {
        #[serde(default)]
        reach: Option<f64>,
        /// Upper angle limit, degrees from +R (positive).
        #[serde(default)]
        positive_angle_deg: Option<f64>,
        /// Lower angle limit, degrees from +R (zero or negative).
        #[serde(default)]
        negative_angle_deg: Option<f64>,
    },
    /// Load region: R > `resistive_reach` and |angle(Z)| <= `angle_deg`.
    #[serde(rename_all = "camelCase")]
    ResistiveReach {
        #[serde(default)]
        resistive_reach: Option<f64>,
        #[serde(default)]
        angle_deg: Option<f64>,
    },
}

/// A pair of parallel straight blinders, symmetrical about the origin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Blinders {
    /// Distance of each blinder from the origin, measured as `measure`
    /// says, in the unit of the distance element.
    pub resistive_reach: Option<f64>,
    /// Inclination of the blinders, degrees from the +R axis.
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
    /// `i2t`: operating time in seconds at `reference_multiple`.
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
    /// edge of the tolerance band), read by the same rules. When empty,
    /// `time_tolerance` of the element is applied to `points`.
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
    /// fallback: when not entered, the comparison at the option's voltage is
    /// `MissingInputs`.
    pub full_restraint_voltage: Option<f64>,
    /// Unit of `full_restraint_voltage`. No default: a line-to-neutral value
    /// read as line-to-line is sqrt(3) too low. Not entered is a missing
    /// input wherever the voltage is used.
    pub voltage_unit: Option<VoltageUnit>,
    /// Pickup multiplier versus voltage. `None` means not entered: the
    /// comparison at the option's voltage is then `MissingInputs`.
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
/// the step voltage the lower multiple applies.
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
    /// and 6 test the control voltage only.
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
