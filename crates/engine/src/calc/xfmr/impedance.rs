//! Transformer impedance in per unit: section 8.4 of `docs/architecture.md`.
//!
//! From the entered [`ImpedanceData`] of a two-winding transformer, or of one
//! winding pair of a three-winding transformer, to `R` and `X` in per unit on
//! the MVA base of the entry, for the three entry modes of owner decision D3,
//! with the typical X/R of IEEE Std C37.010-2016 (Figure 30, medium curve,
//! and Table 25) where only the impedance magnitude is known.

use std::fmt;

use crate::calc::math;
use crate::model::{CoolingClass, ImpedanceData, ImpedanceEntry, ResistanceAssumption};
use crate::result::{ImpedanceSource, MissingKind};

use super::super::complex::Complex;

// ---------------------------------------------------------------------------
// Typical X/R (IEEE C37.010-2016)
// ---------------------------------------------------------------------------

/// The 24 points of the typical X/R curve of section 8.4: IEEE Std
/// C37.010-2016, Figure 30, medium curve, as digitised in
/// `spec/typical-xr.json` (a test keeps the two equal).
///
/// Each point is `(MVA, X/R)`: three-phase transformer MVA at the maximum
/// rating of the transformer, with all its cooling in service (the basis
/// of class OFAF, multiplier 1.00), and the ratio of reactance to
/// resistance at 60 Hz. The points are in increasing order of MVA. The
/// curve is a digitisation of a published figure, read to about 0.2 in
/// X/R; it is not a table of the IEEE standard. The figure was read twice,
/// independently; the two readings differ by at most 0.12, and the second
/// moved two points by 0.1 (25 MVA and 100 MVA).
pub const TYPICAL_XR_CURVE: [(f64, f64); 24] = [
    (2.5, 9.5),
    (3.0, 9.9),
    (4.0, 10.3),
    (5.0, 11.0),
    (6.0, 11.5),
    (7.5, 12.2),
    (10.0, 13.6),
    (12.0, 14.6),
    (15.0, 16.1),
    (20.0, 18.0),
    (25.0, 19.8),
    (30.0, 21.3),
    (40.0, 23.7),
    (50.0, 25.8),
    (60.0, 27.5),
    (75.0, 29.5),
    (100.0, 32.3),
    (125.0, 34.5),
    (150.0, 36.4),
    (200.0, 39.5),
    (250.0, 41.9),
    (300.0, 43.8),
    (400.0, 46.7),
    (500.0, 48.4),
];

/// Multiplier of section 8.4, step 1, for an MVA base of cooling class ONAN
/// (self-cooled): lookup MVA = base MVA x 1.67 (IEEE C37.010-2016 Table 25).
/// Dimensionless.
pub const TYPICAL_XR_MULTIPLIER_ONAN: f64 = 1.67;

/// Multiplier of section 8.4, step 1, for an MVA base of cooling class ONAF
/// (forced air) below [`TYPICAL_XR_ONAF_BOUNDARY_MVA`]: 1.33 (IEEE
/// C37.010-2016 Table 25). Dimensionless.
pub const TYPICAL_XR_MULTIPLIER_ONAF_BELOW_BOUNDARY: f64 = 1.33;

/// Multiplier of section 8.4, step 1, for an MVA base of cooling class ONAF
/// (forced air) at or above [`TYPICAL_XR_ONAF_BOUNDARY_MVA`]: 1.25 (IEEE
/// C37.010-2016 Table 25). Dimensionless.
pub const TYPICAL_XR_MULTIPLIER_ONAF_FROM_BOUNDARY: f64 = 1.25;

/// Multiplier of section 8.4, step 1, for an MVA base of cooling class OFAF
/// (forced oil and air): 1.00, the basis of the curve. Dimensionless.
pub const TYPICAL_XR_MULTIPLIER_OFAF: f64 = 1.0;

/// MVA base at which the ONAF multiplier of section 8.4, step 1, changes
/// from 1.33 (base below this value) to 1.25 (base at or above it): 16 MVA,
/// compared with the MVA base as entered, before the multiplier is applied.
///
/// IEEE C37.010-2016 Table 25 gives 1.33 "up to 14.9 MVA" and 1.25 for
/// "16 MVA and up"; section 8.4 assigns the bases between 14.9 and 16 MVA to
/// 1.33, which gives the higher X/R and with it the lower calculated
/// voltage.
pub const TYPICAL_XR_ONAF_BOUNDARY_MVA: f64 = 16.0;

/// A reading of the typical X/R curve (section 8.4, steps 1 to 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypicalXOverR {
    /// Multiplier of step 1 for the cooling class and the MVA base,
    /// dimensionless.
    pub multiplier: f64,
    /// MVA at which the curve is read: `base_mva x multiplier` as computed
    /// in double precision, three-phase MVA on an OFAF basis
    /// (`ImpedanceUsed.lookupMva`).
    pub lookup_mva: f64,
    /// Typical ratio of reactance to resistance at 60 Hz, dimensionless.
    pub x_over_r: f64,
    /// True when `lookup_mva` is below 2.5 MVA or above 500 MVA and the end
    /// value of the curve was held: the condition of the diagnostic
    /// `typical-xr-out-of-range` (section 8.4, step 3;
    /// `ImpedanceUsed.outOfRange`).
    pub out_of_range: bool,
}

/// Multiplier of section 8.4, step 1, by the cooling class of the MVA base.
/// `base_mva` is finite and greater than zero.
fn cooling_multiplier(cooling_class: CoolingClass, base_mva: f64) -> f64 {
    match cooling_class {
        CoolingClass::Onan => TYPICAL_XR_MULTIPLIER_ONAN,
        CoolingClass::Onaf => {
            if base_mva < TYPICAL_XR_ONAF_BOUNDARY_MVA {
                TYPICAL_XR_MULTIPLIER_ONAF_BELOW_BOUNDARY
            } else {
                TYPICAL_XR_MULTIPLIER_ONAF_FROM_BOUNDARY
            }
        }
        CoolingClass::Ofaf => TYPICAL_XR_MULTIPLIER_OFAF,
    }
}

/// The natural logarithm of `upper / lower` for two MVA values of one
/// segment of the curve, `0 < lower <= upper`, as `ln(1 + d)` with
/// `d = (upper - lower) / lower`. The difference is formed before the
/// logarithm: a reading next to a curve point keeps its digits, and the
/// position of the reading in its segment, a quotient of two of these
/// logarithms, is closer to the definition than with the logarithms of the
/// two MVA values (largest error in 30 000 readings against a calculation
/// with 60-digit decimals: 0.72 units in the last place of X/R, against
/// 1.94 with the difference of two `log10`).
///
/// The logarithm is that of `calc::math`, which the whole engine shares:
/// `log10` of the platform differs in its last bit between platforms, and
/// section 2 of `docs/architecture.md` requires the same evaluation on
/// every one.
fn log_ratio(lower: f64, upper: f64) -> f64 {
    math::ln_1p((upper - lower) / lower)
}

/// X/R of the curve at `lookup_mva` (section 8.4, steps 2 and 3), and
/// whether the end value was held. `lookup_mva` is finite.
fn read_curve(lookup_mva: f64) -> (f64, bool) {
    let [first, .., last] = TYPICAL_XR_CURVE;
    if lookup_mva < first.0 {
        return (first.1, true);
    }
    if lookup_mva > last.0 {
        return (last.1, true);
    }
    for segment in TYPICAL_XR_CURVE.windows(2) {
        let [lower, upper] = segment else { continue };
        if lookup_mva == lower.0 {
            // A curve point is returned as tabulated, without interpolation.
            return (lower.1, false);
        }
        if lookup_mva < upper.0 {
            // Step 2: linear interpolation in log10(MVA). The position
            // between the two points,
            // (log10 m - log10 m0) / (log10 m1 - log10 m0), is the quotient
            // of two logarithms of ratios and does not depend on their base.
            let position = log_ratio(lower.0, lookup_mva) / log_ratio(lower.0, upper.0);
            return (lower.1 + (upper.1 - lower.1) * position, false);
        }
    }
    // Only the last point is left.
    (last.1, false)
}

/// The reading of the curve for an MVA base that is finite and within the
/// hard range of its field (section 8.4, steps 1 to 3).
fn read_typical(base_mva: f64, cooling_class: CoolingClass) -> TypicalXOverR {
    let multiplier = cooling_multiplier(cooling_class, base_mva);
    // At most 100 000 MVA x 1.67: a finite number.
    let lookup_mva = base_mva * multiplier;
    let (x_over_r, out_of_range) = read_curve(lookup_mva);
    TypicalXOverR {
        multiplier,
        lookup_mva,
        x_over_r,
        out_of_range,
    }
}

/// Typical X/R of a three-phase power transformer at 60 Hz by its size
/// (section 8.4, steps 1 to 3): IEEE Std C37.010-2016, Figure 30, medium
/// curve, with the cooling-class multiplier of Table 25.
///
/// `base_mva` is the MVA base of the impedance, three-phase MVA, within the
/// hard range of the field `baseMva` (section 19.3: 0.001 to 100 000 MVA);
/// `cooling_class` is the cooling class to which that MVA belongs.
///
/// 1. `lookup MVA = base_mva x multiplier`: ONAN 1.67; ONAF 1.33 when
///    `base_mva < 16`, otherwise 1.25; OFAF 1.00.
/// 2. X/R by linear interpolation in `log10(MVA)` between the 24 points of
///    [`TYPICAL_XR_CURVE`]; at a curve point the tabulated value.
/// 3. Below 2.5 MVA or above 500 MVA the end value is held and the result
///    says so ([`TypicalXOverR::out_of_range`]). The number tested is the
///    lookup MVA as computed in double precision (section 9.4): a lookup
///    MVA of exactly 2.5 or 500 is on the curve.
///
/// The result is the same on every platform, bit for bit, and within one
/// unit in the last place of the value of the definition.
///
/// Errors: `base_mva` not finite, or outside the hard range of the field
/// (the same [`FieldProblem`] that [`transformer_impedance`] names for the
/// field `baseMva`).
pub fn typical_x_over_r(
    base_mva: f64,
    cooling_class: CoolingClass,
) -> Result<TypicalXOverR, FieldProblem> {
    match problem_of(ImpedanceField::BaseMva, base_mva) {
        Some(problem) => Err(problem),
        None => Ok(read_typical(base_mva, cooling_class)),
    }
}

// ---------------------------------------------------------------------------
// Fields of the impedance entry
// ---------------------------------------------------------------------------

/// A field of [`ImpedanceData`] that section 8.4 needs: used to name an
/// input that is not entered or cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImpedanceField {
    /// `baseMva`: MVA base of the percentages, three-phase MVA.
    BaseMva,
    /// `entry.rPercent` of the entry `rAndX`: resistance, percent on the base.
    RPercent,
    /// `entry.xPercent` of the entry `rAndX`: reactance, percent on the base.
    XPercent,
    /// `entry.zPercent` of the entries `zAndXOverR` and `zOnly`: impedance
    /// magnitude, percent on the base.
    ZPercent,
    /// `entry.xOverR` of the entry `zAndXOverR`: ratio of reactance to
    /// resistance, dimensionless.
    XOverR,
    /// `entry.resistance` of the entry `zOnly`: the choice between typical
    /// X/R and pure reactance. It has no default (section 8.4).
    Resistance,
    /// `entry.resistance.coolingClass` of the choice `typicalXOverR`: cooling
    /// class of the MVA base.
    CoolingClass,
}

impl ImpedanceField {
    /// Field path of the input relative to the `ImpedanceData` object, in
    /// the grammar of section 19.1 (keys as saved, the variant of a tagged
    /// object adds no segment). The caller puts the path of the object in
    /// front: `component.impedance.`, `component.z12.`, `component.z13.` or
    /// `component.z23.`.
    pub const fn path(self) -> &'static str {
        match self {
            ImpedanceField::BaseMva => "baseMva",
            ImpedanceField::RPercent => "entry.rPercent",
            ImpedanceField::XPercent => "entry.xPercent",
            ImpedanceField::ZPercent => "entry.zPercent",
            ImpedanceField::XOverR => "entry.xOverR",
            ImpedanceField::Resistance => "entry.resistance",
            ImpedanceField::CoolingClass => "entry.resistance.coolingClass",
        }
    }

    /// Kind of the missing input when the field is not entered (section
    /// 17.3): a value for the numeric fields, a choice with no default for
    /// the resistance assumption and the cooling class.
    pub const fn missing_kind(self) -> MissingKind {
        match self {
            ImpedanceField::BaseMva
            | ImpedanceField::RPercent
            | ImpedanceField::XPercent
            | ImpedanceField::ZPercent
            | ImpedanceField::XOverR => MissingKind::Value,
            ImpedanceField::Resistance | ImpedanceField::CoolingClass => MissingKind::Choice,
        }
    }

    /// What is expected in the field, for the `expects` text of a missing
    /// input (section 17.3): the unit of a numeric field, the alternatives
    /// of a choice.
    pub const fn expects(self) -> &'static str {
        match self {
            ImpedanceField::BaseMva => "MVA",
            ImpedanceField::RPercent | ImpedanceField::XPercent | ImpedanceField::ZPercent => {
                "% on the impedance base"
            }
            ImpedanceField::XOverR => "ratio X/R",
            ImpedanceField::Resistance => "typical X/R or pure reactance",
            ImpedanceField::CoolingClass => "ONAN, ONAF or OFAF",
        }
    }

    /// Hard range of a numeric field, `None` for the two choices. The ranges
    /// are those of the field rules of section 19.3, item 8
    /// (`catalog().fields`); a test keeps the two equal. Units: MVA for the
    /// base, percent on the base for `R`, `X` and `Z`, dimensionless for
    /// X/R.
    ///
    /// | Field | Hard range |
    /// | --- | --- |
    /// | `baseMva` | 0.001 to 100 000 MVA |
    /// | `zPercent`, `xPercent` | above 0, at most 200 % |
    /// | `rPercent` | 0 to 10 % |
    /// | `xOverR` | above 0, at most 10 000 |
    pub const fn range(self) -> Option<FieldRange> {
        match self {
            ImpedanceField::BaseMva => Some(FieldRange {
                min: 0.001,
                min_inclusive: true,
                max: 100_000.0,
            }),
            ImpedanceField::XPercent | ImpedanceField::ZPercent => Some(FieldRange {
                min: 0.0,
                min_inclusive: false,
                max: 200.0,
            }),
            ImpedanceField::RPercent => Some(FieldRange {
                min: 0.0,
                min_inclusive: true,
                max: 10.0,
            }),
            ImpedanceField::XOverR => Some(FieldRange {
                min: 0.0,
                min_inclusive: false,
                max: 10_000.0,
            }),
            ImpedanceField::Resistance | ImpedanceField::CoolingClass => None,
        }
    }
}

/// Hard range of a numeric field of the impedance entry (sections 8.4 and
/// 19.3), in the unit of the field. Every field has a lower and an upper
/// bound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldRange {
    /// Lower bound.
    pub min: f64,
    /// True when the lower bound itself is allowed.
    pub min_inclusive: bool,
    /// Upper bound. The bound itself is allowed.
    pub max: f64,
}

impl FieldRange {
    /// True when `value` is finite and within the range (sections 8.4 and
    /// 19.3), `value` in the unit of the field.
    pub fn contains(&self, value: f64) -> bool {
        let above_min = if self.min_inclusive {
            value >= self.min
        } else {
            value > self.min
        };
        value.is_finite() && above_min && value <= self.max
    }
}

/// Why an entered value of the impedance entry cannot be used (sections 8.4
/// and 19.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldProblem {
    /// The value is NaN or infinite.
    NotFinite,
    /// The value is finite but outside the hard range of the field.
    OutOfRange {
        /// The value entered, in the unit of the field.
        value: f64,
        /// The hard range of the field, in the unit of the field.
        range: FieldRange,
    },
}

/// What is wrong with the entered `value` of the numeric field `field`
/// (section 19.3, item 1); `None` when it is finite and within the hard
/// range of the field.
fn problem_of(field: ImpedanceField, value: f64) -> Option<FieldProblem> {
    if !value.is_finite() {
        return Some(FieldProblem::NotFinite);
    }
    match field.range() {
        Some(range) if !range.contains(value) => Some(FieldProblem::OutOfRange { value, range }),
        _ => None,
    }
}

/// An entered value of the impedance entry that cannot be used (sections 8.4
/// and 19.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidImpedanceField {
    /// The field that holds the value.
    pub field: ImpedanceField,
    /// What is wrong with the value.
    pub problem: FieldProblem,
}

/// The impedance cannot be determined from the entry (section 8.4): inputs
/// are not entered, or entered values cannot be used, or both.
///
/// Both lists are complete and in a fixed order: the MVA base first, then
/// the fields of the entry. At least one of them is not empty. `missing`
/// makes the options that need the impedance `MissingInputs`; `invalid`
/// makes them `InvalidInputs` (sections 10.1 and 19.3).
#[derive(Debug, Clone, PartialEq)]
pub struct ImpedanceError {
    /// Inputs that are needed and not entered. A resistance assumption that
    /// is not chosen is named as [`ImpedanceField::Resistance`], a cooling
    /// class that is not chosen as [`ImpedanceField::CoolingClass`].
    pub missing: Vec<ImpedanceField>,
    /// Entered values that are not finite or outside the hard range of their
    /// field.
    pub invalid: Vec<InvalidImpedanceField>,
}

impl fmt::Display for ImpedanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the transformer impedance cannot be determined")?;
        if !self.missing.is_empty() {
            write!(f, "; not entered:")?;
            for (i, field) in self.missing.iter().enumerate() {
                write!(f, "{} {}", if i == 0 { "" } else { "," }, field.path())?;
            }
        }
        if !self.invalid.is_empty() {
            write!(f, "; not usable:")?;
            for (i, entry) in self.invalid.iter().enumerate() {
                write!(
                    f,
                    "{} {}",
                    if i == 0 { "" } else { "," },
                    entry.field.path()
                )?;
            }
        }
        Ok(())
    }
}

impl std::error::Error for ImpedanceError {}

// ---------------------------------------------------------------------------
// R and X from the entry
// ---------------------------------------------------------------------------

/// Complex impedance of a two-winding transformer or of one winding pair, as
/// determined by section 8.4, with what the report prints about its origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformerImpedance {
    /// MVA base of `r_pu` and `x_pu`: `baseMva` of the entry, three-phase
    /// MVA.
    pub base_mva: f64,
    /// Resistance in per unit on `base_mva`; zero or greater.
    pub r_pu: f64,
    /// Reactance in per unit on `base_mva`; zero or greater.
    pub x_pu: f64,
    /// Ratio of reactance to resistance (`ImpedanceUsed.xOverR`, section
    /// 8.4): as entered (`zAndXOverR`), as read from the typical curve
    /// (`zOnly` with `typicalXOverR`), or the quotient `X% / R%` of the
    /// entered values (`rAndX`). `None` when the resistance is zero
    /// (`pureReactance`, or `rAndX` with `R% = 0`), and for an `rAndX`
    /// entry whose `R%` is so small that the quotient is no finite number.
    /// Greater than zero when present.
    pub x_over_r: Option<f64>,
    /// The rule of the table of section 8.4 that produced `r_pu` and `x_pu`.
    pub source: ImpedanceSource,
    /// The reading of the typical X/R curve, when `source` is
    /// [`ImpedanceSource::TypicalXOverR`]: the lookup MVA and whether the
    /// end value was held.
    pub typical: Option<TypicalXOverR>,
}

impl TransformerImpedance {
    /// The impedance `R + jX` in per unit on [`Self::base_mva`] (section
    /// 8.4), as used by sections 8.5 and 8.6.
    pub fn z_pu(&self) -> Complex {
        Complex::new(self.r_pu, self.x_pu)
    }

    /// MVA used to read the typical X/R curve (section 8.4, step 1), three-
    /// phase MVA on an OFAF basis; `None` when the curve was not used.
    pub fn lookup_mva(&self) -> Option<f64> {
        self.typical.map(|typical| typical.lookup_mva)
    }

    /// True when the typical X/R curve was used and the lookup MVA is
    /// outside 2.5 MVA to 500 MVA, so that the end value was held: the
    /// condition of the diagnostic `typical-xr-out-of-range` (section 8.4,
    /// step 3).
    pub fn out_of_range(&self) -> bool {
        self.typical.is_some_and(|typical| typical.out_of_range)
    }
}

/// Collects the inputs that are not entered and the values that cannot be
/// used while the entry is read.
#[derive(Default)]
struct Findings {
    missing: Vec<ImpedanceField>,
    invalid: Vec<InvalidImpedanceField>,
}

impl Findings {
    /// The entered value of `field` when it is entered, finite and within
    /// the hard range of the field; otherwise `None`, after noting why.
    fn usable(&mut self, field: ImpedanceField, value: Option<f64>) -> Option<f64> {
        let Some(value) = value else {
            self.missing.push(field);
            return None;
        };
        match problem_of(field, value) {
            Some(problem) => {
                self.invalid.push(InvalidImpedanceField { field, problem });
                None
            }
            None => Some(value),
        }
    }
}

/// `R` and `X` in per unit from an impedance magnitude in percent and an X/R
/// ratio (section 8.4, entry `zAndXOverR`):
/// `R = (Z%/100) / sqrt(1 + (X/R)^2)`, `X = R x (X/R)`.
/// `z_percent` and `x_over_r` are within the hard ranges of their fields:
/// greater than zero, `Z%` at most 200 and X/R at most 10 000, so that the
/// square of the ratio is at most 1e8 and both results are finite.
fn r_and_x_from_ratio(z_percent: f64, x_over_r: f64) -> (f64, f64) {
    let r_pu = (z_percent / 100.0) / (1.0 + x_over_r * x_over_r).sqrt();
    let x_pu = r_pu * x_over_r;
    (r_pu, x_pu)
}

/// Resistance and reactance of a two-winding transformer, or of one winding
/// pair of a three-winding transformer, in per unit on the MVA base of the
/// entry (section 8.4, owner decision D3).
///
/// With `Z%`, `R%`, `X%` in percent on `baseMva`:
///
/// | Entry | `R`, `X` in per unit on `baseMva` | `source` |
/// | --- | --- | --- |
/// | `rAndX` | `R = R%/100`, `X = X%/100` | `EnteredRAndX` |
/// | `zAndXOverR` | `R = (Z%/100) / sqrt(1 + (X/R)^2)`, `X = R x (X/R)` | `EnteredZAndXOverR` |
/// | `zOnly`, `pureReactance` | `R = 0`, `X = Z%/100` | `PureReactance` |
/// | `zOnly`, `typicalXOverR` | X/R from [`typical_x_over_r`], then as `zAndXOverR` | `TypicalXOverR` |
///
/// The impedance is the nameplate value at the nominal ratio; it is not
/// corrected for the tap (section 8.3, rule 6).
///
/// Errors ([`ImpedanceError`], never a panic):
/// - `missing`: every needed input that is not entered: the base, the
///   percentages or the ratio of the entry, the resistance assumption of
///   `zOnly` (no default), the cooling class of `typicalXOverR`.
/// - `invalid`: every entered value that is not finite or outside the hard
///   range of its field ([`ImpedanceField::range`]): base from 0.001 to
///   100 000 MVA; `Z%` and `X%` greater than 0 and at most 200; `R%` from 0
///   to 10; X/R greater than 0 and at most 10 000.
pub fn transformer_impedance(data: &ImpedanceData) -> Result<TransformerImpedance, ImpedanceError> {
    let mut findings = Findings::default();
    let base_mva = findings.usable(ImpedanceField::BaseMva, data.base_mva);

    // (R, X, X/R, rule, curve reading) once every input of the entry is usable.
    type Parts = (
        f64,
        f64,
        Option<f64>,
        ImpedanceSource,
        Option<TypicalXOverR>,
    );
    let parts: Option<Parts> = match &data.entry {
        ImpedanceEntry::RAndX {
            r_percent,
            x_percent,
        } => {
            let r_percent = findings.usable(ImpedanceField::RPercent, *r_percent);
            let x_percent = findings.usable(ImpedanceField::XPercent, *x_percent);
            match (r_percent, x_percent) {
                (Some(r_percent), Some(x_percent)) => {
                    // The quotient X% / R% is reported as the X/R of the
                    // entry (section 8.4). None for R% = 0, nor for an R%
                    // so small that the quotient is no finite number
                    // (50 / 1e-320): 0 is within the hard range of R%.
                    let ratio = x_percent / r_percent;
                    let x_over_r = if ratio.is_finite() && ratio > 0.0 {
                        Some(ratio)
                    } else {
                        None
                    };
                    Some((
                        r_percent / 100.0,
                        x_percent / 100.0,
                        x_over_r,
                        ImpedanceSource::EnteredRAndX,
                        None,
                    ))
                }
                _ => None,
            }
        }
        ImpedanceEntry::ZAndXOverR {
            z_percent,
            x_over_r,
        } => {
            let z_percent = findings.usable(ImpedanceField::ZPercent, *z_percent);
            let x_over_r = findings.usable(ImpedanceField::XOverR, *x_over_r);
            match (z_percent, x_over_r) {
                (Some(z_percent), Some(x_over_r)) => {
                    let (r_pu, x_pu) = r_and_x_from_ratio(z_percent, x_over_r);
                    Some((
                        r_pu,
                        x_pu,
                        Some(x_over_r),
                        ImpedanceSource::EnteredZAndXOverR,
                        None,
                    ))
                }
                _ => None,
            }
        }
        ImpedanceEntry::ZOnly {
            z_percent,
            resistance,
        } => {
            let z_percent = findings.usable(ImpedanceField::ZPercent, *z_percent);
            match resistance {
                None => {
                    // Section 8.4: no default; the missing input names
                    // `impedance.entry.resistance`.
                    findings.missing.push(ImpedanceField::Resistance);
                    None
                }
                Some(ResistanceAssumption::PureReactance) => z_percent.map(|z_percent| {
                    (
                        0.0,
                        z_percent / 100.0,
                        None,
                        ImpedanceSource::PureReactance,
                        None,
                    )
                }),
                Some(ResistanceAssumption::TypicalXOverR { cooling_class }) => {
                    let typical = match (cooling_class, base_mva) {
                        (None, _) => {
                            findings.missing.push(ImpedanceField::CoolingClass);
                            None
                        }
                        // The base is already noted as missing or not usable.
                        (Some(_), None) => None,
                        (Some(cooling_class), Some(base_mva)) => {
                            Some(read_typical(base_mva, *cooling_class))
                        }
                    };
                    match (z_percent, typical) {
                        (Some(z_percent), Some(typical)) => {
                            let (r_pu, x_pu) = r_and_x_from_ratio(z_percent, typical.x_over_r);
                            Some((
                                r_pu,
                                x_pu,
                                Some(typical.x_over_r),
                                ImpedanceSource::TypicalXOverR,
                                Some(typical),
                            ))
                        }
                        _ => None,
                    }
                }
            }
        }
    };

    // `R` and `X` are finite and not negative for every usable entry: `R%`
    // is at most 10, `X%` and `Z%` are at most 200, and an X/R ratio between
    // zero and 10 000 only divides `Z%/100` between the two. Whatever is
    // not entered or cannot be used was noted above, so an error names an
    // input.
    match (base_mva, parts) {
        (Some(base_mva), Some((r_pu, x_pu, x_over_r, source, typical)))
            if findings.missing.is_empty() && findings.invalid.is_empty() =>
        {
            Ok(TransformerImpedance {
                base_mva,
                r_pu,
                x_pu,
                x_over_r,
                source,
                typical,
            })
        }
        _ => Err(ImpedanceError {
            missing: findings.missing,
            invalid: findings.invalid,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const SPEC: &str = include_str!("../../../../../spec/typical-xr.json");

    fn data(base_mva: Option<f64>, entry: ImpedanceEntry) -> ImpedanceData {
        ImpedanceData { base_mva, entry }
    }

    fn r_and_x(base: f64, r: f64, x: f64) -> ImpedanceData {
        data(
            Some(base),
            ImpedanceEntry::RAndX {
                r_percent: Some(r),
                x_percent: Some(x),
            },
        )
    }

    fn z_and_ratio(base: f64, z: f64, x_over_r: f64) -> ImpedanceData {
        data(
            Some(base),
            ImpedanceEntry::ZAndXOverR {
                z_percent: Some(z),
                x_over_r: Some(x_over_r),
            },
        )
    }

    fn z_only(base: f64, z: f64, resistance: Option<ResistanceAssumption>) -> ImpedanceData {
        data(
            Some(base),
            ImpedanceEntry::ZOnly {
                z_percent: Some(z),
                resistance,
            },
        )
    }

    fn typical(cooling_class: CoolingClass) -> Option<ResistanceAssumption> {
        Some(ResistanceAssumption::TypicalXOverR {
            cooling_class: Some(cooling_class),
        })
    }

    fn rel(a: f64, b: f64) -> f64 {
        ((a - b) / b).abs()
    }

    // -- data ---------------------------------------------------------------

    #[test]
    fn constants_equal_the_spec_file() {
        let spec: Value = serde_json::from_str(SPEC).expect("spec/typical-xr.json is valid JSON");

        let curve = spec["medium_curve"]
            .as_array()
            .expect("medium_curve is a list");
        assert_eq!(
            curve.len(),
            TYPICAL_XR_CURVE.len(),
            "number of curve points"
        );
        for (point, &(mva, x_over_r)) in curve.iter().zip(TYPICAL_XR_CURVE.iter()) {
            assert_eq!(point["mva"].as_f64(), Some(mva), "MVA of {point}");
            assert_eq!(point["x_over_r"].as_f64(), Some(x_over_r), "X/R of {point}");
        }

        let rows: Vec<(String, String, f64)> = spec["cooling_class_multipliers"]
            .as_array()
            .expect("cooling_class_multipliers is a list")
            .iter()
            .map(|row| {
                (
                    row["class"].as_str().expect("class").to_string(),
                    row["rating_mva"].as_str().expect("rating_mva").to_string(),
                    row["factor"].as_f64().expect("factor"),
                )
            })
            .collect();
        let expected = [
            ("ONAN", "all ratings", TYPICAL_XR_MULTIPLIER_ONAN),
            (
                "ONAF",
                "up to 14.9",
                TYPICAL_XR_MULTIPLIER_ONAF_BELOW_BOUNDARY,
            ),
            (
                "ONAF",
                "16 and up",
                TYPICAL_XR_MULTIPLIER_ONAF_FROM_BOUNDARY,
            ),
            ("OFAF", "all ratings", TYPICAL_XR_MULTIPLIER_OFAF),
        ];
        assert_eq!(rows.len(), expected.len(), "number of multiplier rows");
        for (row, (class, rating, factor)) in rows.iter().zip(expected) {
            assert_eq!(
                (row.0.as_str(), row.1.as_str(), row.2),
                (class, rating, factor)
            );
        }
        assert_eq!(TYPICAL_XR_ONAF_BOUNDARY_MVA, 16.0);

        // The range of the file is the range of the constants.
        let [first, .., last] = TYPICAL_XR_CURVE;
        assert_eq!(spec["usage"]["range_mva"][0].as_f64(), Some(first.0));
        assert_eq!(spec["usage"]["range_mva"][1].as_f64(), Some(last.0));
        assert_eq!(spec["usage"]["frequency_hz"].as_f64(), Some(60.0));
        let interpolation = spec["usage"]["interpolation"]
            .as_str()
            .expect("interpolation");
        assert!(interpolation.contains("log10(MVA)"), "{interpolation}");
    }

    #[test]
    fn curve_is_strictly_increasing() {
        for segment in TYPICAL_XR_CURVE.windows(2) {
            assert!(segment[0].0 < segment[1].0, "{segment:?}");
            assert!(segment[0].1 < segment[1].1, "{segment:?}");
        }
    }

    #[test]
    fn field_ranges_equal_the_catalogue() {
        let specs = crate::catalog::field_specs();
        let numeric = [
            ImpedanceField::BaseMva,
            ImpedanceField::RPercent,
            ImpedanceField::XPercent,
            ImpedanceField::ZPercent,
            ImpedanceField::XOverR,
        ];
        for prefix in [
            "component.impedance",
            "component.z12",
            "component.z13",
            "component.z23",
        ] {
            for field in numeric {
                let path = format!("{prefix}.{}", field.path());
                let spec = specs
                    .iter()
                    .find(|spec| spec.path == path)
                    .unwrap_or_else(|| panic!("no field rule for {path}"));
                let range = field.range().expect("numeric field has a range");
                assert_eq!(spec.min, Some(range.min), "{path} min");
                assert_eq!(
                    spec.min_inclusive, range.min_inclusive,
                    "{path} min inclusive"
                );
                // Every field has an upper bound, and the bound is allowed.
                assert_eq!(spec.max, Some(range.max), "{path} max");
                assert!(spec.max_inclusive, "{path} max inclusive");
                assert!(
                    spec.allowed.is_empty(),
                    "{path} has a list of allowed values"
                );
            }
        }
        assert_eq!(ImpedanceField::Resistance.range(), None);
        assert_eq!(ImpedanceField::CoolingClass.range(), None);
        // The ranges as section 19.3, item 8, has them: (min, min allowed,
        // max).
        let range = |field: ImpedanceField| {
            let range = field.range().expect("numeric field has a range");
            (range.min, range.min_inclusive, range.max)
        };
        assert_eq!(range(ImpedanceField::BaseMva), (0.001, true, 100_000.0));
        assert_eq!(range(ImpedanceField::ZPercent), (0.0, false, 200.0));
        assert_eq!(range(ImpedanceField::XPercent), (0.0, false, 200.0));
        assert_eq!(range(ImpedanceField::RPercent), (0.0, true, 10.0));
        assert_eq!(range(ImpedanceField::XOverR), (0.0, false, 10_000.0));
    }

    #[test]
    fn field_paths_kinds_and_expected_entries() {
        use ImpedanceField::*;
        // (field, path, kind of the missing input, what is expected there).
        // The last column is text that a person reads (section 17.3,
        // `MissingInput.expects`): the unit of a value, the alternatives of
        // a choice. It is held word for word.
        let expected = [
            (BaseMva, "baseMva", MissingKind::Value, "MVA"),
            (
                RPercent,
                "entry.rPercent",
                MissingKind::Value,
                "% on the impedance base",
            ),
            (
                XPercent,
                "entry.xPercent",
                MissingKind::Value,
                "% on the impedance base",
            ),
            (
                ZPercent,
                "entry.zPercent",
                MissingKind::Value,
                "% on the impedance base",
            ),
            (XOverR, "entry.xOverR", MissingKind::Value, "ratio X/R"),
            (
                Resistance,
                "entry.resistance",
                MissingKind::Choice,
                "typical X/R or pure reactance",
            ),
            (
                CoolingClass,
                "entry.resistance.coolingClass",
                MissingKind::Choice,
                "ONAN, ONAF or OFAF",
            ),
        ];
        for (field, path, kind, expects) in expected {
            assert_eq!(field.path(), path);
            assert_eq!(field.missing_kind(), kind, "{path}");
            assert_eq!(field.expects(), expects, "{path}");
        }
        // The unit of a value is the unit of its field rule (section 19.3).
        let specs = crate::catalog::field_specs();
        for (field, unit) in [
            (BaseMva, "MVA"),
            (RPercent, "%"),
            (XPercent, "%"),
            (ZPercent, "%"),
        ] {
            let path = format!("component.impedance.{}", field.path());
            let spec = specs
                .iter()
                .find(|spec| spec.path == path)
                .unwrap_or_else(|| panic!("no field rule for {path}"));
            assert_eq!(spec.unit, unit, "{path}");
            assert!(field.expects().starts_with(unit), "{path}");
        }
    }

    #[test]
    fn field_paths_are_the_keys_of_the_saved_file() {
        // Every path must address the field in the JSON form of the model.
        let full = ImpedanceData {
            base_mva: Some(100.0),
            entry: ImpedanceEntry::ZOnly {
                z_percent: Some(8.0),
                resistance: typical(CoolingClass::Onaf),
            },
        };
        let json = serde_json::to_value(&full).unwrap();
        assert_eq!(json["baseMva"], 100.0);
        assert_eq!(json["entry"]["zPercent"], 8.0);
        assert!(json["entry"]["resistance"].is_object());
        assert_eq!(json["entry"]["resistance"]["coolingClass"], "onaf");
        let json = serde_json::to_value(r_and_x(100.0, 0.3, 8.0)).unwrap();
        assert_eq!(json["entry"]["rPercent"], 0.3);
        assert_eq!(json["entry"]["xPercent"], 8.0);
        let json = serde_json::to_value(z_and_ratio(100.0, 8.0, 30.0)).unwrap();
        assert_eq!(json["entry"]["zPercent"], 8.0);
        assert_eq!(json["entry"]["xOverR"], 30.0);
    }

    // -- typical X/R ----------------------------------------------------------

    #[test]
    fn typical_ratio_at_each_curve_point() {
        // OFAF: multiplier 1.00, the lookup MVA is the base.
        for &(mva, x_over_r) in TYPICAL_XR_CURVE.iter() {
            let t = typical_x_over_r(mva, CoolingClass::Ofaf).unwrap();
            assert_eq!(t.multiplier, 1.0);
            assert_eq!(t.lookup_mva, mva);
            assert_eq!(t.x_over_r, x_over_r, "at {mva} MVA");
            assert!(!t.out_of_range);
        }
    }

    #[test]
    fn typical_ratio_between_curve_points() {
        // Linear in log10(MVA): at the geometric mean of two neighbouring
        // points the ratio is the arithmetic mean of their ratios.
        for segment in TYPICAL_XR_CURVE.windows(2) {
            let (lower, upper) = (segment[0], segment[1]);
            let mva = (lower.0 * upper.0).sqrt();
            let t = typical_x_over_r(mva, CoolingClass::Ofaf).unwrap();
            let mean = (lower.1 + upper.1) / 2.0;
            assert!(
                (t.x_over_r - mean).abs() < 1e-13,
                "{mva}: {} vs {mean}",
                t.x_over_r
            );
            assert!(!t.out_of_range);
        }
        // The definition of section 8.4, step 2,
        // x0 + (x1 - x0) (log10 m - log10 m0) / (log10 m1 - log10 m0),
        // evaluated outside this code with 60-digit decimals. 22, 27, 90
        // and 110 MVA lie in the four segments that end at 25 MVA (19.8)
        // and at 100 MVA (32.3).
        let expected = [
            (2.75, 9.709_103_479_545_29),
            (3.5, 10.114_334_773_819_591),
            (8.0, 12.514_075_635_031_945),
            (11.0, 14.122_758_698_863_22),
            (17.5, 17.118_090_175_643_05),
            (22.0, 18.768_824_922_958_28),
            (27.0, 20.433_175_603_226_42),
            (33.0, 22.095_129_253_557_225),
            (90.0, 31.274_529_621_092_88),
            (110.0, 33.239_674_905_837_9),
            (180.0, 38.364_657_794_781_4),
            (350.0, 45.353_927_110_192_025),
            (450.0, 47.597_319_951_379_21),
        ];
        for (mva, x_over_r) in expected {
            let t = typical_x_over_r(mva, CoolingClass::Ofaf).unwrap();
            assert!(
                (t.x_over_r - x_over_r).abs() < 1e-12,
                "{mva}: {}",
                t.x_over_r
            );
        }
    }

    #[test]
    fn typical_ratio_has_the_same_bits_on_every_platform() {
        use CoolingClass::{Ofaf, Onaf, Onan};
        // With log10 of the platform the first line gave ...1e7e on x86-64
        // Linux and ...1e7f on wasm32, and the last one ...8963 and ...8964.
        //
        // (class, base MVA, bits of X/R, X/R by the definition of section
        // 8.4). The bits are those the kernel returns with the logarithm
        // of `calc::math` (the crate `libm` at the version pinned in
        // `Cargo.lock`). The last column is
        // x0 + (x1 - x0) (log10 m - log10 m0) / (log10 m1 - log10 m0) with
        // decimals of 60 digits or more, written here to the digits an f64
        // holds. Each pattern is the double nearest to that value or the
        // one next to it.
        //
        // Until the kernel took its logarithm from `calc::math` it summed
        // a series of its own. Of the 24 patterns here that lie outside
        // the four segments named next, one differs from that series:
        // 45 MVA, which is now the correctly rounded value (it was the
        // double above it, 0.51 units in the last place away).
        //
        // Seven readings lie in the four segments that end at 25 MVA and
        // at 100 MVA, the two points that the second reading of the figure
        // moved (19.7 to 19.8, 32.2 to 32.3): ONAN 12 and 60, ONAF 15.999,
        // and 22.5, 27.5, 87.5 and 112.5 MVA. Their patterns and values
        // are those of the curve as it is now.
        let by_class: [(CoolingClass, f64, u64, f64); 8] = [
            (Onan, 12.0, 0x403204203e674d77, 18.016_117_000_789_986),
            (Onan, 10.0, 0x4030cf1df2edff71, 16.809_050_734_620_033),
            (Onan, 60.0, 0x404028ebe1de6b12, 32.319_698_556_521_09),
            (Onan, 299.0, 0x404831e47532fd4a, 48.389_784_479_043_17),
            (Onaf, 10.0, 0x402e95351938877b, 15.291_420_734_549_083),
            (Onaf, 14.9, 0x4031f075582e657a, 17.939_290_534_331_554),
            (Onaf, 15.999, 0x40327ff9f503a1f5, 18.499_907_792_460_323),
            (Onan, 199.0, 0x40466a7557f18964, 44.831_706_040_323_1),
        ];
        // One reading inside every segment of the curve, on an OFAF base
        // (the lookup MVA is the base): (MVA, bits of X/R, X/R by the
        // definition).
        let by_segment: [(f64, u64, f64); 23] = [
            (2.75, 0x40236b0f9c7c40ef, 9.709_103_479_545_29),
            (3.5, 0x40243a8a1664b38f, 10.114_334_773_819_59),
            (4.5, 0x402556c6b25de687, 10.669_484_685_862_03),
            (5.5, 0x402685d3839b512a, 11.261_379_349_431_61),
            (6.75, 0x4027bd2d18c44ced, 11.869_484_685_862_028),
            (8.75, 0x4029e67ce7fa0e0c, 12.950_171_708_368_565),
            (11.0, 0x402c3eda3a69d588, 14.122_758_698_863_223),
            (13.5, 0x402ec893d5fc6a55, 15.391_752_898_275_778),
            (17.5, 0x40311e3b28625da5, 17.118_090_175_643_05),
            (22.5, 0x4032f339fb45877b, 18.950_103_477_930_933),
            (27.5, 0x4034958a1235c68d, 20.584_138_048_294_834),
            (35.0, 0x40369604a9948111, 22.586_008_642_917_538),
            (45.0, 0x4038cef6d859a697, 24.808_454_057_586_086),
            (55.0, 0x403ab04df954d6c8, 26.688_689_788_067_478),
            (67.5, 0x403c8e406c8624c1, 28.555_670_531_034_37),
            (87.5, 0x403f00168193a7a5, 31.000_343_416_737_13),
            (112.5, 0x4040bb09d549c76a, 33.461_237_584_137_805),
            (137.5, 0x4041bf2289d38d1b, 35.493_241_527_840_13),
            (175.0, 0x404307d1f1c9824a, 38.061_094_497_101_82),
            (225.0, 0x40446226a783afa7, 40.766_804_637_241_24),
            (275.0, 0x40457255bd06c04e, 42.893_241_527_840_125),
            (350.0, 0x4046ad4d7bc9b8a5, 45.353_927_110_192_025),
            (450.0, 0x4047cc74faec3605, 47.597_319_951_379_21),
        ];
        for (&(mva, _, _), segment) in by_segment.iter().zip(TYPICAL_XR_CURVE.windows(2)) {
            assert!(segment[0].0 < mva && mva < segment[1].0, "{mva}");
        }
        let readings = by_class
            .into_iter()
            .chain(by_segment.map(|(mva, bits, exact)| (Ofaf, mva, bits, exact)));
        for (class, base, bits, exact) in readings {
            let t = typical_x_over_r(base, class).unwrap();
            assert_eq!(
                t.x_over_r.to_bits(),
                bits,
                "{class:?} {base}: {}",
                t.x_over_r
            );
            // The definition is met to a relative error of one f64::EPSILON,
            // which is at most two units in the last place.
            assert!(
                (t.x_over_r - exact).abs() <= f64::EPSILON * exact,
                "{class:?} {base}"
            );
        }
    }

    #[test]
    fn interpolation_position_is_that_of_the_logarithm() {
        // The position as the kernel forms it against the definition as
        // section 8.4 writes it, with the logarithms of the MVA values:
        // every segment, 200 positions each. Both logarithms are those of
        // `calc::math`; the two forms round differently, hence the
        // tolerance.
        for segment in TYPICAL_XR_CURVE.windows(2) {
            let (lower, upper) = (segment[0].0, segment[1].0);
            for step in 1..200 {
                let mva = lower + (upper - lower) * f64::from(step) / 200.0;
                let ours = log_ratio(lower, mva) / log_ratio(lower, upper);
                let reference =
                    (math::ln(mva) - math::ln(lower)) / (math::ln(upper) - math::ln(lower));
                assert!(
                    (ours - reference).abs() < 2e-14,
                    "{lower} {mva} {upper}: {ours} {reference}"
                );
            }
        }
        // The logarithm itself, at the widest segment:
        // ln(4/3) = 0.28768207245178093.
        assert!((log_ratio(3.0, 4.0) - 0.287_682_072_451_780_93).abs() < 2e-16);
        assert_eq!(log_ratio(7.5, 7.5), 0.0);
    }

    #[test]
    fn typical_ratio_at_the_ends_and_outside() {
        let [first, .., last] = TYPICAL_XR_CURVE;
        assert_eq!((first, last), ((2.5, 9.5), (500.0, 48.4)));

        // At the ends: within the curve, not flagged.
        let t = typical_x_over_r(2.5, CoolingClass::Ofaf).unwrap();
        assert_eq!((t.x_over_r, t.out_of_range), (9.5, false));
        let t = typical_x_over_r(500.0, CoolingClass::Ofaf).unwrap();
        assert_eq!((t.x_over_r, t.out_of_range), (48.4, false));

        // Below 2.5 MVA: the first value is held and flagged, down to the
        // smallest base of the field rule.
        for mva in [2.4999, 2.0, 1.0, 0.075, 0.001] {
            let t = typical_x_over_r(mva, CoolingClass::Ofaf).unwrap();
            assert_eq!((t.x_over_r, t.out_of_range), (9.5, true), "{mva}");
            assert_eq!(t.lookup_mva, mva);
        }
        // Above 500 MVA: the last value is held and flagged, up to the
        // largest base of the field rule.
        for mva in [500.0001, 501.0, 903.0, 1508.01, 100_000.0] {
            let t = typical_x_over_r(mva, CoolingClass::Ofaf).unwrap();
            assert_eq!((t.x_over_r, t.out_of_range), (48.4, true), "{mva}");
            assert_eq!(t.lookup_mva, mva);
        }
        // The largest lookup MVA there is: 100 000 MVA x 1.67.
        let t = typical_x_over_r(100_000.0, CoolingClass::Onan).unwrap();
        assert_eq!((t.x_over_r, t.out_of_range), (48.4, true));
        assert!(rel(t.lookup_mva, 167_000.0) < 1e-15);
        // Just inside the ends: interpolated, not flagged.
        let t = typical_x_over_r(2.500_000_1, CoolingClass::Ofaf).unwrap();
        assert!(t.x_over_r > 9.5 && t.x_over_r < 9.500_001 && !t.out_of_range);
        let t = typical_x_over_r(499.999_9, CoolingClass::Ofaf).unwrap();
        assert!(t.x_over_r < 48.4 && t.x_over_r > 48.399_99 && !t.out_of_range);
    }

    #[test]
    fn the_lookup_mva_as_computed_decides_at_the_ends() {
        // Section 8.4, step 3: the number compared with 2.5 and 500 is the
        // product of base and multiplier as computed in double precision.
        //
        // ONAN base 1.4970059880239521 MVA: the product with 1.67 is
        // exactly 2.5 in double precision (the product of the two doubles
        // without rounding is below 2.5 by about one part in 10^16). The
        // lookup MVA is 2.5, a point of the curve: not flagged.
        let t = typical_x_over_r(1.497_005_988_023_952_1, CoolingClass::Onan).unwrap();
        assert_eq!(t.lookup_mva, 2.5);
        assert_eq!((t.x_over_r, t.out_of_range), (9.5, false));
        // The next smaller base, 1.497005988023952 MVA: the product is
        // 2.4999999999999996, below the curve: the end value is held and
        // flagged. X/R is 9.5 on both sides.
        let base = f64::from_bits(1.497_005_988_023_952_1_f64.to_bits() - 1);
        let t = typical_x_over_r(base, CoolingClass::Onan).unwrap();
        assert_eq!(t.lookup_mva, 2.499_999_999_999_999_6);
        assert_eq!((t.x_over_r, t.out_of_range), (9.5, true));
        // ONAF base 400 MVA: 400 x 1.25 = 500 exactly, the last point of
        // the curve; the next larger base is above it.
        let t = typical_x_over_r(400.0, CoolingClass::Onaf).unwrap();
        assert_eq!(
            (t.lookup_mva, t.x_over_r, t.out_of_range),
            (500.0, 48.4, false)
        );
        let base = f64::from_bits(400.0_f64.to_bits() + 1);
        let t = typical_x_over_r(base, CoolingClass::Onaf).unwrap();
        assert!(t.lookup_mva > 500.0);
        assert_eq!((t.x_over_r, t.out_of_range), (48.4, true));
    }

    #[test]
    fn typical_ratio_for_each_cooling_class() {
        use CoolingClass::{Ofaf, Onaf, Onan};
        // (class, base MVA, multiplier, lookup MVA, held at an end, X/R):
        // steps 1 to 3 of section 8.4 carried out outside this code with
        // 60-digit decimals, the multipliers taken from the text of the
        // section.
        let expected = [
            (Onan, 1.0, 1.67, 1.67, true, 9.5),
            (Onan, 1.4, 1.67, 2.338, true, 9.5),
            (Onan, 10.0, 1.67, 16.7, false, 16.809_050_734_620_033),
            (Onan, 12.0, 1.67, 20.04, false, 18.016_117_000_789_986),
            (Onan, 60.0, 1.67, 100.2, false, 32.319_698_556_521_09),
            (Onan, 299.0, 1.67, 499.33, false, 48.389_784_479_043_17),
            (Onan, 300.0, 1.67, 501.0, true, 48.4),
            (Onan, 903.0, 1.67, 1508.01, true, 48.4),
            (Onaf, 1.5, 1.33, 1.995, true, 9.5),
            (Onaf, 10.0, 1.33, 13.3, false, 15.291_420_734_549_082),
            (Onaf, 14.9, 1.33, 19.817, false, 17.939_290_534_331_55),
            (Onaf, 15.0, 1.33, 19.95, false, 17.983_468_043_823_89),
            (Onaf, 15.999, 1.33, 21.278_67, false, 18.499_907_792_460_323),
            (Onaf, 16.0, 1.25, 20.0, false, 18.0),
            (Onaf, 20.0, 1.25, 25.0, false, 19.8),
            (Onaf, 80.0, 1.25, 100.0, false, 32.3),
            (Onaf, 400.0, 1.25, 500.0, false, 48.4),
            (Onaf, 401.0, 1.25, 501.25, true, 48.4),
            (Ofaf, 2.0, 1.0, 2.0, true, 9.5),
            (Ofaf, 2.5, 1.0, 2.5, false, 9.5),
            (Ofaf, 20.0, 1.0, 20.0, false, 18.0),
            (Ofaf, 25.0, 1.0, 25.0, false, 19.8),
            (Ofaf, 45.0, 1.0, 45.0, false, 24.808_454_057_586_09),
            (Ofaf, 100.0, 1.0, 100.0, false, 32.3),
            (Ofaf, 500.0, 1.0, 500.0, false, 48.4),
            (Ofaf, 903.0, 1.0, 903.0, true, 48.4),
        ];
        for (class, base, multiplier, lookup, held, x_over_r) in expected {
            let t = typical_x_over_r(base, class).unwrap();
            assert_eq!(t.multiplier, multiplier, "{class:?} {base}");
            assert!(
                rel(t.lookup_mva, lookup) < 1e-15,
                "{class:?} {base}: {}",
                t.lookup_mva
            );
            assert_eq!(t.lookup_mva, base * multiplier);
            assert_eq!(t.out_of_range, held, "{class:?} {base}");
            assert!(
                (t.x_over_r - x_over_r).abs() < 1e-12,
                "{class:?} {base}: {}",
                t.x_over_r
            );
        }
    }

    #[test]
    fn onaf_multiplier_changes_at_16_mva_of_the_base() {
        let below = typical_x_over_r(15.999_999, CoolingClass::Onaf).unwrap();
        let at = typical_x_over_r(16.0, CoolingClass::Onaf).unwrap();
        let above = typical_x_over_r(16.000_001, CoolingClass::Onaf).unwrap();
        assert_eq!(below.multiplier, 1.33);
        assert_eq!(at.multiplier, 1.25);
        assert_eq!(above.multiplier, 1.25);
        // The other classes do not depend on the base.
        for base in [0.1, 15.0, 16.0, 17.0, 1000.0] {
            assert_eq!(
                typical_x_over_r(base, CoolingClass::Onan)
                    .unwrap()
                    .multiplier,
                1.67
            );
            assert_eq!(
                typical_x_over_r(base, CoolingClass::Ofaf)
                    .unwrap()
                    .multiplier,
                1.0
            );
        }
        // The larger multiplier gives the larger lookup MVA and X/R.
        assert!(below.x_over_r > at.x_over_r);
    }

    #[test]
    fn typical_ratio_never_decreases_with_size_and_is_continuous() {
        // Sweep of the lookup MVA from 1 to 1000 in steps of 0.1 %.
        let mut mva = 1.0;
        let mut previous = typical_x_over_r(mva, CoolingClass::Ofaf).unwrap().x_over_r;
        while mva < 1000.0 {
            mva *= 1.001;
            let t = typical_x_over_r(mva, CoolingClass::Ofaf).unwrap();
            assert!(t.x_over_r.is_finite());
            assert!(t.x_over_r >= previous, "{mva}");
            // Steepest segment: 1.5 in X/R over a factor 1.25 in MVA.
            assert!(t.x_over_r - previous < 0.02, "{mva}");
            assert!((9.5..=48.4).contains(&t.x_over_r));
            previous = t.x_over_r;
        }
        // Continuity at every curve point, from both sides.
        for &(point, x_over_r) in TYPICAL_XR_CURVE.iter() {
            for mva in [point * (1.0 - 1e-12), point * (1.0 + 1e-12)] {
                let t = typical_x_over_r(mva, CoolingClass::Ofaf).unwrap();
                assert!((t.x_over_r - x_over_r).abs() < 1e-9, "{mva}");
            }
        }
    }

    #[test]
    fn typical_ratio_rejects_an_unusable_base() {
        // The base is the field `baseMva`: 0.001 to 100 000 MVA (section
        // 19.3, item 8). A base outside it has no reading.
        let range = ImpedanceField::BaseMva.range().unwrap();
        for class in [CoolingClass::Onan, CoolingClass::Onaf, CoolingClass::Ofaf] {
            for base in [
                0.0,
                -25.0,
                0.000_999,
                f64::MIN_POSITIVE,
                100_000.01,
                1e9,
                f64::MAX,
            ] {
                assert_eq!(
                    typical_x_over_r(base, class),
                    Err(FieldProblem::OutOfRange { value: base, range }),
                    "{class:?} {base}"
                );
            }
            for base in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(
                    typical_x_over_r(base, class),
                    Err(FieldProblem::NotFinite),
                    "{class:?} {base}"
                );
            }
            // The two ends of the range are read.
            for base in [0.001, 100_000.0] {
                let t = typical_x_over_r(base, class).unwrap();
                assert!(
                    t.out_of_range && t.lookup_mva.is_finite(),
                    "{class:?} {base}"
                );
            }
        }
    }

    // -- R and X --------------------------------------------------------------

    #[test]
    fn entry_r_and_x() {
        let z = transformer_impedance(&r_and_x(100.0, 0.25, 12.0)).unwrap();
        assert_eq!(z.base_mva, 100.0);
        assert_eq!(z.r_pu, 0.25 / 100.0);
        assert_eq!(z.x_pu, 12.0 / 100.0);
        assert_eq!(z.x_over_r, Some(48.0));
        assert_eq!(z.source, ImpedanceSource::EnteredRAndX);
        assert_eq!(z.typical, None);
        assert_eq!(z.lookup_mva(), None);
        assert!(!z.out_of_range());
        assert_eq!(z.z_pu(), Complex::new(0.0025, 0.12));

        // No resistance: a pure reactance, no ratio.
        let z = transformer_impedance(&r_and_x(903.0, 0.0, 12.14)).unwrap();
        assert_eq!((z.r_pu, z.x_pu, z.x_over_r), (0.0, 12.14 / 100.0, None));
        assert!((z.x_pu - 0.1214).abs() < 1e-16);
        // Limits of the ranges are accepted.
        let z = transformer_impedance(&r_and_x(1.0, 10.0, 50.0)).unwrap();
        assert_eq!((z.r_pu, z.x_pu, z.x_over_r), (0.1, 0.5, Some(5.0)));
        for base in [0.001, 100_000.0] {
            let z = transformer_impedance(&r_and_x(base, 0.25, 12.0)).unwrap();
            assert_eq!((z.base_mva, z.r_pu, z.x_pu), (base, 0.0025, 0.12));
        }
    }

    #[test]
    fn entry_r_and_x_reports_the_quotient_as_the_ratio() {
        // Section 8.4, `ImpedanceUsed.xOverR`: for an `rAndX` entry the
        // quotient X% / R% of the entered values.
        let z = transformer_impedance(&r_and_x(100.0, 0.4, 10.0)).unwrap();
        assert_eq!(z.x_over_r, Some(25.0));
        let z = transformer_impedance(&r_and_x(100.0, 2.0, 1.0)).unwrap();
        assert_eq!(z.x_over_r, Some(0.5));
        // R% = 0: there is no quotient, and none is reported.
        let z = transformer_impedance(&r_and_x(100.0, 0.0, 10.0)).unwrap();
        assert_eq!((z.r_pu, z.x_pu, z.x_over_r), (0.0, 0.1, None));
        // 0 is within the hard range of R%, and so is every number down to
        // it: 50 / 1e-320 is no finite number, and no ratio is reported. R
        // and X are those entered.
        let z = transformer_impedance(&r_and_x(100.0, 1e-320, 50.0)).unwrap();
        assert_eq!((z.r_pu, z.x_pu, z.x_over_r), (1e-322, 0.5, None));
        // A very small R% whose quotient is finite is reported as it is.
        let z = transformer_impedance(&r_and_x(100.0, 1e-300, 50.0)).unwrap();
        assert_eq!(z.x_over_r, Some(50.0 / 1e-300));
    }

    #[test]
    fn entry_z_and_x_over_r() {
        // (Z %, X/R, R pu, X pu): R = (Z/100) / sqrt(1 + (X/R)^2) and
        // X = R (X/R), evaluated outside this code with 60-digit decimals.
        let expected = [
            (
                12.14,
                48.4,
                0.002_507_729_265_910_795_8,
                0.121_374_096_470_082_52,
            ),
            (
                10.0,
                30.0,
                0.003_331_483_023_263_848,
                0.099_944_490_697_915_44,
            ),
            (
                6.5,
                12.0,
                0.005_397_956_190_493_098,
                0.064_775_474_285_917_18,
            ),
            (8.0, 0.75, 0.064, 0.048),
        ];
        for (z_percent, x_over_r, r_pu, x_pu) in expected {
            let z = transformer_impedance(&z_and_ratio(250.0, z_percent, x_over_r)).unwrap();
            assert!(
                rel(z.r_pu, r_pu) < 1e-15,
                "{z_percent} {x_over_r}: {}",
                z.r_pu
            );
            assert!(
                rel(z.x_pu, x_pu) < 1e-15,
                "{z_percent} {x_over_r}: {}",
                z.x_pu
            );
            assert_eq!(z.x_over_r, Some(x_over_r));
            assert_eq!(z.source, ImpedanceSource::EnteredZAndXOverR);
            assert_eq!(z.typical, None);
            assert_eq!(z.base_mva, 250.0);
            // The magnitude is the entered one and the ratio is the entered one.
            assert!(rel(z.z_pu().abs(), z_percent / 100.0) < 1e-15);
            assert!(rel(z.x_pu / z.r_pu, x_over_r) < 1e-15);
        }
        // The same on every platform, bit for bit: (Z %, X/R, bits of R,
        // bits of X), found outside this code by carrying out the two
        // formulas in IEEE doubles in the order they are written, X from R.
        // Formed as (Z/100) (X/R) / sqrt(...), X comes out one place lower
        // in the second and fifth line and one place higher in the last.
        let bits: [(f64, f64, u64, u64); 6] = [
            (12.14, 48.4, 0x3f648b16e5e5dbe5, 0x3fbf125f6eeba964),
            (10.0, 30.0, 0x3f6b4aa0543a2466, 0x3fb995f64ef68220),
            (6.5, 12.0, 0x3f761c2ad4dac2fa, 0x3fb095201fa4123c),
            (8.0, 0.75, 0x3fb0624dd2f1a9fc, 0x3fa89374bc6a7efa),
            (12.14, 20.0, 0x3f78d4ea465e0e6f, 0x3fbf0a24d7f5920b),
            (9.0, 17.0, 0x3f75a5b48becb58d, 0x3fb7000fd4ab80e6),
        ];
        for (z_percent, x_over_r, r_bits, x_bits) in bits {
            let z = transformer_impedance(&z_and_ratio(250.0, z_percent, x_over_r)).unwrap();
            assert_eq!(
                (z.r_pu.to_bits(), z.x_pu.to_bits()),
                (r_bits, x_bits),
                "{z_percent} {x_over_r}: {} {}",
                z.r_pu,
                z.x_pu
            );
        }
        // docs/calculation-basis.md, effect of the resistance on the
        // standard's example: 12.14 % with X/R = 40 is R = 0.003034 and
        // X = 0.121362 per unit.
        let z = transformer_impedance(&z_and_ratio(903.0, 12.14, 40.0)).unwrap();
        assert_eq!(format!("{:.6} {:.6}", z.r_pu, z.x_pu), "0.003034 0.121362");
    }

    #[test]
    fn entry_z_and_x_over_r_at_extreme_ratios() {
        // The largest ratio of the field rule, 10 000: nearly all of Z is
        // reactance. R = 0.1 / sqrt(1 + 1e8) = 9.99999995e-6 and
        // X = 0.1 x (1 - 5e-9) per unit (own calculation, from
        // sqrt(1 + 1e8) = 1e4 x (1 + 5e-9)).
        let z = transformer_impedance(&z_and_ratio(100.0, 10.0, 10_000.0)).unwrap();
        assert!(rel(z.r_pu, 9.999_999_95e-6) < 1e-9, "{}", z.r_pu);
        assert!(rel(z.x_pu, 0.1 * (1.0 - 5e-9)) < 1e-12, "{}", z.x_pu);
        assert!(z.x_pu < 0.1);
        // Very small ratio: all of Z is resistance.
        for x_over_r in [1e-8, 1e-100, 1e-200, 1e-300, f64::MIN_POSITIVE] {
            let z = transformer_impedance(&z_and_ratio(100.0, 10.0, x_over_r)).unwrap();
            assert!(rel(z.r_pu, 0.1) < 1e-14, "{x_over_r}: {}", z.r_pu);
            assert!(z.x_pu >= 0.0 && z.x_pu < 1e-8, "{x_over_r}: {}", z.x_pu);
        }
        // From end to end of both hard ranges (Z % from the smallest number
        // above 0 to 200, X/R from the smallest number above 0 to 10 000), R
        // and X are finite, not negative and not above Z%/100:
        // `transformer_impedance` returns them without a further check. The
        // allowance of 1e-15 is for a resistance below the smallest normal
        // number, which f64 holds with few digits.
        let ends = [5e-324, f64::MIN_POSITIVE, 1e-300, 1e-10, 12.14, 50.0, 200.0];
        let ratios = [
            5e-324,
            f64::MIN_POSITIVE,
            1e-200,
            1.0,
            48.4,
            100.0,
            9_999.999,
            10_000.0,
        ];
        for z_percent in ends {
            for x_over_r in ratios {
                let z = transformer_impedance(&z_and_ratio(100.0, z_percent, x_over_r)).unwrap();
                let most = z_percent / 100.0 * (1.0 + 4.0 * f64::EPSILON) + 1e-15;
                for part in [z.r_pu, z.x_pu] {
                    assert!(
                        part.is_finite() && part >= 0.0 && part <= most,
                        "{z_percent} {x_over_r}: {z:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn entry_z_only_pure_reactance() {
        // The GSU of the worked examples of the standard: 12.14 % on 903 MVA.
        let z = transformer_impedance(&z_only(
            903.0,
            12.14,
            Some(ResistanceAssumption::PureReactance),
        ))
        .unwrap();
        assert_eq!(z.base_mva, 903.0);
        assert_eq!(z.r_pu, 0.0);
        assert_eq!(z.x_pu, 12.14 / 100.0);
        assert_eq!(z.x_over_r, None);
        assert_eq!(z.source, ImpedanceSource::PureReactance);
        assert_eq!(z.typical, None);
        assert!(!z.out_of_range());
        assert_eq!(z.z_pu(), Complex::new(0.0, 12.14 / 100.0));
        assert!((z.x_pu - 0.1214).abs() < 1e-16);
    }

    #[test]
    fn entry_z_only_typical_ratio() {
        use CoolingClass::{Ofaf, Onaf, Onan};
        // (Z %, base MVA, class, lookup MVA, held, X/R, R pu, X pu): the
        // curve reading of section 8.4, then R and X as for `zAndXOverR`,
        // evaluated outside this code with 60-digit decimals.
        let expected = [
            (
                12.14,
                903.0,
                Ofaf,
                903.0,
                true,
                48.4,
                0.002_507_729_265_910_795_8,
                0.121_374_096_470_082_52,
            ),
            (
                8.0,
                45.0,
                Onaf,
                56.25,
                false,
                26.898_230_862_750_573,
                0.002_972_120_061_870_076,
                0.079_944_771_575_993_82,
            ),
            (
                5.75,
                2.0,
                Onan,
                3.34,
                false,
                10.049_273_838_867_375,
                0.005_693_685_964_992_27,
                0.057_217_409_414_723_16,
            ),
            (
                7.0,
                12.0,
                Onaf,
                15.96,
                false,
                16.509_713_548_510_106,
                0.004_232_171_864_213_182,
                0.069_871_945_166_223_64,
            ),
            // In the segment from 100 MVA (32.3) to 125 MVA.
            (
                9.0,
                60.0,
                Onan,
                100.2,
                false,
                32.319_698_556_521_09,
                0.002_783_347_453_873_899_4,
                0.089_956_950_687_264_93,
            ),
        ];
        for (z_percent, base, class, lookup, held, x_over_r, r_pu, x_pu) in expected {
            let z = transformer_impedance(&z_only(base, z_percent, typical(class))).unwrap();
            assert_eq!(z.source, ImpedanceSource::TypicalXOverR);
            assert_eq!(z.base_mva, base);
            let reading = z.typical.expect("the curve reading is returned");
            assert_eq!(reading, typical_x_over_r(base, class).unwrap());
            assert!(rel(reading.lookup_mva, lookup) < 1e-15);
            assert_eq!(z.lookup_mva(), Some(reading.lookup_mva));
            assert_eq!(z.out_of_range(), held, "{z_percent} {base}");
            assert!(
                rel(reading.x_over_r, x_over_r) < 1e-13,
                "{}",
                reading.x_over_r
            );
            assert_eq!(z.x_over_r, Some(reading.x_over_r));
            assert!(rel(z.r_pu, r_pu) < 1e-13, "{z_percent} {base}: {}", z.r_pu);
            assert!(rel(z.x_pu, x_pu) < 1e-13, "{z_percent} {base}: {}", z.x_pu);
            assert!(rel(z.z_pu().abs(), z_percent / 100.0) < 1e-15);
        }
        // The typical ratio gives the same R and X as the same ratio entered.
        let by_curve = transformer_impedance(&z_only(80.0, 9.0, typical(Onaf))).unwrap();
        // ONAF 80 MVA: lookup 100 MVA, the curve point 32.3.
        assert_eq!(by_curve.x_over_r, Some(32.3));
        let entered = transformer_impedance(&z_and_ratio(80.0, 9.0, 32.3)).unwrap();
        assert_eq!((by_curve.r_pu, by_curve.x_pu), (entered.r_pu, entered.x_pu));
        // Held below the curve.
        let small = transformer_impedance(&z_only(1.0, 5.0, typical(Onan))).unwrap();
        assert!(small.out_of_range());
        assert_eq!(small.x_over_r, Some(9.5));
    }

    // -- missing and invalid inputs ---------------------------------------------

    fn missing_of(data: &ImpedanceData) -> Vec<ImpedanceField> {
        let error = transformer_impedance(data).expect_err("the entry is incomplete");
        assert!(error.invalid.is_empty(), "{error:?}");
        error.missing
    }

    #[test]
    fn missing_inputs_are_named() {
        use ImpedanceField::*;
        // The default entry: nothing entered, no resistance choice.
        assert_eq!(
            missing_of(&ImpedanceData::default()),
            [BaseMva, ZPercent, Resistance]
        );

        // rAndX
        let entry = |r, x| ImpedanceEntry::RAndX {
            r_percent: r,
            x_percent: x,
        };
        assert_eq!(
            missing_of(&data(None, entry(None, None))),
            [BaseMva, RPercent, XPercent]
        );
        assert_eq!(
            missing_of(&data(Some(100.0), entry(None, Some(8.0)))),
            [RPercent]
        );
        assert_eq!(
            missing_of(&data(Some(100.0), entry(Some(0.3), None))),
            [XPercent]
        );
        assert_eq!(
            missing_of(&data(None, entry(Some(0.3), Some(8.0)))),
            [BaseMva]
        );

        // zAndXOverR
        let entry = |z, x_over_r| ImpedanceEntry::ZAndXOverR {
            z_percent: z,
            x_over_r,
        };
        assert_eq!(
            missing_of(&data(None, entry(None, None))),
            [BaseMva, ZPercent, XOverR]
        );
        assert_eq!(
            missing_of(&data(Some(100.0), entry(None, Some(30.0)))),
            [ZPercent]
        );
        assert_eq!(
            missing_of(&data(Some(100.0), entry(Some(8.0), None))),
            [XOverR]
        );
        assert_eq!(
            missing_of(&data(None, entry(Some(8.0), Some(30.0)))),
            [BaseMva]
        );

        // zOnly: the resistance assumption has no default.
        let entry = |z, resistance| ImpedanceEntry::ZOnly {
            z_percent: z,
            resistance,
        };
        assert_eq!(
            missing_of(&data(Some(100.0), entry(Some(8.0), None))),
            [Resistance]
        );
        assert_eq!(
            missing_of(&data(Some(100.0), entry(None, None))),
            [ZPercent, Resistance]
        );
        let pure = Some(ResistanceAssumption::PureReactance);
        assert_eq!(
            missing_of(&data(Some(100.0), entry(None, pure.clone()))),
            [ZPercent]
        );
        assert_eq!(
            missing_of(&data(None, entry(Some(8.0), pure.clone()))),
            [BaseMva]
        );
        assert_eq!(
            missing_of(&data(None, entry(None, pure))),
            [BaseMva, ZPercent]
        );

        // zOnly with typical X/R: the cooling class has no default.
        let no_class = Some(ResistanceAssumption::TypicalXOverR {
            cooling_class: None,
        });
        assert_eq!(
            missing_of(&data(Some(100.0), entry(Some(8.0), no_class.clone()))),
            [CoolingClass]
        );
        assert_eq!(
            missing_of(&data(None, entry(None, no_class))),
            [BaseMva, ZPercent, CoolingClass]
        );
        let with_class = typical(crate::model::CoolingClass::Onan);
        assert_eq!(
            missing_of(&data(None, entry(Some(8.0), with_class.clone()))),
            [BaseMva]
        );
        assert_eq!(
            missing_of(&data(Some(100.0), entry(None, with_class))),
            [ZPercent]
        );
    }

    fn invalid_of(data: &ImpedanceData) -> Vec<(ImpedanceField, FieldProblem)> {
        let error = transformer_impedance(data).expect_err("the entry is not usable");
        assert!(error.missing.is_empty(), "{error:?}");
        error
            .invalid
            .iter()
            .map(|entry| (entry.field, entry.problem))
            .collect()
    }

    fn out_of_range(field: ImpedanceField, value: f64) -> (ImpedanceField, FieldProblem) {
        let range = field.range().expect("numeric field");
        (field, FieldProblem::OutOfRange { value, range })
    }

    #[test]
    fn values_that_cannot_be_used_are_named() {
        use ImpedanceField::*;
        // Base: 0.001 to 100 000 MVA, finite.
        for base in [0.0, -100.0, 5e-324, 0.000_999_9, 100_000.1, 1e200, f64::MAX] {
            assert_eq!(
                invalid_of(&z_and_ratio(base, 8.0, 30.0)),
                [out_of_range(BaseMva, base)]
            );
            // Also where the base is used to read the typical curve.
            assert_eq!(
                invalid_of(&z_only(
                    base,
                    8.0,
                    typical(crate::model::CoolingClass::Onan)
                )),
                [out_of_range(BaseMva, base)]
            );
        }
        for base in [0.001, 100_000.0] {
            assert!(transformer_impedance(&z_and_ratio(base, 8.0, 30.0)).is_ok());
        }
        for base in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                invalid_of(&z_and_ratio(base, 8.0, 30.0)),
                [(BaseMva, FieldProblem::NotFinite)]
            );
        }
        // Z %: greater than 0, at most 200. A pair impedance of a
        // three-winding transformer stated on the base of its largest
        // winding can be above 50 %: 30 % between two windings of 100 MVA
        // is 60 % on 200 MVA.
        for z in [0.0, -8.0, 200.000_001, 1214.0] {
            assert_eq!(
                invalid_of(&z_and_ratio(100.0, z, 30.0)),
                [out_of_range(ZPercent, z)]
            );
            let pure = Some(ResistanceAssumption::PureReactance);
            assert_eq!(
                invalid_of(&z_only(100.0, z, pure)),
                [out_of_range(ZPercent, z)]
            );
        }
        for z in [50.0, 50.000_001, 60.0, 200.0] {
            assert!(transformer_impedance(&z_and_ratio(100.0, z, 30.0)).is_ok());
        }
        // X/R: greater than 0, at most 10 000.
        for x_over_r in [0.0, -30.0, 10_000.01, 1e155, f64::MAX] {
            assert_eq!(
                invalid_of(&z_and_ratio(100.0, 8.0, x_over_r)),
                [out_of_range(XOverR, x_over_r)]
            );
        }
        assert!(transformer_impedance(&z_and_ratio(100.0, 8.0, 10_000.0)).is_ok());
        assert_eq!(
            invalid_of(&z_and_ratio(100.0, 8.0, f64::INFINITY)),
            [(XOverR, FieldProblem::NotFinite)]
        );
        // R %: 0 to 10. X %: greater than 0, at most 200.
        for r in [-0.1, 10.000_001] {
            assert_eq!(
                invalid_of(&r_and_x(100.0, r, 8.0)),
                [out_of_range(RPercent, r)]
            );
        }
        for x in [0.0, -8.0, 200.5] {
            assert_eq!(
                invalid_of(&r_and_x(100.0, 0.3, x)),
                [out_of_range(XPercent, x)]
            );
        }
        assert_eq!(
            invalid_of(&r_and_x(100.0, f64::NAN, f64::NAN)),
            [
                (RPercent, FieldProblem::NotFinite),
                (XPercent, FieldProblem::NotFinite)
            ]
        );
        // Several at once, in the fixed order.
        assert_eq!(
            invalid_of(&r_and_x(-1.0, 11.0, 0.0)),
            [
                out_of_range(BaseMva, -1.0),
                out_of_range(RPercent, 11.0),
                out_of_range(XPercent, 0.0)
            ]
        );
    }

    #[test]
    fn missing_and_invalid_are_reported_together() {
        let entry = data(
            Some(-5.0),
            ImpedanceEntry::ZOnly {
                z_percent: None,
                resistance: Some(ResistanceAssumption::TypicalXOverR {
                    cooling_class: None,
                }),
            },
        );
        let error = transformer_impedance(&entry).unwrap_err();
        assert_eq!(
            error.missing,
            [ImpedanceField::ZPercent, ImpedanceField::CoolingClass]
        );
        assert_eq!(error.invalid.len(), 1);
        assert_eq!(error.invalid[0].field, ImpedanceField::BaseMva);
        assert_eq!(
            error.to_string(),
            "the transformer impedance cannot be determined; not entered: entry.zPercent, \
             entry.resistance.coolingClass; not usable: baseMva"
        );
    }

    #[test]
    fn every_combination_gives_a_finite_result_or_a_named_input() {
        use crate::model::CoolingClass::{Ofaf, Onaf, Onan};
        let numbers = [
            None,
            Some(f64::NAN),
            Some(f64::INFINITY),
            Some(f64::NEG_INFINITY),
            Some(-1.0),
            Some(-0.0),
            Some(0.0),
            Some(f64::MIN_POSITIVE),
            Some(5e-324),
            Some(1e-9),
            Some(0.3),
            Some(8.0),
            Some(10.0),
            Some(16.0),
            Some(50.0),
            Some(903.0),
            Some(10_000.0),
            Some(100_000.0),
            Some(1e200),
            Some(f64::MAX),
        ];
        let assumptions = [
            None,
            Some(ResistanceAssumption::PureReactance),
            Some(ResistanceAssumption::TypicalXOverR {
                cooling_class: None,
            }),
            typical(Onan),
            typical(Onaf),
            typical(Ofaf),
        ];
        let mut resolved = 0;
        let mut refused = 0;
        for &base in &numbers {
            for &first in &numbers {
                for &second in &numbers {
                    let mut entries = vec![
                        ImpedanceEntry::RAndX {
                            r_percent: first,
                            x_percent: second,
                        },
                        ImpedanceEntry::ZAndXOverR {
                            z_percent: first,
                            x_over_r: second,
                        },
                    ];
                    for assumption in &assumptions {
                        entries.push(ImpedanceEntry::ZOnly {
                            z_percent: first,
                            resistance: assumption.clone(),
                        });
                    }
                    for entry in entries {
                        match transformer_impedance(&data(base, entry.clone())) {
                            Ok(z) => {
                                resolved += 1;
                                assert!(z.base_mva.is_finite() && z.base_mva > 0.0);
                                assert!(z.r_pu.is_finite() && z.r_pu >= 0.0, "{entry:?}");
                                assert!(z.x_pu.is_finite() && z.x_pu >= 0.0, "{entry:?}");
                                assert!(z.r_pu <= 0.5 && z.x_pu <= 0.5);
                                assert!(z
                                    .x_over_r
                                    .is_none_or(|ratio| ratio.is_finite() && ratio > 0.0));
                                assert_eq!(
                                    z.typical.is_some(),
                                    z.source == ImpedanceSource::TypicalXOverR
                                );
                                if let Some(reading) = z.typical {
                                    assert!(reading.lookup_mva.is_finite());
                                    assert!(reading.x_over_r.is_finite());
                                }
                            }
                            Err(error) => {
                                refused += 1;
                                assert!(
                                    !error.missing.is_empty() || !error.invalid.is_empty(),
                                    "{base:?} {entry:?}"
                                );
                                for invalid in &error.invalid {
                                    match invalid.problem {
                                        FieldProblem::NotFinite => {}
                                        FieldProblem::OutOfRange { value, range } => {
                                            assert!(value.is_finite());
                                            assert!(!range.contains(value));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(resolved > 1000 && refused > 1000, "{resolved} {refused}");
    }
}
