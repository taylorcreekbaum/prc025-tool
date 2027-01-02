//! The options of an element with their voltage, their load and their
//! limit: rules, sections 8.8, 9.2, 9.4 and 10.1 (`docs/architecture.md`).
//!
//! [`limits`] gives, for one located element, every option of its cell
//! with its rows of Table 1 and its availability and, where the option can
//! be calculated, for every operating configuration the voltage, the
//! criterion and the limit in primary quantities. What depends on the
//! setting of the relay and on the installed instrument transformers (the
//! limit at the relay terminals, the comparison, the margin, the
//! configuration and the option that govern) is not formed here.
//!
//! An option reads its values through [`super::fields`]: a value that is
//! not entered is a missing input with its path, a value outside its hard
//! range is refused at its field, and no default stands in for either.

use crate::basis_record::name_or_id;
use crate::calc::compare::is_at_least;
use crate::calc::complex::Complex;
use crate::calc::curves::amperes;
use crate::catalog::{
    self, DiagnosticCode, FamilyInfo, FieldScope, FieldSpec, NotSupportedCode, OptionFamily,
    OptionInfo,
};
use crate::configurations::{quantity, ElementConfiguration, Generated, RealPower};
use crate::model::{
    Application, Component, ElementOverride, ProtectionElement, ReactiveWithSynchronous,
    SimulationLocation,
};
use crate::result::{
    AsyncUnitSummary, Availability, CalcStep, ConfigurationOutcome, Diagnostic, FunctionCode,
    GenerationBehind, GenerationType, InputRef, Limit, LimitKind, LoadPoint, LocationClass,
    MeasurementUse, MissingInput, MissingKind, NodeRef, NominalSource, NotSupportedReason,
    OptionResult, Quantity, ReactiveSummary, RefTarget, Severity, SyncUnitSummary, Table1Row,
    TransformerFlow, UatUse, Unit, VoltageBasis, VoltageKind,
};

use super::determination::{self, Determined};
use super::equipment::{device_mvar, nameplate_mw, node_value, real_power_basis, resource_power};
use super::fields::{entered, missing_input, out_of_range, raise, take, Field, Lack};
use super::location::{element_ref, node_ref, Device, Location};
use super::network::Net;
use super::not_supported;
use super::operating::Operating;
use super::voltage::{
    calculated_voltage, chain_product, gsu_impedance, nominal_voltage, parallel_ratios,
    ratio_chain, simulation, stray_simulations, CalculationZone, Chain, GsuImpedance, Nominal,
    Parallel, Simulated, SimulationAsk,
};

/// The part of the voltage of Options 3 and 6 that the control voltage
/// must stay below (architecture 9.4, table of the limits; Table 1,
/// Options 3 and 6: 75 % of the generator bus voltage).
const CONTROL_VOLTAGE_PART: f64 = 0.75;

/// The margin of an asynchronous part, in percent, where the option has no
/// asynchronous row of its own: reactive devices with synchronous units
/// under `addAt130Percent` (architecture 5.6, item 3, and 9.4).
const ASYNCHRONOUS_MARGIN_PERCENT: f64 = 130.0;

/// The tables of the catalogue that the layers read, formed once for a
/// project.
#[derive(Debug, Clone)]
pub(crate) struct Tables {
    pub specs: Vec<FieldSpec>,
    pub options: Vec<OptionInfo>,
    pub families: Vec<FamilyInfo>,
}

impl Tables {
    pub(crate) fn new() -> Tables {
        Tables {
            specs: catalog::field_specs(),
            options: catalog::options(),
            families: catalog::families(),
        }
    }
}

/// What the layers before found for one element.
#[derive(Clone, Copy)]
pub(crate) struct Ask<'a> {
    pub net: &'a Net<'a>,
    pub tables: &'a Tables,
    pub device: &'a Device<'a>,
    pub element: &'a ProtectionElement,
    pub function: FunctionCode,
    pub found: &'a Location,
    /// The class of the location, or of the selected application for an
    /// element evaluated without a split (architecture 8.1).
    pub class: Option<LocationClass>,
    /// The application in effect (architecture 16.4).
    pub application: Option<Application>,
    pub read: &'a Determined,
    /// The units in effect, by position, in file order.
    pub units: &'a [usize],
    pub calculation: &'a CalculationZone,
    pub operated: &'a Operating,
    /// The operating configurations of the project.
    pub generated: &'a Generated,
    /// The relay location node.
    pub location_node: Option<usize>,
    /// The reason `parallel-paths` lifted by an override that is not
    /// self-contained (architecture 16.4, rule 8).
    pub lifted_without_split: bool,
    pub simulation_location: Option<SimulationLocation>,
}

/// The calculation of one option in one configuration, or of an option
/// that is evaluated once.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Detail {
    /// The id of the configuration; empty for an option evaluated once.
    pub configuration_id: String,
    pub voltage: Option<VoltageBasis>,
    pub load: Option<LoadPoint>,
    pub steps: Vec<CalcStep>,
    /// The limit in primary quantities. `secondary` and `inSettingUnit`
    /// are left for the layer that reads the setting and the ratios.
    pub limit: Option<Limit>,
}

/// One option of an element.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OptionLimits {
    /// The option in the type of the contract: `option`, `rows`,
    /// `precisionRank`, `availability`, `availabilityReason`, `missing`,
    /// `elected`, `enteredCriterion` and `configurations` are filled. For
    /// an option evaluated once (Options 13a and 13b, an entered
    /// criterion with a voltage that does not depend on the units in
    /// service) `voltage`, `load`, `steps` and `limit` are filled as well
    /// and `configurations` is empty. For every other option these four
    /// are those of the governing configuration and are left empty here.
    pub result: OptionResult,
    /// The calculation behind `result.configurations`, one entry for every
    /// configuration that was calculated, in the same order; for an
    /// option evaluated once, its one calculation, with no configuration
    /// id.
    pub details: Vec<Detail>,
    /// What the option compares (architecture 10.2): a reach, a pickup, a
    /// control voltage, or the characteristic with the capability (Option
    /// 5b).
    pub kind: LimitKind,
    /// What the option lacks as far as the limit is concerned
    /// (architecture 10.1): the layer that reads the settings adds what
    /// they lack and forms the state from both.
    pub lack: Lack,
    /// False for an option that was not examined (architecture 10.1,
    /// items 2 and 4): a "not supported" reason stands, a ratio of a GSU
    /// of the zone cannot be formed, or an override supplies the values
    /// of another option only. Nothing more is asked of such an option.
    pub examined: bool,
}

/// What the layers of sections 8 and 9 give for one element.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ElementLimits {
    /// Every option of the cell of the element, in the order of the cell,
    /// then an option that an override elects outside it.
    pub options: Vec<OptionLimits>,
    /// The generation in effect with its values (architecture 5.6).
    pub generation: Option<GenerationBehind>,
    /// The UATs of the element with their rating and measurement
    /// (architecture 9.4).
    pub uats: Vec<UatUse>,
    /// The diagnostics of sections 4.1, 5.6, 8 and 9 that the options of
    /// the element raise, in the order raised.
    pub diagnostics: Vec<Diagnostic>,
    /// Every missing input of an option, once, with the options that need
    /// it.
    pub missing: Vec<MissingInput>,
    /// True where the tap data of a GSU of the zone are missing: they are
    /// required whatever the options say (architecture 8.5 and 10.3).
    pub required_everywhere: bool,
    /// The nominal voltage that the options of the element use.
    pub nominal: Option<Nominal>,
    /// The ratio chain, where an option read it.
    pub chain: Option<Chain>,
    /// The impedance of the GSU, where an option read it.
    pub impedance: Option<GsuImpedance>,
}

/// The rows of Table 1 that an option of a cell stands for (architecture
/// 9.2): one, or the two of a hybrid pair.
#[derive(Debug, Clone)]
struct Rows {
    id: String,
    /// The synchronous row of a pair, or the only row.
    first: OptionInfo,
    /// The asynchronous row of a hybrid pair.
    second: Option<OptionInfo>,
}

/// True for a row of Table 1 for synchronous generation.
fn synchronous_row(info: &OptionInfo) -> bool {
    matches!(
        info.application,
        Application::SyncGenerator | Application::GsuSync | Application::InterconnectionSync
    )
}

impl Rows {
    fn of(options: &[OptionInfo], id: &str) -> Option<Rows> {
        let mut parts = id.split('+');
        let find = |part: Option<&str>| {
            part.and_then(|part| options.iter().find(|info| info.id == part))
                .cloned()
        };
        Some(Rows {
            id: id.to_string(),
            first: find(parts.next())?,
            second: find(parts.next()),
        })
    }

    /// The row for the synchronous part of the criterion.
    fn synchronous(&self) -> Option<&OptionInfo> {
        Some(&self.first).filter(|info| synchronous_row(info))
    }

    /// The row for the asynchronous part of the criterion.
    fn asynchronous(&self) -> Option<&OptionInfo> {
        (self.second.as_ref()).or_else(|| {
            Some(&self.first)
                .filter(|info| !synchronous_row(info) && info.application != Application::Uat)
        })
    }

    /// The option an override names for this one (architecture 9.2, note
    /// 2).
    fn named(&self) -> &str {
        determination::named(&self.id)
    }

    /// The limit uses a criterion `S_c` (architecture 9.4, table of the
    /// limits): every option but 3, 6, 5b and 13b.
    fn uses_criterion(&self) -> bool {
        !matches!(self.named(), "3" | "6" | "5b" | "13b")
    }
}

/// The values of one element while its options are calculated.
struct Work<'a> {
    ask: Ask<'a>,
    name: String,
    raised: Vec<Diagnostic>,
    parallel: Parallel,
    chain: Option<Option<Chain>>,
    generator_nominal: Option<Result<Nominal, Lack>>,
    line_nominal: Option<Result<Nominal, Lack>>,
    impedance: Option<(usize, Result<GsuImpedance, Lack>)>,
    stray: Option<Lack>,
}

impl Work<'_> {
    /// A field of the element itself.
    fn element_at(&self, path: &str) -> InputRef {
        element_ref(self.ask.device, self.ask.element, path)
    }

    /// A missing input at a field of the override (architecture 8.8, 9.4
    /// and 16.4, the stages).
    fn override_missing(&self, path: &str, expects: &str, why: &str) -> Lack {
        Lack::missing(missing_input(
            self.element_at(path),
            MissingKind::Value,
            expects,
            &self.name,
            format!("Element {}: {why}", self.name),
        ))
    }

    fn voltage_missing(&self, why: &str) -> Lack {
        self.override_missing(
            "elementOverride.voltageKv",
            "Voltage at the relay location, kV line-to-line",
            why,
        )
    }

    /// A number of the override under its field rule (architecture 16.4,
    /// rule 9, and 19.3, item 6).
    fn override_value(&mut self, path: &str, value: Option<f64>) -> Result<f64, Lack> {
        let field = Field {
            at: self.element_at(path),
            scope: FieldScope::Element,
            kind: "",
            owner: &self.name,
        };
        entered(&self.ask.tables.specs, &field, value, &mut self.raised)
    }

    /// The ratio chain of the element (architecture 8.2), formed once.
    fn chain(&mut self) -> Option<Chain> {
        if self.chain.is_none() {
            let ask = self.ask;
            let chain = ratio_chain(ask.net, &ask.tables.specs, ask.found, &mut self.raised);
            self.chain = Some(chain);
        }
        self.chain.clone().flatten()
    }

    /// The nominal voltage of a generator-side option (architecture 8.1):
    /// from `N_hs` on.
    fn generator_nominal(&mut self, chain: &Chain) -> Result<Nominal, Lack> {
        if let Some(known) = &self.generator_nominal {
            return known.clone();
        }
        let ask = self.ask;
        let gsu = chain.steps.last().map(|step| step.transformer);
        let anchor = gsu.map_or_else(|| self.element_at(""), |gsu| ask.net.input_ref(gsu));
        let place = format!(
            "at the high-voltage terminals of {}",
            gsu.map_or_else(String::new, |gsu| ask.net.label(gsu))
        );
        let nominal = nominal_voltage(
            ask.net,
            &ask.tables.specs,
            chain.high_side,
            &chain.onward,
            (&anchor, &place),
            &mut self.raised,
        );
        self.generator_nominal = Some(nominal.clone());
        nominal
    }

    /// The nominal voltage at the relay location (architecture 8.1).
    fn line_nominal(&mut self) -> Result<Nominal, Lack> {
        if let Some(known) = &self.line_nominal {
            return known.clone();
        }
        let ask = self.ask;
        let nominal = match ask.location_node {
            Some(node) => {
                let onward: &[(usize, usize, usize)] = if ask.lifted_without_split {
                    &[]
                } else {
                    &ask.found.path
                };
                let anchor = self.element_at("");
                nominal_voltage(
                    ask.net,
                    &ask.tables.specs,
                    node,
                    onward,
                    (&anchor, "at the relay location"),
                    &mut self.raised,
                )
            }
            None => Err(self.voltage_missing(
                "the element has no relay location, so the tool derives no voltage for it.",
            )),
        };
        self.line_nominal = Some(nominal.clone());
        nominal
    }

    /// The impedance of the GSU of the calculation (architecture 8.4),
    /// formed once for the transformer asked.
    fn impedance(&mut self, gsu: usize) -> Result<GsuImpedance, Lack> {
        if let Some((_, known)) = (self.impedance.as_ref()).filter(|(of, _)| *of == gsu) {
            return known.clone();
        }
        let impedance = gsu_impedance(self.ask.net, gsu, &mut self.raised);
        self.impedance = Some((gsu, impedance.clone()));
        impedance
    }

    /// The entries of `simulations` that name a configuration that is not
    /// evaluated (architecture 8.7), looked for once.
    fn stray(&mut self) -> Lack {
        if self.stray.is_none() {
            let ask = self.ask;
            let mut evaluated: Vec<String> = Vec::new();
            for configuration in &ask.operated.configurations {
                evaluated.push(configuration.summary.id.clone());
                evaluated.extend(
                    (configuration.summary.also_stands_for.iter()).map(|other| other.id.clone()),
                );
            }
            let lack = stray_simulations(
                ask.device,
                ask.element,
                ask.generated,
                &evaluated,
                &mut self.raised,
            );
            self.stray = Some(lack);
        }
        self.stray.clone().unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// Calculation steps
// ---------------------------------------------------------------------------

/// A step of a calculation (architecture 17.1): the number with its unit,
/// formed by the one function of section 17.4.
pub(super) fn step(
    symbol: &str,
    description: &str,
    formula: &str,
    substitution: String,
    value: f64,
    unit: Unit,
    reference: &str,
) -> CalcStep {
    CalcStep {
        symbol: symbol.to_string(),
        description: description.to_string(),
        formula: formula.to_string(),
        substitution,
        result: quantity(value, unit).text,
        value: Some(value),
        angle_deg: None,
        unit: Some(unit),
        reference: reference.to_string(),
        basis: Vec::new(),
    }
}

/// A step whose result is a complex power: its magnitude and its angle.
fn complex_step(
    symbol: &str,
    description: &str,
    formula: &str,
    substitution: String,
    value: Complex,
    reference: &str,
) -> CalcStep {
    let (magnitude, angle) = (value.abs(), value.arg_deg());
    CalcStep {
        result: format!(
            "{} at {}",
            quantity(magnitude, Unit::Mva).text,
            quantity(angle, Unit::Degree).text
        ),
        angle_deg: Some(angle),
        ..step(
            symbol,
            description,
            formula,
            substitution,
            magnitude,
            Unit::Mva,
            reference,
        )
    }
}

fn with_basis(mut step: CalcStep, keys: &[&str]) -> CalcStep {
    step.basis = keys.iter().map(|key| (*key).to_string()).collect();
    step
}

/// The citation of the rows of an option.
fn table_reference(rows: &Rows) -> String {
    match &rows.second {
        Some(second) => format!(
            "PRC-025-2, Table 1, Options {} and {}",
            rows.first.id, second.id
        ),
        None => format!("PRC-025-2, Table 1, Option {}", rows.first.id),
    }
}

/// A value of a row of Table 1 as the catalogue holds it (architecture
/// 8.8 and 9.4): the per-unit voltage, the margin or the Reactive Power
/// factor. The catalogue holds one for every row that is calculated with
/// it. A row without one is refused: no voltage of 1.0 per unit, no
/// factor of 1 and no Reactive Power of 0 stands in for it.
fn table_value(value: Option<f64>, what: &str, option: &str) -> Result<f64, Lack> {
    value.ok_or_else(|| {
        Lack::invalid(format!(
            "The row of Table 1 for Option {option} holds no {what}, so the option is not calculated."
        ))
    })
}

/// A factor of a row of Table 1 from its percentage (`table_value`).
fn table_factor(percent: Option<f64>, what: &str, option: &str) -> Result<f64, Lack> {
    table_value(percent, what, option).map(|percent| percent / 100.0)
}

/// The margin of the asynchronous part of a criterion (architecture 9.4,
/// "The values of a row"): that of the asynchronous row of the option,
/// which is refused where the row holds none. Only where the option has
/// no asynchronous row, for the reactive devices beside synchronous units
/// under `addAt130Percent` (section 5.6, item 3), it is the 130 % of the
/// constant.
pub(crate) fn asynchronous_margin(row: Option<&OptionInfo>) -> Result<f64, Lack> {
    match row {
        Some(row) => table_factor(row.margin_percent, "margin", &row.id),
        None => Ok(ASYNCHRONOUS_MARGIN_PERCENT / 100.0),
    }
}

fn mw(value: f64) -> String {
    quantity(value, Unit::Mw).text
}

fn mvar(value: f64) -> String {
    quantity(value, Unit::Mvar).text
}

fn kv(value: f64) -> String {
    quantity(value, Unit::Kv).text
}

// ---------------------------------------------------------------------------
// Voltage of an option (8.8)
// ---------------------------------------------------------------------------

/// The voltage of an option at the relay location with what it was formed
/// from.
#[derive(Debug, Clone)]
struct Volt {
    kv: f64,
    /// The per-unit factor of Table 1, or the calculated per-unit value.
    /// None for a simulated and for an entered voltage.
    pu: Option<f64>,
    basis: VoltageBasis,
    steps: Vec<CalcStep>,
    flows: Vec<TransformerFlow>,
    /// The units in service whose output flows through the transformer of
    /// the voltage calculation.
    through: Vec<String>,
    simulated: Option<Simulated>,
}

fn blank_basis(kind: VoltageKind) -> VoltageBasis {
    VoltageBasis {
        kind,
        voltage_kv: None,
        per_unit: None,
        nominal_kv: None,
        nominal_source: None,
        nominal_source_node: None,
        ratio_product: None,
        ratio_transformer_ids: Vec::new(),
        method: None,
        iterations: None,
        simulation_reference: String::new(),
        text: String::new(),
    }
}

/// A voltage must be a positive, finite number of kV (architecture 19.3,
/// item 11).
fn usable_kv(value: f64, what: &str) -> Result<f64, Lack> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(Lack::invalid(format!("{what} cannot be represented.")))
    }
}

/// `elementOverride.voltageKv` as the `V` of an option (architecture 8.8,
/// "Entered by the user", and 9.4, item 3).
fn entered_voltage(work: &mut Work, value: Option<f64>) -> Result<Volt, Lack> {
    let value = work.override_value("elementOverride.voltageKv", value)?;
    let text = format!("V as entered by the user: {}", kv(value));
    Ok(Volt {
        kv: value,
        pu: None,
        basis: VoltageBasis {
            voltage_kv: Some(quantity(value, Unit::Kv)),
            text: text.clone(),
            ..blank_basis(VoltageKind::EnteredByUser)
        },
        steps: vec![step(
            "V",
            "V as entered by the user",
            "V = voltageKv of the override",
            text,
            value,
            Unit::Kv,
            "Entered by the user (design rules, section 16.4)",
        )],
        flows: Vec::new(),
        through: Vec::new(),
        simulated: None,
    })
}

/// The chain and the nominal voltage of a generator-side option
/// (architecture 8.1 and 8.2), or what the option lacks. Without a split,
/// and where the path passes no GSU, the tool derives no ratio chain and
/// the voltage is a missing input at `elementOverride.voltageKv` (8.8).
/// With the product of the ratios comes its text for the steps
/// (`chain_product`).
fn generator_basis(work: &mut Work) -> Result<(Chain, Nominal, f64, String), Lack> {
    let ask = work.ask;
    if ask.lifted_without_split {
        return Err(work.voltage_missing(
            "no ratio chain is derived across parallel paths; the voltage of the option is entered with the override.",
        ));
    }
    let Some(chain) = work.chain() else {
        return Err(if ask.read.applied && ask.read.application.is_some() {
            work.voltage_missing(
                "the path from the relay to the grid passes no transformer of role GSU, so the tool derives no voltage for the option.",
            )
        } else {
            Lack::invalid(format!(
                "Element {}: the path from the relay to the grid passes no transformer of role GSU, so the nominal voltage cannot be referred to the relay location.",
                work.name
            ))
        });
    };
    let mut lack = Lack::default();
    let smallest = match &work.parallel {
        Parallel::Equal { smallest } => Some(smallest),
        _ => None,
    };
    let product = take(chain_product(&chain, smallest), &mut lack);
    let nominal = take(work.generator_nominal(&chain), &mut lack);
    match (product, nominal) {
        (Some((product, ratios)), Some(nominal)) => Ok((chain, nominal, product, ratios)),
        _ => Err(lack),
    }
}

/// The fields of a `VoltageBasis` that a nominal voltage and a ratio
/// chain fill.
fn referred_basis(
    net: &Net,
    kind: VoltageKind,
    nominal: &Nominal,
    chain: Option<(&Chain, f64)>,
) -> VoltageBasis {
    VoltageBasis {
        nominal_kv: Some(quantity(nominal.kv, Unit::Kv)),
        nominal_source: Some(nominal.source),
        nominal_source_node: Some(net.node_ref(nominal.at)),
        ratio_product: chain.map(|(_, product)| quantity(product, Unit::Dimensionless)),
        ratio_transformer_ids: chain.map_or_else(Vec::new, |(chain, _)| {
            (chain.steps.iter())
                .map(|step| net.id(step.transformer))
                .collect()
        }),
        ..blank_basis(kind)
    }
}

/// Options with a fixed per-unit voltage on the generator side
/// (architecture 8.8): `pu x V_nom x ratio chain`.
fn turns_ratio_voltage(work: &mut Work, rows: &Rows) -> Result<Volt, Lack> {
    let (chain, nominal, product, ratios) = generator_basis(work)?;
    let pu = table_value(rows.first.voltage_pu, "per-unit voltage", &rows.first.id)?;
    let value = usable_kv(pu * nominal.kv * product, "The voltage of the option")?;
    let net = work.ask.net;
    let text = format!(
        "{pu} x {} ({}) x {ratios} = {}",
        kv(nominal.kv),
        net.label(nominal.at),
        kv(value)
    );
    Ok(Volt {
        kv: value,
        pu: Some(pu),
        basis: VoltageBasis {
            voltage_kv: Some(quantity(value, Unit::Kv)),
            per_unit: Some(quantity(pu, Unit::PerUnit)),
            text: text.clone(),
            ..referred_basis(
                net,
                VoltageKind::TurnsRatio,
                &nominal,
                Some((&chain, product)),
            )
        },
        steps: vec![with_basis(
            step(
                "V",
                "Voltage at the relay location",
                "V = pu x V_nom x ratio chain",
                text,
                value,
                Unit::Kv,
                &table_reference(rows),
            ),
            &["assumption:nominal-voltage-is-system-nominal"],
        )],
        flows: Vec::new(),
        through: Vec::new(),
        simulated: None,
    })
}

/// Options with a fixed per-unit voltage at the interconnection
/// (architecture 8.8): `pu x` nominal voltage at the relay location.
fn line_voltage(work: &mut Work, rows: &Rows) -> Result<Volt, Lack> {
    let nominal = work.line_nominal()?;
    let pu = table_value(rows.first.voltage_pu, "per-unit voltage", &rows.first.id)?;
    let value = usable_kv(pu * nominal.kv, "The voltage of the option")?;
    let net = work.ask.net;
    let text = format!(
        "{pu} x {} ({}) = {}",
        kv(nominal.kv),
        net.label(nominal.at),
        kv(value)
    );
    Ok(Volt {
        kv: value,
        pu: Some(pu),
        basis: VoltageBasis {
            voltage_kv: Some(quantity(value, Unit::Kv)),
            per_unit: Some(quantity(pu, Unit::PerUnit)),
            text: text.clone(),
            ..referred_basis(net, VoltageKind::LineNominal, &nominal, None)
        },
        steps: vec![with_basis(
            step(
                "V",
                "Voltage at the relay location",
                "V = pu x V_nom",
                text,
                value,
                Unit::Kv,
                &table_reference(rows),
            ),
            &["assumption:nominal-voltage-is-system-nominal"],
        )],
        flows: Vec::new(),
        through: Vec::new(),
        simulated: None,
    })
}

/// True when a unit is in service in a configuration.
fn in_service(net: &Net, configuration: &ElementConfiguration, unit: usize) -> bool {
    let id = net.id(unit);
    (configuration.summary.in_service.iter()).any(|other| other.id == id)
}

fn is_synchronous(net: &Net, unit: usize) -> bool {
    matches!(
        net.node(unit).map(|node| &node.component),
        Some(Component::SyncGenerator(_))
    )
}

/// `MW_c` of a synchronous unit in a configuration (architecture 7, item
/// 6, and 9.4): the Real Power the user entered for the unit in the
/// configuration, otherwise `MW_b`. An entered value outside its range
/// gives no number, and `MW_b` is not put in its place; an entered value
/// without its reference is a missing input at the reference.
fn unit_real_power(
    work: &mut Work,
    configuration: &ElementConfiguration,
    unit: usize,
) -> Result<f64, Lack> {
    let ask = work.ask;
    let basis = real_power_basis(ask.net, &ask.tables.specs, unit, &mut work.raised)?;
    let id = ask.net.id(unit);
    let name = ask.net.label(unit);
    let entry = (configuration.real_power.iter()).find(|power| power.unit.id == id);
    match entry.map(|power| power.real_power()) {
        Some(RealPower::Mw(value)) => Ok(value),
        Some(RealPower::OutOfRange { change, item }) => {
            // The Error of the configurations is on every element with an
            // option that reads the value (architecture 18, scope rule 2).
            let path = format!("operatingConfigurations.changes[{change}].realPower[{item}].mw");
            for diagnostic in &ask.generated.diagnostics {
                if (diagnostic.at.as_ref()).is_some_and(|at| at.path == path) {
                    raise(&mut work.raised, diagnostic.clone());
                }
            }
            Err(Lack::invalid(format!(
                "The Real Power entered for {name} in \"{}\" is outside its range.",
                configuration.summary.name
            )))
        }
        Some(RealPower::ReferenceMissing { change, item }) => Err(Lack::missing(missing_input(
            InputRef {
                target: RefTarget::Project,
                path: format!(
                    "operatingConfigurations.changes[{change}].realPower[{item}].reference"
                ),
                ..InputRef::default()
            },
            MissingKind::Value,
            &format!(
                "Where the Real Power of {name} in {} is reported or documented.",
                configuration.summary.name
            ),
            &name,
            format!(
                "The Real Power entered for {name} in \"{}\" has no reference.",
                configuration.summary.name
            ),
        ))),
        Some(RealPower::BasisNotEntered) | None => Ok(basis),
    }
}

/// The flow of a unit of the calculation in a configuration (architecture
/// 8.5): `MW_c + j q x MW_n` of a synchronous unit, `MVA_b x pf + j MVA_b
/// x sin(acos(pf))` of an asynchronous resource; no margin.
fn unit_flow(
    work: &mut Work,
    configuration: &ElementConfiguration,
    unit: usize,
    reactive: Result<f64, Lack>,
) -> Result<(usize, f64, f64), Lack> {
    let ask = work.ask;
    if is_synchronous(ask.net, unit) {
        let mut lack = Lack::default();
        let p = take(unit_real_power(work, configuration, unit), &mut lack);
        let n = take(
            nameplate_mw(ask.net, &ask.tables.specs, unit, &mut work.raised),
            &mut lack,
        );
        let q = take(reactive, &mut lack);
        match (p, n, q) {
            (Some(p), Some(n), Some(q)) => Ok((unit, p, q * n.mw)),
            _ => Err(lack),
        }
    } else {
        let power = resource_power(ask.net, &ask.tables.specs, unit, &mut work.raised)?;
        Ok((unit, power.p_mw, power.q_mvar))
    }
}

/// Options 1b, 2b, 7b, 8b and 9b (architecture 8.5, 8.6 and 8.8): the
/// voltage calculated at the low-voltage side of the GSU from 0.85 per
/// unit at its high-voltage terminals, referred to the relay location.
fn calculated(
    work: &mut Work,
    rows: &Rows,
    configuration: &ElementConfiguration,
) -> Result<Volt, Lack> {
    let ask = work.ask;
    let net = ask.net;
    if matches!(work.parallel, Parallel::Equal { .. }) {
        let at = work.element_at("");
        raise(
            &mut work.raised,
            Diagnostic {
                severity: Severity::Warning,
                code: DiagnosticCode::ParallelFlowNotDetermined,
                message: "Several GSU transformers serve this generator bus. The options with a calculated voltage are not evaluated, because the tool does not divide the flow between the transformers; the other options are. To use a calculated voltage, draw one equivalent transformer with the impedance of the parallel combination on one MVA base (two identical transformers: the nameplate percent impedance on the sum of the two MVA bases) and record this as an assumption, or enter the voltage by an override.".to_string(),
                at: Some(at),
                related: (ask.calculation.gsus.iter())
                    .map(|gsu| net.input_ref(*gsu))
                    .collect(),
            },
        );
        return Err(Lack::not_available(
            "Several GSU transformers serve the generator bus, and the tool does not divide the flow between them (parallel-flow-not-determined).".to_string(),
        ));
    }
    // The basis, the impedance and the flows are read each for itself, so
    // that the option names everything it lacks (architecture 10.1, item
    // 1).
    let mut lack = Lack::default();
    let basis = take(generator_basis(work), &mut lack);
    // An arrangement without one GSU for the calculation is no input that
    // cannot be used: the option lacks what its basis lacks, and with
    // nothing lacking it is not available (architecture 8.8 and 10.1,
    // item 1).
    let [gsu] = ask.calculation.gsus.as_slice() else {
        if lack.is_empty() {
            lack.add(&Lack::not_available(format!(
                "Element {}: the arrangement has no GSU transformer on the path to the grid from which a voltage is calculated.",
                work.name
            )));
        }
        return Err(lack);
    };
    let impedance = take(work.impedance(*gsu), &mut lack);
    let mut flows: Vec<(usize, f64, f64)> = Vec::new();
    for unit in &ask.calculation.units {
        if in_service(net, configuration, *unit) {
            let reactive = table_factor(
                rows.first.reactive_percent,
                "Reactive Power factor",
                &rows.first.id,
            );
            flows.extend(take(
                unit_flow(work, configuration, *unit, reactive),
                &mut lack,
            ));
        }
    }
    let (Some((chain, nominal, product, ratios)), Some(impedance), true) =
        (basis, impedance, lack.is_empty())
    else {
        return Err(lack);
    };
    let Some(gsu_step) = (chain.steps.last().cloned()).filter(|step| step.transformer == *gsu)
    else {
        return Err(Lack::invalid(format!(
            "Element {}: the GSU of the voltage calculation, {}, is not the GSU on the path to the grid.",
            work.name,
            net.label(*gsu)
        )));
    };
    let at = work.element_at("");
    let solved = calculated_voltage(
        net,
        &at,
        *gsu,
        (gsu_step.relay_port, gsu_step.grid_port),
        &impedance,
        &flows,
        &mut work.raised,
    )?;
    let value = usable_kv(solved.v_pu * nominal.kv * product, "The calculated voltage")?;
    let kind = match impedance {
        GsuImpedance::Two(_) => VoltageKind::CalculatedTwoWinding,
        GsuImpedance::Three(_) => VoltageKind::CalculatedThreeWinding,
    };
    let (p, q) = solved.flow;
    let name = net.label(*gsu);
    let text = format!(
        "{} x {} ({}) x {ratios} = {}",
        quantity(solved.v_pu, Unit::PerUnit).text,
        kv(nominal.kv),
        net.label(nominal.at),
        kv(value)
    );
    let steps = vec![
        with_basis(
            complex_step(
                "S_flow",
                &format!("Flow through {name}, without margin"),
                "S = sum(MW_c) + sum(MVA_b x pf) + j (q x sum(MW_n) + sum(MVA_b x sin(acos(pf))))",
                format!("{} + j {}", mw(p), mvar(q)),
                Complex::new(p, q),
                "Design rules, section 8.5",
            ),
            &["assumption:calculated-voltage-flow-of-the-zone"],
        ),
        with_basis(
            step(
                "V_ls",
                &format!(
                    "Voltage at the low-voltage side of {name} with 0.85 per unit at its high-voltage terminals"
                ),
                match kind {
                    VoltageKind::CalculatedThreeWinding => {
                        "star equivalent, iterated to convergence"
                    }
                    _ => "|V_ls|^2 = [(2 Re A + V_hs^2) + sqrt((2 Re A + V_hs^2)^2 - 4 |A|^2)] / 2, A = S x conj(Z)",
                },
                solved.substitution.clone(),
                solved.v_pu,
                Unit::PerUnit,
                "Design rules, sections 8.5 and 8.6",
            ),
            &[
                "assumption:calculated-voltage-per-unit-convention",
                "assumption:closed-form-calculated-voltage",
            ],
        ),
        with_basis(
            step(
                "V",
                "Voltage at the relay location",
                "V = |V_ls| x V_nom x ratio chain",
                text.clone(),
                value,
                Unit::Kv,
                &table_reference(rows),
            ),
            &["assumption:nominal-voltage-is-system-nominal"],
        ),
    ];
    Ok(Volt {
        kv: value,
        pu: Some(solved.v_pu),
        basis: VoltageBasis {
            voltage_kv: Some(quantity(value, Unit::Kv)),
            per_unit: Some(quantity(solved.v_pu, Unit::PerUnit)),
            method: Some(solved.method),
            iterations: Some(solved.iterations),
            text,
            ..referred_basis(net, kind, &nominal, Some((&chain, product)))
        },
        steps,
        flows: vec![TransformerFlow {
            transformer: net.node_ref(*gsu),
            mw: quantity(p, Unit::Mw),
            mvar: quantity(q, Unit::Mvar),
        }],
        through: flows.iter().map(|(unit, _, _)| net.id(*unit)).collect(),
        simulated: None,
    })
}

/// Options 1c, 2c, 7c, 8c, 9c, 14b, 15b and 16b (architecture 8.7 and
/// 8.8): the simulated voltage, with the simulated Reactive Power.
fn simulated(
    work: &mut Work,
    rows: &Rows,
    configuration: &ElementConfiguration,
    synchronous: &[usize],
    sum_mw: Option<f64>,
) -> Result<Volt, Lack> {
    let ask = work.ask;
    if ask.lifted_without_split {
        // Architecture 16.4, rule 8: the place of a result cannot be
        // checked, and none is used.
        let mut lack = work.override_missing(
            "elementOverride.load",
            "The criterion S_c: Real Power in MW and Reactive Power in Mvar, margin of Table 1 included",
            "no simulation result is used for an element on parallel paths; the option is calculated from an entered criterion and voltage only.",
        );
        lack.add(&work.voltage_missing(
            "no simulation result is used for an element on parallel paths; the option is calculated from an entered criterion and voltage only.",
        ));
        return Err(lack);
    }
    let Some(required) = ask.simulation_location else {
        return Err(Lack::invalid(format!(
            "Element {}: the place of the relay is none at which a simulation result is used.",
            work.name
        )));
    };
    let stray = work.stray();
    let unit_level = synchronous_row(&rows.first)
        && matches!(
            rows.first.application,
            Application::SyncGenerator | Application::GsuSync
        );
    let found = simulation(
        ask.net,
        &ask.tables.specs,
        ask.device,
        ask.element,
        &SimulationAsk {
            configuration,
            required,
            unit_level,
            synchronous,
            sum_mw,
            location: ask.location_node,
        },
        &mut work.raised,
    );
    let found = match (found, stray.is_empty()) {
        (Ok(found), true) => found,
        (Ok(_), false) => return Err(stray),
        (Err(mut lack), _) => {
            lack.add(&stray);
            return Err(lack);
        }
    };
    let text = format!("{} from the {}", kv(found.kv), found.source);
    Ok(Volt {
        kv: found.kv,
        pu: None,
        basis: VoltageBasis {
            voltage_kv: Some(quantity(found.kv, Unit::Kv)),
            nominal_source: Some(NominalSource::Simulation),
            simulation_reference: found.reference.clone(),
            text: text.clone(),
            ..blank_basis(VoltageKind::Simulated)
        },
        steps: vec![with_basis(
            step(
                "V",
                "Simulated voltage at the relay location, coincident with the highest Reactive Power",
                "V = coincidentKv of the simulation result",
                text,
                found.kv,
                Unit::Kv,
                &table_reference(rows),
            ),
            &["assumption:simulation-at-real-power-basis"],
        )],
        flows: Vec::new(),
        through: Vec::new(),
        simulated: Some(found),
    })
}

// ---------------------------------------------------------------------------
// Criterion (9.4)
// ---------------------------------------------------------------------------

/// The criterion of an option, margins included.
#[derive(Debug, Clone)]
struct Criterion {
    s_c: Complex,
    steps: Vec<CalcStep>,
}

fn load_point(s_c: Complex) -> LoadPoint {
    LoadPoint {
        p_mw: quantity(s_c.re, Unit::Mw),
        q_mvar: quantity(s_c.im, Unit::Mvar),
        s_mva: quantity(s_c.abs(), Unit::Mva),
        angle_deg: quantity(s_c.arg_deg(), Unit::Degree),
    }
}

/// A criterion must have a finite magnitude above 0 (architecture 19.3,
/// items 4 and 11): a criterion of 0 MVA gives no limit.
fn usable_criterion(s_c: Complex, what: &str) -> Result<Complex, Lack> {
    let magnitude = s_c.abs();
    if s_c.is_finite() && magnitude.is_finite() && magnitude > 0.0 {
        Ok(s_c)
    } else {
        Err(Lack::invalid(format!(
            "{what} is 0 MVA or cannot be represented; it gives no limit."
        )))
    }
}

/// `elementOverride.load` as the criterion of the option the override
/// names (architecture 9.4, "Entered by the user", item 2): `S_c =
/// criterionMw + j criterionMvar`, no factor of Table 1 applied. Both
/// components are needed, and the two are not both 0.
fn entered_criterion(work: &mut Work, entered: &ElementOverride) -> Result<Criterion, Lack> {
    let load = entered.load.clone().unwrap_or_default();
    let mut lack = Lack::default();
    let p = take(
        work.override_value("elementOverride.load.criterionMw", load.criterion_mw),
        &mut lack,
    );
    let q = take(
        work.override_value("elementOverride.load.criterionMvar", load.criterion_mvar),
        &mut lack,
    );
    let (Some(p), Some(q)) = (p, q) else {
        return Err(lack);
    };
    if p == 0.0 && q == 0.0 {
        let at = work.element_at("elementOverride.load.criterionMw");
        let what = format!("The criterion entered for element {}", work.name);
        raise(
            &mut work.raised,
            out_of_range(
                &at,
                &what,
                0.0,
                "Real Power and Reactive Power not both 0: a criterion of 0 MVA gives no limit",
            ),
        );
        return Err(Lack::invalid(format!("{what} is 0 MVA.")));
    }
    let s_c = usable_criterion(Complex::new(p, q), "The entered criterion")?;
    Ok(Criterion {
        s_c,
        steps: vec![complex_step(
            "S_c",
            "S_c as entered by the user, margin of Table 1 included",
            "S_c = criterionMw + j criterionMvar",
            format!("{} + j {}", mw(p), mvar(q)),
            s_c,
            "Entered by the user (design rules, section 16.4)",
        )],
    })
}

/// The reactive devices in the criterion of a configuration (architecture
/// 5.6, item 3): the sum of their `ratedMvar` where they are included.
/// With an asynchronous unit in service they always are; with synchronous
/// units only the compliance choice decides, and under `exclude` the Info
/// `reactive-device-not-in-synchronous-criterion` names them.
fn devices_in_criterion(
    work: &mut Work,
    asynchronous_in_service: bool,
) -> Result<Option<f64>, Lack> {
    let ask = work.ask;
    let devices: &[usize] = if ask.lifted_without_split {
        &[]
    } else {
        &ask.found.reactive_devices
    };
    if devices.is_empty() {
        return Ok(None);
    }
    let choice = ask.net.project.study.reactive_with_synchronous;
    if !asynchronous_in_service && choice != Some(ReactiveWithSynchronous::AddAt130Percent) {
        let at = work.element_at("");
        raise(
            &mut work.raised,
            Diagnostic {
                severity: Severity::Info,
                code: DiagnosticCode::ReactiveDeviceNotInSynchronousCriterion,
                message: format!(
                    "Element {}: {} behind the element with synchronous generation only {} not part of the criterion. This is the option \"exclude\" of the compliance choice for reactive devices with synchronous generation{}; the option \"add at 130 %\" includes them.",
                    work.name,
                    ask.net.labels(devices),
                    if devices.len() == 1 { "is" } else { "are" },
                    if choice.is_none() {
                        ", the default of the software"
                    } else {
                        ", selected by the user"
                    }
                ),
                at: Some(at),
                related: devices.iter().map(|device| ask.net.input_ref(*device)).collect(),
            },
        );
        return Ok(None);
    }
    let mut lack = Lack::default();
    let mut sum = 0.0;
    for device in devices {
        let value = device_mvar(ask.net, &ask.tables.specs, *device, &mut work.raised);
        sum += take(value, &mut lack).unwrap_or(0.0);
    }
    if lack.is_empty() {
        Ok(Some(sum))
    } else {
        Err(lack)
    }
}

/// The criterion `S_c` of an option in one configuration (architecture
/// 9.4): the synchronous part with its margin, the asynchronous part with
/// its margin, or the vector sum of the two, over the units in effect
/// that are in service. `simulated` holds the simulated Reactive Power of
/// a simulation option; `None` while that result is lacking, and the
/// values the criterion reads beside it are examined all the same.
fn criterion(
    work: &mut Work,
    rows: &Rows,
    configuration: &ElementConfiguration,
    simulated: Option<Option<&Simulated>>,
    p_s: Result<f64, Lack>,
    (synchronous, asynchronous): (&[usize], &[usize]),
) -> Result<Criterion, Lack> {
    let ask = work.ask;
    let net = ask.net;
    let mut lack = Lack::default();
    let mut steps: Vec<CalcStep> = Vec::new();
    let reference = table_reference(rows);
    let mut total = Complex::ZERO;
    // The parts with their margins, as the step `S_c` shows them.
    let mut parts: Vec<String> = Vec::new();
    let part_text = |margin: f64, part: Complex| {
        format!("{margin} x ({} + j {})", mw(part.re), mvar(part.im))
    };

    // The synchronous part.
    if !synchronous.is_empty() {
        let Some(row) = rows.synchronous() else {
            return Err(Lack::invalid(format!(
                "Option {} is for asynchronous generation, and {} is among the units of the criterion.",
                rows.id,
                net.labels(synchronous)
            )));
        };
        let p_s = take(p_s, &mut lack);
        let q_s = match simulated {
            Some(found) => found.map(|found| {
                (
                    found.max_mvar,
                    "Q_s = maxMvar of the simulation result".to_string(),
                    format!("{} from the {}", mvar(found.max_mvar), found.source),
                )
            }),
            None => {
                let q = take(
                    table_factor(row.reactive_percent, "Reactive Power factor", &row.id),
                    &mut lack,
                );
                let mut sum = 0.0;
                let mut known = q.is_some();
                let q = q.unwrap_or(f64::NAN);
                let mut terms: Vec<String> = Vec::new();
                for unit in synchronous {
                    let value = nameplate_mw(net, &ask.tables.specs, *unit, &mut work.raised);
                    match take(value, &mut lack) {
                        Some(value) => {
                            sum += value.mw;
                            terms.push(format!(
                                "{} x {} ({})",
                                quantity(value.mva, Unit::Mva).text,
                                value.pf,
                                net.label(*unit)
                            ));
                        }
                        None => known = false,
                    }
                }
                known.then(|| {
                    steps.push(step(
                        "MW_n",
                        "Real Power at the nameplate rating of the synchronous units in service",
                        "MW_n = sum(nameplate MVA x rated power factor)",
                        terms.join(" + "),
                        sum,
                        Unit::Mw,
                        &reference,
                    ));
                    (
                        q * sum,
                        "Q_s = q x MW_n".to_string(),
                        format!("{q} x {}", mw(sum)),
                    )
                })
            }
        };
        let margin = take(
            table_factor(row.margin_percent, "margin", &row.id),
            &mut lack,
        );
        if let (Some(p_s), Some((q_s, formula, substitution)), Some(margin)) = (p_s, q_s, margin) {
            steps.push(step(
                "P_s",
                "Real Power of the synchronous units in service",
                "P_s = sum(MW_c)",
                format!("{} ({})", mw(p_s), net.labels(synchronous)),
                p_s,
                Unit::Mw,
                &reference,
            ));
            steps.push(step(
                "Q_s",
                "Reactive Power of the synchronous units in service",
                &formula,
                substitution,
                q_s,
                Unit::Mvar,
                &reference,
            ));
            let part = Complex::new(p_s, q_s);
            steps.push(complex_step(
                "S_s",
                "Synchronous part, without margin",
                "S_s = P_s + j Q_s",
                format!("{} + j {}", mw(p_s), mvar(q_s)),
                part,
                &reference,
            ));
            parts.push(part_text(margin, part));
            total = Complex::new(total.re + margin * p_s, total.im + margin * q_s);
        }
    }

    // The asynchronous part, with the reactive devices of section 5.6.
    let devices = take(
        devices_in_criterion(work, !asynchronous.is_empty()),
        &mut lack,
    )
    .flatten();
    if !asynchronous.is_empty() || devices.is_some() {
        let row = rows.asynchronous();
        if !asynchronous.is_empty() && row.is_none() {
            return Err(Lack::invalid(format!(
                "Option {} is for synchronous generation, and {} is among the units of the criterion.",
                rows.id,
                net.labels(asynchronous)
            )));
        }
        let margin = take(asynchronous_margin(row), &mut lack);
        let (mut p_a, mut q_a) = (0.0, 0.0);
        let mut known = margin.is_some();
        let margin = margin.unwrap_or_default();
        for unit in asynchronous {
            let value = resource_power(net, &ask.tables.specs, *unit, &mut work.raised);
            match take(value, &mut lack) {
                Some(power) => {
                    p_a += power.p_mw;
                    q_a += power.q_mvar;
                }
                None => known = false,
            }
        }
        if known {
            let device_mvar = devices.unwrap_or(0.0);
            steps.push(step(
                "P_a",
                "Real Power of the asynchronous resources in service",
                "P_a = sum(MVA_b x pf)",
                if asynchronous.is_empty() {
                    "no asynchronous resource in service".to_string()
                } else {
                    format!("{} ({})", mw(p_a), net.labels(asynchronous))
                },
                p_a,
                Unit::Mw,
                &reference,
            ));
            let mut q_step = step(
                "Q_a",
                "Reactive Power of the asynchronous resources in service and of the reactive devices",
                "Q_a = sum(MVA_b x sin(acos(pf))) + sum(ratedMvar)",
                format!("{} + {}", mvar(q_a), mvar(device_mvar)),
                q_a + device_mvar,
                Unit::Mvar,
                &reference,
            );
            if devices.is_some() && asynchronous.is_empty() {
                q_step.basis = vec!["choice:reactive-devices-with-synchronous".to_string()];
            }
            steps.push(q_step);
            let part = Complex::new(p_a, q_a + device_mvar);
            steps.push(complex_step(
                "S_a",
                "Asynchronous part, without margin",
                "S_a = P_a + j Q_a",
                format!("{} + j {}", mw(part.re), mvar(part.im)),
                part,
                &reference,
            ));
            parts.push(part_text(margin, part));
            total = Complex::new(total.re + margin * part.re, total.im + margin * part.im);
        }
    }
    if synchronous.is_empty() && asynchronous.is_empty() {
        return Err(Lack::invalid(format!(
            "No unit of the criterion is in service in \"{}\".",
            configuration.summary.name
        )));
    }
    if !lack.is_empty() {
        return Err(lack);
    }
    if simulated == Some(None) && !synchronous.is_empty() {
        // The simulated Reactive Power is lacking: the voltage says why.
        return Err(Lack::default());
    }
    let s_c = usable_criterion(total, "The criterion of the option")?;
    steps.push(complex_step(
        "S_c",
        "Criterion, margins of Table 1 included",
        "S_c = m_s x (P_s + j Q_s) + m_a x (P_a + j Q_a)",
        format!(
            "{} = {} + j {}",
            parts.join(" + "),
            mw(s_c.re),
            mvar(s_c.im)
        ),
        s_c,
        &reference,
    ));
    Ok(Criterion { s_c, steps })
}

// ---------------------------------------------------------------------------
// Limit (9.4)
// ---------------------------------------------------------------------------

/// The kind of the limit of an option (architecture 9.4, table of the
/// limits): by the family of the option; Options 3 and 6 limit the control
/// voltage; Option 5b has no single number (section 14).
fn limit_kind(families: &[FamilyInfo], rows: &Rows) -> Option<LimitKind> {
    let named = rows.named();
    match named {
        "3" | "6" => return Some(LimitKind::MaxVoltage),
        "5b" => return None,
        _ => {}
    }
    let impedance = families.iter().any(|family| {
        family.id == OptionFamily::Impedance && family.options.iter().any(|own| own == named)
    });
    Some(if impedance {
        LimitKind::MaxImpedance
    } else {
        LimitKind::MinPickup
    })
}

fn blank_limit(kind: LimitKind, primary: Quantity, statement: String) -> Limit {
    Limit {
        kind,
        primary: Some(primary),
        secondary: None,
        in_setting_unit: String::new(),
        load_angle_deg: None,
        max_reach_at_mta: None,
        statement,
    }
}

/// The limit of an option in primary quantities (architecture 9.4, table
/// of the limits) from its voltage `V` in kV and its criterion `S_c` in
/// MVA: `Z_lim = V^2 / |S_c|` at the angle of `S_c`; `I_lim = 1000 x
/// |S_c| / (sqrt(3) x V)`; `V_lim = 0.75 x V`.
fn limit_of(
    kind: LimitKind,
    rows: &Rows,
    volt_kv: f64,
    s_c: Option<Complex>,
) -> Result<(Limit, CalcStep), Lack> {
    let reference = table_reference(rows);
    let not_representable = || {
        Lack::invalid(format!(
            "The limit of Option {} cannot be represented.",
            rows.id
        ))
    };
    let usable = |value: f64| {
        if value.is_finite() && value > 0.0 {
            Ok(value)
        } else {
            Err(not_representable())
        }
    };
    let entered_note = |s_c: Complex| format!("|S_c| = {}", quantity(s_c.abs(), Unit::Mva).text);
    let (limit, step) = match (kind, s_c) {
        (LimitKind::MaxImpedance, Some(s_c)) => {
            let value = usable(volt_kv * volt_kv / s_c.abs())?;
            let angle = s_c.arg_deg();
            let primary = quantity(value, Unit::OhmPrimary);
            let mut limit = blank_limit(
                kind,
                primary.clone(),
                format!(
                    "The element must not reach {} or more along the load angle of {}.",
                    primary.text,
                    quantity(angle, Unit::Degree).text
                ),
            );
            limit.load_angle_deg = Some(quantity(angle, Unit::Degree));
            let mut step = step(
                "Z_lim",
                "Largest impedance the element may reach at the load angle, primary",
                "Z_lim = V^2 / |S_c|, at theta = atan2(Q_c, P_c)",
                format!("({})^2 / {}", kv(volt_kv), entered_note(s_c)),
                value,
                Unit::OhmPrimary,
                &reference,
            );
            step.angle_deg = Some(angle);
            step.result = format!("{} at {}", primary.text, quantity(angle, Unit::Degree).text);
            (limit, step)
        }
        (LimitKind::MinPickup, Some(s_c)) => {
            let value = usable(amperes(s_c.abs(), volt_kv))?;
            let primary = quantity(value, Unit::APrimary);
            let limit = blank_limit(
                kind,
                primary.clone(),
                format!("The pickup must be greater than {}.", primary.text),
            );
            let step = step(
                "I_lim",
                "Current the pickup must exceed, primary",
                "I_lim = 1000 x |S_c| / (sqrt(3) x V)",
                format!("1000 x {} / (sqrt(3) x {})", entered_note(s_c), kv(volt_kv)),
                value,
                Unit::APrimary,
                &reference,
            );
            (limit, step)
        }
        (LimitKind::MaxVoltage, _) => {
            let value = usable(CONTROL_VOLTAGE_PART * volt_kv)?;
            let primary = quantity(value, Unit::Kv);
            let limit = blank_limit(
                kind,
                primary.clone(),
                format!("The control voltage must be less than {}.", primary.text),
            );
            let step = step(
                "V_lim",
                "Voltage the control voltage must stay below, primary",
                &format!("V_lim = {CONTROL_VOLTAGE_PART} x V"),
                format!("{CONTROL_VOLTAGE_PART} x {}", kv(volt_kv)),
                value,
                Unit::Kv,
                &reference,
            );
            (limit, step)
        }
        _ => return Err(not_representable()),
    };
    Ok((
        limit,
        with_basis(step, &["assumption:limit-from-criterion-and-voltage"]),
    ))
}

// ---------------------------------------------------------------------------
// One option in one configuration
// ---------------------------------------------------------------------------

/// One option calculated for one configuration, or once.
#[derive(Debug, Clone, Default)]
struct Point {
    detail: Detail,
    voltage_kv: Option<f64>,
    voltage_pu: Option<f64>,
    flows: Vec<TransformerFlow>,
    through: Vec<String>,
}

fn point(
    volt: Option<Volt>,
    criterion: Option<Criterion>,
    limit: Option<(Limit, CalcStep)>,
) -> Point {
    let mut point = Point::default();
    if let Some(volt) = volt {
        point.voltage_kv = Some(volt.kv);
        point.voltage_pu = volt.pu;
        point.detail.voltage = Some(volt.basis);
        point.detail.steps.extend(volt.steps);
        point.flows = volt.flows;
        point.through = volt.through;
    }
    if let Some(criterion) = criterion {
        point.detail.load = Some(load_point(criterion.s_c));
        // The criterion is read before the voltage of the limit.
        let voltage_steps = std::mem::take(&mut point.detail.steps);
        point.detail.steps = criterion.steps;
        point.detail.steps.extend(voltage_steps);
    }
    if let Some((limit, step)) = limit {
        point.detail.limit = Some(limit);
        point.detail.steps.push(step);
    }
    point
}

/// The units in effect that are in service in a configuration, by
/// position, in file order.
fn units_in_service(ask: &Ask, configuration: &ElementConfiguration) -> Vec<usize> {
    (ask.units.iter())
        .copied()
        .filter(|unit| in_service(ask.net, configuration, *unit))
        .collect()
}

/// An option of the generation in one configuration (architecture 8.8 and
/// 9.4): the values of the units, the voltage, the criterion, the limit.
/// `entered` is the override where it names this option.
fn in_configuration(
    work: &mut Work,
    rows: &Rows,
    kind: Option<LimitKind>,
    configuration: &ElementConfiguration,
    entered: Option<&ElementOverride>,
) -> Result<Point, Lack> {
    let ask = work.ask;
    let net = ask.net;
    let mut lack = Lack::default();
    let in_effect = units_in_service(&ask, configuration);
    let synchronous: Vec<usize> = (in_effect.iter())
        .copied()
        .filter(|unit| is_synchronous(net, *unit))
        .collect();
    let asynchronous: Vec<usize> = (in_effect.iter())
        .copied()
        .filter(|unit| !is_synchronous(net, *unit))
        .collect();
    let load_entered = entered.is_some_and(|entered| entered.load.is_some());
    let uses_units = rows.uses_criterion() && !load_entered;

    // The Real Power of the synchronous units in service (4.1; 7, item 6).
    let p_s: Result<f64, Lack> = if uses_units {
        let mut sum = 0.0;
        let mut own = Lack::default();
        for unit in &synchronous {
            sum += take(unit_real_power(work, configuration, *unit), &mut own).unwrap_or(0.0);
        }
        if own.is_empty() {
            Ok(sum)
        } else {
            Err(own)
        }
    } else {
        Ok(0.0)
    };

    // The voltage (8.8).
    let simulation_option = rows.first.voltage_kind == VoltageKind::Simulated;
    let volt = match entered.and_then(|entered| entered.voltage_kv) {
        Some(value) => entered_voltage(work, Some(value)),
        None => match rows.first.voltage_kind {
            VoltageKind::TurnsRatio => turns_ratio_voltage(work, rows),
            VoltageKind::CalculatedTwoWinding | VoltageKind::CalculatedThreeWinding => {
                calculated(work, rows, configuration)
            }
            VoltageKind::Simulated => {
                let sum = p_s.as_ref().ok().copied();
                simulated(work, rows, configuration, &synchronous, sum)
            }
            VoltageKind::LineNominal => line_voltage(work, rows),
            VoltageKind::UatWindingNominal | VoltageKind::NotUsed | VoltageKind::EnteredByUser => {
                Err(Lack::invalid(format!(
                    "Option {} has no voltage of the generation.",
                    rows.id
                )))
            }
        },
    };
    let volt = take(volt, &mut lack);

    // The criterion (9.4).
    let found = if !rows.uses_criterion() {
        None
    } else if let Some(entered) = entered.filter(|_| load_entered) {
        take(entered_criterion(work, entered), &mut lack)
    } else {
        let simulated = (simulation_option && entered.and_then(|e| e.voltage_kv).is_none())
            .then(|| volt.as_ref().and_then(|volt| volt.simulated.as_ref()));
        take(
            criterion(
                work,
                rows,
                configuration,
                simulated,
                p_s,
                (&synchronous, &asynchronous),
            ),
            &mut lack,
        )
    };
    if !lack.is_empty() {
        return Err(lack);
    }
    let Some(volt) = volt else {
        return Err(lack);
    };
    if rows.uses_criterion() && found.is_none() {
        return Err(Lack::invalid(format!(
            "The criterion of Option {} is not formed.",
            rows.id
        )));
    }
    let limit = match kind {
        Some(kind) => Some(limit_of(
            kind,
            rows,
            volt.kv,
            found.as_ref().map(|found| found.s_c),
        )?),
        None => None,
    };
    let point = point(Some(volt), found, limit);
    Ok(point)
}

/// An option with an entered criterion whose voltage does not depend on
/// the units in service (architecture 9.4, item 5; 7, item 17), or
/// Options 3 and 6 with an entered voltage: evaluated once.
fn once(
    work: &mut Work,
    rows: &Rows,
    kind: Option<LimitKind>,
    entered: Option<&ElementOverride>,
) -> Result<Point, Lack> {
    let mut lack = Lack::default();
    let volt = match entered.and_then(|entered| entered.voltage_kv) {
        Some(value) => entered_voltage(work, Some(value)),
        None => match rows.first.voltage_kind {
            VoltageKind::TurnsRatio => turns_ratio_voltage(work, rows),
            VoltageKind::LineNominal => line_voltage(work, rows),
            _ => Err(work.voltage_missing(
                "no unit is in effect, so the tool forms no configuration and derives no voltage for the option.",
            )),
        },
    };
    let volt = take(volt, &mut lack);
    let found = match entered.filter(|entered| entered.load.is_some()) {
        Some(entered) if rows.uses_criterion() => take(entered_criterion(work, entered), &mut lack),
        _ => None,
    };
    let Some(volt) = volt.filter(|_| lack.is_empty()) else {
        return Err(lack);
    };
    let limit = match kind {
        Some(kind) => Some(limit_of(
            kind,
            rows,
            volt.kv,
            found.as_ref().map(|found| found.s_c),
        )?),
        None => None,
    };
    Ok(point(Some(volt), found, limit))
}

// ---------------------------------------------------------------------------
// Options 13a and 13b (9.4)
// ---------------------------------------------------------------------------

/// The UATs of the element (architecture 5.4, item 6, and 9.4): those of
/// the location for the class `uat`; none for an element without a
/// *behind*.
fn uats_of<'a>(ask: &Ask<'a>) -> &'a [usize] {
    if ask.class == Some(LocationClass::Uat) && !ask.lifted_without_split {
        &ask.found.uats
    } else {
        &[]
    }
}

/// The rating of a UAT and the rated voltage of its high-voltage winding
/// with their field paths (architecture 8.8 and 9.4): `maxMva` and `hvKv`,
/// or `w1.maxMva` and `w1.ratedKv` of a three-winding transformer.
fn uat_rating(net: &Net, uat: usize) -> [(&'static str, Option<f64>); 2] {
    match net.node(uat).map(|node| &node.component) {
        Some(Component::Transformer2W(transformer)) => [
            ("component.maxMva", transformer.max_mva),
            ("component.hvKv", transformer.hv_kv),
        ],
        Some(Component::Transformer3W(transformer)) => [
            ("component.w1.maxMva", transformer.w1.max_mva),
            ("component.w1.ratedKv", transformer.w1.rated_kv),
        ],
        _ => [("component.maxMva", None), ("component.hvKv", None)],
    }
}

/// The one rated voltage of the high-voltage windings of the UATs of the
/// element, where they have one.
fn common_uat_voltage(work: &mut Work) -> Result<Option<f64>, Lack> {
    let ask = work.ask;
    let mut lack = Lack::default();
    let mut voltages: Vec<f64> = Vec::new();
    for uat in uats_of(&ask) {
        let [_, (path, value)] = uat_rating(ask.net, *uat);
        let value = node_value(
            ask.net,
            &ask.tables.specs,
            *uat,
            path,
            value,
            &mut work.raised,
        );
        voltages.extend(take(value, &mut lack));
    }
    if !lack.is_empty() {
        return Err(lack);
    }
    let first = voltages.first().copied();
    Ok(first.filter(|first| voltages.iter().all(|other| other == first)))
}

/// Option 13a (architecture 9.4): `I_lim = 1.50 x sum over the UATs of
/// the element of 1000 x maxMva / (sqrt(3) x rated kV of the high-voltage
/// winding)`; with an entered criterion `I_lim = 1000 x |S_c| / (sqrt(3) x
/// V)` (item 4). An element without a UAT of its own has no limit of the
/// tool's own.
fn uat_rated(
    work: &mut Work,
    rows: &Rows,
    entered: Option<&ElementOverride>,
) -> Result<Point, Lack> {
    let ask = work.ask;
    let net = ask.net;
    let uats = uats_of(&ask);
    let reference = table_reference(rows);
    let entered_kv = entered.and_then(|entered| entered.voltage_kv);

    if let Some(entered) = entered.filter(|entered| entered.load.is_some()) {
        // Item 4: the 150 % is part of the entered criterion.
        let mut lack = Lack::default();
        let found = take(entered_criterion(work, entered), &mut lack);
        let volt = match entered_kv {
            Some(value) => take(entered_voltage(work, Some(value)), &mut lack),
            None => match take(common_uat_voltage(work), &mut lack) {
                Some(Some(value)) => take(uat_winding_volt(value, rows), &mut lack),
                Some(None) => {
                    lack.add(&work.voltage_missing(
                        "the element has no unit auxiliary transformer of its own, or its transformers differ in the rated voltage of the high-voltage winding.",
                    ));
                    None
                }
                None => None,
            },
        };
        let (Some(found), Some(volt)) = (found, volt) else {
            return Err(lack);
        };
        let limit = limit_of(LimitKind::MinPickup, rows, volt.kv, Some(found.s_c))?;
        return Ok(point(Some(volt), Some(found), Some(limit)));
    }

    if uats.is_empty() {
        let why = "the element has no unit auxiliary transformer of its own, so Option 13a has no limit of the tool's own.";
        let mut lack = work.override_missing(
            "elementOverride.load",
            "The criterion S_c: Real Power in MW and Reactive Power in Mvar, the 150 % of Table 1 included",
            why,
        );
        lack.add(&work.voltage_missing(why));
        return Err(lack);
    }
    let entered_volt = match entered_kv {
        Some(value) => Some(entered_voltage(work, Some(value))?),
        None => None,
    };
    let factor = table_factor(rows.first.margin_percent, "margin", &rows.first.id)?;
    let mut lack = Lack::default();
    let mut sum = 0.0;
    let mut terms: Vec<String> = Vec::new();
    for uat in uats {
        let [(mva_path, mva), (kv_path, rated_kv)] = uat_rating(net, *uat);
        let mva = take(
            node_value(
                net,
                &ask.tables.specs,
                *uat,
                mva_path,
                mva,
                &mut work.raised,
            ),
            &mut lack,
        );
        let volt_kv = match &entered_volt {
            Some(volt) => Some(volt.kv),
            None => take(
                node_value(
                    net,
                    &ask.tables.specs,
                    *uat,
                    kv_path,
                    rated_kv,
                    &mut work.raised,
                ),
                &mut lack,
            ),
        };
        if let (Some(mva), Some(volt_kv)) = (mva, volt_kv) {
            sum += amperes(mva, volt_kv);
            terms.push(format!(
                "1000 x {} / (sqrt(3) x {}) ({})",
                quantity(mva, Unit::Mva).text,
                kv(volt_kv),
                net.label(*uat)
            ));
        }
    }
    if !lack.is_empty() {
        return Err(lack);
    }
    let value = factor * sum;
    if !(value.is_finite() && value > 0.0) {
        return Err(Lack::invalid(format!(
            "The limit of Option {} cannot be represented.",
            rows.id
        )));
    }
    let primary = quantity(value, Unit::APrimary);
    let limit = blank_limit(
        LimitKind::MinPickup,
        primary.clone(),
        format!("The pickup must be greater than {}.", primary.text),
    );
    let rated_step = step(
        "I_r",
        "Rated current of the unit auxiliary transformers, primary",
        "I_r = sum(1000 x maxMva / (sqrt(3) x rated kV of the high-voltage winding))",
        terms.join(" + "),
        sum,
        Unit::APrimary,
        &reference,
    );
    let limit_step = step(
        "I_lim",
        "Current the pickup must exceed, primary: 150 % of the rated current of the unit auxiliary transformers",
        &format!("I_lim = {factor} x I_r"),
        format!("{factor} x {}", quantity(sum, Unit::APrimary).text),
        value,
        Unit::APrimary,
        &reference,
    );
    let volt = match entered_volt {
        Some(volt) => Some(volt),
        None => match common_uat_voltage(work)? {
            Some(common) => Some(uat_winding_volt(common, rows)?),
            None => None,
        },
    };
    let mut found = point(volt, None, Some((limit, limit_step)));
    let before_limit = found.detail.steps.len().saturating_sub(1);
    found.detail.steps.insert(before_limit, rated_step);
    Ok(found)
}

/// The rated voltage of the high-voltage winding of the UATs as the
/// voltage of Option 13a (architecture 8.8): `1.0 x`, no tap.
fn uat_winding_volt(value: f64, rows: &Rows) -> Result<Volt, Lack> {
    let pu = table_value(rows.first.voltage_pu, "per-unit voltage", &rows.first.id)?;
    let text = format!(
        "{pu} x {}, the rated voltage of the high-voltage winding of the unit auxiliary transformer",
        kv(value)
    );
    Ok(Volt {
        kv: pu * value,
        pu: Some(pu),
        basis: VoltageBasis {
            voltage_kv: Some(quantity(pu * value, Unit::Kv)),
            per_unit: Some(quantity(pu, Unit::PerUnit)),
            nominal_kv: Some(quantity(value, Unit::Kv)),
            nominal_source: Some(NominalSource::UatWinding),
            text: text.clone(),
            ..blank_basis(VoltageKind::UatWindingNominal)
        },
        steps: vec![step(
            "V",
            "Voltage of the unit auxiliary transformer high-voltage winding",
            "V = 1.0 x rated kV of the high-voltage winding",
            text,
            pu * value,
            Unit::Kv,
            &table_reference(rows),
        )],
        flows: Vec::new(),
        through: Vec::new(),
        simulated: None,
    })
}

/// The measurements of the UATs of an element (architecture 9.4, "Option
/// 13b is available only when ...").
struct Measured {
    uses: Vec<UatUse>,
    /// The sum of the measured currents, where every UAT has a usable
    /// measurement.
    current: Result<f64, Lack>,
    terms: Vec<String>,
    raised: Vec<Diagnostic>,
}

/// The Real Power basis of the units a UAT names (architecture 9.4):
/// `MW_b` of a synchronous unit, `MVA_b x pf` of an asynchronous resource.
/// An id that is no generating unit, or that is named twice, is
/// `associated-unit-invalid`.
fn associated_basis(
    ask: &Ask,
    uat: usize,
    names: &[String],
    raised: &mut Vec<Diagnostic>,
) -> (Vec<NodeRef>, Result<f64, Lack>) {
    let net = ask.net;
    let mut refs: Vec<NodeRef> = Vec::new();
    let mut lack = Lack::default();
    let mut sum = 0.0;
    let mut wrong: Vec<String> = Vec::new();
    for (index, id) in names.iter().enumerate() {
        let position = (net.project.nodes.iter()).position(|node| &node.id == id);
        let unit = position.filter(|position| {
            net.node(*position)
                .is_some_and(|node| super::equipment::is_unit(&node.component))
        });
        let twice = names.iter().take(index).any(|other| other == id);
        let Some(unit) = unit.filter(|_| !twice) else {
            refs.push(position.map_or_else(
                || NodeRef {
                    id: id.clone(),
                    name: String::new(),
                },
                |position| net.node_ref(position),
            ));
            wrong.push(format!(
                "\"{id}\" ({})",
                if twice {
                    "named twice"
                } else if position.is_some() {
                    "not a generating unit"
                } else {
                    "not in the project"
                }
            ));
            continue;
        };
        refs.push(net.node_ref(unit));
        let basis = if is_synchronous(net, unit) {
            real_power_basis(net, &ask.tables.specs, unit, raised)
        } else {
            resource_power(net, &ask.tables.specs, unit, raised).map(|power| power.p_mw)
        };
        sum += take(basis, &mut lack).unwrap_or(0.0);
    }
    if !wrong.is_empty() {
        raise(
            raised,
            Diagnostic {
                severity: Severity::Error,
                code: DiagnosticCode::AssociatedUnitInvalid,
                message: format!(
                    "{} names as associated units: {}. Name each generating unit whose auxiliaries the transformer supplies once. Option 13b is not calculated until then.",
                    net.label(uat),
                    wrong.join(", ")
                ),
                at: Some(node_ref(net, uat, "component.associatedUnits")),
                related: Vec::new(),
            },
        );
        lack.add(&Lack::invalid(format!(
            "The associated units of {} are not valid (associated-unit-invalid).",
            net.label(uat)
        )));
    }
    (refs, if lack.is_empty() { Ok(sum) } else { Err(lack) })
}

/// The measurements of the UATs of the element and their use (architecture
/// 9.4): a measurement with `currentA`, `generatorMw`, `reference` and
/// `date` and at least one associated unit, taken at or above the Real
/// Power basis of the associated units. What is raised is kept apart: it
/// belongs to the element only where Option 13b is calculated.
fn measurements(ask: &Ask) -> Measured {
    let net = ask.net;
    let specs = &ask.tables.specs;
    let mut raised: Vec<Diagnostic> = Vec::new();
    let mut uses: Vec<UatUse> = Vec::new();
    let mut lack = Lack::default();
    let mut sum = 0.0;
    let mut terms: Vec<String> = Vec::new();
    for uat in uats_of(ask) {
        let name = net.label(*uat);
        let (measurement, names) = match net.node(*uat).map(|node| &node.component) {
            Some(Component::Transformer2W(transformer)) => (
                transformer.uat_measurement.as_ref(),
                transformer.associated_units.as_slice(),
            ),
            Some(Component::Transformer3W(transformer)) => (
                transformer.uat_measurement.as_ref(),
                transformer.associated_units.as_slice(),
            ),
            _ => (None, &[][..]),
        };
        // The rating, for the record of the result: no diagnostic is
        // raised from here, Option 13a examines the values it reads.
        let [(mva_path, mva), (kv_path, rated_kv)] = uat_rating(net, *uat);
        let mut silent: Vec<Diagnostic> = Vec::new();
        let mva = node_value(net, specs, *uat, mva_path, mva, &mut silent).ok();
        let rated_kv = node_value(net, specs, *uat, kv_path, rated_kv, &mut silent).ok();
        let mut own = Lack::default();
        let mut state = MeasurementUse::Usable;
        let (mut current, mut measured_mw) = (None, None);
        match measurement {
            None => {
                state = MeasurementUse::NotEntered;
                own.add(&Lack::missing(missing_input(
                    node_ref(net, *uat, "component.uatMeasurement"),
                    MissingKind::Value,
                    "The measured current of the transformer, the Real Power of the associated units when it was measured, the reference and the date",
                    &name,
                    format!("No measurement is entered for {name}. Option 13b needs it; Option 13a does not."),
                )));
            }
            Some(measurement) => {
                current = take(
                    node_value(
                        net,
                        specs,
                        *uat,
                        "component.uatMeasurement.currentA",
                        measurement.current_a,
                        &mut raised,
                    ),
                    &mut own,
                );
                measured_mw = take(
                    node_value(
                        net,
                        specs,
                        *uat,
                        "component.uatMeasurement.generatorMw",
                        measurement.generator_mw,
                        &mut raised,
                    ),
                    &mut own,
                );
                for (text, path, expects, what) in [
                    (
                        &measurement.reference,
                        "component.uatMeasurement.reference",
                        "Source of the measurement",
                        "its source",
                    ),
                    (
                        &measurement.date,
                        "component.uatMeasurement.date",
                        "Date of the measurement",
                        "its date",
                    ),
                ] {
                    if text.trim().is_empty() {
                        own.add(&Lack::missing(missing_input(
                            node_ref(net, *uat, path),
                            MissingKind::Value,
                            expects,
                            &name,
                            format!(
                                "The measurement of {name} is not complete: {what} is not entered."
                            ),
                        )));
                    }
                }
            }
        }
        if names.is_empty() {
            own.add(&Lack::missing(missing_input(
                node_ref(net, *uat, "component.associatedUnits"),
                MissingKind::Value,
                "The generating units whose auxiliaries this transformer supplies. Option 13b uses the measured current only when these units ran at their Real Power basis when it was measured. Without a unit named here Option 13b is not calculated and Option 13a decides.",
                &name,
                format!("No generating unit is associated with {name}."),
            )));
        }
        let (associated, basis) = if names.is_empty() {
            (Vec::new(), Err(Lack::default()))
        } else {
            associated_basis(ask, *uat, names, &mut raised)
        };
        let associated_mw = match &basis {
            Ok(basis) => Some(*basis),
            Err(other) => {
                own.add(other);
                None
            }
        };
        if let (Some(measured), Some(basis)) = (measured_mw, associated_mw) {
            if !is_at_least(measured, basis) {
                raise(
                    &mut raised,
                    Diagnostic {
                        severity: Severity::Warning,
                        code: DiagnosticCode::MeasurementNotUsable,
                        message: format!(
                            "The measurement of {name} was taken with the associated units at {}, below their Real Power basis of {}. Option 13b is not calculated with it; Option 13a is.",
                            mw(measured),
                            mw(basis)
                        ),
                        at: Some(node_ref(net, *uat, "component.uatMeasurement.generatorMw")),
                        related: associated
                            .iter()
                            .map(|unit| InputRef {
                                target: RefTarget::Node,
                                node_id: Some(unit.id.clone()),
                                ..InputRef::default()
                            })
                            .collect(),
                    },
                );
                own.add(&Lack::invalid(format!(
                    "The measurement of {name} was taken below the Real Power basis of the associated units (measurement-not-usable)."
                )));
            }
        }
        if state != MeasurementUse::NotEntered {
            state = if !own.missing.is_empty() {
                MeasurementUse::Incomplete
            } else if !own.is_empty() {
                MeasurementUse::NotUsable
            } else {
                MeasurementUse::Usable
            };
        }
        if let (Some(current), true) = (current, own.is_empty()) {
            sum += current;
            terms.push(format!(
                "{} ({name})",
                quantity(current, Unit::APrimary).text
            ));
        }
        lack.add(&own);
        uses.push(UatUse {
            transformer: net.node_ref(*uat),
            max_mva: mva.map(|mva| quantity(mva, Unit::Mva)),
            rated_current: match (mva, rated_kv) {
                (Some(mva), Some(rated_kv)) => {
                    Some(quantity(amperes(mva, rated_kv), Unit::APrimary))
                }
                _ => None,
            },
            associated_units: associated,
            associated_mw: associated_mw.map(|basis| quantity(basis, Unit::Mw)),
            measured_current: current.map(|current| quantity(current, Unit::APrimary)),
            measurement_mw: measured_mw.map(|measured| quantity(measured, Unit::Mw)),
            measurement: state,
        });
    }
    Measured {
        uses,
        current: if lack.is_empty() { Ok(sum) } else { Err(lack) },
        terms,
        raised,
    }
}

/// Option 13b (architecture 9.4): `I_lim = 1.50 x sum over the UATs of the
/// element of uatMeasurement.currentA`. An element without a UAT of its
/// own has none: `notAvailable`.
fn uat_measured(work: &mut Work, rows: &Rows, measured: &Measured) -> Result<Point, Lack> {
    if uats_of(&work.ask).is_empty() {
        return Err(Lack::not_available(format!(
            "Element {} has no unit auxiliary transformer of its own; Option 13b is formed over the measured currents of the unit auxiliary transformers of the element.",
            work.name
        )));
    }
    for diagnostic in &measured.raised {
        raise(&mut work.raised, diagnostic.clone());
    }
    let sum = measured.current.clone()?;
    let factor = table_factor(rows.first.margin_percent, "margin", &rows.first.id)?;
    let value = factor * sum;
    if !(value.is_finite() && value > 0.0) {
        return Err(Lack::invalid(format!(
            "The limit of Option {} cannot be represented.",
            rows.id
        )));
    }
    let primary = quantity(value, Unit::APrimary);
    let limit = blank_limit(
        LimitKind::MinPickup,
        primary.clone(),
        format!("The pickup must be greater than {}.", primary.text),
    );
    let limit_step = with_basis(
        step(
            "I_lim",
            "Current the pickup must exceed, primary: 150 % of the measured current of the unit auxiliary transformers",
            &format!("I_lim = {factor} x sum(measured current)"),
            format!("{factor} x ({})", measured.terms.join(" + ")),
            value,
            Unit::APrimary,
            &table_reference(rows),
        ),
        &["assumption:uat-measurement-at-real-power-basis"],
    );
    let mut found = point(None, None, Some((limit, limit_step)));
    found.detail.voltage = Some(VoltageBasis {
        text: "No voltage is used: the limit is a measured current.".to_string(),
        ..blank_basis(VoltageKind::NotUsed)
    });
    Ok(found)
}

// ---------------------------------------------------------------------------
// The options of an element (9.2, 10.1)
// ---------------------------------------------------------------------------

fn table_row(info: &OptionInfo) -> Table1Row {
    Table1Row {
        option: info.id.clone(),
        application_text: info.application_text.clone(),
        relay_type_text: info.relay_type_text.clone(),
        bus_voltage_text: info.bus_voltage_text.clone(),
        setting_criteria_text: info.setting_criteria_text.clone(),
    }
}

fn blank_option(rows: &Rows, elected: bool) -> OptionResult {
    OptionResult {
        option: rows.id.clone(),
        rows: std::iter::once(&rows.first)
            .chain(&rows.second)
            .map(table_row)
            .collect(),
        precision_rank: rows.first.precision_rank,
        availability: Availability::Available,
        availability_reason: String::new(),
        missing: Vec::new(),
        elected,
        governing: false,
        entered_criterion: false,
        least_restrictive: false,
        configurations: Vec::new(),
        governing_configuration_id: None,
        voltage: None,
        load: None,
        steps: Vec::new(),
        limit: None,
        compared_setting: None,
        pass: None,
        margin_percent: None,
        restraint: None,
        characteristic: None,
        basis: Vec::new(),
        notes: Vec::new(),
    }
}

/// The reason of a lack, for a reader.
pub(super) fn reason_of(lack: &Lack) -> String {
    let mut sentences: Vec<String> = Vec::new();
    sentences.extend(lack.not_available.iter().cloned());
    sentences.extend(lack.missing.iter().map(|input| input.description.clone()));
    sentences.extend(lack.invalid.iter().cloned());
    sentences.dedup();
    sentences.join(" ")
}

/// The availability that a lack gives an option (architecture 10.1). A
/// reason of the arrangement stands alone, because nothing else is then
/// examined. Otherwise an input that is not entered comes first, then an
/// input that cannot be used, then a voltage equation without a solution.
pub(super) fn availability_of(lack: &Lack) -> Availability {
    if !lack.missing.is_empty() {
        Availability::MissingInputs
    } else if !lack.invalid.is_empty() {
        Availability::InvalidInputs
    } else if !lack.not_available.is_empty() {
        Availability::NotAvailable
    } else {
        Availability::Available
    }
}

/// What an option shows for one configuration (architecture 10.1): the
/// units behind in service, and the numbers where it was calculated;
/// otherwise `calculated = false` with the reason.
fn outcome(
    ask: &Ask,
    configuration: &ElementConfiguration,
    found: &Result<Point, Lack>,
) -> ConfigurationOutcome {
    let behind = units_in_service(ask, configuration);
    let blank = ConfigurationOutcome {
        configuration_id: configuration.summary.id.clone(),
        configuration_name: configuration.summary.name.clone(),
        in_service_behind: behind.iter().map(|unit| ask.net.id(*unit)).collect(),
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
        note: String::new(),
    };
    match found {
        Ok(point) => ConfigurationOutcome {
            in_service_through_transformer: point.through.clone(),
            transformer_flows: point.flows.clone(),
            load: point.detail.load.clone(),
            voltage_kv: point.voltage_kv.map(|value| quantity(value, Unit::Kv)),
            voltage_pu: point.voltage_pu.map(|value| quantity(value, Unit::PerUnit)),
            limit: (point.detail.limit.as_ref()).and_then(|limit| limit.primary.clone()),
            calculated: true,
            ..blank
        },
        Err(lack) => ConfigurationOutcome {
            note: reason_of(lack),
            ..blank
        },
    }
}

/// One option of the element (architecture 10.1): calculated for every
/// configuration, or once, or not at all with the reason.
fn option_limits(
    work: &mut Work,
    rows: &Rows,
    blocked: &Lack,
    measured: &Measured,
    only_named: bool,
) -> OptionLimits {
    let ask = work.ask;
    let named_by_override = ask.read.applied && ask.read.option.as_deref() == Some(rows.named());
    let mut result = blank_option(rows, named_by_override);
    let mut details: Vec<Detail> = Vec::new();
    let entered = (ask.element.element_override.as_ref()).filter(|_| named_by_override);
    let kind = limit_kind(&ask.tables.families, rows);

    let mut lack = blocked.clone();
    let mut examined = lack.is_empty();
    if lack.is_empty() && only_named && !named_by_override {
        examined = false;
        lack = Lack::not_available(format!(
            "Element {}: {} Option {} only; the tool forms no value of its own for another option.",
            work.name,
            if ask.read.self_contained {
                "the override enters every value of the limit, for"
            } else {
                "the arrangement is not supported, and the override supplies what was left open for"
            },
            ask.read.option.as_deref().unwrap_or_default()
        ));
    }
    if lack.is_empty() {
        let load_entered = entered.is_some_and(|entered| entered.load.is_some());
        let voltage_entered = entered.is_some_and(|entered| entered.voltage_kv.is_some());
        let per_configuration_voltage = !voltage_entered
            && matches!(
                rows.first.voltage_kind,
                VoltageKind::CalculatedTwoWinding
                    | VoltageKind::CalculatedThreeWinding
                    | VoltageKind::Simulated
            );
        // Options 3 and 6 use no generation; Option 5b reads the
        // capability of the resources in service (section 14).
        let uses_generation = !load_entered && !matches!(rows.named(), "3" | "6");
        let single = match rows.named() {
            "13a" => Some(uat_rated(work, rows, entered)),
            "13b" => Some(uat_measured(work, rows, measured)),
            _ if uses_generation && ask.units.is_empty() => Some(Err(work.override_missing(
                "elementOverride.unitsBehind",
                "The generating units of the criterion",
                "no generating unit is behind the element; the units of the criterion are entered with the override.",
            ))),
            _ if !uses_generation
                && !per_configuration_voltage
                && (load_entered || voltage_entered || ask.units.is_empty()) =>
            {
                Some(once(work, rows, kind, entered))
            }
            _ if !ask.operated.configurations.is_empty() => None,
            _ if ask.units.is_empty() => Some(Err(work.voltage_missing(
                "no unit is in effect, so the tool forms no configuration and derives no voltage for the option.",
            ))),
            _ if ask.operated.above_bound => Some(Err(Lack {
                missing: ask.operated.missing.clone(),
                ..Lack::default()
            })),
            _ => Some(Err(Lack::invalid(format!(
                "Element {}: no operating configuration is formed for it ({}).",
                work.name,
                (ask.operated.diagnostics.iter())
                    .filter(|diagnostic| diagnostic.severity == Severity::Error)
                    .map(|diagnostic| diagnostic.code.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )))),
        };
        match single {
            Some(Ok(found)) => {
                result.entered_criterion = load_entered && rows.uses_criterion();
                result.voltage = found.detail.voltage.clone();
                result.load = found.detail.load.clone();
                result.steps = found.detail.steps.clone();
                result.limit = found.detail.limit.clone();
                details.push(found.detail);
            }
            Some(Err(other)) => lack = other,
            None => {
                result.entered_criterion = load_entered && rows.uses_criterion();
                for configuration in &ask.operated.configurations {
                    let found = in_configuration(work, rows, kind, configuration, entered);
                    result
                        .configurations
                        .push(outcome(&ask, configuration, &found));
                    match found {
                        Ok(mut found) => {
                            found.detail.configuration_id = configuration.summary.id.clone();
                            details.push(found.detail);
                        }
                        Err(other) => lack.add(&other),
                    }
                }
            }
        }
    }
    // A voltage that the override enters is that of the option it names
    // (architecture 8.8): an option it does not name is not asked for the
    // field again.
    if ask.read.applied && ask.read.voltage && !named_by_override {
        let asked = lack.missing.len();
        (lack.missing).retain(|input| input.at.path != "elementOverride.voltageKv");
        if lack.missing.len() < asked {
            lack.add(&Lack::not_available(format!(
                "Element {}: the voltage entered with the override is that of Option {} only, and the tool derives none for this option.",
                work.name,
                ask.read.option.as_deref().unwrap_or_default()
            )));
        }
    }
    if !lack.is_empty() {
        // An option is available only when every configuration could be
        // calculated; no number of it is shown otherwise.
        result.voltage = None;
        result.load = None;
        result.steps = Vec::new();
        result.limit = None;
        result.entered_criterion = false;
    }
    result.availability = availability_of(&lack);
    result.availability_reason = reason_of(&lack);
    result.missing = lack.missing.clone();
    OptionLimits {
        result,
        details,
        kind: kind.unwrap_or(LimitKind::CharacteristicClearance),
        lack,
        examined,
    }
}

/// The options of the cell of the element (architecture 9.2), and with
/// them an option that an override elects outside the cell (10.1): a pair
/// of a hybrid application is found by its synchronous option.
fn cell_of(ask: &Ask) -> Vec<String> {
    let Some(application) = ask.application else {
        return Vec::new();
    };
    let mut cell = determination::cell(application, ask.function);
    let elected = (ask.read.option.as_deref()).filter(|_| ask.read.applied);
    if let Some(elected) = elected {
        if !cell
            .iter()
            .any(|option| determination::named(option) == elected)
        {
            let outside = (catalog::derived_cells().into_iter())
                .filter(|other| other.application == application)
                .flat_map(|other| other.options)
                .find(|option| determination::named(option) == elected);
            cell.push(outside.unwrap_or_else(|| elected.to_string()));
        }
    }
    cell
}

/// The generation in effect (architecture 5.6 and 17.1), as a record: the
/// values as entered, and the numbers formed from them by the functions
/// of section 4.1 that the calculation uses. Where one of them refuses an
/// entry the record holds no number, and the sum it enters holds none.
/// What they raise is raised where an option reads the value, not here.
fn generation_of(ask: &Ask) -> Option<GenerationBehind> {
    let net = ask.net;
    let specs = &ask.tables.specs;
    if ask.units.is_empty() {
        return None;
    }
    let optional = |value: Option<f64>, unit: Unit| value.map(|value| quantity(value, unit));
    let mut unheard: Vec<Diagnostic> = Vec::new();
    let mut behind = GenerationBehind {
        generation_type: GenerationType::Synchronous,
        synchronous: Vec::new(),
        asynchronous: Vec::new(),
        reactive_devices: Vec::new(),
        reactive_devices_included: false,
        sync_mw: None,
        sync_nameplate_mw: None,
        async_mva: None,
        reactive_device_mvar: None,
    };
    let (mut sync_mw, mut sync_nameplate, mut async_mva) = (Some(0.0), Some(0.0), Some(0.0));
    let add = |sum: &mut Option<f64>, value: Option<f64>| {
        *sum = match (*sum, value) {
            (Some(sum), Some(value)) => Some(sum + value),
            _ => None,
        };
    };
    for unit in ask.units {
        let reference = net.node_ref(*unit);
        match net.node(*unit).map(|node| &node.component) {
            Some(Component::SyncGenerator(generator)) => {
                let basis = real_power_basis(net, specs, *unit, &mut unheard).ok();
                let nameplate = (nameplate_mw(net, specs, *unit, &mut unheard).ok())
                    .map(|nameplate| nameplate.mw);
                add(&mut sync_mw, basis);
                add(&mut sync_nameplate, nameplate);
                behind.synchronous.push(SyncUnitSummary {
                    node_id: reference.id,
                    name: reference.name,
                    nameplate_mva: optional(generator.nameplate_mva, Unit::Mva),
                    rated_pf: optional(generator.rated_pf, Unit::Dimensionless),
                    rated_kv: optional(generator.rated_kv, Unit::Kv),
                    reported_mw: optional(generator.gross_mw_reported, Unit::Mw),
                    elected_mw: optional(generator.elected_mw, Unit::Mw),
                    mw_basis: optional(basis, Unit::Mw),
                    nameplate_mw: optional(nameplate, Unit::Mw),
                    capability_reference: generator.capability_reference.clone(),
                    capability_date: generator.capability_date.clone(),
                    has_simulation: generator.field_forcing.is_some(),
                });
            }
            Some(Component::AsyncResource(resource)) => {
                let power = resource_power(net, specs, *unit, &mut unheard).ok();
                let nameplate = power.map(|power| power.nameplate_mva);
                let basis = power.map(|power| power.mva);
                add(&mut async_mva, basis);
                behind.asynchronous.push(AsyncUnitSummary {
                    node_id: reference.id,
                    name: reference.name,
                    unit_mva: optional(resource.unit_mva, Unit::Mva),
                    unit_count: resource.unit_count,
                    rated_pf: optional(resource.rated_pf, Unit::Dimensionless),
                    rated_kv: optional(resource.rated_kv, Unit::Kv),
                    nameplate_mva: optional(nameplate, Unit::Mva),
                    reported_mva: optional(resource.reported_mva, Unit::Mva),
                    mva_basis: optional(basis, Unit::Mva),
                    capability_reference: resource.capability_reference.clone(),
                    capability_date: resource.capability_date.clone(),
                    has_capability_curve: resource.capability_curve.is_some(),
                });
            }
            _ => {}
        }
    }
    let devices: &[usize] = if ask.lifted_without_split {
        &[]
    } else {
        &ask.found.reactive_devices
    };
    let mut devices_mvar = Some(0.0);
    for device in devices {
        if let Some(Component::ReactiveDevice(reactive)) = net.node(*device).map(|n| &n.component) {
            let reference = net.node_ref(*device);
            add(
                &mut devices_mvar,
                device_mvar(net, specs, *device, &mut unheard).ok(),
            );
            behind.reactive_devices.push(ReactiveSummary {
                node_id: reference.id,
                name: reference.name,
                kind: reactive.kind,
                rated_mvar: optional(reactive.rated_mvar, Unit::Mvar),
            });
        }
    }
    behind.generation_type = match (
        behind.synchronous.is_empty(),
        behind.asynchronous.is_empty(),
    ) {
        (false, true) => GenerationType::Synchronous,
        (true, false) => GenerationType::Asynchronous,
        _ => GenerationType::Hybrid,
    };
    // Architecture 5.6, item 3.
    behind.reactive_devices_included = !behind.reactive_devices.is_empty()
        && (!behind.asynchronous.is_empty()
            || net.project.study.reactive_with_synchronous
                == Some(ReactiveWithSynchronous::AddAt130Percent));
    if !behind.synchronous.is_empty() {
        behind.sync_mw = optional(sync_mw, Unit::Mw);
        behind.sync_nameplate_mw = optional(sync_nameplate, Unit::Mw);
    }
    if !behind.asynchronous.is_empty() {
        behind.async_mva = optional(async_mva, Unit::Mva);
    }
    if !behind.reactive_devices.is_empty() {
        behind.reactive_device_mvar = optional(devices_mvar, Unit::Mvar);
    }
    Some(behind)
}

/// Every missing input of the options of an element once, with the
/// options that need it and whether the element has no verdict without it
/// (architecture 10.3, `MissingInput.required`). An input is required
/// when the option that the override or the election names needs it.
/// Where none is named and no option of the element is available, when an
/// option of the lowest precision rank of the element needs it. The list
/// is written back to the options.
pub(super) fn needed_and_required(
    options: &mut [OptionResult],
    required_everywhere: bool,
) -> Vec<MissingInput> {
    let mut missing: Vec<MissingInput> = Vec::new();
    for option in options.iter() {
        for input in &option.missing {
            match missing.iter_mut().find(|other| other.at == input.at) {
                Some(other) => other.needed_by.push(option.option.clone()),
                None => missing.push(MissingInput {
                    needed_by: vec![option.option.clone()],
                    ..input.clone()
                }),
            }
        }
    }
    let elected: Option<&str> = (options.iter())
        .find(|option| option.elected)
        .map(|option| option.option.as_str());
    let none_available =
        (options.iter()).all(|option| option.availability != Availability::Available);
    let lowest_rank = options.iter().map(|option| option.precision_rank).min();
    let asks_least: Vec<&str> = (options.iter())
        .filter(|option| Some(option.precision_rank) == lowest_rank)
        .map(|option| option.option.as_str())
        .collect();
    for input in &mut missing {
        let needs = |ids: &[&str]| (input.needed_by.iter()).any(|id| ids.contains(&id.as_str()));
        input.required = required_everywhere
            || match elected {
                Some(elected) => needs(&[elected]),
                None => none_available && needs(&asks_least),
            };
    }
    for option in options.iter_mut() {
        for input in &mut option.missing {
            if let Some(whole) = missing.iter().find(|other| other.at == input.at) {
                input.needed_by = whole.needed_by.clone();
                input.required = whole.required;
            }
        }
    }
    missing
}

/// The options of one element with their limits (architecture 8, 9 and
/// 10.1).
///
/// `reasons` holds the "not supported" reasons the diagram alone shows
/// (section 16.3). The reason `parallel-gsu` is put into it here, where
/// the in-service ratios of the transformers of `G` are formed, and the
/// reason `shared-uat-feeder` is lifted here under Option 13b, where the
/// measurements are examined. While a reason is not lifted every option
/// is `notAvailable` and none is calculated.
pub(crate) fn limits(ask: &Ask, reasons: &mut Vec<NotSupportedReason>) -> ElementLimits {
    let net = ask.net;
    let name = name_or_id(&ask.element.label, &ask.element.id).to_string();
    let mut work = Work {
        ask: *ask,
        name,
        raised: Vec::new(),
        parallel: Parallel::One,
        chain: None,
        generator_nominal: None,
        line_nominal: None,
        impedance: None,
        stray: None,
    };
    let cell = cell_of(ask);
    let rows: Vec<Rows> = (cell.iter())
        .filter_map(|id| Rows::of(&ask.tables.options, id))
        .collect();
    let self_contained = ask.read.applied && ask.read.self_contained;
    let names_option = ask.read.applied && ask.read.option.is_some();

    // Option 13b lifts `shared-uat-feeder` where every UAT of the element
    // has a usable measurement (architecture 9.4 and 16.3).
    let measured = measurements(ask);
    let all_usable = !measured.uses.is_empty() && measured.current.is_ok();
    if names_option && ask.read.option.as_deref() == Some("13b") && all_usable {
        for reason in reasons.iter_mut() {
            if reason.code == NotSupportedCode::SharedUatFeeder {
                reason.lifted = true;
            }
        }
    }

    // Several GSU transformers serve the zone (section 6, rule 5; 8.5).
    let mut blocked = Lack::default();
    let mut required_everywhere = false;
    if ask.class == Some(LocationClass::GeneratorSide)
        && !ask.lifted_without_split
        && !self_contained
        && !rows.is_empty()
    {
        work.parallel = parallel_ratios(
            net,
            &ask.tables.specs,
            ask.found,
            &ask.calculation.gsus,
            &mut work.raised,
        );
        match &work.parallel {
            Parallel::Different => {
                let related = (ask.calculation.gsus.iter())
                    .map(|gsu| net.id(*gsu))
                    .collect();
                let lifted = names_option && ask.read.voltage;
                not_supported::place(
                    reasons,
                    not_supported::raised_later(NotSupportedCode::ParallelGsu, related, lifted),
                );
            }
            Parallel::NotFormed(lack) => {
                blocked = lack.clone();
                required_everywhere = true;
            }
            Parallel::One | Parallel::Equal { .. } => {}
        }
    }
    let standing: Vec<&str> = (reasons.iter())
        .filter(|reason| !reason.lifted)
        .map(|reason| reason.code.as_str())
        .collect();
    if !standing.is_empty() {
        blocked = Lack::not_available(format!(
            "Element {}: the arrangement is not supported ({}); no option is calculated.",
            work.name,
            standing.join(", ")
        ));
        required_everywhere = false;
    }
    // A reason lifted by an override that names an option: the override
    // supplies what was left open for that option, and for no other. A
    // self-contained override names its option in the same way: nothing
    // of the topology is used (architecture 10.1, item 4, and 16.4).
    let only_named =
        names_option && (ask.read.self_contained || reasons.iter().any(|reason| reason.lifted));

    let mut options: Vec<OptionLimits> = Vec::new();
    for rows in &rows {
        options.push(option_limits(
            &mut work, rows, &blocked, &measured, only_named,
        ));
    }

    let mut results: Vec<OptionResult> =
        options.iter().map(|option| option.result.clone()).collect();
    let missing = needed_and_required(&mut results, required_everywhere);
    for (option, result) in options.iter_mut().zip(results) {
        option.result = result;
    }

    let nominal = [work.generator_nominal.take(), work.line_nominal.take()]
        .into_iter()
        .flatten()
        .find_map(Result::ok);
    ElementLimits {
        options,
        generation: generation_of(ask),
        uats: measured.uses,
        diagnostics: work.raised,
        missing,
        required_everywhere,
        nominal,
        chain: work.chain.flatten(),
        impedance: work.impedance.and_then(|(_, impedance)| impedance.ok()),
    }
}
