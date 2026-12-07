//! Typed errors of the curves kernel: what is missing or not usable, and
//! where it is entered.

use std::fmt;

/// An input of the curves kernel: a field of the model, or an argument of a
/// kernel function. Used by [`CurveIssue`] to name what is missing or not
/// usable (architecture 14.1, 14.2, 13.1; field paths of section 19).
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
    /// `timeTolerance` as a whole: no time tolerance is entered, or
    /// neither of its two parts is.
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
    /// Argument: first multiple of a sampling range.
    SampleFromMultiple,
    /// Argument: last multiple of a sampling range.
    SampleToMultiple,
    /// Argument: number of base points of a sampling range.
    SampleBasePoints,
    /// Argument: lowest time drawn, seconds.
    SampleMinTime,
    /// Argument: highest time drawn, seconds.
    SampleMaxTime,
    /// Argument: refinement tolerance of a sampling, in `ln(t)`.
    SampleRefinement,
}

impl CurveInput {
    /// Path of the field inside its `ProtectionElement`, in the grammar of
    /// architecture 19.1 (target `element`). `None` for an argument of a
    /// kernel function, which has no place in the model.
    pub fn element_path(self) -> Option<&'static str> {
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
            Self::TimeTolerance => Some("timeTolerance"),
            Self::TimeMinusPercent => Some("timeTolerance.minusPercent"),
            Self::TimeMinusSeconds => Some("timeTolerance.minusSeconds"),
            Self::Restraint => Some("function.restraint"),
            Self::RestraintPoints => Some("function.restraint.points"),
            Self::Multiple
            | Self::Current
            | Self::Pickup
            | Self::Time
            | Self::VoltagePu
            | Self::SampleFromMultiple
            | Self::SampleToMultiple
            | Self::SampleBasePoints
            | Self::SampleMinTime
            | Self::SampleMaxTime
            | Self::SampleRefinement => None,
        }
    }

    /// Name used in messages: the field path, or a plain name for an
    /// argument.
    pub fn name(self) -> &'static str {
        match self.element_path() {
            Some(path) => path,
            None => match self {
                Self::Multiple => "multiple of pickup",
                Self::Current => "current",
                Self::Pickup => "pickup current",
                Self::Time => "time",
                Self::VoltagePu => "voltage in per unit of the full restraint voltage",
                Self::SampleFromMultiple => "first multiple of the sampling range",
                Self::SampleToMultiple => "last multiple of the sampling range",
                Self::SampleBasePoints => "number of base points of the sampling",
                Self::SampleMinTime => "lowest time of the sampling",
                Self::SampleMaxTime => "highest time of the sampling",
                Self::SampleRefinement => "refinement tolerance of the sampling",
                _ => "input",
            },
        }
    }
}

/// Coordinate of a point of a list ([`CurveInput::Points`],
/// [`CurveInput::PointsLower`], [`CurveInput::RestraintPoints`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Coordinate {
    /// `multiple`: multiple of pickup of a curve point, or pickup
    /// multiplier of a restraint point.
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
    /// A list has fewer points than the rule requires.
    TooFewPoints {
        /// Number of points entered.
        found: usize,
        /// Smallest number of points the rule accepts.
        required: usize,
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
    /// Pickup band: `noTripMultiple` is greater than `mustTripMultiple`.
    AboveMustTrip {
        /// `noTripMultiple` as entered, multiple of the pickup setting.
        no_trip: f64,
        /// `mustTripMultiple` as entered, multiple of the pickup setting.
        must_trip: f64,
    },
    /// Custom curve: `pointsLower` states a longer time than `points` at
    /// a multiple of pickup.
    SlowerThanNominal {
        /// Multiple of pickup at which the two lists were compared.
        multiple: f64,
        /// Time read from `pointsLower` there, in seconds.
        lower_time_s: f64,
        /// Time read from `points` there, in seconds.
        nominal_time_s: f64,
    },
    /// A sampling range whose last multiple is not greater than its first,
    /// or a time window whose highest time is not greater than its lowest.
    NotAboveStart {
        /// The first multiple of the range, or the lowest time of the
        /// window in seconds.
        start: f64,
        /// The value that must be greater than `start`.
        value: f64,
    },
    /// The result of the calculation is not a finite number (overflow of
    /// the equation with the values entered).
    NotRepresentable,
}

/// One input that is missing or not usable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveIssue {
    /// The field or argument concerned.
    pub input: CurveInput,
    /// Position in the list, counted from 0, when the issue is about one
    /// point of a list.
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
    /// one.
    pub fn is_missing(&self) -> bool {
        matches!(self.defect, Defect::Missing)
    }

    /// Path of the input inside its `ProtectionElement` (architecture
    /// 19.1), with the index and coordinate of the point where the issue
    /// is about one: `function.curve.points[2].timeS`. `None` for an
    /// argument of a kernel function.
    pub fn element_path(&self) -> Option<String> {
        let base = self.input.element_path()?;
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
        let name = self
            .element_path()
            .unwrap_or_else(|| self.input.name().to_string());
        match self.defect {
            Defect::Missing => write!(f, "{name} is not entered"),
            Defect::NotFinite => write!(f, "{name} is not a finite number"),
            Defect::OutOfRange { value, allowed } => {
                write!(f, "{name} = {value} is not usable: it must be {allowed}")
            }
            Defect::TooFewPoints { found, required } => write!(
                f,
                "{name} has {found} point(s); at least {required} are required"
            ),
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
            Defect::AboveMustTrip { no_trip, must_trip } => write!(
                f,
                "{name} = {no_trip} is greater than the must-trip multiple ({must_trip})"
            ),
            Defect::SlowerThanNominal {
                multiple,
                lower_time_s,
                nominal_time_s,
            } => write!(
                f,
                "{name} states {lower_time_s} s at {multiple} times pickup, which is slower than the nominal curve ({nominal_time_s} s); the fastest curve must not lie above the nominal curve"
            ),
            Defect::NotAboveStart { start, value } => {
                write!(f, "{name} = {value} must be greater than {start}")
            }
            Defect::NotRepresentable => write!(
                f,
                "the result is not a finite number with the value of {name}"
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
    /// not usable.
    pub fn is_missing_only(&self) -> bool {
        self.issues.iter().all(CurveIssue::is_missing)
    }

    /// The missing inputs among the issues.
    pub fn missing(&self) -> impl Iterator<Item = &CurveIssue> {
        self.issues.iter().filter(|issue| issue.is_missing())
    }

    /// The invalid inputs among the issues.
    pub fn invalid(&self) -> impl Iterator<Item = &CurveIssue> {
        self.issues.iter().filter(|issue| !issue.is_missing())
    }

    /// True when an issue concerns `input`.
    pub fn concerns(&self, input: CurveInput) -> bool {
        self.issues.iter().any(|issue| issue.input == input)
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

    /// Adds every issue of `error`.
    pub(super) fn extend(&mut self, error: CurveError) {
        self.issues.extend(error.issues);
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

/// `value` when it is finite and inside `allowed`, the defect otherwise.
pub(super) fn check_value(value: f64, allowed: ValueRange) -> Result<f64, Defect> {
    if !value.is_finite() {
        Err(Defect::NotFinite)
    } else if !allowed.contains(value) {
        Err(Defect::OutOfRange { value, allowed })
    } else {
        Ok(value)
    }
}

/// An argument of a kernel function that must lie in `allowed`.
pub(super) fn check_argument(
    input: CurveInput,
    value: f64,
    allowed: ValueRange,
) -> Result<f64, CurveError> {
    check_value(value, allowed).map_err(|defect| CurveError::of(input, defect))
}

/// `value` when it is finite and not negative; an error against `input`
/// that says the result is not representable otherwise.
pub(super) fn finite_result(input: CurveInput, value: f64) -> Result<f64, CurveError> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(CurveError::of(input, Defect::NotRepresentable))
    }
}
