//! Capability of the asynchronous resources behind an element and the
//! test of Option 5b: architecture 14.3 and 14.4.

use crate::model::{CapabilityCurve, CapabilitySum, CurveInterpolation, CurvePoint};

use super::compare::margin_percent;
use super::error::{
    check_argument, check_value, finite_result, positive_result, Coordinate, CurveError,
    CurveInput, CurveIssue, Defect, Issues, ValueRange,
};
use super::math;
use super::tolerance::{FastestBoundary, FastestCharacteristic};

/// Range of the time of a capability point, seconds (catalogue): 0 or
/// greater.
const TIME_RANGE: ValueRange = ValueRange::NON_NEGATIVE;
/// Range of the multiple of a capability point (catalogue and architecture
/// 14.3, item 4): no multiple below 1.0.
const MULTIPLE_RANGE: ValueRange = ValueRange::at_least(1.0);
/// Range of the rated power factor of a resource (catalogue): greater
/// than 0, up to 1 included.
const POWER_FACTOR_RANGE: ValueRange = ValueRange::POSITIVE.up_to(1.0);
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
/// RULE-GAP: the rules do not say what an entered curve without a point
/// is. Read here as not entered, a missing input, as the migration of
/// architecture 19 does with an empty list of an older project.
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
        let mut checked = |coordinate: Coordinate, value: f64, allowed: ValueRange| {
            match check_value(value, allowed) {
                Ok(value) => value,
                Err(defect) => {
                    issues.push(CurveIssue::at_point(input, index, Some(coordinate), defect));
                    f64::NAN
                }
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

    /// How the curve is read between its points.
    pub fn interpolation(&self) -> CurveInterpolation {
        self.interpolation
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
        let Some(from) = count.checked_sub(1).and_then(|index| self.points.get(index)) else {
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
pub(super) fn amperes(mva: f64, kv: f64) -> f64 {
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
/// RULE-GAP: the rules speak of "every in-service asynchronous resource
/// behind" and do not say what the capability is with none. An empty list
/// of resources is refused here as a missing input: a capability of the
/// reactive devices alone, or of nothing, would be a test that almost
/// every setting passes.
pub fn summed_capability(
    voltage_kv: f64,
    resources: &[ResourceBehind<'_>],
    reactive_mvar: &[f64],
) -> Result<SummedCapability, CurveError> {
    let mut issues = Issues::new();
    let voltage = issues.checked(CurveInput::VoltageKv, voltage_kv, ValueRange::POSITIVE);
    if resources.is_empty() {
        issues.push(CurveIssue::new(CurveInput::Resources, Defect::Missing));
    }
    let mut checked_at = |input: CurveInput, index: usize, value: f64, allowed: ValueRange| {
        match check_value(value, allowed) {
            Ok(value) => Some(value),
            Err(defect) => {
                issues.push(CurveIssue::at_point(input, index, None, defect));
                None
            }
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
            ValueRange::NON_NEGATIVE,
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
    /// `V`: the Option 5 voltage at the relay location, kV.
    pub fn voltage_kv(&self) -> f64 {
        self.voltage_kv
    }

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
    /// 0, 900 s, and in every interval read as `logLog` 16 further times
    /// equally spaced in `log(t)`. The last of them is 900 s.
    ///
    /// RULE-GAP: 14.4 lists every breakpoint time and also says that the
    /// test ends at 900 s. Read here: a time above 900 s is not tested;
    /// the capability beyond 900 s is the business of Exclusion 7. The 16
    /// further times are taken in each interval between two consecutive
    /// points of a curve entered as `logLog`, the first interval, which
    /// is read as a step, excepted.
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
/// RULE-GAP: the rules do not say what is reported when the element
/// cannot operate within any test time at any current (`I_op` unbounded
/// throughout). Read here: the clearance is the limit, 999, and the
/// limiting time is the end of the test, 900 s.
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
        let margin = margin_percent(current, capability_current);
        if margin < smallest {
            smallest = margin;
            test.limiting_time_s = time_s;
            test.limiting_capability = capability_current;
            test.operating_bound = Some(current);
        }
    }
    // The margins are those of finite currents against a capability
    // greater than 0: the smallest is a number, or still unbounded.
    test.clearance_percent = smallest.min(CLEARANCE_LIMIT_PERCENT);
    test.met = test.clearance_percent > 0.0;
    Ok(test)
}
