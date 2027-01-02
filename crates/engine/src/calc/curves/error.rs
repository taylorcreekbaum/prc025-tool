//! Typed errors of the curves kernel: what is missing or not usable, and
//! where it is entered.

use std::fmt;

/// An input of the curves kernel: a field of the model, or an argument of a
/// kernel function. Used by [`CurveIssue`] to name what is missing or not
/// usable (architecture 13.1, 14.1 to 14.4, 15; field paths of section 19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CurveInput {
    /// The time curve as a whole (`function.curve`): no curve is entered
    /// for an element that has a time delay.
    Curve,
    /// `function.curve.timeDial`: time dial or time multiplier, no unit.
    TimeDial,
    /// `function.curve.definiteTimeS`: seconds.
    DefiniteTimeS,
    /// `function.curve.referenceMultiple`: multiple of pickup.
    ReferenceMultiple,
    /// `function.curve.equation.a`: seconds per unit of time dial.
    EquationA,
    /// `function.curve.equation.b`: seconds per unit of time dial.
    EquationB,
    /// `function.curve.equation.p`: exponent, no unit.
    EquationP,
    /// `function.curve.points`: nominal points of a custom curve.
    Points,
    /// `function.curve.pointsLower`: fastest points of a custom curve.
    PointsLower,
    /// `pickupTolerance` as a whole: no pickup tolerance is entered.
    PickupTolerance,
    /// `pickupTolerance.minusPercent`: percent of the setting.
    PickupMinusPercent,
    /// `pickupTolerance.plusPercent`: percent of the setting.
    PickupPlusPercent,
    /// `pickupTolerance.noTripMultiple`: multiple of the setting.
    NoTripMultiple,
    /// `pickupTolerance.mustTripMultiple`: multiple of the setting.
    MustTripMultiple,
    /// `pickupTolerance.curveMultiplesOf`: what the multiples of the
    /// published time curve are counted from, for a band that lies above
    /// the setting (architecture 14.2).
    CurveMultiplesOf,
    /// `timeTolerance` as a whole: no time tolerance is entered. A term
    /// that is missing in an entered tolerance is named by its own path.
    TimeTolerance,
    /// `timeTolerance.minusPercent`: percent of the operating time.
    TimeMinusPercent,
    /// `timeTolerance.minusSeconds`: seconds.
    TimeMinusSeconds,
    /// `function.restraint` as a whole: no restraint characteristic is
    /// entered.
    Restraint,
    /// `function.restraint.points`.
    RestraintPoints,
    /// Argument: multiple of pickup `M = I / I_pickup`.
    Multiple,
    /// Argument: a current, in the unit of the pickup passed with it.
    Current,
    /// Argument: the pickup current, any one unit of current.
    Pickup,
    /// Argument: a time in seconds.
    Time,
    /// Argument: voltage in per unit of the full restraint voltage.
    VoltagePu,
    /// `component.capabilityCurve` of an asynchronous resource as a whole:
    /// no capability curve is entered.
    CapabilityCurve,
    /// `component.capabilityCurve.points`.
    CapabilityPoints,
    /// `component.capabilityCurve.reference`: the document the curve was
    /// taken from.
    CapabilityReference,
    /// Argument: the asynchronous resources behind the element.
    Resources,
    /// Argument: the MVA basis of a resource behind the element.
    MvaBasis,
    /// Argument: the rated power factor of a resource behind the element.
    PowerFactor,
    /// Argument: the rated Reactive Power of a reactive device behind the
    /// element, Mvar.
    ReactiveMvar,
    /// Argument: the Option 5 voltage at the relay location, kV.
    VoltageKv,
    /// Argument: the synchronous units behind the element (Exclusion 6).
    Units,
    /// Argument: the nameplate rating of a synchronous unit, MVA.
    NameplateMva,
    /// Argument: the rated voltage of a synchronous unit, kV.
    RatedKv,
    /// Argument: a value compared with its limit (architecture 10.2).
    Compared,
    /// Argument: the limit a value is compared with (architecture 10.2).
    Limit,
}

impl CurveInput {
    /// Path of the field inside its target, in the grammar of architecture
    /// 19.1: the `ProtectionElement` for the inputs of an element (target
    /// `element`), the node of the resource for a capability curve (target
    /// `node`). `None` for an argument of a kernel function, which has no
    /// place in the model.
    pub fn path(self) -> Option<&'static str> {
        match self {
            Self::Curve => Some("function.curve"),
            Self::TimeDial => Some("function.curve.timeDial"),
            Self::DefiniteTimeS => Some("function.curve.definiteTimeS"),
            Self::ReferenceMultiple => Some("function.curve.referenceMultiple"),
            Self::EquationA => Some("function.curve.equation.a"),
            Self::EquationB => Some("function.curve.equation.b"),
            Self::EquationP => Some("function.curve.equation.p"),
            Self::Points => Some("function.curve.points"),
            Self::PointsLower => Some("function.curve.pointsLower"),
            Self::PickupTolerance => Some("pickupTolerance"),
            Self::PickupMinusPercent => Some("pickupTolerance.minusPercent"),
            Self::PickupPlusPercent => Some("pickupTolerance.plusPercent"),
            Self::NoTripMultiple => Some("pickupTolerance.noTripMultiple"),
            Self::MustTripMultiple => Some("pickupTolerance.mustTripMultiple"),
            Self::CurveMultiplesOf => Some("pickupTolerance.curveMultiplesOf"),
            Self::TimeTolerance => Some("timeTolerance"),
            Self::TimeMinusPercent => Some("timeTolerance.minusPercent"),
            Self::TimeMinusSeconds => Some("timeTolerance.minusSeconds"),
            Self::Restraint => Some("function.restraint"),
            Self::RestraintPoints => Some("function.restraint.points"),
            Self::CapabilityCurve => Some("component.capabilityCurve"),
            Self::CapabilityPoints => Some("component.capabilityCurve.points"),
            Self::CapabilityReference => Some("component.capabilityCurve.reference"),
            Self::Multiple
            | Self::Current
            | Self::Pickup
            | Self::Time
            | Self::VoltagePu
            | Self::Resources
            | Self::MvaBasis
            | Self::PowerFactor
            | Self::ReactiveMvar
            | Self::VoltageKv
            | Self::Units
            | Self::NameplateMva
            | Self::RatedKv
            | Self::Compared
            | Self::Limit => None,
        }
    }

    /// Name used in messages: the field path, or a plain name for an
    /// argument.
    pub fn name(self) -> &'static str {
        match self.path() {
            Some(path) => path,
            None => match self {
                Self::Multiple => "multiple of pickup",
                Self::Current => "current",
                Self::Pickup => "pickup current",
                Self::Time => "time",
                Self::VoltagePu => "voltage in per unit of the full restraint voltage",
                Self::Resources => "asynchronous resources behind the element",
                Self::MvaBasis => "MVA basis of the resource",
                Self::PowerFactor => "rated power factor of the resource",
                Self::ReactiveMvar => "rated Reactive Power of the reactive device",
                Self::VoltageKv => "voltage at the relay location",
                Self::Units => "synchronous units behind the element",
                Self::NameplateMva => "nameplate rating of the unit",
                Self::RatedKv => "rated voltage of the unit",
                Self::Compared => "value compared with its limit",
                Self::Limit => "limit",
                _ => "input",
            },
        }
    }
}

/// Coordinate of a point of a list ([`CurveInput::Points`],
/// [`CurveInput::PointsLower`], [`CurveInput::RestraintPoints`],
/// [`CurveInput::CapabilityPoints`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Coordinate {
    /// `multiple`: multiple of pickup of a curve point, pickup multiplier
    /// of a restraint point, or multiple of the basis current of a
    /// capability point.
    Multiple,
    /// `timeS`: seconds.
    TimeS,
    /// `voltagePu`: per unit of the full restraint voltage.
    VoltagePu,
}

impl Coordinate {
    /// Key of the coordinate in the saved JSON (architecture 19.1).
    pub fn key(self) -> &'static str {
        match self {
            Self::Multiple => "multiple",
            Self::TimeS => "timeS",
            Self::VoltagePu => "voltagePu",
        }
    }
}

/// A range of allowed values, in the form of the hard range of a
/// `FieldSpec` (architecture 19.3): optional bounds, each inclusive or
/// exclusive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueRange {
    /// Lower bound, in the unit of the value.
    pub min: Option<f64>,
    /// True when `min` itself is allowed.
    pub min_inclusive: bool,
    /// Upper bound, in the unit of the value.
    pub max: Option<f64>,
    /// True when `max` itself is allowed.
    pub max_inclusive: bool,
}

impl ValueRange {
    /// Greater than zero.
    pub const POSITIVE: Self = Self::above(0.0);
    /// Zero or greater.
    pub const NON_NEGATIVE: Self = Self::at_least(0.0);

    /// Greater than `min`.
    pub const fn above(min: f64) -> Self {
        Self {
            min: Some(min),
            min_inclusive: false,
            max: None,
            max_inclusive: false,
        }
    }

    /// `min` or greater.
    pub const fn at_least(min: f64) -> Self {
        Self {
            min: Some(min),
            min_inclusive: true,
            max: None,
            max_inclusive: false,
        }
    }

    /// The same range with an upper bound that is itself allowed.
    pub const fn up_to(self, max: f64) -> Self {
        Self {
            max: Some(max),
            max_inclusive: true,
            ..self
        }
    }

    /// The same range with an upper bound that is not itself allowed.
    pub const fn below(self, max: f64) -> Self {
        Self {
            max: Some(max),
            max_inclusive: false,
            ..self
        }
    }

    /// True when `value` is finite and inside the range.
    pub fn contains(&self, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let above_min = match self.min {
            Some(min) if self.min_inclusive => value >= min,
            Some(min) => value > min,
            None => true,
        };
        let below_max = match self.max {
            Some(max) if self.max_inclusive => value <= max,
            Some(max) => value < max,
            None => true,
        };
        above_min && below_max
    }
}

impl fmt::Display for ValueRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lower = self.min.map(|min| {
            if self.min_inclusive {
                format!("{min} or greater")
            } else {
                format!("greater than {min}")
            }
        });
        let upper = self.max.map(|max| {
            if self.max_inclusive {
                format!("{max} or less")
            } else {
                format!("less than {max}")
            }
        });
        match (lower, upper) {
            (Some(lower), Some(upper)) => write!(f, "{lower} and {upper}"),
            (Some(lower), None) => write!(f, "{lower}"),
            (None, Some(upper)) => write!(f, "{upper}"),
            (None, None) => write!(f, "any finite value"),
        }
    }
}

/// Why an input cannot be used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Defect {
    /// The value is not entered. This is the "missing input" of
    /// architecture 17.3; every other defect is an invalid input.
    Missing,
    /// The value is not a finite number (NaN or infinite).
    NotFinite,
    /// The value is outside the range it must lie in.
    OutOfRange {
        /// The value entered, in the unit of its field.
        value: f64,
        /// The range the value must lie in, in the same unit.
        allowed: ValueRange,
    },
    /// Custom curve: the multiple of this point is not greater than the
    /// multiple of the point before it (unsorted or duplicate points).
    MultipleNotIncreasing {
        /// Multiple of pickup of the point before.
        previous: f64,
        /// Multiple of pickup of this point.
        value: f64,
    },
    /// Custom curve: the time of this point is greater than the time of
    /// the point before it.
    TimeIncreasing {
        /// Time of the point before, in seconds.
        previous: f64,
        /// Time of this point, in seconds.
        value: f64,
    },
    /// Restraint characteristic: the voltage of this point is lower than
    /// the voltage of the point before it.
    VoltageDecreasing {
        /// Voltage of the point before, per unit of the full restraint
        /// voltage.
        previous: f64,
        /// Voltage of this point, on the same base.
        value: f64,
    },
    /// Restraint characteristic: the multiple of this point is lower than
    /// the multiple of the point before it.
    MultipleDecreasing {
        /// Pickup multiple of the point before (fraction of the pickup
        /// setting).
        previous: f64,
        /// Pickup multiple of this point.
        value: f64,
    },
    /// Custom curve: `pointsLower` is slower than `points` at a multiple
    /// that both lists cover (architecture 19.3, item 4).
    SlowerThanPoints {
        /// The first multiple of pickup of a point of either list at
        /// which the fastest points are slower than the points.
        multiple: f64,
    },
    /// Restraint characteristic: a single point is entered; a
    /// characteristic has at least two (architecture 19.3, item 4).
    TooFewPoints,
    /// Pickup band: `noTripMultiple` is greater than `mustTripMultiple`.
    AboveMustTrip {
        /// `noTripMultiple` as entered, multiple of the pickup setting.
        no_trip: f64,
        /// `mustTripMultiple` as entered, multiple of the pickup setting.
        must_trip: f64,
    },
    /// Capability curve: the first point is not at time 0 (architecture
    /// 14.3, item 4).
    NotStartingAtZero {
        /// Time of the first point, in seconds.
        value: f64,
    },
    /// Capability curve: the time of this point is not greater than the
    /// time of the point before it.
    TimeNotIncreasing {
        /// Time of the point before, in seconds.
        previous: f64,
        /// Time of this point, in seconds.
        value: f64,
    },
    /// Capability curve: the multiple of this point is greater than the
    /// multiple of the point before it.
    MultipleIncreasing {
        /// Multiple of the point before, of the basis current.
        previous: f64,
        /// Multiple of this point.
        value: f64,
    },
    /// Capability curve: no reference is entered (architecture 14.3,
    /// item 4: a curve is valid when it has a reference).
    NoReference,
    /// The result of the calculation is not a finite number (overflow of
    /// the equation with the values entered).
    NotRepresentable,
    /// No asynchronous resource behind the element is in service: there
    /// is no capability to test against, and no field the user could
    /// enter. Neither a missing nor an invalid input: Option 5b is
    /// `notAvailable` for that configuration (architecture 10.1 and
    /// 14.4).
    NoneInService,
}

/// One input that is missing or not usable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveIssue {
    /// The field or argument concerned.
    pub input: CurveInput,
    /// Position in the list, counted from 0, when the issue is about one
    /// point of a list or about one entry of a list passed as an argument
    /// (the resources, reactive devices or units behind the element).
    pub index: Option<usize>,
    /// Coordinate of the point, when the issue is about one coordinate.
    pub coordinate: Option<Coordinate>,
    /// What is wrong.
    pub defect: Defect,
}

impl CurveIssue {
    /// An issue about a field or argument as a whole.
    pub(super) fn new(input: CurveInput, defect: Defect) -> Self {
        Self {
            input,
            index: None,
            coordinate: None,
            defect,
        }
    }

    /// An issue about one point of a list.
    pub(super) fn at_point(
        input: CurveInput,
        index: usize,
        coordinate: Option<Coordinate>,
        defect: Defect,
    ) -> Self {
        Self {
            input,
            index: Some(index),
            coordinate,
            defect,
        }
    }

    /// True for a missing input (architecture 17.3), false for an invalid
    /// one and for an arrangement the option cannot be carried out for.
    pub fn is_missing(&self) -> bool {
        matches!(self.defect, Defect::Missing)
    }

    /// True when the issue is no input at all but the arrangement: the
    /// option cannot be carried out for it and is `notAvailable`
    /// (architecture 10.1), with the text of the issue as its reason.
    pub fn is_not_available(&self) -> bool {
        matches!(self.defect, Defect::NoneInService)
    }

    /// Path of the input inside its target (architecture 19.1; see
    /// [`CurveInput::path`]), with the index and coordinate of the point
    /// where the issue is about one: `function.curve.points[2].timeS`.
    /// `None` for an argument of a kernel function.
    pub fn path(&self) -> Option<String> {
        let base = self.input.path()?;
        let mut path = base.to_string();
        if let Some(index) = self.index {
            path.push_str(&format!("[{index}]"));
            if let Some(coordinate) = self.coordinate {
                path.push('.');
                path.push_str(coordinate.key());
            }
        }
        Some(path)
    }
}

impl fmt::Display for CurveIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Only values as entered are printed, never a calculated one: the
        // text is then the same on every platform and needs no rounding.
        let name = self.path().unwrap_or_else(|| match self.index {
            Some(index) => format!("{} (entry {})", self.input.name(), index + 1),
            None => self.input.name().to_string(),
        });
        match self.defect {
            Defect::Missing => write!(f, "{name} is not entered"),
            Defect::NotFinite => write!(f, "{name} is not a finite number"),
            Defect::OutOfRange { value, allowed } => {
                write!(f, "{name} = {value} is not usable: it must be {allowed}")
            }
            Defect::MultipleNotIncreasing { previous, value } => write!(
                f,
                "{name} = {value} is not greater than the multiple of the point before it ({previous}); multiples must increase from point to point"
            ),
            Defect::TimeIncreasing { previous, value } => write!(
                f,
                "{name} = {value} s is greater than the time of the point before it ({previous} s); times must not increase as multiples increase"
            ),
            Defect::VoltageDecreasing { previous, value } => write!(
                f,
                "{name} = {value} is lower than the voltage of the point before it ({previous}); voltages must not decrease from point to point"
            ),
            Defect::MultipleDecreasing { previous, value } => write!(
                f,
                "{name} = {value} is lower than the multiple of the point before it ({previous}); multiples must not decrease as the voltage increases"
            ),
            Defect::SlowerThanPoints { multiple } => write!(
                f,
                "{name} is slower than function.curve.points at {multiple} times pickup; the fastest points must nowhere be slower than the points of the curve"
            ),
            Defect::TooFewPoints => write!(
                f,
                "{name} holds a single point; a restraint characteristic needs at least two points"
            ),
            Defect::AboveMustTrip { no_trip, must_trip } => write!(
                f,
                "{name} = {no_trip} is greater than the must-trip multiple ({must_trip})"
            ),
            Defect::NotStartingAtZero { value } => write!(
                f,
                "{name} = {value} s: the first point of a capability curve must be at time 0"
            ),
            Defect::TimeNotIncreasing { previous, value } => write!(
                f,
                "{name} = {value} s is not greater than the time of the point before it ({previous} s); times must increase from point to point"
            ),
            Defect::MultipleIncreasing { previous, value } => write!(
                f,
                "{name} = {value} is greater than the multiple of the point before it ({previous}); the capability must not increase with time"
            ),
            Defect::NoReference => write!(f, "{name} is empty: the curve needs its reference"),
            Defect::NotRepresentable => write!(
                f,
                "the calculation with {name} does not give a finite number"
            ),
            Defect::NoneInService => write!(
                f,
                "No asynchronous resource behind the element is in service: there is no capability to test against"
            ),
        }
    }
}

/// Error of a curves kernel function: every input that is missing or not
/// usable, in the order found. Never empty.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveError {
    issues: Vec<CurveIssue>,
}

impl CurveError {
    /// An error with one issue.
    pub(super) fn one(issue: CurveIssue) -> Self {
        Self {
            issues: vec![issue],
        }
    }

    /// An error about one field or argument as a whole.
    pub(super) fn of(input: CurveInput, defect: Defect) -> Self {
        Self::one(CurveIssue::new(input, defect))
    }

    /// Every issue, in the order found. At least one.
    pub fn issues(&self) -> &[CurveIssue] {
        &self.issues
    }

    /// True when every issue is a missing input: entering the values
    /// named removes the error. False when at least one entered value is
    /// not usable, and when the option cannot be carried out for the
    /// arrangement.
    pub fn is_missing_only(&self) -> bool {
        self.issues.iter().all(CurveIssue::is_missing)
    }

    /// The issue that makes the option `notAvailable` (architecture
    /// 10.1), when there is one: the option cannot be carried out for the
    /// arrangement, whatever else the error lists, and the text of the
    /// issue is its `availabilityReason`.
    pub fn not_available(&self) -> Option<&CurveIssue> {
        self.issues.iter().find(|issue| issue.is_not_available())
    }

    /// The missing inputs among the issues.
    pub fn missing(&self) -> impl Iterator<Item = &CurveIssue> {
        self.issues.iter().filter(|issue| issue.is_missing())
    }

    /// The invalid inputs among the issues: entered values that cannot be
    /// used.
    pub fn invalid(&self) -> impl Iterator<Item = &CurveIssue> {
        self.issues
            .iter()
            .filter(|issue| !issue.is_missing() && !issue.is_not_available())
    }
}

impl fmt::Display for CurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (position, issue) in self.issues.iter().enumerate() {
            if position > 0 {
                write!(f, "; ")?;
            }
            write!(f, "{issue}")?;
        }
        Ok(())
    }
}

impl std::error::Error for CurveError {}

/// Collects issues while the inputs of a function are read, so that every
/// missing or unusable input is reported at once.
#[derive(Debug, Default)]
pub(super) struct Issues {
    issues: Vec<CurveIssue>,
}

impl Issues {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn push(&mut self, issue: CurveIssue) {
        self.issues.push(issue);
    }

    /// True while no issue is recorded.
    pub(super) fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }

    /// Adds every issue of `error`.
    pub(super) fn extend(&mut self, error: CurveError) {
        self.issues.extend(error.issues);
    }

    /// The value of `result`, or its issues recorded and `None`: the way
    /// the outcomes of several stages are reported together.
    pub(super) fn take<T>(&mut self, result: Result<T, CurveError>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.extend(error);
                None
            }
        }
    }

    /// A value that must be entered and lie in `allowed`. Returns the
    /// value when it is usable; records the issue and returns `None`
    /// otherwise.
    pub(super) fn required(
        &mut self,
        input: CurveInput,
        value: Option<f64>,
        allowed: ValueRange,
    ) -> Option<f64> {
        match value {
            None => {
                self.push(CurveIssue::new(input, Defect::Missing));
                None
            }
            Some(value) => self.checked(input, value, allowed),
        }
    }

    /// A value that is present and must lie in `allowed`.
    pub(super) fn checked(
        &mut self,
        input: CurveInput,
        value: f64,
        allowed: ValueRange,
    ) -> Option<f64> {
        match check_value(value, allowed) {
            Ok(value) => Some(value),
            Err(defect) => {
                self.push(CurveIssue::new(input, defect));
                None
            }
        }
    }

    /// The outcome: `value` when no issue was recorded and a value was
    /// built, the issues otherwise. A missing value without a recorded
    /// issue cannot happen in correct code; it is reported against
    /// `fallback` instead of panicking.
    pub(super) fn finish<T>(self, value: Option<T>, fallback: CurveInput) -> Result<T, CurveError> {
        if self.issues.is_empty() {
            value.ok_or_else(|| CurveError::of(fallback, Defect::NotRepresentable))
        } else {
            Err(CurveError {
                issues: self.issues,
            })
        }
    }
}

/// The comparison of section 10.2 (`calc::compare`) refuses a value or a
/// limit that cannot be compared; here the refusal names the argument.
impl From<crate::calc::compare::CompareError> for CurveError {
    fn from(error: crate::calc::compare::CompareError) -> Self {
        use crate::calc::compare::CompareError;
        match error {
            CompareError::ValueNotFinite => Self::of(CurveInput::Compared, Defect::NotFinite),
            CompareError::LimitNotFinite => Self::of(CurveInput::Limit, Defect::NotFinite),
            CompareError::LimitNotPositive { limit } => Self::of(
                CurveInput::Limit,
                Defect::OutOfRange {
                    value: limit,
                    allowed: ValueRange::POSITIVE,
                },
            ),
            CompareError::MarginNotRepresentable => {
                Self::of(CurveInput::Compared, Defect::NotRepresentable)
            }
        }
    }
}

/// `value` when it is finite and inside `allowed`, the defect otherwise. A
/// negative zero is returned as zero, so that two projects with equal
/// values give the same result byte for byte (architecture 2).
pub(super) fn check_value(value: f64, allowed: ValueRange) -> Result<f64, Defect> {
    if !value.is_finite() {
        Err(Defect::NotFinite)
    } else if !allowed.contains(value) {
        Err(Defect::OutOfRange { value, allowed })
    } else {
        Ok(without_negative_zero(value))
    }
}

/// `value`, with a negative zero turned into zero.
pub(super) fn without_negative_zero(value: f64) -> f64 {
    value + 0.0
}

/// An argument of a kernel function that must lie in `allowed`.
pub(super) fn check_argument(
    input: CurveInput,
    value: f64,
    allowed: ValueRange,
) -> Result<f64, CurveError> {
    check_value(value, allowed).map_err(|defect| CurveError::of(input, defect))
}

/// `value` when it is greater than 0 and a number with all its digits (a
/// normal number); an error against `input` that says the result is not
/// representable otherwise. A current that the arithmetic has turned into
/// 0 or into infinity, or that is so small that its last digits are lost
/// (below about 2.2e-308), is not compared with anything.
pub(super) fn positive_result(input: CurveInput, value: f64) -> Result<f64, CurveError> {
    if value > 0.0 && value.is_normal() {
        Ok(value)
    } else {
        Err(CurveError::of(input, Defect::NotRepresentable))
    }
}

/// `value` when it is finite and not negative; an error against `input`
/// that says the result is not representable otherwise. No number that is
/// not finite leaves the kernel.
pub(super) fn finite_result(input: CurveInput, value: f64) -> Result<f64, CurveError> {
    if value.is_finite() && value >= 0.0 {
        Ok(without_negative_zero(value))
    } else {
        Err(CurveError::of(input, Defect::NotRepresentable))
    }
}
