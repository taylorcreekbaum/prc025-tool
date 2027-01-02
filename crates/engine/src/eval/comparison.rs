//! The comparison of a setting with the limit of an option, the margin,
//! the configuration that governs an option, and the availability of an
//! option as far as the settings decide it: rules, sections 10.1 and 10.2
//! (`docs/architecture.md`).
//!
//! The layer of the limits (`options`) gives every option of the cell
//! with the limit of every configuration in primary quantities. This
//! layer converts the settings (`settings`, section 11), makes the
//! comparison of the option for every configuration (this module for a
//! pickup and a control voltage, `distance` for section 12, `restraint`
//! for section 13.1, `capability` for section 14), and fills the option in
//! the type of the contract. It decides no verdict: which option governs
//! the element, the exclusions, the statuses and the override are the
//! business of the layers after it.

use crate::basis_record::name_or_id;
use crate::calc::compare::{compare as compare_values, CompareError, Requirement};
use crate::calc::curves::{resolve_element_curve, CurveError, CurveInput, Defect};
use crate::catalog::{DiagnosticCode, FieldSpec};
use crate::configurations::{margin_quantity, quantity, rounded, told_apart};
use crate::model::{CapabilitySum, ElementFunction, ProtectionElement, RestraintEvaluation};
use crate::result::{
    Availability, CalcStep, CharacteristicOutcome, Diagnostic, InputRef, Limit, LimitKind,
    MissingInput, MissingKind, OptionResult, Quantity, RefTarget, RestraintOutcome,
    SettingInterpretation, SettingRole, Severity, Unit,
};

use super::fields::{missing_input, raise, Lack};
use super::location::{element_ref, node_ref, Device, Location};
use super::network::Net;
use super::options::{
    availability_of, needed_and_required, reason_of, step, Detail, ElementLimits, OptionLimits,
};
use super::settings::{self, at_relay, Converted, Settings};
use super::{capability, distance, restraint};

/// Where the rules of the comparison are written.
const REFERENCE: &str = "Design rules, section 10.2";

/// What the comparison of one element reads.
#[derive(Clone, Copy)]
pub(crate) struct Ask<'a> {
    pub net: &'a Net<'a>,
    pub specs: &'a [FieldSpec],
    pub device: &'a Device<'a>,
    pub element: &'a ProtectionElement,
    pub found: &'a Location,
    /// The units in effect, by position.
    pub units: &'a [usize],
    /// The reactive devices that count behind the element, by position.
    pub reactive_devices: &'a [usize],
    pub limits: &'a ElementLimits,
}

/// One option of an element after the comparison.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OptionCompared {
    /// The option in the type of the contract. Beyond what the layer of
    /// the limits filled: the state and the reason with what the settings
    /// lack, `pass`, `marginPercent`, `restraint` and `governing` of every
    /// configuration, `governingConfigurationId`, the numbers of the
    /// governing configuration with the steps of the comparison,
    /// `Limit.secondary`, `.inSettingUnit` and `.maxReachAtMta`,
    /// `comparedSetting`, `pass`, `marginPercent`, `restraint` and
    /// `characteristic`. `governing` and `leastRestrictive` of the option
    /// belong to the verdict and are left false.
    pub result: OptionResult,
    /// Distance: the option is met and the rule of section 12.3 holds for
    /// it. `characteristic-reshaped` is raised for the governing option,
    /// which the verdict names.
    pub reshaped: bool,
}

/// What sections 10.2 and 11 to 14 give for one element.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ElementComparison {
    /// The settings as programmed and as installed (section 11).
    pub settings: Vec<SettingInterpretation>,
    /// Every option of the element, in the order of the layer of the
    /// limits.
    pub options: Vec<OptionCompared>,
    /// Every missing input of an option, of the limit and of the setting,
    /// once, with the options that need it and whether the element has no
    /// verdict without it (section 10.3); then the inputs that only the
    /// reading of a compliance choice that is not in effect needs, which
    /// are never required.
    pub missing: Vec<MissingInput>,
    /// The diagnostics of sections 10.3 (`choice-changes-outcome`) and 11
    /// to 14, in the order raised.
    pub diagnostics: Vec<Diagnostic>,
    /// True where a setting was converted through an installed ratio that
    /// differs from the programmed one (register entry
    /// `installed-ratios-used`, section 11.3).
    pub ratio_mismatch: bool,
    /// Distance, directional toward the generating units: the reversed
    /// characteristic has no point with `R > 0` and `X >= 0` (section
    /// 12.1). The status `directional-toward-generation` follows from it.
    pub no_export_when_reversed: bool,
}

/// One calculation of an option: a configuration, or the one calculation
/// of an option that is evaluated once.
pub(super) struct Point<'o> {
    /// Position in `OptionResult.configurations`; `None` for an option
    /// evaluated once.
    pub configuration: Option<usize>,
    pub detail: &'o Detail,
    /// The units in effect that are in service, by position.
    pub in_service: Vec<usize>,
}

impl Point<'_> {
    /// The limit of Table 1 in primary quantities, as calculated.
    pub(super) fn limit(&self) -> Option<f64> {
        let limit = self.detail.limit.as_ref()?;
        limit.primary.as_ref().map(|primary| primary.value)
    }

    /// The angle of the load, degrees, as calculated.
    pub(super) fn theta(&self) -> Option<f64> {
        let limit = self.detail.limit.as_ref()?;
        limit.load_angle_deg.as_ref().map(|angle| angle.value)
    }

    /// The voltage of the option in primary kV.
    pub(super) fn voltage_kv(&self) -> Option<f64> {
        let voltage = self.detail.voltage.as_ref()?;
        voltage.voltage_kv.as_ref().map(|kv| kv.value)
    }
}

/// What a comparison gives for one calculation of an option.
#[derive(Debug, Clone, Default)]
pub(super) struct Verdict {
    pub met: bool,
    /// The margin of the deciding comparison, percent (10.2).
    pub margin: f64,
    /// The steps of the comparison, after those of the limit.
    pub steps: Vec<CalcStep>,
    /// The limit at the relay terminals.
    pub secondary: Option<Quantity>,
    pub restraint: Option<RestraintOutcome>,
    pub characteristic: Option<CharacteristicOutcome>,
    /// The outcome under the reading of a compliance choice that is not
    /// in effect, where it could be calculated (10.3).
    pub other_reading: Option<bool>,
    pub reshaped: bool,
    /// Distance: `Limit.maxReachAtMta` for this limit, relay ohms.
    pub max_reach_at_mta: Option<Quantity>,
}

/// The comparison of an option in all its calculations.
#[derive(Debug, Clone, Default)]
pub(super) struct Compared {
    /// One verdict for each point, in their order.
    pub verdicts: Vec<Verdict>,
    /// `SettingInterpretation.id` of the setting that is compared.
    pub setting: &'static str,
    /// `Limit.inSettingUnit`.
    pub in_setting_unit: String,
    /// The statement of the limit where this layer writes it (Option 5b).
    pub statement: Option<String>,
}

/// The outcome of an option under the two readings of a compliance choice
/// (10.3).
struct Reading {
    choice: Choice,
    option: String,
    in_effect: bool,
    other: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    RestraintVoltage,
    CapabilitySum,
}

pub(super) struct Work<'a> {
    pub ask: Ask<'a>,
    /// The element, for messages.
    pub name: String,
    pub settings: Settings,
    pub raised: Vec<Diagnostic>,
    /// What the reading of a compliance choice that is not in effect
    /// lacks: listed on the element, never required (13.1).
    pub further: Lack,
    /// The restraint data of a 51V-R are not entered and the comparison
    /// at full voltage decides (13.1, rule 3).
    pub restraint_not_entered: bool,
    /// The largest multiple that a test needed above the last point of a
    /// `custom` curve (14.1, rule 2).
    pub too_short: Option<f64>,
    /// A distance element was tested in both orientations (12.1).
    pub both_orientations: bool,
    pub no_export_when_reversed: bool,
}

impl Work<'_> {
    pub(super) fn invalid(&self, reason: &str) -> Lack {
        Lack::invalid(format!("Element {}: {reason}", self.name))
    }

    pub(super) fn diagnostic(
        &mut self,
        severity: Severity,
        code: DiagnosticCode,
        message: String,
        at: InputRef,
    ) {
        raise(
            &mut self.raised,
            Diagnostic {
                severity,
                code,
                message,
                at: Some(at),
                related: Vec::new(),
            },
        );
    }

    /// A refusal of the comparison kernel as what the option lacks: never
    /// a number (10.2).
    pub(super) fn compare_lack(&self, error: CompareError) -> Lack {
        self.invalid(&format!("the comparison cannot be made ({error})."))
    }

    /// What a refusal of the curves kernel means for an option (13.1,
    /// 14.1 to 14.4): an input that is not entered is a missing input at
    /// its path; an input that cannot be used is an Error at its field
    /// and the option is `invalidInputs`; an arrangement the option
    /// cannot be carried out for is `notAvailable`. `resource` is the
    /// asynchronous resource that a capability curve belongs to.
    pub(super) fn curve_lack(&mut self, error: &CurveError, resource: Option<usize>) -> Lack {
        let ask = self.ask;
        let mut lack = Lack::default();
        for issue in error.issues() {
            if issue.is_not_available() {
                lack.add(&Lack::not_available(format!(
                    "Element {}: {issue}.",
                    self.name
                )));
                continue;
            }
            let Some(base) = issue.input.path() else {
                lack.add(&self.invalid(&format!("{issue}.")));
                continue;
            };
            let of_resource = base.starts_with("component.");
            let place = |path: &str| match (of_resource, resource) {
                (true, Some(resource)) => node_ref(ask.net, resource, path),
                _ => element_ref(ask.device, ask.element, path),
            };
            let owner = match (of_resource, resource) {
                (true, Some(resource)) => ask.net.label(resource),
                _ => format!("Element {}", self.name),
            };
            // A rule of one value is held at the value; a rule between
            // the values of a list at the list (19.3, item 4).
            let own_value = matches!(
                issue.defect,
                Defect::Missing
                    | Defect::NotFinite
                    | Defect::OutOfRange { .. }
                    | Defect::AboveMustTrip { .. }
            );
            let path = match issue.path() {
                Some(path) if own_value => path,
                _ => base.to_string(),
            };
            let text = format!("{owner}: {issue}.");
            if issue.is_missing() {
                let choice = issue.input == CurveInput::CurveMultiplesOf;
                lack.add(&Lack::missing(missing_input(
                    place(&path),
                    if choice {
                        MissingKind::Choice
                    } else {
                        MissingKind::Value
                    },
                    if choice {
                        "what the published time curve is drawn against: multiples of the setting, or of the current at which the unit picks up"
                    } else {
                        "a value of the relay or of the resource"
                    },
                    &owner,
                    text,
                )));
                continue;
            }
            if of_resource {
                self.diagnostic(
                    Severity::Error,
                    DiagnosticCode::CapabilityCurveInvalid,
                    format!("{text} Option 5b is not tested against this curve."),
                    place("component.capabilityCurve"),
                );
            }
            if !of_resource || own_value {
                self.diagnostic(
                    Severity::Error,
                    DiagnosticCode::ValueOutOfRange,
                    format!("{text} It is not used, and no other value is put in its place."),
                    place(&path),
                );
            }
            lack.add(&Lack::invalid(text));
        }
        lack
    }
}

/// `100 x (value - limit) / limit` or its mirror, with the outcome, by
/// the one comparison of section 10.2.
pub(super) fn held_against(
    work: &Work,
    requirement: Requirement,
    value: f64,
    limit: f64,
) -> Result<(bool, f64), Lack> {
    compare_values(requirement, value, limit)
        .map(|comparison| (comparison.met, comparison.margin_percent))
        .map_err(|error| work.compare_lack(error))
}

/// The step that states a comparison and its margin.
pub(super) fn margin_step(
    symbol: &str,
    formula: &str,
    value: &Quantity,
    limit: &Quantity,
    margin: f64,
    met: bool,
) -> CalcStep {
    let mut step = step(
        symbol,
        if met {
            "Margin of the setting to the limit: the option is met"
        } else {
            "Margin of the setting to the limit: the option is not met"
        },
        formula,
        format!("{} against {}", value.text, limit.text),
        margin,
        Unit::Percent,
        REFERENCE,
    );
    step.result = margin_quantity(margin).text;
    step.basis = vec!["assumption:strict-comparison".to_string()];
    step
}

/// A value of the grid of `decimals` decimals, as a person would enter
/// it.
fn on_grid(count: f64, decimals: usize) -> Option<(f64, String)> {
    let mut scale = 1.0;
    for _ in 0..decimals {
        scale *= 10.0;
    }
    let text = rounded(count / scale, decimals);
    let value: f64 = text.parse().ok()?;
    value.is_finite().then_some((value, text))
}

/// The bound on a setting in its own unit (10.2, `Limit.inSettingUnit`):
/// the smallest value (`smallest`) or the largest value, at the decimals
/// of the unit, for which `met` holds. `met` is the comparison of the
/// option in every configuration; it holds for every value beyond the
/// bound and for none before it. `near` is the value at which the
/// setting equals the most restrictive limit. The bound is found by
/// making the comparison, so a value equal to it meets the option.
pub(super) fn bound_in_setting_unit(
    unit: settings::EnteredUnit,
    near: f64,
    smallest: bool,
    met: &dyn Fn(f64) -> bool,
) -> String {
    if !near.is_finite() || near <= 0.0 || near > 1e12 {
        return String::new();
    }
    let decimals = unit.decimals(near);
    let mut scale = 1.0;
    for _ in 0..decimals {
        scale *= 10.0;
    }
    // Whole counts of the last decimal on either side of the limit.
    let mut low = (near * (1.0 - 1e-9) * scale).floor() - 1.0;
    let mut high = (near * (1.0 + 1e-9) * scale).ceil() + 1.0;
    if low < 0.0 {
        low = 0.0;
    }
    let holds = |count: f64| on_grid(count, decimals).is_some_and(|(value, _)| met(value));
    let (beyond, before) = if smallest { (high, low) } else { (low, high) };
    if !holds(beyond) || holds(before) {
        return String::new();
    }
    // `met` holds at one end and not at the other: halve the interval.
    for _ in 0..80 {
        if high - low <= 1.0 {
            break;
        }
        let middle = ((low + high) / 2.0).floor();
        if holds(middle) == smallest {
            high = middle;
        } else {
            low = middle;
        }
    }
    let count = if smallest { high } else { low };
    match on_grid(count, decimals) {
        Some((_, text)) => format!("{text} {}", unit.text()),
        None => String::new(),
    }
}

/// An overcurrent element, and a 51V-C under a current option: the
/// pickup must exceed the limit, `I_pickup > I_lim` (10.2 and 13.2).
fn pickup(work: &mut Work, points: &[Point]) -> Result<Compared, Lack> {
    let pickup = match work.settings.pickup.clone() {
        Some(pickup) => pickup?,
        None => return Err(work.invalid("it has no pickup to compare.")),
    };
    let value = pickup.primary();
    let mut compared = Compared {
        setting: "pickup",
        ..Compared::default()
    };
    let mut limits: Vec<f64> = Vec::new();
    for point in points {
        let Some(limit) = point.limit() else {
            return Err(work.invalid("the limit of the option is not formed."));
        };
        let (met, margin) = held_against(work, Requirement::Above, value, limit)?;
        limits.push(limit);
        compared.verdicts.push(Verdict {
            met,
            margin,
            steps: vec![margin_step(
                "margin",
                "100 x (I_pickup - I_lim) / I_lim",
                &quantity(value, Unit::APrimary),
                &quantity(limit, Unit::APrimary),
                margin,
                met,
            )],
            secondary: at_relay(limit, &pickup.scale, Unit::ASecondary),
            ..Verdict::default()
        });
    }
    compared.in_setting_unit = pickup_bound(&pickup, &limits, &[]);
    Ok(compared)
}

/// The smallest pickup for which `m x I_pickup > I_lim` in every
/// configuration (10.2): `multipliers` holds `m` of each limit, 1 where
/// it is empty.
pub(super) fn pickup_bound(pickup: &Converted, limits: &[f64], multipliers: &[f64]) -> String {
    let factor = pickup.scale.factor();
    let multiplier = |index: usize| multipliers.get(index).copied().unwrap_or(1.0);
    let near = (limits.iter().enumerate())
        .map(|(index, limit)| limit / (factor * multiplier(index)))
        .fold(0.0, f64::max);
    let met = |setting: f64| {
        limits.iter().enumerate().all(|(index, limit)| {
            compare_values(
                Requirement::Above,
                pickup.scale.primary(setting) * multiplier(index),
                *limit,
            )
            .is_ok_and(|comparison| comparison.met)
        })
    };
    if limits.is_empty() {
        return String::new();
    }
    bound_in_setting_unit(pickup.unit, near, true, &met)
}

/// A 51V-C under Options 3 and 6: the control voltage must be less than
/// the limit, `V_set < V_lim` (10.2 and 13.2).
fn control_voltage(work: &mut Work, points: &[Point]) -> Result<Compared, Lack> {
    let control = match work.settings.control_voltage.clone() {
        Some(control) => control?,
        None => return Err(work.invalid("it has no control voltage to compare.")),
    };
    let value = control.primary();
    let mut compared = Compared {
        setting: "controlVoltage",
        ..Compared::default()
    };
    let mut limits: Vec<f64> = Vec::new();
    for point in points {
        let Some(limit) = point.limit() else {
            return Err(work.invalid("the limit of the option is not formed."));
        };
        let (met, margin) = held_against(work, Requirement::Below, value, limit)?;
        limits.push(limit);
        compared.verdicts.push(Verdict {
            met,
            margin,
            steps: vec![margin_step(
                "margin",
                "100 x (V_lim - V_set) / V_lim",
                &quantity(value, Unit::Kv),
                &quantity(limit, Unit::Kv),
                margin,
                met,
            )],
            secondary: at_relay(limit, &control.scale, Unit::VSecondaryLineToLine),
            ..Verdict::default()
        });
    }
    if let Some(near) = limits.iter().copied().reduce(f64::min) {
        let met = |setting: f64| {
            limits.iter().all(|limit| {
                compare_values(Requirement::Below, control.scale.primary(setting), *limit)
                    .is_ok_and(|comparison| comparison.met)
            })
        };
        compared.in_setting_unit =
            bound_in_setting_unit(control.unit, near / control.scale.factor(), false, &met);
    }
    Ok(compared)
}

/// The calculations of an option: its configurations that were
/// calculated, or its one calculation.
fn points_of<'o>(ask: &Ask, option: &'o OptionLimits) -> Vec<Point<'o>> {
    if option.result.configurations.is_empty() {
        return (option.details.iter().take(1))
            .map(|detail| Point {
                configuration: None,
                detail,
                in_service: ask.units.to_vec(),
            })
            .collect();
    }
    let mut points = Vec::new();
    for (index, configuration) in option.result.configurations.iter().enumerate() {
        if !configuration.calculated {
            continue;
        }
        let detail = (option.details.iter())
            .find(|detail| detail.configuration_id == configuration.configuration_id);
        if let Some(detail) = detail {
            points.push(Point {
                configuration: Some(index),
                detail,
                in_service: (configuration.in_service_behind.iter())
                    .filter_map(|id| ask.net.position(id))
                    .collect(),
            });
        }
    }
    points
}

/// One option of the element (10.1 and 10.2): compared in every
/// calculation, or not available with what it lacks.
fn option_compared(
    work: &mut Work,
    option: &OptionLimits,
    readings: &mut Vec<Reading>,
) -> OptionCompared {
    let ask = work.ask;
    let mut result = option.result.clone();
    // 10.1, items 2 and 4: nothing more is asked of an option that was
    // not examined.
    if !option.examined {
        return OptionCompared {
            result,
            reshaped: false,
        };
    }
    let points = points_of(&ask, option);
    let compared: Result<Compared, Lack> = match (&ask.element.function, option.kind) {
        (ElementFunction::Distance(function), LimitKind::MaxImpedance) => {
            distance::compare(work, function, &points)
        }
        (
            ElementFunction::Overcurrent(_) | ElementFunction::VoltageControlled(_),
            LimitKind::MinPickup,
        ) => pickup(work, &points),
        (ElementFunction::VoltageRestrained(function), LimitKind::MinPickup) => {
            restraint::compare(work, function, option, &points)
        }
        (ElementFunction::VoltageControlled(_), LimitKind::MaxVoltage) => {
            control_voltage(work, &points)
        }
        (
            ElementFunction::Overcurrent(_)
            | ElementFunction::VoltageRestrained(_)
            | ElementFunction::VoltageControlled(_),
            LimitKind::CharacteristicClearance,
        ) => capability::compare(work, &points),
        // 9.2: an option lies in the family of the element; what does not
        // is refused by the override (`override-invalid`) and is never
        // compared.
        _ => Err(Lack::not_available(format!(
            "Element {}: Option {} compares a quantity that the element does not measure.",
            work.name, result.option
        ))),
    };

    let mut lack = option.lack.clone();
    let mut reshaped = false;
    match compared {
        Err(other) => {
            // 14.4: with no asynchronous resource in service there is no
            // capability to test against, whatever else is missing.
            if option.kind == LimitKind::CharacteristicClearance
                && !other.not_available.is_empty()
            {
                lack = Lack {
                    not_available: other.not_available.clone(),
                    ..Lack::default()
                };
            } else {
                lack.add(&other);
            }
        }
        Ok(compared) if lack.is_empty() && compared.verdicts.len() == points.len() => {
            reshaped = fill(work, &mut result, &points, compared, readings, option.kind);
        }
        Ok(_) => {}
    }
    if !lack.is_empty() {
        // 10.1, item 2: an option that is not available shows no number
        // of its own.
        result.voltage = None;
        result.load = None;
        result.steps = Vec::new();
        result.limit = None;
        result.entered_criterion = false;
        if option.kind == LimitKind::CharacteristicClearance && !lack.not_available.is_empty() {
            let note = reason_of(&lack);
            for (index, configuration) in result.configurations.iter_mut().enumerate() {
                let tested = points.iter().find(|point| point.configuration == Some(index));
                let none = tested.is_some_and(|point| capability::none_in_service(&ask, point));
                if none {
                    *configuration = crate::result::ConfigurationOutcome {
                        configuration_id: configuration.configuration_id.clone(),
                        configuration_name: configuration.configuration_name.clone(),
                        in_service_behind: configuration.in_service_behind.clone(),
                        in_service_through_transformer: Vec::new(),
                        transformer_flows: Vec::new(),
                        load: None,
                        voltage_kv: None,
                        voltage_pu: None,
                        limit: None,
                        pass: None,
                        margin_percent: None,
                        restraint: None,
                        governing: false,
                        calculated: false,
                        note: note.clone(),
                    };
                }
            }
        }
    }
    result.availability = availability_of(&lack);
    result.availability_reason = reason_of(&lack);
    result.missing = lack.missing;
    OptionCompared { result, reshaped }
}

/// The outcome of a comparison in the type of the contract (10.1, item
/// 3, and 10.2): every configuration with its outcome and margin, the
/// most restrictive one as the governing configuration, and its numbers
/// as those of the option. True where the option is met and reshaped
/// (12.3).
fn fill(
    work: &mut Work,
    result: &mut OptionResult,
    points: &[Point],
    compared: Compared,
    readings: &mut Vec<Reading>,
    kind: LimitKind,
) -> bool {
    // The margin of an option is the smallest of its margins; of equal
    // margins the first configuration governs.
    let mut governing: Option<usize> = None;
    for (index, verdict) in compared.verdicts.iter().enumerate() {
        let smaller = governing
            .and_then(|other| compared.verdicts.get(other))
            .is_none_or(|other| verdict.margin < other.margin);
        if smaller {
            governing = Some(index);
        }
    }
    let Some(governing) = governing else {
        return false;
    };
    for (index, (point, verdict)) in points.iter().zip(&compared.verdicts).enumerate() {
        let Some(configuration) =
            (point.configuration).and_then(|place| result.configurations.get_mut(place))
        else {
            continue;
        };
        configuration.pass = Some(verdict.met);
        configuration.margin_percent = Some(margin_quantity(verdict.margin));
        configuration.restraint = verdict.restraint.clone();
        configuration.governing = index == governing;
        if index == governing {
            result.governing_configuration_id = Some(configuration.configuration_id.clone());
        }
    }
    let (Some(point), Some(verdict)) = (points.get(governing), compared.verdicts.get(governing))
    else {
        return false;
    };
    let met = compared.verdicts.iter().all(|verdict| verdict.met);
    result.voltage = point.detail.voltage.clone();
    result.load = point.detail.load.clone();
    result.steps = point.detail.steps.clone();
    result.steps.extend(verdict.steps.iter().cloned());
    let mut limit = point.detail.limit.clone().unwrap_or_else(|| Limit {
        kind,
        primary: None,
        secondary: None,
        in_setting_unit: String::new(),
        load_angle_deg: None,
        max_reach_at_mta: None,
        statement: String::new(),
    });
    limit.secondary = verdict.secondary.clone();
    limit.in_setting_unit = compared.in_setting_unit.clone();
    limit.max_reach_at_mta = verdict.max_reach_at_mta.clone();
    if let Some(statement) = &compared.statement {
        limit.statement = statement.clone();
    }
    // 17.4: a setting and its limit that differ are never printed alike.
    let tested = (work.settings.interpretations.iter_mut())
        .find(|setting| setting.id == compared.setting && setting.role == SettingRole::Tested);
    if let Some(setting) = tested {
        let decided_by_setting = verdict
            .restraint
            .as_ref()
            .is_none_or(|restraint| restraint.deciding == RestraintEvaluation::AtFullVoltage);
        if kind != LimitKind::MaxImpedance && decided_by_setting {
            apart(&mut setting.actual_primary, &mut limit.primary);
            apart(&mut setting.relay_secondary, &mut limit.secondary);
        }
    }
    result.limit = Some(limit);
    result.compared_setting = Some(compared.setting.to_string());
    result.pass = Some(met);
    result.margin_percent = Some(margin_quantity(verdict.margin));
    result.restraint = verdict.restraint.clone();
    result.characteristic = verdict.characteristic.clone();
    for key in result.steps.iter().flat_map(|step| step.basis.iter()) {
        if !result.basis.contains(key) {
            result.basis.push(key.clone());
        }
    }

    // 10.3: the outcome under the other reading of a compliance choice,
    // where every configuration has one.
    let other: Option<Vec<bool>> = (compared.verdicts.iter())
        .map(|verdict| verdict.other_reading)
        .collect();
    let choice = match (&work.ask.element.function, kind) {
        (ElementFunction::VoltageRestrained(_), LimitKind::MinPickup) => {
            Some(Choice::RestraintVoltage)
        }
        (_, LimitKind::CharacteristicClearance) => Some(Choice::CapabilitySum),
        _ => None,
    };
    if let (Some(choice), Some(other)) = (choice, other) {
        readings.push(Reading {
            choice,
            option: result.option.clone(),
            in_effect: met,
            other: other.iter().all(|met| *met),
        });
    }
    met && compared.verdicts.iter().any(|verdict| verdict.reshaped)
}

/// 17.4: the text of a setting and of its limit with as many decimals as
/// tell them apart. The setting keeps the longest text that an option
/// asked of it.
fn apart(setting: &mut Option<Quantity>, limit: &mut Option<Quantity>) {
    if let (Some(own), Some(other)) = (setting.as_mut(), limit.as_mut()) {
        let (setting_text, limit_text) = told_apart(own, other);
        if setting_text.text.len() > own.text.len() {
            *own = setting_text;
        }
        *other = limit_text;
    }
}

/// A field of the study (architecture 19.2).
fn study_ref(path: &str) -> InputRef {
    InputRef {
        target: RefTarget::Project,
        path: path.to_string(),
        ..InputRef::default()
    }
}

/// 10.3, rule 2: `choice-changes-outcome`, once for the element and the
/// choice, where the outcome of an available option differs between the
/// two readings.
fn choice_changes_outcome(work: &mut Work, readings: &[Reading], choice: Choice) {
    let concerned: Vec<&Reading> = (readings.iter())
        .filter(|reading| reading.choice == choice && reading.in_effect != reading.other)
        .collect();
    if concerned.is_empty() {
        return;
    }
    let study = &work.ask.net.project.study;
    let (path, name, in_effect, other) = match choice {
        Choice::RestraintVoltage => {
            let in_effect = study
                .restraint_evaluation
                .unwrap_or(RestraintEvaluation::AtFullVoltage);
            let texts = match in_effect {
                RestraintEvaluation::AtFullVoltage => ("atFullVoltage", "atCalculatedVoltage"),
                RestraintEvaluation::AtCalculatedVoltage => {
                    ("atCalculatedVoltage", "atFullVoltage")
                }
            };
            (
                "study.restraintEvaluation",
                "restrained-overcurrent-voltage",
                texts.0,
                texts.1,
            )
        }
        Choice::CapabilitySum => {
            let in_effect = study
                .capability_sum
                .unwrap_or(CapabilitySum::VectorAtRatedPowerFactor);
            let texts = match in_effect {
                CapabilitySum::VectorAtRatedPowerFactor => {
                    ("vectorAtRatedPowerFactor", "arithmetic")
                }
                CapabilitySum::Arithmetic => ("arithmetic", "vectorAtRatedPowerFactor"),
            };
            ("study.capabilitySum", "capability-sum", texts.0, texts.1)
        }
    };
    let word = |met: bool| if met { "met" } else { "not met" };
    let outcomes: Vec<String> = (concerned.iter())
        .map(|reading| {
            format!(
                "Option {}: {} under {in_effect}, {} under {other}",
                reading.option,
                word(reading.in_effect),
                word(reading.other)
            )
        })
        .collect();
    let message = format!(
        "Element {}: the outcome depends on the compliance choice {name}. The option in effect is {in_effect}. {}. The verdict is that of the option in effect.",
        work.name,
        outcomes.join("; ")
    );
    work.diagnostic(
        Severity::Warning,
        DiagnosticCode::ChoiceChangesOutcome,
        message,
        study_ref(path),
    );
}

/// The settings of one element as programmed and as installed, and every
/// option of it compared with its limit (sections 10.1, 10.2 and 11 to
/// 14).
pub(crate) fn compare(ask: &Ask) -> ElementComparison {
    let element = ask.element;
    let voltage_option = (ask.limits.options.iter()).any(|o| o.kind == LimitKind::MaxVoltage);
    let settings = settings::interpret(&settings::Ask {
        net: ask.net,
        specs: ask.specs,
        device: ask.device,
        element,
        found: ask.found,
        voltage_option,
    });
    let mut work = Work {
        ask: *ask,
        name: name_or_id(&element.label, &element.id).to_string(),
        raised: settings.diagnostics.clone(),
        settings,
        further: Lack::default(),
        restraint_not_entered: false,
        too_short: None,
        both_orientations: false,
        no_export_when_reversed: false,
    };
    let mut readings: Vec<Reading> = Vec::new();
    let mut options: Vec<OptionCompared> = Vec::new();
    for option in &ask.limits.options {
        options.push(option_compared(&mut work, option, &mut readings));
    }
    let calculated = (options.iter())
        .any(|option| option.result.availability == Availability::Available);

    // 12.1: a distance element without a stated direction.
    if work.both_orientations {
        let message = format!(
            "Element {}: no direction is stated. Its characteristic is tested as entered and turned by 180 degrees, and for each option the larger reach along the load ray decides.",
            work.name
        );
        work.diagnostic(
            Severity::Info,
            DiagnosticCode::DistanceOrientationNotStated,
            message,
            element_ref(ask.device, element, "direction"),
        );
    }
    // 13.1, rule 3.
    if work.restraint_not_entered && calculated {
        let message = format!(
            "Element {}: the full restraint voltage or the restraint characteristic is not entered. The element is compared at full restraint voltage, like a 51; its pickup at the voltage of the option was not checked.",
            work.name
        );
        work.diagnostic(
            Severity::Info,
            DiagnosticCode::RestraintDataNotEntered,
            message,
            element_ref(ask.device, element, "function.restraint"),
        );
    }
    // 14.1, rule 1.
    let (curve, kind) = capability::curve_of(element);
    let starts_above = curve.is_some()
        && resolve_element_curve(curve, kind).is_ok_and(|curve| curve.starts_above_pickup());
    if starts_above {
        let message = format!(
            "Element {}: its custom curve starts above 1.1 times pickup. Between pickup and the first point the time of the first point is used.",
            work.name
        );
        work.diagnostic(
            Severity::Warning,
            DiagnosticCode::CustomCurveStartsAbovePickup,
            message,
            element_ref(ask.device, element, "function.curve.points"),
        );
    }
    // 14.1, rule 2.
    if let Some(multiple) = work.too_short {
        let message = format!(
            "Element {}: a test needed the operating time of its custom curve above the last point entered, up to {} times pickup. The element is taken to operate without delay there. Entering the curve up to that multiple removes the assumption.",
            work.name,
            quantity(multiple, Unit::Dimensionless).text
        );
        work.diagnostic(
            Severity::Warning,
            DiagnosticCode::CustomCurveTooShort,
            message,
            element_ref(ask.device, element, "function.curve.points"),
        );
    }
    // 10.3, rule 2.
    choice_changes_outcome(&mut work, &readings, Choice::RestraintVoltage);
    choice_changes_outcome(&mut work, &readings, Choice::CapabilitySum);

    // 10.3: every missing input once, with the options that need it.
    let mut results: Vec<OptionResult> =
        options.iter().map(|option| option.result.clone()).collect();
    let mut missing = needed_and_required(&mut results, ask.limits.required_everywhere);
    for (option, result) in options.iter_mut().zip(results) {
        option.result = result;
    }
    for input in &work.further.missing {
        if !missing.iter().any(|other| other.at == input.at) {
            missing.push(MissingInput {
                required: false,
                ..input.clone()
            });
        }
    }
    ElementComparison {
        ratio_mismatch: work.settings.mismatch,
        settings: work.settings.interpretations,
        options,
        missing,
        diagnostics: work.raised,
        no_export_when_reversed: work.no_export_when_reversed,
    }
}
