# PRC-025 Loadability Studio: plan for the simplification of the rules

Date: 2026-12-07. Final version after review (review record: section 9 of this plan).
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
protective element of a relay or trip unit. Section numbers: 2.1 to 2.5 and
3.1 to 3.5 always mean this plan (the rules have no subsections of their
section 2, and their section 3 is not referred to here). Every other section
number without "of this plan" is a section of the rules. `T` is the set of
nodes that the removed CT branches of an element touched (section 5.3).

---

## 0. Owner's answers of 2026-12-13 (they override the text below where it differs)

The owner answered the five questions of section 8 and supplied the contact.

- Questions 1 to 4: the defaults stand as written.
- Question 5 is decided the other way: **a verdict at once, with the
  Warning.** The rule of point 31 now reads: a programmed CT or VT ratio that
  differs from the installed ratio never makes an input missing. The
  installed ratio is used for the verdict whatever the stated source of the
  installed ratio (register entry `installed-ratios-used`); `ct-ratio-mismatch`
  and `vt-ratio-mismatch` (Warnings) stay; and when the source of that
  installed ratio is `unverified`, the Warning `ratio-mismatch-unverified` is
  raised on the element as well, once per input, naming the CT or VT, both
  ratios and the field where the source is stated. The basis record lists the
  stated source as a selection made through an input, in the state
  `unverified` (rules 22.3), so that the report shows on which value the
  verdict rests. The verdict is the tool's own and is counted as such. No
  verdict per ratio combination is formed: the removal of `RatioAlternative`
  and `ratioAlternatives` stands, and so does the removal of the *status code*
  `ratio-mismatch-unverified`. The *diagnostic* `ratio-mismatch-unverified` is
  therefore kept (Warning, new text: "A programmed ratio differs from an
  installed ratio whose source is not verified; the verdict uses the installed
  ratio as entered."). Diagnostic codes: 94 become 77 (25 removed, 8 added).
  Places in the rules: 11.3 item 4, 16.1 (no `Incomplete` on this account),
  18 (the table), 22.3, 23 point 31. Fixture `v19-two-unverified-ratios`: a
  verdict on the installed ratios with the mismatch Warnings and
  `ratio-mismatch-unverified`; never `Incomplete` on this account.
- The contact for feature requests is the Issues page of the project's
  repository: `https://github.com/taylorcreekbaum/prc025-tool/issues`. The owner decided on 2026-12-13 that no e-mail address
  is written anywhere in the source, the rules, the fixtures or the report.
  The constant `FEATURE_REQUEST_CONTACT` holds the address of the Issues page.
  The sentence shown in the interface below a "not supported" reason (not in
  the report, not for `no-table1-criterion`) reads: "To ask for this
  arrangement to be supported, open an issue at https://github.com/taylorcreekbaum/prc025-tool/issues. Issues are public:
  leave out plant names and plant data." The release check (ruling R1: a test
  marked `#[ignore = "release check"]`, run only when a release is tagged)
  passes when the constant is not empty.

### Owner's additions of 2026-12-20

They override the text below, and the answers above, where they differ. The
rules hold each of them in the sections named.

- **Three points confirmed, no change.** The vector sum stays the default
  of the choice on the capability of several asynchronous resources (rules
  22.2, choice `capability-sum`, and 23, point 34). The warning on operating
  configurations that never have all units behind an element in service
  stays, per element (rules 7, item 14, and 23, point 52). The mark
  "extends Table 1" stays narrow: only where no row of Table 1 covers the
  situation (rules 22.1, and 23, introduction).
- **Option 5b by override.** An override of kind `calculation` with
  `application = asyncGenerator` and its reason opens Option 5b, also on the
  relay that carries the whole plant (rules 6, rule 1; 9.2, note 7; 14.4).
- **"The user", not "the engineer".** Every text a user can read says "the
  user", and the tool does not assume that the user is an engineer (rules
  1.1, and the wording throughout; the names `enteredByUser` and `UserNote`
  in rules 8.8 and 22.4).
- **A notice on every override.** One fixed text, held once in the
  catalogue and repeated in no result, is shown in the dialog as soon as an
  override is selected and printed beside each override in the report and
  in the recommendations; it blocks nothing, and an election carries none
  (rules 16.4, "The notice on an override"; 21.1; 21.4).
- **Operating configurations are generated.** The user enters which unit
  runs only when at least one of certain other units is in service; the
  tool never infers this and no unit is designated as a combustion or a
  steam turbine. From the units and these dependences the tool forms every
  state by group, all evaluated by default, and combines the groups for
  each element; a de-selected state stays in the file, the result and the
  report as "not evaluated" with its reason. A stored change names its
  state by the units in service and the other units of its group, so that
  it is kept while the configuration still exists and is not carried over
  to a state with another meaning (rules 7, which replaces the entered list
  of section 2.4 of this plan; 4.1, item 8; 18; 19.2; 20.3).
- **Real Power per unit per configuration.** An optional Real Power of a
  synchronous unit in one configuration, by default the Real Power basis of
  the unit; only the Real Power changes, and the entry is an input of the
  result and printed as the user's with its reference, which is required.
  An element that is never evaluated with every unit behind it at its full
  Real Power basis carries the warning of the configurations (rules 7,
  items 6 and 14; 8.5; 8.7; 9.4; 23, points 52 and 83).
- **No report until the plant information is confirmed.** The user confirms
  with name and date what the tool built by inference or by default; the
  record is tied to the fingerprint of the inputs and to the version of the
  engine, lapses with any change of either, and without it neither the
  report nor the recommendations are issued. The record is no part of an
  evaluation and no diagnostic: its state is read from the project, and the
  results on the screen stay live under a standing notice (rules 21.3; 2;
  20.1; 23, point 84).
- **A separate document "Recommendations".** For every non-compliant
  element it gives the present setting and the limit under every option the
  entered data support, rounded to the safe side, with the configuration
  that governs it, the option that allows the most marked and the options
  that further data would open. It says what the limits rest on, picks no
  setting and carries a fixed notice (rules 21.4; 10.2; 10.3; 23, point
  85).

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
   differently, the tool offers a choice. The default is the reading of the
   standard's own text or worked example; the stricter reading is the other
   option, and each option says which of the two is the more conservative.
   The number of choices stays small (four).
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

   The pass makes no second evaluation. An element whose part behind has a
   device drawn open on its boundary (one terminal behind, the other not)
   carries `open-device-bounds-element` (Warning), which names the device:
   the state with that device closed is not evaluated.
6. The relay location is the place of the CTs of the element (sections 5.1 and
   5.2). Removing those CT branches (the cut) must separate the units the
   element carries from every grid symbol (outcome `split`, section 5.3).
   *Behind* is the part without a grid symbol. The one case evaluated without
   a split is an element on one of several export paths (section 2.3, rule
   6). CTs on the neutral lead of a unit measure that unit alone (section
   5.2).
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

Several lines between the plant and the grid (Figure 2 of the Application
Guidelines), or a closed tie between two blocks of (e): each relay on such a
path is evaluated for all the generation connected to it, when the choice
`parallel-export-paths` has its default (section 2.3, rule 6). The result
carries the mark "extends Table 1" (section 3.4 of this plan).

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
| 3 | The cut does not split | by rule 6 below: `interconnection`, or none | by rule 6 below: row 5 or 6, or `NotSupported`, `parallel-paths` (section 3.3 of this plan) | |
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
6. Row 3, the cut does not split (section 5.3, outcome `bothSidesReachGrid`).
   [Std] Attachment 1, "Multiple Lines": several lines that connect the GSU
   to the Transmission system are "not directly addressed by the criteria in
   Table 1"; Figure 2 of the Application Guidelines places the relays on such
   lines under Options 14 to 19.
   - *On one of several export paths*: every node of `T` reaches a grid
     symbol, the cut in place, without passing a transformer of role `gsu`
     (one of two generator tie lines; a closed tie between two blocks). The
     choice `parallel-export-paths` decides (section 5 of this plan). Option
     `allConnectedGeneration`: *behind* is every node connected to a node of
     `T`, the cut in place, by a path that passes no node holding a `grid`
     symbol (the search of section 5.3, "behind without a split", kept for
     this case alone). The relay location node is the first node of `T` in
     file order, the class is `interconnection`, and row 5 or row 6 and every
     rule that uses *behind* apply unchanged. The limit is that of the whole
     generation connected to the element, as with every other path out of
     service; it is never less restrictive than a share. Units connected
     only through a grid symbol (another plant on the same grid symbol) are
     not behind. The element lists the basis entry of the choice, which
     extends Table 1. Option `notEvaluated`: `NotSupported`,
     `parallel-paths`.
   - *Every other case*: a node of `T` reaches a grid only through a GSU
     (the relay is on one of several transformers in parallel, or in a mesh
     on the generator side). `NotSupported`, `parallel-paths`, whatever the
     choice.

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

No configuration entered (section 7, item 5, with one change, which is
question 4 to the owner):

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
   `operatingConfigurations`, element `Incomplete`, point 3 of the triage). The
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
| `parallel-paths` | The CTs of the element do not separate generation from the grid, and rule 6 of section 2.3 does not evaluate it: transformers in parallel or a mesh on the generator side; or one of several export paths with the choice `parallel-export-paths` set to `notEvaluated`. [Std] Attachment 1, "Multiple Lines": not directly addressed by Table 1. | "With the current transformers of this element removed, both sides still reach the Transmission system. The tool does not decide which generation this element carries." | "Set an override with the application and with the generating units, or the criterion, to evaluate it for. On one of several export lines: the compliance choice 'parallel export paths' evaluates every such element for all connected generation. If the relay is on a Transmission line that is not used exclusively to export energy, record that it is not subject to PRC-025." | yes |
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
    pub effect: AssumptionEffect,  // conservative | neutral | lessConservative, against the standard's text or example;
                                   // the dialog marks the conservative option "more conservative"
    pub extends_table1: bool,      // true for parallel-export-paths / allConnectedGeneration only
}
```

*Stored selection.* The typed fields of `StudySettings` stay, each as an
`Option`. The enums `RestraintEvaluation`, `CapabilitySum` and
`ReactiveWithSynchronous` keep their values; `ParallelExportPaths` is new:

```rust
pub struct StudySettings {
    pub restraint_evaluation: Option<RestraintEvaluation>,           // atFullVoltage | atCalculatedVoltage
    pub capability_sum: Option<CapabilitySum>,                       // vectorAtRatedPowerFactor | arithmetic
    pub reactive_with_synchronous: Option<ReactiveWithSynchronous>,  // exclude | addAt130Percent
    pub parallel_export_paths: Option<ParallelExportPaths>,          // allConnectedGeneration | notEvaluated
}
```

`voltageIteration` is removed (point 23 of the triage).

Behaviour:

1. A field that is not entered takes the default of the catalogue and is
   reported as "default of the software". An entered value, also one equal to
   the default, is reported as "selected by the engineer". A wrong value does
   not load (section 20.2, step 4); no state exists in which a selection is
   replaced by a default.
2. All choices are study-wide. No choice of this plan needs a selection per
   element; the instrument per element is the override (section 3.2 of this
   plan).
3. For `restrained-overcurrent-voltage` and `capability-sum` both readings
   are calculated for the option (sections 13.1 and 14.3 do this today).
   When the outcome of the option (met or not met) differs between them,
   `choice-changes-outcome` (Warning) is raised on the element; it names the
   choice, the option in effect and both outcomes. It replaces
   `restrained-pickup-below-limit` and works in both directions. The other
   two choices are not calculated twice.
4. A 51V-R under `atFullVoltage` whose restraint data are not entered is
   evaluated like a 51 (section 13.1); `restraint-data-not-entered` (Info)
   says that the pickup at the voltage of the option was not checked, and the
   basis entry of the choice names the element.
5. Under `reactive-devices-with-synchronous = exclude`,
   `reactive-device-not-in-synchronous-criterion` (Info, kept) names on the
   element the devices that were left out (section 5.6).

What the user sees: one dialog "Compliance choices" built from the catalogue.
Per choice: the question, the options with the default marked, the passage of
the standard, the Table 1 options affected, the tag "default" or "selected by
the engineer", and a field for the engineer's note (section 3.4 of this
plan). On an element result the choice in effect is shown with its tag where
it affected an option. The four choices are listed in section 5 of this
plan.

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
   settings, kind, inputs, CTs and VTs) always decides the status of a
   calculation, and an invalid override always decides (section 6.2 of this
   plan, rules 2 and 5 of the procedure).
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
| `parallel-paths` | the cut does not split (section 5.3, outcome `bothSidesReachGrid`) and rule 6 of section 2.3 does not evaluate the element | `application` and `unitsBehind` (a generator-side application also `option` and `voltageKv`, rule 8 of section 3.2), or a self-contained override |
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
pub const FEATURE_REQUEST_CONTACT: &str = "https://github.com/taylorcreekbaum/prc025-tool/issues";   // the Issues page of the repository
```

`catalog().featureRequestSentence` returns the whole sentence, built there:
"To ask for this arrangement to be supported, open an issue at {contact}.
Issues are public: leave out plant names and plant data." (section 0). While
the contact is empty the sentence is empty and nothing is shown; one test
marked `#[ignore = "release check"]`, run only when a release is tagged,
fails on an empty contact, and it never fails the normal test run. The interface shows the sentence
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
  dialog. A note whose entry is no longer in effect (the assumption is no
  longer applied, the choice no longer exists) is returned in
  `Evaluation.orphanNotes`, raises the same Warning and is printed in an
  annex. No note is dropped silently and none is printed as current when it
  is not.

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
elements. There is no acceptance step (question 1 to the owner).

What the user sees: a panel "Basis" with the same eight groups, a filter by
element, "Add assumption", and "Edit wording" on every software entry.

*New register entries* that take the place of removed marks and reviews:

| Id | Point | Extends Table 1 |
| --- | --- | --- |
| `uat-is-a-load` | 39 | no |
| `switching-state-as-drawn` (state: the devices drawn open) | 7 | no |
| `synchronous-condenser-as-static-device` | 5 | no |
| `application-by-ct-position` | 8, 44, 57 | no |
| `asynchronous-resources-in-service-together` | 3 | no |
| `closed-form-calculated-voltage` (quotes 0.999615 per unit against the 0.999610 of the standard's iteration on the Option 1b example) | 23 | no |
| `installed-ratios-used` | 31 | no |
| `row-of-nearest-relay-type` | 12, 62 | yes |
| `hybrid-sum-away-from-gsu` | 9 | yes |
| `three-winding-star-equivalent` | 25, 72 | yes: [Std] Attachment 1, a multiple-winding transformer is "not directly addressed by the criteria in Table 1" |

A fourth extension of Table 1 is not a register entry but an option of a
choice: `choice:parallel-export-paths` with `allConnectedGeneration` (point
11). The other entries are written from the points kept in section 4, as
section 22, rule 3 already states.

### 3.5 What these mechanisms replace

| Existing | Becomes |
| --- | --- |
| `ProtectionElement.optionOverride`, `option-override-invalid` (section 10.3) | `elementOverride.option`, `override-invalid`. `ElementResult.electedOption` and the basis `elected` stay for an election inside the derived cell. |
| `appliedOn`, `appliedOnBasis`, enum `AppliedOn`, `applied-on-contradicts-location`, `application-overridden`, `ApplicationSource`, `applicationBasis` (section 6, note 3) | `elementOverride.application` with `reason`; `OverrideResult`. Any application may be selected; Option 5b follows the application in effect. |
| `acceptance`, `Acceptance.covers`, `AcceptanceResult`, the four `acceptance-*` diagnostics, `summary.accepted` (section 16.3) | removed. An arrangement the tool calculates gets its verdict and a basis entry, with the mark "extends Table 1" where it applies. An arrangement it does not calculate is `NotSupported` until an override is set. |
| `Status::ReviewRequired`, `calculatedStatus`, status codes `beyond-table1`, `beyond-table1-not-calculated`, `ratio-mismatch-unverified`, `summary.reviewRequired`, `summary.beyondTable1` | `Status::NotSupported`, status code `not-supported`, `WithoutOverride`, `summary.notSupported`, `summary.extendedBeyondTable1`, the two override counts. |
| `Status::EntityEvaluated`, code `accepted-entity-evaluation` | kept as a status; reached only through an override of kind `ownEvaluation`, on an element that is `NotSupported` or `Incomplete`; code `own-evaluation`. Display text "Evaluated by the engineer". |
| `BeyondTable1Code`, `BeyondTable1Reason`, `ElementResult.beyondTable1`, `OptionResult.beyondTable1` | `NotSupportedCode`, `NotSupportedReason`, `ElementResult.notSupported`. The codes `multi-winding-transformer`, `no-table1-row` and `hybrid-not-at-gsu` become register entries with `extendsTable1`; `multiple-lines` becomes the option `allConnectedGeneration` of the choice `parallel-export-paths` (it extends Table 1) or, under the other option, the reason `parallel-paths`. |
| `notLoadResponsive` and its reference, `tripsGenerator` and its basis, `scheme` and `schemeBasis`, enum `SchemeRole`, `Line.exportOnly`, `Line.exportBasis`, class `transmissionLine`, the status codes `not-load-responsive`, `transmission-line-prc-023`, `does-not-trip-generator`, `comm-supervisor-no-trip-on-loss`, `summary.notApplicableClaimed` (sections 4.3, 9.3, 16.1 rules 4, 5, 8, 10) | override of kind `notSubject` with `statementType`; one status code `not-subject-by-statement`; `summary.notApplicableByStatement`; the result shows what the tool determines without the statement. |
| `StudySettings.restraintEvaluation`, `.capabilitySum`, `.reactiveWithSynchronous` | the same fields as `Option`, described by `catalog().choices`; `.parallelExportPaths` is added; `.voltageIteration` is removed. |
| Section 22: `Evaluation.assumptions`, `ElementResult.assumptions`, `OptionResult.assumptions` | `Evaluation.basis` and the two `basis` key lists. The type `Assumption` and `catalog().assumptions` stay as the software's part of the record. |

---

## 4. Triage

Decisions: KEEP (plain rule of the simple engine), CHOICE (becomes a
compliance choice), NOT-SUPPORTED (the arrangement is flagged), REMOVE (the
machinery goes; the case is reached through an override or through inputs),
MERGE (folded into another rule). Where a point has two parts, the first word
is the decision counted in section 4.2 of this plan. In the column "Touches"
every number is a section of the rules.

### 4.1 The 74 points of section 23

| # | Rule in a few words | Decision | Reason | Touches |
| --- | --- | --- | --- | --- |
| 1 | Asynchronous MVA basis: larger of nameplate and reported | KEEP | In scope (g); the standard allows a higher basis, not a lower one. `reportedMva` is listed in the basis record as a selection made through an input | 4.1; `reported-below-nameplate` |
| 2 | Every in-service unit at full P and Q | KEEP | D2 | 7 item 2 |
| 3 | No configurations: every combination up to 8 relevant units; above 8 the "all units only" proof | KEEP the enumeration and the bound (D2), with one change: the asynchronous resources of `R` are in or out of service together and count as one (section 2.4, question 4). REMOVE items 6a and 6b: above the bound the configurations are a required entry (missing input at `operatingConfigurations`, `Incomplete`) | The proof is the largest single rule of section 7. A required entry is safe and is the engineer's own statement of how the plant runs. An asynchronous plant is one case | 7 items 5, 6; 10.1; `OptionResult.allUnitsOnly`; `all-units-configuration-only`, `configuration-enumeration-limit`; register entry `asynchronous-resources-in-service-together`; fixture `vb18-twelve-feeders` |
| 4 | Reactive devices with synchronous generation left out; alternative at 130 % | CHOICE: `reactive-devices-with-synchronous` | A gray area that engineers decide differently; one rule; the setting exists today | 5.6; `StudySettings.reactiveWithSynchronous` (now `Option`); `reactive-device-not-in-synchronous-criterion` (kept) |
| 5 | Synchronous condenser treated as a static device | KEEP the rule; REMOVE the Warning | One register entry says it (`synchronous-condenser-as-static-device`); a higher `ratedMvar` can be entered | 4.1 item 6; `synchronous-condenser-not-addressed` |
| 6 | Generating unit behind a UAT left out with a basis | NOT-SUPPORTED: `generation-behind-uat`, on every enabled element | The owner's own example of an edge case | 4.1 item 4; `notCountedBasis` (two types); diagnostics `generation-behind-uat`, `generation-behind-uat-no-basis`; fixture `v11-open-device-and-unit-behind-uat` |
| 7 | One switching state; an element that would gain generation with an open device closed is flagged or `Incomplete` | REMOVE the what-if, which re-runs the topology for every open device. One state stays (register entry `switching-state-as-drawn`). In its place, with no re-run: a unit cut off from every grid by a device drawn open is `generating-unit-not-connected` (Error, every enabled element, section 2.1 item 5); `open-device-bounds-element` (Warning) on every element whose part behind has a device drawn open on its boundary, naming the device. Reachable: the other state is its own study, or an operating configuration | A unit is taken out of service by a configuration, not by a breaker | 1; 5.5 further rule 6; `alternate-configuration-not-evaluated`, `generation-behind-open-device`; `Breaker.normallyOpenBasis` |
| 8 | Relay between one unit and its GSU: application by relay type | MERGE: section 2.3, rows 8 to 11 and rules 1 and 2. Synchronous: the unit rows, a 67 the GSU rows (note 1 of section 6 kept for the 67). Asynchronous: by `B` against `Z` alone | Options 1 and 7, 2 and 8, 4 and 10, 5a and 11 give the same limits; Option 5b must not reach the relay that carries the plant | 6 note 1; `Derivation.applicationCandidates`; fixtures `v06-relay-between-unit-and-gsu`, `v16-option-5b-on-the-gsu`, `vb07-walk-toward-the-gsu` |
| 9 | Hybrid vector sum away from the GSU, marked | KEEP the sum; the mark becomes register entry `hybrid-sum-away-from-gsu`, which extends Table 1 | Hybrid plants are in scope (h) | 6 note 2; `hybrid-not-at-gsu` |
| 10 | Hybrid: voltage of the synchronous option in every configuration | KEEP | [Std] Attachment 1; conservative with asynchronous units alone | 9.4 |
| 11 | No split at the interconnection: units reached without a grid symbol are behind; parallel transformer paths: lowest voltage | CHOICE: `parallel-export-paths` for an element on one of several export paths (section 2.3, rule 6). The first sentence of the point is the option `allConnectedGeneration`; the other option flags. The part on parallel transformer paths is NOT-SUPPORTED: `parallel-paths` | [Std] "Multiple Lines" are not directly addressed; Figure 2 places these relays under Options 14 to 19. One search, kept from 5.3 | 5.3 ("behind without a split"); 5.5 rules 7, 8, further rule 5; `multiple-lines`; `StudySettings.parallelExportPaths`; fixtures `v25-two-plants-on-one-grid`, `figure3-line-relays-two-grids` |
| 12 | Relay types without a row use the nearest row, marked | MERGE: derived-cell table of section 3.2; register entry `row-of-nearest-relay-type` (extends Table 1); a verdict is given | Same measured quantity, same formula; documented and marked in place of a review gate | 9.2 († marks); `no-table1-row` |
| 13 | No criterion for 21 and 51V-C at a UAT and 51V-C at the interconnection | NOT-SUPPORTED: `no-table1-criterion` | Table 1 has none; D6 | 9.2 (x marks); 16.1 rules 13, 14; fixture `v14-no-criterion-and-delta-cts` |
| 14 | Trip units use the overcurrent rows | KEEP | [Std] Attachment 1 | 9.2 |
| 15 | `tripsGenerator = false` read only at a UAT | MERGE: override of kind `notSubject`, `statementType = doesNotTripGenerator` | One record for every statement that takes an element out | 16.1 rule 8, note 1; `tripsGenerator`, `tripsGeneratorBasis`; `trips-generator-flag-ignored` |
| 16 | Several UATs behind one set of CTs: limits summed | KEEP | Plain sum; in scope | 9.4 |
| 17 | Option 13b only with a measurement at or above the Real Power basis of `associatedUnits` | KEEP | Self-check against a measurement taken at part load | 9.4; `associatedUnits`; `measurement-not-usable`; fixtures `v02-*` |
| 18 | Ratio chain through every transformer between relay and GSU; their impedance neglected | KEEP | Numerical method | 8.2, 8.5 |
| 19 | LTC at the end giving the lowest relay voltage | KEEP | [Std] Attachment 1, "Transformers" | 8.3 |
| 20 | Absent `ltc` means none; DETC must be stated | KEEP | Principle 9 | 8.3 |
| 21 | Per-unit convention of the "b" options | KEEP | Worked example | 8.5 |
| 22 | Flow through the GSU for the "b" voltage | KEEP | D2; needed for (b) and (f) | 8.5 |
| 23 | `standardOnePercent` iteration | REMOVE. The closed form stands (D5), with register entry `closed-form-calculated-voltage`. Reachable: the hand value of the standard is entered as `elementOverride.voltageKv` | A numerical detail, not a compliance decision: 0.999615 against 0.999610 per unit on the Option 1b example | 8.5; `StudySettings.voltageIteration`, enum `VoltageIteration`, `VoltageMethod::StandardOnePercent`; `voltage-iteration-exact-used` |
| 24 | Typical X/R curve | KEEP | D3; the resistance selection is listed in the basis record | 8.4 |
| 25 | Three-winding star equivalent | KEEP | D4; asked for by the owner | 8.6 |
| 26 | Unit-level field-forcing results summed, lowest coincident voltage | MERGE into point 27: a unit-level result is used only when exactly one synchronous unit is in service behind the element and no transformer lies between; no summing. Several units: the result is entered on the element | The sum of separate simulations is not a simulation of the plant | 8.7 rule 3; `SyncGenerator.fieldForcing` stays |
| 27 | A simulation is usable only with location, initial MW, reference, date and case | KEEP | D7 | 8.7; `simulation-not-usable` |
| 28 | Strict comparisons | KEEP | [Std] "less than", "greater than" | 10.2 |
| 29 | Largest margin governs; ties to the more precise option | KEEP | D1 | 10.3 |
| 30 | Delta CTs: overcurrent by 1/sqrt(3); distance and voltage-dependent by an entered factor | KEEP | Already a flexible input; listed in the basis record | 11.2; `delta-ct-conversion-*` |
| 31 | Unverified ratio mismatch: verdict for every combination, `ReviewRequired` when they differ | REMOVE the combinations. In their place one rule (owner's answer to question 5, section 0 of this plan): the installed ratio is used for the verdict at once, whatever its stated source (register entry `installed-ratios-used`); the mismatch Warnings stay, and with the source `unverified` the Warning `ratio-mismatch-unverified` is raised as well; the stated source is listed in the basis record | Up to four verdicts per element for an error of the data; one verdict on the installed value, with the Warning and the basis entry, shows on which value it rests | 11.3 rule 4; 16.1 rule 17; `RatioAlternative`, `ratioAlternatives`; status code `ratio-mismatch-unverified` (the diagnostic of that name is kept as a Warning); fixture `v19-two-unverified-ratios` |
| 32 | Distance tested along the load-angle ray; reshaped characteristics flagged | KEEP | Numerical method | 12 |
| 33 | 51V-R compared at full restraint voltage, or at the option's voltage | CHOICE: `restrained-overcurrent-voltage` | Table 1 does not say at which restraint voltage | 13.1; `StudySettings.restraintEvaluation` (now `Option`); `restrained-pickup-below-limit` becomes `choice-changes-outcome` |
| 34 | Option 5b: arithmetic or vector sum of the capability currents; curve and tolerance rules; not offered on the GSU | CHOICE: `capability-sum` for the sum; the default becomes the vector sum of the standard's example (question 3). The curve and tolerance rules are kept. "Not on the GSU" merges into section 2.3, rule 1 | The standard's example uses the vector sum; the arithmetic sum is the stricter option | 14; 6 note 4; `StudySettings.capabilitySum` (now `Option`); fixtures `v09-*`, `v16-option-5b-on-the-gsu` |
| 35 | Exclusions 6 and 7 | KEEP | In scope | 15 |
| 36 | Curve constants and presets to be verified | KEEP | D9 | 14.1 |
| 37 | Multiples of the CT rating | KEEP | Numerical method | 11.1 |
| 38 | A bus always ends a walk; relay between plant equipment and a line | REMOVE. Reachable: every line relay is evaluated; a relay on a Transmission line is taken out by an override of kind `notSubject` (`statementType = transmissionLine`), with `statement-on-only-path` as self-check | The walks are removed (point 56) | 5.4; 5.5 further rule 7; `non-export-line-without-bus`; fixtures `t16-*` |
| 39 | UAT classes decided with every UAT open | KEEP, widened: every UAT is open for all topology (section 2.1, item 4); register entry `uat-is-a-load` | One network in place of two | 5.5; fixture `t10c-paralleled-uats` |
| 40 | A custom curve is never read slower than its points | KEEP | Numerical method | 14.1 |
| 41 | Element summing inputs with different ratios: lowest effective ratio | NOT-SUPPORTED: `summed-inputs-different-ratio`. Summing inputs of equal ratio stays | A relay-specific scaling rule; the engineer models the element on one input and records the assumption | 11.4; diagnostic `summed-inputs-different-ratio`; fixtures `t12-*` |
| 42 | Migration from file format 1 | KEEP, retargeted to the new model (section 6.3 of this plan) | The owner has a build that writes format 1 files; a later build must open them | 20.3; `migrate.rs`; fixtures `project-v1.json`, `v1/*.json` (one file per case) |
| 43 | Relay location node by the smallest `g - u` | MERGE: the grid-side node of the cut; without a split the first node of `T` in file order (section 2.3, rule 6; section 3.2, rule 8) | A split gives the node; the other cases need no ranking | 5.3 |
| 44 | "At a unit" only when nothing but the unit and VTs | MERGE: section 2.3, row 8, "the unit alone" | Same test, made on the part behind | 5.4 rule 2 |
| 45 | Parallel GSUs as a current divider within 0.5 % of ratio | NOT-SUPPORTED: `parallel-gsu` when the in-service ratios differ. With equal ratios the options that need only the ratio are evaluated and the "b" options are `notAvailable` (`parallel-flow-not-determined`, kept, reworded). The current divider and the 0.5 % group are removed | The engineer draws one equivalent transformer or enters the voltage; nothing else about such a plant is undetermined | 8.5 ("transformers in parallel"); 10.1; `ParallelGroupUse`, `VoltageBasis.parallelGroup`, `TransformerFlow.share`; fixtures `v04-*`, `vb09-*` |
| 46 | Distance toward generation tested reversed; no stated direction: both ways | KEEP | Conservative; part of the characteristic test | 9.1, 12.1; `distance-orientation-not-stated` |
| 47 | No default for unit count, CT connection, 51V voltage unit, nominal voltage basis, distance offset | KEEP | Principle 9 | 19.3 |
| 48 | Shared UAT feeder: Option 13a over every transformer, marked | NOT-SUPPORTED: `shared-uat-feeder` | Option 13 is written for the UAT alone | 5.5 further rule 8; 9.4; `uat-feeder-shared`; fixture `v12-shared-uat-feeder` |
| 49 | `NotApplicable` is not reached through a defect | MERGE: the principle stays as a note of section 16.1. Its cases: a unit that reaches no grid (unconnected, or behind a device drawn open) is the Error `generating-unit-not-connected`; a unit behind a UAT is point 6; both are decided before the location rules | | 4.1, 5.5, 16.1 |
| 50 | A simulation is used only at the place it was taken | KEEP. `remoteEndOfLine` is required when, with the lines removed from the part behind, no GSU high-voltage terminal is reached from the cut; this needs no walk | Guards a reach 44 % too long (section 8.7) | 8.7; `Derivation.simulationLocation` |
| 51 | `EntityEvaluated` | KEEP, reached only by an override of kind `ownEvaluation`, where the tool gives no verdict (`NotSupported` or `Incomplete`) | D6 asks for a way out that is not a pass | 16.3 rule 5 |
| 52 | Entered configurations are not extended; Warning when the aggregate is never evaluated | KEEP | D2; the entered list is the engineer's approach | 7 items 10, 11 |
| 53 | Statements that take an element out need a basis and are counted separately | MERGE: override of kind `notSubject` (reason, reference, by and date required); `summary.notApplicableByStatement`; the result shows what the tool determines without the statement | | 4.3, 6, 16.1; `summary.notApplicableClaimed` |
| 54 | All CTs of one element in one voltage level | KEEP | A sum across a transformer is the current of no Element | 5.1; `summed-cts-different-voltage-level` |
| 55 | Neutral-lead CTs measure that unit alone | KEEP | Common at generator relays | 5.2 |
| 56 | Walk rules: open breaker, plant conductor, load and reactive device | REMOVE. Reachable: the application follows the sets of section 2.3 (register entry `application-by-ct-position`) and can be overridden | Largest rule set of section 5; replaced by set tests on `B`, `Z` and the part behind | 5.4 rules 1 to 9 and definitions; 4.3 (plant conductor); `line-on-generator-side`; `Derivation.walks`, `.onGsu`, `.atUnit`, `.appliedOnElement`, type `WalkEnd`; fixtures `vb07-*` |
| 57 | Two or more units on one node are not "a unit" | MERGE: section 2.3, rows 8 and 9. A cross-compound set is given the unit rows by an override of the application | | 5.4, 6 note 5 |
| 58 | Units of the calculation where several GSUs serve one zone; parallel group at the lowest ratio | KEEP the units of the calculation (needed for a three-winding GSU and for (b) and (f)). The parallel group goes with point 45 | | 8.5; 7 item 3 |
| 59 | The high-voltage side is port `hv` or `w1` | KEEP | Guards the UAT classes | 4.2; `transformer-winding-order` |
| 60 | 51V-R: the margin is that of the deciding comparison | KEEP | Numerical method | 10.2, 13.1 |
| 61 | File reading: repeated key, `null`, display values | KEEP | Robust interface | 20.2 |
| 62 | Kind and curve must agree; stand-alone 50 on the GSU high side is calculated and held for review | KEEP kind and curve. The stand-alone 50 merges into the derived-cell table of section 3.2 and receives a verdict with the mark "extends Table 1"; a supervisory element of a scheme that cannot trip on loss of communications is taken out by an override of kind `notSubject` | The guidelines state that instantaneous elements have the same loadability issue | 9.1, 9.3; `scheme`, `schemeBasis`, enum `SchemeRole`; `scheme-role-ignored`; fixture `v24-kind-and-curve-at-the-interconnection` |
| 63 | Exclusion 3 | KEEP. `Compliant` of the supervised element holds the exclusion, also when compliant by override (the exclusion result says so); `NotSupported`, `EntityEvaluated` and `NotApplicable` by statement do not | | 15 rules 8, 9 |
| 64 | Sign of the distance offset | KEEP | | 12.1 |
| 65 | A transformer without a role makes every connected element `Incomplete` | KEEP | | 4.2; `transformer-role-missing` |
| 66 | Acceptance: unknown code in `covers` | REMOVE. Not needed: the acceptance is removed and an own evaluation names no code | | 16.3 rule 7; `acceptance-code-unknown` |
| 67 | Fingerprint ignores swapped ends and bus ports | KEEP | | 21.2 |
| 68 | Hard ranges | KEEP, with the ranges of the override fields added (section 3.2, rule 9) | | 19.3 |
| 69 | Option 5b counts under D1 | KEEP | D1 | 10.3, 14.4 |
| 70 | Exclusions 1, 2, 4, 5 claimed, not verified; Exclusion 8 on the trip unit | KEEP | | 15 |
| 71 | Plausibility thresholds | KEEP | Self-check; no verdict changes | 18 |
| 72 | A three-winding GSU or collector transformer between relay and grid puts the element beyond Table 1 | REMOVE the review gate. The element is evaluated by section 8.6 and carries register entry `three-winding-star-equivalent`, which extends Table 1 | The owner asked for the three-winding model | 5.5 further rule 4; 8.6 item 7; `multi-winding-transformer`; fixture `t14-three-winding-gsu` |
| 73 | File format 2 is unreleased and changed in place | KEEP | | 20.1 |
| 74 | State of the work: engine and report not implemented | KEEP | | 18, 21.1; `engine-not-implemented` |

### 4.2 Count

| Decision | Points | Count |
| --- | --- | --- |
| KEEP | 1 to 3, 5, 9, 10, 14, 16 to 22, 24, 25, 27 to 30, 32, 35 to 37, 39, 40, 42, 46, 47, 50 to 52, 54, 55, 58 to 65, 67 to 71, 73, 74 | 49 |
| CHOICE | 4, 11, 33, 34 | 4 |
| NOT-SUPPORTED | 6, 13, 41, 45, 48 | 5 |
| REMOVE | 7, 23, 31, 38, 56, 66, 72 | 7 |
| MERGE | 8, 12, 15, 26, 43, 44, 49, 53, 57 | 9 |

Five of the points kept lose a part (3, 5, 9, 58, 62). In section 23 of the
rules the points that stay keep their numbers; the 21 that leave as rules of
their own (REMOVE, NOT-SUPPORTED, MERGE) are listed once at its end with
where each went.

### 4.3 Other rules, statuses, codes and fields that exist only for an arrangement outside the scope

Sections 4 to 18 of the rules, apart from what the points above already name.

| Section | Item | Decision | Reason | Touches |
| --- | --- | --- | --- | --- |
| 4.3 | `Line.exportOnly`, `Line.exportBasis`, class `transmissionLine`, rule 1 of 5.5, rule 5 of 16.1 | MERGE: override of kind `notSubject`, `statementType = transmissionLine`, on the element | A line is a conductor with a nominal voltage; whether a relay on it is subject is the engineer's statement | `line-declared-not-export-only`, `non-export-line-is-only-path` (becomes `statement-on-only-path`), `multiple-export-lines`; `LocationClass::TransmissionLine` |
| 4.3 | Plant conductor: a line on the generator side is passed through and its statement not read | REMOVE | No statement is left on a line | `line-on-generator-side` |
| 5.3 | Outcome `bothSidesReachGrid` evaluated on the generator side; "behind without a split" in general | NOT-SUPPORTED: `parallel-paths`; the search stays for the one case of section 2.3, rule 6 (point 11) | | `Derivation.split` keeps its three values |
| 5.4 | The whole section: the Element the relay is applied on, by walks | REMOVE (point 56); replaced by section 2.3 | | `Derivation.walks` and the fields named at point 56 |
| 5.5 | Rules 2 and 3 on a second, UAT-opened network | MERGE: one network with every UAT open (point 39) | | 5.5 |
| 5.5 | Further rules 2 and 3: `no-gsu-on-path`, `two-gsu-in-series` | KEEP as Errors of the derivation; a self-contained override sets them aside (section 3.2, rule 7) | Defects of the roles; the message says which role to change | 18; `DiagnosticInfo.derivation` |
| 5.5 | Further rule 5: parallel transformer paths at the lowest voltage | NOT-SUPPORTED: `parallel-paths`, `parallel-gsu` (points 11, 45) | | 5.5; 8.2 |
| 6 | Table and notes 1, 3, 4, 5 | MERGE: section 2.3. Note 1 stays for the 67; note 3 (`appliedOn` within the class) becomes the override of the application, any application, boundary by measured quantity | The owner's override | see section 3.5 |
| 7 | Item 6: proof that "all units in service" is the most restrictive case | REMOVE (point 3) | | 7; 10.1 |
| 8.1 | Interconnection nominal voltage taken first from "the line the relay is on (section 5.4)" | MERGE: "a `bus` in the relay location node; a `line` with a terminal in that node; a `grid` in that node; then along the path to the grid" | Section 5.4 is removed; the result is the same for every element on a line | 8.1 |
| 8.5 | Rule 3: several GSUs that are not a parallel group leave the "b" options unavailable | KEEP for equal in-service ratios (`parallel-flow-not-determined`); NOT-SUPPORTED for different ratios (point 45) | | 8.5 |
| 9.2 | † and x marks | MERGE: derived-cell table of section 3.2 (points 12, 13) | | 9.2 |
| 9.3 | Scheme roles | MERGE (point 62) | | 9.3; 16.1 rule 10 |
| 10.3 | `optionOverride` | MERGE: `elementOverride.option` | | 10.3 |
| 11.3 | Rule 4, verdict per ratio combination | REMOVE (point 31) | | 11.3 |
| 16.1 | Rules 4, 5, 8, 10: four statements with four pairs of fields | MERGE: override of kind `notSubject`; one status code | | `not-load-responsive-claimed`; four status codes |
| 16.1 | Rules 13, 14, 16, 17; status `ReviewRequired`; `calculatedStatus` | REMOVE; replaced by `NotSupported` and `WithoutOverride` | | 16.2, 17.1, 17.2 |
| 16.3 | Acceptance with `covers` | REMOVE; replaced by the override (points 51, 66) | | `acceptance-incomplete`, `acceptance-does-not-cover`, `acceptance-code-unknown`, `acceptance-not-needed` |
| 17 | `Summary.reviewRequired`, `.beyondTable1`, `.accepted`, `.notApplicableClaimed` | REMOVE; `Summary.notSupported`, `.compliantByOverride`, `.nonCompliantByOverride`, `.notApplicableByStatement`, `.extendedBeyondTable1` added | Principle 6 | 17.2 |
| 22 | Register as a list of ids per element | MERGE: basis record (section 3.4) | D8 extended | 22 |

Sections 12 to 15 hold nothing that exists only for an arrangement outside the
scope. They change only where they name a removed status, field or default
(section 13.1, the study setting and the Warning; section 14.3, the default
of the sum; section 15, rule 9).

### 4.4 Check against the safety property

Every change ends in a correct result by the simple rule, in a visible flag,
or in the engineer's documented override.

| Change | What prevents a silent pass or a silently wrong number |
| --- | --- |
| Application by the sets `B` and `Z` (section 2.3) | Asynchronous generation is decided by `B` against `Z` alone, so Option 5b is never in the cell of the relay that carries the plant, however the plant is drawn. Two fixtures of one plant (one symbol, feeder by feeder) assert the same application. `Derivation` reports `B`, `Z` and the row used. |
| Review gates removed for a three-winding GSU, a row of the nearest relay type, a hybrid sum away from the GSU, a stand-alone 50 | The verdict carries the mark "extends Table 1" beside the status; the entry is printed in full on the element page and first in the report; `summary.extendedBeyondTable1` counts the elements. |
| Element on one of several export paths evaluated for all connected generation | The limit is never less restrictive than a share; the mark "extends Table 1" and the basis entry of the choice are on the element. Under the other option the element is `NotSupported`. |
| No split anywhere else | `NotSupported`, `parallel-paths`. |
| Several GSU transformers on one generator zone | Equal ratios: the "b" options are `notAvailable` with a Warning that says why. Different ratios: `NotSupported`, `parallel-gsu`. No voltage is referred through a ratio the tool had to pick. |
| Ratio combinations removed | The verdict uses the installed ratio at once (owner's answer to question 5); `ct-ratio-mismatch` or `vt-ratio-mismatch` stay on the element, `ratio-mismatch-unverified` (Warning) is raised when the source of the installed ratio is `unverified`, and the basis record lists that source. No pass is shown without the Warning and the basis entry. |
| Open-device what-if removed | A unit that reaches no grid is an Error on every enabled element, never a silent reduction of generation. `open-device-bounds-element` names the device on every element whose part behind ends at it. The basis entry `switching-state-as-drawn` lists every device drawn open and is marked as selected by the engineer. |
| `exportOnly` removed | Every line relay is in the study until the engineer states otherwise. |
| Statement "not subject" | Reason, reference, by and date required; the result shows what the tool determines without the statement; `statement-on-only-path` warns for a Transmission-line statement on the only connection of generation; counted in `summary.notApplicableByStatement`. |
| Calculation override | Boundary by measured quantity; reason required, and a reference for every entered number; tool's value and entered value side by side with their ratio; `override-less-restrictive`; the criterion is labelled "margin of Table 1 included"; status text "(override)"; counted apart from the verdicts of the tool. |
| Self-contained override sets aside Errors of the derivation | The Errors stay in the diagnostics and under `withoutOverride`; an Error on the element's own record always decides a calculation; no entered value is ever ignored (`override-invalid`). |
| Own evaluation | Only where the tool gives no verdict; never `Compliant`; shown with the tool's status beside it; counted in `summary.entityEvaluated`. |
| Not supported | Never `Compliant`; ranks worse than `Compliant` in every roll-up. |
| More units than the bound, no configuration | `Incomplete` until configurations are entered; the one-action entry states what the engineer asserts by it. |
| Asynchronous resources in service together | Table 1 states the asynchronous criteria for the maximum aggregate at a fixed voltage; a hybrid element is evaluated with the resources in and out of service; entered configurations decide; register entry. |
| Every UAT open | A generating unit cannot stay unseen behind a UAT: every enabled element is flagged. |
| Choices | Typed fields; a wrong value does not load. Each entry reads "default of the software" or "selected by the engineer". `choice-changes-outcome` when the stricter reading of a method choice decides the option differently; `restraint-data-not-entered` when the stricter comparison could not be made. |
| Default of the Option 5b sum changed to the vector sum | It is the method of the standard's example. The arithmetic sum is still calculated and shown, and the Warning is raised when it would decide the option differently. |
| Iteration of the standard removed | The closed form is D5; the difference is 5 parts in a million on the standard's example; the register entry quotes it. |
| Unit-level field-forcing results no longer summed | The "c" option is `MissingInputs` until a simulation is entered on the element. |
| Engineer's notes | A note never replaces the software's statement; a note written for another state is printed as such. |
| Migration from format 1 | A statement of format 1 that took an element out, or chose its rows, is not carried over: the element is evaluated and a note says so. A migrated study can lose a result and never gains a pass (section 20.3). |

---

## 5. Compliance choices

Four choices, all study-wide. The default is the reading of the standard's
own text or worked example (the owner's brief: the least conservative, most
precise option the available information allows); the stricter reading is the
other option. The exception is the fourth choice, where the diagram allows
only one calculation and the other option is the flag.

| Id (stored in) | Question as the engineer reads it | Options | Default, and why | More conservative option | Affects |
| --- | --- | --- | --- | --- | --- |
| `restrained-overcurrent-voltage` (`study.restraintEvaluation`, point 33) | "A voltage-restrained overcurrent element (51V-R): which pickup is compared with the limit?" | `atFullVoltage`: the pickup setting at 100 % restraint voltage. `atCalculatedVoltage`: the effective pickup at the voltage of the option | `atFullVoltage`. Table 1 states the criterion for the pickup setting, and the Option 2a example of the Application Guidelines treats 50, 51 and 51V-R alike | `atCalculatedVoltage`: the restraint multiplier never exceeds 1 (example of section 10.2: pickup 45,000 A, limit 42,991 A, 0.90 per unit: +4.7 % against -5.8 %) | Options 2a, 2b, 2c, 5a; a 51V-R under Options 8a to 8c, 11, 13a, 13b, 15a, 15b, 18 |
| `capability-sum` (`study.capabilitySum`, point 34) | "Option 5b: how are the capabilities of the resources and reactive devices behind the element added?" | `vectorAtRatedPowerFactor`: complex powers added, each resource at its rated power factor, reactive devices as Reactive Power. `arithmetic`: the current magnitudes added | `vectorAtRatedPowerFactor`. It is the method of the standard's own Option 5b example (Eq. 71 to 76: 102.0 MW + j83.2 Mvar = 131.6 MVA, 3470 A; printed there as 3473 A from rounded values). This changes today's default (question 3) | `arithmetic`: 3690 A on the same example, 6.35 % higher; the upper bound, reached with every contribution in phase. Both sums stay in the result | Option 5b |
| `reactive-devices-with-synchronous` (`study.reactiveWithSynchronous`, point 4) | "Static or dynamic reactive devices behind an element that has only synchronous generation behind it: are they part of the criterion?" | `exclude`: left out. `addAt130Percent`: their rated Mvar is added as an asynchronous contribution with the 130 % margin, vector sum of section 9.4 | `exclude`. The rows for synchronous generation (Options 1 to 3, 7 to 9, 14 to 16) name no reactive device; Table 1 names them in the asynchronous rows only | `addAt130Percent` (review data, plant (b) with 20 Mvar on the generator bus: Option 8a rises from 7,704.9 A to 8,687 A) | Options 1a to 1c, 2a to 2c, 7a to 9c, 14a to 16b. With an asynchronous unit in service behind the element the devices are always included [Std]; that is not part of the choice |
| `parallel-export-paths` (`study.parallelExportPaths`, point 11) | "An element on one of several paths between the GSU and the Transmission system (two generator tie lines, a closed tie between blocks): which generation is it evaluated for?" | `allConnectedGeneration`: all generation connected to the element without passing a grid symbol, as with every other path out of service. `notEvaluated`: the element is flagged "not supported"; the engineer names the generation or the criterion by an override (a share, a simulated flow) | `allConnectedGeneration` (question 2). Figure 2 of the Application Guidelines places these relays under Options 14 to 19; from the one-line diagram alone it is the one criterion that can be calculated; it is never less restrictive than a share. The result extends Table 1 ([Std] Attachment 1, "Multiple Lines") and is marked | `allConnectedGeneration` | Options 14a to 19 for an element whose cut does not split (section 2.3, rule 6) |

Passages recorded in the catalogue (`ChoiceInfo.passage`): Table 1, column
"Pickup Setting Criteria" of Options 2a to 2c and 5a; Table 1, Option 5b, and
the Option 5b example of the Application Guidelines; Table 1, Options 1 to 3,
7 to 9 and 14 to 16, and Attachment 1, "Generators"; Attachment 1, "Multiple
Lines", and Figure 2 of the Application Guidelines.

Not made a choice, because one plain rule is enough and an input or the
override covers the rest:

- the method of the calculated voltage (point 23): the closed form stands
  (D5); the iteration of the standard differs in the sixth digit; a hand
  value is entered as `elementOverride.voltageKv`;
- the asynchronous MVA basis (point 1, input `reportedMva`) and the Real
  Power basis of a synchronous unit (input `electedMw`);
- the resistance of an impedance entered as Z only (D3): already a required
  selection per transformer, listed in the basis record;
- the stand-alone 50 at the interconnection (point 62): a verdict with the
  mark "extends Table 1"; a supervisory element is taken out by the
  engineer's statement;
- a programmed ratio that differs from an unverified installed ratio (point
  31): a verdict on the installed ratio at once, with the Warning
  `ratio-mismatch-unverified` and a basis entry (owner's answer to question 5).

---

## 6. What is deleted, merged and added

### 6.1 Deleted or merged

Rules (sections of `docs/architecture.md`):

- 4.1: unit behind a UAT left out with a basis (item 4); 4.3: the export-only
  statement and the plant conductor.
- 5.3: the `g - u` rule; "behind without a split" stays for section 2.3,
  rule 6 of this plan alone. 5.4: the whole section. 5.5: rules 1, 7 and 8,
  further rules 4 to 8, the second network.
- 6: the table and notes 3, 4 and 5, replaced by section 2.3 of this plan;
  note 1 stays for the 67.
- 7: item 6. 8.1: the reference to section 5.4. 8.5: the iteration of the
  standard and "transformers in parallel". 8.7: the summing of rule 3.
- 9.2: the † and x marks; 9.3: scheme roles. 10.3: `optionOverride` wording.
- 11.3: rule 4; 11.4: the effective ratio of summed inputs.
- 16.1: rules 4, 5, 8, 10, 13, 14, 16, 17; 16.3: the whole section.
- 22: rewritten as the basis record. 23: 21 of 74 points leave the list as
  rules of their own.

Statuses: `ReviewRequired` removed, `NotSupported` added; seven stay seven.
The procedure of section 16.1 goes from 18 rules to 14 (section 6.2 of this
plan).

Status codes (26 to 21): `beyond-table1`, `beyond-table1-not-calculated`,
`ratio-mismatch-unverified`, `not-load-responsive`,
`transmission-line-prc-023`, `does-not-trip-generator` and
`comm-supervisor-no-trip-on-loss` removed; `accepted-entity-evaluation`
renamed `own-evaluation`; `not-supported` and `not-subject-by-statement`
added.

Beyond-Table-1 codes: all 7 removed; 6 not-supported codes take their place
(section 3.3 of this plan).

Diagnostic codes (94 to 77; see section 0 of this plan). Removed, 25: `generation-behind-uat`,
`generation-behind-uat-no-basis`, `non-export-line-without-bus`,
`line-declared-not-export-only`, `non-export-line-is-only-path`,
`line-on-generator-side`, `alternate-configuration-not-evaluated`,
`generation-behind-open-device`, `multiple-export-lines`,
`synchronous-condenser-not-addressed`, `configuration-enumeration-limit`,
`all-units-configuration-only`, `applied-on-contradicts-location`,
`application-overridden`, `option-override-invalid`, `scheme-role-ignored`,
`trips-generator-flag-ignored`, `not-load-responsive-claimed`,
`acceptance-incomplete`, `acceptance-does-not-cover`,
`acceptance-code-unknown`, `acceptance-not-needed`,
`summed-inputs-different-ratio`,
`voltage-iteration-exact-used`, `restrained-pickup-below-limit`. Added, 8:
`override-invalid` (Error), `override-less-restrictive` (Warning),
`statement-on-only-path` (Warning), `choice-changes-outcome` (Warning),
`restraint-data-not-entered` (Info), `open-device-bounds-element` (Warning),
`basis-note-stale` (Warning), `user-assumption-incomplete` (Warning). Kept
with a new text: `generating-unit-not-connected` (also a unit behind a device
drawn open), `parallel-flow-not-determined` (text of section 2.5 of this
plan), `reactive-device-not-in-synchronous-criterion` (names the choice),
`ratio-mismatch-unverified` (text of section 0 of this plan).

Model fields removed, 16: `ProtectionElement.scheme`, `.schemeBasis`,
`.appliedOn`, `.appliedOnBasis`, `.tripsGenerator`, `.tripsGeneratorBasis`,
`.notLoadResponsive`, `.notLoadResponsiveReference`, `.optionOverride`,
`.acceptance` (10, replaced by the one field `elementOverride`);
`SyncGenerator.notCountedBasis`, `AsyncResource.notCountedBasis`,
`Line.exportOnly`, `Line.exportBasis`, `Breaker.normallyOpenBasis` (5);
`StudySettings.voltageIteration` (1). Types removed from the model:
`AppliedOn`, `SchemeRole`, `Acceptance`, `VoltageIteration`.

Result fields removed, about 30: `ElementResult.scheme`, `.tripsGenerator`,
`.calculatedStatus`, `.applicationSource`, `.applicationBasis`,
`.ratioAlternatives`, `.beyondTable1`, `.acceptance`, `.assumptions`;
`Derivation.walks`, `.onGsu`, `.atUnit`, `.applicationCandidates`,
`.appliedOnDerived`, `.appliedOnResolved`, `.appliedOnElement`;
`OptionResult.beyondTable1`, `.allUnitsOnly`, `.assumptions`;
`VoltageBasis.parallelGroup`; `TransformerFlow.share`;
`Summary.reviewRequired`, `.beyondTable1`, `.accepted`,
`.notApplicableClaimed`; `Evaluation.assumptions`;
`LocationClass::TransmissionLine`; `VoltageMethod::StandardOnePercent`. Types
removed: `WalkEnd`, `WalkEndKind`, `RatioAlternative`, `BeyondTable1Reason`,
`AcceptanceResult`, `ParallelGroupUse`, `ApplicationSource`. Catalogue:
`Catalog.beyondTable1`, `BeyondTable1Info`.

Fixtures (50 cases under `crates/engine/tests/fixtures/cases`).

- Deleted, 3, because the rule they test is gone and a neighbouring case
  holds what is left: `t12-summed-inputs-mismatch-on-x`,
  `t16-gsu-high-side-without-bus`,
  `vb09-parallel-gsu-ratios-within-tolerance`.
- Expected result changed, 23: `figure3-line-relays-two-grids` (evaluated
  for the plant, marked; taken out by the engineer's statement, with what the
  tool determines beside it), `t12-summed-inputs-different-installed-ratios`
  (`NotSupported`), `t14-three-winding-gsu` (verdict, marked),
  `t16-gsu-high-side-with-bus` (statement on the element;
  `statement-on-only-path`), `v04-parallel-gsu-transformers` ("b" options
  `notAvailable`, the others evaluated), `v04-parallel-gsu-different-taps`
  (`NotSupported`, `parallel-gsu`), `v06-relay-between-unit-and-gsu` (same
  options), `v09-option-5b-arithmetic-sum` and `v09-option-5b-vector-sum`
  (default of the sum; `choice-changes-outcome`),
  `v11-generating-unit-not-connected` (new message),
  `v11-open-device-and-unit-behind-uat` (`generation-behind-uat` on every
  element), `v12-shared-uat-feeder`, `v14-no-criterion-and-delta-cts`,
  `v16-option-5b-on-the-gsu` (the feeder relay with `B` equal to `Z` is
  `gsuAsync`, no Option 5b), `v17-statements-need-a-basis`,
  `v19-two-unverified-ratios` (a verdict on the installed ratios, +15.3 %, with
  the mismatch Warnings and `ratio-mismatch-unverified`; section 0 of this plan), `v24-kind-and-curve-at-the-interconnection`
  (verdict, marked), `v25-two-plants-on-one-grid` (verdict against 954.9 A,
  marked; no acceptance), `vb07-load-at-the-unit-terminals`,
  `vb07-two-units-on-one-node` (the 51V-R receives a verdict under 8a to 8c,
  marked), `vb07-walk-toward-the-gsu` (same application and the same
  4,111.7 A, found by the sets of section 2.3), `vb12-51vr-at-full-voltage`
  (Warning renamed), `vb18-twelve-feeders` (one case, no `allUnitsOnly`).
- Seven more, found when the expected results were written (30 of the 47
  in all). In three the expected result follows from the table of section
  2.3 of this plan and was not listed above: `t11-neutral-side-ct` (the
  51 between the bus of the unit and the GSU has the unit alone behind
  it: `syncGenerator`, Option 2a, in place of `gsuSync`, Option 8a; the
  same number), `v05-figure5-unit-terminal-with-tap` (the 67 on the
  neutral-side CTs receives a verdict under Options 9a to 9c; the 51V-R
  receives a verdict under Option 8a, marked) and
  `v08-unit-count-not-entered` (the one resource symbol is the whole
  generator zone: `gsuAsync`, Option 11, in place of Options 5a and 5b).
  In four the project received a second feeder, so that the case keeps
  what it tests, Option 5b at a feeder relay:
  `v01-custom-curve-above-last-point`,
  `v01-custom-curve-below-first-point`, `v10-capability-below-rated`
  and `v20-tolerance-not-entered`. With one resource symbol `B` equals
  `Z` (row 11 of section 2.3: `gsuAsync`, and Option 5b is in no cell);
  a second resource symbol on the collector bus, `res-2`, which is not
  behind the feeder relay, makes `B` smaller than `Z` (row 10:
  `asyncGenerator`, Options 5a and 5b). The same second feeder was added
  to `v09-option-5b-arithmetic-sum` and `v09-option-5b-vector-sum` of the
  list above: six projects in all.
- In the other 17 cases only names change. The `project` block of every
  remaining fixture and of `project-v2.json` is rewritten for the removed
  and new fields. `spec/examples/S1.json` to `S4.json` hold the worked
  examples of the standard and no project; the model change does not
  affect them.

Rough size, as an estimate: about 700 lines of the rules are removed and
about 400 are added (3242 to about 2950); diagnostic codes 94 to 77; status
codes 26 to 21; sixteen model fields and about thirty result fields go, four
model fields come; the two-step path "calculated, held for review, accepted"
disappears.

### 6.2 Added

*Where each part of this plan goes in the rules.* Section numbers of the
rules stay, so that references in the code, the fixtures and the review
scenarios keep their meaning.

| Rules | Content after the change |
| --- | --- |
| 1 | 1.1 Design principles (section 1 of this plan, first); 1.2 scope and applicability (today's section 1); 1.3 supported arrangements and what is outside (sections 2.1, 2.2, 2.5) |
| 5.3 to 5.6 | 5.3 the two sides and rule 6 of section 2.3; 5.4 the study network, the connectivity pass, the generator zone and the part behind (replaces the walks); 5.5 the classes as in the table of section 2.3; 5.6 with the choice in place of the study setting |
| 6 | The table and rules of section 2.3 |
| 7 | With section 2.4 (the combined cycle table as the worked example; the group of asynchronous resources; the required entry above the bound) |
| 9.2, 9.3 | The two tables of section 3.2 (families, derived cells); 9.3 is removed |
| 16 | 16.1 the procedure below; 16.2 status codes; 16.3 "Not supported" (section 3.3); 16.4 "The engineer's determination" (section 3.2) |
| 17.2 | The counting of section 3.2 |
| 22 | The basis record: 22.1 the register; 22.2 compliance choices (section 3.1, and section 5 of this plan); 22.3 selections made through inputs; 22.4 assumptions and notes of the engineer; 22.5 what the report prints |
| 23 | The points that stay, under their numbers, each naming its register id; at the end the 21 points that left and where each went |

*The procedure of section 16.1*, 14 rules, the first that applies. For an
element with an override that needs a reason the procedure is run twice:
without the override (the result is `withoutOverride`) and with it.

| # | Condition | Status | `statusCode` |
| --- | --- | --- | --- |
| 1 | `enabled` is false | `NotApplicable` (not counted in `summary.total`) | `element-disabled` |
| 2 | The override of the element is invalid (`override-invalid`), or one of its required fields is empty (section 3.2, rule 5) | `Incomplete` | `model-error`; `inputs-missing` |
| 3 | Override of kind `notSubject` | `NotApplicable` | `not-subject-by-statement` |
| 4 | Override of kind `ownEvaluation` (admissible when the procedure without it ends in `Incomplete` or `NotSupported`; otherwise `override-invalid`, rule 2) | `EntityEvaluated` | `own-evaluation` |
| 5 | An Error on the element's own record (its settings, kind, inputs, CTs, VTs, exclusion claim); or a current input cannot be resolved or has no CT | `Incomplete` | `model-error`; `inputs-missing` |
| 6 | An Error of the derivation concerns the element (section 18, scope rule 1), and the override is not self-contained | `Incomplete` | `model-error` |
| 7 | The reason `generation-behind-uat` is raised, and the override is not self-contained | `NotSupported` | `not-supported` |
| 8 | Row 1 of section 2.3, no application selected by an override | `NotApplicable` | `low-side-uat` |
| 9 | Row 5 of section 2.3, no application selected by an override | `NotApplicable` | `no-generating-unit-behind` |
| 10 | Direction rules of section 9.1 | `NotApplicable` | `directional-toward-generation`, `directional-away-from-uat` |
| 11 | The trip unit is non-adjustable, or an exclusion is claimed and holds (section 15) | `Excluded` | `exclusion-8`; `exclusion-1` to `exclusion-7` |
| 12 | A "not supported" reason is not lifted | `NotSupported` | `not-supported` |
| 13 | A claimed exclusion lacks a required statement or an input of its check; or the verdict of section 10.3 is `Incomplete` | `Incomplete` | `inputs-missing` |
| 14 | Otherwise | the verdict: `Compliant` or `NonCompliant` | `meets-option`, `does-not-meet-elected-option`, `meets-no-option` |

Notes: the engineer's statement and own evaluation (rules 3 and 4) come
before the Errors of rules 5 and 6, so that an element the tool cannot place
or read is never a dead end; `withoutOverride` shows the status and the
Errors the tool found. `NotApplicable` always carries a code that names the
rule, and a defect of the drawing never leads to it by the tool's own
determination: rules 6 and 7 come before rules 8 and 9 (point 49). Rules 8 to 10 need the class of the location; an element
without a class (row 3 of section 2.3 that rule 6 there does not evaluate,
and no application selected by an override) passes on to rule 11. An election
inside the derived cell (section 3.2, rule 6) is not an override in this
table.

*Model.* `ElementOverride`, `OverrideKind`, `StatementType`, `EnteredLoad`,
`ParallelExportPaths`, `UserAssumption`, `BasisNote`;
`ProtectionElement.elementOverride`; `StudySettings.parallelExportPaths`, the
three other fields of `StudySettings` as `Option`; `Project.assumptions`,
`Project.basisNotes`; `Application` moves from the result to the model.

*Result.* `Status::NotSupported`; `NotSupportedReason`; `OverrideResult`,
`OverriddenField`, `OverrideField`, `WithoutOverride`; `BasisEntry`,
`BasisKind`, `BasisSource`, `EngineerNote`; `ElementResult.notSupported`,
`.overrideResult`, `.basis`, `.extendsTable1`; `OptionResult.basis`,
`.enteredCriterion`; `CalcStep.basis`; `Derivation.zoneUnitIds`,
`.applicationRule`; `DeviceResult.byOverride`;
`ExclusionResult.supervisedByOverride`; `Summary.notSupported`,
`.compliantByOverride`, `.nonCompliantByOverride`,
`.notApplicableByStatement`, `.extendedBeyondTable1`; `Evaluation.basis`,
`.orphanNotes`.

*Catalogue.* `choices` (`ChoiceInfo`, `ChoiceOption`, enum `ChoiceId`);
`notSupported` (`NotSupportedInfo`, enum `NotSupportedCode`);
`basisInputs` (`BasisInputInfo`); `featureRequestSentence` and the constant
`FEATURE_REQUEST_CONTACT`; `DiagnosticInfo.derivation`;
`Assumption.extendsTable1`; the two tables of section 3.2 as data
(`families`, `derivedCells`), so that the interface limits the option list of
an override from the same table the engine checks; the register entries of
section 3.4.

*Field paths* (section 19): `study.restraintEvaluation`,
`study.capabilitySum`, `study.reactiveWithSynchronous`,
`study.parallelExportPaths`, `elementOverride.*`, `assumptions[<id>].*`,
`basisNotes[<entry>]`; hard ranges of section 3.2, rule 9.

*Fixtures*, 21 new, 68 in all. Until the engine exists a fixture is the
project and the expected result under the rules; its numbers are calculated
by a script that is independent of the engine and are checked against the
walk-throughs of the review.

- Scope, one per arrangement, each with relays at every location of section
  2.2: `scope-a-single-unit`, `scope-b-1x1-shared-bus`,
  `scope-c-1x1-separate-gsu`, `scope-d-common-hv-bus`,
  `scope-e-separate-interconnections`, `scope-f-2x1` (the six configurations
  of section 2.4 entered), `scope-g-asynchronous-one-symbol`,
  `scope-g-asynchronous-by-feeder` (the same plant; the same application at
  the main transformer and no Option 5b in its cell, capability curve
  entered), `scope-h-hybrid-shared-bus`, `scope-h-hybrid-separate-gsu`,
  `scope-three-winding-gsu-two-units`.
- Mechanisms: `m01-two-export-lines-all-generation` (Figure 2, default of
  the choice, marked), `m02-two-export-lines-override` (the choice set to
  `notEvaluated`; `unitsBehind` by override; expected limits),
  `m03-self-contained-override-without-gsu` (a unit with no transformer of
  role `gsu` on its path: "Compliant (override)" with
  `withoutOverride.status = Incomplete`), `m04-override-21-at-uat` (entered
  criterion and voltage; labelled as entered), `m05-override-across-families`
  (an overcurrent option for a distance element: `override-invalid`),
  `m06-own-evaluation`, `m07-not-subject-on-only-path`,
  `m08-unit-behind-open-breaker` (Error on every element, in place of a
  silent reduction), `m09-basis-record` (a default, a selection, a user
  assumption, a note that is current, one that is stale and one whose entry
  is gone), `m10-reactive-devices-choice` (both options).
- The scope fixtures are shipped through `example_projects()` as starting
  templates.

*Tests.* `scope_arrangements_need_no_flag_and_no_override` (for each scope
fixture: no "not supported" reason, no override, no Error, and the
application and options per relay location as in sections 2.3 and 2.4);
basis keys per element on every fixture, parts 1 to 5 of section 3.4; section
23 and the register in step (every kept point that affects a number or a
verdict names a register id or a choice, and every register id is named by a
point); every option of Table 1 in exactly one family and every derived cell
inside its family; every choice with exactly one default and one typed
field; the release check of the feature-request contact;
`study_defaults_follow_the_owner_decisions` rewritten against
`catalog().choices`; the tests of the format 1 migration retargeted.

*Interface and report* (not part of the batches of section 6.4 of this
plan): dialog
"Compliance choices"; section "Engineer's determination" in the element
dialog; panel "Basis"; display of "Not supported" with the way forward and
the feature-request sentence; report section "Basis of the study".

### 6.3 File format

The schema version stays 2. Version 2 has not been released and is changed in
place (section 20.1, point 73); files written by earlier builds of version 2
exist only as fixtures and examples, which are rewritten.

Format 1 stays readable: the owner has a build of the editor that writes
format 1 files, and a later build must open them (point 42). The step from
version 1 (section 20.3, `migrate.rs`) is kept and retargeted. Its principle
stands: the migrated file means what version 1 read, or a note says where it
does not; a study can lose a result by migration and never gains a pass. Only
these rows of the table of section 20.3 change:

| Version 1 | Version 2 after this plan |
| --- | --- |
| `study.voltageIteration` (`converged`, `standardOnePercent`) | not carried over. For `standardOnePercent` a `migration-note`: the closed form is used |
| `study.restraintEvaluation` absent | `atCalculatedVoltage`, as today (what version 1 did); the basis record then shows it as selected |
| element `optionOverride` | `elementOverride` of kind `calculation` with that `option` (an election; a reason is asked for only when the option is outside the cell the tool derives) |
| element `appliedOn` other than `auto` | not carried over; `migration-note` on the element: the tool now determines the application from the position of the current transformers; set an override with the application if another is meant |
| element `tripsGenerator = false` | not carried over; note: the element is evaluated until "not subject to PRC-025" is recorded on it |
| element `scheme` (supervisor of a communication scheme) | not carried over; note as above. `distanceSupervisor` becomes a claim of Exclusion 3, as today |
| `line` with `exportOnly = false` | not carried over; note on every element with CTs on a terminal of the line: evaluated until "not subject to PRC-025" is recorded on it |

Every row that is "not carried over" moves the element toward being
evaluated, never out of the study. All other rows of section 20.3 stand
(relay inputs, tap changers, curves, defaults written out). The fixtures
`project-v1.json` and `v1/a-` to `j-` stay; their expected results follow the
table. Each row that is new has a case file of its own beside them (`v1/k-`
onward); the test `every_v1_case_is_tested` holds the list.

### 6.4 Order of application

Four batches, one after the other. Each ends with `cargo test` passing for
the workspace default members (`crates/engine`, `crates/report`). The
calculation engine is not implemented (point 74), so no evaluation code
changes. A table of the rules that a test keeps in step with the catalogue
(section 18 against `catalog().diagnostics`; every code documented in the
rules) is written in its final form in batch 1, together with its code table.

1. *Rules and closed code sets.* Owns `docs/architecture.md` in full
   (sections 1 to 23, to the layout of section 6.2 of this plan). Owns the
   code tables of `crates/engine/src/catalog.rs` (`DiagnosticCode`,
   `StatusCode`, `NotSupportedCode` in place of `BeyondTable1Code`) and
   `Status` in `result.rs`; a model or result type changes in this batch only
   as far as a removed or renamed code or status forces it. Owns the code and
   status names in the `expected` blocks of the fixtures, the deletion of the
   three fixtures, the code tests of `crates/engine/src/tests/mod.rs`, and
   the one enum value of `crates/report/src/lib.rs` that names the removed
   section.
2. *Model, file format and migration.* Owns `crates/engine/src/model/*.rs`
   (new and removed fields and types; `Application` moved),
   `migrate.rs` (section 6.3 of this plan), `fingerprint.rs`, the field
   specifications and field paths of `catalog.rs`, the `project` block of
   every fixture, `project-v2.json`, `project-v1.json` and `v1/*.json` with
   their tests, the project sample of
   `crates/engine/src/tests/samples.rs`. `spec/examples/S1.json` to
   `S4.json` hold no project and are not changed.
3. *Result contract and catalogue content.* Owns `crates/engine/src/result.rs`
   (section 6.2 of this plan, "Result", and the removals of section 6.1), the
   content of `catalog.rs` (choices with their defaults, the not-supported
   table, `basisInputs`, families and derived cells, the register entries,
   `featureRequestSentence`), `lib.rs` (`evaluate` returns the study-level
   part of the basis record while the engine is not implemented), the
   evaluation sample of `samples.rs`, and the tests of the catalogue
   (defaults, families, section 23 against the register, the release check
   of the feature-request contact).
4. *Fixtures, tests and bindings.* Owns the `expected` blocks that change
   (30 cases, section 6.1 of this plan), the 21 new fixtures and `example_projects()`, the fixture
   tests (`case_fixtures_follow_the_contract`, the scope test, the basis
   keys), `docs/calculation-basis.md` where it names removed machinery, the
   generated TypeScript bindings (`crates/engine/bindings`, copied to
   `app/src/engine/bindings` by `scripts/gen-types.mjs`), and the renames the
   application needs for its type check and unit tests (`app/src/model/status.ts`
   and its test, `app/src/test/fixtures.ts`, `app/src/shell/StatusBar.tsx`,
   `app/src/results/ResultsPanel.tsx`, `app/src/boot.ts`, `app/src/store/ui.ts`,
   `app/src/store/evaluation.test.ts`, `app/src/styles/app.css`). No new
   interface is built in this batch.

Batches 1 to 3 regenerate `crates/engine/bindings` as a by-product of
`cargo test`; the copy into the application waits for batch 4, so that the
application is adapted once.

---

## 7. What does not change

- Numerical methods: nominal voltage, ratio chain and taps (sections 8.1 to
  8.3; in 8.1 only the reference to section 5.4 is replaced); transformer
  impedance and typical X/R (8.4, D3); calculated voltage of a two-winding
  GSU by the closed form (8.5, D5); three-winding star equivalent (8.6, D4);
  the voltage of every option (8.8); load and limit formulas (9.4); strict
  comparison and margin (10.2); settings conversion (11.1, 11.2); the
  distance characteristic test (12); 51V-R and 51V-C (13); time
  characteristics, tolerances and the Option 5b test (14); exclusions (15);
  the numerical policy of section 9.4.
- Worked examples of the standard as tests: `spec/examples/S1.json` to
  `S4.json` and the checks quoted in the rules (Option 1b: 0.999615 per unit;
  Option 14b: 26.04 ohm secondary; Option 5b: 3470 A by the vector sum, now
  the default, and 3690 A by the arithmetic sum).
- Result contract outside the fields named in section 6: `Quantity`, missing
  inputs with field paths, `CalcStep` (one field added), plot data,
  fingerprint, report interface.
- The self-checks: closed code sets, the catalogue and the rules kept in step
  by tests, no silent default (principles 9 and 10).

Owner decisions:

| Decision | State |
| --- | --- |
| D1 verdict | Unchanged. The elected option is `elementOverride.option`; inside the derived cell it needs no reason and is not counted as an override. Option 5b counts (point 69). |
| D2 operating configurations | Unchanged for entered configurations, which still decide and are not extended. Reshaped for none entered, in two places: asynchronous resources are in or out of service together (question 4), because Table 1 states their criteria for the maximum aggregate; above the bound of 8 the configurations are a required entry in place of the "all units only" proof (point 3). Reactive devices and loads are still not credited in a calculated voltage. |
| D3 complex impedance | Unchanged. The resistance selection for an impedance entered as Z only is listed in the basis record. |
| D4 three-winding GSU | Unchanged. Its result is no longer held for review; it carries the mark "extends Table 1" (point 72). |
| D5 closed-form low-side voltage | Unchanged, and now the only method: the iteration of the standard's example is removed (point 23). |
| D6 cells without a criterion | Reshaped (question 1). Before: calculated cases beyond the rows were held as `ReviewRequired` until accepted, and cells without a criterion became `EntityEvaluated` after acceptance. Now: cases the tool calculates receive a verdict with the mark "extends Table 1" and a basis entry; cells without a criterion are `NotSupported` until the engineer sets an override or records an own evaluation; neither of those is counted as a pass determined by the tool. Reason: the guidance asks for a flag, an override and documentation in place of a gate, and asks for the three-winding model. |
| D7 simulation results as inputs with provenance | Unchanged. Unit-level results are no longer summed (point 26). A criterion or a voltage entered in an override needs its reference in the same way. |
| D8 assumptions register | Extended into the basis record (section 3.4 of this plan): the register is its software part; choices, selections made through inputs, overrides, exclusions and the engineer's assumptions and notes are added. |
| D9 licence, platform, presets | Unchanged. |

Consequences that are stated here and not asked, because the guidance or an
earlier decision settles them:

- An element the tool cannot calculate, for which the engineer records an own
  evaluation, is shown as "Evaluated by the engineer" and is never counted as
  compliant (D6).
- A verdict that rests on the engineer's override is shown as "(override)"
  and counted apart from the verdicts of the tool (principle 6).
- A relay on one of several GSU transformers in parallel is flagged and is
  evaluated through an override; the tool does not divide a flow between
  transformers.
- A unit is taken out of service by an operating configuration. A unit cut
  off from the grid by a breaker drawn open is an Error, not a smaller plant.
- Files of format 1 stay readable (section 6.3 of this plan).
- Today's default of the Option 5b sum (arithmetic) gives way to the vector
  sum of the standard's example, by the owner's brief for defaults; it is
  part of question 3.

---

## 8. Questions for the owner

Answered by the owner on 2026-12-13: questions 1 to 4 as the default, question
5 the other way, and the contact supplied. Section 0 of this plan holds the
answers and what they change; the questions are kept below as they were asked.

1. Elements the tool calculates beyond the literal rows of Table 1 (a
   three-winding GSU; a row written for another relay type that measures the
   same quantity, such as a 51V-R on the GSU; a stand-alone 50 at the
   interconnection; a hybrid sum away from the GSU) receive a verdict with the
   mark "extends Table 1" and an entry in the basis record, with no
   acceptance step. Agreed? Default applied: yes (this reshapes D6).
2. A relay on one of several export lines (Figure 2 of the Application
   Guidelines): evaluated for all the generation connected to it, marked
   "extends Table 1", unless the engineer selects otherwise; or flagged "not
   supported" until the engineer names the generation by an override. Which
   is the default? Default applied: evaluated for all connected generation.
3. The defaults of the three method choices follow the standard's own text or
   worked example, with the stricter reading as the other option: a 51V-R
   compared at full restraint voltage; Option 5b by the vector sum (3470 A on
   the standard's example, where today's default gives 3690 A); reactive
   devices left out of a criterion for synchronous generation only. Agreed?
   Default applied: yes.
4. With no operating configuration entered, asynchronous resources are taken
   in or out of service together: an asynchronous plant is one case, a hybrid
   plant is the combinations of its synchronous units with the resources in
   and out. Agreed? Default applied: yes. If not, every feeder symbol is
   combined as D2 says, and above 8 symbols a configuration must be entered.
5. A programmed CT or VT ratio differs from an installed ratio that is marked
   "unverified": no verdict until the engineer states the source of the
   installed ratio (afterwards a verdict on the installed ratio, with a
   Warning); or a verdict at once, with the Warning? Default applied: no
   verdict until the source is stated.

Pending, not a question: the contact for feature requests. It is one constant
(`FEATURE_REQUEST_CONTACT`, section 3.3 of this plan); while it is empty no
sentence is shown, and the release check fails.

---

## 9. Review record

Two reviews of the draft (F: for the owner; PE: as a protection engineer) and
the notes of the orchestrator (N). Where they pulled in opposite directions
the safety property decided first, then the owner's preference for a flag or
a choice over a new rule.

| Id | Decision | Reason |
| --- | --- | --- |
| F1 | applied | Asynchronous generation is decided by `B` against `Z` alone (section 2.3, rows 10 and 11, rule 1); the 67 keeps the GSU rows (rule 2); two fixtures of one plant. |
| F2 | applied in part | The connectivity pass and the Error for a unit that reaches no grid are in (section 2.1, item 5). `generation-behind-uat` stays a "not supported" reason, raised on elements: it is the owner's own example of a flag with a feature request; no reason of study scope is left. |
| F3 | applied | A self-contained override is evaluated from the element's settings and instrument transformers alone; an own evaluation is admissible on `NotSupported` and on `Incomplete` (section 3.2). |
| F4 | applied in part | The software's statement is always printed and a note never replaces it. `writtenFor` and one Warning stay: the plan must say what happens to a note when the selection changes, and a note printed as current beside another selection would contradict the statement. |
| F5 | applied | Selections made through inputs are entries of the basis record, from a closed list; every `CalcStep` carries its register ids; the fixtures assert parts 1 to 5. |
| F6 | applied | Verdicts by override are counted apart and shown in every roll-up; an election inside the derived cell is not an override; Exclusion 3 holds on a supervised element compliant by override, and says so. |
| F7 | applied | "Not subject" is a kind of the one override record, with one status code, and the result shows what the tool determines without it. |
| F8 | applied | Asynchronous resources are in or out of service together when no configuration is entered; put to the owner as question 4 because it narrows D2. |
| F9 | rejected | The owner has a build that writes format 1 files (note N3). The migration stays and is retargeted (section 6.3 of this plan). |
| F10 | applied | The voltage-method choice and the iteration are removed; a choice is listed where it affected a result or was selected; `choice-changes-outcome` for the two choices whose readings are both calculated today; typed `Option` fields in place of a list of strings. |
| F11 | applied | With equal in-service ratios the reason is on the "b" options only; `NotSupported` only when the ratios differ (section 2.3, rule 5). |
| F12 | applied | `origin` and `extendsTable1` on every basis entry; the mark beside the status; `summary.extendedBeyondTable1`; question 1 asks only for the mark in place of the gate. |
| F13 | applied | The feature-request sentence is shown in the interface only, not for `no-table1-criterion`, and is empty until the contact is supplied; "Add assumption" on a way forward that changes the model; an override can be copied to other elements. |
| F14 | applied | Two families by measured quantity; no generation-type check when a criterion is entered; `by` and `date` pre-filled; an entered criterion is labelled as such. |
| F15 | applied in part | Five questions in place of four. The mark (1) and the asynchronous resources (4) as proposed; format 1 is settled by N3; the Option 5b default follows the owner's brief (N1) and is confirmed within question 3; the defaults of the two added choices and the unverified ratio are asked. |
| F16 | applied | Eleven scope fixtures, one test over them, and the same files as starting templates. |
| PE-01 | applied | As F1; `vb07-walk-toward-the-gsu` keeps `gsuAsync` and 4,111.7 A. |
| PE-02 | applied | A unit that reaches no grid is an Error on every enabled element; `open-device-bounds-element` on every element whose part behind ends at a device drawn open. |
| PE-03 | applied | Class, relay location node, nominal voltage, voltage and simulation after a lifted `parallel-paths` reason are defined (section 3.2, rule 8); section 8.1 no longer refers to section 5.4; Figure 2 is a fixture in both readings. |
| PE-04 | applied | `statement-on-only-path` (Warning) for a Transmission-line statement on the only connection of generation. |
| PE-05 | applied | Section 2.3, rule 2: a 67 between one unit and its GSU is reported under Options 9a to 9c. |
| PE-06 | applied | A reference is required for an entered criterion or voltage; the fields are named `criterionMw` and `criterionMvar`; `override-less-restrictive` where the tool has its own value. |
| PE-07 | applied | The way forward states the impedance of the parallel combination on one MVA base, with the 0.9316 and 0.9996 per unit example. |
| PE-08 | applied | `shared-uat-feeder` is also lifted by Option 13b with a usable measurement and the reason that the current was measured at these CTs. |
| PE-09 | applied | As F10: not a compliance decision. |
| PE-10 | applied | A mismatch against an unverified installed ratio is a missing input until the source is stated; one rule in place of the combinations; question 5. |
| PE-11 | applied | As F6 and F12; the statement of an entry that extends Table 1 is printed in full on the element page. |
| PE-12 | applied | The one-action entry says what the engineer asserts; the basis entry says that only the entered configurations were evaluated; section 2.4 says which configuration governs a unit relay on a shared GSU. |
| PE-13 | applied | A 67 under Options 13a and 13b is in the list of rows of the nearest relay type. |
| PE-14 | applied | `restraint-data-not-entered` (Info) when the comparison at the voltage of the option could not be made. |
| N1 | applied | Defaults follow the standard's text or worked example; the Option 5b sum defaults to the vector sum; every option states whether it is the more conservative one. |
| N2 | applied | Two choices added, each one rule: `reactive-devices-with-synchronous` (the existing setting) and `parallel-export-paths` (the search of section 5.3, kept for the interconnection only; transformers in parallel stay flagged). Four choices in all; their defaults are questions 2 and 3. |
| N3 | applied | As F9. |
| N4 | applied | Five questions, each on what a user sees or a result says; the contact is a pending item. |
| N5 | applied | Smallest forms: one override record with three kinds, typed fields for the choices, one Warning for stale and orphan notes, no second calculation for the two added choices; the scope fixtures are kept. |

