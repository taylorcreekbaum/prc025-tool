# PRC-025 Loadability Studio: engineering assumptions and compliance choices

This file is generated from the catalogue of the engine. Do not edit it by hand. The design rules, section 22.6, say how it is written anew. They are the file docs/architecture.md in the repository of the tool.

## 1. What this document is and how to read it

The tool evaluates the settings of load-responsive protective elements against PRC-025-2, Attachment 1, Table 1. The user chooses the compliance approach. The tool calculates it and documents it.

This document is the register of what the tool assumes and of what it leaves to the user to choose. It is written for the user who prepares a study and for the auditor who reads it.

State of this build: The calculation engine is not implemented in this build; no element is evaluated. This document states the rules that the calculation follows.

The document has eight parts:

- Part 1, What this document is and how to read it: the words, the kinds of basis and the marks that the other parts use.
- Part 2, Compliance choices: the points that the standard leaves open and that the user decides for the whole study.
- Part 3, Assumptions of the software: every assumption and method of the tool, by topic.
- Part 4, What is recorded from the inputs: the inputs that the report lists as selections of the user.
- Part 5, What the tool does not evaluate: the arrangements outside the scope of the tool, and what the user can do then.
- Part 6, The override of the user: how the user replaces what the tool determines for an element.
- Part 7, Assumptions and notes of the user: what the user adds in their own words, and where it is printed.
- Part 8, Confirmation and recommendations: what the user confirms before a report is issued, and the separate document with the limits for settings that are not compliant.

### Words used

- The tool is the calculation engine with its interface. The software means the same.
- The user is the person who works with the tool. The tool does not assume that the user is an engineer.
- Table 1 is Table 1 of PRC-025-2, Attachment 1. An option is a row of Table 1, from Option 1a to Option 19.
- An element is one protective element of a relay or of a trip unit.
- A generating unit is a synchronous unit or an asynchronous resource of the diagram. One asynchronous resource symbol may stand for many identical units: one symbol for a feeder, or one for the whole plant.
- The Real Power basis of a synchronous unit is the gross MW capability reported to the Transmission Planner, or the higher Real Power that the user elected in its place. The MVA basis of an asynchronous resource is the larger of its aggregate nameplate and the capability reported to the Transmission Planner.
- An application is the group of rows of Table 1 that is used for an element. Part 6 lists the nine applications.
- The criterion is the Real Power and the Reactive Power of a row of Table 1, with the 115 %, 130 % or 150 % of the row included. The limit is the setting limit that follows from the criterion and the voltage: an impedance for a distance element, a current for an overcurrent element, and a voltage for the voltage control setting of a 51V-C under Options 3 and 6.
- The relay location is the place of the current transformers of the element. Behind the element is the part of the plant that these current transformers separate from the Transmission system.
- An operating configuration is a set of generating units that are in service together. The tool forms the operating configurations, and the user de-selects those that do not occur.
- GSU is the generator step-up transformer, and UAT is the unit auxiliary transformer. CT is a current transformer, and VT is a voltage transformer.
- Relay types are named by their device numbers: 21 phase distance, 50 and 51 phase overcurrent, 67 directional phase overcurrent, 51V-R voltage-restrained overcurrent and 51V-C voltage-controlled overcurrent. L, S and I are the long-time, short-time and instantaneous elements of a low-voltage trip unit.

### The four kinds of basis

Every assumption and every option of a compliance choice names its basis. There are four kinds:

- "Text of the standard" marks a rule that the requirement, Attachment 1 or Table 1 of PRC-025-2 states.
- "Worked example" marks a convention taken from the worked examples of the standard, the example calculations of its Application Guidelines.
- "Engineering judgement" marks a rule chosen for the tool where the requirement, Attachment 1 and Table 1 are silent or do not decide the point. A passage of the Application Guidelines that is no example calculation does not change this kind: the reference cites it.
- "Choice of the user" marks what the user selected or entered in the study.

The first three are the basis of what the software states. The fourth is the basis of what the user selected or entered, and it appears in the report of a study. Count over the 51 assumptions of part 3: 4 text of the standard, 5 worked example, 42 engineering judgement.

### The effect on the result

Every assumption and every option of a compliance choice states its effect on the result. The effect is stated relative to the literal text of the standard. Where that text is silent, it is stated relative to the method of the worked example of the standard:

- Conservative: the tool is stricter than the text or the example. It gives the more restrictive setting limit, or it withholds a pass.
- Neutral: the assumption has no effect on the setting limit. Neutral is also given where the standard has neither a text nor a worked example to compare with.
- Less conservative: the tool gives the less restrictive setting limit.

Count over the 51 assumptions of part 3: 15 conservative, 35 neutral, 1 less conservative.

### The mark "extends Table 1"

Attachment 1 states that Table 1 does not directly address every arrangement, for example multiple-winding transformers and multiple lines. Where the tool calculates beyond the literal rows of Table 1, the element receives its verdict and carries the mark "extends Table 1". No review step follows: the verdict stands, and the entry says on what it rests.

An entry of this document extends Table 1 when, by the entry, the element is evaluated although no row of Table 1 is written for its relay type at its location or for its arrangement. These entries do:

- Part 3, entry 22: Three-winding GSU or collector transformer
- Part 3, entry 29: Row written for another relay type
- Part 3, entry 30: Hybrid vector sum away from the GSU
- Part 2, choice 2.4, option "All connected generation"

An entry that only says how a quantity inside a written row is obtained is not marked. Examples are the ratio chain, the flow for the calculated voltage and the reactive devices added at 130 %. Its effect says in which direction it acts.

The report shows the mark beside the status of the element, in the summary and on the page of the element. It also counts the verdicts that extend Table 1.

### References

A reference names the passage of the standard first, where there is one. It then names the section of the design rules of the tool, in the form "design rules, section 8.5". The design rules are the file docs/architecture.md in the repository of the tool. A decision of the owner of the tool is cited in the form "design decision D2".

### Nothing changes silently

Every choice, selection made through an input, override, exclusion and assumption in effect is part of every result and of the report. Each is marked as a default of the software or as selected by the user, with its basis. A value that is not entered is a missing input: no input has a silent default.

An assumption of the software is changed where its line "How to change" points: by an input, a compliance choice, an operating configuration or an override. Its text is not edited. The user adds wording to it by a note, and the statement of the software is always printed with the note (part 7).

The count of compliant elements holds only the verdicts that the tool determined itself. A result that rests on an override, a statement or an own evaluation is counted apart (part 6).

This document lists every assumption of the software. The report of a study prints those that were applied to at least one element, with those elements.

## 2. Compliance choices

Where the standard leaves a point open and practice differs, the user chooses. There are four compliance choices. Each holds for the whole study. None is selected for one element: the instrument for one element is the override (part 6).

The default is the reading of the text of the standard or of its worked example. The stricter reading is the other option. The exception is choice 2.4: there the diagram allows one calculation only, and the other option is the flag "not supported".

For choice 2.2 both readings come from the Application Guidelines of the standard. The default is the method of their example calculation. The stricter option is the literal reading of their text for Option 5b. The passage of the choice cites both.

A choice that the user has not entered takes its default, and the report marks it "default of the software". An entered choice, also one equal to the default, is marked "selected by the user". The dialog "Compliance choices" marks the option with the effect conservative as "more conservative".

For two of the choices the tool calculates both readings, whichever is in effect. It raises a warning on the element in this case:

> The outcome of an available option of the element, met or not met, differs between the two readings of a compliance choice (the voltage at which a 51V-R pickup is compared; the sum of the capability under Option 5b); the verdict is that of the reading in effect and the message gives the outcome under each.

### 2.1 A voltage-restrained overcurrent element (51V-R): which pickup is compared with the limit?

- Where the standard leaves it open: Table 1, column Setting Criteria of Options 2a to 2c and 5a.
- Options of Table 1 that the choice acts on: 2a, 2b, 2c, 5a, 8a, 8b, 8c, 11, 13a, 13b, 15a, 15b and 18.

**First option: The pickup setting at 100 % restraint voltage (the default)**

The pickup setting is compared with the limit.

- Basis: worked example
- Effect: neutral

**Second option: The effective pickup at the voltage of the option (the more conservative option)**

The pickup times the restraint multiplier at the voltage of the option is compared with the limit.

- Basis: engineering judgement
- Effect: conservative

**Why this is the default**

The default is "The pickup setting at 100 % restraint voltage". Table 1 states the criterion for the pickup setting. The example calculation for Option 2a of the Application Guidelines, pages 67 and 68, treats 50, 51 and 51V-R alike.

**What the more conservative option changes**

The restraint multiplier never exceeds 1. Example of the design rules, section 10.2: pickup 45000 A, limit 42991 A, restraint multiplier 0.90 at 0.90 per unit voltage. The effective pickup is 40500 A, and the margin of +4.7 % becomes -5.8 %.

### 2.2 Option 5b: how are the capabilities of the resources and reactive devices behind the element added?

- Where the standard leaves it open: Table 1, Option 5b; Application Guidelines, Option 5b, page 42 (the total current capability is summed); and the example calculation for Option 5b, pages 79 and 80, which adds the complex powers.
- Options of Table 1 that the choice acts on: 5b.

**First option: Vector sum at rated power factor (the default)**

The complex powers are added, each resource at its rated power factor, the reactive devices as Reactive Power.

- Basis: worked example
- Effect: neutral

**Second option: Arithmetic sum (the more conservative option)**

The current magnitudes are added.

- Basis: engineering judgement
- Effect: conservative

**Why this is the default**

The default is "Vector sum at rated power factor". It is the method of the standard's own example calculation for Option 5b (Application Guidelines, pages 79 and 80, Eq. 71 to 76: 102.0 MW + j83.2 Mvar = 131.6 MVA, 3470 A; printed there as 3473 A from rounded values).

**What the more conservative option changes**

On the same example the arithmetic sum gives 3690 A, 6.35 % higher. It is the upper bound, reached with every contribution in phase. It can fail an element that the vector sum passes, and never the reverse.

The text of the Application Guidelines for Option 5b, page 42, speaks of summing the total current capability. The arithmetic sum is the literal reading of that text.

### 2.3 Static or dynamic reactive devices behind an element that has only synchronous generation behind it: are they part of the criterion?

- Where the standard leaves it open: Table 1, Options 1 to 3, 7 to 9 and 14 to 16, and Attachment 1, Generators.
- Options of Table 1 that the choice acts on: 1a, 1b, 1c, 2a, 2b, 2c, 7a, 7b, 7c, 8a, 8b, 8c, 9a, 9b, 9c, 14a, 14b, 15a, 15b, 16a and 16b.

**First option: Left out (the default)**

Reactive devices behind an element with only synchronous generation in service are not part of the criterion.

- Basis: text of the standard
- Effect: neutral

**Second option: Added at 130 % (the more conservative option)**

The rated Reactive Power of reactive devices behind an element with only synchronous generation in service is added as an asynchronous contribution with the 130 % margin, by the vector sum of the design rules, section 9.4.

- Basis: engineering judgement
- Effect: conservative

**Why this is the default**

The default is "Left out". The rows of Table 1 for synchronous generation (Options 1 to 3, 7 to 9 and 14 to 16) name no reactive device. Table 1 names reactive devices in the rows for asynchronous generation only.

**What the more conservative option changes**

Example: the unit of the standard's examples (903 MVA, 0.85 power factor, 700 MW, 20.81 kV under Option 8a) with reactive devices of 20 Mvar on its bus. The limit of Option 8a rises from 42991 A to 43609 A, by 1.4 %.

### 2.4 An element on one of several paths between the GSU and the Transmission system (two generator tie lines, a closed tie between blocks): which generation is it evaluated for?

- Where the standard leaves it open: Attachment 1, Multiple Lines, and Figure 2 of the Application Guidelines, pages 26 and 27.
- Options of Table 1 that the choice acts on: 14a, 14b, 15a, 15b, 16a, 16b, 17, 18 and 19.

**First option: All connected generation (the default and the more conservative option)**

The element is evaluated for all generation connected to it without passing through the Transmission system, as with every other path out of service.

- Basis: engineering judgement
- Effect: conservative
- Mark: extends Table 1

**Second option: Not evaluated**

The element is flagged "not supported". The user names the generation or the criterion by an override.

- Basis: text of the standard
- Effect: neutral

**Why this is the default**

The default is "All connected generation". Figure 2 of the Application Guidelines, pages 26 and 27, places these relays under Options 14 to 19. From the one-line diagram alone it is the one criterion that can be calculated. It is never less restrictive than a share.

**What the more conservative option changes**

The default is itself the more conservative option. The diagram allows one calculation only, and the other option is the flag.

## 3. Assumptions of the software

Every rule that the tool adds to the text of the standard, and every convention it takes from the worked examples, is an entry of this register. The register has 51 entries in nine topics.

Each entry gives the assumption in full sentences, and then four lines:

- Basis: one of the kinds of basis of part 1.
- Reference: the passage of the standard, where there is one, and where the design rules state the assumption.
- Effect: conservative, neutral or less conservative, as part 1 defines them.
- How to change: the input, the compliance choice or the override that changes the assumption. "Fixed" means that no input and no compliance choice changes it.

By an entry marked "extends Table 1" an element is evaluated although no row of Table 1 is written for it (part 1).

**Topics**

- 3.1 Scope and topology: entries 1 to 6
- 3.2 Generation and operating configurations: entries 7 to 14
- 3.3 Voltage: entries 15 to 27
- 3.4 Options and criteria: entries 28 to 36
- 3.5 Settings and ratios: entries 37 to 40
- 3.6 Distance elements: entries 41 to 42
- 3.7 Voltage-dependent overcurrent: entry 43
- 3.8 Time characteristics and capability: entries 44 to 47
- 3.9 Exclusions: entries 48 to 51

### 3.1 Scope and topology

#### 1. One switching state

One switching state of the plant is studied, the state as drawn. A breaker drawn open is open and every other device is closed. No other state is evaluated.

- Basis: engineering judgement
- Reference: Design rules, section 1.2, item 5, and section 5.4, item 1
- Effect: neutral
- How to change: The drawing: a breaker is drawn open or closed. Another switching state is another study.

#### 2. A unit auxiliary transformer is a load

Wherever the tool follows the connections of the plant, a unit auxiliary transformer (UAT) is open. Its windings are not joined, and it is a load at each of its terminals. No generating unit is reached through it.

- Basis: engineering judgement
- Reference: Design rules, section 4.2, and section 5.4, item 1
- Effect: neutral
- How to change: The role of the transformer.

#### 3. Application by the position of the CTs

On the generator side of the GSU the rows of Table 1 are chosen by what the current transformers of the element carry. The generating units behind the current transformers are compared with all the units whose output enters the GSU. Where the units behind are synchronous, the rows of the generating unit (Options 1 to 3) are used in three cases: the current transformers are on the neutral lead of a unit, they carry one unit alone with no transformer, load or reactive device behind them, or they carry only a part of the units that enter the GSU. In every other case the rows of the GSU (Options 7 to 9) are used.

Where the units behind are asynchronous, the rows of the generating unit (Options 4 to 6) are used when the current transformers carry only a part of the units that enter the GSU, and the rows of the GSU (Options 10 to 12) when they carry all of them. The relay type does not decide, with one exception. A directional overcurrent element (67) at a synchronous unit that is the only unit on its GSU is evaluated under Options 9a to 9c, the rows of Table 1 that name the 67 on the generator side of the GSU.

- Basis: engineering judgement
- Reference: Design rules, section 6, rows 8 to 11 and rules 1 and 2
- Effect: neutral
- How to change: An override of the element with the application (design rules, section 16.4).

#### 4. CTs on the neutral lead

Current transformers on the neutral lead of a generating unit measure that unit and nothing else. The unit is the generation behind the element.

- Basis: engineering judgement
- Reference: Design rules, section 5.2
- Effect: neutral
- How to change: The drawing: where the current transformers are connected.

#### 5. Elements outside Table 1 by their location

An element receives the status "Not applicable" in two cases. In the first it is on the low-voltage side of a unit auxiliary transformer. In the second no generating unit and no high-voltage terminal of a unit auxiliary transformer is behind its current transformers. Nothing is calculated for such an element.

- Basis: engineering judgement
- Reference: Applicability 4.2 (Facilities); Application Guidelines, Options 13a and 13b, page 48 (relays on the low-voltage side of a unit auxiliary transformer); design rules, section 6, rows 1 and 5, and section 16.1
- Effect: neutral
- How to change: The drawing, or an override of the element with the application (design rules, section 16.4).

#### 6. Elements outside Table 1 by their direction

An element other than a distance element that is directional toward the generating units receives the status "Not applicable". At a unit auxiliary transformer an element that is directional away from the transformer receives it as well. The direction is the one entered for the element. Nothing is calculated for such an element.

- Basis: engineering judgement
- Reference: Table 1, column Relay Type (directional toward the Transmission system); Application Guidelines, pages 25 and 27 (a relay directional toward the generator); design rules, section 9.1, and section 16.1
- Effect: neutral
- How to change: The direction entered for the element.

### 3.2 Generation and operating configurations

**The record entry "Operating configurations"**

The basis of every study holds one entry "Operating configurations". It is no entry of this register, because it holds what was in effect in the study. The report prints it in a group of its own (part 7.3).

The tool forms the operating configurations itself, and every one of them is evaluated unless the user de-selects it. The user says which unit runs only when at least one of certain other units is in service: the steam turbine of a combined cycle names its combustion turbines. The tool infers no such dependence from the kind of a unit, so a steam unit that runs on its own names nothing. A unit that depends on others is never taken in service without one of them.

Units that are tied by such entries form a group, and the tool lists every state of the group: for a 2x1 combined cycle the three simple-cycle states, the two 1x1 states and 2x1. A unit that is tied to no other is a group of its own. The asynchronous resources of the plant are one group, in service or out of service together. Where the plant has several groups, each of them has one more state, out of service.

For each element the tool combines the states of the groups that are relevant to it. The units relevant to an element are the units behind it and, for a calculated voltage, the units of that calculation. States that are the same for those units are evaluated once, and the result names the states that such a configuration also stands for.

A group holds at most 8 units, and an element is evaluated for at most 256 combinations. Above 256 combinations the element is incomplete until the user de-selects states, and the tool selects no reduced set of its own. The page of the operating configurations then offers one action: it de-selects the state out of service of every group that is relevant to the element. The action is the user's de-selection and is recorded as one.

A dependence that names what is no synchronous generating unit, or that ties more than 8 units into one group, is an error. While it stands no operating configuration is formed and the elements with generation behind them are incomplete. The entry then says "No operating configuration was formed: a unit dependence is invalid."

A state that the user de-selects is not evaluated. It stays in the study and is printed in the report as "not evaluated", with the reason that the user gave. The entry then says "Only the operating configurations left selected by the user were evaluated."

Each synchronous unit in service is taken at its Real Power basis. The user can enter a lower Real Power for a unit in a configuration in which the unit cannot reach its reported capability, such as the steam turbine of a 2x1 plant that runs as a 1x1. The entry needs a reference that says where the value is reported or documented, and the report prints it as the user's entry. The Reactive Power criterion is not changed by it, because Table 1 forms it from the nameplate rating.

Attachment 1 forms the criterion from the maximum gross Real Power capability that is reported to the Transmission Planner. The tool cannot check whether a unit can reach that capability in a configuration: it records the entered value as the user's statement. Where such a value was used in a configuration that is evaluated, the entry of the record also says "A Real Power entered by the user was used in place of the Real Power basis of a unit."

The entry is marked "selected by the user", and its basis is the choice of the user, while a dependence is in effect, a state is de-selected or an entered Real Power is applied. With none of these it is marked "default of the software", and its basis is engineering judgement (design decision D2).

A de-selection, its reason and an entered Real Power are kept when the plant changes, wherever the configuration still exists. An entry whose configuration no longer exists is not applied and is kept in the file: the tool raises a warning and removes nothing by itself. The states are then evaluated, at the full Real Power basis.

The tool adds no configuration in place of one that is de-selected, and it uses an entered Real Power as entered. It raises a warning on the element in this case:

> None of the operating configurations evaluated for the element has every generating unit behind it in service at its full Real Power basis, because configurations are de-selected or a Real Power was entered by the user; the message says which.

Entry 13 below says which configuration decides an option.

#### 7. MVA basis of an asynchronous resource

The MVA basis of an asynchronous resource is the larger of its aggregate nameplate and the capability reported to the Transmission Planner.

- Basis: engineering judgement
- Reference: Attachment 1, Generators (the aggregate maximum complex power capability reported to the Transmission Planner); Table 1, Options 4, 5a, 10 to 12 and 17 to 19 (the maximum aggregate nameplate MVA); design rules, section 4.1, item 3
- Effect: conservative
- How to change: The reported capability, the unit nameplate rating and the number of units of the asynchronous resource.

#### 8. Real Power and Reactive Power of an asynchronous resource

The criterion of an asynchronous resource is formed at its MVA basis and its rated power factor. The Real Power is the MVA basis times the rated power factor. The Reactive Power is the MVA basis times the sine of the power factor angle, taken as supplied to the system. The rated Reactive Power of the reactive devices behind the element is added to it.

- Basis: worked example
- Reference: Table 1, Options 4 and 5a (at rated power factor); Application Guidelines, example calculations for Options 4 and 5a, pages 75 to 79; design rules, section 4.1, item 3, and section 9.4
- Effect: neutral
- How to change: The rated power factor of the asynchronous resource.

#### 9. Synchronous condenser

A synchronous condenser is treated like a static reactive device. It contributes its rated Reactive Power and is no generating unit. The standard does not name it.

Table 1 includes any static or dynamic reactive power devices in the rows for asynchronous generation, and the tool takes the condenser as such a device. The Reactive Power criterion of a synchronous generating unit, 150 % of its nameplate MW, is not applied to it.

- Basis: engineering judgement
- Reference: Table 1, Options 4, 5a, 5b, 10 to 12 and 17 to 19 (static or dynamic reactive power devices); design rules, section 4.1, item 6
- Effect: neutral
- How to change: The rated Reactive Power of the device. A higher value is entered where the machine is to count for more than its rating.

#### 10. Reactive devices in every configuration

A reactive device has no in-service state. Where reactive devices are part of the criterion, every device behind the element enters at its rated Reactive Power in every operating configuration, whichever units are in service.

- Basis: engineering judgement
- Reference: Table 1, Options 4 and 5a (including the Mvar output of any static or dynamic reactive power devices); design rules, section 5.6, and section 7, item 11
- Effect: conservative
- How to change: The rated Reactive Power of the reactive device, or the drawing.

#### 11. Plant load is not subtracted

Loads are never subtracted from the generation behind an element. The auxiliary load supplied through a unit auxiliary transformer is not subtracted either. The criterion is formed from the gross capability of the generating units behind the element.

- Basis: text of the standard
- Reference: Table 1, Options 7a and 14a (100 % of the aggregate generation gross MW reported to the Transmission Planner); design rules, section 4.1, item 7 (design decision D2)
- Effect: neutral
- How to change: Fixed. A criterion net of load is entered in an override of the element, with its reason (design rules, section 16.4).

#### 12. Units in service at their full criterion

In every operating configuration each unit in service is taken at its full Reactive Power criterion and, unless the user entered another Real Power for it in that configuration, at its full Real Power basis, all at the same time. A Real Power that the user entered for a synchronous unit in one configuration is used in that configuration alone and is listed with its reference. It is the user's statement that the unit cannot reach its reported capability in that configuration, and the criterion is then lower than at the reported capability.

- Basis: engineering judgement
- Reference: Attachment 1, Generators (the maximum gross Real Power capability reported to the Transmission Planner); Table 1, Options 7a to 9c and 14a to 16b (the aggregate generation); design rules, section 7, item 6 (design decision D2)
- Effect: conservative
- How to change: The Real Power entered for a unit in an operating configuration. Which units are in service together is changed by the operating configurations.

#### 13. The most restrictive configuration governs

Every option is calculated for every operating configuration that is evaluated for the element. The result of the option is that of the configuration with the smallest margin. It is not always the configuration with the most units in service. An option is met only when it is met in every one of these configurations.

An option that cannot be calculated in one of them is not available. A configuration that the user de-selected is not evaluated, and the tool adds none in its place. A warning says when none of the configurations evaluated has all units behind the element in service at their full Real Power basis, the generation that Table 1 names.

- Basis: engineering judgement
- Reference: Table 1, Options 7a to 9c and 14a to 16b (the aggregate generation); design rules, section 7, items 10 and 14, and sections 10.1 and 10.2 (design decision D2)
- Effect: conservative
- How to change: The operating configurations of the study.

#### 14. Asynchronous resources as one group

The asynchronous resource symbols of a plant are taken in service or out of service together, as one group. Every operating configuration of the synchronous units is evaluated with the group in service and with the group out of service, unless the user de-selects one of the two. A configuration with only a part of the resources in service is not evaluated.

- Basis: engineering judgement
- Reference: Table 1, Options 4, 5a, 10 to 12 and 17 to 19, which state the asynchronous criteria for the maximum aggregate nameplate MVA; design rules, section 7, item 3
- Effect: neutral
- How to change: Fixed. The group as a whole is kept in service, or taken out of service, by the operating configurations. Where a part of the resources runs alone, the voltage of that case is entered in an override of the element (design rules, section 16.4).

### 3.3 Voltage

#### 15. Nominal voltage

The nominal voltage of Table 1 is the system nominal voltage entered in the drawing. It is never the rated or tap voltage of a transformer winding. For a relay on the generator side of the GSU it is the nominal voltage entered at the high-voltage terminals of the GSU.

For a relay on the Elements that connect the GSU to the Transmission system it is the nominal voltage entered at the relay location. Option 13a is the exception: Table 1 writes it for the winding nominal voltage of the unit auxiliary transformer.

- Basis: worked example
- Reference: Table 1, column Bus Voltage; Application Guidelines, example calculations, input values, page 57, and Option 2a, pages 67 and 68; design rules, section 8.1
- Effect: neutral
- How to change: The nominal voltage entered for the bus, the line or the grid symbol. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).

#### 16. Ratio chain

The voltage at a relay on the generator side of the GSU is referred through the in-service ratio of every transformer between the relay and the GSU, the GSU included. The voltage rise across the transformers between the relay and the GSU is neglected, which gives the lower voltage. Table 1 names the GSU turns ratio only.

A line or a cable has no impedance in the tool. No voltage drop and no loss is calculated along it.

- Basis: engineering judgement
- Reference: Table 1, column Bus Voltage (the turns ratio of the generator step-up transformer); design rules, sections 4.3, 8.2 and 8.5
- Effect: conservative
- How to change: The rated voltages and the tap changer data of the transformers. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).

#### 17. On-load tap changer

An on-load tap changer on the GSU is taken at the tap that gives the lowest generator bus voltage, as Attachment 1 requires. The tool treats an on-load tap changer on a transformer between the relay and the GSU in the same way: it is taken at the end of its range that gives the lowest voltage at the relay. The standard does not state this for such a transformer.

- Basis: text of the standard
- Reference: Attachment 1, Transformers (the tap that results in the lowest generator bus voltage); design rules, section 8.3, item 3
- Effect: conservative
- How to change: The on-load tap changer data of the transformer.

#### 18. No on-load tap changer unless entered

A transformer for which no on-load tap changer is entered is taken to have none. Its ratio is formed from the rated voltages, or from the in-service tap voltage of a stated de-energised tap changer.

- Basis: engineering judgement
- Reference: Design rules, section 8.3, items 1, 2 and 5
- Effect: neutral
- How to change: The on-load tap changer data and the de-energised tap changer data of the transformer.

#### 19. Per-unit convention of the calculated voltage

For a calculated voltage the impedance of the GSU is used as entered, on its own MVA base. The voltage bases are the system nominal voltage on the high side and that voltage times the in-service ratio on the low side. No correction is made for the difference between winding voltage and nominal voltage.

- Basis: worked example
- Reference: Attachment 1, Transformers (the nameplate impedance at the nominal turns ratio); Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65; design rules, section 8.5 (per-unit system)
- Effect: neutral
- How to change: Fixed. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).

#### 20. Flow for the calculated voltage

The flow through the GSU for a calculated voltage is that of every unit in service whose output leaves the plant through that transformer, whether the unit is behind the element or not. Synchronous units enter at their Real Power basis, with 150 % of their nameplate MW as Reactive Power. Asynchronous resources enter at their MVA basis and rated power factor.

The 115 % or 130 % margin is not applied. Reactive devices and loads are not credited.

- Basis: engineering judgement
- Reference: Table 1, Options 1b, 2b, 7b, 8b and 9b (the calculated generator bus voltage; the method of the standard is written for one unit behind one transformer); design rules, section 8.5 (flow; transformers and units of the calculation), and section 7, item 7 (design decision D2)
- Effect: neutral
- How to change: The operating configurations of the study. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).

#### 21. Closed form of the calculated voltage

The calculated voltage of a two-winding GSU is the exact solution of the voltage equation, in closed form. The iteration of the standard's own example is not used. That iteration starts at 0.95 per unit and stops below 1 % change. On the Option 1b example of the standard the closed form gives 0.999615 per unit and that iteration gives 0.999610 per unit.

The standard prints 0.9998 per unit there, from rounded intermediate values. At the largest load the transformer can carry the two solutions of the equation fall together, and beyond it there is none. The tool gives no voltage at that load, beyond it, or within about one part in a million below it, where the computer arithmetic no longer gives the voltage reliably. The option is then not available.

- Basis: engineering judgement
- Reference: Application Guidelines, example calculations for Options 1b and 7b, pages 61 to 65 (the iteration); design rules, section 8.5 (method and limiting load; design decision D5)
- Effect: neutral
- How to change: Fixed. A hand value is entered as the voltage in the override of the element (design rules, section 16.4).

#### 22. Three-winding GSU or collector transformer (extends Table 1)

A three-winding GSU or collector transformer between the relay and the Transmission system enters the voltages of the element by its in-service ratio. For a calculated voltage it enters by its star equivalent, with the winding toward the Transmission system held at 0.85 per unit. Attachment 1 states that a multiple-winding transformer is "not directly addressed by the criteria in Table 1".

- Basis: engineering judgement
- Reference: Attachment 1, Transformers (generators connected to a multiple-winding transformer); design rules, sections 8.2 and 8.6 (design decision D4)
- Effect: neutral
- How to change: An override of the element with the option and the voltage at the relay location (design rules, section 16.4).

#### 23. Typical X/R of a transformer

Where the user selects the typical X/R for an impedance entered as Z only, the ratio is read from the medium curve of IEEE C37.010-2016, Figure 30. That figure shows a band between a low and a high curve, and the IEEE standard names no typical value within it. Reading the medium curve is a choice of the tool. At 5, 20, 100 and 400 MVA the low curve reads about 5.3, 8.6, 20.7 and 35.3, the medium curve 11.0, 18.0, 32.3 and 46.7, and the high curve about 17.0, 25.3, 43.9 and 57.0.

A lower X/R gives a higher calculated voltage. The curve is read at the MVA base times a multiplier for the cooling class, by linear interpolation in the logarithm of the MVA. The multiplier is 1.67 for the cooling class ONAN, 1.33 for ONAF below 16 MVA and 1.25 from 16 MVA, and 1.00 for OFAF. It refers the base to the forced-oil-and-air rating of the transformer, which is 1.67 times its self-cooled rating.

The class to select is the one to which the MVA base belongs. That is ONAN for the self-cooled rating and ONAF for the first forced-cooled rating. It is OFAF for the highest rating of a transformer with two forced-cooled stages, whatever the nameplate calls that stage, and for a transformer that has forced cooling only, such as ODAF or OFWF. The curve is not meant for a dry-type transformer or for one built with a special impedance.

For these the resistance is entered, or pure reactance is selected. Outside 2.5 to 500 MVA the end value is held. The curve is for 60 Hz. The tool read the 24 points of the curve from the published figure, with an accuracy of about 0.2 in X/R; the IEEE standard gives the curve as a figure and tabulates no values.

The figure was read twice, independently, and the two readings agree within 0.12. The points are typical values and not data of the transformer. The user who selects the typical X/R for a transformer accepts them for it.

The document of the engineering assumptions and compliance choices of the tool prints the points, so that they can be checked against the figure, and the result shows the MVA at which the curve was read and the X/R used for every transformer that uses it. With a resistance the calculated voltage is higher than with a pure reactance, the method of the standard's example: by 0.2 % on that example. The current limit is then 0.2 % lower and the impedance limit 0.4 % higher.

- Basis: engineering judgement
- Reference: Attachment 1, Transformers (the nameplate impedance); Application Guidelines, example calculations for Options 1b and 7b, page 62 (Eq. 13, the impedance used as a reactance); IEEE Std C37.010-2016, clause 5.3.2, Table 23 (page 87), Table 25 (page 88) and Figure 30 (page 89); design rules, section 8.4 (design decision D3)
- Effect: less conservative
- How to change: The impedance of the transformer: the resistance and the reactance, or the impedance and the X/R ratio, are entered. Pure reactance gives the lowest calculated voltage.

**The points of the curve**

These are the points that the tool read from the medium curve of the figure. A transformer is read at its MVA base times the multiplier of its cooling class, and between two points on a straight line in the logarithm of the MVA.

| MVA, forced-oil-and-air rating | X/R at 60 Hz |
| --- | --- |
| 2.5 | 9.5 |
| 3 | 9.9 |
| 4 | 10.3 |
| 5 | 11.0 |
| 6 | 11.5 |
| 7.5 | 12.2 |
| 10 | 13.6 |
| 12 | 14.6 |
| 15 | 16.1 |
| 20 | 18.0 |
| 25 | 19.8 |
| 30 | 21.3 |
| 40 | 23.7 |
| 50 | 25.8 |
| 60 | 27.5 |
| 75 | 29.5 |
| 100 | 32.3 |
| 125 | 34.5 |
| 150 | 36.4 |
| 200 | 39.5 |
| 250 | 41.9 |
| 300 | 43.8 |
| 400 | 46.7 |
| 500 | 48.4 |

#### 24. Simulation result and the Real Power basis

A simulation result is used only when the Real Power before field forcing entered with it is at or above the Real Power basis of the synchronous units in service behind the element. For a synchronous unit that basis is the elected capability where one is entered, otherwise the reported gross capability; where the user entered a Real Power for the unit in an operating configuration, it is that value in that configuration. The Application Guidelines name the capability reported to the Transmission Planner as the initial condition. A result taken at a lower Real Power is not used, and the option is not calculated.

- Basis: engineering judgement
- Reference: Application Guidelines, Synchronous Generator Simulation Criteria, page 32; design rules, section 8.7
- Effect: conservative
- How to change: The simulation result and its Real Power before field forcing.

#### 25. Field-forcing result of one unit

A field-forcing result entered on a synchronous unit is used for an element only in a configuration in which that unit is the only synchronous unit in service behind the element. It is used only where no transformer lies between the relay and the unit. Results of several units are never added to one another.

- Basis: engineering judgement
- Reference: Design rules, section 8.7, rule 3 (design decision D7)
- Effect: neutral
- How to change: A simulation result entered on the element.

#### 26. Place of a simulation result

A simulated Reactive Power and voltage are used only at the place where they were taken. For Options 14b, 15b and 16b that place is the high side of the GSU when the high-voltage terminal of a GSU is reached from the current transformers of the element without passing through a line. Otherwise it is the remote end of the line. An override that applies an option of the other side of the GSU to the element does not change the place: the result is one taken where the relay is.

- Basis: engineering judgement
- Reference: Table 1, Options 14b, 15b and 16b (the simulated line voltage at the relay location); Application Guidelines, example calculations for Option 14b, pages 100 to 103; design rules, section 8.7 (place of the relay)
- Effect: neutral
- How to change: The location stated for the simulation result. A result for the other place is entered as such.

#### 27. Voltage in a hybrid application

In a hybrid application, with synchronous and asynchronous generation combined, the bus voltage of the option for synchronous generation is used in every operating configuration. Attachment 1 requires that voltage where both types are combined. The tool keeps it in a configuration in which only asynchronous units are in service behind the element, where the option for asynchronous generation alone would use 1.0 per unit.

- Basis: engineering judgement
- Reference: Attachment 1, Generators (synchronous and asynchronous generator types combined); design rules, section 9.4
- Effect: conservative
- How to change: The operating configurations of the study, or an override of the element with the application (design rules, section 16.4).

### 3.4 Options and criteria

#### 28. How a limit is formed

All quantities are those of a balanced three-phase load. Voltages are line-to-line and powers are three-phase. The current limit is the apparent power of the criterion divided by the product of the square root of 3 and the voltage of the option. The impedance limit is the square of that voltage divided by the apparent power of the criterion, at the angle of the criterion.

- Basis: worked example
- Reference: Application Guidelines, example calculations for Options 1a and 2a, pages 59, 60, 67 and 68; design rules, sections 8 and 9.4
- Effect: neutral
- How to change: Fixed.

#### 29. Row written for another relay type (extends Table 1)

The option is calculated by a row of Table 1 that is not written for the relay type of the element at its location. It is the row of the nearest relay type or location, whose measured quantity is the same. A directional overcurrent element (67) uses Options 2a to 2c, 5a and 5b at a generating unit, and Options 13a and 13b at a UAT. A voltage-restrained overcurrent element (51V-R) uses Options 8a to 8c and 11 at the GSU, Options 13a and 13b at a UAT, and Options 15a, 15b and 18 on the Elements that connect the GSU to the Transmission system.

A voltage-controlled overcurrent element (51V-C) at the GSU uses Options 3 and 6, written for the generating unit. A trip unit element on those Elements uses Options 15a, 15b and 18. An instantaneous overcurrent element on those Elements uses Options 15a, 15b and 18 (a 50) or Options 16a, 16b and 19 (a 67), which name it only as the supervisory element of a communication-assisted scheme.

- Basis: engineering judgement
- Reference: Design rules, section 9.2, table of the rows written for another relay type
- Effect: neutral
- How to change: An override of the element with another application or option, or a statement that the element is not subject to the standard (design rules, section 16.4).

#### 30. Hybrid vector sum away from the GSU (extends Table 1)

A relay on the generator side of the GSU can have synchronous and asynchronous generation behind it and carry only a part of the generation that enters the GSU. The generation behind such a relay is added by the vector sum. Attachment 1 gives that sum for the GSU and for the Elements that connect it to the Transmission system.

- Basis: engineering judgement
- Reference: Attachment 1, Generators (synchronous and asynchronous generator types combined); design rules, section 6, rule 3, and section 9.4
- Effect: neutral
- How to change: An override of the element with the application, the generating units or the criterion (design rules, section 16.4).

#### 31. Trip unit elements

The long-time, short-time and instantaneous elements of a low-voltage trip unit are evaluated under the rows of the phase overcurrent relays (50 and 51). Attachment 1 states that the relay type column also covers trip unit designations. No row names them.

- Basis: engineering judgement
- Reference: Attachment 1, Table 1 (the second column, with the trip unit designations L, S and I); design rules, section 9.2, note 4
- Effect: neutral
- How to change: An override of the element with the option (design rules, section 16.4), or the statement that the trip unit is non-adjustable (Exclusion 8).

#### 32. Several UATs behind one set of CTs

Where the current transformers of an element carry several unit auxiliary transformers, the limit of Option 13a is 150 % of the sum of their rated currents. The limit of Option 13b is 150 % of the sum of their measured currents.

- Basis: engineering judgement
- Reference: Table 1, Options 13a and 13b; design rules, section 9.4
- Effect: neutral
- How to change: An override of the element with Option 13a and the criterion (design rules, section 16.4).

#### 33. UAT measurement and the Real Power basis

A measured UAT current is accepted for Option 13b only when it was taken at or above the Real Power basis of the generating units entered as associated with the UAT. For a synchronous unit that basis is the elected capability where one is entered, otherwise the reported gross capability. For an asynchronous resource it is the MVA basis times the rated power factor.

- Basis: engineering judgement
- Reference: Table 1, Option 13b; design rules, section 9.4
- Effect: conservative
- How to change: The measurement and the associated generating units entered on the unit auxiliary transformer.

#### 34. Strict comparison

A setting equal to its limit does not pass. Table 1 says "shall be set less than" for impedance and voltage settings and "greater than" for overcurrent settings. The comparison is made on primary values that are not rounded.

A setting that differs from its limit by less than 0.0000000001 % of the limit counts as equal to it and does not pass: a difference that small is rounding of the computer arithmetic. The examples of the standard round intermediate values, so a hand calculation can differ in the last digits. Where a setting and its limit would print alike, both are printed with more decimals.

- Basis: text of the standard
- Reference: Table 1, column Setting Criteria; design rules, sections 9.4, 10.2 and 17.4
- Effect: neutral
- How to change: Fixed.

#### 35. Time delay gives no relief

The comparison of an option is made on the reach, the pickup or the voltage control setting of the element, whatever its time delay. A time dial, a definite time delay or a zone timer changes the outcome of no option other than Option 5b. The operating time decides in three places only: the test of Option 5b and the checks of Exclusions 6 and 7.

- Basis: text of the standard
- Reference: Table 1, column Setting Criteria; Application Guidelines, page 30 (field-forcing may last longer than the time delay of the relay); design rules, sections 9.1 and 10.2
- Effect: neutral
- How to change: Fixed. For a time-delayed overcurrent element that allows an operator 15 minutes or more to respond, Exclusion 7 is claimed.

#### 36. Verdict over the options

Where no option is elected, the element is compliant when its setting meets at least one option that could be calculated, Option 5b included. The met option with the largest margin is reported as governing. Among equal margins it is the more precise one: a "c" option before a "b" option, and a "b" option before the others.

Where an option is elected, that option alone decides. An elected option that is not met makes the element non-compliant, also when another option is met.

- Basis: engineering judgement
- Reference: Attachment 1, Introduction (one of the Options of Table 1 is used for each element); design rules, section 10.3 (design decision D1)
- Effect: neutral
- How to change: An option elected for the element (design rules, section 16.4).

### 3.5 Settings and ratios

#### 37. Setting compared as set

Under every option except Option 5b the setting is compared with the limit as it is set. The pickup tolerance and the time tolerance of the relay are not applied. No allowance is made for the measuring accuracy of the relay or for the accuracy of the current and voltage transformers. A setting is converted to primary quantities through the installed ratios alone.

- Basis: worked example
- Reference: Table 1, column Setting Criteria; Application Guidelines, example calculations for Options 1a and 2a, pages 59, 60, 67 and 68; design rules, sections 10.2, 11.2 and 14.2
- Effect: neutral
- How to change: Fixed. The user allows for tolerance in the setting itself.

#### 38. Multiples of the CT rating

A setting in multiples of the CT rating refers to the rated current of the relay input. Where that is not entered, it refers to the CT secondary current programmed in the relay.

- Basis: engineering judgement
- Reference: Design rules, section 11.1
- Effect: neutral
- How to change: The input rated current entered for the relay input.

#### 39. Overcurrent pickup on delta-connected CTs

The pickup of an overcurrent element on delta-connected current transformers is converted to primary amperes with the factor 1 divided by the square root of 3. The result is the balanced line current at which the relay current equals the pickup.

- Basis: engineering judgement
- Reference: Design rules, section 11.2, step 2
- Effect: neutral
- How to change: The connection entered for the current transformer.

#### 40. Installed ratios decide

Where the ratio programmed in the relay differs from the installed CT or VT ratio, the setting is converted to primary quantities through the installed ratio, whatever its stated source. The verdict is formed on that value. It does not wait for the installed ratio to be confirmed.

- Basis: engineering judgement
- Reference: Design rules, section 11.3, and section 16.1, note 11
- Effect: neutral
- How to change: The installed ratio and its stated source on the CT or VT, or the ratio programmed in the relay.

### 3.6 Distance elements

#### 41. Test of a distance characteristic

A distance element is tested along the ray at the load angle of the option, in primary ohms. It must not operate at any impedance on that ray from the limit outward. For a mho characteristic through the origin this is the formula of the standard's examples. An offset, a lens angle, blinders and load encroachment are part of the characteristic and are tested as entered.

A point on the boundary of the characteristic counts as a point where the element operates, and a load exactly on a limit of a load-encroachment region is not blocked. No other load level and no other power factor is tested. A warning says when the governing option is met only by such a shape, or by a quadrilateral or polygon characteristic.

- Basis: engineering judgement
- Reference: Application Guidelines, example calculations for Options 1a and 1b, pages 60 and 64 (Eq. 8 and Eq. 23), and page 34 (reshaped characteristics); design rules, sections 12.1, 12.2 and 12.3
- Effect: neutral
- How to change: Fixed.

#### 42. Orientation of a distance element

A distance element directional toward the generating units is tested with its characteristic turned by 180 degrees. It leaves the study only when that characteristic cannot operate for exported load. A distance element without a stated direction is tested as entered and reversed. The larger reach along the load ray decides.

- Basis: engineering judgement
- Reference: Table 1, relay type of Options 1, 4, 7, 10, 14 and 17 (directional toward the Transmission system); Application Guidelines, page 27 (a relay directional toward the generator); design rules, sections 9.1 and 12.1
- Effect: conservative
- How to change: The direction entered for the element.

### 3.7 Voltage-dependent overcurrent

#### 43. Restraint characteristic of a 51V-R

The multiplier of a voltage-restrained overcurrent element (51V-R) at the voltage of the option is read from the entered points of its restraint characteristic by straight lines. Outside the points the first and the last multiplier are held. At a step the lower multiplier is taken.

- Basis: engineering judgement
- Reference: Design rules, section 13.1, comparison 2
- Effect: conservative
- How to change: The restraint characteristic entered for the element.

### 3.8 Time characteristics and capability

#### 44. Test of Option 5b

Option 5b is tested with the lowest pickup and the fastest operating time of the tolerance band. Table 1 requires the test at the lower tolerance. Applying both terms of the time tolerance together, the percentage and the fixed time, is a rule of the tool, and so is the end of the test at 900 s. Longer times belong to Exclusion 7.

Where the pickup tolerance is a band that lies above the setting, the user enters whether the published time curve is drawn in multiples of the setting or in multiples of the current at which the unit picks up. That depends on the manufacturer, and the tool takes neither as a default. The test is made against the capability of the resources in service: at every point of the capability curves and at 900 s.

Where a capability curve is read as a step, this covers every time. Where it is read by straight lines on log-log axes, 16 further times are tested in each interval of the curve. The test is then a sampling.

- Basis: engineering judgement
- Reference: Table 1, Option 5b, and Figure A; design rules, sections 14.2 and 14.4
- Effect: conservative
- How to change: The tolerances and the time curve of the element, and the capability curves of the resources.

#### 45. Base of a capability curve

The capability curve of an asynchronous resource is read in multiples of the current of the resource at its MVA basis and at the voltage of Option 5b. A multiple below 1.0 is not accepted, because the resource delivers that current continuously. A curve whose multiples rise with time is not accepted either. A manufacturer curve on another base is converted before it is entered.

- Basis: engineering judgement
- Reference: Table 1, Option 5b, and Figure A; design rules, section 14.3, items 2 and 4
- Effect: conservative
- How to change: The points of the capability curve of the resource.

#### 46. Time curve entered by points

A time curve entered by points is never read as slower than its points. Below the first point the time of the first point is held. Above the last point the element is taken to operate without delay. Fastest points entered beside the curve are read in the same way, and the time tolerance of the element is applied to them as to every other time.

- Basis: engineering judgement
- Reference: Design rules, section 14.1 (custom curves)
- Effect: conservative
- How to change: The points of the curve. Entered up to the multiple that the test needs, they remove the assumption.

#### 47. Manufacturer curve constants and relay presets

The operating time of a curve of an SEL or GE family is calculated with the constants of the design rules, section 14.1. They are manufacturer data and are to be verified against the instruction manual of the relay. The relay presets of the tool are manufacturer data of the same kind and are not verified either.

A preset fills in the setting units, the form of the offset and the restraint characteristic of a relay family. These values are then inputs of the study like any other and are to be checked against the instruction manual.

- Basis: engineering judgement
- Reference: Design rules, section 14.1 (design decision D9)
- Effect: neutral
- How to change: A time curve entered from the instruction manual, by the constants of its equation or by points.

### 3.9 Exclusions

#### 48. Exclusions that the tool cannot check

Exclusions 1, 2, 4 and 5 cannot be checked from the drawing and the settings. The tool accepts such a claim when the user has entered a justification and an evidence reference. It reports the claim as "claimed, not verified by the tool".

The element is then excluded and receives no verdict. Exclusion 8 rests on the statement of the user that the trip unit is non-adjustable.

- Basis: engineering judgement
- Reference: Attachment 1, Exclusions 1, 2, 4, 5 and 8; design rules, section 15
- Effect: neutral
- How to change: The exclusion claim of the element, or the statement on the trip unit.

#### 49. What is checked for Exclusion 3

Exclusion 3 holds when the named distance element is fed from the same current transformers as the fault detector and is compliant, also by an override of the user. That the fault detector is employed to supervise that element rests on the justification of the user.

- Basis: engineering judgement
- Reference: Attachment 1, Exclusion 3; design rules, section 15, rules 8 and 9
- Effect: neutral
- How to change: The exclusion claim of the element, or the supervised element named in it.

#### 50. What is checked for Exclusion 6

Exclusion 6 is accepted for a time overcurrent element (51) at a synchronous generating unit with an extremely inverse curve. The full-load current is the rated armature current of the synchronous units behind the element (nameplate MVA at rated voltage). Two conditions are tested with the lowest pickup and the fastest operating time of the tolerance band: no operation below 115 % of that current, and an operating time of 7 s or more at 218 %.

With a pickup band above the setting the time curve is read in the multiples that the user entered for it: of the setting, or of the current at which the unit picks up. Where the lowest pickup equals the current of the time test, the test does not pass. A claim on any other element is an error, and that element is incomplete.

- Basis: engineering judgement
- Reference: Attachment 1, Exclusion 6; design rules, sections 14.2 and 15
- Effect: conservative
- How to change: The exclusion claim, the time curve and the tolerances of the element.

#### 51. What is checked for Exclusion 7

Exclusion 7 is open to a time-delayed overcurrent element at any location, because its text names no equipment. The 15 minutes are tested at the largest limit among the available options of the element, with the lowest pickup and the fastest operating time of the tolerance band. With a pickup band above the setting the time curve is read in the multiples that the user entered for it: of the setting, or of the current at which the unit picks up. Where the lowest pickup equals that limit, the test does not pass.

- Basis: engineering judgement
- Reference: Attachment 1, Exclusion 7; design rules, sections 14.2 and 15
- Effect: neutral
- How to change: The exclusion claim, the time curve and the tolerances of the element.

## 4. What is recorded from the inputs

Some inputs are selections of the user on which a result rests. The tool records them from a closed list of ten inputs. Their basis is the choice of the user.

The report prints each of them that an element of the study uses, in the group "Selections made through inputs". It prints the equipment or the element, the entered value and the reference that the user entered.

An input that is not on the list is an input like any other. The report gives it with its provenance on the page of every element that uses it.

**Transformer entered as a unit auxiliary transformer**

The user gave this transformer the role of a unit auxiliary transformer. The standard applies to a transformer whose loss takes one or more generating units out of service, directly or by a transfer trip; the user may also select this role where the standard does not decide. A relay at its high-voltage terminals is evaluated under Options 13a and 13b.

- Reference: PRC-025-2, Applicability 4.2.3 and its footnote; design rules, section 4.2

**Transformer that supplies load only**

The user gave this transformer the role of a transformer that supplies load only: its loss takes no generating unit out of service. It is no unit auxiliary transformer and is no part of the path of a generating unit.

- Reference: PRC-025-2, Applicability 4.2.3 and its footnote; design rules, section 4.2

**Resistance of an impedance entered as Z only**

For a transformer impedance entered as Z only the user selected how the resistance is obtained: the typical X/R for the cooling class, or a pure reactance. The typical X/R is a typical value that the tool read from a published curve and no data of the transformer: the user who selects it accepts it for the transformer. With a resistance the calculated voltage is higher than with a pure reactance. A pure reactance is the method of the standard's example calculation.

- Reference: Design rules, section 8.4 (design decision D3)

**Real Power elected for a synchronous unit**

The user entered an elected Real Power for the unit. It is the Real Power basis in place of the gross MW capability reported to the Transmission Planner. It is never below the reported capability: a lower value is an error, and without the reported capability entered beside it no basis is formed.

- Reference: Attachment 1, Generators; design rules, section 4.1, item 2

**Reported capability of an asynchronous resource**

The user entered the capability reported to the Transmission Planner. The MVA basis is the larger of it and the aggregate nameplate.

- Reference: Attachment 1, Generators; design rules, section 4.1, item 3

**Simulation result without a configuration**

The user entered a simulation result without naming a configuration and states by it that the result bounds every configuration. It is used for every configuration that has no result of its own.

- Reference: Design rules, section 8.7, rule 2 (design decision D7)

**Interpolation of a capability curve**

Between the entered points the capability of the resource is read as the user selected: as a step, the multiple of the last point at or before the time, or by straight lines on log-log axes. With straight lines the test of Option 5b is made at sampled times.

- Reference: Design rules, section 14.3, item 2

**What a time curve is drawn against**

The pickup band of this element lies above its setting: the unit does not pick up at the setting, but at a current above it. The user entered what the published time curve is drawn against: multiples of the setting, or multiples of the current at which the unit picks up. That depends on the manufacturer, and the tool takes neither as a default. Counted from the current at which the unit picks up, every time read from the curve is longer than counted from the setting.

- Reference: Design rules, section 14.2

**Conversion on delta-connected CTs**

For a distance or voltage-dependent element on delta-connected current transformers the user entered the factor, and for a distance element the angle, that relate the setting to primary quantities. The tool neither derives nor verifies them.

- Reference: Design rules, section 11.2

**Source of an installed ratio that differs from the programmed ratio**

The ratio programmed in the relay differs from the installed ratio of this CT or VT. The verdict uses the installed ratio. The entry gives the source that the user stated for the installed ratio. A source stated as not verified says that nobody confirmed the value the verdict rests on.

- Reference: Design rules, section 11.3, and section 16.1, note 11

## 5. What the tool does not evaluate

The tool is a calculation engine for the plant arrangements listed below. It does not try to cover every arrangement. An arrangement outside its scope is flagged "not supported", with what the user can do next. The tool does not guess.

The tool performs no dynamic simulation, no short-circuit calculation and no coordination study. Simulated quantities are inputs. The tool does not decide whether a facility is subject to the standard: the user draws the facilities that are. The tool does decide, from the drawing, which elements are outside Table 1, and says why (part 3).

### 5.1 Arrangements that the tool evaluates

The tool evaluates these arrangements without an override:

- One synchronous unit, GSU, generator tie line
- 1x1 combined cycle, shared generator bus
- 1x1 combined cycle, separate GSUs
- Several units, common high-voltage bus
- Several units, separate interconnections
- 2x1 combined cycle
- Asynchronous plant
- Hybrid plant

Each arrangement may have UATs, a two-winding or three-winding GSU, and relays at the generator terminals, on either side of the GSU, on the high-voltage side of a UAT and on the Elements that connect the GSU to the Transmission system.

A three-winding GSU with a unit on each low-voltage winding is within every arrangement (part 3, entry 22). Several lines between the plant and the Transmission system are evaluated under the default of choice 2.4 (part 2).

### 5.2 Reasons for "not supported"

The tool knows six reasons for "not supported". For an element with such a reason nothing is calculated, and the tool shows no number. The status stays "Not supported" until an override of the user supplies what the reason leaves open, or until the user records an own evaluation (part 6).

Each reason below gives the message, the way forward that is shown with it, what an override must supply, and whether the request for support of part 5.4 is shown. The reason "No criterion in Table 1" also names the relay types concerned. A name in braces stands for the equipment that the message names.

#### Parallel paths around the element

- Message: "With the current transformers of this element removed, both sides still reach the Transmission system. The tool does not decide which generation this element carries."
- Way forward: "Set an override with the application and the generating units to evaluate it for, or with the criterion entered in full: the application, the option, the criterion and the voltage. On one of several export lines: set the compliance choice for parallel export paths to all connected generation. Every such element is then evaluated for all the generation connected to it. If the relay is on a Transmission line that is not used exclusively to export energy, record that it is not subject to PRC-025."
- What an override must supply: The application and the generating units of the criterion. A generator-side application also needs the option and the voltage. Or an override that enters every quantity of the limit: the application, the option, the criterion and the voltage (for Options 3 and 6: the application, the option and the voltage).
- Request for support: shown.

#### GSU transformers in parallel with different ratios

- Message: "The GSU transformers that serve the generator bus of this element have different ratios in service. The tool refers a voltage through one ratio."
- Way forward: "Draw them as one equivalent transformer (the impedance of the parallel combination on one MVA base, the ratio in service) and record this as an assumption, or set an override with the option and the voltage at the relay location."
- What an override must supply: The option and the voltage at the relay location.
- Request for support: shown.

#### No criterion in Table 1

- Message: "Table 1 has no criterion for this relay type at this location."
- Relay types concerned: a 21 or a 51V-C at a UAT; a 51V-C on the Elements that connect the GSU to the Transmission system.
- Way forward: "Set an override with the application and the option to use and, where they cannot be derived, the criterion and the voltage; or record your own evaluation."
- What an override must supply: The application and the option, both entered and admissible for the element (design rules, section 16.4, rule 1). The generation and the voltage are entered where the tool derives none.
- Request for support: not shown. The reason is a property of Table 1 and not of the tool.

#### UAT feeder that supplies other equipment

- Message: "These current transformers supply more than the unit auxiliary transformer. Option 13 is written for the current of the unit auxiliary transformer alone."
- Way forward: "Set an override with Option 13a and the criterion to use; or, where the current was measured at these current transformers, with Option 13b and that statement as the reason; or record your own evaluation."
- What an override must supply: Option 13a and the criterion. Or Option 13b, where every unit auxiliary transformer of the element has a usable measurement (design rules, section 9.4). The reason of the override then states that the current was measured at the current transformers of the element.
- Request for support: shown.

#### Summed current inputs with different CT ratios

- Message: "This element sums current inputs with different CT ratios. The tool converts a setting through one ratio."
- Way forward: "Enter the element on one current input with the ratio the relay scales the sum to and record this as an assumption, or record your own evaluation."
- What an override must supply: Nothing: no override lifts this reason. The element is entered on one current input and this is recorded as an assumption (design rules, section 11.4), or an own evaluation is recorded.
- Request for support: shown.

#### Generating unit behind a UAT

- Message: "Generating unit {name} is connected on the low-voltage side of unit auxiliary transformer {name}. The tool treats a unit auxiliary transformer as a load and does not place this unit."
- Way forward: "Remove the unit if it is not a generating unit of the study and record this as an assumption, or give the transformer the role GSU if the unit exports through it."
- What an override must supply: An override that enters every quantity of the limit: the application, the option, the criterion and the voltage (for Options 3 and 6: the application, the option and the voltage).
- Request for support: shown.

### 5.3 An arrangement that is evaluated in part

One neighbouring arrangement is not flagged. The tool evaluates it in part and raises a warning on the element in this case:

> Several GSU transformers with equal in-service ratios serve the generator bus of the element; the options with a calculated voltage are not evaluated, because the tool does not divide the flow between the transformers, and the other options are.

### 5.4 How to ask for support

To ask for this arrangement to be supported, open an issue at https://github.com/taylorcreekbaum/prc025-tool/issues. Issues are public: leave out plant names and plant data.

The interface shows this sentence below a reason, except below "No criterion in Table 1". The report prints each reason and how the user resolved it, without the sentence.

## 6. The override of the user

Whatever the tool determines for an element, the user can replace, with a reason. The override is kept for each element. The element dialog holds it in the section "User's determination". It has three kinds:

- Another calculation. The user determines the application, the option that decides, the generating units of the criterion or the criterion itself, and the voltage.
- Not subject to the standard. The user states that the element is not subject to PRC-025.
- Own evaluation. The user records an evaluation made outside the tool, where the tool gives no verdict.

### 6.1 Another calculation: what can be entered

Each quantity is the value of the override when it is entered. Otherwise it is the value that the tool derives.

- The application: the rows of Table 1 to use. It is one of the nine applications of part 6.3.
- The option that decides. Under an application with synchronous and asynchronous generation it is the option for synchronous generation of the pair.
- The generating units of the criterion.
- The criterion itself, as MW and Mvar including the 115 %, 130 % or 150 % of the row. The tool applies no factor of Table 1 to it.
- The voltage, in kV line-to-line. The tool applies no per-unit factor, ratio or tap to it.
- The reason, the reference, the author and the date.

The generating units and the criterion exclude each other. A criterion or a voltage needs the option. No entered value is ignored silently: an override that cannot be applied makes the element incomplete, and the tool says why.

### 6.2 The boundary: the measured quantity

The only boundary is the measured quantity: an impedance criterion for a distance element, a current criterion for an overcurrent element. An overcurrent criterion cannot be selected for a distance element, nor the reverse. The option must also be an option of the application in effect.

- Impedance criterion, for relay type 21: Options 1a, 1b, 1c, 4, 7a, 7b, 7c, 10, 14a, 14b and 17.
- Current criterion, for relay types 50, 51, 67, 51V-R, 51V-C, L, S and I: Options 2a, 2b, 2c, 5a, 5b, 8a, 8b, 8c, 9a, 9b, 9c, 11, 12, 13a, 13b, 15a, 15b, 16a, 16b, 18 and 19.
- For relay type 51V-C only: Options 3 and 6. They test its control voltage: the voltage control setting is to be less than 75 % of the generator bus voltage.

### 6.3 What the tool evaluates without an override

Without an override the tool evaluates the options below, by application and by relay type. A pair such as 7a+10 is the option for synchronous generation and the option for asynchronous generation of a plant with both.

- Synchronous generating unit
  - 21: Options 1a, 1b and 1c
  - 50, 51, 51V-R, L, S, I: Options 2a, 2b and 2c
  - 67: Options 2a, 2b and 2c
  - 51V-C: Option 3
- Asynchronous generating unit
  - 21: Option 4
  - 50, 51, 51V-R, L, S, I: Options 5a and 5b
  - 67: Options 5a and 5b
  - 51V-C: Option 6
- Generator side of the GSU, synchronous generation
  - 21: Options 7a, 7b and 7c
  - 50, 51, 51V-R, L, S, I: Options 8a, 8b and 8c
  - 67: Options 9a, 9b and 9c
  - 51V-C: Option 3
- Generator side of the GSU, asynchronous generation only
  - 21: Option 10
  - 50, 51, 51V-R, L, S, I: Option 11
  - 67: Option 12
  - 51V-C: Option 6
- Generator side of the GSU, synchronous and asynchronous generation
  - 21: Options 7a+10, 7b+10 and 7c+10
  - 50, 51, 51V-R, L, S, I: Options 8a+11, 8b+11 and 8c+11
  - 67: Options 9a+12, 9b+12 and 9c+12
  - 51V-C: Option 3
- Unit auxiliary transformer (UAT)
  - 21: no criterion in Table 1
  - 50, 51, 51V-R, L, S, I: Options 13a and 13b
  - 67: Options 13a and 13b
  - 51V-C: no criterion in Table 1
- Elements that connect the GSU to the Transmission system, synchronous generation
  - 21: Options 14a and 14b
  - 50, 51, 51V-R, L, S, I: Options 15a and 15b
  - 67: Options 16a and 16b
  - 51V-C: no criterion in Table 1
- Elements that connect the GSU to the Transmission system, asynchronous generation only
  - 21: Option 17
  - 50, 51, 51V-R, L, S, I: Option 18
  - 67: Option 19
  - 51V-C: no criterion in Table 1
- Elements that connect the GSU to the Transmission system, synchronous and asynchronous generation
  - 21: Options 14a+17 and 14b+17
  - 50, 51, 51V-R, L, S, I: Options 15a+18 and 15b+18
  - 67: Options 16a+19 and 16b+19
  - 51V-C: no criterion in Table 1

Naming one of the options of the element's own line, and nothing else, is an election. An election needs no reason and is not counted as an override. The report prints it as "Elected option" in the basis of the study.

### 6.4 Not subject to the standard: the statements

The user picks one of the four statements that the standard knows, or enters another reason:

- The element is not load-responsive.
- The relay is on a Transmission line that is not used exclusively to export energy from the plant.
- A UAT relay whose operation does not trip the generator.
- The supervisory element of a communication-assisted scheme that cannot trip for loss of communications.

The tool accepts the statement on any element and never verifies it. It still evaluates the element without the statement and shows the outcome. The reader sees what the element would be if the statement did not hold.

The tool keeps one check. It raises a warning in this case:

> The user states that the element is on a Transmission line not used exclusively to export energy, and without that statement the element is the only connection of generating units to the Transmission system; the units are named.

### 6.5 Own evaluation

An own evaluation is admissible only where the tool gives no verdict of its own: without the override the status is "Not supported" or "Incomplete". The override calculates nothing. The status is "Evaluated by the user" and never "Compliant", and nowhere does the tool state that the setting meets a criterion.

### 6.6 The reason

An override needs a reason, an author and a date. A reference is also required for a statement, for an own evaluation, and whenever a criterion or a voltage is entered. The tool requires the reason and does not judge it. A required field that is empty makes the element incomplete.

The exception is the election of part 6.3, which needs no reason.

### 6.7 How an overridden result is shown and counted

The status of the element says that it rests on the user: "Compliant (override)", "Non-compliant (override)", "Not applicable (user's statement)" or "Evaluated by the user". "Excluded (override)" and "Not applicable (override)" are shown where the element has that status only with its override.

The result without the override is kept beside it. The detail of the element shows two columns, "determined by the tool" and "set by the user", and the reason. Beside a statement and an own evaluation the status that the tool determines without the override is shown.

Where the tool has its own value for an entered quantity, it shows both. It raises a warning in this case:

> A value entered in an override gives a less restrictive limit than the value the tool determines for the same option: a smaller criterion, for a distance element a criterion at a smaller angle, a higher voltage, or generating units that are only a part of those behind the element.

The count of compliant elements holds only the verdicts that the tool determined itself. The report counts apart: compliant by the user's override, non-compliant by the user's override, evaluated by the user, and not applicable by the user's statement. The roll-up of a relay reads, for example, "Compliant, 2 by override".

Every override that needs a reason is printed in the basis of the study, in the group "Determinations per element". It is printed with its kind, reason, reference, author and date, and with what the tool determined without it.

### 6.8 The notice on an override

One fixed notice stands beside every result that rests on an override. The element dialog shows it as soon as an override is selected, and the report and the document "Recommendations" print it beside each override that needs a reason. It is a notice and no step of the work: nothing is confirmed by it and nothing is blocked.

> This result rests on a determination made by the user, not by the tool. The tool does not judge the reason given. An override is made at the user's own compliance risk.

The election of part 6.3 carries no notice.

## 7. Assumptions and notes of the user

The user can add assumptions of their own and add wording to an entry that the software made. Neither changes a number: a number is changed by an input, a compliance choice or an override.

### 7.1 Assumptions of the user

The user adds an assumption in the panel "Basis" with "Add assumption". It has a title, a statement in the user's words, what it applies to, a reference, an author and a date. It applies to the elements, relays or breakers with a trip unit that it names. In every other case it holds for the whole study.

The statement, the author and the date are required. The tool raises a warning in this case:

> An assumption of the user has no statement, no author or no date; it is printed as incomplete.

Where the way forward of a "not supported" reason changes how the plant is drawn, the interface offers the same dialog, filled in with the equipment concerned.

### 7.2 Notes on what the software states

A note is the wording of the user on an entry that the software made: a justification, a plant-specific basis or a disagreement. It is written with "Edit wording". A note can be written for a compliance choice, an assumption of the software, a selection made through an input and the operating configurations.

A note never replaces the statement of the software. The statement is always printed, and the note is printed with it under "User's wording". The report therefore cannot state something that the calculation did not do.

A note belongs to the state of its entry at the time it was written: the option of a choice, the entered values, the breakers drawn open. When that state changes, the note is kept and is printed under "User's wording, written for:" with what it was written for. No note is dropped silently.

The tool raises a warning in this case:

> A note of the user on an entry of the basis record was written for another state of that entry, or its entry is no longer in effect; the note is kept and is printed with what it was written for, never as current.

### 7.3 Where it is printed

The report has a part "Basis of the study" with eight groups, each a section of its own:

1. Compliance choices
2. Operating configurations
3. Assumptions of the software that were applied
4. Selections made through inputs
5. Assumptions of the user
6. Determinations per element
7. Elements not supported
8. Stale and orphan notes

A group without an entry is printed with the sentence "None." and is never left out. The panel "Basis" of the interface shows the same groups.

Each element page prints the titles of the basis entries that apply to the element, and the statement in full of every entry that extends Table 1. Where the entry of the operating configurations is marked "selected by the user", the page prints its statement too. A verdict that was formed without a de-selected state, or with a Real Power entered by the user, therefore says so on its own page.

## 8. Confirmation and recommendations

The tool builds parts of the plant information itself, by inference or by default, so that the user does not have to enter them. A report is issued only when the user has confirmed the plant information, these parts included. The results on the screen are never held back.

### 8.1 What the user confirms

Before a report is issued the tool lays out what it built:

- The unit dependences and the generated operating configurations, with every de-selection and every entered Real Power. A state that was not in the list when the plant information was last confirmed is marked "new".
- For each enabled element, the generating units the tool found behind it and the units of its generator zone.
- For each enabled element, the application and the rows of Table 1 the tool placed it under.
- Every value the tool supplied in place of an entry: for each transformer whose resistance was not entered, the X/R read from the typical curve and the MVA it was read at.
- Every assumption of the software that was applied, with the elements it was applied to.
- The compliance choices left at the default of the software, labelled "default of the software".
- The notes of the conversion of an older project file.

The list is a view of the results on the screen, and nothing in it is formed for the confirmation alone. The user confirms with name and date. The confirmation is stored with the project and printed on the report. There is one confirmation for the whole list, and the operating configurations have no review of their own.

### 8.2 When a confirmation lapses

The confirmation is tied to the exact inputs. Any later change that can alter a result or a line of the report lapses it, and no report is issued until the user confirms again. The identification of the project, the signatories and the revision history are among these inputs, so the confirmation is the last step before a report. Moving a symbol on the diagram does not lapse it.

The confirmation is also tied to the version of the tool, because another version can build another list from the same inputs. A project that was confirmed with another version is confirmed again.

The confirmation is no part of a result, and no verdict depends on it. While the plant information is not confirmed, the tool shows a standing notice:

> The plant information is not confirmed. The results are shown. No report and no recommendations are issued until the user confirms it.

After a confirmation has lapsed, the notice is this one, with the name and the date of the last confirmation beside it:

> The plant information was confirmed for other inputs or with another version of the tool. The results are shown. No report and no recommendations are issued until the user confirms it again.

### 8.3 The document "Recommendations"

The compliance report is evidence of the settings as found and proposes nothing. A separate document, "Recommendations", tells the user what the setting of every non-compliant element would have to be. For such an element it holds:

- The present setting, as entered.
- The limit under every option that the entered data support, as one value in the unit of the entered setting, with the operating configuration that governs it. The option that allows the most is marked "allows the most".
- Every option that further data would open, with the inputs that are missing.
- What the limits rest on: the statement of the operating configurations where the user de-selected a state or entered a Real Power, every entry that extends Table 1, and the notice on an override.

The limit is rounded to the safe side. It is the first value, at the decimals printed for the unit of the setting, for which the option is met in every operating configuration that was evaluated. The document gives limits and picks no setting, because the tool does not know the setting steps of the relay.

The document gives the limit in this form alone. The limit that the report prints, in primary quantities and at the relay terminals, is the limit of Table 1 itself, rounded like every other number. For a voltage-restrained overcurrent element (51V-R) that is decided by its effective pickup, it is the limit on the effective pickup and not on the pickup setting. The limit of the report is therefore no bound on a setting.

An element that the tool did not evaluate has no entry. The head of the document prints the counts of the summary of the report, so the reader sees how many elements are incomplete, not supported or evaluated by the user.

Where the requirement is no single number, the document states the requirement and shows the plot. These cases are a time-overcurrent curve against the capability curve under Option 5b, and a distance characteristic for which the tool reports no largest reach.

This notice stands at the top of the document and beside the limits on the screen:

> These values are limits for relay loadability under PRC-025-2 only. They do not consider coordination with other protection, protection of the equipment, fault detection or any other standard. Check a setting against those before applying it.

Like the report, the document is issued only after the plant information is confirmed. The limits are shown on the screen at any time.
