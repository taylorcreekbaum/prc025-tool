//! Capability of the asynchronous resources behind an element and the
//! test of Option 5b: architecture 14.3 and 14.4.

use crate::calc::compare::{compare, Requirement};
use crate::calc::math;
use crate::model::{CapabilityCurve, CapabilitySum, CurveInterpolation, CurvePoint};

use super::error::{
    check_argument, check_value, finite_result, positive_result, Coordinate, CurveError,
    CurveInput, CurveIssue, Defect, Issues, ValueRange,
};
use super::tolerance::{FastestBoundary, FastestCharacteristic};

/// Range of the time of a capability point, seconds (catalogue): 0 to
/// 1 000 000.
const TIME_RANGE: ValueRange = ValueRange::NON_NEGATIVE.up_to(1_000_000.0);
/// Range of the multiple of a capability point (catalogue and architecture
/// 14.3, item 4): no multiple below 1.0, at most 1000.
const MULTIPLE_RANGE: ValueRange = ValueRange::at_least(1.0).up_to(1000.0);
/// Range of the rated power factor of a resource (catalogue): 0.01 to 1.
const POWER_FACTOR_RANGE: ValueRange = ValueRange::at_least(0.01).up_to(1.0);
/// Range of `ratedMvar` of a reactive device, Mvar (catalogue): 0 to
/// 100 000.
const REACTIVE_MVAR_RANGE: ValueRange = ValueRange::NON_NEGATIVE.up_to(100_000.0);
/// The time at which the test of Option 5b ends, seconds (architecture
/// 14.4).
const TEST_END_S: f64 = 900.0;
/// Number of further test times in an interval read as `logLog`
/// (architecture 14.4).
const LOG_LOG_TEST_TIMES: u32 = 16;
/// The clearance is limited to this value, percent (architecture 14.4).
const CLEARANCE_LIMIT_PERCENT: f64 = 999.0;

/// A valid capability curve of an asynchronous resource (architecture
/// 14.3, item 4): multiples of the basis current `I_k` against time in
/// seconds, starting at time 0, times strictly increasing, multiples not
/// increasing and never below 1.0, with its reference.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCapability {
    points: Vec<CurvePoint>,
    interpolation: CurveInterpolation,
}

/// Checks the capability curve of an asynchronous resource and returns it
/// ready to be read (architecture 14.3, item 4: "A curve is valid when it
/// has a reference, starts at time 0, has strictly increasing times,
/// non-increasing multiples and no multiple below 1.0").
///
/// Errors. Missing inputs (Option 5b is then `missingInputs`; a missing
/// curve never counts as a flat capability): no curve entered
/// (`component.capabilityCurve`), no point entered
/// (`component.capabilityCurve.points`). Invalid inputs (the diagnostic
/// `capability-curve-invalid`, Option 5b `invalidInputs`): an empty
/// reference; a time or multiple that is not finite or outside its range;
/// a first point that is not at time 0; a time not greater than the time
/// before it; a multiple greater than the multiple before it. Every issue
/// names the point and the coordinate; the paths are those of the node of
/// the resource.
///
/// A curve entered without a point is a curve that is not entered
/// (architecture 14.3, item 4, and 19.3, item 3): a missing input.
pub fn resolve_capability(
    curve: Option<&CapabilityCurve>,
) -> Result<ResolvedCapability, CurveError> {
    let Some(curve) = curve else {
        return Err(CurveError::of(CurveInput::CapabilityCurve, Defect::Missing));
    };
    let input = CurveInput::CapabilityPoints;
    if curve.points.is_empty() {
        return Err(CurveError::of(input, Defect::Missing));
    }
    let mut issues = Issues::new();
    let mut points = Vec::with_capacity(curve.points.len());
    for (index, point) in curve.points.iter().enumerate() {
        // A value that cannot be used keeps its place in the list, as not
        // a number, so that it is not compared with its neighbours.
        let mut checked =
            |coordinate: Coordinate, value: f64, allowed: ValueRange| match check_value(
                value, allowed,
            ) {
                Ok(value) => value,
                Err(defect) => {
                    issues.push(CurveIssue::at_point(input, index, Some(coordinate), defect));
                    f64::NAN
                }
            };
        let time_s = checked(Coordinate::TimeS, point.time_s, TIME_RANGE);
        let multiple = checked(Coordinate::Multiple, point.multiple, MULTIPLE_RANGE);
        points.push(CurvePoint { time_s, multiple });
    }
    if let Some(first) = points.first() {
        if first.time_s > 0.0 {
            issues.push(CurveIssue::at_point(
                input,
                0,
                Some(Coordinate::TimeS),
                Defect::NotStartingAtZero {
                    value: first.time_s,
                },
            ));
        }
    }
    for (index, pair) in points.windows(2).enumerate() {
        let [previous, point] = pair else { continue };
        if point.time_s <= previous.time_s {
            issues.push(CurveIssue::at_point(
                input,
                index + 1,
                Some(Coordinate::TimeS),
                Defect::TimeNotIncreasing {
                    previous: previous.time_s,
                    value: point.time_s,
                },
            ));
        }
        if point.multiple > previous.multiple {
            issues.push(CurveIssue::at_point(
                input,
                index + 1,
                Some(Coordinate::Multiple),
                Defect::MultipleIncreasing {
                    previous: previous.multiple,
                    value: point.multiple,
                },
            ));
        }
    }
    if curve.reference.trim().is_empty() {
        issues.push(CurveIssue::new(
            CurveInput::CapabilityReference,
            Defect::NoReference,
        ));
    }
    issues.finish(
        Some(ResolvedCapability {
            points,
            interpolation: curve.interpolation,
        }),
        input,
    )
}

/// Which side of a breakpoint a time is read on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// `m_k(t)` at the time itself (architecture 14.3, item 2).
    At,
    /// The limit of `m_k(t)` as `t` rises to the time (architecture
    /// 14.4, "just before").
    JustBefore,
}

impl ResolvedCapability {
    /// The points, in the order entered: times strictly increasing from 0.
    pub fn points(&self) -> &[CurvePoint] {
        &self.points
    }

    /// The multiple of the curve at `time_s` or just before it
    /// (architecture 14.3, item 2). `step`: the multiple of the last
    /// point at or before the time (before it, for "just before").
    /// `logLog`: straight lines between the points on log-log axes, the
    /// first interval, which starts at time 0, as a step; the last
    /// multiple for all longer times.
    fn multiple(&self, time_s: f64, side: Side) -> f64 {
        let reached = |point: &CurvePoint| match side {
            Side::At => point.time_s <= time_s,
            Side::JustBefore => point.time_s < time_s,
        };
        // The first point is at time 0 and is reached by every time that
        // is read; the fallbacks keep the function total.
        let count = self.points.partition_point(reached);
        let fallback = self.points.first().map_or(1.0, |point| point.multiple);
        let Some(from) = count
            .checked_sub(1)
            .and_then(|index| self.points.get(index))
        else {
            return fallback;
        };
        let Some(to) = self.points.get(count) else {
            return from.multiple;
        };
        if self.interpolation == CurveInterpolation::Step || count == 1 {
            return from.multiple;
        }
        if time_s >= to.time_s {
            // Just before the next point the line has reached it.
            return to.multiple;
        }
        // On the line from `from` to `to` on log-log axes; kept between
        // the two multiples against the rounding of the arithmetic.
        let fraction = math::ln(time_s / from.time_s) / math::ln(to.time_s / from.time_s);
        (from.multiple * math::exp(math::ln(to.multiple / from.multiple) * fraction))
            .max(to.multiple)
            .min(from.multiple)
    }
}

/// An in-service asynchronous resource behind the element (architecture
/// 14.3, item 2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResourceBehind<'a> {
    /// `MVA_b`: the MVA basis of the resource, greater than 0.
    pub mva_basis: f64,
    /// `pf`: its rated power factor, greater than 0 and not greater
    /// than 1.
    pub rated_pf: f64,
    /// Its capability curve, in multiples of its basis current.
    pub capability: &'a ResolvedCapability,
}

/// The two sums of architecture 14.3, item 3, at one time, in primary
/// amperes at the relay location.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapabilityCurrents {
    /// `I_arith`: the current magnitudes added.
    pub arithmetic: f64,
    /// `I_vec`: the complex powers added, each resource at its rated
    /// power factor, the reactive devices as Reactive Power.
    pub vector: f64,
}

impl CapabilityCurrents {
    /// `I_cap` by the option `sum` of the choice `capability-sum`.
    pub fn by(&self, sum: CapabilitySum) -> f64 {
        match sum {
            CapabilitySum::VectorAtRatedPowerFactor => self.vector,
            CapabilitySum::Arithmetic => self.arithmetic,
        }
    }
}

/// One resource, with what is constant over time.
#[derive(Debug, Clone, PartialEq)]
struct Resource {
    /// `I_k = 1000 x MVA_b / (sqrt(3) x V)`, A.
    basis_current: f64,
    /// `MVA_b x pf`, MW at the basis.
    basis_mw: f64,
    /// `MVA_b x sin(acos(pf))`, Mvar at the basis.
    basis_mvar: f64,
    curve: ResolvedCapability,
}

/// The summed capability `I_cap(t)` of the resources and reactive devices
/// behind an element (architecture 14.3).
#[derive(Debug, Clone, PartialEq)]
pub struct SummedCapability {
    voltage_kv: f64,
    resources: Vec<Resource>,
    /// `sum(ratedMvar)` of the reactive devices, Mvar.
    reactive_mvar: f64,
    /// `sum(1000 x ratedMvar / (sqrt(3) x V))`, A.
    reactive_current: f64,
}

/// `1000 x mva / (sqrt(3) x kv)`: amperes of a three-phase power in MVA
/// at a line-to-line voltage in kV.
pub(crate) fn amperes(mva: f64, kv: f64) -> f64 {
    1000.0 * mva / (3.0_f64.sqrt() * kv)
}

/// Builds the summed capability of architecture 14.3 from plain numbers:
/// `voltage_kv` = `V`, the Option 5 voltage at the relay location in kV;
/// `resources` = the in-service asynchronous resources behind the
/// element; `reactive_mvar` = `ratedMvar` of each reactive device behind
/// it, 0 or greater. The list of devices can be empty.
///
/// Errors: a voltage or an MVA basis that is not finite or not greater
/// than 0; a power factor outside its range; a negative `ratedMvar`; a
/// current that is not representable. An issue about a resource or a
/// device carries its position in the list.
///
/// With no in-service asynchronous resource behind the element there is
/// no capability to test against (architecture 14.4). An empty list of
/// resources is no missing input, because no field exists that the user
/// could enter: the error holds [`Defect::NoneInService`]
/// ([`CurveError::not_available`]), and Option 5b is `notAvailable` for
/// that configuration, with the text of the issue as its reason. A
/// capability of the reactive devices alone, or of nothing, would be a
/// test that almost every setting passes.
pub fn summed_capability(
    voltage_kv: f64,
    resources: &[ResourceBehind<'_>],
    reactive_mvar: &[f64],
) -> Result<SummedCapability, CurveError> {
    let mut issues = Issues::new();
    let voltage = issues.checked(CurveInput::VoltageKv, voltage_kv, ValueRange::POSITIVE);
    if resources.is_empty() {
        issues.push(CurveIssue::new(
            CurveInput::Resources,
            Defect::NoneInService,
        ));
    }
    let mut checked_at =
        |input: CurveInput, index: usize, value: f64, allowed: ValueRange| match check_value(
            value, allowed,
        ) {
            Ok(value) => Some(value),
            Err(defect) => {
                issues.push(CurveIssue::at_point(input, index, None, defect));
                None
            }
        };
    let mut usable = Vec::with_capacity(resources.len());
    for (index, resource) in resources.iter().enumerate() {
        let mva = checked_at(
            CurveInput::MvaBasis,
            index,
            resource.mva_basis,
            ValueRange::POSITIVE,
        );
        let pf = checked_at(
            CurveInput::PowerFactor,
            index,
            resource.rated_pf,
            POWER_FACTOR_RANGE,
        );
        usable.push(mva.zip(pf).map(|(mva, pf)| (mva, pf, resource.capability)));
    }
    let mut devices = Vec::with_capacity(reactive_mvar.len());
    for (index, mvar) in reactive_mvar.iter().enumerate() {
        devices.push(checked_at(
            CurveInput::ReactiveMvar,
            index,
            *mvar,
            REACTIVE_MVAR_RANGE,
        ));
    }
    let Some(voltage_kv) = voltage.filter(|_| issues.is_empty()) else {
        return issues.finish(None, CurveInput::VoltageKv);
    };
    let mut summed = SummedCapability {
        voltage_kv,
        resources: Vec::with_capacity(usable.len()),
        reactive_mvar: 0.0,
        reactive_current: 0.0,
    };
    for (mva, pf, curve) in usable.into_iter().flatten() {
        // sin(acos(pf)) without the two functions: sqrt(1 - pf^2), in the
        // form that loses no digits near pf = 1.
        let sine = ((1.0 - pf) * (1.0 + pf)).sqrt();
        summed.resources.push(Resource {
            basis_current: positive_result(CurveInput::MvaBasis, amperes(mva, voltage_kv))?,
            basis_mw: mva * pf,
            basis_mvar: mva * sine,
            curve: curve.clone(),
        });
    }
    for mvar in devices.into_iter().flatten() {
        summed.reactive_mvar += mvar;
        summed.reactive_current += amperes(mvar, voltage_kv);
    }
    finite_result(CurveInput::ReactiveMvar, summed.reactive_mvar)?;
    finite_result(CurveInput::ReactiveMvar, summed.reactive_current)?;
    Ok(summed)
}

impl SummedCapability {
    /// The two sums at `time_s` seconds, 0 or greater: `I_arith(t)` and
    /// `I_vec(t)` of architecture 14.3, item 3, in primary amperes.
    ///
    /// Errors: `time_s` not finite or negative; a sum that is not
    /// representable.
    pub fn at(&self, time_s: f64) -> Result<CapabilityCurrents, CurveError> {
        let time_s = check_argument(CurveInput::Time, time_s, ValueRange::NON_NEGATIVE)?;
        self.currents(time_s, Side::At)
    }

    /// The two sums just before `time_s` seconds: the limit of `I_cap(t)`
    /// as `t` rises to the time (architecture 14.4). Because the
    /// capability does not increase with time, the resources can deliver
    /// this current for the whole time.
    ///
    /// Errors: `time_s` not finite or not greater than 0; a sum that is
    /// not representable.
    pub fn just_before(&self, time_s: f64) -> Result<CapabilityCurrents, CurveError> {
        let time_s = check_argument(CurveInput::Time, time_s, ValueRange::POSITIVE)?;
        self.currents(time_s, Side::JustBefore)
    }

    fn currents(&self, time_s: f64, side: Side) -> Result<CapabilityCurrents, CurveError> {
        let mut arithmetic = self.reactive_current;
        let mut mw = 0.0;
        let mut mvar = self.reactive_mvar;
        for resource in &self.resources {
            let multiple = resource.curve.multiple(time_s, side);
            arithmetic += multiple * resource.basis_current;
            mw += multiple * resource.basis_mw;
            mvar += multiple * resource.basis_mvar;
        }
        // |S_vec| with the larger part taken out, so that the squares
        // cannot overflow before the root.
        let larger = mw.max(mvar);
        let mva = if larger > 0.0 {
            let (p, q) = (mw / larger, mvar / larger);
            larger * (p * p + q * q).sqrt()
        } else {
            0.0
        };
        Ok(CapabilityCurrents {
            arithmetic: positive_result(CurveInput::Resources, arithmetic)?,
            vector: positive_result(CurveInput::Resources, amperes(mva, self.voltage_kv))?,
        })
    }

    /// The times above 0 at which a curve of a resource has a point, in
    /// increasing order: where the summed capability can change.
    pub(super) fn breakpoint_times(&self) -> Vec<f64> {
        let times = self
            .resources
            .iter()
            .flat_map(|resource| resource.curve.points.iter())
            .map(|point| point.time_s)
            .filter(|time_s| *time_s > 0.0)
            .collect();
        sorted_without_repeats(times)
    }

    /// The test times of Option 5b (architecture 14.4), in increasing
    /// order: every breakpoint time of the summed capability greater than
    /// 0 and not greater than 900 s; 900 s; and, between every two
    /// consecutive points of a curve entered as `logLog` (its first
    /// interval, which is read as a step, excepted), 16 further times
    /// equally spaced in `log(t)` inside the interval, those above 900 s
    /// left out. The last test time is 900 s: the capability beyond it is
    /// the business of Exclusion 7.
    pub fn test_times(&self) -> Vec<f64> {
        let mut times = self.breakpoint_times();
        for resource in &self.resources {
            if resource.curve.interpolation != CurveInterpolation::LogLog {
                continue;
            }
            for pair in resource.curve.points.windows(2).skip(1) {
                let [from, to] = pair else { continue };
                let log_from = math::ln(from.time_s);
                let log_span = math::ln(to.time_s / from.time_s);
                let parts = f64::from(LOG_LOG_TEST_TIMES + 1);
                for step in 1..=LOG_LOG_TEST_TIMES {
                    let time_s = math::exp(log_from + log_span * (f64::from(step) / parts));
                    if time_s > from.time_s && time_s < to.time_s {
                        times.push(time_s);
                    }
                }
            }
        }
        times.push(TEST_END_S);
        times.retain(|time_s| *time_s <= TEST_END_S);
        sorted_without_repeats(times)
    }
}

/// `values`, finite, in increasing order and each once.
fn sorted_without_repeats(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values.dedup();
    values
}

/// The test of Option 5b with one of the two sums (architecture 14.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearanceTest {
    /// The sum that was `I_cap` in this test.
    pub sum: CapabilitySum,
    /// `100 x (min over tau of I_op(tau) / I_cap(just before tau) - 1)`,
    /// percent with sign, limited to 999. It is 0 when the two currents
    /// are equal by the rule of architecture 10.2.
    pub clearance_percent: f64,
    /// True when the clearance is greater than 0: the option is met.
    pub met: bool,
    /// The test time at which the clearance is smallest, seconds; the
    /// earliest of them when several are equal.
    pub limiting_time_s: f64,
    /// `I_cap` just before the limiting time by this sum, primary A.
    pub limiting_capability: f64,
    /// `I_op` at the limiting time, primary A; `None` when the element
    /// cannot operate within the limiting time at any current.
    pub operating_bound: Option<f64>,
    /// `Some` when `I_cap(just before tau)` at a test time lies above the
    /// last point of a `custom` curve, where the element is taken to
    /// operate without delay: the condition of `custom-curve-too-short`
    /// (architecture 14.1, rule 2). The value is the largest multiple of
    /// pickup that was needed.
    pub curve_too_short_multiple: Option<f64>,
}

/// The test of Option 5b in one configuration (architecture 14.4): made
/// twice, with the sum in effect and with the other sum of the choice
/// `capability-sum`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Option5bTest {
    /// The test with the sum in effect: its clearance, limiting time and
    /// limiting current are the reported ones, and its outcome is that of
    /// the option.
    pub in_effect: ClearanceTest,
    /// The test with the other sum. It serves `choice-changes-outcome`.
    pub other: ClearanceTest,
    /// Both sums just before the limiting time of the sum in effect
    /// (`CharacteristicOutcome.capabilityArithmetic` and
    /// `capabilityVector`), primary A.
    pub capability_at_limiting_time: CapabilityCurrents,
}

/// The test of Option 5b (architecture 14.4) of the fastest
/// characteristic `fastest` of an element against the summed capability
/// `capability`, with `in_effect` the option of the choice
/// `capability-sum` in effect. The currents of `fastest` are in primary
/// amperes at the relay location, as the capability is.
///
/// At every test time `tau` the bound `I_op(tau)` is compared with
/// `I_cap(just before tau)` by the rule of architecture 10.2; the
/// clearance is the smallest margin, limited to 999, and the option is
/// met when it is greater than 0.
///
/// When the element cannot operate within any test time at any current
/// (`I_op` unbounded throughout), the clearance is the limit, 999, the
/// option is met and the limiting time is the end of the test, 900 s,
/// with the capability just before it. Of several test times with the
/// same margin the earliest is the limiting time (architecture 14.4).
///
/// Errors: a current that is not representable.
pub fn option_5b_test(
    fastest: &FastestCharacteristic,
    capability: &SummedCapability,
    in_effect: CapabilitySum,
) -> Result<Option5bTest, CurveError> {
    let other = match in_effect {
        CapabilitySum::VectorAtRatedPowerFactor => CapabilitySum::Arithmetic,
        CapabilitySum::Arithmetic => CapabilitySum::VectorAtRatedPowerFactor,
    };
    let test_in_effect = clearance_test(fastest, capability, in_effect)?;
    Ok(Option5bTest {
        in_effect: test_in_effect,
        other: clearance_test(fastest, capability, other)?,
        capability_at_limiting_time: capability.just_before(test_in_effect.limiting_time_s)?,
    })
}

fn clearance_test(
    fastest: &FastestCharacteristic,
    capability: &SummedCapability,
    sum: CapabilitySum,
) -> Result<ClearanceTest, CurveError> {
    // Unbounded throughout until a test time gives a bound.
    let mut test = ClearanceTest {
        sum,
        clearance_percent: CLEARANCE_LIMIT_PERCENT,
        met: true,
        limiting_time_s: TEST_END_S,
        limiting_capability: capability.just_before(TEST_END_S)?.by(sum),
        operating_bound: None,
        curve_too_short_multiple: None,
    };
    let mut smallest = f64::INFINITY;
    for time_s in capability.test_times() {
        let capability_current = capability.just_before(time_s)?.by(sum);
        let needed = fastest
            .time_at(capability_current)?
            .multiple_above_last_point();
        if needed > test.curve_too_short_multiple {
            test.curve_too_short_multiple = needed;
        }
        let FastestBoundary::At { current } = fastest.current_for_time(time_s)? else {
            continue;
        };
        // Section 10.2: the operating bound must be above the capability.
        let margin = compare(Requirement::Above, current, capability_current)?.margin_percent;
        if margin < smallest {
            smallest = margin;
            test.limiting_time_s = time_s;
            test.limiting_capability = capability_current;
            test.operating_bound = Some(current);
        }
    }
    // Every margin is a finite number; the smallest is one of them, or
    // still unbounded.
    test.clearance_percent = smallest.min(CLEARANCE_LIMIT_PERCENT);
    test.met = test.clearance_percent > 0.0;
    Ok(test)
}

#[cfg(test)]
// Reference values are quoted with the digits of the decimal calculation
// they come from; the compiler rounds them to the nearest `f64`.
#[allow(clippy::excessive_precision)]
pub(crate) mod tests {
    use super::super::time::tests::{custom, definite, dial_curve};
    use super::*;
    use crate::catalog::{field_specs, FieldScope};
    use crate::model::{
        CurveFamily as F, OvercurrentKind, PickupTolerance, TimeCurve, TimeTolerance,
    };

    const VECTOR: CapabilitySum = CapabilitySum::VectorAtRatedPowerFactor;
    const ARITHMETIC: CapabilitySum = CapabilitySum::Arithmetic;

    fn entered(points: &[(f64, f64)], interpolation: CurveInterpolation) -> CapabilityCurve {
        CapabilityCurve {
            points: points
                .iter()
                .map(|&(time_s, multiple)| CurvePoint { time_s, multiple })
                .collect(),
            interpolation,
            reference: "Capability sheet 12".to_string(),
        }
    }

    /// A valid capability curve from (time in seconds, multiple) pairs.
    pub(crate) fn curve(
        points: &[(f64, f64)],
        interpolation: CurveInterpolation,
    ) -> ResolvedCapability {
        resolve_capability(Some(&entered(points, interpolation))).expect("a valid curve")
    }

    /// The summed capability of (MVA basis, power factor, curve) triples
    /// and reactive devices in Mvar.
    pub(crate) fn summed(
        voltage_kv: f64,
        resources: &[(f64, f64, &ResolvedCapability)],
        reactive_mvar: &[f64],
    ) -> SummedCapability {
        let resources: Vec<ResourceBehind<'_>> = resources
            .iter()
            .map(|&(mva_basis, rated_pf, capability)| ResourceBehind {
                mva_basis,
                rated_pf,
                capability,
            })
            .collect();
        summed_capability(voltage_kv, &resources, reactive_mvar).expect("usable inputs")
    }

    /// The fastest characteristic of an element with a pickup tolerance
    /// in percent and a time tolerance (percent, seconds).
    fn element(
        curve: Option<&TimeCurve>,
        kind: Option<OvercurrentKind>,
        pickup: f64,
        pickup_minus_percent: f64,
        time_tolerance: (f64, f64),
    ) -> FastestCharacteristic {
        FastestCharacteristic::new(
            curve,
            kind,
            pickup,
            Some(&PickupTolerance::Percent {
                minus_percent: Some(pickup_minus_percent),
                plus_percent: None,
            }),
            Some(&TimeTolerance {
                minus_percent: Some(time_tolerance.0),
                minus_seconds: Some(time_tolerance.1),
            }),
        )
        .expect("usable inputs")
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            ((actual - expected) / expected).abs() < 1e-11,
            "actual {actual}, expected {expected}"
        );
    }

    fn paths(error: &CurveError) -> Vec<String> {
        error
            .issues()
            .iter()
            .map(|issue| issue.path().unwrap_or_default())
            .collect()
    }

    /// The Option 5 voltage of the standard's example and of the
    /// fixtures: 345 kV x 22 / 346.5 = 21.905 kV.
    fn example_voltage() -> f64 {
        345.0 * 22.0 / 346.5
    }

    #[test]
    fn a_curve_that_is_not_entered_is_a_missing_input() {
        let error = resolve_capability(None).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["component.capabilityCurve"]);
        let error = resolve_capability(Some(&entered(&[], CurveInterpolation::Step))).unwrap_err();
        assert!(error.is_missing_only());
        assert_eq!(paths(&error), vec!["component.capabilityCurve.points"]);
    }

    /// Architecture 14.3, item 4, and fixture `v10-capability-below-rated`
    /// (1.1 up to 10 s and 0.9 afterwards: `capability-curve-invalid`,
    /// Option 5b `invalidInputs`).
    #[test]
    fn a_curve_that_is_not_valid_is_an_invalid_input() {
        let invalid = |curve: &CapabilityCurve| -> Vec<(String, Defect)> {
            let error = resolve_capability(Some(curve)).unwrap_err();
            assert!(!error.is_missing_only());
            error
                .issues()
                .iter()
                .map(|issue| (issue.path().unwrap_or_default(), issue.defect))
                .collect()
        };
        let step = CurveInterpolation::Step;
        // No multiple below 1.0.
        assert_eq!(
            invalid(&entered(&[(0.0, 1.1), (10.0, 0.9)], step)),
            vec![(
                "component.capabilityCurve.points[1].multiple".to_string(),
                Defect::OutOfRange {
                    value: 0.9,
                    allowed: MULTIPLE_RANGE
                }
            )]
        );
        // It has a reference.
        let mut no_reference = entered(&[(0.0, 1.1), (10.0, 1.0)], step);
        no_reference.reference = "  ".to_string();
        assert_eq!(
            invalid(&no_reference),
            vec![(
                "component.capabilityCurve.reference".to_string(),
                Defect::NoReference
            )]
        );
        // It starts at time 0.
        assert_eq!(
            invalid(&entered(&[(0.5, 1.1), (10.0, 1.0)], step)),
            vec![(
                "component.capabilityCurve.points[0].timeS".to_string(),
                Defect::NotStartingAtZero { value: 0.5 }
            )]
        );
        // Strictly increasing times.
        assert_eq!(
            invalid(&entered(&[(0.0, 1.2), (10.0, 1.1), (10.0, 1.0)], step)),
            vec![(
                "component.capabilityCurve.points[2].timeS".to_string(),
                Defect::TimeNotIncreasing {
                    previous: 10.0,
                    value: 10.0
                }
            )]
        );
        // Multiples that do not increase.
        assert_eq!(
            invalid(&entered(&[(0.0, 1.1), (10.0, 1.2)], step)),
            vec![(
                "component.capabilityCurve.points[1].multiple".to_string(),
                Defect::MultipleIncreasing {
                    previous: 1.1,
                    value: 1.2
                }
            )]
        );
        // Values that are not numbers, each named once.
        assert_eq!(
            invalid(&entered(
                &[(0.0, f64::NAN), (-1.0, 1.0), (f64::INFINITY, 1.0)],
                step
            ))
            .into_iter()
            .map(|(path, _)| path)
            .collect::<Vec<_>>(),
            vec![
                "component.capabilityCurve.points[0].multiple",
                "component.capabilityCurve.points[1].timeS",
                "component.capabilityCurve.points[2].timeS",
            ]
        );
        // A first time entered as -0.0 is 0 (CURVES-06).
        let curve = resolve_capability(Some(&entered(&[(-0.0, 1.0)], step))).unwrap();
        assert_eq!(curve.points()[0].time_s.to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn ranges_are_those_of_the_catalogue() {
        let specs = field_specs();
        let range_of = |kind: &str, path: &str| -> ValueRange {
            let spec = specs
                .iter()
                .find(|spec| {
                    spec.scope == FieldScope::Node && spec.kind == kind && spec.path == path
                })
                .unwrap_or_else(|| panic!("no field rule for {path}"));
            ValueRange {
                min: spec.min,
                min_inclusive: spec.min_inclusive,
                max: spec.max,
                max_inclusive: spec.max_inclusive,
            }
        };
        assert_eq!(
            range_of("asyncResource", "component.capabilityCurve.points[].timeS"),
            TIME_RANGE
        );
        assert_eq!(
            range_of(
                "asyncResource",
                "component.capabilityCurve.points[].multiple"
            ),
            MULTIPLE_RANGE
        );
        assert_eq!(
            range_of("asyncResource", "component.ratedPf"),
            POWER_FACTOR_RANGE
        );
        assert_eq!(
            range_of("reactiveDevice", "component.ratedMvar"),
            REACTIVE_MVAR_RANGE
        );
    }

    /// Architecture 14.3, item 2. `step`: the multiple of the last point
    /// at or before `t`; just before a breakpoint the multiple before it.
    #[test]
    fn step_curve_at_and_just_before_a_time() {
        let curve = curve(
            &[(0.0, 1.2), (1.0, 1.1), (10.0, 1.0)],
            CurveInterpolation::Step,
        );
        for (time_s, at, before) in [
            (0.5, 1.2, 1.2),
            (1.0, 1.1, 1.2),
            (1.000001, 1.1, 1.1),
            (10.0, 1.0, 1.1),
            (900.0, 1.0, 1.0),
            (1e9, 1.0, 1.0),
        ] {
            assert_eq!(curve.multiple(time_s, Side::At), at);
            assert_eq!(curve.multiple(time_s, Side::JustBefore), before);
        }
        assert_eq!(curve.multiple(0.0, Side::At), 1.2);
    }

    /// `logLog`: straight lines on log-log axes, the first interval as a
    /// step. Points (0, 3.0), (1, 2.0), (100, 1.0): 3.0 before 1 s, then
    /// 2 x t^(-log10(2)/2); at 10 s that is 2/sqrt(2) = sqrt(2).
    #[test]
    fn log_log_curve_at_and_just_before_a_time() {
        let curve = curve(
            &[(0.0, 3.0), (1.0, 2.0), (100.0, 1.0)],
            CurveInterpolation::LogLog,
        );
        assert_eq!(curve.multiple(0.5, Side::At), 3.0);
        assert_eq!(curve.multiple(1.0, Side::JustBefore), 3.0);
        assert_eq!(curve.multiple(1.0, Side::At), 2.0);
        close(curve.multiple(10.0, Side::At), 2.0_f64.sqrt());
        close(curve.multiple(10.0, Side::JustBefore), 2.0_f64.sqrt());
        assert_eq!(curve.multiple(100.0, Side::JustBefore), 1.0);
        assert_eq!(curve.multiple(100.0, Side::At), 1.0);
        assert_eq!(curve.multiple(5000.0, Side::At), 1.0);
        // Never outside the two multiples of the interval.
        for step in 0..=2000 {
            let time_s = math::exp(math::ln(100.0) * (f64::from(step) / 2000.0));
            let multiple = curve.multiple(time_s, Side::At);
            assert!((1.0..=2.0).contains(&multiple));
        }
    }

    /// The standard's Option 5b example and fixtures `v09-option-5b-*`:
    /// three resources of 40 MVA at 0.85, 15 + 5 Mvar, V = 21.905 kV.
    /// Vector sum 3469.62 A, arithmetic sum 3 x 1054.29 A + 527.15 A =
    /// 3690.02 A (calculation-basis 4.6; digits from
    /// scripts/option5b_ref.py, 50-digit decimal arithmetic).
    #[test]
    fn the_two_sums_of_the_standard_example() {
        let flat = curve(&[(0.0, 1.0)], CurveInterpolation::Step);
        let one = (40.0, 0.85, &flat);
        let capability = summed(example_voltage(), &[one, one, one], &[15.0, 5.0]);
        close(example_voltage(), 21.9047619047619);
        for currents in [
            capability.just_before(900.0).unwrap(),
            capability.at(0.0).unwrap(),
            capability.at(900.0).unwrap(),
        ] {
            close(currents.vector, 3469.62097073043);
            close(currents.arithmetic, 3690.02128569022);
            assert_eq!(currents.by(VECTOR), currents.vector);
            assert_eq!(currents.by(ARITHMETIC), currents.arithmetic);
        }
        // One resource alone: both sums are its basis current, 1054.29 A.
        let single = summed(example_voltage(), &[one], &[]).at(0.0).unwrap();
        close(single.arithmetic, 1054.29179591149);
        close(single.vector, 1054.29179591149);
    }

    /// Two resources with different power factors and curves, and one
    /// device, at 34.5 kV: 40 MVA at 0.85 with 1.2 up to 5 s, 25 MVA at
    /// 0.9 with 1.5 up to 2 s and 1.1 afterwards, 10 Mvar. Numbers from
    /// scripts/option5b_ref.py.
    #[test]
    fn sums_of_resources_with_different_curves() {
        let first = curve(&[(0.0, 1.2), (5.0, 1.0)], CurveInterpolation::Step);
        let second = curve(&[(0.0, 1.5), (2.0, 1.1)], CurveInterpolation::Step);
        let capability = summed(34.5, &[(40.0, 0.85, &first), (25.0, 0.9, &second)], &[10.0]);
        assert_eq!(capability.test_times(), vec![2.0, 5.0, 900.0]);
        for (time_s, arithmetic, vector) in [
            (2.0, 1598.17248427853, 1517.57037467371),
            (5.0, 1430.82458016559, 1352.46675427432),
            (900.0, 1296.94625687525, 1218.95206394159),
        ] {
            let currents = capability.just_before(time_s).unwrap();
            close(currents.arithmetic, arithmetic);
            close(currents.vector, vector);
            // The arithmetic sum is never below the vector sum.
            assert!(currents.arithmetic >= currents.vector);
        }
        // At a breakpoint the capability has already fallen.
        close(capability.at(2.0).unwrap().arithmetic, 1430.82458016559);
    }

    /// Architecture 14.4: every breakpoint time above 0, 900 s, and 16
    /// further times in an interval read as `logLog`.
    #[test]
    fn test_times_of_option_5b() {
        let flat = curve(&[(0.0, 1.0)], CurveInterpolation::Step);
        assert_eq!(
            summed(13.8, &[(10.0, 1.0, &flat)], &[]).test_times(),
            vec![900.0]
        );
        // A breakpoint at 900 s is one time; one above 900 s is not
        // tested.
        let late = curve(
            &[(0.0, 1.3), (900.0, 1.2), (1800.0, 1.0)],
            CurveInterpolation::Step,
        );
        assert_eq!(
            summed(13.8, &[(10.0, 1.0, &late), (5.0, 1.0, &flat)], &[]).test_times(),
            vec![900.0]
        );
        // logLog (0, 2.0), (1, 2.0), (100, 1.0): 1 s, 16 times between 1 s
        // and 100 s with the ratio 100^(1/17), 100 s and 900 s. The first
        // interval, a step, has none.
        let log_log = curve(
            &[(0.0, 2.0), (1.0, 2.0), (100.0, 1.0)],
            CurveInterpolation::LogLog,
        );
        let times = summed(13.8, &[(10.0, 1.0, &log_log)], &[]).test_times();
        assert_eq!(times.len(), 19);
        assert_eq!((times[0], times[17], times[18]), (1.0, 100.0, 900.0));
        for (index, time_s) in times.iter().enumerate().take(17).skip(1) {
            close(*time_s, math::exp(math::ln(100.0) * (index as f64 / 17.0)));
        }
        close(times[1], 1.31113393742156);
        // The same points as steps: the breakpoints and 900 s only.
        let stepped = curve(
            &[(0.0, 2.0), (1.0, 2.0), (100.0, 1.0)],
            CurveInterpolation::Step,
        );
        assert_eq!(
            summed(13.8, &[(10.0, 1.0, &stepped)], &[]).test_times(),
            vec![1.0, 100.0, 900.0]
        );
        // An interval that reaches beyond 900 s: its times up to 900 s.
        let long = curve(
            &[(0.0, 2.0), (10.0, 2.0), (100_000.0, 1.0)],
            CurveInterpolation::LogLog,
        );
        let times = summed(13.8, &[(10.0, 1.0, &long)], &[]).test_times();
        assert_eq!(times.first(), Some(&10.0));
        assert_eq!(times.last(), Some(&900.0));
        assert!(times.windows(2).all(|pair| pair[0] < pair[1]));
        // 10 x 10000^(k/17) is below 900 s for k = 1 to 8.
        assert_eq!(times.len(), 1 + 8 + 1);
    }

    /// calculation-basis 4.6, worked number of the test: one 40 MVA
    /// resource, I_k = 1054.29 A; capability as steps 1.20 from 0 s, 1.10
    /// from 1 s, 1.00 from 10 s; definite time 0.50 s, pickup 1400 A,
    /// pickup tolerance -5 %, time tolerance -5 % and -0.02 s.
    /// I_low = 1330 A; I_op = 1330 A at every test time; ratio 1.0513 at
    /// 1 s: clearance +5.1 %, found at 1 s, met. With a pickup of 1300 A
    /// I_low is 1235 A and the clearance is -2.4 %: not met.
    #[test]
    fn worked_number_of_the_calculation_basis() {
        let steps = curve(
            &[(0.0, 1.2), (1.0, 1.1), (10.0, 1.0)],
            CurveInterpolation::Step,
        );
        let capability = summed(example_voltage(), &[(40.0, 0.85, &steps)], &[]);
        assert_eq!(capability.test_times(), vec![1.0, 10.0, 900.0]);
        let delayed = definite(0.5);
        let test = |pickup: f64| {
            option_5b_test(
                &element(Some(&delayed), None, pickup, 5.0, (5.0, 0.02)),
                &capability,
                VECTOR,
            )
            .unwrap()
        };
        let met = test(1400.0);
        assert_eq!(met.in_effect.sum, VECTOR);
        assert_eq!(met.other.sum, ARITHMETIC);
        close(met.in_effect.clearance_percent, 5.12586151494436);
        assert!(met.in_effect.met);
        assert_eq!(met.in_effect.limiting_time_s, 1.0);
        close(met.in_effect.limiting_capability, 1265.15015509379);
        assert_eq!(met.in_effect.operating_bound, Some(1330.0));
        assert_eq!(met.in_effect.curve_too_short_multiple, None);
        // One resource: the two sums are the same current.
        close(met.other.clearance_percent, 5.12586151494436);
        close(met.capability_at_limiting_time.arithmetic, 1265.15015509379);
        close(met.capability_at_limiting_time.vector, 1265.15015509379);
        let not_met = test(1300.0);
        close(not_met.in_effect.clearance_percent, -2.38312859326595);
        assert!(!not_met.in_effect.met);
        assert_eq!(not_met.in_effect.limiting_time_s, 1.0);
        assert_eq!(not_met.in_effect.operating_bound, Some(1235.0));
    }

    /// Fixtures `v09-option-5b-vector-sum` and `-arithmetic-sum`: an
    /// instantaneous element set at 3600 A, tolerance entered as 0,
    /// against the capability of the standard's example, flat at 1.0.
    /// Vector sum: 3600 / 3469.6 - 1 = +3.8 %, met. Arithmetic sum:
    /// 3600 / 3690.0 - 1 = -2.4 %, not met. Limiting time 900 s; both
    /// sums are reported.
    #[test]
    fn option_5b_of_the_standard_example_with_either_sum() {
        let flat = curve(&[(0.0, 1.0)], CurveInterpolation::Step);
        let one = (40.0, 0.85, &flat);
        let capability = summed(example_voltage(), &[one, one, one], &[15.0, 5.0]);
        let instantaneous = FastestCharacteristic::new(
            None,
            Some(OvercurrentKind::Instantaneous50),
            3600.0,
            Some(&PickupTolerance::Percent {
                minus_percent: Some(0.0),
                plus_percent: None,
            }),
            None,
        )
        .unwrap();
        let by_vector = option_5b_test(&instantaneous, &capability, VECTOR).unwrap();
        close(by_vector.in_effect.clearance_percent, 3.75773118647384);
        assert!(by_vector.in_effect.met);
        close(by_vector.other.clearance_percent, -2.43958716550814);
        assert!(!by_vector.other.met);
        assert_eq!(by_vector.in_effect.limiting_time_s, 900.0);
        close(by_vector.in_effect.limiting_capability, 3469.62097073043);
        close(
            by_vector.capability_at_limiting_time.vector,
            3469.62097073043,
        );
        close(
            by_vector.capability_at_limiting_time.arithmetic,
            3690.02128569022,
        );
        let by_arithmetic = option_5b_test(&instantaneous, &capability, ARITHMETIC).unwrap();
        assert_eq!(by_arithmetic.in_effect, by_vector.other);
        assert_eq!(by_arithmetic.other, by_vector.in_effect);
        close(
            by_arithmetic.in_effect.limiting_capability,
            3690.02128569022,
        );
        assert_eq!(
            by_arithmetic.capability_at_limiting_time,
            by_vector.capability_at_limiting_time
        );
    }

    /// Fixture `v16-option-5b-on-the-gsu`: the same resources with 1.1 up
    /// to 10 s and 1.0 from there on; IEEE very inverse, time dial 3,
    /// pickup 4000 A, tolerances entered as 0. Vector sum 3783.5 A just
    /// before 10 s and 3469.6 A just before 900 s, arithmetic 4006.3 A
    /// and 3690.0 A; I_op 11 242 A at 10 s and 4128.9 A at 900 s. The
    /// limiting time is 900 s; +19.0 % by the vector sum, +11.9 % by the
    /// arithmetic sum.
    #[test]
    fn option_5b_of_an_inverse_time_element() {
        let overload = curve(&[(0.0, 1.1), (10.0, 1.0)], CurveInterpolation::Step);
        let one = (40.0, 0.85, &overload);
        let capability = summed(example_voltage(), &[one, one, one], &[15.0, 5.0]);
        let before_ten = capability.just_before(10.0).unwrap();
        close(before_ten.vector, 3783.48044105285);
        close(before_ten.arithmetic, 4006.30882446366);
        let very_inverse = dial_curve(F::IeeeVeryInverse, 3.0);
        let fastest = element(
            Some(&very_inverse),
            Some(OvercurrentKind::Time51),
            4000.0,
            0.0,
            (0.0, 0.0),
        );
        let test = option_5b_test(&fastest, &capability, VECTOR).unwrap();
        assert_eq!(test.in_effect.limiting_time_s, 900.0);
        assert!((test.in_effect.clearance_percent - 19.0006544702006).abs() < 1e-8);
        assert!((test.other.clearance_percent - 11.8928955455126).abs() < 1e-8);
        assert!(test.in_effect.met && test.other.met);
        let bound = test.in_effect.operating_bound.unwrap();
        assert!((bound - 4128.87166280453).abs() < 1e-6);
        close(test.capability_at_limiting_time.vector, 3469.62097073043);
        close(
            test.capability_at_limiting_time.arithmetic,
            3690.02128569022,
        );
    }

    /// Fixtures `v01-custom-curve-above-last-point` and
    /// `-below-first-point`. Above: points (1.05, 60 s), (1.5, 4 s),
    /// pickup 1200 A at -5 % (I_low 1140 A); capability 2.2 for 2 s =
    /// 2319.4 A, 2.03 times the lowest pickup and above the last point;
    /// I_op(2 s) = 1710 A, clearance -26.3 %, `custom-curve-too-short`.
    /// Below: points (2, 100 s), (10, 1 s), pickup 900 A at -5 % (I_low
    /// 855 A); capability 1.1 for 10 s, then 1.0; I_op(900 s) = 855 A
    /// against 1054.3 A, clearance -18.9 %.
    #[test]
    fn option_5b_reads_a_custom_curve_outside_its_points() {
        let surge = curve(&[(0.0, 2.2), (2.0, 1.0)], CurveInterpolation::Step);
        let capability = summed(example_voltage(), &[(40.0, 0.85, &surge)], &[]);
        let short = custom(&[(1.05, 60.0), (1.5, 4.0)]);
        let test = option_5b_test(
            &element(Some(&short), None, 1200.0, 5.0, (0.0, 0.0)),
            &capability,
            VECTOR,
        )
        .unwrap();
        close(test.in_effect.clearance_percent, -26.2753698466624);
        assert!(!test.in_effect.met);
        assert_eq!(test.in_effect.limiting_time_s, 2.0);
        close(test.in_effect.limiting_capability, 2319.44195100528);
        close(test.in_effect.operating_bound.unwrap(), 1710.0);
        close(
            test.in_effect.curve_too_short_multiple.unwrap(),
            2.03459820263621,
        );

        let overload = curve(&[(0.0, 1.1), (10.0, 1.0)], CurveInterpolation::Step);
        let capability = summed(example_voltage(), &[(40.0, 0.85, &overload)], &[]);
        let late = custom(&[(2.0, 100.0), (10.0, 1.0)]);
        let test = option_5b_test(
            &element(Some(&late), None, 900.0, 5.0, (0.0, 0.0)),
            &capability,
            VECTOR,
        )
        .unwrap();
        close(test.in_effect.clearance_percent, -18.9029068313286);
        assert!(!test.in_effect.met);
        assert_eq!(test.in_effect.limiting_time_s, 900.0);
        assert_eq!(test.in_effect.operating_bound, Some(855.0));
        assert_eq!(test.in_effect.curve_too_short_multiple, None);
    }

    /// A capability read as `logLog`: 10 MVA at power factor 1 and
    /// 13.8 kV (I_k = 418.37 A), points (0, 2.0), (1, 2.0), (100, 1.0).
    /// A definite time of 30 s on 700 A (tolerances 0) bounds the test
    /// from 30 s on; the first test time at or after 30 s is
    /// 100^(13/17) = 33.84 s, where the capability is 492.48 A: clearance
    /// 700 / 492.48 - 1 = +42.1 % (scripts/option5b_ref.py).
    #[test]
    fn option_5b_against_a_log_log_capability() {
        let log_log = curve(
            &[(0.0, 2.0), (1.0, 2.0), (100.0, 1.0)],
            CurveInterpolation::LogLog,
        );
        let capability = summed(13.8, &[(10.0, 1.0, &log_log)], &[]);
        close(
            capability.just_before(1.0).unwrap().arithmetic,
            836.739520564675,
        );
        close(
            capability.just_before(8.73326162382843).unwrap().arithmetic,
            603.850051217794,
        );
        close(
            capability.just_before(100.0).unwrap().arithmetic,
            418.369760282338,
        );
        let delayed = definite(30.0);
        let test = option_5b_test(
            &element(Some(&delayed), None, 700.0, 0.0, (0.0, 0.0)),
            &capability,
            ARITHMETIC,
        )
        .unwrap();
        close(test.in_effect.limiting_time_s, 33.8385515342823);
        close(test.in_effect.limiting_capability, 492.482580147820);
        close(test.in_effect.clearance_percent, 42.1370071180778);
        assert!(test.in_effect.met);
    }

    /// Architecture 10.2: an operating bound equal to the capability is
    /// a clearance of 0 and the option is not met, whatever the last
    /// binary place of the two currents.
    #[test]
    fn a_bound_equal_to_the_capability_is_not_met() {
        let flat = curve(&[(0.0, 1.0)], CurveInterpolation::Step);
        let capability = summed(example_voltage(), &[(40.0, 0.85, &flat)], &[]);
        // The basis current, formed in another order than the kernel
        // forms it, and its two neighbours.
        let basis = 40_000.0 / 3.0_f64.sqrt() / example_voltage();
        let instantaneous = |pickup: f64| {
            FastestCharacteristic::new(
                None,
                Some(OvercurrentKind::Instantaneous50),
                pickup,
                Some(&PickupTolerance::Percent {
                    minus_percent: Some(0.0),
                    plus_percent: None,
                }),
                None,
            )
            .unwrap()
        };
        for pickup in [
            basis,
            f64::from_bits(basis.to_bits() - 1),
            f64::from_bits(basis.to_bits() + 1),
            basis * (1.0 + 5e-13),
        ] {
            let test = option_5b_test(&instantaneous(pickup), &capability, VECTOR).unwrap();
            assert_eq!(test.in_effect.clearance_percent, 0.0);
            assert!(!test.in_effect.met && !test.other.met);
        }
        // One part in 10^9 above it is a clearance of 1e-7 %, met.
        let test =
            option_5b_test(&instantaneous(basis * (1.0 + 1e-9)), &capability, VECTOR).unwrap();
        assert!(test.in_effect.met);
        assert!((test.in_effect.clearance_percent - 1e-7).abs() < 1e-9);
    }

    /// An element that cannot operate within 900 s at any current: the
    /// clearance is the limit, 999, at the end of the test. A very large
    /// clearance is limited to 999 as well, at its own limiting time.
    #[test]
    fn the_clearance_is_limited_to_999() {
        let overload = curve(&[(0.0, 1.1), (10.0, 1.0)], CurveInterpolation::Step);
        let capability = summed(example_voltage(), &[(40.0, 0.85, &overload)], &[]);
        let slow = definite(1200.0);
        let test = option_5b_test(
            &element(Some(&slow), None, 500.0, 5.0, (5.0, 0.0)),
            &capability,
            VECTOR,
        )
        .unwrap();
        assert_eq!(test.in_effect.clearance_percent, 999.0);
        assert!(test.in_effect.met);
        assert_eq!(test.in_effect.limiting_time_s, 900.0);
        assert_eq!(test.in_effect.operating_bound, None);
        close(test.in_effect.limiting_capability, 1054.29179591149);
        // Pickup 20 000 A: 20000 / 1159.72 - 1 is +1625 % at 10 s.
        let test = option_5b_test(
            &element(
                None,
                Some(OvercurrentKind::Instantaneous50),
                20_000.0,
                0.0,
                (0.0, 0.0),
            ),
            &capability,
            VECTOR,
        )
        .unwrap();
        assert_eq!(test.in_effect.clearance_percent, 999.0);
        assert_eq!(test.in_effect.limiting_time_s, 10.0);
        assert_eq!(test.in_effect.operating_bound, Some(20_000.0));
        // CURVES-C05. No test time bounds the element and the capability
        // has a breakpoint at 900 s itself: 1.2 from 0 s, 1.0 from 900 s.
        // The capability reported is the one just before 900 s,
        // 1.2 x 1054.2918 A = 1265.1502 A, not the 1054.2918 A that
        // begins there. Definite time 1000 s, tolerances 0 % and 0 s,
        // pickup 1400 A at -5 %.
        let late_step = curve(&[(0.0, 1.2), (900.0, 1.0)], CurveInterpolation::Step);
        let capability = summed(example_voltage(), &[(40.0, 0.85, &late_step)], &[]);
        assert_eq!(capability.test_times(), vec![900.0]);
        let slow = definite(1000.0);
        for sum in [VECTOR, ARITHMETIC] {
            let test = option_5b_test(
                &element(Some(&slow), None, 1400.0, 5.0, (0.0, 0.0)),
                &capability,
                sum,
            )
            .unwrap();
            for test in [test.in_effect, test.other] {
                assert_eq!(test.clearance_percent, 999.0);
                assert!(test.met);
                assert_eq!(test.limiting_time_s, 900.0);
                assert_eq!(test.operating_bound, None);
                close(test.limiting_capability, 1_265.150_155_093_79);
            }
            close(
                test.capability_at_limiting_time.arithmetic,
                1_265.150_155_093_79,
            );
            close(
                test.capability_at_limiting_time.vector,
                1_265.150_155_093_79,
            );
        }
    }

    /// CURVES-C04. Several test times with the same margin: the limiting
    /// time reported is the earliest of them. An instantaneous element,
    /// pickup 1200 A at -0 %, against one 40 MVA resource whose capability
    /// is 1.0 throughout with a point at 10 s: the test times are 10 s
    /// and 900 s, I_op is 1200 A and I_cap 1054.2918 A at both, the
    /// margin +13.8205 % at both. The limiting time is 10 s.
    #[test]
    fn the_earliest_of_equal_margins_is_the_limiting_time() {
        let flat = curve(&[(0.0, 1.0), (10.0, 1.0)], CurveInterpolation::Step);
        let capability = summed(example_voltage(), &[(40.0, 0.85, &flat)], &[]);
        assert_eq!(capability.test_times(), vec![10.0, 900.0]);
        let instantaneous = element(
            None,
            Some(OvercurrentKind::Instantaneous50),
            1200.0,
            0.0,
            (0.0, 0.0),
        );
        for sum in [VECTOR, ARITHMETIC] {
            let test = option_5b_test(&instantaneous, &capability, sum).unwrap();
            for test in [test.in_effect, test.other] {
                close(test.clearance_percent, 13.820_481_640_240_5);
                assert!(test.met);
                assert_eq!(test.limiting_time_s, 10.0);
                assert_eq!(test.operating_bound, Some(1200.0));
                close(test.limiting_capability, 1_054.291_795_911_49);
            }
        }
        // Three equal margins, the first of them at 1 s: a definite time
        // of 0.5 s (-5 % and -0.02 s) on a pickup of 1400 A at -5 %
        // against a capability of 1.2 throughout with points at 1 s and
        // 10 s. I_op is I_low = 1330 A at 1 s, 10 s and 900 s;
        // 1330 / 1265.1502 - 1 = +5.1259 %.
        let flat = curve(
            &[(0.0, 1.2), (1.0, 1.2), (10.0, 1.2)],
            CurveInterpolation::Step,
        );
        let capability = summed(example_voltage(), &[(40.0, 0.85, &flat)], &[]);
        assert_eq!(capability.test_times(), vec![1.0, 10.0, 900.0]);
        let delayed = definite(0.5);
        let test = option_5b_test(
            &element(Some(&delayed), None, 1400.0, 5.0, (5.0, 0.02)),
            &capability,
            VECTOR,
        )
        .unwrap();
        close(test.in_effect.clearance_percent, 5.125_861_514_944_36);
        assert_eq!(test.in_effect.limiting_time_s, 1.0);
        assert_eq!(test.other.limiting_time_s, 1.0);
    }

    #[test]
    fn unusable_arguments_are_typed_errors() {
        let flat = curve(&[(0.0, 1.0)], CurveInterpolation::Step);
        let resource = |mva_basis: f64, rated_pf: f64| ResourceBehind {
            mva_basis,
            rated_pf,
            capability: &flat,
        };
        // No resource behind the element in service (architecture 14.4
        // and 10.1): the option cannot be carried out for the arrangement.
        // It is no missing input, because there is no field to enter, and
        // no invalid one; the text of the issue is the reason.
        for reactive in [&[20.0][..], &[]] {
            let error = summed_capability(21.9, &[], reactive).unwrap_err();
            assert!(!error.is_missing_only());
            assert_eq!(error.missing().count(), 0);
            assert_eq!(error.invalid().count(), 0);
            let issue = error.not_available().expect("not available");
            assert_eq!(issue.input, CurveInput::Resources);
            assert_eq!(issue.defect, Defect::NoneInService);
            assert_eq!(issue.path(), None);
            assert_eq!(
                error.to_string(),
                "No asynchronous resource behind the element is in service: there is no capability to test against"
            );
        }
        // With a resource in service nothing says "not available", also
        // where an input cannot be used.
        let error = summed_capability(0.0, &[resource(40.0, 0.85)], &[]).unwrap_err();
        assert!(error.not_available().is_none());
        assert_eq!(error.invalid().count(), 1);
        // Not available whatever else is wrong: no entry would give a
        // capability.
        let error = summed_capability(0.0, &[], &[-3.0]).unwrap_err();
        assert!(error.not_available().is_some());
        // Every unusable number is named, with its place in the list.
        let error = summed_capability(
            0.0,
            &[
                resource(40.0, 0.85),
                resource(-1.0, 1.2),
                resource(f64::NAN, 0.0),
            ],
            &[5.0, -3.0],
        )
        .unwrap_err();
        let found: Vec<_> = error
            .issues()
            .iter()
            .map(|issue| (issue.input, issue.index))
            .collect();
        assert_eq!(
            found,
            vec![
                (CurveInput::VoltageKv, None),
                (CurveInput::MvaBasis, Some(1)),
                (CurveInput::PowerFactor, Some(1)),
                (CurveInput::MvaBasis, Some(2)),
                (CurveInput::PowerFactor, Some(2)),
                (CurveInput::ReactiveMvar, Some(1)),
            ]
        );
        assert_eq!(
            error.issues()[1].to_string(),
            "MVA basis of the resource (entry 2) = -1 is not usable: it must be greater than 0"
        );
        // Currents that are not representable.
        assert!(summed_capability(1e-300, &[resource(1e300, 1.0)], &[]).is_err());
        assert!(summed_capability(1e300, &[resource(1e-300, 1.0)], &[]).is_err());
        assert!(summed_capability(1e-300, &[resource(1.0, 1.0)], &[1e300]).is_err());
        // Times.
        let capability = summed(21.9, &[(40.0, 0.85, &flat)], &[]);
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let error = capability.just_before(bad).unwrap_err();
            assert_eq!(error.issues()[0].input, CurveInput::Time);
        }
        assert!(capability.at(0.0).is_ok());
        assert!(capability.at(-1.0).is_err());
    }
}
