//! Catalogue content of the basis record (architecture 22): the register of
//! the software's assumptions with its topics (22.1), the compliance choices
//! (22.2) and the closed list of the inputs that the record lists (22.3).
//! The user interface and the report read all of it through
//! [`catalog`](crate::catalog::catalog).
//!
//! Every text below is read by the engineer and by the auditor. It is the
//! text of the table of the architecture, word for word, and the tests
//! compare the two. A text names an input by its label, names the passage of
//! the standard before the section of the design rules, and holds no name of
//! the code. Where the interface needs a field path, the path is a data field
//! of its own (`ChoiceInfo.field`, `BasisInputInfo.fields`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::catalog::code_table;

// ---------------------------------------------------------------------------
// Origin and effect
// ---------------------------------------------------------------------------

/// Where an assumption of the software, or an option of a compliance choice,
/// comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AssumptionOrigin {
    /// Text of the requirement, Attachment 1 or Table 1.
    StandardText,
    /// A worked example of the standard.
    StandardWorkedExample,
    /// Engineering judgement where the standard is silent.
    EngineeringJudgement,
}

/// Origin of an entry of the basis record (architecture 22, field `origin`
/// of `BasisEntry`): the three origins of what the software states, and the
/// choice of the engineer for what the engineer selected or entered. No
/// entry of the catalogue has the fourth value, which is why the catalogue
/// types use [`AssumptionOrigin`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BasisOrigin {
    /// Text of the requirement, Attachment 1 or Table 1.
    StandardText,
    /// A worked example of the standard.
    StandardWorkedExample,
    /// Engineering judgement where the standard is silent.
    EngineeringJudgement,
    /// A selection or an entry of the engineer in the project.
    UserChoice,
}

impl From<AssumptionOrigin> for BasisOrigin {
    fn from(origin: AssumptionOrigin) -> Self {
        match origin {
            AssumptionOrigin::StandardText => BasisOrigin::StandardText,
            AssumptionOrigin::StandardWorkedExample => BasisOrigin::StandardWorkedExample,
            AssumptionOrigin::EngineeringJudgement => BasisOrigin::EngineeringJudgement,
        }
    }
}

/// Effect of an assumption or of an option of a choice on the result,
/// relative to the literal text of the standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AssumptionEffect {
    /// Gives the more restrictive setting limit or withholds a pass.
    Conservative,
    /// No effect on the limit, or the standard has no text to compare with.
    Neutral,
    /// Gives the less restrictive setting limit.
    LessConservative,
}

// ---------------------------------------------------------------------------
// The register of the software's assumptions (architecture 22.1)
// ---------------------------------------------------------------------------

/// Topic of a register entry. The register is ordered by topic, in the order
/// of this list; the interface and the report group the entries under the
/// titles of [`assumption_topics`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AssumptionTopic {
    ScopeAndTopology,
    GenerationAndConfigurations,
    Voltage,
    OptionsAndCriteria,
    SettingsAndRatios,
    DistanceElements,
    VoltageDependentOvercurrent,
    TimeCharacteristicsAndCapability,
    Exclusions,
}

impl AssumptionTopic {
    /// Every topic, in the order of the register.
    pub const ALL: [AssumptionTopic; 9] = [
        AssumptionTopic::ScopeAndTopology,
        AssumptionTopic::GenerationAndConfigurations,
        AssumptionTopic::Voltage,
        AssumptionTopic::OptionsAndCriteria,
        AssumptionTopic::SettingsAndRatios,
        AssumptionTopic::DistanceElements,
        AssumptionTopic::VoltageDependentOvercurrent,
        AssumptionTopic::TimeCharacteristicsAndCapability,
        AssumptionTopic::Exclusions,
    ];

    /// The title of the topic as the reader sees it.
    pub const fn title(self) -> &'static str {
        match self {
            AssumptionTopic::ScopeAndTopology => "Scope and topology",
            AssumptionTopic::GenerationAndConfigurations => {
                "Generation and operating configurations"
            }
            AssumptionTopic::Voltage => "Voltage",
            AssumptionTopic::OptionsAndCriteria => "Options and criteria",
            AssumptionTopic::SettingsAndRatios => "Settings and ratios",
            AssumptionTopic::DistanceElements => "Distance elements",
            AssumptionTopic::VoltageDependentOvercurrent => "Voltage-dependent overcurrent",
            AssumptionTopic::TimeCharacteristicsAndCapability => {
                "Time characteristics and capability"
            }
            AssumptionTopic::Exclusions => "Exclusions",
        }
    }
}

/// One topic of the register with its title.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssumptionTopicInfo {
    pub id: AssumptionTopic,
    /// The title, as the heading of the group.
    pub title: String,
}

/// The topics of the register, in the order of the register.
pub fn assumption_topics() -> Vec<AssumptionTopicInfo> {
    AssumptionTopic::ALL
        .iter()
        .map(|&id| AssumptionTopicInfo {
            id,
            title: id.title().to_string(),
        })
        .collect()
}

/// One entry of the register of the software's assumptions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Assumption {
    /// Stable kebab-case id, never reused for another statement. The key of
    /// its entry of the basis record is `assumption:<id>`.
    pub id: String,
    /// The topic the entry is listed under.
    pub topic: AssumptionTopic,
    /// Short title for lists.
    pub title: String,
    /// The assumption or the method, in full sentences.
    pub statement: String,
    pub origin: AssumptionOrigin,
    /// Where it comes from: the passage of the standard first, where there
    /// is one, then the section of the design rules.
    pub reference: String,
    pub effect: AssumptionEffect,
    /// True when the entry applies a row or a method beyond the literal rows
    /// of Table 1.
    pub extends_table1: bool,
    /// The input, the choice or the override that changes it, or "Fixed.".
    pub how_to_change: String,
}

struct RegisterRow {
    id: &'static str,
    topic: AssumptionTopic,
    title: &'static str,
    statement: &'static str,
    origin: AssumptionOrigin,
    reference: &'static str,
    effect: AssumptionEffect,
    extends_table1: bool,
    how_to_change: &'static str,
}

use AssumptionEffect as E;
use AssumptionOrigin as O;
use AssumptionTopic as T;

/// The entries of the register, in the order of the table of architecture
/// 22.1: by topic, the entries of one topic together.
const REGISTER: &[RegisterRow] = &[
    RegisterRow {
        id: "switching-state-as-drawn",
        topic: T::ScopeAndTopology,
        title: "One switching state",
        statement: "One switching state of the plant is studied, the state as drawn. A breaker drawn open is open and every other device is closed. No other state is evaluated.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 1.2, item 5, and section 5.4, item 1",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The drawing: a breaker is drawn open or closed. Another switching state is another study.",
    },
    RegisterRow {
        id: "uat-is-a-load",
        topic: T::ScopeAndTopology,
        title: "A unit auxiliary transformer is a load",
        statement: "Wherever the tool follows the connections of the plant, a unit auxiliary transformer (UAT) is open. Its windings are not joined, and it is a load at each of its terminals. No generating unit is reached through it.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 4.2, and section 5.4, item 1",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The role of the transformer.",
    },
    RegisterRow {
        id: "application-by-ct-position",
        topic: T::ScopeAndTopology,
        title: "Application by the position of the CTs",
        statement: "On the generator side of the GSU the rows of Table 1 are chosen by what the current transformers of the element carry. The generating units behind the current transformers are compared with all the units whose output enters the GSU. Where the units behind are synchronous, the rows of the generating unit (Options 1 to 3) are used in three cases: the current transformers are on the neutral lead of a unit, they carry one unit alone with no transformer, load or reactive device behind them, or they carry only a part of the units that enter the GSU. In every other case the rows of the GSU (Options 7 to 9) are used. Where the units behind are asynchronous, the rows of the generating unit (Options 4 to 6) are used when the current transformers carry only a part of the units that enter the GSU, and the rows of the GSU (Options 10 to 12) when they carry all of them. The relay type does not decide, with one exception. A directional overcurrent element (67) at a synchronous unit that is the only unit on its GSU is evaluated under Options 9a to 9c, the rows of Table 1 that name the 67 on the generator side of the GSU.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 6, rows 8 to 11 and rules 1 and 2",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "An override of the element with the application (design rules, section 16.4).",
    },
    RegisterRow {
        id: "neutral-side-ct-measures-its-unit",
        topic: T::ScopeAndTopology,
        title: "CTs on the neutral lead",
        statement: "Current transformers on the neutral lead of a generating unit measure that unit and nothing else. The unit is the generation behind the element.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 5.2",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The drawing: where the current transformers are connected.",
    },
    RegisterRow {
        id: "larger-of-nameplate-and-reported-mva",
        topic: T::GenerationAndConfigurations,
        title: "MVA basis of an asynchronous resource",
        statement: "The MVA basis of an asynchronous resource is the larger of its aggregate nameplate and the capability reported to the Transmission Planner.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Generators (the aggregate maximum complex power capability reported to the Transmission Planner); Table 1, Options 4, 5a, 10 to 12 and 17 to 19 (the maximum aggregate nameplate MVA); design rules, section 4.1, item 3",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The reported capability, the unit nameplate rating and the number of units of the asynchronous resource.",
    },
    RegisterRow {
        id: "synchronous-condenser-as-static-device",
        topic: T::GenerationAndConfigurations,
        title: "Synchronous condenser",
        statement: "A synchronous condenser is treated like a static reactive device. It contributes its rated Reactive Power and is no generating unit. The standard does not address it.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 4.1, item 6",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The rated Reactive Power of the device. A higher value is entered where the machine is to count for more than its rating.",
    },
    RegisterRow {
        id: "in-service-units-at-full-criterion",
        topic: T::GenerationAndConfigurations,
        title: "Units in service at their full criterion",
        statement: "In every operating configuration each unit in service is taken at its full Real Power basis and at its full Reactive Power criterion, all at the same time.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 7, item 2 (design decision D2)",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "Fixed. Which units are in service together is changed by the operating configurations.",
    },
    RegisterRow {
        id: "asynchronous-resources-in-service-together",
        topic: T::GenerationAndConfigurations,
        title: "Asynchronous resources as one group",
        statement: "Where no operating configuration is entered, the asynchronous resource symbols relevant to an element are taken in service or out of service together, as one group. Every combination of the synchronous units is evaluated with the group in service and out of service.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Options 4, 5a, 10 to 12 and 17 to 19, which state the asynchronous criteria for the maximum aggregate nameplate MVA; design rules, section 7, item 5",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The operating configurations of the study.",
    },
    RegisterRow {
        id: "ratio-chain-through-every-transformer",
        topic: T::Voltage,
        title: "Ratio chain",
        statement: "The voltage at a relay on the generator side of the GSU is referred through the in-service ratio of every transformer between the relay and the GSU, the GSU included. The voltage rise across the transformers between the relay and the GSU is neglected, which gives the lower voltage. Table 1 names the GSU turns ratio only.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, column Bus Voltage (the turns ratio of the generator step-up transformer); design rules, sections 8.2 and 8.5",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The rated voltages and the tap changer data of the transformers. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "ltc-at-lowest-voltage-end",
        topic: T::Voltage,
        title: "On-load tap changer",
        statement: "An on-load tap changer on the GSU, or on a transformer between the relay and the GSU, is taken at the end of its range that gives the lowest voltage at the relay.",
        origin: O::StandardText,
        reference: "Attachment 1, Transformers (the tap that results in the lowest generator bus voltage); design rules, section 8.3, item 3",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The on-load tap changer data of the transformer.",
    },
    RegisterRow {
        id: "no-ltc-unless-entered",
        topic: T::Voltage,
        title: "No on-load tap changer unless entered",
        statement: "A transformer for which no on-load tap changer is entered is taken to have none. Its ratio is formed from the rated voltages, or from the in-service tap voltage of a stated de-energised tap changer.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 8.3, items 1, 2 and 5",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The on-load tap changer data and the de-energised tap changer data of the transformer.",
    },
    RegisterRow {
        id: "calculated-voltage-per-unit-convention",
        topic: T::Voltage,
        title: "Per-unit convention of the calculated voltage",
        statement: "For a calculated voltage the impedance of the GSU is used as entered, on its own MVA base. The voltage bases are the system nominal voltage on the high side and that voltage times the in-service ratio on the low side. No correction is made for the difference between winding voltage and nominal voltage.",
        origin: O::StandardWorkedExample,
        reference: "Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65; design rules, section 8.5 (per-unit system)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "calculated-voltage-flow-of-the-zone",
        topic: T::Voltage,
        title: "Flow for the calculated voltage",
        statement: "The flow through the GSU for a calculated voltage is that of every unit in service whose output leaves the plant through that transformer, whether the unit is behind the element or not. Synchronous units enter at their Real Power basis, with 150 % of their nameplate MW as Reactive Power. Asynchronous resources enter at their MVA basis and rated power factor. The 115 % or 130 % margin is not applied. Reactive devices and loads are not credited.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Options 1b, 2b, 7b, 8b and 9b (the calculated generator bus voltage; the method of the standard is written for one unit behind one transformer); design rules, section 8.5 (flow; transformers and units of the calculation), and section 7, item 3 (design decision D2)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The operating configurations of the study. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "closed-form-calculated-voltage",
        topic: T::Voltage,
        title: "Closed form of the calculated voltage",
        statement: "The calculated voltage of a two-winding GSU is the exact solution of the voltage equation, in closed form. The iteration of the standard's own example is not used. That iteration starts at 0.95 per unit and stops below 1 % change. On the Option 1b example of the standard the closed form gives 0.999615 per unit and that iteration gives 0.999610 per unit. The standard prints 0.9998 per unit there, from rounded intermediate values.",
        origin: O::EngineeringJudgement,
        reference: "Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65 (the iteration); design rules, section 8.5 (method; design decision D5)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "three-winding-star-equivalent",
        topic: T::Voltage,
        title: "Three-winding GSU or collector transformer",
        statement: "A three-winding GSU or collector transformer between the relay and the Transmission system enters the voltages of the element by its in-service ratio. For a calculated voltage it enters by its star equivalent, with the winding toward the Transmission system held at 0.85 per unit. Attachment 1 states that a multiple-winding transformer is \"not directly addressed by the criteria in Table 1\".",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Transformers (generators connected to a multiple-winding transformer); design rules, sections 8.2 and 8.6 (design decision D4)",
        effect: E::Neutral,
        extends_table1: true,
        how_to_change: "An override of the element with the option and the voltage at the relay location (design rules, section 16.4).",
    },
    RegisterRow {
        id: "typical-x-over-r-curve",
        topic: T::Voltage,
        title: "Typical X/R of a transformer",
        statement: "Where the engineer selects the typical X/R for an impedance entered as Z only, the ratio is read from the medium curve of IEEE C37.010-2016, Figure 30. It is read at the MVA base times a multiplier for the cooling class, by linear interpolation in the logarithm of the MVA. Outside 2.5 to 500 MVA the end value is held. The curve is a digitisation of the published figure.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 8.4 (design decision D3)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The impedance of the transformer: the resistance and the reactance, or the impedance and the X/R ratio, are entered.",
    },
    RegisterRow {
        id: "unit-level-simulation-for-one-unit",
        topic: T::Voltage,
        title: "Field-forcing result of one unit",
        statement: "A field-forcing result entered on a synchronous unit is used for an element only in a configuration in which that unit is the only synchronous unit in service behind the element. It is used only where no transformer lies between the relay and the unit. Results of several units are never added to one another.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 8.7, rule 3 (design decision D7)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "A simulation result entered on the element.",
    },
    RegisterRow {
        id: "simulation-place-of-the-relay",
        topic: T::Voltage,
        title: "Place of a simulation result",
        statement: "A simulated Reactive Power and voltage are used only at the place where they were taken. For Options 14b, 15b and 16b that place is the high side of the GSU when the high-voltage terminal of a GSU is reached from the current transformers of the element without passing through a line. Otherwise it is the remote end of the line.",
        origin: O::EngineeringJudgement,
        reference: "Application Guidelines, example calculations for Option 14b, pages 100 to 103; design rules, section 8.7 (place of the relay)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The location stated for the simulation result. A result for the other place is entered as such.",
    },
    RegisterRow {
        id: "hybrid-voltage-of-synchronous-option",
        topic: T::Voltage,
        title: "Voltage in a hybrid application",
        statement: "In a hybrid application, with synchronous and asynchronous generation combined, the bus voltage of the option for synchronous generation is used in every operating configuration. This holds also in a configuration in which only asynchronous units are in service behind the element.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Generators (synchronous and asynchronous generator types combined); design rules, section 9.4",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The operating configurations of the study, or an override of the element with the application (design rules, section 16.4).",
    },
    RegisterRow {
        id: "row-of-nearest-relay-type",
        topic: T::OptionsAndCriteria,
        title: "Row written for another relay type",
        statement: "The option is calculated by a row of Table 1 that is not written for the relay type of the element at its location. It is the row of the nearest relay type or location, whose measured quantity is the same. A directional overcurrent element (67) uses Options 2a to 2c, 5a and 5b at a generating unit, and Options 13a and 13b at a UAT. A voltage-restrained overcurrent element (51V-R) uses Options 8a to 8c and 11 at the GSU, Options 13a and 13b at a UAT, and Options 15a, 15b and 18 on the Elements that connect the GSU to the Transmission system. A voltage-controlled overcurrent element (51V-C) at the GSU uses Options 3 and 6, written for the generating unit. A trip unit element on those Elements uses Options 15a, 15b and 18. An instantaneous overcurrent element on those Elements uses Options 15a, 15b and 18 (a 50) or Options 16a, 16b and 19 (a 67), which name it only as the supervisory element of a communication-assisted scheme.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 9.2, table of the rows written for another relay type",
        effect: E::Neutral,
        extends_table1: true,
        how_to_change: "An override of the element with another application or option, or a statement that the element is not subject to the standard (design rules, section 16.4).",
    },
    RegisterRow {
        id: "hybrid-sum-away-from-gsu",
        topic: T::OptionsAndCriteria,
        title: "Hybrid vector sum away from the GSU",
        statement: "A relay on the generator side of the GSU can have synchronous and asynchronous generation behind it and carry only a part of the generation that enters the GSU. The generation behind such a relay is added by the vector sum. Attachment 1 gives that sum for the GSU and for the Elements that connect it to the Transmission system.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Generators (synchronous and asynchronous generator types combined); design rules, section 6, rule 3, and section 9.4",
        effect: E::Neutral,
        extends_table1: true,
        how_to_change: "An override of the element with the application, the generating units or the criterion (design rules, section 16.4).",
    },
    RegisterRow {
        id: "trip-units-in-overcurrent-column",
        topic: T::OptionsAndCriteria,
        title: "Trip unit elements",
        statement: "The long-time, short-time and instantaneous elements of a low-voltage trip unit are evaluated under the rows of the phase overcurrent relays (50 and 51). Attachment 1 states that the relay type column also covers trip unit designations. No row names them.",
        origin: O::StandardText,
        reference: "Attachment 1, Table 1 (the second column, with the trip unit designations L, S and I); design rules, section 9.2, note 4",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "An override of the element with the option (design rules, section 16.4), or the statement that the trip unit is non-adjustable (Exclusion 8).",
    },
    RegisterRow {
        id: "uat-limits-summed",
        topic: T::OptionsAndCriteria,
        title: "Several UATs behind one set of CTs",
        statement: "Where the current transformers of an element carry several unit auxiliary transformers, the limit of Option 13a is 150 % of the sum of their rated currents. The limit of Option 13b is 150 % of the sum of their measured currents.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Options 13a and 13b; design rules, section 9.4",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "An override of the element with Option 13a and the criterion (design rules, section 16.4).",
    },
    RegisterRow {
        id: "uat-measurement-at-real-power-basis",
        topic: T::OptionsAndCriteria,
        title: "UAT measurement and the Real Power basis",
        statement: "A measured UAT current is accepted for Option 13b only when it was taken at or above the Real Power basis of the generating units entered as associated with the UAT. For a synchronous unit that basis is the elected capability where one is entered, otherwise the reported gross capability. For an asynchronous resource it is the MVA basis times the rated power factor.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Option 13b; design rules, section 9.4",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The measurement and the associated generating units entered on the unit auxiliary transformer.",
    },
    RegisterRow {
        id: "strict-comparison",
        topic: T::OptionsAndCriteria,
        title: "Strict comparison",
        statement: "A setting equal to its limit does not pass. Table 1 says \"shall be set less than\" for impedance and voltage settings and \"greater than\" for overcurrent settings.",
        origin: O::StandardText,
        reference: "Table 1, column Setting Criteria; design rules, section 10.2",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed.",
    },
    RegisterRow {
        id: "verdict-by-any-met-option",
        topic: T::OptionsAndCriteria,
        title: "Verdict over the options",
        statement: "Where no option is elected, the element is compliant when its setting meets at least one option that could be calculated, Option 5b included. The met option with the largest margin is reported as governing. Among equal margins it is the more precise one: a \"c\" option before a \"b\" option, and a \"b\" option before the others.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 10.3 (design decision D1)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "An option elected for the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "ct-rating-multiple-of-programmed-secondary",
        topic: T::SettingsAndRatios,
        title: "Multiples of the CT rating",
        statement: "A setting in multiples of the CT rating refers to the rated current of the relay input. Where that is not entered, it refers to the CT secondary current programmed in the relay.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 11.1",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The input rated current entered for the relay input.",
    },
    RegisterRow {
        id: "delta-ct-overcurrent-by-sqrt3",
        topic: T::SettingsAndRatios,
        title: "Overcurrent pickup on delta-connected CTs",
        statement: "The pickup of an overcurrent element on delta-connected current transformers is converted to primary amperes with the factor 1 divided by the square root of 3. The result is the balanced line current at which the relay current equals the pickup.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 11.2, step 2",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The connection entered for the current transformer.",
    },
    RegisterRow {
        id: "installed-ratios-used",
        topic: T::SettingsAndRatios,
        title: "Installed ratios decide",
        statement: "Where the ratio programmed in the relay differs from the installed CT or VT ratio, the setting is converted to primary quantities through the installed ratio, whatever its stated source. The verdict is formed on that value. It does not wait for the installed ratio to be confirmed.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 11.3, and section 16.1, note 11",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The installed ratio and its stated source on the CT or VT, or the ratio programmed in the relay.",
    },
    RegisterRow {
        id: "distance-tested-along-load-ray",
        topic: T::DistanceElements,
        title: "Test of a distance characteristic",
        statement: "A distance element is tested along the ray at the load angle of the option. It must not operate at any impedance on that ray from the limit outward. For a mho characteristic through the origin this is the formula of the standard's examples.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 12.2",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed.",
    },
    RegisterRow {
        id: "distance-orientation-tested",
        topic: T::DistanceElements,
        title: "Orientation of a distance element",
        statement: "A distance element directional toward the generating units is tested with its characteristic turned by 180 degrees. It leaves the study only when that characteristic cannot operate for exported load. A distance element without a stated direction is tested as entered and reversed. The larger reach along the load ray decides.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, sections 9.1 and 12.1",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The direction entered for the element.",
    },
    RegisterRow {
        id: "restraint-multiplier-from-points",
        topic: T::VoltageDependentOvercurrent,
        title: "Restraint characteristic of a 51V-R",
        statement: "The multiplier of a voltage-restrained overcurrent element (51V-R) at the voltage of the option is read from the entered points of its restraint characteristic by straight lines. Outside the points the first and the last multiplier are held. At a step the lower multiplier is taken.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 13.1, comparison 2",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The restraint characteristic entered for the element.",
    },
    RegisterRow {
        id: "option-5b-test-at-tolerance-limits",
        topic: T::TimeCharacteristicsAndCapability,
        title: "Test of Option 5b",
        statement: "Option 5b is tested with the lowest pickup and the fastest operating time of the tolerance band. Both terms of the time tolerance, the percentage and the fixed time, are applied together. The test is made against the capability of the resources in service at every time up to 900 s. Longer times belong to Exclusion 7.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Option 5b, and Figure A; design rules, sections 14.2 and 14.4",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The tolerances and the time curve of the element, and the capability curves of the resources.",
    },
    RegisterRow {
        id: "custom-curve-not-slower-than-points",
        topic: T::TimeCharacteristicsAndCapability,
        title: "Time curve entered by points",
        statement: "A time curve entered by points is never read as slower than its points. Below the first point the time of the first point is held. Above the last point the element is taken to operate without delay.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 14.1 (custom curves)",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The points of the curve. Entered up to the multiple that the test needs, they remove the assumption.",
    },
    RegisterRow {
        id: "manufacturer-curve-constants",
        topic: T::TimeCharacteristicsAndCapability,
        title: "Curve constants of SEL and GE relays",
        statement: "The operating time of a curve of an SEL or GE family is calculated with the constants of the design rules, section 14.1. They are manufacturer data and are to be verified against the instruction manual of the relay.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 14.1 (design decision D9)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "A time curve entered from the instruction manual, by the constants of its equation or by points.",
    },
    RegisterRow {
        id: "exclusion-3-check",
        topic: T::Exclusions,
        title: "What is checked for Exclusion 3",
        statement: "Exclusion 3 holds when the named distance element is fed from the same current transformers as the fault detector and is compliant, also by an override of the engineer. That the fault detector is employed to supervise that element rests on the justification of the engineer.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Exclusion 3; design rules, section 15, rules 8 and 9",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The exclusion claim of the element, or the supervised element named in it.",
    },
    RegisterRow {
        id: "exclusion-6-check",
        topic: T::Exclusions,
        title: "What is checked for Exclusion 6",
        statement: "For Exclusion 6 the full-load current is the rated armature current of the synchronous units behind the element (nameplate MVA at rated voltage). The two conditions are tested with the lowest pickup and the fastest operating time of the tolerance band.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Exclusion 6; design rules, sections 14.2 and 15",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The exclusion claim, the time curve and the tolerances of the element.",
    },
    RegisterRow {
        id: "exclusion-7-check",
        topic: T::Exclusions,
        title: "What is checked for Exclusion 7",
        statement: "Exclusion 7 is open to a time-delayed overcurrent element at any location, because its text names no equipment. The 15 minutes are tested at the largest limit among the available options of the element, with the lowest pickup and the fastest operating time of the tolerance band.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Exclusion 7; design rules, sections 14.2 and 15",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The exclusion claim, the time curve and the tolerances of the element.",
    },
];

/// The register of the software's assumptions (architecture 22.1), in the
/// order of the table there.
pub fn assumptions_register() -> Vec<Assumption> {
    REGISTER
        .iter()
        .map(|row| Assumption {
            id: row.id.to_string(),
            topic: row.topic,
            title: row.title.to_string(),
            statement: row.statement.to_string(),
            origin: row.origin,
            reference: row.reference.to_string(),
            effect: row.effect,
            extends_table1: row.extends_table1,
            how_to_change: row.how_to_change.to_string(),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Compliance choices (architecture 22.2)
// ---------------------------------------------------------------------------

/// One compliance choice: a point the standard leaves open and the engineer
/// decides for the whole study.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChoiceInfo {
    /// The key of its entry of the basis record is `choice:<id>`.
    pub id: ChoiceId,
    /// The question as the engineer reads it.
    pub question: String,
    /// The field path of the stored selection, for example
    /// `study.capabilitySum` (architecture 19.2). Data for the interface,
    /// never shown as text.
    pub field: String,
    /// The two options.
    pub options: Vec<ChoiceOption>,
    /// The id of the option in effect while the field is not entered.
    pub default_option: String,
    /// Why that option is the default.
    pub default_reason: String,
    /// What the more conservative option changes, with the example of the
    /// design rules where there is one.
    pub conservative_note: String,
    /// The passage of the standard that leaves the point open.
    pub passage: String,
    /// The ids of the Table 1 options the choice acts on, in the order of
    /// Table 1.
    pub affects: Vec<String>,
}

/// One option of a compliance choice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChoiceOption {
    /// The value of the stored field, for example `atFullVoltage`.
    pub id: String,
    /// Short name of the option in the dialog.
    pub label: String,
    /// What the tool does under the option.
    pub statement: String,
    pub origin: AssumptionOrigin,
    pub effect: AssumptionEffect,
    /// True when the tool calculates beyond the literal rows of Table 1
    /// under the option.
    pub extends_table1: bool,
}

struct ChoiceRow {
    field: &'static str,
    options: [OptionRow; 2],
    default_option: &'static str,
    default_reason: &'static str,
    conservative_note: &'static str,
    passage: &'static str,
    affects: &'static [&'static str],
}

struct OptionRow {
    id: &'static str,
    label: &'static str,
    statement: &'static str,
    origin: AssumptionOrigin,
    effect: AssumptionEffect,
    extends_table1: bool,
}

code_table! {
    /// Ids of the compliance choices (architecture 22.2, in the order of the
    /// table there). The value of a row is the content of the choice; the
    /// text is its question.
    ChoiceId, ChoiceRow, CHOICE_ROWS;
    RestrainedOvercurrentVoltage = "restrained-overcurrent-voltage",
    ChoiceRow {
        field: "study.restraintEvaluation",
        options: [
            OptionRow {
                id: "atFullVoltage",
                label: "The pickup setting at 100 % restraint voltage",
                statement: "The pickup setting is compared with the limit.",
                origin: O::StandardWorkedExample,
                effect: E::Neutral,
                extends_table1: false,
            },
            OptionRow {
                id: "atCalculatedVoltage",
                label: "The effective pickup at the voltage of the option",
                statement: "The pickup times the restraint multiplier at the voltage of the option is compared with the limit.",
                origin: O::EngineeringJudgement,
                effect: E::Conservative,
                extends_table1: false,
            },
        ],
        default_option: "atFullVoltage",
        default_reason: "Table 1 states the criterion for the pickup setting. The example calculation for Option 2a of the Application Guidelines, pages 67 and 68, treats 50, 51 and 51V-R alike.",
        conservative_note: "The restraint multiplier never exceeds 1. Example of the design rules, section 10.2: pickup 45000 A, limit 42991 A, restraint multiplier 0.90 at 0.90 per unit voltage. The effective pickup is 40500 A, and the margin of +4.7 % becomes -5.8 %.",
        passage: "Table 1, column Setting Criteria of Options 2a to 2c and 5a.",
        affects: &["2a", "2b", "2c", "5a", "8a", "8b", "8c", "11", "13a", "13b", "15a", "15b", "18"],
    },
    "A voltage-restrained overcurrent element (51V-R): which pickup is compared with the limit?";
    CapabilitySum = "capability-sum",
    ChoiceRow {
        field: "study.capabilitySum",
        options: [
            OptionRow {
                id: "vectorAtRatedPowerFactor",
                label: "Vector sum at rated power factor",
                statement: "The complex powers are added, each resource at its rated power factor, the reactive devices as Reactive Power.",
                origin: O::StandardWorkedExample,
                effect: E::Neutral,
                extends_table1: false,
            },
            OptionRow {
                id: "arithmetic",
                label: "Arithmetic sum",
                statement: "The current magnitudes are added.",
                origin: O::EngineeringJudgement,
                effect: E::Conservative,
                extends_table1: false,
            },
        ],
        default_option: "vectorAtRatedPowerFactor",
        default_reason: "It is the method of the standard's own example calculation for Option 5b (Application Guidelines, pages 79 and 80, Eq. 71 to 76: 102.0 MW + j83.2 Mvar = 131.6 MVA, 3470 A; printed there as 3473 A from rounded values).",
        conservative_note: "On the same example the arithmetic sum gives 3690 A, 6.35 % higher. It is the upper bound, reached with every contribution in phase. It can fail an element that the vector sum passes, and never the reverse.",
        passage: "Table 1, Option 5b, and the example calculation for Option 5b of the Application Guidelines, pages 79 and 80.",
        affects: &["5b"],
    },
    "Option 5b: how are the capabilities of the resources and reactive devices behind the element added?";
    ReactiveDevicesWithSynchronous = "reactive-devices-with-synchronous",
    ChoiceRow {
        field: "study.reactiveWithSynchronous",
        options: [
            OptionRow {
                id: "exclude",
                label: "Left out",
                statement: "Reactive devices behind an element with only synchronous generation in service are not part of the criterion.",
                origin: O::StandardText,
                effect: E::Neutral,
                extends_table1: false,
            },
            OptionRow {
                id: "addAt130Percent",
                label: "Added at 130 %",
                statement: "The rated Reactive Power of reactive devices behind an element with only synchronous generation in service is added as an asynchronous contribution with the 130 % margin, by the vector sum of the design rules, section 9.4.",
                origin: O::EngineeringJudgement,
                effect: E::Conservative,
                extends_table1: false,
            },
        ],
        default_option: "exclude",
        default_reason: "The rows of Table 1 for synchronous generation (Options 1 to 3, 7 to 9 and 14 to 16) name no reactive device. Table 1 names reactive devices in the rows for asynchronous generation only.",
        conservative_note: "Example: a 1x1 combined cycle plant with a shared generator bus and reactive devices of 20 Mvar on that bus. The limit of Option 8a rises from 7704.9 A to 8687 A.",
        passage: "Table 1, Options 1 to 3, 7 to 9 and 14 to 16, and Attachment 1, Generators.",
        affects: &["1a", "1b", "1c", "2a", "2b", "2c", "7a", "7b", "7c", "8a", "8b", "8c", "9a", "9b", "9c", "14a", "14b", "15a", "15b", "16a", "16b"],
    },
    "Static or dynamic reactive devices behind an element that has only synchronous generation behind it: are they part of the criterion?";
    ParallelExportPaths = "parallel-export-paths",
    ChoiceRow {
        field: "study.parallelExportPaths",
        options: [
            OptionRow {
                id: "allConnectedGeneration",
                label: "All connected generation",
                statement: "The element is evaluated for all generation connected to it without passing through the Transmission system, as with every other path out of service.",
                origin: O::EngineeringJudgement,
                effect: E::Conservative,
                extends_table1: true,
            },
            OptionRow {
                id: "notEvaluated",
                label: "Not evaluated",
                statement: "The element is flagged \"not supported\". The engineer names the generation or the criterion by an override.",
                origin: O::StandardText,
                effect: E::Neutral,
                extends_table1: false,
            },
        ],
        default_option: "allConnectedGeneration",
        default_reason: "Figure 2 of the Application Guidelines, pages 26 and 27, places these relays under Options 14 to 19. From the one-line diagram alone it is the one criterion that can be calculated. It is never less restrictive than a share.",
        conservative_note: "The default is itself the more conservative option. The diagram allows one calculation only, and the other option is the flag.",
        passage: "Attachment 1, Multiple Lines, and Figure 2 of the Application Guidelines, pages 26 and 27.",
        affects: &["14a", "14b", "15a", "15b", "16a", "16b", "17", "18", "19"],
    },
    "An element on one of several paths between the GSU and the Transmission system (two generator tie lines, a closed tie between blocks): which generation is it evaluated for?";
}

/// The compliance choices (architecture 22.2), in the order of the table
/// there.
pub fn choices() -> Vec<ChoiceInfo> {
    CHOICE_ROWS
        .iter()
        .map(|(id, row, question)| ChoiceInfo {
            id: *id,
            question: question.to_string(),
            field: row.field.to_string(),
            options: row
                .options
                .iter()
                .map(|option| ChoiceOption {
                    id: option.id.to_string(),
                    label: option.label.to_string(),
                    statement: option.statement.to_string(),
                    origin: option.origin,
                    effect: option.effect,
                    extends_table1: option.extends_table1,
                })
                .collect(),
            default_option: row.default_option.to_string(),
            default_reason: row.default_reason.to_string(),
            conservative_note: row.conservative_note.to_string(),
            passage: row.passage.to_string(),
            affects: row.affects.iter().map(|id| id.to_string()).collect(),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Selections made through inputs (architecture 22.3)
// ---------------------------------------------------------------------------

/// One input of the closed list of the inputs that are selections of the
/// engineer on which a result rests.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BasisInputInfo {
    /// Kebab-case. The key of its entry of the basis record is `input:<id>`.
    pub id: String,
    /// Short title for lists.
    pub title: String,
    /// What the engineer selected by the input, in full sentences.
    pub statement: String,
    /// The field paths that hold the selection, in the grammar of
    /// architecture 19.1, relative to the node or to the element. Data for
    /// the interface, never shown as text.
    pub fields: Vec<String>,
    /// The passage of the standard, where there is one, and the section of
    /// the design rules.
    pub reference: String,
}

struct BasisInputRow {
    id: &'static str,
    title: &'static str,
    statement: &'static str,
    fields: &'static [&'static str],
    reference: &'static str,
}

/// The closed list, in the order of the table of architecture 22.3.
const BASIS_INPUTS: &[BasisInputRow] = &[
    BasisInputRow {
        id: "transformer-role-other",
        title: "Transformer that supplies load only",
        statement: "The engineer gave this transformer the role of a transformer that supplies load only. It is no unit auxiliary transformer and is no part of the path of a generating unit.",
        fields: &["component.role"],
        reference: "Design rules, section 4.2",
    },
    BasisInputRow {
        id: "impedance-resistance",
        title: "Resistance of an impedance entered as Z only",
        statement: "For a transformer impedance entered as Z only the engineer selected how the resistance is obtained: the typical X/R for the cooling class, or a pure reactance.",
        fields: &["component.impedance.entry.resistance", "component.z12.entry.resistance", "component.z13.entry.resistance", "component.z23.entry.resistance"],
        reference: "Design rules, section 8.4 (design decision D3)",
    },
    BasisInputRow {
        id: "elected-mw",
        title: "Real Power elected for a synchronous unit",
        statement: "The engineer entered an elected Real Power for the unit. It is the Real Power basis in place of the gross MW capability reported to the Transmission Planner.",
        fields: &["component.electedMw"],
        reference: "Attachment 1, Generators; design rules, section 4.1, item 2",
    },
    BasisInputRow {
        id: "reported-mva",
        title: "Reported capability of an asynchronous resource",
        statement: "The engineer entered the capability reported to the Transmission Planner. The MVA basis is the larger of it and the aggregate nameplate.",
        fields: &["component.reportedMva"],
        reference: "Attachment 1, Generators; design rules, section 4.1, item 3",
    },
    BasisInputRow {
        id: "simulation-bounds-every-configuration",
        title: "Simulation result without a configuration",
        statement: "The engineer entered a simulation result without naming a configuration and states by it that the result bounds every configuration. It is used for every configuration that has no result of its own.",
        fields: &["simulations[].configurationId"],
        reference: "Design rules, section 8.7, rule 2 (design decision D7)",
    },
    BasisInputRow {
        id: "capability-curve-interpolation",
        title: "Interpolation of a capability curve",
        statement: "Between the entered points the capability of the resource is read as the engineer selected: as a step, the multiple of the last point at or before the time, or by straight lines on log-log axes.",
        fields: &["component.capabilityCurve.interpolation"],
        reference: "Design rules, section 14.3, item 2",
    },
    BasisInputRow {
        id: "delta-ct-conversion",
        title: "Conversion on delta-connected CTs",
        statement: "For a distance or voltage-dependent element on delta-connected current transformers the engineer entered the factor, and for a distance element the angle, that relate the setting to primary quantities. The tool neither derives nor verifies them.",
        fields: &["deltaCtConversion.factor", "deltaCtConversion.angleDeg"],
        reference: "Design rules, section 11.2",
    },
    BasisInputRow {
        id: "installed-ratio-source",
        title: "Source of an installed ratio that differs from the programmed ratio",
        statement: "The ratio programmed in the relay differs from the installed ratio of this CT or VT. The verdict uses the installed ratio. The entry gives the source that the engineer stated for the installed ratio. A source stated as not verified says that nobody confirmed the value the verdict rests on.",
        fields: &["component.basis.source"],
        reference: "Design rules, section 11.3, and section 16.1, note 11",
    },
];

/// The inputs that the basis record lists (architecture 22.3), in the order
/// of the table there.
pub fn basis_inputs() -> Vec<BasisInputInfo> {
    BASIS_INPUTS
        .iter()
        .map(|row| BasisInputInfo {
            id: row.id.to_string(),
            title: row.title.to_string(),
            statement: row.statement.to_string(),
            fields: row.fields.iter().map(|field| field.to_string()).collect(),
            reference: row.reference.to_string(),
        })
        .collect()
}
