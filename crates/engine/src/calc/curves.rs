//! Operating time of time-overcurrent elements, tolerances and restraint characteristics: sections 13.1, 14.1 and 14.2 of `docs/architecture.md`.

mod custom;
mod error;
mod inverse;
mod math;
mod restraint;
mod sample;
mod time;
mod tolerance;

pub use custom::{CustomCurve, CustomReading, CUSTOM_CURVE_START_WARNING_MULTIPLE};
pub use error::{Coordinate, CurveError, CurveInput, CurveIssue, Defect, ValueRange};
pub use inverse::{CurrentBoundary, TimeBoundary};
pub use restraint::{
    resolve_restraint, restraint_multiplier, RestraintCurve, RestraintReading, RestraintRegion,
    RESTRAINT_MIN_POINTS, RESTRAINT_MULTIPLE_RANGE, RESTRAINT_VOLTAGE_RANGE,
};
pub use sample::{
    sample_fastest, sample_nominal, SampleGrid, SamplePoint, SampledCurve, MAX_BASE_POINTS,
};
pub use time::{
    family_equation, operating_time, resolve_curve, resolve_element_curve, CurveLaw,
    FamilyEquation, Operation, ResolvedCurve, TimeReading, PARAMETRIC_A, PARAMETRIC_B,
    PARAMETRIC_P,
};
pub use tolerance::{
    highest_pickup, lowest_pickup, time_margin, BoundaryPlace, FastestBasis, FastestBoundary,
    FastestCharacteristic, FastestDetail, FastestReading, PickupBound, PickupBoundRule, TimeMargin,
    PICKUP_MULTIPLE_RANGE, PICKUP_PERCENT_RANGE, TIME_PERCENT_RANGE, TIME_SECONDS_RANGE,
};
