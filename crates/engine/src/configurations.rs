//! The operating configurations of the plant (architecture 7), formed from
//! the project alone.
//!
//! [`generate`] reads the generating units, the dependences and the changes
//! of the project and forms the groups, their states and the Real Power of
//! every synchronous unit in every state (items 1 to 6, 13 and 16).
//! [`element_configurations`] forms, from that list and from the units of
//! one element, the configurations the element is evaluated in (items 7 to
//! 9 and 14). Both are total and pure: a project that loads gives a list,
//! and nothing panics.
//!
//! Nothing here needs the derivation. Which units lie behind an element
//! and which are relevant to it is found by the calculation, which this
//! build does not hold: it will call [`element_configurations`] with them,
//! read [`UnitPower::real_power`] for every load and every flow, and place
//! the diagnostics that concern elements on those elements. Until then
//! `evaluate` lists every diagnostic of this module in
//! `Evaluation.diagnostics`, because no element result exists to carry one.

use std::collections::{BTreeMap, BTreeSet};

use crate::basis_record::name_or_id;
use crate::catalog::{DiagnosticCode, MAX_COMBINATIONS, MAX_GROUP_UNITS};
use crate::model::{Component, ConfigurationChange, Project, UnitDependence};
use crate::result::{
    ConfigurationBasis, ConfigurationGroup, ConfigurationRef, ConfigurationState,
    ConfigurationSummary, DependenceSummary, Diagnostic, InputRef, NodeRef, Quantity, RefTarget,
    Severity, StateRealPower, Unit,
};

/// The entry of a dependence, as the page "Operating configurations" words
/// it (architecture 7, item 2).
const ENTRY: &str = "runs only when at least one of these units is in service";

/// The name of the asynchronous resources of a project with two or more
/// resource symbols (architecture 7, item 4).
const RESOURCES: &str = "Asynchronous resources";

// ---------------------------------------------------------------------------
// The list of the project
// ---------------------------------------------------------------------------

/// The operating configurations of a project: the dependences in effect and
/// every group with its states (architecture 7, items 2 to 6).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Generated {
    /// `unit-dependence-invalid` stands (item 2): nothing is generated, and
    /// `dependences`, `units` and `groups` are empty.
    pub invalid: bool,
    /// The dependences in effect, in file order.
    pub dependences: Vec<DependenceSummary>,
    /// Every generating unit of the project, in file order.
    pub units: Vec<NodeRef>,
    /// The groups in the order of item 3, each with its states in the order
    /// of item 4.
    pub groups: Vec<Group>,
    /// In the order raised: `unit-dependence-invalid`, alone; or
    /// `configuration-entry-not-applied` and `value-out-of-range` at an
    /// entered Real Power, entry by entry. `unit-never-in-service` is
    /// formed by [`Generated::never_in_service`].
    pub diagnostics: Vec<Diagnostic>,
}

/// A group of units (architecture 7, item 3).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Group {
    /// The units of the group, in file order.
    pub units: Vec<NodeRef>,
    pub states: Vec<State>,
}

/// One state of a group (architecture 7, items 4 to 6).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct State {
    /// The state as the result holds it (item 16).
    pub summary: ConfigurationState,
    /// One entry for every synchronous unit in service, in file order: the
    /// order of `summary.real_power`.
    pub real_power: Vec<UnitPower>,
}

/// What is known of the Real Power of a synchronous unit in service in one
/// state (architecture 7, item 6).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnitPower {
    pub unit: NodeRef,
    /// The Real Power basis `MW_b` of the unit (architecture 4.1, item 2).
    /// `None` while it is not entered.
    pub basis_mw: Option<f64>,
    /// The applied item of `realPower` of the entry of the state that names
    /// the unit.
    pub entered: Option<EnteredPower>,
}

/// An applied item `operatingConfigurations.changes[change].realPower[item]`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EnteredPower {
    /// MW, as entered.
    pub mw: f64,
    /// As entered.
    pub reference: String,
    pub change: usize,
    pub item: usize,
}

/// The Real Power of a unit in a state as a calculation reads it, or why it
/// cannot be used (architecture 7, item 6).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RealPower {
    /// `MW_c`: the value the user entered, otherwise `MW_b`.
    Mw(f64),
    /// `MW_b` of the unit is not entered. The missing input at the Real
    /// Power of the unit stands; an entry for the state is not read and
    /// opens no option.
    BasisNotEntered,
    /// The entered value is outside its range (`value-out-of-range` at
    /// `mw`): every option that reads it is `invalidInputs`. `MW_b` is not
    /// put in its place.
    OutOfRange { change: usize, item: usize },
    /// The entered value has no reference: every option that reads it is
    /// `missingInputs`, with the missing input at `reference`.
    ReferenceMissing { change: usize, item: usize },
}

impl UnitPower {
    /// The Real Power of the unit in the state, or why it cannot be used.
    pub(crate) fn real_power(&self) -> RealPower {
        let Some(basis) = self.basis_mw else {
            return RealPower::BasisNotEntered;
        };
        let Some(entered) = &self.entered else {
            return RealPower::Mw(basis);
        };
        let (change, item) = (entered.change, entered.item);
        // Above 0 and not above the Real Power basis of the unit.
        if !(entered.mw > 0.0 && entered.mw <= basis) {
            RealPower::OutOfRange { change, item }
        } else if entered.reference.trim().is_empty() {
            RealPower::ReferenceMissing { change, item }
        } else {
            RealPower::Mw(entered.mw)
        }
    }

    /// Whether the unit stands at its Real Power basis in the state: no
    /// entered value is read for it, or the value that is used equals the
    /// basis (item 14).
    fn at_basis(&self) -> bool {
        match (self.basis_mw, &self.entered) {
            (Some(basis), Some(_)) => self.real_power() == RealPower::Mw(basis),
            _ => true,
        }
    }

    /// The record of the result (item 16). The value is `None` where none
    /// can be used: `MW_b` is not entered, or the entered value is outside
    /// its range.
    fn summary(&self) -> StateRealPower {
        let mw = match (self.real_power(), &self.entered) {
            (RealPower::Mw(mw), _) => Some(mw),
            (RealPower::ReferenceMissing { .. }, Some(entered)) => Some(entered.mw),
            _ => None,
        };
        StateRealPower {
            unit: self.unit.clone(),
            mw: mw.map(mw_quantity),
            entered: self.entered.is_some(),
            reference: (self.entered.as_ref())
                .map(|entered| entered.reference.clone())
                .unwrap_or_default(),
        }
    }
}

impl Generated {
    /// The list as `Evaluation.configurations` holds it (item 16).
    pub(crate) fn basis(&self) -> ConfigurationBasis {
        ConfigurationBasis {
            dependences: self.dependences.clone(),
            groups: (self.groups.iter())
                .map(|group| ConfigurationGroup {
                    units: group.units.clone(),
                    states: (group.states.iter())
                        .map(|state| state.summary.clone())
                        .collect(),
                })
                .collect(),
        }
    }

    /// The states that the id of a combination names (item 8: the ids of
    /// its states with units in service, joined by `+` in the order of the
    /// groups), each as the position of its group and of the state in it.
    /// `None` where the id names no combination that is generated. The id
    /// is compared as a text and is not taken apart at its `+`: an id of a
    /// unit may hold one.
    pub(crate) fn combination(&self, id: &str) -> Option<Vec<(usize, usize)>> {
        // Every length of `id` that the states of the groups so far can
        // spell, each with the states that spell it.
        let mut spelled: Vec<(usize, Vec<(usize, usize)>)> = vec![(0, Vec::new())];
        for (group_index, group) in self.groups.iter().enumerate() {
            let mut next = spelled.clone();
            for (end, states) in &spelled {
                let Some(rest) = id.get(*end..) else {
                    continue;
                };
                let rest = if *end == 0 {
                    Some(rest)
                } else {
                    rest.strip_prefix('+')
                };
                let Some(rest) = rest else {
                    continue;
                };
                for (state_index, state) in group.states.iter().enumerate() {
                    let own = state.summary.id.as_str();
                    if state.summary.in_service.is_empty()
                        || own.is_empty()
                        || !rest.starts_with(own)
                    {
                        continue;
                    }
                    let reached = id.len() - rest.len() + own.len();
                    if !next.iter().any(|(other, _)| *other == reached) {
                        let mut with = states.clone();
                        with.push((group_index, state_index));
                        next.push((reached, with));
                    }
                }
            }
            spelled = next;
        }
        (spelled.into_iter())
            .find(|(end, states)| *end == id.len() && !states.is_empty())
            .map(|(_, states)| states)
    }

    /// The units that are in service in no evaluated state of their group,
    /// in file order (item 13). Formed from the states alone.
    pub(crate) fn never_in_service(&self) -> Vec<&NodeRef> {
        let in_service = |unit: &NodeRef| {
            self.groups.iter().any(|group| {
                group
                    .states
                    .iter()
                    .any(|state| state.summary.evaluated && state.summary.in_service.contains(unit))
            })
        };
        (self.units.iter())
            .filter(|unit| !in_service(unit))
            .collect()
    }
}

/// `unit-never-in-service` for one unit of [`Generated::never_in_service`]
/// (item 13). The calculation lists it on every element that has the unit
/// behind it, and once in `Evaluation.diagnostics` when no element has.
pub(crate) fn unit_never_in_service(unit: &NodeRef) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        code: DiagnosticCode::UnitNeverInService,
        message: format!(
            "{} is in service in none of the operating configurations that are evaluated: every state of its group that has it in service is de-selected.",
            unit.name
        ),
        at: Some(InputRef {
            target: RefTarget::Node,
            node_id: Some(unit.id.clone()),
            ..InputRef::default()
        }),
        related: Vec::new(),
    }
}

/// `value` with `decimals` decimals, rounded half away from zero
/// (architecture 17.4). What is rounded is the shortest decimal number
/// that reads back as `value`, for an entered value the number as the user
/// entered it: 1.005 is "1.01", although the binary number that stands for
/// it lies below the half. A rounded zero has no sign.
pub(crate) fn rounded(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return format!("{value:.decimals$}");
    }
    // `to_string` writes the shortest decimal form, without an exponent.
    let shortest = value.abs().to_string();
    let (whole, fraction) = shortest.split_once('.').unwrap_or((&shortest, ""));
    let kept = (fraction.bytes().chain(std::iter::repeat(b'0'))).take(decimals);
    let mut digits: Vec<u8> = whole
        .bytes()
        .chain(kept)
        .map(|digit| digit - b'0')
        .collect();
    if (fraction.as_bytes().get(decimals)).is_some_and(|next| *next >= b'5') {
        // One more at the last place, carried as far as it goes.
        let mut place = digits.len();
        loop {
            if place == 0 {
                digits.insert(0, 1);
                break;
            }
            place -= 1;
            if digits[place] < 9 {
                digits[place] += 1;
                break;
            }
            digits[place] = 0;
        }
    }
    let negative = value < 0.0 && digits.iter().any(|digit| *digit != 0);
    let sign = if negative { "-" } else { "" };
    let text: String = (digits.iter())
        .map(|digit| char::from(b'0' + digit))
        .collect();
    let (whole, fraction) = text.split_at(text.len() - decimals);
    if decimals == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    }
}

/// A displayed number (architecture 17.4, table of the units): the raw
/// value, its unit and the text that is printed, with the decimals of the
/// unit, rounded half away from zero, and the unit text after a space. This
/// is the one place where a `Quantity` of the calculation is formed. A
/// margin or a clearance, a percentage printed with its sign and one
/// decimal, is not formed here.
pub(crate) fn quantity(value: f64, unit: Unit) -> Quantity {
    quantity_more(value, unit, 0)
}

/// A displayed number with `more` decimals than its unit has (architecture
/// 17.4: a setting and its limit that would print the same text although
/// their values differ).
fn quantity_more(value: f64, unit: Unit, more: usize) -> Quantity {
    let magnitude = value.abs();
    let (decimals, unit_text) = match unit {
        Unit::Kv => (3, "kV"),
        Unit::VSecondaryLineToLine => (2, "V sec L-L"),
        Unit::VSecondaryLineToNeutral => (2, "V sec L-N"),
        Unit::APrimary if magnitude < 10_000.0 => (1, "A"),
        Unit::APrimary => (0, "A"),
        Unit::ASecondary => (3, "A sec"),
        Unit::OhmPrimary => (4, "ohm pri"),
        Unit::OhmSecondary => (3, "ohm sec"),
        Unit::Mva => (2, "MVA"),
        Unit::Mw => (2, "MW"),
        Unit::Mvar => (2, "Mvar"),
        Unit::PerUnit => (5, "pu"),
        Unit::Percent => (2, "%"),
        Unit::Degree => (2, "deg"),
        Unit::Second if magnitude < 10.0 => (3, "s"),
        Unit::Second => (1, "s"),
        Unit::Dimensionless => (4, ""),
    };
    let number = rounded(value, decimals + more);
    Quantity {
        value,
        unit,
        text: if unit_text.is_empty() {
            number
        } else {
            format!("{number} {unit_text}")
        },
    }
}

/// A setting and its limit as they are printed side by side (architecture
/// 17.4): where the two would print the same text although their values
/// differ, both are printed with more decimals, one at a time up to nine,
/// until the texts differ. Values that are equal by the rule of section
/// 10.2 print alike.
pub(crate) fn told_apart(setting: &Quantity, limit: &Quantity) -> (Quantity, Quantity) {
    let texts = |more: usize| {
        (
            quantity_more(setting.value, setting.unit, more),
            quantity_more(limit.value, limit.unit, more),
        )
    };
    let equal = crate::calc::compare::standing(setting.value, limit.value)
        == crate::calc::compare::Standing::Equal;
    (0..9)
        .map(texts)
        .find(|(one, other)| one.text != other.text || equal || setting.unit != limit.unit)
        .unwrap_or_else(|| texts(9))
}

/// A margin or a clearance (architecture 10.2 and 17.4): percent with one
/// decimal, always with its sign. The sign is that of the value, also
/// where the number rounds to zero: `+0.0 %` lies on the side that meets
/// the option and `-0.0 %` on the other. A margin of exactly zero, a
/// setting equal to its limit, is `0.0 %`.
pub(crate) fn margin_quantity(value: f64) -> Quantity {
    let number = rounded(value.abs(), 1);
    let sign = if value > 0.0 {
        "+"
    } else if value < 0.0 {
        "-"
    } else {
        ""
    };
    Quantity {
        value,
        unit: Unit::Percent,
        text: format!("{sign}{number} %"),
    }
}

/// A Real Power as it is printed (architecture 17.4).
pub(crate) fn mw_quantity(value: f64) -> Quantity {
    quantity(value, Unit::Mw)
}

/// The texts of an entered Real Power and of the bound it is held against,
/// for one message (architecture 17.4): with two decimals, and where the
/// two texts would be the same although the values differ, with more
/// decimals, one at a time up to nine, until the texts differ.
fn mw_told_apart(entered: f64, bound: f64) -> (String, String) {
    let texts = |decimals: usize| {
        (
            format!("{} MW", rounded(entered, decimals)),
            format!("{} MW", rounded(bound, decimals)),
        )
    };
    (2..9)
        .map(texts)
        .find(|(one, other)| one != other || entered == bound)
        .unwrap_or_else(|| texts(9))
}

/// A generating unit of the project (architecture 4.1, item 1).
struct GeneratingUnit<'a> {
    id: &'a str,
    /// The name of the node, or its id where no name is entered.
    name: &'a str,
    synchronous: bool,
    /// `MW_b` of a synchronous unit: `electedMw` when entered, otherwise
    /// `grossMwReported` (architecture 4.1, item 2).
    basis_mw: Option<f64>,
}

impl GeneratingUnit<'_> {
    fn node_ref(&self) -> NodeRef {
        NodeRef {
            id: self.id.to_string(),
            name: self.name.to_string(),
        }
    }
}

/// The generating units of the project, in file order. Of two symbols with
/// one id (`duplicate-id`) the first is the unit, so that no two states
/// carry one id.
fn generating_units(project: &Project) -> Vec<GeneratingUnit<'_>> {
    let mut units: Vec<GeneratingUnit> = Vec::new();
    for node in &project.nodes {
        let (synchronous, basis_mw) = match &node.component {
            Component::SyncGenerator(unit) => (true, unit.elected_mw.or(unit.gross_mw_reported)),
            Component::AsyncResource(_) => (false, None),
            _ => continue,
        };
        if units.iter().all(|unit| unit.id != node.id) {
            units.push(GeneratingUnit {
                id: &node.id,
                name: name_or_id(&node.name, &node.id),
                synchronous,
                basis_mw,
            });
        }
    }
    units
}

fn at_project(path: String) -> Option<InputRef> {
    Some(InputRef {
        target: RefTarget::Project,
        path,
        ..InputRef::default()
    })
}

/// The group of every unit, named by the position of its first unit: units
/// joined by a pair, directly or through others, are one group.
fn join(count: usize, pairs: impl Iterator<Item = (usize, usize)>) -> Vec<usize> {
    let mut group: Vec<usize> = (0..count).collect();
    for (one, other) in pairs {
        let (from, to) = (group[one].max(group[other]), group[one].min(group[other]));
        for label in group.iter_mut().filter(|label| **label == from) {
            *label = to;
        }
    }
    group
}

/// The dependences in effect (architecture 7, item 2), in file order: the
/// position of the unit and the positions of the units it names, each once
/// and in the order entered. `Err` holds `unit-dependence-invalid`, once for
/// each case of the table of item 2, while one stands.
fn read_dependences(
    stored: &[UnitDependence],
    units: &[GeneratingUnit],
) -> Result<Vec<(usize, Vec<usize>)>, Vec<Diagnostic>> {
    let synchronous = |id: &str| (units.iter()).position(|unit| unit.synchronous && unit.id == id);
    let invalid = |message: String, path: String, related: Vec<InputRef>| Diagnostic {
        severity: Severity::Error,
        code: DiagnosticCode::UnitDependenceInvalid,
        message: format!("{message} No operating configuration is generated."),
        at: at_project(path),
        related,
    };
    let mut in_effect = Vec::new();
    let mut errors = Vec::new();
    // Which entry joins which two units, for the bound of a group.
    let mut joined: Vec<(usize, usize, usize)> = Vec::new();
    for (n, entry) in stored.iter().enumerate() {
        let path = format!("operatingConfigurations.dependences[{n}]");
        let unit = synchronous(&entry.unit);
        let of_unit = match unit {
            Some(unit) => units[unit].name.to_string(),
            None => format!("\"{}\"", entry.unit),
        };
        if unit.is_none() {
            errors.push(invalid(
                format!(
                    "An entry \"{ENTRY}\" is made for \"{}\", which is no synchronous generating unit of the project.",
                    entry.unit
                ),
                format!("{path}.unit"),
                Vec::new(),
            ));
        }
        let mut named = Vec::new();
        for (m, id) in entry.runs_only_with.iter().enumerate() {
            // An id listed twice counts once.
            if entry.runs_only_with[..m].contains(id) {
                continue;
            }
            let at = format!("{path}.runsOnlyWith[{m}]");
            match synchronous(id) {
                None => errors.push(invalid(
                    format!(
                        "The entry \"{ENTRY}\" of {of_unit} names \"{id}\", which is no synchronous generating unit of the project."
                    ),
                    at,
                    Vec::new(),
                )),
                Some(_) if *id == entry.unit => errors.push(invalid(
                    format!("The entry \"{ENTRY}\" of {of_unit} names the unit itself."),
                    at,
                    Vec::new(),
                )),
                Some(other) => {
                    named.push(other);
                    if let Some(unit) = unit {
                        joined.push((n, unit, other));
                    }
                }
            }
        }
        if (stored[..n].iter()).any(|earlier| earlier.unit == entry.unit) {
            errors.push(invalid(
                format!("A second entry \"{ENTRY}\" is made for {of_unit}."),
                path,
                Vec::new(),
            ));
        }
        if let (Some(unit), false) = (unit, named.is_empty()) {
            in_effect.push((unit, named));
        }
    }
    // More than the bound of units in one group, at the first entry of the
    // group in file order.
    let groups = join(
        units.len(),
        joined.iter().map(|(_, unit, other)| (*unit, *other)),
    );
    for first in 0..units.len() {
        let members: Vec<&GeneratingUnit> = (units.iter().zip(&groups))
            .filter(|(_, group)| **group == first)
            .map(|(unit, _)| unit)
            .collect();
        let entry = joined.iter().find(|(_, unit, _)| groups[*unit] == first);
        if let (true, Some((n, _, _))) = (members.len() > MAX_GROUP_UNITS, entry) {
            let names: Vec<&str> = members.iter().map(|unit| unit.name).collect();
            errors.push(invalid(
                format!(
                    "The entries \"{ENTRY}\" join {} units into one group ({}); a group holds at most {MAX_GROUP_UNITS}.",
                    members.len(),
                    names.join(", ")
                ),
                format!("operatingConfigurations.dependences[{n}]"),
                (members.iter())
                    .map(|unit| InputRef {
                        target: RefTarget::Node,
                        node_id: Some(unit.id.to_string()),
                        ..InputRef::default()
                    })
                    .collect(),
            ));
        }
    }
    if errors.is_empty() {
        Ok(in_effect)
    } else {
        Err(errors)
    }
}

/// The states of a group with a unit in service, in the order of item 4:
/// each the positions of its units in service, in file order. `needs` gives
/// the units a unit runs only with; empty for an independent unit.
fn states_in_service<'a>(
    members: &[usize],
    synchronous: bool,
    needs: &dyn Fn(usize) -> &'a [usize],
) -> Vec<Vec<usize>> {
    // The asynchronous resources are in service together (item 3).
    if !synchronous {
        return vec![members.to_vec()];
    }
    // A group of synchronous units holds at most `MAX_GROUP_UNITS` units.
    let mut states: Vec<(bool, usize, Vec<usize>)> = Vec::new();
    for set in 1u32..(1 << members.len().min(MAX_GROUP_UNITS)) {
        let in_service: Vec<usize> = (members.iter().enumerate())
            .filter(|(bit, _)| set & (1 << bit) != 0)
            .map(|(_, unit)| *unit)
            .collect();
        let allowed = in_service.iter().all(|unit| {
            let named = needs(*unit);
            named.is_empty() || named.iter().any(|other| in_service.contains(other))
        });
        if allowed {
            let dependent = in_service.iter().any(|unit| !needs(*unit).is_empty());
            states.push((dependent, in_service.len(), in_service));
        }
    }
    // Without a dependent unit first, fewer units first, then by the
    // positions of the units in the file.
    states.sort();
    states.into_iter().map(|(_, _, units)| units).collect()
}

/// The names of the states (architecture 7, item 4), told apart over the
/// project. `states[g]` holds the states of group `g`, each the positions
/// of its units in service; an empty one is the state out of service.
fn state_names(
    units: &[GeneratingUnit],
    dependent: &dyn Fn(usize) -> bool,
    groups: &[Vec<usize>],
    states: &[Vec<Vec<usize>>],
) -> Vec<Vec<String>> {
    let joined = |positions: &[usize]| -> String {
        let names: Vec<&str> = positions.iter().map(|unit| units[*unit].name).collect();
        names.join(" + ")
    };
    // The units in service without and with a dependence in effect.
    let split = |in_service: &[usize]| -> (Vec<usize>, Vec<usize>) {
        in_service.iter().partition(|unit| !dependent(**unit))
    };
    // How many states of the project have `n` units without and `m` units
    // with a dependence in service, both at least 1.
    let mut shapes: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for in_service in states.iter().flatten() {
        let (without, with) = split(in_service);
        if !without.is_empty() && !with.is_empty() {
            *shapes.entry((without.len(), with.len())).or_default() += 1;
        }
    }
    let mut names: Vec<Vec<String>> = Vec::new();
    for (members, states) in groups.iter().zip(states) {
        let synchronous = units[members[0]].synchronous;
        let of_group = if !synchronous && members.len() > 1 {
            RESOURCES.to_string()
        } else {
            joined(members)
        };
        names.push(
            (states.iter())
                .map(|in_service| {
                    let (without, with) = split(in_service);
                    let (n, m) = (without.len(), with.len());
                    if in_service.is_empty() {
                        format!("{of_group} out of service")
                    } else if !synchronous || members.len() == 1 {
                        of_group.clone()
                    } else if m == 0 {
                        format!("Simple cycle {}", joined(in_service))
                    } else if n == 0 {
                        joined(in_service)
                    } else if shapes[&(n, m)] > 1 {
                        format!("{n}x{m} with {}", joined(&without))
                    } else {
                        format!("{n}x{m}")
                    }
                })
                .collect(),
        );
    }
    // Where two states of the project would still carry one name, each is
    // named by its units in service.
    let mut carried: BTreeMap<String, usize> = BTreeMap::new();
    for name in names.iter().flatten() {
        *carried.entry(name.clone()).or_default() += 1;
    }
    for (names, states) in names.iter_mut().zip(states) {
        for (name, in_service) in names.iter_mut().zip(states) {
            if carried[name.as_str()] > 1 && !in_service.is_empty() {
                *name = joined(in_service);
            }
        }
    }
    names
}

/// The state an entry names (architecture 7, item 5), as group and state,
/// or why it names none, as the end of a sentence.
fn named_state(
    change: &ConfigurationChange,
    units: &[GeneratingUnit],
    group_of: &[usize],
    states: &[Vec<Vec<usize>>],
) -> Result<(usize, usize), String> {
    // Both lists are read as sets.
    let in_service: BTreeSet<&str> = change.in_service.iter().map(String::as_str).collect();
    let out_of_service: BTreeSet<&str> =
        (change.out_of_service.iter()).map(String::as_str).collect();
    if in_service.is_empty() && out_of_service.is_empty() {
        return Err("it names no unit".to_string());
    }
    if let Some(id) = in_service.intersection(&out_of_service).next() {
        return Err(format!(
            "\"{id}\" stands among its units in service and among its units out of service"
        ));
    }
    // The units out of service that are still generating units of the project.
    let still: Vec<usize> = (0..units.len())
        .filter(|unit| out_of_service.contains(units[*unit].id))
        .collect();
    if in_service.is_empty() {
        // The state out of service of the group that holds all of them.
        let Some(first) = still.first() else {
            return Err("none of its units is a generating unit of the project".to_string());
        };
        let group = group_of[*first];
        if still.iter().any(|unit| group_of[*unit] != group) {
            return Err("its units are no longer one group".to_string());
        }
        return match states[group].iter().position(|state| state.is_empty()) {
            Some(state) => Ok((group, state)),
            None => Err(
                "the project has one group of units, which has no state out of service".to_string(),
            ),
        };
    }
    for (group, states) in states.iter().enumerate() {
        let exactly = |state: &Vec<usize>| {
            state.len() == in_service.len()
                && state
                    .iter()
                    .all(|unit| in_service.contains(units[*unit].id))
        };
        if let Some(state) = states.iter().position(exactly) {
            return match still.iter().find(|unit| group_of[**unit] != group) {
                None => Ok((group, state)),
                Some(unit) => Err(format!(
                    "{}, out of service in the entry, is no longer in the group of its units in service",
                    units[*unit].name
                )),
            };
        }
    }
    Err("no generated configuration has exactly its units in service".to_string())
}

/// The units of an entry as a person reads them: names where the id is that
/// of a generating unit, the id as entered otherwise.
fn listed(ids: &[String], units: &[GeneratingUnit]) -> String {
    if ids.is_empty() {
        return "none".to_string();
    }
    let names: Vec<&str> = (ids.iter())
        .map(|id| {
            (units.iter().find(|unit| unit.id == id.as_str())).map_or(id.as_str(), |unit| unit.name)
        })
        .collect();
    names.join(", ")
}

/// The groups and the states of the project, with every applied change and
/// the Real Power of every synchronous unit in service (architecture 7,
/// items 1 to 6).
pub(crate) fn generate(project: &Project) -> Generated {
    let units = generating_units(project);
    let stored = &project.operating_configurations;
    let in_effect = match read_dependences(&stored.dependences, &units) {
        Ok(in_effect) => in_effect,
        Err(diagnostics) => {
            return Generated {
                invalid: true,
                diagnostics,
                ..Generated::default()
            }
        }
    };
    let needs = |unit: usize| -> &[usize] {
        (in_effect.iter().find(|(dependent, _)| *dependent == unit))
            .map_or(&[], |(_, named)| named.as_slice())
    };

    // Item 3: synchronous units joined by dependences; the resources as one
    // group. The groups stand in the order of their first units.
    let mut resources = (0..units.len()).filter(|unit| !units[*unit].synchronous);
    let first_resource = resources.next();
    let pairs = (in_effect.iter())
        .flat_map(|(unit, named)| named.iter().map(move |other| (*unit, *other)))
        .chain(resources.filter_map(|other| first_resource.map(|first| (first, other))));
    let labels = join(units.len(), pairs);
    let groups: Vec<Vec<usize>> = (0..units.len())
        .filter(|first| labels[*first] == *first)
        .map(|first| {
            (0..units.len())
                .filter(|unit| labels[*unit] == first)
                .collect()
        })
        .collect();
    let group_of: Vec<usize> = (0..units.len())
        .map(|unit| {
            (groups.iter())
                .position(|members| members.contains(&unit))
                .unwrap_or_default()
        })
        .collect();

    // Item 4: the states of every group, the state out of service last
    // where the project has two or more groups.
    let states: Vec<Vec<Vec<usize>>> = (groups.iter())
        .map(|members| {
            let mut states = states_in_service(members, units[members[0]].synchronous, &needs);
            if groups.len() >= 2 {
                states.push(Vec::new());
            }
            states
        })
        .collect();
    let names = state_names(&units, &|unit| !needs(unit).is_empty(), &groups, &states);

    // Item 5: the entry that applies to each state, the first of two.
    let mut diagnostics = Vec::new();
    let not_applied = |message: String, path: String| Diagnostic {
        severity: Severity::Warning,
        code: DiagnosticCode::ConfigurationEntryNotApplied,
        message,
        at: at_project(path),
        related: Vec::new(),
    };
    let mut applied: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    // The applied item of every unit in a state: (group, state, unit).
    let mut entered: BTreeMap<(usize, usize, usize), EnteredPower> = BTreeMap::new();
    for (n, change) in stored.changes.iter().enumerate() {
        let path = format!("operatingConfigurations.changes[{n}]");
        let of_entry = format!(
            "The stored change of the operating configuration with {} in service and {} out of service",
            listed(&change.in_service, &units),
            listed(&change.out_of_service, &units)
        );
        let kept = "It is not applied and is kept in the file; the configurations are evaluated without it.";
        let (group, state) = match named_state(change, &units, &group_of, &states) {
            Ok(named) => named,
            Err(why) => {
                diagnostics.push(not_applied(
                    format!("{of_entry} names no generated configuration: {why}. {kept}"),
                    path,
                ));
                continue;
            }
        };
        let state_name = &names[group][state];
        if applied.contains_key(&(group, state)) {
            diagnostics.push(not_applied(
                format!("{of_entry} is the second for \"{state_name}\"; the first applies. {kept}"),
                path,
            ));
            continue;
        }
        applied.insert((group, state), n);
        // Item 6: the items of `realPower`, each for a synchronous unit in
        // service in the state, one for a unit.
        for (m, item) in change.real_power.iter().enumerate() {
            let at = format!("{path}.realPower[{m}]");
            let unit = (states[group][state].iter().copied())
                .find(|unit| units[*unit].synchronous && units[*unit].id == item.unit);
            let Some(unit) = unit else {
                diagnostics.push(not_applied(
                    format!(
                        "A Real Power is entered for \"{}\" in \"{state_name}\", which is no synchronous generating unit in service in that configuration. The entry of the Real Power is not applied and is kept in the file.",
                        item.unit
                    ),
                    at,
                ));
                continue;
            };
            let name = units[unit].name;
            let twice = (change.real_power.iter().enumerate())
                .any(|(other, named)| other != m && named.unit == item.unit);
            if twice {
                diagnostics.push(not_applied(
                    format!(
                        "Two entries give a Real Power for {name} in \"{state_name}\". Neither is applied: {name} is taken at its Real Power basis. Both are kept in the file."
                    ),
                    at,
                ));
                continue;
            }
            let power = UnitPower {
                unit: units[unit].node_ref(),
                basis_mw: units[unit].basis_mw,
                entered: Some(EnteredPower {
                    mw: item.mw,
                    reference: item.reference.clone(),
                    change: n,
                    item: m,
                }),
            };
            if let (RealPower::OutOfRange { .. }, Some(basis)) =
                (power.real_power(), power.basis_mw)
            {
                let (value, bound) = mw_told_apart(item.mw, basis);
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: DiagnosticCode::ValueOutOfRange,
                    message: format!(
                        "The Real Power of {name} in \"{state_name}\", {value}, is outside its range: above 0 and not above the Real Power basis of the unit, {bound}. It is not used, and the Real Power basis is not put in its place."
                    ),
                    at: at_project(format!("{at}.mw")),
                    related: vec![InputRef {
                        target: RefTarget::Node,
                        node_id: Some(units[unit].id.to_string()),
                        ..InputRef::default()
                    }],
                });
            }
            entered.extend(power.entered.map(|entered| ((group, state, unit), entered)));
        }
    }

    let node_refs = |positions: &[usize]| -> Vec<NodeRef> {
        (positions.iter())
            .map(|unit| units[*unit].node_ref())
            .collect()
    };
    let ids = |positions: &[usize]| -> String {
        let ids: Vec<&str> = positions.iter().map(|unit| units[*unit].id).collect();
        ids.join("+")
    };
    let groups: Vec<Group> = (groups.iter().enumerate())
        .map(|(group, members)| Group {
            units: node_refs(members),
            states: (states[group].iter().enumerate())
                .map(|(state, in_service)| {
                    let change = (applied.get(&(group, state))).map(|n| &stored.changes[*n]);
                    let real_power: Vec<UnitPower> = (in_service.iter())
                        .filter(|unit| units[**unit].synchronous)
                        .map(|unit| UnitPower {
                            unit: units[*unit].node_ref(),
                            basis_mw: units[*unit].basis_mw,
                            entered: entered.get(&(group, state, *unit)).cloned(),
                        })
                        .collect();
                    State {
                        summary: ConfigurationState {
                            id: if in_service.is_empty() {
                                format!("out:{}", ids(members))
                            } else {
                                ids(in_service)
                            },
                            name: names[group][state].clone(),
                            in_service: node_refs(in_service),
                            evaluated: change.is_none_or(|change| change.evaluated),
                            reason: change
                                .map(|change| change.reason.clone())
                                .unwrap_or_default(),
                            real_power: real_power.iter().map(UnitPower::summary).collect(),
                        },
                        real_power,
                    }
                })
                .collect(),
        })
        .collect();

    Generated {
        invalid: false,
        dependences: (in_effect.iter())
            .map(|(unit, named)| DependenceSummary {
                unit: units[*unit].node_ref(),
                runs_only_with: node_refs(named),
            })
            .collect(),
        units: units.iter().map(GeneratingUnit::node_ref).collect(),
        groups,
        diagnostics,
    }
}

// ---------------------------------------------------------------------------
// The configurations of an element
// ---------------------------------------------------------------------------

/// What [`element_configurations`] finds for one element.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ElementConfigurations {
    /// The configurations the element is evaluated in, in the order of
    /// item 8; at least one.
    Formed {
        configurations: Vec<ElementConfiguration>,
        /// What the Warning of item 14 is formed from.
        aggregate: Aggregate,
    },
    /// No combination is left for the element (item 8): a relevant group
    /// has no evaluated state, or no combination has a unit behind the
    /// element in service. `no-configuration-with-unit-behind`.
    NoneLeft,
    /// The element has more than `MAX_COMBINATIONS` combinations (item 9).
    /// Nothing is formed and no reduced set is chosen.
    AboveBound,
}

/// A configuration of an element (architecture 7, items 8 and 16).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ElementConfiguration {
    /// Id and name of the first combination the configuration stands for,
    /// the relevant units in service and the further combinations.
    pub summary: ConfigurationSummary,
    /// The Real Power of every synchronous relevant unit in service, in
    /// file order.
    pub real_power: Vec<UnitPower>,
}

/// Whether the element was held against the whole of the generation behind
/// it at the Real Power basis (architecture 7, item 14).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Aggregate {
    /// A configuration has every unit behind the element in service, every
    /// synchronous one at its Real Power basis: no Warning.
    Evaluated,
    /// No configuration has every unit behind the element in service: the
    /// largest number of them in service together. A de-selection brought
    /// it about.
    NotAllInService { largest: usize },
    /// Configurations have every unit behind the element in service, each
    /// with a Real Power entered by the user for one of them: the units it
    /// is used for, in file order.
    EnteredRealPower { units: Vec<NodeRef> },
}

/// The configurations of one element (architecture 7, items 7 to 9), and
/// what the Warning of item 14 is formed from.
///
/// `behind` holds the ids of the units behind the element (`B`, or the
/// units in effect of an override, item 17) and `relevant` those of its
/// relevant units (`R`, item 7); a unit behind is relevant whether
/// `relevant` names it or not. While `unit-dependence-invalid` stands
/// nothing is generated and the function is not asked.
// The derivation that supplies the two sets is not built: the function is
// called by the tests now and by the calculation later.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn element_configurations(
    generated: &Generated,
    behind: &[&str],
    relevant: &[&str],
) -> ElementConfigurations {
    let is_behind = |unit: &NodeRef| behind.contains(&unit.id.as_str());
    let is_relevant = |unit: &NodeRef| is_behind(unit) || relevant.contains(&unit.id.as_str());
    let position = |unit: &NodeRef| {
        (generated.units.iter())
            .position(|other| other == unit)
            .unwrap_or(usize::MAX)
    };

    // Item 8: the relevant groups, each with its evaluated states.
    let groups: Vec<(&Group, Vec<usize>)> = (generated.groups.iter())
        .filter(|group| group.units.iter().any(is_relevant))
        .map(|group| {
            let evaluated = (0..group.states.len())
                .filter(|state| group.states[*state].summary.evaluated)
                .collect();
            (group, evaluated)
        })
        .collect();
    // Item 9: the product of their numbers, counted up to the bound.
    if groups.iter().any(|(_, evaluated)| evaluated.is_empty()) {
        return ElementConfigurations::NoneLeft;
    }
    let mut count = 1;
    for (_, evaluated) in &groups {
        count *= evaluated.len();
        if count > MAX_COMBINATIONS {
            return ElementConfigurations::AboveBound;
        }
    }

    // Every combination: one evaluated state of every relevant group.
    let mut combinations: Vec<Vec<usize>> = vec![Vec::new()];
    for (_, evaluated) in &groups {
        combinations = (combinations.iter())
            .flat_map(|chosen| {
                evaluated.iter().map(move |state| {
                    let mut longer = chosen.clone();
                    longer.push(*state);
                    longer
                })
            })
            .collect();
    }
    // Read for the relevant units alone: the units in service with their
    // positions in the file, and the Real Power of the synchronous ones.
    struct Combination<'a> {
        chosen: Vec<usize>,
        states: Vec<&'a State>,
        in_service: Vec<(usize, &'a NodeRef)>,
        real_power: Vec<&'a UnitPower>,
    }
    let mut combinations: Vec<Combination> = (combinations.into_iter())
        .map(|chosen| {
            let states: Vec<&State> = (groups.iter().zip(&chosen))
                .map(|((group, _), state)| &group.states[*state])
                .collect();
            let mut in_service: Vec<(usize, &NodeRef)> = (states.iter())
                .flat_map(|state| &state.summary.in_service)
                .filter(|unit| is_relevant(unit))
                .map(|unit| (position(unit), unit))
                .collect();
            in_service.sort_by_key(|(position, _)| *position);
            let mut real_power: Vec<&UnitPower> = (states.iter())
                .flat_map(|state| &state.real_power)
                .filter(|power| is_relevant(&power.unit))
                .collect();
            real_power.sort_by_key(|power| position(&power.unit));
            Combination {
                chosen,
                states,
                in_service,
                real_power,
            }
        })
        .collect();
    // More relevant units in service first; then by their positions in the
    // file; then by the order of the states, the first group deciding first.
    let positions = |combination: &Combination| -> Vec<usize> {
        (combination.in_service.iter())
            .map(|(position, _)| *position)
            .collect()
    };
    combinations.sort_by(|one, other| {
        (other.in_service.len().cmp(&one.in_service.len()))
            .then_with(|| positions(one).cmp(&positions(other)))
            .then_with(|| one.chosen.cmp(&other.chosen))
    });

    // Combinations with the same relevant units in service and the same
    // usable Real Power of each are one configuration, under the first.
    let mut configurations: Vec<ElementConfiguration> = Vec::new();
    // What a configuration is merged by; `None`: with no other.
    let mut merged_by: Vec<Option<Vec<Option<f64>>>> = Vec::new();
    for combination in &combinations {
        // Without a unit behind the element in service: not evaluated.
        if !combination
            .in_service
            .iter()
            .any(|(_, unit)| is_behind(unit))
        {
            continue;
        }
        let in_service_states =
            || (combination.states.iter()).filter(|state| !state.summary.in_service.is_empty());
        let ids: Vec<&str> = in_service_states()
            .map(|state| state.summary.id.as_str())
            .collect();
        let names: Vec<&str> = in_service_states()
            .map(|state| state.summary.name.as_str())
            .collect();
        let (id, name) = (ids.join("+"), names.join("; "));
        let in_service: Vec<NodeRef> = (combination.in_service.iter())
            .map(|(_, unit)| (*unit).clone())
            .collect();
        // The usable Real Power of every unit; a combination with an
        // entered Real Power that cannot be used is merged with no other.
        let powers: Option<Vec<Option<f64>>> = (combination.real_power.iter())
            .map(|power| match power.real_power() {
                RealPower::Mw(mw) => Some(Some(mw)),
                RealPower::BasisNotEntered => Some(None),
                RealPower::OutOfRange { .. } | RealPower::ReferenceMissing { .. } => None,
            })
            .collect();
        let same = (0..configurations.len()).find(|index| {
            powers.is_some()
                && merged_by[*index] == powers
                && configurations[*index].summary.in_service == in_service
        });
        match same {
            Some(index) => {
                (configurations[index].summary.also_stands_for).push(ConfigurationRef { id, name })
            }
            None => {
                configurations.push(ElementConfiguration {
                    summary: ConfigurationSummary {
                        id,
                        name,
                        in_service,
                        also_stands_for: Vec::new(),
                    },
                    real_power: (combination.real_power.iter())
                        .map(|power| (*power).clone())
                        .collect(),
                });
                merged_by.push(powers);
            }
        }
    }
    if configurations.is_empty() {
        return ElementConfigurations::NoneLeft;
    }

    // Item 14: a configuration with every unit behind the element in
    // service, every synchronous one at its Real Power basis.
    let units_behind: BTreeSet<&str> = behind.iter().copied().collect();
    let behind_in_service = |configuration: &ElementConfiguration| {
        (configuration.summary.in_service.iter())
            .filter(|unit| is_behind(unit))
            .count()
    };
    let not_at_basis = |configuration: &ElementConfiguration| -> Vec<NodeRef> {
        (configuration.real_power.iter())
            .filter(|power| is_behind(&power.unit) && !power.at_basis())
            .map(|power| power.unit.clone())
            .collect()
    };
    let with_all: Vec<&ElementConfiguration> = (configurations.iter())
        .filter(|configuration| behind_in_service(configuration) == units_behind.len())
        .collect();
    let aggregate = if with_all.is_empty() {
        Aggregate::NotAllInService {
            largest: (configurations.iter())
                .map(behind_in_service)
                .max()
                .unwrap_or_default(),
        }
    } else if with_all
        .iter()
        .any(|configuration| not_at_basis(configuration).is_empty())
    {
        Aggregate::Evaluated
    } else {
        let mut units: Vec<NodeRef> = Vec::new();
        for unit in with_all
            .iter()
            .flat_map(|configuration| not_at_basis(configuration))
        {
            if !units.contains(&unit) {
                units.push(unit);
            }
        }
        units.sort_by_key(|unit| position(unit));
        Aggregate::EnteredRealPower { units }
    };
    ElementConfigurations::Formed {
        configurations,
        aggregate,
    }
}
