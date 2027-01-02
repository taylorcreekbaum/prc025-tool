//! Application by location: rules, section 6, with the classes of section
//! 5.5 (`docs/architecture.md`).

use crate::basis_record::name_or_id;
use crate::catalog::DiagnosticCode;
use crate::model::{Application, Component, ProtectionElement};
use crate::result::{
    Diagnostic, FunctionCode, GenerationType, InputRef, LocationClass, RefTarget, Severity,
    SplitOutcome,
};

use super::location::{element_ref, Device, Location};
use super::network::Net;

/// What the table of section 6 decides for one element.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Classified {
    /// The row that decided, 1 to 11. `None` where the cut is not made.
    pub rule: Option<u8>,
    pub class: Option<LocationClass>,
    /// The application the tool derives (rows 4 and 6 to 11).
    pub application: Option<Application>,
    /// The types of the units of `B` (5.6, item 2).
    pub generation_type: Option<GenerationType>,
    /// Row 3 without an evaluation (rule 6): the reason `parallel-paths`.
    pub parallel_paths: bool,
    /// Row 4 with more than the UAT supplied through the same CTs (rule
    /// 4): the reason `shared-uat-feeder`.
    pub shared_uat_feeder: bool,
    /// `no-grid-node`, `no-path-to-transmission`, `no-gsu-on-path` and
    /// `two-gsu-in-series`, in the order raised.
    pub diagnostics: Vec<Diagnostic>,
}

/// The message of `no-grid-node` (architecture 6, row 2): the same on every
/// element it concerns and for the study.
pub(crate) const NO_GRID_NODE: &str = "The project has protective elements and no grid symbol. Place a grid symbol where the plant meets the Transmission system.";

/// The generation type of a set of units (architecture 5.6, item 2).
pub(crate) fn generation_type(net: &Net, units: &[usize]) -> Option<GenerationType> {
    let mut synchronous = false;
    let mut asynchronous = false;
    for unit in units {
        match net.node(*unit).map(|node| &node.component) {
            Some(Component::SyncGenerator(_)) => synchronous = true,
            Some(Component::AsyncResource(_)) => asynchronous = true,
            _ => {}
        }
    }
    match (synchronous, asynchronous) {
        (true, true) => Some(GenerationType::Hybrid),
        (true, false) => Some(GenerationType::Synchronous),
        (false, true) => Some(GenerationType::Asynchronous),
        (false, false) => None,
    }
}

/// True for the two relay types of the column "67" (architecture 9.2).
fn is_directional(function: FunctionCode) -> bool {
    matches!(
        function,
        FunctionCode::DirectionalInstantaneous | FunctionCode::DirectionalTimeOvercurrent
    )
}

/// The first row of the table of architecture 6 that applies, with the
/// class of architecture 5.5 and the rules 1, 2, 4 and 6 that go with the
/// table.
pub(crate) fn classify(
    net: &Net,
    found: &Location,
    function: FunctionCode,
    device: &Device,
    element: &ProtectionElement,
) -> Classified {
    let mut decided = Classified::default();
    let Some(split) = found.split else {
        return decided;
    };
    let at = || element_ref(device, element, "");
    let name = name_or_id(&element.label, &element.id);
    match split {
        SplitOutcome::NeitherSideReachesGrid => {
            if found.reaches_grid_with_uats {
                // Row 1.
                decided.rule = Some(1);
                decided.class = Some(LocationClass::UatLowSide);
            } else {
                // Row 2.
                decided.rule = Some(2);
                let (code, message) = if net.has_grid() {
                    (
                        DiagnosticCode::NoPathToTransmission,
                        format!(
                            "Neither side of the current transformers of element {name} reaches a grid symbol, with the unit auxiliary transformers joined or not. Connect the part of the plant the element is in to the grid symbol."
                        ),
                    )
                } else {
                    (DiagnosticCode::NoGridNode, NO_GRID_NODE.to_string())
                };
                decided.diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code,
                    message,
                    at: Some(if code == DiagnosticCode::NoGridNode {
                        InputRef {
                            target: RefTarget::Project,
                            path: "nodes".to_string(),
                            ..InputRef::default()
                        }
                    } else {
                        at()
                    }),
                    related: Vec::new(),
                });
            }
            return decided;
        }
        SplitOutcome::BothSidesReachGrid if !found.evaluated_without_split => {
            // Row 3, rule 6: not evaluated.
            decided.rule = Some(3);
            decided.parallel_paths = true;
            return decided;
        }
        _ => {}
    }
    let without_split = split == SplitOutcome::BothSidesReachGrid;
    decided.generation_type = generation_type(net, &found.units_behind);
    let Some(generation) = decided.generation_type else {
        // `B` is empty: row 4 or row 5. Row 4 is not considered for an
        // element evaluated without a split.
        if !without_split && !found.uats.is_empty() {
            decided.rule = Some(4);
            decided.class = Some(LocationClass::Uat);
            decided.application = Some(Application::Uat);
            decided.shared_uat_feeder = !found.beside_uat.is_empty();
        } else {
            decided.rule = Some(5);
            decided.class = Some(LocationClass::NoGeneration);
        }
        return decided;
    };
    let behind_names = || net.labels(&found.units_behind);
    if without_split || found.reaches_grid_without_gsu {
        // Row 6.
        decided.rule = Some(6);
        decided.class = Some(LocationClass::Interconnection);
        decided.application = Some(match generation {
            GenerationType::Synchronous => Application::InterconnectionSync,
            GenerationType::Asynchronous => Application::InterconnectionAsync,
            GenerationType::Hybrid => Application::InterconnectionHybrid,
        });
        // 5.5, further rule 2.
        let direct: Vec<usize> = (found.units_behind.iter().zip(&found.gsus_to_cut))
            .filter(|(_, gsus)| **gsus == Some(0))
            .map(|(unit, _)| *unit)
            .collect();
        if !direct.is_empty() {
            decided.diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: DiagnosticCode::NoGsuOnPath,
                message: format!(
                    "Element {name}: {} reach the element and the grid without passing a transformer of role GSU. Give the role GSU to the transformer that steps the generation up to the system; where the element is on the generator side, the transformer between it and the grid is the GSU.",
                    net.labels(&direct)
                ),
                at: Some(at()),
                related: direct.iter().map(|unit| net.input_ref(*unit)).collect(),
            });
        }
        let series = (found.gsus_to_cut.iter()).any(|gsus| gsus.is_some_and(|gsus| gsus >= 2));
        if series {
            decided
                .diagnostics
                .push(two_gsu_in_series(name, &behind_names(), at()));
        }
        return decided;
    }
    // Rows 7 to 11: the generator side.
    decided.class = Some(LocationClass::GeneratorSide);
    let equals_zone = found.behind_equals_zone();
    let (rule, application) = match generation {
        GenerationType::Hybrid => (7, Application::GsuHybrid),
        GenerationType::Synchronous => {
            if found.neutral_only || found.unit_alone || !equals_zone {
                // Rule 2: a 67 whose `B` equals `Z` is reported under the
                // GSU rows; the row stays 8.
                let application = if is_directional(function) && equals_zone {
                    Application::GsuSync
                } else {
                    Application::SyncGenerator
                };
                (8, application)
            } else {
                (9, Application::GsuSync)
            }
        }
        GenerationType::Asynchronous => {
            if equals_zone {
                (11, Application::GsuAsync)
            } else {
                (10, Application::AsyncGenerator)
            }
        }
    };
    decided.rule = Some(rule);
    decided.application = Some(application);
    // 5.5, further rule 3: a GSU between a unit of `B` and the cut, or two
    // of them between the relay location node and the grid.
    let series = (found.gsus_to_cut.iter()).any(|gsus| gsus.is_some_and(|gsus| gsus >= 1))
        || found.gsus_to_grid.is_some_and(|gsus| gsus >= 2);
    if series {
        decided
            .diagnostics
            .push(two_gsu_in_series(name, &behind_names(), at()));
    }
    decided
}

/// `two-gsu-in-series` (architecture 5.5, further rule 3).
fn two_gsu_in_series(element: &str, units: &str, at: InputRef) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code: DiagnosticCode::TwoGsuInSeries,
        message: format!(
            "Element {element}: two transformers of role GSU lie in series between {units} and the grid. Exactly one GSU lies between a generating unit and the grid: give the transformer nearer to the units the role collector, or the one nearer to the grid the role interconnection."
        ),
        at: Some(at),
        related: Vec::new(),
    }
}

/// The class of a selected application (architecture 16.4, rule 8): for an
/// element whose reason `parallel-paths` is lifted by an override that is
/// not self-contained.
pub(crate) fn class_of(application: Application) -> LocationClass {
    match application {
        Application::SyncGenerator
        | Application::AsyncGenerator
        | Application::GsuSync
        | Application::GsuAsync
        | Application::GsuHybrid => LocationClass::GeneratorSide,
        Application::Uat => LocationClass::Uat,
        Application::InterconnectionSync
        | Application::InterconnectionAsync
        | Application::InterconnectionHybrid => LocationClass::Interconnection,
    }
}
