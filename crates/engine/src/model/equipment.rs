//! Primary equipment: buses, sources, generating units, transformers, lines,
//! breakers and instrument transformers as installed.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::protection::{CurvePoint, TripUnit};

// ---------------------------------------------------------------------------
// Buses and sources
// ---------------------------------------------------------------------------

/// A bus: one electrical node, however many ports are used.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Bus {
    /// System nominal voltage of the bus, line-to-line kV. This is the
    /// first source of "nominal voltage" in every Table 1 voltage
    /// (architecture 8.1). It is never replaced by a transformer winding
    /// voltage.
    pub nominal_kv: Option<f64>,
    /// Drawn as a bar or as a junction dot. Display only.
    pub style: BusStyle,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BusStyle {
    #[default]
    Bar,
    Dot,
}

/// The Transmission system (an equivalent source). Every relay location is
/// derived from which side of the relay's current transformers can reach a
/// `grid` symbol.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Grid {
    /// System nominal voltage at the point of interconnection,
    /// line-to-line kV. Third source of nominal voltage, after the bus and
    /// the line (architecture 8.1).
    pub nominal_kv: Option<f64>,
}

// ---------------------------------------------------------------------------
// Generating units and other shunt equipment
// ---------------------------------------------------------------------------

/// A synchronous generating unit. Every generating unit of the project is a
/// unit of the study: none is left out of a count, and a unit is taken out
/// of service by an operating configuration only (architecture 4.1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SyncGenerator {
    /// Generator nameplate rating, MVA.
    pub nameplate_mva: Option<f64>,
    /// Rated power factor of the nameplate, 0 < pf <= 1. The "MW value
    /// derived from the generator nameplate MVA rating at rated power factor"
    /// of Table 1 is `nameplate_mva * rated_pf`.
    pub rated_pf: Option<f64>,
    /// Rated terminal voltage, line-to-line kV. Used for the rated armature
    /// current of the Exclusion 6 check and as a plausibility check of the
    /// bus voltage. It is not a Table 1 voltage.
    pub rated_kv: Option<f64>,
    /// Maximum gross Real Power capability reported to the Transmission
    /// Planner, MW. If seasonal capabilities differ, the maximum.
    pub gross_mw_reported: Option<f64>,
    /// A capability higher than the reported one that the entity elects to
    /// base settings on, MW. Must be >= `gross_mw_reported` (diagnostic
    /// `elected-below-reported`, Error). When entered it replaces the
    /// reported value as the Real Power basis and is listed in the basis
    /// record as a selection made through an input (`elected-mw`).
    pub elected_mw: Option<f64>,
    /// Where the reported capability comes from (document, submission).
    /// Documentation only; empty means the project-level reference applies.
    pub capability_reference: String,
    /// Date of that capability report, ISO `YYYY-MM-DD`. Documentation only.
    pub capability_date: String,
    /// Result of a field-forcing simulation for this unit alone, at the
    /// generator terminals (Options 1c, 2c, 7c, 8c, 9c; owner decision D7).
    pub field_forcing: Option<SimulationResult>,
}

/// Externally simulated Reactive Power and coincident voltage (owner
/// decision D7). The tool performs no dynamic simulation. A simulation
/// option is available only when `max_mvar`, `coincident_kv`, `location`,
/// `initial_mw`, `reference`, `date` and `case` are all entered and
/// `location` is the place of the relay (architecture 8.7).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SimulationResult {
    /// Highest Reactive Power achieved during field forcing at `location`,
    /// Mvar, flowing toward the Transmission system. On an element, 0 for a
    /// result simulated with the asynchronous resources alone in service;
    /// such an entry is used for no configuration with a synchronous unit
    /// in service (architecture 8.7).
    pub max_mvar: Option<f64>,
    /// Voltage at `location` coincident with `max_mvar`, line-to-line kV
    /// (primary). Per-unit values are not accepted because the standard does
    /// not fix their base.
    pub coincident_kv: Option<f64>,
    /// Where `max_mvar` and `coincident_kv` were taken in the simulation.
    /// It must be the place of the relay: the result of another place is
    /// not used (`simulation-not-usable`; architecture 8.7 gives the place
    /// required for every element, reported as
    /// `Derivation.simulation_location`).
    pub location: Option<SimulationLocation>,
    /// Real Power output modelled before field forcing, MW. Must be at least
    /// the Real Power basis of the generation it represents (the standard
    /// simulates at the maximum gross MW capability). On an element, 0 for
    /// a result simulated with the asynchronous resources alone in service
    /// (architecture 8.7).
    pub initial_mw: Option<f64>,
    /// Where the 0.85 per unit depressed voltage was applied in the
    /// simulation. Documentation only.
    pub depressed_voltage_at: Option<DepressedVoltageLocation>,
    /// Study report or file that holds the simulation.
    pub reference: String,
    /// Date of the simulation, ISO `YYYY-MM-DD`.
    pub date: String,
    /// Case and plant configuration simulated (free text). Required: an
    /// entry without it is not usable (owner decision D7).
    pub case: String,
    /// On an element: id of the operating configuration this result
    /// represents. `None` states that the result bounds every operating
    /// configuration. Ignored on a generating unit's `field_forcing`.
    pub configuration_id: Option<String>,
}

/// Location of a simulated quantity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SimulationLocation {
    /// Generator terminals / low-voltage side of the GSU (Options 1c, 2c,
    /// 7c, 8c, 9c).
    GeneratorBus,
    /// High-voltage side of the GSU (Options 14b, 15b, 16b for a relay with
    /// no line between it and a GSU).
    GsuHighSide,
    /// Remote end of the line (Options 14b, 15b, 16b for a relay with a
    /// line between it and every GSU behind it).
    RemoteEndOfLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DepressedVoltageLocation {
    GsuHighSide,
    RemoteEndOfLine,
}

/// One or more identical asynchronous resources (inverter-based or
/// induction machines) represented by one symbol: one feeder or the whole
/// plant. Like every generating unit it is a unit of the study
/// (architecture 4.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct AsyncResource {
    /// Documentation only.
    pub technology: AsyncTechnology,
    /// Nameplate MVA of one unit at rated power factor.
    pub unit_mva: Option<f64>,
    /// Number of identical units represented by this symbol, >= 1. Zero is
    /// rejected (diagnostic `value-out-of-range`, Error). The aggregate
    /// nameplate is `unit_mva * unit_count`; all of it flows through every
    /// relay that has the symbol behind it. No default: not entered is a
    /// missing input of every option that uses the resource, because a
    /// count read as 1 understates the plant.
    pub unit_count: Option<u32>,
    /// Rated power factor of the unit, 0 < pf <= 1. The criterion is taken
    /// at this power factor, overexcited (Reactive Power toward the system).
    pub rated_pf: Option<f64>,
    /// Rated terminal voltage, line-to-line kV. Plausibility check only.
    pub rated_kv: Option<f64>,
    /// Aggregate maximum complex power capability of this symbol reported
    /// to the Transmission Planner, MVA. When entered and larger than the
    /// aggregate nameplate it replaces the nameplate as the MVA basis; when
    /// smaller the nameplate is kept (information diagnostic
    /// `reported-below-nameplate`). An entered value is listed in the basis
    /// record as a selection made through an input (`reported-mva`).
    pub reported_mva: Option<f64>,
    /// Where the reported or nameplate capability comes from. Documentation
    /// only.
    pub capability_reference: String,
    /// ISO `YYYY-MM-DD`. Documentation only.
    pub capability_date: String,
    /// Resource current capability versus time for Option 5b. `None` means
    /// not entered: Option 5b is then not available. A missing curve never
    /// means a flat 1.0.
    pub capability_curve: Option<CapabilityCurve>,
}

impl Default for AsyncResource {
    fn default() -> Self {
        Self {
            technology: AsyncTechnology::SolarPv,
            unit_mva: None,
            unit_count: None,
            rated_pf: None,
            rated_kv: None,
            reported_mva: None,
            capability_reference: String::new(),
            capability_date: String::new(),
            capability_curve: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AsyncTechnology {
    WindType1,
    WindType2,
    WindType3,
    WindType4,
    SolarPv,
    BatteryStorage,
    Other,
}

/// Current capability of an asynchronous resource versus time (Option 5b,
/// Figure A; architecture 14).
///
/// Each point states the current the resource can deliver, as a multiple of
/// its current at the aggregate MVA basis and the Option 5 bus voltage, from
/// `time_s` onward. Requirements: the first point at `time_s = 0`; times
/// strictly increasing; multiples not increasing and never below 1.0 (the
/// basis is what the resource delivers continuously; a curve that falls
/// below it is `capability-curve-invalid`). The last multiple holds for
/// all longer times (continuous capability). A curve without a point is a
/// curve that is not entered: a missing input of Option 5b (architecture
/// 14.3).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CapabilityCurve {
    pub points: Vec<CurvePoint>,
    pub interpolation: CurveInterpolation,
    /// Manufacturer document the curve was taken from. Required: without it
    /// Option 5b is not available.
    pub reference: String,
}

/// How a capability curve is read between its points.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CurveInterpolation {
    /// Staircase: the multiple of a point holds until the next point's time.
    /// This never understates the capability between points. Default.
    #[default]
    Step,
    /// Straight line between points on log(time) - log(multiple) axes; the
    /// first interval, which starts at time 0, is read as a step.
    LogLog,
}

/// Static or dynamic reactive power device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ReactiveDevice {
    /// Every kind contributes `rated_mvar` in the same way. A
    /// `synchronousCondenser` is treated like the other kinds,
    /// without the 150 % that Table 1 applies to a synchronous generating
    /// unit; no diagnostic is raised, and the register entry
    /// `synchronous-condenser-as-static-device` is listed on every element
    /// that has such a device behind it (architecture 4.1, item 6).
    pub kind: ReactiveKind,
    /// Rated Reactive Power supplied to the system at nominal voltage, Mvar
    /// (positive). Devices that only absorb are entered as 0 or left out.
    pub rated_mvar: Option<f64>,
}

impl Default for ReactiveDevice {
    fn default() -> Self {
        Self {
            kind: ReactiveKind::CapacitorBank,
            rated_mvar: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReactiveKind {
    CapacitorBank,
    Svc,
    Statcom,
    SynchronousCondenser,
    Other,
}

/// Plant or auxiliary load. Never subtracted from generation and never
/// credited in a voltage calculation (owner decision D2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Load {
    /// Documentation only.
    pub mva: Option<f64>,
}

// ---------------------------------------------------------------------------
// Transformers
// ---------------------------------------------------------------------------

/// Two-winding transformer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Transformer2W {
    /// What the transformer is in the plant. `None` means not stated: every
    /// element connected to the transformer, with every transformer
    /// conducting, is `Incomplete` (diagnostic `transformer-role-missing`,
    /// architecture 4.2). There is no default role.
    pub role: Option<TransformerRole>,
    /// Maximum nameplate rating, MVA (highest cooling stage). Used by
    /// Option 13a for a unit auxiliary transformer.
    pub max_mva: Option<f64>,
    /// Rated voltage of the high-voltage winding at the nominal ratio,
    /// line-to-line kV. Port `hv` is the high-voltage side of the
    /// transformer by its name; a value lower than `lv_kv` raises
    /// `transformer-winding-order` (architecture 4.2).
    pub hv_kv: Option<f64>,
    /// Rated voltage of the low-voltage winding at the nominal ratio,
    /// line-to-line kV.
    pub lv_kv: Option<f64>,
    /// De-energised tap changer. `None` means not stated: every option whose
    /// voltage uses the ratio of this transformer is then `missingInputs`. A
    /// transformer without one is entered as `notFitted`.
    pub detc: Option<DetcEntry>,
    /// On-load tap changer. `None` means the transformer has none.
    pub ltc: Option<Ltc>,
    /// Nameplate impedance at the nominal ratio (owner decision D3).
    pub impedance: ImpedanceData,
    /// Documentation only (e.g. `YNd1`).
    pub vector_group: String,
    /// Measured loading for Option 13b (unit auxiliary transformers only).
    pub uat_measurement: Option<UatMeasurement>,
    /// Role `uat` only: node ids of the generating units (`syncGenerator`,
    /// `asyncResource`) whose auxiliaries this transformer supplies: the
    /// units that its loss takes out of service. The diagram cannot state
    /// this (a unit auxiliary transformer may be fed from the generator
    /// bus or from the high-voltage bus), so it is entered; the engine
    /// never derives it. Used only to decide whether `uatMeasurement` was
    /// taken at a high enough output (architecture 9.4): while it is empty
    /// Option 13b is `missingInputs`. Option 13a does not need it. A
    /// synchronous condenser is no generating unit and is not named here
    /// (architecture 4.2).
    pub associated_units: Vec<String>,
}

/// Role of a transformer in the plant (architecture 4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TransformerRole {
    /// Generator step-up transformer: its high-voltage terminals are where
    /// the standard places 0.85 per unit, and its high-voltage node gives
    /// the system nominal voltage of the generator-side options.
    Gsu,
    /// Unit auxiliary transformer: the loss of this transformer takes one
    /// or more generating units out of service, directly or by a transfer
    /// trip (Applicability 4.2.3 and its footnote; Options 13a, 13b). The
    /// role is listed in the basis record as a selection made through an
    /// input (`transformer-role-uat`).
    Uat,
    /// Unit or pad-mount transformer between a generating resource and the
    /// collector system, on the generator side of the GSU. Its in-service
    /// ratio is part of the ratio chain.
    Collector,
    /// A further step-up transformer on the system side of the GSU. It is
    /// part of the Elements that connect the GSU to the Transmission system:
    /// relays at or beyond it are of the interconnection class and it is not
    /// part of the ratio chain of generator-side relays.
    Interconnection,
    /// A transformer that supplies load only: its loss takes no generating
    /// unit out of service (station service of a wind or solar plant,
    /// excitation, lighting). The role is listed in the basis record as a
    /// selection made through an input (`transformer-role-other`).
    Other,
}

/// Port of the winding a tap changer acts on: `hv` or `lv` on a two-winding
/// transformer, `w1`, `w2` or `w3` on a three-winding transformer. Any other
/// combination raises `tap-winding-invalid` (Error).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WindingPort {
    Hv,
    Lv,
    W1,
    W2,
    W3,
}

/// Statement about the de-energised tap changer of a transformer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum DetcEntry {
    /// The transformer has no de-energised tap changer: the rated winding
    /// voltages are the in-service ratio.
    NotFitted,
    /// A de-energised tap changer with its in-service position.
    Fitted(Detc),
}

/// De-energised tap changer with its in-service tap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Detc {
    /// Winding the tap changer acts on.
    pub winding: WindingPort,
    /// Voltage of that winding on the in-service tap, line-to-line kV. The
    /// standard requires the actual tap in service. Not entered is a missing
    /// input; the rated voltage is not assumed.
    #[serde(default)]
    pub in_service_kv: Option<f64>,
    /// Tap position as marked on the nameplate (e.g. `3` or `C`).
    /// Documentation only.
    #[serde(default)]
    pub position_label: String,
    /// Evidence of the in-service position (test report, photograph, work
    /// order). Documentation only.
    #[serde(default)]
    pub evidence_reference: String,
    /// ISO `YYYY-MM-DD`. Documentation only.
    #[serde(default)]
    pub evidence_date: String,
}

/// On-load tap changer. The engine uses the end of the range that gives the
/// lowest voltage on the relay side of the transformer (architecture 8.3).
/// When a de-energised tap changer acts on the same winding, the range is
/// entered with that tap changer in its in-service position.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Ltc {
    /// Winding the tap changer acts on.
    pub winding: WindingPort,
    /// Lowest voltage of that winding over the tap range, line-to-line kV.
    #[serde(default)]
    pub min_kv: Option<f64>,
    /// Highest voltage of that winding over the tap range, line-to-line kV.
    #[serde(default)]
    pub max_kv: Option<f64>,
}

/// Nameplate impedance of a two-winding transformer or of one winding pair
/// of a three-winding transformer, at the nominal ratio (D3).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ImpedanceData {
    /// MVA base the percentages below are stated on. Hard range 0.001 to
    /// 100 000 MVA (architecture 19.3, item 8).
    pub base_mva: Option<f64>,
    pub entry: ImpedanceEntry,
}

/// The three accepted ways to enter a complex transformer impedance (D3).
/// Percent values are on [`ImpedanceData::base_mva`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ImpedanceEntry {
    /// Resistance and reactance. Hard ranges (architecture 19.3, item 8):
    /// `R%` 0 to 10, `X%` above 0 and at most 200.
    #[serde(rename_all = "camelCase")]
    RAndX {
        #[serde(default)]
        r_percent: Option<f64>,
        #[serde(default)]
        x_percent: Option<f64>,
    },
    /// Impedance magnitude and X/R ratio: `X = Z / sqrt(1 + 1/(X/R)^2)`,
    /// `R = X / (X/R)`. Hard ranges (architecture 19.3, item 8): `Z%` above
    /// 0 and at most 200, X/R above 0 and at most 10 000.
    #[serde(rename_all = "camelCase")]
    ZAndXOverR {
        #[serde(default)]
        z_percent: Option<f64>,
        #[serde(default)]
        x_over_r: Option<f64>,
    },
    /// Impedance magnitude only. `resistance` is a required selection with
    /// no default: while it is `None`, every option that needs the impedance
    /// is `missingInputs` and names this field. The selection is listed in
    /// the basis record (`impedance-resistance`).
    #[serde(rename_all = "camelCase")]
    ZOnly {
        #[serde(default)]
        z_percent: Option<f64>,
        #[serde(default)]
        resistance: Option<ResistanceAssumption>,
    },
}

impl Default for ImpedanceEntry {
    fn default() -> Self {
        Self::ZOnly {
            z_percent: None,
            resistance: None,
        }
    }
}

/// How the resistance is obtained when only the impedance magnitude is known.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ResistanceAssumption {
    /// Typical X/R for the transformer size: IEEE C37.010-2016 Figure 30,
    /// medium curve, with the Table 25 cooling-class multiplier applied to
    /// the MVA base (data in `spec/typical-xr.json`, architecture 8.4). The
    /// figure gives a band; reading its medium curve is a choice of the
    /// tool (register entry `typical-x-over-r-curve`). The curve is for
    /// liquid-immersed power transformers of standard impedance: for a
    /// dry-type transformer, or one built with a special impedance, the
    /// resistance is entered or `PureReactance` is selected.
    #[serde(rename_all = "camelCase")]
    TypicalXOverR {
        /// Cooling class to which the entered MVA base belongs. Required.
        #[serde(default)]
        cooling_class: Option<CoolingClass>,
    },
    /// The impedance is taken as a pure reactance (R = 0), as in the
    /// standard's worked examples. It gives the lowest calculated voltage
    /// of the choices.
    PureReactance,
}

/// Cooling class of the MVA rating used as impedance base (architecture
/// 8.4, step 1). The multiplier refers the base to the forced-oil-and-air
/// rating of the transformer, which is 1.67 times its self-cooled rating:
/// for a transformer rated 12/16/20 MVA, `12 x 1.67`, `16 x 1.25` and
/// `20 x 1.00` all give 20 MVA. The class to choose is the one to which
/// the MVA base belongs, not the cooling the transformer has in service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CoolingClass {
    /// The base is the self-cooled rating (ONAN, formerly OA): multiplier
    /// 1.67.
    Onan,
    /// The base is the first forced-cooled rating (ONAF, formerly FA), 1.25
    /// to 1.33 times the self-cooled rating: multiplier 1.33 below 16 MVA,
    /// 1.25 from 16 MVA.
    Onaf,
    /// The base is the forced-oil-and-air rating (OFAF, formerly FOA):
    /// multiplier 1.00. Also for the highest rating of a transformer with
    /// two forced-cooled stages, whatever the nameplate calls that stage (a
    /// second ONAF stage, ODAF), and for the rating of a transformer that
    /// has forced cooling only (ODAF, OFWF).
    Ofaf,
}

/// Measured unit auxiliary transformer loading (Option 13b).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct UatMeasurement {
    /// Measured current at the high-voltage terminals of the transformer
    /// with the associated generating units at their maximum gross MW
    /// capability, primary amperes.
    pub current_a: Option<f64>,
    /// Bus voltage coincident with the measurement, line-to-line kV.
    /// Documentation only.
    pub bus_kv: Option<f64>,
    /// Sum of the gross MW of the associated units
    /// (`associatedUnits` of the transformer) at the time of the
    /// measurement. Option 13b is available only when this is at least the
    /// sum of the Real Power basis of those units (`MW_b` of a synchronous
    /// unit, `MVA_b x ratedPf` of an asynchronous resource); below it the
    /// measurement is not usable (`measurement-not-usable`).
    pub generator_mw: Option<f64>,
    /// Source of the measurement (historian tag, test report).
    pub reference: String,
    /// Date of the measurement, ISO `YYYY-MM-DD`.
    pub date: String,
}

/// Three-winding transformer (owner decision D4).
///
/// As a GSU or collector transformer between a relay and the Transmission
/// system it enters the voltages by its in-service ratio and, for a
/// calculated voltage, by its complex star equivalent. The element receives
/// its verdict with the mark "extends Table 1" (register entry
/// `three-winding-star-equivalent`, architecture 8.6). As a unit auxiliary
/// transformer it is fully covered by Options 13a and 13b through winding
/// `w1`, its high-voltage winding, and is not marked.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Transformer3W {
    /// See [`Transformer2W::role`]. No default.
    pub role: Option<TransformerRole>,
    /// Winding on port `w1`: the high-voltage side of the transformer by
    /// its name. A rated voltage lower than that of `w2` or `w3` raises
    /// `transformer-winding-order` (architecture 4.2).
    pub w1: Winding,
    /// Winding on port `w2`.
    pub w2: Winding,
    /// Winding on port `w3`.
    pub w3: Winding,
    /// Impedance between windings 1 and 2, third winding open.
    pub z12: ImpedanceData,
    /// Impedance between windings 1 and 3, second winding open.
    pub z13: ImpedanceData,
    /// Impedance between windings 2 and 3, first winding open.
    pub z23: ImpedanceData,
    /// See [`Transformer2W::detc`].
    pub detc: Option<DetcEntry>,
    /// See [`Transformer2W::ltc`].
    pub ltc: Option<Ltc>,
    /// Documentation only.
    pub vector_group: String,
    /// Measured loading at winding `w1` for Option 13b (unit auxiliary
    /// transformers only).
    pub uat_measurement: Option<UatMeasurement>,
    /// See [`Transformer2W::associated_units`].
    pub associated_units: Vec<String>,
}

/// One winding of a three-winding transformer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Winding {
    /// Rated voltage at the nominal ratio, line-to-line kV.
    pub rated_kv: Option<f64>,
    /// Maximum nameplate rating of the winding, MVA. Option 13a uses the
    /// rating of `w1`.
    pub max_mva: Option<f64>,
}

// ---------------------------------------------------------------------------
// Lines and breakers
// ---------------------------------------------------------------------------

/// A series conductor with a nominal voltage and a length for the record
/// (architecture 4.3). It has no impedance: no voltage drop is calculated
/// along it. It carries no statement about its use, and every relay with
/// CTs on it is in the study. That a relay on a Transmission line is subject
/// to PRC-023 and not to PRC-025 is the user's statement on the
/// element: an [`ElementOverride`](super::ElementOverride) of kind
/// `notSubject` with the statement type `transmissionLine`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Line {
    /// Line nominal voltage, line-to-line kV. For a relay of the
    /// interconnection class this is the first source of the nominal voltage
    /// at the relay location; for generator-side relays it is the second
    /// source, after the bus (architecture 8.1).
    pub nominal_kv: Option<f64>,
    /// Line length with its unit, e.g. `12.4 mi`. Documentation only.
    pub length: String,
}

/// A breaker or switch, with an integral trip unit where it has one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Breaker {
    /// True for a device drawn open: it does not connect its two sides. One
    /// switching state of the plant is studied, the state as drawn, and no
    /// other state is evaluated (register entry `switching-state-as-drawn`,
    /// architecture 1.2 and 3.1). An element whose part behind ends at a
    /// device drawn open carries the Warning `open-device-bounds-element`;
    /// a generating unit that a device drawn open cuts off from every grid
    /// symbol raises `generating-unit-not-connected` (Error). A unit is
    /// taken out of service by an operating configuration, not by an open
    /// breaker.
    pub normally_open: bool,
    /// Integral low-voltage trip unit (L / S / I) with its settings. The
    /// breaker's current sensor plays the role of the CT: the relay location
    /// is the breaker itself.
    pub trip_unit: Option<TripUnit>,
}

// ---------------------------------------------------------------------------
// Instrument transformers (as installed)
// ---------------------------------------------------------------------------

/// Current transformer as installed. `a` and `b` are in series with the
/// power circuit; a CT with only one of them connected, or tapped across a
/// node, raises `ct-not-in-series` (Error). The one exception is a
/// neutral-side CT of a generating unit: a CT on the neutral lead, joined
/// to port `n` of the unit directly or through other CTs only. One of its
/// terminals may be left unconnected, because the neutral point is not
/// drawn. Anything other than CTs on the neutral lead raises
/// `ct-not-in-series` (architecture 5.2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Ct {
    /// Primary rating of the connected (in-service) tap, amperes.
    pub primary_a: Option<f64>,
    /// Secondary rating, amperes: 5 or 1. No default.
    pub secondary_a: Option<f64>,
    /// Primary rating of the full winding of a multi-ratio CT, amperes.
    /// Only used to detect a relay programmed with the full ratio while a
    /// lower tap is connected (`ct-programmed-equals-full-ratio`).
    pub full_ratio_primary_a: Option<f64>,
    /// Connection of the three CT secondaries. No default: with delta
    /// CTs the relay current is sqrt(3) times the wye value, so a
    /// connection that is not entered is a missing input of every element
    /// on the CT.
    pub connection: Option<CtConnection>,
    /// Where the installed ratio comes from.
    pub basis: RatioBasis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CtConnection {
    /// Relay current = line current / CT ratio.
    Wye,
    /// Relay current = sqrt(3) x line current / CT ratio (balanced load).
    Delta,
}

/// Voltage transformer as installed. The ratio is
/// `ratio_primary : ratio_secondary` in any consistent pair of numbers
/// (`200 : 1` or `24000 : 120`). It applies equally to line-to-line and
/// line-to-neutral quantities.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Vt {
    pub ratio_primary: Option<f64>,
    /// No default: a ratio is not complete until both numbers are entered.
    pub ratio_secondary: Option<f64>,
    pub connection: VtConnection,
    pub basis: RatioBasis,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VtConnection {
    /// Three VTs line-to-ground: line-to-neutral and line-to-line secondary
    /// voltages are both available.
    #[default]
    Wye,
    /// Two VTs line-to-line: only line-to-line secondary voltages exist. A
    /// line-to-neutral voltage setting on such a VT raises
    /// `voltage-basis-inconsistent`.
    OpenDelta,
}

/// Provenance of an installed instrument transformer ratio. Where the
/// ratio programmed in the relay differs from the installed one, the
/// verdict uses the installed ratio whatever the source (register entry
/// `installed-ratios-used`), and the stated source is listed in the basis
/// record (`installed-ratio-source`; architecture 11.3, item 4).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RatioBasis {
    pub source: RatioSource,
    /// Drawing number, nameplate photograph, test report. Documentation only.
    pub reference: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RatioSource {
    /// Not verified: nobody confirmed the installed value. Used without a
    /// mismatch it raises `ratio-basis-unverified` (Info). When the
    /// programmed ratio of the relay differs from it, the element is still
    /// evaluated on the installed ratio and `ratio-mismatch-unverified`
    /// (Warning) names this field as the value the verdict rests on.
    #[default]
    Unverified,
    Drawing,
    Nameplate,
    FieldVerified,
}
