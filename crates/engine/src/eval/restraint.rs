//! Voltage-restrained overcurrent elements (51V-R): rules, section 13.1
//! (`docs/architecture.md`).
//!
//! Two comparisons are made against the overcurrent limit of an option:
//! the pickup setting at full restraint voltage, and the effective pickup
//! at the voltage of the option. The restraint characteristic is read by
//! the curves kernel (`calc::curves`). Which comparison decides is the
//! compliance choice `restrained-overcurrent-voltage`.

use crate::calc::compare::Requirement;
use crate::calc::curves::resolve_restraint;
use crate::configurations::{margin_quantity, quantity};
use crate::model::{RestraintEvaluation, VoltageRestrainedSettings};
use crate::result::{RestraintOutcome, Unit};

use super::comparison::{held_against, margin_step, pickup_bound, Compared, Point, Verdict, Work};
use super::fields::Lack;
use super::options::{step, OptionLimits};
use super::settings::at_relay;

/// Where the rules of the two comparisons are written.
const REFERENCE: &str = "Design rules, section 13.1";

/// The voltage `V` of the comparison at the option's voltage (13.1, item
/// 2): the voltage of the option, and for Option 13b, which has none of
/// its own, the voltage of Option 13a.
fn voltage_of(work: &Work, option: &OptionLimits, point: &Point) -> Option<f64> {
    if let Some(voltage) = point.voltage_kv() {
        return Some(voltage);
    }
    if option.result.option != "13b" {
        return None;
    }
    let other = (work.ask.limits.options.iter()).find(|other| other.result.option == "13a")?;
    let detail = other.details.first()?;
    let voltage = detail.voltage.as_ref()?;
    voltage.voltage_kv.as_ref().map(|kv| kv.value)
}

/// A 51V-R against the overcurrent limit of an option (13.1): the pickup
/// at full restraint voltage, and the effective pickup `m x I_pickup` at
/// the voltage of the option. The option in effect of the choice decides;
/// the other comparison is made where its data are entered.
pub(super) fn compare(
    work: &mut Work,
    function: &VoltageRestrainedSettings,
    option: &OptionLimits,
    points: &[Point],
) -> Result<Compared, Lack> {
    let pickup = match work.settings.pickup.clone() {
        Some(pickup) => pickup,
        None => Err(work.invalid("it has no pickup to compare.")),
    };
    let deciding = (work.ask.net.project.study.restraint_evaluation)
        .unwrap_or(RestraintEvaluation::AtFullVoltage);

    // The restraint data: the full restraint voltage in primary kV and
    // the characteristic.
    let mut data_lack = Lack::default();
    let full = match work.settings.full_restraint.clone() {
        Some(Ok(full)) => Some(full.primary()),
        Some(Err(lack)) => {
            data_lack.add(&lack);
            None
        }
        None => None,
    };
    let curve = match resolve_restraint(function.restraint.as_ref()) {
        Ok(curve) => Some(curve),
        Err(error) => {
            let lack = work.curve_lack(&error, None);
            data_lack.add(&lack);
            None
        }
    };
    let not_entered = function.full_restraint_voltage.is_none()
        || function
            .restraint
            .as_ref()
            .is_none_or(|restraint| restraint.points.is_empty());

    let mut lack = Lack::default();
    let pickup = match pickup {
        Ok(pickup) => Some(pickup),
        Err(other) => {
            lack.add(&other);
            None
        }
    };
    match deciding {
        RestraintEvaluation::AtCalculatedVoltage => lack.add(&data_lack),
        RestraintEvaluation::AtFullVoltage => {
            // 13.1, rule 3, and the table of the choice: the option is
            // not made unavailable. What the other comparison lacks is
            // listed on the element and never required.
            if not_entered {
                work.restraint_not_entered = true;
            } else {
                work.further.add(&Lack {
                    missing: data_lack.missing.clone(),
                    ..Lack::default()
                });
            }
        }
    }
    let Some(pickup) = pickup.filter(|_| lack.is_empty()) else {
        return Err(lack);
    };
    let setting = pickup.primary();
    let setting_text = quantity(setting, Unit::APrimary);

    let mut compared = Compared {
        setting: "pickup",
        ..Compared::default()
    };
    let mut limits: Vec<f64> = Vec::new();
    let mut multipliers: Vec<f64> = Vec::new();
    for point in points {
        let Some(limit) = point.limit() else {
            return Err(work.invalid("the limit of the option is not formed."));
        };
        let limit_text = quantity(limit, Unit::APrimary);
        let (met_full, margin_full) = held_against(work, Requirement::Above, setting, limit)?;
        let mut steps = vec![margin_step(
            "margin at full restraint voltage",
            "100 x (I_pickup - I_lim) / I_lim",
            &setting_text,
            &limit_text,
            margin_full,
            met_full,
        )];

        // The comparison at the option's voltage, where its data are
        // entered and usable.
        let mut at_voltage: Option<(f64, f64, f64, bool, f64)> = None;
        if let (Some(full), Some(curve)) = (full, curve.as_ref()) {
            match voltage_of(work, option, point) {
                Some(voltage) => {
                    let v = voltage / full;
                    let m = curve
                        .multiplier_at(v)
                        .map_err(|error| work.curve_lack(&error, None))?;
                    let effective = m * setting;
                    let (met, margin) = held_against(work, Requirement::Above, effective, limit)?;
                    at_voltage = Some((v, m, effective, met, margin));
                }
                None if deciding == RestraintEvaluation::AtCalculatedVoltage => {
                    return Err(work.invalid(
                        "the voltage of the option is not formed, so its pickup at that voltage cannot be compared.",
                    ));
                }
                None => {}
            }
        }
        if let Some((v, m, effective, met, margin)) = at_voltage {
            steps.push(step(
                "v",
                "Voltage of the option as a fraction of the full restraint voltage",
                "v = V / V_full",
                format!(
                    "{} / {}",
                    quantity(v * full.unwrap_or(0.0), Unit::Kv).text,
                    quantity(full.unwrap_or(0.0), Unit::Kv).text
                ),
                v,
                Unit::PerUnit,
                REFERENCE,
            ));
            steps.push(step(
                "m",
                "Pickup multiplier of the restraint characteristic at that voltage",
                "m = restraint characteristic at v",
                format!("v = {}", quantity(v, Unit::PerUnit).text),
                m,
                Unit::Dimensionless,
                REFERENCE,
            ));
            steps.push(step(
                "I_eff",
                "Pickup at the voltage of the option, primary",
                "I_eff = m x I_pickup",
                format!(
                    "{} x {}",
                    quantity(m, Unit::Dimensionless).text,
                    setting_text.text
                ),
                effective,
                Unit::APrimary,
                REFERENCE,
            ));
            steps.push(margin_step(
                "margin at the voltage of the option",
                "100 x (I_eff - I_lim) / I_lim",
                &quantity(effective, Unit::APrimary),
                &limit_text,
                margin,
                met,
            ));
        }

        let outcome = RestraintOutcome {
            deciding,
            full_restraint_kv: full.map(|full| quantity(full, Unit::Kv)),
            restraint_voltage_pu: at_voltage.map(|(v, ..)| quantity(v, Unit::PerUnit)),
            restraint_multiplier: at_voltage.map(|(_, m, ..)| quantity(m, Unit::Dimensionless)),
            effective_pickup: at_voltage
                .map(|(_, _, effective, ..)| quantity(effective, Unit::APrimary)),
            pass_at_full_voltage: Some(met_full),
            pass_at_calculated_voltage: at_voltage.map(|(.., met, _)| met),
            margin_at_full_voltage: Some(margin_quantity(margin_full)),
            margin_at_calculated_voltage: at_voltage
                .map(|(.., margin)| margin_quantity(margin)),
        };
        let (met, margin, other_reading, multiplier) = match (deciding, at_voltage) {
            (RestraintEvaluation::AtFullVoltage, other) => {
                (met_full, margin_full, other.map(|(.., met, _)| met), 1.0)
            }
            (RestraintEvaluation::AtCalculatedVoltage, Some((_, m, _, met, margin))) => {
                (met, margin, Some(met_full), m)
            }
            (RestraintEvaluation::AtCalculatedVoltage, None) => {
                return Err(work.invalid(
                    "its pickup at the voltage of the option cannot be formed.",
                ));
            }
        };
        limits.push(limit);
        multipliers.push(multiplier);
        compared.verdicts.push(Verdict {
            met,
            margin,
            steps,
            secondary: at_relay(limit, &pickup.scale, Unit::ASecondary),
            restraint: Some(outcome),
            other_reading,
            ..Verdict::default()
        });
    }
    // 10.2: decided at the option's voltage, the bound is that of the
    // effective pickup.
    compared.in_setting_unit = pickup_bound(&pickup, &limits, &multipliers);
    Ok(compared)
}
