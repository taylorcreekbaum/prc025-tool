# PRC-025 Loadability Studio: plan for the simplification of the rules

Date: 2026-12-07. Basis: the owner's design guidance of 2026-12-07, the rules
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
protective element of a relay or trip unit.

---

## 1. Design principles

These ten statements become the first section of the rules. Each is derived
from the owner's guidance.

1. The tool is a calculation engine for the plant arrangements listed in its
   scope, with an interface that makes such a plant quick to set up. It does
   not try to cover every arrangement.
2. The engineer chooses the compliance approach. The tool calculates it and
   documents it.
3. Where the standard leaves a point open and more than one reading is
   reasonable to implement, the tool offers a choice with a stated default. It
   keeps the number of choices small.
4. An arrangement outside the scope is flagged "not supported", with what the
   engineer can do next and where to ask for the feature. The tool does not
   guess.
5. Every calculation the tool selects can be overridden per element by the
   engineer, with a reason. The only boundary is the family of the relay type:
   an impedance criterion for a distance element, a current criterion for an
   overcurrent element, a voltage criterion for a voltage-controlled element.
6. Safety. A simplification may narrow what the tool evaluates. It never
   produces a pass, or a number, without showing how it was obtained. A result
   that is not supported, incomplete, taken out by a statement or obtained
   with an override is never counted as a pass determined by the tool.
7. Every choice, override, statement, exclusion and assumption in effect is
   part of every result and of the report, marked as a default of the software
   or as selected by the engineer. The engineer can add assumptions and can
   reword those the software made.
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
   (`unitCount`).
3. A GSU is a transformer of role `gsu`, two-winding or three-winding (section
   4.2). Exactly one GSU lies between a unit and the grid; `no-gsu-on-path`
   and `two-gsu-in-series` stay Errors (section 5.5, further rules 2 and 3).
   Collector and interconnection transformers keep their roles.
4. A UAT is a transformer of role `uat`. For all topology a UAT is a load: its
   windings are not joined. Today this "UAT-opened network" is used for rules
   2 and 3 of section 5.5 only; it becomes the one network of sections 5 to 8.
5. The relay location is the place of the CTs of the element (sections 5.1 and
   5.2). Removing those CT branches (the cut) must separate the units the
   element carries from every grid symbol (outcome `split`, section 5.3).
   *Behind* is the part without a grid symbol. CTs on the neutral lead of a
   unit measure that unit alone (section 5.2).
6. Operating configurations are named sets of units in service together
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
| (f) | 2x1 combined cycle | CTG1 and CTG2 on generator bus A with GSU-A; STG on generator bus B with GSU-B; high-voltage sides on one bus (or separate lines); operating configurations of section 2.4 |
| (g) | Asynchronous plant | resources (one symbol per feeder, or one for the plant), collector transformers where present, collector bus with its reactive devices, main transformer of role `gsu`, line, grid |
| (h) | Hybrid plant | synchronous units and asynchronous resources on one generator bus and GSU, or on separate GSUs with a common high-voltage bus |

### 2.3 Application at a relay location

This rule replaces the walks of section 5.4 and the table and notes 1, 3, 4
and 5 of section 6. It uses three sets, all found on the network with every
UAT open:

- `B`, the generating units behind the element (section 5.6);
- `Z`, the generating units in the *generator zone* of the relay location
  node: the nodes reached from it without passing a transformer of role `gsu`
  (definition of section 8.5);
- the *part behind*: the equipment in *behind*.

The relay location node is the grid-side node of the cut (several: the first
in file order; all lie in one voltage level, section 5.1, item 6).

| # | Condition (first that applies) | Class (section 5.5) | Application | Table 1 options |
| --- | --- | --- | --- | --- |
| 1 | No node of the cut reaches a grid, and one does with the UATs joined | `uatLowSide` | none: `NotApplicable`, `low-side-uat` | |
| 2 | No node of the cut reaches a grid at all | | `Incomplete`, `no-path-to-transmission` | |
| 3 | The cut does not split | | `NotSupported`, `parallel-paths` (section 3.3) | |
| 4 | `B` is empty and the part behind holds the high-voltage terminal of a UAT | `uat` | `uat` | 13a, 13b |
| 5 | `B` is empty otherwise | `noGeneration` | none: `NotApplicable`, `no-generating-unit-behind` | |
| 6 | The relay location node reaches a grid without passing a GSU | `interconnection` | `interconnectionSync`, `interconnectionAsync` or `interconnectionHybrid`, by the types in `B` | 14 to 16; 17 to 19; pairs |
| 7 | Generator side, `B` holds both types | `generatorSide` | `gsuHybrid` | pairs 7+10, 8+11, 9+12 |
| 8 | Generator side, the cut is made by neutral-side CTs; or the part behind holds exactly one generating unit and no transformer winding, load or reactive device ("the unit alone"); or `B` is smaller than `Z` | `generatorSide` | `syncGenerator` or `asyncGenerator` | 1 to 3; 4 to 6 |
| 9 | Generator side, otherwise (`B` equals `Z`: the relay carries everything that enters the GSU) | `generatorSide` | `gsuSync` or `gsuAsync` | 7 to 9; 10 to 12 |

Row 4 with anything else than UATs supplied through the same CTs:
`NotSupported`, `shared-uat-feeder`. Row 8 and row 9 with more than one GSU
serving the zone: `NotSupported`, `parallel-gsu`.

Check against Figure 5 of the standard: the CTs at the generator carry the
unit alone (row 8, Options 1 to 3); the CTs between the UAT tap and the GSU
have the UAT winding in the part behind and `B` equal to `Z` (row 9, Options 7
to 9). Check for (g): a feeder relay has `B` smaller than `Z` (row 8, Options
4 to 6, Option 5b offered); the relay on the low-voltage side of the main
transformer has `B` equal to `Z` (row 9, Options 10 to 12, no Option 5b).

The cell of options for the application and the relay type is given in
section 3.2 (family table). `Derivation` reports `B`, `Z` and the row used
(`applicationRule`).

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
| Between bus B and GSU-B (low side) | `gsuSync`, 7 to 9, when a UAT or anything else is tapped behind the CTs; otherwise `syncGenerator`, 1 to 3 (same limits) | STG | through GSU-B: STG | 1x1-1, 1x1-2, 2x1 |
| GSU-B high side | `interconnectionSync`, 14 to 16 | STG | none | 1x1-1, 1x1-2, 2x1 |
| Generator tie line, either end | `interconnectionSync`, 14 to 16 | every in-service unit: CTG1; CTG2; CTG1 + CTG2; CTG1 + STG; CTG2 + STG; all three | none | all six |
| High-voltage side of a UAT | `uat`, 13a, 13b | none (section 7, item 9) | none | once |

Configurations that are equal for the relevant units of an element are
evaluated once (section 7, item 4): for the CTG1 relay, SC-1 and 1x1-1 are one
case.

No configuration entered: every combination of the relevant units is evaluated
(D2), up to 8 relevant units (section 7, item 5). Above 8 relevant units the
configurations are a required entry (section 4, point 3); the interface offers
"add configuration: all units in service" with one action.

Check of the scope: in (a) to (h) every cut splits, every generator zone is
served by one GSU, and every relay location named in section 2.2 falls in rows
4, 6, 7, 8 or 9 of section 2.3. No arrangement needs an override or raises a
"not supported" flag. A 21 or 51V-C at a UAT and a 51V-C at the
interconnection have no criterion in Table 1 and are flagged in any
arrangement (section 3.3).

### 2.5 Outside the scope

Each case below gives the status `NotSupported` (section 3.3). The message is
followed, in the interface and in the report, by the sentence with the
feature-request contact.

| Code | Case | Message to the user | Way forward shown with it |
| --- | --- | --- | --- |
| `parallel-paths` | The CTs of the element do not separate generation from the grid: transformers or lines in parallel, a closed tie, a ring. [Std] Attachment 1, "Multiple Lines": not directly addressed by Table 1. | "With the current transformers of this element removed, both sides still reach the Transmission system. The tool does not decide which generation this element carries." | "If the relay is on a Transmission line that is not used exclusively to export energy, record that statement on the element. Otherwise set an override with the application and with the generating units, or the load, to evaluate it for." |
| `parallel-gsu` | More than one GSU serves the generator zone of the element. | "More than one GSU transformer serves the generator bus of this element. The tool calculates the voltage at the relay through one GSU transformer." | "Draw the transformers as one equivalent transformer (combined rating and impedance), or set an override with the option and the voltage at the relay location." |
| `no-table1-criterion` | 21 or 51V-C at a UAT; 51V-C at the interconnection. | "Table 1 has no criterion for this relay type at this location." | "Set an override with the application, option, load and voltage to use, or record your own evaluation." |
| `shared-uat-feeder` | The CTs of a UAT element also supply other transformers, loads or reactive devices. | "These current transformers supply more than the unit auxiliary transformer. Option 13 is written for the current of the unit auxiliary transformer alone." | "Set an override with Option 13a and the load and voltage to use, or record your own evaluation." |
| `summed-inputs-different-ratio` | The element sums current inputs whose CT ratios differ. | "This element sums current inputs with different CT ratios. The tool converts a setting through one ratio." | "Enter the element on one current input with the ratio the relay scales the sum to, or record your own evaluation." |
| `generation-behind-uat` (study) | A generating unit reaches the grid only through a UAT. | "Generating unit {name} is connected on the low-voltage side of a unit auxiliary transformer. The tool treats a unit auxiliary transformer as a load and cannot place this unit." | "Remove the unit if it is not part of the study, or give the transformer the role GSU if the unit exports through it." |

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
    pub options: Vec<ChoiceOption>,
    pub default_option: String,    // id of one of `options`
    pub default_reason: String,
    pub passage: String,           // passage of the standard that leaves the point open
    pub affects: Vec<String>,      // Table 1 options, e.g. ["2a", "2b", "2c", "5a"]
}
pub struct ChoiceOption {
    pub id: String,                // camelCase
    pub label: String,
    pub statement: String,         // what the tool does under this option, one sentence
}
```

*Stored selection* (replaces the four typed fields of `StudySettings`):

```rust
pub struct StudySettings {
    pub choices: Vec<ChoiceSelection>,
}
pub struct ChoiceSelection {
    pub choice: String,            // ChoiceInfo.id
    pub option: String,            // ChoiceOption.id
}
```

Behaviour:

1. A choice without a selection takes its default and is reported as
   "default of the software". A selection, also one equal to the default, is
   reported as "selected by the engineer".
2. A selection that names an unknown choice or option, or a choice listed
   twice, raises `choice-selection-invalid` (Error, study scope: every element
   that the choice affects is `Incomplete`). It is never replaced by the
   default silently.
3. All choices are study-wide. No choice of this plan needs a selection per
   element; the instrument per element is the override (section 3.2).
4. The enums `VoltageIteration`, `RestraintEvaluation` and `CapabilitySum`
   leave the file format and stay inside the engine as the resolved form of
   the selections.
5. Adding a choice later is one catalogue entry and its calculation; no file
   format change and no new dialog.

What the user sees: one dialog "Compliance choices" built from the catalogue.
Per choice: the question, the options with the default marked, the passage of
the standard, the Table 1 options affected, the tag "default" or "selected by
the engineer", and a field for the engineer's wording (section 3.4). The three
choices are listed in section 5.

### 3.2 Overrides per element

*Stored* (`ProtectionElement.elementOverride: Option<ElementOverride>`, JSON
key `elementOverride`; `override` is a reserved word in Rust):

```rust
pub struct ElementOverride {
    pub kind: OverrideKind,                 // calculation | ownEvaluation
    pub application: Option<Application>,   // the rows of Table 1 to use (the 9 values of result::Application, moved to the model)
    pub option: Option<String>,             // the option that decides, e.g. "1b"; hybrid: the synchronous option (section 9.2, note 1)
    pub units_behind: Option<Vec<String>>,  // node ids of the generating units of the criterion
    pub load: Option<EnteredLoad>,          // the criterion load, entered
    pub voltage_kv: Option<f64>,            // the voltage V of section 9.4, entered, kV line-to-line
    pub reason: String,
    pub reference: String,
    pub by: String,
    pub date: String,
}
pub struct EnteredLoad {
    pub mw: Option<f64>,                    // P of S_c, every factor of the row included
    pub mvar: Option<f64>,                  // Q of S_c, every factor of the row included
}
pub enum OverrideKind { Calculation, OwnEvaluation }
```

*Families.* The boundary of an override is the family of the element:

| Family | Element types (section 9.1) | Options of Table 1 |
| --- | --- | --- |
| impedance | 21 | 1a, 1b, 1c, 4, 7a, 7b, 7c, 10, 14a, 14b, 17 |
| overcurrent | 50, 51, 67, 51V-R, L, S, I | 2a, 2b, 2c, 5a, 5b, 8a, 8b, 8c, 9a, 9b, 9c, 11, 12, 13a, 13b, 15a, 15b, 16a, 16b, 18, 19 |
| voltage-controlled | 51V-C | 3, 6 |

The same table gives the cell of every application and replaces the † and x
marks of section 9.2:

| Application | impedance | overcurrent, not directional | overcurrent, directional | voltage-controlled |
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
not name the relay type (67 under Options 2 and 5; 51V-R under Options 8, 11,
13, 15 and 18; 51V-C under Options 3 and 6 on the GSU; trip units at the
interconnection; a stand-alone 50 under Options 15, 16, 18 and 19) the option
is calculated and receives a verdict, and the register entry
`row-of-nearest-relay-type` is listed on the element (section 3.4).

*Behaviour, kind `calculation`.* The evaluation runs in four stages. Each
stage takes the value of the override when it is entered, otherwise the value
the tool derives, otherwise it reports a missing input that names the override
field.

| Stage | Derived by the tool | Replaced by | Neither |
| --- | --- | --- | --- |
| Application | section 2.3 | `application` | the "not supported" reason stands |
| Options evaluated | every option of the cell (D1) | `option`: this option alone decides (section 10.3, elected option) | |
| Generation of the criterion | units behind, per configuration (sections 5.6, 7, 9.4) | `unitsBehind` (those in service, per configuration), or `load` (`S_c = mw + j mvar`, used in every configuration, no factor of Table 1 applied to it) | missing input at `elementOverride.unitsBehind` |
| Voltage | section 8.8 for the option | `voltageKv` (used as `V` of section 9.4; no per-unit factor, ratio or tap applied to it) | missing input at `elementOverride.voltageKv` |

Rules:

1. `option` must be an option of the element's family in the cell of the
   application in effect. Otherwise `override-invalid` (Error, `Incomplete`).
   This is the boundary: an overcurrent criterion cannot be selected for a
   distance element.
2. `application` may be any of the nine values. With a selected application
   the classes `uatLowSide` and `noGeneration` no longer decide the status
   (rows 1 and 5 of section 2.3); the generation must then come from the
   override.
3. `load` or `voltageKv` requires `option`. `unitsBehind` and `load` exclude
   each other. `load` is not accepted with Options 3, 5b, 6 and 13b, whose
   limits use no `S_c`; `voltageKv` is not accepted with Options 5b and 13b.
   An application whose generation type contradicts the units in effect
   (`gsuSync` with asynchronous units behind) is refused. Each violation is
   `override-invalid`; no entered value is ever ignored silently.
4. Every id of `unitsBehind` must be a generating unit of the project
   (`override-invalid`). The flow for a "b" voltage stays that of the
   calculation zone (section 8.5); it is not taken from the override.
5. `reason`, `by` and `date` are required when the override sets
   `application`, `unitsBehind`, `load` or `voltageKv`, or elects an option
   outside the cell the tool derived. They are optional when the override only
   elects an option inside that cell (decision D1). A required field that is
   empty makes the element `Incomplete`, code `inputs-missing`, with a missing
   input at `elementOverride.reason` (or `.by`, `.date`).
6. A "not supported" reason of element scope is lifted when the override
   supplies what the reason left open (column "lifted by" of section 3.3). A
   reason of study scope is not lifted by an override.
7. Hard ranges (section 19.3): `mw` not below 0, `mvar` any sign, `mw` and
   `mvar` not both 0, `voltageKv` above 0.

*Behaviour, kind `ownEvaluation`.* Nothing is calculated. Admissible only on
an element that is `NotSupported` without the override; elsewhere
`override-invalid`. `reason`, `reference`, `by` and `date` are required. The
status is `EntityEvaluated`, code `own-evaluation`. It is not a pass
determined by the tool and is never counted as `Compliant`.

*Result* (`ElementResult.overrideResult: Option<OverrideResult>`):

```rust
pub struct OverrideResult {
    pub kind: OverrideKind,
    pub fields: Vec<OverriddenField>,       // one entry per field set by the engineer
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
}
pub struct WithoutOverride {
    pub status: Status,
    pub status_code: StatusCode,
    pub application: Option<Application>,
    pub governing_option: Option<String>,
    pub margin_percent: Option<Quantity>,
    pub not_supported: Vec<String>,         // NotSupportedCode texts
}
```

The engine evaluates an overridden element twice: without the override (for
`withoutOverride`) and with it. Every `CalcStep` that uses an overridden value
says so in its text. `Summary.overridden` counts the elements whose result
rests on an override that needs a reason (rule 5).

What the user sees: in the element dialog a section "Override" with the
application, the option (the list is limited to the family), the units, the
load, the voltage, and reason, reference, by and date. In the results the
status reads "Compliant (override)", "Non-compliant (override)" or "Evaluated
by the engineer"; the detail shows two columns, "determined by the tool" and
"set by the engineer", and the reason. The report prints the same.

### 3.3 Not supported

*Status.* `Status::NotSupported` replaces `Status::ReviewRequired`. Status
code `not-supported`. Roll-up order, worst first (section 16.1, note 4):
`NonCompliant`, `Incomplete`, `NotSupported`, `EntityEvaluated`, `Compliant`,
`Excluded`, `NotApplicable`. `Summary.notSupported` counts the elements.

*Closed set of reasons.* `NotSupportedCode`, generated by `code_table!`,
replaces `BeyondTable1Code`. Catalogue entry (`catalog().notSupported`):

```rust
pub struct NotSupportedInfo {
    pub code: String,                 // NotSupportedCode
    pub scope: NotSupportedScope,     // element | study
    pub text: String,                 // the message of section 2.5
    pub way_forward: String,          // the second message of section 2.5
    pub lifted_by: Vec<OverrideField>,// what a calculation override must supply; empty: not lifted by an override
}
```

| Code | Scope | Raised when | Lifted by |
| --- | --- | --- | --- |
| `parallel-paths` | element | the cut does not split (section 5.3, outcome `bothSidesReachGrid`) | `application` and (`unitsBehind` or `load`); `voltageKv` where the voltage cannot be derived |
| `parallel-gsu` | element | class `generatorSide` and the set `G` of section 8.5 holds more than one transformer | `option` and `voltageKv` |
| `no-table1-criterion` | element | the cell of section 3.2 is "none" | `application` and `option`; generation and voltage as the stages require |
| `shared-uat-feeder` | element | class `uat` and the part behind holds a transformer that is not a UAT attached by its high-voltage port, a load or a reactive device | `option` = 13a and `load` |
| `summed-inputs-different-ratio` | element | the element names several current inputs whose installed or programmed CT ratios differ | nothing (model it on one input, or own evaluation) |
| `generation-behind-uat` | study | a generating unit reaches a grid only through a transformer of role `uat` | nothing (change the model) |

*How the flag is given.* Result: `ElementResult.notSupported`, a list of
`NotSupportedReason`, and `Evaluation.notSupported` for reasons of study
scope.

```rust
pub struct NotSupportedReason {
    pub code: String,
    pub text: String,
    pub way_forward: String,
    pub related: Vec<String>,         // node ids concerned
    pub lifted: bool,                 // true when an override supplies what the reason left open
}
```

A reason of study scope makes every enabled element `NotSupported`. A reason
of element scope that is not lifted makes the element `NotSupported`; when it
is lifted the element is evaluated with the override and the reason stays in
the list with `lifted = true`. Order in the procedure of section 16.1: after
the Errors, the scope statements, the class rules and the exclusions that
hold; before the verdict.

*Feature-request contact.* Defined in one place:

```rust
// crates/engine/src/catalog.rs
pub const FEATURE_REQUEST_CONTACT: &str = "[contact for feature requests: to be supplied by the owner]";
```

returned as `Catalog.featureRequestContact`. No message of the engine, no
fixture and no fingerprint contains it. The interface and the report append
one sentence, built from the catalogue value: "To ask for this arrangement to
be supported, contact {featureRequestContact}." Replacing the contact is a
change of this one line.

What the user sees: status "Not supported" on the element and in the roll-ups
of its relay and of the study; the message, the way forward with a button
"Set override", and the contact sentence.

### 3.4 The basis record

The basis record is the list of everything that was chosen or assumed for a
result. It extends the assumptions register of section 22 (decision D8).

*Entries the engineer makes for an element* are the existing exclusion claim
(section 15), the override (section 3.2) and one new record that replaces four
separate statements:

```rust
// ProtectionElement.scopeStatement: Option<ScopeStatement>
pub struct ScopeStatement {
    pub reason: ScopeReason,   // notLoadResponsive | transmissionLine | doesNotTripGenerator
                               // | schemeCannotTripOnLossOfComms | other
    pub basis: String,         // required
    pub reference: String,     // required: the evidence
    pub by: String,
    pub date: String,
}
```

An element with a complete statement is `NotApplicable` with the code of the
reason (`not-load-responsive`, `transmission-line-prc-023`,
`does-not-trip-generator`, `comm-supervisor-no-trip-on-loss`, and
`not-subject-by-statement` for `other`) and is counted in
`summary.notApplicableClaimed` (section 16.1, note 5). An empty `basis` or
`reference` makes it `Incomplete`. The tool checks what it can:
`doesNotTripGenerator` only in class `uat` [Std: Option 13];
`schemeCannotTripOnLossOfComms` only for an element of kind 50 in class
`interconnection` (section 9.3); `transmissionLine` not in classes
`generatorSide` and `uat`. A violation is `scope-statement-invalid` (Error,
`Incomplete`).

*What the study stores* (new fields of `Project`, beside `study.choices` and
the three records per element):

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
    pub entry: String,             // key of an entry the software made: "choice:<id>" or "assumption:<id>"
    pub wording: String,           // the engineer's wording, printed in place of the software's statement
    pub written_for: String,       // the `state` of the entry when the wording was written
    pub by: String,
    pub date: String,
}
```

A user assumption changes no number; a number is changed by an input, a choice
or an override. All of it is part of the file and of the study fingerprint
(section 21.2), so a report is tied to the basis it prints.

*What the engine returns with every evaluation*: `Evaluation.basis`, a list
of `BasisEntry`, replaces `Evaluation.assumptions`; `ElementResult.basis` and
`OptionResult.basis`, lists of keys, replace the two `assumptions` lists.

```rust
pub struct BasisEntry {
    pub key: String,               // "choice:capability-sum", "assumption:uat-is-a-load", "override:<elementId>",
                                   // "scope:<elementId>", "exclusion:<elementId>", "user:<id>", "configurations"
    pub kind: BasisKind,           // choice | softwareAssumption | operatingConfigurations | elementOverride
                                   // | ownEvaluation | scopeStatement | exclusion | userAssumption
    pub source: BasisSource,       // softwareDefault | userSelected
    pub title: String,
    pub statement: String,         // the software's wording of what is in effect
    pub state: String,             // what is in effect, as text: option id of a choice; statement of an assumption
    pub wording: Option<String>,   // the engineer's wording, where edited
    pub wording_stale: bool,       // the wording was written for another state
    pub wording_written_for: Option<String>,
    pub reference: String,         // passage of the standard, section of the rules, or the entered reference
    pub effect: Option<AssumptionEffect>,
    pub how_to_change: String,     // the input, choice or override that changes it, or "fixed"
    pub by: String,
    pub date: String,
    pub applies_to: Vec<String>,   // element ids; empty: the whole study
}
```

The list is complete:

1. every choice of the catalogue, once, with the option in effect, marked
   `softwareDefault` or `userSelected`;
2. one entry `configurations`: the entered configurations with their `basis`
   texts (`userSelected`), or "every combination of units" (`softwareDefault`,
   D2);
3. every entry of the register (`catalog().assumptions`, type `Assumption`,
   unchanged) that was applied to at least one element, marked
   `softwareDefault`, with the elements it applies to;
4. every override, own evaluation, scope statement and exclusion claim, marked
   `userSelected`, with reason, reference, by and date;
5. every user assumption, marked `userSelected`.

A test asserts 1 and 4 on every fixture.

*Wording.* The engineer rewords an entry of kind `choice` or
`softwareAssumption` by a `BasisNote`. Entries the engineer made carry their
own text and are edited where they are entered. When the state of an entry no
longer equals `writtenFor` (another option was selected, the software's
statement changed with a new version, the list of devices studied open
changed), the wording is kept in the file and returned with `wordingStale`
set, and `basis-wording-stale` (Warning) is raised. The report then prints
the software's current statement first and the engineer's wording under the
heading "Wording written for an earlier selection: {writtenFor}". The
interface offers "confirm for the current selection" (sets `writtenFor`) and
"delete". A note whose entry no longer exists is returned in
`Evaluation.orphanNotes`, raises `basis-note-orphan` (Warning) and is printed
in an annex. No wording is dropped silently and none is printed as current
when it is not. A user assumption without statement, by or date raises
`user-assumption-incomplete` (Warning) and is printed as incomplete.

*What the report prints.* A section "Basis of the study": (1) compliance
choices: question, option in effect, default or selected, wording; (2)
operating configurations; (3) assumptions of the software that were applied,
with reference, effect and wording; (4) assumptions of the engineer; (5) per
element: override with reason and with what the tool determined without it,
own evaluation, scope statement, exclusion; (6) elements not supported, with
the reason; (7) stale and orphan wordings. Each element page lists the keys
that apply to it.

What the user sees: a panel "Basis" with the same seven groups, a filter by
element, "add assumption", and "edit wording" on every software entry.

*New register entries* that take the place of removed marks and reviews:
`uat-is-a-load` (point 39), `switching-state-as-drawn` with the devices
studied open as its state (point 7),
`reactive-devices-not-in-synchronous-criterion` (point 4),
`synchronous-condenser-as-static-device` (point 5),
`application-by-ct-position` (points 8, 44, 57), `row-of-nearest-relay-type`
(points 12, 62), `hybrid-sum-away-from-gsu` (point 9),
`three-winding-star-equivalent` (points 25, 72), `installed-ratios-used`
(point 31). The other
entries are written from the points kept in section 4, as section 22, rule 3
already states.

### 3.5 What these mechanisms replace

| Existing | Becomes |
| --- | --- |
| `ProtectionElement.optionOverride`, `option-override-invalid` (section 10.3) | `elementOverride.option`, `override-invalid`. `ElementResult.electedOption` and the basis `elected` stay. |
| `appliedOn`, `appliedOnBasis`, enum `AppliedOn`, `applied-on-contradicts-location`, `application-overridden`, `ApplicationSource`, `applicationBasis` (section 6, note 3) | `elementOverride.application` with `reason`; `OverrideResult`. |
| `acceptance`, `Acceptance.covers`, `AcceptanceResult`, the four `acceptance-*` diagnostics, `summary.accepted` (section 16.3) | removed. An arrangement the tool calculates gets its verdict and a basis entry. An arrangement it does not calculate is `NotSupported` until an override of kind `calculation` or `ownEvaluation` is set. |
| `Status::ReviewRequired`, `calculatedStatus`, status codes `beyond-table1`, `beyond-table1-not-calculated`, `ratio-mismatch-unverified`, `summary.reviewRequired`, `summary.beyondTable1` | `Status::NotSupported`, status code `not-supported`, `WithoutOverride`, `summary.notSupported`, `summary.overridden`. |
| `Status::EntityEvaluated`, code `accepted-entity-evaluation` | kept as a status; reached only through an override of kind `ownEvaluation`; code `own-evaluation`. Display text "Evaluated by the engineer". |
| `BeyondTable1Code`, `BeyondTable1Reason`, `ElementResult.beyondTable1`, `OptionResult.beyondTable1` | `NotSupportedCode`, `NotSupportedReason`, `ElementResult.notSupported`. The codes `multi-winding-transformer`, `no-table1-row` and `hybrid-not-at-gsu` become register entries; `multiple-lines` joins `parallel-paths`. |
| `notLoadResponsive` and its reference, `tripsGenerator` and its basis, `scheme` and `schemeBasis`, enum `SchemeRole`, `Line.exportOnly`, `Line.exportBasis` (sections 4.3, 9.3, 16.1 rules 4, 5, 8, 10) | `scopeStatement`. |
| `StudySettings.voltageIteration`, `.restraintEvaluation`, `.capabilitySum` | `study.choices`. `.reactiveWithSynchronous` is removed (point 4). |
| Section 22: `Evaluation.assumptions`, `ElementResult.assumptions`, `OptionResult.assumptions` | `Evaluation.basis` and the two `basis` key lists. The type `Assumption` and `catalog().assumptions` stay as the software's part of the record. |

---

## 4. Triage

Decisions: KEEP (plain rule), CHOICE, NOT-SUPPORTED, REMOVE, MERGE. Where a
point has two parts, the first word is the decision counted in section 4.2.

### 4.1 The 74 points of section 23

| # | Rule in a few words | Decision | Reason | Touches |
| --- | --- | --- | --- | --- |
| 1 | Asynchronous MVA basis: larger of nameplate and reported | KEEP | In scope (g); the standard allows a higher basis, not a lower one | 4.1; `reported-below-nameplate` |
| 2 | Every in-service unit at full P and Q | KEEP | D2 | 7 item 2 |
| 3 | No configurations: every combination up to 8 relevant units; above 8 the "all units only" rule | KEEP the enumeration and the bound (D2); REMOVE rule 6a and 6b: above 8 the configurations are a required entry (missing input at `operatingConfigurations`, `Incomplete`) | The proof rule is the largest single rule of section 7; a required entry is safe and documents the engineer's approach | 7 items 5, 6; 10.1; `OptionResult.allUnitsOnly`; `all-units-configuration-only`, `configuration-enumeration-limit`; fixture `vb18-twelve-feeders` |
| 4 | Reactive devices with synchronous generation left out; alternative at 130 % | KEEP the literal reading; REMOVE the alternative setting. Reachable: override with entered `load` | Rare; Options 1 to 3, 7 to 9 and 14 to 16 name no reactive device | 5.6; `reactiveWithSynchronous`, enum `ReactiveWithSynchronous`; `reactive-device-not-in-synchronous-criterion`; register entry |
| 5 | Synchronous condenser treated as a static device | KEEP the rule; REMOVE the Warning | One register entry says it | 4.1; `synchronous-condenser-not-addressed` |
| 6 | Generating unit behind a UAT left out with a basis | NOT-SUPPORTED: `generation-behind-uat`, study scope | The owner's own example of an edge case | 4.1; `notCountedBasis` (two types); `generation-behind-uat`, `generation-behind-uat-no-basis`; fixture `v11-open-device-and-unit-behind-uat` |
| 7 | One switching state; an element that would gain generation with an open device closed is `Incomplete` | REMOVE the what-if. Reachable: the other state is drawn as its own study. One state stays, as register entry `switching-state-as-drawn` | The what-if re-runs the topology for every open device | 1; 5.5 further rule 6; `alternate-configuration-not-evaluated`, `generation-behind-open-device`; `Breaker.normallyOpenBasis`; new Warning `open-device-bounds-element` (section 4.3) |
| 8 | Relay between one unit and its GSU: application by relay type | MERGE: section 2.3, row 8 ("the unit alone" takes the unit rows) | Options 1 and 7, 2 and 8, 4 and 10, 5a and 11 give the same limits | 6 note 1; `Derivation.applicationCandidates`; fixture `v06-relay-between-unit-and-gsu` |
| 9 | Hybrid vector sum away from the GSU, marked | KEEP the sum; the mark becomes register entry `hybrid-sum-away-from-gsu` | Hybrid plants are in scope (h) | 6 note 2; `hybrid-not-at-gsu` |
| 10 | Hybrid: voltage of the synchronous option in every configuration | KEEP | [Std] Attachment 1; conservative with asynchronous units alone | 9.4 |
| 11 | No split at the interconnection: units reached without a grid symbol are behind; parallel transformer paths: lowest voltage | NOT-SUPPORTED: `parallel-paths` | [Std] "Multiple Lines" are not directly addressed; the generation on each path is the engineer's decision | 5.3 ("behind without a split"); 5.5 rules 7, 8, further rule 5; `multiple-lines`; fixtures `v25-two-plants-on-one-grid`, `figure3-line-relays-two-grids` |
| 12 | Relay types without a row use the nearest row, marked | MERGE: family table of section 3.2; register entry; a verdict is given | Same family, same formula; documented instead of held for review | 9.2 († marks); `no-table1-row` |
| 13 | No criterion for 21 and 51V-C at a UAT and 51V-C at the interconnection | NOT-SUPPORTED: `no-table1-criterion` | Table 1 has none; D6 | 9.2 (x marks); 16.1 rules 13, 14; fixture `v14-no-criterion-and-delta-cts` |
| 14 | Trip units use the overcurrent rows | KEEP | [Std] Attachment 1 | 9.2 |
| 15 | `tripsGenerator = false` read only at a UAT | MERGE: `scopeStatement.reason = doesNotTripGenerator`, admissible in class `uat` only | One record for every statement that takes an element out | 16.1 rule 8, note 1; `tripsGenerator`, `tripsGeneratorBasis`; `trips-generator-flag-ignored` |
| 16 | Several UATs behind one set of CTs: limits summed | KEEP | Plain sum; in scope | 9.4 |
| 17 | Option 13b only with a measurement at or above the Real Power basis of `associatedUnits` | KEEP | Self-check against a measurement taken at part load | 9.4; `associatedUnits`; `measurement-not-usable`; fixtures `v02-*` |
| 18 | Ratio chain through every transformer between relay and GSU; their impedance neglected | KEEP | Numerical method | 8.2, 8.5 |
| 19 | LTC at the end giving the lowest relay voltage | KEEP | [Std] Attachment 1, "Transformers" | 8.3 |
| 20 | Absent `ltc` means none; DETC must be stated | KEEP | Principle 9 | 8.3 |
| 21 | Per-unit convention of the "b" options | KEEP | Worked example | 8.5 |
| 22 | Flow through the GSU for the "b" voltage | KEEP | D2; needed for (b) and (f) | 8.5 |
| 23 | `standardOnePercent` iteration | CHOICE: `calculated-voltage-method` | Engineers follow the standard's example or the exact solution | 8.5; `StudySettings.voltageIteration`; `voltage-iteration-exact-used` |
| 24 | Typical X/R curve | KEEP | D3 | 8.4 |
| 25 | Three-winding star equivalent | KEEP | D4; asked for by the owner | 8.6 |
| 26 | Unit-level field-forcing results summed, lowest coincident voltage | MERGE into point 27: a unit-level result is used only when exactly one synchronous unit is in service behind the element and no transformer lies between; no summing. Several units: the result is entered on the element | The sum of separate simulations is not a simulation of the plant | 8.7 rule 3; `SyncGenerator.fieldForcing` stays |
| 27 | A simulation is usable only with location, initial MW, reference, date and case | KEEP | D7 | 8.7; `simulation-not-usable` |
| 28 | Strict comparisons | KEEP | [Std] "less than", "greater than" | 10.2 |
| 29 | Largest margin governs; ties to the more precise option | KEEP | D1 | 10.3 |
| 30 | Delta CTs: overcurrent by 1/sqrt(3); distance and voltage-dependent by an entered factor | KEEP | Already a flexible input | 11.2; `delta-ct-conversion-*` |
| 31 | Unverified ratio mismatch: verdict for every combination, `ReviewRequired` when they differ | REMOVE. Reachable: `ct-ratio-mismatch` and `vt-ratio-mismatch` (Warnings) stay on the element; the engineer corrects the drawing or the relay record. The installed ratios are used (register entry `installed-ratios-used`) | Up to four verdicts per element for an error of the data | 11.3 rule 4; 16.1 rule 17; `RatioAlternative`, `ratioAlternatives`; status code and diagnostic `ratio-mismatch-unverified`; fixture `v19-two-unverified-ratios` |
| 32 | Distance tested along the load-angle ray; reshaped characteristics flagged | KEEP | Numerical method | 12 |
| 33 | 51V-R compared at full restraint voltage, or at the option's voltage | CHOICE: `restrained-overcurrent-voltage` | Table 1 does not say at which restraint voltage | 13.1; `StudySettings.restraintEvaluation` |
| 34 | Option 5b: arithmetic or vector sum of the capability currents; curve and tolerance rules; not offered on the GSU | CHOICE: `capability-sum` for the sum. The curve and tolerance rules are kept. "Not on the GSU" merges into section 2.3: Option 5b is in the cell of `asyncGenerator` only | The standard's example uses the vector sum; the arithmetic sum is stricter | 14; 6 note 4; `StudySettings.capabilitySum`; fixtures `v09-*`, `v16-option-5b-on-the-gsu` |
| 35 | Exclusions 6 and 7 | KEEP | In scope | 15 |
| 36 | Curve constants and presets to be verified | KEEP | D9 | 14.1 |
| 37 | Multiples of the CT rating | KEEP | Numerical method | 11.1 |
| 38 | A bus always ends a walk; relay between plant equipment and a line | REMOVE. Reachable: a relay on a Transmission line is taken out by `scopeStatement.reason = transmissionLine`; every other line relay is evaluated | The walks are removed (point 56) | 5.4; 5.5 further rule 7; `non-export-line-without-bus`; fixtures `t16-*` |
| 39 | UAT classes decided with every UAT open | KEEP, widened: every UAT is open for all topology (section 2.1, item 4) | One network instead of two | 5.5; fixture `t10c-paralleled-uats` |
| 40 | A custom curve is never read slower than its points | KEEP | Numerical method | 14.1 |
| 41 | Element summing inputs with different ratios: lowest effective ratio | NOT-SUPPORTED: `summed-inputs-different-ratio`. Summing inputs of equal ratio stays | A relay-specific scaling rule the engineer can model on one input | 11.4; diagnostic `summed-inputs-different-ratio`; fixtures `t12-*` |
| 42 | Migration from file format 1 | KEEP; the targets of the table of section 20.3 follow the new fields | Files of version 1 exist | 20.3; `migrate.rs` |
| 43 | Relay location node by the smallest `g - u` | MERGE: the grid-side node of the cut (section 2.3) | A split is now required, so the node is given | 5.3 |
| 44 | "At a unit" only when nothing but the unit and VTs | MERGE: section 2.3, row 8, "the unit alone" | Same test, made on the part behind | 5.4 rule 2 |
| 45 | Parallel GSUs as a current divider within 0.5 % of ratio | NOT-SUPPORTED: `parallel-gsu` | The engineer draws one equivalent transformer | 8.5 ("transformers in parallel"); 10.1; `ParallelGroupUse`, `VoltageBasis.parallelGroup`, `TransformerFlow.share`; `parallel-flow-not-determined`; fixtures `v04-*`, `vb09-*` |
| 46 | Distance toward generation tested reversed; no stated direction: both ways | KEEP | Conservative; part of the characteristic test | 9.1, 12.1; `distance-orientation-not-stated` |
| 47 | No default for unit count, CT connection, 51V voltage unit, nominal voltage basis, distance offset | KEEP | Principle 9 | 19.3 |
| 48 | Shared UAT feeder: Option 13a over every transformer, marked | NOT-SUPPORTED: `shared-uat-feeder` | Option 13 is written for the UAT alone | 5.5 further rule 8; 9.4; `uat-feeder-shared`; fixture `v12-shared-uat-feeder` |
| 49 | `NotApplicable` is not reached through a defect | MERGE: the principle stays as note 3 of section 16.1; its three cases are the Error `generating-unit-not-connected` (kept), point 6 and point 7 | | 4.1, 5.5, 16.1 |
| 50 | A simulation is used only at the place it was taken | KEEP. `remoteEndOfLine` is required when, with the lines removed from the part behind, no GSU high-voltage terminal is reached from the cut; this needs no walk | Guards a reach 44 % too long (section 8.7) | 8.7; `Derivation.simulationLocation` |
| 51 | `EntityEvaluated` | KEEP, reached only by an override of kind `ownEvaluation` | D6 asks for a way out that is not a pass | 16.3 rule 5 |
| 52 | Entered configurations are not extended; Warning when the aggregate is never evaluated | KEEP | D2; the entered list is the engineer's approach | 7 items 10, 11 |
| 53 | Statements that take an element out need a basis and are counted separately | MERGE: `scopeStatement` (basis and reference required) and `elementOverride.reason` | | 4.3, 6, 16.1; `summary.notApplicableClaimed` |
| 54 | All CTs of one element in one voltage level | KEEP | A sum across a transformer is the current of no Element | 5.1; `summed-cts-different-voltage-level` |
| 55 | Neutral-lead CTs measure that unit alone | KEEP | Common at generator relays | 5.2 |
| 56 | Walk rules: open breaker, plant conductor, load and reactive device | REMOVE. Reachable: the application follows the sets of section 2.3 and can be overridden | Largest rule set of section 5; replaced by three set tests | 5.4 rules 1 to 9 and definitions; 4.3 (plant conductor); `line-on-generator-side`; `Derivation.walks`, `.onGsu`, `.atUnit`, `.appliedOnElement`, type `WalkEnd`; fixtures `vb07-*` |
| 57 | Two or more units on one node are not "a unit" | MERGE: section 2.3, rows 8 and 9. A cross-compound set is given the unit rows by an override of the application | | 5.4, 6 note 5 |
| 58 | Units of the calculation where several GSUs serve one zone; parallel group at the lowest ratio | KEEP the units of the calculation (needed for a three-winding GSU and for (b) and (f)). The parallel group goes with point 45 | | 8.5; 7 item 3 |
| 59 | The high-voltage side is port `hv` or `w1` | KEEP | Guards the UAT classes | 4.2; `transformer-winding-order` |
| 60 | 51V-R: the margin is that of the deciding comparison | KEEP | Numerical method | 10.2, 13.1 |
| 61 | File reading: repeated key, `null`, display values | KEEP | Robust interface | 20.2 |
| 62 | Kind and curve must agree; stand-alone 50 on the GSU high side is calculated and held for review | KEEP kind and curve. The stand-alone 50 merges into the family table of section 3.2 and receives a verdict; a supervisory element of a scheme that cannot trip on loss of communications is taken out by `scopeStatement` | The guidelines state that instantaneous elements have the same loadability issue | 9.1, 9.3; `scheme`, `schemeBasis`, enum `SchemeRole`; `scheme-role-ignored`; fixture `v24-kind-and-curve-at-the-interconnection` |
| 63 | Exclusion 3 | KEEP. Only `Compliant` of the supervised element holds the exclusion; `NotSupported` and `EntityEvaluated` do not | | 15 rules 8, 9 |
| 64 | Sign of the distance offset | KEEP | | 12.1 |
| 65 | A transformer without a role makes every connected element `Incomplete` | KEEP | | 4.2; `transformer-role-missing` |
| 66 | Acceptance: unknown code in `covers` | REMOVE. Not needed: the acceptance is removed and an own evaluation names no code | | 16.3 rule 7; `acceptance-code-unknown` |
| 67 | Fingerprint ignores swapped ends and bus ports | KEEP | | 21.2 |
| 68 | Hard ranges | KEEP, with the ranges of the override fields added | | 19.3 |
| 69 | Option 5b counts under D1 | KEEP | D1 | 10.3, 14.4 |
| 70 | Exclusions 1, 2, 4, 5 claimed, not verified; Exclusion 8 on the trip unit | KEEP | | 15 |
| 71 | Plausibility thresholds | KEEP | Self-check; no verdict changes | 18 |
| 72 | A three-winding GSU or collector transformer between relay and grid puts the element beyond Table 1 | REMOVE the mark. Reachable: the element is evaluated by section 8.6 and carries register entry `three-winding-star-equivalent` | The owner asked for the three-winding model | 5.5 further rule 4; 8.6 item 7; `multi-winding-transformer`; fixture `t14-three-winding-gsu` |
| 73 | File format 2 is unreleased and changed in place | KEEP | | 20.1 |
| 74 | State of the work: engine and report not implemented | KEEP | | 18, 21.1; `engine-not-implemented` |

### 4.2 Count

| Decision | Points | Count |
| --- | --- | --- |
| KEEP | 1 to 5, 9, 10, 14, 16 to 22, 24, 25, 27 to 30, 32, 35 to 37, 39, 40, 42, 46, 47, 50 to 52, 54, 55, 58 to 65, 67 to 71, 73, 74 | 50 |
| CHOICE | 23, 33, 34 | 3 |
| NOT-SUPPORTED | 6, 11, 13, 41, 45, 48 | 6 |
| REMOVE | 7, 31, 38, 56, 66, 72 | 6 |
| MERGE | 8, 12, 15, 26, 43, 44, 49, 53, 57 | 9 |

Six of the points kept lose a part (3, 4, 5, 9, 58, 62).

### 4.3 Other rules, statuses, codes and fields that exist only for an arrangement outside the scope

| Section | Item | Decision | Reason | Touches |
| --- | --- | --- | --- | --- |
| 4.3 | `Line.exportOnly`, `Line.exportBasis`, class `transmissionLine`, rule 1 of 5.5, rule 5 of 16.1 | MERGE: `scopeStatement.reason = transmissionLine` on the element | A line is a conductor with a nominal voltage; whether a relay on it is subject is the engineer's statement | `line-declared-not-export-only`, `non-export-line-is-only-path`, `multiple-export-lines`; `LocationClass::TransmissionLine` |
| 5.3 | Outcome `bothSidesReachGrid` evaluated; "behind without a split" | NOT-SUPPORTED: `parallel-paths` (point 11) | | `Derivation.split` keeps its three values |
| 5.5 | Rules 2 and 3 on a second, UAT-opened network | MERGE: one network with every UAT open (point 39) | | 5.5 |
| 5.5 | Further rules 2 and 3: `no-gsu-on-path`, `two-gsu-in-series` | KEEP as Errors | Defects of the roles; the message says which role to change | 18 |
| 6 | Note 3: `appliedOn` within the class only | MERGE: override of the application, any application, family boundary (section 3.2) | The owner's override | see section 3.5 |
| 7 | Item 6: proof that "all units in service" is the most restrictive case | REMOVE (point 3) | | 7; 10.1 |
| 8.5 | Rule 3: several GSUs that are not a parallel group leave the "b" options unavailable | NOT-SUPPORTED: `parallel-gsu` (point 45) | One flag for every case of several GSUs on one zone | `parallel-flow-not-determined` |
| 9.3 | Scheme roles | MERGE (point 62) | | 9.3; 16.1 rule 10 |
| 10.3 | `optionOverride` | MERGE: `elementOverride.option` | | 10.3 |
| 11.3 | Rule 4, verdict per ratio combination | REMOVE (point 31) | | 11.3 |
| 16.1 | Rules 4, 5, 8, 10: four statements with four pairs of fields | MERGE: `scopeStatement` | | `not-load-responsive-claimed` removed; the status codes stay |
| 16.1 | Rules 13, 14, 16, 17; status `ReviewRequired`; `calculatedStatus` | REMOVE; replaced by `NotSupported` and `WithoutOverride` | | 16.2, 17.1, 17.2 |
| 16.3 | Acceptance with `covers` | REMOVE; replaced by the override (points 51, 66) | | `acceptance-incomplete`, `acceptance-does-not-cover`, `acceptance-code-unknown`, `acceptance-not-needed` |
| 17 | `Summary.reviewRequired`, `.beyondTable1`, `.accepted` | REMOVE; `Summary.notSupported`, `.overridden` added | | 17.2 |
| 22 | Register as a list of ids per element | MERGE: basis record (section 3.4) | D8 extended | 22 |

Sections 12 to 15 hold nothing that exists only for an arrangement outside the
scope. They change only where they name a removed status or field (section 15,
rule 9; section 13.1, the study setting).

### 4.4 Check against the safety property

| Change | What prevents a silent pass or a silently wrong number |
| --- | --- |
| Review gates removed for a three-winding GSU, a row of the nearest relay type, a hybrid sum away from the GSU, a stand-alone 50 | The verdict carries a register entry on the element and in the report, and can be overridden. |
| Ratio combinations removed | `ct-ratio-mismatch` and `vt-ratio-mismatch` stay Warnings on the element. |
| Open-device what-if removed | An element that is `NotApplicable` for no generation behind, with a normally open breaker on the boundary of its part behind, carries `open-device-bounds-element` (Warning) naming the breaker. The register entry lists every device studied open. |
| `exportOnly` removed | Every line relay is in the study until the engineer states otherwise; the former default `exportOnly = true` had the same direction. |
| Scope statements in one record | Basis and reference required; three checks by the tool; counted in `summary.notApplicableClaimed`. |
| Overrides | Family boundary; reason required; the result shows what the tool determined; counted in `summary.overridden`; status text carries "(override)"; own evaluation only where the tool has no result and never `Compliant`. |
| Not supported | Never `Compliant`; ranks worse than `Compliant` in every roll-up. |
| More than 8 relevant units, no configuration | `Incomplete` until configurations are entered. |
| Every UAT open | A generating unit cannot stay unseen behind a UAT: the study is flagged. |
| Choices | An invalid selection is an Error, not the default. |

---

## 5. Compliance choices

| Id | Question as the engineer reads it | Options | Default | Why this default | Affects |
| --- | --- | --- | --- | --- | --- |
| `restrained-overcurrent-voltage` | "A voltage-restrained overcurrent element (51V-R): which pickup is compared with the limit?" | `fullRestraintVoltage`: the pickup setting at 100 % restraint voltage. `optionVoltage`: the effective pickup at the voltage of the option | `fullRestraintVoltage` | Table 1 states the criterion for the pickup setting; it is today's default (section 13.1). `restrained-pickup-below-limit` (Warning) stays and shows when the stricter reading fails | Options 2a, 2b, 2c, 5a; 51V-R under Options 8, 11, 13, 15, 18 |
| `capability-sum` | "Option 5b: how are the capability currents of the resources and reactive devices behind the element added?" | `arithmetic`: sum of the magnitudes. `vectorAtRatedPowerFactor`: vector sum as in the example of the standard | `arithmetic` | The stricter of the two (3690 A against 3470 A in the standard's example); it is today's default (section 14.3). Both sums stay in the result | Option 5b |
| `calculated-voltage-method` | "Options with a calculated generator bus voltage: which method?" | `exact`: closed-form solution. `standardOnePercent`: the iteration of the standard's example, stopped at 1 % | `exact` | Decision D5; the two differ in the sixth digit on the standard's example (0.999615 against 0.999610) | Options 1b, 2b, 7b, 8b, 9b with a two-winding GSU |

Passages recorded in the catalogue: Table 1, column "Pickup Setting Criteria"
of Options 2a to 2c and 5a; Table 1, Option 5b, and the Option 5b example of
the Application Guidelines; Table 1, Options 1b, 2b, 7b, 8b, 9b, and the
Option 1b example of the Application Guidelines.

Not made a choice, because one plain reading is enough and the override or an
input covers the other: reactive devices with synchronous generation (point
4), the asynchronous MVA basis (point 1, input `reportedMva`), the Real Power
basis of a synchronous unit (input `electedMw`), the stand-alone 50 (point
62), the generation on one of several export lines (point 11, override).

---

## 6. What is deleted, merged and added

### 6.1 Deleted or merged

Rules (sections of `docs/architecture.md`):

- 4.1: unit behind a UAT; 4.3: export-only statement and plant conductor.
- 5.3: "behind without a split" and the `g - u` rule; 5.4: the whole section;
  5.5: rules 1, 7 and 8, further rules 4 to 8, the second network.
- 6: the table and notes 1, 3, 4, 5, replaced by section 2.3 of this plan.
- 7: item 6. 8.5: "transformers in parallel". 8.7: summing of rule 3.
- 9.2: the † and x marks; 9.3: scheme roles. 10.3: `optionOverride` wording.
- 11.3: rule 4; 11.4: effective ratio of summed inputs.
- 16.1: rules 4, 5, 8, 10, 13, 14, 16, 17; 16.3: the whole section.
- 22: rewritten as the basis record. 23: 21 of 74 points leave the list (6
  removed, 6 not supported, 9 merged).

Statuses: `ReviewRequired` removed, `NotSupported` added; seven stay seven.

Status codes (26 to 25): `beyond-table1`, `beyond-table1-not-calculated`,
`ratio-mismatch-unverified` removed; `accepted-entity-evaluation` renamed
`own-evaluation`; `not-supported` and `not-subject-by-statement` added.

Beyond-Table-1 codes: all 7 removed; 6 not-supported codes take their place.

Diagnostic codes (94 to 75). Removed, 26: `generation-behind-uat`,
`generation-behind-uat-no-basis`, `non-export-line-without-bus`,
`line-declared-not-export-only`, `non-export-line-is-only-path`,
`line-on-generator-side`, `alternate-configuration-not-evaluated`,
`generation-behind-open-device`, `multiple-export-lines`,
`synchronous-condenser-not-addressed`,
`reactive-device-not-in-synchronous-criterion`,
`configuration-enumeration-limit`, `all-units-configuration-only`,
`applied-on-contradicts-location`, `application-overridden`,
`option-override-invalid`, `scheme-role-ignored`,
`trips-generator-flag-ignored`, `not-load-responsive-claimed`,
`acceptance-incomplete`, `acceptance-does-not-cover`,
`acceptance-code-unknown`, `acceptance-not-needed`,
`ratio-mismatch-unverified`, `summed-inputs-different-ratio`,
`parallel-flow-not-determined`. Added, 7: `override-invalid` (Error),
`scope-statement-invalid` (Error), `choice-selection-invalid` (Error),
`open-device-bounds-element` (Warning), `basis-wording-stale` (Warning),
`basis-note-orphan` (Warning), `user-assumption-incomplete` (Warning).

Model fields removed: `ProtectionElement.scheme`, `.schemeBasis`,
`.appliedOn`, `.appliedOnBasis`, `.tripsGenerator`, `.tripsGeneratorBasis`,
`.notLoadResponsive`, `.notLoadResponsiveReference`, `.optionOverride`,
`.acceptance` (10); `SyncGenerator.notCountedBasis`,
`AsyncResource.notCountedBasis`, `Line.exportOnly`, `Line.exportBasis`,
`Breaker.normallyOpenBasis` (5); the four fields of `StudySettings`. Types
removed from the model: `AppliedOn`, `SchemeRole`, `Acceptance`,
`ReactiveWithSynchronous`.

Result fields removed: `ElementResult.calculatedStatus`, `.applicationSource`,
`.applicationBasis`, `.ratioAlternatives`, `.beyondTable1`, `.acceptance`,
`.assumptions`; `Derivation.walks`, `.onGsu`, `.atUnit`,
`.applicationCandidates`, `.appliedOnDerived`, `.appliedOnResolved`,
`.appliedOnElement`; `OptionResult.beyondTable1`, `.allUnitsOnly`,
`.assumptions`; `VoltageBasis.parallelGroup`; `TransformerFlow.share`;
`Summary.reviewRequired`, `.beyondTable1`, `.accepted`;
`Evaluation.assumptions`; `LocationClass::TransmissionLine`. Types removed:
`WalkEnd`, `RatioAlternative`, `BeyondTable1Reason`, `AcceptanceResult`,
`ParallelGroupUse`, `ApplicationSource`.

Fixtures (50 cases under `crates/engine/tests/fixtures/cases`). Deleted, 5,
because the rule they test is gone or two cases became one:
`t12-summed-inputs-mismatch-on-x`, `t16-gsu-high-side-without-bus`,
`v04-parallel-gsu-different-taps`, `vb09-parallel-gsu-ratios-within-tolerance`,
`v25-two-plants-on-one-grid`. Expected result changed, 17:
`figure3-line-relays-two-grids`, `t12-summed-inputs-different-installed-ratios`,
`t14-three-winding-gsu`, `t16-gsu-high-side-with-bus`,
`v04-parallel-gsu-transformers`, `v06-relay-between-unit-and-gsu`,
`v11-open-device-and-unit-behind-uat`, `v12-shared-uat-feeder`,
`v14-no-criterion-and-delta-cts`, `v16-option-5b-on-the-gsu`,
`v17-statements-need-a-basis`, `v19-two-unverified-ratios` (now: two Warnings
and one verdict on the installed ratios),
`v24-kind-and-curve-at-the-interconnection`, `vb07-load-at-the-unit-terminals`,
`vb07-two-units-on-one-node`, `vb07-walk-toward-the-gsu` (same application,
found by the sets of section 2.3), `vb18-twelve-feeders`. In the other 28
cases only names change (`beyondTable1`, removed fields). The `project` block
of every remaining fixture, of `project-v2.json` and of
`spec/examples/S1.json` to `S4.json` is rewritten for the removed and new
fields. The test `study_defaults_follow_the_owner_decisions` is rewritten to
assert the defaults of `catalog().choices`.

Rough size, as an estimate: about 680 lines of the rules are removed and about
250 are added (3242 to about 2800); diagnostic codes fall from 94 to 75;
fifteen model fields and twenty-three result fields go; the two-step path
"calculated, held for review, accepted" disappears from the procedure of
section 16.1, which shrinks from 18 rules to 13.

### 6.2 Added

- Rules: section 1 "Design principles" (section 1 of this plan); "Supported
  scope" (section 2); the four mechanisms (section 3); the procedure of
  section 16.1 in the new order: disabled; Error; reason of study scope;
  missing required statement field; scope statement; own evaluation; class
  rules; direction; exclusion that holds; reason of element scope not lifted;
  exclusion lacking an input; `Incomplete` verdict; verdict.
- Model: `ElementOverride`, `OverrideKind`, `EnteredLoad`, `ScopeStatement`,
  `ScopeReason`, `ChoiceSelection`, `UserAssumption`, `BasisNote`;
  `ProtectionElement.elementOverride`, `.scopeStatement`;
  `StudySettings.choices`; `Project.assumptions`, `Project.basisNotes`;
  `Application` moves
  from the result to the model.
- Result: `Status::NotSupported`; `NotSupportedReason`; `OverrideResult`,
  `OverriddenField`, `WithoutOverride`; `BasisEntry`, `BasisKind`,
  `BasisSource`; `ElementResult.notSupported`, `.overrideResult`, `.basis`;
  `OptionResult.basis`; `Derivation.zoneUnitIds`, `.applicationRule`;
  `Summary.notSupported`, `.overridden`; `Evaluation.basis`, `.notSupported`,
  `.orphanNotes`.
- Catalogue: `choices` (`ChoiceInfo`), `notSupported` (`NotSupportedInfo`),
  `featureRequestContact`; the register entries of section 3.4.
- Field paths (section 19): `study.choices[<choice>]`, `elementOverride.*`,
  `scopeStatement.*`, `assumptions[<id>].*`, `basisNotes[<entry>]`.
- Fixtures, about 12: arrangements (b), (c), (d), (e), (f) with its six
  configurations, (h); an override with `unitsBehind` on one of two export
  lines; an override with entered load and voltage for a 21 at a UAT; an
  overcurrent option refused for a distance element; an own evaluation; a
  scope statement; a basis record with a default, a selection, a stale wording
  and an orphan note.
- Interface: dialog "Compliance choices"; section "Override" and "Not subject
  to PRC-025" in the element dialog; panel "Basis"; display of "Not
  supported" with the contact sentence. Report: section "Basis of the study".

### 6.3 File format

The schema version stays 2. Version 2 has not been released and is changed in
place (section 20.1, point 73). Files written by earlier builds of version 2
are not migrated; the fixtures and examples are rewritten. The step from
version 1 (section 20.3, `migrate.rs`) is retargeted: an elected option goes
to `elementOverride.option`; a statement of version 1 that took an element out
goes to `scopeStatement` with an empty `basis`, so the element is `Incomplete`
until the basis is entered, as today for `appliedOnBasis`; study settings go
to `study.choices`.

### 6.4 Order of application

Four pieces of work, each ending with a compiling workspace and passing
tests. The calculation engine is not implemented (point 74), so no evaluation
code changes.

1. Rules and closed code sets: `docs/architecture.md` in full; the code tables
   of `catalog.rs`; `Status`; the `expected` blocks of the fixtures; deletion
   of the five fixtures.
2. Model, file format and migration: `model/*.rs`, `migrate.rs`,
   `fingerprint.rs`, field specifications, every `project` block, the
   TypeScript bindings and what the application needs to compile.
3. Result contract, catalogue content and new fixtures: `result.rs`, the
   choices, the not-supported table, the register entries, the new fixtures,
   `docs/calculation-basis.md`.
4. Interface and report: the dialogs, the "Basis" panel, the report section.

---

## 7. What does not change

- Numerical methods: nominal voltage, ratio chain and taps (sections 8.1 to
  8.3); transformer impedance and typical X/R (8.4, D3); calculated voltage of
  a two-winding GSU by the closed form (8.5, D5) apart from the parallel
  group; three-winding star equivalent (8.6, D4); the voltage of every option
  (8.8); load and limit formulas (9.4); strict comparison and margin (10.2);
  settings conversion (11.1, 11.2); the distance characteristic test (12);
  51V-R and 51V-C (13); time characteristics, tolerances and the Option 5b
  test (14); exclusions (15); the numerical policy of section 9.4.
- Worked examples of the standard as tests: `spec/examples/S1.json` to
  `S4.json` and the checks quoted in the rules (Option 1b: 0.999615 per unit;
  Option 14b: 26.04 ohm secondary; Option 5b: 3690 A and 3470 A).
- Result contract outside the fields named in section 6: `Quantity`, missing
  inputs with field paths, `CalcStep`, plot data, fingerprint, report
  interface.

Owner decisions:

| Decision | State |
| --- | --- |
| D1 verdict | Unchanged. The elected option is `elementOverride.option`. |
| D2 operating configurations | Unchanged. Above the bound of 8 relevant units the configurations become a required entry in place of the "all units only" rule (point 3). |
| D3 complex impedance | Unchanged. |
| D4 three-winding GSU | Unchanged. Its result is no longer held for review (point 72). |
| D5 closed-form low-side voltage | Unchanged; the iteration of the standard stays as an option of choice `calculated-voltage-method`. |
| D6 cells without a criterion | Reshaped. Before: calculated cases beyond the rows were held as `ReviewRequired` until accepted, and cells without a criterion became `EntityEvaluated` after acceptance. Now: cases the tool calculates receive a verdict with a register entry; cells without a criterion are `NotSupported` until the engineer sets an override or records an own evaluation; neither is counted as a pass determined by the tool. Reason: the guidance asks for a flag, an override and documentation in place of a gate, and asks for the three-winding model. |
| D7 simulation results as inputs with provenance | Unchanged. Unit-level results are no longer summed (point 26). |
| D8 assumptions register | Extended into the basis record (section 3.4): the register is its software part; choices, overrides, statements and the engineer's assumptions and wordings are added. |
| D9 licence, platform, presets | Unchanged. |

---

## 8. Questions for the owner

1. Elements the tool calculates outside the literal rows of Table 1 (three-
   winding GSU, a row written for another relay type of the same family, a
   stand-alone 50 at the interconnection, a hybrid sum away from the GSU) now
   receive a verdict with an entry in the basis record, without an acceptance
   step. Agreed? Default applied: yes.
2. A relay on one of several export lines, or on one of several parallel GSU
   transformers, is flagged "not supported" and evaluated through an override
   in which the engineer names the generation. Should the tool instead
   evaluate each such line for the whole plant output without being asked?
   Default applied: flag and override.
3. An element the tool cannot calculate, for which the engineer records an own
   evaluation, is shown as "Evaluated by the engineer" and is never counted as
   compliant. Keep this status? Default applied: yes.
4. With more than 8 generating unit symbols relevant to an element and no
   operating configuration entered, the element is incomplete until at least
   one configuration is entered (one action adds "all units in service").
   Acceptable? Default applied: yes.
5. What is the contact for feature requests? Default applied: a placeholder in
   one line of the catalogue.
