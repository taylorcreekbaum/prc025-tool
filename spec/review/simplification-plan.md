# PRC-025 Loadability Studio: plan for the simplification of the rules

Date: 2026-12-07. Final version after review (review record: section 9).
Basis: the owner's design guidance of 2026-12-07, the rules
(`docs/architecture.md`, 3242 lines, referred to below as "the rules", with
their section numbers), the model, result and catalogue types under
`crates/engine/src`, and NERC PRC-025-2, Attachment 1 and Table 1.

This plan changes no numerical method. It decides, for every point where the
rules add something to the standard, whether the point stays as a plain rule,
becomes a choice of the engineer, becomes a "not supported" flag, or is
removed, and it defines the four mechanisms that replace the removed
machinery.

Note on the count. The task names 61 points in section 23 of the rules. The
section holds 74 numbered points (1 to 74). All 74 are triaged in section 4.

Words used: *the tool* is the engine with its interface; *the engineer* is the
user; *Table 1* is Table 1 of PRC-025-2, Attachment 1; an *element* is one
protective element of a relay or trip unit. A section number without "of this
plan" is a section of the rules.

---

## 1. Design principles

These ten statements become the first section of the rules. Each is derived
from the owner's guidance.

1. The tool is a calculation engine for the plant arrangements listed in its
   scope, with an interface that makes such a plant quick to set up. It does
   not try to cover every arrangement.
2. The engineer chooses the compliance approach. The tool calculates it and
   documents it.
3. Where the standard leaves a point open and engineers decide it
   differently, the tool offers a choice with a stated default. It keeps the
   number of choices small.
4. An arrangement outside the scope is flagged "not supported", with what the
   engineer can do next and where to ask for the feature. The tool does not
   guess.
5. Whatever the tool determines for an element can be replaced by the
   engineer, with a reason: the calculation, whether the element is subject
   to the standard, or an evaluation made outside the tool. The only boundary
   is the measured quantity: an impedance criterion for a distance element, a
   current criterion for an overcurrent element.
6. Safety. A simplification may narrow what the tool evaluates. It never
   produces a pass, or a number, without showing how it was obtained. The
   count of compliant elements holds only verdicts the tool determined
   itself; a result that rests on an override, a statement or an own
   evaluation, or that is not supported or incomplete, is counted apart.
7. Every choice, selection made through an input, override, exclusion and
   assumption in effect is part of every result and of the report, marked as
   a default of the software or as selected by the engineer, with its origin
   (text of the standard, worked example, engineering judgement, choice of
   the engineer). The engineer can add assumptions and add wording to the
   entries the software made; the software's statement of what was calculated
   is always printed.
8. Flexible inputs come before special rules. A one-off arrangement is handled
   by how it is drawn, by entered values or by an override, not by a rule of
   its own.
9. A value that is not entered is a missing input. No input has a silent
   default.
10. The tool checks itself: closed sets of codes, the worked examples of the
    standard as tests, and tests that keep the rules and the catalogue in step.

---

## 2. Supported scope

### 2.1 How a plant is drawn

1. One `grid` symbol is the Transmission system at one point of
   interconnection.
2. A generating unit is one `syncGenerator` or one `asyncResource` symbol
   (section 4.1). An asynchronous symbol may stand for many identical units
   (`unitCount`): one symbol per feeder, or one for the plant.
3. A GSU is a transformer of role `gsu`, two-winding or three-winding (section
   4.2). Exactly one GSU lies between a unit and the grid; `no-gsu-on-path`
   and `two-gsu-in-series` stay Errors (section 5.5, further rules 2 and 3).
   Collector and interconnection transformers keep their roles.
4. A UAT is a transformer of role `uat`. For all topology a UAT is a load: its
   windings are not joined. Today this "UAT-opened network" is used for rules
   2 and 3 of section 5.5 only; it becomes the one network of sections 5 to 8
   (*the study network*: as drawn, breakers drawn open not conducting, every
   UAT open).
5. Every generating unit must reach a grid symbol on the study network. A
   unit is taken out of service by an operating configuration, not by an open
   breaker. One connectivity pass replaces the open-device what-if of section
   5.5, further rule 6:
   - a unit that reaches no grid symbol, and reaches none with the UATs
     joined either (no branch on port `t`, or separated by a device drawn
     open): `generating-unit-not-connected` (Error, section 4.1, item 5,
     widened). It concerns every enabled element. The message names the open
     devices on the boundary and the ways out: "take a unit out of service
     with an operating configuration, close the device, or remove the unit";
   - a unit that reaches a grid symbol only with the UATs joined:
     `generation-behind-uat` ("not supported", section 3.3 of this plan), on
     every enabled element.
6. The relay location is the place of the CTs of the element (sections 5.1 and
   5.2). Removing those CT branches (the cut) must separate the units the
   element carries from every grid symbol (outcome `split`, section 5.3).
   *Behind* is the part without a grid symbol. CTs on the neutral lead of a
   unit measure that unit alone (section 5.2).
7. Operating configurations are named sets of units in service together
   (section 7, decision D2).

### 2.2 Arrangements evaluated automatically

Each arrangement may have UATs, a two-winding or three-winding GSU, and relays
at the generator terminals, on either side of the GSU, on the high-voltage
side of a UAT and on the Elements that connect the GSU to the Transmission
system.

| | Arrangement | Drawn as |
| --- | --- | --- |
| (a) | One synchronous unit, GSU, generator tie line | unit, generator bus with the UAT tap, GSU, line, grid |
| (b) | 1x1 combined cycle, shared generator bus | CTG and STG on one generator bus, one GSU, line, grid |
| (c) | 1x1 combined cycle, separate GSUs | CTG and STG each with its own GSU; the two high-voltage sides on one bus; one line; grid |
| (d) | Several units, common high-voltage bus | every unit (or block) with its own GSU; all high-voltage sides on one bus; one line; grid |
| (e) | Several units, separate interconnections | every unit (or block) with its own GSU and its own line to a grid symbol; no closed tie between the blocks |
| (f) | 2x1 combined cycle | CTG1 and CTG2 on generator bus A with GSU-A; STG on generator bus B with GSU-B; high-voltage sides on one bus (or separate lines); operating configurations of section 2.4 of this plan |
| (g) | Asynchronous plant | resources (one symbol per feeder, or one for the plant), collector transformers where present, collector bus with its reactive devices, main transformer of role `gsu`, line, grid |
| (h) | Hybrid plant | synchronous units and asynchronous resources on one generator bus and GSU, or on separate GSUs with a common high-voltage bus |

A three-winding GSU with a unit on each low-voltage winding is within every
arrangement: each winding has its own generator zone, the set `G` of section
8.5 holds one transformer, and the voltage follows section 8.6 (D4).

### 2.3 Application at a relay location

This rule replaces the walks of section 5.4 and the table and notes 3, 4 and
5 of section 6. It uses three sets, all found on the study network:

- `B`, the generating units behind the element (section 5.6);
- `Z`, the generating units in the *generator zone* of the relay location
  node: the nodes reached from it without passing a transformer of role `gsu`
  (definition of section 8.5);
- the *part behind*: the equipment in *behind*.

The relay location node is the grid-side node of the cut (several: the first
in file order; all lie in one voltage level, section 5.1, item 6). The first
row that applies decides.

| # | Condition | Class (section 5.5) | Application | Table 1 options |
| --- | --- | --- | --- | --- |
| 1 | No node of the cut reaches a grid, and one does with the UATs joined | `uatLowSide` | none: `NotApplicable`, `low-side-uat` | |
| 2 | No node of the cut reaches a grid at all | | `Incomplete`, `no-path-to-transmission` | |
| 3 | The cut does not split | | `NotSupported`, `parallel-paths` (section 3.3 of this plan) | |
| 4 | `B` is empty and the part behind holds the high-voltage terminal of a UAT | `uat` | `uat` | 13a, 13b |
| 5 | `B` is empty otherwise | `noGeneration` | none: `NotApplicable`, `no-generating-unit-behind` | |
| 6 | The relay location node reaches a grid without passing a GSU | `interconnection` | `interconnectionSync`, `interconnectionAsync` or `interconnectionHybrid`, by the types in `B` | 14 to 16; 17 to 19; pairs |
| 7 | Generator side, `B` holds both types | `generatorSide` | `gsuHybrid` | pairs 7+10, 8+11, 9+12 |
| 8 | Generator side, `B` synchronous, and one of: the cut is made by neutral-side CTs; the part behind holds exactly one generating unit and no transformer winding, load or reactive device ("the unit alone"); `B` is smaller than `Z` | `generatorSide` | `syncGenerator` | 1 to 3 |
| 9 | Generator side, `B` synchronous, otherwise (`B` equals `Z`: the relay carries everything that enters the GSU) | `generatorSide` | `gsuSync` | 7 to 9 |
| 10 | Generator side, `B` asynchronous and smaller than `Z` | `generatorSide` | `asyncGenerator` | 4 to 6, Option 5b included |
| 11 | Generator side, `B` asynchronous and equal to `Z` | `generatorSide` | `gsuAsync` | 10 to 12 |

Rules that go with the table:

1. Asynchronous generation is decided by the comparison of `B` with `Z`
   alone (rows 10 and 11). The tests "neutral-side CTs" and "the unit alone"
   are for synchronous units only. Option 5b is therefore in the derived
   cell only where `B` is a proper subset of `Z`: on a feeder, never on the
   relay that carries the plant. [Std] Table 1 gives the relays on the
   generator side of the GSU Options 10 to 12 and no capability alternative.
   The application at the main transformer does not depend on how finely the
   plant is drawn. Elsewhere Option 5b is reached only by an override with
   `application = asyncGenerator` and its reason (section 3.2 of this plan).
2. Kept from section 6, note 1, for one relay type: a directional overcurrent
   element (67) in row 8 whose `B` equals `Z` is evaluated as `gsuSync`,
   Options 9a to 9c. [Std] Table 1 names the 67 on the generator side only in
   the GSU rows; the limits equal those of Options 2a to 2c. All other relay
   types of row 8 keep the unit rows.
3. Row 7 with `B` smaller than `Z` (both types behind a relay that does not
   carry the whole zone) is calculated by the same vector sum and carries the
   register entry `hybrid-sum-away-from-gsu` (section 3.4 of this plan).
4. Row 4 with anything else than UATs supplied through the same CTs:
   `NotSupported`, `shared-uat-feeder`.
5. Rows 7 to 11 with more than one GSU serving the zone (the set `G` of
   section 8.5 holds several transformers). In-service ratios equal (relative
   difference below one part in a million, the comparison of section 11.3):
   every option that needs only the ratio is evaluated (the "a" and "c"
   options, Options 3, 4, 5a, 5b, 6, 10, 11, 12); the options with a
   calculated voltage (1b, 2b, 7b, 8b, 9b) are `notAvailable` and
   `parallel-flow-not-determined` (Warning) says why and what to do. In-service
   ratios different: `NotSupported`, `parallel-gsu`.

Check against Figure 5 of the standard: the CTs at the generator carry the
unit alone (row 8, Options 1 to 3); the CTs between the UAT tap and the GSU
have the UAT winding in the part behind and `B` equal to `Z` (row 9, Options 7
to 9). Check for (g), drawn feeder by feeder: a feeder relay has `B` smaller
than `Z` (row 10, Options 4 to 6, Option 5b offered); the relay on the
low-voltage side of the main transformer has `B` equal to `Z` (row 11, Options
10 to 12, no Option 5b). Drawn as one symbol: every generator-side relay has
`B` equal to `Z` (row 11, Options 10 to 12, no Option 5b). Fixture
`vb07-walk-toward-the-gsu` is this case and keeps its result: `gsuAsync`,
Option 11 = 4,111.7 A, a pickup of 3,600 A is `NonCompliant`.

The cell of options for the application and the relay type is given in
section 3.2 of this plan. `Derivation` reports `B`, `Z` (`zoneUnitIds`) and
the row used (`applicationRule`).

### 2.4 Combined cycle: operating configurations and generation at each relay location

The engineer enters the configurations the plant runs in
(`Project.operatingConfigurations`, section 7, item 1). For a load the tool
takes the units of `B` that are in service; for a calculated ("b") voltage it
takes the flow of all in-service units of the calculation zone of the GSU
(section 8.5), whether they are behind the element or not. Every configuration
is evaluated and the most restrictive governs each option (section 7, item 7,
D2). A configuration with no unit of `B` in service is not evaluated for the
element (section 7, item 4).

1x1 plants, (b) and (c): configurations "1x1" = {CTG, STG} and "simple cycle"
= {CTG}.

2x1 plant (f): "SC-1" = {CTG1}, "SC-2" = {CTG2}, "SC-1+2" = {CTG1, CTG2},
"1x1-1" = {CTG1, STG}, "1x1-2" = {CTG2, STG}, "2x1" = {CTG1, CTG2, STG}.

| Relay location (CTs) | Application, options | Load in a configuration | Flow for the "b" voltage | Evaluated in |
| --- | --- | --- | --- | --- |
| CTG1 terminals or neutral | `syncGenerator`, 1 to 3 | CTG1 | through GSU-A: CTG1 in SC-1 and 1x1-1; CTG1 + CTG2 in SC-1+2 and 2x1 | SC-1, SC-1+2, 1x1-1, 2x1 |
| CTG2 terminals or neutral | `syncGenerator`, 1 to 3 | CTG2 | through GSU-A: CTG2 in SC-2 and 1x1-2; CTG1 + CTG2 in SC-1+2 and 2x1 | SC-2, SC-1+2, 1x1-2, 2x1 |
| Between bus A and GSU-A (low side) | `gsuSync`, 7 to 9 | in-service units of {CTG1, CTG2} | the same units, through GSU-A | all six |
| GSU-A high side | `interconnectionSync`, 14 to 16 | in-service units of {CTG1, CTG2} | none (nominal or simulated voltage) | all six |
| STG terminals or neutral | `syncGenerator`, 1 to 3 | STG | through GSU-B: STG | 1x1-1, 1x1-2, 2x1 |
| Between bus B and GSU-B (low side) | `gsuSync`, 7 to 9, when a UAT or anything else is tapped behind the CTs; otherwise `syncGenerator`, 1 to 3 (same limits; a 67: 9a to 9c either way) | STG | through GSU-B: STG | 1x1-1, 1x1-2, 2x1 |
| GSU-B high side | `interconnectionSync`, 14 to 16 | STG | none | 1x1-1, 1x1-2, 2x1 |
| Generator tie line, either end | `interconnectionSync`, 14 to 16 | every in-service unit: CTG1; CTG2; CTG1 + CTG2; CTG1 + STG; CTG2 + STG; all three | none | all six |
| High-voltage side of a UAT | `uat`, 13a, 13b | none (section 7, item 9) | none | once |

Configurations that are equal for the relevant units of an element are
evaluated once (section 7, item 4): for the CTG1 relay, SC-1 and 1x1-1 are one
case.

Which configuration governs is not always the largest. For a unit relay on a
shared GSU the calculated voltage is lowest with that unit alone in service
(with the data of the review: CTG1 alone 12.496 kV and 1.4858 ohm under
Option 1b, against 13.166 kV and 1.6493 ohm in 2x1), so the simple-cycle
configurations belong in the list. Only the entered configurations are
evaluated (D2, section 7, item 11); the basis record says so (section 3.4 of
this plan).

No configuration entered (section 7, item 5, with one change, question 2 of
section 8):

1. Every combination of the synchronous units of the relevant units `R` is
   evaluated (D2). The asynchronous resource symbols of `R` are taken in
   service or out of service together, as one group [Tool: Table 1 states the
   asynchronous criteria for the maximum aggregate at 1.0 per unit, Options 4
   to 6, 10 to 12 and 17 to 19; register entry
   `asynchronous-resources-in-service-together`].
2. An asynchronous plant is therefore one case, whatever the number of feeder
   symbols. A hybrid element is evaluated for every combination of its
   synchronous units with the resources in and out of service, so the lower
   calculated voltage without the resources is not missed.
3. The bound stays `MAX_ENUMERATED_UNITS = 8`, counted over the synchronous
   units of `R` plus one for the group of resources. Above it the
   configurations are a required entry (missing input at
   `operatingConfigurations`, element `Incomplete`, point 3 of section 4). The
   message offers one action, "add configuration: all units in service (the
   engineer states that no smaller combination is more restrictive)".

Check of the scope: in (a) to (h) every cut splits, every generator zone is
served by one GSU, every unit reaches the grid, and every relay location named
in section 2.2 falls in rows 4 and 6 to 11 of section 2.3. No arrangement
needs an override and none raises a "not supported" reason or an Error. This
is a test, not only reasoning: one fixture per arrangement and the test
`scope_arrangements_need_no_flag_and_no_override` (section 6.2 of this plan).
A 21 or 51V-C at a UAT and a 51V-C at the interconnection have no criterion in
Table 1 and are flagged in any arrangement (section 3.3 of this plan).

### 2.5 Outside the scope

Each case below gives the status `NotSupported` (section 3.3 of this plan).
In the interface the message is followed by the feature-request sentence
where the last column says so. The report prints the reason and how the
engineer resolved it, without the sentence.

| Code | Case | Message to the user | Way forward shown with it | Feature request |
| --- | --- | --- | --- | --- |
| `parallel-paths` | The CTs of the element do not separate generation from the grid: transformers or lines in parallel, a closed tie, a ring. [Std] Attachment 1, "Multiple Lines": not directly addressed by Table 1. | "With the current transformers of this element removed, both sides still reach the Transmission system. The tool does not decide which generation this element carries." | "Set an override with the application and with the generating units, or the criterion, to evaluate it for. If the relay is on a Transmission line that is not used exclusively to export energy, record that it is not subject to PRC-025." | yes |
| `parallel-gsu` | Several GSU transformers with different in-service ratios serve the generator zone of the element. | "The GSU transformers that serve the generator bus of this element have different ratios in service. The tool refers a voltage through one ratio." | "Draw them as one equivalent transformer (the impedance of the parallel combination on one MVA base, the ratio in service) and record this as an assumption, or set an override with the option and the voltage at the relay location." | yes |
| `no-table1-criterion` | 21 or 51V-C at a UAT; 51V-C at the interconnection. | "Table 1 has no criterion for this relay type at this location." | "Set an override with the application and the option to use and, where they cannot be derived, the criterion and the voltage; or record your own evaluation." | no: a property of Table 1 |
| `shared-uat-feeder` | The CTs of a UAT element also supply other transformers, loads or reactive devices. | "These current transformers supply more than the unit auxiliary transformer. Option 13 is written for the current of the unit auxiliary transformer alone." | "Set an override with Option 13a and the criterion to use; or, where the current was measured at these current transformers, with Option 13b and that statement as the reason; or record your own evaluation." | yes |
| `summed-inputs-different-ratio` | The element sums current inputs whose CT ratios differ. | "This element sums current inputs with different CT ratios. The tool converts a setting through one ratio." | "Enter the element on one current input with the ratio the relay scales the sum to and record this as an assumption, or record your own evaluation." | yes |
| `generation-behind-uat` | A generating unit reaches the grid only through a UAT. Raised on every enabled element. | "Generating unit {name} is connected on the low-voltage side of unit auxiliary transformer {name}. The tool treats a unit auxiliary transformer as a load and does not place this unit." | "Remove the unit if it is not a generating unit of the study and record this as an assumption, or give the transformer the role GSU if the unit exports through it." | yes |

The text of `parallel-flow-not-determined` (section 2.3, rule 5): "Several GSU
transformers serve this generator bus. The options with a calculated voltage
are not evaluated, because the tool does not divide the flow between the
transformers; the other options are. To use a calculated voltage, draw one
equivalent transformer with the impedance of the parallel combination on one
MVA base (two identical transformers: the nameplate percent impedance on the
sum of the two MVA bases) and record this as an assumption, or enter the
voltage by an override." The rules quote the check of section 8.5 with it:
0.9316 per unit through two identical transformers, 0.9996 per unit when the
whole flow is put through the impedance of one.

---

## 3. Mechanisms

All types follow the style of the existing ones (the derives `Debug`,
`Clone`, `PartialEq`, `Serialize`, `Deserialize`, `TS`; serde with
`rename_all = "camelCase"` and `default`; `#[ts(export)]`). Every key is
always written; `Option<T>` means "not entered".

### 3.1 Compliance choices

*Catalogue* (`catalog().choices`, new field of `Catalog`):

```rust
pub struct ChoiceInfo {
    pub id: String,                // kebab-case, closed set generated by code_table! (enum ChoiceId)
    pub question: String,          // as the engineer reads it
    pub field: String,             // field path of the stored selection, e.g. "study.capabilitySum"
    pub options: Vec<ChoiceOption>,
    pub default_option: String,    // id of one of `options`
    pub default_reason: String,
    pub passage: String,           // passage of the standard that leaves the point open
    pub affects: Vec<String>,      // Table 1 options, e.g. ["2a", "2b", "2c", "5a"]
}
pub struct ChoiceOption {
    pub id: String,                // camelCase, the value of the stored field
    pub label: String,
    pub statement: String,         // what the tool does under this option, one sentence
    pub origin: AssumptionOrigin,  // standardText | standardWorkedExample | engineeringJudgement
}
```

*Stored selection.* The typed fields of `StudySettings` stay, each as an
`Option`; the enums `RestraintEvaluation` and `CapabilitySum` keep their
values:

```rust
pub struct StudySettings {
    pub restraint_evaluation: Option<RestraintEvaluation>, // atFullVoltage | atCalculatedVoltage
    pub capability_sum: Option<CapabilitySum>,             // arithmetic | vectorAtRatedPowerFactor
}
```

`voltageIteration` and `reactiveWithSynchronous` are removed (points 23 and 4
of section 4).

Behaviour:

1. A field that is not entered takes the default of the catalogue and is
   reported as "default of the software". An entered value, also one equal to
   the default, is reported as "selected by the engineer". A wrong value does
   not load (section 20.2, step 4); no state exists in which a selection is
   replaced by a default.
2. All choices are study-wide. No choice of this plan needs a selection per
   element; the instrument per element is the override (section 3.2 of this
   plan).
3. Where both readings of a choice can be calculated for an option, both are
   (sections 13.1 and 14.3 do this today). When the outcome of the option
   (met or not met) differs between them, `choice-changes-outcome` (Warning)
   is raised on the element; it names the choice, the option in effect and
   both outcomes. It replaces `restrained-pickup-below-limit` and works in
   both directions.
4. A 51V-R under `atFullVoltage` whose restraint data are not entered is
   evaluated like a 51 (section 13.1); `restraint-data-not-entered` (Info)
   says that the pickup at the voltage of the option was not checked, and the
   basis entry of the choice names the element.

What the user sees: one dialog "Compliance choices" built from the catalogue.
Per choice: the question, the options with the default marked, the passage of
the standard, the Table 1 options affected, the tag "default" or "selected by
the engineer", and a field for the engineer's note (section 3.4 of this
plan). On an element result the choice in effect is shown with its tag where
it affected an option. The two choices are listed in section 5.

### 3.2 Overrides per element

One record per element holds whatever the engineer determines in place of the
tool. It has three kinds: another calculation, not subject to PRC-025,
evaluated outside the tool.

*Stored* (`ProtectionElement.elementOverride: Option<ElementOverride>`, JSON
key `elementOverride`; `override` is a reserved word in Rust):

```rust
pub struct ElementOverride {
    pub kind: OverrideKind,                 // calculation | notSubject | ownEvaluation
    // kind calculation only
    pub application: Option<Application>,   // the rows of Table 1 to use (the 9 values of result::Application, moved to the model)
    pub option: Option<String>,             // the option that decides, e.g. "1b"; hybrid: the synchronous option (section 9.2, note 1)
    pub units_behind: Option<Vec<String>>,  // node ids of the generating units of the criterion
    pub load: Option<EnteredLoad>,          // the criterion, entered
    pub voltage_kv: Option<f64>,            // the voltage V of section 9.4, entered, kV line-to-line
    // kind notSubject only
    pub statement_type: Option<StatementType>, // pick list that pre-fills `reason`; not entered: another reason
    // all kinds
    pub reason: String,
    pub reference: String,
    pub by: String,
    pub date: String,
}
pub struct EnteredLoad {
    pub criterion_mw: Option<f64>,          // P of S_c, with the 115 %, 130 % or 150 % of the row included
    pub criterion_mvar: Option<f64>,        // Q of S_c, likewise
}
pub enum OverrideKind { Calculation, NotSubject, OwnEvaluation }
pub enum StatementType {
    NotLoadResponsive, TransmissionLine, DoesNotTripGenerator, SchemeCannotTripOnLossOfComms,
}
```

A field that does not belong to the kind and is entered is `override-invalid`
(Error on the element). No entered value is ever ignored silently.

*Families.* The boundary of an override is the measured quantity:

| Family | Element types (section 9.1) | Options an override may name |
| --- | --- | --- |
| impedance | 21 | 1a, 1b, 1c, 4, 7a, 7b, 7c, 10, 14a, 14b, 17 |
| current | 50, 51, 67, 51V-R, 51V-C, L, S, I | 2a, 2b, 2c, 5a, 5b, 8a, 8b, 8c, 9a, 9b, 9c, 11, 12, 13a, 13b, 15a, 15b, 16a, 16b, 18, 19; Options 3 and 6 for a 51V-C only (they test its control voltage) |

*Derived cells.* Without an override the tool evaluates the cell of the
application and the relay type. The table replaces the † and x marks of
section 9.2:

| Application | 21 | 50, 51, 51V-R, L, S, I | 67 | 51V-C |
| --- | --- | --- | --- | --- |
| `syncGenerator` | 1a 1b 1c | 2a 2b 2c | 2a 2b 2c | 3 |
| `asyncGenerator` | 4 | 5a 5b | 5a 5b | 6 |
| `gsuSync` | 7a 7b 7c | 8a 8b 8c | 9a 9b 9c | 3 |
| `gsuAsync` | 10 | 11 | 12 | 6 |
| `gsuHybrid` | 7a+10 7b+10 7c+10 | 8a+11 8b+11 8c+11 | 9a+12 9b+12 9c+12 | 3 |
| `uat` | none | 13a 13b | 13a 13b | none |
| `interconnectionSync` | 14a 14b | 15a 15b | 16a 16b | none |
| `interconnectionAsync` | 17 | 18 | 19 | none |
| `interconnectionHybrid` | 14a+17 14b+17 | 15a+18 15b+18 | 16a+19 16b+19 | none |

"none" gives `NotSupported`, `no-table1-criterion`. Where the row used does
not name the relay type, the option is calculated and receives a verdict, and
the register entry `row-of-nearest-relay-type` is listed on the element
(section 3.4 of this plan). The cases: a 67 under Options 2 and 5 (only where
`B` is smaller than `Z`, section 2.3, rule 2) and under Options 13a and 13b;
a 51V-R under Options 8, 11, 13, 15 and 18; a 51V-C under Options 3 and 6 on
the GSU; trip units at the interconnection; an element of kind 50 under
Options 15, 16, 18 and 19 (the rows name the instantaneous element as the
supervisory element of a communication-assisted scheme; the tool does not
know the scheme, section 9.3 is removed).

*Behaviour, kind `calculation`.* The evaluation runs in four stages. Each
stage takes the value of the override when it is entered, otherwise the value
the tool derives, otherwise it reports a missing input that names the override
field.

| Stage | Derived by the tool | Replaced by | Neither |
| --- | --- | --- | --- |
| Application | section 2.3 of this plan | `application` | the "not supported" reason stands |
| Options evaluated | every option of the cell (D1) | `option`: this option alone decides (section 10.3, elected option) | |
| Generation of the criterion | units behind, per configuration (sections 5.6, 7, 9.4) | `unitsBehind` (those in service, per configuration), or `load` (`S_c = criterionMw + j criterionMvar`, used in every configuration, no factor of Table 1 applied to it) | missing input at `elementOverride.unitsBehind` |
| Voltage | section 8.8 for the option | `voltageKv` (used as `V` of section 9.4; no per-unit factor, ratio or tap applied to it) | missing input at `elementOverride.voltageKv` |

An override is *self-contained* when every quantity of the limit of its
option is entered: `application`, `option`, `load` and `voltageKv` for the
options with `S_c` and `V` (1, 2, 4, 5a, 7 to 12, 14 to 19; Option 13a with
`load`, its voltage being `voltageKv` or the rated voltage of the UAT);
`application`, `option` and `voltageKv` for Options 3 and 6. Nothing of the
topology is then used: the limit comes from the entered values (section 9.4)
and the setting from the element's own CT and VT ratios (section 11).

Rules:

1. Boundary. `option` must be an option of the family of the element and of
   the application in effect; Options 3 and 6 only for a 51V-C. Otherwise
   `override-invalid` (Error, `Incomplete`). An overcurrent criterion cannot
   be selected for a distance element, nor the reverse. A 51V-C may be
   compared by its pickup under a current option.
2. `application` may be any of the nine values. With a selected application
   rows 1 and 5 of section 2.3 no longer decide the status; the generation
   must then come from the override.
3. `load` or `voltageKv` requires `option`. `unitsBehind` and `load` exclude
   each other. `load` is not accepted with Options 3, 5b, 6 and 13b, whose
   limits use no `S_c`; `voltageKv` is not accepted with Options 5b and 13b.
   Each violation is `override-invalid`.
4. Every id of `unitsBehind` must be a generating unit of the project, and an
   application for one generation type is refused when the units in effect
   are of the other (`override-invalid`). No such check is made when `load`
   is entered, because no unit is used. The flow for a "b" voltage stays that
   of the calculation zone (section 8.5); it is not taken from the override.
5. Required fields. `reason`, `by` and `date` are required for the kinds
   `notSubject` and `ownEvaluation`, and for a calculation that sets
   `application`, `unitsBehind`, `load` or `voltageKv` or elects an option
   outside the cell the tool derived. `reference` is required for the kinds
   `notSubject` and `ownEvaluation` and whenever `load` or `voltageKv` is
   entered (the provenance of an entered number, as D7 asks for a simulated
   one). A required field that is empty makes the element `Incomplete`, code
   `inputs-missing`, with a missing input at `elementOverride.reason` (or
   `.reference`, `.by`, `.date`). The engine keeps `by` and `date` required;
   the interface pre-fills them from `projectInfo.preparedBy` and
   `studyDate`, visibly and editable.
6. Election. An override that only names an option inside the cell the tool
   derived needs no reason. It is D1's election: governing basis `elected`,
   no "(override)" in the status text, not counted as an override, listed in
   the basis record.
7. Lifting. A "not supported" reason is lifted when the override supplies
   what the reason left open (column "lifted by" of section 3.3 of this
   plan). A self-contained override lifts every reason except
   `summed-inputs-different-ratio`, and sets aside the Errors of the
   derivation: `generating-unit-not-connected`, `no-grid-node`,
   `no-path-to-transmission`, `no-gsu-on-path`, `two-gsu-in-series`,
   `transformer-role-missing`, `transformer-winding-order`,
   `configuration-unknown-unit`, `no-configuration-with-unit-behind`
   (`DiagnosticInfo.derivation = true` in the catalogue). They stay in the
   diagnostics of the element and are reported under `withoutOverride`; they
   no longer decide its status. An Error on the element's own record (its
   settings, kind, inputs, CTs and VTs, the override itself) always decides.
8. Without a split. Where the reason `parallel-paths` is lifted and the
   override is not self-contained, the tool has no *behind* and no grid-side
   node. Then: the class is that of the selected application
   (`generatorSide` for the unit and GSU applications, `interconnection` for
   the three interconnection applications, `uat` for `uat`); the relay
   location node is the first node of `T` in file order (all nodes of `T`
   lie in one voltage level, section 5.1, item 6); `V_nom` follows section
   8.1 from that node; a generator-side application requires `voltageKv`,
   because no ratio chain is derived across parallel transformers; a
   simulation result of the element is not used, because its place cannot be
   checked (section 8.7): Options 1c, 2c, 7c, 8c, 9c, 14b, 15b and 16b are
   then evaluated from entered `load` and `voltageKv` only.
9. Hard ranges (section 19.3): `criterionMw` not below 0, `criterionMvar` any
   sign, the two not both 0, `voltageKv` above 0.
10. Self-check. Where the tool has its own value for the same option, the
    result shows it beside the entered one, with the ratio.
    `override-less-restrictive` (Warning) is raised when the entered value
    gives a less restrictive limit: an entered `S_c` smaller than the tool's,
    an entered voltage higher than the tool's, or `unitsBehind` a proper
    subset of `B`. Every `CalcStep` that uses an entered criterion reads
    "S_c as entered by the engineer, margin of Table 1 included".

*Behaviour, kind `notSubject`.* The engineer states that the element is not
subject to PRC-025. Status `NotApplicable`, code `not-subject-by-statement`.
`statementType` is a pick list of the four statements the standard knows (not
load-responsive; on a Transmission line that is not used exclusively to
export energy, applicability 4.2 and Figure 3; UAT relay whose operation does
not trip the generator, Option 13; supervisory element of a scheme that
cannot trip for loss of communications, Options 15, 16, 18 and 19). It
pre-fills `reason`; the tool makes no admissibility check. The tool still
evaluates the element without the statement and shows the outcome
(`withoutOverride`). One self-check is kept: `statement-on-only-path`
(Warning) is raised when `statementType = transmissionLine` and the cut of
the element splits with generating units behind; it names the units ("this
element is the only connection of {units} to the Transmission system"). It
replaces `non-export-line-is-only-path` and uses only the split and `B`.

*Behaviour, kind `ownEvaluation`.* Nothing is calculated by the override.
Admissible where the tool gives no verdict of its own: the element without
the override is `NotSupported` or `Incomplete`. Elsewhere `override-invalid`.
The status is `EntityEvaluated`, code `own-evaluation`, shown as "Evaluated
by the engineer" with the tool's status beside it. It is never `Compliant`.

*Result* (`ElementResult.overrideResult: Option<OverrideResult>`, present for
every override that needs a reason):

```rust
pub struct OverrideResult {
    pub kind: OverrideKind,
    pub statement_type: Option<StatementType>,
    pub self_contained: bool,
    pub fields: Vec<OverriddenField>,       // one entry per calculation field set by the engineer
    pub without_override: WithoutOverride,  // what the tool determines for the element without the override
    pub reason: String,
    pub reference: String,
    pub by: String,
    pub date: String,
}
pub struct OverriddenField {
    pub field: OverrideField,               // application | option | unitsBehind | load | voltageKv
    pub entered: String,                    // display text of the entered value
    pub determined: Option<String>,         // display text of the tool's own value; None when it has none
    pub ratio: Option<Quantity>,            // entered over determined, for load and voltageKv
}
pub struct WithoutOverride {
    pub status: Status,
    pub status_code: StatusCode,
    pub application: Option<Application>,
    pub governing_option: Option<String>,
    pub margin_percent: Option<Quantity>,
    pub not_supported: Vec<String>,         // NotSupportedCode texts
    pub errors: Vec<String>,                // DiagnosticCode texts of the Errors that decided
}
```

The engine evaluates an overridden element twice: without the override (for
`withoutOverride` and for the admissibility of an own evaluation) and with
it. An option evaluated from an entered criterion is labelled "criterion
entered by the engineer (formula of Option 1a)", not "Option 1a"
(`OptionResult.enteredCriterion = true`).

*Counting* (principle 6; section 17.2):

- `summary.compliant` and `summary.nonCompliant` count the verdicts the tool
  determined, an elected option included. `summary.compliantByOverride` and
  `summary.nonCompliantByOverride` count the verdicts that rest on an
  override with a reason. The four are disjoint.
- `summary.notApplicableByStatement` counts, of `summary.notApplicable`, the
  elements of kind `notSubject` (it replaces `notApplicableClaimed`).
  `summary.entityEvaluated` counts the own evaluations.
- `DeviceResult.byOverride` is the number of enabled elements of the device
  whose status rests on an override of any kind. The roll-up of a relay and
  of the study reads "Compliant, 2 by override". The report headline reads
  "n compliant, m compliant by the engineer's override, ...".
- Exclusion 3 (section 15, rule 9): `Compliant` of the supervised distance
  element holds the exclusion, also when it is compliant by override; the
  exclusion result then says so (`ExclusionResult.supervisedByOverride`).
  `NotSupported`, `EntityEvaluated` and `NotApplicable` by statement do not
  hold it.

What the user sees: in the element dialog one section "Engineer's
determination" with the three kinds. For a calculation: the application, the
option (the list is limited to the family), the units, the criterion ("MW and
Mvar including the 115 %, 130 % or 150 % of the row"), the voltage, and
reason, reference, by and date. In the results the status reads "Compliant
(override)", "Non-compliant (override)", "Not applicable (engineer's
statement)" or "Evaluated by the engineer"; the detail shows two columns,
"determined by the tool" and "set by the engineer", and the reason. The
report prints the same. The interface copies an override to other selected
elements (the two ends of a line, the elements of one relay); the data stay
per element.

### 3.3 Not supported

*Status.* `Status::NotSupported` replaces `Status::ReviewRequired`. Status
code `not-supported`. Roll-up order, worst first (section 16.1, note 4):
`NonCompliant`, `Incomplete`, `NotSupported`, `EntityEvaluated`, `Compliant`,
`Excluded`, `NotApplicable`. `Summary.notSupported` counts the elements.

*Closed set of reasons.* `NotSupportedCode`, generated by `code_table!`,
replaces `BeyondTable1Code`. Every reason is raised on elements; there is no
reason of study scope. Catalogue entry (`catalog().notSupported`):

```rust
pub struct NotSupportedInfo {
    pub code: String,                 // NotSupportedCode
    pub text: String,                 // the message of section 2.5 of this plan
    pub way_forward: String,          // the second message of section 2.5
    pub lifted_by: String,            // what a calculation override must supply, as text for the dialog
    pub feature_request: bool,        // false for no-table1-criterion
}
```

| Code | Raised when | Lifted by a calculation override with |
| --- | --- | --- |
| `parallel-paths` | the cut does not split (section 5.3, outcome `bothSidesReachGrid`) | `application` and `unitsBehind` (a generator-side application also `option` and `voltageKv`, rule 8 of section 3.2), or a self-contained override |
| `parallel-gsu` | class `generatorSide`, the set `G` of section 8.5 holds more than one transformer and their in-service ratios differ | `option` and `voltageKv` |
| `no-table1-criterion` | the cell of section 3.2 is "none" | `application` and `option` within the family; generation and voltage as the stages require |
| `shared-uat-feeder` | class `uat` and the part behind holds a transformer that is not a UAT attached by its high-voltage port, a load or a reactive device | `option` = 13a and `load`; or `option` = 13b, when every UAT of the element has a usable measurement (section 9.4) and the reason states that the current was measured at the CTs of the element |
| `summed-inputs-different-ratio` | the element names several current inputs whose installed or programmed CT ratios differ | nothing: model it on one input, or record an own evaluation |
| `generation-behind-uat` | a generating unit reaches a grid only with the UATs joined (section 2.1, item 5); every enabled element | a self-contained override |

*How the flag is given.* `ElementResult.notSupported`, a list of:

```rust
pub struct NotSupportedReason {
    pub code: String,
    pub text: String,
    pub way_forward: String,
    pub related: Vec<String>,         // node ids concerned
    pub lifted: bool,                 // true when the override supplies what the reason left open
}
```

A reason that is not lifted makes the element `NotSupported`. When it is
lifted the element is evaluated with the override and the reason stays in the
list with `lifted = true`. The place in the procedure is given in section 6.2
of this plan.

*Feature-request contact.* Defined in one place:

```rust
// crates/engine/src/catalog.rs
pub const FEATURE_REQUEST_CONTACT: &str = "";   // to be supplied by the owner
```

`catalog().featureRequestSentence` returns the whole sentence, built there:
"To ask for this arrangement to be supported, contact {contact}." While the
contact is empty the sentence is empty and nothing is shown; a check of the
release build fails on an empty contact. The interface shows the sentence
below a reason whose `featureRequest` is true. No message of the engine, no
fixture, no fingerprint and no report contains it. Supplying the contact is a
change of this one line.

What the user sees: status "Not supported" on the element and in the roll-ups
of its relay and of the study; the message; the way forward with the buttons
"Set override" and, where the way forward changes the model, "Add
assumption", pre-filled with the equipment concerned; the feature-request
sentence. Reasons with the same code and the same equipment are shown once
for the study with the list of elements.

### 3.4 The basis record

The basis record is the list of everything that was chosen or assumed for a
result. It extends the assumptions register of section 22 (decision D8).

*What the study stores*, beside the two fields of `StudySettings`, the
operating configurations, the override and the exclusion claim of each
element and the inputs themselves:

```rust
pub struct UserAssumption {        // Project.assumptions: Vec<UserAssumption>
    pub id: String,                // unique in the project
    pub title: String,
    pub statement: String,         // required
    pub applies_to: Vec<String>,   // element or node ids; empty: the whole study
    pub reference: String,
    pub by: String,                // required
    pub date: String,              // required
}
pub struct BasisNote {             // Project.basisNotes: Vec<BasisNote>
    pub entry: String,             // key of an entry the software made
    pub text: String,              // the engineer's wording: justification, plant-specific basis, disagreement
    pub written_for: String,       // the `state` of the entry when the note was written
    pub by: String,
    pub date: String,
}
```

A user assumption and a note change no number; a number is changed by an
input, a choice or an override. All of it is part of the file and of the study
fingerprint (section 21.2), so a report is tied to the basis it prints.

*What the engine returns with every evaluation*: `Evaluation.basis`, a list
of `BasisEntry`, replaces `Evaluation.assumptions`; `ElementResult.basis` and
`OptionResult.basis`, lists of keys, replace the two `assumptions` lists.

```rust
pub struct BasisEntry {
    pub key: String,               // "choice:capability-sum", "assumption:uat-is-a-load", "input:impedance-resistance",
                                   // "configurations", "elected:<elementId>", "override:<elementId>",
                                   // "exclusion:<elementId>", "user:<id>"
    pub kind: BasisKind,           // choice | softwareAssumption | inputSelection | operatingConfigurations
                                   // | electedOption | elementOverride | exclusion | userAssumption
    pub source: BasisSource,       // softwareDefault | userSelected
    pub origin: AssumptionOrigin,  // standardText | standardWorkedExample | engineeringJudgement | userChoice
    pub extends_table1: bool,      // the entry applies a row or a method beyond the literal rows of Table 1
    pub title: String,
    pub statement: String,         // the software's statement of what is in effect; always printed
    pub state: String,             // what is in effect, as text: option id; entered values; devices drawn open
    pub reference: String,         // passage of the standard, section of the rules, or the entered reference
    pub effect: Option<AssumptionEffect>,
    pub how_to_change: String,     // the input, choice or override that changes it, or "fixed"
    pub by: String,
    pub date: String,
    pub applies_to: Vec<String>,   // element ids; empty: the whole study
    pub note: Option<EngineerNote>,
}
pub struct EngineerNote {
    pub text: String,
    pub written_for: String,
    pub current: bool,             // written_for equals the state of the entry now
    pub by: String,
    pub date: String,
}
```

The list is complete. It holds:

1. every choice of the catalogue that affected at least one evaluated option,
   or that the engineer selected, once, with the option in effect, marked
   `softwareDefault` or `userSelected`, with the elements it affected;
2. one entry `configurations`: the entered configurations with their `basis`
   texts and the sentence "only the entered configurations were evaluated"
   (`userSelected`), or the rule of section 2.4 for none entered
   (`softwareDefault`, D2);
3. every entry of the register (`catalog().assumptions`) that was applied to
   at least one element, marked `softwareDefault`, with the elements. The
   type `Assumption` gains `extends_table1: bool`. The rule that makes this
   part complete is fixed now, before the calculation is written: every
   `CalcStep` (new field `basis: Vec<String>`) and every row of section 2.3
   that applies a [Tool] rule carries the id of its register entry, and the
   basis of an element is the union over its steps and its derivation;
4. every selection made through an input from a closed list
   (`catalog().basisInputs`, `BasisInputInfo { id, title, statement, fields,
   reference }`), marked `userSelected`, with the node or element, the
   entered value and its reference or basis text: transformers of role
   `other` (a relay at one is `NotApplicable` by row 5 of section 2.3, section
   4.2); the resistance choice of D3 for an impedance entered as Z only
   (section 8.4); `electedMw` and `reportedMva` (section 4.1); a simulation
   entered without `configurationId`, which states that it bounds every
   configuration (section 8.7); the interpolation of a capability curve
   (section 14.3); the entered delta-CT factor (section 11.2); the stated
   source of an installed ratio that differs from the programmed one (section
   11.3);
5. every elected option, every override with its kind, reason, reference, by
   and date, every exclusion claim and every trip unit stated non-adjustable
   (Exclusion 8), marked `userSelected`;
6. every user assumption, marked `userSelected`.

The register entry `switching-state-as-drawn` is marked `userSelected` when at
least one device is drawn open; its state lists those devices.

Tests: every fixture asserts the basis keys per element for parts 1 to 5. One
test keeps section 23 of the rules and the register in step: every kept point
that affects a number or a verdict names a register id, and every register id
is named by a point.

*Adding, editing, modifying.*

- The engineer adds an assumption of their own in the panel "Basis" ("Add
  assumption": title, statement, what it applies to, reference; by and date
  pre-filled). It is stored in `Project.assumptions` and edited there. An
  assumption without statement, by or date raises
  `user-assumption-incomplete` (Warning) and is printed as incomplete.
- The engineer modifies what the software chose where `howToChange` points: a
  compliance choice, an input, an operating configuration or an override.
  The entry then reads `userSelected`.
- The engineer edits the wording of an entry the software made (kinds
  `choice`, `softwareAssumption`, `inputSelection`,
  `operatingConfigurations`) by a note. The software's `statement` and
  `state` are fixed text and are always printed; the note is printed with
  them under "Engineer's wording". A note never replaces the statement, so
  the report cannot state something the calculation did not do. Entries the
  engineer made carry their own text and are edited where they are entered.
- When the underlying selection changes, the state of the entry no longer
  equals `writtenFor` (another option selected or another default in a new
  version, other devices drawn open, other configurations). The note is kept
  in the file and returned with `current = false`, and `basis-note-stale`
  (Warning) is raised. The report prints the software's current statement
  and the note under "Engineer's wording, written for: {writtenFor}". The
  interface offers "confirm for the current state" (sets `writtenFor`) and
  "delete", and asks for the note again when a choice is changed in the
  dialog. A note whose entry no longer exists is returned in
  `Evaluation.orphanNotes`, raises `basis-note-orphan` (Warning) and is
  printed in an annex. No note is dropped silently and none is printed as
  current when it is not.

*What the report prints.* A section "Basis of the study": (1) compliance
choices: question, option in effect, default or selected, origin, engineer's
wording; (2) operating configurations; (3) assumptions of the software that
were applied, those that extend Table 1 first, each with origin, reference,
effect and engineer's wording; (4) selections made through inputs; (5)
assumptions of the engineer; (6) per element: elected option, override with
its reason and with what the tool determined without it, exclusion; (7)
elements not supported, with the reason and how each was resolved; (8) stale
and orphan notes. Each element page prints the titles of the entries that
apply to it, and the statement in full of every entry that extends Table 1.

*Extensions of Table 1.* An element with a verdict and at least one entry with
`extendsTable1` shows the mark "extends Table 1" beside its status
(`ElementResult.extendsTable1`); `summary.extendedBeyondTable1` counts these
elements. There is no acceptance step (question 1 of section 8).

What the user sees: a panel "Basis" with the same eight groups, a filter by
element, "Add assumption", and "Edit wording" on every software entry.

*New register entries* that take the place of removed marks and reviews:

| Id | Point | Extends Table 1 |
| --- | --- | --- |
| `uat-is-a-load` | 39 | no |
| `switching-state-as-drawn` (state: the devices drawn open) | 7 | no |
| `reactive-devices-not-in-synchronous-criterion` | 4 | no |
| `synchronous-condenser-as-static-device` | 5 | no |
| `application-by-ct-position` | 8, 44, 57 | no |
| `asynchronous-resources-in-service-together` | 3 | no |
| `closed-form-calculated-voltage` (quotes 0.999615 per unit against the 0.999610 of the standard's iteration on the Option 1b example) | 23 | no |
| `installed-ratios-used` | 31 | no |
| `row-of-nearest-relay-type` | 12, 62 | yes |
| `hybrid-sum-away-from-gsu` | 9 | yes |
| `three-winding-star-equivalent` | 25, 72 | yes: [Std] Attachment 1, a multiple-winding transformer is "not directly addressed by the criteria in Table 1" |

The other entries are written from the points kept in section 4, as section
22, rule 3 already states.

### 3.5 What these mechanisms replace

| Existing | Becomes |
| --- | --- |
| `ProtectionElement.optionOverride`, `option-override-invalid` (section 10.3) | `elementOverride.option`, `override-invalid`. `ElementResult.electedOption` and the basis `elected` stay for an election inside the derived cell. |
| `appliedOn`, `appliedOnBasis`, enum `AppliedOn`, `applied-on-contradicts-location`, `application-overridden`, `ApplicationSource`, `applicationBasis` (section 6, note 3) | `elementOverride.application` with `reason`; `OverrideResult`. Any application may be selected; Option 5b follows the application in effect. |
| `acceptance`, `Acceptance.covers`, `AcceptanceResult`, the four `acceptance-*` diagnostics, `summary.accepted` (section 16.3) | removed. An arrangement the tool calculates gets its verdict and a basis entry, with the mark "extends Table 1" where it applies. An arrangement it does not calculate is `NotSupported` until an override is set. |
| `Status::ReviewRequired`, `calculatedStatus`, status codes `beyond-table1`, `beyond-table1-not-calculated`, `ratio-mismatch-unverified`, `summary.reviewRequired`, `summary.beyondTable1` | `Status::NotSupported`, status code `not-supported`, `WithoutOverride`, `summary.notSupported`, `summary.extendedBeyondTable1`, the two override counts. |
| `Status::EntityEvaluated`, code `accepted-entity-evaluation` | kept as a status; reached only through an override of kind `ownEvaluation`, on an element that is `NotSupported` or `Incomplete`; code `own-evaluation`. Display text "Evaluated by the engineer". |
| `BeyondTable1Code`, `BeyondTable1Reason`, `ElementResult.beyondTable1`, `OptionResult.beyondTable1` | `NotSupportedCode`, `NotSupportedReason`, `ElementResult.notSupported`. The codes `multi-winding-transformer`, `no-table1-row` and `hybrid-not-at-gsu` become register entries with `extendsTable1`; `multiple-lines` joins `parallel-paths`. |
| `notLoadResponsive` and its reference, `tripsGenerator` and its basis, `scheme` and `schemeBasis`, enum `SchemeRole`, `Line.exportOnly`, `Line.exportBasis`, class `transmissionLine`, the status codes `not-load-responsive`, `transmission-line-prc-023`, `does-not-trip-generator`, `comm-supervisor-no-trip-on-loss`, `summary.notApplicableClaimed` (sections 4.3, 9.3, 16.1 rules 4, 5, 8, 10) | override of kind `notSubject` with `statementType`; one status code `not-subject-by-statement`; `summary.notApplicableByStatement`; the result shows what the tool determines without the statement. |
| `StudySettings.restraintEvaluation`, `.capabilitySum` | the same fields as `Option`, described by `catalog().choices`. `.voltageIteration` and `.reactiveWithSynchronous` are removed. |
| Section 22: `Evaluation.assumptions`, `ElementResult.assumptions`, `OptionResult.assumptions` | `Evaluation.basis` and the two `basis` key lists. The type `Assumption` and `catalog().assumptions` stay as the software's part of the record. |

---

<!-- PART-2 -->
