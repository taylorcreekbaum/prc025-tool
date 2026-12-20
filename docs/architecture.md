# PRC-025 Loadability Studio: architecture and engine rules

This document is the contract of the calculation engine. It states what the
engine receives, what it returns, and every rule that turns one into the
other, precisely enough that two engineers would implement the same engine.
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
  engineering judgement or choice of the engineer.

Owner decisions D1 to D9 are referred to by number where they fix a rule.

## 1. Scope and applicability

### 1.1 Design principles

These ten statements come first. Each is derived from the owner's design
guidance of 2026-12-07, and the later sections apply them.

Words used: *the tool* is the engine with its interface; *the engineer* is
the user; *Table 1* is Table 1 of PRC-025-2, Attachment 1; an *element* is
one protective element of a relay or trip unit.

1. The tool is a calculation engine for the plant arrangements listed in its
   scope (section 1.3), with an interface that makes such a plant quick to
   set up. It does not try to cover every arrangement.
2. The engineer chooses the compliance approach. The tool calculates it and
   documents it.
3. Where the standard leaves a point open and engineers decide it
   differently, the tool offers a choice (section 22.2). The default is the
   reading of the standard's own text or worked example; the stricter
   reading is the other option, and each option says which of the two is
   the more conservative. The number of choices stays small (four).
4. An arrangement outside the scope is flagged "not supported", with what
   the engineer can do next and where to ask for the feature (sections 1.3
   and 16.3). The tool does not guess.
5. Whatever the tool determines for an element can be replaced by the
   engineer, with a reason: the calculation, whether the element is subject
   to the standard, or an evaluation made outside the tool (section 16.4).
   The only boundary is the measured quantity: an impedance criterion for a
   distance element, a current criterion for an overcurrent element.
6. Safety. A simplification may narrow what the tool evaluates. It never
   produces a pass, or a number, without showing how it was obtained. The
   count of compliant elements holds only verdicts the tool determined
   itself; a result that rests on an override, a statement or an own
   evaluation, or that is not supported or incomplete, is counted apart
   (section 17.2).
7. Every choice, selection made through an input, override, exclusion and
   assumption in effect is part of every result and of the report, marked as
   a default of the software or as selected by the engineer, with its origin
   (text of the standard, worked example, engineering judgement, choice of
   the engineer). The engineer can add assumptions and add wording to the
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
   The engineer draws the facilities that are. The tool does decide, from
   the diagram, which elements are outside Table 1 (section 16) and says
   why. Where the engineer states that an element is not subject to the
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
7. Operating configurations are named sets of units in service together
   (section 7, D2).

*Arrangements evaluated automatically.* Each arrangement may have UATs, a
two-winding or three-winding GSU, and relays at the generator terminals, on
either side of the GSU, on the high-voltage side of a UAT and on the
Elements that connect the GSU to the Transmission system.

| | Arrangement | Drawn as |
| --- | --- | --- |
| (a) | One synchronous unit, GSU, generator tie line | unit, generator bus with the UAT tap, GSU, line, grid |
| (b) | 1x1 combined cycle, shared generator bus | CTG and STG on one generator bus, one GSU, line, grid |
| (c) | 1x1 combined cycle, separate GSUs | CTG and STG each with its own GSU; the two high-voltage sides on one bus; one line; grid |
| (d) | Several units, common high-voltage bus | every unit (or block) with its own GSU; all high-voltage sides on one bus; one line; grid |
| (e) | Several units, separate interconnections | every unit (or block) with its own GSU and its own line to a grid symbol; no closed tie between the blocks |
| (f) | 2x1 combined cycle | CTG1 and CTG2 on generator bus A with GSU-A; STG on generator bus B with GSU-B; high-voltage sides on one bus (or separate lines); the operating configurations of the worked example of section 7 |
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
each with relays at every location named above (`scope-a-single-unit`,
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
(section 16.3) until an override of the engineer supplies what the reason
leaves open, or records an own evaluation (section 16.4). In the interface
the message is followed by the feature-request sentence where the last
column says so. The report prints the reason and how the engineer resolved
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
| `crates/report` | Report model and PDF rendering (section 21): `build_report`, `render_pdf`, `ReportModel`, `ReportAssets`, `ReportError`. |
| `crates/wasm` | WebAssembly bindings: the engine entry points and `build_report` as JSON strings. |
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
| `catalog()` | Options, exclusions, diagnostic codes, status codes, "not supported" codes (`notSupported`, section 16.3), compliance choices (`choices`, section 22.2), the families and derived cells of section 9.2 (`families`, `derivedCells`), the inputs listed in the basis record (`basisInputs`, section 22.3), the register of the software's assumptions and its topics (`assumptions`, `assumptionTopics`, section 22.1), the feature-request sentence (`featureRequestSentence`, section 16.3), field rules, relay presets, element templates. |
| `example_projects()` | Built-in examples: one starting template for each supported arrangement of section 1.3 (the scope fixtures named there). |
| `load_project(json)` | Read a file: migrate, parse, report unknown keys (section 20). |
| `parse_project(json)`, `normalize_project_json(json)` | The same without the report. |
| `evaluate(&Project)`, `evaluate_json(json)` | Project in, `Evaluation` out. Total: never fails, never panics. |
| `study_fingerprint(&Project)` | Fingerprint of the study data (section 21.2). |
| `engineering_basis_markdown()` | The document `docs/engineering-basis.md` as Markdown, rendered from `catalog()` (section 22.6). |

`evaluate` is deterministic: the same project gives the same evaluation,
byte for byte, on every platform.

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
   one another without passing through a transformer.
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
   `signal-wiring-invalid`.
3. The signal edges are the only statement of which instrument transformer
   feeds which input. Elements name inputs, never CTs or VTs.

### 3.3 Validity of the diagram

Defects of the drawing are Error diagnostics (section 18) and make the
elements they concern `Incomplete`. A defect of the drawing never makes an
element `NotApplicable` by the tool's own determination. The engineer's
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

## 4. Equipment

### 4.1 Generating units

1. A *generating unit* is a `syncGenerator` or an `asyncResource` symbol.
   Reactive devices and loads are never generating units. Every generating
   unit of the project is a unit of the study: none is left out of a count.
2. Synchronous unit: Real Power basis `MW_b` = `electedMw` when entered,
   otherwise `grossMwReported` [Std: 100 % of the gross MW capability
   reported to the Transmission Planner]. Nameplate Real Power
   `MW_n = nameplateMva x ratedPf` [Std]. An entered `electedMw` is listed
   in the basis record as a selection made through an input (section 22.3).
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
| `uat` | Unit auxiliary transformer needed to keep a unit online. | For all topology it is a load: on the study network its windings are not joined [Tool: register entry `uat-is-a-load`, section 5.4]. Relays at its high-voltage terminals are of class `uat` (Options 13a, 13b); relays on its low-voltage side are of class `uatLowSide`. |
| `collector` | Unit or pad-mount transformer between a resource and the collector system, on the generator side of the GSU. | Its ratio is part of the ratio chain. Its impedance is not used. |
| `interconnection` | A further step-up transformer on the system side of the GSU. | Part of the Elements that connect the GSU to the Transmission system. Not part of the ratio chain of generator-side relays. |
| `other` | Supplies load only. | None. A relay at it has no generating unit behind it and is `NotApplicable` by row 5 of section 6. The role is listed in the basis record as a selection made through an input (section 22.3). |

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
   the engineer's statement, and the tool cannot verify it. It is made on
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
   currents with that common ratio.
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
   different ratios before it adds them is not modelled]. The first input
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
   connected.
4. Port `n` carries neutral-side CTs and nothing else. When the neutral
   chain of a unit holds any other terminal (a breaker, a bus, a line, a
   transformer, a shunt, port `t` of a unit, port `n` of another unit), no
   CT of the chain is a neutral-side CT and every one of them raises
   `ct-not-in-series`. The elements they feed are `Incomplete`; they are
   not `NotApplicable` for want of generation behind them (section 3.3).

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
grid symbols reached from the other side.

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
     (sections 1.3 and 16.3). The engineer names the generation or the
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
(section 6). The engineer can replace it by an override (section 16.4).

1. *The study network* is the one network of sections 5 to 8: the cut, the
   two sides, the classes, the generation behind, the zones, the paths and
   the ratio chains are all found on it. It is the plant as drawn, with two
   rules [Tool]:
   - a breaker drawn open (`normallyOpen = true`) conducts nothing
     (register entry `switching-state-as-drawn`, whose state lists the
     devices drawn open; it is marked as selected by the engineer when at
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
located like every other, and the engineer's statement takes it out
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
   grid raise `two-gsu-in-series` (Error; `Incomplete`).

   Both are Errors of the derivation (section 18). The message says which
   role to change. A self-contained override sets them aside (section
   16.4).
4. A three-winding transformer of role `gsu` or `collector` on the path
   from the relay location node to the grid enters the voltages of the
   element by its ratio or its star equivalent (sections 8.2 and 8.6). The
   element is evaluated, receives its verdict and carries the register
   entry `three-winding-star-equivalent`, which extends Table 1 (section
   8.6). A three-winding transformer between a unit of `B` and the cut
   does not enter them, and neither does a three-winding UAT (D4).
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
   the engineer (section 22.2). The choice is not calculated twice. Its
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

## 6. Application by location

The application is decided by where the CTs of the element are: by the
units behind (`B`), the units of the generator zone (`Z`) and the part
behind, all found on the study network (section 5.4) [Tool: register entry
`application-by-ct-position`, listed on every element that rows 8 to 11
decide]. It is not decided by the relay type, with the one exception of
rule 2. The engineer can replace it (section 16.4).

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
   not depend on how finely the plant is drawn. Elsewhere Option 5b is
   reached only by an override with `application = asyncGenerator` and its
   reason (section 16.4).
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

*Replaced by the engineer.* `elementOverride.application` may name any of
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

Owner decision D2. The engineer enters the configurations the plant runs
in; the tool evaluates every one of them, lets the most restrictive govern
each option, and documents the list.

1. `Project.operatingConfigurations` lists named sets of generating units
   that can be in service together. A unit not listed in a configuration is
   out of service in it and contributes neither MW nor Mvar. An
   `asyncResource` symbol is in or out as a whole. A unit is taken out of
   service by a configuration and by nothing else: not by a breaker drawn
   open (section 4.1, item 5).
2. Each in-service unit is taken at its full Real Power basis and full
   Reactive Power criterion in every configuration (stated simplification).
3. The *relevant units* `R` of an element are the units of `B` (section
   5.4) plus, where its cell of section 9.2 has an option with a calculated
   ("b") voltage, the units of the calculation of section 8.5: every
   generating unit in the calculation zone of the GSU between the element
   and the grid, whether it is behind the element or not. For a load the
   tool takes the units of `B` that are in service; for a calculated
   voltage it takes the flow of all in-service units of the calculation
   zone. `R` is formed for each element. The number of unit symbols of the
   project plays no part: a project with 12 units, 3 of them relevant to an
   element, has `R` of 3 units for that element.
4. Entered configurations: each is restricted to `R`. A configuration with
   no unit of `B` in service is not evaluated for the element.
   Configurations with the same restriction are evaluated once, under the id
   of the first; the names of the others are listed in its note.
   `configuration-unknown-unit` (a listed id is not a generating unit) makes
   every element with generation behind `Incomplete`.
   `no-configuration-with-unit-behind` makes the element `Incomplete`. Both
   are Errors of the derivation (section 18).
5. No configuration entered: every combination of the synchronous units of
   `R` is assumed possible (D2). The asynchronous resource symbols of `R`
   are taken in service or out of service together, as one group [Tool:
   Table 1 states the asynchronous criteria for the maximum aggregate at
   1.0 per unit, Options 4 to 6, 10 to 12 and 17 to 19; register entry
   `asynchronous-resources-in-service-together`, listed on every element
   whose `R` holds two or more resource symbols and for which no
   configuration is entered]. The *members* of `R` are its synchronous
   units, one member each, and the group of all its resource symbols, one
   member when `R` holds at least one. The engine evaluates every set of
   members in which at least one unit of `B` is in service, provided `R`
   has at most `MAX_ENUMERATED_UNITS = 8` members (at most 255 sets).
   An asynchronous plant is therefore one case, whatever the number of
   feeder symbols. A hybrid element is evaluated for every combination of
   its synchronous units with the resources in and out of service, so the
   lower calculated voltage without the resources is not missed.
   Order: the sets with more unit symbols in service first; among equal
   numbers, by the positions of the units in the file. Id: `auto:` followed
   by the node ids of the units in service joined by `+`; name: the node
   names joined by ` + `.
6. No configuration entered and more than 8 members: the configurations
   are a required entry. Nothing is enumerated, and the engine does not
   fall back to a reduced set of its own choice. Every option of the
   element is `missingInputs` with a required missing input at
   `operatingConfigurations` of the project, and the element is
   `Incomplete`, code `inputs-missing`. The message of the missing input
   offers one action: "add configuration: all units in service (the
   engineer states that no smaller combination is more restrictive)".
7. For each option the engine calculates every configuration. The result of
   the option is that of the *most restrictive* configuration: the one with
   the smallest margin (section 10.2); among equals, the first. All
   configurations are listed in `OptionResult.configurations` with voltage,
   load, limit and margin; the governing one is marked [Tool:
   register entry `most-restrictive-configuration-governs`].
8. Reactive devices have no in-service state: they are included, by the
   rules of section 5.6, in every configuration [Tool:
   register entry `reactive-devices-in-every-configuration`].
9. Options 13a and 13b do not depend on generation and are evaluated once.
10. `unit-never-in-service` (Warning): a generating unit that is in service
    in none of the entered configurations. It is raised on every element
    that has the unit in `B`, and once in `Evaluation.diagnostics` when no
    element has.
11. `aggregate-configuration-not-evaluated` (Warning): configurations are
    entered and no configuration evaluated for the element has all units of
    `B` in service. `related` lists those units and the message gives the
    largest number of them in service together. [Tool] The entered list is
    the engineer's statement of what can run together (D2) and is not
    overruled: no configuration is added, and only the entered
    configurations are evaluated. The Warning states that the element was
    never tested against the whole of the generation behind it, which is
    the load Table 1 names.
12. The basis record holds one entry `configurations` (section 22): with
    configurations entered, the list with the `basis` text of each and the
    sentence "only the entered configurations were evaluated", marked as
    selected by the engineer; with none entered, the rule of item 5, marked
    as a default of the software.
13. With an override of kind `calculation` (section 16.4).
    - Where `elementOverride.unitsBehind` is entered, the units in effect
      (section 16.4) take the place of `B` in items 3, 4, 5, 10 and 11,
      also for an element without a *behind* (section 8.1) or with `B`
      empty. The units of the calculation of section 8.5 are added to `R`
      as item 3 says; the override does not change them.
    - An option evaluated from an entered `load` (section 9.4) takes no
      generation for its criterion. Where its voltage does not depend on
      the units in service (an entered `voltageKv`, or a voltage of
      section 8.8 that is neither calculated nor simulated) it is
      evaluated once, as item 9 says for Options 13a and 13b. Otherwise
      it is evaluated for the configurations that items 4 to 6 give.
      Where no unit is in effect these items give none: the option is
      `missingInputs` with a missing input at `elementOverride.voltageKv`,
      and no configuration is chosen by the tool.

*Worked example: combined cycle* (arrangements (b), (c) and (f) of section
1.3).

1x1 plants, (b) and (c): the configurations "1x1" = {CTG, STG} and "simple
cycle" = {CTG}.

2x1 plant, (f): CTG1 and CTG2 on generator bus A with GSU-A, STG on
generator bus B with GSU-B, the two high-voltage sides on one bus, one
generator tie line. The plant runs each unit in simple cycle, 1x1 or 2x1:
"SC-1" = {CTG1}, "SC-2" = {CTG2}, "SC-1+2" = {CTG1, CTG2}, "1x1-1" = {CTG1,
STG}, "1x1-2" = {CTG2, STG}, "2x1" = {CTG1, CTG2, STG}.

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
| High-voltage side of a UAT | `uat`, 13a, 13b | none (item 9) | none | once |

Configurations that are equal for the relevant units of an element are
evaluated once (item 4). For the CTG1 relay `R` = {CTG1, CTG2}: SC-1 and
1x1-1 are one case, and so are SC-1+2 and 2x1.

Which configuration governs is not always the largest. For a unit relay on
a shared GSU the calculated voltage is lowest with that unit alone in
service: the smaller flow through the transformer gives the smaller rise
above 0.85 per unit. Example for the CTG1 relay under Option 1b: CTG1 and
CTG2 each 60 MVA at 0.85 power factor with 50 MW reported; GSU-A 10 % on
150 MVA, taken as a pure reactance; 13.8 kV at its low-voltage terminals
for 1.0 per unit. `S_c = 1.15 x (50 + j76.5)` MVA = 105.10 MVA in every
configuration. CTG1 alone in service: 0.90552 per unit, 12.496 kV, limit
1.4858 ohm primary. CTG1 and CTG2 in service: 0.95404 per unit, 13.166 kV,
limit 1.6493 ohm primary. The simple-cycle configurations therefore belong
in the list.
Only the entered configurations are evaluated (item 11), and the basis
record says so (item 12).

Fixture `scope-f-2x1` holds the 2x1 plant with the six configurations
entered. Fixture `vb18-twelve-feeders` holds 12 feeder symbols behind a
relay on the low-voltage side of the GSU and no configuration: one case,
every feeder in service.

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

None entered: every option that needs `V_nom` is `missingInputs`; the
missing input names a bus at the high-voltage terminals of the GSU.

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
input names a bus at the relay location. For an element on a line the
order above gives the nominal voltage of that line, unless a bus in the
same node states another; the two then raise `nominal-voltage-conflict`
(below).

Two sources at one node that differ raise `nominal-voltage-conflict`; the
order above decides, and among sources of one kind the first in file
order (section 5.3). `voltage-level-inconsistent` is raised when a bus
nominal voltage differs by more than 10 % from the rated voltage of a
transformer winding or generating unit connected to its node.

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
   not entered is `missingInputs`.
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
the basis record as a selection made through an input (section 22.3).

Typical X/R (IEEE C37.010-2016, Figure 30 medium curve, Table 25; data in
`spec/typical-xr.json`):

1. `lookup MVA = baseMva x multiplier`, the multiplier by the cooling class
   of the MVA base: `onan` 1.67; `onaf` 1.33 when `baseMva < 16`, otherwise
   1.25; `ofaf` 1.00. Cooling class not entered: `missingInputs`.
2. X/R by linear interpolation in `log10(MVA)` between the 24 points of the
   curve.
3. Below 2.5 MVA or above 500 MVA the end value is held and
   `typical-xr-out-of-range` is raised.

The curve is a digitisation of a published figure (reading accuracy about
0.2 in X/R) for 60 Hz.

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
P = sum(MW_b of in-service synchronous units) + sum(MVA_b x pf of in-service asynchronous units)
Q = 1.50 x sum(MW_n of in-service synchronous units) + sum(MVA_b x sin(acos(pf)) of in-service asynchronous units)
```

over the *units of the calculation* (below) that are in service. Reactive
devices and loads are not credited (D2).

*Transformers and units of the calculation* [Tool: the standard's method is
written for one unit behind one transformer]. The *generator zone* of a
node is defined in section 5.4, item 5: the electrical nodes that can be
reached from it on the study network, the cut not made, without passing
through a transformer of role `gsu`. The *low-voltage terminals* of a GSU
are `lv` of a two-winding transformer and, of a three-winding transformer,
the windings other than the one on the path to the grid. The set `G` of
transformers and the *calculation zone* are found together:

1. The calculation zone starts as the generator zone of the relay location
   node.
2. Every transformer of role `gsu` with a low-voltage terminal in the
   calculation zone is added to `G`, and the generator zones of its other
   low-voltage terminals are added to the calculation zone; this is
   repeated until nothing is added.

The units of the calculation are the generating units in the calculation
zone: every unit whose output leaves the plant through the transformers of
`G`, whether it is behind the element or not. Section 7, item 3, adds them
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
   - All equal. Options 1b, 2b, 7b, 8b and 9b are `notAvailable`. Where
     the cell of the element (section 9.2) holds one of them,
     `parallel-flow-not-determined` (Warning) is raised on the element; its
     `related` nodes are the transformers of `G` in file order, and its
     text is given in section 1.3. Every other option of the cell is
     evaluated: the "a" and "c" options and Options 3, 4, 5a, 5b, 6, 10,
     11 and 12 need only the ratio, which is the same through each
     transformer.
   - Not all equal. The element is `NotSupported`, reason `parallel-gsu`
     (sections 1.3 and 16.3); its `related` nodes are the transformers of
     `G` in file order. No voltage is referred through a ratio the tool
     had to pick. The reason is lifted by an override with `option` and
     `voltageKv` (section 16.3).
   - A ratio cannot be formed because an input of section 8.3 is not
     entered. Every option of the element is `missingInputs`, with a
     required missing input at the tap data of that transformer, and the
     element is `Incomplete` (section 6, rule 5).

The way forward in both cases is given with the messages of section 1.3:
one equivalent transformer drawn by the engineer and recorded as an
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
voltage. A negative value under the square root means the transformer
cannot carry the load at that voltage: `voltage-solution-infeasible`, the
option is `notAvailable`. `VoltageBasis.method` is `exactClosedForm` and
`VoltageBasis.iterations` is 0.

On the standard's Option 1b example (903 MVA, 0.85 pf, 700 MW, 12.14 %) the
closed form gives 0.999615 per unit. The iteration of the standard's own
example (start at 0.95 per unit, stop below 1 % change) ends after two
passes at 0.999610; the standard prints 0.9998 because it rounds
intermediate values. The difference of 5 parts in a million is a numerical
detail and no compliance decision; the register entry quotes the two
values. A hand value is entered as `elementOverride.voltageKv` (section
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
   option is `notAvailable`.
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
   does an element at a three-winding UAT.

### 8.7 Simulated voltage and Reactive Power

Owner decision D7. Options 1c, 2c, 7c, 8c, 9c, 14b, 15b, 16b take the
Reactive Power `maxMvar` and the coincident voltage `coincidentKv` from a
`SimulationResult`. For a configuration `c` the first of these is used:

1. an entry of `ProtectionElement.simulations` with `configurationId = c`;
2. an entry of `ProtectionElement.simulations` with no `configurationId`:
   the engineer states by it that the result bounds every configuration.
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

None: `missingInputs`. An entry is usable only when: `maxMvar`,
`coincidentKv`, `location`, `initialMw`, `reference`, `date` and `case` are
entered (D7: the provenance includes the case and configuration
simulated); `location` is the place of the relay (below); `initialMw` is
at least the sum of `MW_b` of the in-service synchronous units behind (for
rule 3: of the unit itself); `configurationId`, when set, names an entered
configuration that is evaluated for the element under its own id (section
7, item 4). An entry that is not usable makes the option `invalidInputs`
and raises `simulation-not-usable`. [Tool] The guidelines name the
reported capability as the initial condition of the simulation; the tool
asks for `MW_b`, which is the elected capability where one is entered
(register entry `simulation-at-real-power-basis`). For an entry whose
configuration is
entered but not evaluated under its own id, the message names the id
under which that configuration is evaluated for the element, or says that
it is not evaluated for the element.

*Place of the relay* (`Derivation.simulationLocation`). [Std] The simulated
voltage is the "simulated line voltage at the relay location", and "the
maximum Reactive Power flow and coincident voltage for both the high-side
of the GSU transformer and remote end of the line are determined by
simulation" (guidelines, example for Option 14b): the two places have
different values.

| Options | Required `location` |
| --- | --- |
| 1c, 2c, 7c, 8c, 9c | `generatorBus` |
| 14b, 15b, 16b | `gsuHighSide` when the high-voltage terminal of a GSU is reached from the cut without passing through a line (below); `remoteEndOfLine` otherwise [Tool] |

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
secondary. At the remote end of the line, where the simulation holds the
voltage at `0.85 x 345 kV`, the same Reactive Power gives 18.08 ohm. Using
the high-side voltage for the remote-end relay would allow a reach 44 %
longer.

*Without a place.* Where the reason `parallel-paths` is lifted by an
override that is not self-contained (section 8.1), the element has no
*behind*, and the place of a simulation cannot be checked. No simulation
result of the element or of a unit is used. Options 1c, 2c, 7c, 8c, 9c,
14b, 15b and 16b are then evaluated from an entered criterion and an
entered voltage only (`elementOverride.load` and
`elementOverride.voltageKv`, section 9.4); without them the option is
`missingInputs` and the missing inputs name those two fields.

The simulated Reactive Power replaces the 150 % or 120 % term. The Real
Power is still `sum(MW_b)` and the margin is still 115 %.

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

*Entered by the engineer.* `elementOverride.voltageKv` takes the place of
the voltage of the option that the override names (section 16.4). It is
the `V` of section 9.4 in kV line-to-line, the same in every
configuration; no per-unit factor, ratio or tap is applied to it. It is
not accepted with Options 5b and 13b (`override-invalid`). Where an
application was selected by an override and the tool cannot derive the
voltage of an option (for example a generator-side option with no
transformer of role `gsu` on the path to the grid), the option is
`missingInputs` with a missing input at `elementOverride.voltageKv`.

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

*Families by measured quantity.* [Tool] The boundary of what the engineer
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
   6, rule 1).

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
engineer's statement, an override of kind `notSubject` with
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
section 5.6 (item 3) and sections 7 (item 13), 8.7, 14 and 15 speak of the
units behind the element (rule 1 under "Entered by the engineer", below).

Synchronous part:

```
P_s = sum(MW_b)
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
application, including one with only asynchronous units in service.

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

*Entered by the engineer* (override of kind `calculation`, section 16.4).
Each quantity of a limit is the value of the override when it is entered,
otherwise the value the tool derives, otherwise a missing input that names
the field of the override.

1. `unitsBehind`. The units it names are the units of the criterion: those
   of them that are in service in a configuration enter `P_s`, `Q_s`, `P_a`
   and `Q_a`. The reactive devices are still those of the part behind
   (section 5.6); an element without a *behind* (section 8.1) has none.
2. `load`. `S_c = criterionMw + j criterionMvar` in MVA, for the option the
   override names, the same in every configuration. No factor of Table 1
   is applied to it: the engineer enters the criterion with the 115 %,
   130 % or 150 % of the row included. Both components are needed; one
   that is not entered is a missing input at
   `elementOverride.load.criterionMw` or
   `elementOverride.load.criterionMvar` and is never read as 0. Every
   `CalcStep` that uses the entered criterion reads "S_c as entered by the
   engineer, margin of Table 1 included", and the option is marked
   `OptionResult.enteredCriterion = true` and labelled "criterion entered
   by the engineer (formula of Option 1a)", not "Option 1a". `load` is not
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
   is evaluated once, like Options 13a and 13b (section 7, items 9 and
   13). The comparison of an entered value with the tool's own
   (`override-less-restrictive`) is given in section 16.4.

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
   Option 13b only and therefore not required for a verdict);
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
needs no association. `ElementResult.uats` reports, for every UAT of the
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

## 10. Option availability and verdict

### 10.1 Availability

Every option of the element's cell in section 9.2 is always reported, and
with them an option that an override elects outside the cell (section
10.3). Each has one of four states:

| `availability` | Meaning |
| --- | --- |
| `available` | Calculated in every configuration evaluated. |
| `missingInputs` | At least one input is not entered or one connection is not drawn. `missing` lists each with its field path: a field of the model or, where an override must supply the value, the field of the override (`elementOverride.unitsBehind`, `elementOverride.load`, `elementOverride.voltageKv`; sections 8.8 and 9.4). Every option of an element is in this state when no operating configuration is entered and its relevant units have more than 8 members (section 7, item 6: the missing input is at `operatingConfigurations`), and when an in-service ratio of a GSU transformer of its zone cannot be formed (section 8.5). |
| `invalidInputs` | The inputs are entered but cannot be used (value out of range, simulation or measurement not usable). `availabilityReason` says which. |
| `notAvailable` | The option cannot be carried out for this arrangement: no solution of the voltage equations (sections 8.5 and 8.6); a calculated voltage where several GSU transformers serve the generator zone (`parallel-flow-not-determined`, section 8.5); Option 13b on an element without a UAT of its own (section 9.4). Every option of an element is in this state, and none is calculated, while the element has a "not supported" reason that is not lifted (section 16.3): the tool shows no number for an arrangement it does not support. `availabilityReason` says which case applies. |

An option is `available` only when it could be calculated for every
configuration; a configuration that cannot be calculated is listed with
`calculated = false`.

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

`MissingInput.required` is true for the inputs whose absence leaves the
element `Incomplete`, and false for inputs that only keep further options
unavailable.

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
   comparison of ratios in this document (sections 5.1, 6 and 8.5 use it).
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
   modelled. No override lifts this reason: the engineer enters the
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

The characteristic is built in relay ohms in the element's forward
direction; `MTA` is `mtaDeg`, angles are measured from the +R axis. The
test of section 12.2 is made in the plane in which exported power appears
at positive R. `direction` decides how the characteristic lies in that
plane:

| `direction` | Orientation tested |
| --- | --- |
| `towardTransmission` | *As entered*: the forward direction of the element is the direction of export. |
| `towardGeneration` | *Reversed*: every point of the operating region is turned by 180 degrees (`Z` becomes `-Z`), because exported power appears in the reverse direction of the element. What then lies in the load region is its reverse offset and every other part of its shape behind the origin. When the reversed operating region has no point with `R > 0` and `X >= 0`, the element cannot operate for exported power at a lagging power factor, which is the load of every Table 1 option: `NotApplicable`, `directional-toward-generation`. Otherwise it is evaluated like any distance element. A setting needed to build the characteristic that is not entered is a missing input; the element is then `Incomplete`, not `NotApplicable`. |
| `nonDirectional` | *Both* [Tool]: a distance element has an orientation and it is not stated. The test is made as entered and reversed; for each option the orientation with the larger `rho_max` decides. `distance-orientation-not-stated` (Info) is raised. |

Blinders and load encroachment are part of the characteristic and turn
with it. `CharacteristicOutcome.orientation` reports the orientation that
gave `operatingIntervals` and `reachAtLoadAngle`. Example: a mho with
forward reach 20 ohm, reverse offset 8 ohm and `MTA` 85 degrees, directional
toward the generating units, reaches 8.37 ohm along the load ray of Option
1a at 58.7 degrees, beyond the limit of 6.987 ohm of the standard's example.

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

| Shape | Operating region |
| --- | --- |
| `mho` | Inside the circle whose diameter runs from `Z_R` to `Z_F` on the line at `MTA`. `forwardReachAndReverseOffset`: `Z_F = reach` at `MTA`, `Z_R = -offset` at `MTA`. `diameterAndOffset`: `Z_R = offset` at `MTA` (signed), `Z_F = (offset + reach)` at `MTA`. |
| `lens` | The points `Z` with `|arg((Z_F - Z) / (Z - Z_R))| < comparatorAngleDeg`; `Z_F`, `Z_R` as for the mho. 90 degrees gives the circle. |
| `quadrilateral` | Between the lines `X = reach` and `X = -offset`, and between the two lines inclined at `MTA` through `(resistiveReach, 0)` and `(-resistiveReach, 0)`. |
| `polygon` | Inside the polygon `polygon`. |

Then, in this order:

1. Blinders: only the part between the two blinders remains. Each blinder is
   a line inclined at `angleDeg`, crossing the R axis at `+r` and `-r`;
   `r = resistiveReach` (`rAxisIntercept`) or
   `r = resistiveReach / sin(angleDeg)` (`perpendicular`).
2. Load encroachment: the load region is removed. `impedanceArc`: the points
   with `|Z| > reach` and `negativeAngleDeg <= arg(Z) <= positiveAngleDeg`.
   `resistiveReach`: the points with `R > resistiveReach` and
   `|arg(Z)| <= angleDeg`.

### 12.2 The test

For an option with limit `Z_lim` (magnitude converted to relay ohms through
the installed ratios, angle `theta`):

1. `O` = the set of `rho >= 0` for which the point `rho` at angle `theta`
   lies in the operating region. It is reported as intervals
   (`operatingIntervals`).
2. `rho_max` = the largest value of `O`, or 0 when `O` is empty
   (`reachAtLoadAngle`).
3. The option is met when `rho_max < |Z_lim|`.

Reason: [Std] the element must be set less than the impedance of the
option's load. Every lighter load at the same power factor has a larger
impedance on the same ray, so the element must not operate anywhere on the
ray from `|Z_lim|` outward.

For a mho through the origin `rho_max = reach x cos(MTA - theta)`, and the
test is the standard's own [Ex]: `reach < |Z_lim| / cos(MTA - theta)`. The
worked examples are reproduced.

`Limit.maxReachAtMta` is reported for mho shapes that contain the origin,
with `z = |Z_lim|`, `d = MTA - theta`, `o` = reverse reach (0 through the
origin):

```
max forward reach at MTA = z x (z + o cos d) / (z cos d + o)
```

It is not reported for other shapes.

### 12.3 Reshaped characteristics

[Std] The guidelines accept an offset, a lens, blinders or load encroachment
as ways to meet the criteria and caution that the element must then be
checked against other load levels. `characteristic-reshaped` (Warning) is
raised when the governing option is met and either the shape is
`quadrilateral` or `polygon`, or a mho circle through the origin with the
same forward reach and angle, without blinders and load encroachment, would
not meet it. Such an element is still a Table 1 case.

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

[Std] Table 1 does not say at which restraint voltage the pickup is
compared. Which comparison decides the option is therefore a compliance
choice of the engineer: `restrained-overcurrent-voltage`, stored in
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
   selected by the engineer (section 22.2).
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

`M = I / I_pickup`. For `M <= 1` the element does not operate. `TD` is
`timeDial`.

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
| `i2t` | `definiteTimeS x (referenceMultiple / M)^2` |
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
   test time; for the check of Exclusion 7, the current of the check. It
   names the multiple that was needed. Entering the curve up to that
   multiple removes the assumption.
3. `pointsLower` is read by the same rules (section 14.2).

A test can therefore fail because a curve was entered too short, and never
pass because of it.

### 14.2 Tolerances

Used by Option 5b and by the checks of Exclusions 6 and 7; not applied to
the pickup comparison of the other options (section 10.2).

- Lowest pickup: `I_low = I_pickup x (1 - minusPercent/100)` (`percent`) or
  `I_pickup x noTripMultiple` (`band`).
- Fastest operating time at a current `I`:
  `t_low(I) = max(0, t(I / I_low) x (1 - minusPercent/100) - minusSeconds)`;
  for a `custom` curve with `pointsLower` and `I > I_low`, the time read
  from `pointsLower` at `I / I_pickup` by the rules of section 14.1 (the
  time of its first point at every lower multiple, 0 s above its last
  point). `t_low` is infinite for `I <= I_low` and finite for every
  `I > I_low`.
- Both parts of the time tolerance are applied together [Tool:
  manufacturers state "x % and y ms" or "x % or y ms, whichever is
  greater"; applying both gives the earlier time for either wording].
- [Tool] None of the values on the favourable side has a default. They are
  the low side of the pickup tolerance (`pickupTolerance.minusPercent` in
  the form `percent`, `pickupTolerance.noTripMultiple` in the form `band`)
  and both terms of the time tolerance (`timeTolerance.minusPercent` and
  `timeTolerance.minusSeconds`). A value that is not entered is a missing
  input at its own path (at `pickupTolerance` or `timeTolerance` when the
  whole object is absent) and is never read as zero: read as zero it would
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
   `vectorAtRatedPowerFactor`, is reported as "selected by the engineer".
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
   (register entry `capability-in-multiples-of-basis-current`).

### 14.4 The Option 5b test

Option 5b is in the cell of the application `asyncGenerator` alone
(section 9.2): the relay of a feeder, whose `B` is smaller than `Z`
(section 6). The relay that carries the whole plant has the application
`gsuAsync` and no Option 5b, however finely the plant is drawn. [Std]
Table 1 gives the relays on the generator side of the GSU Options 10 to
12 and no capability alternative. Elsewhere Option 5b is evaluated only
under an override that selects `application = asyncGenerator` with its
reason (section 16.4).

The option is `available` when: the element is of the family `current`;
every in-service asynchronous resource behind has a valid capability
curve; the low side of `pickupTolerance` is entered (section 14.2); for a
time-delayed element `curve` and both terms of `timeTolerance` are
entered. A missing curve never counts as a flat capability, and a
tolerance that is not entered never counts as zero: the option is then
`missingInputs`. A 51V-R is tested with its pickup setting; the choice
`restrained-overcurrent-voltage` does not act on Option 5b (section 13.1).

Because the capability does not increase with time, the resources can
deliver the current `I_cap` just before a time `tau` continuously for the
whole time `tau`. The element does not infringe when it cannot operate
within `tau` at that current, for every `tau` up to 900 s.

Test times: every breakpoint time of the summed capability greater than 0;
900 s; and, in every interval read as `logLog`, 16 further times equally
spaced in `log(t)`. "Just before `tau`" is the limit of `I_cap(t)` as `t`
rises to `tau`. With `step` interpolation these test times are exact; with
`logLog` they are a sampling.

For each test time, `I_op(tau)` is the least upper bound of the currents `I`
with `t_low(I) > tau`: the element cannot operate within `tau` below it. The
clearance is

```
clearancePercent = 100 x ( min over tau of I_op(tau) / I_cap(just before tau) - 1 )
```

limited to 999. The option is met when the clearance is greater than 0, that
is when `I_op(tau) > I_cap(just before tau)` at every test time. The
limiting time and current are reported
(`CharacteristicOutcome.limitingTimeS`, `limitingCurrent`).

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
| 6 | a 51 element, application `syncGenerator`, curve family extremely inverse (`ieeeExtremelyInverse`, `iecExtremelyInverse`, `selU4`, `geIacExtremelyInverse`, `geAnsiExtremelyInverse`, or `parametric` with `p = 2`) | With `I_r = sum of 1000 x nameplateMva / (sqrt(3) x ratedKv)` of the synchronous units behind: (a) `I_low >= 1.15 x I_r`; (b) `t_low(2.18 x I_r) >= 7 s`. Needs the curve, the low side of `pickupTolerance` and both terms of `timeTolerance` (section 14.2; zero is a valid entry, not entered is a missing input). | Both hold: `Excluded`, check `verified`. Otherwise `failed`: the element is evaluated. |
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
   to") raises `exclusion-not-applicable-to-element` (`Incomplete`).
3. A failed check raises `exclusion-check-failed` (Warning); the claim is
   set aside, the element is evaluated under its options and the exclusion
   result stays in the output with `effective = false`.
4. Missing inputs of a check (curve, tolerances) make the element
   `Incomplete`; they are listed as missing inputs.
5. Exclusion 3 is evaluated after all distance elements. The comparisons of
   Exclusions 6 and 7 are not strict: the text reads "no faster than" and
   "15 minutes or greater".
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
   `checkDetail` then says "checked with the engineer's override in
   effect" and quotes the reason, as rule 9 does for Exclusion 3, and
   section 17.2, rule 2, says how the element is counted.
7. A check that reads a `custom` curve outside its points uses the rules of
   section 14.1 (the time of the first point below it, 0 s above the last
   point). The check can fail for that reason and never hold for it; the
   element is then evaluated and `custom-curve-too-short` or
   `custom-curve-starts-above-pickup` says why.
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
   | with an override of kind `calculation` that needs its reason (section 16.4): the verdict is counted as compliant by override (section 17.2) | `true`; `checkDetail` says "the supervised element is compliant by the engineer's override" and quotes the reason |

   Every other status fails the check: `NonCompliant`; `Incomplete`;
   `NotSupported` (the tool calculated nothing for the distance element);
   `EntityEvaluated` (not a finding of the tool); `NotApplicable`, by a
   statement of the engineer (`not-subject-by-statement`) or by the tool,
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
   `NotApplicable` by a statement of the engineer is rule 3 and no other;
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
| `not-subject-by-statement` | `NotApplicable` | The engineer states, with a reason, that the element is not subject to PRC-025 (override of kind `notSubject`, section 16.4). The tool does not verify the statement. |
| `no-generating-unit-behind` | `NotApplicable` | No generating unit behind (row 5 of section 6). |
| `low-side-uat` | `NotApplicable` | On the low-voltage side of a UAT (row 1 of section 6). |
| `directional-toward-generation` | `NotApplicable` | Directional toward the generating units; a distance element only when its characteristic cannot operate for exported load. |
| `directional-away-from-uat` | `NotApplicable` | UAT element directional away from the transformer. |
| `not-supported` | `NotSupported` | The arrangement is outside the scope: at least one reason of section 16.3 is not lifted. Nothing is calculated. |
| `own-evaluation` | `EntityEvaluated` | The tool gives no verdict of its own and the engineer records an evaluation made outside the tool (override of kind `ownEvaluation`, section 16.4). |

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
| `shared-uat-feeder` | Class `uat` and more than the UAT is supplied through the same CTs (section 6, rule 4): the part behind holds a load, a reactive device, or a transformer winding other than the high-voltage winding of a transformer of role `uat`. | The UATs of the element, then the other equipment of that test, in file order. | `option` = `13a` and `load`. Or `option` = `13b`, where every UAT of the element has a usable measurement (section 9.4); the reason of the override then states that the current was measured at the CTs of the element. | true |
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
   engineer's statement, printed with the result.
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
elements. The report prints each reason and how the engineer resolved it
(section 21.1), without the sentence.

### 16.4 The engineer's determination

Section 1.1, principle 5: whatever the tool determines for an element, the
engineer can replace, with a reason. One record per element holds it:
`ProtectionElement.elementOverride`, of type `ElementOverride`, `null` when
nothing is determined by the engineer. It has three kinds.

| `kind` | The engineer determines | Status of the element |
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
   option of none and fails: an element on which the engineer names an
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
   `transformer-winding-order`, `configuration-unknown-unit` and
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
9. *Hard ranges* (section 19.3): `criterionMw` not below 0;
   `criterionMvar` of either sign; the two not both 0; `voltageKv` above
   0. A value outside its range raises `value-out-of-range`, an Error on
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
    the engineer, margin of Table 1 included", and every one that uses an
    entered voltage reads "V as entered by the engineer". An option
    evaluated from an entered criterion is labelled "criterion entered by
    the engineer (formula of Option 1a)", not "Option 1a"
    (`OptionResult.enteredCriterion`, section 9.4).

*Kind `notSubject`.* The engineer states that the element is not subject to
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
(rule 4 of section 16.1), shown as "Evaluated by the engineer" with the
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

*What the user sees.* In the element dialog one section "Engineer's
determination" with the three kinds. For a calculation: the application,
the option (the list is limited to the family, from
`catalog().families`), the units, the criterion ("MW and Mvar including
the 115 %, 130 % or 150 % of the row"), the voltage, and reason,
reference, by and date. In the results the status reads "Compliant
(override)", "Non-compliant (override)", "Not applicable (engineer's
statement)" or "Evaluated by the engineer", and "Excluded (override)" or
"Not applicable (override)" where the element has that status only with
its override (section 17.2, rule 2); the detail shows two columns,
"determined by the tool" and "set by the engineer", and the reason. The
report prints the same (section 21.1). The interface copies an override to
other selected elements (the two ends of a line, the elements of one
relay); the data stay per element.

## 17. Result contract

### 17.1 Structure

| Part of `Evaluation` | Content |
| --- | --- |
| `engineVersion`, `standard`, `schemaVersion`, `inputFingerprint` | What was evaluated, by which engine. |
| `projectInfo`, `study` | Echo of the identification and of the study settings as entered. A compliance choice that is not entered is `null` there; the option in effect is in its entry of `basis`. |
| `configurations` | Whether configurations were entered or enumerated, the bound, the entered configurations resolved. |
| `summary` | Counts of the elements (section 17.2). |
| `devices` | One entry per relay and trip unit (section 17.2). |
| `elements` | One `ElementResult` per protective element, disabled ones included. |
| `nodes` | Roll-up per diagram node (section 17.2). |
| `basis` | The basis record: one `BasisEntry` for everything that was chosen or assumed for a result (section 22). |
| `orphanNotes` | Notes of the engineer whose entry is no longer in effect (section 22.4). |
| `diagnostics` | Diagnostics that concern no element (section 17.3). |

An `ElementResult` holds:

| Part | Content |
| --- | --- |
| Identification | Device and element ids and labels, `enabled`, the element type (`function`), `direction`, the setting group. |
| `status`, `statusCode`, `statusReason` | Section 16. With an override that needs a reason they are those of the run with the override (section 16.1, note 1). |
| `extendsTable1` | True when the status is a verdict and `basis` names at least one entry with `extendsTable1` (section 22.1). The mark "extends Table 1" is shown beside the status. |
| `notSupported` | The "not supported" reasons of the element, each as a `NotSupportedReason` with `code`, `text`, `wayForward`, `related` and `lifted` (section 16.3). Empty for an arrangement within the scope. |
| `overrideResult` | Present for an override that needs a reason: what the engineer set, beside what the tool determines without it (`OverrideResult` with `fields` and `withoutOverride`, section 16.4). |
| `derivation` | Every current input with its CTs, its installed and programmed ratio and whether it is the reference input; the voltage input; cut, split, behind and grid nodes; the relay location node; class and generation type; the units of the generator zone (`zoneUnitIds`) and the row of the table of section 6 that decided (`applicationRule`); the place a simulation result must have; nominal voltage and its source; path to the grid; transformers with ratio, tap basis and impedance used. |
| `application` | The application in effect (section 16.4). Whether the engineer selected it is read from `overrideResult.fields`. |
| `generation` | The generation behind (section 5.6). |
| `uats` | Class `uat`: each unit auxiliary transformer with its rating, its measurement, the associated units, their Real Power basis and whether the measurement is usable (section 9.4). |
| `configurations` | The configurations evaluated. |
| `inputs` | Every value used, with field path and provenance. |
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
criterion was entered by the engineer (section 9.4); one
`ConfigurationOutcome` per configuration (for a calculated voltage with
the flow through the GSU transformer; for a 51V-R with the restraint
outcome of that configuration); for the governing configuration the
structured voltage basis (kind, per-unit value, nominal voltage and its
source node, ratio product and transformers, method, iterations,
simulation reference), the load, the calculation steps and the limit; the
compared setting, `pass`, margin; the 51V-R outcome; the characteristic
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
   engineer that apply to it: those that name it and those that hold for
   the whole study (section 22, rule 8).
2. `VoltageBasis.kind` says where the voltage of an option comes from:
   `turnsRatio`, `calculatedTwoWinding`, `calculatedThreeWinding`,
   `simulated`, `uatWindingNominal`, `lineNominal`, `notUsed`, and
   `enteredByEngineer` for a voltage taken from
   `elementOverride.voltageKv`. An entered voltage has no per-unit value,
   no ratio product and no method. `VoltageBasis.method` is
   `exactClosedForm` or `threeWindingStar` (sections 8.5 and 8.6).
3. A step that uses a value of the override says so in its text (section
   16.4, rule 10).

The user interface and the report present these data. They do not derive,
recalculate, re-round or re-word them.

### 17.2 Counting and roll-ups

Section 1.1, principle 6: the count of compliant elements holds only the
verdicts the tool determined itself. What rests on the engineer's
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
   override changed: the engineer replaced part of the determination, and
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
   `component`), for a power connection that is not drawn the port that
   needs it (`port`), what is expected there, the options that need it and
   whether it is required for a verdict. `expects` is text for a person and
   is never parsed. Missing inputs are not repeated as diagnostics. Where
   an override must supply a value, the missing input is at the field of
   the override (`elementOverride.unitsBehind`, `elementOverride.load`,
   `elementOverride.voltageKv`, sections 9.4 and 16.4); an empty required
   field of an override is a missing input at that field
   (`elementOverride.reason`, `.reference`, `.by`, `.date`).
2. A diagnostic is listed in the `ElementResult` of every element it
   concerns (section 18), once in each. A diagnostic that concerns no
   element is listed once in `Evaluation.diagnostics`. It is never in
   both places. `at` is the input it is about; `related` lists the other
   inputs involved. With an override that needs a reason, the diagnostics
   of an element are those of the run with the override (section 16.4);
   the Errors of the derivation that a self-contained override sets aside
   stay among them.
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
and `.determined`, `BasisEntry.state`). `text` is produced by the engine
with these rules: decimal point, no thousands separator, a space between
number and unit, rounding half away from zero.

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

Pass and fail are decided on the raw values. When a setting and its limit
would print the same text although their values differ, both are printed
with more decimals, one at a time up to nine, until the texts differ.

The numbers of an `Evaluation` that are not a `Quantity` are these and no
others:

1. Whole numbers, printed as they are: the counts of `Summary` and
   `NodeResult`, `DeviceResult.byOverride`, `Derivation.applicationRule`,
   `AsyncUnitSummary.unitCount`, `VoltageBasis.iterations`,
   `ConfigurationBasis.maxEnumeratedUnits`, `schemaVersion`,
   `OptionResult.precisionRank`, `ExclusionResult.number`.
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
`secondaryPerPrimary` converts to relay ohms. Shapes are typed
(`characteristic`, `operatingRegion`, `blinder`, `loadEncroachment`, `limit`,
`mtaLine`, `loadRay`) and carry the option they belong to. Sampling: circles
and arcs at 5 degree steps (73 points for a full circle), straight lines by
their end points, the `limit` of an option as an arc of radius `|Z_lim|`
from -30 to +120 degrees. Lines without an end (blinders, load-encroachment
boundaries, load rays) are clipped at three times the largest of the limit
magnitudes and the forward reach and marked `openEnded`. `loadPoints` holds
`Z_lim` of every option and configuration with whether the element operates
there.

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

| Series | Drawn with |
| --- | --- |
| `nominal` | the pickup and time as set |
| `lowerTolerance` | lowest pickup and fastest time (section 14.2); when a tolerance is entered |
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
   | section 7, item 4 | `configuration-unknown-unit` | every element with generation behind |
   | section 7, item 4 | `no-configuration-with-unit-behind` | the element |

2. An Error on a value that only some options use (a transformer impedance,
   a tap, a capability curve, a value of a generating unit; of the element
   itself a tolerance, a time curve, a simulation result) makes those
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
| The derivation (rule 1b) | `generating-unit-not-connected`, `no-grid-node`, `no-path-to-transmission`, `no-gsu-on-path`, `two-gsu-in-series`, `transformer-role-missing`, `transformer-winding-order`, `configuration-unknown-unit`, `no-configuration-with-unit-behind` | The elements of the table above are `Incomplete`, `model-error` (rule 6 of section 16.1), unless a self-contained override sets the Error aside. |
| A value that only some options use (rule 2) | `elected-below-reported`, `associated-unit-invalid`, `tap-winding-invalid`, `capability-curve-invalid`, `voltage-solution-not-converged` | The options that read the value are `invalidInputs` or `notAvailable`. |
| By the place of the input named in `at` | `duplicate-id`, `value-out-of-range`, `edge-dangling`, `edge-kind-mismatch`, `signal-wiring-invalid` | The first of rules 1(a), 2 and 3 that fits the place. A value of an override is on the element's own record. |
| Warnings and Infos | every other code of the table below | None on a status. |

| Code | Severity | Raised when |
| --- | --- | --- |
| **Evaluation as a whole** | | |
| `engine-not-implemented` | Info | The calculation engine is not implemented in this build; no element is evaluated. |
| **Identity and values** | | |
| `duplicate-id` | Error | Two nodes, two edges, two operating configurations, two inputs of one relay, two protective elements or two assumptions of the engineer of the project have the same id, or two notes of the engineer are written for the same entry of the basis record. |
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
| `summed-ct-ratio-mismatch` | Error | CTs wired to one current input differ in ratio or connection, or the CTs of the inputs summed by one element differ in connection. |
| `summed-cts-different-voltage-level` | Error | The CTs of the inputs summed by one element lie in different voltage levels (a transformer lies between them); their sum is not the current of any Element. |
| `ct-vt-different-voltage-level` | Error | A transformer lies between the VT and the CTs of an element that uses voltage. |
| `vt-on-other-bus` | Info | The VT of an element is at the same voltage level as its CTs but separated from them by a breaker or a line. |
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
| `voltage-level-inconsistent` | Warning | The nominal voltage of a bus differs by more than 10 % from the rated voltage of a transformer winding or generating unit connected to it. |
| `nominal-voltage-conflict` | Warning | Two sources of nominal voltage at one electrical node differ; the order of precedence decides. |
| `open-device-bounds-element` | Warning | A breaker drawn open that is not a device of the element's own cut has one terminal in the part behind the element and the other outside it; the state with that device closed is not evaluated. |
| `aggregate-exceeds-device-rating` | Warning | The current of the generation behind a trip unit, without margin, exceeds its sensor rating. |
| `reactive-device-not-in-synchronous-criterion` | Info | Reactive devices are behind an element with synchronous generation only and are left out of the criterion, under the option exclude of the compliance choice for reactive devices with synchronous generation; the devices are named. |
| **Operating configurations** | | |
| `configuration-unknown-unit` | Error | An operating configuration names a node that is not a generating unit. |
| `configuration-empty` | Warning | An operating configuration has no unit in service; it is ignored. |
| `no-configuration-with-unit-behind` | Error | No entered operating configuration has a generating unit behind the element in service. |
| `unit-never-in-service` | Warning | A generating unit is in service in none of the entered operating configurations; raised on every element that has the unit behind it. |
| `aggregate-configuration-not-evaluated` | Warning | Operating configurations are entered and none of those evaluated for the element has every generating unit behind it in service; the units left out are named. |
| **Element set-up** | | |
| `direction-invalid-for-location` | Error | An element directed toward the auxiliary load is not at a unit auxiliary transformer. |
| `overcurrent-kind-contradicts-curve` | Error | An overcurrent element of kind 50 (instantaneous or definite-time) has an inverse-time curve, or one of kind 51 (inverse-time) has a definite-time curve; kind and curve state the same fact and must agree. |
| `distance-orientation-not-stated` | Info | A distance element has no stated direction; its characteristic is tested as entered and turned by 180 degrees, and the larger reach along the load ray decides. |
| `override-invalid` | Error | The override of the element cannot be applied: a field is entered that does not belong to its kind, no field of a calculation is entered, the option is not an option of the family of the element and of the application in effect, entered fields exclude each other or lack the option or the application they need, a named unit is not a generating unit or does not fit the application, or an own evaluation is recorded where the status the tool determines is neither incomplete nor not supported. |
| `override-less-restrictive` | Warning | A value entered in an override gives a less restrictive limit than the value the tool determines for the same option: a smaller criterion, for a distance element a criterion at a smaller angle, a higher voltage, or generating units that are only a part of those behind the element. |
| `statement-on-only-path` | Warning | The engineer states that the element is on a Transmission line not used exclusively to export energy, and without that statement the element is the only connection of generating units to the Transmission system; the units are named. |
| `supervised-element-invalid` | Error | An Exclusion 3 claim names a supervised element that does not exist, is the claiming element itself, is not a distance element or is not fed from the same current transformers as the claiming element. |
| `exclusion-8-not-claimable` | Error | Exclusion 8 is claimed on an element; it is stated on the trip unit as non-adjustable. |
| `exclusion-not-applicable-to-element` | Error | The claimed exclusion cannot apply to this type of element or location. |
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
| `simulation-not-usable` | Warning | A simulation result is entered but cannot be used: its location is not the place of the relay, the case is not described, the initial MW is below the Real Power basis, or it names a configuration that is unknown or that is not evaluated for the element under its own id. |
| `measurement-not-usable` | Warning | A unit auxiliary transformer measurement is entered but was taken below the Real Power basis of the associated units. |
| `typical-xr-out-of-range` | Warning | The MVA used to read the typical X/R curve is outside 2.5 to 500 MVA; the end value is held. |
| `voltage-solution-infeasible` | Warning | The calculated-voltage equations have no solution for the load of the option; the option is not available. |
| `parallel-flow-not-determined` | Warning | Several GSU transformers with equal in-service ratios serve the generator bus of the element; the options with a calculated voltage are not evaluated, because the tool does not divide the flow between the transformers, and the other options are. |
| `voltage-solution-not-converged` | Error | The three-winding voltage iteration did not converge within 200 iterations. |
| **Basis record** | | |
| `basis-note-stale` | Warning | A note of the engineer on an entry of the basis record was written for another state of that entry, or its entry is no longer in effect; the note is kept and is printed with what it was written for, never as current. |
| `user-assumption-incomplete` | Warning | An assumption of the engineer has no statement, no author or no date; it is printed as incomplete. |

Messages of `load_project` (section 20) are not diagnostics: `unknown-field`,
`migration-note` and `display-value-reset` are returned with the loaded
project. A "not supported" reason (section 16.3) is no diagnostic either:
it has its own closed set of codes and its own list in the result.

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
   by its position, because the engineer adds and removes their entries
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
   names the field the engineer has to enter.

### 19.2 Targets

| `target` | Path is relative to | Ids set | Examples of `path` |
| --- | --- | --- | --- |
| `project` | the `Project` | none | `operatingConfigurations`, `operatingConfigurations[1].inService[0]`, `study.restraintEvaluation`, `study.capabilitySum`, `study.reactiveWithSynchronous`, `study.parallelExportPaths`, `info.capabilityReference`, `assumptions[ua-1].statement`, `basisNotes[choice:capability-sum]` |
| `node` | the `Node` with id `nodeId` | `nodeId` | `component.nominalKv`, `component.role`, `component.impedance.entry.resistance`, `component.inputs[1].config.ctPrimaryA`, `component.tripUnit.sensorA`, `component.fieldForcing.maxMvar`, `component.associatedUnits`, `component.associatedUnits[0]`, `component.basis.source` |
| `element` | the `ProtectionElement` with id `elementId` | `elementId`, and `nodeId` of its relay or breaker | `function.reach`, `function.curve.timeDial`, `currentInputs`, `currentInputs[1]`, `pickupTolerance`, `exclusion.evidenceReference`, `simulations[0].initialMw`, `elementOverride.option`, `elementOverride.unitsBehind`, `elementOverride.load.criterionMvar`, `elementOverride.voltageKv`, `elementOverride.reason` |
| `edge` | the `Edge` with id `edgeId` | `edgeId` | empty, `to` |

Protective elements are stored in `component.elements` of a relay and in
`component.tripUnit.elements` of a breaker; element ids are unique in the
project.

Paths of the engineer's selections and determinations:

| Stored in | Paths | Used by |
| --- | --- | --- |
| `Project.study` | `study.restraintEvaluation`, `study.capabilitySum`, `study.reactiveWithSynchronous`, `study.parallelExportPaths` (target `project`) | `ChoiceInfo.field` of the catalogue (section 22.2); `choice-changes-outcome` is raised at the field of its choice (section 10.3). |
| `ProtectionElement.elementOverride` | `elementOverride.kind`, `.application`, `.option`, `.unitsBehind`, `.unitsBehind[n]`, `.load`, `.load.criterionMw`, `.load.criterionMvar`, `.voltageKv`, `.statementType`, `.reason`, `.reference`, `.by`, `.date` (target `element`) | `override-invalid` at the field that is not admissible (at `elementOverride.kind` for an own evaluation that is not admissible and for a calculation without a field); `override-less-restrictive` and `statement-on-only-path` (section 16.4); the missing inputs of sections 9.4 and 16.4. |
| `Project.assumptions` | `assumptions[<id>]`, `assumptions[<id>].statement`, `.by`, `.date` (target `project`) | `user-assumption-incomplete`, at the first empty required field (section 22.4). |
| `Project.basisNotes` | `basisNotes[<entry>]` (target `project`) | `basis-note-stale` (section 22.4). |

Missing connections and components:

| Missing | `at` |
| --- | --- |
| a CT or VT on a relay input | target `node` (the relay), path `component.inputs[n]` |
| a connection of a power port | target `node`, empty path; `MissingInput.port` holds the port (`expects` names it for the reader) |
| a component (a grid symbol, a bus with a nominal voltage at the GSU) | target `node` of the component next to which it is expected, empty path; target `project`, path `nodes`, when there is none |

`LoadWarning.path` (section 20) is different: it is a path from the root of
the file as read, with list positions (`nodes[3].component.impedance`),
because it describes the file and not the project in memory.

### 19.3 Field rules

`catalog().fields` holds one `FieldSpec` per numeric input field of a node
or of a protective element (the test `every_numeric_input_has_a_field_spec`
finds the fields by exploring the model types and fails for a field without
a rule; the position of a symbol on the drawing is not an input): scope
(`node` or `element`), kind (`component.type` of the node, or
`function.type` of the element; empty for every element type), path, label,
unit, hard range with inclusive or exclusive bounds, usual range, and a list
of the only allowed values where there is one.

1. A value outside the hard range, or not in the allowed list, raises
   `value-out-of-range` (Error). The value is treated as not usable: the
   options that need it are `invalidInputs`. Where the value is a setting
   of the element that every one of its options reads, or a value of its
   override, the Error is on the element's own record and the element is
   `Incomplete` (section 18, scope rule 1).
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
   element of shape `mho`, `lens` or `quadrilateral` (section 12.1). The
   test `defaults_cannot_produce_a_pass` holds the list.
4. Rules between fields, raised as `value-out-of-range` at the first field
   named:

| Rule | At |
| --- | --- |
| `ltc.minKv` not greater than `ltc.maxKv` | `component.ltc.minKv` |
| restraint characteristic: voltages do not decrease from point to point (two points at one voltage are a step), multiples do not decrease | `function.restraint.points` |
| custom curve: at least one point; multiples greater than 1 and strictly increasing, times positive and not increasing; the same for `pointsLower`. A first multiple above 1.1 is allowed and raises `custom-curve-starts-above-pickup` (section 14.1) | `function.curve.points`, `function.curve.pointsLower` |
| polygon: at least three points, no edge crossing another | `function.polygon` |
| distance `offset`: not negative for a `quadrilateral` and for a `mho` or `lens` with `offsetForm = forwardReachAndReverseOffset`; signed with `offsetForm = diameterAndOffset` (section 12.1) | `function.offset` |
| pickup band: `noTripMultiple` not greater than `mustTripMultiple` | `pickupTolerance.noTripMultiple` |
| `resistiveReach` load encroachment and blinders: reach greater than 0 | covered by the field ranges |
| capability curve: no multiple below 1.0 (section 14.3) | covered by the field range; the curve is then also `capability-curve-invalid` |
| `deltaCtConversion`: `factor` greater than 0, `angleDeg` from -180 to 180 | covered by the field ranges |
| entered criterion of an override: `criterionMw` and `criterionMvar` not both 0 (a criterion of 0 MVA gives no limit) | `elementOverride.load.criterionMw` |

5. Rules between components have their own codes (`elected-below-reported`,
   `capability-curve-invalid`, `tap-winding-invalid`,
   `summed-ct-ratio-mismatch`, `relay-input-unknown`,
   `associated-unit-invalid`, and the others of section 18).
6. The numeric fields of an override (section 16.4, rule 9) have these
   rules, scope `element`, for every element type:

| Path | Unit | Hard range | Usual range |
| --- | --- | --- | --- |
| `elementOverride.load.criterionMw` | MW | not below 0 | none |
| `elementOverride.load.criterionMvar` | Mvar | none: either sign | none |
| `elementOverride.voltageKv` | kV | above 0 | none |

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

The user interface may use the same table to mark a field while it is
edited; the engine is the authority.

## 20. File format and migration

### 20.1 Format

1. A project file is one JSON object, UTF-8, the serialisation of `Project`.
   Keys are camelCase. Tagged objects carry their variant in `type`.
2. Every key is always written, with `null` for a value that is not entered.
   "Not entered" (`null`) and zero are different values everywhere. The
   four compliance choices of `study` and `elementOverride` of a
   protective element are `null` until the engineer enters them; the lists
   `assumptions` and `basisNotes` of the project are empty until then.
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
   state exists in which a selection of the engineer is replaced by a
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
   wherever version 2 has no default or a different one.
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
   evaluated until the engineer records the statement again.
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
   `timeTolerance` of an element, `operatingConfigurations`, `assumptions`
   and `basisNotes` of the project, `study.capabilitySum`, and every other
   key that is not in the format of version 1. Version 1 ignored such a
   key, so the file never meant it. The step removes it before the rows
   run and reports it as `unknown-field` with its version 1 path. No
   element leaves the study, and none gains Option 5b, by a key that
   version 1 did not read. [Tool] The keys of version 1 are a fixed table
   in the step, taken from the model of version 1; it does not change
   when version 2 gains a key.

| Version 1 | Version 2 |
| --- | --- |
| `study.voltageIteration` (`converged`, `standardOnePercent`) | not carried over: the closed form of section 8.5 is the only method. For `standardOnePercent` a note at `study`: the closed form is used (0.999615 against 0.999610 per unit on the standard's Option 1b example). Any other value: a note at `study` that quotes it (item 5) |
| `study.restraintEvaluation` absent | `atCalculatedVoltage` (what version 1 did), so an existing study is not changed silently. The value is then entered in the file, and the basis record shows the choice as selected (section 22.2); the default of version 2 for a new study is `atFullVoltage` |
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
| 51V-R `minimumMultiplier = m` | restraint points (0, m), (m, m), (1, 1). Key absent: `m = 0.25`, the version 1 default. Key present and empty: restraint not entered (note) |
| time curve without `family` | `ieeeVeryInverse`, the version 1 default (the version 2 default is `definiteTime`) |
| inverse-time curve with `definiteTimeS` other than 0 (version 1: a delay added to the curve) | the value is not used (note: the curve is read without the added delay, which is the faster reading) |
| `transformer2W` without `role` | `gsu` (what version 1 assumed) |
| `transformer2W` `baseMva`, `zPercent`, `xOverR` | `impedance`: `zAndXOverR` when X/R was entered; otherwise `zOnly` with no resistance choice (note: the choice of D3 must be made) |
| `transformer2W` `tap`, de-energised | `detc = fitted` with its in-service voltage. Without an in-service voltage: `detc` not stated (note: version 1 used the rated voltage) |
| `transformer2W` `tap`, on-load | `ltc`; `detc` not stated (note: version 1 had one tap changer per transformer, so whether a de-energised one is fitted as well was never stated) |
| `transformer3W` `w1Kv`, `w2Kv`, `w3Kv`, `maxMva` | windings `w1`, `w2`, `w3` with rated voltage and that rating; role as above; `detc` not stated (note: version 1 had no tap data and used the rated voltages) |
| `uatMeasurement` | unchanged (note: Option 13b now needs `associatedUnits` and the date) |
| `asyncResource` capability curve (list of points) | `capabilityCurve` with interpolation `step` and an empty reference (note); an empty or absent list becomes "not entered" (note: version 1 read it as a flat 1.0 per unit) |
| `asyncResource` `electedMw`, `electedMvar` | `reportedMva = sqrt(MW^2 + Mvar^2)`. With one of the two only, or a value that is not a number: `reportedMva` not entered (note; a value that is not a number is quoted) |
| trip unit without `plugA` | left empty (note: version 1 used the sensor rating) |
| `ct` without `secondaryA` | 5 A (what version 1 assumed) |
| `ct` without `connection` | `wye`, the version 1 default (version 2 has no default) |
| `asyncResource` without `unitCount` | 1, the version 1 default (version 2 has no default) |
| 51V-R, 51V-C without `voltageUnit` | `secondaryVoltsLineToLine`, the version 1 default (version 2 has no default) |
| relay `programmed` without `nominalVoltageBasis` | `lineToLine` on every voltage input, the version 1 default (version 2 has no default) |
| distance of shape mho, lens or quadrilateral without `reverseOffset` (version 1 read it as 0) | `offset` not entered (note: enter the offset of the relay, 0 for a characteristic through the origin) |
| `line` with `exportOnly = false` | not carried over; note at the line: the statement that the line is not used exclusively to export energy is now made on each relay (section 4.3); and note on every element with CTs on a terminal of the line: the element is evaluated until "not subject to PRC-025" is recorded on it. An element has CTs on a terminal of the line when one of its CTs, or for a trip unit its breaker, has a terminal in the electrical node (section 3.1) of port `a` or `b` of the line. A value of `exportOnly` that is neither `true` nor `false`: a note at the line that quotes it (item 5); the relays on the line are evaluated |
| `vt` without `ratioSecondary` | 1 |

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
an exclusion check by a value that was assumed.

Fixtures: `crates/engine/tests/fixtures/project-v1.json` and one file per
case in `crates/engine/tests/fixtures/v1/`; the test
`every_v1_case_is_tested` holds their list. A file stays as it is once it
is there; what the files are expected to load as follows the items and the
table above.

## 21. Report interface

The report is produced by `crates/report` from the project and its
evaluation. The crate is not part of the engine; its interface is fixed here
because it is the second consumer of the result contract.

### 21.1 Functions and data

The interface is declared in `crates/report/src/lib.rs`:

```
build_report(project: &Project, evaluation: &Evaluation, assets: &ReportAssets) -> Result<ReportModel, ReportError>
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
   `assumptions`, `diagnostics`), a title, the id of its element where it
   has one, and a list of `ReportBlock`: `paragraph`, `fields` (label and
   value), `table` (column titles and rows of text), `steps` (a list of
   `CalcStep`), `rxPlot`, `tccPlot`, `diagram` (the SVG) and `notice` (a
   severity and a text). A block holds texts of the evaluation and plot
   data and nothing else. The preview in the user interface and the PDF are
   two renderings of the same model.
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
   `engineVersionMismatch` (both versions), `invalidAssets` (the reason),
   `notImplemented`, `typeset` and `pdf` (the message of the typesetter).
7. State of this revision: the types and both functions exist with these
   signatures. `build_report` makes the two checks of section 21.2 and then
   returns the `ReportError` `notImplemented`; `render_pdf` returns the
   same. The content below is built with the
   engine.

Content of the report, in the terms of Measure M1 (evidence that the
settings are in accordance with Attachment 1). The sections stand in the
model in the order of this table:

| Part | Kind of its sections | Source |
| --- | --- | --- |
| Identification: entity, facility, document number, revision, signatories, revision history | `identification` | `Evaluation.projectInfo` |
| What was evaluated: standard, engine version, file format version, fingerprint | `basis` | `Evaluation` |
| One-line diagram | `diagram` | `ReportAssets.diagramSvg` |
| Summary: the headline with the counts, then by device and element the status text, the mark "extends Table 1", the governing option and the margin | `summary` | `summary`, `devices`, `elements` |
| Basis of the study: eight groups, one section each (below) | `basis`, `assumptions`, `notSupported` | `Evaluation.basis`, `Evaluation.orphanNotes`, `overrideResult`, `notSupported` |
| Per element: location and application, with the row of section 6 that decided or the application set by the engineer; generation behind; inputs with provenance; settings as entered, at the relay and in primary quantities; every option with every configuration, the governing one marked; calculation steps; limit, setting, margin; plots; the override beside what the tool determined without it; the basis entries that apply | `element` | `ElementResult` |
| Exclusions: text of the exclusion, justification, evidence, and "claimed, not verified by the tool" where the engine could not check it | `exclusions` | `exclusion` |
| Diagnostics and missing inputs | `diagnostics` | `diagnostics`, `missing` |

*Basis of the study.* The part prints the basis record (section 22.5) in
eight groups, each a section of its own with the group as its title, in
this order:

| # | Group | Kind | Content |
| --- | --- | --- | --- |
| 1 | Compliance choices | `basis` | For each choice in the record: the question, the option in effect with its statement, "default of the software" or "selected by the engineer", the origin, the engineer's wording. |
| 2 | Operating configurations | `basis` | The entered configurations with their basis texts and the sentence "only the entered configurations were evaluated"; or the rule of section 7 for none entered. |
| 3 | Assumptions of the software that were applied | `assumptions` | The entries that extend Table 1 first, each marked "extends Table 1"; then the others. Each with statement, the state where it has one, origin, reference, effect, the elements it applies to and the engineer's wording. |
| 4 | Selections made through inputs | `basis` | Each with its statement, every node or element with the entered value and its reference or basis text, and the engineer's wording. The stated source of an installed ratio that differs from the programmed ratio is among them, also in the state `unverified` (section 16.1, note 11). |
| 5 | Assumptions of the engineer | `assumptions` | Each with title, statement, what it applies to, reference, author and date; an incomplete one is printed as incomplete. |
| 6 | Determinations per element | `basis` | The elected option; the override with its kind, its reason, reference, author and date, and what the tool determined without it (`overrideResult.withoutOverride`); the exclusion claim. |
| 7 | Elements not supported | `notSupported` | Each reason with its message and the equipment concerned, and how it was resolved: lifted by an override, answered by an own evaluation, or open (section 16.3). |
| 8 | Stale and orphan notes | `basis` | Notes written for another state of their entry and notes whose entry is no longer in effect: the note, what it was written for and, where the entry is still in the record, its present state. |

1. A group without an entry is printed with the sentence "None." and is
   never left out: the reader sees that nothing was chosen, not that
   something was not printed.
2. The statement of the software in an entry is always printed. A note of
   the engineer is printed with it under "Engineer's wording" and never in
   its place; a note that is not current is printed under "Engineer's
   wording, written for: {writtenFor}" (section 22.4).
3. Each element page prints the titles of the basis entries that apply to
   the element (`ElementResult.basis`), and the statement in full of every
   entry that extends Table 1.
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
| `NotApplicable` | kind `notSubject` | "Not applicable (engineer's statement)" |
| `EntityEvaluated` | kind `ownEvaluation` | "Evaluated by the engineer" |
| `Incomplete` | any | "Incomplete" |
| `NotSupported` | any | "Not supported" |
| `Excluded` | absent, or kind `calculation` with the same status without the override | "Excluded" |
| `Excluded` | kind `calculation`, another status without the override (section 17.2, rule 2) | "Excluded (override)" |

1. An element with `extendsTable1` shows the mark "extends Table 1" beside
   its status text, in the summary and on its page.
2. Beside "Not applicable (engineer's statement)", "Not applicable
   (override)", "Excluded (override)" and "Evaluated by the engineer" the
   status that the tool determines without the override is shown
   (`overrideResult.withoutOverride`): "determined by the tool:
   Compliant, Option 1a, margin +12.4 %" or "determined by the tool: Not
   supported".
3. An element with an `overrideResult` shows two columns, "determined by
   the tool" and "set by the engineer", one row for each entry of
   `overrideResult.fields` with the entered value, the tool's value and
   the ratio, and below them the reason, the reference, the author and the
   date.
4. The roll-up of a relay or trip unit is the text of its worst status,
   without a part in brackets, and, when `DeviceResult.byOverride` is not
   0, the number: "Compliant, 2 by override". The roll-up of the study
   reads the same way (section 17.2).
5. The headline of the summary gives the counts of `Summary` one by one,
   in this order, a count of 0 left out except the first: "n compliant, m
   compliant by the engineer's override, n non-compliant, m non-compliant
   by the engineer's override, n incomplete, n not supported, n evaluated
   by the engineer, n excluded, n not applicable (m by the engineer's
   statement)", followed, when `extendedBeyondTable1` is not 0, by "n of
   the verdicts extend Table 1". A result by override, a statement or an
   own evaluation is never added to "compliant".

### 21.2 Fingerprint

`study_fingerprint(project)` is the SHA-256 digest, in lower-case
hexadecimal, of the project written as JSON with object keys sorted, no
white space, and the display-only keys removed: `savedBy` and `annotations`
of the project; `x`, `y`, `rotation`, `size` of a node; `waypoints` of an
edge; `style` of a bus.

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

Included is also everything the engineer chose or determined: the
compliance choices in `study`, the operating configurations,
`elementOverride` and the exclusion claim of every element, and the lists
`assumptions` and `basisNotes` of the project. A report is therefore tied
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

## 22. The basis record

Owner decision D8 and section 1.1, principle 7. The basis record is the
list of everything that was chosen or assumed for a result, by the software
or by the engineer. It is returned with every evaluation and printed in the
report. It changes no number: a number is changed by an input, a choice or
an override. The record shows on which of them, and on which assumptions of
the software, each result rests.

*What the study stores.* The four compliance choices in `study` (section
22.2), the operating configurations (section 7), the override and the
exclusion claim of each element (sections 16.4 and 15), the inputs
themselves, and two lists of the project: `assumptions`, the assumptions of
the engineer, and `basisNotes`, the notes of the engineer on entries the
software made (section 22.4). All of it is part of the file and of the
study fingerprint (section 21.2), so a report is tied to the basis it
prints.

*What the engine returns.* `Evaluation.basis` is the record, a list of
`BasisEntry`. `ElementResult.basis`, `OptionResult.basis` and
`CalcStep.basis` are lists of keys of that list (section 17.1).
`Evaluation.orphanNotes` holds the notes of the engineer whose entry is not
in the record (section 22.4). Every entry carries its full text, so an
evaluation is self-contained and the report prints the text that was in
force when it was calculated.

| Field of `BasisEntry` | Content |
| --- | --- |
| `key` | Unique in the record. Its form is given by the kind (table below). |
| `kind` | `choice`, `softwareAssumption`, `inputSelection`, `operatingConfigurations`, `electedOption`, `elementOverride`, `exclusion` or `userAssumption` (`BasisKind`). |
| `source` | `softwareDefault` or `userSelected` (`BasisSource`). Shown as "default of the software" and "selected by the engineer". |
| `origin` | `standardText`, `standardWorkedExample`, `engineeringJudgement` or `userChoice` (`BasisOrigin`). An entry of the catalogue, a register entry or an option of a choice, has one of the first three (`AssumptionOrigin`); `userChoice` is the origin of what the engineer selected or entered. Shown as "text of the standard", "worked example", "engineering judgement" and "choice of the engineer". |
| `extendsTable1` | True when, by the entry, the element is evaluated although no row of Table 1 is written for its relay type at its location or for its arrangement (section 22.1, rule 5). |
| `title` | Short name. |
| `statement` | What is in effect, as a sentence. For an entry the software made it is the software's own text, which the engineer cannot change; it is always printed. |
| `state` | What is in effect, in a fixed short form written by the engine: the option of a choice, the entered values, the devices drawn open. Numbers in it follow section 17.4. A note of the engineer is held against it (section 22.4). |
| `reference` | The passage of the standard, the section of this document, or the reference the engineer entered. |
| `effect` | `conservative`, `neutral` or `lessConservative` (`AssumptionEffect`) for a register entry and for a choice; `null` for every other kind. |
| `howToChange` | Text for the reader: the input, the choice or the override that changes what is in effect, or "fixed". For a register entry it is the text of the register. For every other kind it names the field that holds the selection: the field of the choice (`ChoiceInfo.field`), `operatingConfigurations`, the fields of the input (section 22.3), `elementOverride` or `exclusion` of the element, `assumptions[<id>]`. |
| `by`, `date` | Who and when, where the engineer's record holds them: an override, an elected option, an assumption of the engineer. Empty otherwise. |
| `appliesTo` | The ids of the elements the entry applies to, in file order. Empty: the entry holds for the whole study, or it applies to no element (rule 8). |
| `note` | The note of the engineer on this entry, or `null` (`EngineerNote`: `text`, `writtenFor`, `current`, `by`, `date`; section 22.4). |

Kinds, keys and what each entry holds:

| `kind` | `key` | One entry for | `source` | `origin` | `title`, `statement`, `reference` | `state` |
| --- | --- | --- | --- | --- | --- | --- |
| `choice` | `choice:<id>` | a compliance choice (section 22.2) | `softwareDefault` when the field of the choice is not entered, otherwise `userSelected` | that of the option in effect | The question of the choice; the statement of the option in effect; the passage of the choice. | The id of the option in effect, for example `vectorAtRatedPowerFactor`. |
| `operatingConfigurations` | `configurations` | the study (section 7, item 12) | `userSelected` with configurations entered, otherwise `softwareDefault` | `userChoice` with configurations entered, otherwise `engineeringJudgement` (D2) | "Operating configurations". Entered: "Only the entered configurations were evaluated."; the reference holds, for each configuration, its name and its `basis` text. None entered: the rule of section 7, item 5, as a sentence. | Entered: one item `<id>=<ids of its units joined by +>` for each configuration, in file order, joined by `; `. None entered: `enumerated`. |
| `softwareAssumption` | `assumption:<id>` | an entry of the register (section 22.1) | `softwareDefault`; one exception (section 22.1, rule 4) | that of the register | Those of the register. | Empty. For `switching-state-as-drawn`: the ids of the breakers drawn open, in file order, joined by `, `. |
| `inputSelection` | `input:<id>` | an input of the closed list (section 22.3) | `userSelected` | `userChoice` | Title and statement of the list; the reference holds the references the engineer entered. | One item for each node or element concerned (section 22.3). |
| `electedOption` | `elected:<elementId>` | an election inside the derived cell (sections 10.3 and 16.4) | `userSelected` | `userChoice` | "Elected option"; the reason, where one is entered; the reference of the override. | The elected option, for example `1b`. |
| `elementOverride` | `override:<elementId>` | an override that needs a reason (section 16.4) | `userSelected` | `userChoice` | "Engineer's determination"; the reason; the reference of the override. | The kind; for `notSubject` the statement type; for `calculation` the entered fields, as `OverrideResult.fields` gives them. |
| `exclusion` | `exclusion:<elementId>` | an exclusion claim, and each element of a trip unit stated non-adjustable (section 15) | `userSelected` | `userChoice` | "Exclusion claimed"; the justification; the evidence reference. For a non-adjustable trip unit: "Trip unit stated non-adjustable (Exclusion 8)". | The exclusion as stored, for example `e3`; `e8` for a non-adjustable trip unit. |
| `userAssumption` | `user:<id>` | an assumption of the engineer (section 22.4) | `userSelected` | `userChoice` | As entered by the engineer. | What it applies to: the names of the elements and nodes named, in the order entered, an id that names nothing as entered; `the whole study` when no id is entered. |

The record is complete. It holds, in this order:

1. *Compliance choices.* Every choice of the catalogue that affected at
   least one evaluated option, or that the engineer selected: once, with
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
6. *Assumptions of the engineer.* Every entry of `Project.assumptions`, in
   file order.

Rules:

7. Entries are formed for enabled elements. A disabled element is not
   evaluated (section 16.1, rule 1); its `basis` is empty and it is in no
   `appliesTo`.
8. `ElementResult.basis` names every entry that applies to the element, in
   the order of the record: every entry whose `appliesTo` holds the
   element, and of the entries that hold for the whole study the entry
   `configurations`, when at least one configuration was evaluated for the
   element, and every assumption of the engineer for the whole study. A
   choice that the engineer selected and that affected no element has an
   empty `appliesTo` and is named by no element; so has an assumption of
   the engineer that names only disabled elements (section 22.4, rule 3).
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

*Wording.* The texts of the catalogue that the engineer and the auditor
read are written for a protection engineer who has not seen the source:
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
   then the engineer's selection of the state studied.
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
   override. Its text is not edited. The engineer adds wording to it by a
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
| `larger-of-nameplate-and-reported-mva` | `generationAndConfigurations` | MVA basis of an asynchronous resource | The MVA basis of an asynchronous resource is the larger of its aggregate nameplate and the capability reported to the Transmission Planner. | `engineeringJudgement` | Attachment 1, Generators (the aggregate maximum complex power capability reported to the Transmission Planner); Table 1, Options 4, 5a, 10 to 12 and 17 to 19 (the maximum aggregate nameplate MVA); design rules, section 4.1, item 3 | `conservative` | false | The reported capability, the unit nameplate rating and the number of units of the asynchronous resource. | with an asynchronous resource among its relevant units (section 7, item 3) | 1 |
| `asynchronous-criterion-at-rated-power-factor` | `generationAndConfigurations` | Real Power and Reactive Power of an asynchronous resource | The criterion of an asynchronous resource is formed at its MVA basis and its rated power factor. The Real Power is the MVA basis times the rated power factor. The Reactive Power is the MVA basis times the sine of the power factor angle, taken as supplied to the system. The rated Reactive Power of the reactive devices behind the element is added to it. | `standardWorkedExample` | Table 1, Options 4 and 5a (at rated power factor); Application Guidelines, example calculations for Options 4 and 5a, pages 75 to 79; design rules, section 4.1, item 3, and section 9.4 | `neutral` | false | The rated power factor of the asynchronous resource. | with an asynchronous resource among the units of the criterion of a calculated option (section 9.4) | 79 |
| `synchronous-condenser-as-static-device` | `generationAndConfigurations` | Synchronous condenser | A synchronous condenser is treated like a static reactive device. It contributes its rated Reactive Power and is no generating unit. The standard does not name it. Table 1 includes any static or dynamic reactive power devices in the rows for asynchronous generation, and the tool takes the condenser as such a device. The Reactive Power criterion of a synchronous generating unit, 150 % of its nameplate MW, is not applied to it. | `engineeringJudgement` | Table 1, Options 4, 5a, 5b, 10 to 12 and 17 to 19 (static or dynamic reactive power devices); design rules, section 4.1, item 6 | `neutral` | false | The rated Reactive Power of the device. A higher value is entered where the machine is to count for more than its rating. | with a reactive device of kind `synchronousCondenser` in its part behind (section 5.4, item 6) | 5 |
| `reactive-devices-in-every-configuration` | `generationAndConfigurations` | Reactive devices in every configuration | A reactive device has no in-service state. Where reactive devices are part of the criterion, every device behind the element enters at its rated Reactive Power in every operating configuration, whichever units are in service. | `engineeringJudgement` | Table 1, Options 4 and 5a (including the Mvar output of any static or dynamic reactive power devices); design rules, section 5.6, and section 7, item 8 | `conservative` | false | The rated Reactive Power of the reactive device, or the drawing. | with a reactive device in its part behind and a calculated option whose criterion includes it (section 5.6) | 77 |
| `loads-not-subtracted` | `generationAndConfigurations` | Plant load is not subtracted | Loads are never subtracted from the generation behind an element. The auxiliary load supplied through a unit auxiliary transformer is not subtracted either. The criterion is formed from the gross capability of the generating units behind the element. | `standardText` | Table 1, Options 7a and 14a (100 % of the aggregate generation gross MW reported to the Transmission Planner); design rules, section 4.1, item 7 (design decision D2) | `neutral` | false | Fixed. A criterion net of load is entered in an override of the element, with its reason (design rules, section 16.4). | with a load or a transformer of role `uat` in its part behind and at least one calculated option | 78 |
| `in-service-units-at-full-criterion` | `generationAndConfigurations` | Units in service at their full criterion | In every operating configuration each unit in service is taken at its full Real Power basis and at its full Reactive Power criterion, all at the same time. | `engineeringJudgement` | Table 1, Options 7a to 9c and 14a to 16b (the aggregate generation); design rules, section 7, item 2 (design decision D2) | `conservative` | false | Fixed. Which units are in service together is changed by the operating configurations. | with a calculated option whose criterion (section 9.4) or calculated voltage (sections 8.5 and 8.6) is formed from the units in service | 2 |
| `most-restrictive-configuration-governs` | `generationAndConfigurations` | The most restrictive configuration governs | Every option is calculated for every operating configuration that is evaluated for the element. The result of the option is that of the configuration with the smallest margin. It is not always the configuration with the most units in service. An option is met only when it is met in every one of these configurations. An option that cannot be calculated in one of them is not available. Where configurations are entered, only these are evaluated: the tool adds none. A warning says when none of them has all units behind the element in service, the generation that Table 1 names. | `engineeringJudgement` | Table 1, Options 7a to 9c and 14a to 16b (the aggregate generation); design rules, section 7, items 7 and 11, and sections 10.1 and 10.2 (design decision D2) | `conservative` | false | The operating configurations of the study. | for which at least one configuration is evaluated (section 7, item 7) | 52, 76 |
| `asynchronous-resources-in-service-together` | `generationAndConfigurations` | Asynchronous resources as one group | Where no operating configuration is entered, the asynchronous resource symbols relevant to an element are taken in service or out of service together, as one group. Every combination of the synchronous units is evaluated with the group in service and out of service. | `engineeringJudgement` | Table 1, Options 4, 5a, 10 to 12 and 17 to 19, which state the asynchronous criteria for the maximum aggregate nameplate MVA; design rules, section 7, item 5 | `neutral` | false | The operating configurations of the study. | whose relevant units hold two or more resource symbols, when no configuration is entered (section 7, item 5) | 3 |
| `nominal-voltage-is-system-nominal` | `voltage` | Nominal voltage | The nominal voltage of Table 1 is the system nominal voltage entered in the drawing. It is never the rated or tap voltage of a transformer winding. For a relay on the generator side of the GSU it is the nominal voltage entered at the high-voltage terminals of the GSU. For a relay on the Elements that connect the GSU to the Transmission system it is the nominal voltage entered at the relay location. Option 13a is the exception: Table 1 writes it for the winding nominal voltage of the unit auxiliary transformer. | `standardWorkedExample` | Table 1, column Bus Voltage; Application Guidelines, example calculations, input values, page 57, and Option 2a, pages 67 and 68; design rules, section 8.1 | `neutral` | false | The nominal voltage entered for the bus, the line or the grid symbol. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | with a calculated option other than Options 13a and 13b | 80 |
| `ratio-chain-through-every-transformer` | `voltage` | Ratio chain | The voltage at a relay on the generator side of the GSU is referred through the in-service ratio of every transformer between the relay and the GSU, the GSU included. The voltage rise across the transformers between the relay and the GSU is neglected, which gives the lower voltage. Table 1 names the GSU turns ratio only. A line or a cable has no impedance in the tool. No voltage drop and no loss is calculated along it. | `engineeringJudgement` | Table 1, column Bus Voltage (the turns ratio of the generator step-up transformer); design rules, sections 4.3, 8.2 and 8.5 | `conservative` | false | The rated voltages and the tap changer data of the transformers. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | whose ratio chain (section 8.2) holds a transformer other than the GSU, or with a `line` on the path from the relay location node to `N_hs` | 18 |
| `ltc-at-lowest-voltage-end` | `voltage` | On-load tap changer | An on-load tap changer on the GSU is taken at the tap that gives the lowest generator bus voltage, as Attachment 1 requires. The tool treats an on-load tap changer on a transformer between the relay and the GSU in the same way: it is taken at the end of its range that gives the lowest voltage at the relay. The standard does not state this for such a transformer. | `standardText` | Attachment 1, Transformers (the tap that results in the lowest generator bus voltage); design rules, section 8.3, item 3 | `conservative` | false | The on-load tap changer data of the transformer. | whose ratio chain holds a transformer with `ltc` entered | 19 |
| `no-ltc-unless-entered` | `voltage` | No on-load tap changer unless entered | A transformer for which no on-load tap changer is entered is taken to have none. Its ratio is formed from the rated voltages, or from the in-service tap voltage of a stated de-energised tap changer. | `engineeringJudgement` | Design rules, section 8.3, items 1, 2 and 5 | `neutral` | false | The on-load tap changer data and the de-energised tap changer data of the transformer. | whose ratio chain holds a transformer without `ltc` | 20 |
| `calculated-voltage-per-unit-convention` | `voltage` | Per-unit convention of the calculated voltage | For a calculated voltage the impedance of the GSU is used as entered, on its own MVA base. The voltage bases are the system nominal voltage on the high side and that voltage times the in-service ratio on the low side. No correction is made for the difference between winding voltage and nominal voltage. | `standardWorkedExample` | Attachment 1, Transformers (the nameplate impedance at the nominal turns ratio); Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65; design rules, section 8.5 (per-unit system) | `neutral` | false | Fixed. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | with an option whose voltage is calculated (`VoltageBasis.kind` is `calculatedTwoWinding` or `calculatedThreeWinding`) | 21 |
| `calculated-voltage-flow-of-the-zone` | `voltage` | Flow for the calculated voltage | The flow through the GSU for a calculated voltage is that of every unit in service whose output leaves the plant through that transformer, whether the unit is behind the element or not. Synchronous units enter at their Real Power basis, with 150 % of their nameplate MW as Reactive Power. Asynchronous resources enter at their MVA basis and rated power factor. The 115 % or 130 % margin is not applied. Reactive devices and loads are not credited. | `engineeringJudgement` | Table 1, Options 1b, 2b, 7b, 8b and 9b (the calculated generator bus voltage; the method of the standard is written for one unit behind one transformer); design rules, section 8.5 (flow; transformers and units of the calculation), and section 7, item 3 (design decision D2) | `neutral` | false | The operating configurations of the study. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | with an option whose voltage is calculated, as in the row above | 22, 58 |
| `closed-form-calculated-voltage` | `voltage` | Closed form of the calculated voltage | The calculated voltage of a two-winding GSU is the exact solution of the voltage equation, in closed form. The iteration of the standard's own example is not used. That iteration starts at 0.95 per unit and stops below 1 % change. On the Option 1b example of the standard the closed form gives 0.999615 per unit and that iteration gives 0.999610 per unit. The standard prints 0.9998 per unit there, from rounded intermediate values. | `engineeringJudgement` | Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65 (the iteration); design rules, section 8.5 (method; design decision D5) | `neutral` | false | Fixed. A hand value is entered as the voltage in the override of the element (design rules, section 16.4). | with an option calculated by the closed form (`VoltageBasis.method` is `exactClosedForm`, section 8.5) | (23) |
| `three-winding-star-equivalent` | `voltage` | Three-winding GSU or collector transformer | A three-winding GSU or collector transformer between the relay and the Transmission system enters the voltages of the element by its in-service ratio. For a calculated voltage it enters by its star equivalent, with the winding toward the Transmission system held at 0.85 per unit. Attachment 1 states that a multiple-winding transformer is "not directly addressed by the criteria in Table 1". | `engineeringJudgement` | Attachment 1, Transformers (generators connected to a multiple-winding transformer); design rules, sections 8.2 and 8.6 (design decision D4) | `neutral` | true | An override of the element with the option and the voltage at the relay location (design rules, section 16.4). | that has a three-winding transformer of role `gsu` or `collector` on the path from its relay location node to the grid (section 8.6, item 7) | 25, (72) |
| `typical-x-over-r-curve` | `voltage` | Typical X/R of a transformer | Where the engineer selects the typical X/R for an impedance entered as Z only, the ratio is read from the medium curve of IEEE C37.010-2016, Figure 30. It is read at the MVA base times a multiplier for the cooling class, by linear interpolation in the logarithm of the MVA. The multiplier is 1.67 for the cooling class ONAN, 1.33 for ONAF below 16 MVA and 1.25 from 16 MVA, and 1.00 for OFAF. Outside 2.5 to 500 MVA the end value is held. The curve is for 60 Hz. It is a digitisation of the published figure, read with an accuracy of about 0.2 in X/R, and is still to be checked against that figure. With a resistance the calculated voltage is higher than with a pure reactance, the method of the standard's example: by 0.2 % on that example. The current limit is then 0.2 % lower and the impedance limit 0.4 % higher. | `engineeringJudgement` | Attachment 1, Transformers (the nameplate impedance); Application Guidelines, example calculations for Options 1b and 7b, page 62 (Eq. 13, the impedance used as a reactance); design rules, section 8.4 (design decision D3) | `lessConservative` | false | The impedance of the transformer: the resistance and the reactance, or the impedance and the X/R ratio, are entered. | with a calculated voltage that uses an impedance entered as `zOnly` with `typicalXOverR` | 24 |
| `simulation-at-real-power-basis` | `voltage` | Simulation result and the Real Power basis | A simulation result is used only when the Real Power before field forcing entered with it is at or above the Real Power basis of the synchronous units in service behind the element. For a synchronous unit that basis is the elected capability where one is entered, otherwise the reported gross capability. The Application Guidelines name the capability reported to the Transmission Planner as the initial condition. A result taken at a lower Real Power is not used, and the option is not calculated. | `engineeringJudgement` | Application Guidelines, Synchronous Generator Simulation Criteria, page 32; design rules, section 8.7 | `conservative` | false | The simulation result and its Real Power before field forcing. | with an option for which a simulation result was compared with the Real Power basis (section 8.7) | 27 |
| `unit-level-simulation-for-one-unit` | `voltage` | Field-forcing result of one unit | A field-forcing result entered on a synchronous unit is used for an element only in a configuration in which that unit is the only synchronous unit in service behind the element. It is used only where no transformer lies between the relay and the unit. Results of several units are never added to one another. | `engineeringJudgement` | Design rules, section 8.7, rule 3 (design decision D7) | `neutral` | false | A simulation result entered on the element. | with an option that takes its simulated values, in at least one configuration, from `fieldForcing` of a unit (section 8.7, rule 3) | (26), 27 |
| `simulation-place-of-the-relay` | `voltage` | Place of a simulation result | A simulated Reactive Power and voltage are used only at the place where they were taken. For Options 14b, 15b and 16b that place is the high side of the GSU when the high-voltage terminal of a GSU is reached from the current transformers of the element without passing through a line. Otherwise it is the remote end of the line. | `engineeringJudgement` | Table 1, Options 14b, 15b and 16b (the simulated line voltage at the relay location); Application Guidelines, example calculations for Option 14b, pages 100 to 103; design rules, section 8.7 (place of the relay) | `neutral` | false | The location stated for the simulation result. A result for the other place is entered as such. | with Option 14b, 15b or 16b calculated from a simulation result | 50 |
| `hybrid-voltage-of-synchronous-option` | `voltage` | Voltage in a hybrid application | In a hybrid application, with synchronous and asynchronous generation combined, the bus voltage of the option for synchronous generation is used in every operating configuration. Attachment 1 requires that voltage where both types are combined. The tool keeps it in a configuration in which only asynchronous units are in service behind the element, where the option for asynchronous generation alone would use 1.0 per unit. | `engineeringJudgement` | Attachment 1, Generators (synchronous and asynchronous generator types combined); design rules, section 9.4 | `conservative` | false | The operating configurations of the study, or an override of the element with the application (design rules, section 16.4). | under a hybrid application, for which a configuration with no synchronous unit of the criterion in service is evaluated | 10 |
| `limit-from-criterion-and-voltage` | `optionsAndCriteria` | How a limit is formed | All quantities are those of a balanced three-phase load. Voltages are line-to-line and powers are three-phase. The current limit is the apparent power of the criterion divided by the product of the square root of 3 and the voltage of the option. The impedance limit is the square of that voltage divided by the apparent power of the criterion, at the angle of the criterion. | `standardWorkedExample` | Application Guidelines, example calculations for Options 1a and 2a, pages 59, 60, 67 and 68; design rules, sections 8 and 9.4 | `neutral` | false | Fixed. | with at least one calculated option other than Options 3, 5b, 6, 13a and 13b | 79 |
| `row-of-nearest-relay-type` | `optionsAndCriteria` | Row written for another relay type | The option is calculated by a row of Table 1 that is not written for the relay type of the element at its location. It is the row of the nearest relay type or location, whose measured quantity is the same. A directional overcurrent element (67) uses Options 2a to 2c, 5a and 5b at a generating unit, and Options 13a and 13b at a UAT. A voltage-restrained overcurrent element (51V-R) uses Options 8a to 8c and 11 at the GSU, Options 13a and 13b at a UAT, and Options 15a, 15b and 18 on the Elements that connect the GSU to the Transmission system. A voltage-controlled overcurrent element (51V-C) at the GSU uses Options 3 and 6, written for the generating unit. A trip unit element on those Elements uses Options 15a, 15b and 18. An instantaneous overcurrent element on those Elements uses Options 15a, 15b and 18 (a 50) or Options 16a, 16b and 19 (a 67), which name it only as the supervisory element of a communication-assisted scheme. | `engineeringJudgement` | Design rules, section 9.2, table of the rows written for another relay type | `neutral` | true | An override of the element with another application or option, or a statement that the element is not subject to the standard (design rules, section 16.4). | whose evaluated cell is a row of the table of the rows written for another relay type (section 9.2), also where the application was selected by an override | (12), 62 |
| `hybrid-sum-away-from-gsu` | `optionsAndCriteria` | Hybrid vector sum away from the GSU | A relay on the generator side of the GSU can have synchronous and asynchronous generation behind it and carry only a part of the generation that enters the GSU. The generation behind such a relay is added by the vector sum. Attachment 1 gives that sum for the GSU and for the Elements that connect it to the Transmission system. | `engineeringJudgement` | Attachment 1, Generators (synchronous and asynchronous generator types combined); design rules, section 6, rule 3, and section 9.4 | `neutral` | true | An override of the element with the application, the generating units or the criterion (design rules, section 16.4). | that row 7 of section 6 decides with `B` smaller than `Z` (section 6, rule 3) | 9 |
| `trip-units-in-overcurrent-column` | `optionsAndCriteria` | Trip unit elements | The long-time, short-time and instantaneous elements of a low-voltage trip unit are evaluated under the rows of the phase overcurrent relays (50 and 51). Attachment 1 states that the relay type column also covers trip unit designations. No row names them. | `engineeringJudgement` | Attachment 1, Table 1 (the second column, with the trip unit designations L, S and I); design rules, section 9.2, note 4 | `neutral` | false | An override of the element with the option (design rules, section 16.4), or the statement that the trip unit is non-adjustable (Exclusion 8). | of a trip unit whose evaluated cell holds at least one option | 14 |
| `uat-limits-summed` | `optionsAndCriteria` | Several UATs behind one set of CTs | Where the current transformers of an element carry several unit auxiliary transformers, the limit of Option 13a is 150 % of the sum of their rated currents. The limit of Option 13b is 150 % of the sum of their measured currents. | `engineeringJudgement` | Table 1, Options 13a and 13b; design rules, section 9.4 | `neutral` | false | An override of the element with Option 13a and the criterion (design rules, section 16.4). | under the application `uat` with two or more UATs of the element (section 9.4) | 16 |
| `uat-measurement-at-real-power-basis` | `optionsAndCriteria` | UAT measurement and the Real Power basis | A measured UAT current is accepted for Option 13b only when it was taken at or above the Real Power basis of the generating units entered as associated with the UAT. For a synchronous unit that basis is the elected capability where one is entered, otherwise the reported gross capability. For an asynchronous resource it is the MVA basis times the rated power factor. | `engineeringJudgement` | Table 1, Option 13b; design rules, section 9.4 | `conservative` | false | The measurement and the associated generating units entered on the unit auxiliary transformer. | with a UAT whose measurement was compared with the Real Power basis of its associated units (section 9.4) | 17 |
| `strict-comparison` | `optionsAndCriteria` | Strict comparison | A setting equal to its limit does not pass. Table 1 says "shall be set less than" for impedance and voltage settings and "greater than" for overcurrent settings. The comparison is made on primary values that are not rounded. The examples of the standard round intermediate values, so a hand calculation can differ in the last digits. Where a setting and its limit would print alike, both are printed with more decimals. | `standardText` | Table 1, column Setting Criteria; design rules, sections 9.4, 10.2 and 17.4 | `neutral` | false | Fixed. | with at least one calculated option | 28 |
| `time-delay-not-credited` | `optionsAndCriteria` | Time delay gives no relief | The comparison of an option is made on the reach, the pickup or the voltage control setting of the element, whatever its time delay. A time dial, a definite time delay or a zone timer changes the outcome of no option other than Option 5b. The operating time decides in three places only: the test of Option 5b and the checks of Exclusions 6 and 7. | `standardText` | Table 1, column Setting Criteria; Application Guidelines, page 30 (field-forcing may last longer than the time delay of the relay); design rules, sections 9.1 and 10.2 | `neutral` | false | Fixed. For a time-delayed overcurrent element that allows an operator 15 minutes or more to respond, Exclusion 7 is claimed. | with at least one calculated option | 81 |
| `verdict-by-any-met-option` | `optionsAndCriteria` | Verdict over the options | Where no option is elected, the element is compliant when its setting meets at least one option that could be calculated, Option 5b included. The met option with the largest margin is reported as governing. Among equal margins it is the more precise one: a "c" option before a "b" option, and a "b" option before the others. Where an option is elected, that option alone decides. An elected option that is not met makes the element non-compliant, also when another option is met. | `engineeringJudgement` | Attachment 1, Introduction (one of the Options of Table 1 is used for each element); design rules, section 10.3 (design decision D1) | `neutral` | false | An option elected for the element (design rules, section 16.4). | whose verdict was formed by section 10.3, with or without an elected option; with an override that needs a reason, in the run whose basis the element lists (section 22, rule 9) | 29, 69 |
| `setting-compared-as-set` | `settingsAndRatios` | Setting compared as set | Under every option except Option 5b the setting is compared with the limit as it is set. The pickup tolerance and the time tolerance of the relay are not applied. No allowance is made for the measuring accuracy of the relay or for the accuracy of the current and voltage transformers. A setting is converted to primary quantities through the installed ratios alone. | `standardWorkedExample` | Table 1, column Setting Criteria; Application Guidelines, example calculations for Options 1a and 2a, pages 59, 60, 67 and 68; design rules, sections 10.2, 11.2 and 14.2 | `neutral` | false | Fixed. The engineer allows for tolerance in the setting itself. | with at least one calculated option other than Option 5b | 82 |
| `ct-rating-multiple-of-programmed-secondary` | `settingsAndRatios` | Multiples of the CT rating | A setting in multiples of the CT rating refers to the rated current of the relay input. Where that is not entered, it refers to the CT secondary current programmed in the relay. | `engineeringJudgement` | Design rules, section 11.1 | `neutral` | false | The input rated current entered for the relay input. | with a setting in the unit `multipleOfCtRating` on an input whose `ratedCurrentA` is not entered | 37 |
| `delta-ct-overcurrent-by-sqrt3` | `settingsAndRatios` | Overcurrent pickup on delta-connected CTs | The pickup of an overcurrent element on delta-connected current transformers is converted to primary amperes with the factor 1 divided by the square root of 3. The result is the balanced line current at which the relay current equals the pickup. | `engineeringJudgement` | Design rules, section 11.2, step 2 | `neutral` | false | The connection entered for the current transformer. | of type 50, 51 or 67 whose installed CTs are delta-connected | 30 |
| `installed-ratios-used` | `settingsAndRatios` | Installed ratios decide | Where the ratio programmed in the relay differs from the installed CT or VT ratio, the setting is converted to primary quantities through the installed ratio, whatever its stated source. The verdict is formed on that value. It does not wait for the installed ratio to be confirmed. | `engineeringJudgement` | Design rules, section 11.3, and section 16.1, note 11 | `neutral` | false | The installed ratio and its stated source on the CT or VT, or the ratio programmed in the relay. | that uses a mismatched ratio (section 11.3, item 4) | (31) |
| `distance-tested-along-load-ray` | `distanceElements` | Test of a distance characteristic | A distance element is tested along the ray at the load angle of the option. It must not operate at any impedance on that ray from the limit outward. For a mho characteristic through the origin this is the formula of the standard's examples. An offset, a lens angle, blinders and load encroachment are part of the characteristic and are tested as entered. No other load level and no other power factor is tested. A warning says when the governing option is met only by such a shape, or by a quadrilateral or polygon characteristic. | `engineeringJudgement` | Application Guidelines, example calculations for Options 1a and 1b, pages 60 and 64 (Eq. 8 and Eq. 23), and page 34 (reshaped characteristics); design rules, sections 12.1, 12.2 and 12.3 | `neutral` | false | Fixed. | of type 21 with at least one calculated option | 32 |
| `distance-orientation-tested` | `distanceElements` | Orientation of a distance element | A distance element directional toward the generating units is tested with its characteristic turned by 180 degrees. It leaves the study only when that characteristic cannot operate for exported load. A distance element without a stated direction is tested as entered and reversed. The larger reach along the load ray decides. | `engineeringJudgement` | Table 1, relay type of Options 1, 4, 7, 10, 14 and 17 (directional toward the Transmission system); Application Guidelines, page 27 (a relay directional toward the generator); design rules, sections 9.1 and 12.1 | `conservative` | false | The direction entered for the element. | of type 21 and class `generatorSide` or `interconnection` whose direction is `towardGeneration` or `nonDirectional` (sections 9.1 and 12.1) | 46 |
| `restraint-multiplier-from-points` | `voltageDependentOvercurrent` | Restraint characteristic of a 51V-R | The multiplier of a voltage-restrained overcurrent element (51V-R) at the voltage of the option is read from the entered points of its restraint characteristic by straight lines. Outside the points the first and the last multiplier are held. At a step the lower multiplier is taken. | `engineeringJudgement` | Design rules, section 13.1, comparison 2 | `conservative` | false | The restraint characteristic entered for the element. | of type 51V-R for which the comparison at the option's voltage was calculated (section 13.1) | 33 |
| `option-5b-test-at-tolerance-limits` | `timeCharacteristicsAndCapability` | Test of Option 5b | Option 5b is tested with the lowest pickup and the fastest operating time of the tolerance band. Table 1 requires the test at the lower tolerance. Applying both terms of the time tolerance together, the percentage and the fixed time, is a rule of the tool, and so is the end of the test at 900 s. Longer times belong to Exclusion 7. The test is made against the capability of the resources in service: at every point of the capability curves and at 900 s. Where a capability curve is read as a step, this covers every time. Where it is read by straight lines on log-log axes, 16 further times are tested in each interval of the curve. The test is then a sampling. | `engineeringJudgement` | Table 1, Option 5b, and Figure A; design rules, sections 14.2 and 14.4 | `conservative` | false | The tolerances and the time curve of the element, and the capability curves of the resources. | with a calculated Option 5b | 34 |
| `capability-in-multiples-of-basis-current` | `timeCharacteristicsAndCapability` | Base of a capability curve | The capability curve of an asynchronous resource is read in multiples of the current of the resource at its MVA basis and at the voltage of Option 5b. A multiple below 1.0 is not accepted, because the resource delivers that current continuously. A curve whose multiples rise with time is not accepted either. A manufacturer curve on another base is converted before it is entered. | `engineeringJudgement` | Table 1, Option 5b, and Figure A; design rules, section 14.3, items 2 and 4 | `conservative` | false | The points of the capability curve of the resource. | with a calculated Option 5b | 34 |
| `custom-curve-not-slower-than-points` | `timeCharacteristicsAndCapability` | Time curve entered by points | A time curve entered by points is never read as slower than its points. Below the first point the time of the first point is held. Above the last point the element is taken to operate without delay. | `engineeringJudgement` | Design rules, section 14.1 (custom curves) | `conservative` | false | The points of the curve. Entered up to the multiple that the test needs, they remove the assumption. | whose test of Option 5b or check of Exclusion 7 read a curve of family `custom` | 40 |
| `manufacturer-curve-constants` | `timeCharacteristicsAndCapability` | Manufacturer curve constants and relay presets | The operating time of a curve of an SEL or GE family is calculated with the constants of the design rules, section 14.1. They are manufacturer data and are to be verified against the instruction manual of the relay. The relay presets of the tool are manufacturer data of the same kind and are not verified either. A preset fills in the setting units, the form of the offset and the restraint characteristic of a relay family. These values are then inputs of the study like any other and are to be checked against the instruction manual. | `engineeringJudgement` | Design rules, section 14.1 (design decision D9) | `neutral` | false | A time curve entered from the instruction manual, by the constants of its equation or by points. | whose test of Option 5b or check of Exclusion 6 or 7 read a curve of a family `selU1` to `selU5`, `geIac...` or `geAnsi...` | 36 |
| `exclusions-claimed-not-verified` | `exclusions` | Exclusions that the tool cannot check | Exclusions 1, 2, 4 and 5 cannot be checked from the drawing and the settings. The tool accepts such a claim when the engineer has entered a justification and an evidence reference. It reports the claim as "claimed, not verified by the tool". The element is then excluded and receives no verdict. Exclusion 8 rests on the statement of the engineer that the trip unit is non-adjustable. | `engineeringJudgement` | Attachment 1, Exclusions 1, 2, 4, 5 and 8; design rules, section 15 | `neutral` | false | The exclusion claim of the element, or the statement on the trip unit. | that is `Excluded` under Exclusion 1, 2, 4, 5 or 8 (section 15) | 70 |
| `exclusion-3-check` | `exclusions` | What is checked for Exclusion 3 | Exclusion 3 holds when the named distance element is fed from the same current transformers as the fault detector and is compliant, also by an override of the engineer. That the fault detector is employed to supervise that element rests on the justification of the engineer. | `engineeringJudgement` | Attachment 1, Exclusion 3; design rules, section 15, rules 8 and 9 | `neutral` | false | The exclusion claim of the element, or the supervised element named in it. | that claims Exclusion 3 and whose check was made (`verified` or `failed`) | 63 |
| `exclusion-6-check` | `exclusions` | What is checked for Exclusion 6 | Exclusion 6 is accepted for a time overcurrent element (51) at a synchronous generating unit with an extremely inverse curve. The full-load current is the rated armature current of the synchronous units behind the element (nameplate MVA at rated voltage). Two conditions are tested with the lowest pickup and the fastest operating time of the tolerance band: no operation below 115 % of that current, and an operating time of 7 s or more at 218 %. A claim on any other element is an error, and that element is incomplete. | `engineeringJudgement` | Attachment 1, Exclusion 6; design rules, sections 14.2 and 15 | `conservative` | false | The exclusion claim, the time curve and the tolerances of the element. | that claims Exclusion 6 and whose check was made | 35 |
| `exclusion-7-check` | `exclusions` | What is checked for Exclusion 7 | Exclusion 7 is open to a time-delayed overcurrent element at any location, because its text names no equipment. The 15 minutes are tested at the largest limit among the available options of the element, with the lowest pickup and the fastest operating time of the tolerance band. | `engineeringJudgement` | Attachment 1, Exclusion 7; design rules, sections 14.2 and 15 | `neutral` | false | The exclusion claim, the time curve and the tolerances of the element. | that claims Exclusion 7 and whose check was made | 35 |

### 22.2 Compliance choices

Section 1.1, principle 3. Where the standard leaves a point open and
engineers decide it differently, the engineer chooses. There are four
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
| `question` | The question as the engineer reads it. |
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
| `parallel-export-paths` | `notEvaluated` | Not evaluated | The element is flagged "not supported". The engineer names the generation or the criterion by an override. | `standardText` | `neutral` | false |

The dialog marks the option with the effect `conservative` as "more
conservative".

*Stored selection.* Each choice has one typed field in `StudySettings`,
`null` until the engineer enters it (section 20.1). A test holds that
every choice has exactly one default among its options and exactly one
typed field.

1. A field that is not entered takes the default of the catalogue, and the
   entry of the choice reads "default of the software". An entered value,
   also one equal to the default, reads "selected by the engineer". A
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
least one element or when the engineer selected it (section 22, item 1).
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
"default of the software" or "selected by the engineer", and a field for
the engineer's note (section 22.4). On an element result the choice in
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

Some inputs are selections of the engineer on which a result rests. The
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
| `transformer-role-other` | Transformer that supplies load only | The engineer gave this transformer the role of a transformer that supplies load only. It is no unit auxiliary transformer and is no part of the path of a generating unit. | `component.role` of a transformer | Design rules, section 4.2 |
| `impedance-resistance` | Resistance of an impedance entered as Z only | For a transformer impedance entered as Z only the engineer selected how the resistance is obtained: the typical X/R for the cooling class, or a pure reactance. With a resistance the calculated voltage is higher than with a pure reactance. A pure reactance is the method of the standard's example calculation. | `component.impedance.entry.resistance`; for a three-winding transformer `component.z12.entry.resistance`, `component.z13.entry.resistance`, `component.z23.entry.resistance` | Design rules, section 8.4 (design decision D3) |
| `elected-mw` | Real Power elected for a synchronous unit | The engineer entered an elected Real Power for the unit. It is the Real Power basis in place of the gross MW capability reported to the Transmission Planner. It is never below the reported capability: a lower value is an error. | `component.electedMw` of a synchronous unit | Attachment 1, Generators; design rules, section 4.1, item 2 |
| `reported-mva` | Reported capability of an asynchronous resource | The engineer entered the capability reported to the Transmission Planner. The MVA basis is the larger of it and the aggregate nameplate. | `component.reportedMva` of an asynchronous resource | Attachment 1, Generators; design rules, section 4.1, item 3 |
| `simulation-bounds-every-configuration` | Simulation result without a configuration | The engineer entered a simulation result without naming a configuration and states by it that the result bounds every configuration. It is used for every configuration that has no result of its own. | `simulations[].configurationId` of an element | Design rules, section 8.7, rule 2 (design decision D7) |
| `capability-curve-interpolation` | Interpolation of a capability curve | Between the entered points the capability of the resource is read as the engineer selected: as a step, the multiple of the last point at or before the time, or by straight lines on log-log axes. With straight lines the test of Option 5b is made at sampled times. | `component.capabilityCurve.interpolation` of an asynchronous resource | Design rules, section 14.3, item 2 |
| `delta-ct-conversion` | Conversion on delta-connected CTs | For a distance or voltage-dependent element on delta-connected current transformers the engineer entered the factor, and for a distance element the angle, that relate the setting to primary quantities. The tool neither derives nor verifies them. | `deltaCtConversion.factor`, `deltaCtConversion.angleDeg` of an element | Design rules, section 11.2 |
| `installed-ratio-source` | Source of an installed ratio that differs from the programmed ratio | The ratio programmed in the relay differs from the installed ratio of this CT or VT. The verdict uses the installed ratio. The entry gives the source that the engineer stated for the installed ratio. A source stated as not verified says that nobody confirmed the value the verdict rests on. | `component.basis.source` of a CT or VT | Design rules, section 11.3, and section 16.1, note 11 |

1. An input of the list has one entry, key `input:<id>`, when at least one
   element uses it (table below). It is marked `userSelected` with the
   origin `userChoice`. `appliesTo` holds the elements that use it.
2. `state` holds one item for each node or element that holds the
   selection and is used by an element, in file order, joined by `; `. An
   item is the id of the node or element, `=` and the entered value.
   Where one node or element holds several values, the key of the value
   follows the id (`T3.z12=pureReactance`,
   `E7.simulations[1]=all configurations`).
3. `reference` holds the references the engineer entered, one item for
   each node or element that has one, in the same order: the id, `: ` and
   the text. An input without a reference field has none; the record does
   not invent one.
4. The stated source of an installed ratio is listed for every mismatched
   ratio that an element uses, also in the state `unverified` (section
   16.1, note 11). The report then shows on which value the verdict
   rests.

| `id` | Value in `state` | Entered reference | Elements that use it |
| --- | --- | --- | --- |
| `transformer-role-other` | `other` | none | Every element with a winding of the transformer in its part behind (section 5.4, item 6). |
| `impedance-resistance` | `typicalXOverR` with the cooling class (`typicalXOverR/onaf`), or `pureReactance` | none | Every element with a calculated voltage that uses the impedance (sections 8.5 and 8.6). |
| `elected-mw` | The elected MW | `capabilityReference` and `capabilityDate` of the unit; without them `info.capabilityReference` | Every element with the unit among its relevant units (section 7, item 3) or among the associated units of one of its UATs (section 9.4). |
| `reported-mva` | The reported MVA | as for `elected-mw` | The same rule, for the resource. |
| `simulation-bounds-every-configuration` | `all configurations` | `reference`, `date` and `case` of the result | The element, when the result is used for at least one configuration. |
| `capability-curve-interpolation` | `step` or `logLog` | `capabilityCurve.reference` | Every element with a calculated Option 5b whose test uses the curve. |
| `delta-ct-conversion` | The factor; for a distance element the factor and the angle | `deltaCtConversion.reference` | The element, when the conversion of section 11.2 uses the object. |
| `installed-ratio-source` | `unverified`, `drawing`, `nameplate` or `fieldVerified` | `basis.reference` of the CT or VT | Every element that uses the mismatched ratio of that CT or VT (section 11.3, item 4). |

### 22.4 Assumptions and notes of the engineer

The engineer can add assumptions of their own, change what the software
chose, and add wording to an entry the software made.

| Field of `UserAssumption` (`Project.assumptions`) | Content |
| --- | --- |
| `id` | Unique in the project. |
| `title` | Short name. |
| `statement` | The assumption, in the engineer's words. Required. |
| `appliesTo` | Ids of elements or nodes. Empty: the whole study. |
| `reference` | The document it rests on. |
| `by`, `date` | Who and when. Required. |

| Field of `BasisNote` (`Project.basisNotes`) | Content |
| --- | --- |
| `entry` | The key of an entry the software made. |
| `text` | The engineer's wording: a justification, a plant-specific basis, a disagreement. |
| `writtenFor` | The `state` of the entry when the note was written. |
| `by`, `date` | Who and when. |

An assumption of the engineer and a note change no number.

*Adding an assumption.*

1. The engineer adds an assumption in the panel "Basis" with "Add
   assumption": title, statement, what it applies to, reference. `by` and
   `date` are pre-filled from the name of `info.preparedBy` and from
   `info.studyDate`, visibly and editable. Where the way forward of a "not
   supported" reason changes the model, the interface offers the same
   dialog pre-filled with the equipment concerned (section 16.3). The
   assumption is stored in `Project.assumptions` and edited there.
2. Every assumption is an entry of the record, key `user:<id>`, kind
   `userAssumption`, with the engineer's own title, statement, reference,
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

*Changing what the software chose.* The engineer changes it where
`howToChange` of the entry points: a compliance choice, an input, an
operating configuration or an override. The result then shows the
engineer's selection as `userSelected`: the choice as selected, the
configurations as entered, the input in the list of section 22.3, the
override under its own key.

*Adding wording to an entry of the software.*

6. A note can be written for an entry of the kinds `choice`,
   `softwareAssumption`, `inputSelection` and `operatingConfigurations`
   ("Edit wording"). The note names the entry by its key. An entry the
   engineer made carries its own text and is edited where it is entered.
7. The software's `statement` and `state` are always printed. The note is
   printed with them under "Engineer's wording". A note never replaces the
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
   statement and the note under "Engineer's wording, written for:
   {writtenFor}".
10. *Orphan note.* A note whose `entry` is not the key of an entry of the
    record of one of the four kinds of rule 6 (the assumption is no longer
    applied, the choice no longer exists, the key names an entry of the
    engineer) is returned in `Evaluation.orphanNotes`, as stored and in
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
| 2 | Operating configurations | the entry `configurations` |
| 3 | Assumptions of the software that were applied | kind `softwareAssumption` |
| 4 | Selections made through inputs | kind `inputSelection` |
| 5 | Assumptions of the engineer | kind `userAssumption` |
| 6 | Determinations per element | kinds `electedOption`, `elementOverride`, `exclusion` |
| 7 | Elements not supported | none of the record: `ElementResult.notSupported` |
| 8 | Stale and orphan notes | entries whose note is not current; `Evaluation.orphanNotes` |

The report prints the texts of the record as they are. It derives no entry
and re-words none.

### 22.6 The document of the engineering basis

`docs/engineering-basis.md` is the register of the engineering assumptions
and compliance choices for a reader who has not seen the source. It has
seven parts: how to read it; the compliance choices (section 22.2); the
register of the software's assumptions by topic (section 22.1), with the
record entry of the operating configurations at the head of its topic
(section 7, items 5, 6, 11 and 12); the inputs
the record lists (section 22.3); the supported arrangements and the "not
supported" reasons (sections 1.3 and 16.3); the override (section 16.4);
the assumptions and notes of the engineer (section 22.4).

1. The file is generated. `engineering_basis_markdown()` of
   `crates/engine/src/basis_doc.rs` renders it from `catalog()`. Every text
   of an entry is the text of the catalogue, word for word. The module
   holds the framing only: the introduction, the leads of the parts and
   the labels. A framing sentence says in plain words what this document
   says, and adds no rule.
2. A test compares the file with the rendering and fails when they differ.
   `PRC025_UPDATE_DOCS=1 cargo test -p prc025-engine engineering_basis`
   writes the file anew. The file is not edited by hand, and its first
   line after the title says so. That line names this section and does
   not repeat the command, which is a name of the code.
3. The document follows the rules of wording of section 22.1: no code
   font, no field path, no name of the code, no e-mail address. It has no
   table wider than three columns and no paragraph of more than four
   sentences. Tests hold both. Another test holds what the document quotes
   from the interface and the report against sections 1.3, 16.4, 21.1 and
   22.5.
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
under the same numbers. Of the 82 points 61 stay. The 21 that left as rules
of their own with the simplification of the rules are listed once, in the
table at the end, with where each went. Points 75 to 82 were added by the
review of the register of assumptions. Each states a rule that sections 4
to 16 held and that no point named. They are put to the owner with that
review.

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
| 2 | Each in-service unit is taken at its full Real Power and Reactive Power criterion in every configuration (7). | `in-service-units-at-full-criterion` |
| 3 | Without entered configurations every combination of the synchronous units relevant to an element is evaluated (D2). Its asynchronous resource symbols are in service or out of service together and count as one member. The relevant units are the units behind the element and, for a calculated voltage, the units of that calculation. Up to 8 members the combinations are enumerated; the bound of 8 is a choice of this tool. Above 8 nothing is enumerated and the tool makes no reduced selection of its own: the configurations are a required entry at `operatingConfigurations`, and the element is `Incomplete` until they are entered (7, items 3, 5 and 6). The earlier rule, which evaluated some options only for the case with every unit in service, on a proof that this case is the most restrictive, is removed. | `asynchronous-resources-in-service-together`; entry `configurations` |
| 4 | Reactive devices behind an element with synchronous generation only: whether they are part of the criterion is a compliance choice. The default leaves them out; the other option adds them at 130 % (5.6). | choice `reactive-devices-with-synchronous` |
| 5 | A synchronous condenser is treated as a static reactive device (4.1). No diagnostic is raised for it: the register entry says it. | `synchronous-condenser-as-static-device` |

*Location and application*

| # | Point | Basis record |
| --- | --- | --- |
| 9 | The hybrid vector sum is applied by analogy on the generator side away from the GSU: at a relay that has both types of generation behind it and does not carry the whole generator zone. The element receives its verdict with the mark "extends Table 1" (6, rule 3; 9.4). | `hybrid-sum-away-from-gsu` |
| 10 | In a hybrid application the voltage of the synchronous option is used in every configuration, including one with only asynchronous units in service (9.4). | `hybrid-voltage-of-synchronous-option` |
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
| 24 | Typical X/R: the 1.33 / 1.25 boundary of the ONAF multiplier at 16 MVA of the base, linear interpolation in log MVA, end values held; the curve is a digitisation still to be checked against the published figure (8.4). With a resistance the calculated voltage is higher than with a pure reactance, the method of the standard's example (by 0.2 % on that example), so the register entry has the effect `lessConservative`. Which resistance is used for an impedance entered as Z only is the engineer's selection and is listed as such. | `typical-x-over-r-curve`; input `impedance-resistance` |
| 25 | Three-winding GSU: star equivalent on the base of `z12`, a negative star impedance used as calculated, the grid-side winding at 0.85 per unit, start 0.95, 200 passes; converged when the voltage phasor of each of the two other windings changes by less than 1e-9 per unit between passes (magnitude of the complex difference, not difference of the magnitudes) (8.6). An element with a three-winding transformer of role `gsu` or `collector` between it and the grid is evaluated and receives its verdict with the mark "extends Table 1" (D4). | `three-winding-star-equivalent` |
| 27 | A simulation is usable only with location, initial MW at or above the Real Power basis, reference, date and case; a result without a configuration is taken to bound every configuration; the location must be the place of the relay (8.7, point 50). A unit-level field-forcing result is used only where that unit is the only synchronous unit in service behind the element and no transformer lies between the relay and the unit. Unit-level results are never summed: with several units in service the result is entered on the element. | `simulation-at-real-power-basis`, `unit-level-simulation-for-one-unit`; input `simulation-bounds-every-configuration` |

*Settings and characteristics*

| # | Point | Basis record |
| --- | --- | --- |
| 28 | Comparisons are strict: a setting equal to its limit does not pass (10.2). They are made on primary values that are not rounded (9.4, 17.4). | `strict-comparison` |
| 29 | Largest margin governs among met options; ties go to the more precise option. Where an option is elected, that option alone decides, also when another option is met (10.3, D1). | `verdict-by-any-met-option` |
| 30 | Delta-connected CTs: overcurrent pickups are converted with `1/sqrt(3)`; distance and voltage-dependent elements are converted with a factor (and, for distance, an angle) that the engineer enters with its reference; the tool neither derives nor verifies it, and without it the element is `Incomplete` (11.2). | `delta-ct-overcurrent-by-sqrt3`; input `delta-ct-conversion` |
| 32 | Distance elements are tested along the ray of the load angle; for a mho through the origin this is the standard's formula. Reshaped characteristics are flagged (12). Orientation: point 46. | `distance-tested-along-load-ray` |
| 33 | 51V-R: which pickup is compared with the limit is a compliance choice. The default compares the pickup setting at full restraint voltage; the other option compares the effective pickup at the option's voltage. Both comparisons are calculated, and `choice-changes-outcome` says when the outcome of an option differs between them. At a step of the restraint characteristic the lower multiplier is used (13.1). | choice `restrained-overcurrent-voltage`; `restraint-multiplier-from-points` |
| 34 | Option 5b: how the capability currents are added is a compliance choice. The default is the vector sum of the standard's own example (3470 A on that example); the other option is the arithmetic sum, the stricter of the two (3690 A) and the literal reading of the text of the guidelines for Option 5b (page 42); both sums are reported. The curve is read in multiples of the current of the resource at its MVA basis; it starts at time 0 and has no multiple below 1.0; a step between points unless the engineer selects log-log interpolation, and the test is then a sampling (14.4); lowest pickup and fastest time of the tolerance band, percentage and fixed time tolerance applied together; the test ends at 900 s (14). The low side of the pickup tolerance and both terms of the time tolerance are required entries: 0 is a valid entry, and a value that is not entered is a missing input, never read as zero (14.2). Option 5b is in the cell of the application `asyncGenerator` and in no other: the relay that carries the whole plant has none (6, rule 1). Custom relay curves: point 40. | choice `capability-sum`; `option-5b-test-at-tolerance-limits`, `capability-in-multiples-of-basis-current`; input `capability-curve-interpolation` |
| 35 | Exclusion 6: full-load current is the rated armature current (nameplate MVA at rated voltage); the low side of the pickup tolerance and both terms of the time tolerance are required, as in point 34. Exclusion 7: claimable for a time-delayed overcurrent element at any location, as its text names no equipment, including a 50 or an instantaneous 67 with a definite time delay above 0; the 15-minute test is made at the largest option limit, with the same required tolerances (15). | `exclusion-6-check`, `exclusion-7-check` |
| 36 | SEL and GE curve constants and all relay presets are to be verified against the instruction manuals (14.1, D9). | `manufacturer-curve-constants` |
| 37 | Settings in multiples of the CT rating refer to the rated current of the relay input when it is entered, otherwise to the programmed CT secondary (11.1). | `ct-rating-multiple-of-programmed-secondary` |

*Added by the verification of the contract*

| # | Point | Basis record |
| --- | --- | --- |
| 39 | For all topology every transformer of role `uat` is open: it is a load on each of its nodes, and the sides, the classes, the zones and the paths are found on that one network. Paralleled UATs (closed tie between their low-voltage buses) are each evaluated under Option 13 with their own rating and measurement; the path through their low-voltage sides is not treated as a parallel path of the unit (5.4). | `uat-is-a-load` |
| 40 | A custom time curve is never read as slower than its points: between pickup and the first point the time of the first point is used, and above the last point the element is taken to operate without delay (14.1). The alternative, to refuse a curve that does not start at pickup, was not chosen because relay curves are published from 1.5 or 2 times pickup. | `custom-curve-not-slower-than-points` |
| 42 | Migration from file format 1: what version 1 assumed without an entry (rated tap, no de-energised tap changer beside an on-load one, rating plug equal to the sensor, flat capability of 1.0 per unit, pure reactance, a distance offset of 0) is left open and reported; file-format defaults of version 1 (role `gsu`, CT secondary 5 A, CT connection wye, one unit per asynchronous symbol, voltage settings in secondary volts line-to-line, relay nominal voltage line-to-line, IEEE very inverse, restraint minimum 0.25) are written out (20.3). A statement or a selection that version 1 held on an element or on a line, and that version 2 holds only as an override with its reason, is not carried over: a chosen application, a statement that the element does not trip the generator, a role in a communication-assisted scheme, a line stated not to be used exclusively for export. The element is then evaluated, and a note says so. The option that version 1 elected becomes the elected option of the override. The setting that selected the iteration of the calculated voltage is not carried over. An absent setting of the 51V-R comparison is written as `atCalculatedVoltage`, what version 1 did, and the basis record then shows that choice as selected. An overcurrent kind and a curve that disagree (point 62) are carried over unchanged with a note and are not converted, because either of the two may be the wrong one: such an element is `Incomplete` until one of them is corrected, where version 1 gave a verdict. The single tolerance of version 1 becomes the pickup tolerance; the time tolerance is left open (point 34). A study can lose a result by migration and never gains a pass. | none: contract |

*Added by the resolution of the verification findings on protection*

| # | Point | Basis record |
| --- | --- | --- |
| 46 | A distance element directional toward the generating units is tested with its characteristic turned by 180 degrees and leaves the study only when that characteristic has no point at positive R and non-negative X. A distance element without a stated direction is tested both ways and the larger reach decides (9.1, 12.1). | `distance-orientation-tested` |
| 47 | No default for the number of units of a resource, the CT connection, the unit of 51V voltage settings, the basis of a relay nominal voltage and the offset of a distance element: each is a missing input until it is entered (19.3). | none: check |
| 50 | A simulation result is used only at the place it was taken: generator bus, high side of the GSU, or remote end of the line. For Options 14b, 15b and 16b the place is the high side of the GSU when the high-voltage terminal of a GSU is reached from the cut with the lines removed from *behind*, and the remote end of the line otherwise. This is one search; no rule reads what lies along the way (8.7). | `simulation-place-of-the-relay` |
| 51 | `EntityEvaluated` is reached only through an override of kind `ownEvaluation`, and only where the tool gives no verdict of its own: the element is `NotSupported` or `Incomplete` without it. The element is reported as "Evaluated by the engineer", with the status the tool determines beside it, and is never counted as compliant (16.4; D6 asks for a way out that is not a pass). | entry `override:<elementId>` |
| 52 | An entered list of operating configurations is not extended. When it never has all units behind an element in service together, a Warning says so and the verdict stands on the entered configurations (7, D2). The basis record says that only the entered configurations were evaluated. | `most-restrictive-configuration-governs`; entry `configurations` |

*Added by the resolution of the verification findings on topology and on
the result contract*

| # | Point | Basis record |
| --- | --- | --- |
| 54 | All CTs of one element must lie in one voltage level. An element that sums CTs on two sides of a transformer is `Incomplete` (`summed-cts-different-voltage-level`, 5.1). The alternative, to take the nominal voltage at the CT that comes first in the file and report the others, was not chosen: it would give a result for a sum of currents that no row of Table 1 describes. | none: check |
| 55 | Every CT on the neutral lead of a generating unit, in series or side by side, measures that unit alone, and the lead may end open. Anything else drawn on the neutral lead is an error of the drawing; the elements fed from it are `Incomplete`, not `NotApplicable` (5.2). | `neutral-side-ct-measures-its-unit` |
| 58 | Calculated voltage where several units share a GSU, or where a three-winding GSU serves two generator zones: the units of the calculation are all generating units on the generator side of the GSU, whether they are behind the element or not (8.5; 7, item 3). The part of this point on a group of transformers in parallel went with point 45. | `calculated-voltage-flow-of-the-zone` |
| 59 | The high-voltage side of a transformer is its port `hv` or `w1`. Rated voltages that contradict the port names are an error (`transformer-winding-order`) and the elements that depend on the transformer are `Incomplete`: a unit auxiliary transformer drawn the wrong way round does not turn its relay into a low-side relay that leaves the study (4.2, 5.5). | none: check |
| 60 | 51V-R: the margin of an option is the margin of the comparison that decides it. With the comparison at the option's voltage it is calculated with the effective pickup, and the configuration with the smallest such margin governs (10.2, 13.1). | choice `restrained-overcurrent-voltage` |
| 61 | Reading a file (20.2): an object that holds one key twice is refused, because one of the two values would be used silently; `null` in a field that cannot be "not entered" is refused; display-only values never stop a file from opening, and a rotation is brought to the nearest quarter turn with a notice. | none: contract |

*Added by the resolution of the minor verification findings*

| # | Point | Basis record |
| --- | --- | --- |
| 62 | Kind and curve of an overcurrent element state one fact and must agree: a 50 (or an instantaneous 67) has no curve or a definite-time curve with its delay; a 51 (or a time 67) has no curve or an inverse-time curve. Any other combination is an error (`overcurrent-kind-contradicts-curve`) and the element is `Incomplete` (9.1). A definite-time overcurrent element is therefore always a 50 with a delay. On the high side of the GSU a stand-alone 50, with or without a delay, is evaluated under the row (Options 15, 16, 18, 19) and receives its verdict with the mark "extends Table 1": the relay type column of those rows names the instantaneous element only as the supervisory element of a communication-assisted scheme, while the application guidelines state that instantaneous elements are subject to the same loadability issues. The supervisory element of a scheme that cannot trip for loss of communications is taken out by the engineer's statement, an override of kind `notSubject` with `statementType = schemeCannotTripOnLossOfComms` (9.2, 16.4). | `row-of-nearest-relay-type`; none: check (the rule on kind and curve) |
| 63 | Exclusion 3: the supervised element that is named must be another element, of type distance, fed from the same CT symbols as the fault detector; it may be on another relay. A distance element on other CTs, also on another CT core at the same place, does not qualify (`supervised-element-invalid`, the element is `Incomplete`). Only the status `Compliant` of the distance element holds the exclusion, also where it is compliant by an override of the engineer; the exclusion result then says so (`ExclusionResult.supervisedByOverride`). `NotSupported`, `EntityEvaluated`, `NotApplicable` by the tool or by statement, `Excluded`, `NonCompliant`, `Incomplete` and a disabled element do not, and the fault detector is then evaluated as a 50. That the fault detector is employed to supervise the distance element cannot be read from the model: it rests on the justification and is reported as not verified by the tool (15, rules 8 and 9). | `exclusion-3-check` |
| 64 | Distance offset: in the form "forward reach and reverse offset" and for a quadrilateral a negative offset is an error and the element is `Incomplete`; it is not read as an offset on the forward side, which would shorten the tested reach. In the form "diameter and offset" the offset is signed (12.1). | none: check |
| 65 | A transformer without a role makes `Incomplete` every element whose cut is connected to that transformer through any equipment, other transformers included, until the role is entered: no part of the connected network is taken to be independent of the role (4.2). This is wider than "behind the element, on its path to the grid or at the voltage level of its cut". An entered role `other` is listed as a selection made through an input. | none: check; input `transformer-role-other` |
| 67 | The study fingerprint does not change when the two ends of a connection are swapped or when a connection is moved to another port of the same bus: neither has a meaning in the model (3.1), so an evaluation stays valid for the report after such a redrawing. The ids and the order of the connections, and every port of any other component, remain part of the fingerprint (21.2). | none: contract |
| 68 | Hard ranges of the field rules added for numeric inputs that had none: curve constants `a` and `p` above 0 and `b` not below 0; points of a custom curve with times above 0 and multiples above 1; simulated Reactive Power, coincident voltage and initial Real Power above 0; tap voltages and the UAT measurement of a three-winding transformer above 0; no range for polygon points, and for the distance offset only the rule of point 64. The numeric fields of an override: `criterionMw` not below 0, `criterionMvar` of either sign, the two not both 0, `voltageKv` above 0 (16.4, rule 9). A value outside its hard range is an error and is not used (19.3). | none: check |

*Further points put to the owner, and choices of the contract*

| # | Point | Basis record |
| --- | --- | --- |
| 69 | Option 5b and D1: once the capability curves with their references, the low side of the pickup tolerance and, for a time-delayed element, the curve and both terms of the time tolerance are entered, Option 5b counts like every other option and can alone make an element `Compliant` (10.3, 14.4). D1 is read to include Option 5b. | `verdict-by-any-met-option` |
| 70 | Exclusions 1, 2, 4 and 5 cannot be checked from the model. They are accepted with a justification and an evidence reference and reported as "claimed, not verified by the tool". Exclusion 8 is a statement on the trip unit (15). | `exclusions-claimed-not-verified`; entry `exclusion:<elementId>` |
| 71 | Plausibility thresholds, which raise Warnings and change no verdict: a VT ratio that gives less than 80 V or more than 150 V line-to-line at the relay for the nominal voltage of its bus; a CT primary rating below one fifth or above twenty times the current of the generation behind it; a bus nominal voltage more than 10 % from the rated voltage of a transformer winding or generating unit connected to it (18). | none: check |
| 73 | File format: version 2 has not been released and is changed in place; from its first release every change that an earlier reader would read differently raises the number. Files of version 1 stay readable (20.1). | none: contract |
| 74 | State of the work: the calculation engine and the content of the report are not implemented in this revision. `evaluate` returns a well-formed evaluation without element results and the Info diagnostic `engine-not-implemented`; `build_report` and `render_pdf` return "not implemented" after the fingerprint and version checks (18, 21.1). No result of this revision is a finding on a setting. | none: contract |

*Added by the review of the register of assumptions*

| # | Point | Basis record |
| --- | --- | --- |
| 75 | Elements that the tool takes out of the study on its own determination, with the status `NotApplicable`: an element on the low-voltage side of a UAT; an element with no generating unit and no high-voltage terminal of a UAT behind its CTs; an element other than a 21 that is directional toward the generating units; a UAT element that is directional away from the transformer. Nothing is calculated for them, and the engineer can select the application by an override (6, rows 1 and 5; 9.1; 16.1, rules 8 to 10). | `outside-table-1-by-location`, `outside-table-1-by-direction` |
| 76 | Every option is calculated for every configuration evaluated for the element, and the configuration with the smallest margin governs it. It is not always the one with the most units in service. An option is met only when it is met in every configuration, and it is available only when it could be calculated in every one (7, item 7; 10.1; 10.2). What is evaluated without entered configurations is point 3; an entered list is point 52. | `most-restrictive-configuration-governs` |
| 77 | Reactive devices have no in-service state. Where they are part of the criterion, every device behind the element enters at its rated Reactive Power in every configuration, whichever units are in service (5.6; 7, item 8). | `reactive-devices-in-every-configuration` |
| 78 | Loads are never subtracted from the generation behind an element, the auxiliary load taken through a UAT included: Table 1 states the criteria for the gross capability (4.1, item 7; D2). The part of the rule on the calculated voltage is point 22. | `loads-not-subtracted` |
| 79 | Conventions of the example calculations that form every limit. An asynchronous resource is taken at its MVA basis and rated power factor, its Reactive Power as supplied to the system, with the rated Reactive Power of the reactive devices added (4.1, item 3; 9.4). All quantities are balanced three-phase quantities with line-to-line voltages. The current limit is the apparent power of the criterion divided by the square root of 3 times the voltage, and the impedance limit is the square of the voltage divided by that apparent power (8; 9.4). | `asynchronous-criterion-at-rated-power-factor`, `limit-from-criterion-and-voltage` |
| 80 | "Nominal voltage" in Table 1 is the system nominal voltage entered in the diagram, never the rated or tap voltage of a transformer winding. Option 13a is the exception by its own text. The examples of the standard use 345 kV with a GSU ratio of 22 kV to 346.5 kV (8.1). | `nominal-voltage-is-system-nominal` |
| 81 | A time delay gives no relief. Every comparison is made on the reach, the pickup or the control voltage, and the operating time is read only by Option 5b and by the checks of Exclusions 6 and 7 (9.1; 10.2; 15). | `time-delay-not-credited` |
| 82 | Outside Option 5b and the checks of Exclusions 6 and 7 the setting is compared as set: no pickup or time tolerance, no measuring accuracy of the relay and no error of the instrument transformers is allowed for. Instrument transformers are taken as ideal, and a setting is converted through the ratio alone (10.2; 11.2; 14.2). | `setting-compared-as-set` |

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
| 56 | The rules on which equipment the search from the CTs toward the unit and toward the GSU passed, and where it ended. | removed | Sections 5.4 and 6: the application follows from `B`, `Z` and the part behind. The engineer can replace it by an override. | `application-by-ct-position` |
| 57 | Two or more generating units on one node are not "a unit". | merged | Section 6, rows 8 and 9. A cross-compound set is given the unit rows by an override of the application. | `application-by-ct-position` |
| 66 | An unknown code in the record that released a result held for review covered nothing. | removed | Not needed: that record is removed, and an own evaluation names no code (16.4). | none |
| 72 | A three-winding GSU or collector transformer between the relay and the grid held the element for review. | removed | The review gate is removed. The element is evaluated by section 8.6 and receives its verdict with the mark "extends Table 1" (5.5, further rule 4). | `three-winding-star-equivalent` |

The mechanisms that came with the simplification are no points of this
list: the compliance choices (section 22.2), the engineer's determination
(section 16.4) and "not supported" (section 16.3). They put nothing in
place of the standard on the tool's own account. Where one of them took the
place of a point, the tables above say so, and what the engineer selects or
determines through them is in the basis record under its own key.
