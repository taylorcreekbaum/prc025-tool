//! Catalogue content of the basis record (architecture 22): the register of
//! the software's assumptions with its topics (22.1), the compliance choices
//! (22.2) and the closed list of the inputs that the record lists (22.3).
//! The user interface and the report read all of it through
//! [`catalog`](crate::catalog::catalog).
//!
//! Every text below is read by the user and by the auditor. It is the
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
    /// Engineering judgement where the requirement, Attachment 1 and Table 1
    /// are silent or do not decide the point.
    EngineeringJudgement,
}

/// Origin of an entry of the basis record (architecture 22, field `origin`
/// of `BasisEntry`): the three origins of what the software states, and the
/// choice of the user for what the user selected or entered. No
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
    /// Engineering judgement where the requirement, Attachment 1 and Table 1
    /// are silent or do not decide the point.
    EngineeringJudgement,
    /// A selection or an entry of the user in the project.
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
/// relative to the literal text of the standard or, where that text is
/// silent, to the method of its worked example.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AssumptionEffect {
    /// Gives the more restrictive setting limit or withholds a pass.
    Conservative,
    /// No effect on the limit, or the standard has neither a text nor a
    /// worked example to compare with.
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
    /// True when the element is evaluated although no row of Table 1 is
    /// written for its relay type at its location or for its arrangement. An
    /// entry that only says how a quantity inside a written row is obtained
    /// is not marked.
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
        id: "outside-table-1-by-location",
        topic: T::ScopeAndTopology,
        title: "Elements outside Table 1 by their location",
        statement: "An element receives the status \"Not applicable\" in two cases. In the first it is on the low-voltage side of a unit auxiliary transformer. In the second no generating unit and no high-voltage terminal of a unit auxiliary transformer is behind its current transformers. Nothing is calculated for such an element.",
        origin: O::EngineeringJudgement,
        reference: "Applicability 4.2 (Facilities); Application Guidelines, Options 13a and 13b, page 48 (relays on the low-voltage side of a unit auxiliary transformer); design rules, section 6, rows 1 and 5, and section 16.1",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The drawing, or an override of the element with the application (design rules, section 16.4).",
    },
    RegisterRow {
        id: "outside-table-1-by-direction",
        topic: T::ScopeAndTopology,
        title: "Elements outside Table 1 by their direction",
        statement: "An element other than a distance element that is directional toward the generating units receives the status \"Not applicable\". At a unit auxiliary transformer an element that is directional away from the transformer receives it as well. The direction is the one entered for the element. Nothing is calculated for such an element.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, column Relay Type (directional toward the Transmission system); Application Guidelines, pages 25 and 27 (a relay directional toward the generator); design rules, section 9.1, and section 16.1",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The direction entered for the element.",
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
        id: "asynchronous-criterion-at-rated-power-factor",
        topic: T::GenerationAndConfigurations,
        title: "Real Power and Reactive Power of an asynchronous resource",
        statement: "The criterion of an asynchronous resource is formed at its MVA basis and its rated power factor. The Real Power is the MVA basis times the rated power factor. The Reactive Power is the MVA basis times the sine of the power factor angle, taken as supplied to the system. The rated Reactive Power of the reactive devices behind the element is added to it.",
        origin: O::StandardWorkedExample,
        reference: "Table 1, Options 4 and 5a (at rated power factor); Application Guidelines, example calculations for Options 4 and 5a, pages 75 to 79; design rules, section 4.1, item 3, and section 9.4",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The rated power factor of the asynchronous resource.",
    },
    RegisterRow {
        id: "synchronous-condenser-as-static-device",
        topic: T::GenerationAndConfigurations,
        title: "Synchronous condenser",
        statement: "A synchronous condenser is treated like a static reactive device. It contributes its rated Reactive Power and is no generating unit. The standard does not name it. Table 1 includes any static or dynamic reactive power devices in the rows for asynchronous generation, and the tool takes the condenser as such a device. The Reactive Power criterion of a synchronous generating unit, 150 % of its nameplate MW, is not applied to it.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Options 4, 5a, 5b, 10 to 12 and 17 to 19 (static or dynamic reactive power devices); design rules, section 4.1, item 6",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The rated Reactive Power of the device. A higher value is entered where the machine is to count for more than its rating.",
    },
    RegisterRow {
        id: "reactive-devices-in-every-configuration",
        topic: T::GenerationAndConfigurations,
        title: "Reactive devices in every configuration",
        statement: "A reactive device has no in-service state. Where reactive devices are part of the criterion, every device behind the element enters at its rated Reactive Power in every operating configuration, whichever units are in service.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Options 4 and 5a (including the Mvar output of any static or dynamic reactive power devices); design rules, section 5.6, and section 7, item 11",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The rated Reactive Power of the reactive device, or the drawing.",
    },
    RegisterRow {
        id: "loads-not-subtracted",
        topic: T::GenerationAndConfigurations,
        title: "Plant load is not subtracted",
        statement: "Loads are never subtracted from the generation behind an element. The auxiliary load supplied through a unit auxiliary transformer is not subtracted either. The criterion is formed from the gross capability of the generating units behind the element.",
        origin: O::StandardText,
        reference: "Table 1, Options 7a and 14a (100 % of the aggregate generation gross MW reported to the Transmission Planner); design rules, section 4.1, item 7 (design decision D2)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed. A criterion net of load is entered in an override of the element, with its reason (design rules, section 16.4).",
    },
    RegisterRow {
        id: "in-service-units-at-full-criterion",
        topic: T::GenerationAndConfigurations,
        title: "Units in service at their full criterion",
        statement: "In every operating configuration each unit in service is taken at its full Reactive Power criterion and, unless the user entered another Real Power for it in that configuration, at its full Real Power basis, all at the same time. A Real Power that the user entered for a synchronous unit in one configuration is used in that configuration alone and is listed with its reference. It is the user's statement that the unit cannot reach its reported capability in that configuration, and the criterion is then lower than at the reported capability.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Generators (the maximum gross Real Power capability reported to the Transmission Planner); Table 1, Options 7a to 9c and 14a to 16b (the aggregate generation); design rules, section 7, item 6 (design decision D2)",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The Real Power entered for a unit in an operating configuration. Which units are in service together is changed by the operating configurations.",
    },
    RegisterRow {
        id: "most-restrictive-configuration-governs",
        topic: T::GenerationAndConfigurations,
        title: "The most restrictive configuration governs",
        statement: "Every option is calculated for every operating configuration that is evaluated for the element. The result of the option is that of the configuration with the smallest margin. It is not always the configuration with the most units in service. An option is met only when it is met in every one of these configurations. An option that cannot be calculated in one of them is not available. A configuration that the user de-selected is not evaluated, and the tool adds none in its place. A warning says when none of the configurations evaluated has all units behind the element in service at their full Real Power basis, the generation that Table 1 names.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Options 7a to 9c and 14a to 16b (the aggregate generation); design rules, section 7, items 10 and 14, and sections 10.1 and 10.2 (design decision D2)",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The operating configurations of the study.",
    },
    RegisterRow {
        id: "asynchronous-resources-in-service-together",
        topic: T::GenerationAndConfigurations,
        title: "Asynchronous resources as one group",
        statement: "The asynchronous resource symbols of a plant are taken in service or out of service together, as one group. Every operating configuration of the synchronous units is evaluated with the group in service and with the group out of service, unless the user de-selects one of the two. A configuration with only a part of the resources in service is not evaluated.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Options 4, 5a, 10 to 12 and 17 to 19, which state the asynchronous criteria for the maximum aggregate nameplate MVA; design rules, section 7, item 3",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed. The group as a whole is kept in service, or taken out of service, by the operating configurations. Where a part of the resources runs alone, the voltage of that case is entered in an override of the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "nominal-voltage-is-system-nominal",
        topic: T::Voltage,
        title: "Nominal voltage",
        statement: "The nominal voltage of Table 1 is the system nominal voltage entered in the drawing. It is never the rated or tap voltage of a transformer winding. For a relay on the generator side of the GSU it is the nominal voltage entered at the high-voltage terminals of the GSU. For a relay on the Elements that connect the GSU to the Transmission system it is the nominal voltage entered at the relay location. Option 13a is the exception: Table 1 writes it for the winding nominal voltage of the unit auxiliary transformer.",
        origin: O::StandardWorkedExample,
        reference: "Table 1, column Bus Voltage; Application Guidelines, example calculations, input values, page 57, and Option 2a, pages 67 and 68; design rules, section 8.1",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The nominal voltage entered for the bus, the line or the grid symbol. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "ratio-chain-through-every-transformer",
        topic: T::Voltage,
        title: "Ratio chain",
        statement: "The voltage at a relay on the generator side of the GSU is referred through the in-service ratio of every transformer between the relay and the GSU, the GSU included. The voltage rise across the transformers between the relay and the GSU is neglected, which gives the lower voltage. Table 1 names the GSU turns ratio only. A line or a cable has no impedance in the tool. No voltage drop and no loss is calculated along it.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, column Bus Voltage (the turns ratio of the generator step-up transformer); design rules, sections 4.3, 8.2 and 8.5",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The rated voltages and the tap changer data of the transformers. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "ltc-at-lowest-voltage-end",
        topic: T::Voltage,
        title: "On-load tap changer",
        statement: "An on-load tap changer on the GSU is taken at the tap that gives the lowest generator bus voltage, as Attachment 1 requires. The tool treats an on-load tap changer on a transformer between the relay and the GSU in the same way: it is taken at the end of its range that gives the lowest voltage at the relay. The standard does not state this for such a transformer.",
        origin: O::StandardText,
        reference: "Attachment 1, Transformers (the tap that results in the lowest generator bus voltage); design rules, section 8.3, item 3",
        effect: E::Conservative,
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
        reference: "Attachment 1, Transformers (the nameplate impedance at the nominal turns ratio); Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65; design rules, section 8.5 (per-unit system)",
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
        reference: "Table 1, Options 1b, 2b, 7b, 8b and 9b (the calculated generator bus voltage; the method of the standard is written for one unit behind one transformer); design rules, section 8.5 (flow; transformers and units of the calculation), and section 7, item 7 (design decision D2)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The operating configurations of the study. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "closed-form-calculated-voltage",
        topic: T::Voltage,
        title: "Closed form of the calculated voltage",
        statement: "The calculated voltage of a two-winding GSU is the exact solution of the voltage equation, in closed form. The iteration of the standard's own example is not used. That iteration starts at 0.95 per unit and stops below 1 % change. On the Option 1b example of the standard the closed form gives 0.999615 per unit and that iteration gives 0.999610 per unit. The standard prints 0.9998 per unit there, from rounded intermediate values. At the largest load the transformer can carry the two solutions of the equation fall together, and beyond it there is none. The tool gives no voltage at that load, beyond it, or within about one part in a million below it, where the computer arithmetic no longer gives the voltage reliably. The option is then not available.",
        origin: O::EngineeringJudgement,
        reference: "Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65 (the iteration); design rules, section 8.5 (method and limiting load; design decision D5)",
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
        statement: "Where the user selects the typical X/R for an impedance entered as Z only, the ratio is read from the medium curve of IEEE C37.010-2016, Figure 30. That figure shows a band between a low and a high curve, and the IEEE standard names no typical value within it. Reading the medium curve is a choice of the tool. At 5, 20, 100 and 400 MVA the low curve reads about 5.3, 8.6, 20.7 and 35.3, the medium curve 11.0, 18.0, 32.3 and 46.7, and the high curve about 17.0, 25.3, 43.9 and 57.0. A lower X/R gives a higher calculated voltage. The curve is read at the MVA base times a multiplier for the cooling class, by linear interpolation in the logarithm of the MVA. The multiplier is 1.67 for the cooling class ONAN, 1.33 for ONAF below 16 MVA and 1.25 from 16 MVA, and 1.00 for OFAF. It refers the base to the forced-oil-and-air rating of the transformer, which is 1.67 times its self-cooled rating. The class to select is the one to which the MVA base belongs. That is ONAN for the self-cooled rating and ONAF for the first forced-cooled rating. It is OFAF for the highest rating of a transformer with two forced-cooled stages, whatever the nameplate calls that stage, and for a transformer that has forced cooling only, such as ODAF or OFWF. The curve is not meant for a dry-type transformer or for one built with a special impedance. For these the resistance is entered, or pure reactance is selected. Outside 2.5 to 500 MVA the end value is held. The curve is for 60 Hz. The tool read the 24 points of the curve from the published figure, with an accuracy of about 0.2 in X/R; the IEEE standard gives the curve as a figure and tabulates no values. The figure was read twice, independently, and the two readings agree within 0.12. The points are typical values and not data of the transformer. The user who selects the typical X/R for a transformer accepts them for it. The document of the engineering assumptions and compliance choices of the tool prints the points, so that they can be checked against the figure, and the result shows the MVA at which the curve was read and the X/R used for every transformer that uses it. With a resistance the calculated voltage is higher than with a pure reactance, the method of the standard's example: by 0.2 % on that example. The current limit is then 0.2 % lower and the impedance limit 0.4 % higher.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Transformers (the nameplate impedance); Application Guidelines, example calculations for Options 1b and 7b, page 62 (Eq. 13, the impedance used as a reactance); IEEE Std C37.010-2016, clause 5.3.2, Table 23 (page 87), Table 25 (page 88) and Figure 30 (page 89); design rules, section 8.4 (design decision D3)",
        effect: E::LessConservative,
        extends_table1: false,
        how_to_change: "The impedance of the transformer: the resistance and the reactance, or the impedance and the X/R ratio, are entered. Pure reactance gives the lowest calculated voltage.",
    },
    RegisterRow {
        id: "simulation-at-real-power-basis",
        topic: T::Voltage,
        title: "Simulation result and the Real Power basis",
        statement: "A simulation result is used only when the Real Power before field forcing entered with it is at or above the Real Power basis of the synchronous units in service behind the element. For a synchronous unit that basis is the elected capability where one is entered, otherwise the reported gross capability; where the user entered a Real Power for the unit in an operating configuration, it is that value in that configuration. The Application Guidelines name the capability reported to the Transmission Planner as the initial condition. A result taken at a lower Real Power is not used, and the option is not calculated.",
        origin: O::EngineeringJudgement,
        reference: "Application Guidelines, Synchronous Generator Simulation Criteria, page 32; design rules, section 8.7",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The simulation result and its Real Power before field forcing.",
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
        statement: "A simulated Reactive Power and voltage are used only at the place where they were taken. For Options 14b, 15b and 16b that place is the high side of the GSU when the high-voltage terminal of a GSU is reached from the current transformers of the element without passing through a line. Otherwise it is the remote end of the line. An override that applies an option of the other side of the GSU to the element does not change the place: the result is one taken where the relay is.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Options 14b, 15b and 16b (the simulated line voltage at the relay location); Application Guidelines, example calculations for Option 14b, pages 100 to 103; design rules, section 8.7 (place of the relay)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The location stated for the simulation result. A result for the other place is entered as such.",
    },
    RegisterRow {
        id: "hybrid-voltage-of-synchronous-option",
        topic: T::Voltage,
        title: "Voltage in a hybrid application",
        statement: "In a hybrid application, with synchronous and asynchronous generation combined, the bus voltage of the option for synchronous generation is used in every operating configuration. Attachment 1 requires that voltage where both types are combined. The tool keeps it in a configuration in which only asynchronous units are in service behind the element, where the option for asynchronous generation alone would use 1.0 per unit.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Generators (synchronous and asynchronous generator types combined); design rules, section 9.4",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The operating configurations of the study, or an override of the element with the application (design rules, section 16.4).",
    },
    RegisterRow {
        id: "limit-from-criterion-and-voltage",
        topic: T::OptionsAndCriteria,
        title: "How a limit is formed",
        statement: "All quantities are those of a balanced three-phase load. Voltages are line-to-line and powers are three-phase. The current limit is the apparent power of the criterion divided by the product of the square root of 3 and the voltage of the option. The impedance limit is the square of that voltage divided by the apparent power of the criterion, at the angle of the criterion.",
        origin: O::StandardWorkedExample,
        reference: "Application Guidelines, example calculations for Options 1a and 2a, pages 59, 60, 67 and 68; design rules, sections 8 and 9.4",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed.",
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
        origin: O::EngineeringJudgement,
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
        statement: "A setting equal to its limit does not pass. Table 1 says \"shall be set less than\" for impedance and voltage settings and \"greater than\" for overcurrent settings. The comparison is made on primary values that are not rounded. A setting that differs from its limit by less than 0.0000000001 % of the limit counts as equal to it and does not pass: a difference that small is rounding of the computer arithmetic. The examples of the standard round intermediate values, so a hand calculation can differ in the last digits. Where a setting and its limit would print alike, both are printed with more decimals.",
        origin: O::StandardText,
        reference: "Table 1, column Setting Criteria; design rules, sections 9.4, 10.2 and 17.4",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed.",
    },
    RegisterRow {
        id: "time-delay-not-credited",
        topic: T::OptionsAndCriteria,
        title: "Time delay gives no relief",
        statement: "The comparison of an option is made on the reach, the pickup or the voltage control setting of the element, whatever its time delay. A time dial, a definite time delay or a zone timer changes the outcome of no option other than Option 5b. The operating time decides in three places only: the test of Option 5b and the checks of Exclusions 6 and 7.",
        origin: O::StandardText,
        reference: "Table 1, column Setting Criteria; Application Guidelines, page 30 (field-forcing may last longer than the time delay of the relay); design rules, sections 9.1 and 10.2",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed. For a time-delayed overcurrent element that allows an operator 15 minutes or more to respond, Exclusion 7 is claimed.",
    },
    RegisterRow {
        id: "verdict-by-any-met-option",
        topic: T::OptionsAndCriteria,
        title: "Verdict over the options",
        statement: "Where no option is elected, the element is compliant when its setting meets at least one option that could be calculated, Option 5b included. The met option with the largest margin is reported as governing. Among equal margins it is the more precise one: a \"c\" option before a \"b\" option, and a \"b\" option before the others. Where an option is elected, that option alone decides. An elected option that is not met makes the element non-compliant, also when another option is met.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Introduction (one of the Options of Table 1 is used for each element); design rules, section 10.3 (design decision D1)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "An option elected for the element (design rules, section 16.4).",
    },
    RegisterRow {
        id: "setting-compared-as-set",
        topic: T::SettingsAndRatios,
        title: "Setting compared as set",
        statement: "Under every option except Option 5b the setting is compared with the limit as it is set. The pickup tolerance and the time tolerance of the relay are not applied. No allowance is made for the measuring accuracy of the relay or for the accuracy of the current and voltage transformers. A setting is converted to primary quantities through the installed ratios alone.",
        origin: O::StandardWorkedExample,
        reference: "Table 1, column Setting Criteria; Application Guidelines, example calculations for Options 1a and 2a, pages 59, 60, 67 and 68; design rules, sections 10.2, 11.2 and 14.2",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "Fixed. The user allows for tolerance in the setting itself.",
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
        statement: "A distance element is tested along the ray at the load angle of the option, in primary ohms. It must not operate at any impedance on that ray from the limit outward. For a mho characteristic through the origin this is the formula of the standard's examples. An offset, a lens angle, blinders and load encroachment are part of the characteristic and are tested as entered. A point on the boundary of the characteristic counts as a point where the element operates, and a load exactly on a limit of a load-encroachment region is not blocked. No other load level and no other power factor is tested. A warning says when the governing option is met only by such a shape, or by a quadrilateral or polygon characteristic.",
        origin: O::EngineeringJudgement,
        reference: "Application Guidelines, example calculations for Options 1a and 1b, pages 60 and 64 (Eq. 8 and Eq. 23), and page 34 (reshaped characteristics); design rules, sections 12.1, 12.2 and 12.3",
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
        reference: "Table 1, relay type of Options 1, 4, 7, 10, 14 and 17 (directional toward the Transmission system); Application Guidelines, page 27 (a relay directional toward the generator); design rules, sections 9.1 and 12.1",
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
        statement: "Option 5b is tested with the lowest pickup and the fastest operating time of the tolerance band. Table 1 requires the test at the lower tolerance. Applying both terms of the time tolerance together, the percentage and the fixed time, is a rule of the tool, and so is the end of the test at 900 s. Longer times belong to Exclusion 7. Where the pickup tolerance is a band that lies above the setting, the user enters whether the published time curve is drawn in multiples of the setting or in multiples of the current at which the unit picks up. That depends on the manufacturer, and the tool takes neither as a default. The test is made against the capability of the resources in service: at every point of the capability curves and at 900 s. Where a capability curve is read as a step, this covers every time. Where it is read by straight lines on log-log axes, 16 further times are tested in each interval of the curve. The test is then a sampling.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Option 5b, and Figure A; design rules, sections 14.2 and 14.4",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The tolerances and the time curve of the element, and the capability curves of the resources.",
    },
    RegisterRow {
        id: "capability-in-multiples-of-basis-current",
        topic: T::TimeCharacteristicsAndCapability,
        title: "Base of a capability curve",
        statement: "The capability curve of an asynchronous resource is read in multiples of the current of the resource at its MVA basis and at the voltage of Option 5b. A multiple below 1.0 is not accepted, because the resource delivers that current continuously. A curve whose multiples rise with time is not accepted either. A manufacturer curve on another base is converted before it is entered.",
        origin: O::EngineeringJudgement,
        reference: "Table 1, Option 5b, and Figure A; design rules, section 14.3, items 2 and 4",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The points of the capability curve of the resource.",
    },
    RegisterRow {
        id: "custom-curve-not-slower-than-points",
        topic: T::TimeCharacteristicsAndCapability,
        title: "Time curve entered by points",
        statement: "A time curve entered by points is never read as slower than its points. Below the first point the time of the first point is held. Above the last point the element is taken to operate without delay. Fastest points entered beside the curve are read in the same way, and the time tolerance of the element is applied to them as to every other time.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 14.1 (custom curves)",
        effect: E::Conservative,
        extends_table1: false,
        how_to_change: "The points of the curve. Entered up to the multiple that the test needs, they remove the assumption.",
    },
    RegisterRow {
        id: "manufacturer-curve-constants",
        topic: T::TimeCharacteristicsAndCapability,
        title: "Manufacturer curve constants and relay presets",
        statement: "The operating time of a curve of an SEL or GE family is calculated with the constants of the design rules, section 14.1. They are manufacturer data and are to be verified against the instruction manual of the relay. The relay presets of the tool are manufacturer data of the same kind and are not verified either. A preset fills in the setting units, the form of the offset and the restraint characteristic of a relay family. These values are then inputs of the study like any other and are to be checked against the instruction manual.",
        origin: O::EngineeringJudgement,
        reference: "Design rules, section 14.1 (design decision D9)",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "A time curve entered from the instruction manual, by the constants of its equation or by points.",
    },
    RegisterRow {
        id: "exclusions-claimed-not-verified",
        topic: T::Exclusions,
        title: "Exclusions that the tool cannot check",
        statement: "Exclusions 1, 2, 4 and 5 cannot be checked from the drawing and the settings. The tool accepts such a claim when the user has entered a justification and an evidence reference. It reports the claim as \"claimed, not verified by the tool\". The element is then excluded and receives no verdict. Exclusion 8 rests on the statement of the user that the trip unit is non-adjustable.",
        origin: O::EngineeringJudgement,
        reference: "Attachment 1, Exclusions 1, 2, 4, 5 and 8; design rules, section 15",
        effect: E::Neutral,
        extends_table1: false,
        how_to_change: "The exclusion claim of the element, or the statement on the trip unit.",
    },
    RegisterRow {
        id: "exclusion-3-check",
        topic: T::Exclusions,
        title: "What is checked for Exclusion 3",
        statement: "Exclusion 3 holds when the named distance element is fed from the same current transformers as the fault detector and is compliant, also by an override of the user. That the fault detector is employed to supervise that element rests on the justification of the user.",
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
        statement: "Exclusion 6 is accepted for a time overcurrent element (51) at a synchronous generating unit with an extremely inverse curve. The full-load current is the rated armature current of the synchronous units behind the element (nameplate MVA at rated voltage). Two conditions are tested with the lowest pickup and the fastest operating time of the tolerance band: no operation below 115 % of that current, and an operating time of 7 s or more at 218 %. With a pickup band above the setting the time curve is read in the multiples that the user entered for it: of the setting, or of the current at which the unit picks up. Where the lowest pickup equals the current of the time test, the test does not pass. A claim on any other element is an error, and that element is incomplete.",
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
        statement: "Exclusion 7 is open to a time-delayed overcurrent element at any location, because its text names no equipment. The 15 minutes are tested at the largest limit among the available options of the element, with the lowest pickup and the fastest operating time of the tolerance band. With a pickup band above the setting the time curve is read in the multiples that the user entered for it: of the setting, or of the current at which the unit picks up. Where the lowest pickup equals that limit, the test does not pass.",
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

/// One compliance choice: a point the standard leaves open and the user
/// decides for the whole study.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChoiceInfo {
    /// The key of its entry of the basis record is `choice:<id>`.
    pub id: ChoiceId,
    /// The question as the user reads it.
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
    /// True when, under the option, the element is evaluated although no row
    /// of Table 1 is written for its arrangement.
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
        conservative_note: "On the same example the arithmetic sum gives 3690 A, 6.35 % higher. It is the upper bound, reached with every contribution in phase. It can fail an element that the vector sum passes, and never the reverse. The text of the Application Guidelines for Option 5b, page 42, speaks of summing the total current capability. The arithmetic sum is the literal reading of that text.",
        passage: "Table 1, Option 5b; Application Guidelines, Option 5b, page 42 (the total current capability is summed); and the example calculation for Option 5b, pages 79 and 80, which adds the complex powers.",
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
        conservative_note: "Example: the unit of the standard's examples (903 MVA, 0.85 power factor, 700 MW, 20.81 kV under Option 8a) with reactive devices of 20 Mvar on its bus. The limit of Option 8a rises from 42991 A to 43609 A, by 1.4 %.",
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
                statement: "The element is flagged \"not supported\". The user names the generation or the criterion by an override.",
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
/// user on which a result rests.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BasisInputInfo {
    /// Kebab-case. The key of its entry of the basis record is `input:<id>`.
    pub id: String,
    /// Short title for lists.
    pub title: String,
    /// What the user selected by the input, in full sentences.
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
        id: "transformer-role-uat",
        title: "Transformer entered as a unit auxiliary transformer",
        statement: "The user gave this transformer the role of a unit auxiliary transformer. The standard applies to a transformer whose loss takes one or more generating units out of service, directly or by a transfer trip; the user may also select this role where the standard does not decide. A relay at its high-voltage terminals is evaluated under Options 13a and 13b.",
        fields: &["component.role"],
        reference: "PRC-025-2, Applicability 4.2.3 and its footnote; design rules, section 4.2",
    },
    BasisInputRow {
        id: "transformer-role-other",
        title: "Transformer that supplies load only",
        statement: "The user gave this transformer the role of a transformer that supplies load only: its loss takes no generating unit out of service. It is no unit auxiliary transformer and is no part of the path of a generating unit.",
        fields: &["component.role"],
        reference: "PRC-025-2, Applicability 4.2.3 and its footnote; design rules, section 4.2",
    },
    BasisInputRow {
        id: "impedance-resistance",
        title: "Resistance of an impedance entered as Z only",
        statement: "For a transformer impedance entered as Z only the user selected how the resistance is obtained: the typical X/R for the cooling class, or a pure reactance. The typical X/R is a typical value that the tool read from a published curve and no data of the transformer: the user who selects it accepts it for the transformer. With a resistance the calculated voltage is higher than with a pure reactance. A pure reactance is the method of the standard's example calculation.",
        fields: &["component.impedance.entry.resistance", "component.z12.entry.resistance", "component.z13.entry.resistance", "component.z23.entry.resistance"],
        reference: "Design rules, section 8.4 (design decision D3)",
    },
    BasisInputRow {
        id: "elected-mw",
        title: "Real Power elected for a synchronous unit",
        statement: "The user entered an elected Real Power for the unit. It is the Real Power basis in place of the gross MW capability reported to the Transmission Planner. It is never below the reported capability: a lower value is an error, and without the reported capability entered beside it no basis is formed.",
        fields: &["component.electedMw"],
        reference: "Attachment 1, Generators; design rules, section 4.1, item 2",
    },
    BasisInputRow {
        id: "reported-mva",
        title: "Reported capability of an asynchronous resource",
        statement: "The user entered the capability reported to the Transmission Planner. The MVA basis is the larger of it and the aggregate nameplate.",
        fields: &["component.reportedMva"],
        reference: "Attachment 1, Generators; design rules, section 4.1, item 3",
    },
    BasisInputRow {
        id: "simulation-bounds-every-configuration",
        title: "Simulation result without a configuration",
        statement: "The user entered a simulation result without naming a configuration and states by it that the result bounds every configuration. It is used for every configuration that has no result of its own.",
        fields: &["simulations[].configurationId"],
        reference: "Design rules, section 8.7, rule 2 (design decision D7)",
    },
    BasisInputRow {
        id: "capability-curve-interpolation",
        title: "Interpolation of a capability curve",
        statement: "Between the entered points the capability of the resource is read as the user selected: as a step, the multiple of the last point at or before the time, or by straight lines on log-log axes. With straight lines the test of Option 5b is made at sampled times.",
        fields: &["component.capabilityCurve.interpolation"],
        reference: "Design rules, section 14.3, item 2",
    },
    BasisInputRow {
        id: "curve-multiples-of",
        title: "What a time curve is drawn against",
        statement: "The pickup band of this element lies above its setting: the unit does not pick up at the setting, but at a current above it. The user entered what the published time curve is drawn against: multiples of the setting, or multiples of the current at which the unit picks up. That depends on the manufacturer, and the tool takes neither as a default. Counted from the current at which the unit picks up, every time read from the curve is longer than counted from the setting.",
        fields: &["pickupTolerance.curveMultiplesOf"],
        reference: "Design rules, section 14.2",
    },
    BasisInputRow {
        id: "delta-ct-conversion",
        title: "Conversion on delta-connected CTs",
        statement: "For a distance or voltage-dependent element on delta-connected current transformers the user entered the factor, and for a distance element the angle, that relate the setting to primary quantities. The tool neither derives nor verifies them.",
        fields: &["deltaCtConversion.factor", "deltaCtConversion.angleDeg"],
        reference: "Design rules, section 11.2",
    },
    BasisInputRow {
        id: "installed-ratio-source",
        title: "Source of an installed ratio that differs from the programmed ratio",
        statement: "The ratio programmed in the relay differs from the installed ratio of this CT or VT. The verdict uses the installed ratio. The entry gives the source that the user stated for the installed ratio. A source stated as not verified says that nobody confirmed the value the verdict rests on.",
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
