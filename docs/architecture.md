# PRC-025 Loadability Studio: architecture and engine rules

This document is the contract of the calculation engine. It states what the
engine receives, what it returns, and every rule that turns one into the
other, precisely enough that two implementers would write the same engine.
The data types are in `crates/engine/src/model/` (input) and
`crates/engine/src/result.rs` (output); section numbers of this document are
quoted in their comments.

Three kinds of statement appear below and are kept apart:

- **[Std]** a rule taken from the text of PRC-025-2 (requirement, Attachment
  1, Table 1);
- **[Ex]** a convention taken from the worked examples of the standard;
- **[Tool]** a rule chosen for this tool where the standard is silent. Every
  [Tool] rule that affects a number or a verdict is collected in section 23
  and is shown in the basis record (section 22): as an entry of the
  register of the software's assumptions (section 22.1), as a compliance
  choice (section 22.2) or as a selection made through an input (section
  22.3). Every entry of the record carries one of the four origins of
  section 1.1, principle 7: text of the standard, worked example,
  engineering judgement or choice of the user.

Owner decisions D1 to D9 are referred to by number where they fix a rule.

## 1. Scope and applicability

### 1.1 Design principles

These ten statements come first. Each is derived from the owner's design
guidance of 2026-12-07, and the later sections apply them. The owner's
additions of 2026-12-20 are applied in section 7 (operating
configurations), section 16.4 (the notice on every override), section 21.3
(confirmation of the plant information before a report) and section 21.4
(the document "Recommendations").

Words used: *the tool* is the engine with its interface; *the user* is the
person who works with the tool; *Table 1* is Table 1 of PRC-025-2,
Attachment 1; an *element* is one protective element of a relay or trip
unit. The tool does not assume that the user is an engineer: every text it
shows says "the user" (owner's addition of 2026-12-20).

1. The tool is a calculation engine for the plant arrangements listed in its
   scope (section 1.3), with an interface that makes such a plant quick to
   set up. It does not try to cover every arrangement.
2. The user chooses the compliance approach. The tool calculates it and
   documents it.
3. Where the standard leaves a point open and practice differs, the tool
   offers a choice (section 22.2). The default is the
   reading of the standard's own text or worked example; the stricter
   reading is the other option, and each option says which of the two is
   the more conservative. The number of choices stays small (four).
4. An arrangement outside the scope is flagged "not supported", with what
   the user can do next and where to ask for the feature (sections 1.3
   and 16.3). The tool does not guess.
5. Whatever the tool determines for an element can be replaced by the
   user, with a reason: the calculation, whether the element is subject
   to the standard, or an evaluation made outside the tool (section 16.4).
   The only boundary is the measured quantity: an impedance criterion for a
   distance element, a current criterion for an overcurrent element.
6. Safety. A simplification may narrow what the tool evaluates. It never
   produces a pass, or a number, without showing how it was obtained. The
   count of compliant elements holds only verdicts the tool determined
   itself; a result that rests on an override, a statement or an own
   evaluation, or that is not supported or incomplete, is counted apart
   (section 17.2). An operating configuration that the user de-selects
   stays on record and is printed (section 7), and no report is issued
   before the user has confirmed the plant information, the parts the tool
   built by inference or default included (section 21.3).
7. Every choice, selection made through an input, override, exclusion,
   de-selected operating configuration and assumption in effect is part of
   every result and of the report, marked as
   a default of the software or as selected by the user, with its origin
   (text of the standard, worked example, engineering judgement, choice of
   the user). The user can add assumptions and add wording to the
   entries the software made; the software's statement of what was
   calculated is always printed (section 22).
8. Flexible inputs come before special rules. A one-off arrangement is
   handled by how it is drawn, by entered values or by an override, not by a
   rule of its own.
9. A value that is not entered is a missing input. No input has a silent
   default (section 19.3).
10. The tool checks itself: closed sets of codes, the worked examples of the
    standard as tests, and tests that keep the rules and the catalogue in
    step.

### 1.2 Scope and applicability

1. The tool evaluates the settings of load-responsive protective elements
   against PRC-025-2 Attachment 1, Table 1, and produces the evidence asked
   for by Measure M1. [Std] Requirement R1 applies to load-responsive
   protective relays on: generating units; generator step-up (GSU)
   transformers; unit auxiliary transformers (UAT) that supply the overall
   auxiliary power necessary to keep generating units online; Elements that
   connect the GSU transformers to the Transmission system and are used
   exclusively to export energy directly from a generating unit or plant;
   Elements used to aggregate dispersed power producing resources.
2. Element types evaluated: phase distance (21), phase overcurrent (50, 51),
   directional phase overcurrent (67), voltage-restrained (51V-R) and
   voltage-controlled (51V-C) overcurrent, and the long-time, short-time and
   instantaneous elements of low-voltage trip units.
3. The tool does not decide whether a facility is subject to the standard.
   The user draws the facilities that are. The tool does decide, from
   the diagram, which elements are outside Table 1 (section 16) and says
   why. Where the user states that an element is not subject to the
   standard, the statement is recorded on the element with its reason
   (override of kind `notSubject`, section 16.4), and the result shows what
   the tool determines without it.
4. The tool performs no dynamic simulation, no short-circuit calculation and
   no coordination study. Simulated quantities are inputs with provenance
   (D7).
5. One switching state of the plant is studied, the state as drawn: a
   breaker drawn open (`normallyOpen = true`) is open, all others are
   closed [Tool: register entry `switching-state-as-drawn`, whose state
   lists the devices drawn open]. No other state is evaluated, and the tool
   closes no device to see what would change. Combinations of generating
   units in service are covered by operating configurations (section 7): a
   unit is taken out of service by a configuration, not by a breaker. A
   unit that a device drawn open cuts off from every grid symbol is an
   Error on every enabled element (`generating-unit-not-connected`, section
   4.1, item 5), and an element whose part behind ends at a device drawn
   open carries `open-device-bounds-element` (section 5.4, item 3). Another
   switching state is another study.

### 1.3 Supported arrangements and what is outside

*How a plant is drawn.*

1. One `grid` symbol is the Transmission system at one point of
   interconnection.
2. A generating unit is one `syncGenerator` or one `asyncResource` symbol
   (section 4.1). An asynchronous symbol may stand for many identical units
   (`unitCount`): one symbol per feeder, or one for the plant.
3. A GSU is a transformer of role `gsu`, two-winding or three-winding
   (section 4.2). Exactly one GSU lies between a unit and the grid:
   `no-gsu-on-path` and `two-gsu-in-series` are Errors (section 5.5,
   further rules 2 and 3). Collector and interconnection transformers have
   roles of their own.
4. A UAT is a transformer of role `uat`. For all topology a UAT is a load:
   its windings are not joined. The one network of sections 5 to 8 is *the
   study network*: the plant as drawn, breakers drawn open not conducting,
   every UAT open (section 5.4, item 1).
5. Every generating unit must reach a grid symbol on the study network. A
   unit is taken out of service by an operating configuration, not by an
   open breaker. One connectivity pass (section 5.4, item 2) finds the
   units that do not:
   - a unit that reaches no grid symbol, and reaches none with the UATs
     joined either (no branch on port `t`, or separated by a device drawn
     open): `generating-unit-not-connected` (Error, section 4.1, item 5),
     which concerns every enabled element;
   - a unit that reaches a grid symbol only with the UATs joined: the "not
     supported" reason `generation-behind-uat` (below), on every enabled
     element.

   The pass makes no second evaluation. An element whose part behind has a
   device drawn open on its boundary carries `open-device-bounds-element`
   (Warning), which names the device: the state with that device closed is
   not evaluated.
6. The relay location is the place of the CTs of the element (sections 5.1
   and 5.2). Removing those CT branches (the cut) must separate the units
   the element carries from every grid symbol (outcome `split`, section
   5.3). *Behind* is the part without a grid symbol. The one case evaluated
   without a split is an element on one of several export paths (section
   5.3). CTs on the neutral lead of a unit measure that unit alone (section
   5.2).
7. Operating configurations are generated by the tool from the generating
   units and from the dependences the user enters ("runs only when at
   least one of these units is in service"). All of them are evaluated
   unless the user de-selects one (section 7, D2 and the owner's additions
   of 2026-12-20). One limit holds: an element is evaluated for up to 256
   combinations of states. An element with nine or more independent units
   among its relevant units has more and is `Incomplete` until states are
   de-selected; the tool picks no reduced set itself, and the page
   "Operating configurations" de-selects the states out of service of
   those units in one action (section 7, item 9).

*Arrangements evaluated automatically.* Each arrangement may have UATs, a
two-winding or three-winding GSU, and relays at the generator terminals, on
either side of the GSU, on the high-voltage side of a UAT and on the
Elements that connect the GSU to the Transmission system. An asynchronous
plant has no UAT unless the user enters one: its station service
transformer normally takes no generating unit out of service when it is
lost and then has the role `other` (section 4.2; owner, 2026-12-24).

| | Arrangement | Drawn as |
| --- | --- | --- |
| (a) | One synchronous unit, GSU, generator tie line | unit, generator bus with the UAT tap, GSU, line, grid |
| (b) | 1x1 combined cycle, shared generator bus | CTG and STG on one generator bus, one GSU, line, grid |
| (c) | 1x1 combined cycle, separate GSUs | CTG and STG each with its own GSU; the two high-voltage sides on one bus; one line; grid |
| (d) | Several units, common high-voltage bus | every unit (or block) with its own GSU; all high-voltage sides on one bus; one line; grid |
| (e) | Several units, separate interconnections | every unit (or block) with its own GSU and its own line to a grid symbol; no closed tie between the blocks |
| (f) | 2x1 combined cycle | CTG1 and CTG2 on generator bus A with GSU-A; STG on generator bus B with GSU-B; high-voltage sides on one bus (or separate lines); the dependence and the six states of the worked example of section 7 |
| (g) | Asynchronous plant | resources (one symbol per feeder, or one for the plant), collector transformers where present, collector bus with its reactive devices, main transformer of role `gsu`, line, grid |
| (h) | Hybrid plant | synchronous units and asynchronous resources on one generator bus and GSU, or on separate GSUs with a common high-voltage bus |

A three-winding GSU with a unit on each low-voltage winding is within every
arrangement: each winding has its own generator zone (section 5.4), the set
`G` of section 8.5 holds one transformer, and the voltage follows section
8.6 (D4). The elements whose voltages use that transformer carry the mark
"extends Table 1" (register entry `three-winding-star-equivalent`, section
8.6).

Several lines between the plant and the grid (Figure 2 of the Application
Guidelines), or a closed tie between two blocks of (e): each relay on such a
path is evaluated for all the generation connected to it, when the choice
`parallel-export-paths` has its default (section 5.3). The result carries
the mark "extends Table 1" (section 22).

Check of the scope: in (a) to (h) every cut splits, every generator zone is
served by one GSU, every unit reaches the grid, and every relay location
named above falls in rows 4 and 6 to 11 of the table of section 6. No
arrangement needs an override and none raises a "not supported" reason or
an Error. This is a test, not only reasoning: one fixture per arrangement,
each with relays at every location named above that the plant has. The
plants of (a) to (f) and (h) and the plant with the three-winding GSU
have a UAT with a relay on its high-voltage side (row 4, Options 13a and
13b); the two plants of (g) have none, and the relay at the auxiliary
transformer of a synchronous condenser in an asynchronous plant is the
fixture `m15-auxiliary-transformer-of-a-synchronous-condenser`
(`scope-a-single-unit`,
`scope-b-1x1-shared-bus`, `scope-c-1x1-separate-gsu`,
`scope-d-common-hv-bus`, `scope-e-separate-interconnections`,
`scope-f-2x1`, `scope-g-asynchronous-one-symbol`,
`scope-g-asynchronous-by-feeder`, `scope-h-hybrid-shared-bus`,
`scope-h-hybrid-separate-gsu`, `scope-three-winding-gsu-two-units`), and the
test `scope_arrangements_need_no_flag_and_no_override`. The same files are
the starting templates of `example_projects()`. A 21 or 51V-C at a UAT and a
51V-C at the interconnection have no criterion in Table 1 and are flagged in
any arrangement (`no-table1-criterion`, below).

*Outside the scope.* Each case below gives the status `NotSupported`
(section 16.3) until an override of the user supplies what the reason
leaves open, or records an own evaluation (section 16.4). In the interface
the message is followed by the feature-request sentence where the last
column says so. The report prints the reason and how the user resolved
it, without the sentence.

| Code | Case | Message to the user | Way forward shown with it | Feature request |
| --- | --- | --- | --- | --- |
| `parallel-paths` | The CTs of the element do not separate generation from the grid, and section 5.3 does not evaluate it: transformers in parallel or a mesh on the generator side; or one of several export paths with the choice `parallel-export-paths` set to `notEvaluated`. [Std] Attachment 1, "Multiple Lines": not directly addressed by Table 1. | "With the current transformers of this element removed, both sides still reach the Transmission system. The tool does not decide which generation this element carries." | "Set an override with the application and the generating units to evaluate it for, or with the criterion entered in full: the application, the option, the criterion and the voltage. On one of several export lines: set the compliance choice for parallel export paths to all connected generation. Every such element is then evaluated for all the generation connected to it. If the relay is on a Transmission line that is not used exclusively to export energy, record that it is not subject to PRC-025." | yes |
| `parallel-gsu` | Several GSU transformers with different in-service ratios serve the generator zone of the element (section 6, rule 5). | "The GSU transformers that serve the generator bus of this element have different ratios in service. The tool refers a voltage through one ratio." | "Draw them as one equivalent transformer (the impedance of the parallel combination on one MVA base, the ratio in service) and record this as an assumption, or set an override with the option and the voltage at the relay location." | yes |
| `no-table1-criterion` | 21 or 51V-C at a UAT; 51V-C at the interconnection (the cells "none" of section 9.2). | "Table 1 has no criterion for this relay type at this location." | "Set an override with the application and the option to use and, where they cannot be derived, the criterion and the voltage; or record your own evaluation." | no: a property of Table 1 |
| `shared-uat-feeder` | The CTs of a UAT element also supply other transformers, loads or reactive devices (section 6, rule 4). | "These current transformers supply more than the unit auxiliary transformer. Option 13 is written for the current of the unit auxiliary transformer alone." | "Set an override with Option 13a and the criterion to use; or, where the current was measured at these current transformers, with Option 13b and that statement as the reason; or record your own evaluation." | yes |
| `summed-inputs-different-ratio` | The element sums current inputs whose CT ratios differ (section 5.1, item 4). | "This element sums current inputs with different CT ratios. The tool converts a setting through one ratio." | "Enter the element on one current input with the ratio the relay scales the sum to and record this as an assumption, or record your own evaluation." | yes |
| `generation-behind-uat` | A generating unit reaches the grid only through a UAT (section 5.4, item 2). Raised on every enabled element. | "Generating unit {name} is connected on the low-voltage side of unit auxiliary transformer {name}. The tool treats a unit auxiliary transformer as a load and does not place this unit." | "Remove the unit if it is not a generating unit of the study and record this as an assumption, or give the transformer the role GSU if the unit exports through it." | yes |

The feature-request sentence is built in one place
(`catalog().featureRequestSentence`) from one constant, the contact
(`FEATURE_REQUEST_CONTACT`), which holds the address of the Issues page of
the project's repository. Section 16.3 gives the address and the wording
of the sentence, which also tells the reader that issues are public and
that plant names and plant data are to be left out. An empty constant
gives an empty sentence, and nothing is shown. No message of the engine,
no fixture, no fingerprint and no report contains the sentence. That the
constant is not empty is checked by one test marked
`#[ignore = "release check"]`. It is run only when a release is tagged and
never fails the normal test run or the continuous-integration build.

The neighbouring case of `parallel-gsu` is not a "not supported" reason:
several GSU transformers with equal in-service ratios on one generator zone
(section 6, rule 5). The options that need only the ratio are evaluated, the
options with a calculated voltage are `notAvailable`, and
`parallel-flow-not-determined` (Warning) carries this message: "Several GSU
transformers serve this generator bus. The options with a calculated voltage
are not evaluated, because the tool does not divide the flow between the
transformers; the other options are. To use a calculated voltage, draw one
equivalent transformer with the impedance of the parallel combination on one
MVA base (two identical transformers: the nameplate percent impedance on the
sum of the two MVA bases) and record this as an assumption, or enter the
voltage by an override." Section 8.5 holds the check of this equivalent:
0.9316 per unit through two identical transformers, against 0.9996 per
unit with the whole flow through the impedance of one.

## 2. Layout and engine contract

| Path | Content |
| --- | --- |
| `crates/engine` | The calculation engine. Pure functions, no I/O, no clock, no randomness, no global state. Compiles natively and to `wasm32-unknown-unknown`. |
| `crates/report` | Report model and PDF rendering (section 21): `build_report`, `build_recommendations`, `render_pdf`, `ReportModel`, `ReportAssets`, `ReportError`. |
| `crates/wasm` | WebAssembly bindings: the engine entry points, `build_report` (`build_report_json`) and `build_recommendations` (`build_recommendations_json`) as JSON strings. |
| `app` | User interface and desktop shell. |
| `spec` | The standard as data: the rows of Table 1 and the exclusions word for word (`table1.json`, the source of the texts in `catalog()`; the test `table1_texts_match_the_specification` compares them), worked examples, typical X/R curve, review records. |
| `LICENSE` | The MIT licence text (D9). It accompanies every copy of the source; the test `licence_file_accompanies_the_declared_licence` holds it against the licence declared in `Cargo.toml`. |

Entry points of the engine (all values are JSON-serialisable; the TypeScript
types are generated from the Rust types with ts-rs):

| Function | Purpose |
| --- | --- |
| `new_project()` | Empty project at the current schema version. |
| `default_components()` | One default-valued component of each of the 13 kinds. |
| `default_elements()` | One default-valued protective element of each type. |
| `catalog()` | Options, exclusions, diagnostic codes, status codes, "not supported" codes (`notSupported`, section 16.3), compliance choices (`choices`, section 22.2), the families and derived cells of section 9.2 (`families`, `derivedCells`), the inputs listed in the basis record (`basisInputs`, section 22.3), the register of the software's assumptions and its topics (`assumptions`, `assumptionTopics`, section 22.1), the feature-request sentence (`featureRequestSentence`, section 16.3), the notice on an override (`overrideNotice`, section 16.4), the notice of the document "Recommendations" (`recommendationsNotice`, section 21.4), the two standing notices of the confirmation (`notConfirmedNotice`, `confirmationLapsedNotice`, section 21.3), the bounds of the operating configurations (`maxGroupUnits`, `maxCombinations`, section 7), field rules, relay presets, element templates. |
| `example_projects()` | Built-in examples: one starting template for each supported arrangement of section 1.3 (the scope fixtures named there). A template is a complete plant with invented values. The description of every example therefore ends with one fixed sentence: "Every value, reference and date is an example and is to be replaced by that of the plant." |
| `load_project(json)` | Read a file: migrate, parse, report unknown keys (section 20). |
| `parse_project(json)`, `normalize_project_json(json)` | The same without the report. |
| `evaluate(&Project)`, `evaluate_json(json)` | Project in, `Evaluation` out. Total: never fails, never panics. |
| `study_fingerprint(&Project)` | Fingerprint of the study data (section 21.2). |
| `confirmation_state(&Project)` | Whether the plant information is confirmed, not confirmed, or confirmed for other inputs or with another version of the engine (`ConfirmationState`, section 21.3). |
| `engineering_basis_markdown()` | The document `docs/engineering-basis.md` as Markdown, rendered from `catalog()` (section 22.6). |

`evaluate` is deterministic: the same project gives the same evaluation,
byte for byte, on every platform. The arithmetic that makes this hold is
that of section 9.4: the four operations and the square root of IEEE 754
with its exact operations (the remainder of a division, the rounding down
to a whole number),
every other function from the crate `libm` at the version pinned in
`Cargo.lock`, and nothing from the mathematics library of the platform.

## 3. Electrical nodes

### 3.1 Terminals, nodes and branches

1. Every power port of a component is a *terminal*. Power edges join
   terminals. Edges are undirected and any port takes any number of edges.
2. An *electrical node* is a set of terminals joined, directly or through
   other terminals, by power edges. All ports of a `bus` are one terminal,
   whatever their names.
3. *Branches* connect two (or three) electrical nodes:

| Component | Branch | Conducts when |
| --- | --- | --- |
| `line` | `a`-`b` | always |
| `breaker` | `a`-`b` | `normallyOpen` is false. A breaker with `normallyOpen = true` is a device *drawn open*. |
| `ct` | `a`-`b` | always |
| `transformer2W` | `hv`-`lv` | its role is not `uat` (item 7) |
| `transformer3W` | `w1`, `w2`, `w3` joined to each other | its role is not `uat` (item 7) |

4. *Shunts* connect to one node: `grid`, `syncGenerator` and `asyncResource`
   (port `t`), `reactiveDevice`, `load`, and the primary `p` of a `vt`.
5. Port `n` of a generating unit is the neutral end of its winding. It is a
   terminal of its own, not joined to `t`. Its only use is to carry a
   neutral-side CT (section 5.2).
6. A *voltage level* is a set of electrical nodes that can be reached from
   one another without passing through a transformer. [Tool] It is read
   from the drawing and not from the switching state: every branch other
   than a transformer is passed, a breaker drawn open included, and no
   transformer is passed, whatever its role.
7. *Connected* means joined by conducting branches. A device drawn open
   conducts nothing. A transformer of role `uat` conducts nothing either:
   its windings are not joined, and each winding stays attached to its own
   node. The network so formed is *the study network* (section 5.4), the
   one network of sections 5 to 8. *With the UATs joined* names the same
   network with the windings of every transformer of role `uat` conducting;
   it is used only where a rule says so (sections 4.2 and 5.4, and rows 1
   and 2 of section 6). A transformer without a role conducts (its Error:
   section 4.2).

### 3.2 Signal wiring

1. A signal edge joins the secondary `s` of a CT to a current input of a
   relay, or the secondary `s` of a VT to a voltage input. The relay port
   name is the id of the input (`RelayInput.id`). Any other signal edge
   between two existing signal ports raises `signal-wiring-invalid`
   (section 3.3 gives the order of the edge diagnostics).
2. A secondary may feed any number of inputs. Several CT secondaries on one
   current input are paralleled ahead of the relay: the input measures their
   sum with one ratio. Several current inputs named by one element are
   summed by the relay; their CT ratios must be equal, otherwise the
   element is not supported (`summed-inputs-different-ratio`, sections 5.1
   and 11.4). A voltage input takes one VT; a second VT on it raises
   `signal-wiring-invalid`. Two signal edges between the same secondary
   and the same input are one wire: the CT or VT is counted once.
3. The signal edges are the only statement of which instrument transformer
   feeds which input. Elements name inputs, never CTs or VTs.

### 3.3 Validity of the diagram

Defects of the drawing are Error diagnostics (section 18) and make the
elements they concern `Incomplete`. A defect of the drawing never makes an
element `NotApplicable` by the tool's own determination. The user's
determination comes first: a statement that the element is not subject to
the standard, an own evaluation, or a self-contained override, which sets
the Errors of the derivation aside (sections 16.1 and 16.4). The Errors stay
in the diagnostics of the element.

An edge raises at most one edge diagnostic, the first of these that
applies:

| # | Diagnostic | Condition |
| --- | --- | --- |
| 1 | `edge-dangling` | An end names a node that does not exist, or a port that its node does not have. The ports of a relay are the ids of its inputs: a signal edge to a relay port that is not an input is this case and no other. |
| 2 | `edge-kind-mismatch` | Both ends exist, and the kind of the edge differs from the kind of a port it joins or the edge joins a power port to a signal port. |
| 3 | `signal-wiring-invalid` | A signal edge between two existing signal ports that does not join a CT secondary to a current input or a VT secondary to a voltage input (two secondaries, two inputs, a CT on a voltage input, a VT on a current input). |

`signal-wiring-invalid` is also raised, on the input, for a second VT wired
to one voltage input (section 3.2, item 2): that is a defect of the input,
not of one edge.

An edge that raises an edge diagnostic joins nothing and wires nothing.
What the connection that is then missing does to the network is reported
by the rules that read the network only for a generating unit, a CT and a
relay input (`generating-unit-not-connected`, `ct-not-in-series`, a relay
input without a CT or VT). No rule reports a reactive device, a UAT or a
bus that the edge leaves unconnected: it is absent from the part behind.

*The elements an edge diagnostic concerns* [Tool] (section 18, "by the
place of the input named in `at`"). The rule reads the ends of the edge
whose node exists, also where the node does not have the port named. Two
kinds of edge are told apart.

An edge *of the wiring* has such an end, and each such end is a signal
port (the secondary of a CT or of a VT, an input of a relay) or names a
relay. It is on the record of an element when one of these ends is

- the relay of the element; where that end is an input of the relay, only
  for the elements that read the input (section 5.1, item 1);
- or a CT or a VT wired to an input that the element reads.

The diagnostic is listed on every such element, which is `Incomplete`. An
edge of the wiring on the record of no element is listed once in
`Evaluation.diagnostics`. A second VT on a voltage input concerns the
elements that read that input.

Every other edge that raises an edge diagnostic could have joined
equipment of the primary network: an end of it is a terminal, or a port
that a node other than a relay does not have, or neither end names a
node that exists. What it would have joined is not known and could lie
behind any relay or trip unit. The diagnostic therefore concerns every
enabled element of the project, as
`generating-unit-not-connected` does (section 4.1, item 5), and each is
`Incomplete`: no element is calculated in silence without a reactive
device or a UAT that the drawing was meant to hold. In a project without
an enabled element it is listed once in `Evaluation.diagnostics`.

Of two nodes with one id (`duplicate-id`, section 18) an edge names the
first in file order, as section 7, item 1, reads the lists of units. The
second keeps its terminals and is joined to nothing; the Error stands.

## 4. Equipment

### 4.1 Generating units

1. A *generating unit* is a `syncGenerator` or an `asyncResource` symbol.
   Reactive devices and loads are never generating units. Every generating
   unit of the project is a unit of the study: none is left out of a count.
2. Synchronous unit: Real Power basis `MW_b` = `electedMw` when entered,
   otherwise `grossMwReported` [Std: 100 % of the gross MW capability
   reported to the Transmission Planner]. [Tool] `grossMwReported` is
   needed in both cases: an elected value is the basis only when it is
   held against the reported capability (`elected-below-reported`,
   section 18). With `electedMw` entered and `grossMwReported` not
   entered, no basis is formed, and `component.grossMwReported` is a
   missing input of every option that reads the Real Power basis; the
   elected value alone is never the basis. Nameplate Real Power
   `MW_n = nameplateMva x ratedPf` [Std]. An entered `electedMw` is listed
   in the basis record as a selection made through an input (section 22.3).
   In an operating configuration the unit is taken at `MW_b` unless the
   user entered a lower Real Power for it in that configuration (`MW_c`,
   section 7, item 6); the Reactive Power criterion is formed from `MW_n`
   in every case.
3. Asynchronous resource: one symbol stands for `unitCount` identical
   units, for one feeder or for the whole plant (section 1.3). Aggregate
   nameplate `MVA_n = unitMva x unitCount`.
   `unitCount` has no default: not entered is a missing input of every
   option that uses the resource (section 19.3).
   MVA basis `MVA_b = max(MVA_n, reportedMva)` [Tool: Attachment 1 speaks of
   the capability reported to the Transmission Planner, Table 1 of the
   nameplate; the larger is used]. `P = MVA_b x ratedPf`,
   `Q = MVA_b x sin(acos(ratedPf))`, Reactive Power toward the system [Ex;
   register entry `asynchronous-criterion-at-rated-power-factor`].
   An entered `reportedMva` is listed in the basis record as a selection
   made through an input (section 22.3).
4. A generating unit that reaches a grid symbol only through a
   transformer of role `uat` is not placed by the tool: the connectivity
   pass (section 5.4, item 2) raises the reason `generation-behind-uat` on
   every enabled element (sections 1.3 and 16.3).
5. Every generating unit must reach a `grid` symbol on the study network.
   A unit that reaches none, and reaches none with the UATs joined either,
   raises `generating-unit-not-connected` (Error): it has no branch
   connected to its port `t`, or it is separated from every grid symbol by a
   device drawn open or by a connection that is not drawn. The connectivity
   pass of section 5.4, item 2, finds it. The Error concerns every enabled
   element of the project (scope rule 1 of section 18): a unit that is drawn
   and not connected could belong behind any relay, and no element is
   declared `NotApplicable`, or evaluated with less generation than was
   drawn, on the strength of a missing connection or of an open device. The
   message names the devices drawn open on the boundary of the part the
   unit is in, and the ways out: "take a unit out of service with an
   operating configuration, close the device, or remove the unit". [Tool] A
   unit is taken out of service by an operating configuration (section 7),
   not by an open breaker.
6. A reactive device contributes `ratedMvar`. Kind `synchronousCondenser`
   is treated like the other kinds [Tool: the standard does not name it.
   Table 1 includes "any static or dynamic reactive power devices" in the
   rows for asynchronous generation, and the condenser is taken as such a
   device, without the 150 % that Table 1 applies to a synchronous
   generating unit;
   register entry `synchronous-condenser-as-static-device`]. No diagnostic
   is raised: the register entry is listed on every element that has such a
   device in its part behind (section 5.4). Where the machine is to count
   for more than its rating, a higher `ratedMvar` is entered.
7. Loads are never subtracted from generation and never enter a voltage
   calculation (D2) [Std: Table 1 states the criteria for the gross
   capability;
   register entry `loads-not-subtracted`].
8. Whether a unit runs only together with another unit is no data of the
   machine and is never read from its kind, its name or its place in the
   drawing: no step designates a unit as a combustion turbine or a steam
   turbine. It is entered on the page "Operating configurations" (section
   7, item 2). The dialog of a generating unit holds the data of that
   machine and nothing else.

### 4.2 Transformer roles

The role is entered by the user. There is no default. A transformer
without a role raises `transformer-role-missing` (Error) on every element
that has a node of its `T` (section 5.3) connected to a terminal of that
transformer on the study network with the UATs joined (section 5.4): every
transformer conducting, whatever its role and whatever lies between them.
Those elements are `Incomplete`. It is raised once in
`Evaluation.diagnostics` when no element is so connected. [Tool] The role
decides what the network is for every one of them: as a `uat` the
transformer is open on the study network and is a load on each of its
nodes; as a `gsu` it separates the generator side from the
interconnection, bounds the generator zones (section 5.4) and enters the
ratio chain and the voltage calculation; as `interconnection` or `other` it
does none of these.
No part of the connected network can be shown to be independent of the role
without assuming one, so no element connected to the transformer is located
on a guess: a relay at the generator is `Incomplete` for a transformer
without a role on the high-voltage bus beside its GSU (fixture
`vb21-diagnostic-scope`). Entering the role resolves all of them at once.

| Role | Meaning | Effect |
| --- | --- | --- |
| `gsu` | Generator step-up transformer, two-winding or three-winding. Exactly one lies between a generating unit and the grid (section 1.3). | Separates the generator side from the interconnection (section 5.5) and bounds the generator zones (section 5.4). Its high-voltage node gives the system nominal voltage of the generator-side options and is where the standard places 0.85 per unit. Its ratio is part of the ratio chain. Its impedance is used by the "b" options. |
| `uat` | Unit auxiliary transformer: the loss of this transformer takes one or more generating units out of service, directly or by a transfer trip (the test below). | For all topology it is a load: on the study network its windings are not joined [Tool: register entry `uat-is-a-load`, section 5.4]. Relays at its high-voltage terminals are of class `uat` (Options 13a, 13b); relays on its low-voltage side are of class `uatLowSide`. The role is listed in the basis record as a selection made through an input (section 22.3). |
| `collector` | Unit or pad-mount transformer between a resource and the collector system, on the generator side of the GSU. | Its ratio is part of the ratio chain. Its impedance is not used. |
| `interconnection` | A further step-up transformer on the system side of the GSU. | Part of the Elements that connect the GSU to the Transmission system. Not part of the ratio chain of generator-side relays. |
| `other` | Supplies load only. A station service transformer whose loss takes no generating unit out of service has this role. | None. A relay at it has no generating unit behind it and is `NotApplicable` by row 5 of section 6. The role is listed in the basis record as a selection made through an input (section 22.3). |

*`uat` or `other`: the test.* [Std] The standard applies to "Unit
auxiliary transformer(s) (UAT) that supply overall auxiliary power
necessary to keep generating unit(s) online" (Applicability 4.2.3, page
1). Its footnote names station power, unit auxiliary and station service
transformers alike and adds: "Loss of these transformers will result in
removing the generator from service" (page 1). The name of a transformer
therefore decides nothing. The test is what the loss of the transformer
does [owner, 2026-12-24]:

- the loss takes one or more generating units out of service, directly or
  by a transfer trip: role `uat`;
- the loss takes no generating unit out of service: role `other`. The
  station service transformer of a wind or solar plant is normally of
  this kind: its load does not follow the output of the plant, and the
  plant stays in service without it.

The tool cannot read the consequence of a loss from the diagram. The
user enters the role, and the selection is on record in both directions:
`input:transformer-role-uat` on the elements at the high-voltage
terminals of the transformer (location class `uat`), `input:transformer-role-other` on the elements that have it
in their part behind (section 22.3). The reason for a selection is
optional and is a note of the user on that entry (`BasisNote`, section
22.4).

*The auxiliary transformer of a synchronous condenser.* [Std] The
standard does not mention synchronous condensers. [owner, 2026-12-24]
Where the loss of the transformer trips the condenser and that trip is
transferred to the generation, so that generating units go out of
service, the role is `uat`. Where the loss removes only the reactive
capability of the station, the standard does not decide, and the user
selects `uat` or `other`. With the role `uat` the relay at the
high-voltage terminals is evaluated under Option 13a. Option 13b needs
the generating units whose auxiliaries the transformer supplies, named
in `associatedUnits` (section 9.4). A condenser is no generating unit
(section 4.1, item 6), and its auxiliary transformer supplies the
auxiliaries of none: Option 13b is `missingInputs` and Option 13a
decides [confirmed by the owner on 2026-12-28: the standard ties the
measured current of Option 13b to the maximum gross MW of the generator,
and a condenser has none].

Checks: `two-gsu-in-series`, `no-gsu-on-path` (section 5.5, further rules 2
and 3), `transformer-role-suspect`
(a generating unit behind a transformer of role `other`; a `collector`
transformer on the system side of the GSU; a `gsu` whose high-voltage
winding does not lead to a grid). A transformer of role `other` or
`collector` with a generating unit behind it is treated as `collector`.
A generating unit that reaches the grid only through a transformer of role
`uat` is the "not supported" case `generation-behind-uat` (section 5.4,
item 2): where the unit exports through that transformer, its role is
`gsu`.

[Tool] `transformer-role-suspect` is a Warning at `component.role` of the
transformer. It concerns no element and is listed once in
`Evaluation.diagnostics`. *Behind a transformer* is read as *behind* a cut
(section 5.3): the branch of the transformer is removed from the study
network, and behind it are the parts without a grid symbol that hold one
of its terminals, where another of its terminals lies in a grid part. The
three checks are then: a generating unit has port `t` behind a transformer
of role `other`; another transformer of role `gsu` has a terminal behind a
transformer of role `collector`; port `hv` or `w1` of a transformer of role
`gsu` lies behind it while another of its windings is in a grid part. A
transformer none of whose windings reaches a grid symbol has no position
that its role could contradict, and raises nothing.

*Port names and rated voltages.* Port `hv` of a two-winding transformer
and winding `w1` of a three-winding transformer are its high-voltage side:
"high-voltage port", "high-voltage terminal" and "low-voltage port" in this
document always mean the port names, never a comparison of voltages. The
entered voltages must agree with the names: `hvKv` lower than `lvKv`, or
`w1.ratedKv` lower than `w2.ratedKv` or `w3.ratedKv`, raises
`transformer-winding-order` (Error). Equal voltages raise nothing. The
Error is raised on every element

- that has a terminal of the transformer in its *behind* or in a node of
  its `T` (section 5.3);
- that has the transformer on its path to the grid (section 5.5) or among
  the transformers of its voltage calculation (section 8.5);
- or, for a transformer of role `uat`, none of whose nodes of `T` reaches a
  grid symbol on the study network (rows 1 and 2 of section 6), when the
  transformer has a terminal in a part of the study network, the cut in
  place, that holds a node of its `T`;

and once in `Evaluation.diagnostics` when no element has. Those elements
are `Incomplete`. [Tool] Read by the port names alone, a unit auxiliary
transformer drawn with its high-voltage winding on `w2` or on `lv` would
put the relay at its terminals in the class `uatLowSide` or `noGeneration`
and take it out of the study, and a GSU drawn the wrong way round would
move the 0.85 per unit point to its generator side.

`transformer-role-missing` and `transformer-winding-order` are Errors of
the derivation (section 18): a self-contained override sets them aside
(section 16.4).

### 4.3 Lines

A `line` is a series conductor with a nominal voltage (`nominalKv`, section
8.1) and a length for the record. It carries no statement about its use,
and no rule reads on which side of the GSU it lies: a cable or a bus duct
on the generator side that is drawn with the line symbol is a conductor
like any other. [Tool] A line has no impedance: no voltage drop and no
loss is calculated along it, and the voltage at a relay is that at the
GSU, referred through the ratios (section 8.2; register entry
`ratio-chain-through-every-transformer`).

1. Every relay with CTs on a line is in the study and is located by its
   cut like every other relay (sections 5 and 6): a relay at either end of
   a generator tie line, for example, is of class `interconnection`.
2. [Std] Applicability 4.2 and Figure 3: a relay on a Transmission line
   that is not used exclusively to export energy from the plant is subject
   to PRC-023 and not to PRC-025. [Tool] Whether that holds for a relay is
   the user's statement, and the tool cannot verify it. It is made on
   the element, not on the line: an override of kind `notSubject` with
   `statementType = transmissionLine` and its reason, reference, by and
   date (section 16.4). The element is then `NotApplicable`, code
   `not-subject-by-statement`, it is counted in
   `summary.notApplicableByStatement`, and the result shows what the tool
   determines without the statement. Until the statement is recorded the
   element is evaluated.
3. Self-check of that statement: `statement-on-only-path` (Warning) is
   raised when the cut of the element splits (section 5.3) with generating
   units behind. It names the units: "this element is the only connection
   of {units} to the Transmission system". A line that is the only
   connection of generation to the grid carries the output of that
   generation. The Warning uses the split and `B` (section 5.4) and nothing
   else.

A statement that a file of format 1 made on a line is not carried over:
the elements on the line are evaluated until the statement is recorded on
them (section 20.3).

## 5. Relay location and the cut

### 5.1 The current input of an element

1. A relay element measures the current inputs named by `currentInputs`.
   One input is the usual case. When the list is empty and the relay has
   exactly one current input, that input is used; otherwise the element is
   `Incomplete` (missing input, kind choice). An id that is not a current
   input of the relay, or an id named twice, raises `relay-input-unknown`.
   `voltageInput` names one voltage input, with the same rule for an empty
   value.
2. The CTs of the element are all CTs wired to its inputs. An input with no
   CT wired makes the element `Incomplete` (missing input, kind connection).
3. Several CTs on one input are paralleled ahead of the relay. They must
   have the same primary rating, secondary rating and connection
   (`summed-ct-ratio-mismatch`). The input then measures the sum of their
   currents with that common ratio. [Tool] The ratings are compared as
   entered: any difference is a mismatch. A rating or a connection that is
   not entered is not compared; it is a missing input where an option
   reads it (section 11).
4. Several inputs named by one element are summed by the relay: for example
   the CTs of the two breakers that feed a line or a transformer from a
   breaker-and-a-half or ring bus, each CT on its own input. Each input has
   its own CTs and its own programmed ratio. The CTs of all inputs of one
   element must have the same connection (`summed-ct-ratio-mismatch`). The
   installed CT ratios of the inputs must be equal to one another, and so
   must their programmed CT ratios; two ratios are equal when they differ
   by no more than one part in a million (the comparison of section 11.3,
   item 1). Where the installed ratios differ or the programmed ratios
   differ, the element is `NotSupported`, reason
   `summed-inputs-different-ratio` (sections 1.3 and 16.3) [Tool: the tool
   converts a setting through one ratio; how a relay scales inputs of
   different ratios before it adds them is not modelled]. A ratio that
   cannot be formed because a rating is not entered is not compared
   (section 16.3, rule 6); the ratios that can be formed are compared
   with one another, so that two of them that differ raise the reason
   whether or not a third is entered. The first input
   named is the *reference input* of the element; section 11.4 gives the
   conversion of its settings.
5. The element of a trip unit measures the current through its own breaker.
   The breaker plays the role of the CT; there is no input and no wiring.
6. [Tool] All CTs of an element must lie in one voltage level (section
   3.1); a neutral-side CT (section 5.2) counts at the node of port `t` of
   its unit. CTs on two sides of a transformer measure currents on
   different voltage bases: their sum is not the current of any Element,
   and no single nominal voltage, path to the grid or class applies to it.
   `summed-cts-different-voltage-level` (Error) is raised and the element
   is `Incomplete`. The relay location node of section 5.3 is therefore
   always chosen among nodes of one voltage level, and file order never
   decides between two voltages.

### 5.2 The cut

1. The *cut* of an element is made by removing, together, the branches of
   all CTs of all its current inputs (for a trip unit: the branch of its
   breaker).
2. The *neutral chain* of a generating unit is the electrical node of its
   port `n` together with every node that can be reached from it through
   the primaries of CTs alone. A CT with a primary terminal in a node of
   the chain is a *neutral-side CT* of the unit when the chain holds
   nothing but port `n` and primary terminals of CTs. CTs in series on the
   neutral lead (port `n`, CT, CT) and CTs side by side on it are all
   neutral-side CTs of the unit. Removing a neutral-side CT disconnects
   that unit from the node of its port `t`: the CT measures that unit and
   nothing else.
3. A CT with a primary terminal that is not connected, or with both primary
   terminals in one electrical node, raises `ct-not-in-series`. The one
   exception is the end of a neutral chain: the neutral point is not drawn,
   so a neutral-side CT may have one primary terminal that is not
   connected. A primary terminal is *not connected* when its electrical
   node holds no other terminal.
4. Port `n` carries neutral-side CTs and nothing else. When the neutral
   chain of a unit holds any other terminal (a breaker, a bus, a line, a
   transformer, a shunt, port `t` of a unit, port `n` of another unit), no
   CT of the chain is a neutral-side CT and every one of them raises
   `ct-not-in-series`. The elements they feed are `Incomplete`; they are
   not `NotApplicable` for want of generation behind them (section 3.3).
5. [Tool] *When no cut is made.* The cut is made only when every current
   input of the element is decided (section 5.1, item 1: none unknown,
   none named twice, and no choice between several inputs left open),
   every one of them has a CT wired (item 2), no CT of the element raises
   `ct-not-in-series` and all its CTs lie in one voltage level (item 6).
   Otherwise no cut is made: the element has no outcome of section 5.3,
   no *behind*, no class and no application, and it is `Incomplete` by
   the Error or the missing input that says why. The tool does not cut at
   the CTs that are in order: the element measures the sum over all its
   inputs, and a part of that sum is not its current.
   `Derivation.cutDeviceIds` still lists the CTs that are found, so that
   the user sees what the element reads.

### 5.3 The two sides

The cut is made on the study network (section 5.4, item 1), which then
falls into connected parts. A part is a *grid part* when it contains a
`grid` symbol. `T` is the set of electrical nodes that the removed branches
touched (for a neutral-side CT: the node of port `t` of the unit, and the
unit itself as a part of its own).

| Outcome | Condition | Consequence |
| --- | --- | --- |
| `split` | At least one node of `T` is in a grid part and at least one is in a part that is not a grid part. | *Behind* = the union of the non-grid parts that contain a node of `T`. *Grid-side nodes* = the nodes of `T` in a grid part. Rows 4 to 11 of section 6 decide. |
| `bothSidesReachGrid` | Every node of `T` is in a grid part. | Row 3 of section 6. The rule "the cut does not split" below says whether the element is evaluated and what *behind* then is. |
| `neitherSideReachesGrid` | No node of `T` is in a grid part. | Rows 1 and 2 of section 6. A node of `T` reaches a grid symbol with the UATs joined, the cut in place: class `uatLowSide`. None does: `no-path-to-transmission` (`no-grid-node` when the project has no grid symbol), `Incomplete`. |

`Derivation.split` reports the outcome, `Derivation.behindNodeIds` the
diagram nodes with a terminal in *behind*, and `Derivation.gridNodeIds` the
grid symbols reached from the other side: those reached, the cut in
place, from the nodes of `T` that lie in a grid part. In the outcome
`bothSidesReachGrid` there is no other side and every node of `T` lies in
a grid part, so the list holds every grid symbol reached from the cut; in
the outcome `neitherSideReachesGrid`, and where no cut is made (section
5.2, item 5), it is empty.

*Relay location node.* In the outcome `split` it is the grid-side node of
the cut; where the cut has several grid-side nodes, the first of them in
file order. The *file order* of electrical nodes is the order of their
first terminal: the position of its component in `nodes`, then the order of
the ports in the component table of section 3.1. All nodes of `T` lie in
one voltage level (section 5.1, item 6), so file order never chooses
between two nominal voltages. Where an element is evaluated without a split
(below, and section 16.4 for an override), the relay location node is the
first node of `T` in file order. The nodes of `T` that are not grid-side
nodes are its *unit-side nodes*. The nominal voltage (section 8.1), the
path to the grid (section 5.5), the generator zone (section 5.4), the
voltage level of the VT (section 5.7) and the place of a simulation
(section 8.7) are all taken from this one node;
`Derivation.relayLocationNodeIds` reports it.

*The cut does not split* (outcome `bothSidesReachGrid`; this is rule 6 of
section 6). [Std] Attachment 1, "Multiple Lines": several lines that
connect the GSU to the Transmission system are "not directly addressed by
the criteria in Table 1"; Figure 2 of the Application Guidelines places the
relays on such lines under Options 14 to 19.

1. *On one of several export paths*: every node of `T` reaches a grid
   symbol, the cut in place, without passing through a transformer of role
   `gsu` (one of two generator tie lines; a closed tie between two blocks).
   The compliance choice `parallel-export-paths` decides
   (`study.parallelExportPaths`, section 22.2).
   - Option `allConnectedGeneration` (the default). *Behind* is every node
     connected to a node of `T`, the cut in place, by a path that passes
     through no node holding a `grid` symbol. The search starts at every
     node of `T` that holds no `grid` symbol, follows the conducting
     branches of the study network, transformers included, and stops at
     every node that holds a `grid` symbol: such a node is not part of
     *behind* and nothing is reached through it. The relay location node is
     the first node of `T` in file order. Row 5 or row 6 of section 6 then
     decides, row 4 is not considered, and every rule that uses *behind*
     applies unchanged: with `B` not empty the class is `interconnection`
     (row 6); with `B` empty the element is `NotApplicable`, class
     `noGeneration` (row 5). The limit is that of the whole generation
     connected to the element, as with every other path out of service; it
     is never less restrictive than a share. Units connected only through a
     grid symbol (another plant on the same grid symbol) are not behind: a
     grid symbol is the Transmission system, and what is connected to the
     cut only through it is not generation that the Element at the relay
     exports. The element lists the basis entry of the choice
     (`choice:parallel-export-paths`), which extends Table 1: its status
     carries the mark "extends Table 1" (`ElementResult.extendsTable1`,
     section 22).
   - Option `notEvaluated`. `NotSupported`, reason `parallel-paths`
     (sections 1.3 and 16.3). The user names the generation or the
     criterion by an override: a share, a simulated flow.
2. *Every other case*: a node of `T` reaches a grid symbol only through a
   transformer of role `gsu` (the relay is on one of several transformers
   in parallel, or in a mesh on the generator side). `NotSupported`, reason
   `parallel-paths`, whatever the choice. The element has no class, no
   *behind* and no relay location node of the tool's own; an override that
   lifts the reason supplies them (section 16.4).

This search for *behind* is used for case 1 under `allConnectedGeneration`
and nowhere else.

Examples. A relay at either end of one of two lines between the plant bus
and the grid is on one of several export paths: under the default it is
evaluated for every unit of the plant. Two plants on one grid symbol, one
of them with two export lines: the relays on those lines carry the units of
their own plant, 954.9 A under Option 15a, and not 3342.1 A with the units
of the other plant added (fixture `v25-two-plants-on-one-grid`). A relay on
one of two GSU transformers in parallel, CTs between the generator bus and
the transformer or at its high-voltage terminals: a node of `T` reaches
the grid only through a GSU, case 2.

### 5.4 The study network, the generator zone and the part behind

The application follows from three sets found on one network: the units
behind `B`, the units of the generator zone `Z` and the part behind
(section 6). The user can replace it by an override (section 16.4).

1. *The study network* is the one network of sections 5 to 8: the cut, the
   two sides, the classes, the generation behind, the zones, the paths and
   the ratio chains are all found on it. It is the plant as drawn, with two
   rules [Tool]:
   - a breaker drawn open (`normallyOpen = true`) conducts nothing
     (register entry `switching-state-as-drawn`, whose state lists the
     devices drawn open; it is marked as selected by the user when at
     least one device is drawn open, section 22.1);
   - every transformer of role `uat` is open: its windings are not joined,
     and each winding stays attached to its own node, where the transformer
     is a load (register entry `uat-is-a-load`).

   *With the UATs joined* names the same network with the windings of
   every transformer of role `uat` conducting. It is used by the
   connectivity pass (item 2), by rows 1 and 2 of section 6 and by the
   scope of `transformer-role-missing` (section 4.2), and by nothing else.

   `switching-state-as-drawn` is listed on every element whose cut is
   made; `uat-is-a-load` on every such element of a project that holds a
   transformer of role `uat`.

   A relay at the high-voltage terminals of a UAT measures the current
   into that transformer whether or not its low-voltage side is tied to
   another source. Two UATs with a closed tie between their low-voltage
   buses are therefore each of class `uat`, each with its own rating under
   Option 13a and its own measurement under Option 13b; the path through
   their low-voltage sides is no parallel path of the unit, and the relays
   on their low-voltage sides are of class `uatLowSide` (fixture
   `t10c-paralleled-uats`).
2. *The connectivity pass* is made once for the project, before any element
   is located. A generating unit *reaches* a grid symbol when the node of
   its port `t` is connected to a node that holds one.

   | The unit reaches a grid symbol | Outcome |
   | --- | --- |
   | on the study network | The unit is connected. Nothing is raised. |
   | not on the study network, but with the UATs joined | The "not supported" reason `generation-behind-uat` on every enabled element (sections 1.3 and 16.3). Its `related` nodes are the unit and the transformers of role `uat` that have a terminal in the part of the study network the unit is in, in file order; the message names the unit and the first of those transformers. |
   | neither | `generating-unit-not-connected` (Error, section 4.1, item 5), which concerns every enabled element. Its `related` nodes are the breakers drawn open that have exactly one terminal in the part, with the UATs joined, that the unit is in; the message names them. |

   The pass makes no second evaluation: no state with a device closed, and
   none with a UAT joined, is calculated.
3. *A device drawn open on the boundary of an element.* Where an element
   has a *behind* (section 5.3), every breaker drawn open that is not a
   device of its cut and has one terminal in a node of *behind* and the
   other in a node outside it is on the boundary of the element.
   `open-device-bounds-element` (Warning) is raised once on the element and
   names those devices (`related`, in file order): the state with such a
   device closed is not evaluated. A trip unit on a breaker drawn open is
   evaluated like any other: its own breaker is the cut.
4. *The units behind*, `B`: the generating units that have port `t` in a
   node of *behind*, and the unit of every neutral-side CT of the cut.
5. *The generator zone* of a node (the definition section 8.5 uses) is the
   set of electrical nodes that can be reached from it on the study
   network, the cut not made, without passing through a transformer of
   role `gsu`. `Z` is the set of generating units that have port `t` in the
   generator zone of the relay location node: the units whose output enters
   the GSU together with what the relay carries. Two comparisons are used:
   - "`B` equals `Z`": every unit of `Z` is in `B`. The relay carries
     everything that enters the GSU from that zone.
   - "`B` is smaller than `Z`": at least one unit of `Z` is not in `B`.

   On the generator side every unit of `B` is in `Z`, unless further rule 3
   of section 5.5 raises its Error.
6. *The part behind* is the equipment in *behind*: every component that has
   a power terminal in a node of *behind*. A transformer is in the part
   behind with each winding whose terminal is in such a node; of a
   transformer of role `uat`, which is open, that is normally one winding.
   For a cut made by neutral-side CTs alone the part behind is the unit and
   nothing else. Three tests use it:
   - *the high-voltage terminal of a UAT*: port `hv` or `w1` of a
     transformer of role `uat` is in a node of *behind*. Those
     transformers are *the UATs of the element* (row 4 of section 6);
   - *the unit alone*: the part behind holds exactly one generating unit
     and no transformer winding, no load and no reactive device. Buses,
     lines, breakers, CTs and VTs do not count (row 8 of section 6);
   - *more than the UAT*: the part behind holds a load, a reactive device,
     or a transformer winding other than the high-voltage winding of a
     transformer of role `uat` (section 6, rule 4).
7. `Derivation` reports what was found: `behindNodeIds` (the units of `B`
   are the generating units among them), `zoneUnitIds` (the units of `Z`,
   in file order) and `applicationRule` (the number of the row of the
   table of section 6 that decided, 1 to 11). A consumer shows why an
   application was chosen from these data and never repeats the topology
   rules.

### 5.5 Location classes

The class of a relay location is given, together with the application, by
the table of section 6: the first row that applies there decides both. The
classes in the order of that table:

| Class | Row of section 6 | Condition | Outcome |
| --- | --- | --- | --- |
| `uatLowSide` | 1 | No node of `T` reaches a grid symbol on the study network, and one does with the UATs joined, the cut in place: the relay is on the low-voltage side of a UAT. | `NotApplicable`, `low-side-uat`. |
| none | 2 | No node of `T` reaches a grid symbol on the study network, and none does with the UATs joined. | `Incomplete`, `no-path-to-transmission`. |
| by row 5 or 6, or none | 3 | The cut does not split. | Section 5.3: an element on one of several export paths under the option `allConnectedGeneration` takes the class of row 5 or row 6, whichever decides; otherwise no class and `NotSupported`, `parallel-paths`. |
| `uat` | 4 | `split`; `B` is empty; the part behind holds the high-voltage terminal of at least one UAT (section 5.4, item 6). | Application `uat`, Options 13a and 13b. More than the UAT supplied through the same CTs: section 6, rule 4. |
| `noGeneration` | 5 | `split`: `B` is empty and row 4 does not apply. Evaluated without a split (row 3): `B` is empty. | `NotApplicable`, `no-generating-unit-behind`. |
| `interconnection` | 6 | `B` is not empty; the relay location node reaches a grid symbol, the cut in place, without passing through a transformer of role `gsu`. An element evaluated without a split (row 3) with `B` not empty is always of this class. | Section 6. |
| `generatorSide` | 7 to 11 | `B` is not empty; every path from the relay location node to a grid symbol passes through a transformer of role `gsu`. | Section 6. |

`Derivation.locationClass` reports the class; it is empty where the table
says "none". A relay on a Transmission line has no class of its own: it is
located like every other, and the user's statement takes it out
(section 4.3).

The *path to the grid* is the path with the fewest branches from the relay
location node to a grid symbol, on the study network with the cut in
place; among equals, the one whose nodes come first in file order.

Further rules:

1. "At least one generating unit behind" is a precondition of the classes
   `interconnection` and `generatorSide`: rows 4 and 5 come before rows 6
   to 11. The class `uat` is recognised only where no generating unit is
   behind.
2. In the class `interconnection` a unit of `B` that reaches the cut,
   within *behind*, without passing through a transformer of role `gsu`
   raises `no-gsu-on-path` (Error; `Incomplete`).
3. Two transformers of role `gsu` in series between a unit of `B` and the
   grid raise `two-gsu-in-series` (Error; `Incomplete`). [Tool] The
   transformers are counted on the path that passes the fewest of them:
   from the unit to the cut within *behind*, and from the relay location
   node to a grid symbol with the cut in place. In the class
   `interconnection` the Error is raised for two or more between a unit of
   `B` and the cut; on the generator side for one or more between a unit of
   `B` and the cut, or for two or more between the relay location node and
   a grid symbol.

   Both are Errors of the derivation (section 18). The message says which
   role to change. A self-contained override sets them aside (section
   16.4).
4. A three-winding transformer of role `gsu` or `collector` on the path
   from the relay location node to the grid enters the voltages of the
   element by its ratio or its star equivalent (sections 8.2 and 8.6). The
   element is evaluated, receives its verdict and carries the register
   entry `three-winding-star-equivalent`, which extends Table 1 (section
   8.6). A three-winding transformer between a unit of `B` and the cut
   does not enter them, and neither does a three-winding UAT (D4). An
   element of the application `uat` does not carry the entry (section 8.6,
   item 7).
5. A unit auxiliary transformer is recognised by rows 1 and 4 of section 6
   at its port names only. A transformer of role `uat` whose entered
   voltages show that its high-voltage winding is on another port is a
   defect of the model (`transformer-winding-order`, section 4.2): the
   elements at it are `Incomplete`, they are not relays on the low-voltage
   side of a UAT.

### 5.6 Generation behind

1. The generation behind an element is the set `B` (section 5.4, item 4).
   The reactive devices in the part behind are listed with it.
2. Generation type: `synchronous` when all units of `B` are synchronous,
   `asynchronous` when all are asynchronous, `hybrid` otherwise. Reactive
   devices do not decide the type.
3. Reactive devices in the criterion. With an asynchronous unit in service
   behind the element they are always included [Std]. With synchronous
   units only, the compliance choice `reactive-devices-with-synchronous`
   decides (`study.reactiveWithSynchronous`, section 22.2): the rows for
   synchronous generation (Options 1 to 3, 7 to 9, 14 to 16) name no
   reactive device, and Table 1 names them in the asynchronous rows only.

| Generation in service behind | Reactive devices |
| --- | --- |
| at least one asynchronous unit | included: their `ratedMvar` is added to the asynchronous Reactive Power [Std]. Not part of the choice. |
| synchronous only, option `exclude` (the default) | not included. `reactive-device-not-in-synchronous-criterion` (Info) names, on the element, the devices that were left out and the choice. |
| synchronous only, option `addAt130Percent` (the more conservative) | included as an asynchronous contribution `j x Mvar`, margin 130 %, vector sum of section 9.4. |

4. A selection that is not entered takes the default and is reported as a
   default of the software; an entered one, also `exclude`, as selected by
   the user (section 22.2). The choice is not calculated twice. Its
   basis entry (`choice:reactive-devices-with-synchronous`) lists the
   elements it affected: those with at least one reactive device in the
   part behind and at least one evaluated configuration in which only
   synchronous units are in service behind.

### 5.7 The voltage input

1. Distance, voltage-restrained and voltage-controlled elements need a VT on
   their voltage input.
2. The VT must be in the voltage level of the relay location node; otherwise
   `ct-vt-different-voltage-level` (`Incomplete`). A VT in the same voltage
   level but not in the electrical node of a cut terminal raises
   `vt-on-other-bus` (Info).
3. [Tool] The voltage level of the relay location node is that of every
   node of `T` (section 5.1, item 6). The check of item 2 is therefore made
   for every element whose cut is made, also where the element has no relay
   location node (rows 1 to 3 of section 6): a transformer between the VT
   and the CTs is a defect of the element's own record wherever the
   element is. Where no cut is made the check is not made. A VT whose
   primary is connected to nothing is in the voltage level of no CT and
   raises `ct-vt-different-voltage-level`. The cut terminals are the nodes
   of `T`; for a neutral-side CT that is the node of port `t` of its unit.
4. An element that needs no VT (item 1) and names a voltage input: the id
   is checked as section 5.1, item 1, says, and the VT wired to the input
   is reported with the element. No VT is required of it, and item 2 is not
   applied.

## 6. Application by location

The application is decided by where the CTs of the element are: by the
units behind (`B`), the units of the generator zone (`Z`) and the part
behind, all found on the study network (section 5.4) [Tool: register entry
`application-by-ct-position`, listed on every element that rows 8 to 11
decide]. It is not decided by the relay type, with the one exception of
rule 2. The user can replace it (section 16.4).

The relay location node is the grid-side node of the cut (several: the
first in file order, section 5.3). *Generator side* means that every path
from the relay location node to a grid symbol passes through a transformer
of role `gsu`. "Equals" and "smaller than" are the comparisons of section
5.4, item 5. The first row that applies decides.

| # | Condition | Class (section 5.5) | Application | Table 1 options |
| --- | --- | --- | --- | --- |
| 1 | No node of `T` reaches a grid symbol, the cut in place, and one does with the UATs joined | `uatLowSide` | none: `NotApplicable`, `low-side-uat` | |
| 2 | No node of `T` reaches a grid symbol at all | none | none: `Incomplete`, `no-path-to-transmission` (`no-grid-node` when the project has no grid symbol) | |
| 3 | The cut does not split | by rule 6: that of row 5 or row 6, or none | by rule 6: row 5 or row 6, or `NotSupported`, `parallel-paths` (section 16.3) | |
| 4 | `B` is empty and the part behind holds the high-voltage terminal of a UAT | `uat` | `uat` | 13a, 13b |
| 5 | `B` is empty otherwise | `noGeneration` | none: `NotApplicable`, `no-generating-unit-behind` | |
| 6 | The relay location node reaches a grid symbol without passing through a transformer of role `gsu` | `interconnection` | `interconnectionSync`, `interconnectionAsync` or `interconnectionHybrid`, by the types in `B` (section 5.6) | 14 to 16; 17 to 19; pairs 14+17, 15+18, 16+19 |
| 7 | Generator side, `B` holds both types | `generatorSide` | `gsuHybrid` | pairs 7+10, 8+11, 9+12 |
| 8 | Generator side, `B` synchronous, and one of: every CT of the cut is a neutral-side CT (section 5.2); the part behind is the unit alone (section 5.4, item 6); `B` is smaller than `Z` | `generatorSide` | `syncGenerator` (a 67 whose `B` equals `Z`: `gsuSync`, rule 2) | 1 to 3 (that 67: 9a to 9c) |
| 9 | Generator side, `B` synchronous, otherwise (`B` equals `Z`: the relay carries everything that enters the GSU) | `generatorSide` | `gsuSync` | 7 to 9 |
| 10 | Generator side, `B` asynchronous and smaller than `Z` | `generatorSide` | `asyncGenerator` | 4 to 6, Option 5b included |
| 11 | Generator side, `B` asynchronous and equal to `Z` | `generatorSide` | `gsuAsync` | 10 to 12 |

[Tool] An element that row 1 or row 5 takes out of the study lists the
register entry `outside-table-1-by-location`.

Rules that go with the table:

1. Asynchronous generation is decided by the comparison of `B` with `Z`
   alone (rows 10 and 11). The tests "neutral-side CTs" and "the unit
   alone" are for synchronous units only. Option 5b is therefore in the
   derived cell (section 9.2) only where `B` is smaller than `Z`: on a
   feeder, never on the relay that carries the whole plant. [Std] Table 1
   gives the relays on the generator side of the GSU Options 10 to 12 and
   no capability alternative. The application at the main transformer does
   not depend on how finely the plant is drawn. Elsewhere, also on the
   relay that carries the whole plant, Option 5b is reached only by an
   override with `application = asyncGenerator` and its reason (section
   16.4); the result then carries the notice on an override.
2. One relay type takes another application in one place. A directional
   overcurrent element (67, instantaneous or time) in row 8 whose `B`
   equals `Z` is evaluated as `gsuSync`, Options 9a to 9c: a 67 between
   one synchronous unit and its GSU, on the line side or on the neutral
   side of the unit, is reported under Options 9a to 9c. [Std] Table 1
   names the 67 on the generator side only in the GSU rows; the limits
   equal those of Options 2a to 2c. All other relay types of row 8 keep the
   unit rows. A 67 in row 8 whose `B` is smaller than `Z` keeps them as
   well, Options 2a to 2c, and carries the register entry
   `row-of-nearest-relay-type` (section 9.2). `Derivation.applicationRule`
   is 8 in both cases.
3. Row 7 with `B` smaller than `Z` (both types behind a relay that does not
   carry the whole zone) is calculated by the same vector sum (section 9.4)
   and carries the register entry `hybrid-sum-away-from-gsu`, which extends
   Table 1. [Std] The hybrid rule of Attachment 1 is written for the GSU and
   the Elements that connect it to the Transmission system. [Tool] Away
   from the GSU it is applied by analogy.
4. Row 4 with more than the UAT supplied through the same CTs (section 5.4,
   item 6: the part behind holds a load, a reactive device, or a
   transformer winding other than the high-voltage winding of a UAT):
   `NotSupported`, `shared-uat-feeder` (sections 1.3 and 16.3). [Tool]
   Option 13 is written for the current of the unit auxiliary transformer
   alone. The element keeps the class `uat`; it does not become
   `NotApplicable` for want of generation behind it.
5. Rows 7 to 11 with more than one GSU serving the zone: the set `G` of
   section 8.5 holds several transformers. Their in-service ratios (section
   8.3) are compared; two ratios are equal by the comparison of section
   11.3, item 1.
   - Ratios equal: every option that needs only the ratio is evaluated (the
     "a" and "c" options, Options 3, 4, 5a, 5b, 6, 10, 11, 12). The options
     with a calculated voltage (1b, 2b, 7b, 8b, 9b) are `notAvailable`, and
     `parallel-flow-not-determined` (Warning) says why and what to do (its
     text: section 1.3).
   - Ratios different: `NotSupported`, `parallel-gsu` (sections 1.3 and
     16.3). No voltage is referred through a ratio the tool had to pick.
   - A ratio that cannot be formed because an input of section 8.3 is not
     entered: the comparison cannot be made, and whether the element is
     supported is not known. Every option of the element is
     `missingInputs`, with a required missing input at the tap data of
     that transformer, and the element is `Incomplete`.
6. Row 3, the cut does not split: section 5.3 holds the rule. An element
   on one of several export paths is evaluated for all connected
   generation under the option `allConnectedGeneration` of the choice
   `parallel-export-paths`: row 6 with `B` not empty (class
   `interconnection`), row 5 with `B` empty (class `noGeneration`); row 4
   is not considered. `Derivation.applicationRule` is that row. Under the
   option `notEvaluated`, and in every other case without a split, the
   element is `NotSupported`, `parallel-paths`, and `applicationRule` is 3.

The cell of options for the application and the relay type is given in
section 9.2. `Derivation` reports `B` (among `behindNodeIds`), `Z`
(`zoneUnitIds`) and the row used (`applicationRule`).

*Replaced by the user.* `elementOverride.application` may name any of
the nine applications, with a reason (section 16.4). With a selected
application rows 1 and 5 no longer decide the status, and the generation of
the criterion then comes from the override. A cross-compound set whose two
machines are one generating unit is given the unit rows in this way.

Checks.

- Figure 5 of the standard: the CTs at the generator carry the unit alone
  (row 8, Options 1 to 3); the CTs between the UAT tap and the GSU have the
  UAT winding in the part behind and `B` equal to `Z` (row 9, Options 7 to
  9).
- Arrangement (g), drawn feeder by feeder: a feeder relay has `B` smaller
  than `Z` (row 10, Options 4 to 6, Option 5b offered); the relay on the
  low-voltage side of the main transformer has `B` equal to `Z` (row 11,
  Options 10 to 12, no Option 5b).
- Arrangement (g), drawn as one symbol: every generator-side relay has `B`
  equal to `Z` (row 11, Options 10 to 12, no Option 5b). Fixture
  `vb07-walk-toward-the-gsu` is this case: `gsuAsync`, Option 11 =
  `1.30 x 120` MVA at 21.905 kV = 4,111.7 A, and a pickup of 3,600 A is
  `NonCompliant`. The fixtures `scope-g-asynchronous-one-symbol` and
  `scope-g-asynchronous-by-feeder` hold one plant drawn both ways and
  assert the same application at the main transformer.
- Two or more synchronous units on one node with one set of CTs toward the
  GSU (fixture `vb07-two-units-on-one-node`): the part behind is not one
  unit alone and `B` equals `Z`: row 9, `gsuSync`, whatever the relay type.

## 7. Operating configurations

Owner decision D2 and the owner's additions of 2026-12-20. The tool forms
the operating configurations of the plant itself, from the generating
units and from the dependences the user enters. Every one of them is
evaluated unless the user de-selects it, the most restrictive governs each
option, and the list is part of the result and of the report with every
de-selection.

Words used: a *state* is what one group of units (item 3) can be in: a set
of its units in service together, or the whole group out of service. A
*combination* takes one evaluated state of every group that is relevant to
an element (item 8). A *configuration* of an element is a combination read
for the relevant units of the element alone; combinations that are equal
for the element are one configuration.

1. *What is stored.* `Project.operatingConfigurations` is one object with
   two lists, `dependences` (item 2) and `changes` (item 5), both empty in
   a new project. It holds what the user entered and nothing that the tool
   generates: the states and the configurations are formed anew by every
   evaluation, so the list is complete from the first evaluation and
   follows every change of the units. A unit is taken out of service by a
   configuration and by nothing else: not by a breaker drawn open (section
   4.1, item 5). A unit is named by its node id. Of two nodes with one id
   (`duplicate-id`, section 18) the first generating unit in file order is
   the unit of the list; the Error stands and decides as section 18 says.
2. *Dependences.* A `UnitDependence` has `unit`, the id of a synchronous
   generating unit, and `runsOnlyWith`, a list of ids of synchronous
   generating units: the unit runs only when at least one unit of the list
   is in service. An id listed twice in `runsOnlyWith` counts once. A unit
   without an entry, or with an empty list, is independent; a dependence
   is *in effect* when its list names at least one unit. [Tool] The tool
   never infers a dependence, neither from the kind of a unit nor from its
   name or its place in the drawing (section 4.1, item 8): the steam
   turbine of a 2x1 combined cycle names its two combustion turbines, and
   a coal-fired steam unit at the same site names nothing and is
   independent.

   `unit-dependence-invalid` (Error of the derivation, section 18) is
   raised once for each of these:

   | Invalid | `at` |
   | --- | --- |
   | `unit` of an entry is not the id of a synchronous generating unit | `operatingConfigurations.dependences[n].unit` |
   | an id of `runsOnlyWith` is not the id of a synchronous generating unit, or is the unit of the entry itself | `operatingConfigurations.dependences[n].runsOnlyWith[m]`; for an id listed twice, once, at its first position |
   | an entry is the second for one `unit`, whatever that id names and whatever the two lists hold | `operatingConfigurations.dependences[n]`, the later entry |
   | the dependences join more than `MAX_GROUP_UNITS = 8` units into one group (item 3) | `operatingConfigurations.dependences[n]`, the first entry in file order whose unit is in that group and whose list names a unit (an entry with an empty list joins nothing); `related` lists the units of the group |

   For the last row the groups are formed from every entry of a
   synchronous unit that names another, a second entry of one unit
   included. The Errors stand in the order of the entries in the file
   and, for one entry, in the order of the first three rows; those of the
   last row follow, in the order of the groups.

   While one such Error stands nothing is generated: no state and no
   configuration is formed, `Evaluation.configurations` holds no
   dependence and no group (item 16), and the entry `configurations` of
   the basis record says that no configuration was formed (item 15). The
   Warnings of items 5 and 13 are not raised then, because there is no
   generated state to hold an entry or a unit against. The Error concerns
   every enabled element whose units in effect (section 16.4) are not
   empty: each is `Incomplete`.
3. *Groups.* Two synchronous units are in one *group* when one of them
   names the other in its dependence, directly or through further units. A
   synchronous unit that names no unit and is named by none is a group of
   its own. The `asyncResource` symbols of the project are one group: they
   are in service or out of service together [Tool: Table 1 states the
   asynchronous criteria for the maximum aggregate at 1.0 per unit, Options
   4 to 6, 10 to 12 and 17 to 19; register entry
   `asynchronous-resources-in-service-together`, listed on every element
   whose `R` holds two or more resource symbols]. A state with only a part
   of the resources in service is therefore not evaluated. [Tool] The
   standard has neither a text nor a worked example for a part of the
   resources, which is why the register gives the entry the effect
   `neutral` (section 22.1). The one arrangement it can matter for is an
   element under an option with a calculated voltage whose calculation
   zone holds resources that are not behind it: with those out of service
   and its own in service the voltage is lower than in either state the
   tool evaluates. Where the plant runs so, the user enters that voltage
   by an override (section 16.4). The groups are ordered by the position
   in the file of the first unit of each. A group of synchronous units
   holds at most 8 units, so it has at most 255 states with a unit in
   service.
4. *States.* The states of a group of synchronous units are the sets of its
   units in which every unit that has a dependence in effect has at least
   one unit of its `runsOnlyWith` in service; the empty set is left out. A
   unit that depends on others is therefore never in service without one
   of them. The group of the asynchronous resources has one such state:
   all its symbols in service. Where the project has two or more groups,
   every group has one further state, *out of service*: none of its units
   is in service while units of other groups are.

   Order of the states of a group: the states without a unit that has a
   dependence in effect first; among these and among the others, fewer
   units in service first; among equal numbers, by the positions of the
   units in the file; the state out of service last.

   Id of a state: the node ids of its units in service joined by `+`, in
   file order. The state out of service: `out:` followed by the node ids
   of the units of the group joined by `+`. An id is an opaque text. It
   is compared whole: by a simulation result that names a configuration
   (section 8.7) and by the list of the confirmation record (section
   21.3). No consumer splits it or forms it, and the engine matches a
   stored change with a state by the sets of units of item 5, never by
   the text of an id. Two states can carry one id only where a node id
   itself holds `+` or begins with `out:`. The interface writes no such
   node id, and a file is not checked for one.

   Name of a state, from the names of the nodes (the id where a name is
   empty; otherwise the name as entered):

   | State | Name |
   | --- | --- |
   | the unit of a group of one synchronous unit, in service | the name of the unit |
   | the asynchronous resources, in service | the name of the symbol; with two or more symbols "Asynchronous resources" |
   | no unit with a dependence in service, in a group of several units | "Simple cycle " and the names of the units in service joined by " + " |
   | `n` units without a dependence and `m` units with one in service, both at least 1 | "{n}x{m}"; where another state of the project has the same `n` and `m`, "{n}x{m} with " and the names of the `n` units joined by " + " |
   | every other state with a unit in service | the names of the units in service joined by " + " |
   | out of service | the names of the units of the group joined by " + ", or "Asynchronous resources" for two or more symbols, followed by " out of service" |

   The names are told apart over the project, not only inside a group:
   where two states of the project would still carry the same name, each
   is named by the names of its units in service joined by " + ". A plant
   with two 2x1 blocks therefore has "2x1 with CTG1 + CTG2" and "2x1 with
   CTG3 + CTG4", and no state named "2x1" alone. This is done once and
   not repeated, and a state out of service keeps its name. Two states
   then still carry one name only where two units do (`duplicate-name`,
   section 18) or where a unit is named like a name of the table (a unit
   named "2x1", "A + B" or "G1 out of service"); they are told apart by
   their units in service, which the list shows for every state (item
   16).
5. *Changes by the user.* Every state is evaluated unless the user
   de-selects it. `changes` holds one `ConfigurationChange` for every state
   the user changed:

   | Field of `ConfigurationChange` | Content |
   | --- | --- |
   | `inService` | The ids of the units in service of the state. Empty for a state out of service. |
   | `outOfService` | The ids of the other units of the group of the state, as the group stood when the entry was made. For a state out of service these are all units of the group. |
   | `evaluated` | `false`: the state is de-selected and is not evaluated. `true`, the default: it is evaluated. |
   | `reason` | Why the state is de-selected. Text; it may be empty. |
   | `realPower` | A list of `UnitRealPower`: `unit`, `mw` and `reference` (item 6). |

   Both lists are read as sets: the order plays no part and an id listed
   twice counts once. A list that is absent from the file is an empty list
   (section 20.2, step 4): an entry without `outOfService` is read as made
   while its units in service were the whole group, and is matched so; the
   interface writes both lists. An entry *names* the generated state whose
   units in service are exactly those of `inService`, when every unit of
   `outOfService` that is still a generating unit of the project is in the
   group of that state. An entry with `inService` empty names the state out
   of service of the group that holds every unit of `outOfService` that is
   still a generating unit of the project; at least one must be. An entry
   names no state when no generated state has exactly these units in
   service, when a unit of `outOfService` that still exists is in another
   group, when an id stands in both lists, or when both lists are empty. An
   entry *applies* to the state it names; of two entries that name one
   state the first applies.

   [Tool] With both lists an entry never comes to stand for more than it
   did when the user made it. A group that has grown still matches: the
   same units are in service and the units that joined are out of
   service, which is a part of what the entry stood for before. A group
   that was split does not match, because the state with the same units
   in service now also stands for the units that left the group being in
   service: the entry is then not applied and says so, and it is not
   carried over to a state with another meaning.

   A de-selected state stays in the file, in the result (item 16) and in
   the report, marked "not evaluated" with its reason. Nothing is
   removed. [Tool] An entry is kept when the plant changes. While it
   names a state it applies, so the de-selections, reasons and Real Power
   entries made earlier hold after a unit is added or removed or a
   dependence is changed, wherever the configuration still exists. A
   state that is generated for the first time has no entry and is
   evaluated.

   `configuration-entry-not-applied` (Warning, in `Evaluation.diagnostics`)
   is raised at an entry that names no state and at an entry that is the
   second for one state: the entry is not applied. It is raised at an item
   of `realPower` whose unit is not a synchronous unit in service in the
   state, and at each of two items that name one unit: the item is not
   applied, and the rest of its entry is. One Warning is raised for an
   entry or an item, also where two of these causes hold, and the items
   of an entry that is not applied are not read: no Warning and no check
   of the range is made for them. What is not applied stays in the
   file until the user removes it. [Tool] An entry or an item that is not
   applied removes no configuration and lowers no load: the states are
   evaluated, at the full Real Power basis. An applied entry that neither
   de-selects its state nor holds an applied item of `realPower` changes
   nothing; the interface does not write one and removes one it finds.
6. *Real Power of a unit in a configuration.* A synchronous unit in
   service is taken at its Real Power basis `MW_b` (section 4.1) unless an
   applied item of `realPower` of the entry of that state gives another
   value for it: `mw`, with `reference`, the text that says where the
   value is reported or documented. [Std] Attachment 1, Generators: the
   criterion is derived from the unit's maximum gross Real Power
   capability as reported to the Transmission Planner, and where
   different seasonal capabilities are reported the maximum capability is
   used. [Tool] The entry is therefore for a configuration in which the
   unit cannot reach its reported capability, such as the steam turbine of
   a 2x1 plant that runs as a 1x1. It is not for a lower dispatch of a
   unit that can reach it. The tool cannot check which of the two an entry
   is: it records the entry as the user's, with its reference, and says
   where an element is never held against the full basis (item 14).

   `MW_c` is the Real Power of a unit in a configuration: the entered
   `mw`, otherwise `MW_b`. It takes the place of `MW_b` in `P_s` (section
   9.4), in the flow for a calculated voltage (section 8.5) and in the
   check of the initial Real Power of a simulation result (section 8.7),
   for that configuration. Nothing else changes. The Reactive Power
   criterion is formed from `MW_n` [Std: Table 1 derives it from the
   nameplate MVA at rated power factor]. An asynchronous resource has no
   such entry [Std: Table 1 forms its criterion from the aggregate
   nameplate MVA at rated power factor]. The check of a UAT measurement
   keeps `MW_b` (section 9.4).

   - `mw` is a required number of an item: a file that holds an item
     without it does not load (section 20.2, step 4).
   - `reference` is required. Where it is empty (as section 16.4 defines
     empty), every option that reads the value is `missingInputs`, with a
     missing input of kind `value` at
     `operatingConfigurations.changes[n].realPower[m].reference`;
     `expects` reads "Where the Real Power of {unit} in {state} is
     reported or documented." The reason of a de-selection stays
     optional (item 5); the reference does not, because the value lowers
     a criterion, as an entered criterion of an override does (section
     16.4).
   - The entered value is read only where `MW_b` of the unit is entered.
     Where it is not, the missing input at the Real Power of the unit
     stands as it does without the entry, and the entry opens no option:
     no criterion is formed without the capability of the unit.
   - Hard range: above 0 and not above `MW_b` of the unit. Outside it
     `value-out-of-range` is raised at `mw` and the value is not usable:
     every option that reads the Real Power of the unit in a
     configuration formed with that state is `invalidInputs`, on every
     element that has the unit in `R` and the state among its
     combinations (section 19.3). The Error is listed on each of these
     elements (section 18, scope rule 2) and not in
     `Evaluation.diagnostics`; it is listed there only where no option of
     an enabled element reads the value. The tool does not put `MW_b` in
     its place. [Tool] A unit that delivers more than its Real Power basis in
     some configuration has the wrong basis: the capability is entered on
     the unit (`grossMwReported`, `electedMw`), where the checks of a
     simulation result and of a UAT measurement read it. Where a value is
     outside its range and its reference is empty as well, the range
     decides: the Error is raised and no missing input is formed at the
     reference.
   - A value on a de-selected state is read by no option; it stays in the
     file and in the result (item 16). Its range is checked all the
     same, because the value would be read as soon as the state is
     selected again: `value-out-of-range` stands at it in
     `Evaluation.diagnostics` and concerns no element.

   The entered value is an input of every result that uses it
   (`ElementResult.inputs`, at
   `operatingConfigurations.changes[n].realPower[m].mw`, under the name
   "Real Power of {unit} in {state}", with its reference) and is listed
   in the basis record with its reference (item 15) [register entry
   `in-service-units-at-full-criterion`: the default].
7. *Relevant units.* The *relevant units* `R` of an element are the units
   of `B` (section 5.4) plus, where its cell of section 9.2 has an option
   with a calculated ("b") voltage, the units of the calculation of
   section 8.5: every generating unit in the calculation zone of the GSU
   between the element and the grid, whether it is behind the element or
   not. The cell is that of the application in effect: the one an
   override selects (section 16.4), otherwise the derived one; an option
   with a calculated voltage that an override names outside the cell
   (section 10.3) counts as well. It is the whole cell also where the
   override names one option of it that has no calculated voltage: the
   configurations of the element are those of its application, whichever
   option decides. For a load the tool takes the units of `B` that are in service;
   for a calculated voltage it takes the flow of all in-service units of
   the calculation zone. `R` is formed for each element. The number of
   unit symbols of the project plays no part: a project with 12 units, 3
   of them relevant to an element, has `R` of 3 units for that element.
8. *Configurations of an element.* A group is *relevant* to an element
   when at least one of its units is in `R`. A *combination* takes one
   evaluated state of every relevant group; the tool forms every
   combination. For the element a combination is read restricted to `R`:
   units outside `R` play no part.
   - A combination with no unit of `B` in service is not evaluated for the
     element.
   - Combinations with the same units of `R` in service and the same
     usable `MW_c` for each of them are one configuration. It is
     evaluated once, under the id and the name of the first of them, and
     the others are listed with it, each with its id and its name
     (`ConfigurationSummary.alsoStandsFor`). A combination with an
     entered Real Power that cannot be used (item 6: out of range, or
     without its reference) is merged with no other. A unit whose `MW_b`
     is not entered has no `MW_c` in any combination and keeps none
     apart.
   - Id of a combination: the ids of its states with units in service,
     joined by `+` in the order of the groups. Name: the names of those
     states joined by "; ", so that the states of different groups are
     told apart from the units inside one state: "Unit 1; 2x1". The
     states out of service add nothing to either.
   - Order: the combinations with more units of `R` in service first;
     among equal numbers, by the positions of those units in the file;
     among combinations equal in both, by the order of their states (item
     4), the first relevant group deciding first.
   - `no-configuration-with-unit-behind` (Error of the derivation, section
     18): no combination is left for the element, because a relevant
     group has no evaluated state or because no combination has a unit of
     `B` in service. The element is `Incomplete`.

   An asynchronous plant is therefore one configuration, whatever the
   number of feeder symbols. A hybrid element is evaluated for every
   combination of its synchronous units with the resources in and out of
   service, so the lower calculated voltage without the resources is not
   missed.
9. *Bound.* The number of combinations of an element is the product of the
   numbers of evaluated states of its relevant groups. Above
   `MAX_COMBINATIONS = 256` nothing is formed for the element, and the
   engine does not fall back to a reduced set of its own choice. Every
   option of the element that is evaluated per configuration is
   `missingInputs` with a required missing input of kind `choice` at
   `operatingConfigurations` of the project, and the element is
   `Incomplete`, code `inputs-missing`. `expects` reads: "More than 256
   combinations of operating configurations for this element; the tool
   evaluates up to 256. On the page Operating configurations, de-select
   the states that do not occur." The number itself is not given: the
   engine stops counting at the bound.

   Nine or more independent units relevant to one element exceed the
   bound with every state checked (2 states each: 512 and more). The page
   therefore offers one action with the missing input: de-select the
   state out of service of every group relevant to the element. It writes
   ordinary changes (item 5), one for each such state, with the reason
   the user enters once, and each can be checked again. Those groups are
   then always in service, for every element of the project. [Tool] The
   action is the user's de-selection and is recorded as one (item 15).
   The configurations with fewer units in service are then not evaluated,
   and one of them can govern an option with a calculated voltage (worked
   example below); a user who needs them de-selects fewer states instead.
   Where the product is still above the bound, the missing input stays.
10. For each option the engine calculates every configuration. The result
    of the option is that of the *most restrictive* configuration: the one
    with the smallest margin (section 10.2); among equals, the first. All
    configurations are listed in `OptionResult.configurations` with
    voltage, load, limit and margin; the governing one is marked [Tool:
    register entry `most-restrictive-configuration-governs`].
11. Reactive devices have no in-service state: they are included, by the
    rules of section 5.6, in every configuration [Tool:
    register entry `reactive-devices-in-every-configuration`].
12. Options 13a and 13b do not depend on generation and are evaluated once.
13. `unit-never-in-service` (Warning): a generating unit that is in service
    in no evaluated state of its group. It is raised on every element that
    has the unit in `B`, and once in `Evaluation.diagnostics` when no
    element has. Only a de-selection brings it about. It is formed from
    the states alone, so it is raised whether a configuration could be
    formed for an element or not.
14. `aggregate-configuration-not-evaluated` (Warning): no configuration
    evaluated for the element has all units of `B` in service with every
    synchronous unit among them at its Real Power basis `MW_b`. It is raised
    only for an element with at least one evaluated configuration; an
    element without one is `Incomplete` by item 8 or 9. `related` lists the
    units of `B`. The message says which of the two brought it about: where
    no evaluated configuration has all units of `B` in service, it gives the
    largest number of them in service together; where one has, it names the
    units for which a Real Power entered by the user is used there: the
    units of `B` that are not at their basis in a configuration with all
    units of `B` in service, of all such configurations, in file order. A
    unit whose `MW_b` is not entered counts as at its basis: a value entered
    for it is not read (item 6), and the missing input at the unit stands. A
    unit with an entered value that cannot be used is not at its basis. A
    de-selection or an entered Real Power brings it about, and nothing else
    does. [Tool] Both are the user's statement of how the plant runs (D2)
    and are not overruled: no configuration is added, only the states left
    selected are evaluated, and an entered Real Power is used as entered.
    The Warning states that the element was never tested against the whole
    of the generation behind it at the capability that Attachment 1 names,
    which is the load of Table 1. It is raised per element and counts only
    the units behind that element: at a plant whose combustion turbines
    export apart from the steam turbine, or where every unit has its own
    export line, no element is held against the whole plant.
15. *The record.* The basis record holds one entry `configurations`
    (section 22), always.
    - *Nothing in effect*: no dependence is in effect (item 2), no state
      is de-selected and no entered Real Power is applied. The entry gives
      the rule of items 3, 4 and 8 and is marked as a default of the
      software. A stored entry that is not applied, and an applied entry
      that changes nothing (item 5), leave it so.
    - *Otherwise* it is marked as selected by the user and lists the
      dependences in effect, every de-selected state with its reason and
      every applied Real Power with its reference. The Real Power entered
      on a de-selected state is listed too, with the state.
    - *Statement.* "Every operating configuration that the units and
      their dependences allow was evaluated."; with at least one state
      de-selected, "Only the operating configurations left selected by
      the user were evaluated." in its place. Where an entered Real Power
      is applied in a state that is evaluated and can be used (item 6),
      this sentence follows either: "A Real Power entered by the user was
      used in place of the Real Power basis of a unit." A value that
      cannot be used (out of range, without its reference, or for a unit
      whose `MW_b` is not entered) is listed in the entry and does not
      bring the sentence about: no option read it.
    - *While `unit-dependence-invalid` stands* (item 2) the entry is
      marked as selected by the user, its statement is "No operating
      configuration was formed: a unit dependence is invalid." and its
      state is `invalid`. No sentence of the record then says that
      configurations were evaluated.
16. *The result.* `Evaluation.configurations` (`ConfigurationBasis`) holds
    the whole list, whether a state is evaluated or not. Both of its lists
    are empty while `unit-dependence-invalid` stands (item 2).

    | Field | Content |
    | --- | --- |
    | `dependences` | One `DependenceSummary` for every dependence in effect, in file order: `unit` and `runsOnlyWith`, the unit and the units it names, each once. |
    | `groups` | One `ConfigurationGroup` for every group, in the order of item 3: `units`, its units in file order, and `states`, one `ConfigurationState` for every state in the order of item 4. |

    | Field of `ConfigurationState` | Content |
    | --- | --- |
    | `id`, `name` | Item 4. |
    | `inService` | The units in service. Empty for the state out of service. |
    | `evaluated` | `false` when the user de-selected the state. |
    | `reason` | The reason of the entry that applies to the state, as entered. Empty without one. It is printed beside a state that is not evaluated. |
    | `realPower` | One `StateRealPower` for every synchronous unit in service, also in a state that is not evaluated: `unit`; `mw`, a `Quantity`, `MW_c`, or `null` where no value can be used (`MW_b` of the unit is not entered, or the entered value is outside its range); a value without its reference is shown as entered, although no option uses it (item 6); `entered`, true when an applied item names the unit, also where `mw` is `null`; `reference`, as entered. |

    A unit stands in these records with its id and its name (`NodeRef`).
    The two bounds are data of the catalogue (`catalog().maxGroupUnits`,
    `catalog().maxCombinations`) and are not repeated in a result.

    `ElementResult.configurations` holds one `ConfigurationSummary` for
    every configuration evaluated for the element, in the order of item 8:
    `id`, `name`, `inService` (the units of `R` in service, each a
    `NodeRef`) and `alsoStandsFor`, one `ConfigurationRef` with `id` and
    `name` for every further combination the configuration stands for.
    Nothing here is formed by a consumer: the interface and the report
    print the names, the marks and the reasons as they are.
17. With an override of kind `calculation` (section 16.4).
    - Where `elementOverride.unitsBehind` is entered, the units in effect
      (section 16.4) take the place of `B` in items 2, 7, 8, 13 and 14,
      also for an element without a *behind* (section 8.1) or with `B`
      empty. The units of the calculation of section 8.5 are added to `R`
      as item 7 says; the override does not change them.
    - An option evaluated from an entered `load` (section 9.4) takes no
      generation for its criterion. Where its voltage does not depend on
      the units in service (an entered `voltageKv`, or a voltage of
      section 8.8 that is neither calculated nor simulated) it is
      evaluated once, as item 12 says for Options 13a and 13b. Otherwise
      it is evaluated for the configurations that items 8 and 9 give.
      Where no unit is in effect these items give none: the option is
      `missingInputs` with a missing input at `elementOverride.voltageKv`,
      and no configuration is chosen by the tool.

*What the user sees.* One page "Operating configurations" for the study,
apart from the dialogs of the equipment and open at any time. It holds,
for each synchronous unit, the entry "runs only when at least one of these
units is in service"; the generated list by group, every state with a
check box (checked: evaluated) and a field for the reason beside a state
that is not checked; and under each state the units in service with their
MW, which can be edited, each entered MW with its reference. The dialog of
a generating unit holds the data of that machine alone. The interface
evaluates continuously and has no step "run analysis": the list fills
itself in and every state is evaluated from the start.

1. *A unit is deleted.* The editor removes the id of the unit from every
   `runsOnlyWith` and removes the dependence of the unit itself, and says
   so in one message, so that the list is formed again at once. The
   changes are kept: those that still name a state apply (item 5), and
   those that do not are shown with their Warning. The engine rules of
   items 2 and 5 stay as they are for a file that was changed by other
   means.
2. *Entries that are not applied.* The page lists them with what they
   held and removes them in one action of the user. The tool removes none
   by itself.
3. *New states.* A generated state is shown as "new", on the page and in
   the list of the confirmation (section 21.3, item 6), while the
   confirmation record of the project does not hold its id
   (`Confirmation.states`). The mark is that comparison and nothing else:
   the interface makes it, the engine holds no mark, and no result
   depends on it. It ends when the user confirms the plant information
   again, and it outlasts closing the project. In a project that was
   never confirmed no state is marked: the whole list is laid out at the
   first confirmation. A new state has no entry and is evaluated; the
   change of a unit or of a dependence that brought it lapses the
   confirmation, so the list is laid before the user again, with the
   marks, before a report is issued.
4. *Above the bound.* The action of item 9.

*Worked example: combined cycle* (arrangements (b), (c) and (f) of section
1.3).

1x1 plants, (b) and (c): the STG runs only with the CTG. The states are
"Simple cycle CTG" = {CTG} and "1x1" = {CTG, STG}.

2x1 plant, (f): CTG1 and CTG2 on generator bus A with GSU-A, STG on
generator bus B with GSU-B, the two high-voltage sides on one bus, one
generator tie line. One dependence is entered: the STG runs only with CTG1
or CTG2. The three units are one group, and the tool generates its six
states, in this order: "Simple cycle CTG1" = {CTG1}, "Simple cycle CTG2" =
{CTG2}, "Simple cycle CTG1 + CTG2" = {CTG1, CTG2}, "1x1 with CTG1" =
{CTG1, STG}, "1x1 with CTG2" = {CTG2, STG}, "2x1" = {CTG1, CTG2, STG}. The
STG alone is no state. The project has one group, so there is no state
out of service. The table writes SC-1, SC-2, SC-1+2, 1x1-1, 1x1-2 and 2x1
for the six.

| Relay location (CTs) | Application, options | Load in a configuration | Flow for the "b" voltage | Evaluated in |
| --- | --- | --- | --- | --- |
| CTG1 terminals or neutral | `syncGenerator`, 1 to 3 | CTG1 | through GSU-A: CTG1 in SC-1 and 1x1-1; CTG1 + CTG2 in SC-1+2 and 2x1 | SC-1, SC-1+2, 1x1-1, 2x1 |
| CTG2 terminals or neutral | `syncGenerator`, 1 to 3 | CTG2 | through GSU-A: CTG2 in SC-2 and 1x1-2; CTG1 + CTG2 in SC-1+2 and 2x1 | SC-2, SC-1+2, 1x1-2, 2x1 |
| Between bus A and GSU-A (low side) | `gsuSync`, 7 to 9 | in-service units of {CTG1, CTG2} | the same units, through GSU-A | all six |
| GSU-A high side | `interconnectionSync`, 14 to 16 | in-service units of {CTG1, CTG2} | none (nominal or simulated voltage) | all six |
| STG terminals or neutral | `syncGenerator`, 1 to 3 (a 67: `gsuSync`, 9a to 9c, rule 2 of section 6) | STG | through GSU-B: STG | 1x1-1, 1x1-2, 2x1 |
| Between bus B and GSU-B (low side) | `gsuSync`, 7 to 9, when a UAT or anything else is tapped behind the CTs; otherwise `syncGenerator`, 1 to 3 (same limits; a 67: 9a to 9c either way) | STG | through GSU-B: STG | 1x1-1, 1x1-2, 2x1 |
| GSU-B high side | `interconnectionSync`, 14 to 16 | STG | none | 1x1-1, 1x1-2, 2x1 |
| Generator tie line, either end | `interconnectionSync`, 14 to 16 | every in-service unit: CTG1; CTG2; CTG1 + CTG2; CTG1 + STG; CTG2 + STG; all three | none | all six |
| High-voltage side of a UAT | `uat`, 13a, 13b | none (item 12) | none | once |

States that are equal for the relevant units of an element are one
configuration (item 8). For the CTG1 relay `R` = {CTG1, CTG2}: SC-1 and
1x1-1 are one configuration, "Simple cycle CTG1", which also stands for
"1x1 with CTG1"; SC-1+2 and 2x1 are the other, "Simple cycle CTG1 + CTG2",
which also stands for "2x1". For the STG relay `R` = {STG}: the three
states with the STG in service are one configuration, "1x1 with CTG1",
which also stands for "1x1 with CTG2" and "2x1". A simulation of the 2x1
is stored under the id of the 2x1 and is used for that configuration
(section 8.7). With 95 MW entered for the STG in the two 1x1 states they
are two: "1x1 with CTG1" at 95 MW, which also stands for "1x1 with CTG2",
and "2x1" at the full Real Power basis; the Warning of item 14 is raised
on no relay, because the 2x1 is evaluated at the full basis. With a lower
Real Power entered for the STG in the 2x1 itself, the tie line relay has
no configuration with its three units at their full basis and carries the
Warning; the STG relay does not, because its unit is at the full basis in
the 1x1 states. The tie line relay has all six, in the order 2x1, SC-1+2,
1x1-1, 1x1-2, SC-1, SC-2.

Which configuration governs is not always the largest. For a unit relay on
a shared GSU the calculated voltage is lowest with that unit alone in
service: the smaller flow through the transformer gives the smaller rise
above 0.85 per unit. Example for the CTG1 relay under Option 1b: CTG1 and
CTG2 each 60 MVA at 0.85 power factor with 50 MW reported; GSU-A 10 % on
150 MVA, taken as a pure reactance; 13.8 kV at its low-voltage terminals
for 1.0 per unit. `S_c = 1.15 x (50 + j76.5)` MVA = 105.10 MVA in every
configuration. CTG1 alone in service: 0.90552 per unit, 12.496 kV, limit
1.4858 ohm primary. CTG1 and CTG2 in service: 0.95404 per unit, 13.166 kV,
limit 1.6493 ohm primary. The simple-cycle states therefore stay checked
unless the plant does not run in them. A user who evaluates the "most
typical" case alone de-selects the five other states. The CTG1 relay is
then evaluated in "2x1" only, the basis record lists the five states as
not evaluated with their reasons (item 15), and no Warning of item 14 is
raised, because every unit behind each relay is in service in 2x1 at its
full basis.

*Worked plants.* The lists the tool generates, with every state checked:

| Plant | Dependences entered | Groups and states | Configurations of the relays |
| --- | --- | --- | --- |
| One unit G1 | none | G1: "G1" | every relay: "G1" |
| 1x1 on one GSU | STG runs only with CTG | one group: "Simple cycle CTG", "1x1" | the CTG relay and a relay that carries both units: "1x1", "Simple cycle CTG"; the STG relay: "1x1" |
| 2x1, the worked example | STG runs only with CTG1 or CTG2 | one group, the six states above | the table above |
| 3x1 | STG runs only with CTG1, CTG2 or CTG3 | one group, 14 states: the seven sets of combustion turbines in simple cycle, then "1x1 with" each turbine, "2x1 with" each pair and "3x1" | the tie line relay: all 14 |
| Unit 1 a coal-fired steam unit, units 2 to 4 a 2x1 (CTG2, CTG3, STG4), one high-voltage bus, one tie line | STG4 runs only with CTG2 or CTG3 | Unit 1: "Unit 1", "Unit 1 out of service". The block: its six states and "CTG2 + CTG3 + STG4 out of service". Nine lines on the page | a relay of unit 1: "Unit 1"; a relay of the block: as in the 2x1; the tie line relay: 2 x 7 - 1 = 13, from "Unit 1; 2x1" to "Unit 1" alone and each state of the block alone |
| Two 2x1 blocks (CTG1, CTG2, STG1 and CTG3, CTG4, STG2) on one tie line | each STG runs only with the two CTGs of its block | two groups of seven states. No state is named "1x1" or "2x1" alone: "1x1 with CTG1" to "1x1 with CTG4", "2x1 with CTG1 + CTG2", "2x1 with CTG3 + CTG4", and "CTG1 + CTG2 + STG1 out of service", "CTG3 + CTG4 + STG2 out of service" | the tie line relay: 7 x 7 - 1 = 48, the first "2x1 with CTG1 + CTG2; 2x1 with CTG3 + CTG4"; the STG1 relay: "1x1 with CTG1", which also stands for "1x1 with CTG2" and "2x1 with CTG1 + CTG2" |
| 2x1 whose combustion turbines export apart from the steam turbine | STG runs only with CTG1 or CTG2 | one group, six states | the relays on the path of the turbines: {CTG1, CTG2}, {CTG1} and {CTG2}; the relays on the path of the STG: one configuration; no relay has the three units behind it, and item 14 is raised on none |
| Four units, each with its own GSU and export line | none | four groups of two states: "Gk", "Gk out of service" | every relay: its own unit, one configuration |
| Twelve hydro units on one bus with one GSU | none | twelve groups of two states | a relay with the twelve units relevant: 4096 combinations, above the bound of item 9; it is `Incomplete` until states are de-selected. The action of item 9 de-selects the twelve states out of service: one configuration, all twelve in service. De-selecting the state out of service of four units instead leaves 256 combinations |
| Two synchronous units and three asynchronous resource symbols | none | G1, G2 and "Asynchronous resources", two states each | the relay that carries the plant: 2 x 2 x 2 - 1 = 7, the first "G1; G2; Asynchronous resources" |
| The 2x1 with every state de-selected except "2x1" | as above | six states, five of them not evaluated, each with its reason | every relay: "2x1" alone |

*Entries kept when the plant changes* (item 5):

| Stored entry | Change of the plant | What the entry does then |
| --- | --- | --- |
| 2x1: "Simple cycle CTG1" de-selected (`inService` CTG1; `outOfService` CTG2, STG) | the dependence is removed | Three groups of one unit. CTG2 and the STG are in other groups than CTG1: the entry names no state and is not applied, with its Warning. "CTG1" is evaluated. |
| 3x1: "2x1 with CTG1 + CTG2" de-selected (`inService` CTG1, CTG2, STG; `outOfService` CTG3) | the STG names CTG1 and CTG2 only | CTG3 is a group of its own. The entry is not applied: the state "2x1" of the block now also stands for CTG3 in service. It is evaluated in every combination. |
| the same state with 95 MW entered for the STG | the same | Not applied. The STG is taken at its full Real Power basis. |
| 2x1: "2x1" de-selected (`inService` CTG1, CTG2, STG; `outOfService` empty) | CTG3 is added and the STG names it too | Applies to "2x1 with CTG1 + CTG2" of the 3x1: the same units in service, CTG3 out of service. The states with CTG3 are new and evaluated. |
| 2x1: "1x1 with CTG1" de-selected (`inService` CTG1, STG; `outOfService` CTG2) | CTG2 is deleted | Applies to "1x1", the state with CTG1 and the STG in service. The STG is then in service in no evaluated state, and `unit-never-in-service` says so. |
| Unit 1 and a 2x1: "CTG2 + CTG3 + STG4 out of service" de-selected (`outOfService` CTG2, CTG3, STG4) | STG4 names CTG2 only | CTG3 is a group of its own, so the three units are no longer one group: not applied. |

Fixture `scope-f-2x1` holds the 2x1 plant with its dependence and no
change. Fixture `vb18-twelve-feeders` holds 12 feeder symbols behind a
relay on the low-voltage side of the GSU: one configuration, every feeder
in service.

## 8. Voltage basis

Every Table 1 voltage is a line-to-line voltage at the relay location.

### 8.1 Nominal voltage

"Nominal voltage" is a system nominal voltage. It is never a transformer
winding voltage (exception: Option 13a, by the text of Table 1) [Ex: the
examples use the system nominal voltage of 345 kV with a GSU ratio of
22 kV to 346.5 kV;
register entry `nominal-voltage-is-system-nominal`].

*Generator-side applications* (`syncGenerator`, `asyncGenerator`,
`gsuSync`, `gsuAsync`, `gsuHybrid`: Options 1 to 12). `N_hs` is the
electrical node of the high-voltage terminal of the transformer of role
`gsu` on the path to the grid (section 5.5). `V_nom` is taken from the
first of these that is entered:

1. `nominalKv` of a `bus` in `N_hs`;
2. `nominalKv` of a `line` with a terminal in `N_hs`;
3. `nominalKv` of a `grid` in `N_hs`;
4. the same three, node by node along the path to the grid, as long as the
   path stays in the voltage level of `N_hs`.

None entered: every option that needs `V_nom` is `missingInputs`. [Tool]
The missing input is at `component.nominalKv` of the source that this
order reads first: of the first of these nodes that holds a bus, a line or
a grid symbol, its first bus or, where it holds no bus, its first line or
grid symbol. A symbol that is drawn and holds no value is the place where
the value is entered. Only where none of the nodes holds such a symbol is
the missing input of kind `component` at the GSU transformer: a bus is to
be drawn at its high-voltage terminals.

*Interconnection applications* (`interconnectionSync`,
`interconnectionAsync`, `interconnectionHybrid`: Options 14 to 19). The
nominal voltage at the relay location is taken from the first of these
that is entered:

1. `nominalKv` of a `bus` in the relay location node (section 5.3);
2. `nominalKv` of a `line` with a terminal in that node;
3. `nominalKv` of a `grid` in that node;
4. the same three, node by node along the path to the grid, as long as the
   path stays in the voltage level of the relay location node.

None entered: every option that needs it is `missingInputs`; the missing
input is found as for the generator-side applications and, where no
symbol is drawn on these nodes, is of kind `component` at the element: a
bus is to be drawn at the relay location. For an element on a line the
order above gives the nominal voltage of that line, unless a bus in the
same node states another; the two then raise `nominal-voltage-conflict`
(below).

Two sources at one node that differ raise `nominal-voltage-conflict`; the
order above decides, and among sources of one kind the first in file
order (section 5.3). `voltage-level-inconsistent` is raised when the
nominal voltage of the source that gives the nominal voltage of an
element, a bus, a line or a grid symbol, differs by more than 10 % of the
rated voltage from the rated voltage of a transformer winding or of a
generating unit in the voltage level of that source (section 3.1, item
6). [Tool] The value is checked whichever symbol states it: a relay on a
line usually takes its nominal voltage from the line or from the grid
symbol, and a wrong value there forms the limit as one on a bus does.
The level is searched and not the electrical node of the source: a CT, a
breaker or a line between it and the winding is a branch and ends the
node (section 3.1), so that the node alone holds the winding in few
drawings. The Warning is at `component.nominalKv` of the source, is
raised on every element whose nominal voltage is taken from it, and
names every winding and unit that differs. The two codes are raised where an option
of the element reads the nominal voltage (section 17.3, item 2).

*An element evaluated without a split* (outcome `bothSidesReachGrid`,
section 5.3). The cut gives no grid-side node. Two cases are evaluated.
In both the relay location node is the first node of `T` in file order;
all nodes of `T` lie in one voltage level (section 5.1, item 6), so file
order never chooses between two nominal voltages.

| | On one of several export paths, option `allConnectedGeneration` (section 5.3) | Reason `parallel-paths` lifted by an override that is not self-contained (section 16.4) |
| --- | --- | --- |
| *Behind* | Found by the search of section 5.3. | None. The tool has no *behind* and no grid-side node; the generation of the criterion comes from the override (section 9.4). |
| Class | That of the row of section 6 that decides: `interconnection` (row 6) or `noGeneration` (row 5). | That of the selected application: `generatorSide` for the five generator-side applications, `interconnection` for the three interconnection applications, `uat` for `uat`. |
| Relay location node | The first node of `T` in file order. | The first node of `T` in file order. |
| Nominal voltage | The rule for the interconnection applications, from that node. | An interconnection application: the same rule, from that node. A generator-side application: no `N_hs` is formed, because no ratio chain is derived across parallel transformers. `elementOverride.option` and `elementOverride.voltageKv` are then required, and the entered voltage is the voltage of that option (section 8.8); without them the reason is not lifted (section 16.3). The application `uat`: Options 13a and 13b use no nominal voltage. |
| Simulation (section 8.7) | Used. The required `location` follows the table of section 8.7. | No simulation result of the element is used, because its place cannot be checked. `Derivation.simulationLocation` is empty. |

A self-contained override (section 16.4) uses nothing of this section: its
voltage is `elementOverride.voltageKv` (section 8.8).

### 8.2 Ratio chain

For a generator-side element the voltage of an "a" option is

```
V_relay = k x V_nom x N_1 x N_2 x ... x N_m
```

where `k` is the per-unit factor of the option (section 8.8) and `N_i` is
the in-service ratio of each transformer on the path from the relay location
node to `N_hs`: the GSU and every transformer between the relay and the GSU.

```
N_i = (in-service voltage of the relay-side winding) / (in-service voltage of the grid-side winding)
```

[Std] Table 1 names the GSU turns ratio only. [Tool] Multiplying the ratios
of all transformers on the path extends it to collector systems with two
transformations.

Where several transformers of role `gsu` serve the generator zone of the
element, the chain is formed only when their in-service ratios are equal
(section 8.5). It is then the same through each of them, and no voltage
is referred through a ratio the tool had to pick.

### 8.3 Taps

1. The in-service voltage of a winding is its rated voltage unless a tap
   changer acts on it.
2. De-energised tap changer: `detc` not stated makes every voltage that uses
   the transformer's ratio `missingInputs`. `notFitted`: rated voltages.
   `fitted`: the winding has `inServiceKv` [Std: the actual tap in service];
   not entered is `missingInputs`. [Tool] The end of an on-load range
   that the ratio reads (item 3) is needed whatever is stated for the
   de-energised tap changer: where it is not entered it is a missing
   input beside `component.detc`, so that the tap data of a transformer
   are asked for at once (section 10.1, item 1).
3. On-load tap changer: the end of the range that gives the lowest `N_i`,
   that is the lowest relay-side voltage: `minKv` when it acts on the
   relay-side winding, `maxKv` when it acts on the grid-side winding [Std:
   the tap that results in the lowest generator bus voltage].
4. Both on one winding: the on-load range is used
   (`detc-and-ltc-same-winding`); it is entered with the de-energised tap
   changer in its in-service position.
5. `ltc` absent means the transformer has no on-load tap changer.
6. [Std] The impedance is the nameplate impedance at the nominal ratio. It
   is not corrected for the tap.

### 8.4 Transformer impedance

Owner decision D3. The impedance of a two-winding transformer, and of each
winding pair of a three-winding transformer, is complex. With `Z%`, `R%`,
`X%` in percent on `baseMva`:

| Entry | R, X in per unit on `baseMva` |
| --- | --- |
| `rAndX` | `R = R%/100`, `X = X%/100` |
| `zAndXOverR` | `R = (Z%/100) / sqrt(1 + (X/R)^2)`, `X = R x (X/R)` |
| `zOnly`, `pureReactance` | `R = 0`, `X = Z%/100` |
| `zOnly`, `typicalXOverR` | X/R from the curve below, then as `zAndXOverR` |
| `zOnly`, no choice | `missingInputs`, naming `impedance.entry.resistance` |

The resistance selected for an impedance entered as `zOnly` is listed in
the basis record as a selection made through an input (section 22.3). The
hard ranges of `baseMva`, `Z%`, `R%`, `X%` and X/R are those of section
19.3, item 8.

`ImpedanceUsed.xOverR` (section 17) is the ratio entered (`zAndXOverR`),
the ratio read from the curve (`typicalXOverR`) or, for `rAndX`, the
quotient `X% / R%` of the two values entered. It is absent for
`pureReactance`, for `rAndX` with `R% = 0`, and for `rAndX` with an `R%` so
small that the quotient is not a finite number in double precision.

Typical X/R (IEEE C37.010-2016, Figure 30 medium curve, Table 25; data in
`spec/typical-xr.json`):

1. `lookup MVA = baseMva x multiplier`, the multiplier by the cooling class
   of the MVA base: `onan` 1.67; `onaf` 1.33 when `baseMva < 16`, otherwise
   1.25; `ofaf` 1.00. Cooling class not entered: `missingInputs`.
2. X/R by linear interpolation in `log10(MVA)` between the 24 points of the
   curve.
3. A lookup MVA less than 2.5 or greater than 500 holds the end value of
   the curve, and `typical-xr-out-of-range` is raised. The number compared
   with the two ends is the product of step 1 as computed in double
   precision (section 9.4); a lookup MVA of exactly 2.5 or 500 is a point
   of the curve. The X/R is the same on both sides of an end, 9.5 or 48.4,
   so that only the Warning depends on the last binary place of the
   product.

The fixtures `m18-typical-x-over-r-read-from-the-curve` and
`m19-typical-x-over-r-beyond-the-end-of-the-curve` hold a ratio read
between two points and the end value with its Warning, each in the
calculated voltage of an option.

The curve is a digitisation of a published figure (reading accuracy about
0.2 in X/R) for 60 Hz. The figure was read twice, independently: over the
24 points the two readings differ by at most 0.12 in X/R, and two points
follow the second reading (25 MVA 19.8, 100 MVA 32.3). [owner,
2026-12-28] The tool waits for no check of the points by its owner and
records none: the points are typical values that the tool read from the
figure, not data of a transformer, and the person who answers for them is
the user who selects the typical X/R for a transformer. What that user is
given: the register entry `typical-x-over-r-curve` says where the points
are from and that selecting them accepts them; the document of the
engineering basis prints the 24 points for a check against the figure
(section 22.6); the result shows, for every transformer that uses the
curve, the MVA the curve was read at and the X/R used
(`TransformerOnPath.impedance`, an `ImpedanceUsed` with `lookupMva`,
`xOverR` and `outOfRange`); and the selection stands in the basis record
as a selection made through an input (`impedance-resistance`, section
22.3; section 23, point 24).

*The medium curve is a choice of the tool* [Tool: register entry
`typical-x-over-r-curve`]. The figure shows a band between a low and a
high curve. IEEE C37.010-2016 has the typical X/R determined "within the
high and low bounds" of the figure (clause 5.3.2, page 88), and its Table
23 (page 87) gives no typical value for power transformers. The band as
read from the figure, and the calculated voltage each curve gives on the
load of the standard's Option 1b example through 12.14 % (section 8.5), in
percent above the voltage with a pure reactance:

| MVA | Low curve | Medium curve (the tool) | High curve |
| --- | --- | --- | --- |
| 5 | 5.3 (+1.51 %) | 11.0 (+0.81 %) | 17.0 (+0.54 %) |
| 20 | 8.6 (+1.01 %) | 18.0 (+0.51 %) | 25.3 (+0.37 %) |
| 100 | 20.7 (+0.45 %) | 32.3 (+0.29 %) | 43.9 (+0.22 %) |
| 400 | 35.3 (+0.27 %) | 46.7 (+0.20 %) | 57.0 (+0.17 %) |

A lower X/R gives a higher calculated voltage, which is the less
conservative side; a pure reactance gives the lowest. No further curve is
offered: a user who wants the conservative side selects `pureReactance`,
and a user who knows the resistance enters it.

*Which cooling class.* The axis of the figure is the forced-oil-and-air
rating of the transformer ("3-phase, FOA-power transformer MVA", page 89),
and the multipliers of Table 25 refer another rating to it: that rating is
1.67 times the self-cooled rating. For a transformer rated 12/16/20 MVA,
`12 x 1.67`, `16 x 1.25` and `20 x 1.00` all give 20 MVA. The class to
enter is the one to which `baseMva` belongs, not the cooling that is in
service:

- `onan`: `baseMva` is the self-cooled rating.
- `onaf`: `baseMva` is the first forced-cooled rating, 1.25 to 1.33 times
  the self-cooled rating.
- `ofaf`: `baseMva` is the forced-oil-and-air rating. [Tool] The same
  class is entered for the highest rating of a transformer with two
  forced-cooled stages, whatever its nameplate calls that stage (a second
  ONAF stage, ODAF), and for the rating of a transformer that has forced
  cooling only (ODAF, OFWF). Table 25 lists no other class, and these
  ratings stand where the axis of the figure stands. Entered as `onaf`,
  the 20 MVA of the example would be read at 25 MVA: X/R 19.8 in place of
  18.0, a calculated voltage 0.04 % lower.
- [Tool] The axis also carries the words "standard impedance limits", and
  the classes of Table 25 are those of oil-immersed transformers. For a
  dry-type transformer, for a transformer built with a special impedance,
  and wherever none of the classes fits, the curve is not used: the
  resistance is entered (`rAndX` or `zAndXOverR`), or `pureReactance` is
  selected.

No class and no option is added for these cases: the three classes are
those of Table 25, and the dialog shows this guidance beside the choice.

Two notes on the source. The cross-references printed in clause 5.3.2 do
not fit the numbering of the edition: the text names Table 23 for the
multipliers and Figure 32 for the curve, and Table 23 refers power
transformers to Figure 26. By their content the multipliers are in Table
25 and the curve is Figure 30. On the MVA axis of the figure the printed
label 500 stands under the tick mark of 400 MVA; the points follow the
tick marks.

### 8.5 Calculated voltage, two-winding GSU ("b" options)

Owner decision D5. Applies to Options 1b, 2b, 7b, 8b, 9b when the
transformer of role `gsu` on the path is a two-winding transformer. The
closed form below is the only method [Tool: register entry
`closed-form-calculated-voltage`, listed on every element that has an
option calculated by it].

Per-unit system [Ex]: power base = `impedance.baseMva` of the GSU. Voltage
base on the high side = `V_nom` (section 8.1); on the low side =
`V_nom x N_gsu` (sections 8.2, 8.3). `Z = R + jX` is used as entered, with
no correction for the difference between winding voltage and nominal
voltage (the worked example of the standard does the same).

Flow leaving the low-voltage terminals toward the transformer, per
configuration, in per unit, without the 115 % or 130 % margins [Ex]:

```
P = sum(MW_c of in-service synchronous units) + sum(MVA_b x pf of in-service asynchronous units)
Q = 1.50 x sum(MW_n of in-service synchronous units) + sum(MVA_b x sin(acos(pf)) of in-service asynchronous units)
```

over the *units of the calculation* (below) that are in service. `MW_c`
is the Real Power of the unit in the configuration: `MW_b` unless the user
entered another value for that configuration (section 7, item 6). Reactive
devices and loads are not credited (D2).

*Transformers and units of the calculation* [Tool: the standard's method is
written for one unit behind one transformer]. The *generator zone* of a
node is defined in section 5.4, item 5: the electrical nodes that can be
reached from it on the study network, the cut not made, without passing
through a transformer of role `gsu`. The *low-voltage terminals* of a GSU
are `lv` of a two-winding transformer and, of a three-winding transformer,
the windings other than the one on the path to the grid. [Tool] Where a
three-winding transformer of `G` is not on the path to the grid of the
element (section 5.5), that winding is `w1`, its high-voltage side by the
port names (section 4.2). The set `G` of
transformers and the *calculation zone* are found together:

1. The calculation zone starts as the generator zone of the relay location
   node.
2. Every transformer of role `gsu` with a low-voltage terminal in the
   calculation zone is added to `G`, and the generator zones of its other
   low-voltage terminals are added to the calculation zone; this is
   repeated until nothing is added.

The units of the calculation are the generating units in the calculation
zone: every unit whose output leaves the plant through the transformers of
`G`, whether it is behind the element or not. Section 7, item 7, adds them
to the relevant units of the element. `elementOverride.unitsBehind` names
the units of the criterion (section 9.4) and does not change the units of
the calculation: the flow for a "b" voltage is never taken from an
override (section 16.4).

*Several transformers in `G`* [Tool]. The tool does not divide a flow
between transformers.

1. `G` is one transformer: it carries the whole flow `S = P + jQ`.
   `ConfigurationOutcome.transformerFlows` reports that flow.
2. `G` holds several transformers: several GSU transformers serve the
   generator zone (section 6, rule 5). The *in-service ratio* of a
   low-voltage terminal of a transformer of `G` is the in-service voltage
   of that winding over the in-service voltage of the high-voltage winding
   of the same transformer (port `hv` or `w1`), with the taps of section
   8.3. A three-winding transformer has one ratio for each of its
   low-voltage terminals. The ratios of all low-voltage terminals of all
   transformers of `G` are compared with the comparison of section 11.3,
   item 1.
   - All equal: the largest and the smallest of the ratios are equal by
     that comparison. (The comparison of two ratios does not carry over a
     chain: with three ratios, the first can equal the second and the
     second the third while the first and the third differ. Comparing the
     two ends is the same as comparing every pair, and it does not depend
     on file order.) Options 1b, 2b, 7b, 8b and 9b are `notAvailable`.
     Where the cell of the element (section 9.2) holds one of them,
     `parallel-flow-not-determined` (Warning) is raised on the element; its
     `related` nodes are the transformers of `G` in file order, and its
     text is given in section 1.3. Every other option of the cell is
     evaluated: the "a" and "c" options and Options 3, 4, 5a, 5b, 6, 10,
     11 and 12 need only the ratio, which is the same through each
     transformer. Where the ratios are equal by the comparison and not
     identical, the smallest of them is used: it gives the lowest voltage,
     and the difference is at most one part in a million (fixture
     `v04-parallel-gsu-ratios-equal-within-one-part-in-a-million`; the
     fixtures `v04-parallel-gsu-ratios-just-apart` and
     `v04-parallel-gsu-ratios-0-43-percent-apart` hold the other side of
     the comparison).
   - Not all equal. The element is `NotSupported`, reason `parallel-gsu`
     (sections 1.3 and 16.3); its `related` nodes are the transformers of
     `G` in file order. No voltage is referred through a ratio the tool
     had to pick. The reason is lifted by an override with `option` and
     `voltageKv` (section 16.3).
   - A ratio cannot be formed because an input of section 8.3 is not
     entered. Every option of the element is `missingInputs`, with a
     required missing input at the tap data of that transformer, and the
     element is `Incomplete` (section 6, rule 5). No option is examined
     and none lists a configuration: until the ratios are compared the
     tool does not know whether it evaluates the arrangement at all (the
     reason `parallel-gsu`), as with a "not supported" reason that stands
     (section 10.1, item 1). The ratio of a single GSU that cannot be
     formed is another case: only the options that read the ratio lack
     it, and each lists its configurations with `calculated = false`
     (section 10.1, item 2).

The way forward in both cases is given with the messages of section 1.3:
one equivalent transformer drawn by the user and recorded as an
assumption, or the voltage entered by an override. The check, by the
method below, with 903 MVA, 700 MW and `Q = 1.5 x 767.55` Mvar: two
identical GSUs of 12.14 % on 903 MVA are 12.14 % on 1806 MVA and give
0.9316 per unit (20.406 kV at the standard's ratio); the whole flow
through the impedance of one gives 0.9996 per unit (21.896 kV), which is
7.3 % too high and would make the current limit too low and the impedance
limit too large.

*Method* (closed form). With `S = P + jQ`, `V_hs = 0.85`, `A = S x conj(Z)`:

```
|V_ls|^2 = [ (2 Re A + V_hs^2) + sqrt( (2 Re A + V_hs^2)^2 - 4 |A|^2 ) ] / 2
```

This is the solution of `V_ls = V_hs + Z x conj(S / V_ls)` with the larger
voltage. `VoltageBasis.method` is `exactClosedForm` and
`VoltageBasis.iterations` is 0.

*The limiting load.* The equation has a solution while the value under the
square root is greater than zero. At zero the two solutions coincide: the
load is the largest the transformer can carry at that voltage. Beyond it
the value is negative and there is no solution. [Tool] A voltage is given
only when the value under the square root is greater than one part in a
million of `(2 Re A + V_hs^2)^2`. A value at or below that, zero and every
negative value included, gives no voltage: `voltage-solution-infeasible`,
the option is `notAvailable` (fixture
`m17-load-beyond-the-largest-load-of-the-gsu`). The Warning names the
flow that has no solution and is raised once for each such flow: two
configurations with different flows through the transformer give two,
and two options that ask for the same flow give one. The reason lies in the
arithmetic (section 9.4). The value under the square root is a
difference, and its computed value differs from the true one by less
than two parts in `10^15` of that square, whatever its own size. Next to
the limit two things follow. The sign of the computed value is decided
by its last binary places, and read by its sign alone a load just beyond
the limit could be given a voltage, and with it an option. And the root
of a small value keeps few digits: where the value is one part in
`10^12` of the square, the voltage is right to 3 parts in `10^10` only,
which is more than the one part in `10^12` below which section 10.2
calls two numbers equal, so that rounding could decide an option whose
limit is formed from that voltage. With one part in a million no load at
or beyond the limit is given a voltage, and a voltage that is given is
right to better than one part in `10^12` (3.3 parts in `10^13` at most,
against exact arithmetic on 60 000 loads just above the bound): rounding
decides nothing. What is withheld is the voltage of a load next to the
limit: within 5 parts in 10 million of it for Real Power through a
reactance, within a larger part where most of the load is Reactive Power
toward the system, which supports the voltage. For Reactive Power alone
toward the system the equation has a solution at every load, and no
voltage is given from about `7 x 10^5 / X` per unit on, a million times
the rating of the transformer and more, where no plant is.

The value under the square root is computed as
`V_hs^4 + 4 (Re A x V_hs^2 - (Im A)^2)`. This is the same value, with the
squares of `Re A` cancelled; formed as the difference of the two squares
it loses its sign where `|A|` is far above `V_hs^2`. A value of this
calculation that is not a finite number in double precision (a load beyond
about `10^150` per unit) gives no voltage either, with the same diagnostic
and the same outcome.

On the standard's Option 1b example (903 MVA, 0.85 pf, 700 MW, 12.14 %) the
closed form gives 0.999615 per unit. The iteration of the standard's own
example (start at 0.95 per unit, stop below 1 % change) ends after two
passes at 0.999610; the standard prints 0.9998 because it rounds
intermediate values. The difference of 4.4 parts in a million is a
numerical detail and no compliance decision; the register entry quotes the
two values. A hand value is entered as `elementOverride.voltageKv` (section
16.4). The engine never rounds intermediate values.

```
V_relay = |V_ls| x V_nom x N_gsu x (ratios of the other transformers between the relay and the GSU)
```

The impedance of the transformers between the relay and the GSU is
neglected [Tool: the voltage rise across them is ignored, which gives the
lower voltage].

### 8.6 Calculated voltage, three-winding GSU

Owner decision D4. Applies to the same options when the transformer of role
`gsu` on the path is a three-winding transformer and `G` (section 8.5)
holds that transformer alone; several transformers in `G` follow the rule
of section 8.5. Always the method below (`VoltageBasis.method` is
`threeWindingStar`).

1. Common power base `S_c = z12.baseMva`. Each pair impedance is converted:
   `Z_ij = (R_ij + jX_ij) x S_c / baseMva_ij` (section 8.4).
2. Star equivalent, complex:
   `Z_1 = (Z_12 + Z_13 - Z_23)/2`, `Z_2 = (Z_12 + Z_23 - Z_13)/2`,
   `Z_3 = (Z_13 + Z_23 - Z_12)/2`. A star impedance with a negative
   resistance or reactance is used as calculated: it is a property of the
   equivalent, not an error of the data.
3. `g` is the winding on the path to the grid. Its terminal is held at
   `V_g = 0.85` per unit of `V_nom` at its node, angle 0. The other two
   windings `a`, `b` carry `S_a`, `S_b`: the flows, as in section 8.5, of
   the in-service units of the calculation in the generator zone of that
   winding (zero when there is none).
4. Iteration: start `V_a = V_b = 0.95` at angle 0. Repeat
   `I_k = conj(S_k / V_k)` for `k = a, b`; `V_0 = V_g + Z_g (I_a + I_b)`;
   `V_k = V_0 + Z_k I_k`. The iteration has converged after the first pass
   in which, for both windings, the magnitude of the complex difference
   between the new and the previous voltage, `|V_k(new) - V_k(old)|`, is
   less than `1e-9` per unit (the difference of the two phasors, not the
   difference of their magnitudes: a voltage that still turns in angle has
   not converged). `VoltageBasis.iterations` is the number of passes made.
   No convergence in 200 passes: `voltage-solution-not-converged`, the
   option is `notAvailable`; the Warning is raised once for each flow
   without a result, as section 8.5 says for
   `voltage-solution-infeasible`. A pass that cannot be carried out, because a
   winding voltage is zero or a value is not a finite number in double
   precision, ends the iteration at that pass with the same diagnostic and
   the same outcome. Beyond the largest load the transformer can carry the
   equations have no solution and the iteration does not converge; toward
   that load it converges more and more slowly, and next to it 200 passes
   are not enough. As in section 8.5, no voltage is given at the limiting
   load or beyond it.
5. `V_relay = |V_k| x V_nom x N_k x (further ratios)` for the winding `k` on
   the path of the relay, `N_k` = in-service voltage of winding `k` over
   in-service voltage of winding `g`.
6. Repeated for every operating configuration.
7. [Std] Attachment 1: a multiple-winding transformer is "not directly
   addressed by the criteria in Table 1". [Tool: register entry
   `three-winding-star-equivalent`, which extends Table 1.] The entry is
   listed on every element that has a three-winding transformer of role
   `gsu` or `collector` on the path from its relay location node to the
   grid (section 5.5, further rule 4): the ratio of that transformer
   (section 8.2) or this model then enters the voltages of the element.
   The element is evaluated and receives its verdict, and its status
   carries the mark "extends Table 1" (`ElementResult.extendsTable1`,
   section 22.1); no review step follows. An element on the grid side of
   the transformer uses neither and does not carry the entry, and neither
   does an element at a three-winding UAT. An element of the application
   `uat` does not carry it either, whatever transformer is between it and
   the grid: Options 13a and 13b are rows of Table 1 whose limits use the
   UAT alone (section 9.4), and no voltage of the element comes through
   the GSU.

### 8.7 Simulated voltage and Reactive Power

Owner decision D7. Options 1c, 2c, 7c, 8c, 9c, 14b, 15b, 16b take the
Reactive Power `maxMvar` and the coincident voltage `coincidentKv` from a
`SimulationResult`. For a configuration `c` the first of these is used:

1. an entry of `ProtectionElement.simulations` whose `configurationId` is
   the id of `c` or of a combination that `c` also stands for (section 7,
   item 8); of several such entries the first in the list;
2. an entry of `ProtectionElement.simulations` with no `configurationId`:
   the user states by it that the result bounds every configuration.
   That statement is listed in the basis record as a selection made
   through an input (section 22.3);
3. Options 1c, 2c, 7c, 8c and 9c only: `fieldForcing` of one synchronous
   unit, when that unit is the only synchronous unit of `B` in service in
   `c` and no transformer lies between the relay and the unit, that is,
   the node of its port `t` is in the voltage level (section 3.1, item 6)
   of the relay location node.

[Tool] A unit-level result is used for one unit only. Unit-level results
are never added to one another: the sum of separate simulations is not a
simulation of the plant. With two or more synchronous units of `B` in
service in a configuration the result is entered on the element (rules 1
and 2); until then the option is `missingInputs`.

None: `missingInputs`; the missing input is at `simulations` of the
element, whichever of the three would have supplied the result, and
names the configuration. An entry that is found for a configuration is
complete when `maxMvar`, `coincidentKv`, `location`, `initialMw`,
`reference`, `date` and `case` are entered (D7: the provenance includes
the case and configuration simulated). A member that is not entered
makes the option `missingInputs`, and the missing input is at the member
itself (`simulations[n].maxMvar` of the element,
`component.fieldForcing.coincidentKv` of the unit), as for a member of a
UAT measurement (section 9.4): a value that is not entered is never
reported as a value that cannot be used. A complete entry is usable only
when: `location` is the place of the relay (below); `initialMw` is
at least the sum of `MW_c` (section 7, item 6) of the in-service
synchronous units behind in the configuration (for rule 3: of the unit
itself); `maxMvar` is above 0 where a synchronous unit behind is in
service in the configuration (below, the resources alone);
`configurationId`, when set, is the id of a combination that is
evaluated for the element: the id of one of its configurations or of a
combination that one of them also stands for
(`ConfigurationSummary.id`, `.alsoStandsFor`, section 7, item 16). An
entry that is not usable makes the option `invalidInputs` and raises
`simulation-not-usable`. [Tool] The guidelines name the
reported capability as the initial condition of the simulation; the tool
asks for the Real Power basis, which is the elected capability where one
is entered, or the Real Power the user entered for the configuration
(register entry `simulation-at-real-power-basis`). A simulation that
started from the lower Real Power the user entered for a configuration
(section 7, item 6) may be used for that configuration, and for no
configuration in which the units behind the element have a higher sum of
`MW_c` [owner, 2026-12-24; fixture
`m11-lower-real-power-in-the-1x1-states`, which holds both: the result
used for the 1x1, and the same result entered for the 2x1, where it makes
Option 15b `invalidInputs`]. An entry whose
`configurationId` names no generated combination, or one that is not
evaluated for the element (a state of it is de-selected, or it has no
unit behind the element in service), is not usable, and the message says
which of the two. Such an entry is used for no configuration, and it
makes every option of the element with a simulated voltage
`invalidInputs` while it stands, also where another entry supplies the
result of every configuration: an entry of the project that nothing can
use is not passed over in silence. Where it leaves a configuration
without a result, the option holds both the missing input at
`simulations` and this reason, and its state is `missingInputs` by the
order of section 10.1. The Warning of an entry that is found for a
configuration and cannot be used is at the entry (`simulations[n]` of
the element, `component.fieldForcing` of the unit) and says why; a value
of it outside its range raises `value-out-of-range` at its field
(section 19.3). Where a member is not entered and another shows that
the entry cannot be used, the option holds both, and its state is
`missingInputs` by the order of section 10.1. [Tool] The id of a combination is formed from the ids
of the units in service (section 7, item 8), and an entry is matched
through every combination a configuration stands for. A stored
`configurationId` therefore stays valid while the plant has that
combination and it is evaluated: neither the merging of equal
combinations nor the de-selection of another state that the same
configuration stands for makes the entry unusable. The interface stores
the id of the combination that was simulated, as the provenance of D7
asks, and offers every id of `ConfigurationSummary` for it.

*Place of the relay* (`Derivation.simulationLocation`). [Std] The simulated
voltage is the "simulated line voltage at the relay location", and "the
maximum Reactive Power flow and coincident voltage for both the high-side
of the GSU transformer and remote end of the line are determined by
simulation" (guidelines, example for Option 14b): the two places have
different values.

| Options, at a location of the class their application is derived for | Required `location` |
| --- | --- |
| 1c, 2c, 7c, 8c, 9c (class `generatorSide`) | `generatorBus` |
| 14b, 15b, 16b (class `interconnection`) | `gsuHighSide` when the high-voltage terminal of a GSU is reached from the cut without passing through a line (below); `remoteEndOfLine` otherwise [Tool] |

[Tool] `Derivation.simulationLocation` follows the class of the location
and not the options of the cell: `generatorBus` for every element of class
`generatorSide`, `gsuHighSide` or `remoteEndOfLine` for every element of
class `interconnection`, also where the application has no option with a
simulated voltage (`interconnectionAsync`, `asyncGenerator`, `gsuAsync`).
It is empty for every other class and for an element without a *behind*
(section 8.1; section 16.4, rule 8). Where an override selects an
application of the other side (section 16.4), the required `location` of
every option of its cell is still that of the class of the location: the
voltage and the Reactive Power of the criterion are those at the relay,
so a generator-side option named for a relay on the high side of the GSU
or on a line takes a result of that place, and a result taken at the
generator bus, `fieldForcing` of a unit included, is not used for it
(rule 3 asks for the unit in the voltage level of the relay).

*Reached without passing through a line.* The test is made on *behind*
(section 5.3), the cut in place, with the branch of every `line` removed.
The start nodes are the nodes of `T` that lie in *behind*: in the outcome
`split` the unit-side nodes, and for an element on one of several export
paths the nodes of `T` that hold no `grid` symbol. The high-voltage
terminal of a GSU is reached when a node connected to a start node in
what remains holds port `hv` or `w1` of a transformer of role `gsu`. No
start node, or no such terminal: `remoteEndOfLine`. This is one search on
*behind*; no rule reads what lies along the way.

A result taken at another place is neither converted nor used. On the
standard's Option 14b example (700 MW, 440.7 Mvar and 351.9 kV simulated
at the high side of the GSU, CT 2000/5, VT 2000:1) the limit is 26.04 ohm
secondary. For a comparison of the two places: with the same Reactive
Power and a voltage of `0.85 x 345 kV` at the remote end of the line, the
value there before field-forcing, the limit is 18.08 ohm. Using the
high-side voltage for the remote-end relay could allow a reach up to 44 %
longer. (During field-forcing the simulated voltage at the remote end is
higher than 0.85 per unit and the Reactive Power there is lower by what
the line takes up; fixture `scope-a-single-unit` enters such a pair.)

*Without a place.* Where the reason `parallel-paths` is lifted by an
override that is not self-contained (section 8.1), the element has no
*behind*, and the place of a simulation cannot be checked. No simulation
result of the element or of a unit is used. Options 1c, 2c, 7c, 8c, 9c,
14b, 15b and 16b are then evaluated from an entered criterion and an
entered voltage only (`elementOverride.load` and
`elementOverride.voltageKv`, section 9.4); without them the option is
`missingInputs` and the missing inputs name those two fields.

The simulated Reactive Power replaces the 150 % or 120 % term. The Real
Power is still `sum(MW_c)` and the margin is still 115 %.

*A hybrid application with the resources alone in service.* In a
configuration with no synchronous unit of `B` in service the criterion is
the asynchronous part alone (section 9.4), at the simulated voltage of the
entry that rules 1 and 2 give for that configuration. The `maxMvar` of
that entry is not added: it is the Reactive Power of synchronous units,
and none is in service [owner, 2026-12-24]. Its `initialMw` is checked
against a sum of 0 MW. Without an entry for that configuration the option
is `missingInputs`, as in every other configuration; rule 3 gives none,
because no synchronous unit is in service. [Tool] A result simulated
with the resources alone in service holds 0 in `maxMvar` and 0 in
`initialMw`: no synchronous unit ran in it, and the entry says so. The
two fields of an entry of `simulations` therefore accept 0 (section 19.3,
item 11); those of `fieldForcing`, the result of one synchronous unit, do
not. An entry whose `maxMvar` is 0 is used for no configuration with a
synchronous unit behind in service: a Reactive Power of 0 would lower
the criterion there, so the entry is not usable for it
(`simulation-not-usable`). Fixture
`m16-hybrid-pairs-with-a-simulated-option` calculates the six pairs with
a simulated option (7c+10, 8c+11, 9c+12, 14b+17, 15b+18, 16b+19) for a
configuration with both types in service, one with the synchronous unit
alone and one with the resources alone, whose entry holds 0 Mvar and
0 MW.

### 8.8 Voltage of every option

| Options | Voltage at the relay location |
| --- | --- |
| 1a, 2a, 7a, 8a, 9a | `0.95 x V_nom x ratio chain` |
| 1b, 2b, 7b, 8b, 9b | calculated from 0.85 per unit at the GSU high-voltage terminals (8.5, 8.6) |
| 1c, 2c, 7c, 8c, 9c | simulated (8.7) |
| 3, 4, 5a, 5b, 6, 10, 11, 12 | `1.0 x V_nom x ratio chain` |
| 13a | `1.0 x` rated voltage of the UAT high-voltage winding (`hvKv`, `w1.ratedKv`), no tap |
| 13b | none: the limit is a measured current |
| 14a, 15a, 16a | `0.85 x` nominal voltage at the relay location |
| 14b, 15b, 16b | simulated (8.7) |
| 17, 18, 19 | `1.0 x` nominal voltage at the relay location |

*Entered by the user.* `elementOverride.voltageKv` takes the place of
the voltage of the option that the override names (section 16.4). It is
the `V` of section 9.4 in kV line-to-line, the same in every
configuration; no per-unit factor, ratio or tap is applied to it. It is
not accepted with Options 5b and 13b (`override-invalid`). Where an
application was selected by an override and the tool cannot derive the
voltage of an option (for example a generator-side option with no
transformer of role `gsu` on the path to the grid), the option is
`missingInputs` with a missing input at `elementOverride.voltageKv`.
Where the override names an option and enters the voltage, the field is
entered, and it is the voltage of the named option only: another option
of the cell whose voltage the tool cannot derive is not asked for the
field again. It lists no missing input there and gives the reason in
words instead; with nothing else lacking its state is `notAvailable`
(section 10.1, item 1). This covers the option with a calculated voltage
as well: an arrangement without a transformer of role `gsu` to calculate
from is the arrangement and no input that cannot be used, so the option
lacks what the basis of its voltage lacks and is never `invalidInputs`
for the want of the transformer (test
`an_entered_voltage_is_not_asked_for_again`).

## 9. Option mapping

### 9.1 Element types

| Element as entered | Reported as |
| --- | --- |
| `distance` | 21 |
| `overcurrent`, `instantaneous50` (instantaneous or definite-time), non-directional | 50 |
| `overcurrent`, `time51` (inverse-time), non-directional | 51 |
| `overcurrent`, `instantaneous50`, directional | 67 (instantaneous) |
| `overcurrent`, `time51`, directional | 67 (time) |
| `voltageRestrained` | 51V-R |
| `voltageControlled` | 51V-C |
| `overcurrent`, `tripUnitLongTime` / `ShortTime` / `Instantaneous` | L, S, I |

Trip unit kinds are valid only on a trip unit, and a trip unit carries only
those (`element-kind-invalid-for-device`).

*Kind and curve* [Tool]. The kind of an overcurrent element says whether
its operating time depends on the current, and so does the family of its
curve. The two are one fact and must agree:

| Kind | `curve` |
| --- | --- |
| `instantaneous50` | absent (no intentional delay), or family `definiteTime`: `definiteTimeS` is the delay, 0 for none |
| `time51` | absent (the pickup comparisons need no curve), or any family other than `definiteTime` |
| trip unit kinds | any family |

Any other combination raises `overcurrent-kind-contradicts-curve` (Error)
at `function.kind`; the element is `Incomplete`, code `model-error`. A
definite-time overcurrent element is therefore entered in exactly one way,
as a 50 (67 instantaneous when directional) with its delay. The kind does
not change the cell of section 9.2, where 50 and 51 share a column. It
decides which exclusions the element can claim (section 15) and, at the
interconnection, whether the register entry `row-of-nearest-relay-type` is
listed (section 9.2); neither can be obtained by entering the element as
a 51 with a definite-time curve.

Direction, before any option is looked up. The class is that of the
location (section 5.5), or, for an element evaluated without a split by an
override, that of the selected application (section 8.1):

| Direction | Class | Outcome |
| --- | --- | --- |
| `towardGeneration`, element other than 21 | `generatorSide`, `interconnection` | `NotApplicable`, `directional-toward-generation` |
| `towardGeneration`, 21 | `generatorSide`, `interconnection` | the characteristic is examined reversed (section 12.1): `NotApplicable`, `directional-toward-generation`, only when it cannot operate for exported load; otherwise evaluated |
| `towardGeneration`, `towardTransmission` | `uat` | `NotApplicable`, `directional-away-from-uat` |
| `nonDirectional`, `towardAuxiliaryLoad` | `uat` | evaluated |
| `towardAuxiliaryLoad` | `generatorSide`, `interconnection` | `direction-invalid-for-location`, `Incomplete` |
| `nonDirectional`, `towardTransmission` | `generatorSide`, `interconnection` | evaluated (a 21 without a stated direction: in both orientations, section 12.1) |

[Tool] An element other than a 21 that this table takes out of the study
lists the register entry `outside-table-1-by-direction`. A 21 lists the
register entry `distance-orientation-tested`.

### 9.2 Options for every application and element type

Two tables decide the options of an element. Both are data of the
catalogue (`catalog().families` and `catalog().derivedCells`), so that the
interface limits the option list of an override from the same tables the
engine checks. One test holds them: every option of Table 1 is in exactly
one family, every derived cell lies inside the family of its relay types,
and the catalogue equals the two tables below.

A `FamilyInfo` holds `id` (`impedance` or `current`, `OptionFamily`),
`elementTypes` (the element types of the family, as `FunctionCode`),
`options` (the ids of the options an override may name for every element
type of the family, in the order of Table 1) and `restrictedOptions`: each
an `option` with the `elementTypes` it is open to (Options 3 and 6, open to
a 51V-C). A `DerivedCell` holds `application`, `elementTypes` (the relay
types of its column; the column of the 67 holds both of its types) and
`options`, the options of the cell in the order of Table 1, a hybrid option
in the form of note 2. An empty list is the cell "none". The catalogue
holds the 36 cells row by row.

*Families by measured quantity.* [Tool] The boundary of what the user
may select for an element is the measured quantity (section 1.1, principle
5): an impedance criterion for a distance element, a current criterion for
an overcurrent element.

| Family | Element types (section 9.1) | Options an override may name |
| --- | --- | --- |
| `impedance` | 21 | 1a, 1b, 1c, 4, 7a, 7b, 7c, 10, 14a, 14b, 17 |
| `current` | 50, 51, 67, 51V-R, 51V-C, L, S, I | 2a, 2b, 2c, 5a, 5b, 8a, 8b, 8c, 9a, 9b, 9c, 11, 12, 13a, 13b, 15a, 15b, 16a, 16b, 18, 19; Options 3 and 6 for a 51V-C only (they test its control voltage) |

*Derived cells.* Without an override the tool evaluates the cell of the
application (section 6) and the relay type. An option number is a row of
Table 1.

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

Notes:

1. "none": Table 1 has no criterion for this relay type at this location
   and the tool derives none (a 21 or a 51V-C at a UAT, a 51V-C at the
   interconnection). Nothing is calculated and the element has no options.
   It is `NotSupported`, reason `no-table1-criterion` (sections 1.3 and
   16.3), until an override names the application and the option to use,
   or records an own evaluation (section 16.4).
2. A hybrid option is named by the synchronous option, a plus sign and the
   asynchronous option (`7a+10`). `elementOverride.option` names the
   synchronous option.
3. *The options of an application* are all the options of its row,
   whatever the column: Options 1a to 3 for `syncGenerator`, Options 13a
   and 13b for `uat`. An override may elect any of them that lies in the
   family of the element (section 10.3).
4. The column of the 67 holds the instantaneous and the time element. The
   trip unit elements L, S and I use the column of 50 and 51 [Tool:
   Attachment 1 states that the relay type column also covers trip unit
   designations; no row names them].
5. A 51V-C under `gsuHybrid`: Options 3 and 6 give the same limit.
6. A 51V-R under a current option: the compliance choice
   `restrained-overcurrent-voltage` selects the comparison that decides
   (section 13.1).
7. Option 5b is in the cell of `asyncGenerator` and in no other (section
   6, rule 1). An override that selects that application with its reason
   opens it on any relay with asynchronous resources behind it, the relay
   that carries the whole plant included (section 16.4).

*Rows written for another relay type* [Tool: register entry
`row-of-nearest-relay-type`, which extends Table 1]. Where the row used
does not name the relay type of the element, the option is calculated by
the formula of the row, because the measured quantity is the same, and it
receives a verdict. The register entry is listed on the element, and the
status of the element carries the mark "extends Table 1"
(`ElementResult.extendsTable1`, section 22.1). No review step follows. The
cases:

| Relay type | Application of the cell | Options |
| --- | --- | --- |
| 67 | `syncGenerator`, `asyncGenerator`. Derived only where `B` is smaller than `Z` (section 6, rule 2 and row 10). | 2a 2b 2c; 5a 5b |
| 67 | `uat` | 13a 13b |
| 51V-R | `gsuSync`, `gsuAsync`, `gsuHybrid` | 8a 8b 8c; 11; their pairs |
| 51V-R | `uat` | 13a 13b |
| 51V-R | `interconnectionSync`, `interconnectionAsync`, `interconnectionHybrid` | 15a 15b; 18; their pairs |
| 51V-C | `gsuSync`, `gsuAsync`, `gsuHybrid` | 3; 6 |
| L, S, I | `interconnectionSync`, `interconnectionAsync`, `interconnectionHybrid` | 15a 15b; 18; their pairs |
| 50 and 67 instantaneous: an element of kind `instantaneous50`, with or without a definite time delay (section 9.1) | `interconnectionSync`, `interconnectionAsync`, `interconnectionHybrid` | 15a 15b, 16a 16b; 18, 19; their pairs |

The entry follows the cell that is evaluated, also where the application
was selected by an override. An option elected outside the cell is
documented by the override itself (section 16.4).

Last row of the table. [Std] Options 15, 16, 18 and 19 name the
instantaneous element only as the supervisory element of a current-based
communication-assisted scheme that can trip for loss of communications,
while the application guidelines state that the "instantaneous overcurrent
elements are subject to the same loadability issues as the time
overcurrent elements referenced in this standard". [Tool] The tool does
not know the scheme an element belongs to: every element of kind 50 at
the interconnection is evaluated under the row. A supervisory element of a
scheme that cannot trip for loss of communications is taken out by the
user's statement, an override of kind `notSubject` with
`statementType = schemeCannotTripOnLossOfComms` (section 16.4). Fixture
`v24-kind-and-curve-at-the-interconnection`.

### 9.3 Scheme roles at the interconnection

Removed; see sections 9.2 and 16.4 (`schemeCannotTripOnLossOfComms`). The
number is kept for references.

### 9.4 Load and limit of every option

Per configuration, over *the units of the criterion*: the units in effect
(section 16.4) that are in service. The units in effect are the units of
`B` (section 5.4, item 4) or, where `elementOverride.unitsBehind` is
entered, the units it names. They take the place of `B` here and wherever
section 5.6 (item 3) and sections 7 (item 17), 8.7, 14 and 15 speak of the
units behind the element (rule 1 under "Entered by the user", below).

Synchronous part:

```
P_s = sum(MW_c)            MW_c = MW_b unless the user entered a Real Power for the unit in the configuration (7, item 6)
Q_s = q x sum(MW_n)        q = 1.50 for Options 1, 2, 7, 8, 9 (a and b); 1.20 for Options 14a, 15a, 16a
Q_s = simulated maxMvar    for the simulation options (8.7)
```

Asynchronous part (reactive devices by section 5.6):

```
P_a = sum(MVA_b x pf)
Q_a = sum(MVA_b x sin(acos(pf))) + sum(ratedMvar of reactive devices)
```

Criterion apparent power, margins included:

| Generation in service behind | `S_c` |
| --- | --- |
| synchronous | `1.15 x (P_s + jQ_s)` |
| asynchronous | `1.30 x (P_a + jQ_a)` |
| both (hybrid rule) | `1.15 x (P_s + jQ_s) + 1.30 x (P_a + jQ_a)` |

The third row is *the vector sum*: the two complex powers are added, each
with its own margin [Std: Attachment 1, hybrid rule]. The same sum is used
away from the GSU, with the register entry `hybrid-sum-away-from-gsu`
(section 6, rule 3), and for synchronous units with reactive devices
under the option `addAt130Percent` of the compliance choice
`reactive-devices-with-synchronous` (section 5.6): the devices are then
an asynchronous part with `P_a = 0` and `Q_a = sum(ratedMvar)`.

[Std] In a hybrid application the voltage is that of the synchronous option
of the pair. [Tool] It is used in every configuration of a hybrid
application, including one with only asynchronous units in service
[owner, 2026-12-24]. The criterion of that configuration is the second
row of the table: the asynchronous part alone, also where the voltage is
simulated (section 8.7).

Limits, with `V` the voltage of the option in kV (section 8.8) and `S_c` in
MVA [Ex: balanced three-phase quantities, line-to-line voltages and
three-phase powers, as in the example calculations;
register entry `limit-from-criterion-and-voltage`]:

| Element | Limit | Requirement |
| --- | --- | --- |
| 21 | `Z_lim = V^2 / conj(S_c)` primary ohms; magnitude `V^2/|S_c|`, angle `theta = atan2(Q_c, P_c)` | section 12 |
| 50, 51, 67, 51V-R, L, S, I | `I_lim = 1000 x |S_c| / (sqrt(3) x V)` primary amperes | pickup greater than `I_lim` |
| 51V-C (Options 3, 6) | `V_lim = 0.75 x V` with `V = 1.0 x V_nom x ratio chain` | control voltage less than `V_lim` |
| Option 13a | `I_lim = 1.50 x sum over the UATs of the element of 1000 x maxMva / (sqrt(3) x rated kV of the high-voltage winding)` | pickup greater than `I_lim` |
| Option 13b | `I_lim = 1.50 x sum over the UATs of the element of uatMeasurement.currentA` | pickup greater than `I_lim` |
| Option 5b | section 14 | no infringement |

*Entered by the user* (override of kind `calculation`, section 16.4).
Each quantity of a limit is the value of the override when it is entered,
otherwise the value the tool derives, otherwise a missing input that names
the field of the override.

1. `unitsBehind`. The units it names are the units of the criterion: those
   of them that are in service in a configuration enter `P_s`, `Q_s`, `P_a`
   and `Q_a`. The reactive devices are still those of the part behind
   (section 5.6); an element without a *behind* (section 8.1) has none.
2. `load`. `S_c = criterionMw + j criterionMvar` in MVA, for the option the
   override names, the same in every configuration. No factor of Table 1
   is applied to it: the user enters the criterion with the 115 %,
   130 % or 150 % of the row included. Both components are needed; one
   that is not entered is a missing input at
   `elementOverride.load.criterionMw` or
   `elementOverride.load.criterionMvar` and is never read as 0. Every
   `CalcStep` that uses the entered criterion reads "S_c as entered by the
   user, margin of Table 1 included", and the option is marked
   `OptionResult.enteredCriterion = true` and labelled "criterion entered
   by the user (formula of Option 1a)", not "Option 1a". `load` is not
   accepted with Options 3, 5b, 6 and 13b, whose limits use no `S_c`, and
   it excludes `unitsBehind` (`override-invalid`, section 16.4).
3. `voltageKv`. It is the `V` of the table above (section 8.8); for
   Options 3 and 6, `V_lim = 0.75 x voltageKv`.
4. Option 13a with `load`. `I_lim = 1000 x |S_c| / (sqrt(3) x V)`; the
   150 % is part of the entered criterion. `V` is `voltageKv` when it is
   entered, otherwise the rated voltage of the high-voltage winding of
   the UATs of the element (section 8.8). Where the element has no UAT of
   its own, or its UATs differ in that rated voltage, `V` is a missing
   input at `elementOverride.voltageKv`.
5. With `load` entered and a voltage that does not depend on the units in
   service, the limit does not depend on the configuration and the option
   is evaluated once, like Options 13a and 13b (section 7, items 12 and
   17). The comparison of an entered value with the tool's own
   (`override-less-restrictive`) is given in section 16.4.

[Tool] *A unit of the other type.* An option whose row of Table 1 is
written for one type of generation is not calculated with a unit of the
other type in service among the units of the criterion: the tool has no
factor for that unit in the row. The option is `invalidInputs`, and the
reason names the units. Only an override brings this about: an option
elected outside the cell, or `unitsBehind` with units of a type the
application does not have. The reactive devices under `addAt130Percent`
are no such unit (table above).

[Tool] *The values of a row.* The per-unit voltage, the margin and the
Reactive Power factor of an option are read from its row of Table 1 in
the catalogue (`catalog().options`). A row that holds none where the
calculation needs one is not calculated, and the option is
`invalidInputs`: no voltage of 1.0 per unit, no margin of 100 % and no
Reactive Power of 0 stands in for a value of the table. The 130 % of the
reactive devices under `addAt130Percent` is the one factor that is not
read from the row of the option, because the row is a synchronous one
(section 5.6).

[Tool] *The steps shown.* The steps of an option (`CalcStep`, section
17.1) give every sum that enters the limit, so that the limit can be
followed by hand: `MW_n`, the sum of the nameplate Real Power of the
synchronous units in service, before `Q_s`; `P_s`, `Q_s` and `S_s`;
`P_a`, `Q_a` and `S_a`; `S_c`; for a calculated voltage the flow
`S_flow` and the voltage `V_ls` (sections 8.5 and 8.6); `V`; then
`Z_lim`, `I_lim` or `V_lim`. Option 13a shows the rated current `I_r` of
the winding before `I_lim`. A step that is the same for two options of
an element is formed by the same function and printed alike.

The substitution of a step holds every number that enters it, each in
the form of section 17.4, so that the printed numbers give the printed
result to within the rounding of the last decimal shown (the result is
formed from the values, not from their texts):

- `V`: every ratio of the chain as its two voltages in service
  (`(22.000 kV / 346.500 kV)`), not as one number without unit, whose
  four decimals do not give the voltage back;
- `V_ls`: the flow, the power base, the impedance `Z = R + j X` in per
  unit on that base and the voltage held at the high-voltage terminals;
  for a three-winding GSU the three impedances of the star equivalent on
  the common base, the flow of each low-voltage winding, the voltage
  held at the grid-side winding and the number of passes made;
- `S_c`: each part with its margin as a number
  (`1.15 x (700.00 MW + j 1151.32 Mvar) + 1.3 x (...)`);
- `MW_n`: the rating and the rated power factor of each unit;
- `I_lim` of Options 13a and 13b and `V_lim`: the factor in the formula
  is the one the result was formed with.

*The UATs of the element* (section 5.4, item 6). Options 13a and 13b are
formed over them and over nothing else.

- An element without one has no limit of the tool's own under Option 13:
  the application `uat` selected by an override where the part behind
  holds no high-voltage terminal of a UAT, or where the element has no
  *behind*. Option 13a is then `missingInputs`, with missing inputs at
  `elementOverride.load` and `elementOverride.voltageKv`, and Option 13b
  is `notAvailable`. A sum over no transformer is never read as a limit of
  0 A.
- A feeder that supplies more than the UAT (section 6, rule 4) is
  `NotSupported`, reason `shared-uat-feeder`. No limit is formed over the
  other transformers on it. The reason is lifted by an override with
  Option 13a and `load`, or with Option 13b where every UAT of the element
  has a usable measurement (below) and the reason of the override states
  that the current was measured at the CTs of the element (section 16.3).

Option 13b is available only when every UAT of the element has

1. a measurement with `currentA`, `generatorMw`, `reference` and `date`, and
   at least one generating unit in `associatedUnits`; otherwise
   `missingInputs` (an empty `associatedUnits` is a missing input of kind
   `value` at `component.associatedUnits` of the transformer, needed by
   Option 13b only and therefore not required for a verdict). `expects`
   reads: "The generating units whose auxiliaries this transformer
   supplies. Option 13b uses the measured current only when these units
   ran at their Real Power basis when it was measured. Without a unit
   named here Option 13b is not calculated and Option 13a decides.";
2. `generatorMw >= sum(MW_b of the associated synchronous units) +
   sum(MVA_b x pf of the associated asynchronous resources)`; otherwise
   `invalidInputs` with `measurement-not-usable`.

`associatedUnits` names the generating units whose auxiliaries the UAT
supplies, and `generatorMw` is the sum of their gross MW when the current
was measured. The association is entered and never derived from the
diagram: a UAT may be connected at the generator bus or at the high-voltage
bus [Std: guidelines for Option 13], and the units found at the voltage
level of its terminals are then none, one or several. An id that is not a
generating unit, or that is named twice, raises `associated-unit-invalid`
(Error on the transformer, scope rule 2 of section 18: Option 13b is
`invalidInputs` and the element is not made `Incomplete` by it). Option 13a
needs no association. The auxiliary transformer of a synchronous
condenser that the user entered with the role `uat` (section 4.2) has no
generating unit of its own: a condenser is a reactive device (section
4.1, item 6) and cannot be named. `associatedUnits` then stays empty,
Option 13b is `missingInputs` and Option 13a decides; a measurement that
is entered is kept and not used [confirmed by the owner on 2026-12-28].
No other kind of association is introduced (fixture
`m15-auxiliary-transformer-of-a-synchronous-condenser`). `ElementResult.uats` reports, for every UAT of the
element, the rating, the measurement, the associated units, their Real
Power basis and whether the measurement is usable.

[Std] Table 1, Option 13b: 150 % of the UAT measured current at the
generator maximum gross MW capability reported to the Transmission Planner.
[Tool] The comparison uses the Real Power basis of section 4.1 (`electedMw`
when it is entered, which is never below the reported value), so a
measurement taken at the reported capability of a unit with a higher elected
value is not accepted. For an asynchronous resource the basis is
`MVA_b x pf`.

Numerical policy: IEEE 754 double precision from inputs to limits; exact
`sqrt(3)`; angles by `atan2`; nothing is rounded before the comparison.
The sine of the angle of a power factor, written `sin(acos(pf))` in the
formulas, is formed as `sqrt(1 - pf^2)`: it is the same number, and the
square root needs no function of a library.
The four operations and the square root are those of IEEE 754, which every
platform rounds in the same way. The remainder of a division and the
rounding down to a whole number are exact operations of IEEE 754: they
round nothing, so no platform can differ in them. The engine uses them
to bring an angle into its range and to count the steps of an outline.
Every other function (logarithm,
exponential, sine, cosine, arctangent, hypotenuse) is taken from the crate
`libm` at the version pinned in `Cargo.lock`, through the one module
`calc/math.rs` of the engine. Nothing is taken from the mathematics library
of the platform, whose last binary place differs from one platform to
another: the test `no_function_of_the_platform_library_is_called` reads the
source files of the engine and fails when such a call is found. A decimal
number of a project file is read as the double nearest to it (`serde_json`
with its feature `float_roundtrip`), so that a number the tool has written
is read back unchanged.
Double precision leaves an error in the last binary place of a value.
Section 10.2 says when a setting and its limit are equal, section 8.5 when
the voltage equation has no solution, and section 11.3, item 1, when two
ratios are equal, so that this error never decides an option. A voltage
that section 8.5 gives is right to better than the one part in `10^12`
of section 10.2.
Section 12.2 says how the questions of the geometry of a distance
characteristic are decided that double precision cannot answer: a ray at
a corner of a polygon, a ray at a tangent of a circle, a polygon without
area, a reach far smaller than the shape it is cut from or on an edge of
a polygon that the ray meets at a small angle, a ray of a characteristic
turned by a delta CT conversion at an angle limit of its load region.
Each is decided to the side on which the element operates or the input
is refused. The angle of the ray on a reversed or turned characteristic
is not rounded (section 12.2).

## 10. Option availability and verdict

### 10.1 Availability

Every option of the element's cell in section 9.2 is always reported, and
with them an option that an override elects outside the cell (section
10.3). Each has one of four states:

| `availability` | Meaning |
| --- | --- |
| `available` | Calculated in every configuration evaluated. |
| `missingInputs` | At least one input is not entered or one connection is not drawn. `missing` lists each with its field path: a field of the model or, where an override must supply the value, the field of the override (`elementOverride.unitsBehind`, `elementOverride.load`, `elementOverride.voltageKv`; sections 8.8 and 9.4). Every option of an element that is evaluated per configuration is in this state when its relevant groups give more than 256 combinations (section 7, item 9: the missing input is at `operatingConfigurations`), and when an in-service ratio of a GSU transformer of its zone cannot be formed (section 8.5). |
| `invalidInputs` | The inputs are entered but cannot be used (value out of range, simulation or measurement not usable, a value formed from entries in range that cannot be represented: section 19.3, item 11). `availabilityReason` says which. |
| `notAvailable` | The option cannot be carried out for this arrangement: no solution of the voltage equations (sections 8.5 and 8.6); a calculated voltage where several GSU transformers serve the generator zone (`parallel-flow-not-determined`, section 8.5); Option 13b on an element without a UAT of its own (section 9.4); Option 5b in a configuration in which no asynchronous resource behind the element is in service (section 14.4). Every option of an element is in this state, and none is calculated, while the element has a "not supported" reason that is not lifted (section 16.3): the tool shows no number for an arrangement it does not support. `availabilityReason` says which case applies. |

An option is `available` only when it could be calculated for every
configuration; a configuration that cannot be calculated is listed with
`calculated = false`.

[Tool] *Which state, and what is shown with it.*

1. Where an option lacks more than one thing, over all its
   configurations, its state is the first of these that applies:
   `notAvailable` for a "not supported" reason of the element that is not
   lifted, which stands alone because nothing else is then examined;
   `missingInputs` where an input is not entered; `invalidInputs` where an
   input is entered and cannot be used; `notAvailable` otherwise.
   `availabilityReason` gives every reason and `missing` every missing
   input, whatever the state: an input to correct is never hidden behind
   an input to enter.
2. An option that is not `available` shows no number of its own
   (`voltage`, `load`, `steps`, `limit` of the `OptionResult`). A
   configuration that could be calculated keeps its numbers and is listed
   with `calculated = true`; one that could not is listed with
   `calculated = false`, without numbers and with the reason in `note`.
   `inServiceBehind` is filled for every configuration that is listed,
   also one that is not calculated. An option that is not examined lists
   no configuration: every option of an element with a "not supported"
   reason that stands, and every option of an element with several GSU
   transformers in its zone of which a ratio cannot be formed (section
   8.5); the reason and the missing input are on the option itself.
3. For an option that is evaluated for the configurations, the numbers
   stand in `configurations`, one outcome for each, and the numbers of the
   `OptionResult` itself are those of the governing configuration (section
   7, item 10). An option that is evaluated once (section 7, items 12 and 17)
   lists no configuration and holds its numbers itself.
4. A "not supported" reason that an override lifts by naming an option and
   supplying what was left open for it (section 16.3, rule 4) is lifted
   for that option. The other options of the element stay `notAvailable`,
   with the reason that the override supplies the value for the named
   option only: the tool has no value of its own for them. A
   self-contained override names its option in the same way, also where
   the arrangement is one the tool evaluates: nothing of the topology is
   used (section 16.4), so the other options of the element are
   `notAvailable` with the reason that the override enters every value
   of the limit for the named option only. None of them lists a missing
   input: a field of the override that is entered for the named option
   is not asked for again.
5. No configuration is formed for an element whose derivation ended in
   an Error (section 7, item 2 or 8). Its options that are evaluated for
   the configurations are then `invalidInputs`, and the reason names the
   code of that Error; the Error itself decides the status (section 16.1).
   Where the relevant groups give more than 256 combinations the options
   are `missingInputs` (table above). Where no unit is in effect, an
   option that takes its generation from the units is `missingInputs` at
   `elementOverride.unitsBehind`, and one that needs a voltage of a
   configuration at `elementOverride.voltageKv` (section 7, item 17).
6. The options of an element are calculated also where an Error concerns
   the element (section 18, scope rule 1) or its override is invalid. The
   status of the element is decided by section 16.1; the limits that could
   be formed are shown beside it and are no verdict.

### 10.2 Comparison and margin

[Std] Table 1 says "shall be set less than" for impedance and voltage
settings and "greater than" for overcurrent settings. The comparisons are
strict: a setting equal to its limit does not pass. They are made in primary
quantities, the setting converted through the installed instrument
transformers (section 11). [Tool] The setting is compared as set: no
tolerance of the relay is applied outside Option 5b (section 14.2;
register entry `setting-compared-as-set`). The comparison is made on the
reach, the pickup or the control voltage whatever the time delay of the
element: the operating time is read by Option 5b and by the checks of
Exclusions 6 and 7 alone (register entry `time-delay-not-credited`).

| Element | Passes when | `marginPercent` |
| --- | --- | --- |
| 21 | `rho_max < |Z_lim|` (section 12) | `100 x (|Z_lim| - rho_max) / |Z_lim|` |
| overcurrent; a 51V-C compared by its pickup under a current option (section 13.2); 51V-R when the comparison at full restraint voltage decides | `I_pickup > I_lim` | `100 x (I_pickup - I_lim) / I_lim` |
| 51V-R when the comparison at the option's voltage decides (section 13.1) | `I_eff > I_lim` | `100 x (I_eff - I_lim) / I_lim` |
| 51V-C under Options 3 and 6 | `V_set < V_lim` | `100 x (V_lim - V_set) / V_lim` |
| Option 5b | clearance greater than 0 (section 14.4) | the clearance |

The margin is always that of the comparison that decides the option: it is
positive exactly when the option is met, zero or negative when it is not.
A 51V-R under the option `atCalculatedVoltage` of the compliance choice
`restrained-overcurrent-voltage` (section 13.1) is decided by its
effective pickup and its margin is calculated with the effective pickup;
the margin of the pickup setting is reported beside it
(`RestraintOutcome.marginAtFullVoltage`) and is never the margin of the
option. Example: pickup 45 000 A, `I_lim` = 42 991 A, `v = m = 0.90`:
`I_eff` = 40 500 A, not met, margin -5.8 %; the pickup setting alone would
give +4.7 %. The margin of an option is the smallest of its margins over
the configurations; `marginPercent` is a `Quantity` printed with its sign
(section 17.4).

*A setting equal to its limit.* [Tool] The values are calculated in double
precision (section 9.4), in which a setting that equals its limit can come
out one binary place above or below it, depending on the order of the
operations. That difference decides nothing. A margin whose magnitude is
smaller than `1e-10` %, that is a difference of less than one part in
`10^12` of the limit, is 0: the setting equals its limit and the option is
not met. This holds for every row of the table above, the clearance of
Option 5b included, and for the search of `Limit.inSettingUnit` below. No
other tolerance is applied, and nothing is rounded for it. Example: a
51V-C with a control voltage of 86.25 V at the relay, through a VT of
14 400/120 V, on a generator bus of 13.8 kV. `V_set` = 86.25 V x 120 =
10.35 kV and `V_lim` = 0.75 x 13.8 kV = 10.35 kV. Option 3 is not met, the
margin is 0.0 %, and the bound on the setting is 86.24 V. In double
precision `0.75 x 13.8` is 10.350000000000001, and without this rule the
setting would pass by floating-point noise (fixture
`m12-setting-equal-to-its-limit`).

*Equality in the other comparisons.* [Tool] Sections 13 to 15 compare
calculated values in more places than the table above. The same rule
decides each of them: two values that differ by less than one part in
`10^12` are equal, and at equality the comparison is read as it is
written (`<=`, `>`, `>=`). The table says what that gives. Its last row
has no wording of the standard behind it and is decided against the
claim: a boundary counts on the unfavourable side.

| Comparison | At equality |
| --- | --- |
| a current with the pickup: `M <= 1` (section 14.1), `I <= I_low` (section 14.2) | the element does not operate at that current |
| `t_low(I) > tau` in the bound `I_op(tau)` (section 14.4) | not greater: the element can operate within `tau` at that current |
| a multiple with the last point of a `custom` curve, `M >` the last multiple (section 14.1) | at the point: the time of the point, not 0 s |
| the voltage `v` with the voltage of a step of the restraint characteristic (section 13.1) | at the step: the lower multiple |
| the time of `pointsLower` with the time of `points` (section 14.1, rule 3) | not slower |
| `I_low >= 1.15 x I_r`, `t_low >= 7 s` and `t_low >= 900 s` (section 15, rule 5) | the condition holds: the text of the standard includes the boundary |
| the current of a time check of Exclusion 6 or 7 with `I_low` (section 15, rule 5) | the check does not hold |

Values that are entered are compared with each other and with their
ranges as entered, without this rule: the order of the points of a list, a
value with its hard range (section 19.3).

*The limit in the unit of the setting* (`Limit.inSettingUnit`, a text;
read by the document "Recommendations", section 21.4). It is the limit of
the option as a bound on the setting that is tested, in the unit in which
that setting is entered, rounded to the safe side. It is defined by what
it does: for a pickup it is the smallest value, at the decimals of
section 17.4 for that unit, for which the comparison of this section is
met in every configuration evaluated for the option; for a reach or a
control voltage it is the largest such value. The other settings of the
element stay as entered. A setting equal to it therefore meets the
option, the comparisons being strict as before, and the engine finds it
by making that comparison, the value converted through the ratios like
any setting (section 11). Nothing is added to the limit and no step is
assumed. For a 51V-R decided at the option's voltage the comparison is
that of the effective pickup: in the example above the value is 47 768 A
(42 991 A / 0.90 = 47 767.8 A), not 42 992 A, which would give an
effective pickup of 38 693 A. Because every configuration is tested, the
value holds also where another configuration would govern at that
setting. For a distance element it is the bound on `reach`, with the
offset, the angles, blinders and load encroachment as entered. It is
given for a `mho` whose circle contains the origin (section 12.2) and is
found with the whole characteristic, in every orientation that is tested
(section 12.1), among the values of the hard range of `reach` (section
19.3, item 10). It is empty where no value of that range meets the option
(the reverse reach alone reaches a limit) or every value does (blinders,
load encroachment or the direction of the ray keep the element from the
limit), for every other distance characteristic, a mho that does not
contain the origin included, and for Option 5b: the requirement is then
no single number, and `Limit.statement` and the plot give it. For a mho
without blinders and load encroachment it is `Limit.maxReachAtMta`
(section 12.2) in the unit of the setting, rounded down. [Tool] The tool
does not know the setting steps of a relay. The value is a bound, not a
setting.

`Limit.primary` and `Limit.secondary` are no such bound, and no consumer
shows them as one. They are the limit of Table 1 that the comparison is
made with, in primary quantities and at the relay terminals, rounded like
every `Quantity` (section 17.4) and not to the safe side: a limit of
5.3744 A at the relay is printed "5.374 A sec", and a pickup of 5.374 A
does not meet the option. For a 51V-R decided at the option's voltage
they are the limit on the effective pickup, not on the pickup setting:
42 991 A in the example, where the bound on the pickup is 47 768 A. The
report prints them beside the calculation steps (section 21.1). The
labels "at least" and "at most" stand on `Limit.inSettingUnit` alone
(section 21.4).

### 10.3 Verdict

Owner decision D1. `A` is the set of `available` options of the element.

*An option is elected* (`elementOverride.option`, section 16.4):

1. The elected option must lie in the family of the element and be an
   option of the application in effect (section 9.2); Options 3 and 6 can
   be elected for a 51V-C only. Otherwise `override-invalid` (Error) is
   raised and the element is `Incomplete`. An overcurrent criterion cannot
   be elected for a distance element, nor the reverse.
2. An elected option inside the cell the tool derived is D1's election: it
   needs no reason, is not counted as an override (section 17.2) and is
   listed in the basis record (key `elected:<elementId>`, section 22). An
   elected option outside that cell is an override that needs its reason
   (section 16.4); it is reported with the options of the cell (section
   10.1).
3. Elected option not `available`: `Incomplete`, code `inputs-missing`.
4. Elected option met: `Compliant`, governing option = the elected option,
   basis `elected`.
5. Elected option not met: `NonCompliant`, code
   `does-not-meet-elected-option`. When another option of `A` is met,
   `elected-option-not-met-other-option-met` is raised. No other option is
   substituted.

*No option is elected*:

1. `A` empty: `Incomplete`, code `inputs-missing`.
2. At least one option of `A` is met: `Compliant`. The governing option is
   the met option with the largest margin (the least restrictive); among
   equal margins the one with the higher `precisionRank`, then the later in
   Table 1 order. Basis `largestMargin`.
3. No option of `A` is met: `NonCompliant`, code `meets-no-option`. The
   governing option is the option of `A` with the largest margin, that is,
   the smallest shortfall. Basis `smallestShortfall`.
4. `more-precise-option-fails` (Warning) is raised when an option of `A`
   that is not met has a higher `precisionRank` than an option that is met.

`precisionRank` (1 for "a" options and options without a letter, 2 for "b",
3 for "c"; 13b and 5b rank 2) orders the report and breaks ties. It never
decides the verdict. `optionsMet` lists every met option.

`OptionResult.leastRestrictive` is true for one option of `A` and for no
other: the option with the largest margin, among equal margins the one
with the higher `precisionRank`, then the later in Table 1 order. It is
the option that allows the most. Where no option is elected and the
element ends in a verdict it is the governing option; with an election it
is marked whichever option is elected. The document "Recommendations"
reads it (section 21.4).

`MissingInput.required` is true for the inputs whose absence leaves the
element `Incomplete`, and false for inputs that only keep further options
unavailable. [Tool] For the inputs of the voltage and of the load this is
read from the options that need the input (`neededBy`):

- an option is named by the override or by the election: the input is
  required when that option needs it;
- no option is named and `A` is empty: the input is required when an
  option of the lowest `precisionRank` among the options of the element
  needs it. Those options ask for the least (nameplate data and the tap
  in service; no impedance, no simulation, no measurement), so their
  inputs are the ones that give the element a verdict. An input that
  only an option of a higher rank needs (a simulation result, a UAT
  measurement, the impedance of the GSU) is not required: entering it is
  another way to a verdict and is never demanded. An input that every
  option needs is needed by those of the lowest rank and is required;
- no option is named and `A` is not empty: no input is required, because
  the element has a verdict.

The tap data of a GSU transformer of the zone whose ratio cannot be
formed are always required (section 8.5). An input is listed once for an
element, with every option that needs it.

*Compliance choices and the outcome of an option* (section 22.2). The
verdict is formed with the option of each compliance choice that is in
effect: the selection entered in `study`, otherwise the default of the
catalogue. Two of the four choices select between two readings of one
Table 1 option, and both readings are calculated for it whichever is in
effect:

| Choice | Table 1 options it acts on | The two readings |
| --- | --- | --- |
| `restrained-overcurrent-voltage` | every current option of a 51V-R except Option 5b | the comparison at full restraint voltage and the comparison at the option's voltage (section 13.1) |
| `capability-sum` | Option 5b | the test with the vector sum and the test with the arithmetic sum of the capability (sections 14.3 and 14.4) |

1. The *outcome* of a Table 1 option under a reading is "met" when the
   comparison of that reading is met in every configuration evaluated for
   the option, and "not met" otherwise.
2. `choice-changes-outcome` (Warning) is raised on the element when the
   outcome of at least one of its `available` options differs between the
   two readings. It is raised once per element and choice, at the field of
   the choice (`study.restraintEvaluation` or `study.capabilitySum`). The
   message names the choice, the option of the choice that is in effect
   and, for every Table 1 option concerned, the outcome under each reading.
3. The Warning is raised whichever reading is in effect, the default or
   the stricter one. It does not change the verdict: the verdict is that
   of the reading in effect.
4. Where the reading that is not in effect cannot be calculated for an
   option, the Warning is not raised for it. The one case is a 51V-R under
   `atFullVoltage` whose restraint data are not entered;
   `restraint-data-not-entered` (Info) is raised in its place (section
   13.1).
5. The other two choices, `reactive-devices-with-synchronous` (section
   5.6) and `parallel-export-paths` (section 5.3), are not calculated
   twice.

## 11. Settings: programmed versus installed

### 11.1 Two steps

A setting is converted in two separate steps and both results are reported.

1. *Entered value to relay terminals.* Uses only values programmed in the
   relay: the programmed CT and VT ratio of the element's inputs, the nominal
   and base values. The result is what the relay compares its measurement
   with, in secondary amperes, volts or ohms.
2. *Relay terminals to primary.* Uses the installed CTs and VTs. The result
   (`actualPrimary`) is what the power system sees and is the value compared
   with every limit. The same conversion with the programmed ratios gives
   `programmedPrimary`, what the relay displays.

Symbols: `CTR_p = ctPrimaryA / ctSecondaryA` and `VTR_p = vtRatio`
(programmed, of the element's inputs); `CTR_i = primaryA / secondaryA` and
`VTR_i = ratioPrimary / ratioSecondary` (installed); `I_ct` =
`ratedCurrentA` of the input, else the programmed `ctSecondaryA`, else
missing (a relay that takes a single ratio is entered with secondary 1, so
the rating of a 5 A input must be entered for settings in multiples of the
CT rating);
`I_n = nominalCurrentA`; `V_n` = the relay's nominal voltage in secondary
volts line-to-line: `nominalVoltage` (form `secondaryVolts`) or
`1000 x nominalVoltage / VTR_p` (form `primaryKv`), times `sqrt(3)` when its
basis is line-to-neutral; `I_base = baseCurrentA`, else
`1000 x baseMva / (sqrt(3) x baseKv)` primary amperes;
`Z_base = baseKv^2 / baseMva` primary ohms.

### 11.2 Conversion table

[Tool] Instrument transformers are taken as ideal: a setting is converted
through the ratio alone; no ratio error, phase error or saturation is
modelled (register entry `setting-compared-as-set`).

Step 1, entered value `x` to relay terminals:

| Unit of the setting | At the relay terminals | Programmed values needed |
| --- | --- | --- |
| `secondaryAmps` | `I_sec = x` | none |
| `primaryAmps` | `I_sec = x / CTR_p` | CT ratio |
| `multipleOfCtRating` | `I_sec = x x I_ct` | input rating, else CT secondary |
| `multipleOfNominal` | `I_sec = x x I_n` | nominal current |
| `perUnitOfBase` | `I_sec = x x I_base / CTR_p` | base, CT ratio |
| `percentOfBase` | `I_sec = (x/100) x I_base / CTR_p` | base, CT ratio |
| `secondaryVoltsLineToLine` | `V_sec = x` | none |
| `secondaryVoltsLineToNeutral` | `V_sec = sqrt(3) x x` | none |
| `primaryKvLineToLine` | `V_sec = 1000 x x / VTR_p` | VT ratio |
| `perUnitOfNominal` | `V_sec = x x V_n` | nominal voltage (and VT ratio for form `primaryKv`) |
| `percentOfNominal` | `V_sec = (x/100) x V_n` | the same |
| `secondaryOhms` | `Z_sec = x` | none |
| `primaryOhms` | `Z_sec = x x CTR_p / VTR_p` | CT ratio, VT ratio |
| `perUnit` | `Z_sec = x x Z_base x CTR_p / VTR_p` | base, CT ratio, VT ratio |
| `percent` | `Z_sec = (x/100) x Z_base x CTR_p / VTR_p` | base, CT ratio, VT ratio |

`V_sec` is always line-to-line. A line-to-neutral setting on an input fed by
an open-delta VT raises `voltage-basis-inconsistent` and cannot be
converted.

Step 2, relay terminals to primary:

| Quantity | Installed connection | Primary |
| --- | --- | --- |
| current | wye CTs | `I_pri = I_sec x CTR_i` |
| current (overcurrent pickup) | delta CTs | `I_pri = I_sec x CTR_i / sqrt(3)`: the balanced line current at which the relay current equals the pickup |
| voltage | wye or open-delta VT | `V_pri = V_sec x VTR_i / 1000` kV line-to-line |
| impedance | wye CTs, VT in the same voltage level | `Z_pri = Z_sec x VTR_i / CTR_i` |
| impedance | delta CTs | `Z_pri = k x Z_sec x VTR_i / CTR_i`, the characteristic turned by `angleDeg` (counter-clockwise); `k = deltaCtConversion.factor`, `angleDeg = deltaCtConversion.angleDeg`, both entered |
| current of a 51V-R or 51V-C element | delta CTs | `I_pri = k x I_sec x CTR_i`; `k = deltaCtConversion.factor`, entered |

[Tool] On delta CTs the relation between the setting of a distance or
voltage-dependent element and primary quantities depends on how the relay
forms its measuring loops. The tool does not derive it from the relay type
and does not assume it. `ProtectionElement.deltaCtConversion` is required
for such an element: `factor` (greater than 0), `reference`, and for a
distance element `angleDeg` (0 is a valid entry). What is not entered is a
required missing input and the element is `Incomplete`; with the entries
the element is calculated like any other and
`delta-ct-conversion-entered` (Info) states the values used. This is a
conversion, not a gap of Table 1: no "not supported" reason is raised and
nothing extends Table 1. The entered factor is listed in the basis record
as a selection made through an input (section 22.3). The object on an
element that does not need it (wye CTs, a plain overcurrent element) is
not read (`delta-ct-conversion-not-used`, Info). Examples, for
orientation only: a distance relay that measures a delta current against a
line-to-neutral voltage has `k = sqrt(3)` and an angle of +30 or -30
degrees; one that measures a delta current against the matching
line-to-line voltage has `k = 1` and angle 0; a 51V relay whose pickup is
set in amperes of delta current has `k = 1/sqrt(3)`.

The installed CT `connection` has no default: while it is not entered,
every setting of every element on that CT is a missing input (section
19.3). The same holds for `voltageUnit` of the voltage settings of 51V-R
and 51V-C elements and for `nominalVoltageBasis` of a voltage input whose
nominal voltage a setting refers to.

Trip units, directly in primary amperes:

| Unit of the setting | Primary |
| --- | --- |
| `multipleOfSensor` | `I_pri = x x sensorA` |
| `multipleOfPlug` | `I_pri = x x plugA` |
| `multipleOfLongTimePickup` | `I_pri = x x I_r`, `I_r` = the primary pickup of the enabled long-time element of the same trip unit, else `longTimePickupA` |

Stated for completeness: a VT ratio is the same number for line-to-line and
line-to-neutral quantities; no transformer compensation enters, because the
relay location is where its CTs are.

Every setting of an element is reported as a `SettingInterpretation` with
its role: `tested` (compared with a limit), `supporting` (shapes the tested
characteristic: offset, angles, blinders, load encroachment, time dial) or
`informational` (the pickup of a 51V-C element).

### 11.3 Mismatch between programmed and installed ratios

1. Two ratios `a` and `b` are *equal* when they differ by no more than one
   part in a million of the larger of them:
   `|a - b| <= 1e-6 x max(a, b)`. Otherwise they *differ*. This is the one
   comparison of ratios in this document (sections 5.1, 6 and 8.5 use it),
   and the engine makes it in one place, the module `calc/ratio.rs`.
   Several ratios are *all equal* when the largest and the smallest of
   them are equal (section 8.5). A value that is not a finite number
   greater than 0 is no ratio and is equal to nothing.
   `ctMismatch` is true when `CTR_p` and `CTR_i` differ; likewise
   `vtMismatch`. Each raises `ct-ratio-mismatch` or `vt-ratio-mismatch`
   once per input.
2. `ct-programmed-equals-full-ratio`: `CTR_p` equals
   `fullRatioPrimaryA / secondaryA` and differs from `CTR_i`.
3. `ct-connection-mismatch`: the programmed and the installed CT connection
   differ.
4. Mismatch against an unverified installed ratio. The installed ratio of
   an input is *unverified* when a CT wired to that input, or its VT, has
   `basis.source = unverified`. The ratios an element uses are those of
   each current input it names and, where the conversions of section 11.2
   use the VT ratio (21, 51V-R, 51V-C), that of its voltage input.
   - A ratio the element uses that is mismatched (item 1) never makes an
     input missing, decides no status and never gives `Incomplete`. The
     element is evaluated on the installed ratio at once, whatever
     `basis.source` of the CT or VT holds [Tool: register entry
     `installed-ratios-used`, listed on every element that uses a
     mismatched ratio]. The Warnings of items 1 to 3 stay on the element.
     The verdict is the tool's own and is counted as such (section 17.2).
     No verdict is formed for a combination of ratios.
   - Where the installed value of a mismatched ratio is unverified,
     `ratio-mismatch-unverified` (Warning) is raised on the element as
     well, once per input. Its `at` is `component.basis.source` of the CT
     or VT (target `node`), its `related` is that CT or VT, and its message
     names the CT or VT, the programmed ratio, the installed ratio and that
     field. Where several unverified CTs are wired to the input, `at` is
     the first of them in file order and `related` lists all of them.
   - The stated source of a mismatched installed ratio is listed in the
     basis record as `input:installed-ratio-source` in the state it has,
     `unverified` included (section 22.3), so that the report shows on
     which value the verdict rests.

   Fixture `v19-two-unverified-ratios`: the standard's Option 1a example
   with CT 25000/5 drawn and 20000/5 programmed, VT 200 drawn and 180
   programmed, both installed ratios unverified. A reach of 6.6 ohm
   secondary at 85 degrees is `Compliant` with a margin of +15.3 % on the
   installed ratios, with `ct-ratio-mismatch`, `vt-ratio-mismatch` and
   `ratio-mismatch-unverified` once for the current input and once for
   the voltage input. The 51 of the same relay uses the CT ratio only: it
   carries `ct-ratio-mismatch` and `ratio-mismatch-unverified` and no
   `vt-ratio-mismatch`. With both sources stated the verdicts are the
   same and `ratio-mismatch-unverified` is not raised.
5. `ratio-basis-unverified` (Info) when an unverified installed ratio is
   used and there is no mismatch.

### 11.4 Elements that sum several current inputs

For an element with the current inputs `k = 1 .. n`, in the order of
`currentInputs` (section 5.1, item 4), input 1 is the reference input.

1. The installed CT ratios `CTR_i,k` of the inputs must be equal to one
   another, and so must their programmed CT ratios `CTR_p,k` (the
   comparison of section 11.3, item 1). Where the installed ratios differ
   or the programmed ratios differ, the element is `NotSupported`, reason
   `summed-inputs-different-ratio` (sections 1.3 and 16.3). [Tool] The
   tool converts a setting through one ratio. How a relay scales inputs of
   different ratios before it adds them depends on the relay and is not
   modelled. No override lifts this reason: the user enters the
   element on one current input with the ratio the relay scales the sum
   to and records this as an assumption (section 22.4), or records an own
   evaluation (section 16.4).
2. With equal ratios the conversion is that of one input. Step 1 of
   section 11.1 uses the programmed values of the reference input:
   `CTR_p,1`, its `I_ct` and its `I_n`. Step 2 uses the installed ratio of
   the reference input, `CTR_i,1`. `programmedPrimary` uses `CTR_p,1`.
3. Section 11.3 applies to each input separately. `ct-ratio-mismatch`,
   `ct-programmed-equals-full-ratio`, `ct-connection-mismatch`,
   `ratio-mismatch-unverified` and `ratio-basis-unverified` are raised
   once per input and name it, and `InputUse.mismatch` is reported per
   input.

Example (fixture `t12-summed-inputs-different-installed-ratios`): input W
on CTs of 3000/5 and input X on CTs of 2000/5, each programmed with its
installed ratio. The installed ratios differ, and so do the programmed
ones: `NotSupported`, `summed-inputs-different-ratio`. Two inputs on CTs of
3000/5 that are both programmed 3000/5 are converted like one input of
3000/5.

## 12. Distance elements: the characteristic test

### 12.1 The characteristic

The characteristic is entered in the element's forward direction, in the
unit of its settings; `MTA` is `mtaDeg`, angles are measured from the +R
axis. Every reach, offset and polygon coordinate is converted to primary
ohms (section 11.2), and the characteristic is built and tested in primary
ohms, the plane of the limits of section 10.2; the angles are those
entered. The test of section 12.2 is made in the plane in which exported
power appears at positive R. `direction` decides how the characteristic
lies in that plane:

| `direction` | Orientation tested |
| --- | --- |
| `towardTransmission` | *As entered*: the forward direction of the element is the direction of export. |
| `towardGeneration` | *Reversed*: every point of the operating region is turned by 180 degrees (`Z` becomes `-Z`), because exported power appears in the reverse direction of the element. What then lies in the load region is its reverse offset and every other part of its shape behind the origin. When the reversed operating region, its boundary included, has no point with `R > 0` and `X >= 0`, the element cannot operate for exported power at a lagging power factor, which is the load of every Table 1 option: `NotApplicable`, `directional-toward-generation`. Otherwise it is evaluated like any distance element. A setting needed to build the characteristic that is not entered is a missing input; the element is then `Incomplete`, not `NotApplicable`. |
| `nonDirectional` | *Both* [Tool]: a distance element has an orientation and it is not stated. The test is made as entered and reversed; for each option the orientation with the larger `rho_max` decides, and the orientation as entered where the two are equal. `distance-orientation-not-stated` (Info) is raised. |

Blinders and load encroachment are part of the characteristic and turn
with it. `CharacteristicOutcome.orientation` reports the orientation that
gave `operatingIntervals` and `reachAtLoadAngle`. Example: a mho with
forward reach 20 ohm, reverse offset 8 ohm and `MTA` 85 degrees, directional
toward the generating units, reaches 8.37 ohm along the load ray of Option
1a at 58.7 degrees, beyond the limit of 6.987 ohm of the standard's example.

The question of the row `towardGeneration` is asked of the region with its
boundary, like the test (see "Boundaries" below). A mho through the origin
has, reversed, no point with `R > 0` and `X >= 0`: it is `NotApplicable`.
A `quadrilateral` with `offset` 0 has, reversed, its edge on the R axis
there: it stays in the study, reaches 0 ohm along every ray above the R
axis and meets the option, with `characteristic-reshaped` (section 12.3).

The question is asked only of a characteristic that no delta CT
conversion turns [Tool]. With `deltaCtConversion.angleDeg` other than 0
the reversed region lies turned in the plane of the test (section 11.2),
and the answer for the region that is not turned says nothing about it:
the element stays in the study and is tested reversed and turned (section
12.2). Example: a mho through the origin with a reach of 10 ohm and `MTA`
85 degrees has, reversed, no point with `R > 0` and `X >= 0`; turned by
30 degrees as well it reaches 2.588 ohm along the ray at 10 degrees (test
`export_question_is_not_for_a_characteristic_that_delta_cts_turn`).

`offset` is required for the shapes `mho`, `lens` and `quadrilateral`; 0 is
a valid entry and states a characteristic through the origin (for the
quadrilateral: no reverse reactive reach). An offset that is not entered is
a required missing input and is never read as 0: with reach 8.3 ohm and
`MTA` 85 degrees a reverse offset of 2.5 ohm reaches 7.845 ohm along the ray
at 58.7 degrees, the same element without offset 7.441 ohm, and the limit
of Option 1b in the standard's example lies between them (7.735 ohm).

Sign of `offset` [Tool]. In the form `forwardReachAndReverseOffset` and for
a `quadrilateral` the offset is a reach behind the origin and is not
negative. A negative entry there raises `value-out-of-range` at
`function.offset` (rule between fields, section 19.3) and the element is
`Incomplete`: read as entered it would put `Z_R` on the forward side, take
the origin out of the characteristic and shorten the tested reach (reach
8.3 ohm, `MTA` 85 degrees, offset -2.5 ohm: 6.480 ohm on the ray at 58.7
degrees instead of 7.441 ohm without offset). In the form
`diameterAndOffset` of a `mho` or `lens` the offset is signed and a negative
value is the usual entry: diameter 10.8 ohm and offset -2.5 ohm are the
circle from -2.5 to +8.3 ohm (fixture `v21-negative-offset`).

`Z_F` in the form `diameterAndOffset` [Tool]. `Z_F` is the sum of `offset`
and `reach` as entered, converted to primary ohms once; it is not the sum
of the two converted lengths. Where the offset nearly cancels the
diameter, `Z_F` lies next to the origin, and each converted length carries
a rounding of one part in `10^16` of the diameter, which is any share of a
`Z_F` that small. A ray that leaves the circle next to the origin has a
reach of `sqrt(Z_F x |Z_R|)` or less, and that reach moves by half the
relative error of `Z_F`. Example: diameter 12.000001, offset -12 and a
conversion factor of one third give `Z_F = 3.3333333308 x 10^-7` ohm. The
sum of the two converted lengths is `3.3333333249 x 10^-7` ohm; with it
the reach at a right angle to `MTA`, 0.0011547005379 ohm, is computed as
0.0011547005369 ohm and meets a limit of 0.0011547005375 ohm that the
exact reach exceeds. With the sum formed first, `Z_F` and `Z_R` are each
right to one unit in their own last place, and the bound of section 12.2
on a crossing holds for every circle (test
`forward_end_next_to_the_origin_is_formed_from_the_entered_sum`).

| Shape | Operating region |
| --- | --- |
| `mho` | The circle whose diameter runs from `Z_R` to `Z_F` on the line at `MTA`, and everything inside it. `forwardReachAndReverseOffset`: `Z_F = reach` at `MTA`, `Z_R = -offset` at `MTA`. `diameterAndOffset`: `Z_R = offset` at `MTA` (signed), `Z_F = (offset + reach)` at `MTA`, the sum of the two numbers as entered. |
| `lens` | The points `Z` with `|arg((Z_F - Z) / (Z - Z_R))| <= comparatorAngleDeg`, and `Z_F` and `Z_R` themselves; `Z_F`, `Z_R` as for the mho. 90 degrees gives the circle; above 90 degrees the shape is the tomato. |
| `quadrilateral` | Between the lines `X = reach` and `X = -offset`, and between the two lines inclined at `MTA` through `(resistiveReach, 0)` and `(-resistiveReach, 0)`; the four lines included. |
| `polygon` | The polygon `polygon`: its edges and everything inside them. The points are joined in the order entered and the last to the first; either sense of rotation is the same polygon (section 19.3, item 4). |

Then, in this order:

1. Blinders: only the part between the two blinders remains, the two
   lines included. Each blinder is a line inclined at `angleDeg`, crossing
   the R axis at `+r` and `-r`; `r = resistiveReach` (`rAxisIntercept`) or
   `r = resistiveReach / sin(angleDeg)` (`perpendicular`).
2. Load encroachment: the load region is removed. `impedanceArc`: the points
   with `|Z| > reach` and `negativeAngleDeg < arg(Z) < positiveAngleDeg`.
   `resistiveReach`: the points with `R > resistiveReach` and
   `|arg(Z)| < angleDeg`. `arg(Z)` is taken from -180 to 180 degrees.

*Boundaries.* [Tool] A boundary counts on the unfavourable side, as in
section 10.2: on a boundary the element is taken to operate. The operating
region therefore holds the boundary of its shape and the two blinder
lines, and the load region holds none of its limits: neither its near
boundary (`|Z| = reach`, `R = resistiveReach`) nor its angle limits. A
load whose angle is exactly an angle limit of the load region is not
blocked by load encroachment: the ray along `positiveAngleDeg` is tested
as if no load encroachment were set. Example: a mho with reach 12 ohm and
`MTA` 80 degrees, load encroachment `impedanceArc` with reach 4 ohm from
-30 to 30 degrees. On the ray at 29 degrees the element reaches 4 ohm; on
the ray at 30 degrees it reaches `12 x cos(50 deg)` = 7.713 ohm. The
standard has no wording for a boundary; a relay measures neither an
impedance nor an angle exactly, so the tool does not claim that the
element is blocked there.

The ranges of the settings are those of section 19.3, item 10. Within
them every characteristic can be built; a polygon is checked by the rule
of section 19.3, item 4.

### 12.2 The test

For an option with limit `Z_lim` (magnitude `|Z_lim|` in primary ohms,
angle `theta`, section 9.4):

1. `O` = the set of `rho >= 0` for which the point `rho` at angle `theta`
   lies in the operating region, its boundary included (section 12.1). It
   is reported as intervals with their end points (`operatingIntervals`).
   Where the ray only touches the region, at a corner of a polygon or as a
   tangent of a circle, the interval is that one point. A ray that passes
   through a corner into the region gives the one interval that ends in
   the corner, and no point of its own beside it. A ray that meets
   the region in the origin alone gives no interval; `rho_max` is 0 either
   way.
2. `rho_max` = the largest value of `O`, or 0 when `O` is empty
   (`reachAtLoadAngle`).
3. The option is met when `rho_max < |Z_lim|`, by the rule of section 10.2
   for a setting equal to its limit.

*The plane of the test.* [Tool] The test is made in primary ohms, like
every comparison of section 10.2: the characteristic is converted once
(section 12.1), `rho_max` and `|Z_lim|` are compared in primary ohms, and
the margin is formed from these two numbers. `operatingIntervals` and
`reachAtLoadAngle` are the same lengths reported in relay ohms (section
17.4): each is divided by the factor of section 11.2 that converts a
relay ohm to primary ohms, after the comparison. No comparison is made in
relay ohms, so the rule for a setting equal to its limit cannot give one
answer in one plane and another in the other. For the orientation
*reversed* the ray opposite to the one at `theta` is tested on the
characteristic as entered, which is the same test as turning the region;
a characteristic turned by the angle of a delta CT conversion (section
11.2) is tested in the same way, along the ray turned back by that angle.

*The angle of that ray is not rounded.* [Tool] The distance to a blinder,
to a side or to a reactance line of a `quadrilateral` is the distance of
that line from the origin over the sine of the angle between the line and
the ray. `theta - 180` and the difference of `theta` and the angle of a
delta CT conversion are seldom doubles: formed in double precision they
are rounded by up to `3 x 10^-14` degree, which is more than a part in
`10^7` of the angle of a ray `10^-7` degree from such a line, and the
reach moves by as much to either side. The part of the engine that makes
the test therefore subtracts no angle. It gives `theta`, the orientation
and the angle of the conversion (0 without one) to the distance
calculation, which forms the ray itself: the opposite ray is the same
direction with the other sign, and the difference of two angles is held
as the double nearest to it together with what the difference is more
than that double, which is a double too. Every sine and cosine of the
ray is formed from both. Example: blinders 0.001 ohm on either side of
the origin at 30 degrees, around a mho of 900 000 ohm, tested reversed
with the limit at -149.99999990000063 degrees (a double; the double
nearest -149.9999999 is another one, 6.3 parts in `10^13` of a degree
from it, and has other figures). The ray runs into a blinder at
572 961.4117 ohm;
with `theta - 180` rounded it would be 572 961.2489 ohm, 2.8 parts in
`10^7` less (test `ray_of_a_turned_characteristic_keeps_its_angle`).

*The angle of the load is itself a rounded number.* [Tool] `theta` is
the angle of a complex power that the tool calculated, and its last
place is not that of the load: the arctangent and the powers before it
round by a few parts in `10^16`, some `3 x 10^-13` degree at the most.
For a ray within `10^-7` degree of a blinder or of a side of a
`quadrilateral` that moves the reach by parts in `10^8` and more, which
the bound of the next paragraph does not cover: it bounds the arithmetic
on a given ray, not the ray. The comparison is therefore made on three
rays: the ray at the angle of the limit and the rays `10^-12` degree on
either side of it, each in the same orientation and with the same turn.
`rho_max` of rule 3 is the largest of the three values `reach_compared`,
and the option is met when that value is below `|Z_lim|`. The bound in
the unit of the setting (section 10.2) and the largest reach at the
maximum torque angle are formed on the same three rays of every
configuration. `operatingIntervals`, `reachAtLoadAngle` and the test of
section 12.3 are those of the ray at `theta`. Along a blinder or a side
the reach grows toward the line, so the largest of the three is the one
nearest to it; at a corner and on a circle the three differ by parts in
`10^14` and no digit changes. Of the two ways to cover the rounding, a
term of the bound that follows the angle between the ray and each line,
or rays on either side, the second needs no rule for each kind of
boundary and is made by the comparison that is tested. Example: a mho
of 900 000 ohm with blinders 0.001 ohm on either side of the origin at
60 degrees, the load at `60 - 10^-7` degree. The ray meets a blinder at
572 958 ohm, the ray `10^-12` degree nearer to it 5.7 ohm further out;
a limit between the two is met on the one ray and is not met (test
`the_rounding_of_the_load_angle_is_covered`).

Reason: [Std] the element must be set less than the impedance of the
option's load. Every lighter load at the same power factor has a larger
impedance on the same ray, so the element must not operate anywhere on the
ray from `|Z_lim|` outward.

For a mho through the origin `rho_max = reach x cos(MTA - theta)`, and the
test is the standard's own [Ex]: `reach < |Z_lim| / cos(MTA - theta)`. The
worked examples are reproduced.

*What double precision cannot tell.* [Tool] Five questions of the
geometry have no reliable answer in the last binary place: whether a ray
passes through a corner of a polygon or beside it, whether a ray touches a
circle or passes it, whether the points of a polygon enclose an area,
on which side of its limit a reach lies that is far smaller than the shape
it is cut from or that ends on an edge of a polygon the ray meets at a
small angle, and whether the ray of a characteristic that a delta CT
conversion turns lies on an angle limit of its load region or beside it.
Each is decided with the bound on the rounding error of
the number that is read, and to the side that cannot turn a setting that
is not met into one that is met. The reason is the safety property of the
tool: a boundary counts on the unfavourable side, as in section 12.1 and
as in the rule of section 10.2 for a setting equal to its limit (section
23, point 28).

- a corner whose computed distance from the line of the ray is within the
  rounding of that distance (4 units in the last place of the two products
  it is formed from) lies on the ray: the element operates at the corner;
- a ray whose computed distance from the centre of a circle exceeds the
  radius by no more than the rounding of that difference (10 units in the
  last place) meets the circle, and the part of a ray inside a circle that
  the origin lies outside of is taken as long as that rounding allows: the
  far crossing is never nearer than the exact one. Next to a tangent this
  moves the crossing by at most `10^-7` of the larger of the radius and
  the distance of the centre, elsewhere by a few units in the last place;
- a polygon of `n` points whose computed area is within the rounding of
  the sum it is formed from (`n + 1` units in the last place of the sum of
  the magnitudes of its products) encloses no area and is refused (section
  19.3, item 4): the points (0.1, 0.3), (0.2, 0.6) and (0.3, 0.9) lie on
  one line as entered and enclose `7 x 10^-18` square ohms as doubles.
  The question is asked of the points as entered, in the unit of the
  settings, and so is the rule that no two edges cross or touch: a corner
  whose triangle with an edge encloses no area by the same bound lies on
  the line of that edge. The same points are therefore accepted or
  refused whatever the ratios of the instrument transformers. A polygon
  whose points fall together when they are converted to primary ohms is
  refused in the same way;
- a distance along the ray is formed from the coordinates of the shape,
  and its rounding is a few units in the last place of those coordinates,
  not of the distance. Where the reach is far smaller than the shape (a
  thin polygon through the origin, a lens with a comparator angle next to
  1 degree, a ray almost at a right angle to the maximum torque angle of
  a mho) that is more than the one part in `10^12` of section 10.2, and
  the computed reach can lie on either side of the limit. The reach is
  therefore compared at the upper end of its rounding. The comparison is
  made on the set `O` with every crossing moved outward by the bound on
  its rounding, and the largest distance of that set takes the place of
  `rho_max` in the comparison and in the margin. The bound of a crossing
  is 16 units in the last place of the largest distance from the origin
  of what the shape is drawn from, which is a point of the shape as set
  and, for a lens, a point of the two circles it is cut from.
  For the crossing with an edge of a polygon the bound is divided by the
  sine of the angle between the ray and the edge, and it ends at the end
  of the edge, beyond which the ray does not meet that edge. The reason:
  that crossing is formed from the direction of the ray, and its rounding
  grows by one over this sine as the ray comes near the direction of the
  edge. A ray at a right angle to the edge has the plain bound; a ray
  along a polygon as thin as a line is compared with a distance up to
  the far end of the polygon. Example: a polygon 100 000 ohm long and
  0.0000014 ohm wide through the origin, on a ray 0.19 degrees from its
  long side. The exact reach is 0.000208043140 ohm and the computed one
  0.000208042578 ohm, 2.7 parts in a million less. The bound is 16 units
  in the last place of 50 000 ohm over `sin(0.19 deg)`, `5.3e-8` ohm: a
  limit of 0.000208043 ohm is not met, one of 0.000209 ohm is (test
  `edge_of_a_polygon_met_at_a_small_angle_is_compared_at_the_upper_end_of_its_rounding`).
  The sides of a `quadrilateral` and the blinders need no such division.
  They are lines at an entered angle: the distance to them is formed from
  the difference of that angle and the angle of the ray, which is exact
  where the two are close, and it keeps its digits however near the ray
  is to the line. That holds in every orientation and under the turn of
  a delta CT conversion, because the angle of the ray is held without
  rounding (see "The angle of that ray is not rounded" above).
  A circle needs none either, also where one end of its diameter lies
  next to the origin: each end is formed from the entered numbers and
  converted once (section 12.1), so the crossing of a ray next to that
  end, which moves with the square root of the rounding of the end, stays
  within the plain bound.
  Because the whole set is moved, a part of the ray that the blinders or
  the load region cut off by the rounding of a crossing alone still
  counts: where a polygon is entered again a few units in the last place
  beyond the front of the load region as computed, and before it in exact
  arithmetic, the reach compared is that front. The same set decides
  where the element operates at the limit itself, and two intervals of
  `O` that lie in one interval of it are one interval.
  `reachAtLoadAngle` and `operatingIntervals` are reported as computed.
  Where the reach compared differs from `reachAtLoadAngle` in a digit
  that is shown, the calculation steps of the option give both.
  Against exact arithmetic on the entered values (100-digit decimals;
  30 million rays as entered, reversed, turned by the angle of a
  delta CT conversion and both, on shapes of ordinary proportions and on
  shapes built to put a crossing where double precision is weakest: an
  end of a diameter next to the origin, rays down to `10^-12` degree from
  a blinder, a side, an edge, a tangent or an angle limit) the most by
  which a computed reach was short of the exact one was 3.8 of these
  units for the circles of a lens, 2.6 for a mho, 2.6 for the lines of a
  quadrilateral, 1.7 for blinders, 1.1 for the front of the load region
  and 2.1 divided by that sine for the edges of polygons: below 4 units
  against the 16 taken. No reach compared was below the exact reach, and
  no option was met that exact arithmetic does not meet. For a shape of
  ordinary proportions the bound is some 4 parts in `10^15` of the reach:
  it changes no digit that is shown, and a reach that equals its limit by
  the rule of section 10.2 still equals it;
- the angle of the ray on a characteristic that a delta CT conversion
  turns is the difference of two entered angles and seldom a double.
  Whether that ray lies between the angle limits of the load region is
  decided on the double nearest to its angle: an angle that rounds onto a
  limit is on it, and the ray is not blocked (section 12.1, Boundaries).
  For the orientation *reversed* the ray must also be clear of a limit by
  more than twice what the difference is more than that double. A ray
  within `5 x 10^-14` degree of a limit can so be read as on it, and no
  ray on a limit or beyond it is read as inside the load region. Without
  a delta CT conversion the comparison is exact in both orientations
  (test `ray_on_a_limit_of_the_load_region_in_every_orientation`).

These bounds are those of the arithmetic of the engine, about one part in
`10^15` of the numbers the shape is entered with, divided by a sine where
the arithmetic divides by one. They are no tolerance on a setting or on a
limit: a ray that passes a corner or a circle by more than the bound does
not meet it, and the rule of section 10.2 stays the only one for a
setting equal to its limit.

`Limit.maxReachAtMta` is reported for a `mho` whose circle contains the
origin (`Z_R` not in front of the origin and `Z_F` not behind it; a circle
through the origin contains it). It is the largest forward reach for which
the circle alone, without blinders and load encroachment, would meet the
limit: every forward reach below it meets the limit, the value itself does
not. With `z = |Z_lim|`, `o` = the reverse reach (0 through the origin)
and `d` = the angle between the line at `MTA` and the ray that is tested,
`MTA - theta` as entered and `MTA - theta + 180` degrees reversed:

```
max forward reach at MTA = z x (z + o cos d) / (z cos d + o)
```

1. Where `z + o cos d > 0` and `z cos d + o > 0`, the ray gives the value
   of the formula.
2. Where `z + o cos d > 0` and `z cos d + o <= 0`, every forward reach
   meets the limit on that ray, and the ray sets no bound.
3. Otherwise the reverse reach alone reaches the limit: no forward reach
   meets it.

An element tested in both orientations has two rays, and the smaller of
their values is reported. Nothing is reported where no ray sets a bound or
where case 3 holds on a ray, and for every other shape. The value is
formed in primary ohms and reported in relay ohms like `reachAtLoadAngle`.
Example (calculated): reach 6 ohm, reverse offset 7.5 ohm, `MTA` 85
degrees, no direction stated, against a limit of 7.735 ohm at 58.70
degrees. As entered the formula gives 7.748 ohm, reversed 13.840 ohm:
7.748 ohm is reported. With blinders or load encroachment a larger reach
can meet the limit; `Limit.inSettingUnit` (section 10.2) is found with the
whole characteristic.

### 12.3 Reshaped characteristics

[Std] The guidelines accept an offset, a lens, blinders or load encroachment
as ways to meet the criteria and caution that the element must then be
checked against other load levels. `characteristic-reshaped` (Warning) is
raised when the governing option is met and either the shape is
`quadrilateral` or `polygon`, or a mho circle through the origin with the
same forward reach and angle, without blinders and load encroachment, would
not meet it. Such an element is still a Table 1 case.

The circle of that comparison [Tool] is the one whose diameter runs from
the origin to `Z_F` of section 12.1 (in the form `diameterAndOffset`,
`offset + reach` at `MTA`, the sum formed as section 12.1 has it, the
same number the characteristic itself is drawn from), tested along the
ray of the governing option, the one on which the element itself is
tested (section 12.2). Its reach along a ray is `z_F x cos d` where that is greater than
0, and 0 otherwise; `z_F` is the position of `Z_F` on the line at `MTA`,
negative behind the origin, and `d` the angle between that line and the
ray. It is compared with the limit by the rule of section 10.2: a circle
that reaches exactly the limit does not meet it.

A region that is valid by section 19.3 is tested as set, however small
[Tool]. A polygon as thin as a line is met by no ray except one along it
or one that double precision cannot tell from it (section 12.2), and so
meets every option on every other ray. No further diagnostic is raised
for it:
`characteristic-reshaped` is raised for every `polygon` and
`quadrilateral` whose governing option is met, `reachAtLoadAngle`,
`operatingIntervals` and the R-X plot show the region as it is set, and a
polygon that encloses no area is refused. A width below which a region
were "too thin" would be a number of the tool without a basis in the
standard.

## 13. Voltage-restrained and voltage-controlled overcurrent

### 13.1 51V-R

The limit is the overcurrent limit `I_lim` of the option. Two comparisons
are made:

1. *At full restraint voltage*: `I_pickup > I_lim`, with the pickup setting
   in primary amperes. This is the comparison of the standard's worked
   examples [Ex].
2. *At the option's voltage*: with `V` the voltage of the option and
   `V_full` the full restraint voltage in primary kV (section 11.2),
   `v = V / V_full`, `m` = the multiplier of the restraint characteristic at
   `v` (piecewise linear through the points; the first and last multiples
   held outside them; at a step the lower multiple), the effective pickup is
   `I_eff = m x I_pickup` and the comparison is `I_eff > I_lim`. Option 13b
   has no voltage of its own (section 8.8); `V` is then the voltage of
   Option 13a.

The restraint characteristic has at least two points (section 19.3,
item 4). [Tool] One point would be the same multiplier at every voltage,
1.0 for the point (1.0, 1.0). That is no restraint, and under
`atCalculatedVoltage` it would compare the pickup setting where the
effective pickup is asked for: a single point is refused by name
(`value-out-of-range` at `function.restraint.points`) and never read as a
constant. A list without a point is a characteristic that is not entered,
a missing input. Two points at one voltage are a step, and three or more
are a step like two: the first of them holds the lower multiple. A voltage
`v` equal to the voltage of a step (section 10.2) is at the step and takes
the lower multiple: 11.88 kV on a full restraint voltage of 13.2 kV is
`v` = 0.9, and on a characteristic with a step at 0.9 pu the multiple is
the one below the step, whichever way the division is rounded.

[Std] Table 1 does not say at which restraint voltage the pickup is
compared. Which comparison decides the option is therefore a compliance
choice of the user: `restrained-overcurrent-voltage`, stored in
`study.restraintEvaluation` (section 22.2). Its question reads: "A
voltage-restrained overcurrent element (51V-R): which pickup is compared
with the limit?" The choice acts on every current option of a 51V-R except
Option 5b: Options 2a, 2b, 2c and 5a, and Options 8a to 8c, 11, 13a, 13b,
15a, 15b and 18 (section 9.2).

| Option of the choice | Decides | The other comparison |
| --- | --- | --- |
| `atFullVoltage` (the default). [Std] Table 1 states the criterion for the pickup setting, and [Ex] the Option 2a example of the Application Guidelines treats 50, 51 and 51V-R alike. | comparison 1 | Calculated when the restraint data (`fullRestraintVoltage` and `restraint`) are entered. Not entered: the option is not made unavailable. The element is evaluated like a 51, and `restraint-data-not-entered` (Info) says that the pickup at the voltage of the option was not checked. |
| `atCalculatedVoltage` (the more conservative: the restraint multiplier is never above 1, section 19.3) | comparison 2 | Comparison 1 is always calculated. Missing `fullRestraintVoltage` or `restraint` make the option `missingInputs`. There is no fallback to a rated voltage. |

1. A selection that is not entered takes the default and is reported as a
   default of the software; an entered one, also `atFullVoltage`, as
   selected by the user (section 22.2).
2. Both comparisons are calculated whichever decides. When the outcome of
   an option differs between them, `choice-changes-outcome` (Warning) is
   raised on the element (section 10.3). It is raised under either option
   of the choice.
3. `restraint-data-not-entered` (Info) is raised once on the element, under
   `atFullVoltage`, when `fullRestraintVoltage` or `restraint` is not
   entered and at least one of its options is calculated.
4. The basis entry of the choice (`choice:restrained-overcurrent-voltage`)
   lists every 51V-R element with at least one calculated option that the
   choice acts on, and names among them the elements of rule 3.

Every `ConfigurationOutcome` of a 51V-R option carries a `RestraintOutcome`:
`v`, `m`, the effective pickup, the outcome and the margin of each of the
two comparisons, and which of them decides. `pass` and `marginPercent` of
the configuration are those of the deciding comparison (section 10.2), and
the most restrictive configuration (section 7) is found with that margin:
under `atCalculatedVoltage` the voltage, and with it `m`, differs from
configuration to configuration. `OptionResult.restraint` repeats the
outcome of the governing configuration. Where the restraint data are not
entered, `v`, `m`, the effective pickup and the outcome at the option's
voltage are absent.

### 13.2 51V-C

[Std] Options 3 and 6: the control voltage must be less than 75 % of the
generator bus voltage, the bus voltage being `1.0 x V_nom x ratio chain`.
The control voltage is converted to primary kV line-to-line (section 11.2)
and compared. The overcurrent pickup is reported as informational and is not
tested. The result does not depend on the operating configuration.

Under a current option that an override elects for a 51V-C (sections 9.2
and 16.4) the element is compared by its pickup, `I_pickup > I_lim`, like
a 51. The pickup is then the tested setting and the control voltage is
reported as informational.

## 14. Time characteristics, Option 5b and the capability curve

### 14.1 Operating time

`M = I / I_pickup`. For `M <= 1` the element does not operate; a multiple
equal to 1 by the rule of section 10.2 is at pickup. `TD` is `timeDial`.
Where the pickup band of an element lies above its setting (a trip unit:
no trip below 1.05 times the setting), the published curve is drawn
against the setting or against the current at which the unit picks up,
as its manufacturer chose; the element says which by an input, and the
multiples of a time that is read are counted accordingly (section 14.2).
Every field of a curve has a hard range (section 19.3, item 9), and inside
the ranges every operating time of this section is a finite number.
[Tool] A time dial of 0 is a setting of some relays and a valid entry.
Every formula with `TD` then gives 0 s: the element operates without delay
at every current above pickup, the faster side. It is read like an element
with a definite time of 0 s: it is not time-delayed, and its time
tolerance is not read (sections 14.2 and 14.4).

| Family | Operating time in seconds |
| --- | --- |
| `definiteTime` | `definiteTimeS` for `M > 1`. An entered 0 is instantaneous; not entered is a missing input wherever an operating time is needed. An `instantaneous50` or `tripUnitInstantaneous` element without a curve operates in 0 s. The family belongs to the kind `instantaneous50` and to the trip unit kinds, never to `time51` (section 9.1). |
| `ieeeModeratelyInverse` | `TD x (0.0515 / (M^0.02 - 1) + 0.114)` |
| `ieeeVeryInverse` | `TD x (19.61 / (M^2 - 1) + 0.491)` |
| `ieeeExtremelyInverse` | `TD x (28.2 / (M^2 - 1) + 0.1217)` |
| `iecStandardInverse` | `TD x 0.14 / (M^0.02 - 1)` |
| `iecVeryInverse` | `TD x 13.5 / (M - 1)` |
| `iecExtremelyInverse` | `TD x 80 / (M^2 - 1)` |
| `iecLongTimeInverse` | `TD x 120 / (M - 1)` |
| `iecShortTimeInverse` | `TD x 0.05 / (M^0.04 - 1)` |
| `selU1` | `TD x (0.0226 + 0.0104 / (M^0.02 - 1))` |
| `selU2` | `TD x (0.180 + 5.95 / (M^2 - 1))` |
| `selU3` | `TD x (0.0963 + 3.88 / (M^2 - 1))` |
| `selU4` | `TD x (0.0352 + 5.67 / (M^2 - 1))` |
| `selU5` | `TD x (0.00262 + 0.00342 / (M^0.02 - 1))` |
| `geIac...`, `geAnsi...` | `TD x (A + B/(M - C) + D/(M - C)^2 + E/(M - C)^3)`, constants below |
| `i2t` | `definiteTimeS x (referenceMultiple / M)^2`. `definiteTimeS` is greater than 0 here: an `i2t` curve is a time curve, and a time of 0 s is refused (`value-out-of-range`, section 19.3, item 4), never read as an instantaneous element. |
| `parametric` | `TD x (a / (M^p - 1) + b)` |
| `custom` | Between the first and the last multiple of `points`: straight lines between the points on log-log axes. For `1 < M <` the first multiple: the time of the first point. For `M >` the last multiple: 0 s. Rules below. |

| Family | A | B | C | D | E |
| --- | --- | --- | --- | --- | --- |
| `geIacInverse` | 0.2078 | 0.8630 | 0.8000 | -0.4180 | 0.1947 |
| `geIacVeryInverse` | 0.0900 | 0.7955 | 0.1000 | -1.2885 | 7.9586 |
| `geIacExtremelyInverse` | 0.0040 | 0.6379 | 0.6200 | 1.7872 | 0.2461 |
| `geIacShortInverse` | 0.0428 | 0.0609 | 0.6200 | -0.0010 | 0.0221 |
| `geAnsiModeratelyInverse` | 0.1735 | 0.6791 | 0.8000 | -0.0800 | 0.1271 |
| `geAnsiNormallyInverse` | 0.0274 | 2.2614 | 0.3000 | -4.1899 | 9.1272 |
| `geAnsiVeryInverse` | 0.0615 | 0.7989 | 0.3400 | -0.2840 | 4.0505 |
| `geAnsiExtremelyInverse` | 0.0399 | 0.2294 | 0.5000 | 3.0094 | 0.7222 |

The IEEE constants are those of IEEE C37.112 and the IEC constants those of
IEC 60255-151. The SEL and GE constants are manufacturer data and are to be
verified against the instruction manuals before the engine is released
(section 23).

Custom curves [Tool]. The points are all that is known of the curve, and
the curve is never read as slower than they state:

1. Between pickup and the first point the time of the first point is held.
   An inverse-time element is slower there, so the held time is the earlier
   one. The range is never read as "no operation": above pickup every
   element has a finite operating time.
   `custom-curve-starts-above-pickup` (Warning) is raised on an element
   whose `points` or `pointsLower` start above 1.1 times pickup.
2. Above the last point the curve is not extrapolated, and the time of the
   last point is not held, because an inverse-time element is faster there:
   the element is taken to operate without delay (0 s).
   `custom-curve-too-short` (Warning) is raised when the current of a test
   lies above the last point: for Option 5b, `I_cap(just before tau)` at a
   test time, by either sum of section 14.3 (both tests are made, section
   14.4); for the check of Exclusion 7, the current of the check. It
   names the largest multiple of pickup that was needed. Entering the
   curve up to that multiple removes the assumption. A multiple equal to
   the last multiple (section 10.2) is at the point and reads its time.
3. `pointsLower` is read by the same rules (section 14.2). It states the
   fastest times of the relay and is nowhere slower than `points`: over
   the multiples that both lists cover, at the multiple of every point of
   either list, the time read from `pointsLower` is not greater than the
   time read from `points`. A list that is slower is refused
   (`value-out-of-range` at `function.curve.pointsLower`, section 19.3,
   item 4) and is not read as entered: it would lengthen every fastest
   time, and it is an entry error, most often the two lists exchanged.
   Outside the common multiples nothing is compared, because there one of
   the two lists is read by rule 1 or 2, which says nothing about the
   relay.
4. A list without a point is a list that is not entered (section 19.3,
   item 3). `points` without a point is a missing input wherever the
   operating time of a `custom` curve is needed; `pointsLower` without a
   point says that no fastest points are entered, and the time tolerance
   is applied to `points` (section 14.2).

A test can therefore fail because a curve was entered too short, and never
pass because of it.

### 14.2 Tolerances

Used by Option 5b and by the checks of Exclusions 6 and 7; not applied to
the pickup comparison of the other options (section 10.2).

- Lowest pickup: `I_low = I_pickup x (1 - minusPercent/100)` (`percent`) or
  `I_pickup x noTripMultiple` (`band`).
- Fastest operating time at a current `I`:
  `t_low(I) = max(0, t(I / I_b) x (1 - minusPercent/100) - minusSeconds)`,
  with `I_b` the smaller of `I_low` and `I_pickup`. `t_low` is infinite
  for `I <= I_low` and finite for every `I > I_low`.
- The base `I_b`. With a tolerance in percent, and with a band whose
  `noTripMultiple` is not above 1, `I_b = I_low`: the curve moves down
  with the pickup. With a band above the setting (`noTripMultiple`
  greater than 1, as trip units state it: no trip below 1.05 times the
  setting, trip above 1.20 times) the element operates only above
  `I_low`, and what its published curve is drawn against depends on the
  manufacturer [owner, 2026-12-28]. The user enters it in
  `pickupTolerance.curveMultiplesOf`: `setting` (multiples of the
  setting, `I_b = I_pickup`) or `pickupCurrent` (multiples of the current
  at which the unit picks up, `I_b = I_low`, the lowest such current).
  [Tool] The entry has no default. It is read where the band lies above
  the setting and a time is read from a curve whose time depends on the
  current (every family but `definiteTime`; an element without a curve
  has no such time): by Option 5b, by the time checks of Exclusions 6
  and 7 and by the series of the time-current plot. Not entered there,
  it is a missing input at its own path, of the kind `choice`: Option 5b
  is `missingInputs`, and a claimed Exclusion 6 or 7 leaves the element
  `Incomplete` (section 15, rule 4). Where the band does not lie above
  the setting, or no time of the curve depends on the current, the entry
  is not read and not asked for; one that is made there is kept and
  changes nothing. While the curve or the low side of the band is itself
  not entered, that is the missing input and this entry is not asked
  for yet. Neither reading is taken in place of the entry: in multiples
  of `I_low` the whole curve lies at higher currents and every time is
  longer, for an `i2t` curve by the factor `noTripMultiple^2`, so that
  reading taken for a curve drawn against the setting would favour
  Option 5b and the checks of Exclusions 6 and 7, and the other taken
  for a curve drawn against the pickup current would fail an element on
  a curve it does not have. The entry is a selection made through an
  input (section 22.3, `curve-multiples-of`). Example: `i2t` with 5 s
  at 6 times a setting of 1000 A, band 1.05 / 1.20, no time tolerance.
  `I_low` = 1050 A. With `setting` the fastest time at 6000 A is 5 s,
  and `I_op(2 s)` of section 14.4 is 9487 A; with `pickupCurrent` they
  are 5.51 s and 9961 A (kernel test
  `a_band_above_the_setting_asks_what_the_curve_is_drawn_against`).
- For a `custom` curve with `pointsLower`, the time is read from
  `pointsLower` at `I / I_pickup` by the rules of section 14.1 (the time
  of its first point at every lower multiple, 0 s above its last point;
  with a band above the setting at `I / I_b`, the entry
  `curveMultiplesOf` deciding for both lists alike),
  and the time tolerance is applied to it like to every other time:
  `t_low(I) = max(0, t_lower(I / I_pickup) x (1 - minusPercent/100) - minusSeconds)`
  for `I > I_low`. [Tool] Both terms of the time tolerance are required
  beside `pointsLower` as beside every time curve, and an entered term is
  never left out. A list that already states the fastest times of the
  relay has both terms entered as 0. Example: fastest points (2, 8 s) and
  (4, 2 s), 5 % and 0.05 s: at 3 times pickup the list gives 3.556 s and
  `t_low` = 3.556 x 0.95 - 0.05 = 3.328 s.
- Both parts of the time tolerance are applied together [Tool:
  manufacturers state "x % and y ms" or "x % or y ms, whichever is
  greater"; applying both gives the earlier time for either wording].
- [Tool] None of the values on the favourable side has a default. They are
  the low side of the pickup tolerance (`pickupTolerance.minusPercent` in
  the form `percent`, `pickupTolerance.noTripMultiple` in the form `band`)
  and both terms of the time tolerance (`timeTolerance.minusPercent` and
  `timeTolerance.minusSeconds`); with a band above the setting the entry
  `pickupTolerance.curveMultiplesOf` stands beside them. A value that is not entered is a missing
  input at its own path (at `pickupTolerance` or `timeTolerance` when the
  whole object is absent; an object that is present without any value
  lists each of its values) and is never read as zero: read as zero it would
  raise `I_low` or `t_low` and favour Option 5b and the checks of
  Exclusions 6 and 7. Option 5b is then `missingInputs`; a claimed
  Exclusion 6 or 7 leaves the element `Incomplete` (section 15, rule 4). An
  entered 0 (for `noTripMultiple`: 1) is a value and states that the
  element has no tolerance on that side; a manufacturer who states one term
  of the time tolerance has the other entered as 0. Fixture
  `v20-tolerance-not-entered`.
- `plusPercent` and `mustTripMultiple` are read only by the upper tolerance
  series of the time-current plot (section 17.5) and by the rule between
  fields of section 19.3. Not entered: the series is not drawn.

### 14.3 Capability of the resources

[Std] Option 5b: the overcurrent element shall be set to operate so as not
to infringe upon the resource capability, including the Reactive Power of
static or dynamic reactive devices (Figure A).

1. `V` = the Option 5 voltage at the relay location, `1.0 x V_nom x ratio
   chain`.
2. For each in-service asynchronous resource `k` behind the element:
   `I_k = 1000 x MVA_b / (sqrt(3) x V)` and `m_k(t)` = the multiple of its
   capability curve at time `t` (`step`: the multiple of the last point at
   or before `t`; `logLog`: straight lines between points on log-log axes,
   the first interval as a step). The interpolation entered for a curve is
   listed in the basis record as a selection made through an input
   (section 22.3).
3. Two sums over the resources and the reactive devices behind are
   calculated, whichever is selected:

   ```
   I_arith(t) = sum(m_k(t) x I_k) + sum(1000 x ratedMvar / (sqrt(3) x V))
   S_vec(t)   = sum(m_k(t) x MVA_b,k x (pf_k + j sin(acos(pf_k)))) + j sum(ratedMvar)
   I_vec(t)   = 1000 x |S_vec(t)| / (sqrt(3) x V)
   ```

   Which of them is `I_cap(t)` is the compliance choice `capability-sum`
   (section 22.2), stored in `study.capabilitySum`. Its question: "Option
   5b: how are the capabilities of the resources and reactive devices
   behind the element added?"

   | Option of the choice | `I_cap(t)` | |
   | --- | --- | --- |
   | `vectorAtRatedPowerFactor` | `I_vec(t)`: the complex powers added, each resource at its rated power factor, the reactive devices as Reactive Power | the default |
   | `arithmetic` | `I_arith(t)`: the current magnitudes added | the more conservative option |

   [Ex] The vector sum is the method of the standard's Option 5b example
   (Eq. 71 to 76): three resources of 40 MVA at 0.85 power factor and
   20 Mvar of static compensation give `102.0 MW + j83.2 Mvar = 131.6 MVA`
   and 3470 A at 21.905 kV (the standard prints 3473 A from rounded
   values). The default reproduces the example. [Tool] The arithmetic sum
   is the upper bound, reached with every contribution in phase. It is
   never below the vector sum (3690 A on the example, 6.35 % higher), so
   `arithmetic` can fail an element that the default passes and never the
   reverse. The text of the guidelines for Option 5b (page 42) speaks of
   "summing the total current capability"; `arithmetic` is the literal
   reading of that text, and the passage of the choice cites it.

   A field that is not entered takes the default and is reported as
   "default of the software"; an entered value, also
   `vectorAtRatedPowerFactor`, is reported as "selected by the user".
   Both sums are reported at the limiting time of the sum in effect
   (`CharacteristicOutcome.capabilityArithmetic`, `capabilityVector`).
   The basis entry `choice:capability-sum` lists every element with a
   calculated Option 5b.
4. A curve is valid when it has a reference, starts at time 0, has strictly
   increasing times, non-increasing multiples and no multiple below 1.0;
   otherwise `capability-curve-invalid` and Option 5b is `invalidInputs`.
   [Tool] `I_k` is the current of the resource at its MVA basis, which it
   delivers continuously. A capability below that current would let an
   element pass that operates at the rated output of the resource (40 MVA,
   1054 A: a curve that falls to 0.9 gives 949 A and a pickup of 960 A
   would meet the test). A manufacturer curve on another base is converted
   to the basis current before it is entered
   (register entry `capability-in-multiples-of-basis-current`). A curve
   without a point is a curve that is not entered: a missing input, and
   Option 5b is `missingInputs` (section 14.4).

### 14.4 The Option 5b test

Option 5b is in the cell of the application `asyncGenerator` alone
(section 9.2): the relay of a feeder, whose `B` is smaller than `Z`
(section 6). The relay that carries the whole plant has the application
`gsuAsync` and no Option 5b, however finely the plant is drawn. [Std]
Table 1 gives the relays on the generator side of the GSU Options 10 to
12 and no capability alternative. Elsewhere, also on the relay that
carries the whole plant, Option 5b is evaluated only under an override
that selects `application = asyncGenerator` with its reason (section
16.4).

The option is `available` when: the element is of the family `current`;
at least one asynchronous resource behind it is in service, and every one
of them has a valid capability curve; the low side of `pickupTolerance` is
entered (section 14.2); for a time-delayed element `curve` and both terms
of `timeTolerance` are entered, also beside `pointsLower`. A missing curve
never counts as a flat capability, and a tolerance that is not entered
never counts as zero: the option is then `missingInputs`. [Tool] A
configuration is evaluated only with a unit behind the element in service
(section 7, item 8). Where none of the units in service is an asynchronous
resource, as can happen under an override, there is no capability to test
against, and no field in which the user could enter one. The option is
then `notAvailable`, whatever else is missing: that configuration is
listed with `calculated = false`, and `availabilityReason` says that no
asynchronous resource behind the element is in service in it
(section 10.1). The option is never met against the reactive devices
alone or against nothing: that would be a test which almost every
setting passes.
A 51V-R is tested with its pickup setting; the choice
`restrained-overcurrent-voltage` does not act on Option 5b (section 13.1).

Because the capability does not increase with time, the resources can
deliver the current `I_cap` just before a time `tau` continuously for the
whole time `tau`. The element does not infringe when it cannot operate
within `tau` at that current, for every `tau` up to 900 s.

Test times: every breakpoint time of the summed capability greater than 0
and not greater than 900 s; 900 s; and, between every two consecutive
points `t_a < t_b` of a curve entered as `logLog`, 16 further times equally
spaced in `log(t)` inside the interval, `t_a x (t_b / t_a)^(k/17)` for
`k` = 1 to 16, those above 900 s left out. The first interval of a curve
starts at time 0, is read as a step (section 14.3) and has no further
times. The 16 times are taken in each interval of each curve, not of the
sum: a curve is a straight line on log-log axes between its own points
only. "Just before `tau`" is the limit of `I_cap(t)` as `t` rises to
`tau`. With `step` interpolation these test times are exact; with
`logLog` they are a sampling.

For each test time, `I_op(tau)` is the least upper bound of the currents `I`
with `t_low(I) > tau`: the element cannot operate within `tau` below it. The
clearance is

```
clearancePercent = 100 x ( min over tau of I_op(tau) / I_cap(just before tau) - 1 )
```

limited to 999. The option is met when the clearance is greater than 0, that
is when `I_op(tau) > I_cap(just before tau)` at every test time. With the
base `I_b` of section 14.2, `I_op(tau)` is `I_low` or, where it is larger,
`I_b` times the multiple at which the fastest time passes `tau`. A fastest
time equal to `tau`, and currents that are equal, are equality by the
rule of section 10.2: the element can then operate within `tau`, and a
clearance of 0 does not meet the option. The limiting time and current are
reported (`CharacteristicOutcome.limitingTimeS`, `limitingCurrent`): the
test time at which the ratio is smallest and `I_cap` just before it. Of
several test times with the same ratio the earliest is the limiting time.

Where the element cannot operate within any test time at any current
(`I_op` has no bound at every `tau`: a definite time of 1000 s), no ratio
exists. The clearance is then the limit, 999, the option is met, and the
limiting time is the end of the test, 900 s, with `I_cap` just before
900 s as the limiting current.

The test ends at 900 s [Tool: Figure A assigns longer times to Exclusion 7].
For each configuration the test is made with the resources in service.

The test is made twice in each configuration: with the sum in effect and
with the other sum of the choice `capability-sum` (section 14.3). The
reported clearance, limiting time and limiting current, and the outcome
of the option, are those of the sum in effect. The second test serves one
purpose: when the outcome of Option 5b (met in every configuration, or
not) differs between the two sums, `choice-changes-outcome` (Warning) is
raised on the element (section 10.3).

## 15. Exclusions

An exclusion is claimed with `ProtectionElement.exclusion`. Exclusion 8 is
stated on the trip unit. The engine checks what the model lets it check; for
the rest it requires the entity's justification and evidence and reports the
claim as "claimed, not verified by the tool" [Tool:
register entry `exclusions-claimed-not-verified`]. Every claim, and every trip
unit stated non-adjustable, is an entry of the basis record (key
`exclusion:<elementId>`, section 22).

| Exclusion | Applies to | Check | Outcome |
| --- | --- | --- | --- |
| 1, 2, 4, 5 | any element | Not checkable. `justification` and `evidenceReference` are required. | Both entered: `Excluded`, check `notCheckable`, `exclusion-not-verified` (Info). Either empty: `Incomplete`, the empty field is a missing input. |
| 3 | an instantaneous overcurrent element (50) | `supervisedElement` names the supervised element: another element, of type distance, fed from the same current transformers as the claiming element (the same set of cut devices, section 5.2). A missing name is a missing input; a name that is no element, the claiming element itself, not a distance element or an element on other CTs raises `supervised-element-invalid`. | The named element is enabled and its status is `Compliant`, by the tool or by an override (rule 9): `Excluded`, check `verified`, `exclusion-3-supervision-not-verified` (Info). Any other status of the named element: check `failed`, the element is evaluated as a 50. Rules 8 and 9. |
| 6 | a 51 element, application `syncGenerator`, curve family extremely inverse (`ieeeExtremelyInverse`, `iecExtremelyInverse`, `selU4`, `geIacExtremelyInverse`, `geAnsiExtremelyInverse`, or `parametric` with `p = 2`) | With `I_r = sum of 1000 x nameplateMva / (sqrt(3) x ratedKv)` of the synchronous units behind: (a) `I_low >= 1.15 x I_r`; (b) `t_low(2.18 x I_r) >= 7 s`. Needs the curve, the low side of `pickupTolerance` and both terms of `timeTolerance` (section 14.2; zero is a valid entry, not entered is a missing input). | Both hold: `Excluded`, check `verified`. Otherwise `failed`: the element is evaluated. A curve of another family is no failed check: rule 2. |
| 7 | a time-delayed overcurrent element (51, 67 time, long-time, short-time, and a 50 or 67 instantaneous with a definite time delay greater than 0), wherever it is applied | `t_low(I) >= 900 s` at `I` = the largest `I_lim` among the available options of the element. Needs the curve, the low side of `pickupTolerance`, both terms of `timeTolerance` (section 14.2; zero is a valid entry, not entered is a missing input) and at least one available option. | Holds: `Excluded`, check `verified`. Otherwise `failed`: the element is evaluated. |
| 8 | every element of a trip unit with `nonAdjustable = true` | Statement on the trip unit. | `Excluded`, check `notCheckable`. A claim of Exclusion 8 on an element raises `exclusion-8-not-claimable`. |

[Std] Exclusion 7 reads "Protection systems that detect overloads and are
designed only to respond in time periods which allow an operator 15
minutes or greater to respond to overload conditions". It names no
equipment, so the claim is open to a time-delayed overcurrent element at
any location; what the tool checks is the time.

Rules:

1. `justification` is required for every claim: the purpose of a protection
   (start-up only, overload protection, supervision) cannot be read from a
   diagram. `evidenceReference` is required for Exclusions 1, 2, 4 and 5.
   An empty required field makes the element `Incomplete`.
2. A claim on an element of the wrong type or location (column "Applies
   to") raises `exclusion-not-applicable-to-element` (`Incomplete`). For
   Exclusion 6 the column includes the curve: a claim on a 51 whose curve
   is not of an extremely inverse family (a definite time, a very inverse
   curve, a `custom` curve) is a claim on the wrong element. The checks
   (a) and (b) are not made for it, and it is never evaluated as a failed
   check, which would set the claim aside without saying why.
3. A failed check raises `exclusion-check-failed` (Warning); the claim is
   set aside, the element is evaluated under its options and the exclusion
   result stays in the output with `effective = false`.
4. Missing inputs of a check (curve, tolerances) make the element
   `Incomplete`; they are listed as missing inputs.
5. Exclusion 3 is evaluated after all distance elements. The comparisons of
   Exclusions 6 and 7 are not strict: the text reads "no faster than" and
   "15 minutes or greater". A lowest pickup equal to `1.15 x I_r`, and a
   fastest time equal to 7 s or to 900 s, hold the condition (equal by the
   rule of section 10.2). [Tool] The time checks read `t_low` at one
   current: `2.18 x I_r`, or the largest `I_lim`. Below `I_low` the
   element does not operate at that current and the check holds. At a
   current equal to `I_low` the check does not hold: the element is at its
   lowest pickup there, and a boundary counts against the claim, as a
   pickup equal to its limit does not meet an option. Example: a definite
   time of 10 s on a pickup whose `I_low` is 4750 A, largest `I_lim`
   4750 A: Exclusion 7 fails; with `I_lim` = 4749 A it holds.
6. An excluded element has no verdict and no governing option. Its options
   are still calculated and listed for information where the inputs allow
   (Exclusion 7 needs their limits). An option that lacks an input is
   `missingInputs` and lists what it lacks, like the option of any other
   element (section 10.1); such an input is not required
   (`MissingInput.required` is false), because the element is excluded
   without it. This holds also for the elements of a trip unit stated
   non-adjustable whose settings are not entered. The checks made are
   reported in `ExclusionResult.checkDetail`. On an element with an
   override of kind
   `calculation` that needs a reason (section 16.4) the checks of
   Exclusions 6 and 7 are made in the run with the override: with the
   application and the units in effect and with the limits of that run.
   `checkDetail` then says "checked with the user's override in
   effect" and quotes the reason, as rule 9 does for Exclusion 3, and
   section 17.2, rule 2, says how the element is counted.
7. A check that reads a `custom` curve outside its points uses the rules of
   section 14.1 (the time of the first point below it, 0 s above the last
   point). The check can fail for that reason and never hold for it; the
   element is then evaluated and `custom-curve-too-short` or
   `custom-curve-starts-above-pickup` says why. The time tolerance is
   applied in both checks to the time of every curve, a time read from
   `pointsLower` included (section 14.2).
8. Exclusion 3, what is checked. [Std] The exclusion covers "phase fault
   detector relay elements employed to supervise other load-responsive
   phase distance elements ... provided the distance element is set in
   accordance with the criteria outlined in the standard". [Tool] The tool
   checks the proviso and one necessary condition of the supervision: the
   named distance element is fed from the same current transformers, and
   its status is `Compliant`. A compliant distance element of another relay
   at another location excludes nothing (`supervised-element-invalid`,
   Error: the element is `Incomplete`, never `Excluded`). That the fault
   detector is employed to supervise the named element, and does nothing
   else, cannot be read from the model: it rests on `justification`, the
   check `verified` stands for the proviso only, and
   `exclusion-3-supervision-not-verified` (Info) says so on every element
   that Exclusion 3 excludes. `ExclusionResult.supervisedElement` reports
   the named element, whether it is valid, and its status and status code.
9. Exclusion 3, status of the supervised element. Only `Compliant` holds
   the exclusion: the distance element meets an option. It holds in each
   of these cases:

   | The supervised element is `Compliant` | `ExclusionResult.supervisedByOverride` |
   | --- | --- |
   | by the tool's own derivation, an elected option inside the derived cell included (section 10.3), also when its basis holds an entry that extends Table 1 (`ElementResult.extendsTable1`) | `false` |
   | with an override of kind `calculation` that needs its reason (section 16.4): the verdict is counted as compliant by override (section 17.2) | `true`; `checkDetail` says "the supervised element is compliant by the user's override" and quotes the reason |

   Every other status fails the check: `NonCompliant`; `Incomplete`;
   `NotSupported` (the tool calculated nothing for the distance element);
   `EntityEvaluated` (not a finding of the tool); `NotApplicable`, by a
   statement of the user (`not-subject-by-statement`) or by the tool,
   and `Excluded` (the distance element is itself not set against the
   criteria); and a disabled element. The fault detector is then
   evaluated as a 50, so nothing leaves the study on the strength of an
   element whose own result is open. Fixture `v26-supervised-element`.

## 16. Statuses

An enabled element has exactly one of seven statuses. `Compliant` and
`NonCompliant` are *verdicts*: a setting was compared with a limit. The
other five say why there is no verdict: `Incomplete`, `NotSupported`,
`EntityEvaluated`, `Excluded`, `NotApplicable`.

Spelling. This document writes a status by its name in the type `Status`,
as above, so that it is not read as the count or the field of the same
word (`summary.notSupported`, `ElementResult.notSupported`). In the JSON
of a result a status is `compliant`, `nonCompliant`, `incomplete`,
`notSupported`, `entityEvaluated`, `excluded` or `notApplicable`. Every
other enumerated value is written here as it is serialised, for example
the option state `missingInputs`.

### 16.1 Procedure

The status of an element is decided by the first rule that applies. *The
override* is `ProtectionElement.elementOverride` (section 16.4). For an
element with an override that needs a reason the procedure is run twice:
without the override and with it (note 1).

| # | Condition | Status | `statusCode` |
| --- | --- | --- | --- |
| 1 | `enabled` is false | `NotApplicable` (not counted in `summary.total`) | `element-disabled` |
| 2 | The override of the element is invalid (`override-invalid`), or one of its required fields is empty (section 16.4, rule 5) | `Incomplete` | `model-error`; `inputs-missing` |
| 3 | Override of kind `notSubject` | `NotApplicable` | `not-subject-by-statement` |
| 4 | Override of kind `ownEvaluation` (admissible when the procedure without it ends in `Incomplete` or `NotSupported`; otherwise `override-invalid`, rule 2) | `EntityEvaluated` | `own-evaluation` |
| 5 | An Error on the element's own record (its settings, kind, inputs, CTs, VTs, exclusion claim); or a current input cannot be resolved or has no CT (section 5.1) | `Incomplete` | `model-error`; `inputs-missing` |
| 6 | An Error of the derivation concerns the element (section 18, scope rule 1), and the override is not self-contained | `Incomplete` | `model-error` |
| 7 | The reason `generation-behind-uat` is raised (section 16.3), and the override is not self-contained | `NotSupported` | `not-supported` |
| 8 | Row 1 of section 6, no application selected by an override | `NotApplicable` | `low-side-uat` |
| 9 | Row 5 of section 6, no application selected by an override | `NotApplicable` | `no-generating-unit-behind` |
| 10 | Direction rules of section 9.1; for a distance element directional toward generation only when section 12.1 finds that it cannot operate for exported load | `NotApplicable` | `directional-toward-generation`, `directional-away-from-uat` |
| 11 | The trip unit is non-adjustable, or an exclusion is claimed and holds (section 15) | `Excluded` | `exclusion-8`; `exclusion-1` to `exclusion-7` |
| 12 | A "not supported" reason is not lifted (section 16.3) | `NotSupported` | `not-supported` |
| 13 | A claimed exclusion lacks a required statement or an input of its check; or the verdict of section 10.3 is `Incomplete` | `Incomplete` | `inputs-missing` |
| 14 | Otherwise | the verdict: `Compliant` or `NonCompliant` | `meets-option`, `does-not-meet-elected-option`, `meets-no-option` |

Notes:

1. *The two runs.* An override needs a reason unless it is an election
   (section 16.4). An election inside the derived cell is not an override
   in this table: the procedure is run once, and "selected by an override"
   and "self-contained" do not hold for it. For an element with an override
   that needs a reason the procedure is run twice. The run *without the
   override* evaluates the element as if `elementOverride` were not
   entered; rules 2 to 4 do not apply in it, and its outcome is reported in
   `overrideResult.withoutOverride`. The run *with the override* gives the
   status of the element. A disabled element is not evaluated (rule 1) and
   has no second run.
2. Rule 2. The code is `model-error` when `override-invalid` is raised;
   otherwise `inputs-missing`, with a required missing input at the empty
   field. An invalid or unfinished override decides whatever else is
   entered: it is never applied in part.
3. Rules 3 and 4 come before the Errors of rules 5 and 6, so that an
   element the tool cannot place or read is never a dead end:
   `withoutOverride` shows the status and the Errors the tool found. The
   admissibility of an own evaluation (rule 4) is read from the run
   without the override.
4. Worst-first order used for roll-ups: `NonCompliant`, `Incomplete`,
   `NotSupported`, `EntityEvaluated`, `Compliant`, `Excluded`,
   `NotApplicable`.
5. Rule 5. The code is `model-error` when an Error decides, and the Error
   is the first entry of the element's diagnostics; it is `inputs-missing`
   when a current input cannot be resolved or has no CT. An Error on the
   element's own record decides whatever the override of kind
   `calculation` holds: also a self-contained override is calculated from
   the settings and the instrument transformers of the element.
6. Rules 6 and 7. A self-contained override (section 16.4) sets the Errors
   of the derivation aside and lifts the reason `generation-behind-uat`:
   its limit uses nothing of the topology. The Errors and the reason stay
   in the result of the element and are reported under `withoutOverride`.
7. `NotApplicable` always carries a code that names the rule. A defect of
   the drawing never leads to it by the tool's own determination: rules 6
   and 7 come before rules 8 and 9. A unit that is drawn and not connected
   is an Error on every enabled element (`generating-unit-not-connected`,
   rule 6), and a unit that reaches the grid only with the UATs joined is
   a reason on every enabled element (rule 7), so no element is declared
   without generation behind it while a drawn unit is not placed.
   `NotApplicable` by a statement of the user is rule 3 and no other;
   it is counted in `summary.notApplicableByStatement` as well as in
   `summary.notApplicable`, so that a report shows how many elements left
   the study by statement (section 17.2).
8. Rules 8 to 10. "An application selected by an override" means that
   `elementOverride.application` is entered in an override of kind
   `calculation`; rows 1 and 5 of section 6 then no longer decide the
   status. Rule 10 reads the class as sections 5.5, 8.1 and 9.1 give it.
   An element without a class (row 3 of section 6 that section 5.3 does
   not evaluate, and no application selected by an override) passes on to
   rule 11.
9. Rules 11 to 13. An exclusion that holds takes the element out whatever
   the arrangement (rule 11). Rule 12 comes before rule 13: while a reason
   is not lifted, every option of the element is `notAvailable` and none is
   calculated (section 10.1), and the status names that cause and not the
   missing verdict.
10. `EntityEvaluated` is not a verdict of the tool. It is never counted as
    `Compliant` (`summary.entityEvaluated`). A verdict reached in the run
    with an override that needs a reason is shown as "Compliant (override)"
    or "Non-compliant (override)" and is counted apart from the verdicts
    the tool determined (section 17.2).
11. A programmed CT or VT ratio that differs from the installed ratio
    decides no status and never makes an input missing, whatever the stated
    source of the installed ratio. The verdict of rule 14 is formed on the
    installed ratio at once (section 11.3, item 4). `ct-ratio-mismatch` or
    `vt-ratio-mismatch` is raised, and where the source of the installed
    ratio is `unverified` the Warning `ratio-mismatch-unverified` as well,
    on the element, once per input; its message names the CT or VT, both
    ratios and the field where the source is stated. The verdict is the
    tool's own and is counted as such (section 17.2). The stated source is
    listed in the basis record as a selection made through an input, in
    the state `unverified` (section 22.3), so that the report shows on
    which value the verdict rests. No verdict is formed for a combination
    of ratios.

### 16.2 Status codes

| `statusCode` | Status | Condition |
| --- | --- | --- |
| `meets-option` | `Compliant` | The setting meets the governing option. |
| `does-not-meet-elected-option` | `NonCompliant` | The setting does not meet the elected option. |
| `meets-no-option` | `NonCompliant` | No option elected; the setting meets none of the available options. |
| `inputs-missing` | `Incomplete` | No option can be calculated, or the elected option cannot; a current input cannot be resolved or has no CT; a required statement of an exclusion claim or a required field of the override is empty. |
| `model-error` | `Incomplete` | An Error diagnostic concerns the element (section 18, scope rule 1), `override-invalid` included; it is the first entry of the element's diagnostics. |
| `exclusion-1` ... `exclusion-8` | `Excluded` | Section 15. `exclusion-3`: the supervised distance element is fed from the same current transformers and is `Compliant`. |
| `element-disabled` | `NotApplicable` | The element is not enabled. |
| `not-subject-by-statement` | `NotApplicable` | The user states, with a reason, that the element is not subject to PRC-025 (override of kind `notSubject`, section 16.4). The tool does not verify the statement. |
| `no-generating-unit-behind` | `NotApplicable` | No generating unit behind (row 5 of section 6). |
| `low-side-uat` | `NotApplicable` | On the low-voltage side of a UAT (row 1 of section 6). |
| `directional-toward-generation` | `NotApplicable` | Directional toward the generating units; a distance element only when its characteristic cannot operate for exported load. |
| `directional-away-from-uat` | `NotApplicable` | UAT element directional away from the transformer. |
| `not-supported` | `NotSupported` | The arrangement is outside the scope: at least one reason of section 16.3 is not lifted. Nothing is calculated. |
| `own-evaluation` | `EntityEvaluated` | The tool gives no verdict of its own and the user records an evaluation made outside the tool (override of kind `ownEvaluation`, section 16.4). |

The individual codes `exclusion-1`, `exclusion-2`, `exclusion-3`,
`exclusion-4`, `exclusion-5`, `exclusion-6`, `exclusion-7` and `exclusion-8`
are separate entries of `catalog().statusCodes`. The catalogue holds 21
status codes.

Status codes, diagnostic codes, "not supported" codes and the ids of the
compliance choices are closed sets. In Rust they are the enums
`StatusCode`, `DiagnosticCode`, `NotSupportedCode` and `ChoiceId`, exported
to TypeScript as unions of the kebab-case texts; each enum and its table in
`catalog()` are generated from one list, so a code cannot exist in a result
and not in the catalogue.

### 16.3 Not supported

[Std] Attachment 1 states that Table 1 does not directly address every
arrangement (multiple-winding transformers, multiple lines). The tool
answers in one of two ways and does not guess (section 1.1, principle 4).

- Where it calculates beyond the literal rows of Table 1, the element
  receives its verdict and carries the mark "extends Table 1" with an entry
  of the basis record (section 22.1). The cases: a three-winding GSU or
  collector transformer on the path to the grid (sections 5.5 and 8.6); a
  row written for another relay type (section 9.2); the hybrid sum away
  from the GSU (section 6, rule 3); an element on one of several export
  paths under the default of the choice `parallel-export-paths` (section
  5.3). No review step follows.
- Where it does not calculate, the element has the status `NotSupported`,
  status code `not-supported`, with at least one reason of the closed set
  below (owner decision D6, as reshaped by the guidance of 2026-12-07).
  The cases and their messages are those of section 1.3.

The reasons are the enum `NotSupportedCode`. `catalog().notSupported` holds
one `NotSupportedInfo` for each: `code`; `title`, a short name of the
reason for lists and headings; `text`, the message to the user;
`wayForward`, the second message; `liftedBy`, what an override of kind
`calculation` must supply, as text for the dialog; `featureRequest`,
whether the feature-request sentence is shown with it. `text` and
`wayForward` are the two messages of the table of section 1.3, word for
word.

| Code | Raised when | `related` (node ids) | Lifted by an override of kind `calculation` with | `featureRequest` |
| --- | --- | --- | --- | --- |
| `parallel-paths` | The cut does not split (outcome `bothSidesReachGrid`) and section 5.3 does not evaluate the element: on one of several export paths under the option `notEvaluated`, and every other case without a split. | The devices of the cut (section 5.2), in file order. | `application` and `unitsBehind`; a generator-side application also needs `option` and `voltageKv` (section 8.1). Or a self-contained override. | true |
| `parallel-gsu` | Class `generatorSide`, the set `G` of section 8.5 holds more than one transformer and their in-service ratios are not all equal (section 6, rule 5). | The transformers of `G`, in file order. | `option` and `voltageKv`. | true |
| `no-table1-criterion` | The cell of section 9.2 is "none" for the relay type of the element and the application the tool derives (a 21 or a 51V-C at a UAT, a 51V-C at the interconnection), or for the application selected by an override. | The UATs of the element (section 5.4, item 6); none at the interconnection. | `application` and `option`, both entered and valid by rule 1 of section 16.4; generation and voltage as the stages of section 16.4 require. | false: a property of Table 1 |
| `shared-uat-feeder` | Class `uat` and more than the UAT is supplied through the same CTs (section 6, rule 4): the part behind holds a load, a reactive device, or a transformer winding other than the high-voltage winding of a transformer of role `uat`. | The UATs of the element, then the other equipment of that test, in file order; a node is named once, also a UAT of the element with another winding in the part behind. | `option` = `13a` and `load`. Or `option` = `13b`, where every UAT of the element has a usable measurement (section 9.4); the reason of the override then states that the current was measured at the CTs of the element. | true |
| `summed-inputs-different-ratio` | The element names several current inputs whose installed CT ratios differ or whose programmed CT ratios differ (section 5.1, item 4; the comparison of section 11.3, item 1). | The CTs wired to those inputs, in file order. | Nothing. The element is entered on one current input and this is recorded as an assumption (section 11.4), or an own evaluation is recorded. | true |
| `generation-behind-uat` | A generating unit reaches a grid symbol only with the UATs joined (section 5.4, item 2). Raised on every enabled element, once for each such unit. | The unit and the transformers of role `uat` named in section 5.4, item 2. | A self-contained override. | true |

`liftedBy` says in the words of the dialog what the last column but one
says by the fields of the override (section 16.4). The catalogue holds the
titles and these texts word for word:

| Code | `title` | `liftedBy` |
| --- | --- | --- |
| `parallel-paths` | Parallel paths around the element | The application and the generating units of the criterion. A generator-side application also needs the option and the voltage. Or an override that enters every quantity of the limit: the application, the option, the criterion and the voltage (for Options 3 and 6: the application, the option and the voltage). |
| `parallel-gsu` | GSU transformers in parallel with different ratios | The option and the voltage at the relay location. |
| `no-table1-criterion` | No criterion in Table 1 | The application and the option, both entered and admissible for the element (design rules, section 16.4, rule 1). The generation and the voltage are entered where the tool derives none. |
| `shared-uat-feeder` | UAT feeder that supplies other equipment | Option 13a and the criterion. Or Option 13b, where every unit auxiliary transformer of the element has a usable measurement (design rules, section 9.4). The reason of the override then states that the current was measured at the current transformers of the element. |
| `summed-inputs-different-ratio` | Summed current inputs with different CT ratios | Nothing: no override lifts this reason. The element is entered on one current input and this is recorded as an assumption (design rules, section 11.4), or an own evaluation is recorded. |
| `generation-behind-uat` | Generating unit behind a UAT | An override that enters every quantity of the limit: the application, the option, the criterion and the voltage (for Options 3 and 6: the application, the option and the voltage). |

Rules:

1. Every reason is raised on elements; there is no reason of study scope.
   `ElementResult.notSupported` lists the reasons of the element as
   `NotSupportedReason`: `code`, `text`, `wayForward`, `related` and
   `lifted`. The messages name the equipment where section 1.3 shows a
   name in braces.
2. Every reason whose condition is found is listed, whatever rule of
   section 16.1 decides the status. A condition that cannot be examined
   raises nothing: without a cut there is no outcome of the cut, and
   without a class no cell. The order of the list is the order of the
   table.
3. A reason that is not lifted makes the element `NotSupported` (rules 7
   and 12 of section 16.1). Every option of the element is then
   `notAvailable` and none is calculated (section 10.1): the tool shows no
   number for an arrangement it does not support.
4. A reason is *lifted* when a valid override of kind `calculation`
   supplies what the reason left open (last column but one of the table).
   A self-contained override (section 16.4) lifts every reason except
   `summed-inputs-different-ratio`. The element is then evaluated with the
   override, and the reason stays in the list with `lifted = true`.
5. An override that lifts a reason needs its reason, reference where
   section 16.4 requires one, author and date (section 16.4, rule 5). The
   tool requires the reason and does not read its wording: that the
   current of Option 13b was measured at the CTs of the element is the
   user's statement, printed with the result.
6. A ratio or a connection that is not entered raises no reason by
   itself: it is a missing input (sections 6, rule 5, and 11).
7. Every element that is `NotSupported` can instead be given an own
   evaluation (override of kind `ownEvaluation`, section 16.4). Its status
   is then `EntityEvaluated`, never `Compliant`.
8. No reason is raised for an arrangement the tool evaluates. Several GSU
   transformers with equal in-service ratios on one generator zone are
   evaluated without the options with a calculated voltage
   (`parallel-flow-not-determined`, sections 1.3 and 8.5).

*Feature-request contact.* It is defined in one place, the constant
`FEATURE_REQUEST_CONTACT` of `crates/engine/src/catalog.rs`. The constant
holds the address of the Issues page of the project's repository:
`https://github.com/taylorcreekbaum/prc025-tool/issues`. No e-mail
address is written anywhere in the source, the rules, the fixtures or the
report. `catalog().featureRequestSentence` returns the whole sentence,
built there from the constant: "To ask for this arrangement to be
supported, open an issue at {contact}. Issues are public: leave out plant
names and plant data." With the constant as given it reads: "To ask for
this arrangement to be supported, open an issue at
https://github.com/taylorcreekbaum/prc025-tool/issues. Issues are public:
leave out plant names and plant data." An empty constant gives an empty
sentence, and nothing is shown. The interface shows the sentence below a
reason whose `featureRequest` is true, so not below `no-table1-criterion`.
No message of the engine, no fixture, no fingerprint and no report
contains it. Changing the contact is a change of that one line. That the
constant is not empty is checked by one test marked
`#[ignore = "release check"]`. It is run only when a release is tagged and
never fails the normal test run or the continuous-integration build.

*What the user sees.* The status "Not supported" on the element and in the
roll-ups of its relay and of the study; the message; the way forward with
the button "Set override" and, where the way forward changes the model,
"Add assumption" (section 22.4), pre-filled with the equipment of
`related`; the feature-request sentence. Reasons with the same code and
the same `related` are shown once for the study, with the list of their
elements. The report prints each reason and how the user resolved it
(section 21.1), without the sentence.

### 16.4 The user's determination

Section 1.1, principle 5: whatever the tool determines for an element, the
user can replace, with a reason. One record per element holds it:
`ProtectionElement.elementOverride`, of type `ElementOverride`, `null` when
nothing is determined by the user. It has three kinds.

| `kind` | The user determines | Status of the element |
| --- | --- | --- |
| `calculation` | another calculation: the application, the option that decides, the generating units of the criterion or the criterion itself, the voltage | that of the procedure with the override (section 16.1); a verdict is shown as "Compliant (override)" or "Non-compliant (override)" |
| `notSubject` | that the element is not subject to PRC-025 | `NotApplicable`, `not-subject-by-statement` |
| `ownEvaluation` | an evaluation made outside the tool, where the tool gives no verdict | `EntityEvaluated`, `own-evaluation` |

| Field | Kind | Content |
| --- | --- | --- |
| `kind` | all | `calculation`, `notSubject` or `ownEvaluation` (`OverrideKind`). |
| `application` | `calculation` | The rows of Table 1 to use: one of the nine applications of section 6 (`Application`). |
| `option` | `calculation` | The Table 1 option that decides, for example `1b`. Under a hybrid application: the synchronous option of the pair (section 9.2, note 2). |
| `unitsBehind` | `calculation` | The generating units of the criterion: a list of node ids. |
| `load` | `calculation` | The criterion, entered (`EnteredLoad`): `criterionMw` and `criterionMvar`, the P and the Q of `S_c` in MW and Mvar, with the 115 %, 130 % or 150 % of the row included. |
| `voltageKv` | `calculation` | The voltage `V` of section 9.4, entered, in kV line-to-line. |
| `statementType` | `notSubject` | One of the four statements the standard knows (`StatementType`, below). Not entered: another reason. |
| `reason`, `reference`, `by`, `date` | all | Why; the evidence; who; when. Text. |

A field that does not belong to the kind and is entered raises
`override-invalid` (Error on the element). No entered value is ignored
silently. A field is *entered* when it is not `null`; `load` is entered
when the object is present, also with a component that is not entered. A
text field is *empty* when it holds no character other than white space.

Words used in this section:

- *The application in effect*: `application` of the override when it is
  entered; otherwise the application the tool derives (rows 4 and 6 to 11
  of section 6); otherwise none.
- *The units in effect*: the units named by `unitsBehind` when it is
  entered; otherwise the units of `B` (section 5.4, item 4).
- *The derived cell*: the cell of section 9.2 for the application the tool
  derives and the relay type of the element. There is none where the tool
  derives no application.
- *Election*: an override of kind `calculation` in which `option` is
  entered and no other field of the record apart from the four text
  fields, the option is an option of the derived cell (a pair is named by
  its synchronous option), and the element does not carry the reason
  `shared-uat-feeder`, the one reason that an option alone can lift
  (section 16.3). It is the election of owner decision D1 (section 10.3).
- An override *needs a reason* when it is not an election: every override
  of kind `notSubject` or `ownEvaluation`, and every other override of
  kind `calculation`.
- *Self-contained*: an override of kind `calculation` in which every
  quantity of the limit of its option is entered.

  | Option named | Entered |
  | --- | --- |
  | 1a to 2c, 4, 5a, 7a to 12, 13a, 14a to 19 (limits with `S_c` and `V`) | `application`, `option`, `load` and `voltageKv` |
  | 3, 6 (limit with `V` alone) | `application`, `option` and `voltageKv` |
  | 5b, 13b | never: the capability of the resources and the measured current of the UAT are read from the equipment behind the element |

  Nothing of the topology is then used: the limit comes from the entered
  values (section 9.4) and the setting from the element's own CT and VT
  ratios (section 11). Option 13a with `load` and without `voltageKv`
  takes its voltage from the UATs of the element (section 9.4) and is
  therefore not self-contained.

*Kind `calculation`.* The evaluation runs in four stages. Each stage takes
the value of the override when it is entered, otherwise the value the tool
derives, otherwise it reports a missing input that names the field of the
override.

| Stage | Derived by the tool | Replaced by | Neither |
| --- | --- | --- | --- |
| Application | section 6 | `application` | no application is in effect: an entered `option` or `unitsBehind` raises `override-invalid`, and the message asks for the application (rules 1 and 2) |
| Options evaluated | every option of the cell of the application in effect and the relay type (D1, section 9.2) | `option`: this option alone decides (section 10.3, elected option) | |
| Generation of the criterion | the units of `B` in service, per configuration (sections 5.6, 7 and 9.4) | `unitsBehind`: those of them in service, per configuration; or `load`: `S_c = criterionMw + j criterionMvar`, used in every configuration, no factor of Table 1 applied to it | missing input at `elementOverride.unitsBehind` on every option that uses generation |
| Voltage | section 8.8 for the option | `voltageKv`: used as the `V` of section 9.4; no per-unit factor, ratio or tap applied to it | missing input at `elementOverride.voltageKv` |

Rules:

1. *Boundary.* `option` must lie in the family of the element (section
   9.2) and be an option of the application in effect (section 9.2, note
   3); Options 3 and 6 for a 51V-C only; under a hybrid application the
   synchronous option of one of its pairs. An option that fails one of
   these tests raises `override-invalid` (Error; `Incomplete`, rule 2 of
   section 16.1). Where no application is in effect, the option is an
   option of none and fails: an element on which the user names an
   option is never left `NotApplicable` without a word, and the message
   asks for the application. An overcurrent criterion cannot be selected
   for a distance element, nor the reverse. A 51V-C may be compared by its
   pickup under a current option (section 13.2).
2. *Application.* `application` may be any of the nine values. With a
   selected application rows 1 and 5 of section 6 no longer decide the
   status. Where the tool finds no unit behind (`B` is empty, or the
   element has no *behind*), the generation of the criterion must come
   from the override; the application `uat` needs none. Where no
   application is in effect, `unitsBehind` entered without `application`
   raises `override-invalid`, and the message asks for the application,
   as rule 1 does for `option`: entered units are never left unused
   without a word. Where the cell of the selected application and the
   relay type is "none", the reason `no-table1-criterion` stands until
   `option` is entered as well (section 16.3).
3. *Combinations.* `load` or `voltageKv` requires `option`. `unitsBehind`
   and `load` exclude each other. `load` is not accepted with Options 3,
   5b, 6 and 13b, whose limits use no `S_c`; `voltageKv` is not accepted
   with Options 5b and 13b. An override of kind `calculation` in which
   none of the five calculation fields is entered determines nothing. Each
   of these is `override-invalid`.
4. *Units.* `unitsBehind` names at least one unit; every id must be a
   generating unit of the project, and none is named twice. The
   application in effect, when it is for one generation type, is refused
   when the units in effect include a unit of the other type:
   `syncGenerator`, `gsuSync` and `interconnectionSync` with an
   asynchronous resource among them; `asyncGenerator`, `gsuAsync` and
   `interconnectionAsync` with a synchronous unit among them. Each of
   these is `override-invalid`. The check of the type is not made for the
   hybrid applications and for `uat`, and not when `load` is entered,
   because no unit is then used. The flow for a "b" voltage stays that of
   the calculation zone (section 8.5); it is not taken from the override.
5. *Required fields.* `reason`, `by` and `date` are required for every
   override that needs a reason: the kinds `notSubject` and
   `ownEvaluation`, and a calculation that sets `application`,
   `unitsBehind`, `load` or `voltageKv`, elects an option outside the
   derived cell, or names an option on an element that carries the reason
   `shared-uat-feeder`. `reference` is required for the kinds `notSubject`
   and `ownEvaluation` and whenever `load` or `voltageKv` is entered (the
   provenance of an entered number, as D7 asks for a simulated one). A
   required field that is empty makes the element `Incomplete`, code
   `inputs-missing`, with a required missing input of kind `value` at
   `elementOverride.reason` (or `.reference`, `.by`, `.date`). The engine
   keeps `by` and `date` required; the interface pre-fills them from the
   name of `info.preparedBy` and from `info.studyDate`, visibly and
   editable. The tool requires the reason and does not judge it.
6. *Election.* An election needs no reason. Its governing basis is
   `elected` (section 10.3), its status text carries no "(override)", it
   is not counted as an override (section 17.2), the element has no
   `overrideResult`, and the procedure of section 16.1 is run once. It is
   listed in the basis record (key `elected:<elementId>`, section 22);
   text entered in `reason`, `reference`, `by` and `date` is printed with
   that entry.
7. *Lifting and setting aside.* A "not supported" reason is lifted when
   the override supplies what the reason left open (table of section
   16.3). A self-contained override lifts every reason except
   `summed-inputs-different-ratio`, and sets aside the Errors of the
   derivation (section 18): `generating-unit-not-connected`,
   `no-grid-node`, `no-path-to-transmission`, `no-gsu-on-path`,
   `two-gsu-in-series`, `transformer-role-missing`,
   `transformer-winding-order`, `unit-dependence-invalid` and
   `no-configuration-with-unit-behind` (`DiagnosticInfo.derivation` is
   true for these nine in the catalogue). They stay in the diagnostics of
   the element and are named in `withoutOverride.errors`; they no longer
   decide its status. An Error on the element's own record (its settings,
   kind, inputs, CTs and VTs) always decides the status of a calculation,
   and an invalid override always decides (rules 2 and 5 of section 16.1).
8. *Without a split.* Where the reason `parallel-paths` is lifted and the
   override is not self-contained, the tool has no *behind* and no
   grid-side node. Sections 8.1 and 8.7 give what then holds: the class is
   that of the selected application (`generatorSide` for the five
   generator-side applications, `interconnection` for the three
   interconnection applications, `uat` for `uat`); the relay location node
   is the first node of `T` in file order; the nominal voltage follows
   section 8.1 from that node; a generator-side application requires
   `option` and `voltageKv`, because no ratio chain is derived across
   parallel transformers; and no simulation result of the element is used,
   because its place cannot be checked, so that Options 1c, 2c, 7c, 8c,
   9c, 14b, 15b and 16b are evaluated from an entered `load` and
   `voltageKv` only.
9. *Hard ranges* (section 19.3, item 6): `criterionMw` from 0 to
   100 000 MW; `criterionMvar` of either sign, from -100 000 to
   100 000 Mvar; the two not both 0; `voltageKv` from 0.001 to
   10 000 kV. A value outside its range raises `value-out-of-range`, an Error on
   the element's own record (rule 5 of section 16.1). A component of
   `load` that is not entered is a missing input and is never read as 0
   (section 9.4).
10. *Self-check.* Where the run without the override has its own value
    for the same quantity, the result shows it beside the entered one
    (`OverrideResult.fields`, below), for `load` and `voltageKv` with the
    ratio of the two. `override-less-restrictive` (Warning) is raised on
    the element, once for each field concerned and at that field, when
    the entered value gives a less restrictive limit:
    - `load`: the magnitude of the entered `S_c` is smaller than that of
      the tool's `S_c`; or, for an option of the family `impedance`, the
      angle `atan2(criterionMvar, criterionMw)` of the entered criterion
      is smaller than the angle of the tool's `S_c`, because the reach is
      then tested on another ray (section 12.2);
    - `voltageKv`: the entered voltage is higher than the tool's voltage;
    - `unitsBehind`: the units named are a proper subset of the `B` the
      tool finds.

    The tool's `S_c` and voltage are those of the option the override
    names, in its governing configuration, in the run without the
    override; where that run did not calculate the option there is no
    value of the tool, nothing is compared and the result says so. Every
    `CalcStep` that uses an entered criterion reads "S_c as entered by
    the user, margin of Table 1 included", and every one that uses an
    entered voltage reads "V as entered by the user". An option
    evaluated from an entered criterion is labelled "criterion entered by
    the user (formula of Option 1a)", not "Option 1a"
    (`OptionResult.enteredCriterion`, section 9.4).

*Kind `notSubject`.* The user states that the element is not subject to
PRC-025. The status is `NotApplicable`, code `not-subject-by-statement`
(rule 3 of section 16.1). `statementType` is a pick list of the four
statements the standard knows:

| `statementType` | Statement | Passage |
| --- | --- | --- |
| `notLoadResponsive` | The element is not load-responsive. | [Std] Requirement R1 applies to load-responsive protective relays (section 1.2). |
| `transmissionLine` | The relay is on a Transmission line that is not used exclusively to export energy from the plant. | [Std] Applicability 4.2 and Figure 3: such a relay is subject to PRC-023 (section 4.3). |
| `doesNotTripGenerator` | A UAT relay whose operation does not trip the generator. | [Std] Option 13 is limited to relays whose operation causes the associated generator to trip. |
| `schemeCannotTripOnLossOfComms` | The supervisory element of a communication-assisted scheme that cannot trip for loss of communications. | [Std] Options 15, 16, 18 and 19 name the supervisory element of a scheme that can (section 9.2). |

1. In the interface the pick list pre-fills `reason`. The tool makes no
   admissibility check: the statement is accepted on any element, whatever
   its location and type, and is never verified. `reason`, `reference`,
   `by` and `date` are required (rule 5 above).
2. The tool still evaluates the element without the statement and shows
   the outcome (`withoutOverride`): the reader sees what the element would
   be if the statement did not hold.
3. One self-check is kept. `statement-on-only-path` (Warning) is raised at
   `elementOverride.statementType` when `statementType` is
   `transmissionLine` and, in the run without the override, the cut of the
   element splits with `B` not empty (section 4.3, item 3). Its `related`
   nodes are the units of `B` and its message names them: "this element is
   the only connection of {units} to the Transmission system". It uses the
   split and `B` and nothing else.

*Kind `ownEvaluation`.* Nothing is calculated by the override. It is
admissible where the tool gives no verdict of its own: the run without the
override ends in `NotSupported` or `Incomplete`. Elsewhere it raises
`override-invalid`. The status is `EntityEvaluated`, code `own-evaluation`
(rule 4 of section 16.1), shown as "Evaluated by the user" with the
status of the tool beside it. It is never `Compliant`, it is counted in
`summary.entityEvaluated` alone, and nowhere does the tool state that the
setting meets a criterion. `reason`, `reference`, `by` and `date` are
required.

*Result.* `ElementResult.overrideResult` is present for every override
that needs a reason, also an invalid one, and absent for an election and
for an element without an override.

| Part of `OverrideResult` | Content |
| --- | --- |
| `kind`, `statementType` | As entered. |
| `selfContained` | Whether the override is self-contained (above). |
| `fields` | One `OverriddenField` for every calculation field that is entered, in the order `application`, `option`, `unitsBehind`, `load`, `voltageKv`: `field` (`OverrideField`), `entered`, `determined` and `ratio`. |
| `withoutOverride` | The outcome of the run without the override (`WithoutOverride`): `status`, `statusCode`, `application`, `governingOption`, `marginPercent`, `notSupported`, `errors`. |
| `reason`, `reference`, `by`, `date` | As entered. |

1. `entered` and `determined` are texts for a person, written by the
   engine with the rules of section 17.4, and are never parsed.
   `determined` is the value of the run without the override and is absent
   where the tool has none: the application the tool derives; the
   governing option; the units of `B`; for `load` and `voltageKv` the
   `S_c` and the voltage of rule 10. `ratio` is entered over determined,
   for `load` (magnitudes) and `voltageKv`, where both exist.
2. `withoutOverride.governingOption` and `.marginPercent` are present when
   that run ends in a verdict. `.notSupported` holds the codes of the
   reasons raised in that run. `.errors` holds the codes of the Errors
   that decided when that run ends in `Incomplete` with the code
   `model-error` (rules 5 and 6 of section 16.1), each code once, in the
   order of the table of section 18; otherwise it is empty.
3. For the kind `calculation` every other part of the `ElementResult` is
   that of the run with the override. Where rule 2 of section 16.1
   decides, the override is not applied: the other parts are those of the
   run without the override, and no option governs. For the kinds
   `notSubject` and `ownEvaluation` the override changes the status and
   nothing else: the derivation, the options, the "not supported" reasons,
   the missing inputs and the diagnostics are those of the run without the
   override, listed for information as for an excluded element (section
   15, rule 6); `governingOption` and `governingBasis` are empty, and the
   verdict of that run, where there is one, is in `withoutOverride`.
4. Every override that needs a reason is an entry of the basis record
   (key `override:<elementId>`, section 22) with its kind, reason,
   reference, author and date.
5. Exclusion 3 (section 15, rule 9): `Compliant` of the supervised
   distance element holds the exclusion also when it is compliant by
   override, and the exclusion result then says so
   (`ExclusionResult.supervisedByOverride`). `NotSupported`,
   `EntityEvaluated` and `NotApplicable` by statement do not hold it.

*The notice on an override* (owner's addition of 2026-12-20). One fixed
text stands wherever a result rests on an override that needs a reason:

"This result rests on a determination made by the user, not by the tool.
The tool does not judge the reason given. An override is made at the
user's own compliance risk."

1. The text is held once, as data of the catalogue
   (`catalog().overrideNotice`), beside the feature-request sentence, so
   that the dialog, the results and the report show the same words. It
   is not repeated in a result: the interface and the report crate read it
   from the catalogue, as they read the notice of the document
   "Recommendations" (section 21.4), and show it wherever an element has
   an `overrideResult`.
2. The interface shows it in the section "User's determination" of the
   element dialog as soon as a kind is selected (an election apart, rule
   4), and beside the status of every element that has an
   `overrideResult`. The report prints it beside
   each override that needs a reason: in the group "Determinations per
   element" and on the page of the element (section 21.1).
3. It is a notice and no step of the work: nothing is confirmed by it and
   nothing is blocked. It is the same for every kind and every element
   and says nothing about the case.
4. An election carries no notice. The user then picks among the options
   that Table 1 offers for the relay, the element has no `overrideResult`
   (rule 6), and the dialog shows the notice only once the record is no
   election.

*What the user sees.* In the element dialog one section "User's
determination" with the three kinds. For a calculation: the application,
the option (the list is limited to the family, from
`catalog().families`), the units, the criterion ("MW and Mvar including
the 115 %, 130 % or 150 % of the row"), the voltage, and reason,
reference, by and date. In the results the status reads "Compliant
(override)", "Non-compliant (override)", "Not applicable (user's
statement)" or "Evaluated by the user", and "Excluded (override)" or
"Not applicable (override)" where the element has that status only with
its override (section 17.2, rule 2); the detail shows two columns,
"determined by the tool" and "set by the user", the reason and the notice
on an override. The report prints the same (section 21.1). The interface
copies an override to other selected elements (the two ends of a line,
the elements of one relay); the data stay per element.

## 17. Result contract

### 17.1 Structure

| Part of `Evaluation` | Content |
| --- | --- |
| `engineVersion`, `standard`, `schemaVersion`, `inputFingerprint` | What was evaluated, by which engine. |
| `projectInfo`, `study` | Echo of the identification and of the study settings as entered. A compliance choice that is not entered is `null` there; the option in effect is in its entry of `basis`. |
| `configurations` | The operating configurations: the dependences in effect and every group with its states, evaluated or de-selected (`ConfigurationBasis`, section 7, item 16). |
| `summary` | Counts of the elements (section 17.2). |
| `devices` | One entry per relay and trip unit (section 17.2). |
| `elements` | One `ElementResult` per protective element, disabled ones included. |
| `nodes` | Roll-up per diagram node (section 17.2). |
| `basis` | The basis record: one `BasisEntry` for everything that was chosen or assumed for a result (section 22). |
| `orphanNotes` | Notes of the user whose entry is no longer in effect (section 22.4). |
| `diagnostics` | Diagnostics that concern no element (section 17.3). |

An `ElementResult` holds:

| Part | Content |
| --- | --- |
| Identification | Device and element ids and labels, `enabled`, the element type (`function`), `direction`, the setting group. |
| `status`, `statusCode`, `statusReason` | Section 16. With an override that needs a reason they are those of the run with the override (section 16.1, note 1). |
| `extendsTable1` | True when the status is a verdict and `basis` names at least one entry with `extendsTable1` (section 22.1). The mark "extends Table 1" is shown beside the status. |
| `notSupported` | The "not supported" reasons of the element, each as a `NotSupportedReason` with `code`, `text`, `wayForward`, `related` and `lifted` (section 16.3). Empty for an arrangement within the scope. |
| `overrideResult` | Present for an override that needs a reason: what the user set, beside what the tool determines without it (`OverrideResult` with `fields` and `withoutOverride`, section 16.4). |
| `derivation` | Every current input with its CTs, its installed and programmed ratio and whether it is the reference input; the voltage input; cut, split, behind and grid nodes; the relay location node; class and generation type; the units of the generator zone (`zoneUnitIds`) and the row of the table of section 6 that decided (`applicationRule`); the place a simulation result must have; nominal voltage and its source; path to the grid; transformers with ratio, tap basis and impedance used. |
| `application` | The application in effect (section 16.4). Whether the user selected it is read from `overrideResult.fields`. |
| `generation` | The generation behind (section 5.6). |
| `uats` | Class `uat`: each unit auxiliary transformer with its rating, its measurement, the associated units, their Real Power basis and whether the measurement is usable (section 9.4). |
| `configurations` | The configurations evaluated for the element, each with the id and the name of every combination it also stands for (`ConfigurationSummary`, section 7, item 16). |
| `inputs` | Every value used, with field path and provenance. A Real Power the user entered for a unit in a configuration is among them, under the name "Real Power of {unit} in {state}" (section 7, item 6). |
| `settings` | Every setting converted (section 11). |
| `options` | All options of the cell, and an option elected outside it (section 10.1). |
| `governingOption`, `governingBasis`, `optionsMet`, `electedOption` | Section 10.3. |
| `exclusion` | The exclusion claim and its check; for Exclusion 3 with the supervised element, its status and `supervisedByOverride` (section 15). |
| `basis` | The keys of the entries of `Evaluation.basis` that apply to the element (section 22). |
| `missing`, plot data, `diagnostics` | Sections 17.3 and 17.5. |

An `OptionResult` holds: availability and missing inputs; `rows`, the
Table 1 rows of the option with all four columns verbatim (application,
relay type, bus voltage, pickup setting criteria: one row for a Table 1
option, two for a hybrid pair, the synchronous row first), so that a reader
sees the row that was applied also where the row is written for another
relay type (section 9.2), and so that the two options of a hybrid pair are
never parsed out of the id `7a+10`; `enteredCriterion`, true when the
criterion was entered by the user (section 9.4); `leastRestrictive`,
true for the available option that allows the most (section 10.3); one
`ConfigurationOutcome` per configuration (for a calculated voltage with
the flow through the GSU transformer; for a 51V-R with the restraint
outcome of that configuration); for the governing configuration the
structured voltage basis (kind, per-unit value, nominal voltage and its
source node, ratio product and transformers, method, iterations,
simulation reference), the load, the calculation steps and the limit
(`Limit`: in primary quantities, at the relay terminals and, as
`inSettingUnit`, as the bound on the tested setting in the unit of that
setting, rounded to the safe side, section 10.2); the compared setting,
`pass`, margin;
the 51V-R outcome; the characteristic
outcome (21: operating intervals, reach and the orientation tested; Option
5b: clearance, limiting time and the capability current by both sums);
`basis`, the keys of the basis entries applied to the option; notes.

How a number was obtained is always part of it:

1. Every `CalcStep` carries `basis`, the keys of the register entries
   (`assumption:<id>`) and choices (`choice:<id>`) that the step applies.
   The basis of an option is the union over its steps. The basis of an
   element is the union over its options and its derivation, together
   with every other entry of the record that applies to it: the entry
   `configurations`, the selections made through inputs, its elected
   option, its override, its exclusion claim and the assumptions of the
   user that apply to it: those that name it and those that hold for
   the whole study (section 22, rule 8).
2. `VoltageBasis.kind` says where the voltage of an option comes from:
   `turnsRatio`, `calculatedTwoWinding`, `calculatedThreeWinding`,
   `simulated`, `uatWindingNominal`, `lineNominal`, `notUsed`, and
   `enteredByUser` for a voltage taken from
   `elementOverride.voltageKv`. An entered voltage has no per-unit value,
   no ratio product and no method. `VoltageBasis.method` is
   `exactClosedForm` or `threeWindingStar` (sections 8.5 and 8.6).
3. A step that uses a value of the override says so in its text (section
   16.4, rule 10).

The user interface and the report present these data. They do not derive,
recalculate, re-round or re-word them.

### 17.2 Counting and roll-ups

Section 1.1, principle 6: the count of compliant elements holds only the
verdicts the tool determined itself. What rests on the user's
determination is counted apart: a verdict, a statement and an own
evaluation in counts of `Summary` of their own, and every element whose
status rests on an override in `byOverride` of its relay and of the study.

*Counts of `Summary`.* `total` is the number of enabled elements. Every
enabled element is counted in exactly one of these nine:

| Count | Elements |
| --- | --- |
| `compliant` | `Compliant` by the tool's own determination: no override, or an election (section 16.4). |
| `compliantByOverride` | `Compliant` in the run with an override that needs a reason (kind `calculation`). |
| `nonCompliant` | `NonCompliant` by the tool's own determination: no override, or an election. |
| `nonCompliantByOverride` | `NonCompliant` in the run with an override that needs a reason. |
| `incomplete` | `Incomplete`. |
| `notSupported` | `NotSupported`. |
| `entityEvaluated` | `EntityEvaluated`: the own evaluations (kind `ownEvaluation`). |
| `excluded` | `Excluded`. |
| `notApplicable` | `NotApplicable`, by the tool or by statement. |

```
total = compliant + compliantByOverride + nonCompliant + nonCompliantByOverride
      + incomplete + notSupported + entityEvaluated + excluded + notApplicable
```

Three further counts:

| Count | Elements |
| --- | --- |
| `notApplicableByStatement` | Of `notApplicable`: the elements with the code `not-subject-by-statement` (kind `notSubject`). |
| `extendedBeyondTable1` | Of the four counts of verdicts: the elements with `extendsTable1`. |
| `disabled` | The elements that are not enabled. They are in no other count. |

1. The four counts of verdicts are disjoint. An elected option inside the
   derived cell is the tool's verdict under D1 and is counted in
   `compliant` or `nonCompliant`.
2. An override of kind `calculation` that needs a reason counts under
   "by override" whenever the element ends in a verdict, whatever the
   override changed: the user replaced part of the determination, and
   the result shows which part (`overrideResult.fields`). An element with
   such an override that ends in another status is counted under that
   status. Where that status is `Excluded` or `NotApplicable` and the run
   without the override ends in another status
   (`overrideResult.withoutOverride.status`), the status rests on the
   override: an exclusion checked with the units or limits of the
   override (section 15, rule 6), or the direction rule under a selected
   application (section 9.1). The element stays in `excluded` or
   `notApplicable`, its status text carries "(override)" (section 21.1)
   and it is counted in `byOverride`.
3. Nothing but `compliant` is a pass determined by the tool. An own
   evaluation, a statement, a result by override, an element that is not
   supported and an incomplete element are never added to it, in the
   engine, in the interface or in the report.

*Roll-ups.*

- `DeviceResult`: identification for Measure M1 (manufacturer, model,
  responsible entity, settings reference, file, revision, as-left date), the
  inputs with installed and programmed ratio, the ids of all elements, the
  worst status of the enabled elements (order of section 16.1, note 4; none
  when no element is enabled), `byOverride` and a time-current plot of all
  elements.
- `DeviceResult.byOverride` is the number of enabled elements of the
  device whose status rests on an override of any kind: those counted in
  `compliantByOverride`, `nonCompliantByOverride`,
  `notApplicableByStatement` or `entityEvaluated`, and those that are
  `Excluded` or `NotApplicable` only with their override (rule 2). The
  roll-up of a relay reads, for example, "Compliant, 2 by override"
  (section 21.1).
- The roll-up of the study is the worst status over all enabled elements
  and the sum of `byOverride` over all devices; it reads the same way.
  The headline of the report gives the counts one by one (section 21.1).
- `NodeResult`: for every node that has something to show: counts of
  diagnostics located on the node by severity, the worst severity, the
  number of required and of optional missing inputs located on it, and for
  a relay or a breaker with a trip unit the device status.
- Order: devices, elements and nodes in file order of the nodes, elements
  in entry order.
- Exclusion 3 reads the status of the supervised element (section 15,
  rule 9): `Compliant` holds it, also by override
  (`ExclusionResult.supervisedByOverride`); no other status does.

### 17.3 Missing inputs and diagnostics

1. A missing input is reported as a `MissingInput` with the field path of
   the place to enter it, its kind (`value`, `choice`, `connection`,
   `component`), what is expected there, the options that need it and
   whether it is required for a verdict. `expects` is text for a person and
   is never parsed. Missing inputs are not repeated as diagnostics. A
   power connection that is not drawn is no missing input: it is an Error
   of the drawing (`generating-unit-not-connected`, `ct-not-in-series`),
   and a `MissingInput` names no port. Where
   an override must supply a value, the missing input is at the field of
   the override (`elementOverride.unitsBehind`, `elementOverride.load`,
   `elementOverride.voltageKv`, sections 9.4 and 16.4); an empty required
   field of an override is a missing input at that field
   (`elementOverride.reason`, `.reference`, `.by`, `.date`). A simulation
   result that is not found for a configuration is a missing input at
   `simulations` of the element (section 8.7). The empty
   reference of a Real Power entered for a unit in a configuration is a
   missing input at
   `operatingConfigurations.changes[n].realPower[m].reference` (section
   7, item 6).
2. A diagnostic is listed in the `ElementResult` of every element it
   concerns (section 18), once in each. A diagnostic that concerns no
   element is listed once in `Evaluation.diagnostics`. It is never in
   both places. `at` is the input it is about; `related` lists the other
   inputs involved. With an override that needs a reason, the diagnostics
   of an element are those of the run with the override (section 16.4);
   the Errors of the derivation that a self-contained override sets aside
   stay among them. The diagnostics of a list stand in the order Errors,
   Warnings, Infos, and within one severity in the order in which they
   were raised. The diagnostics of sections 3 to 7 are raised for an
   element in this order: those of its inputs, its CTs and its VT (sections
   5.1, 5.2 and 5.7); the defects of the drawing on its record (section
   3.3); `generating-unit-not-connected`; `transformer-role-missing`;
   `transformer-winding-order`; the Errors of the table of section 6 and
   of section 5.5; those of the operating configurations (section 7);
   `open-device-bounds-element`; then those of its override (section
   16.4). The diagnostics of sections 4.1, 5.6, 8 and 9 follow them. They
   are raised where an option of the element reads the value concerned,
   and so only on an element one of whose options reads it: in the order
   of the options of the cell (section 9.2) and, within an option, in the
   order in which it reads its values, the voltage before the load, a
   configuration after the one before it in the list. A diagnostic that
   several options or configurations raise alike, with the same place and
   the same message, is listed once on the element.
3. Nothing that a consumer needs is held in free text alone. Codes are
   closed sets (section 16.2); kinds, roles and classes are enumerations
   (`ReactiveSummary.kind` is the `ReactiveKind` of the device); the
   catalogue (`catalog().options`) holds the same four Table 1 texts as the
   option results. A "not supported" reason carries its code and the nodes
   concerned, an override result the field and the kind, a basis entry its
   key, kind, source and origin: none of them is read out of a message.

### 17.4 Displayed numbers

Every number that a person reads in the user interface or in the report is
a `Quantity {value, unit, text}`, or stands in a text that the engine wrote
(`CalcStep.result`, a statement, a description, `OverriddenField.entered`
and `.determined`, `BasisEntry.state`, `Limit.inSettingUnit`). `text` is
produced by the engine with these rules: decimal point, no thousands
separator, a space between number and unit, rounding half away from
zero. What is rounded is the value in its shortest decimal form, which
for an entered value is the number as the user entered it: 1.005 MW is
printed `1.01 MW`.

| Unit | Decimals | Unit text |
| --- | --- | --- |
| `kv` | 3 | `kV` |
| `vSecondaryLineToLine`, `vSecondaryLineToNeutral` | 2 | `V sec L-L`, `V sec L-N` |
| `aPrimary` | 1 below 10 000, otherwise 0 | `A` |
| `aSecondary` | 3 | `A sec` |
| `ohmPrimary` | 4 | `ohm pri` |
| `ohmSecondary` | 3 | `ohm sec` |
| `mva`, `mw`, `mvar` | 2 | `MVA`, `MW`, `Mvar` |
| `perUnit` | 5 | `pu` |
| `percent` | 2 (margins and clearances: 1, always with sign) | `%` |
| `degree` | 2 | `deg` |
| `second` | 3 below 10, otherwise 1 | `s` |
| `dimensionless` | 4 | none |

Pass and fail are decided on the raw values; section 10.2 says when a
setting and its limit are equal. When a setting and its limit would print
the same text although their values differ, both are printed with more
decimals, one at a time up to nine, until the texts differ. The message of
`value-out-of-range` prints an entered value and the bound it is held
against in the same way.

`Limit.inSettingUnit` (section 10.2) is written in the unit of the entered
setting, with the unit text of `SettingInterpretation.entered` and these
decimals, which are those of the matching unit of the table above:

| Unit of the setting (section 11.2) | Decimals of `Limit.inSettingUnit` |
| --- | --- |
| `secondaryAmps`, `secondaryOhms`, `primaryKvLineToLine` | 3 |
| `secondaryVoltsLineToLine`, `secondaryVoltsLineToNeutral`, `percentOfBase`, `percentOfNominal`, `percent` | 2 |
| `primaryAmps` | 1 below 10 000, otherwise 0 |
| `primaryOhms` | 4 |
| `multipleOfCtRating`, `multipleOfNominal`, `multipleOfSensor`, `multipleOfPlug`, `multipleOfLongTimePickup` | 4 |
| `perUnitOfBase`, `perUnitOfNominal`, `perUnit` | 5 |

The numbers of an `Evaluation` that are not a `Quantity` are these and no
others:

1. Whole numbers, printed as they are: the counts of `Summary` and
   `NodeResult`, `DeviceResult.byOverride`, `Derivation.applicationRule`,
   `AsyncUnitSummary.unitCount`, `VoltageBasis.iterations`,
   `schemaVersion`, `OptionResult.precisionRank`,
   `ExclusionResult.number`.
2. `CalcStep.value` and `CalcStep.angleDeg`: the raw result behind
   `CalcStep.result`. `result` is the text that is printed; the raw values
   are for checking and are never formatted by a consumer.
3. Plot data (section 17.5): the coordinates of points, load points and
   markers, and `RxPlot.secondaryPerPrimary`. They are drawn, not printed.
   The tick labels of the plot axes are the only numbers that a renderer
   formats itself.
4. The echo of the project in `projectInfo` and `study`: values as entered.

Everything else is a `Quantity`, with these units: margins and clearances
`percent` (`WithoutOverride.marginPercent` included); per-unit voltages and
per-unit impedances `perUnit`; ratios, ratio products, multipliers, X/R,
power factors and `OverriddenField.ratio` `dimensionless`; voltages `kv`;
ratings and flows `mva`, `mw`, `mvar`; angles `degree`; times `second`;
the operating intervals of a distance element `ohmSecondary`.

### 17.5 Plot data

*R-X plot* (distance elements). Primary ohms; exported power at +R;
`secondaryPerPrimary` converts to relay ohms. The characteristic is drawn
in the orientation in which it is tested (section 12.1), turned by the
angle of a delta CT conversion (section 11.2); an element tested in both
orientations is drawn in both. Shapes are typed
(`characteristic`, `operatingRegion`, `blinder`, `loadEncroachment`, `limit`,
`mtaLine`, `loadRay`) and carry the option they belong to.
`characteristic` is the outline of the shape as set, one closed line.
`operatingRegion` is the outline of the operating region: the same line
where nothing cuts the shape, otherwise one closed line around each
separate part of the region. Sampling: circles and arcs by their points at
the whole multiples of 5 degrees about their centre and by their ends (73
points for a full circle; an arc that holds no such multiple is drawn by
its two ends), straight lines by their end points, the `limit`
of an option as an arc of radius `|Z_lim|` from -30 to +120 degrees. Lines
without an end (blinders, load-encroachment boundaries, load rays) are
clipped at three times the largest of the limit magnitudes and the largest
distance of a point of the shape as set from the origin, and marked
`openEnded`; a blinder or a boundary of the load region that lies entirely
beyond that radius is left out. `loadPoints` holds `Z_lim` of every option
and configuration with whether the element operates there.

[Tool] The outline of a region cut by blinders or load encroachment is
put together at a resolution of one part in `10^9` of the largest distance
of the shape from the origin. A part of the region narrower than a few
times that is not drawn, and `operatingRegion` can then be empty for an
element that operates. This is drawing only: the test of section 12.2
does not read the plot, and `reachAtLoadAngle` and `operatingIntervals`
say where the element operates.

*Time-current plot* (overcurrent elements, per element and per device).
Primary amperes at the relay location and seconds. Series are typed
(`nominal`, `lowerTolerance`, `upperTolerance`, `capability`,
`atOptionVoltage`). Sampling: an inverse curve at 60 currents equally spaced
in `log(I)` from 1.03 to 40 times the pickup, times limited to the range
0.01 s to 1000 s; a `custom` curve by its points, with a horizontal line at
the time of the first point from 1.03 times the pickup to the first point
and a vertical line from the last point down to 0.01 s (section 14.1); a
definite-time or instantaneous element as a vertical
line at the pickup from 1000 s down to its delay (0.01 s when
instantaneous) and a horizontal line from there to 40 times the pickup; a
capability curve by its breakpoints, as steps, from 0.01 s to 1000 s.
Markers carry the pickup, the limit of each option, rated current and the
points checked by an exclusion.

The range of the times is applied like this. The part of a curve that is
slower than 1000 s is not drawn: the series begins at the current where
the curve passes 1000 s, and no line is drawn at 1000 s in its place. The
part that is faster than 0.01 s is drawn at 0.01 s. A definite time above
1000 s gives no series. The points of a `custom` curve outside the range
are left out in the same way, so a series need not hold every point of the
list. A capability curve is drawn as steps whatever its interpolation: a
curve entered as `logLog` is drawn at its value at the beginning of each
step, which is never below the line that the test of section 14.4 reads.
This is drawing only; no test reads a series.

| Series | Drawn with |
| --- | --- |
| `nominal` | the pickup and time as set |
| `lowerTolerance` | lowest pickup and fastest time (section 14.2); when a tolerance is entered. The series covers 1.03 to 40 times `I_low`, the times being `t_low` of section 14.2 at those currents: with a pickup band above the setting they are read in multiples of the setting |
| `upperTolerance` | highest pickup (`I_pickup x (1 + plusPercent/100)` or `I_pickup x mustTripMultiple`) and the time as set; when a pickup tolerance is entered |
| `atOptionVoltage` | a 51V-R element with the effective pickup `I_eff` of section 13.1, one series per option |
| `capability` | `I_cap(t)` of section 14.3 in the governing configuration of Option 5b |

Plot data are present whenever the settings they need are entered, whatever
the status of the element.

## 18. Diagnostics

Severity: an **Error** is a defect of the model. A **Warning** leaves the
verdict in place and needs attention. An **Info** states how the engine read
the model. `at` names the input concerned. The same table is available as
data in `catalog().diagnostics` (`DiagnosticInfo`: code, severity, the text
"raised when", and `derivation`); a test keeps the two in step. The table
holds 77 codes.

Scope of an Error:

1. An Error that *concerns the element* makes it `Incomplete`, code
   `model-error`. It is listed in the element's diagnostics, first. There
   are two kinds.
   - (a) *An Error on the element's own record*: on the element, on its
     relay or trip unit, on the inputs it names, or on the CTs and VTs
     wired to them. Of the element itself this covers the values that
     every one of its options reads (the pickup, the reach, the offset and
     the other values of a characteristic, a restraint characteristic, the
     kind), its direction, its exclusion claim and its override. It
     decides by rule 5 of section 16.1, whatever the override holds;
     `override-invalid` decides by rule 2.
   - (b) *An Error of the derivation*: one of the nine codes below, raised
     while the location, the application or the configurations of the
     element are derived. It decides by rule 6 of section 16.1, unless a
     self-contained override sets it aside (section 16.4, rule 7); it then
     stays in the element's diagnostics and no longer decides.
     `DiagnosticInfo.derivation` is true for these nine codes and for no
     other.

   | Raised by | Error of the derivation | Elements it concerns |
   | --- | --- | --- |
   | section 4.1, item 5 | `generating-unit-not-connected` | every enabled element of the project |
   | section 6, row 2 | `no-grid-node` | every enabled element whose cut is made, in a project without a grid symbol |
   | section 6, row 2 | `no-path-to-transmission` | the element |
   | section 5.5, further rule 2 | `no-gsu-on-path` | the element |
   | section 5.5, further rule 3 | `two-gsu-in-series` | the element |
   | section 4.2 | `transformer-role-missing` | every element with a node of its `T` connected to a terminal of the transformer, with the UATs joined |
   | section 4.2 | `transformer-winding-order` | every element of the three cases of section 4.2 |
   | section 7, item 2 | `unit-dependence-invalid` | every enabled element whose units in effect (section 16.4) are not empty |
   | section 7, item 8 | `no-configuration-with-unit-behind` | the element |

2. An Error on a value that only some options use (a transformer impedance,
   a tap, a capability curve, a value of a generating unit, its Real Power
   in an operating configuration; of the element itself a tolerance, a
   time curve, a simulation result) makes those
   options `invalidInputs` (`notAvailable` where the section that raises it
   says so). The element is `Incomplete` only when section 10.3 leaves it
   without an available option.
3. An Error elsewhere in the project does not affect the element. It is
   listed in `Evaluation.diagnostics` and counted on its node.

A Warning or an Info never decides a status. Every diagnostic is listed on
each element it concerns, or once in `Evaluation.diagnostics` when it
concerns none (section 17.3, item 2).

Scope of every code:

| Scope | Codes | Effect |
| --- | --- | --- |
| The element's own record (rule 1a) | `relay-input-unknown`, `element-kind-invalid-for-device`, `ct-not-in-series`, `summed-ct-ratio-mismatch`, `summed-cts-different-voltage-level`, `ct-vt-different-voltage-level`, `voltage-basis-inconsistent`, `direction-invalid-for-location`, `overcurrent-kind-contradicts-curve`, `override-invalid`, `supervised-element-invalid`, `exclusion-8-not-claimable`, `exclusion-not-applicable-to-element` | Every element that has the object in its record is `Incomplete`, `model-error` (rule 5 of section 16.1; `override-invalid`: rule 2). |
| The derivation (rule 1b) | `generating-unit-not-connected`, `no-grid-node`, `no-path-to-transmission`, `no-gsu-on-path`, `two-gsu-in-series`, `transformer-role-missing`, `transformer-winding-order`, `unit-dependence-invalid`, `no-configuration-with-unit-behind` | The elements of the table above are `Incomplete`, `model-error` (rule 6 of section 16.1), unless a self-contained override sets the Error aside. |
| A value that only some options use (rule 2) | `elected-below-reported`, `associated-unit-invalid`, `tap-winding-invalid`, `capability-curve-invalid` | The options that read the value are `invalidInputs` or `notAvailable`. |
| By the place of the input named in `at` | `duplicate-id`, `value-out-of-range`, `edge-dangling`, `edge-kind-mismatch`, `signal-wiring-invalid` | The first of rules 1(a), 2 and 3 that fits the place. A value of an override is on the element's own record. An edge that is not of the wiring (section 3.3) is on the record of every enabled element. |
| Warnings and Infos | every other code of the table below | None on a status. |

| Code | Severity | Raised when |
| --- | --- | --- |
| **Evaluation as a whole** | | |
| `engine-not-implemented` | Info | The calculation engine is not implemented in this build; no element is evaluated. |
| **Identity and values** | | |
| `duplicate-id` | Error | Two nodes, two edges, two inputs of one relay, two protective elements or two assumptions of the user of the project have the same id, or two notes of the user are written for the same entry of the basis record. |
| `duplicate-name` | Warning | Two nodes have the same non-empty name. |
| `value-out-of-range` | Error | A value is outside the hard range of its field; it is treated as not usable. |
| `value-unusual` | Warning | A value is outside the usual range of its field; it is used as entered. |
| `elected-below-reported` | Error | The elected MW of a synchronous unit is lower than the reported gross MW. |
| `reported-below-nameplate` | Info | The reported MVA of an asynchronous resource is lower than its aggregate nameplate; the nameplate is used. |
| **Diagram** | | |
| `edge-dangling` | Error | An edge names a node or a port that does not exist; no other edge diagnostic is raised for that edge. |
| `edge-kind-mismatch` | Error | The kind of an edge differs from the kind of a port it joins, or the edge joins a power port to a signal port; raised only when both ends of the edge exist. |
| `signal-wiring-invalid` | Error | A signal edge between two existing signal ports does not join a CT secondary to a current input or a VT secondary to a voltage input of a relay, or a second VT is wired to a voltage input. |
| `relay-input-unknown` | Error | An element names a relay input that does not exist or is of the wrong kind, or names one current input twice. |
| `element-kind-invalid-for-device` | Error | A trip unit carries an element that is not a trip unit overcurrent element, or a relay carries a trip unit element. |
| `ct-not-in-series` | Error | A CT has a primary terminal that is not connected, or both primary terminals on the same electrical node, or is connected to the neutral port of a generating unit together with something other than CTs. A neutral-side CT of a generating unit may have one terminal that is not connected. |
| `generating-unit-not-connected` | Error | A generating unit reaches no grid symbol, with the unit auxiliary transformers joined or not: it has no branch connected to its terminal port, or a device drawn open or a connection that is not drawn separates it from every grid symbol; raised on every enabled element, and the message names the devices drawn open and the ways out (take the unit out of service with an operating configuration, close the device, or remove the unit). |
| `summed-ct-ratio-mismatch` | Error | CTs wired to one current input differ in primary rating, secondary rating or connection, or the CTs of the inputs summed by one element differ in connection. |
| `summed-cts-different-voltage-level` | Error | The CTs of the inputs summed by one element lie in different voltage levels (a transformer lies between them); their sum is not the current of any Element. |
| `ct-vt-different-voltage-level` | Error | The VT of an element that uses voltage is not in the voltage level of its CTs: a transformer lies between them, or the primary of the VT is connected to nothing. |
| `vt-on-other-bus` | Info | The VT of an element is in the voltage level of its CTs and not at a terminal of its CTs. |
| `no-grid-node` | Error | The project has protective elements and no grid symbol. |
| `no-path-to-transmission` | Error | Neither side of the element's current transformers reaches a grid symbol, with the unit auxiliary transformers joined or not. |
| `no-gsu-on-path` | Error | Generating units behind the element reach the grid without passing a transformer of role GSU. |
| `two-gsu-in-series` | Error | Two transformers of role GSU lie in series between the element or its generation and the grid. |
| `transformer-role-missing` | Error | A transformer has no role; the location of every element whose cut is connected to it, through any equipment, is not known until the role is entered. |
| `transformer-role-suspect` | Warning | The role of a transformer contradicts its position (generation behind a transformer of role other, a collector transformer on the system side of the GSU, a GSU whose high-voltage side does not lead to the grid). |
| `transformer-winding-order` | Error | The rated voltage of port hv of a two-winding transformer is lower than that of port lv, or winding w1 of a three-winding transformer does not have the highest rated voltage; the high-voltage side is taken from the port names and the elements that depend on the transformer are not evaluated. |
| `associated-unit-invalid` | Error | A unit auxiliary transformer names an associated unit that does not exist or is not a generating unit, or names one twice. |
| `tap-winding-invalid` | Error | A tap changer names a winding port that the transformer does not have. |
| `detc-and-ltc-same-winding` | Info | A de-energised and an on-load tap changer act on the same winding; the on-load range is used. |
| `voltage-level-inconsistent` | Warning | The nominal voltage of the bus, the line or the grid symbol that gives the nominal voltage of an element differs by more than 10 % from the rated voltage of a transformer winding or generating unit at its voltage level. |
| `nominal-voltage-conflict` | Warning | Two sources of nominal voltage at one electrical node differ; the order of precedence decides. |
| `open-device-bounds-element` | Warning | A breaker drawn open that is not a device of the element's own cut has one terminal in the part behind the element and the other outside it; the state with that device closed is not evaluated. |
| `aggregate-exceeds-device-rating` | Warning | The current of the generation behind a trip unit, without margin, exceeds its sensor rating. |
| `reactive-device-not-in-synchronous-criterion` | Info | Reactive devices are behind an element with synchronous generation only and are left out of the criterion, under the option exclude of the compliance choice for reactive devices with synchronous generation; the devices are named. |
| **Operating configurations** | | |
| `unit-dependence-invalid` | Error | An entry "runs only when at least one of these units is in service" names a node that is not a synchronous generating unit, names its own unit, is the second entry for one unit, or joins more than 8 units into one group; no operating configuration is generated. |
| `configuration-entry-not-applied` | Warning | A stored change of an operating configuration names no generated configuration or is the second for one configuration, and is not applied; or one of its Real Power entries names a unit that is not a synchronous unit in service in that configuration, or names a unit twice, and that entry of a Real Power is not applied. What is not applied is kept in the file. |
| `no-configuration-with-unit-behind` | Error | No operating configuration that is evaluated has a generating unit behind the element in service. |
| `unit-never-in-service` | Warning | A generating unit is in service in none of the operating configurations that are evaluated; raised on every element that has the unit behind it. |
| `aggregate-configuration-not-evaluated` | Warning | None of the operating configurations evaluated for the element has every generating unit behind it in service at its full Real Power basis, because configurations are de-selected or a Real Power was entered by the user; the message says which. |
| **Element set-up** | | |
| `direction-invalid-for-location` | Error | An element directed toward the auxiliary load is not at a unit auxiliary transformer. |
| `overcurrent-kind-contradicts-curve` | Error | An overcurrent element of kind 50 (instantaneous or definite-time) has an inverse-time curve, or one of kind 51 (inverse-time) has a definite-time curve; kind and curve state the same fact and must agree. |
| `distance-orientation-not-stated` | Info | A distance element has no stated direction; its characteristic is tested as entered and turned by 180 degrees, and the larger reach along the load ray decides. |
| `override-invalid` | Error | The override of the element cannot be applied: a field is entered that does not belong to its kind, no field of a calculation is entered, the option is not an option of the family of the element and of the application in effect, entered fields exclude each other or lack the option or the application they need, a named unit is not a generating unit or does not fit the application, or an own evaluation is recorded where the status the tool determines is neither incomplete nor not supported. |
| `override-less-restrictive` | Warning | A value entered in an override gives a less restrictive limit than the value the tool determines for the same option: a smaller criterion, for a distance element a criterion at a smaller angle, a higher voltage, or generating units that are only a part of those behind the element. |
| `statement-on-only-path` | Warning | The user states that the element is on a Transmission line not used exclusively to export energy, and without that statement the element is the only connection of generating units to the Transmission system; the units are named. |
| `supervised-element-invalid` | Error | An Exclusion 3 claim names a supervised element that does not exist, is the claiming element itself, is not a distance element or is not fed from the same current transformers as the claiming element. |
| `exclusion-8-not-claimable` | Error | Exclusion 8 is claimed on an element; it is stated on the trip unit as non-adjustable. |
| `exclusion-not-applicable-to-element` | Error | The claimed exclusion cannot apply to this type of element, to its time curve or to its location. |
| `exclusion-check-failed` | Warning | The conditions of the claimed exclusion were checked and do not hold; the element is evaluated. |
| `exclusion-not-verified` | Info | The claimed exclusion cannot be checked by the tool; it rests on the entity's justification and evidence. |
| `exclusion-3-supervision-not-verified` | Info | Exclusion 3 holds: the tool checked that the supervised distance element is fed from the same current transformers and is compliant; that the element is employed to supervise it rests on the entity's justification. |
| **Settings and ratios** | | |
| `ct-ratio-mismatch` | Warning | The CT ratio programmed for an input differs from the installed ratio. |
| `vt-ratio-mismatch` | Warning | The VT ratio programmed for an input differs from the installed ratio. |
| `ct-connection-mismatch` | Warning | The CT connection programmed in the relay differs from the installed connection. |
| `delta-ct-conversion-entered` | Info | A distance or voltage-dependent element is fed from delta-connected CTs; its settings are converted with the factor and angle entered for it, which the tool does not verify. |
| `delta-ct-conversion-not-used` | Info | A delta CT conversion is entered on an element that does not need one (wye CTs, or a plain overcurrent element); it is not read. |
| `ratio-mismatch-unverified` | Warning | A programmed ratio differs from an installed ratio whose source is not verified; the verdict uses the installed ratio as entered. |
| `ratio-basis-unverified` | Info | An installed ratio used by the element has no verified basis and does not differ from the programmed ratio. |
| `ct-programmed-equals-full-ratio` | Warning | The programmed CT ratio equals the full ratio of a multi-ratio CT that is connected on a lower tap. |
| `ct-ratio-implausible` | Warning | The installed CT primary rating is less than one fifth or more than twenty times the current of the generation behind it. |
| `vt-ratio-implausible` | Warning | The installed VT ratio gives less than 80 V or more than 150 V line-to-line at the relay for the nominal voltage of its bus. |
| `voltage-basis-inconsistent` | Error | A line-to-neutral voltage setting is entered for an input fed by an open-delta VT. |
| `characteristic-reshaped` | Warning | A distance element meets the governing option only by its offset, lens angle, blinders or load encroachment, or has a quadrilateral or polygon shape; the standard cautions that other load levels must be checked. |
| `capability-curve-invalid` | Error | A capability curve does not start at time 0, has times that do not increase, multiples that increase or fall below 1.0, or no reference. |
| `custom-curve-starts-above-pickup` | Warning | The first point of a custom time curve is above 1.1 times pickup; between pickup and that point the time of the first point is used. |
| `custom-curve-too-short` | Warning | A test needed the operating time of a custom time curve above its last point; the element is taken to operate without delay there. |
| **Options and verdict** | | |
| `more-precise-option-fails` | Warning | An available option of higher precision is not met while a simpler option is met. |
| `elected-option-not-met-other-option-met` | Warning | The elected option is not met while another available option is met. |
| `choice-changes-outcome` | Warning | The outcome of an available option of the element, met or not met, differs between the two readings of a compliance choice (the voltage at which a 51V-R pickup is compared; the sum of the capability under Option 5b); the verdict is that of the reading in effect and the message gives the outcome under each. |
| `restraint-data-not-entered` | Info | A 51V-R element is compared at full restraint voltage and its full restraint voltage or its restraint characteristic is not entered; it is evaluated like a 51 and its pickup at the voltage of the option was not checked. |
| `simulation-not-usable` | Warning | A simulation result is entered but cannot be used: its location is not the place of the relay, the initial MW is below the Real Power of the configuration, its Reactive Power is 0 while a synchronous unit is in service, or it names a configuration that is unknown or that is not evaluated for the element. |
| `measurement-not-usable` | Warning | A unit auxiliary transformer measurement is entered but was taken below the Real Power basis of the associated units. |
| `typical-xr-out-of-range` | Warning | The MVA used to read the typical X/R curve is outside 2.5 to 500 MVA; the end value is held. |
| `voltage-solution-infeasible` | Warning | The calculated-voltage equations give no voltage for the load of the option: the load is at or beyond the largest the transformer can carry at 0.85 per unit on its high-voltage side, or so close to it that the voltage cannot be calculated reliably. The option is not available. |
| `parallel-flow-not-determined` | Warning | Several GSU transformers with equal in-service ratios serve the generator bus of the element; the options with a calculated voltage are not evaluated, because the tool does not divide the flow between the transformers, and the other options are. |
| `voltage-solution-not-converged` | Warning | The voltage calculation for the three-winding transformer did not reach a result: the load is at or beyond the largest the transformer can carry at 0.85 per unit at its terminals toward the grid, or close to it. The option is not available. |
| **Basis record** | | |
| `basis-note-stale` | Warning | A note of the user on an entry of the basis record was written for another state of that entry, or its entry is no longer in effect; the note is kept and is printed with what it was written for, never as current. |
| `user-assumption-incomplete` | Warning | An assumption of the user has no statement, no author or no date; it is printed as incomplete. |

*Place of the diagnostics of the diagram and of the derivation* [Tool].
`at` and `related` of the codes that sections 3 to 7 raise, where the
section that raises a code does not give them. "The element" is the
element as a whole (target `element`, empty path); "the unit", "the CT",
"the VT" and "the edge" are that object as a whole.

| For | `at` | `related` |
| --- | --- | --- |
| an edge diagnostic of section 3.3 | the edge | none |
| a second VT on a voltage input (`signal-wiring-invalid`) | `component.inputs[n]` of the relay | the VTs wired to the input |
| the code `relay-input-unknown` | `currentInputs[n]` or `voltageInput` of the element | none |
| the code `summed-ct-ratio-mismatch`, CTs on one input | `component.inputs[n]` of the relay | those CTs |
| the code `summed-ct-ratio-mismatch`, connections of summed inputs | `currentInputs` of the element | the CTs of the cut |
| the code `summed-cts-different-voltage-level` | `currentInputs` of the element | the CTs of the cut |
| the code `ct-not-in-series` | the CT | none |
| the code `ct-vt-different-voltage-level` | the VT | the devices of the cut |
| the code `vt-on-other-bus` | the VT | none |
| the code `generating-unit-not-connected` | the unit | section 5.4, item 2 |
| the codes `transformer-role-missing` and `transformer-role-suspect` | `component.role` of the transformer | none |
| the code `transformer-winding-order` | `component.hvKv`; `component.w1.ratedKv` of a three-winding transformer | none |
| the code `no-grid-node` | `nodes` of the project (section 19.2) | none |
| the codes `no-path-to-transmission` and `two-gsu-in-series` | the element | none |
| the code `no-gsu-on-path` | the element | the units of `B` that reach the cut without passing a transformer of role `gsu` |
| the code `open-device-bounds-element` | the element | section 5.4, item 3 |
| the code `no-configuration-with-unit-behind` | the element | the units in effect (section 16.4) |
| the code `aggregate-configuration-not-evaluated` | `operatingConfigurations` of the project | section 7, item 14 |
| the code `unit-never-in-service` | the unit | none |

`no-grid-node` is listed once in `Evaluation.diagnostics` where the project
has protective elements and no grid symbol and the cut of none of them is
made (every element disabled, or none with its inputs in order).

*Place of the diagnostics of the voltage and of the load* [Tool]. `at` and
`related` of the codes that sections 4.1, 5.6, 8 and 9 raise. Each is
raised on the element one of whose options reads the value (section 17.3,
item 2).

| For | `at` | `related` |
| --- | --- | --- |
| the code `elected-below-reported` | `component.electedMw` of the unit | `component.grossMwReported` of the unit |
| the code `reported-below-nameplate` | `component.reportedMva` of the resource | none |
| the code `reactive-device-not-in-synchronous-criterion` | the element | the devices left out |
| the code `nominal-voltage-conflict` | `component.nominalKv` of the source that is used | `component.nominalKv` of the sources that differ |
| the code `voltage-level-inconsistent` | `component.nominalKv` of the bus, the line or the grid symbol that gives the nominal voltage | the transformers and units whose rated voltage differs |
| the code `tap-winding-invalid` | `component.detc.winding` or `component.ltc.winding` of the transformer | none |
| the code `detc-and-ltc-same-winding` | `component.ltc` of the transformer | `component.detc` of the transformer |
| the code `typical-xr-out-of-range` | `baseMva` of the impedance: `component.impedance.baseMva`, or `component.z12.baseMva`, `.z13.baseMva`, `.z23.baseMva` | none |
| the codes `voltage-solution-infeasible` and `voltage-solution-not-converged` | the element | the GSU transformer |
| the code `parallel-flow-not-determined` | the element | the GSU transformers of the zone |
| the code `simulation-not-usable`, an entry that cannot be used | `simulations[n]` of the element, or `component.fieldForcing` of the unit | none |
| the code `simulation-not-usable`, an entry whose configuration is unknown or not evaluated | `simulations[n].configurationId` of the element | none |
| the code `associated-unit-invalid` | `component.associatedUnits` of the UAT | none |
| the code `measurement-not-usable` | `component.uatMeasurement.generatorMw` of the UAT | the associated units |
| the code `value-out-of-range` | the field | none |

Messages of `load_project` (section 20) are not diagnostics: `unknown-field`,
`migration-note` and `display-value-reset` are returned with the loaded
project. The notes of a migration are also kept in the migrated project
(`Project.migrationNotes`, section 20.3), because the user confirms them
(section 21.3). A "not supported" reason (section 16.3) is no diagnostic either:
it has its own closed set of codes and its own list in the result. The
state of the confirmation (section 21.3) is no diagnostic and no part of
an evaluation: it is read from the project by `confirmation_state`, and
the standing notice is a text of the catalogue.

## 19. Field paths

### 19.1 Grammar

Every reference from a result to an input (`Diagnostic.at`,
`Diagnostic.related`, `MissingInput.at`, `InputValue.at`,
`SettingInterpretation.at`) is an `InputRef`: a target object, identified by
id, and a path inside it.

```
path    = "" | segment *( "." segment )
segment = key *( "[" index "]" )
key     = a key of the saved JSON, exactly as written (camelCase)
index   = position in a list, counted from 0
        | the id of an entry, in the two lists of item 5
```

1. Objects are found by id, never by position: the ids of nodes, edges and
   protective elements do not change when the diagram is edited.
2. The variant of a tagged object adds no segment: the fields of a variant
   are addressed directly under the key that holds it
   (`component.nominalKv`, `function.reach`,
   `component.impedance.entry.zPercent`). The choice of the variant itself
   is addressed by the key that holds it (`component.detc`,
   `component.impedance.entry.resistance`).
3. An empty path addresses the object as a whole.
4. In field rules (section 19.3) `[]` stands for every index.
5. Two lists of the project are addressed by the id of the entry and not
   by its position, because the user adds and removes their entries
   while results are on the screen: `assumptions[<id>]`, with the `id` of
   the assumption (`assumptions[ua-1].statement`), and
   `basisNotes[<entry>]`, with the key of the basis entry the note is
   written for (`basisNotes[choice:capability-sum]`). The text between
   the brackets is the id as stored. A consumer finds the entry by
   comparing that text with the ids of the list.
6. `elementOverride` of a protective element is one object and not a
   list: its fields are addressed directly (`elementOverride.voltageKv`,
   `elementOverride.load.criterionMw`). The path is used also while the
   override is `null`: a missing input at `elementOverride.unitsBehind`
   names the field the user has to enter.

### 19.2 Targets

| `target` | Path is relative to | Ids set | Examples of `path` |
| --- | --- | --- | --- |
| `project` | the `Project` | none | `operatingConfigurations`, `operatingConfigurations.dependences[0].runsOnlyWith[1]`, `operatingConfigurations.changes[2].realPower[0].mw`, `study.restraintEvaluation`, `study.capabilitySum`, `study.reactiveWithSynchronous`, `study.parallelExportPaths`, `info.capabilityReference`, `assumptions[ua-1].statement`, `basisNotes[choice:capability-sum]` |
| `node` | the `Node` with id `nodeId` | `nodeId` | `component.nominalKv`, `component.role`, `component.impedance.entry.resistance`, `component.inputs[1].config.ctPrimaryA`, `component.tripUnit.sensorA`, `component.fieldForcing.maxMvar`, `component.associatedUnits`, `component.associatedUnits[0]`, `component.basis.source` |
| `element` | the `ProtectionElement` with id `elementId` | `elementId`, and `nodeId` of its relay or breaker | `function.reach`, `function.curve.timeDial`, `currentInputs`, `currentInputs[1]`, `pickupTolerance`, `exclusion.evidenceReference`, `simulations[0].initialMw`, `elementOverride.option`, `elementOverride.unitsBehind`, `elementOverride.load.criterionMvar`, `elementOverride.voltageKv`, `elementOverride.reason` |
| `edge` | the `Edge` with id `edgeId` | `edgeId` | empty, `to` |

Protective elements are stored in `component.elements` of a relay and in
`component.tripUnit.elements` of a breaker; element ids are unique in the
project.

Paths of the user's selections and determinations:

| Stored in | Paths | Used by |
| --- | --- | --- |
| `Project.study` | `study.restraintEvaluation`, `study.capabilitySum`, `study.reactiveWithSynchronous`, `study.parallelExportPaths` (target `project`) | `ChoiceInfo.field` of the catalogue (section 22.2); `choice-changes-outcome` is raised at the field of its choice (section 10.3). |
| `ProtectionElement.elementOverride` | `elementOverride.kind`, `.application`, `.option`, `.unitsBehind`, `.unitsBehind[n]`, `.load`, `.load.criterionMw`, `.load.criterionMvar`, `.voltageKv`, `.statementType`, `.reason`, `.reference`, `.by`, `.date` (target `element`) | `override-invalid` at the field that is not admissible (at `elementOverride.kind` for an own evaluation that is not admissible and for a calculation without a field); `override-less-restrictive` and `statement-on-only-path` (section 16.4); the missing inputs of sections 9.4 and 16.4. |
| `Project.assumptions` | `assumptions[<id>]`, `assumptions[<id>].statement`, `.by`, `.date` (target `project`) | `user-assumption-incomplete`, at the first empty required field (section 22.4). |
| `Project.basisNotes` | `basisNotes[<entry>]` (target `project`) | `basis-note-stale` (section 22.4). |
| `Project.operatingConfigurations` | `operatingConfigurations`; `operatingConfigurations.dependences[n]`, `.dependences[n].unit`, `.dependences[n].runsOnlyWith[m]`; `operatingConfigurations.changes[n]`, `.changes[n].realPower[m]`, `.changes[n].realPower[m].mw`, `.changes[n].realPower[m].reference` (target `project`; `n` and `m` are positions) | `unit-dependence-invalid` at the entry, or at the id that is wrong (the table of section 7, item 2); `configuration-entry-not-applied` at the entry or at the item of `realPower`; `value-out-of-range` at `mw`; the missing input of an empty reference at `reference`; the missing input of the bound at `operatingConfigurations`; an entered Real Power in `ElementResult.inputs` at `mw` (section 7). |

Missing connections and components:

| Missing | `at` |
| --- | --- |
| a CT or VT on a relay input | target `node` (the relay), path `component.inputs[n]` |
| a component (a grid symbol, a bus with a nominal voltage at the GSU) | target `node` of the component next to which it is expected, empty path; target `project`, path `nodes`, when there is none |

`LoadWarning.path` (section 20) is different: it is a path from the root of
the file as read, with list positions (`nodes[3].component.impedance`),
because it describes the file and not the project in memory.

### 19.3 Field rules

`catalog().fields` holds one `FieldSpec` per numeric input field of a node
or of a protective element (the test `every_numeric_input_has_a_field_spec`
finds the fields by exploring the model types of the nodes and of the
elements and fails for a field without a rule; the position of a symbol
on the drawing is not an input). The one numeric input of the project
itself, the Real Power entered for a unit in an operating configuration,
has no `FieldSpec` and adds no scope: its range depends on the unit and is
the rule between fields of item 4, its label is "Real Power of {unit} in
{state}" and its unit is MW (section 7, item 6). A `FieldSpec` holds: scope
(`node` or `element`), kind (`component.type` of the node, or
`function.type` of the element; empty for every element type), path, label,
unit, hard range with inclusive or exclusive bounds, usual range, and a list
of the only allowed values where there is one.

1. A value outside the hard range, or not in the allowed list, raises
   `value-out-of-range` (Error). The value is treated as not usable: the
   options that need it are `invalidInputs`. Where the value is a setting
   of the element that every one of its options reads, or a value of its
   override, the Error is on the element's own record and the element is
   `Incomplete` (section 18, scope rule 1). The Error is raised for every
   field that is entered, also where nothing reads the value (the high
   side of a pickup tolerance while no plot is drawn, the time tolerance
   of an instantaneous element): it then changes no option and is a
   defect of the input all the same. A calculation examines the values it
   reads; the validation of the fields examines all of them.
2. A value outside the usual range raises `value-unusual` (Warning) and is
   used as entered.
3. A field that is not entered raises neither; it is a missing input where
   something needs it. No field that a calculation reads has a default
   standing for a value of the plant or of the relay. In particular these
   have none and are missing inputs until they are entered: `unitCount` of
   an asynchronous resource (a count read as 1 understates the plant);
   `connection` of a CT (delta CTs read as wye overstate every pickup by
   `sqrt(3)`); `voltageUnit` of the voltage settings of 51V-R and 51V-C
   elements and `nominalVoltageBasis` of a voltage input (a line-to-neutral
   value read as line-to-line is `sqrt(3)` too low); `offset` of a distance
   element of shape `mho`, `lens` or `quadrilateral` (section 12.1);
   `curveMultiplesOf` of a pickup band that lies above the setting (a
   curve drawn against the setting and read in multiples of the pickup
   current is slower at every current, section 14.2). The field is no
   number and has no `FieldSpec`: its two values are those of the type
   `CurveMultiplesOf`, and a file with another value is refused on
   loading (section 20.2). The
   test `defaults_cannot_produce_a_pass` holds the list. A list without a
   point is a list that is not entered: the points of a `custom` curve, of
   a restraint characteristic and of a capability curve are missing
   inputs then (sections 13.1, 14.1 and 14.3), and `pointsLower` without a
   point says that no fastest points are entered.
4. Rules between fields, raised as `value-out-of-range` at the first field
   named:

| Rule | At |
| --- | --- |
| `ltc.minKv` not greater than `ltc.maxKv` | `component.ltc.minKv` |
| restraint characteristic: at least two points; voltages do not decrease from point to point (points at one voltage are a step), multiples do not decrease (section 13.1) | `function.restraint.points` |
| custom curve: multiples greater than 1 and strictly increasing, times positive and not increasing; the same for `pointsLower`. A first multiple above 1.1 is allowed and raises `custom-curve-starts-above-pickup` (section 14.1) | `function.curve.points`, `function.curve.pointsLower` |
| custom curve: `pointsLower` nowhere slower than `points` over the multiples that both lists cover (section 14.1, rule 3) | `function.curve.pointsLower` |
| `i2t` curve: `definiteTimeS` greater than 0 (section 14.1) | `function.curve.definiteTimeS` |
| polygon: at least three points; the points enclose an area (section 12.2); no two edges cross, touch or lie on each other, neighbouring edges meeting in their corner only. A point entered again directly after itself, the first point entered again at the end included, is read once. The rule is decided on the points as entered, in the unit of the settings, so that the same points are accepted or refused whatever the ratios of the instrument transformers (section 12.2) | `function.polygon` |
| distance `offset`: not negative for a `quadrilateral` and for a `mho` or `lens` with `offsetForm = forwardReachAndReverseOffset`; signed with `offsetForm = diameterAndOffset` (section 12.1) | `function.offset` |
| pickup band: `noTripMultiple` not greater than `mustTripMultiple` | `pickupTolerance.noTripMultiple` |
| load encroachment and blinders: every reach greater than 0, the angles of the load region on either side of the R axis | covered by the field ranges (item 10) |
| capability curve: no multiple below 1.0 (section 14.3) | covered by the field range (item 11); the curve is then also `capability-curve-invalid` |
| `deltaCtConversion`: `factor` greater than 0, `angleDeg` from -180 to 180 | covered by the field ranges (item 11) |
| entered criterion of an override: `criterionMw` and `criterionMvar` not both 0 (a criterion of 0 MVA gives no limit) | `elementOverride.load.criterionMw` |
| Real Power of a unit in a configuration: above 0 and not above the Real Power basis `MW_b` of the unit; checked where `MW_b` is entered (section 7, item 6) | `operatingConfigurations.changes[n].realPower[m].mw` |

5. Rules between components have their own codes (`elected-below-reported`,
   `capability-curve-invalid`, `tap-winding-invalid`,
   `summed-ct-ratio-mismatch`, `relay-input-unknown`,
   `associated-unit-invalid`, and the others of section 18).
6. The numeric fields of an override (section 16.4, rule 9) have these
   rules, scope `element`, for every element type:

| Path | Unit | Hard range | Usual range |
| --- | --- | --- | --- |
| `elementOverride.load.criterionMw` | MW | 0 to 100000 | none |
| `elementOverride.load.criterionMvar` | Mvar | -100000 to 100000 | none |
| `elementOverride.voltageKv` | kV | 0.001 to 10000 | none |

   The bounds are those of every power and every voltage of the plant
   (item 11); the Reactive Power of a criterion has either sign.

   The other fields of an override are no numbers and have no field rule:
   the lists of allowed values are the enumerations `OverrideKind`,
   `Application` and `StatementType`, a value outside them does not load
   (section 20.2, step 4), and what may be combined is decided by the
   rules of section 16.4 (`override-invalid`).
7. The four compliance choices in `study` are no numbers either. Each is
   one value of its enumeration or `null`; `null` means "not entered" and
   the default of the catalogue is then in effect and is reported as a
   default of the software (section 22.2). This is no silent default of
   item 3: the option in effect and its source are part of every result
   it touches.
8. The numeric fields of an impedance entry (section 8.4) have these
   rules, scope `node`: below `component.impedance` of a `transformer2W`,
   and below `component.z12`, `component.z13` and `component.z23` of a
   `transformer3W`.

| Path below the entry | Unit | Hard range | Usual range |
| --- | --- | --- | --- |
| `baseMva` | MVA | 0.001 to 100000 | none |
| `entry.zPercent` | % | above 0, at most 200 | 2 to 25 |
| `entry.xPercent` | % | above 0, at most 200 | 2 to 25 |
| `entry.rPercent` | % | 0 to 10 | none |
| `entry.xOverR` | none | above 0, at most 10000 | 3 to 100 |

   [Tool] Every one of these ranges has an upper bound, and the base has a
   lower one. The bounds of the base and of X/R lie far outside any
   transformer: the base runs from 1 kVA to 100 000 MVA, where the largest
   generator step-up banks are of the order of 2000 MVA, and the X/R of a
   power transformer stays below 100 (the high curve of the figure of
   section 8.4 reads 57 at 400 MVA). The impedance of a transformer on
   its own rating stays below 25 %, the usual range. A pair impedance of
   a three-winding transformer is often stated on the rating of the
   largest winding and is then a multiple of that: 30 % between two
   windings of 100 MVA is 60 % on 200 MVA. The bound of 200 % leaves room
   for every such entry. The purpose of the bounds is the arithmetic.
   With them every value that sections 8.4 and 8.6 form from the impedance
   entries alone is a finite number in double precision: `R` and `X`, the
   lookup MVA, a pair impedance on the common base (the factor of a change
   of base is at most `10^8`) and a leg of the star. The engine therefore
   holds no path of its own for an impedance value that is entered but
   cannot be represented: a value outside its range is refused at its own
   field by item 1, and nothing else can go wrong there. The test
   `impedance_field_rules_are_those_of_the_rules` holds this table against
   the catalogue.
9. The pickup of an overcurrent element, the fields of a time curve
   (section 14.1) and the fields of the tolerances (section 14.2) have
   these rules, scope `element`. `function.pickup` is a field of the
   element types `overcurrent`, `voltageRestrained` and
   `voltageControlled`, in the unit of the setting (section 11); the
   other fields are the same for every element type.

| Path | Unit | Hard range | Usual range |
| --- | --- | --- | --- |
| `function.pickup` | none | above 0, at most 1000000 | none |
| `function.curve.timeDial` | none | 0 to 10000 | none |
| `function.curve.definiteTimeS` | s | 0 to 1000000 | none |
| `function.curve.referenceMultiple` | x | above 0, at most 1000 | none |
| `function.curve.equation.a` | s | above 0, at most 100000 | none |
| `function.curve.equation.b` | s | 0 to 100000 | none |
| `function.curve.equation.p` | none | 0.001 to 100 | none |
| `function.curve.points[].timeS` | s | above 0, at most 1000000 | none |
| `function.curve.points[].multiple` | x | above 1, at most 1000 | none |
| `function.curve.pointsLower[].timeS` | s | above 0, at most 1000000 | none |
| `function.curve.pointsLower[].multiple` | x | above 1, at most 1000 | none |
| `pickupTolerance.minusPercent` | % | 0 to below 50 | none |
| `pickupTolerance.plusPercent` | % | 0 to below 50 | none |
| `pickupTolerance.noTripMultiple` | x | above 0, at most 10 | 0.8 to 1.2 |
| `pickupTolerance.mustTripMultiple` | x | above 0, at most 10 | 1 to 1.5 |
| `timeTolerance.minusPercent` | % | 0 to below 50 | none |
| `timeTolerance.minusSeconds` | s | 0 to 1000000 | none |

   [Tool] Every one of these ranges has an upper bound, and the exponent
   `p` has a lower one. The upper bounds lie far outside any relay. The
   largest constant of the families of section 14.1 is 120 and their
   exponents lie between 0.02 and 2; the time dial ranges of relays end
   at a few hundred; 1 000 000 s is more than eleven days, where the test
   of Option 5b ends at 900 s; a pickup band lies within a few tenths of
   the setting. The time dial begins at 0 because relays do: the time
   dial multiplier of a GE G60 is set from 0.00 to 600.00 (instruction
   manual 1601-0110-AE4, PDF page 407). A time dial of 0 gives 0 s at
   every multiple above pickup (section 14.1). The purpose of the upper
   bounds is the arithmetic. With them the operating time
   of every curve of section 14.1 is a finite number in double precision
   at every multiple above pickup. The largest is that of a `parametric`
   curve at the first multiple above 1:
   `10^4 x 10^5 / (0.001 x 2.2 x 10^-16)`, about `4.5 x 10^27` s. The
   engine therefore holds no path of its own for an operating time that
   is entered but cannot be represented: a value outside its range is
   refused at its own field by item 1. No lower bound above 0 is needed
   for the same purpose: a time too short to be represented is read as
   0 s, the faster side. The pickup in primary amperes, the capability
   and the full-load current are formed with ratios and ratings of the
   plant; their ranges, and what holds for a value formed from them, are
   in item 11. That
   `definiteTimeS` of an `i2t` curve is greater than 0 is the rule
   between fields of item 4. The test
   `curve_field_rules_are_those_of_the_rules` holds this table against
   the catalogue.
10. The settings of a distance element (section 12.1) have these rules,
    scope `element`, element type `distance`. A reach, an offset and a
    polygon coordinate are in the unit of the settings (section 11.2):
    relay ohms, primary ohms, per unit or percent.

| Path | Unit | Hard range | Usual range |
| --- | --- | --- | --- |
| `function.reach` | none | 0.000001 to 1000000 | none |
| `function.offset` | none | -1000000 to 1000000 | none |
| `function.polygon[].r` | none | -1000000 to 1000000 | none |
| `function.polygon[].x` | none | -1000000 to 1000000 | none |
| `function.resistiveReach` | none | 0.000001 to 1000000 | none |
| `function.mtaDeg` | deg | 1 to 90 | 60 to 90 |
| `function.comparatorAngleDeg` | deg | 1 to 179 | 60 to 120 |
| `function.blinders.resistiveReach` | none | 0.000001 to 1000000 | none |
| `function.blinders.angleDeg` | deg | 1 to 90 | none |
| `function.loadEncroachment.reach` | none | 0.000001 to 1000000 | none |
| `function.loadEncroachment.positiveAngleDeg` | deg | above 0, at most 90 | none |
| `function.loadEncroachment.negativeAngleDeg` | deg | -90 to 0 | none |
| `function.loadEncroachment.resistiveReach` | none | 0.000001 to 1000000 | none |
| `function.loadEncroachment.angleDeg` | deg | above 0, at most 90 | none |

    [Tool] Every one of these ranges has both bounds. Those of the
    reaches lie far outside any relay: the reach settings of distance
    relays run from hundredths of an ohm to some hundreds of ohms at the
    relay; in primary ohms, per unit or percent a reach stays within some
    thousands, and no relay sets six decimals. A comparator angle is
    90 degrees for the circle and lies well inside 1 to 179 degrees for a
    lens or a tomato. The other angle ranges are narrower than the
    setting ranges of some relays, in two places, and what they leave
    out is refused by item 1 and never evaluated by a convention:
    - A maximum torque angle or a blinder angle below 1 degree. A relay
      may offer 0 degrees (impedance angle 0 to 90 degrees, Beckwith
      M-3425A instruction book, PDF page 6). The inclined sides of a
      quadrilateral and a blinder would then lie along the R axis and
      bound no region.
    - A load region that lies wholly above or wholly below the R axis. A
      relay may allow it: both forward load angles of an SEL-351S are set
      from -90 to +90 degrees (instruction manual, PDF pages 157 and
      436). Here the region holds the R axis: its lower angle limit is
      from -90 to 0 degrees, its upper one above 0 and at most 90
      degrees, and 90 degrees is a setting (load encroachment angle 1 to
      90 degrees, Beckwith M-3425A instruction book, PDF page 6). The
      load of a generator lies around the R axis, from unity power factor
      to the angle of the option's load, and a region to one side of it
      is not built. The limit itself is not blocked (section 12.1), so an
      upper limit of 90 degrees blocks nothing on the X axis.
    The purpose of the bounds is the arithmetic. With them every centre,
    radius, width and corner of a characteristic is a finite number in
    double precision, in the unit of the settings and in primary ohms,
    every reach with all its digits, and no inclined side and no blinder
    is parallel to the R axis. The engine therefore holds no path of its
    own for a distance setting that is entered but cannot be represented,
    and reads no setting by a convention of its own: a value outside its
    range is refused at its own field by item 1. The factor that converts
    the unit of the settings to primary ohms (section 11.2) is formed
    with ratios and bases of the plant, whose ranges are in item 11: it
    lies within `10^-50` to `10^50`, the range the engine calculates a
    characteristic in, for every entry in range. The
    sign of `offset` and the polygon are rules between fields of item 4.
    The test `distance_field_rules_are_those_of_the_rules` holds this
    table against the catalogue.
11. Every other numeric field of a node or of an element has these
    rules. A voltage setting of a 51V-R or 51V-C element is in the unit
    of its setting (section 11.2), and the two numbers of a VT ratio are
    in volts or are the ratio itself.

| Scope | Type | Path | Unit | Hard range | Usual range |
| --- | --- | --- | --- | --- | --- |
| `node` | `bus` | `component.nominalKv` | kV | 0.001 to 10000 | 0.2 to 800 |
| `node` | `grid` | `component.nominalKv` | kV | 0.001 to 10000 | 34.5 to 800 |
| `node` | `syncGenerator` | `component.nameplateMva` | MVA | 0.000001 to 100000 | none |
| `node` | `syncGenerator`, `asyncResource` | `component.ratedPf` | none | 0.01 to 1 | 0.8 to 1 |
| `node` | `syncGenerator` | `component.ratedKv` | kV | 0.001 to 10000 | 0.4 to 30 |
| `node` | `syncGenerator` | `component.grossMwReported` | MW | 0.000001 to 100000 | none |
| `node` | `syncGenerator` | `component.electedMw` | MW | 0.000001 to 100000 | none |
| `node` | `syncGenerator` | `component.fieldForcing.maxMvar` | Mvar | 0.000001 to 100000 | none |
| `node` | `syncGenerator` | `component.fieldForcing.coincidentKv` | kV | 0.001 to 10000 | none |
| `node` | `syncGenerator` | `component.fieldForcing.initialMw` | MW | 0.000001 to 100000 | none |
| `node` | `asyncResource` | `component.unitMva` | MVA | 0.000001 to 100000 | none |
| `node` | `asyncResource` | `component.unitCount` | none | 1 to 10000000 | none |
| `node` | `asyncResource` | `component.ratedKv` | kV | 0.001 to 10000 | 0.2 to 36 |
| `node` | `asyncResource` | `component.reportedMva` | MVA | 0.000001 to 100000 | none |
| `node` | `asyncResource` | `component.capabilityCurve.points[].timeS` | s | 0 to 1000000 | none |
| `node` | `asyncResource` | `component.capabilityCurve.points[].multiple` | x | 1 to 1000 | 1 to 3 |
| `node` | `reactiveDevice` | `component.ratedMvar` | Mvar | 0 to 100000 | none |
| `node` | `load` | `component.mva` | MVA | 0 to 100000 | none |
| `node` | `transformer2W` | `component.maxMva` | MVA | 0.000001 to 100000 | none |
| `node` | `transformer2W` | `component.hvKv` | kV | 0.001 to 10000 | none |
| `node` | `transformer2W` | `component.lvKv` | kV | 0.001 to 10000 | none |
| `node` | `transformer2W`, `transformer3W` | `component.detc.inServiceKv` | kV | 0.001 to 10000 | none |
| `node` | `transformer2W`, `transformer3W` | `component.ltc.minKv` | kV | 0.001 to 10000 | none |
| `node` | `transformer2W`, `transformer3W` | `component.ltc.maxKv` | kV | 0.001 to 10000 | none |
| `node` | `transformer2W`, `transformer3W` | `component.uatMeasurement.currentA` | A | 0.001 to 1000000 | none |
| `node` | `transformer2W`, `transformer3W` | `component.uatMeasurement.busKv` | kV | 0.001 to 10000 | none |
| `node` | `transformer2W`, `transformer3W` | `component.uatMeasurement.generatorMw` | MW | 0.000001 to 100000 | none |
| `node` | `line` | `component.nominalKv` | kV | 0.001 to 10000 | 0.4 to 800 |
| `node` | `breaker` | `component.tripUnit.sensorA` | A | 0.001 to 1000000 | none |
| `node` | `breaker` | `component.tripUnit.plugA` | A | 0.001 to 1000000 | none |
| `node` | `breaker` | `component.tripUnit.longTimePickupA` | A | 0.001 to 1000000 | none |
| `node` | `ct` | `component.primaryA` | A | 0.001 to 1000000 | none |
| `node` | `ct` | `component.secondaryA` | A | 1 or 5 | none |
| `node` | `ct` | `component.fullRatioPrimaryA` | A | 0.001 to 1000000 | none |
| `node` | `vt` | `component.ratioPrimary` | none | 0.001 to 10000000 | none |
| `node` | `vt` | `component.ratioSecondary` | none | 0.001 to 10000000 | none |
| `node` | `relay` | `component.inputs[].config.ctPrimaryA` | A | 0.001 to 1000000 | none |
| `node` | `relay` | `component.inputs[].config.ctSecondaryA` | A | 0.001 to 1000 | none |
| `node` | `relay` | `component.inputs[].config.ratedCurrentA` | A | 1 or 5 | none |
| `node` | `relay` | `component.inputs[].config.nominalCurrentA` | A sec | 0.001 to 1000 | none |
| `node` | `relay` | `component.inputs[].config.vtRatio` | none | 0.001 to 1000000 | none |
| `node` | `relay` | `component.inputs[].config.nominalVoltage` | V or kV | 0.001 to 10000000 | none |
| `node` | `relay` | `component.baseMva` | MVA | 0.000001 to 100000 | none |
| `node` | `relay` | `component.baseKv` | kV | 0.001 to 10000 | none |
| `node` | `relay` | `component.baseCurrentA` | A | 0.001 to 1000000 | none |
| `element` | `voltageRestrained` | `function.fullRestraintVoltage` | none | 0.001 to 10000000 | none |
| `element` | `voltageRestrained` | `function.restraint.points[].voltagePu` | pu | 0 to 1.5 | none |
| `element` | `voltageRestrained` | `function.restraint.points[].multiple` | none | above 0, at most 1 | none |
| `element` | `voltageControlled` | `function.controlVoltage` | none | 0.001 to 10000000 | none |
| `element` | every type | `deltaCtConversion.factor` | none | 0.001 to 1000 | 0.5 to 2 |
| `element` | every type | `deltaCtConversion.angleDeg` | deg | -180 to 180 | none |
| `element` | every type | `simulations[].maxMvar` | Mvar | 0 to 100000 | none |
| `element` | every type | `simulations[].coincidentKv` | kV | 0.001 to 10000 | none |
| `element` | every type | `simulations[].initialMw` | MW | 0 to 100000 | none |
| `node` | `transformer3W` | `component.w1.ratedKv` | kV | 0.001 to 10000 | none |
| `node` | `transformer3W` | `component.w1.maxMva` | MVA | 0.000001 to 100000 | none |
| `node` | `transformer3W` | `component.w2.ratedKv` | kV | 0.001 to 10000 | none |
| `node` | `transformer3W` | `component.w2.maxMva` | MVA | 0.000001 to 100000 | none |
| `node` | `transformer3W` | `component.w3.ratedKv` | kV | 0.001 to 10000 | none |
| `node` | `transformer3W` | `component.w3.maxMva` | MVA | 0.000001 to 100000 | none |

    [Tool] Every numeric field of the catalogue is in one of the tables
    of items 6 and 8 to 11, and every one of them has both bounds of a
    hard range or a list of its only values (the test
    `every_field_has_both_bounds_and_is_in_a_table_of_the_rules` holds
    this, and this table against the catalogue). The bounds lie far
    outside any plant: a voltage from 1 V to 10 000 kV, where the highest
    system voltages are about 1200 kV; a power from 1 VA to 100 000 MVA,
    where the largest generating units are below 2000 MVA; a current from
    1 mA to 1 000 000 A, where the current of the largest generator bus
    is some tens of kiloamperes; up to ten million units in one
    asynchronous resource. The Reactive Power of a reactive device and
    the power of a load may be 0, which states that there is none, and
    so may the Reactive Power and the Real Power of a simulation result
    entered on an element, which then states that no synchronous unit
    ran in the simulation (section 8.7). The
    purpose of the bounds is to refuse a slip of the keyboard at its own
    field, and the arithmetic: the ratios `CTR_p`, `VTR_p`, `CTR_i` and
    `VTR_i` of section 11.1, a base impedance and base current of a
    relay, the factor of section 11.2 that converts a distance setting
    to primary ohms (between `10^-44` and `5 x 10^42`) and a pickup in
    primary amperes are finite numbers greater than 0 for every entry in
    range (the test
    `the_factor_of_values_in_range_is_an_argument_the_kernel_accepts`
    holds the bounds of the factor).

    *A value formed from many fields.* A limit, a current of the plant
    or a capability is formed along the path: from a voltage, the ratio
    of every transformer on it and the ratings of every unit behind. No
    range of a field bounds such a value for every plant, however many
    transformers it has in series. Where a value of an option is no
    finite number in double precision, or the limit of a distance
    element in primary ohms is not within `10^-50` to `10^50`, the
    option is `invalidInputs` and its `availabilityReason` says that the
    value cannot be represented with the voltages, ratios and ratings
    entered (section 10.1). Nothing is put in its place and nothing is
    compared. It takes values at the very ends of several ranges at
    once: a limit above `10^50` ohms needs three transformers in series,
    each of 10 000 kV to 1 V.

The user interface may use the same table to mark a field while it is
edited; the engine is the authority.

## 20. File format and migration

### 20.1 Format

1. A project file is one JSON object, UTF-8, the serialisation of `Project`.
   Keys are camelCase. Tagged objects carry their variant in `type`.
2. Every key is always written, with `null` for a value that is not entered.
   "Not entered" (`null`) and zero are different values everywhere. The
   four compliance choices of `study` and `elementOverride` of a
   protective element are `null` until the user enters them; the lists
   `assumptions` and `basisNotes` of the project are empty until then, and
   so are the two lists of `operatingConfigurations` (section 7, item 1).
   `confirmation` is `null` until the user confirms the plant information
   (section 21.3). `migrationNotes` is empty in a project that was not
   migrated (section 20.3).
3. `schemaVersion` is a whole number of at least 1. It is raised by one
   whenever a file written by the new version would be read differently, or
   not at all, by the previous one. The current version is 2. Version 2
   has not been released: until its first release it is changed in place
   (files of version 2 exist only as fixtures and examples, which are
   rewritten with it), and from then on every such change raises the
   number. Files of version 1 stay readable (sections 20.2 and 20.3).
4. `savedBy` names the application and version that wrote the file. It is
   information for support, is written by the shell, and is not part of the
   fingerprint.
5. An object holds every key once. A file may begin with a byte order mark
   (U+FEFF), which editors on Windows add; none is written.
6. *Display-only* keys are the keys left out of the fingerprint (section
   21.2): `savedBy` and `annotations` of the project; `x`, `y`, `rotation`,
   `size` of a node; `waypoints` of an edge; `style` of a bus. `rotation`
   is written as 0, 90, 180 or 270.
7. `confirmation` of the project is left out of the fingerprint as well
   and is no display-only key: the record holds the fingerprint of the
   inputs that were confirmed and cannot be part of it (section 21.3).

### 20.2 Loading

`load_project(json)` returns the project, the version it was migrated from
and a list of warnings. Five steps:

1. The text is parsed to a JSON value; a byte order mark at its start is
   skipped. Not JSON, not an object, `schemaVersion` absent or not a whole
   number of at least 1, or an object that holds one key twice:
   `InvalidProject`. The message gives the line and column, and for a
   repeated key the key and the path of its object. [Tool] A repeated key
   is refused, not resolved: the file states two values for one input, and
   a reader that kept one of them would choose silently.
2. A version newer than the current one is refused (`UnsupportedSchema`,
   naming both versions). For an older version the migration steps are
   applied in order to the JSON value, one step per version: step `n` turns
   version `n` into version `n + 1`. A step is a pure function of the value.
   What a step cannot carry over unchanged it reports as a `migration-note`.
3. The display-only values (section 20.1, item 6) are normalised in the
   JSON value before it is typed. `rotation` is read as a number of
   degrees of either sign and any size and brought to the nearest of 0, 90,
   180 and 270 (a value half-way between two of them to the larger: 45
   becomes 90, -90 becomes 270). A display-only value that cannot be read
   (wrong type, also in the sense of step 5, or `null` where a value is
   required) is replaced by its default; an entry of `annotations` or
   `waypoints` that cannot be read is left out. Every replacement and omission, and every rotation that was
   not a multiple of 90, is reported as `display-value-reset` with its
   path. A display-only value never stops a file from opening and never
   changes a result.
4. The migrated value is parsed into the typed `Project`. Absent keys take
   their defaults. A value of the wrong type is an error (`InvalidProject`);
   it is never replaced by a default. `null` is a value of the fields that
   can be "not entered" (section 20.1) and of no other: elsewhere it is a
   wrong type. The message begins with the JSON path of the value that was
   refused, for example
   `nodes[3].component.impedance.baseMva: invalid type: string "100", expected f64`.
   For a migrated file the path is that of the migrated value. A value
   that is not a value of its enumeration is a wrong value in the same
   way: a compliance choice in `study`, or the kind, the application or
   the statement type of an override, that is misspelt does not load. No
   state exists in which a selection of the user is replaced by a
   default.
5. The typed project is written back to a JSON value and compared, key by
   key, with the migrated value. Every key of the file that the typed
   project does not write is reported as `unknown-field` with its path.
   A value that the file holds as another kind of JSON value than the
   typed project writes is a wrong type as in step 4 and is refused in the
   same way: a list where the format has an object, or an object where it
   has the text of an enumeration, for example
   `study: invalid type: sequence, expected an object`. [Tool] The typed
   reader takes an object from a list by the position of its entries;
   without this comparison `"elementOverride": ["notSubject"]` would take
   an element out of the study, and `"study": []` in a version 1 file
   would pass the row of `restraintEvaluation` (section 20.3) unseen.

Unknown keys never stop a file from opening. They are not kept: saving the
project drops them, and the warning says so. The user interface shows the
warnings when a file is opened.

There is exactly one migration step for every version below the current
one (a test checks it), and one fixture file per version in
`crates/engine/tests/fixtures/` that must load.

### 20.3 Step from version 1 to version 2

Principle: the migrated file means what version 1 read, or a note says
where it does not.

1. A key that is absent from a version 1 file takes its version 1 default
   wherever version 2 has no default or a different one. The step reports
   every value it writes in this way with a `migration-note` at the path
   of the key in the migrated file: "Not entered in the version 1 file;
   the version 1 default {value} was written." The ten rows of the table
   that do so are marked "note of item 1". [Tool] Without the note a value
   that the conversion wrote would stand in the file like a value the
   user entered, and several of them are values that version 2 refuses to
   default (section 19.3, item 3). With it they are in `migrationNotes`
   (item 7) and are laid before the user when the plant information is
   confirmed (section 21.3, item 6).
2. A value whose meaning changed is converted.
3. Where version 1 assumed a value that was not entered, version 2 leaves
   it open: the options that need it report a missing input and a
   `migration-note` says what version 1 assumed. Nothing is assumed in its
   place, so a study can lose a result by migration and never gains a pass.
4. A statement or a selection that version 1 held on an element or on a
   line, and that version 2 holds only as an override with its reason
   (section 16.4), is *not carried over*: the key is dropped and a
   `migration-note` says so, at the place the row names. No override is
   written in its place, because version 1 held no reason, author or date
   for it. Every such row moves the element toward being evaluated, never
   out of the study: an element that version 1 took out by a statement is
   evaluated until the user records the statement again.
5. A key of version 1 whose value states nothing in version 2 is dropped
   without a note: `voltageIteration = converged`, `appliedOn = auto`,
   `tripsGenerator = true`, `scheme = standalone` and `exportOnly = true`,
   and each of these keys when it is absent or `null`. Every other value
   of such a key is dropped with a `migration-note` that quotes it, also a
   value that version 1 did not know and would have refused
   (`tripsGenerator = "false"`, `voltageIteration = 7`): the step removes
   the key before step 4 of section 20.2 can see its type, so it never
   removes one without a word unless it stated nothing. The element, or
   the relays on the line, are then evaluated.
6. A key that version 1 did not know is not read, whatever version 2
   would make of it: `elementOverride`, `pickupTolerance` and
   `timeTolerance` of an element, `operatingConfigurations`, `assumptions`,
   `basisNotes`, `confirmation` and `migrationNotes` of the project,
   `study.capabilitySum`, and every other
   key that is not in the format of version 1. Version 1 ignored such a
   key, so the file never meant it. The step removes it before the rows
   run and reports it as `unknown-field` with its version 1 path. No
   element leaves the study, and none gains Option 5b, by a key that
   version 1 did not read. [Tool] The keys of version 1 are a fixed table
   in the step, taken from the model of version 1; it does not change
   when version 2 gains a key.
7. The step writes every `migration-note` it reports into
   `migrationNotes` of the migrated project, in the order reported: a list
   of `MigrationNote`, each with the `path` and the `message` of the note.
   The list is saved with the project and is part of the fingerprint. The
   tool does not remove an entry, and the interface offers no way to edit
   or to remove one: a note records what the conversion did. The notes
   are laid before the user when the plant information is confirmed
   (section 21.3, item 6).
8. A migrated project has no dependence and no change of an operating
   configuration, because version 1 did not know the key (item 6): every
   unit is independent, and every operating configuration that section 7
   generates is evaluated. It has no confirmation either.

| Version 1 | Version 2 |
| --- | --- |
| `study.voltageIteration` (`converged`, `standardOnePercent`) | not carried over: the closed form of section 8.5 is the only method. For `standardOnePercent` a note at `study`: the closed form is used (0.999615 against 0.999610 per unit on the standard's Option 1b example). Any other value: a note at `study` that quotes it (item 5) |
| `study.restraintEvaluation` absent | `atCalculatedVoltage` (what version 1 did), so an existing study is not changed silently. The value is then entered in the file, and the basis record shows the choice as selected (section 22.2); the default of version 2 for a new study is `atFullVoltage`. Note of item 1, which adds: "The conversion entered this compliance choice; no user selected it." |
| `study.capabilitySum`, `study.reactiveWithSynchronous`, `study.parallelExportPaths` absent | not entered. The defaults of the catalogue are in effect and are reported as defaults of the software (section 22.2). No migrated element gains Option 5b by the default of its sum: the option stays unavailable until a curve reference and the tolerances are entered (below), and its result then names the sum in effect |
| relay `programmed` (one CT ratio, one VT ratio, base values) and elements naming `ct`, `vt`. An element measured the CT it named, or "the only CT wired to the relay"; version 1 never summed CTs | one relay input for every CT and every VT of the relay: first those named by its elements, then those wired to it and named by none (`i`, `i2`, ..., `v`, `v2`, ...), each with the programmed ratio (note when there is more than one); every signal edge re-pointed to the input of its CT or VT, so that two CTs are never left on one input (note for a CT or VT that no element named); a CT or VT that an element named without a drawn signal edge gets the edge (note); `baseMva`, `baseKv` moved to the relay |
| element `ct`, `vt` | `currentInputs` (a list with the input of the named CT) and `voltageInput`. Nothing named: an empty list or no voltage input; with several inputs of that kind the choice is then a missing input (note). A name that is not a CT or VT of the file, also one that is no text, is not carried over (note that quotes it) |
| element `exclusion.number = N` | `exclusion.exclusion = eN` |
| element `scheme = distanceSupervisor` | the key is dropped. Without an exclusion claim: a claim of Exclusion 3 without supervised element (note). With a claim of another exclusion: that claim is kept and the note says that the supervisor role was not carried over |
| element `scheme` with any other value than `standalone` and `distanceSupervisor` (supervisory element of a communication-assisted scheme) | not carried over; note on the element: the element is evaluated until "not subject to PRC-025" is recorded on it (override of kind `notSubject`, section 16.4) |
| element `tripsGenerator = false` | not carried over; note on the element: the element is evaluated until "not subject to PRC-025" is recorded on it. A value that is neither `true` nor `false`: a note on the element that quotes it (item 5); the element is evaluated |
| element `optionOverride` | `elementOverride` of kind `calculation` with that `option` and the four text fields empty. It is an election where the option lies in the cell the tool derives; outside that cell the override needs its reason, and the element is `Incomplete` until it is entered (section 16.4, rule 5) |
| element `appliedOn` other than `auto` | not carried over; note on the element: the tool now determines the application from the position of the current transformers; set an override with the application if another is meant |
| element `simulation` | `simulations` (list with that one entry) |
| element `tolerancePercent` | `pickupTolerance` of form `percent`, the value as `minusPercent` and as `plusPercent` (version 1 had one symmetric value, so the low side is entered) |
| directional overcurrent kinds | plain kinds with the element's `direction` (note when the direction was non-directional) |
| overcurrent kind and curve that disagree by section 9.1 (a 51 with a `definiteTime` curve; a 50 with any other family, also the `ieeeVeryInverse` that version 1 read for a curve without a family) | carried over unchanged (note at `function.kind`: the element is not evaluated until the kind or the curve is changed, `overcurrent-kind-contradicts-curve`; an element then entered as a 50 at the interconnection is evaluated under a row written for another relay type and carries the mark "extends Table 1", section 9.2). Nothing is converted, because either of the two may be the wrong one |
| distance `reverseOffset` | `offset` |
| distance `lensAngleDeg = a` (90 = circle, more than 90 = lens) | `comparatorAngleDeg = 180 - a` (less than 90 = lens, section 12.1; note unless `a` = 90) |
| distance `blinders` (reach = perpendicular distance from the origin) | the same with `measure = perpendicular` |
| distance `loadEncroachment` | the same with `type = impedanceArc` |
| 51V-R `minimumMultiplier = m` | restraint points (0, m), (m, m), (1, 1). Key absent: `m = 0.25`, the version 1 default (note of item 1). Key present and empty: restraint not entered (note) |
| time curve without `family` | `ieeeVeryInverse`, the version 1 default (the version 2 default is `definiteTime`; note of item 1) |
| inverse-time curve with `definiteTimeS` other than 0 (version 1: a delay added to the curve) | the value is not used (note: the curve is read without the added delay, which is the faster reading) |
| `transformer2W` without `role` | `gsu` (what version 1 assumed; note of item 1) |
| `transformer2W` `baseMva`, `zPercent`, `xOverR` | `impedance`: `zAndXOverR` when X/R was entered; otherwise `zOnly` with no resistance choice (note: the choice of D3 must be made) |
| `transformer2W` `tap`, de-energised | `detc = fitted` with its in-service voltage. Without an in-service voltage: `detc` not stated (note: version 1 used the rated voltage) |
| `transformer2W` `tap`, on-load | `ltc`; `detc` not stated (note: version 1 had one tap changer per transformer, so whether a de-energised one is fitted as well was never stated) |
| `transformer3W` `w1Kv`, `w2Kv`, `w3Kv`, `maxMva` | windings `w1`, `w2`, `w3` with rated voltage and that rating; role as above, with its note; `detc` not stated (note: version 1 had no tap data and used the rated voltages) |
| `uatMeasurement` | unchanged (note: Option 13b now needs `associatedUnits` and the date) |
| `asyncResource` capability curve (list of points) | `capabilityCurve` with interpolation `step` and an empty reference (note); an empty or absent list becomes "not entered" (note: version 1 read it as a flat 1.0 per unit) |
| `asyncResource` `electedMw`, `electedMvar` | `reportedMva = sqrt(MW^2 + Mvar^2)`. With one of the two only, or a value that is not a number: `reportedMva` not entered (note; a value that is not a number is quoted) |
| trip unit without `plugA` | left empty (note: version 1 used the sensor rating) |
| `ct` without `secondaryA` | 5 A (what version 1 assumed; note of item 1) |
| `ct` without `connection` | `wye`, the version 1 default (version 2 has no default; note of item 1) |
| `asyncResource` without `unitCount` | 1, the version 1 default (version 2 has no default; note of item 1) |
| 51V-R, 51V-C without `voltageUnit` | `secondaryVoltsLineToLine`, the version 1 default (version 2 has no default; note of item 1) |
| relay `programmed` without `nominalVoltageBasis` | `lineToLine` on every voltage input, the version 1 default (version 2 has no default; note of item 1, one for each voltage input) |
| distance of shape mho, lens or quadrilateral without `reverseOffset` (version 1 read it as 0) | `offset` not entered (note: enter the offset of the relay, 0 for a characteristic through the origin) |
| `line` with `exportOnly = false` | not carried over; note at the line: the statement that the line is not used exclusively to export energy is now made on each relay (section 4.3); and note on every element with CTs on a terminal of the line: the element is evaluated until "not subject to PRC-025" is recorded on it. An element has CTs on a terminal of the line when one of its CTs, or for a trip unit its breaker, has a terminal in the electrical node (section 3.1) of port `a` or `b` of the line. A value of `exportOnly` that is neither `true` nor `false`: a note at the line that quotes it (item 5); the relays on the line are evaluated |
| `vt` without `ratioSecondary` | 1 (the version 1 default; note of item 1) |

The notes on tap changers are written for transformers whose ratio is used
(roles `gsu`, `collector`, `interconnection`). The objects `programmed` and
`tap` are consumed by the step; keys in them that version 1 did not know
are reported under item 6 like every other. A `programmed` or a `tap` that
is not an object cannot be read: nothing of it is carried over, the values
it would hold are not entered, and a `migration-note` at its path says so.
A `study` that is not an object is left as it is by the step and is
refused by section 20.2, step 4 or 5, so that no file opens with the row
of `restraintEvaluation` left out.

Version 1 had no time tolerance; version 2 reads none until both of its
terms are entered (section 14.2), so no migrated element gains Option 5b or
an exclusion check by a value that was assumed. Version 1 had no pickup
band either: its one tolerance becomes the form `percent`, so the step
never writes `pickupTolerance.curveMultiplesOf`. The key was added to
the form `band` of version 2 in place (section 20.1, item 3): it is
written like every key, `null` until the user enters it, and a file of
version 2 without it reads as not entered. The files of version 1 are
unchanged.

Fixtures: `crates/engine/tests/fixtures/project-v1.json` and one file per
case in `crates/engine/tests/fixtures/v1/`; the test
`every_v1_case_is_tested` holds their list. A file stays as it is once it
is there; what the files are expected to load as follows the items and the
table above.

## 21. Report interface

The report is produced by `crates/report` from the project and its
evaluation, and so is the document "Recommendations" (section 21.4). The
crate is not part of the engine; its interface is fixed here because it is
the second consumer of the result contract.

### 21.1 Functions and data

The interface is declared in `crates/report/src/lib.rs`:

```
build_report(project: &Project, evaluation: &Evaluation, assets: &ReportAssets) -> Result<ReportModel, ReportError>
build_recommendations(project: &Project, evaluation: &Evaluation) -> Result<ReportModel, ReportError>
render_pdf(model: &ReportModel, today: (year, month, day)) -> Result<Vec<u8>, ReportError>
```

`ReportModel`, `ReportSection`, `ReportSectionKind`, `ReportBlock`,
`ReportField`, `ReportAssets` and `ReportError` are serialisable types of
that crate, exported to TypeScript like the types of the engine
(`cargo test -p prc025-report export_bindings`). The browser reaches
`build_report` through the binding `build_report_json(project, evaluation,
assets)` of `crates/wasm`, which returns the `ReportModel` as JSON or fails
with the `ReportError` as JSON.

1. `build_report` is pure and runs natively and in the browser. It performs
   no arithmetic and formats no number: every figure it prints is a
   `Quantity.text`, a `CalcStep` or another text of the evaluation.
2. `ReportModel` holds what was evaluated (standard, engine version,
   version of the report crate, file format version, fingerprint), the
   title, the footer that is printed on every page, and a list of
   `ReportSection`. A section has a kind (`identification`, `basis`,
   `diagram`, `summary`, `element`, `notSupported`, `exclusions`,
   `assumptions`, `diagnostics`, `recommendation`), a title, the id of
   its element where it has one, and a list of `ReportBlock`:
   `paragraph`, `fields` (label and
   value), `table` (column titles and rows of text), `steps` (a list of
   `CalcStep`), `rxPlot`, `tccPlot`, `diagram` (the SVG) and `notice` (a
   severity and a text). A block holds texts of the evaluation, the two
   fixed notices of the catalogue (sections 16.4 and 21.4), the name and
   the date of the confirmation record of the project (section 21.3) and
   plot data, and nothing else. The preview in the user interface and the
   PDF are two renderings of the same model.
3. `render_pdf` exists in native builds only (feature `pdf`). The date is an
   argument: neither the engine nor the report reads a clock.
4. `ReportAssets` carries what the engine does not have: the one-line
   diagram as drawn by the user interface (`diagramSvg`). Requirements: one
   SVG document, no `foreignObject`, no script, no external reference, text
   in the font bundled with the report or converted to outlines. An asset
   that does not meet them is refused with the `ReportError`
   `invalidAssets`.
5. Plots are drawn by the report crate from `RxPlot` and `TccPlot`
   (section 17.5), from the same points the user interface draws.
6. `ReportError`: `staleEvaluation` (both fingerprints),
   `engineVersionMismatch` (both versions), `notConfirmed` (the state of
   the confirmation, section 21.3), `invalidAssets` (the reason),
   `notImplemented`, `typeset` and `pdf` (the message of the typesetter).
7. State of this revision: the types and the functions exist with these
   signatures, `build_recommendations` of section 21.4 among them.
   `build_report` and `build_recommendations` make the two checks of
   section 21.2 and the check of section 21.3, in this order, and then
   return the `ReportError` `notImplemented`; `render_pdf` returns the
   same. The content below is built with the
   engine.

Content of the report, in the terms of Measure M1 (evidence that the
settings are in accordance with Attachment 1). The sections stand in the
model in the order of this table:

| Part | Kind of its sections | Source |
| --- | --- | --- |
| Identification: entity, facility, document number, revision, signatories, revision history | `identification` | `Evaluation.projectInfo` |
| What was evaluated: standard, engine version, file format version, fingerprint; "Plant information confirmed by {by} on {date}." (section 21.3, item 8) | `basis` | `Evaluation`; `Project.confirmation` |
| One-line diagram | `diagram` | `ReportAssets.diagramSvg` |
| Summary: the headline with the counts, then by device and element the status text, the mark "extends Table 1", the governing option and the margin | `summary` | `summary`, `devices`, `elements` |
| Basis of the study: eight groups, one section each (below) | `basis`, `assumptions`, `notSupported` | `Evaluation.basis`, `Evaluation.orphanNotes`, `overrideResult`, `notSupported` |
| Per element: location and application, with the row of section 6 that decided or the application set by the user; generation behind; inputs with provenance; settings as entered, at the relay and in primary quantities; the configurations evaluated, each with the combinations it also stands for; every option with every configuration, the governing one marked; calculation steps; limit, setting, margin; plots; the override beside what the tool determined without it, with the notice on an override; the basis entries that apply | `element` | `ElementResult`; `catalog().overrideNotice` |
| Exclusions: text of the exclusion, justification, evidence, and "claimed, not verified by the tool" where the engine could not check it | `exclusions` | `exclusion` |
| Diagnostics and missing inputs | `diagnostics` | `diagnostics`, `missing` |

*Basis of the study.* The part prints the basis record (section 22.5) in
eight groups, each a section of its own with the group as its title, in
this order:

| # | Group | Kind | Content |
| --- | --- | --- | --- |
| 1 | Compliance choices | `basis` | For each choice in the record: the question, the option in effect with its statement, "default of the software" or "selected by the user", the origin, the user's wording. |
| 2 | Operating configurations | `basis` | The entry `configurations` with its statement (section 7, item 15) and the whole list of `Evaluation.configurations`: the dependences; by group every state with its name and its units in service; a state the user de-selected marked "not evaluated" with its reason; a Real Power the user entered marked as the user's with its reference, also on a state that is not evaluated. |
| 3 | Assumptions of the software that were applied | `assumptions` | The entries that extend Table 1 first, each marked "extends Table 1"; then the others. Each with statement, the state where it has one, origin, reference, effect, the elements it applies to and the user's wording. |
| 4 | Selections made through inputs | `basis` | Each with its statement, every node or element with the entered value and its reference or basis text, and the user's wording. The stated source of an installed ratio that differs from the programmed ratio is among them, also in the state `unverified` (section 16.1, note 11). |
| 5 | Assumptions of the user | `assumptions` | Each with title, statement, what it applies to, reference, author and date; an incomplete one is printed as incomplete. |
| 6 | Determinations per element | `basis` | The elected option; the override with its kind, its reason, reference, author and date, what the tool determined without it (`overrideResult.withoutOverride`) and the notice on an override (`catalog().overrideNotice`, section 16.4); the exclusion claim. |
| 7 | Elements not supported | `notSupported` | Each reason with its message and the equipment concerned, and how it was resolved: lifted by an override, answered by an own evaluation, or open (section 16.3). |
| 8 | Stale and orphan notes | `basis` | Notes written for another state of their entry and notes whose entry is no longer in effect: the note, what it was written for and, where the entry is still in the record, its present state. |

1. A group without an entry is printed with the sentence "None." and is
   never left out: the reader sees that nothing was chosen, not that
   something was not printed.
2. The statement of the software in an entry is always printed. A note of
   the user is printed with it under "User's wording" and never in
   its place; a note that is not current is printed under "User's
   wording, written for: {writtenFor}" (section 22.4).
3. Each element page prints the titles of the basis entries that apply to
   the element (`ElementResult.basis`), the statement in full of every
   entry that extends Table 1, and the statement of the entry
   `configurations` where it is marked as selected by the user, so that a
   verdict formed without a de-selected state, or with a Real Power
   entered by the user, says so on its own page. The entered Real Power
   values that the element used are among its inputs, each with its
   state, its unit and its reference (section 7, item 6).
4. The feature-request sentence (section 16.3) is shown in the interface
   only. No section of the report contains it.

*Status texts.* The interface and the report show the status of an element
with the same text. It follows from `status` and, where the element has an
`overrideResult`, from its kind:

| `status` | `overrideResult` | Text |
| --- | --- | --- |
| `Compliant` | absent | "Compliant" |
| `Compliant` | kind `calculation` | "Compliant (override)" |
| `NonCompliant` | absent | "Non-compliant" |
| `NonCompliant` | kind `calculation` | "Non-compliant (override)" |
| `NotApplicable` | absent, or kind `calculation` with the same status without the override | "Not applicable" |
| `NotApplicable` | kind `calculation`, another status without the override (section 17.2, rule 2) | "Not applicable (override)" |
| `NotApplicable` | kind `notSubject` | "Not applicable (user's statement)" |
| `EntityEvaluated` | kind `ownEvaluation` | "Evaluated by the user" |
| `Incomplete` | any | "Incomplete" |
| `NotSupported` | any | "Not supported" |
| `Excluded` | absent, or kind `calculation` with the same status without the override | "Excluded" |
| `Excluded` | kind `calculation`, another status without the override (section 17.2, rule 2) | "Excluded (override)" |

1. An element with `extendsTable1` shows the mark "extends Table 1" beside
   its status text, in the summary and on its page.
2. Beside "Not applicable (user's statement)", "Not applicable
   (override)", "Excluded (override)" and "Evaluated by the user" the
   status that the tool determines without the override is shown
   (`overrideResult.withoutOverride`): "determined by the tool:
   Compliant, Option 1a, margin +12.4 %" or "determined by the tool: Not
   supported".
3. An element with an `overrideResult` shows two columns, "determined by
   the tool" and "set by the user", one row for each entry of
   `overrideResult.fields` with the entered value, the tool's value and
   the ratio, and below them the reason, the reference, the author, the
   date and the notice on an override (`catalog().overrideNotice`).
4. The roll-up of a relay or trip unit is the text of its worst status,
   without a part in brackets, and, when `DeviceResult.byOverride` is not
   0, the number: "Compliant, 2 by override". The roll-up of the study
   reads the same way (section 17.2).
5. The headline of the summary gives the counts of `Summary` one by one,
   in this order, a count of 0 left out except the first: "n compliant, m
   compliant by the user's override, n non-compliant, m non-compliant
   by the user's override, n incomplete, n not supported, n evaluated
   by the user, n excluded, n not applicable (m by the user's
   statement)", followed, when `extendedBeyondTable1` is not 0, by "n of
   the verdicts extend Table 1". A result by override, a statement or an
   own evaluation is never added to "compliant".

### 21.2 Fingerprint

`study_fingerprint(project)` is the SHA-256 digest, in lower-case
hexadecimal, of the project written as JSON with object keys sorted, no
white space, and the display-only keys removed: `savedBy` and `annotations`
of the project; `x`, `y`, `rotation`, `size` of a node; `waypoints` of an
edge; `style` of a bus. The key `confirmation` of the project is removed
with them (section 21.3).

Two facts of an edge that have no meaning (section 3.1) are brought to one
form before the digest is taken, so that redrawing a connection does not
make an evaluation stale:

1. the port of an edge end on a `bus` is replaced by the fixed name `p`
   (all ports of a bus are one terminal, whatever their names);
2. the two ends of every edge are put in order, by node id and then by port
   name (an edge has no direction).

Everything else is included: names, references, notes, the ids of the
edges, and the order of nodes, edges and elements. The port of an edge end
on any other component is a different terminal and changes the digest. The
only reference that names an end of an edge is a diagnostic at `from` or
`to` of that edge; an evaluation made before the ends were swapped names
the other end there and is otherwise the evaluation of the same study.

Included is also everything the user chose or determined: the
compliance choices in `study`, the dependences and the changes of the
operating configurations, `elementOverride` and the exclusion claim of
every element, and the lists `assumptions` and `basisNotes` of the
project. A report is therefore tied
to the basis it prints: after a change of a choice, of an override, of an
assumption or of a note the evaluation is stale and no report is built
from it. The feature-request sentence is no part of the project and of no
fingerprint (section 16.3).

`Evaluation.inputFingerprint` is the fingerprint of the project evaluated.
`build_report` refuses to build a report (`ReportError`, stale evaluation)
when `study_fingerprint(project)` differs from it, or when
`evaluation.engineVersion` is not the version of the engine linked into the
report crate. The fingerprint and both versions are printed on every page.
The fingerprint is a consistency check, not a security feature.

### 21.3 Confirmation of the plant information

Owner's addition of 2026-12-20. A report is issued only when the user has
confirmed the plant information, the parts included that the tool built
by inference or by default. The results on the screen are not held back.

1. *The record.* `Project.confirmation` is `null` or one `Confirmation`:

   | Field of `Confirmation` | Content |
   | --- | --- |
   | `by` | The name of the user who confirms. Text. |
   | `date` | The date of the confirmation. Text. |
   | `fingerprint` | `inputFingerprint` of the evaluation whose list the user confirmed (section 21.2). |
   | `engineVersion` | `engineVersion` of that evaluation. |
   | `states` | The ids of all states of `Evaluation.configurations` of that evaluation, evaluated or not (section 7, item 4). |

   The interface writes the record when the user confirms the list of
   item 6, and takes the last three fields from the evaluation that was
   laid out. A record therefore never covers more than the user saw:
   written from an evaluation that is not that of the project as it
   stands, it is `lapsed` from the start (item 3). The interface pre-fills
   `by` from the name of `info.preparedBy` and `date` with the current
   date, visibly and editable. The project has one record; a new
   confirmation takes the place of the earlier one.
2. *Tied to the inputs and to the version of the tool.* What the user
   confirms is a view of an evaluation (item 6), and an evaluation is
   fixed by two things: the inputs and the version of the engine
   (`evaluate` is deterministic, section 2).
   - *The inputs.* The key `confirmation` is left out of the fingerprint,
     because the record holds the fingerprint. Every other key of the
     project that is not display-only (section 20.1, item 6) is part of
     it, so every change of an input that can alter a result, a text of a
     result or a line of the report changes the fingerprint. Moving a
     symbol, a waypoint or an annotation, and redrawing a connection in
     the two ways of section 21.2, do not.
   - *The version.* [Tool] Another version of the engine can build
     another list from the same inputs: another default of a compliance
     choice that is not entered (section 22.4, rule 9), a corrected
     typical curve, a corrected search for the units behind an element,
     another rule for the states. The fingerprint does not see this. A
     confirmation therefore holds for the version it was made with and
     for no other. No finer comparison is made: the tool does not try to
     tell which versions build the same list.
   - The identification, the signatories and the revision history are
     inputs like the others and are part of the fingerprint: a name of an
     approver entered after the confirmation lapses it. The interface
     therefore offers the confirmation as the last step before a report.
3. *State* (`ConfirmationState`):

   | State | When |
   | --- | --- |
   | `notConfirmed` | The record is `null`, or its `by` or its `date` is empty (no character other than white space, as section 16.4 defines empty). |
   | `confirmed` | `by` and `date` are not empty, `fingerprint` equals `study_fingerprint(project)` and `engineVersion` equals the version of the engine. |
   | `lapsed` | `by` and `date` are not empty and one of the two differs: the inputs were changed after the confirmation, or the plant information was confirmed with another version of the tool. |

   One function of the engine holds this rule,
   `confirmation_state(project)`. The interface and the report crate call
   it, and nothing else decides the state. `states` plays no part in it.
   The tool does not remove a lapsed record: the interface shows by whom
   and when the plant information was last confirmed, until the user
   confirms again.
4. *No part of an evaluation.* `evaluate` does not read the record, and an
   `Evaluation` holds nothing of it: no state, no name and no diagnostic.
   [Tool] The record is outside the fingerprint. An evaluation that
   carried a copy of it could be out of date without being stale (section
   21.2), and a report built from it could print a name that the file no
   longer holds, or none. The state is read from the project where it is
   needed. While it is not `confirmed` the interface shows a standing
   notice, one of two fixed texts of the catalogue:

   | State | Text |
   | --- | --- |
   | `notConfirmed` | `catalog().notConfirmedNotice`: "The plant information is not confirmed. The results are shown. No report and no recommendations are issued until the user confirms it." |
   | `lapsed` | `catalog().confirmationLapsedNotice`: "The plant information was confirmed for other inputs or with another version of the tool. The results are shown. No report and no recommendations are issued until the user confirms it again." |

   Beside the second the interface shows `by` and `date` of the record.
   The notice decides nothing: every element is evaluated, and every
   result, limit and plot is shown.
5. *What is not issued.* `build_report` and `build_recommendations`
   (section 21.4) return the `ReportError` `notConfirmed`, with the state,
   unless `confirmation_state` of the project passed to them is
   `confirmed`. The check is made after the two checks of section 21.2.
   The three together leave one evaluation from which a report is built:
   the one with the fingerprint and the version that the record holds,
   which is the evaluation whose list the user confirmed. Nothing else is
   held back.
6. *What the user confirms.* Before the record is written the interface
   lays out what the tool built by inference or by default. The list is a
   view of the evaluation and of the project: no part of it is formed for
   the screen, and there is no second list to keep in step with the
   result.

   | Laid out | Read from |
   | --- | --- |
   | The unit dependences and the generated operating configurations, with every de-selection and every entered Real Power. A state that was not in the list when the plant information was last confirmed is marked "new" | `Evaluation.configurations` (section 7, item 16); the mark by `Confirmation.states` (section 7, "What the user sees", item 3) |
   | For each enabled element, the generating units the tool found behind it and the units of its generator zone | `ElementResult.generation`, `ElementResult.derivation` |
   | For each enabled element, the application and the rows of Table 1 the tool placed it under | `ElementResult.application`, `Derivation.applicationRule`, `OptionResult.rows` |
   | Every value the tool supplied in place of an entry: for each transformer whose resistance was not entered, the X/R read from the typical curve and the MVA it was read at | `Derivation.transformers`: every `ImpedanceUsed` with the `source` `typicalXOverR`, its `xOverR` and its `lookupMva` (section 8.4) |
   | Every assumption of the software that was applied, with the elements it was applied to | the entries of `Evaluation.basis` of the kind `softwareAssumption` (section 22.1) |
   | The compliance choices left at the default of the software, labelled "default of the software" | the entries of `Evaluation.basis` of the kind `choice` with the source `softwareDefault` (section 22.2) |
   | The notes of the conversion of an older project file | `Project.migrationNotes` (section 20.3, item 7) |

   The typical X/R is the one number the tool supplies in place of an
   entry: no other field that a calculation reads has a default (section
   19.3, item 3). What a relay preset filled in is laid out with the
   assumptions: every element of a relay with a preset lists the register
   entry `manufacturer-curve-constants` (section 22.1). A value that the
   conversion of a version 1 file wrote is laid out with its note
   (section 20.3, item 1).
7. *One confirmation.* The record covers the whole list. The operating
   configurations have no review of their own. A state that is generated
   for the first time comes with a change of a unit or of a dependence,
   or with another version of the engine. Either lapses the confirmation,
   and the list is laid out again with that state marked "new".
8. *Printed.* The report and the document "Recommendations" print "Plant
   information confirmed by {by} on {date}." in the part "What was
   evaluated", with `by` and `date` of `Project.confirmation`, read after
   the check of item 5.

### 21.4 The document "Recommendations"

Owner's addition of 2026-12-20. The compliance report is evidence of the
settings as found and proposes nothing. A separate document tells the
user, for every element whose setting does not meet the standard, what
the setting would have to be.

```
build_recommendations(project: &Project, evaluation: &Evaluation) -> Result<ReportModel, ReportError>
```

1. The document is a second product of the report interface and no second
   calculation. `build_recommendations` is pure, performs no arithmetic
   and formats no number (section 21.1, item 1): every value it prints is
   a text of the evaluation. It makes the checks of `build_report`
   (sections 21.2 and 21.3) and returns a `ReportModel` with the title
   "Recommendations", which `render_pdf` renders. The browser reaches it
   through the binding `build_recommendations_json(project, evaluation)`.
2. *The notice.* One fixed text, held as data of the catalogue
   (`catalog().recommendationsNotice`), stands at the top of the
   document, and the interface shows it beside the limits on the screen:

   "These values are limits for relay loadability under PRC-025-2 only.
   They do not consider coordination with other protection, protection of
   the equipment, fault detection or any other standard. Check a setting
   against those before applying it."
3. *Which elements.* One section of kind `recommendation` for every
   enabled element with the status `NonCompliant`, by the tool's own
   determination or with an override, in the order of the report. An
   element with any other status has no entry: the tool gives a limit only
   where it evaluated the element and found the setting short of it. A
   document without an entry says "No element is non-compliant." below
   the headline of item 6, which counts the elements that have no entry
   by their status.
4. *An entry* holds, all of it read from the `ElementResult`:
   - the element, its relay and its status text, with the mark "extends
     Table 1" where the element carries it (section 21.1);
   - the present setting as entered (`SettingInterpretation.entered` of
     the compared setting), with its value at the relay and in primary
     quantities;
   - for every option that is `available`: the option with its row of
     Table 1 (`OptionResult.rows`); its limit as one value, the bound in
     the unit of the entered setting (`Limit.inSettingUnit`, section
     10.2), under the label "at least" for a pickup and "at most" for a
     reach or a control voltage (`Limit.kind`); and the name of the
     configuration that governs the option
     (`ConfigurationOutcome.configurationName` of the outcome marked
     `governing`). The entry gives the limit in no other form:
     `Limit.primary` and `Limit.secondary` are no bound on a setting
     (section 10.2) and stay in the report;
   - the mark "allows the most" on the option with
     `OptionResult.leastRestrictive` (section 10.3);
   - for every option in the state `missingInputs`: the option and the
     inputs that would open it (`OptionResult.missing`, each with what is
     expected there);
   - where the requirement is no single number, that is, where
     `Limit.inSettingUnit` is empty (Option 5b; a distance
     characteristic for which section 10.2 gives no bound): the
     requirement as a
     sentence (`Limit.statement`) and the plot of the element (`tccPlot`
     or `rxPlot`);
   - what the limits rest on, as the element page of the report prints it
     (section 21.1, rule 3 of the basis of the study): the statement of
     the entry `configurations` where it is marked as selected by the
     user, with the Real Power values the user entered that the element
     used (`ElementResult.inputs`, each with its name and its
     reference), and the statement in full of every entry that extends
     Table 1;
   - with an override: the notice on an override
     (`catalog().overrideNotice`, section 16.4), because the limits then
     rest on the user's determination.

   [Tool] The document is handed on apart from the report. A limit that
   was formed without a de-selected state, or with a Real Power entered
   by the user, therefore says so in its own entry: de-selecting the
   configuration with every unit in service lowers every "at least"
   value.
5. The document gives limits and picks no setting. The bound of section
   10.2 is the first value at the printed decimals for which the option
   is met in every configuration evaluated; the tool does not know the
   setting steps of the relay, and no entry says which step to choose.
6. The head of the document repeats what was evaluated and the
   confirmation (section 21.3, item 8), and prints the headline of the
   summary (section 21.1, status texts, rule 5), so that a reader of
   this document alone sees how many elements are incomplete, not
   supported or evaluated by the user and have no entry. The fingerprint
   and both versions are printed on every page, as in the report.
7. *On the screen.* The interface shows the same limits at any time,
   whether the plant information is confirmed or not, from the same
   fields, under the same labels and with the notice of item 2 beside
   them.

## 22. The basis record

Owner decision D8 and section 1.1, principle 7. The basis record is the
list of everything that was chosen or assumed for a result, by the software
or by the user. It is returned with every evaluation and printed in the
report. It changes no number: a number is changed by an input, a choice or
an override. The record shows on which of them, and on which assumptions of
the software, each result rests.

*What the study stores.* The four compliance choices in `study` (section
22.2), the dependences and the changes of the operating configurations
(section 7), the override and the
exclusion claim of each element (sections 16.4 and 15), the inputs
themselves, and two lists of the project: `assumptions`, the assumptions of
the user, and `basisNotes`, the notes of the user on entries the
software made (section 22.4). All of it is part of the file and of the
study fingerprint (section 21.2), so a report is tied to the basis it
prints.

*What the engine returns.* `Evaluation.basis` is the record, a list of
`BasisEntry`. `ElementResult.basis`, `OptionResult.basis` and
`CalcStep.basis` are lists of keys of that list (section 17.1).
`Evaluation.orphanNotes` holds the notes of the user whose entry is not
in the record (section 22.4). Every entry carries its full text, so an
evaluation is self-contained and the report prints the text that was in
force when it was calculated.

| Field of `BasisEntry` | Content |
| --- | --- |
| `key` | Unique in the record. Its form is given by the kind (table below). |
| `kind` | `choice`, `softwareAssumption`, `inputSelection`, `operatingConfigurations`, `electedOption`, `elementOverride`, `exclusion` or `userAssumption` (`BasisKind`). |
| `source` | `softwareDefault` or `userSelected` (`BasisSource`). Shown as "default of the software" and "selected by the user". |
| `origin` | `standardText`, `standardWorkedExample`, `engineeringJudgement` or `userChoice` (`BasisOrigin`). An entry of the catalogue, a register entry or an option of a choice, has one of the first three (`AssumptionOrigin`); `userChoice` is the origin of what the user selected or entered. Shown as "text of the standard", "worked example", "engineering judgement" and "choice of the user". |
| `extendsTable1` | True when, by the entry, the element is evaluated although no row of Table 1 is written for its relay type at its location or for its arrangement (section 22.1, rule 5). |
| `title` | Short name. |
| `statement` | What is in effect, as a sentence. For an entry the software made it is the software's own text, which the user cannot change; it is always printed. |
| `state` | What is in effect, in a fixed short form written by the engine: the option of a choice, the entered values, the de-selected operating configurations, the devices drawn open. Numbers in it follow section 17.4. A note of the user is held against it (section 22.4). |
| `reference` | The passage of the standard, the section of this document, or the reference the user entered. |
| `effect` | `conservative`, `neutral` or `lessConservative` (`AssumptionEffect`) for a register entry and for a choice; `null` for every other kind. |
| `howToChange` | Text for the reader: the input, the choice or the override that changes what is in effect, or "fixed". For a register entry it is the text of the register. For every other kind it names the field that holds the selection: the field of the choice (`ChoiceInfo.field`), `operatingConfigurations`, the fields of the input (section 22.3), `elementOverride` or `exclusion` of the element, `assumptions[<id>]`. |
| `by`, `date` | Who and when, where the user's record holds them: an override, an elected option, an assumption of the user. Empty otherwise. |
| `appliesTo` | The ids of the elements the entry applies to, in file order. Empty: the entry holds for the whole study, or it applies to no element (rule 8). |
| `note` | The note of the user on this entry, or `null` (`UserNote`: `text`, `writtenFor`, `current`, `by`, `date`; section 22.4). |

Kinds, keys and what each entry holds:

| `kind` | `key` | One entry for | `source` | `origin` | `title`, `statement`, `reference` | `state` |
| --- | --- | --- | --- | --- | --- | --- |
| `choice` | `choice:<id>` | a compliance choice (section 22.2) | `softwareDefault` when the field of the choice is not entered, otherwise `userSelected` | that of the option in effect | The question of the choice; the statement of the option in effect; the passage of the choice. | The id of the option in effect, for example `vectorAtRatedPowerFactor`. |
| `operatingConfigurations` | `configurations` | the study (section 7, item 15) | `softwareDefault` while nothing is in effect: no dependence in effect, no state de-selected and no entered Real Power applied. Otherwise `userSelected`, also while `unit-dependence-invalid` stands | `engineeringJudgement` (D2) with `softwareDefault`, otherwise `userChoice` | "Operating configurations". The statement is that of section 7, item 15: "Every operating configuration that the units and their dependences allow was evaluated."; with a state de-selected, "Only the operating configurations left selected by the user were evaluated." in its place; after either, where an entered Real Power is applied in a state that is evaluated and can be used, "A Real Power entered by the user was used in place of the Real Power basis of a unit."; while `unit-dependence-invalid` stands, "No operating configuration was formed: a unit dependence is invalid." alone. The reference: with nothing in effect "Design rules, section 7, items 3, 4 and 8 (design decision D2)"; otherwise, for each de-selected state, its name and its reason, and for each applied Real Power the name of the state, the name of the unit and the reference of the entry, in the order of the items of `state`. | Items joined by `; `: `dep:<unitId>=<ids of runsOnlyWith joined by +>` for each dependence in effect, in file order; then `off:<stateId>` for each de-selected state; then `mw:<stateId>:<unitId>=<the entered Real Power>` for each applied Real Power, also on a de-selected state (`mw:CTG1+STG:STG=95.00 MW`). The last two kinds stand in the order of the states (section 7, item 4), the units of a state in file order. Nothing in effect: `generated`. While `unit-dependence-invalid` stands: `invalid`. |
| `softwareAssumption` | `assumption:<id>` | an entry of the register (section 22.1) | `softwareDefault`; one exception (section 22.1, rule 4) | that of the register | Those of the register. | Empty. For `switching-state-as-drawn`: the ids of the breakers drawn open, in file order, joined by `, `. |
| `inputSelection` | `input:<id>` | an input of the closed list (section 22.3) | `userSelected` | `userChoice` | Title and statement of the list; the reference holds the references the user entered. | One item for each node or element concerned (section 22.3). |
| `electedOption` | `elected:<elementId>` | an election inside the derived cell (sections 10.3 and 16.4) | `userSelected` | `userChoice` | "Elected option"; the reason, where one is entered; the reference of the override. | The elected option, for example `1b`. |
| `elementOverride` | `override:<elementId>` | an override that needs a reason (section 16.4) | `userSelected` | `userChoice` | "User's determination"; the reason; the reference of the override. | The kind; for `notSubject` the statement type; for `calculation` the entered fields, as `OverrideResult.fields` gives them. |
| `exclusion` | `exclusion:<elementId>` | an exclusion claim, and each element of a trip unit stated non-adjustable (section 15) | `userSelected` | `userChoice` | "Exclusion claimed"; the justification; the evidence reference. For a non-adjustable trip unit: "Trip unit stated non-adjustable (Exclusion 8)". | The exclusion as stored, for example `e3`; `e8` for a non-adjustable trip unit. |
| `userAssumption` | `user:<id>` | an assumption of the user (section 22.4) | `userSelected` | `userChoice` | As entered by the user. | What it applies to: the names of the elements and nodes named, in the order entered, an id that names nothing as entered; `the whole study` when no id is entered. |

The record is complete. It holds, in this order:

1. *Compliance choices.* Every choice of the catalogue that affected at
   least one evaluated option, or that the user selected: once, with
   the option in effect and the elements it affected (section 22.2). In the
   order of the catalogue.
2. *Operating configurations.* One entry `configurations`, always.
3. *Assumptions of the software.* Every entry of the register that was
   applied to at least one element, with those elements (section 22.1). In
   the order of the register.
4. *Selections made through inputs.* Every input of the closed list that
   at least one element uses, with the nodes or elements, the entered
   values and their references (section 22.3). In the order of the list.
5. *Determinations per element.* For every enabled element, in file order:
   its elected option or its override, with reason, reference, author and
   date; then its exclusion claim, or the statement that its trip unit is
   non-adjustable.
6. *Assumptions of the user.* Every entry of `Project.assumptions`, in
   file order.

Rules:

7. Entries are formed for enabled elements. A disabled element is not
   evaluated (section 16.1, rule 1); its `basis` is empty and it is in no
   `appliesTo`.
8. `ElementResult.basis` names every entry that applies to the element, in
   the order of the record: every entry whose `appliesTo` holds the
   element, and of the entries that hold for the whole study the entry
   `configurations`, when at least one configuration was evaluated for the
   element, and every assumption of the user for the whole study. A
   choice that the user selected and that affected no element has an
   empty `appliesTo` and is named by no element; so has an assumption of
   the user that names only disabled elements (section 22.4, rule 3).
9. With an override that needs a reason, the basis of the element is that
   of the result the `ElementResult` holds (section 16.4): the entries of
   the run with the override for the kind `calculation`, and those of the
   run without it, listed for information, for the kinds `notSubject` and
   `ownEvaluation` and for a calculation that is not applied (rule 2 of
   section 16.1). The entries of the run without the override include the
   register entry of its verdict: `verdict-by-any-met-option` is listed
   where that run ends in a verdict
   (`overrideResult.withoutOverride.status`), although the status of the
   element itself is no verdict. The entry `override:<elementId>` is named
   in every case. An assumption of the software that the override replaced
   is not listed: the override says what took its place.
10. Nothing in the record is read out of a message. A consumer reads the
    key, the kind, the source and the origin (section 17.3) and prints the
    texts as they are.
11. Every fixture states the keys of `ElementResult.basis` for each of its
    elements, for parts 1 to 5 of the record.

### 22.1 The register of the software's assumptions

Every rule that this tool adds to the text of the standard, and every
convention it takes from the worked examples, is an entry of one register,
held as data (`catalog().assumptions`, type `Assumption`). The register is
the software's part of the record. Section 23 is the list of the points it
is written from.

| Field of `Assumption` | Content |
| --- | --- |
| `id` | Stable identifier, kebab-case. The key of its entry is `assumption:<id>`. |
| `topic` | The topic the entry is listed under, one of the closed list below (`AssumptionTopic`). The interface and the report group the register by it. |
| `title` | Short name. |
| `statement` | The assumption, in short sentences, one statement in each. |
| `origin` | `standardText`, `standardWorkedExample` or `engineeringJudgement` (`AssumptionOrigin`). `standardText`: the requirement, Attachment 1 or Table 1 states it. `standardWorkedExample`: a convention of an example calculation of the Application Guidelines. `engineeringJudgement`: a rule of the tool where these are silent or do not decide the point. A passage of the Application Guidelines that is no example calculation does not change the origin; the reference cites it. |
| `reference` | Where it comes from: the passage of the standard first, where there is one, with the page for an example of the Application Guidelines, then the section of this document, written "design rules, section ...". |
| `effect` | `conservative`, `neutral` or `lessConservative`, relative to the literal text of the standard or, where that text is silent, to the method of its worked example. `conservative`: the tool gives the more restrictive setting limit, or it withholds a pass. `neutral`: no effect on the setting limit; it is also given where the standard has neither a text nor a worked example to compare with. `lessConservative`: the tool gives the less restrictive setting limit. |
| `extendsTable1` | True when, by the entry, the element is evaluated although no row of Table 1 is written for its relay type at its location or for its arrangement. An entry that only says how a quantity inside a written row is obtained is not marked (rule 5). |
| `howToChange` | The input, the choice or the override that changes it, or "Fixed.". |

*Wording.* The texts of the catalogue that the user and the auditor
read are written for a reader who has not seen the source:
the titles, statements, references and "how to change" texts of the
register, the texts of the choices (section 22.2) and of the inputs
(section 22.3), and the messages of the "not supported" reasons (sections
1.3 and 16.3). They use plain words and short sentences, and the terms of
the standard as the standard writes them. An input is named by its label
(`catalog().fields`) or in plain words, a role or a kind in words. A
decision of the owner of the tool is cited as "design decision D2". The
tool is "the tool" or "the software". No such text holds code font, a
field path, a name of the code or an e-mail address; a test holds this
for every one of them. A field path that the interface needs is a data
field of its own (`ChoiceInfo.field`, `BasisInputInfo.fields`).

*Topics.* The register is ordered by topic. `catalog().assumptionTopics`
holds the topics with their titles (`AssumptionTopicInfo`: `id`, `title`),
in this order:

| `topic` | Title | Entries |
| --- | --- | --- |
| `scopeAndTopology` | Scope and topology | 6 |
| `generationAndConfigurations` | Generation and operating configurations | 8 |
| `voltage` | Voltage | 13 |
| `optionsAndCriteria` | Options and criteria | 9 |
| `settingsAndRatios` | Settings and ratios | 4 |
| `distanceElements` | Distance elements | 2 |
| `voltageDependentOvercurrent` | Voltage-dependent overcurrent | 1 |
| `timeCharacteristicsAndCapability` | Time characteristics and capability | 4 |
| `exclusions` | Exclusions | 4 |

1. Completeness. Every `CalcStep` and every row of the table of section 6
   that applies a [Tool] rule carries the id of its register entry
   (`CalcStep.basis`, section 17.1). The basis of an option is the union
   over its steps. The basis of an element is the union over its options
   and its derivation, with the entries that its status and its verdict
   rest on. The column "Listed on every element" of the table below
   states, for every entry, the elements that list it; each condition is
   read from the model and the result.
2. An entry is in the record when at least one element lists it. Its
   `appliesTo` holds those elements.
3. The catalogue holds the entries in the order of the table below: by
   topic, the entries of one topic together. A test compares the table
   with the catalogue, word for word. Another keeps the register and
   section 23 in step (section 23), and the column "Points" with it.
4. Source. An entry of the register is a default of the software
   (`softwareDefault`). The one exception is `switching-state-as-drawn`:
   it is marked `userSelected` when at least one breaker of the project is
   drawn open, and its `state` lists those breakers. The state as drawn is
   then the user's selection of the state studied.
5. Extensions of Table 1. Three entries of the register extend Table 1:
   `three-winding-star-equivalent`, `row-of-nearest-relay-type` and
   `hybrid-sum-away-from-gsu`. With the option `allConnectedGeneration`
   of the choice `parallel-export-paths` (section 22.2) they are the four
   cases of section 16.3 in which the tool calculates beyond the literal
   rows. An element whose status is a verdict and whose `basis` names at
   least one entry with `extendsTable1` shows the mark "extends Table 1"
   beside its status (`ElementResult.extendsTable1`), and
   `summary.extendedBeyondTable1` counts these elements (section 17.2). No
   review step follows: the verdict stands, and the entry says on what it
   rests. For every other entry of the record `extendsTable1` is false: an
   option elected outside the derived cell is documented by the override
   itself (section 9.2). An entry that only says how a quantity inside a
   written row is obtained is not marked: the ratio chain
   (`ratio-chain-through-every-transformer`), the flow for the calculated
   voltage (`calculated-voltage-flow-of-the-zone`) and the reactive
   devices added at 130 % (option `addAt130Percent` of the choice
   `reactive-devices-with-synchronous`). Its `effect` says in which
   direction it acts.
6. An assumption of the software is changed where `howToChange` points: by
   an input, a compliance choice, an operating configuration or an
   override. Its text is not edited. The user adds wording to it by a
   note (section 22.4).

The entries, as the catalogue holds them. The last two columns are not
fields of the catalogue: the elements that list the entry, and the points
of section 23 it is written from. A point in brackets left as a rule of
its own (table at the end of section 23).

| `id` | `topic` | Title | Statement | `origin` | Reference | `effect` | `extendsTable1` | How to change | Listed on every element | Points |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `switching-state-as-drawn` | `scopeAndTopology` | One switching state | One switching state of the plant is studied, the state as drawn. A breaker drawn open is open and every other device is closed. No other state is evaluated. | `engineeringJudgement` | Design rules, section 1.2, item 5, and section 5.4, item 1 | `neutral` | false | The drawing: a breaker is drawn open or closed. Another switching state is another study. | whose cut is made (section 5.4, item 1) | (7) |
| `uat-is-a-load` | `scopeAndTopology` | A unit auxiliary transformer is a load | Wherever the tool follows the connections of the plant, a unit auxiliary transformer (UAT) is open. Its windings are not joined, and it is a load at each of its terminals. No generating unit is reached through it. | `engineeringJudgement` | Design rules, section 4.2, and section 5.4, item 1 | `neutral` | false | The role of the transformer. | whose cut is made, when the project holds a transformer of role `uat` (section 5.4, item 1) | 39 |
| `application-by-ct-position` | `scopeAndTopology` | Application by the position of the CTs | On the generator side of the GSU the rows of Table 1 are chosen by what the current transformers of the element carry. The generating units behind the current transformers are compared with all the units whose output enters the GSU. Where the units behind are synchronous, the rows of the generating unit (Options 1 to 3) are used in three cases: the current transformers are on the neutral lead of a unit, they carry one unit alone with no transformer, load or reactive device behind them, or they carry only a part of the units that enter the GSU. In every other case the rows of the GSU (Options 7 to 9) are used. Where the units behind are asynchronous, the rows of the generating unit (Options 4 to 6) are used when the current transformers carry only a part of the units that enter the GSU, and the rows of the GSU (Options 10 to 12) when they carry all of them. The relay type does not decide, with one exception. A directional overcurrent element (67) at a synchronous unit that is the only unit on its GSU is evaluated under Options 9a to 9c, the rows of Table 1 that name the 67 on the generator side of the GSU. | `engineeringJudgement` | Design rules, section 6, rows 8 to 11 and rules 1 and 2 | `neutral` | false | An override of the element with the application (design rules, section 16.4). | whose application is decided by rows 8 to 11 of section 6 (`Derivation.applicationRule` 8 to 11) and is not selected by an override | (8), (44), (56), (57) |
| `neutral-side-ct-measures-its-unit` | `scopeAndTopology` | CTs on the neutral lead | Current transformers on the neutral lead of a generating unit measure that unit and nothing else. The unit is the generation behind the element. | `engineeringJudgement` | Design rules, section 5.2 | `neutral` | false | The drawing: where the current transformers are connected. | whose cut holds a neutral-side CT (section 5.2) | 55 |
| `outside-table-1-by-location` | `scopeAndTopology` | Elements outside Table 1 by their location | An element receives the status "Not applicable" in two cases. In the first it is on the low-voltage side of a unit auxiliary transformer. In the second no generating unit and no high-voltage terminal of a unit auxiliary transformer is behind its current transformers. Nothing is calculated for such an element. | `engineeringJudgement` | Applicability 4.2 (Facilities); Application Guidelines, Options 13a and 13b, page 48 (relays on the low-voltage side of a unit auxiliary transformer); design rules, section 6, rows 1 and 5, and section 16.1 | `neutral` | false | The drawing, or an override of the element with the application (design rules, section 16.4). | whose status is `NotApplicable` with the code `low-side-uat` or `no-generating-unit-behind` (section 16.1, rules 8 and 9) | 75 |
| `outside-table-1-by-direction` | `scopeAndTopology` | Elements outside Table 1 by their direction | An element other than a distance element that is directional toward the generating units receives the status "Not applicable". At a unit auxiliary transformer an element that is directional away from the transformer receives it as well. The direction is the one entered for the element. Nothing is calculated for such an element. | `engineeringJudgement` | Table 1, column Relay Type (directional toward the Transmission system); Application Guidelines, pages 25 and 27 (a relay directional toward the generator); design rules, section 9.1, and section 16.1 | `neutral` | false | The direction entered for the element. | of a type other than 21 whose status code is `directional-toward-generation`, and every element whose status code is `directional-away-from-uat` (section 16.1, rule 10) | 75 |
| `larger-of-nameplate-and-reported-mva` | `generationAndConfigurations` | MVA basis of an asynchronous resource | The MVA basis of an asynchronous resource is the larger of its aggregate nameplate and the capability reported to the Transmission Planner. | `engineeringJudgement` | Attachment 1, Generators (the aggregate maximum complex power capability reported to the Transmission Planner); Table 1, Options 4, 5a, 10 to 12 and 17 to 19 (the maximum aggregate nameplate MVA); design rules, section 4.1, item 3 | `conservative` | false | The reported capability, the unit nameplate rating and the number of units of the asynchronous resource. | with an asynchronous resource among its relevant units (section 7, item 7) | 1 |
| `asynchronous-criterion-at-rated-power-factor` | `generationAndConfigurations` | Real Power and Reactive Power of an asynchronous resource | The criterion of an asynchronous resource is formed at its MVA basis and its rated power factor. The Real Power is the MVA basis times the rated power factor. The Reactive Power is the MVA basis times the sine of the power factor angle, taken as supplied to the system. The rated Reactive Power of the reactive devices behind the element is added to it. | `standardWorkedExample` | Table 1, Options 4 and 5a (at rated power factor); Application Guidelines, example calculations for Options 4 and 5a, pages 75 to 79; design rules, section 4.1, item 3, and section 9.4 | `neutral` | false | The rated power factor of the asynchronous resource. | with an asynchronous resource among the units of the criterion of a calculated option (section 9.4) | 79 |
| `synchronous-condenser-as-static-device` | `generationAndConfigurations` | Synchronous condenser | A synchronous condenser is treated like a static reactive device. It contributes its rated Reactive Power and is no generating unit. The standard does not name it. Table 1 includes any static or dynamic reactive power devices in the rows for asynchronous generation, and the tool takes the condenser as such a device. The Reactive Power criterion of a synchronous generating unit, 150 % of its nameplate MW, is not applied to it. | `engineeringJudgement` | Table 1, Options 4, 5a, 5b, 10 to 12 and 17 to 19 (static or dynamic reactive power devices); design rules, section 4.1, item 6 | `neutral` | false | The rated Reactive Power of the device. A higher value is entered where the machine is to count for more than its rating. | with a reactive device of kind `synchronousCondenser` in its part behind (section 5.4, item 6) | 5 |
| `reactive-devices-in-every-configuration` | `generationAndConfigurations` | Reactive devices in every configuration | A reactive device has no in-service state. Where reactive devices are part of the criterion, every device behind the element enters at its rated Reactive Power in every operating configuration, whichever units are in service. | `engineeringJudgement` | Table 1, Options 4 and 5a (including the Mvar output of any static or dynamic reactive power devices); design rules, section 5.6, and section 7, item 11 | `conservative` | false | The rated Reactive Power of the reactive device, or the drawing. | with a reactive device in its part behind and a calculated option whose criterion includes it (section 5.6) | 77 |
| `loads-not-subtracted` | `generationAndConfigurations` | Plant load is not subtracted | Loads are never subtracted from the generation behind an element. The auxiliary load supplied through a unit auxiliary transformer is not subtracted either. The criterion is formed from the gross capability of the generating units behind the element. | `standardText` | Table 1, Options 7a and 14a (100 % of the aggregate generation gross MW reported to the Transmission Planner); design rules, section 4.1, item 7 (design decision D2) | `neutral` | false | Fixed. A criterion net of load is entered in an override of the element, with its reason (design rules, section 16.4). | with a load or a transformer of role `uat` in its part behind and at least one calculated option | 78 |
| `in-service-units-at-full-criterion` | `generationAndConfigurations` | Units in service at their full criterion | In every operating configuration each unit in service is taken at its full Reactive Power criterion and, unless the user entered another Real Power for it in that configuration, at its full Real Power basis, all at the same time. A Real Power that the user entered for a synchronous unit in one configuration is used in that configuration alone and is listed with its reference. It is the user's statement that the unit cannot reach its reported capability in that configuration, and the criterion is then lower than at the reported capability. | `engineeringJudgement` | Attachment 1, Generators (the maximum gross Real Power capability reported to the Transmission Planner); Table 1, Options 7a to 9c and 14a to 16b (the aggregate generation); design rules, section 7, item 6 (design decision D2) | `conservative` | false | The Real Power entered for a unit in an operating configuration. Which units are in service together is changed by the operating configurations. | with a calculated option whose criterion (section 9.4) or calculated voltage (sections 8.5 and 8.6) is formed from the units in service | 2, 83 |
| `most-restrictive-configuration-governs` | `generationAndConfigurations` | The most restrictive configuration governs | Every option is calculated for every operating configuration that is evaluated for the element. The result of the option is that of the configuration with the smallest margin. It is not always the configuration with the most units in service. An option is met only when it is met in every one of these configurations. An option that cannot be calculated in one of them is not available. A configuration that the user de-selected is not evaluated, and the tool adds none in its place. A warning says when none of the configurations evaluated has all units behind the element in service at their full Real Power basis, the generation that Table 1 names. | `engineeringJudgement` | Table 1, Options 7a to 9c and 14a to 16b (the aggregate generation); design rules, section 7, items 10 and 14, and sections 10.1 and 10.2 (design decision D2) | `conservative` | false | The operating configurations of the study. | for which at least one configuration is evaluated (section 7, item 10) | 52, 76 |
| `asynchronous-resources-in-service-together` | `generationAndConfigurations` | Asynchronous resources as one group | The asynchronous resource symbols of a plant are taken in service or out of service together, as one group. Every operating configuration of the synchronous units is evaluated with the group in service and with the group out of service, unless the user de-selects one of the two. A configuration with only a part of the resources in service is not evaluated. | `engineeringJudgement` | Table 1, Options 4, 5a, 10 to 12 and 17 to 19, which state the asynchronous criteria for the maximum aggregate nameplate MVA; design rules, section 7, item 3 | `neutral` | false | Fixed. The group as a whole is kept in service, or taken out of service, by the operating configurations. Where a part of the resources runs alone, the voltage of that case is entered in an override of the element (design rules, section 16.4). | whose relevant units hold two or more resource symbols (section 7, item 3) | 3 |
| `nominal-voltage-is-system-nominal` | `voltage` | Nominal voltage | The nominal voltage of Table 1 is the system nominal voltage entered in the drawing. It is never the rated or tap voltage of a transformer winding. For a relay on the generator side of the GSU it is the nominal voltage entered at the high-voltage terminals of the GSU. For a relay on the Elements that connect the GSU to the Transmission system it is the nominal voltage entered at the relay location. Option 13a is the exception: Table 1 writes it for the winding nominal voltage of the unit auxiliary transformer. | `standardWorkedExample` | Table 1, column Bus Voltage; Application Guidelines, example calculations, input values, page 57, and Option 2a, pages 67 and 68; design rules, section 8.1 | `neutral` | false | The nominal voltage entered for the bus, the line or the grid symbol. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | with a calculated option other than Options 13a and 13b | 80 |
| `ratio-chain-through-every-transformer` | `voltage` | Ratio chain | The voltage at a relay on the generator side of the GSU is referred through the in-service ratio of every transformer between the relay and the GSU, the GSU included. The voltage rise across the transformers between the relay and the GSU is neglected, which gives the lower voltage. Table 1 names the GSU turns ratio only. A line or a cable has no impedance in the tool. No voltage drop and no loss is calculated along it. | `engineeringJudgement` | Table 1, column Bus Voltage (the turns ratio of the generator step-up transformer); design rules, sections 4.3, 8.2 and 8.5 | `conservative` | false | The rated voltages and the tap changer data of the transformers. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | whose ratio chain (section 8.2) holds a transformer other than the GSU, or with a `line` on the path from the relay location node to `N_hs` | 18 |
| `ltc-at-lowest-voltage-end` | `voltage` | On-load tap changer | An on-load tap changer on the GSU is taken at the tap that gives the lowest generator bus voltage, as Attachment 1 requires. The tool treats an on-load tap changer on a transformer between the relay and the GSU in the same way: it is taken at the end of its range that gives the lowest voltage at the relay. The standard does not state this for such a transformer. | `standardText` | Attachment 1, Transformers (the tap that results in the lowest generator bus voltage); design rules, section 8.3, item 3 | `conservative` | false | The on-load tap changer data of the transformer. | whose ratio chain holds a transformer with `ltc` entered | 19 |
| `no-ltc-unless-entered` | `voltage` | No on-load tap changer unless entered | A transformer for which no on-load tap changer is entered is taken to have none. Its ratio is formed from the rated voltages, or from the in-service tap voltage of a stated de-energised tap changer. | `engineeringJudgement` | Design rules, section 8.3, items 1, 2 and 5 | `neutral` | false | The on-load tap changer data and the de-energised tap changer data of the transformer. | whose ratio chain holds a transformer without `ltc` | 20 |
| `calculated-voltage-per-unit-convention` | `voltage` | Per-unit convention of the calculated voltage | For a calculated voltage the impedance of the GSU is used as entered, on its own MVA base. The voltage bases are the system nominal voltage on the high side and that voltage times the in-service ratio on the low side. No correction is made for the difference between winding voltage and nominal voltage. | `standardWorkedExample` | Attachment 1, Transformers (the nameplate impedance at the nominal turns ratio); Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65; design rules, section 8.5 (per-unit system) | `neutral` | false | Fixed. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | with an option whose voltage is calculated (`VoltageBasis.kind` is `calculatedTwoWinding` or `calculatedThreeWinding`) | 21 |
| `calculated-voltage-flow-of-the-zone` | `voltage` | Flow for the calculated voltage | The flow through the GSU for a calculated voltage is that of every unit in service whose output leaves the plant through that transformer, whether the unit is behind the element or not. Synchronous units enter at their Real Power basis, with 150 % of their nameplate MW as Reactive Power. Asynchronous resources enter at their MVA basis and rated power factor. The 115 % or 130 % margin is not applied. Reactive devices and loads are not credited. | `engineeringJudgement` | Table 1, Options 1b, 2b, 7b, 8b and 9b (the calculated generator bus voltage; the method of the standard is written for one unit behind one transformer); design rules, section 8.5 (flow; transformers and units of the calculation), and section 7, item 7 (design decision D2) | `neutral` | false | The operating configurations of the study. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | with an option whose voltage is calculated, as in the row above | 22, 58 |
| `closed-form-calculated-voltage` | `voltage` | Closed form of the calculated voltage | The calculated voltage of a two-winding GSU is the exact solution of the voltage equation, in closed form. The iteration of the standard's own example is not used. That iteration starts at 0.95 per unit and stops below 1 % change. On the Option 1b example of the standard the closed form gives 0.999615 per unit and that iteration gives 0.999610 per unit. The standard prints 0.9998 per unit there, from rounded intermediate values. At the largest load the transformer can carry the two solutions of the equation fall together, and beyond it there is none. The tool gives no voltage at that load, beyond it, or within about one part in a million below it, where the computer arithmetic no longer gives the voltage reliably. The option is then not available. | `engineeringJudgement` | Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65 (the iteration); design rules, section 8.5 (method and limiting load; design decision D5) | `neutral` | false | Fixed. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | with an option calculated by the closed form (`VoltageBasis.method` is `exactClosedForm`, section 8.5) | (23), 86 |
| `three-winding-star-equivalent` | `voltage` | Three-winding GSU or collector transformer | A three-winding GSU or collector transformer between the relay and the Transmission system enters the voltages of the element by its in-service ratio. For a calculated voltage it enters by its star equivalent, with the winding toward the Transmission system held at 0.85 per unit. Attachment 1 states that a multiple-winding transformer is "not directly addressed by the criteria in Table 1". | `engineeringJudgement` | Attachment 1, Transformers (generators connected to a multiple-winding transformer); design rules, sections 8.2 and 8.6 (design decision D4) | `neutral` | true | An override of the element with the option and the voltage at the relay location (design rules, section 16.4). | that has a three-winding transformer of role `gsu` or `collector` on the path from its relay location node to the grid and whose application is not `uat` (section 8.6, item 7) | 25, (72) |
| `typical-x-over-r-curve` | `voltage` | Typical X/R of a transformer | Where the user selects the typical X/R for an impedance entered as Z only, the ratio is read from the medium curve of IEEE C37.010-2016, Figure 30. That figure shows a band between a low and a high curve, and the IEEE standard names no typical value within it. Reading the medium curve is a choice of the tool. At 5, 20, 100 and 400 MVA the low curve reads about 5.3, 8.6, 20.7 and 35.3, the medium curve 11.0, 18.0, 32.3 and 46.7, and the high curve about 17.0, 25.3, 43.9 and 57.0. A lower X/R gives a higher calculated voltage. The curve is read at the MVA base times a multiplier for the cooling class, by linear interpolation in the logarithm of the MVA. The multiplier is 1.67 for the cooling class ONAN, 1.33 for ONAF below 16 MVA and 1.25 from 16 MVA, and 1.00 for OFAF. It refers the base to the forced-oil-and-air rating of the transformer, which is 1.67 times its self-cooled rating. The class to select is the one to which the MVA base belongs. That is ONAN for the self-cooled rating and ONAF for the first forced-cooled rating. It is OFAF for the highest rating of a transformer with two forced-cooled stages, whatever the nameplate calls that stage, and for a transformer that has forced cooling only, such as ODAF or OFWF. The curve is not meant for a dry-type transformer or for one built with a special impedance. For these the resistance is entered, or pure reactance is selected. Outside 2.5 to 500 MVA the end value is held. The curve is for 60 Hz. The tool read the 24 points of the curve from the published figure, with an accuracy of about 0.2 in X/R; the IEEE standard gives the curve as a figure and tabulates no values. The figure was read twice, independently, and the two readings agree within 0.12. The points are typical values and not data of the transformer. The user who selects the typical X/R for a transformer accepts them for it. The document of the engineering assumptions and compliance choices of the tool prints the points, so that they can be checked against the figure, and the result shows the MVA at which the curve was read and the X/R used for every transformer that uses it. With a resistance the calculated voltage is higher than with a pure reactance, the method of the standard's example: by 0.2 % on that example. The current limit is then 0.2 % lower and the impedance limit 0.4 % higher. | `engineeringJudgement` | Attachment 1, Transformers (the nameplate impedance); Application Guidelines, example calculations for Options 1b and 7b, page 62 (Eq. 13, the impedance used as a reactance); IEEE Std C37.010-2016, clause 5.3.2, Table 23 (page 87), Table 25 (page 88) and Figure 30 (page 89); design rules, section 8.4 (design decision D3) | `lessConservative` | false | The impedance of the transformer: the resistance and the reactance, or the impedance and the X/R ratio, are entered. Pure reactance gives the lowest calculated voltage. | with a calculated voltage that uses an impedance entered as `zOnly` with `typicalXOverR` | 24 |
| `simulation-at-real-power-basis` | `voltage` | Simulation result and the Real Power basis | A simulation result is used only when the Real Power before field forcing entered with it is at or above the Real Power basis of the synchronous units in service behind the element. For a synchronous unit that basis is the elected capability where one is entered, otherwise the reported gross capability; where the user entered a Real Power for the unit in an operating configuration, it is that value in that configuration. The Application Guidelines name the capability reported to the Transmission Planner as the initial condition. A result taken at a lower Real Power is not used, and the option is not calculated. | `engineeringJudgement` | Application Guidelines, Synchronous Generator Simulation Criteria, page 32; design rules, section 8.7 | `conservative` | false | The simulation result and its Real Power before field forcing. | with an option for which a simulation result was compared with the Real Power basis (section 8.7) | 27, 83 |
| `unit-level-simulation-for-one-unit` | `voltage` | Field-forcing result of one unit | A field-forcing result entered on a synchronous unit is used for an element only in a configuration in which that unit is the only synchronous unit in service behind the element. It is used only where no transformer lies between the relay and the unit. Results of several units are never added to one another. | `engineeringJudgement` | Design rules, section 8.7, rule 3 (design decision D7) | `neutral` | false | A simulation result entered on the element. | with an option that takes its simulated values, in at least one configuration, from `fieldForcing` of a unit (section 8.7, rule 3) | (26), 27 |
| `simulation-place-of-the-relay` | `voltage` | Place of a simulation result | A simulated Reactive Power and voltage are used only at the place where they were taken. For Options 14b, 15b and 16b that place is the high side of the GSU when the high-voltage terminal of a GSU is reached from the current transformers of the element without passing through a line. Otherwise it is the remote end of the line. An override that applies an option of the other side of the GSU to the element does not change the place: the result is one taken where the relay is. | `engineeringJudgement` | Table 1, Options 14b, 15b and 16b (the simulated line voltage at the relay location); Application Guidelines, example calculations for Option 14b, pages 100 to 103; design rules, section 8.7 (place of the relay) | `neutral` | false | The location stated for the simulation result. A result for the other place is entered as such. | with Option 14b, 15b or 16b calculated from a simulation result | 50 |
| `hybrid-voltage-of-synchronous-option` | `voltage` | Voltage in a hybrid application | In a hybrid application, with synchronous and asynchronous generation combined, the bus voltage of the option for synchronous generation is used in every operating configuration. Attachment 1 requires that voltage where both types are combined. The tool keeps it in a configuration in which only asynchronous units are in service behind the element, where the option for asynchronous generation alone would use 1.0 per unit. | `engineeringJudgement` | Attachment 1, Generators (synchronous and asynchronous generator types combined); design rules, section 9.4 | `conservative` | false | The operating configurations of the study, or an override of the element with the application (design rules, section 16.4). | under a hybrid application, for which a configuration with no synchronous unit of the criterion in service is evaluated | 10 |
| `limit-from-criterion-and-voltage` | `optionsAndCriteria` | How a limit is formed | All quantities are those of a balanced three-phase load. Voltages are line-to-line and powers are three-phase. The current limit is the apparent power of the criterion divided by the product of the square root of 3 and the voltage of the option. The impedance limit is the square of that voltage divided by the apparent power of the criterion, at the angle of the criterion. | `standardWorkedExample` | Application Guidelines, example calculations for Options 1a and 2a, pages 59, 60, 67 and 68; design rules, sections 8 and 9.4 | `neutral` | false | Fixed. | with at least one calculated option other than Options 3, 5b, 6, 13a and 13b | 79 |
| `row-of-nearest-relay-type` | `optionsAndCriteria` | Row written for another relay type | The option is calculated by a row of Table 1 that is not written for the relay type of the element at its location. It is the row of the nearest relay type or location, whose measured quantity is the same. A directional overcurrent element (67) uses Options 2a to 2c, 5a and 5b at a generating unit, and Options 13a and 13b at a UAT. A voltage-restrained overcurrent element (51V-R) uses Options 8a to 8c and 11 at the GSU, Options 13a and 13b at a UAT, and Options 15a, 15b and 18 on the Elements that connect the GSU to the Transmission system. A voltage-controlled overcurrent element (51V-C) at the GSU uses Options 3 and 6, written for the generating unit. A trip unit element on those Elements uses Options 15a, 15b and 18. An instantaneous overcurrent element on those Elements uses Options 15a, 15b and 18 (a 50) or Options 16a, 16b and 19 (a 67), which name it only as the supervisory element of a communication-assisted scheme. | `engineeringJudgement` | Design rules, section 9.2, table of the rows written for another relay type | `neutral` | true | An override of the element with another application or option, or a statement that the element is not subject to the standard (design rules, section 16.4). | whose evaluated cell is a row of the table of the rows written for another relay type (section 9.2), also where the application was selected by an override | (12), 62 |
| `hybrid-sum-away-from-gsu` | `optionsAndCriteria` | Hybrid vector sum away from the GSU | A relay on the generator side of the GSU can have synchronous and asynchronous generation behind it and carry only a part of the generation that enters the GSU. The generation behind such a relay is added by the vector sum. Attachment 1 gives that sum for the GSU and for the Elements that connect it to the Transmission system. | `engineeringJudgement` | Attachment 1, Generators (synchronous and asynchronous generator types combined); design rules, section 6, rule 3, and section 9.4 | `neutral` | true | An override of the element with the application, the generating units or the criterion (design rules, section 16.4). | that row 7 of section 6 decides with `B` smaller than `Z` (section 6, rule 3) | 9 |
| `trip-units-in-overcurrent-column` | `optionsAndCriteria` | Trip unit elements | The long-time, short-time and instantaneous elements of a low-voltage trip unit are evaluated under the rows of the phase overcurrent relays (50 and 51). Attachment 1 states that the relay type column also covers trip unit designations. No row names them. | `engineeringJudgement` | Attachment 1, Table 1 (the second column, with the trip unit designations L, S and I); design rules, section 9.2, note 4 | `neutral` | false | An override of the element with the option (design rules, section 16.4), or the statement that the trip unit is non-adjustable (Exclusion 8). | of a trip unit whose evaluated cell holds at least one option | 14 |
| `uat-limits-summed` | `optionsAndCriteria` | Several UATs behind one set of CTs | Where the current transformers of an element carry several unit auxiliary transformers, the limit of Option 13a is 150 % of the sum of their rated currents. The limit of Option 13b is 150 % of the sum of their measured currents. | `engineeringJudgement` | Table 1, Options 13a and 13b; design rules, section 9.4 | `neutral` | false | An override of the element with Option 13a and the criterion (design rules, section 16.4). | under the application `uat` with two or more UATs of the element (section 9.4) | 16 |
| `uat-measurement-at-real-power-basis` | `optionsAndCriteria` | UAT measurement and the Real Power basis | A measured UAT current is accepted for Option 13b only when it was taken at or above the Real Power basis of the generating units entered as associated with the UAT. For a synchronous unit that basis is the elected capability where one is entered, otherwise the reported gross capability. For an asynchronous resource it is the MVA basis times the rated power factor. | `engineeringJudgement` | Table 1, Option 13b; design rules, section 9.4 | `conservative` | false | The measurement and the associated generating units entered on the unit auxiliary transformer. | with a UAT whose measurement was compared with the Real Power basis of its associated units (section 9.4) | 17 |
| `strict-comparison` | `optionsAndCriteria` | Strict comparison | A setting equal to its limit does not pass. Table 1 says "shall be set less than" for impedance and voltage settings and "greater than" for overcurrent settings. The comparison is made on primary values that are not rounded. A setting that differs from its limit by less than 0.0000000001 % of the limit counts as equal to it and does not pass: a difference that small is rounding of the computer arithmetic. The examples of the standard round intermediate values, so a hand calculation can differ in the last digits. Where a setting and its limit would print alike, both are printed with more decimals. | `standardText` | Table 1, column Setting Criteria; design rules, sections 9.4, 10.2 and 17.4 | `neutral` | false | Fixed. | with at least one calculated option | 28 |
| `time-delay-not-credited` | `optionsAndCriteria` | Time delay gives no relief | The comparison of an option is made on the reach, the pickup or the voltage control setting of the element, whatever its time delay. A time dial, a definite time delay or a zone timer changes the outcome of no option other than Option 5b. The operating time decides in three places only: the test of Option 5b and the checks of Exclusions 6 and 7. | `standardText` | Table 1, column Setting Criteria; Application Guidelines, page 30 (field-forcing may last longer than the time delay of the relay); design rules, sections 9.1 and 10.2 | `neutral` | false | Fixed. For a time-delayed overcurrent element that allows an operator 15 minutes or more to respond, Exclusion 7 is claimed. | with at least one calculated option | 81 |
| `verdict-by-any-met-option` | `optionsAndCriteria` | Verdict over the options | Where no option is elected, the element is compliant when its setting meets at least one option that could be calculated, Option 5b included. The met option with the largest margin is reported as governing. Among equal margins it is the more precise one: a "c" option before a "b" option, and a "b" option before the others. Where an option is elected, that option alone decides. An elected option that is not met makes the element non-compliant, also when another option is met. | `engineeringJudgement` | Attachment 1, Introduction (one of the Options of Table 1 is used for each element); design rules, section 10.3 (design decision D1) | `neutral` | false | An option elected for the element (design rules, section 16.4). | whose verdict was formed by section 10.3, with or without an elected option; with an override that needs a reason, in the run whose basis the element lists (section 22, rule 9) | 29, 69 |
| `setting-compared-as-set` | `settingsAndRatios` | Setting compared as set | Under every option except Option 5b the setting is compared with the limit as it is set. The pickup tolerance and the time tolerance of the relay are not applied. No allowance is made for the measuring accuracy of the relay or for the accuracy of the current and voltage transformers. A setting is converted to primary quantities through the installed ratios alone. | `standardWorkedExample` | Table 1, column Setting Criteria; Application Guidelines, example calculations for Options 1a and 2a, pages 59, 60, 67 and 68; design rules, sections 10.2, 11.2 and 14.2 | `neutral` | false | Fixed. The user allows for tolerance in the setting itself. | with at least one calculated option other than Option 5b | 82 |
| `ct-rating-multiple-of-programmed-secondary` | `settingsAndRatios` | Multiples of the CT rating | A setting in multiples of the CT rating refers to the rated current of the relay input. Where that is not entered, it refers to the CT secondary current programmed in the relay. | `engineeringJudgement` | Design rules, section 11.1 | `neutral` | false | The input rated current entered for the relay input. | with a setting in the unit `multipleOfCtRating` on an input whose `ratedCurrentA` is not entered | 37 |
| `delta-ct-overcurrent-by-sqrt3` | `settingsAndRatios` | Overcurrent pickup on delta-connected CTs | The pickup of an overcurrent element on delta-connected current transformers is converted to primary amperes with the factor 1 divided by the square root of 3. The result is the balanced line current at which the relay current equals the pickup. | `engineeringJudgement` | Design rules, section 11.2, step 2 | `neutral` | false | The connection entered for the current transformer. | of type 50, 51 or 67 whose installed CTs are delta-connected | 30 |
| `installed-ratios-used` | `settingsAndRatios` | Installed ratios decide | Where the ratio programmed in the relay differs from the installed CT or VT ratio, the setting is converted to primary quantities through the installed ratio, whatever its stated source. The verdict is formed on that value. It does not wait for the installed ratio to be confirmed. | `engineeringJudgement` | Design rules, section 11.3, and section 16.1, note 11 | `neutral` | false | The installed ratio and its stated source on the CT or VT, or the ratio programmed in the relay. | that uses a mismatched ratio (section 11.3, item 4) | (31) |
| `distance-tested-along-load-ray` | `distanceElements` | Test of a distance characteristic | A distance element is tested along the ray at the load angle of the option, in primary ohms. It must not operate at any impedance on that ray from the limit outward. For a mho characteristic through the origin this is the formula of the standard's examples. An offset, a lens angle, blinders and load encroachment are part of the characteristic and are tested as entered. A point on the boundary of the characteristic counts as a point where the element operates, and a load exactly on a limit of a load-encroachment region is not blocked. No other load level and no other power factor is tested. A warning says when the governing option is met only by such a shape, or by a quadrilateral or polygon characteristic. | `engineeringJudgement` | Application Guidelines, example calculations for Options 1a and 1b, pages 60 and 64 (Eq. 8 and Eq. 23), and page 34 (reshaped characteristics); design rules, sections 12.1, 12.2 and 12.3 | `neutral` | false | Fixed. | of type 21 with at least one calculated option | 32 |
| `distance-orientation-tested` | `distanceElements` | Orientation of a distance element | A distance element directional toward the generating units is tested with its characteristic turned by 180 degrees. It leaves the study only when that characteristic cannot operate for exported load. A distance element without a stated direction is tested as entered and reversed. The larger reach along the load ray decides. | `engineeringJudgement` | Table 1, relay type of Options 1, 4, 7, 10, 14 and 17 (directional toward the Transmission system); Application Guidelines, page 27 (a relay directional toward the generator); design rules, sections 9.1 and 12.1 | `conservative` | false | The direction entered for the element. | of type 21 and class `generatorSide` or `interconnection` whose direction is `towardGeneration` or `nonDirectional` (sections 9.1 and 12.1) | 46 |
| `restraint-multiplier-from-points` | `voltageDependentOvercurrent` | Restraint characteristic of a 51V-R | The multiplier of a voltage-restrained overcurrent element (51V-R) at the voltage of the option is read from the entered points of its restraint characteristic by straight lines. Outside the points the first and the last multiplier are held. At a step the lower multiplier is taken. | `engineeringJudgement` | Design rules, section 13.1, comparison 2 | `conservative` | false | The restraint characteristic entered for the element. | of type 51V-R for which the comparison at the option's voltage was calculated (section 13.1) | 33 |
| `option-5b-test-at-tolerance-limits` | `timeCharacteristicsAndCapability` | Test of Option 5b | Option 5b is tested with the lowest pickup and the fastest operating time of the tolerance band. Table 1 requires the test at the lower tolerance. Applying both terms of the time tolerance together, the percentage and the fixed time, is a rule of the tool, and so is the end of the test at 900 s. Longer times belong to Exclusion 7. Where the pickup tolerance is a band that lies above the setting, the user enters whether the published time curve is drawn in multiples of the setting or in multiples of the current at which the unit picks up. That depends on the manufacturer, and the tool takes neither as a default. The test is made against the capability of the resources in service: at every point of the capability curves and at 900 s. Where a capability curve is read as a step, this covers every time. Where it is read by straight lines on log-log axes, 16 further times are tested in each interval of the curve. The test is then a sampling. | `engineeringJudgement` | Table 1, Option 5b, and Figure A; design rules, sections 14.2 and 14.4 | `conservative` | false | The tolerances and the time curve of the element, and the capability curves of the resources. | with a calculated Option 5b | 34 |
| `capability-in-multiples-of-basis-current` | `timeCharacteristicsAndCapability` | Base of a capability curve | The capability curve of an asynchronous resource is read in multiples of the current of the resource at its MVA basis and at the voltage of Option 5b. A multiple below 1.0 is not accepted, because the resource delivers that current continuously. A curve whose multiples rise with time is not accepted either. A manufacturer curve on another base is converted before it is entered. | `engineeringJudgement` | Table 1, Option 5b, and Figure A; design rules, section 14.3, items 2 and 4 | `conservative` | false | The points of the capability curve of the resource. | with a calculated Option 5b | 34 |
| `custom-curve-not-slower-than-points` | `timeCharacteristicsAndCapability` | Time curve entered by points | A time curve entered by points is never read as slower than its points. Below the first point the time of the first point is held. Above the last point the element is taken to operate without delay. Fastest points entered beside the curve are read in the same way, and the time tolerance of the element is applied to them as to every other time. | `engineeringJudgement` | Design rules, section 14.1 (custom curves) | `conservative` | false | The points of the curve. Entered up to the multiple that the test needs, they remove the assumption. | whose test of Option 5b or check of Exclusion 7 read a curve of family `custom` | 40 |
| `manufacturer-curve-constants` | `timeCharacteristicsAndCapability` | Manufacturer curve constants and relay presets | The operating time of a curve of an SEL or GE family is calculated with the constants of the design rules, section 14.1. They are manufacturer data and are to be verified against the instruction manual of the relay. The relay presets of the tool are manufacturer data of the same kind and are not verified either. A preset fills in the setting units, the form of the offset and the restraint characteristic of a relay family. These values are then inputs of the study like any other and are to be checked against the instruction manual. | `engineeringJudgement` | Design rules, section 14.1 (design decision D9) | `neutral` | false | A time curve entered from the instruction manual, by the constants of its equation or by points. | whose test of Option 5b or check of Exclusion 6 or 7 read a curve of a family `selU1` to `selU5`, `geIac...` or `geAnsi...`, and every element of a relay whose `preset` is entered | 36 |
| `exclusions-claimed-not-verified` | `exclusions` | Exclusions that the tool cannot check | Exclusions 1, 2, 4 and 5 cannot be checked from the drawing and the settings. The tool accepts such a claim when the user has entered a justification and an evidence reference. It reports the claim as "claimed, not verified by the tool". The element is then excluded and receives no verdict. Exclusion 8 rests on the statement of the user that the trip unit is non-adjustable. | `engineeringJudgement` | Attachment 1, Exclusions 1, 2, 4, 5 and 8; design rules, section 15 | `neutral` | false | The exclusion claim of the element, or the statement on the trip unit. | that is `Excluded` under Exclusion 1, 2, 4, 5 or 8 (section 15) | 70 |
| `exclusion-3-check` | `exclusions` | What is checked for Exclusion 3 | Exclusion 3 holds when the named distance element is fed from the same current transformers as the fault detector and is compliant, also by an override of the user. That the fault detector is employed to supervise that element rests on the justification of the user. | `engineeringJudgement` | Attachment 1, Exclusion 3; design rules, section 15, rules 8 and 9 | `neutral` | false | The exclusion claim of the element, or the supervised element named in it. | that claims Exclusion 3 and whose check was made (`verified` or `failed`) | 63 |
| `exclusion-6-check` | `exclusions` | What is checked for Exclusion 6 | Exclusion 6 is accepted for a time overcurrent element (51) at a synchronous generating unit with an extremely inverse curve. The full-load current is the rated armature current of the synchronous units behind the element (nameplate MVA at rated voltage). Two conditions are tested with the lowest pickup and the fastest operating time of the tolerance band: no operation below 115 % of that current, and an operating time of 7 s or more at 218 %. With a pickup band above the setting the time curve is read in the multiples that the user entered for it: of the setting, or of the current at which the unit picks up. Where the lowest pickup equals the current of the time test, the test does not pass. A claim on any other element is an error, and that element is incomplete. | `engineeringJudgement` | Attachment 1, Exclusion 6; design rules, sections 14.2 and 15 | `conservative` | false | The exclusion claim, the time curve and the tolerances of the element. | that claims Exclusion 6 and whose check was made | 35 |
| `exclusion-7-check` | `exclusions` | What is checked for Exclusion 7 | Exclusion 7 is open to a time-delayed overcurrent element at any location, because its text names no equipment. The 15 minutes are tested at the largest limit among the available options of the element, with the lowest pickup and the fastest operating time of the tolerance band. With a pickup band above the setting the time curve is read in the multiples that the user entered for it: of the setting, or of the current at which the unit picks up. Where the lowest pickup equals that limit, the test does not pass. | `engineeringJudgement` | Attachment 1, Exclusion 7; design rules, sections 14.2 and 15 | `neutral` | false | The exclusion claim, the time curve and the tolerances of the element. | that claims Exclusion 7 and whose check was made | 35 |

### 22.2 Compliance choices

Section 1.1, principle 3. Where the standard leaves a point open and
practice differs, the user chooses. There are four
choices, all study-wide. The default is the reading of the standard's own
text or worked example; the stricter reading is the other option. The
exception is the fourth choice, where the diagram allows one calculation
only and the other option is the flag. For `capability-sum` both readings
come from the Application Guidelines: the default is the method of their
example calculation, and the stricter option is the literal reading of
their text for Option 5b (page 42), which the passage of the choice cites.

The choices are data of the catalogue (`catalog().choices`, type
`ChoiceInfo`; the ids are the closed set `ChoiceId`):

| Field of `ChoiceInfo` | Content |
| --- | --- |
| `id` | Kebab-case. The key of its entry is `choice:<id>`. |
| `question` | The question as the user reads it. |
| `field` | The field path of the stored selection, for example `study.capabilitySum` (section 19.2). Data for the interface, not a text for the reader. |
| `options` | Two `ChoiceOption`: `id` (the value of the stored field), `label`, `statement` (what the tool does under the option), `origin` (`standardText`, `standardWorkedExample` or `engineeringJudgement`, `AssumptionOrigin`), `effect` and `extendsTable1`. |
| `defaultOption` | The id of one of the options. |
| `defaultReason` | Why it is the default. |
| `conservativeNote` | What the more conservative option changes, with the example of this document where there is one. A text for the reader. |
| `passage` | The passage of the standard that leaves the point open. |
| `affects` | The ids of the Table 1 options the choice acts on, in the order of Table 1. In the table below "7a to 9c" stands for every option from 7a to 9c, and a remark in brackets is no part of the data. |

The four choices, in the order of the catalogue:

| `id`, `field`, point of section 23 | `question` | `defaultOption` and `defaultReason` | The more conservative option and `conservativeNote` | `passage` | `affects` |
| --- | --- | --- | --- | --- | --- |
| `restrained-overcurrent-voltage`, `study.restraintEvaluation`, point 33 | "A voltage-restrained overcurrent element (51V-R): which pickup is compared with the limit?" | `atFullVoltage`. Table 1 states the criterion for the pickup setting. The example calculation for Option 2a of the Application Guidelines, pages 67 and 68, treats 50, 51 and 51V-R alike. | `atCalculatedVoltage`. The restraint multiplier never exceeds 1. Example of the design rules, section 10.2: pickup 45000 A, limit 42991 A, restraint multiplier 0.90 at 0.90 per unit voltage. The effective pickup is 40500 A, and the margin of +4.7 % becomes -5.8 %. | Table 1, column Setting Criteria of Options 2a to 2c and 5a. | 2a, 2b, 2c, 5a, 8a, 8b, 8c, 11, 13a, 13b, 15a, 15b, 18 (from 8a on for a 51V-R, which those rows do not name) |
| `capability-sum`, `study.capabilitySum`, point 34 | "Option 5b: how are the capabilities of the resources and reactive devices behind the element added?" | `vectorAtRatedPowerFactor`. It is the method of the standard's own example calculation for Option 5b (Application Guidelines, pages 79 and 80, Eq. 71 to 76: 102.0 MW + j83.2 Mvar = 131.6 MVA, 3470 A; printed there as 3473 A from rounded values). | `arithmetic`. On the same example the arithmetic sum gives 3690 A, 6.35 % higher. It is the upper bound, reached with every contribution in phase. It can fail an element that the vector sum passes, and never the reverse. The text of the Application Guidelines for Option 5b, page 42, speaks of summing the total current capability. The arithmetic sum is the literal reading of that text. | Table 1, Option 5b; Application Guidelines, Option 5b, page 42 (the total current capability is summed); and the example calculation for Option 5b, pages 79 and 80, which adds the complex powers. | 5b |
| `reactive-devices-with-synchronous`, `study.reactiveWithSynchronous`, point 4 | "Static or dynamic reactive devices behind an element that has only synchronous generation behind it: are they part of the criterion?" | `exclude`. The rows of Table 1 for synchronous generation (Options 1 to 3, 7 to 9 and 14 to 16) name no reactive device. Table 1 names reactive devices in the rows for asynchronous generation only. | `addAt130Percent`. Example: the unit of the standard's examples (903 MVA, 0.85 power factor, 700 MW, 20.81 kV under Option 8a) with reactive devices of 20 Mvar on its bus. The limit of Option 8a rises from 42991 A to 43609 A, by 1.4 %. | Table 1, Options 1 to 3, 7 to 9 and 14 to 16, and Attachment 1, Generators. | 1a, 1b, 1c, 2a, 2b, 2c, 7a to 9c, 14a to 16b |
| `parallel-export-paths`, `study.parallelExportPaths`, point 11 | "An element on one of several paths between the GSU and the Transmission system (two generator tie lines, a closed tie between blocks): which generation is it evaluated for?" | `allConnectedGeneration`. Figure 2 of the Application Guidelines, pages 26 and 27, places these relays under Options 14 to 19. From the one-line diagram alone it is the one criterion that can be calculated. It is never less restrictive than a share. | `allConnectedGeneration`. The default is itself the more conservative option. The diagram allows one calculation only, and the other option is the flag. | Attachment 1, Multiple Lines, and Figure 2 of the Application Guidelines, pages 26 and 27. | 14a to 19 (for an element whose cut does not split, section 5.3) |

Their options:

| Choice | Option `id` | `label` | `statement` | `origin` | `effect` | `extendsTable1` |
| --- | --- | --- | --- | --- | --- | --- |
| `restrained-overcurrent-voltage` | `atFullVoltage` | The pickup setting at 100 % restraint voltage | The pickup setting is compared with the limit. | `standardWorkedExample` | `neutral` | false |
| `restrained-overcurrent-voltage` | `atCalculatedVoltage` | The effective pickup at the voltage of the option | The pickup times the restraint multiplier at the voltage of the option is compared with the limit. | `engineeringJudgement` | `conservative` | false |
| `capability-sum` | `vectorAtRatedPowerFactor` | Vector sum at rated power factor | The complex powers are added, each resource at its rated power factor, the reactive devices as Reactive Power. | `standardWorkedExample` | `neutral` | false |
| `capability-sum` | `arithmetic` | Arithmetic sum | The current magnitudes are added. | `engineeringJudgement` | `conservative` | false |
| `reactive-devices-with-synchronous` | `exclude` | Left out | Reactive devices behind an element with only synchronous generation in service are not part of the criterion. | `standardText` | `neutral` | false |
| `reactive-devices-with-synchronous` | `addAt130Percent` | Added at 130 % | The rated Reactive Power of reactive devices behind an element with only synchronous generation in service is added as an asynchronous contribution with the 130 % margin, by the vector sum of the design rules, section 9.4. | `engineeringJudgement` | `conservative` | false |
| `parallel-export-paths` | `allConnectedGeneration` | All connected generation | The element is evaluated for all generation connected to it without passing through the Transmission system, as with every other path out of service. | `engineeringJudgement` | `conservative` | true |
| `parallel-export-paths` | `notEvaluated` | Not evaluated | The element is flagged "not supported". The user names the generation or the criterion by an override. | `standardText` | `neutral` | false |

The dialog marks the option with the effect `conservative` as "more
conservative".

*Stored selection.* Each choice has one typed field in `StudySettings`,
`null` until the user enters it (section 20.1). A test holds that
every choice has exactly one default among its options and exactly one
typed field.

1. A field that is not entered takes the default of the catalogue, and the
   entry of the choice reads "default of the software". An entered value,
   also one equal to the default, reads "selected by the user". A
   wrong value does not load (section 20.2, step 4): no state exists in
   which a selection is replaced by a default.
2. All choices are study-wide. None is selected per element: the
   instrument per element is the override (section 16.4).
3. For `restrained-overcurrent-voltage` and `capability-sum` both readings
   are calculated for the option, whichever is in effect. When the outcome
   of the option differs between them, `choice-changes-outcome` (Warning)
   is raised on the element (section 10.3). The other two choices are not
   calculated twice.
4. A 51V-R under `atFullVoltage` whose restraint data are not entered is
   evaluated like a 51, and `restraint-data-not-entered` (Info) says that
   the pickup at the voltage of the option was not checked (section 13.1).
   The statement of the entry of the choice then ends with a sentence that
   names those elements.
5. Under `exclude`, `reactive-device-not-in-synchronous-criterion` (Info)
   names on the element the devices that were left out (section 5.6). With
   an asynchronous unit in service behind the element the devices are
   always included [Std]; that is not part of the choice.

*The entry of a choice.* A choice is in the record when it affected at
least one element or when the user selected it (section 22, item 1).
Its `origin`, `effect` and `extendsTable1` are those of the option in
effect. The elements it affected, which its `appliesTo` holds:

| Choice | Elements |
| --- | --- |
| `restrained-overcurrent-voltage` | Every 51V-R element with at least one calculated option that the choice acts on (section 13.1). |
| `capability-sum` | Every element with a calculated Option 5b (section 14.3). |
| `reactive-devices-with-synchronous` | Every element with at least one reactive device in its part behind and at least one evaluated configuration in which only synchronous units are in service behind it (section 5.6). |
| `parallel-export-paths` | Every element on one of several export paths (section 5.3, case 1), under either option. Under `allConnectedGeneration` the entry extends Table 1 and those elements with a verdict carry the mark. |

*What the user sees.* One dialog "Compliance choices", built from the
catalogue. For each choice: the question, the options with the default
marked, the passage of the standard, the Table 1 options affected, the tag
"default of the software" or "selected by the user", and a field for
the user's note (section 22.4). On an element result the choice in
effect is shown with its tag where it affected an option.

*Not made a choice*, because one plain rule is enough and an input or the
override covers the rest: the method of the calculated voltage (register
entry `closed-form-calculated-voltage`; a hand value is entered as
`elementOverride.voltageKv`); the MVA basis of an asynchronous resource
and the Real Power basis of a synchronous unit (inputs `reported-mva` and
`elected-mw`, section 22.3); the resistance of an impedance entered as Z
only (input `impedance-resistance`); the stand-alone 50 at the
interconnection (register entry `row-of-nearest-relay-type`); a programmed
ratio that differs from the installed one (register entry
`installed-ratios-used` and input `installed-ratio-source`).

### 22.3 Selections made through inputs

Some inputs are selections of the user on which a result rests. The
record lists them from a closed list (`catalog().basisInputs`, type
`BasisInputInfo` with `id`, `title`, `statement`, `fields` and
`reference`). `fields` holds the field paths of the selection (section
19.1), relative to the node or to the element: the names in code form in
the column `fields` below. They are data for the interface; the words
around them in that column are not. An input that is not on the list is
an input like any other: it is reported with its provenance in
`ElementResult.inputs` (section 17.1) and has no entry of the record.

| `id` | `title` | `statement` | `fields` | `reference` |
| --- | --- | --- | --- | --- |
| `transformer-role-uat` | Transformer entered as a unit auxiliary transformer | The user gave this transformer the role of a unit auxiliary transformer. The standard applies to a transformer whose loss takes one or more generating units out of service, directly or by a transfer trip; the user may also select this role where the standard does not decide. A relay at its high-voltage terminals is evaluated under Options 13a and 13b. | `component.role` of a transformer | PRC-025-2, Applicability 4.2.3 and its footnote; design rules, section 4.2 |
| `transformer-role-other` | Transformer that supplies load only | The user gave this transformer the role of a transformer that supplies load only: its loss takes no generating unit out of service. It is no unit auxiliary transformer and is no part of the path of a generating unit. | `component.role` of a transformer | PRC-025-2, Applicability 4.2.3 and its footnote; design rules, section 4.2 |
| `impedance-resistance` | Resistance of an impedance entered as Z only | For a transformer impedance entered as Z only the user selected how the resistance is obtained: the typical X/R for the cooling class, or a pure reactance. The typical X/R is a typical value that the tool read from a published curve and no data of the transformer: the user who selects it accepts it for the transformer. With a resistance the calculated voltage is higher than with a pure reactance. A pure reactance is the method of the standard's example calculation. | `component.impedance.entry.resistance`; for a three-winding transformer `component.z12.entry.resistance`, `component.z13.entry.resistance`, `component.z23.entry.resistance` | Design rules, section 8.4 (design decision D3) |
| `elected-mw` | Real Power elected for a synchronous unit | The user entered an elected Real Power for the unit. It is the Real Power basis in place of the gross MW capability reported to the Transmission Planner. It is never below the reported capability: a lower value is an error, and without the reported capability entered beside it no basis is formed. | `component.electedMw` of a synchronous unit | Attachment 1, Generators; design rules, section 4.1, item 2 |
| `reported-mva` | Reported capability of an asynchronous resource | The user entered the capability reported to the Transmission Planner. The MVA basis is the larger of it and the aggregate nameplate. | `component.reportedMva` of an asynchronous resource | Attachment 1, Generators; design rules, section 4.1, item 3 |
| `simulation-bounds-every-configuration` | Simulation result without a configuration | The user entered a simulation result without naming a configuration and states by it that the result bounds every configuration. It is used for every configuration that has no result of its own. | `simulations[].configurationId` of an element | Design rules, section 8.7, rule 2 (design decision D7) |
| `capability-curve-interpolation` | Interpolation of a capability curve | Between the entered points the capability of the resource is read as the user selected: as a step, the multiple of the last point at or before the time, or by straight lines on log-log axes. With straight lines the test of Option 5b is made at sampled times. | `component.capabilityCurve.interpolation` of an asynchronous resource | Design rules, section 14.3, item 2 |
| `curve-multiples-of` | What a time curve is drawn against | The pickup band of this element lies above its setting: the unit does not pick up at the setting, but at a current above it. The user entered what the published time curve is drawn against: multiples of the setting, or multiples of the current at which the unit picks up. That depends on the manufacturer, and the tool takes neither as a default. Counted from the current at which the unit picks up, every time read from the curve is longer than counted from the setting. | `pickupTolerance.curveMultiplesOf` of an element | Design rules, section 14.2 |
| `delta-ct-conversion` | Conversion on delta-connected CTs | For a distance or voltage-dependent element on delta-connected current transformers the user entered the factor, and for a distance element the angle, that relate the setting to primary quantities. The tool neither derives nor verifies them. | `deltaCtConversion.factor`, `deltaCtConversion.angleDeg` of an element | Design rules, section 11.2 |
| `installed-ratio-source` | Source of an installed ratio that differs from the programmed ratio | The ratio programmed in the relay differs from the installed ratio of this CT or VT. The verdict uses the installed ratio. The entry gives the source that the user stated for the installed ratio. A source stated as not verified says that nobody confirmed the value the verdict rests on. | `component.basis.source` of a CT or VT | Design rules, section 11.3, and section 16.1, note 11 |

1. An input of the list has one entry, key `input:<id>`, when at least one
   element uses it (table below). It is marked `userSelected` with the
   origin `userChoice`. `appliesTo` holds the elements that use it.
2. `state` holds one item for each node or element that holds the
   selection and is used by an element, in file order, joined by `; `. An
   item is the id of the node or element, `=` and the entered value.
   Where one node or element holds several values, the key of the value
   follows the id (`T3.z12=pureReactance`,
   `E7.simulations[1]=all configurations`).
3. `reference` holds the references the user entered, one item for
   each node or element that has one, in the same order: the id, `: ` and
   the text. An input without a reference field has none; the record does
   not invent one.
4. The stated source of an installed ratio is listed for every mismatched
   ratio that an element uses, also in the state `unverified` (section
   16.1, note 11). The report then shows on which value the verdict
   rests.

| `id` | Value in `state` | Entered reference | Elements that use it |
| --- | --- | --- | --- |
| `transformer-role-uat` | `uat` | none | Every element of the location class `uat` (section 5.5) with the transformer among the UATs of the element (section 5.4, item 6), whatever application an override selects. |
| `transformer-role-other` | `other` | none | Every element with a winding of the transformer in its part behind (section 5.4, item 6). |
| `impedance-resistance` | `typicalXOverR` with the cooling class (`typicalXOverR/onaf`), or `pureReactance` | none | Every element with a calculated voltage that uses the impedance (sections 8.5 and 8.6). |
| `elected-mw` | The elected MW | `capabilityReference` and `capabilityDate` of the unit; without them `info.capabilityReference` | Every element with the unit among its relevant units (section 7, item 7) or among the associated units of one of its UATs (section 9.4). |
| `reported-mva` | The reported MVA | as for `elected-mw` | The same rule, for the resource. |
| `simulation-bounds-every-configuration` | `all configurations` | `reference`, `date` and `case` of the result | The element, when the result is used for at least one configuration. |
| `capability-curve-interpolation` | `step` or `logLog` | `capabilityCurve.reference` | Every element with a calculated Option 5b whose test uses the curve. |
| `curve-multiples-of` | `setting` or `pickupCurrent` | none | The element, when the entry is read (section 14.2): its pickup band lies above its setting and a time is read from its curve, by a calculated Option 5b or by the time check of a claimed Exclusion 6 or 7. What it changes: the current `I_b` from which the multiples of the curve are counted, and with it every fastest time `t_low`, the currents `I_op` of the test of Option 5b and the result of the time check. |
| `delta-ct-conversion` | The factor; for a distance element the factor and the angle | `deltaCtConversion.reference` | The element, when the conversion of section 11.2 uses the object. |
| `installed-ratio-source` | `unverified`, `drawing`, `nameplate` or `fieldVerified` | `basis.reference` of the CT or VT | Every element that uses the mismatched ratio of that CT or VT (section 11.3, item 4). |

### 22.4 Assumptions and notes of the user

The user can add assumptions of their own, change what the software
chose, and add wording to an entry the software made.

| Field of `UserAssumption` (`Project.assumptions`) | Content |
| --- | --- |
| `id` | Unique in the project. |
| `title` | Short name. |
| `statement` | The assumption, in the user's words. Required. |
| `appliesTo` | Ids of elements or nodes. Empty: the whole study. |
| `reference` | The document it rests on. |
| `by`, `date` | Who and when. Required. |

| Field of `BasisNote` (`Project.basisNotes`) | Content |
| --- | --- |
| `entry` | The key of an entry the software made. |
| `text` | The user's wording: a justification, a plant-specific basis, a disagreement. |
| `writtenFor` | The `state` of the entry when the note was written. |
| `by`, `date` | Who and when. |

An assumption of the user and a note change no number.

*Adding an assumption.*

1. The user adds an assumption in the panel "Basis" with "Add
   assumption": title, statement, what it applies to, reference. `by` and
   `date` are pre-filled from the name of `info.preparedBy` and from
   `info.studyDate`, visibly and editable. Where the way forward of a "not
   supported" reason changes the model, the interface offers the same
   dialog pre-filled with the equipment concerned (section 16.3). The
   assumption is stored in `Project.assumptions` and edited there.
2. Every assumption is an entry of the record, key `user:<id>`, kind
   `userAssumption`, with the user's own title, statement, reference,
   author and date.
3. What it applies to. Where every id of `appliesTo` names a protective
   element, a relay or a breaker with a trip unit, the entry applies to
   those elements, a relay or a breaker standing for all its elements. In
   every other case the entry holds for the whole study: no id is entered,
   or an id names other equipment, or an id names nothing in the project
   (a unit that was removed). What was entered is printed in either case
   (`state` of the entry). Where every id names such an element, relay or
   breaker and none of the elements named is enabled, the entry applies to
   no element: its `appliesTo` is empty (section 22, rule 7), no element
   names it in its `basis`, and it is not read as an assumption for the
   whole study.
4. `statement`, `by` and `date` are required. A field is empty when it
   holds no character other than white space. An assumption with an empty
   required field raises `user-assumption-incomplete` (Warning) at the
   first of them, in the order `assumptions[<id>].statement`, `.by`,
   `.date` (section 19.2). Its entry stays in the record and is printed as
   incomplete.
5. Two assumptions with one id raise `duplicate-id` (Error, section 18).
   The record holds the first in file order under that key until the ids
   differ.

*Changing what the software chose.* The user changes it where
`howToChange` of the entry points: a compliance choice, an input, an
operating configuration or an override. The result then shows the
user's selection as `userSelected`: the choice as selected, the
operating configurations with the user's dependences and changes, the
input in the list of section 22.3, the override under its own key.

*Adding wording to an entry of the software.*

6. A note can be written for an entry of the kinds `choice`,
   `softwareAssumption`, `inputSelection` and `operatingConfigurations`
   ("Edit wording"). The note names the entry by its key. An entry the
   user made carries its own text and is edited where it is entered.
7. The software's `statement` and `state` are always printed. The note is
   printed with them under "User's wording". A note never replaces the
   statement, so the report cannot state something the calculation did not
   do.
8. The note is returned in `BasisEntry.note` with `current`: true when
   `writtenFor` equals the `state` of the entry, character for character.
9. *Stale note.* When the selection behind the entry changes (another
   option, another default in a new version, other devices drawn open,
   other configurations, other entered values), the state no longer
   equals `writtenFor`. The note is kept in the file and returned with
   `current = false`, and `basis-note-stale` (Warning) is raised at
   `basisNotes[<entry>]`. The report prints the software's present
   statement and the note under "User's wording, written for:
   {writtenFor}".
10. *Orphan note.* A note whose `entry` is not the key of an entry of the
    record of one of the four kinds of rule 6 (the assumption is no longer
    applied, the choice no longer exists, the key names an entry of the
    user) is returned in `Evaluation.orphanNotes`, as stored and in
    file order. It raises the same Warning and is printed in the last
    group of the basis (section 22.5).
11. Two notes for one entry raise `duplicate-id` (Error, section 18). The
    first in file order is the note of the entry; the others are returned
    in `orphanNotes`, so that none is lost.
12. No note is dropped silently, and none is printed as current when it is
    not. `basis-note-stale` concerns no element and is listed in
    `Evaluation.diagnostics`.
13. The interface offers two actions on a note that is not current:
    "confirm for the current state", which sets `writtenFor` to the present
    state, and "delete". When a choice is changed in the dialog
    "Compliance choices", the interface asks for its note again.

### 22.5 What the report prints

The report has a part "Basis of the study" with eight groups, each a
section of its own. Section 21.1 gives the groups, their order, what is
printed for each entry and the rules of printing. The panel "Basis" of the
interface shows the same eight groups, with a filter by element, "Add
assumption" and, on every entry the software made, "Edit wording". The
entries of the record that each group prints:

| # | Group | Entries |
| --- | --- | --- |
| 1 | Compliance choices | kind `choice` |
| 2 | Operating configurations | the entry `configurations`, with the list of `Evaluation.configurations` (section 21.1) |
| 3 | Assumptions of the software that were applied | kind `softwareAssumption` |
| 4 | Selections made through inputs | kind `inputSelection` |
| 5 | Assumptions of the user | kind `userAssumption` |
| 6 | Determinations per element | kinds `electedOption`, `elementOverride`, `exclusion` |
| 7 | Elements not supported | none of the record: `ElementResult.notSupported` |
| 8 | Stale and orphan notes | entries whose note is not current; `Evaluation.orphanNotes` |

The report prints the texts of the record as they are. It derives no entry
and re-words none.

### 22.6 The document of the engineering basis

`docs/engineering-basis.md` is the register of the engineering assumptions
and compliance choices for a reader who has not seen the source. It has
eight parts: how to read it; the compliance choices (section 22.2); the
register of the software's assumptions by topic (section 22.1), with the
record entry of the operating configurations at the head of its topic
(section 7); the inputs
the record lists (section 22.3); the supported arrangements and the "not
supported" reasons (sections 1.3 and 16.3); the override with the notice
on an override (section 16.4); the assumptions and notes of the user
(section 22.4); the confirmation of the plant information and the
document "Recommendations" with its notice (sections 21.3 and 21.4).

1. The file is generated. `engineering_basis_markdown()` of
   `crates/engine/src/basis_doc.rs` renders it from `catalog()`. Every text
   of an entry is the text of the catalogue, word for word. The module
   holds the framing only: the introduction, the leads of the parts and
   the labels. A framing sentence says in plain words what this document
   says, and adds no rule. Below the register entry
   `typical-x-over-r-curve` the document prints the 24 points of the
   curve, MVA and X/R, from the constant of the kernel that a test keeps
   equal to `spec/typical-xr.json`, so that the user who selects the
   typical X/R can check the points against the published figure
   (section 8.4; owner, 2026-12-28).
2. A test compares the file with the rendering and fails when they differ.
   `PRC025_UPDATE_DOCS=1 cargo test -p prc025-engine engineering_basis`
   writes the file anew. The file is not edited by hand, and its first
   line after the title says so. That line names this section and does
   not repeat the command, which is a name of the code.
3. The document follows the rules of wording of section 22.1: no code
   font, no field path, no name of the code, no e-mail address. It has no
   table wider than three columns and no paragraph of more than four
   sentences. Tests hold both. Another test holds what the document quotes
   from the interface and the report against sections 1.3, 7, 16.4, 21.1,
   21.3, 21.4 and 22.5. The four notices (sections 16.4, 21.3 and 21.4)
   are the texts of the catalogue, word for word.
4. While `evaluate` returns the diagnostic `engine-not-implemented`
   (section 18), the document says so in its first part, with the text of
   that diagnostic.
5. Without a contact for feature requests (section 16.3) the document has
   no part on the request for support and names no request. A test of the
   normal run renders that state.

## 23. Points where the standard is silent

Each point below is a rule of this tool where the standard is silent: a
[Tool] rule that affects a number or a verdict, a check, or a choice of the
contract. The points keep the numbers under which they were put to the
owner; the list of open points reported to the owner holds the same points
under the same numbers. Of the 87 points 66 stay. The 21 that left as rules
of their own with the simplification of the rules are listed once, in the
table at the end, with where each went. Points 75 to 82 were added by the
review of the register of assumptions. Each states a rule that sections 4
to 16 held and that no point named. The owner decided the three points
sent with that register on 2026-12-20: the vector sum stays the default
of point 34; the Warning of point 52 stays and is raised per element; and
the mark "extends Table 1" stays narrow, for the cases alone in which no
row of Table 1 covers the situation (section 22.1, rule 5). Points 83 to
85 came with the owner's additions of that day. Point 86 came when the
calculation of the voltage was brought in step with these rules. On
2026-12-24 the owner confirmed the readings of points 28 (a setting equal
to its limit does not pass), 10 (a hybrid application with the resources
alone in service, a simulated voltage included), 83 with 27 (a simulation
that started from the lower Real Power of a configuration) and 35 (the
checks of Exclusions 6 and 7), and decided point 87: the station service
transformer of an asynchronous plant is no UAT. On 2026-12-28 the owner
confirmed the reading of point 87 for the auxiliary transformer of a
synchronous condenser (no result under Option 13b, Option 13a decides;
sections 4.2 and 9.4), which is no longer an open point, and decided
point 24: the tool waits for no check of the typical X/R points by the
owner, and the user who selects them accepts them. On the same day the
owner said of the time curve of a low-voltage trip unit that what it is
drawn against depends on the manufacturer: the reading of point 34 that
took the faster of the two left, and an input took its place (section
14.2). On 2027-01-02 the owner confirmed four readings that the rules
held and that had been put as questions, none of which is an open point
any more: an element whose VT lies beyond an open switching device from
its CTs is evaluated, with the Info `vt-on-other-bus` (section 5.7); a
simulation result used for a generator-side option that an override
puts on a relay at the high-voltage side of the GSU or on a line must
be taken at the place of the relay (section 8.7; point 27); where an
element has no verdict because inputs are missing and no option is
elected, the inputs of the simplest option of its cell alone are shown
as needed for a verdict (section 10.3); and beside an override that
enters the criterion and the voltage of one option the other options
of the cell are shown as not available, without values of the tool
beside the entered ones (sections 10.1 and 16.4).

The last column names the entry of the basis record (section 22) under
which a result shows the point:

- an id alone is an entry of the register of the software's assumptions
  (section 22.1);
- "choice" is a compliance choice (section 22.2);
- "input" is an input of the closed list (section 22.3);
- "entry" is an entry of another kind, named by its key (section 22).

"None" is given with its reason:

- *check*: the tool refuses, asks or warns (an Error, a missing input, a
  Warning) and puts nothing in place of the standard, so no number and no
  verdict of the tool rests on an assumption;
- *contract*: a rule of the file format, of the result or of the state of
  the work, which changes no number of a study.

A test keeps this section and the register in step: every point that stays
names an entry or gives "none" with one of the two reasons; every id named
here is in the catalogue; and every entry of the register is named here,
by a point that stays or in the table of the points that left.

*Generation and load*

| # | Point | Basis record |
| --- | --- | --- |
| 1 | MVA basis of an asynchronous resource: the larger of the aggregate nameplate and the reported capability (4.1). | `larger-of-nameplate-and-reported-mva`; input `reported-mva` |
| 2 | Each in-service unit is taken at its full Reactive Power criterion in every configuration and, unless the user entered a Real Power for it in the configuration (point 83), at its full Real Power basis (7, item 6). | `in-service-units-at-full-criterion` |
| 3 | The operating configurations are generated by the tool and all of them are evaluated unless the user de-selects one (D2; owner's additions of 2026-12-20). A unit runs only together with others where the user says so; the tool infers no dependence from the kind of a unit. The asynchronous resource symbols are in service or out of service together. The states are formed for each group of units and combined for each element over the groups relevant to it; the relevant units are the units behind the element and, for a calculated voltage, the units of that calculation. A group holds at most 8 units and an element is evaluated for at most 256 combinations; both bounds are choices of this tool. Above 256 the tool makes no reduced selection of its own: the element is `Incomplete` until the user de-selects states (7, items 2 to 4, 8 and 9). A de-selection or a Real Power that the user stored for a state is kept when the plant changes and applies only while a state has the same units in service and the other units named with it are still in its group; otherwise it is not applied, a Warning says so, and the state is evaluated at the full Real Power basis (7, item 5). The earlier rules are removed: the list of configurations entered by the user; the enumeration of every combination of the synchronous units, which also held a steam turbine alone; and before them the rule that evaluated some options only for the case with every unit in service. | `asynchronous-resources-in-service-together`; entry `configurations` |
| 4 | Reactive devices behind an element with synchronous generation only: whether they are part of the criterion is a compliance choice. The default leaves them out; the other option adds them at 130 % (5.6). | choice `reactive-devices-with-synchronous` |
| 5 | A synchronous condenser is treated as a static reactive device (4.1). No diagnostic is raised for it: the register entry says it. | `synchronous-condenser-as-static-device` |

*Location and application*

| # | Point | Basis record |
| --- | --- | --- |
| 9 | The hybrid vector sum is applied by analogy on the generator side away from the GSU: at a relay that has both types of generation behind it and does not carry the whole generator zone. The element receives its verdict with the mark "extends Table 1" (6, rule 3; 9.4). | `hybrid-sum-away-from-gsu` |
| 10 | In a hybrid application the voltage of the synchronous option is used in every configuration, including one with only asynchronous units in service (9.4). With a simulated option the criterion of that configuration is the asynchronous part alone at the simulated voltage, and the simulated Reactive Power is not added (8.7). Confirmed by the owner on 2026-12-24. A result simulated with the resources alone holds 0 Mvar and 0 MW, which the two fields of an entry on an element accept; an entry with 0 Mvar is not usable for a configuration with a synchronous unit in service (8.7; 19.3, item 11). | `hybrid-voltage-of-synchronous-option` |
| 11 | An element on one of several export paths (two generator tie lines, a closed tie between blocks): which generation it is evaluated for is a compliance choice. Under the default, `allConnectedGeneration`, the units connected to the cut by a path that passes through no grid symbol are taken as behind. Units that are connected only through a grid symbol, another plant on the same grid symbol, are not counted. The result extends Table 1 and is marked. Under the option `notEvaluated`, and for every other cut that does not split (transformers in parallel, a mesh on the generator side), the element is `NotSupported`, `parallel-paths` (5.3; 6, rule 6). The earlier rule, which used the lowest voltage of parallel transformer paths, is removed. | choice `parallel-export-paths` |
| 14 | Trip unit elements use the overcurrent rows (9.2). | `trip-units-in-overcurrent-column` |
| 16 | Several UATs behind one set of CTs: the limits are summed (9.4). | `uat-limits-summed` |
| 17 | Option 13b is accepted only when the measurement was taken at or above the Real Power basis of the generating units the UAT is associated with. The association is entered (`associatedUnits`), never derived from the diagram; without it Option 13b is not available. The basis is the elected MW where one is entered, which is stricter than the reported capability that Table 1 names (9.4). | `uat-measurement-at-real-power-basis`; input `elected-mw` |

*Voltage*

| # | Point | Basis record |
| --- | --- | --- |
| 18 | The ratio chain includes every transformer between the relay and the GSU; the impedance of those transformers is neglected (8.2, 8.5). A line has no impedance: no voltage drop and no loss is calculated along it (4.3). | `ratio-chain-through-every-transformer` |
| 19 | An on-load tap changer on any transformer of the chain is taken at the end of its range that gives the lowest relay voltage (8.3). Attachment 1 states this for the GSU; for every other transformer of the chain it is a rule of this tool, and it gives the lower voltage. | `ltc-at-lowest-voltage-end` |
| 20 | An absent `ltc` means no on-load tap changer is fitted; a de-energised tap changer must be stated, there is no default (8.3). | `no-ltc-unless-entered` |
| 21 | Per-unit convention of the "b" options: nameplate impedance on its own MVA base, voltage bases from the system nominal voltage and the in-service ratio, no correction for winding voltage (8.5). | `calculated-voltage-per-unit-convention` |
| 22 | Flow through the GSU for the "b" voltage: all in-service units through the transformer; asynchronous resources at their MVA basis and rated power factor without the 130 % margin; reactive devices and loads not credited (8.5, D2). Which units belong to the calculation: point 58. Several GSU transformers on one generator zone: point 45 in the table at the end. | `calculated-voltage-flow-of-the-zone` |
| 24 | Typical X/R: the 1.33 / 1.25 boundary of the ONAF multiplier at 16 MVA of the base, linear interpolation in log MVA, end values held. The IEEE figure gives a band and names no typical value in it: reading the medium curve is a choice of the tool, and the register entry gives the band; a pure reactance is the conservative selection. The curve is a digitisation of the published figure. It has been read a second time, independently (largest difference 0.12 in X/R; 25 MVA and 100 MVA moved by 0.1). The owner decided on 2026-12-28 that the tool waits for no check of the points by the owner and records none: the points are typical values and not data of the transformer, and the user who selects them is the one who accepts them. The register entry says so, the document of the engineering basis prints the 24 points for a check against the figure, and the result shows the MVA the curve was read at and the X/R used (8.4, 22.6). The cooling class to enter for the highest rating of a transformer with two forced-cooled stages, and for the classes that Table 25 does not list, is `ofaf`; for a dry-type transformer the curve is not used (8.4). With a resistance the calculated voltage is higher than with a pure reactance, the method of the standard's example (by 0.2 % on that example), so the register entry has the effect `lessConservative`. Which resistance is used for an impedance entered as Z only is the user's selection and is listed as such. | `typical-x-over-r-curve`; input `impedance-resistance` |
| 25 | Three-winding GSU: star equivalent on the base of `z12`, a negative star impedance used as calculated, the grid-side winding at 0.85 per unit, start 0.95, 200 passes; converged when the voltage phasor of each of the two other windings changes by less than 1e-9 per unit between passes (magnitude of the complex difference, not difference of the magnitudes) (8.6). An element with a three-winding transformer of role `gsu` or `collector` between it and the grid is evaluated and receives its verdict with the mark "extends Table 1" (D4). | `three-winding-star-equivalent` |
| 27 | A simulation is usable only with location, initial MW at or above the Real Power basis, reference, date and case; a result without a configuration is taken to bound every configuration; the location must be the place of the relay (8.7, point 50). A unit-level field-forcing result is used only where that unit is the only synchronous unit in service behind the element and no transformer lies between the relay and the unit. Unit-level results are never summed: with several units in service the result is entered on the element. A simulation that started from the lower Real Power entered for a configuration may be used for that configuration (point 83; confirmed by the owner on 2026-12-24). | `simulation-at-real-power-basis`, `unit-level-simulation-for-one-unit`; input `simulation-bounds-every-configuration` |

*Settings and characteristics*

| # | Point | Basis record |
| --- | --- | --- |
| 28 | Comparisons are strict: a setting equal to its limit does not pass (10.2). They are made on primary values that are not rounded (9.4, 17.4). A setting within `1e-10` % of its limit is equal to it, so that the last binary place of the arithmetic never decides an option (10.2). The same rule decides the other comparisons of calculated values in sections 13 to 15, and the table of 10.2 says what each gives at equality. | `strict-comparison` |
| 29 | Largest margin governs among met options; ties go to the more precise option. Where an option is elected, that option alone decides, also when another option is met (10.3, D1). | `verdict-by-any-met-option` |
| 30 | Delta-connected CTs: overcurrent pickups are converted with `1/sqrt(3)`; distance and voltage-dependent elements are converted with a factor (and, for distance, an angle) that the user enters with its reference; the tool neither derives nor verifies it, and without it the element is `Incomplete` (11.2). | `delta-ct-overcurrent-by-sqrt3`; input `delta-ct-conversion` |
| 32 | Distance elements are tested along the ray of the load angle, in primary ohms; for a mho through the origin this is the standard's formula. A boundary of the shape or of the blinders counts as operating and a limit of the load region as not blocked; a ray that double precision cannot tell from one through a corner or along a tangent is read as meeting the characteristic, and a reach is compared with its limit at the upper end of its rounding, which for an edge of a polygon grows as the ray comes near the direction of the edge (12.1, 12.2). The ray of a reversed characteristic, or of one turned by a delta CT conversion, is formed without rounding its angle, and where it cannot be told from a ray on an angle limit of the load region it is read as on it (12.2). In the form `diameterAndOffset` the forward end of the diameter is the sum of the two entered numbers, converted once (12.1). A characteristic that a delta CT conversion turns is not taken out of the study by the question whether it can operate, reversed, for exported load (12.1). Reshaped characteristics are flagged (12). Orientation: point 46. | `distance-tested-along-load-ray` |
| 33 | 51V-R: which pickup is compared with the limit is a compliance choice. The default compares the pickup setting at full restraint voltage; the other option compares the effective pickup at the option's voltage. Both comparisons are calculated, and `choice-changes-outcome` says when the outcome of an option differs between them. At a step of the restraint characteristic the lower multiplier is used, and a characteristic has at least two points: a single point is refused, never read as a constant multiplier (13.1). | choice `restrained-overcurrent-voltage`; `restraint-multiplier-from-points` |
| 34 | Option 5b: how the capability currents are added is a compliance choice. The default is the vector sum of the standard's own example (3470 A on that example); the other option is the arithmetic sum, the stricter of the two (3690 A) and the literal reading of the text of the guidelines for Option 5b (page 42); both sums are reported. The curve is read in multiples of the current of the resource at its MVA basis; it starts at time 0 and has no multiple below 1.0; a step between points unless the user selects log-log interpolation, and the test is then a sampling (14.4); lowest pickup and fastest time of the tolerance band, percentage and fixed time tolerance applied together; with a pickup band above the setting the user enters what the published time curve is drawn against, the setting or the current at which the unit picks up, and the entry has no default (14.2; the owner on 2026-12-28: it depends on the manufacturer); the test ends at 900 s (14). An element that cannot operate within 900 s at any current is reported with a clearance of 999 at 900 s, and with no asynchronous resource in service behind the element the option is not available (14.4). The low side of the pickup tolerance and both terms of the time tolerance are required entries: 0 is a valid entry, and a value that is not entered is a missing input, never read as zero (14.2). Option 5b is in the cell of the application `asyncGenerator` and in no other: the relay that carries the whole plant has none (6, rule 1). Custom relay curves: point 40. | choice `capability-sum`; `option-5b-test-at-tolerance-limits`, `capability-in-multiples-of-basis-current`; input `capability-curve-interpolation`, `curve-multiples-of` |
| 35 | Exclusion 6: full-load current is the rated armature current (nameplate MVA at rated voltage); the low side of the pickup tolerance and both terms of the time tolerance are required, as in point 34. Exclusion 7: claimable for a time-delayed overcurrent element at any location, as its text names no equipment, including a 50 or an instantaneous 67 with a definite time delay above 0; the 15-minute test is made at the largest option limit, with the same required tolerances (15). A time check at a current equal to the lowest pickup does not hold (15, rule 5). A claim of Exclusion 6 on a curve that is not extremely inverse is a claim on the wrong element, not a failed check (15, rule 2). | `exclusion-6-check`, `exclusion-7-check` |
| 36 | SEL and GE curve constants and all relay presets are to be verified against the instruction manuals (14.1, D9). | `manufacturer-curve-constants` |
| 37 | Settings in multiples of the CT rating refer to the rated current of the relay input when it is entered, otherwise to the programmed CT secondary (11.1). | `ct-rating-multiple-of-programmed-secondary` |

*Added by the verification of the contract*

| # | Point | Basis record |
| --- | --- | --- |
| 39 | For all topology every transformer of role `uat` is open: it is a load on each of its nodes, and the sides, the classes, the zones and the paths are found on that one network. Paralleled UATs (closed tie between their low-voltage buses) are each evaluated under Option 13 with their own rating and measurement; the path through their low-voltage sides is not treated as a parallel path of the unit (5.4). | `uat-is-a-load` |
| 40 | A custom time curve is never read as slower than its points: between pickup and the first point the time of the first point is used, and above the last point the element is taken to operate without delay (14.1). The alternative, to refuse a curve that does not start at pickup, was not chosen because relay curves are published from 1.5 or 2 times pickup. Fastest points entered beside the curve are read by the same rules, are refused where they are slower than the points, and have the time tolerance applied like every other time (14.1, 14.2). | `custom-curve-not-slower-than-points` |
| 42 | Migration from file format 1: what version 1 assumed without an entry (rated tap, no de-energised tap changer beside an on-load one, rating plug equal to the sensor, flat capability of 1.0 per unit, pure reactance, a distance offset of 0) is left open and reported; file-format defaults of version 1 (role `gsu`, CT secondary 5 A, CT connection wye, VT secondary 1, one unit per asynchronous symbol, voltage settings in secondary volts line-to-line, relay nominal voltage line-to-line, IEEE very inverse, restraint minimum 0.25) are written out, each with a note that the conversion wrote the value, so that it is laid before the user when the plant information is confirmed (20.3, item 1; 21.3). A statement or a selection that version 1 held on an element or on a line, and that version 2 holds only as an override with its reason, is not carried over: a chosen application, a statement that the element does not trip the generator, a role in a communication-assisted scheme, a line stated not to be used exclusively for export. The element is then evaluated, and a note says so. The option that version 1 elected becomes the elected option of the override. The setting that selected the iteration of the calculated voltage is not carried over. An absent setting of the 51V-R comparison is written as `atCalculatedVoltage`, what version 1 did, and the basis record then shows that choice as selected; the note says that the conversion entered it and no user selected it. An overcurrent kind and a curve that disagree (point 62) are carried over unchanged with a note and are not converted, because either of the two may be the wrong one: such an element is `Incomplete` until one of them is corrected, where version 1 gave a verdict. The single tolerance of version 1 becomes the pickup tolerance; the time tolerance is left open (point 34). A study can lose a result by migration and never gains a pass. | none: contract |

*Added by the resolution of the verification findings on protection*

| # | Point | Basis record |
| --- | --- | --- |
| 46 | A distance element directional toward the generating units is tested with its characteristic turned by 180 degrees and leaves the study only when that characteristic, its boundary included, has no point at positive R and non-negative X. A distance element without a stated direction is tested both ways and the larger reach decides, the orientation as entered where the two are equal (9.1, 12.1). | `distance-orientation-tested` |
| 47 | No default for the number of units of a resource, the CT connection, the unit of 51V voltage settings, the basis of a relay nominal voltage and the offset of a distance element: each is a missing input until it is entered (19.3). | none: check |
| 50 | A simulation result is used only at the place it was taken: generator bus, high side of the GSU, or remote end of the line. For Options 14b, 15b and 16b the place is the high side of the GSU when the high-voltage terminal of a GSU is reached from the cut with the lines removed from *behind*, and the remote end of the line otherwise. This is one search; no rule reads what lies along the way (8.7). | `simulation-place-of-the-relay` |
| 51 | `EntityEvaluated` is reached only through an override of kind `ownEvaluation`, and only where the tool gives no verdict of its own: the element is `NotSupported` or `Incomplete` without it. The element is reported as "Evaluated by the user", with the status the tool determines beside it, and is never counted as compliant (16.4; D6 asks for a way out that is not a pass). | entry `override:<elementId>` |
| 52 | An operating configuration that the user de-selected is not evaluated, and the tool adds none in its place. When no configuration evaluated for an element has all units behind it in service together, each synchronous unit at its full Real Power basis, a Warning on that element says so and the verdict stands on the configurations evaluated. A de-selection or a Real Power entered by the user brings it about, and the message says which. The Warning counts the units behind that element alone, so a plant whose units export apart raises it on no relay (7, item 14; D2; confirmed by the owner on 2026-12-20 for a de-selection). The basis record lists every de-selected state with its reason and every entered Real Power with its reference. | `most-restrictive-configuration-governs`; entry `configurations` |

*Added by the resolution of the verification findings on topology and on
the result contract*

| # | Point | Basis record |
| --- | --- | --- |
| 54 | All CTs of one element must lie in one voltage level. An element that sums CTs on two sides of a transformer is `Incomplete` (`summed-cts-different-voltage-level`, 5.1). The alternative, to take the nominal voltage at the CT that comes first in the file and report the others, was not chosen: it would give a result for a sum of currents that no row of Table 1 describes. | none: check |
| 55 | Every CT on the neutral lead of a generating unit, in series or side by side, measures that unit alone, and the lead may end open. Anything else drawn on the neutral lead is an error of the drawing; the elements fed from it are `Incomplete`, not `NotApplicable` (5.2). | `neutral-side-ct-measures-its-unit` |
| 58 | Calculated voltage where several units share a GSU, or where a three-winding GSU serves two generator zones: the units of the calculation are all generating units on the generator side of the GSU, whether they are behind the element or not (8.5; 7, item 7). The part of this point on a group of transformers in parallel went with point 45. | `calculated-voltage-flow-of-the-zone` |
| 59 | The high-voltage side of a transformer is its port `hv` or `w1`. Rated voltages that contradict the port names are an error (`transformer-winding-order`) and the elements that depend on the transformer are `Incomplete`: a unit auxiliary transformer drawn the wrong way round does not turn its relay into a low-side relay that leaves the study (4.2, 5.5). | none: check |
| 60 | 51V-R: the margin of an option is the margin of the comparison that decides it. With the comparison at the option's voltage it is calculated with the effective pickup, and the configuration with the smallest such margin governs (10.2, 13.1). | choice `restrained-overcurrent-voltage` |
| 61 | Reading a file (20.2): an object that holds one key twice is refused, because one of the two values would be used silently; `null` in a field that cannot be "not entered" is refused; display-only values never stop a file from opening, and a rotation is brought to the nearest quarter turn with a notice. | none: contract |

*Added by the resolution of the minor verification findings*

| # | Point | Basis record |
| --- | --- | --- |
| 62 | Kind and curve of an overcurrent element state one fact and must agree: a 50 (or an instantaneous 67) has no curve or a definite-time curve with its delay; a 51 (or a time 67) has no curve or an inverse-time curve. Any other combination is an error (`overcurrent-kind-contradicts-curve`) and the element is `Incomplete` (9.1). A definite-time overcurrent element is therefore always a 50 with a delay. On the high side of the GSU a stand-alone 50, with or without a delay, is evaluated under the row (Options 15, 16, 18, 19) and receives its verdict with the mark "extends Table 1": the relay type column of those rows names the instantaneous element only as the supervisory element of a communication-assisted scheme, while the application guidelines state that instantaneous elements are subject to the same loadability issues. The supervisory element of a scheme that cannot trip for loss of communications is taken out by the user's statement, an override of kind `notSubject` with `statementType = schemeCannotTripOnLossOfComms` (9.2, 16.4). | `row-of-nearest-relay-type`; none: check (the rule on kind and curve) |
| 63 | Exclusion 3: the supervised element that is named must be another element, of type distance, fed from the same CT symbols as the fault detector; it may be on another relay. A distance element on other CTs, also on another CT core at the same place, does not qualify (`supervised-element-invalid`, the element is `Incomplete`). Only the status `Compliant` of the distance element holds the exclusion, also where it is compliant by an override of the user; the exclusion result then says so (`ExclusionResult.supervisedByOverride`). `NotSupported`, `EntityEvaluated`, `NotApplicable` by the tool or by statement, `Excluded`, `NonCompliant`, `Incomplete` and a disabled element do not, and the fault detector is then evaluated as a 50. That the fault detector is employed to supervise the distance element cannot be read from the model: it rests on the justification and is reported as not verified by the tool (15, rules 8 and 9). | `exclusion-3-check` |
| 64 | Distance offset: in the form "forward reach and reverse offset" and for a quadrilateral a negative offset is an error and the element is `Incomplete`; it is not read as an offset on the forward side, which would shorten the tested reach. In the form "diameter and offset" the offset is signed (12.1). | none: check |
| 65 | A transformer without a role makes `Incomplete` every element whose cut is connected to that transformer through any equipment, other transformers included, until the role is entered: no part of the connected network is taken to be independent of the role (4.2). This is wider than "behind the element, on its path to the grid or at the voltage level of its cut". An entered role `uat` or `other` is listed as a selection made through an input (point 87). | none: check; input `transformer-role-uat`, `transformer-role-other` |
| 67 | The study fingerprint does not change when the two ends of a connection are swapped or when a connection is moved to another port of the same bus: neither has a meaning in the model (3.1), so an evaluation stays valid for the report after such a redrawing. The ids and the order of the connections, and every port of any other component, remain part of the fingerprint (21.2). | none: contract |
| 68 | Hard ranges of the field rules added for numeric inputs that had none: curve constant `a` above 0, exponent `p` from 0.001 to 100 and `b` not below 0; points of a custom curve with times above 0 and multiples above 1; the time of an `i2t` curve above 0; upper bounds far outside any relay for the pickup and for every field of a time curve and of the tolerances, so that every operating time is a finite number, and a time dial from 0, which is a setting of some relays and gives an element without delay (14.1; 19.3, item 9); the Reactive Power and the initial Real Power of a simulation at a synchronous unit above 0, those of a simulation entered at an element from 0, because a case with the asynchronous resources alone in service holds 0 in both (8.7), and the coincident voltage above 0; tap voltages and the UAT measurement of a three-winding transformer above 0; the settings of a distance element with both bounds, every reach from 0.000001 to 1000000 in the unit of the settings, every signed length within the same magnitude and every angle of a line at least 1 degree from the R axis, so that every characteristic can be built, and a load region that holds the R axis, with an upper angle limit of up to 90 degrees (19.3, item 10); a polygon that encloses no area or whose edges touch is refused, decided on the points as entered (19.3, item 4); Z % and X % of an impedance entry up to 200 %, which leaves room for a pair impedance of a three-winding transformer on the rating of its largest winding (19.3, item 8); every other numeric field with both bounds of a hard range, far outside any plant (19.3, item 11), so that no field is left in which a slip of the keyboard is used as entered, and a value formed from entries in range that cannot be represented makes the option `invalidInputs`; the sign of the distance offset is the rule of point 64. The numeric fields of an override: `criterionMw` from 0 to 100 000 MW, `criterionMvar` of either sign within 100 000 Mvar, the two not both 0, `voltageKv` from 0.001 to 10 000 kV (16.4, rule 9). A value outside its hard range is an error and is not used (19.3). | none: check |

*Further points put to the owner, and choices of the contract*

| # | Point | Basis record |
| --- | --- | --- |
| 69 | Option 5b and D1: once the capability curves with their references, the low side of the pickup tolerance and, for a time-delayed element, the curve and both terms of the time tolerance are entered, Option 5b counts like every other option and can alone make an element `Compliant` (10.3, 14.4). D1 is read to include Option 5b. | `verdict-by-any-met-option` |
| 70 | Exclusions 1, 2, 4 and 5 cannot be checked from the model. They are accepted with a justification and an evidence reference and reported as "claimed, not verified by the tool". Exclusion 8 is a statement on the trip unit (15). | `exclusions-claimed-not-verified`; entry `exclusion:<elementId>` |
| 71 | Plausibility thresholds, which raise Warnings and change no verdict: a VT ratio that gives less than 80 V or more than 150 V line-to-line at the relay for the nominal voltage of its bus; a CT primary rating below one fifth or above twenty times the current of the generation behind it; a bus nominal voltage more than 10 % from the rated voltage of a transformer winding or generating unit connected to it (18). | none: check |
| 73 | File format: version 2 has not been released and is changed in place; from its first release every change that an earlier reader would read differently raises the number. Files of version 1 stay readable (20.1). | none: contract |
| 74 | State of the work: the calculation engine and the content of the report are not implemented in this revision. `evaluate` returns a well-formed evaluation without element results and the Info diagnostic `engine-not-implemented`; `build_report` and `build_recommendations` return "not implemented" after the fingerprint check, the version check and the check of the confirmation, and `render_pdf` returns the same (18, 21.1, 21.3). No result of this revision is a finding on a setting. | none: contract |

*Added by the review of the register of assumptions*

| # | Point | Basis record |
| --- | --- | --- |
| 75 | Elements that the tool takes out of the study on its own determination, with the status `NotApplicable`: an element on the low-voltage side of a UAT; an element with no generating unit and no high-voltage terminal of a UAT behind its CTs; an element other than a 21 that is directional toward the generating units; a UAT element that is directional away from the transformer. Nothing is calculated for them, and the user can select the application by an override (6, rows 1 and 5; 9.1; 16.1, rules 8 to 10). | `outside-table-1-by-location`, `outside-table-1-by-direction` |
| 76 | Every option is calculated for every configuration evaluated for the element, and the configuration with the smallest margin governs it. It is not always the one with the most units in service. An option is met only when it is met in every configuration, and it is available only when it could be calculated in every one (7, item 10; 10.1; 10.2). What is generated is point 3; a de-selection is point 52. | `most-restrictive-configuration-governs` |
| 77 | Reactive devices have no in-service state. Where they are part of the criterion, every device behind the element enters at its rated Reactive Power in every configuration, whichever units are in service (5.6; 7, item 11). | `reactive-devices-in-every-configuration` |
| 78 | Loads are never subtracted from the generation behind an element, the auxiliary load taken through a UAT included: Table 1 states the criteria for the gross capability (4.1, item 7; D2). The part of the rule on the calculated voltage is point 22. | `loads-not-subtracted` |
| 79 | Conventions of the example calculations that form every limit. An asynchronous resource is taken at its MVA basis and rated power factor, its Reactive Power as supplied to the system, with the rated Reactive Power of the reactive devices added (4.1, item 3; 9.4). All quantities are balanced three-phase quantities with line-to-line voltages. The current limit is the apparent power of the criterion divided by the square root of 3 times the voltage, and the impedance limit is the square of the voltage divided by that apparent power (8; 9.4). | `asynchronous-criterion-at-rated-power-factor`, `limit-from-criterion-and-voltage` |
| 80 | "Nominal voltage" in Table 1 is the system nominal voltage entered in the diagram, never the rated or tap voltage of a transformer winding. Option 13a is the exception by its own text. The examples of the standard use 345 kV with a GSU ratio of 22 kV to 346.5 kV (8.1). | `nominal-voltage-is-system-nominal` |
| 81 | A time delay gives no relief. Every comparison is made on the reach, the pickup or the control voltage, and the operating time is read only by Option 5b and by the checks of Exclusions 6 and 7 (9.1; 10.2; 15). | `time-delay-not-credited` |
| 82 | Outside Option 5b and the checks of Exclusions 6 and 7 the setting is compared as set: no pickup or time tolerance, no measuring accuracy of the relay and no error of the instrument transformers is allowed for. Instrument transformers are taken as ideal, and a setting is converted through the ratio alone (10.2; 11.2; 14.2). | `setting-compared-as-set` |

*Added with the owner's additions of 2026-12-20*

| # | Point | Basis record |
| --- | --- | --- |
| 83 | A synchronous unit can be given a lower Real Power in one operating configuration, with its reference, which is required. The entered value takes the place of the Real Power basis in the criterion, in the flow for a calculated voltage and in the check of a simulation result, for that configuration alone. It is above 0 and not above the Real Power basis of the unit. The Reactive Power criterion keeps the nameplate basis, and an asynchronous resource has no such entry. Attachment 1 derives the criterion from the maximum gross Real Power capability reported to the Transmission Planner and, where seasonal capabilities differ, from the maximum; it has no text for a capability by configuration. The entry is therefore for a configuration in which the unit cannot reach its reported capability, such as the steam turbine of a 2x1 plant that runs as a 1x1. The tool cannot check that: it records the entry as the user's and warns where an element is never evaluated with every unit behind it at its full basis (7, items 6 and 14). | `in-service-units-at-full-criterion`, `simulation-at-real-power-basis`; entry `configurations` |
| 84 | No report and no recommendations are issued until the user has confirmed the plant information, the parts included that the tool built by inference or by default. The record holds the name, the date, the fingerprint of the inputs, the version of the engine and the ids of the generated states. It lapses with every change inside the fingerprint, the identification, the names and the notes included, and with every other version of the engine, because another version can build another list from the same inputs. The state is read from the project and is no part of an evaluation, and the evaluation is never held back. A state that was not in the list at the last confirmation is marked as new (21.3; 7). | none: contract |
| 85 | The document "Recommendations" gives, for an element that is non-compliant, the limit of every available option as a bound in the unit of the setting: the first value at the printed decimals for which the option is met in every configuration evaluated, for a 51V-R decided at the option's voltage by its effective pickup. It gives the limit in that form alone: the limit of Table 1 in primary quantities and at the relay terminals is rounded like every number and is, for such a 51V-R, the limit on the effective pickup, so it is no bound on a setting and stays in the report. It gives no setting: the tool does not know the setting steps of a relay. Each limit names the configuration that governs it, and an entry says where its limits rest on a de-selection, on a Real Power entered by the user or on an override. An element that the tool did not evaluate has no entry, and the head of the document counts those elements (10.2; 21.4). | none: contract |

*Added when the calculation of the voltage was brought in step with the
rules*

| # | Point | Basis record |
| --- | --- | --- |
| 86 | Calculated voltage at the largest load the transformer can carry. There the two solutions of the voltage equation fall together, and beyond it there is none. The tool gives no voltage at that load, beyond it, or so close below it that the voltage would not keep the digits of the comparison: the value under the square root must exceed one part in a million of `(2 Re A + V_hs^2)^2` (8.5). The option is `notAvailable`, with `voltage-solution-infeasible`. The alternatives were to read the sign of the computed value, which could give a load just beyond the limit a voltage, and with it an available option, and a bound of one part in `10^12`, next to which the voltage is right to 3 parts in `10^10` only. For a three-winding GSU the iteration does not converge at that load or next to it, and the outcome is the same (8.6). | `closed-form-calculated-voltage` |

*Added with the owner's answers of 2026-12-24*

| # | Point | Basis record |
| --- | --- | --- |
| 87 | Which auxiliary transformer is a UAT. The standard names the transformers that supply the auxiliary power needed to keep generating units online, and says that their loss removes the generator from service (Applicability 4.2.3 and its footnote). The role is therefore entered by the consequence of a loss: `uat` where the loss takes one or more generating units out of service, directly or by a transfer trip; `other` where it takes none out of service, which is the normal case of the station service transformer of a wind or solar plant. The standard does not mention synchronous condensers. Their auxiliary transformer has the role `uat` where its loss takes the generation offline; where the loss removes only the reactive capability the standard does not decide and the user selects. The selection is on record in both directions, and a reason is a note of the user on the entry. At such a transformer Option 13b is not calculated: `associatedUnits` names the generating units whose auxiliaries the transformer supplies, a condenser is none, and Option 13a decides (4.2, 9.4, 22.3); the owner confirmed this reading on 2026-12-28. The earlier scope plants of arrangement (g), which held a station service transformer of role `uat`, are changed: they have no UAT (1.3). | input `transformer-role-uat`, `transformer-role-other` |

*The points that left.* These 21 points are no longer rules of their own:
7 are removed, 9 are merged into another rule and 5 name an arrangement
that is now flagged "not supported" (section 16.3). Their numbers are not
used again.

| # | What the point held | Decision | Where it went | Basis record |
| --- | --- | --- | --- | --- |
| 6 | A generating unit behind a UAT was left out of the study on a stated basis. | not supported | `generation-behind-uat`, on every enabled element (1.3; 5.4, item 2; 16.3). The basis statement on the unit is removed from the model. | none |
| 7 | One switching state was studied, and the state with each open device closed was compared with it. | removed | One state stays (1.2, item 5; 5.4, item 1). The comparison is removed. In its place, without a second evaluation: `generating-unit-not-connected` (Error on every enabled element) for a unit that a device drawn open cuts off from every grid symbol (4.1, item 5), and `open-device-bounds-element` (Warning) on an element whose part behind ends at a device drawn open (5.4, item 3). Another state is another study, or an operating configuration. | `switching-state-as-drawn` |
| 8 | A relay between one generating unit and its GSU took its application from its relay type. | merged | Section 6, rows 8 to 11 and rules 1 and 2. Synchronous: the unit rows, and for a 67 the GSU rows. Asynchronous: by `B` against `Z` alone. | `application-by-ct-position` |
| 12 | Relay types without a row at their location used the row of the nearest type and were held for review. | merged | Section 9.2, table of the rows written for another relay type. The element receives its verdict with the mark "extends Table 1". | `row-of-nearest-relay-type` |
| 13 | No criterion is derived for 21 and 51V-C at a UAT and for 51V-C at the interconnection. | not supported | `no-table1-criterion` (9.2, note 1; 16.3), until an override names the application and the option, or records an own evaluation. | none |
| 15 | The statement that an element does not trip the generator was read only at a UAT. | merged | The override of kind `notSubject` with `statementType = doesNotTripGenerator` (16.4). | entry `override:<elementId>` |
| 23 | The iteration of the standard's own example could be selected for the calculated voltage. | removed | The closed form is the only method (8.5, D5). A hand value is entered as `elementOverride.voltageKv`. | `closed-form-calculated-voltage` |
| 26 | Unit-level field-forcing results were summed, with the lowest coincident voltage. | merged | Point 27 (8.7, rule 3): one unit only, no summing. | `unit-level-simulation-for-one-unit` |
| 31 | A programmed ratio that differs from an unverified installed ratio gave a verdict for every combination of the two values. | removed | Sections 11.3 and 16.1, note 11. The installed ratio is used for the verdict at once, whatever its stated source, and no input is made missing on this account. `ct-ratio-mismatch` and `vt-ratio-mismatch` stay; with the source `unverified` the Warning `ratio-mismatch-unverified` is raised as well. No verdict is formed for a combination of ratios. | `installed-ratios-used`; input `installed-ratio-source` |
| 38 | A bus between the CTs and a line decided whether a relay was on plant equipment or on the line. | removed | Every relay is located by the rows of section 6. A relay on a Transmission line is taken out by an override of kind `notSubject` with `statementType = transmissionLine`, with `statement-on-only-path` as its self-check (4.3, 16.4). | entry `override:<elementId>` |
| 41 | An element that sums inputs of different ratios was converted through the lowest effective ratio. | not supported | `summed-inputs-different-ratio` (5.1, item 4; 11.4). Inputs of equal ratio are summed as before. No override lifts the reason: the element is entered on one input and the assumption recorded (22.4), or an own evaluation is recorded. | none |
| 43 | The relay location node was found by ranking the nodes of the cut by their distances to a grid and to a unit. | merged | Section 5.3: the grid-side node of the cut; without a split the first node of `T` in file order. | none |
| 44 | A relay was "at a unit" only when nothing but the unit and VTs was connected there. | merged | Section 6, row 8, "the unit alone" (5.4, item 6): the same test, made on the part behind. | `application-by-ct-position` |
| 45 | GSU transformers in parallel shared the flow as a current divider when their ratios agreed within 0.5 %. | not supported | `parallel-gsu` when the in-service ratios differ. With equal ratios the options that need only the ratio are evaluated and the options with a calculated voltage are `notAvailable` (`parallel-flow-not-determined`) (6, rule 5; 8.5). | none |
| 48 | A UAT feeder that also supplies other transformers or loads was evaluated over all the transformers on it. | not supported | `shared-uat-feeder` (6, rule 4; 9.4). | none |
| 49 | `NotApplicable` is not reached through a defect of the drawing. | merged | Section 16.1, note 7. A unit that reaches no grid symbol is `generating-unit-not-connected`; a unit behind a UAT is point 6. Both are decided before the location rules. | none |
| 53 | Statements that take an element out of the study need a basis and are counted separately. | merged | The override of kind `notSubject`: reason, reference, author and date are required (16.4); the elements are counted in `summary.notApplicableByStatement` (17.2); the result shows what the tool determines without the statement. | entry `override:<elementId>` |
| 56 | The rules on which equipment the search from the CTs toward the unit and toward the GSU passed, and where it ended. | removed | Sections 5.4 and 6: the application follows from `B`, `Z` and the part behind. The user can replace it by an override. | `application-by-ct-position` |
| 57 | Two or more generating units on one node are not "a unit". | merged | Section 6, rows 8 and 9. A cross-compound set is given the unit rows by an override of the application. | `application-by-ct-position` |
| 66 | An unknown code in the record that released a result held for review covered nothing. | removed | Not needed: that record is removed, and an own evaluation names no code (16.4). | none |
| 72 | A three-winding GSU or collector transformer between the relay and the grid held the element for review. | removed | The review gate is removed. The element is evaluated by section 8.6 and receives its verdict with the mark "extends Table 1" (5.5, further rule 4). | `three-winding-star-equivalent` |

The mechanisms that came with the simplification are no points of this
list: the compliance choices (section 22.2), the user's determination
(section 16.4) and "not supported" (section 16.3). They put nothing in
place of the standard on the tool's own account. Where one of them took the
place of a point, the tables above say so, and what the user selects or
determines through them is in the basis record under its own key.
