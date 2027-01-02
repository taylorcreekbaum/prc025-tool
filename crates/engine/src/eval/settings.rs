//! Settings as programmed and as installed: rules, section 11
//! (`docs/architecture.md`).
//!
//! A setting is converted in two steps (11.1). Step 1 takes the entered
//! value to the relay terminals with the values programmed in the relay;
//! step 2 takes it to primary quantities with the installed CTs and VTs.
//! Both primary values are carried: the one through the installed ratios
//! is compared with every limit, the one through the programmed ratios is
//! what the relay displays. Every conversion is a product, so a setting is
//! held as its entered value with the factors of the two steps
//! ([`Scale`]); the bound on a setting (10.2) is found through the same
//! factors.
//!
//! No value has a default. A ratio, a rating, a connection or a base that
//! a conversion needs and that is not entered is a missing input at its
//! own path, for every CT of every input of the element and for every VT
//! of its voltage input.

use crate::basis_record::name_or_id;
use crate::calc::curves::amperes;
use crate::calc::ratio::ratios_equal;
use crate::catalog::{DiagnosticCode, FieldScope, FieldSpec};
use crate::configurations::quantity;
use crate::model::{
    Component, CtConnection, CurrentInputConfig, CurrentUnit, DistanceSettings, ElementFunction,
    ImpedanceUnit, InputConfig, NominalVoltageForm, OvercurrentKind, ProtectionElement, RatioBasis,
    RatioSource, Relay, TripUnit, VoltageBasisKind, VoltageInputConfig, VoltageUnit, VtConnection,
};
use crate::result::{
    CalcStep, DeviceKind, Diagnostic, InputRef, MissingKind, Quantity, SettingInterpretation,
    SettingRole, Severity, Unit,
};

use super::fields::{entered, missing_input, raise, take, Field, Lack};
use super::location::{element_ref, node_ref, Device, Location};
use super::network::Net;
use super::options::step;

/// Where the rules of the conversions are written.
const REFERENCE: &str = "Design rules, section 11.2";

/// What the conversion of the settings of one element reads.
#[derive(Clone, Copy)]
pub(crate) struct Ask<'a> {
    pub net: &'a Net<'a>,
    pub specs: &'a [FieldSpec],
    pub device: &'a Device<'a>,
    pub element: &'a ProtectionElement,
    pub found: &'a Location,
    /// True where an option of the element tests its control voltage
    /// (Options 3 and 6): the control voltage of a 51V-C is then the
    /// tested setting and its pickup is informational (11.2).
    pub voltage_option: bool,
}

/// The unit in which a setting is entered (11.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EnteredUnit {
    Current(CurrentUnit),
    Voltage(VoltageUnit),
    Impedance(ImpedanceUnit),
}

impl EnteredUnit {
    /// The unit as text beside an entered value and beside the bound on a
    /// setting (`SettingInterpretation.entered`, `Limit.inSettingUnit`;
    /// architecture 17.4).
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Current(unit) => match unit {
                CurrentUnit::SecondaryAmps => "A sec",
                CurrentUnit::PrimaryAmps => "A",
                CurrentUnit::MultipleOfCtRating => "x CT rating",
                CurrentUnit::MultipleOfNominal => "x nominal current",
                CurrentUnit::PerUnitOfBase => "pu of base",
                CurrentUnit::PercentOfBase => "% of base",
                CurrentUnit::MultipleOfSensor => "x sensor rating",
                CurrentUnit::MultipleOfPlug => "x rating plug",
                CurrentUnit::MultipleOfLongTimePickup => "x long-time pickup",
            },
            Self::Voltage(unit) => match unit {
                VoltageUnit::SecondaryVoltsLineToLine => "V sec L-L",
                VoltageUnit::SecondaryVoltsLineToNeutral => "V sec L-N",
                VoltageUnit::PrimaryKvLineToLine => "kV",
                VoltageUnit::PerUnitOfNominal => "pu of nominal",
                VoltageUnit::PercentOfNominal => "% of nominal",
            },
            Self::Impedance(unit) => match unit {
                ImpedanceUnit::SecondaryOhms => "ohm sec",
                ImpedanceUnit::PrimaryOhms => "ohm pri",
                ImpedanceUnit::PerUnit => "pu",
                ImpedanceUnit::Percent => "%",
            },
        }
    }

    /// The decimals of the bound on a setting in this unit (architecture
    /// 17.4, table of `Limit.inSettingUnit`).
    pub(crate) fn decimals(self, value: f64) -> usize {
        match self {
            Self::Current(CurrentUnit::SecondaryAmps)
            | Self::Impedance(ImpedanceUnit::SecondaryOhms)
            | Self::Voltage(VoltageUnit::PrimaryKvLineToLine) => 3,
            Self::Voltage(
                VoltageUnit::SecondaryVoltsLineToLine
                | VoltageUnit::SecondaryVoltsLineToNeutral
                | VoltageUnit::PercentOfNominal,
            )
            | Self::Current(CurrentUnit::PercentOfBase)
            | Self::Impedance(ImpedanceUnit::Percent) => 2,
            Self::Current(CurrentUnit::PrimaryAmps) => {
                if value.abs() < 10_000.0 {
                    1
                } else {
                    0
                }
            }
            Self::Impedance(ImpedanceUnit::PrimaryOhms) => 4,
            Self::Current(
                CurrentUnit::MultipleOfCtRating
                | CurrentUnit::MultipleOfNominal
                | CurrentUnit::MultipleOfSensor
                | CurrentUnit::MultipleOfPlug
                | CurrentUnit::MultipleOfLongTimePickup,
            ) => 4,
            Self::Current(CurrentUnit::PerUnitOfBase)
            | Self::Voltage(VoltageUnit::PerUnitOfNominal)
            | Self::Impedance(ImpedanceUnit::PerUnit) => 5,
        }
    }
}

/// The two steps of a conversion as factors (11.1 and 11.2): every row of
/// the two tables is a product.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Scale {
    /// Step 1: the quantity at the relay terminals for one unit of the
    /// entered value. `None` for a trip unit, whose settings go directly
    /// to primary amperes.
    pub to_secondary: Option<f64>,
    /// Step 2 through the installed ratios: the primary quantity for one
    /// unit at the relay terminals; for a trip unit, for one unit of the
    /// entered value.
    pub to_primary: f64,
    /// Step 2 through the programmed ratios. For a trip unit the same
    /// number as `to_primary`: it has no ratio of its own.
    pub to_programmed: f64,
}

impl Scale {
    /// The value at the relay terminals.
    pub(crate) fn secondary(&self, entered: f64) -> Option<f64> {
        self.to_secondary.map(|factor| entered * factor)
    }

    /// The primary value through the installed ratios: the value that is
    /// compared with every limit (11.1, step 2).
    pub(crate) fn primary(&self, entered: f64) -> f64 {
        entered * self.to_secondary.unwrap_or(1.0) * self.to_primary
    }

    /// The primary value through the programmed ratios: what the relay
    /// displays.
    pub(crate) fn programmed(&self, entered: f64) -> f64 {
        entered * self.to_secondary.unwrap_or(1.0) * self.to_programmed
    }

    /// The factor from one unit of the entered value to the primary
    /// quantity through the installed ratios.
    pub(crate) fn factor(&self) -> f64 {
        self.to_secondary.unwrap_or(1.0) * self.to_primary
    }
}

/// A setting with its conversion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Converted {
    pub entered: f64,
    pub unit: EnteredUnit,
    pub scale: Scale,
}

impl Converted {
    pub(crate) fn primary(&self) -> f64 {
        self.scale.primary(self.entered)
    }
}

/// What section 11 gives for one element.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Settings {
    /// Every setting of the element that is converted, with its role.
    pub interpretations: Vec<SettingInterpretation>,
    /// The diagnostics of 11.2 and 11.3, in the order raised.
    pub diagnostics: Vec<Diagnostic>,
    /// The pickup of an overcurrent, 51V-R or 51V-C element.
    pub pickup: Option<Result<Converted, Lack>>,
    /// The control voltage of a 51V-C element.
    pub control_voltage: Option<Result<Converted, Lack>>,
    /// The full restraint voltage of a 51V-R element.
    pub full_restraint: Option<Result<Converted, Lack>>,
    /// Distance: the conversion of one unit of the settings, and the unit.
    pub impedance: Option<Result<(Scale, ImpedanceUnit), Lack>>,
    /// Distance on delta CTs: the angle by which the conversion turns the
    /// characteristic, counter-clockwise; 0 without a conversion.
    pub turn_deg: f64,
    /// True where a ratio that a setting was converted through differs
    /// from the programmed one (11.3, item 4: register entry
    /// `installed-ratios-used`).
    pub mismatch: bool,
}

/// The CT side of an element: what steps 1 and 2 read of its current
/// inputs (11.1, 11.4).
struct CurrentSide<'a> {
    /// The reference input (11.4): the first current input.
    config: Option<&'a CurrentInputConfig>,
    /// Position of the reference input in `Relay.inputs`.
    position: usize,
    ctr_p: Result<f64, Lack>,
    ctr_i: Result<f64, Lack>,
    connection: Result<CtConnection, Lack>,
    /// What the ratios of every CT of every input lack.
    lack: Lack,
    mismatch: bool,
}

/// The VT side of an element (11.1).
struct VoltageSide<'a> {
    config: Option<&'a VoltageInputConfig>,
    position: usize,
    vtr_p: Result<f64, Lack>,
    vtr_i: Result<f64, Lack>,
    open_delta: bool,
    lack: Lack,
    mismatch: bool,
}

struct Work<'a> {
    ask: Ask<'a>,
    /// The element, for messages.
    name: String,
    /// The relay or breaker, for messages.
    owner: String,
    raised: Vec<Diagnostic>,
}

fn sqrt3() -> f64 {
    3.0_f64.sqrt()
}

/// A number as entered: its shortest decimal form.
fn shortest(value: f64) -> String {
    value.to_string()
}

impl<'a> Work<'a> {
    fn element_field(&self, kind: &'a str, path: &str) -> Field<'a> {
        Field {
            at: element_ref(self.ask.device, self.ask.element, path),
            scope: FieldScope::Element,
            kind,
            owner: "",
        }
    }

    /// A numeric entry of the element under its field rule.
    fn of_element(&mut self, kind: &str, path: &str, value: Option<f64>) -> Result<f64, Lack> {
        let field = Field {
            at: element_ref(self.ask.device, self.ask.element, path),
            scope: FieldScope::Element,
            kind,
            owner: &self.name,
        };
        entered(self.ask.specs, &field, value, &mut self.raised)
    }

    /// A numeric entry of a node under its field rule.
    fn of_node(
        &mut self,
        position: usize,
        kind: &str,
        path: &str,
        value: Option<f64>,
    ) -> Result<f64, Lack> {
        let owner = self.ask.net.label(position);
        let field = Field {
            at: node_ref(self.ask.net, position, path),
            scope: FieldScope::Node,
            kind,
            owner: &owner,
        };
        entered(self.ask.specs, &field, value, &mut self.raised)
    }

    /// A choice without a default that is not made (19.3, item 3).
    fn choice(&self, at: InputRef, expects: &str, owner: &str, what: &str) -> Lack {
        Lack::missing(missing_input(
            at,
            MissingKind::Choice,
            expects,
            owner,
            format!("{what} is not entered."),
        ))
    }

    fn invalid(&self, reason: &str) -> Lack {
        Lack::invalid(format!("Element {}: {reason}", self.name))
    }

    fn diagnostic(
        &mut self,
        severity: Severity,
        code: DiagnosticCode,
        message: String,
        at: InputRef,
        related: Vec<InputRef>,
    ) {
        raise(
            &mut self.raised,
            Diagnostic {
                severity,
                code,
                message,
                at: Some(at),
                related,
            },
        );
    }

    /// 11.3, items 4 and 5, for one input: the installed ratio is
    /// unverified when a CT or VT wired to the input has
    /// `basis.source = unverified`.
    fn unverified(
        &mut self,
        sources: &[(usize, &RatioBasis)],
        mismatch: bool,
        what: &str,
        programmed: f64,
        installed: f64,
    ) {
        let unverified: Vec<usize> = (sources.iter())
            .filter(|(_, basis)| basis.source == RatioSource::Unverified)
            .map(|(position, _)| *position)
            .collect();
        let Some(first) = unverified.first().copied() else {
            return;
        };
        let net = self.ask.net;
        let at = node_ref(net, first, "component.basis.source");
        let related: Vec<InputRef> = unverified.iter().map(|p| net.input_ref(*p)).collect();
        let names = net.labels(&unverified);
        if mismatch {
            self.diagnostic(
                Severity::Warning,
                DiagnosticCode::RatioMismatchUnverified,
                format!(
                    "Element {}: the {what} ratio programmed in {} is {} and the installed ratio of {names} is {}. The verdict uses the installed ratio, and its source is not verified (basis.source of {names}).",
                    self.name,
                    self.owner,
                    shortest(programmed),
                    shortest(installed)
                ),
                at,
                related,
            );
        } else {
            self.diagnostic(
                Severity::Info,
                DiagnosticCode::RatioBasisUnverified,
                format!(
                    "Element {}: the installed {what} ratio of {names} is used and its source is not verified. It does not differ from the programmed ratio.",
                    self.name
                ),
                at,
                related,
            );
        }
    }

    /// The current inputs of a relay element with their CTs (11.1, 11.3
    /// and 11.4). The ratio, the secondary rating and the connection of
    /// every CT of every input are read, and the programmed ratio of
    /// every input: what is not entered is a missing input at its path.
    fn current_side(&mut self, relay: &'a Relay) -> CurrentSide<'a> {
        let ask = self.ask;
        let net = ask.net;
        let mut side = CurrentSide {
            config: None,
            position: 0,
            ctr_p: Err(Lack::default()),
            ctr_i: Err(Lack::default()),
            connection: Err(Lack::default()),
            lack: Lack::default(),
            mismatch: false,
        };
        let mut reference = true;
        for position in &ask.found.inputs_read {
            let Some(input) = relay.inputs.get(*position) else {
                continue;
            };
            let InputConfig::Current(config) = &input.config else {
                continue;
            };
            let place = format!("component.inputs[{position}]");
            let input_name = name_or_id(&input.label, &input.id).to_string();
            let mut own = Lack::default();
            // The programmed ratio (CTR_p).
            let primary = self.of_node(
                ask.device.position,
                "relay",
                &format!("{place}.config.ctPrimaryA"),
                config.ct_primary_a,
            );
            let secondary = self.of_node(
                ask.device.position,
                "relay",
                &format!("{place}.config.ctSecondaryA"),
                config.ct_secondary_a,
            );
            let programmed = take(primary, &mut own)
                .zip(take(secondary, &mut own))
                .map(|(primary, secondary)| primary / secondary);
            // The installed ratio and connection (CTR_i), of every CT.
            let cts = net.sources(ask.device.position, *position);
            if cts.is_empty() {
                own.add(&Lack::missing(missing_input(
                    node_ref(net, ask.device.position, &place),
                    MissingKind::Connection,
                    "a CT wired to this input",
                    &self.owner,
                    format!("CT on current input {input_name}"),
                )));
            }
            let mut installed: Option<f64> = None;
            let mut connection: Option<CtConnection> = None;
            let mut complete = true;
            let mut bases: Vec<(usize, &RatioBasis)> = Vec::new();
            let mut full_ratio = false;
            for (order, ct) in cts.iter().enumerate() {
                let Some(Component::Ct(data)) = net.node(*ct).map(|node| &node.component) else {
                    continue;
                };
                bases.push((*ct, &data.basis));
                let primary = self.of_node(*ct, "ct", "component.primaryA", data.primary_a);
                let secondary = self.of_node(*ct, "ct", "component.secondaryA", data.secondary_a);
                let ratio = take(primary, &mut own)
                    .zip(take(secondary, &mut own))
                    .map(|(primary, secondary)| (primary / secondary, secondary));
                if data.connection.is_none() {
                    own.add(&self.choice(
                        node_ref(net, *ct, "component.connection"),
                        "wye or delta",
                        &net.label(*ct),
                        &format!("The connection of {}", net.label(*ct)),
                    ));
                }
                complete &= ratio.is_some() && data.connection.is_some();
                if order == 0 {
                    installed = ratio.map(|(ratio, _)| ratio);
                    connection = data.connection;
                }
                // 11.3, item 2: the full winding of a multi-ratio CT.
                if let (Some(full), Some((_, secondary)), Some(programmed)) =
                    (data.full_ratio_primary_a, ratio, programmed)
                {
                    if full.is_finite() && full > 0.0 {
                        full_ratio |= ratios_equal(programmed, full / secondary);
                    }
                }
            }
            let installed = installed.filter(|_| complete);
            let connection = connection.filter(|_| complete);
            // 11.3, items 1 to 5, once per input.
            let mut mismatch = false;
            if let (Some(programmed), Some(installed)) = (programmed, installed) {
                mismatch = !ratios_equal(programmed, installed);
                let related: Vec<InputRef> = cts.iter().map(|ct| net.input_ref(*ct)).collect();
                if mismatch {
                    self.diagnostic(
                        Severity::Warning,
                        DiagnosticCode::CtRatioMismatch,
                        format!(
                            "Current input {input_name} of {}: the programmed CT ratio is {} and the installed ratio of {} is {}. The setting is compared through the installed ratio.",
                            self.owner,
                            shortest(programmed),
                            net.labels(&cts),
                            shortest(installed)
                        ),
                        node_ref(net, ask.device.position, &format!("{place}.config.ctPrimaryA")),
                        related.clone(),
                    );
                    if full_ratio {
                        self.diagnostic(
                            Severity::Warning,
                            DiagnosticCode::CtProgrammedEqualsFullRatio,
                            format!(
                                "Current input {input_name} of {}: the programmed CT ratio {} is the full ratio of {}, which is connected on a lower tap.",
                                self.owner,
                                shortest(programmed),
                                net.labels(&cts)
                            ),
                            node_ref(net, ask.device.position, &format!("{place}.config.ctPrimaryA")),
                            related.clone(),
                        );
                    }
                }
                self.unverified(&bases, mismatch, "CT", programmed, installed);
            }
            if let (Some(programmed), Some(installed)) = (config.ct_connection, connection) {
                if programmed != installed {
                    self.diagnostic(
                        Severity::Warning,
                        DiagnosticCode::CtConnectionMismatch,
                        format!(
                            "Current input {input_name} of {}: the CT connection programmed in the relay differs from the connection of {}.",
                            self.owner,
                            net.labels(&cts)
                        ),
                        node_ref(net, ask.device.position, &format!("{place}.config.ctConnection")),
                        cts.iter().map(|ct| net.input_ref(*ct)).collect(),
                    );
                }
            }
            side.lack.add(&own);
            side.mismatch |= mismatch;
            if reference {
                reference = false;
                side.config = Some(config);
                side.position = *position;
                side.ctr_p = programmed.ok_or_else(|| own.clone());
                side.ctr_i = installed.ok_or_else(|| own.clone());
                side.connection = connection.ok_or_else(|| own.clone());
            }
        }
        if reference {
            // No current input is resolved: section 5.1 has said why.
            let lack = self.invalid("its current input is not resolved (section 5.1).");
            side.lack = lack.clone();
            side.ctr_p = Err(lack.clone());
            side.ctr_i = Err(lack.clone());
            side.connection = Err(lack);
        }
        side
    }

    /// The voltage input of a relay element with its VTs (11.1 and 11.3).
    fn voltage_side(&mut self, relay: &'a Relay) -> VoltageSide<'a> {
        let ask = self.ask;
        let net = ask.net;
        let found = (ask.found.inputs_read.iter()).find_map(|position| {
            match relay.inputs.get(*position).map(|input| &input.config) {
                Some(InputConfig::Voltage(config)) => Some((*position, config)),
                _ => None,
            }
        });
        let Some((position, config)) = found else {
            let lack = self.invalid("its voltage input is not resolved (section 5.7).");
            return VoltageSide {
                config: None,
                position: 0,
                vtr_p: Err(lack.clone()),
                vtr_i: Err(lack.clone()),
                open_delta: false,
                lack,
                mismatch: false,
            };
        };
        let place = format!("component.inputs[{position}]");
        let input_name = (relay.inputs.get(position))
            .map(|input| name_or_id(&input.label, &input.id).to_string())
            .unwrap_or_default();
        let mut own = Lack::default();
        let programmed = take(
            self.of_node(
                ask.device.position,
                "relay",
                &format!("{place}.config.vtRatio"),
                config.vt_ratio,
            ),
            &mut own,
        );
        let vts = ask.found.vts.clone();
        if vts.is_empty() {
            own.add(&Lack::missing(missing_input(
                node_ref(net, ask.device.position, &place),
                MissingKind::Connection,
                "a VT wired to this input",
                &self.owner,
                format!("VT on voltage input {input_name}"),
            )));
        }
        let mut installed: Option<f64> = None;
        let mut complete = true;
        let mut open_delta = config.vt_connection == Some(VtConnection::OpenDelta);
        let mut bases: Vec<(usize, &RatioBasis)> = Vec::new();
        for (order, vt) in vts.iter().enumerate() {
            let Some(Component::Vt(data)) = net.node(*vt).map(|node| &node.component) else {
                continue;
            };
            bases.push((*vt, &data.basis));
            open_delta |= data.connection == VtConnection::OpenDelta;
            let primary = self.of_node(*vt, "vt", "component.ratioPrimary", data.ratio_primary);
            let secondary =
                self.of_node(*vt, "vt", "component.ratioSecondary", data.ratio_secondary);
            let ratio = take(primary, &mut own)
                .zip(take(secondary, &mut own))
                .map(|(primary, secondary)| primary / secondary);
            complete &= ratio.is_some();
            if order == 0 {
                installed = ratio;
            }
        }
        let installed = installed.filter(|_| complete);
        let mut mismatch = false;
        if let (Some(programmed), Some(installed)) = (programmed, installed) {
            mismatch = !ratios_equal(programmed, installed);
            if mismatch {
                self.diagnostic(
                    Severity::Warning,
                    DiagnosticCode::VtRatioMismatch,
                    format!(
                        "Voltage input {input_name} of {}: the programmed VT ratio is {} and the installed ratio of {} is {}. The setting is compared through the installed ratio.",
                        self.owner,
                        shortest(programmed),
                        net.labels(&vts),
                        shortest(installed)
                    ),
                    node_ref(net, ask.device.position, &format!("{place}.config.vtRatio")),
                    vts.iter().map(|vt| net.input_ref(*vt)).collect(),
                );
            }
            self.unverified(&bases, mismatch, "VT", programmed, installed);
        }
        VoltageSide {
            config: Some(config),
            position,
            vtr_p: programmed.ok_or_else(|| own.clone()),
            vtr_i: installed.ok_or_else(|| own.clone()),
            open_delta,
            lack: own,
            mismatch,
        }
    }

    /// `I_base` of 11.1 in primary amperes: `baseCurrentA`, else
    /// `1000 x baseMva / (sqrt(3) x baseKv)`.
    fn base_current(&mut self, relay: &Relay) -> Result<f64, Lack> {
        let device = self.ask.device.position;
        if relay.base_current_a.is_some() {
            return self.of_node(device, "relay", "component.baseCurrentA", relay.base_current_a);
        }
        let mut lack = Lack::default();
        let mva = take(
            self.of_node(device, "relay", "component.baseMva", relay.base_mva),
            &mut lack,
        );
        let kv = take(
            self.of_node(device, "relay", "component.baseKv", relay.base_kv),
            &mut lack,
        );
        match mva.zip(kv) {
            Some((mva, kv)) => Ok(amperes(mva, kv)),
            None => Err(lack),
        }
    }

    /// `Z_base = baseKv^2 / baseMva` of 11.1, primary ohms.
    fn base_impedance(&mut self, relay: &Relay) -> Result<f64, Lack> {
        let device = self.ask.device.position;
        let mut lack = Lack::default();
        let mva = take(
            self.of_node(device, "relay", "component.baseMva", relay.base_mva),
            &mut lack,
        );
        let kv = take(
            self.of_node(device, "relay", "component.baseKv", relay.base_kv),
            &mut lack,
        );
        match mva.zip(kv) {
            Some((mva, kv)) => Ok(kv * kv / mva),
            None => Err(lack),
        }
    }

    /// Step 1 for a current (11.2): relay amperes for one unit of the
    /// setting.
    fn current_to_secondary(
        &mut self,
        unit: CurrentUnit,
        relay: &Relay,
        side: &CurrentSide,
    ) -> Result<f64, Lack> {
        let place = format!("component.inputs[{}].config", side.position);
        let device = self.ask.device.position;
        match unit {
            CurrentUnit::SecondaryAmps => Ok(1.0),
            CurrentUnit::PrimaryAmps => Ok(1.0 / side.ctr_p.clone()?),
            CurrentUnit::MultipleOfCtRating => {
                // `I_ct`: the rating of the input, else the programmed CT
                // secondary, else missing.
                let config = side.config;
                let rating = config.and_then(|config| config.rated_current_a);
                if rating.is_some() {
                    self.of_node(device, "relay", &format!("{place}.ratedCurrentA"), rating)
                } else if let Some(secondary) = config.and_then(|config| config.ct_secondary_a) {
                    self.of_node(
                        device,
                        "relay",
                        &format!("{place}.ctSecondaryA"),
                        Some(secondary),
                    )
                } else {
                    self.of_node(device, "relay", &format!("{place}.ratedCurrentA"), None)
                }
            }
            CurrentUnit::MultipleOfNominal => self.of_node(
                device,
                "relay",
                &format!("{place}.nominalCurrentA"),
                side.config.and_then(|config| config.nominal_current_a),
            ),
            CurrentUnit::PerUnitOfBase | CurrentUnit::PercentOfBase => {
                let mut lack = Lack::default();
                let base = take(self.base_current(relay), &mut lack);
                let ctr_p = take(side.ctr_p.clone(), &mut lack);
                let part = if unit == CurrentUnit::PercentOfBase {
                    100.0
                } else {
                    1.0
                };
                match base.zip(ctr_p) {
                    Some((base, ctr_p)) => Ok(base / ctr_p / part),
                    None => Err(lack),
                }
            }
            CurrentUnit::MultipleOfSensor
            | CurrentUnit::MultipleOfPlug
            | CurrentUnit::MultipleOfLongTimePickup => Err(self.invalid(
                "its pickup is entered in a unit of a trip unit, and a relay has no sensor, rating plug or long-time pickup to convert it with.",
            )),
        }
    }

    /// `V_n` of 11.1: the nominal voltage of the relay in secondary volts
    /// line-to-line.
    fn nominal_voltage(&mut self, side: &VoltageSide) -> Result<f64, Lack> {
        let place = format!("component.inputs[{}].config", side.position);
        let device = self.ask.device.position;
        let Some(config) = side.config else {
            return Err(side.lack.clone());
        };
        let mut lack = Lack::default();
        let value = take(
            self.of_node(
                device,
                "relay",
                &format!("{place}.nominalVoltage"),
                config.nominal_voltage,
            ),
            &mut lack,
        );
        let form = match config.nominal_voltage_form {
            NominalVoltageForm::SecondaryVolts => Some(1.0),
            NominalVoltageForm::PrimaryKv => {
                take(side.vtr_p.clone(), &mut lack).map(|vtr_p| 1000.0 / vtr_p)
            }
        };
        let basis = match config.nominal_voltage_basis {
            Some(VoltageBasisKind::LineToLine) => Some(1.0),
            Some(VoltageBasisKind::LineToNeutral) => {
                if side.open_delta {
                    lack.add(&self.basis_inconsistent(
                        node_ref(self.ask.net, device, &format!("{place}.nominalVoltageBasis")),
                        "The nominal voltage of the relay",
                    ));
                    None
                } else {
                    Some(sqrt3())
                }
            }
            None => {
                lack.add(&self.choice(
                    node_ref(self.ask.net, device, &format!("{place}.nominalVoltageBasis")),
                    "line-to-line or line-to-neutral",
                    &self.owner,
                    "The basis of the nominal voltage of the relay",
                ));
                None
            }
        };
        match (value, form, basis) {
            (Some(value), Some(form), Some(basis)) if lack.is_empty() => Ok(value * form * basis),
            _ => Err(lack),
        }
    }

    /// 11.2: a line-to-neutral value on an input fed by an open-delta VT
    /// cannot be converted.
    fn basis_inconsistent(&mut self, at: InputRef, what: &str) -> Lack {
        let message = format!(
            "Element {}: {what} is line-to-neutral and the voltage input is fed by an open-delta VT, which measures no line-to-neutral voltage. The setting is not converted.",
            self.name
        );
        self.diagnostic(
            Severity::Error,
            DiagnosticCode::VoltageBasisInconsistent,
            message.clone(),
            at,
            (self.ask.found.vts.iter())
                .map(|vt| self.ask.net.input_ref(*vt))
                .collect(),
        );
        Lack::invalid(message)
    }

    /// Step 1 for a voltage (11.2): relay volts line-to-line for one unit
    /// of the setting.
    fn voltage_to_secondary(
        &mut self,
        unit: Option<VoltageUnit>,
        side: &VoltageSide,
    ) -> Result<f64, Lack> {
        let Some(unit) = unit else {
            return Err(self.choice(
                element_ref(self.ask.device, self.ask.element, "function.voltageUnit"),
                "the unit of the voltage setting",
                &self.owner,
                &format!("The unit of the voltage setting of element {}", self.name),
            ));
        };
        match unit {
            VoltageUnit::SecondaryVoltsLineToLine => Ok(1.0),
            VoltageUnit::SecondaryVoltsLineToNeutral => {
                if side.open_delta {
                    let at = element_ref(self.ask.device, self.ask.element, "function.voltageUnit");
                    Err(self.basis_inconsistent(at, "The voltage setting"))
                } else {
                    Ok(sqrt3())
                }
            }
            VoltageUnit::PrimaryKvLineToLine => Ok(1000.0 / side.vtr_p.clone()?),
            VoltageUnit::PerUnitOfNominal => self.nominal_voltage(side),
            VoltageUnit::PercentOfNominal => Ok(self.nominal_voltage(side)? / 100.0),
        }
    }

    /// Step 1 for an impedance (11.2): relay ohms for one unit of the
    /// setting.
    fn impedance_to_secondary(
        &mut self,
        unit: ImpedanceUnit,
        relay: &Relay,
        current: &CurrentSide,
        voltage: &VoltageSide,
    ) -> Result<f64, Lack> {
        if unit == ImpedanceUnit::SecondaryOhms {
            return Ok(1.0);
        }
        let mut lack = Lack::default();
        let ctr_p = take(current.ctr_p.clone(), &mut lack);
        let vtr_p = take(voltage.vtr_p.clone(), &mut lack);
        let base = match unit {
            ImpedanceUnit::PerUnit => take(self.base_impedance(relay), &mut lack),
            ImpedanceUnit::Percent => {
                take(self.base_impedance(relay), &mut lack).map(|base| base / 100.0)
            }
            ImpedanceUnit::SecondaryOhms | ImpedanceUnit::PrimaryOhms => Some(1.0),
        };
        match (ctr_p, vtr_p, base) {
            (Some(ctr_p), Some(vtr_p), Some(base)) => Ok(base * ctr_p / vtr_p),
            _ => Err(lack),
        }
    }

    /// The conversion on delta CTs of a distance or voltage-dependent
    /// element (11.2): the factor `k`, and for a distance element the
    /// angle. Every entry of `deltaCtConversion` that is not made is a
    /// missing input.
    fn delta_conversion(&mut self, with_angle: bool) -> Result<(f64, f64), Lack> {
        let element = self.ask.element;
        let conversion = element.delta_ct_conversion.as_ref();
        let mut lack = Lack::default();
        let factor = take(
            self.of_element(
                "",
                "deltaCtConversion.factor",
                conversion.and_then(|conversion| conversion.factor),
            ),
            &mut lack,
        );
        let angle = if with_angle {
            take(
                self.of_element(
                    "",
                    "deltaCtConversion.angleDeg",
                    conversion.and_then(|conversion| conversion.angle_deg),
                ),
                &mut lack,
            )
        } else {
            Some(0.0)
        };
        if conversion.is_none_or(|conversion| conversion.reference.trim().is_empty()) {
            lack.add(&Lack::missing(missing_input(
                element_ref(self.ask.device, element, "deltaCtConversion.reference"),
                MissingKind::Value,
                "the document the conversion was taken from",
                &self.owner,
                format!(
                    "The reference of the delta CT conversion of element {} is not entered.",
                    self.name
                ),
            )));
        }
        match factor.zip(angle) {
            Some((factor, angle)) if lack.is_empty() => {
                let detail = if with_angle {
                    format!("factor {} and angle {} degrees", shortest(factor), shortest(angle))
                } else {
                    format!("factor {}", shortest(factor))
                };
                self.diagnostic(
                    Severity::Info,
                    DiagnosticCode::DeltaCtConversionEntered,
                    format!(
                        "Element {} is fed from delta-connected CTs. Its settings are converted with the {detail} entered for it; the tool neither derives nor verifies them.",
                        self.name
                    ),
                    element_ref(self.ask.device, element, "deltaCtConversion"),
                    Vec::new(),
                );
                Ok((factor, angle))
            }
            _ => Err(lack),
        }
    }

    /// 11.2: the object on an element that does not need it is not read.
    fn conversion_not_used(&mut self) {
        if self.ask.element.delta_ct_conversion.is_some() {
            self.diagnostic(
                Severity::Info,
                DiagnosticCode::DeltaCtConversionNotUsed,
                format!(
                    "Element {}: a delta CT conversion is entered and the element does not need one (wye CTs, or a plain overcurrent element). It is not read.",
                    self.name
                ),
                element_ref(self.ask.device, self.ask.element, "deltaCtConversion"),
                Vec::new(),
            );
        }
    }
}

/// `I_pri` for one unit of a trip unit setting (11.2, table of the trip
/// units). `own_long_time` is true for the long-time element itself, whose
/// pickup cannot be a multiple of itself.
fn trip_unit_factor(
    work: &mut Work,
    unit: CurrentUnit,
    trip_unit: &TripUnit,
    own_long_time: bool,
) -> Result<f64, Lack> {
    let device = work.ask.device.position;
    match unit {
        CurrentUnit::PrimaryAmps => Ok(1.0),
        CurrentUnit::MultipleOfSensor => work.of_node(
            device,
            "breaker",
            "component.tripUnit.sensorA",
            trip_unit.sensor_a,
        ),
        CurrentUnit::MultipleOfPlug => {
            work.of_node(device, "breaker", "component.tripUnit.plugA", trip_unit.plug_a)
        }
        CurrentUnit::MultipleOfLongTimePickup => {
            // `I_r`: the primary pickup of the enabled long-time element
            // of the same trip unit, else `longTimePickupA`.
            let long_time = (trip_unit.elements.iter()).find_map(|other| match &other.function {
                ElementFunction::Overcurrent(settings)
                    if other.enabled
                        && !own_long_time
                        && settings.kind == OvercurrentKind::TripUnitLongTime
                        && settings.unit != CurrentUnit::MultipleOfLongTimePickup =>
                {
                    Some((settings.pickup, settings.unit))
                }
                _ => None,
            });
            match long_time {
                Some((Some(pickup), unit)) if pickup.is_finite() && pickup > 0.0 => {
                    Ok(pickup * trip_unit_factor(work, unit, trip_unit, true)?)
                }
                _ => work.of_node(
                    device,
                    "breaker",
                    "component.tripUnit.longTimePickupA",
                    trip_unit.long_time_pickup_a,
                ),
            }
        }
        CurrentUnit::SecondaryAmps
        | CurrentUnit::MultipleOfCtRating
        | CurrentUnit::MultipleOfNominal
        | CurrentUnit::PerUnitOfBase
        | CurrentUnit::PercentOfBase => Err(work.invalid(
            "its pickup is entered in a unit of a relay, and a trip unit has no current input, rating or base to convert it with.",
        )),
    }
}

/// The steps of a conversion, and the setting as reported (11.2).
#[allow(clippy::too_many_arguments)]
fn interpretation(
    work: &Work,
    id: &str,
    path: &str,
    role: SettingRole,
    name: &str,
    value: Option<f64>,
    unit: Option<EnteredUnit>,
    scale: Option<&Scale>,
    angle_deg: Option<f64>,
    mismatch: (bool, bool),
) -> SettingInterpretation {
    let (secondary_unit, primary_unit, symbol) = match unit {
        Some(EnteredUnit::Voltage(_)) => (Unit::VSecondaryLineToLine, Unit::Kv, "V"),
        Some(EnteredUnit::Impedance(_)) => (Unit::OhmSecondary, Unit::OhmPrimary, "Z"),
        _ => (Unit::ASecondary, Unit::APrimary, "I"),
    };
    let unit_text = unit.map_or("", EnteredUnit::text);
    let entered = match value {
        Some(value) if unit_text.is_empty() => shortest(value),
        Some(value) => format!("{} {unit_text}", shortest(value)),
        None => String::new(),
    };
    let mut interpretation = SettingInterpretation {
        id: id.to_string(),
        at: element_ref(work.ask.device, work.ask.element, path),
        role,
        quantity: name.to_string(),
        entered: entered.clone(),
        relay_secondary: None,
        angle_deg: angle_deg.map(|angle| quantity(angle, Unit::Degree)),
        actual_primary: None,
        programmed_primary: None,
        ct_mismatch: mismatch.0,
        vt_mismatch: mismatch.1,
        steps: Vec::new(),
    };
    let (Some(value), Some(scale)) = (value, scale) else {
        return interpretation;
    };
    if !value.is_finite() {
        return interpretation;
    }
    let mut steps: Vec<CalcStep> = Vec::new();
    let from = match scale.secondary(value) {
        Some(secondary) => {
            interpretation.relay_secondary = Some(quantity(secondary, secondary_unit));
            steps.push(step(
                &format!("{symbol}_sec"),
                &format!("{name} at the relay terminals"),
                &format!("{symbol}_sec = x x (programmed values)"),
                format!("{entered} x {}", shortest(scale.to_secondary.unwrap_or(1.0))),
                secondary,
                secondary_unit,
                REFERENCE,
            ));
            quantity(secondary, secondary_unit).text
        }
        None => entered.clone(),
    };
    let actual = scale.primary(value);
    let programmed = scale.programmed(value);
    interpretation.actual_primary = Some(quantity(actual, primary_unit));
    interpretation.programmed_primary = Some(quantity(programmed, primary_unit));
    let mut installed = step(
        &format!("{symbol}_pri"),
        &format!("{name} in primary quantities through the installed ratios"),
        &format!("{symbol}_pri = {symbol}_sec x (installed ratios)"),
        format!("{from} x {}", shortest(scale.to_primary)),
        actual,
        primary_unit,
        REFERENCE,
    );
    installed.basis = vec!["assumption:setting-compared-as-set".to_string()];
    if mismatch.0 || mismatch.1 {
        (installed.basis).push("assumption:installed-ratios-used".to_string());
    }
    steps.push(installed);
    steps.push(step(
        &format!("{symbol}_prog"),
        &format!("{name} in primary quantities through the programmed ratios"),
        &format!("{symbol}_prog = {symbol}_sec x (programmed ratios)"),
        format!("{from} x {}", shortest(scale.to_programmed)),
        programmed,
        primary_unit,
        REFERENCE,
    ));
    interpretation.steps = steps;
    interpretation
}

/// A number of the result must be finite and greater than zero: a scale
/// that is not is refused, never used.
fn usable(work: &Work, scale: Scale) -> Result<Scale, Lack> {
    let good = |value: f64| value.is_finite() && value > 0.0;
    if scale.to_secondary.is_none_or(good) && good(scale.to_primary) && good(scale.to_programmed) {
        Ok(scale)
    } else {
        Err(work.invalid("the conversion of its setting cannot be represented."))
    }
}

/// The settings of one element as programmed and as installed (11.1 to
/// 11.4).
pub(crate) fn interpret(ask: &Ask) -> Settings {
    let element = ask.element;
    let mut work = Work {
        ask: *ask,
        name: name_or_id(&element.label, &element.id).to_string(),
        owner: name_or_id(&ask.device.node.name, &ask.device.node.id).to_string(),
        raised: Vec::new(),
    };
    let mut settings = Settings::default();

    // A trip unit: its breaker plays the CT, and no ratio is read.
    if ask.device.kind == DeviceKind::TripUnit {
        let trip_unit = match &ask.device.node.component {
            Component::Breaker(breaker) => breaker.trip_unit.as_ref(),
            _ => None,
        };
        if let (Some(trip_unit), ElementFunction::Overcurrent(function)) =
            (trip_unit, &element.function)
        {
            let own_long_time = function.kind == OvercurrentKind::TripUnitLongTime;
            let mut lack = Lack::default();
            let value = take(
                work.of_element("overcurrent", "function.pickup", function.pickup),
                &mut lack,
            );
            let factor = take(
                trip_unit_factor(&mut work, function.unit, trip_unit, own_long_time),
                &mut lack,
            );
            let scale = factor.map(|factor| Scale {
                to_secondary: None,
                to_primary: factor,
                to_programmed: factor,
            });
            let scale = match scale {
                Some(scale) => take(usable(&work, scale), &mut lack),
                None => None,
            };
            let unit = EnteredUnit::Current(function.unit);
            settings.interpretations.push(interpretation(
                &work,
                "pickup",
                "function.pickup",
                SettingRole::Tested,
                "Pickup",
                function.pickup,
                Some(unit),
                scale.as_ref(),
                None,
                (false, false),
            ));
            settings.pickup = Some(match (value, scale) {
                (Some(entered), Some(scale)) if lack.is_empty() => Ok(Converted {
                    entered,
                    unit,
                    scale,
                }),
                _ => Err(lack),
            });
        } else {
            // 9.1: `element-kind-invalid-for-device` has said why.
            let lack = work.invalid("it is no trip unit element, and a trip unit carries no other.");
            settings.pickup = Some(Err(lack));
        }
        settings.diagnostics = work.raised;
        return settings;
    }
    let Some(relay) = ask.device.relay else {
        settings.diagnostics = work.raised;
        return settings;
    };

    let current = work.current_side(relay);
    let needs_voltage = !matches!(element.function, ElementFunction::Overcurrent(_));
    let voltage = needs_voltage.then(|| work.voltage_side(relay));
    let ct_mismatch = current.mismatch;
    let vt_mismatch = voltage.as_ref().is_some_and(|voltage| voltage.mismatch);
    settings.mismatch = ct_mismatch || vt_mismatch;

    // Step 2 for a current (11.2): wye `CTR_i`; an overcurrent pickup on
    // delta CTs `CTR_i / sqrt(3)`; a 51V-R or 51V-C on delta CTs
    // `k x CTR_i`.
    let plain = matches!(element.function, ElementFunction::Overcurrent(_));
    let is_distance = matches!(element.function, ElementFunction::Distance(_));
    let mut side_lack = current.lack.clone();
    let delta = matches!(current.connection, Ok(CtConnection::Delta));
    let connection_factor: Option<(f64, f64)> = match &current.connection {
        Ok(CtConnection::Wye) => {
            work.conversion_not_used();
            Some((1.0, 0.0))
        }
        Ok(CtConnection::Delta) if plain => {
            work.conversion_not_used();
            Some((1.0 / sqrt3(), 0.0))
        }
        Ok(CtConnection::Delta) => take(work.delta_conversion(is_distance), &mut side_lack),
        Err(_) => None,
    };
    let _ = delta;
    settings.turn_deg = connection_factor.map_or(0.0, |(_, angle)| angle);

    // The scale of a current setting in a unit.
    let current_scale = |work: &mut Work, unit: CurrentUnit| -> Result<Scale, Lack> {
        let mut lack = side_lack.clone();
        let to_secondary = take(work.current_to_secondary(unit, relay, &current), &mut lack);
        let ctr_i = take(current.ctr_i.clone(), &mut lack);
        let ctr_p = take(current.ctr_p.clone(), &mut lack);
        match (to_secondary, ctr_i, ctr_p, connection_factor) {
            (Some(to_secondary), Some(ctr_i), Some(ctr_p), Some((k, _))) if lack.is_empty() => {
                usable(
                    work,
                    Scale {
                        to_secondary: Some(to_secondary),
                        to_primary: ctr_i * k,
                        to_programmed: ctr_p * k,
                    },
                )
            }
            _ => Err(lack),
        }
    };
    // The scale of a voltage setting: `V_pri = V_sec x VTR_i / 1000` kV.
    let voltage_scale = |work: &mut Work, unit: Option<VoltageUnit>| -> Result<Scale, Lack> {
        let Some(side) = voltage.as_ref() else {
            return Err(Lack::default());
        };
        let mut lack = side.lack.clone();
        let to_secondary = take(work.voltage_to_secondary(unit, side), &mut lack);
        let vtr_i = take(side.vtr_i.clone(), &mut lack);
        let vtr_p = take(side.vtr_p.clone(), &mut lack);
        match (to_secondary, vtr_i, vtr_p) {
            (Some(to_secondary), Some(vtr_i), Some(vtr_p)) if lack.is_empty() => usable(
                work,
                Scale {
                    to_secondary: Some(to_secondary),
                    to_primary: vtr_i / 1000.0,
                    to_programmed: vtr_p / 1000.0,
                },
            ),
            _ => Err(lack),
        }
    };
    let converted = |value: Result<f64, Lack>, unit: EnteredUnit, scale: &Result<Scale, Lack>| {
        let mut lack = Lack::default();
        let value = take(value, &mut lack);
        let scale = take(scale.clone(), &mut lack);
        match (value, scale) {
            (Some(entered), Some(scale)) => Ok(Converted {
                entered,
                unit,
                scale,
            }),
            _ => Err(lack),
        }
    };

    match &element.function {
        ElementFunction::Overcurrent(function) => {
            let unit = EnteredUnit::Current(function.unit);
            let scale = current_scale(&mut work, function.unit);
            let value = work.of_element("overcurrent", "function.pickup", function.pickup);
            settings.interpretations.push(interpretation(
                &work,
                "pickup",
                "function.pickup",
                SettingRole::Tested,
                "Pickup",
                function.pickup,
                Some(unit),
                scale.as_ref().ok(),
                None,
                (ct_mismatch, false),
            ));
            settings.pickup = Some(converted(value, unit, &scale));
        }
        ElementFunction::VoltageRestrained(function) => {
            let unit = EnteredUnit::Current(function.unit);
            let scale = current_scale(&mut work, function.unit);
            let value = work.of_element("voltageRestrained", "function.pickup", function.pickup);
            settings.interpretations.push(interpretation(
                &work,
                "pickup",
                "function.pickup",
                SettingRole::Tested,
                "Pickup at full restraint voltage",
                function.pickup,
                Some(unit),
                scale.as_ref().ok(),
                None,
                (ct_mismatch, false),
            ));
            settings.pickup = Some(converted(value, unit, &scale));
            // The full restraint voltage is read where it is entered
            // (13.1): not entered, the comparison at the option's voltage
            // is not made, and what the choice then asks is said there.
            let voltage_unit = function.voltage_unit.map(EnteredUnit::Voltage);
            let full = if function.full_restraint_voltage.is_some() {
                let scale = voltage_scale(&mut work, function.voltage_unit);
                let value = work.of_element(
                    "voltageRestrained",
                    "function.fullRestraintVoltage",
                    function.full_restraint_voltage,
                );
                settings.interpretations.push(interpretation(
                    &work,
                    "fullRestraintVoltage",
                    "function.fullRestraintVoltage",
                    SettingRole::Supporting,
                    "Full restraint voltage",
                    function.full_restraint_voltage,
                    voltage_unit,
                    scale.as_ref().ok(),
                    None,
                    (false, vt_mismatch),
                ));
                match voltage_unit {
                    Some(unit) => converted(value, unit, &scale),
                    None => Err(scale.err().unwrap_or_default()),
                }
            } else {
                Err(work
                    .of_element("voltageRestrained", "function.fullRestraintVoltage", None)
                    .err()
                    .unwrap_or_default())
            };
            settings.full_restraint = Some(full);
        }
        ElementFunction::VoltageControlled(function) => {
            let unit = EnteredUnit::Current(function.unit);
            let tested_voltage = ask.voltage_option;
            let scale = current_scale(&mut work, function.unit);
            let value = work.of_element("voltageControlled", "function.pickup", function.pickup);
            settings.interpretations.push(interpretation(
                &work,
                "pickup",
                "function.pickup",
                if tested_voltage {
                    SettingRole::Informational
                } else {
                    SettingRole::Tested
                },
                "Pickup",
                function.pickup,
                Some(unit),
                scale.as_ref().ok(),
                None,
                (ct_mismatch, false),
            ));
            settings.pickup = Some(converted(value, unit, &scale));
            let voltage_unit = function.voltage_unit.map(EnteredUnit::Voltage);
            let scale = voltage_scale(&mut work, function.voltage_unit);
            let value = work.of_element(
                "voltageControlled",
                "function.controlVoltage",
                function.control_voltage,
            );
            settings.interpretations.push(interpretation(
                &work,
                "controlVoltage",
                "function.controlVoltage",
                if tested_voltage {
                    SettingRole::Tested
                } else {
                    SettingRole::Informational
                },
                "Control voltage",
                function.control_voltage,
                voltage_unit,
                scale.as_ref().ok(),
                None,
                (false, vt_mismatch),
            ));
            settings.control_voltage = Some(match voltage_unit {
                Some(unit) => converted(value, unit, &scale),
                None => {
                    let mut lack = scale.err().unwrap_or_default();
                    if let Err(other) = value {
                        lack.add(&other);
                    }
                    Err(lack)
                }
            });
        }
        ElementFunction::Distance(function) => {
            // `Z_pri = Z_sec x VTR_i / CTR_i`, on delta CTs times `k`
            // (11.2).
            let scale = match voltage.as_ref() {
                Some(side) => {
                    let mut lack = side_lack.clone();
                    lack.add(&side.lack);
                    let to_secondary = take(
                        work.impedance_to_secondary(function.unit, relay, &current, side),
                        &mut lack,
                    );
                    let ctr_i = take(current.ctr_i.clone(), &mut lack);
                    let ctr_p = take(current.ctr_p.clone(), &mut lack);
                    let vtr_i = take(side.vtr_i.clone(), &mut lack);
                    let vtr_p = take(side.vtr_p.clone(), &mut lack);
                    match (to_secondary, ctr_i, ctr_p, vtr_i, vtr_p, connection_factor) {
                        (
                            Some(to_secondary),
                            Some(ctr_i),
                            Some(ctr_p),
                            Some(vtr_i),
                            Some(vtr_p),
                            Some((k, _)),
                        ) if lack.is_empty() => usable(
                            &work,
                            Scale {
                                to_secondary: Some(to_secondary),
                                to_primary: k * vtr_i / ctr_i,
                                to_programmed: k * vtr_p / ctr_p,
                            },
                        ),
                        _ => Err(lack),
                    }
                }
                None => Err(Lack::default()),
            };
            distance_settings(&work, &mut settings, function, &scale, (ct_mismatch, vt_mismatch));
            settings.impedance = Some(scale.map(|scale| (scale, function.unit)));
        }
    }
    settings.diagnostics = work.raised;
    settings
}

/// The settings of a distance element that are lengths in the impedance
/// plane, as reported (11.2): the reach is tested, the others shape the
/// characteristic.
fn distance_settings(
    work: &Work,
    settings: &mut Settings,
    function: &DistanceSettings,
    scale: &Result<Scale, Lack>,
    mismatch: (bool, bool),
) {
    use crate::model::LoadEncroachment;
    let unit = Some(EnteredUnit::Impedance(function.unit));
    let scale = scale.as_ref().ok();
    let mut add = |id: &str, path: &str, role: SettingRole, name: &str, value: Option<f64>| {
        if value.is_some() {
            let angle = (id == "reach").then_some(function.mta_deg).flatten();
            settings.interpretations.push(interpretation(
                work, id, path, role, name, value, unit, scale, angle, mismatch,
            ));
        }
    };
    add("reach", "function.reach", SettingRole::Tested, "Reach", function.reach);
    add(
        "offset",
        "function.offset",
        SettingRole::Supporting,
        "Offset",
        function.offset,
    );
    add(
        "resistiveReach",
        "function.resistiveReach",
        SettingRole::Supporting,
        "Resistive reach",
        function.resistive_reach,
    );
    if let Some(blinders) = &function.blinders {
        add(
            "blinderReach",
            "function.blinders.resistiveReach",
            SettingRole::Supporting,
            "Blinder reach",
            blinders.resistive_reach,
        );
    }
    match &function.load_encroachment {
        Some(LoadEncroachment::ImpedanceArc { reach, .. }) => add(
            "loadEncroachmentReach",
            "function.loadEncroachment.reach",
            SettingRole::Supporting,
            "Load impedance reach",
            *reach,
        ),
        Some(LoadEncroachment::ResistiveReach {
            resistive_reach, ..
        }) => add(
            "loadEncroachmentResistiveReach",
            "function.loadEncroachment.resistiveReach",
            SettingRole::Supporting,
            "Load resistive reach",
            *resistive_reach,
        ),
        None => {}
    }
}

/// A value as a `Quantity` in the unit of a setting at the relay
/// terminals, for a limit (10.2: `Limit.secondary`).
pub(crate) fn at_relay(primary: f64, scale: &Scale, unit: Unit) -> Option<Quantity> {
    scale.to_secondary?;
    let value = primary / scale.to_primary;
    value.is_finite().then(|| quantity(value, unit))
}
