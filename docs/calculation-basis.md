# PRC-025-2 calculation basis

This document gives the calculation methods of the tool that checks
load-responsive protective relay settings against NERC Reliability Standard
PRC-025-2, Generator Relay Loadability.

For every option of Attachment 1, Table 1, it states what is calculated,
from which inputs, by which formula and with which rounding, and it gives
at least one worked number.

It has two readers: a reviewer who knows protection and judges whether
each formula and each reading of the standard is right, and the person who
writes the calculation from it.

How it relates to the other documents:

- **The standard** decides the arithmetic. Every formula cites its page.
- **The rules** (`docs/architecture.md`) decide what the tool does: the
  data, the statuses, the messages. This document is the method behind
  sections 5 to 16 of the rules. Where the two differ, the rules hold and
  the difference is a defect of this document.
- **The register** (`docs/engineering-basis.md`, generated from the tool)
  lists every assumption the tool makes where the standard is silent, and
  the four choices the user makes. This document names a register entry by
  its title in quotation marks, for example "Ratio chain".

The person at the keyboard is called the user. "The entity" is the
Generator Owner, Transmission Owner or Distribution Provider of the
standard.

How to read a formula block. Formulas are plain text:

```
I_lim = 1000 x abs(S_c) / (sqrt(3) x V)
```

- `x` is multiplication, `^` a power, `sqrt()` a square root.
- `abs()` is the magnitude of a complex number, `arg()` its angle,
  `conj()` its conjugate, `j` the imaginary unit.
- `sum()` adds over the units or devices named beside it.
- Under each block the symbols are listed with their units, and the page
  of the standard is cited.
- Names in code style such as `grossMwReported` are field names of the
  tool. A reader who does not write the software can skip them.

Companion files:

- `spec/table1.json` holds Table 1 as data: the 34 options with their cell
  text, the footnotes, the exclusions and the Attachment 1 rules.
- `spec/examples/S1.json` to `S4.json` hold the 24 worked examples of the
  standard with every printed number and a full-precision recalculation.

## Contents

1. Sources, citations and status of each statement
2. Conventions: symbols, ratios, rounding, comparison, the bound on a
   setting
3. Building blocks: powers, voltages, the calculated voltage, the
   impedance and current chains, time curves
4. Option-by-option basis, Options 1a to 19
5. Hybrid rule: synchronous and asynchronous generation combined
6. Aggregation: generation behind the relay, reactive devices, operating
   configurations
7. GSU transformer taps and impedance
8. Topologies and relays that Table 1 does not directly cover
9. Applicability and exclusions
10. Evidence
11. Option selection, the verdict, the choices of the user, the override
12. Known quirks of the standard's worked examples and text
13. Open points and decided questions

Where to find what the rules added:

- the voltage of every option: section 3.4;
- programmed against installed ratios: section 2.3;
- the limit of Table 1 against the bound on the setting: section 2.7;
- time curves and tolerances: section 3.10; Option 5b: section 4.6;
- operating configurations: sections 6.5 and 6.6;
- arrangements that are not supported: section 8.3;
- the exclusions: section 9.6;
- how the verdict is formed: section 11.3;
- the four choices of the user: section 11.4;
- the override: section 11.5.

## 1. Sources, citations and status of each statement

### 1.1 Citation convention

- "p. N" is the printed page "Page N of 114" of PRC-025-2. It equals the PDF
  page index.
- "Eq. (n)" is the equation number printed in the Example Calculations of the
  standard (pp. 57-113).
- "T1 p. N" is the page of the Table 1 row. Table 1 is on pp. 9-21 and
  Figure A is on p. 22.
- "Att. 1" is Attachment 1: Relay Settings (pp. 6-22). "G&TB" is the
  Guidelines and Technical Basis (pp. 23-113), which contains the per-option
  discussion (pp. 38-56) and the Example Calculations (pp. 57-113).
- "Rules N" is section N of `docs/architecture.md`.

Page map of the standard:

| Pages | Content |
| --- | --- |
| 1 | Applicability 4.1, 4.2 |
| 2 | Requirement R1, Measure M1 |
| 3 | Evidence retention (C.1.2) |
| 4 | Violation Severity Levels |
| 6-7 | Attachment 1 text, exclusions |
| 7-8 | How to read Table 1 |
| 9-21 | Table 1 |
| 22 | Figure A (Option 5b) |
| 23-24 | G&TB introduction |
| 25-30 | Figures 1 to 4 (scope) |
| 30-33 | Generator performance, simulation |
| 33-36 | Relay types |
| 37-38 | Figures 5 and 6 |
| 38-56 | Per-option discussion |
| 57-58 | Example input values |
| 59-113 | Worked examples, Eq. (1)-(189) |
| 114 | Rationale for R1 |

### 1.2 Status tags

Every rule in this document carries one of these tags.

- **[Std]** Text of the requirement, Attachment 1 or Table 1. Requirement
  R1 (p. 2) requires settings in accordance with Attachment 1, so this is
  the text a setting is measured against.
- **[Guide]** Text or arithmetic of the Guidelines and Technical Basis,
  including the worked examples. It shows how the authors of the standard
  apply Table 1. The tool follows it wherever it exists.
- **[Derived]** An arithmetical consequence of [Std] or [Guide] text, or a
  generalisation of an example to arbitrary inputs. Each was checked by
  recalculating the worked examples (section 12.9).
- **[Tool]** The standard does not decide the point and the tool does. The
  decision is an entry of the register, named by its title, or one of the
  four choices of the user (section 11.4).
- **[Open]** Not decided. Only section 13.1 uses this tag.

## 2. Conventions

### 2.1 Symbols and units

Notation: `abs(x)` is the magnitude of a complex number, `arg(x)` its angle,
`conj(x)` its conjugate, `sqrt()` the square root, `j` the imaginary unit.
Angles are in degrees unless a formula says otherwise.

Powers:

- `P`: Real Power, three-phase total, MW.
- `Q`: Reactive Power, three-phase total, Mvar. Positive when supplied
  toward the Transmission system.
- `S = P + jQ`: complex power, three-phase total, MVA.
- `S_c`: the apparent power of the criterion, with the 115 % or 130 % of
  Table 1 included, MVA.

Units of generation:

- `MW_b`: Real Power basis of a synchronous unit, MW. It is the capability
  the Generator Owner elected (`electedMw`) when one is entered, otherwise
  the maximum gross Real Power capability reported to the Transmission
  Planner (`grossMwReported`). The reported capability is entered in both
  cases: the elected value is used only when it is not below it.
- `MW_c`: Real Power of a synchronous unit in one operating configuration,
  MW. It equals `MW_b` unless the user entered a lower value for that
  configuration (section 6.6).
- `MW_n`: Real Power derived from the nameplate, MW:
  nameplate MVA x rated power factor (`nameplateMva x ratedPf`).
- `MVA_b`: MVA basis of an asynchronous resource, MVA (section 3.3).
- `pf`: rated power factor.

Voltages and currents:

- `V`: bus voltage of the option at the relay location, line-to-line, RMS,
  primary, kV.
- `V_nom`: system nominal voltage, line-to-line, kV (section 3.4).
- `I_pri`: line current, RMS, primary, A.
- `I_sec`: current at the relay terminals, A secondary.

Impedances and angles:

- `Z_pri`: positive-sequence load impedance at the relay location,
  primary ohm.
- `Z_sec`: the same impedance in relay ohms (ohm secondary).
- `theta`: angle of the load impedance, `arg(S)`, degrees. The standard
  calls it the "transient load angle" (Eq. (8), p. 60).
- `MTA`: maximum torque angle of the distance element, degrees.

Ratios and margins:

- `CTR`: current transformer ratio, primary A / secondary A.
  Example: 25000/5 = 5000.
- `PTR`: voltage transformer ratio, primary V / secondary V.
  Example: 200/1 = 200.
- `N`: in-service ratio of a transformer, relay-side kV / grid-side kV.
  Example for the GSU of the standard: 22/346.5 (p. 57).
- `m`: margin as a factor: 1.15, 1.30 or 1.50.

All powers are three-phase totals and all voltages are line-to-line, as in
the example input table (pp. 57-58) [Guide].

Sign of Q: every example adds generator Mvar and reactive-device Mvar with
the same positive sign and obtains a load angle between 0 and 90 degrees
(for example Eq. (4), (65), (81)) [Guide]. `Q > 0` is Mvar flowing from the
generation toward the Transmission system.

### 2.2 Three-phase relations and where sqrt(3) enters

```
I_pri = conj(S) x 1000 / (sqrt(3) x V)      current chain
Z_pri = V^2 / conj(S)                       impedance chain
```

`I_pri` in A, `Z_pri` in ohm, `S` in MVA, `V` in kV line-to-line.

- sqrt(3) enters the current calculation only (Eq. (33), (68), (141),
  (161), (187)) [Guide].
- sqrt(3) does not appear in the impedance calculation: the phase impedance
  is the line-to-neutral voltage divided by the line current,
  `(V / sqrt(3)) / (abs(S) x 1000 / (sqrt(3) x V))`, and the two sqrt(3)
  cancel, leaving `V^2 / abs(S)` with V in kV and S in MVA (Eq. (5), (148))
  [Guide].
- With the bus voltage as the zero-degree reference, `arg(Z_pri) = +arg(S)`
  and `arg(I_pri) = -arg(S)` (Eq. (5) and (68)) [Guide].
- sqrt(3) is evaluated exactly (1.7320508075688772...). The standard
  writes "1.73" in its substitution lines; see section 12.3.

### 2.3 Primary and relay quantities; programmed against installed ratios

The standard's examples convert the primary limit to the relay
(Eq. (6), (34)) [Guide]:

```
I_sec = I_pri / CTR
Z_sec = Z_pri x CTR / PTR
V_sec = V x 1000 / PTR          line-to-line volts at the relay
```

- The CT ratio enters after the primary current is known. The VT ratio is
  not used in any overcurrent option [Guide].
- Both ratios enter the impedance conversion once, as `CTR / PTR`.
  Example: (25000/5) / (200/1) = 25 on the generator bus,
  (2000/5) / (2000/1) = 0.2 on the 345 kV side (pp. 57-58).

The tool compares in primary quantities, so it converts the other way: the
setting is brought to primary, and the limit stays as calculated. The two
ways give the same verdict when one ratio is used throughout. They do not
when the ratio programmed in the relay differs from the installed one, and
the standard does not treat that case.

[Tool] A setting is converted in two steps, and both results are shown
(Rules 11; register entry "Installed ratios decide").

Step 1, entered value to relay terminals. Only values programmed in the
relay are used:

```
I_sec = x                          x in secondary A
I_sec = x / CTR_p                  x in primary A
I_sec = x x I_ct                   x in multiples of the CT rating
I_sec = x x I_n                    x in multiples of the nominal current
I_sec = x x I_base / CTR_p         x in per unit of the base current
I_sec = (x / 100) x I_base / CTR_p
                                   x in percent of the base current
V_sec = x                          x in secondary V line-to-line
V_sec = sqrt(3) x x                x in secondary V line-to-neutral
V_sec = 1000 x x / PTR_p           x in primary kV line-to-line
V_sec = x x V_n                    x in per unit of the nominal voltage
V_sec = (x / 100) x V_n            x in percent of the nominal voltage
Z_sec = x                          x in secondary ohm
Z_sec = x x CTR_p / PTR_p          x in primary ohm
Z_sec = x x Z_base x CTR_p / PTR_p
                                   x in per unit of the base impedance
Z_sec = (x / 100) x Z_base x CTR_p / PTR_p
                                   x in percent of the base impedance
```

- `CTR_p`, `PTR_p`: the CT and VT ratio programmed in the relay.
- `I_ct`: rated current of the relay input, A (1 or 5); if it is not
  entered, the programmed CT secondary current.
- `I_n`: the nominal current programmed in the relay, secondary A.
- `I_base`: the base current programmed in the relay, primary A. Where the
  relay is programmed with a base power and a base voltage instead:
  `I_base = 1000 x base MVA / (sqrt(3) x base kV)`.
- `V_n`: the nominal voltage programmed in the relay, as secondary V
  line-to-line. A nominal voltage programmed in primary kV is first
  brought to the relay, `1000 x kV / PTR_p`. A nominal voltage that is
  line-to-neutral is multiplied by sqrt(3). Whether it is line-to-line or
  line-to-neutral must be stated; there is no default.
- `Z_base`: the base impedance, primary ohm: `base kV^2 / base MVA`, with
  the base programmed in the relay.
- `V_sec` is always line-to-line.
- A programmed value that a line needs and that is not entered is a
  missing input (Rules 11.2).

Settings of a low-voltage trip unit go directly to primary amperes. No CT
ratio enters, and there is no second step:

```
I_pri = x x I_sensor      x in multiples of the sensor rating
I_pri = x x I_plug        x in multiples of the rating plug
I_pri = x x I_lt          x in multiples of the long-time pickup
```

- `I_sensor`, `I_plug`: the rating of the current sensor and of the rating
  plug of the trip unit, primary A.
- `I_lt`: the long-time pickup, primary A: the pickup of the enabled
  long-time element of the same trip unit; where it has none, the
  long-time pickup current entered for the trip unit.

Step 2, relay terminals to primary. Only the installed instrument
transformers are used:

```
I_pri = I_sec x CTR_i              wye-connected CTs
I_pri = I_sec x CTR_i / sqrt(3)    overcurrent pickup, delta CTs
I_pri = k x I_sec x CTR_i          pickup of a 51V-R or 51V-C, delta CTs
V_pri = V_sec x PTR_i / 1000       kV line-to-line
Z_pri = Z_sec x PTR_i / CTR_i      wye-connected CTs
Z_pri = k x Z_sec x PTR_i / CTR_i  distance element, delta CTs; the
                                   characteristic is turned by the angle
```

- `CTR_i`, `PTR_i`: the installed CT and VT ratio.
- The second line gives the balanced line current at which the relay
  current equals the pickup [Tool: register entry "Overcurrent pickup on
  delta-connected CTs"]. It is for a 50, 51 or 67.
- `k`: the conversion factor entered for the element, greater than 0.
  The angle: the entered angle in degrees, counter-clockwise; 0 is a valid
  entry.
- A distance, 51V-R or 51V-C element on delta-connected CTs needs the
  factor and, for a distance element, the angle. The user enters them with
  a reference: how such a relay forms its measuring loops differs from
  relay to relay. The tool does not assume them. Until they are entered
  the element has no result.
- For orientation only: a distance relay that measures a delta current
  against a line-to-neutral voltage has `k = sqrt(3)` and an angle of +30
  or -30 degrees; one that measures it against the matching line-to-line
  voltage has `k = 1` and the angle 0; a 51V whose pickup is set in
  amperes of delta current has `k = 1 / sqrt(3)`.
- Instrument transformers are taken as ideal: no ratio error, phase error
  or saturation [Tool: register entry "Setting compared as set"].

Programmed against installed:

- Two ratios are equal when they differ by no more than one part in a
  million of the larger.
- Where the programmed and the installed ratio differ, the primary value
  that is compared with the limit is the one through the installed ratio.
  The value through the programmed ratio is what the relay displays and is
  shown beside it.
- A warning names the input and both ratios. A further warning is given
  when the installed ratio is marked as unverified. No verdict is formed
  for a combination of ratios.

Worked number (calculated; the standard has no such case). Option 1a of
the standard's example, reach set to 6.6 ohm secondary at 85 degrees. The
drawing shows CT 25000/5 and VT 200/1; the relay is programmed with CT
20000/5 and VT 180/1.

```
Z_pri installed   = 6.6 x 200 / 5000 = 0.2640 ohm
Z_pri programmed  = 6.6 x 180 / 4000 = 0.2970 ohm
limit abs(Z_lim)  = 0.2795 ohm primary at 58.70 deg     (section 4.2)
reach along the load ray, installed:
                    0.2640 x cos(85 - 58.70) = 0.2367 ohm
margin, installed   = 100 x (0.2795 - 0.2367) / 0.2795 = +15.3 %
margin, programmed  = +4.7 %  (for information, not the verdict)
```

Elements that add several current inputs: the installed ratios of the
inputs must be equal, and so must the programmed ones. Otherwise the
element is not supported (section 8.3).

### 2.4 Direction

The words "directional toward the Transmission system" are the wording of
Table 1 for Options 1, 4, 7, 9, 10, 12, 14, 16, 17 and 19 [Std]. An element
is in scope when generator output flowing toward the Transmission system
is in its operating direction, or when it is non-directional. An element
directional toward the generator is not required to meet the criteria
(pp. 25 and 27) [Guide]. Section 9.3 gives the full rule.

### 2.5 Numerical policy and rounding

1. IEEE-754 double precision from the inputs to the limit and the
   comparison. Nothing is rounded before the comparison. The last binary
   place never decides an option: section 2.6 says when a setting and its
   limit are equal, and section 3.5.5 when the voltage equation has no
   solution.
2. sqrt(3) is evaluated at full precision; 1.73 is never used. The
   trigonometric functions, the logarithm and the exponential are those of
   one library at a fixed version, so that every platform gives the same
   result to the last binary place (Rules 9.4).
3. Angles are computed with `atan2(Q, P)`. The sine of the angle of a
   power factor, written `sin(acos(pf))` in this document, is evaluated
   as `sqrt(1 - pf^2)`: the same number, formed by the square root of
   IEEE 754 and by no function of a library.
4. Numbers are rounded for display only, half away from zero:
   - kV: 3 decimals; secondary V: 2
   - primary A: 1 decimal below 10 000 A, none from 10 000 A
   - secondary A: 3; primary ohm: 4; secondary ohm: 3
   - MVA, MW, Mvar: 2; per unit: 5; degrees: 2
   - percent: 2; a margin: 1, with its sign
   - seconds: 3 below 10 s, otherwise 1
5. A displayed limit is not a bound on the setting, because it is rounded
   to the nearest value. Section 2.7 gives the bound.
6. The values printed in the standard are reproduced within the
   tolerances of section 12.2, not exactly, because the standard rounds
   its intermediate results.

### 2.6 Comparison rule and margin

Table 1 says "shall be set less than" (impedance, voltage) and "shall be set
greater than" (overcurrent) [Std]. The comparisons are therefore strict: a
setting equal to its limit does not pass [register entry "Strict
comparison"].

They are made in primary quantities, the setting converted through the
installed ratios (section 2.3). The margin is positive exactly when the
option is met.

```
distance (21):       met when  rho_max  < abs(Z_lim)
                     margin = 100 x (abs(Z_lim) - rho_max) / abs(Z_lim)

overcurrent:         met when  I_pickup > I_lim
                     margin = 100 x (I_pickup - I_lim) / I_lim

51V-R, where the comparison at the voltage of the option decides
(section 4.3):
                     met when  I_eff    > I_lim
                     margin = 100 x (I_eff - I_lim) / I_lim

51V-C, Options 3, 6: met when  V_set    < V_lim
                     margin = 100 x (V_lim - V_set) / V_lim

51V-C under a current option that an override names (section 11.5):
                     as overcurrent, by its pickup

Option 5b:           met when the clearance is above 0; the margin is the
                     clearance (section 4.6)
```

- `rho_max`: the farthest point of the operating characteristic along the
  load ray, primary ohm (section 3.6). For a mho circle through the origin
  it is `reach x cos(MTA - theta)`.
- `abs(Z_lim)`, `I_lim`, `V_lim`: the limits of sections 3.6, 3.7 and 4.4.
- `I_pickup`, `V_set`: the pickup and the voltage control setting in
  primary A and primary kV line-to-line.
- `I_eff`: the effective pickup of a 51V-R at the voltage of the option,
  primary A (section 4.3).
- Margins are in percent.

[Tool] A setting equal to its limit (Rules 10.2). In double precision a
setting that equals its limit can come out one binary place above or below
it, depending on the order of the operations. That difference decides
nothing. A margin whose magnitude is smaller than 1e-10 %, that is a
difference of less than one part in 10^12 of the limit, is 0: the setting
equals its limit and the option is not met. This holds for every
comparison of the block above, the clearance of Option 5b included, and
for the search of the bound (section 2.7). No other tolerance is applied,
and nothing is rounded for it. The same rule decides the other
comparisons of calculated values in the time characteristics: a current
with the pickup, a fastest time with a test time, a multiple with the last
point of a curve entered by points, a voltage with a step of a restraint
characteristic, and the conditions of Exclusions 6 and 7. The table of
Rules 10.2 says what each gives at equality.

Worked number (calculated). A 51V-C on a 13.8 kV generator bus, VT
14 400/120 V, control voltage set to 86.25 V at the relay, which is 75 %
of the bus voltage:

```
V_lim  = 0.75 x 13.8 kV        = 10.35 kV
V_set  = 86.25 V x 120 / 1000  = 10.35 kV
margin = 0.0 %: Option 3 is not met
bound on the setting: at most 86.24 V
```

In double precision `0.75 x 13.8` is 10.350000000000001, and without the
rule the setting would pass by the last binary place. The same setting
entered as 75 % or as 0.75 per unit of a nominal voltage of 115 V has the
bounds 74.99 % and 0.74999 per unit.

[Tool] The setting is compared as set. Outside Option 5b no tolerance of
the relay is applied, and no time delay gives relief: a time dial, a
definite time or a zone timer does not change the comparison (register
entries "Setting compared as set" and "Time delay gives no relief").

With several operating configurations the margin of an option is the
smallest of its margins (section 6.5).

### 2.7 The limit of Table 1 and the bound on the setting

Two different numbers are shown for an option, and they must not be
confused (Rules 10.2).

**The limit of Table 1** is the value the comparison is made with:
`abs(Z_lim)`, `I_lim` or `V_lim`, in primary quantities and at the relay
terminals. It is displayed rounded to the nearest value (section 2.5).

**The bound on the setting** is the limit as a bound on the setting that is
tested, in the unit in which that setting is entered, rounded to the safe
side. It is defined by what it does:

- for a pickup: the smallest value, at the decimals of the unit, for which
  the strict comparison is met in every operating configuration;
- for a reach or a voltage control setting: the largest such value.

A setting equal to the bound therefore meets the option. The tool finds the
bound by making the comparison, with the value converted through the ratios
like any setting, and with the rule of section 2.6 for a setting equal to
its limit. Where the limit itself falls on a value at these decimals, that
value does not meet the option and the bound is the next value on the safe
side (86.24 V in the worked number of section 2.6). Nothing is added to the
limit, and no setting step of the relay is assumed: the value is a bound,
not a setting.

Decimals of the bound by unit of the setting:

- secondary A, secondary ohm, primary kV line-to-line: 3
- secondary V, percent: 2
- primary A: 1 below 10 000 A, none from 10 000 A
- primary ohm, multiples (of CT rating, of nominal): 4
- per unit: 5

Worked numbers, from the standard's examples (Options 2a, 1a, 3):

```
Option 2a   I_lim = 42991.15 A primary = 8.598231 A secondary (CT 25000/5)
            displayed limit:              8.598 A sec, 42991 A
            bound, pickup in secondary A: at least 8.599 A
            bound, pickup in primary A:   at least 42992 A
            bound, in multiples of 5 A:   at least 1.7197

Option 1a   largest mho reach at 85 deg = 7.793211 ohm secondary
            bound, reach in secondary ohm: at most 7.793 ohm

Option 3    V_lim = 16.428571 kV = 82.142857 V line-to-line at the relay
            bound, in primary kV:            at most 16.428 kV
            bound, in secondary V line-line: at most 82.14 V
            bound, in secondary V line-neutral: at most 47.42 V
```

The standard prints the limit of Option 2a as `I_sec limit > 8.598 A`
(p. 68). A pickup of exactly 8.598 A is 0.003 % below the full-precision
limit and does not meet the strict comparison; 8.599 A does.

For a voltage-restrained element decided at the voltage of the option
(section 4.3) the bound is on the pickup setting, not on the effective
pickup. Example: `I_lim` = 42991.15 A and a restraint multiplier of 0.90
give a bound of 47768 A (42991.15 / 0.90 = 47767.9 A), not 42992 A.

For a distance element the bound is on the reach, with the offset, the
angles, blinders and load encroachment as entered. It is given for a mho
characteristic that contains the origin and is found with the whole
characteristic, in every orientation that is tested (section 3.6). Where
no reach or every reach meets the option, for other shapes and for Option
5b the requirement is not a single number; the statement of the limit and
the plot give it.

The separate document "Recommendations" of the tool prints these bounds.
It carries the notice that they are limits for relay loadability under
PRC-025-2 only and consider no other protection requirement.

## 3. Building blocks

The options of Table 1 are combinations of a small number of steps. They are
defined once here and referenced by name in section 4.

"Behind the element" means on the side of the current transformers away
from the Transmission system (section 6.1). Every sum below is taken per
operating configuration, over the units that are in service in it
(section 6.5).

### 3.1 S-SYNC: synchronous generation behind the element

```
P_s = sum(MW_c)
Q_s = q x sum(MW_n)
S_s = P_s + j Q_s
```

- `MW_c`: Real Power of each synchronous unit in service behind the
  element, MW. It is the Real Power basis `MW_b` unless the user entered a
  lower value for the configuration (section 6.6).
- `MW_n`: nameplate MVA x rated power factor of the same units, MW.
- `q`: 1.50 for the generating unit and the generator side of the GSU
  (Options 1, 2, 7, 8, 9); 1.20 for the high side of the GSU and the
  remote end of the line (Options 14a, 15a, 16a).
- `P_s` in MW, `Q_s` in Mvar, `S_s` in MVA.

Sources:

- Real Power is "100% of the gross MW capability reported to the
  Transmission Planner" (T1 pp. 9-10) or "100% of the aggregate generation
  gross MW reported to the Transmission Planner" (T1 pp. 12-14, 16-18)
  [Std].
- Reactive Power is "150% of the MW value, derived from the generator
  nameplate MVA rating at rated power factor" (T1 pp. 9-10, 12-14) or 120%
  of it (T1 pp. 16-18) [Std]. The MW value is nameplate MVA x rated power
  factor, not the reported MW: Eq. (1)-(2) compute 903 MVA x 0.85 = 767.6 MW
  and Q = 1.50 x 767.6 = 1151.3 Mvar, while the Real Power used in S is the
  reported 700.0 MW (Eq. (4), p. 59) [Guide].
- The 120% factor "differs from the 150 percent multiplier used in other
  applications to account for the Reactive Power losses in the GSU
  transformer" (p. 51; also p. 23) [Guide].
- If different seasonal capabilities are reported, the maximum is used; the
  Generator Owner may use a higher capability than reported (Att. 1, p. 6)
  [Std]. The tool takes the higher capability where the user entered one
  (`electedMw`), otherwise the reported one. It asks for the reported
  capability beside an elected one and forms no basis without it, so that
  an elected value below the reported capability cannot pass unseen
  [Tool].
- Summation over several units follows from the words "aggregate
  generation" [Std]; every worked example has one synchronous unit, so the
  summation itself is [Derived].

Worked number (Eq. (1)-(4), p. 59): 903 MVA at 0.85, 700.0 MW reported:
`MW_n` = 767.55 MW; with q = 1.50, `Q_s` = 1151.325 Mvar and
`S_s` = 1347.423 MVA at 58.7006 deg; with q = 1.20, `Q_s` = 921.06 Mvar and
`S_s` = 1156.871 MVA at 52.765 deg.

### 3.2 S-SIM: synchronous generation with simulated Reactive Power

```
S_s = sum(MW_c) + j Q_sim
```

- `Q_sim`: the maximum Reactive Power from the simulation, Mvar
  (`maxMvar`). It takes the place of the 150 % or 120 % term. The Real
  Power is unchanged and the margin is still 115 %.

Sources:

- The Real Power is "modeled in the simulation at 100% of the gross MW
  capability reported to the Transmission Planner" (pp. 66, 73, 92, 101,
  108) [Guide].
- `Q_sim` is "100% of the maximum gross Mvar output during field-forcing as
  determined by simulation" (T1 pp. 9-10) or the aggregate equivalent (T1
  pp. 12-14, 16-18) [Std]. It is an input taken from a simulation report.
- Simulation criteria (pp. 32-33) [Guide]: the Transmission system voltage
  is lowered to 0.85 per unit before field-forcing, at the remote end of
  the line or at the high side of the GSU as Table 1 prescribes. The
  generator starts at 100 percent of its reported maximum gross Real
  Power. The values taken are the highest Reactive Power during
  field-forcing and the voltage coincident with it.

[Tool] Which result is used for which operating configuration
(Rules 8.7). The simulation options are calculated for each operating
configuration of the element (section 6.5). For a configuration the first
of these is used:

1. a result entered on the element for that configuration;
2. a result entered on the element without a configuration. By it the
   user states that the result bounds every configuration of the element,
   those with fewer units in service included. The statement is listed in
   the basis of the result as a selection of the user;
3. for Options 1c, 2c, 7c, 8c and 9c only: the result entered on a
   synchronous unit. It is used when that unit is the only synchronous
   unit in service behind the element in the configuration, and no
   transformer lies between the relay and the unit. A result entered on a
   unit is never used for Options 14b, 15b and 16b.

Where none of the three is found, the option lacks an input in that
configuration and has no result.

Results of several units are never added: the sum of separate simulations
is not a simulation of the plant (register entry "Field-forcing result of
one unit"). With two or more synchronous units in service behind the
element the result is entered on the element.

A result is used only when all of this holds:

1. Reactive Power, coincident voltage in kV, place, Real Power before
   field-forcing, report reference, date and case are entered.
2. The place is the place of the relay: the generator bus for Options 1c,
   2c, 7c, 8c, 9c; for Options 14b, 15b, 16b the high side of the GSU when
   no line lies between the relay and the GSU, otherwise the remote end of
   the line (register entry "Place of a simulation result"). [Tool] An
   override that applies an option of the other side to the element does
   not change the place: a generator-side option named for a relay on the
   high side of the GSU or on a line takes a result of that place, and a
   result taken at the generator bus is not used for it. The voltage and
   the Reactive Power of the criterion are those at the relay.
3. The Real Power before field-forcing is at least the sum of `MW_c` of
   the synchronous units in service behind the element in the
   configuration; for a result entered on a unit, at least `MW_c` of that
   unit (register entry "Simulation result and the Real Power basis").
   Its Reactive Power is above 0 where a synchronous unit behind the
   element is in service in the configuration.
   A simulation that started from the lower Real Power the user entered
   for a configuration (section 6.6) may therefore be used for that
   configuration, and for no configuration with a higher sum of `MW_c`
   [decided by the owner on 2026-12-24]. Worked number (calculated): a
   steam turbine entered at 95 MW in the 1x1 configuration, simulated
   from 95 MW with 118 Mvar and 229.4 kV at the high side of its GSU:
   `S_c` = 1.15 x (95 + j118) MVA and the Option 15b limit of that
   configuration is 438.5 A.
4. A result entered for a configuration names a combination of units that
   is evaluated for the element. One entered for a combination that is not
   evaluated for the element is not used: a combination the user has
   de-selected, or one with no unit behind the element in service.

A result that fails one of these is not used and not converted; the option
then has no result and says why. A member of item 1 that is not entered
is asked for as a missing input at that member; a complete result that
fails item 2, 3 or 4 is reported as entered and not usable.

[Tool; decided by the owner on 2026-12-24] A hybrid element in a
configuration with the asynchronous resources alone in service (section
5.4). The result used for that configuration gives the voltage. Its
Reactive Power is not added: it is the Reactive Power of synchronous
units, and none is in service. The criterion is `S-ASYNC` alone (section
3.3). A result simulated with the resources alone holds a Reactive Power
of 0 Mvar and a Real Power before field-forcing of 0 MW, because no
synchronous unit ran in it; a result with 0 Mvar is used for no
configuration with a synchronous unit in service. Worked number
(calculated): a gas turbine and a battery storage of 20 MVA at a power
factor of 0.9 on one generator bus, the relay on the low-voltage side of
the GSU, a result of 46 Mvar at 13.25 kV for both in service and a result
of 0 Mvar at 12.42 kV for the storage alone:

- both in service, Options 8c and 11: Q = 1.15 x 46 + 1.30 x 20 x
  sin(acos(0.9)) = 64.23 Mvar at 13.25 kV;
- the storage alone: `S_c` = 1.30 x 20 MVA at a power factor of 0.9 =
  23.40 MW + j11.33 Mvar, and the limit is
  1000 x 26.00 / (sqrt(3) x 12.42) = 1208.6 A.

Why the place matters, on the Option 14b example (p. 100): 440.7 Mvar and
351.9 kV at the high side give a limit of 26.04 ohm secondary. With the
same Reactive Power and 0.85 x 345 kV, the voltage at the remote end
before field-forcing, the limit is 18.08 ohm. Using the high-side voltage
for the remote-end relay could allow a reach up to 44 % longer. During
field-forcing the voltage at the remote end is higher than 0.85 per unit,
and the Reactive Power there is lower by what the line takes up: the
result for the remote end is a pair of its own, not the high-side pair.

### 3.3 S-ASYNC: asynchronous generation behind the element

```
MVA_b = max(aggregate nameplate MVA, reported MVA)
P_a   = sum(MVA_b x pf)
Q_a   = sum(MVA_b x sin(acos(pf))) + sum(Mvar_d)
S_a   = P_a + j Q_a
```

- `MVA_b`: MVA basis of each asynchronous resource in service behind the
  element, MVA. The aggregate nameplate is unit MVA x number of units
  (`unitMva x unitCount`); the reported MVA is the capability reported to
  the Transmission Planner (`reportedMva`), where the user entered it.
- `pf`: rated power factor of the resource.
- `Mvar_d`: rated Mvar of each static or dynamic reactive power device
  behind the element (`ratedMvar`).
- `P_a` in MW, `Q_a` in Mvar, `S_a` in MVA.

Sources:

- Table 1: "the maximum aggregate nameplate MVA output at rated power factor
  (including the Mvar output of any static or dynamic reactive power
  devices)" (T1 pp. 11, 15, 19-21) [Std].
- The guidance sums the MW and Mvar capability of the generation equipment
  behind the relay and of the reactive devices "that contribute to the
  power flow through the relay" (pp. 41, 46-48, 54-56) [Guide].
- Eq. (64)-(65), (80)-(81), (126)-(127), (175)-(176), (183)-(184): P = 3 x
  40 MVA x 0.85 = 102.0 MW; Q = 15 Mvar + 5 Mvar + 3 x 40 MVA x
  sin(acos(0.85)) = 83.2 Mvar [Guide]. Device Mvar is added to the generator
  Mvar with the same sign, at its stated value, with no voltage correction.
- Summing P and Q separately for resources with different power factors is
  [Derived] from the Table 1 sentence; the examples have one group.
- Att. 1 (p. 6) describes the asynchronous basis as the site's aggregate
  maximum complex power capability "as reported to the Transmission
  Planner"; Table 1 and all examples use nameplate MVA at rated power
  factor. [Tool] The tool takes the larger of the two, so neither text is
  undercut (register entry "MVA basis of an asynchronous resource").
- A synchronous condenser is treated like a static reactive device at its
  rated Mvar [Tool: register entry "Synchronous condenser"].

Worked number (Eq. (64)-(67), pp. 77-78): three 40 MVA units at 0.85 with
15 Mvar and 5 Mvar: `S_a` = 102.0 + j83.214 = 131.638 MVA at 39.21 deg.
One 40 MVA unit alone (Eq. (56)-(59)): 34.0 + j21.071 = 40.0 MVA at
31.79 deg.

### 3.4 Bus voltage methods

**Nominal voltage** [Tool: register entry "Nominal voltage"]. `V_nom` is the
system nominal voltage entered in the drawing, line-to-line kV. It is never
the rated or tap voltage of a transformer winding. The examples do the
same: 345 kV with a GSU ratio of 22/346.5 (p. 57) [Guide].

- For a relay on the generator side of the GSU (Options 1 to 12), `V_nom`
  is the nominal voltage at the high-voltage terminals of the GSU.
- For a relay on the high side or at the remote end (Options 14 to 19), it
  is the nominal voltage at the relay location.

**Ratio chain** [Tool: register entry "Ratio chain"].

```
V   = k x V_nom x N_1 x N_2 x ... x N_m
N_i = in-service kV of the relay-side winding
      / in-service kV of the grid-side winding
```

- `k`: the per-unit factor of the option (0.95, 1.0 or the calculated
  `V_low`).
- `N_i`: the in-service ratio of the GSU and of every transformer between
  the relay and the GSU (section 7).
- `V` in kV at the relay location.

Table 1 names the GSU turns ratio only [Std]. With one transformer the
chain is the standard's own formula. Multiplying the ratios of all
transformers on the path extends it to collector systems with two
transformations. The voltage rise across a transformer between the relay
and the GSU is neglected, which gives the lower voltage.

**Voltage of every option** (Rules 8.8):

- 1a, 2a, 7a, 8a, 9a: `V = 0.95 x V_nom x ratio chain`
  (T1 pp. 9-14; Eq. (3)).
- 1b, 2b, 7b, 8b, 9b: `V = V_low x V_nom x ratio chain`, with `V_low`
  calculated from 0.85 per unit at the high-voltage terminals of the GSU
  (section 3.5; T1 pp. 9-14; Eq. (11)-(18)).
- 1c, 2c, 7c, 8c, 9c: the simulated generator bus voltage in kV,
  coincident with `Q_sim` (T1 pp. 9-14; pp. 65, 73, 92).
- 3, 4, 5a, 5b, 6, 10, 11, 12: `V = 1.0 x V_nom x ratio chain`
  (T1 pp. 10-15; Eq. (54), (58)).
- 13a: 1.0 x the rated voltage of the high-voltage winding of the UAT; no
  tap is applied (T1 p. 16; Eq. (141)).
- 13b: none. The limit is a measured current. Only the comparison of a
  51V-R at the voltage of the option needs a voltage; it uses that of
  Option 13a (section 4.14).
- 14a, 15a, 16a: `V = 0.85 x V_nom` at the relay location
  (T1 pp. 16-18; Eq. (146), (159), (166)).
- 14b, 15b, 16b: the simulated line voltage at the relay location in kV,
  coincident with `Q_sim` (T1 pp. 16-18; pp. 101, 108).
- 17, 18, 19: `V = 1.0 x V_nom` at the relay location
  (T1 pp. 19-21; Eq. (177), (185)).

**By application** (the nine applications of section 9.2):

- Relay at a synchronous unit: the voltage of Options 1a to 3.
- Relay at asynchronous resources: 1.0 per unit through the ratio chain.
- Generator side of the GSU, synchronous: as Options 7a to 9c; a 51V-C
  uses Option 3.
- Generator side of the GSU, asynchronous: 1.0 per unit through the ratio
  chain; a 51V-C uses Option 6.
- Generator side, both types (hybrid): the voltage of the synchronous
  option of the pair, in every operating configuration (section 5).
- UAT: Option 13a, the rated voltage of the UAT high-voltage winding.
- High side or remote end, synchronous: 0.85 per unit of the nominal
  voltage at the relay, or the simulated voltage there.
- High side or remote end, asynchronous: 1.0 per unit of the nominal
  voltage at the relay.
- High side or remote end, both types: the voltage of the synchronous
  option of the pair.

Notes.

- 0.95 per unit: the generator bus voltage is the 0.95 per unit nominal
  voltage at the high-side terminals multiplied by the GSU turns ratio,
  "excluding the impedance" (p. 38) [Guide]. With a 346.5 kV tap in
  service, 1.0 per unit gives 345 x 22 / 346.5 = 21.905 kV, not the 22 kV
  generator rated voltage (Eq. (54), p. 75) [Guide].
- Simulated generator bus voltage: the example states it as 0.989 per unit
  of the 22 kV generator rated voltage, 21.76 kV (pp. 65, 73, 92) [Guide].
  This is a different per-unit base from the 0.95 and 1.0 above. [Tool] The
  tool therefore takes simulated voltages in kV only.
- Simulated line voltage: the example states 1.02 per unit of the 345 kV
  line nominal voltage, 351.9 kV (pp. 101, 108) [Guide].
- High side and remote end: "Consideration of the voltage drop across the
  GSU transformer is not necessary" (p. 51) [Guide]. No turns ratio, tap or
  impedance is used.
- A voltage entered by an override takes the place of the voltage of the
  option as it is: no factor, ratio or tap is applied to it (section 11.5).

### 3.5 V-CALC: the calculated generator bus voltage of the "b" options

Table 1 (Options 1b, 2b, 7b, 8b, 9b): the calculated generator bus voltage
corresponding to 0.85 per unit nominal voltage on the high-side terminals
of the GSU, "including the transformer turns ratio and impedance" [Std].
The method is given only in the examples (pp. 61-64, 69-72, 85-88) [Guide].

#### 3.5.1 Model

The GSU transformer is a series impedance `Z = R + jX` between its
high-voltage terminals, held at `V_hs = 0.85` per unit, and its low-voltage
terminals at `V_ls`. `S = P + jQ` is the power that flows from the
low-voltage terminals into the transformer. All in per unit.

```
V_ls = V_hs + Z x conj(S / V_ls)
```

`V_hs` is the reference phasor (angle zero); `V_ls` is complex.

The standard prints this model for a pure reactance (`R = 0`), in polar
form (Eq. (14) and (15), p. 62):

```
theta = asin( P x X / (V_low x V_high) )
V_low = ( V_high x cos(theta)
          + sqrt( V_high^2 x cos(theta)^2 + 4 x Q x X ) ) / 2
```

- `theta`: angle by which the low-side voltage leads the high-side
  voltage.
- `V_low = abs(V_ls)`, `V_high = V_hs`, all in per unit.

They follow from `P = V_low x V_high x sin(theta) / X` and
`Q = (V_low^2 - V_low x V_high x cos(theta)) / X` [Derived]. The standard
prints "+/-" in front of the square root and uses the "+" root; the "-"
root is negative and has no physical meaning (section 12.5).

#### 3.5.2 Inputs and per-unit bases

Bases [Tool: register entry "Per-unit convention of the calculated
voltage"]:

- Power base: the MVA base of the GSU impedance (`impedance.baseMva`).
- Voltage base on the high side: `V_nom`. On the low side:
  `V_nom x N_gsu`, the nominal voltage referred through the tap in
  service (Eq. (18), (45), (105)).
- `Z = R + jX` is the nameplate impedance as entered, on its own MVA base,
  with no correction for the difference between the tap voltage and the
  nominal voltage. Att. 1 (p. 6) requires "the nameplate impedance at the
  nominal GSU transformer turns ratio" [Std]. Section 7 gives R and X.

The result does not depend on the power base, because `S x conj(Z)` is the
same on every base [Derived]. The example uses 767.6 MVA (p. 61).

Flow [Tool: register entry "Flow for the calculated voltage"]:

```
P = sum(MW_c) + sum(MVA_b x pf)
Q = 1.50 x sum(MW_n) + sum(MVA_b x sin(acos(pf)))
```

- The first sums are over the synchronous units, the second over the
  asynchronous resources.
- The sums are over every unit in service whose output leaves the plant
  through that GSU, whether the unit is behind the element or not.
- No 115 % or 130 % is applied: the margins enter the limit, not the
  voltage (Eq. (11), (12) and (22)) [Guide].
- Reactive devices and plant loads are not credited.
- The flow is formed for each operating configuration. It is never taken
  from an override.

The standard's method is written for one unit behind one transformer.
Using the flow of all units through the transformer is the same physics
for several units.

Worked inputs (pp. 61-62): P = 700.0 MW, Q = 1151.325 Mvar, X = 12.14 % on
903 MVA, R = 0. On the 903 MVA base: P = 0.775194, Q = 1.275,
X = 0.1214 per unit.

#### 3.5.3 The iteration printed in the standard (not used by the tool)

The standard solves its two equations by repetition: assume 0.95 per unit,
repeat "until Vlow-side converges"; "A convergence of less than one
percent (<1%) between iterations is considered sufficient" (pp. 62, 70, 86)
[Guide].

The example shows two passes and stops. With full precision the passes are:

- start: `V_low` = 0.95
- pass 1: theta = 6.692635 deg, `V_low` = 0.9991279, change 5.17 %.
  Printed: 6.7 deg, 0.9991.
- pass 2: theta = 6.362158 deg, `V_low` = 0.9996104, change 0.048 %.
  Printed: 6.3 deg, 0.9998.
- pass 3: theta = 6.359074 deg, `V_low` = 0.9996148, change 0.00044 %.
  Not printed.
- pass 5: theta = 6.359046 deg, `V_low` = 0.9996149, change below
  1e-9 per unit. Not printed.

The first change is above 1 % and the second is below, so the standard's
rule stops after two passes however "<1%" is read.

The tool does not iterate. This section is kept so that the printed
numbers of the standard can be traced (section 12.5).

#### 3.5.4 Closed form

Multiplying the model equation by `conj(V_ls)` and taking magnitudes gives
a quadratic in `u = abs(V_ls)^2` [Derived]:

```
A    = S x conj(Z)
b    = 2 x Re(A) + V_hs^2
disc = b^2 - 4 x abs(A)^2
abs(V_ls) = sqrt( (b + sqrt(disc)) / 2 )
```

- `S`, `Z`, `V_hs` in per unit as in 3.5.2; `A` is complex.
- `Re(A)`: real part of `A`. For a pure reactance `Re(A) = Q x X` and
  `abs(A)^2 = X^2 x (P^2 + Q^2)`.
- `abs(V_ls)`: the calculated low-side voltage `V_low`, per unit of
  `V_nom x N_gsu`.

The "+" root is the operating solution, the one the standard's iteration
converges to.

Worked number, the standard's example:

```
A    = (0.775194 + j1.275) x (-j0.1214) = 0.154785 - j0.094109
b    = 2 x 0.154785 + 0.85^2 = 1.032070
disc = 1.032070^2 - 4 x 0.032815 = 0.933909
V_low = sqrt( (1.032070 + 0.966390) / 2 ) = 0.999615 per unit
V     = 0.999615 x 345 x 22 / 346.5 = 21.896 kV
```

The closed form gives 0.9996149 per unit. The two passes printed in the
standard give 0.9996104 at full precision, and the standard prints 0.9998.

#### 3.5.5 What the tool does

- The closed form of 3.5.4 is the only method [Tool: register entry
  "Closed form of the calculated voltage"]. There is no setting for the
  method and no count of passes.
- The limiting load. While `disc > 0` the model has a solution. At
  `disc = 0` the two roots fall together: the flow is the largest the
  transformer can carry at 0.85 per unit on its high side. For Real Power
  alone through a reactance that is `P x X = V_hs^2 / 2`, with 45 degrees
  between the two voltages and `abs(V_ls) = V_hs / sqrt(2)` = 0.60104 per
  unit. Beyond it `disc < 0` and the model has no solution.
- The tool gives a voltage only when `disc` is greater than one part in
  a million of `b^2` [Tool: register entry "Closed form of the calculated
  voltage"; Rules 8.5]. At or below that, zero and every negative value
  included, the option is not available and says so. No value is put in
  its place. The reason is the arithmetic. `disc` is a difference, and
  its computed value differs from the true one by less than two parts in
  10^15 of `b^2`, whatever its own size. Next to the limit its sign is
  therefore decided by its last binary places, and read by its sign alone
  a flow just beyond the limit could be given a voltage. And the root of
  a small `disc` keeps few digits: at one part in 10^12 of `b^2` the
  voltage is right to 3 parts in 10^10 only, more than the one part in
  10^12 of section 2.6, so that rounding could decide an option whose
  limit is formed from that voltage. With one part in a million no flow
  at or beyond the limit is given a voltage, and a voltage that is given
  is right to better than one part in 10^12 (calculated: 3.3 parts in
  10^13 at most over 60 000 flows just above the bound, against exact
  arithmetic). What is withheld is the voltage of a flow next to the
  limit: within 5 parts in 10 million of it for Real Power through a
  reactance.
- `disc` is computed as `V_hs^4 + 4 x (Re(A) x V_hs^2 - Im(A)^2)`, the
  same value with the squares of `Re(A)` cancelled. Formed as
  `b^2 - 4 x abs(A)^2` it would lose its sign for a flow far beyond the
  limit.
- The voltage at the relay is `V = abs(V_ls) x V_nom x ratio chain`
  (section 3.4).
- It is calculated for every operating configuration (section 6.5). With
  fewer units in service the flow is smaller and the voltage lower.
- Several GSU transformers on one generator bus: the tool does not divide
  a flow between transformers. With equal in-service ratios the "b"
  options are not available and the other options are evaluated; with
  different ratios the element is not supported (section 8.3).
- A three-winding GSU is solved by its star equivalent (section 8.3).

Why the flow is not simply put through one of two parallel transformers:
for two identical transformers of the example, the pair is 12.14 % on
1806 MVA and gives 0.9316 per unit (20.406 kV). One transformer's
impedance with the whole flow gives 0.9996 per unit (21.896 kV), 7.3 % too
high and on the unsafe side.

### 3.6 Z-CHAIN: from apparent power to the limit of a distance element

The chain of the standard's examples, in relay ohms, for a mho element
(Eq. (5)-(8), pp. 59-60) [Guide]:

```
1. Z_pri = V^2 / conj(S)                 primary ohm; angle = arg(S)
2. Z_sec = Z_pri x CTR / PTR             secondary ohm
3. Z_sec_limit = Z_sec / m               m = 1.15 or 1.30
4. theta = arg(S) = atan2(Q, P)
5. Z_max = abs(Z_sec_limit) / cos(MTA - theta)
   The reach at the MTA shall be set less than Z_max.
```

- `S` in MVA, without margin; `V` in kV; `Z_max` in secondary ohm.
- The same steps are repeated in every distance example (Eq. (20)-(23),
  (25)-(28), (60)-(63), (85)-(88), (130)-(133), (148)-(151), (153)-(156),
  (179)-(182)).

The same limit as the tool forms it, in primary ohm, with the margin inside
the criterion `S_c` (section 5.3 gives `S_c`):

```
Z_lim      = V^2 / conj(S_c)
abs(Z_lim) = V^2 / abs(S_c)
theta      = atan2(Q_c, P_c)
```

- `S_c = P_c + j Q_c`: 1.15 x S_s, 1.30 x S_a, or their vector sum, MVA.
- `abs(Z_lim)` in primary ohm is the load impedance of the criterion. In
  relay ohms it equals `abs(Z_sec_limit)` of step 3.

Explanation of steps 3 and 5.

- Step 3: Table 1 says the impedance is "derived from 115% of" the Real and
  Reactive Power [Std]. Multiplying S by 1.15 divides the impedance by 1.15
  and leaves its angle unchanged. The examples divide the secondary
  impedance by 1.15 (Eq. (7)) or by 130 % (Eq. (62)) [Guide].
- Step 5: the examples assume a mho relay with a maximum torque angle of
  85 degrees (p. 60) [Guide]. A mho characteristic through the origin is a
  circle whose diameter lies on the MTA line and has the length of the
  reach setting. Its reach along the load angle is
  `reach x cos(MTA - theta)`. The load point lies on the circle when that
  equals `abs(Z_sec_limit)`, hence Eq. (8) [Guide for the formula, Derived
  for the geometry].
- The 85 degree MTA is an assumption of the examples, not a requirement.
  The tool uses the MTA setting of the element.

**The test for any characteristic** [Tool: register entry "Test of a
distance characteristic"; Rules 12]:

```
rho_max = the largest distance from the origin, along the ray at the
          angle theta, of a point of the operating characteristic,
          its boundary included
met when  rho_max < abs(Z_lim)
```

- The characteristic is built from the settings as entered: mho (with
  forward reach and reverse offset), lens, quadrilateral or polygon, then
  cut by blinders and by load encroachment where they are set. Where a
  mho or lens is entered with its diameter and a signed offset, the
  forward end of the diameter is the sum of the two entered numbers,
  converted once; it is not the sum of the two converted lengths, whose
  rounding would be any share of an end that lies next to the origin
  (Rules 12.1). Worked number (calculated, against 100-digit
  arithmetic): diameter 12.000001, offset -12, factor one third. The
  forward end is 3.3333333308e-7 ohm; the sum of the converted lengths
  is 3.3333333249e-7 ohm, and the reach at a right angle to the MTA,
  0.0011547005379 ohm, would be computed as 0.0011547005369 ohm.
- `rho_max` and `abs(Z_lim)` in primary ohm: every reach, offset and
  polygon point is converted once (section 2.3), and the comparison and
  the margin are formed in primary ohm like every comparison of section
  2.6. The reach along the ray is reported in relay ohms, converted after
  the comparison. `rho_max` is 0 when the ray does not meet the
  characteristic.
- Boundaries [Tool; Rules 12.1]. A boundary counts on the unfavourable
  side: a point on the outline of the shape or on a blinder is a point
  where the element operates, and a point on a limit of the load region
  of a load encroachment function, its angle limits included, is not
  blocked. Worked number (calculated): a mho with reach 12 ohm at 80
  degrees and load encroachment beyond 4 ohm from -30 to 30 degrees
  reaches 4 ohm along the ray at 29 degrees and `12 x cos(50 deg)` =
  7.713 ohm along the ray at 30 degrees.
- What double precision cannot tell [Tool; Rules 12.2]. Whether a ray
  passes through a corner of a polygon or beside it, and whether it
  touches a circle or passes it, has no reliable answer in the last
  binary place. A ray that cannot be told from one through the corner or
  along the tangent, within the rounding error of the arithmetic (about
  one part in `10^15`), is read as meeting the characteristic. A distance
  along the ray is formed from the coordinates of the shape, and where
  the reach is far smaller than the shape (a thin polygon through the
  origin, a lens with a comparator angle next to 1 degree) its rounding
  is more than the one part in `10^12` of section 2.6. The reach is
  therefore compared with the limit at the upper end of its rounding:
  every crossing of the ray with the characteristic is moved outward by
  16 units in the last binary place of the largest distance from the
  origin of what the shape is drawn from, and the largest distance of the
  set so formed is compared. For the crossing with an edge of a polygon
  the 16 units are divided by the sine of the angle between the ray and
  the edge, up to the end of the edge, because the rounding of that
  crossing grows by one over this sine as the ray comes near the
  direction of the edge. The sides of a quadrilateral and the blinders
  are lines at an entered angle; the distance to them is formed from the
  difference of that angle and the angle of the ray and needs no such
  division. The angle of the ray is not rounded for it. For an element
  tested turned by 180 degrees, or turned by the angle of a delta CT
  conversion, the tool forms the ray from the load angle, the
  orientation and that angle: the opposite ray is the same direction
  with the other sign, and the difference of two angles is held together
  with what double precision would round away (Rules 12.2). Worked number
  (calculated, against 100-digit arithmetic): blinders 0.001 ohm on
  either side of the origin at 30 degrees around a mho of 900000 ohm,
  tested turned by 180 degrees with the load angle at
  -149.99999990000063 degrees. The ray lies 1e-7 degree from the
  blinders and meets one at 572961.4117 ohm; with the angle minus 180
  degrees rounded to a double the distance would be 572961.2489 ohm, 2.8
  parts in 10^7 less. Whether the ray of a characteristic turned by a
  delta CT angle lies between the angle limits of a load encroachment
  region is decided on the double nearest to its angle: a ray that
  cannot be told from one on a limit, within 5e-14 degree, is not
  blocked. A part of the ray that blinders or the load region cut off by
  rounding alone counts in the same way. For a shape of ordinary
  proportions the bound is some 4 parts in `10^15` of the reach and
  changes no digit that is shown. Worked number (calculated, against
  80-digit arithmetic): a polygon 100000 ohm long and 0.0000014 ohm wide
  along the line from (-30000, -40000) to (30000, 40000), on the ray at
  53.3228851339 degrees, 0.19 degrees from its long side. The exact
  reach is 0.000208043140 ohm and the computed one 0.000208042578 ohm, 2.7
  parts in a million less. The bound is 16 x 2^-52 x 50000 ohm /
  sin(0.1928 deg) = 5.3e-8 ohm, and the reach compared is 0.000208095
  ohm. This is no tolerance on a setting; section 2.6 stays the only
  rule for a setting equal to its limit.
- The load angle is itself a calculated, rounded number: its last place
  is uncertain by up to some 3e-13 degree. Next to a blinder or a side
  of a quadrilateral that moves the distance by more than the bound
  above allows for. The tool therefore makes the comparison on the ray
  at that angle and on the two rays 1e-12 degree on either side of it,
  and the largest of the three distances is compared with the limit
  (Rules 12.2) [Tool]. Worked number (calculated): blinders 0.001 ohm
  on either side of the origin at 60 degrees around a mho of 900000 ohm,
  the load at 60 degrees less 1e-7 degree. The ray meets a blinder at
  572958 ohm and the ray 1e-12 degree nearer to it 5.7 ohm further out.
  Away from such a line the three distances agree to parts in 1e14.

Reason: the element must be set less than the impedance of the option's
load [Std]. Every lighter load at the same power factor has a larger
impedance on the same ray, so the element must not operate anywhere on the
ray from `abs(Z_lim)` outward.

For a mho through the origin `rho_max = reach x cos(MTA - theta)`, and the
test is the standard's Eq. (8). The worked examples are reproduced.

For a mho that contains the origin, with reverse reach `o` behind the
origin, the largest forward reach at the MTA is [Derived]:

```
max reach = z x (z + o x cos(d)) / (z x cos(d) + o)
```

- `z = abs(Z_lim)`, `d = MTA - theta`, `o` in the same ohms as `z`;
  `o = 0` gives `z / cos(d)`.
- The value is that of the circle alone, without blinders and load
  encroachment. Every forward reach below it meets the limit; the value
  itself does not.
- Where `z x cos(d) + o` is not greater than 0 while `z + o x cos(d)` is,
  every forward reach meets the limit on that ray. Where `z + o x cos(d)`
  is not greater than 0, the reverse reach alone reaches the limit and no
  forward reach meets it.
- An element tested turned by 180 degrees has `d = MTA - theta + 180`
  degrees. An element tested both ways has both rays; the smaller value
  is reported, and none where no forward reach meets the limit on one of
  them (Rules 12.2).

Worked numbers (calculated, on the Option 1a limit of 6.987 ohm secondary
at 58.70 deg, MTA 85 deg):

- No offset: largest reach 7.793 ohm. With a reverse offset of 2.5 ohm:
  7.357 ohm.
- A reach of 8.3 ohm reaches 7.441 ohm along the load ray without offset
  and 7.845 ohm with a reverse offset of 2.5 ohm. The Option 1b limit of
  7.735 ohm lies between them. An offset that is not entered is therefore
  never read as zero.

Orientation [Tool: register entry "Orientation of a distance element"]:

- Directional toward the Transmission system: tested as entered.
- Directional toward the generating units: tested turned by 180 degrees,
  because exported power appears in its reverse direction. What then lies
  on the load ray is its reverse offset. It leaves the study only when the
  turned characteristic cannot operate for exported load.
- No direction stated: tested both ways; the larger `rho_max` decides,
  and the orientation as entered where the two are equal.

Worked numbers (calculated): reach 6 ohm, reverse offset 7.5 ohm, MTA
85 degrees, no direction stated, on the limits of the standard's example
at 58.70 degrees. Against 7.735 ohm (Option 1b) the largest forward reach
is 7.748 ohm as entered and 13.840 ohm turned: 7.748 ohm. Against
6.987 ohm (Option 1a) it is 6.960 ohm as entered and 1.485 ohm turned:
1.485 ohm, so the reach of 6 ohm meets Option 1b and not Option 1a.

Example: a mho with forward reach 20 ohm, reverse offset 8 ohm and MTA
85 degrees, directional toward the generating units, reaches 8.37 ohm
along the Option 1a load ray, beyond the limit of 6.987 ohm.

Reshaped characteristics. The guidance accepts blinders, a lenticular
characteristic, an offset or load encroachment as ways to meet the
criteria, and cautions that a reshaped characteristic may overlap the
generator capability at other Real Power levels (p. 34) [Guide]. The tool
tests the load point of the option only, and warns when an element meets
the option only because of its shape. Other load levels stay with the user
(section 13.2).

### 3.7 I-CHAIN: from apparent power to the pickup limit of an overcurrent element

The chain of the standard's examples (Eq. (33)-(35), p. 68) [Guide]:

```
1. I_pri   = conj(S) x 1000 / (sqrt(3) x V)     primary A; angle = -arg(S)
2. I_sec   = I_pri / CTR                        secondary A
3. I_limit = m x abs(I_sec)                     m = 1.15, 1.30 or 1.50
   The pickup shall be set greater than I_limit.
```

- `S` in MVA, without margin; `V` in kV.
- Repeated in every overcurrent example (Eq. (47)-(49), (51)-(53),
  (68)-(70), (93)-(95), (107)-(109), (123)-(125), (138)-(140), (161)-(163),
  (168)-(170), (172)-(174), (187)-(189)).

The same limit as the tool forms it, in primary A:

```
I_lim = 1000 x abs(S_c) / (sqrt(3) x V)
```

- `S_c`: the criterion with its margin, MVA; `V` in kV; `I_lim` in A.
- `I_lim / CTR` equals `I_limit` of step 3.

Notes.

- Only the magnitude is compared with the pickup. Some examples carry the
  current as a magnitude and others as a phasor with the angle `-arg(S)`;
  the limit is the same [Guide]. The angle matters only when currents of
  different generation types are added (section 5).
- "set greater than 115% of the calculated current" [Std]: the margin
  multiplies the current (Eq. (35)) [Guide]. Because the current is
  proportional to abs(S), this equals the current of 1.15 x S.

### 3.8 Summary of margins and Reactive Power factors

Sources: Table 1, pp. 9-21 [Std].

- Synchronous, at the unit or on the generator side of the GSU, "a":
  margin 1.15; Q = 1.50 x `MW_n`; voltage 0.95 per unit through the ratio
  chain.
- The same, "b": margin 1.15; Q = 1.50 x `MW_n`; voltage calculated from
  0.85 per unit on the high side.
- The same, "c": margin 1.15; Q = simulated Mvar; voltage simulated.
- Synchronous, high side or remote end, "a": margin 1.15;
  Q = 1.20 x `MW_n`; voltage 0.85 per unit of nominal.
- The same, "b": margin 1.15; Q = simulated Mvar; voltage simulated at the
  relay location.
- Asynchronous, at the resources or on the generator side of the GSU:
  margin 1.30; Q at rated power factor plus reactive devices; voltage
  1.0 per unit through the ratio chain.
- Asynchronous, high side or remote end: margin 1.30; the same Q; voltage
  1.0 per unit of nominal.
- Asynchronous, Option 5b: no margin; the capability of the resources and
  devices against the lower tolerance of the element; voltage 1.0 per
  unit through the ratio chain.
- Voltage-controlled overcurrent, Options 3 and 6: setting below 75 % of
  the bus voltage; no power; voltage 1.0 per unit through the ratio
  chain.
- UAT, Option 13a: margin 1.50 on the current of the nameplate MVA at
  1.0 per unit of the winding voltage.
- UAT, Option 13b: margin 1.50 on the measured current.

### 3.9 Reference pseudo-code

The building blocks in executable form, in primary quantities. `units` are
the units in service behind the element in one operating configuration.

```
SQRT3 = sqrt(3)

s_sync(units, q):                 # q = 1.50 or 1.20
    P = sum(u.MW_c for u in units)
    Q = q * sum(u.MVA * u.pf for u in units)
    return complex(P, Q)

s_sim(units, Q_sim):
    return complex(sum(u.MW_c for u in units), Q_sim)

s_async(resources, devices):
    P = sum(r.MVA_b * r.pf for r in resources)
    Q = sum(r.MVA_b * sin(acos(r.pf)) for r in resources)
    Q = Q + sum(d.Mvar for d in devices)
    return complex(P, Q)

criterion(S_s, S_a):              # either part may be absent
    return 1.15 * S_s + 1.30 * S_a

v_ratio(k, V_nom, ratios):        # k = 0.95, 1.0 or v_low
    V = k * V_nom
    for N in ratios: V = V * N
    return V

v_low(P, Q, R_pu, X_pu, base_MVA, V_hs = 0.85):
    S = complex(P, Q) / base_MVA
    A = S * conj(complex(R_pu, X_pu))
    b = 2 * A.real + V_hs^2
    disc = b^2 - 4 * abs(A)^2
    if disc <= 1e-6 * b^2: option not available     # section 3.5.5
    return sqrt((b + sqrt(disc)) / 2)

z_lim(S_c, V):                    # primary ohm and load angle
    return V^2 / abs(S_c), degrees(atan2(S_c.imag, S_c.real))

mho_through_origin_met(reach_pri, MTA, S_c, V):
    z, theta = z_lim(S_c, V)
    return reach_pri * cos(radians(MTA - theta)) < z

i_lim(S_c, V):                    # primary A
    return 1000 * abs(S_c) / (SQRT3 * V)

overcurrent_met(pickup_pri, S_c, V):
    return pickup_pri > i_lim(S_c, V)

v_control_lim(V):                 # Options 3 and 6, V at 1.0 per unit
    return 0.75 * V               # met iff setting_pri_kV < result

uat_13a(uats):                    # each: max MVA, rated kV of HV winding
    return 1.50 * sum(1000 * t.MVA / (SQRT3 * t.kV) for t in uats)

uat_13b(uats):                    # each: measured primary A
    return 1.50 * sum(t.I_measured for t in uats)
```

Calls per option (`Vr` is `v_ratio`, `Zl` is `z_lim`, `Il` is `i_lim`):

```
1a, 7a      Zl(1.15 * s_sync(u, 1.50), Vr(0.95, ...))
1b, 7b      Zl(1.15 * s_sync(u, 1.50), Vr(v_low(...), ...))
1c, 7c      Zl(1.15 * s_sim(u, Q_sim), V_sim_gen)
2a, 8a, 9a  Il(1.15 * s_sync(u, 1.50), Vr(0.95, ...))
2b, 8b, 9b  Il(1.15 * s_sync(u, 1.50), Vr(v_low(...), ...))
2c, 8c, 9c  Il(1.15 * s_sim(u, Q_sim), V_sim_gen)
3, 6        v_control_lim(Vr(1.0, ...))
4, 10       Zl(1.30 * s_async(r, d), Vr(1.0, ...))
5a, 11, 12  Il(1.30 * s_async(r, d), Vr(1.0, ...))
5b          the test of section 4.6
13a         uat_13a(uats)
13b         uat_13b(uats)
14a         Zl(1.15 * s_sync(u, 1.20), 0.85 * V_nom)
14b         Zl(1.15 * s_sim(u, Q_sim), V_sim_line)
15a, 16a    Il(1.15 * s_sync(u, 1.20), 0.85 * V_nom)
15b, 16b    Il(1.15 * s_sim(u, Q_sim), V_sim_line)
17          Zl(1.30 * s_async(r, d), 1.0 * V_nom)
18, 19      Il(1.30 * s_async(r, d), 1.0 * V_nom)
hybrid      the synchronous call with criterion(S_s, S_a)
```

### 3.10 T-CURVE: operating time of an overcurrent element and its tolerances

The operating time is read by Option 5b (section 4.6) and by the checks of
Exclusions 6 and 7 (section 9.6), and by nothing else (Rules 14).

```
M = I / I_pickup
```

- `I`: the current, primary A; `I_pickup`: the pickup, primary A;
  `M`: multiple of pickup. For `M <= 1` the element does not operate.
- `TD`: the time dial; `t`: operating time in seconds.

Curves of IEEE C37.112 and IEC 60255-151:

```
IEEE moderately inverse   t = TD x (0.0515 / (M^0.02 - 1) + 0.114)
IEEE very inverse         t = TD x (19.61 / (M^2 - 1) + 0.491)
IEEE extremely inverse    t = TD x (28.2 / (M^2 - 1) + 0.1217)
IEC standard inverse      t = TD x 0.14 / (M^0.02 - 1)
IEC very inverse          t = TD x 13.5 / (M - 1)
IEC extremely inverse     t = TD x 80 / (M^2 - 1)
IEC long-time inverse     t = TD x 120 / (M - 1)
IEC short-time inverse    t = TD x 0.05 / (M^0.04 - 1)
definite time             t = the set delay, for M > 1
I2t                       t = delay x (reference multiple / M)^2
parametric                t = TD x (a / (M^p - 1) + b)
```

The delay of an I2t curve is greater than 0: a delay of 0 s is refused and
is never read as an instantaneous element. Every value of a curve has a
range with an upper bound far outside any relay (Rules 19.3, item 9), and
inside the ranges every operating time is a finite number. A time dial of
0 is a setting of some relays and a valid entry [Tool; Rules 14.1]: every
curve with `TD` then gives 0 s, and the element is read as one that
operates without delay above pickup.

Curves of two manufacturer families are calculated from constants listed in
Rules 14.1; those constants are manufacturer data [Tool: register entry
"Manufacturer curve constants and relay presets"].

A curve entered by points [Tool: register entry "Time curve entered by
points"]:

- between the points: straight lines on log-log axes;
- between pickup and the first point: the time of the first point;
- above the last point: 0 s. The curve is not extrapolated.

A curve is thus never read as slower than its points. A test can fail
because a curve was entered too short, and never pass because of it.

Tolerances (the lower tolerance of Figure A, p. 22):

```
I_low    = I_pickup x (1 - e_I / 100)
I_b      = I_low, or as entered for a no-trip multiple above 1
t_low(I) = max(0, t(I / I_b) x (1 - e_t / 100) - d_t)      for I > I_low
```

- `I_low`: the lowest current at which the element can pick up, primary A.
- `e_I`: minus tolerance of the pickup, percent. A relay that states a
  no-trip multiple `n` instead has `I_low = I_pickup x n`.
- `I_b`: the current that the multiples of the curve refer to, primary A.
  With a tolerance in percent, and with a no-trip multiple of 1 or less,
  it is `I_low`: the curve moves down with the pickup. With a no-trip
  multiple above 1, as trip units state it, the element operates only
  above `I_low`, and the published curve is drawn against the setting
  or against the current at which the unit picks up: that depends on
  the manufacturer [decided by the owner on 2026-12-28]. The user enters
  which (`curveMultiplesOf`): `setting` gives `I_b = I_pickup`,
  `pickupCurrent` gives `I_b = I_low`. [Tool] The entry has no default.
  Where such an element has a time read from its curve and the entry is
  not made, it is a missing input and no time is read; where the no-trip
  multiple is not above 1, or the time does not depend on the current,
  the entry is not asked for. Read in multiples of `I_low` every time is
  longer, so that reading in place of an entry would favour an element
  whose curve is drawn against the setting (Rules 14.2).
- `e_t`: minus tolerance of the time, percent; `d_t`: minus tolerance of
  the time, seconds. Both are applied together, which gives the earlier
  time for either wording of a manufacturer.
- `t_low(I)`: the fastest operating time at the current `I`, seconds. It
  is infinite for `I <= I_low`.
- A curve entered by points can have a second set of points for its lower
  tolerance limit, the lower curve. For `I > I_low` the time is then read
  from the lower curve at the multiple of the pickup setting,
  `I / I_pickup` (with a no-trip multiple above 1 at `I / I_b` as
  entered), and the time tolerance is applied to it like to every
  other time: `t_low(I) = max(0, t_lower(I / I_pickup) x (1 - e_t / 100) - d_t)`.
  A lower curve that already states the fastest times of the relay has
  both time tolerances entered as 0. The lower curve is read like the
  curve itself: the time of its first point below that point, 0 s above
  its last point. It is nowhere slower than the curve itself over the
  multiples that both cover; one that is slower is refused. `I_low` is
  still formed with the minus tolerance of the pickup (Rules 14.1 and
  14.2).

Worked numbers (calculated). A trip unit with an I2t curve of 5 s at 6
times a setting of 1000 A primary, no trip below 1.05 times the setting,
no time tolerance:

```
I_low = 1000 x 1.05 = 1050 A
curve drawn against the setting (I_b = 1000 A):
at 6000 A:   M = 6000 / 1000 = 6      t_low = 5 x (6 / 6)^2 = 5.00 s
t_low = 2 s at M = 6 x sqrt(5 / 2) = 9.4868: 9486.8 A
curve drawn against the pickup current (I_b = 1050 A):
at 6000 A:   M = 6000 / 1050 = 5.714  t_low = 5 x (6 / 5.714)^2 = 5.51 s
t_low = 2 s at M = 9.4868: 9.4868 x 1050 = 9961.2 A
```

A lower curve with the points (2, 8 s) and (4, 2 s), time tolerance minus
5 % and minus 0.05 s, at 3 times pickup:

```
on the line between the points:  t = 32 / M^2 = 32 / 9 = 3.556 s
t_low = 3.556 x 0.95 - 0.05 = 3.328 s
```

[Tool] None of the three tolerances has a default, and neither has the
entry that says what the curve of a trip unit is drawn against. One that
is not entered is a missing input and is never read as zero, because
zero would favour the element. An entered 0 is a value: it states that the element has no
tolerance on that side.

Worked number: section 9.6 (Exclusion 6).

## 4. Option-by-option basis

### 4.1 Overview of the 34 options

`spec/table1.json` carries the Table 1 text of each option. The list below
is the structured reading. Power blocks are those of sections 3.1 to 3.3.

Generating units:

- **1a, 1b, 1c**: synchronous generating unit; phase distance (21) toward
  the Transmission system. Power S-SYNC(1.50), for 1c S-SIM. Voltage
  0.95 per unit (1a), calculated (1b), simulated (1c). Margin 1.15.
  T1 p. 9. Examples pp. 59-60, 61-65, 65-67.
- **2a, 2b, 2c**: the same unit; phase overcurrent (50, 51, 51V-R). Power
  and voltage as 1a, 1b, 1c. Margin 1.15. T1 p. 10. Examples pp. 67-68,
  69-72, 73-74.
- **3**: the same unit; voltage-controlled overcurrent (51V-C). Setting
  below 75 % of the bus voltage at 1.0 per unit. T1 p. 10. Example
  pp. 74-75.
- **4**: asynchronous generating unit; 21 toward the Transmission system.
  Power S-ASYNC. Voltage 1.0 per unit. Margin 1.30. T1 p. 11. Example
  pp. 75-77.
- **5a**: the same; 50, 51, 51V-R. Margin 1.30. T1 p. 11. Example
  pp. 77-79.
- **5b**: the same; the lower tolerance of the element against the
  capability, no margin. T1 p. 11; Figure A, p. 22. Example pp. 79-80.
- **6**: the same; 51V-C, as Option 3. T1 p. 11. Example pp. 74-75.

Generator side of the GSU:

- **7a, 7b, 7c**: synchronous; 21 toward the Transmission system. As 1a,
  1b, 1c for the aggregate. T1 p. 12. Examples pp. 80-83 (7a with 10),
  61-65, 65-67.
- **8a, 8b, 8c**: synchronous; 50, 51. As 2a, 2b, 2c for the aggregate.
  T1 p. 13. Examples pp. 83-85, 85-88, 91-93.
- **9a, 9b, 9c**: synchronous; directional overcurrent (67) toward the
  Transmission system. Arithmetic of 8a, 8b, 8c. T1 p. 14.
- **10**: asynchronous only; 21 toward the Transmission system. S-ASYNC,
  1.0 per unit, margin 1.30. T1 p. 15. Example pp. 93-95.
- **11**: asynchronous only; 50, 51. Margin 1.30. T1 p. 15. Example
  pp. 95-97.
- **12**: asynchronous only; 67 toward the Transmission system.
  Arithmetic of 11. T1 p. 15.

Unit auxiliary transformer:

- **13a**: 50, 51 at the high-side terminals that trip the generator;
  150 % of the current of the UAT nameplate MVA. T1 p. 16. Example p. 97.
- **13b**: the same relays; 150 % of the measured current. T1 p. 16.
  No numbers in the standard.

High side of the GSU or remote end of the line:

- **14a, 14b**: synchronous; 21 toward the Transmission system. Power
  S-SYNC(1.20), for 14b S-SIM. Voltage 0.85 per unit of nominal (14a),
  simulated (14b). Margin 1.15. T1 p. 16. Examples pp. 98-100, 100-103.
- **15a, 15b**: synchronous; supervisory 50, and 51. As 14a, 14b.
  T1 p. 17. Examples pp. 103-106, 107-109.
- **16a, 16b**: synchronous; supervisory 67, and 67, toward the
  Transmission system. Arithmetic of 15a, 15b. T1 p. 18.
- **17**: asynchronous only; 21 toward the Transmission system. S-ASYNC,
  1.0 per unit of nominal, margin 1.30. T1 p. 19. Example pp. 109-111.
- **18**: asynchronous only; supervisory 50, and 51. Margin 1.30.
  T1 p. 20. Example pp. 111-113.
- **19**: asynchronous only; supervisory 67, and 67. Arithmetic of 18.
  T1 p. 21.

Inputs are named in words in each section. The field names of the tool:

- synchronous unit: `grossMwReported`, `electedMw`, `nameplateMva`,
  `ratedPf`;
- asynchronous resource: `unitMva`, `unitCount`, `ratedPf`, `reportedMva`;
  reactive device: `ratedMvar`;
- system nominal voltage: `nominalKv` of a bus, line or grid symbol;
- transformer: rated kV of each winding, the tap in service, the
  impedance with its `baseMva`;
- simulation result: `maxMvar`, `coincidentKv`, `location`, `initialMw`,
  `reference`, `date`, `case`;
- element: the installed CT and VT, the programmed ratios, the settings
  with their units.

"Worked number" gives the result of the standard's example: the value
printed in the standard and the value obtained from the example inputs at
full precision, at the relay (secondary) and in primary. Example inputs:
pp. 57-58 and section 12.9.

### 4.2 Options 1a, 1b, 1c: synchronous generating unit, phase distance (21)

Applies when [Std, T1 p. 9]:

- Application: "Synchronous generating unit(s), including Elements utilized
  in the aggregation of dispersed power producing resources".
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".
- Location: at the generating unit, with current and voltage taken on the
  generator side of the GSU transformer (Figure 5, p. 37: 25000/5 CT and
  200/1 PT at the generator) [Guide].
- The relay measures the generator terminal voltage divided by the
  generator stator current (p. 33) [Guide].

Guidance: pp. 38-39. The three options are alternatives; the entity uses
any one (Att. 1, p. 6) [Std].

[Tool] The tool applies these options to a relay that carries one unit or
a part of the units that enter the GSU (section 9.2).

#### Option 1a

Inputs: for each synchronous unit behind the element, the Real Power
(reported, or elected if higher), nameplate MVA and rated power factor;
the system nominal voltage at the high-voltage terminals of the GSU; the
in-service ratio of the GSU; the installed CT and VT ratios; the
characteristic, reach, MTA and direction of the element.

```
1. S_s = S-SYNC(q = 1.50)                         Eq. (1), (2), (4)
2. V = 0.95 x V_nom x ratio chain                 Eq. (3)
3. S_c = 1.15 x S_s
4. abs(Z_lim) = V^2 / abs(S_c),  theta = arg(S_c)       Eq. (5)-(7)
5. test of section 3.6; for a mho through the origin:
   reach < abs(Z_lim) / cos(MTA - theta)                Eq. (8)
```

`S` in MVA, `V` in kV, `Z_lim` and the reach in primary ohm.

Worked number (pp. 59-60): P = 700.0 MW, `MW_n` = 767.55 MW,
Q = 1151.325 Mvar, V = 20.8095 kV, abs(S_s) = 1347.423 MVA at 58.7006 deg.

- Primary: abs(Z_lim) = 0.279462 ohm.
- At the relay (x 25): Z_sec = 8.034526 ohm without margin, 6.986545 ohm
  with it; largest mho reach at 85 deg: 7.793211 ohm.
- Printed: `Z_max < 7.793 ohm` at 85.0 deg.

#### Option 1b

Inputs: as Option 1a, plus the nameplate impedance of the GSU with its MVA
base, and the same unit data for every unit whose output leaves through
that GSU.

```
1. S_s = S-SYNC(q = 1.50)                         Eq. (9), (10), (19)
2. V_low = V-CALC (section 3.5)                   Eq. (11)-(17)
3. V = V_low x V_nom x ratio chain                Eq. (18)
4. S_c = 1.15 x S_s; then as steps 4 and 5 of 1a  Eq. (20)-(23)
```

The voltage calculation uses P and Q without the 115 %; the 115 % is
applied in step 4 only (Eq. (11), (12) and (22)) [Guide].

Worked number (pp. 61-65): `V_low` = 0.999615 per unit, V = 21.896326 kV.

- Primary: abs(Z_lim) = 0.309414 ohm.
- At the relay: 7.735362 ohm with margin; largest mho reach at 85 deg:
  8.628487 ohm.
- Printed: `Z_max < 8.633 ohm` at 85.0 deg. The standard's two passes at
  full precision give 8.628411 ohm (section 12.5).

#### Option 1c

Inputs: the Real Power of the units as in 1a; a usable simulation result at
the generator bus (section 3.2); the installed CT and VT ratios; the
element settings.

```
1. S_s = sum(MW_c) + j Q_sim                      Eq. (24)
2. V = simulated generator bus voltage, kV
3. S_c = 1.15 x S_s; then as steps 4 and 5 of 1a  Eq. (25)-(28)
```

"Once these values are determined, the remainder of the calculation is the
same as Options 1a and 1b" (p. 65) [Guide]. Neither the GSU ratio nor the
GSU impedance is used; they are inside the simulation.

Worked number (pp. 65-67): `Q_sim` = 827.4 Mvar, V = 0.989 x 22 kV =
21.758 kV, abs(S_s) = 1083.785 MVA at 49.77 deg.

- Primary: abs(Z_lim) = 0.379837 ohm.
- At the relay: 9.495915 ohm with margin; largest mho reach at 85 deg:
  11.625430 ohm.
- Printed: `Z_max < 11.63 ohm` at 85.0 deg.

### 4.3 Options 2a, 2b, 2c: synchronous generating unit, phase overcurrent (50, 51, 51V-R)

Applies when [Std, T1 p. 10]:

- Application: as Options 1a-1c.
- Relay type: "Phase overcurrent relay (e.g., 50, 51, or 51V-R –
  voltage-restrained)".
- Location: at the generating unit, current taken on the generator side of
  the GSU (Figure 5, p. 37) [Guide].
- Direction: Table 1 gives no direction for these elements; a
  non-directional overcurrent element responds to generator output and is
  in scope.

Guidance: pp. 39-40.

[Tool] The long-time, short-time and instantaneous elements of a
low-voltage trip unit with adjustable settings are evaluated under the
overcurrent rows. Footnote 1 (p. 1) makes such devices relays and Att. 1
(p. 8) says the relay type column also covers trip unit designations; no
row names them (register entry "Trip unit elements").

#### Option 2a

Inputs: as Option 1a without the VT ratio and the distance settings; the
pickup setting. For a 51V-R also the full restraint voltage and the points
of the restraint characteristic.

```
1. S_s = S-SYNC(q = 1.50)                         Eq. (29), (30), (32)
2. V = 0.95 x V_nom x ratio chain                 Eq. (31)
3. S_c = 1.15 x S_s
4. I_lim = 1000 x abs(S_c) / (sqrt(3) x V)        Eq. (33)-(35)
   The pickup shall be set greater than I_lim.
```

`S` in MVA, `V` in kV, `I_lim` in primary A.

Worked number (pp. 67-68): current without margin 37383.61 A primary,
7.476722 A at the relay.

- Primary: `I_lim` = 42991.15 A.
- At the relay (CT 25000/5): 8.598231 A.
- Printed: `I_sec limit > 8.598 A`.

#### Option 2b

Inputs: as Option 2a plus the GSU impedance data of Option 1b.

```
1. S_s = S-SYNC(q = 1.50)                         Eq. (36), (37), (46)
2. V_low = V-CALC (section 3.5)                   Eq. (38)-(44)
3. V = V_low x V_nom x ratio chain                Eq. (45)
4. I_lim = 1000 x abs(1.15 x S_s) / (sqrt(3) x V) Eq. (47)-(49)
```

Worked number (pp. 69-72): V = 21.896326 kV.

- Primary: `I_lim` = 40857.33 A.
- At the relay: 8.171466 A.
- Printed: `I_sec limit > 8.178 A`. The standard's two passes at full
  precision give 8.171502 A.

#### Option 2c

Inputs: as Option 1c with the pickup setting in place of the distance
settings.

```
1. S_s = sum(MW_c) + j Q_sim                      Eq. (50)
2. V = simulated generator bus voltage, kV
3. I_lim = 1000 x abs(1.15 x S_s) / (sqrt(3) x V) Eq. (51)-(53)
```

Worked number (pp. 73-74): current without margin 28758.33 A.

- Primary: `I_lim` = 33072.08 A.
- At the relay: 6.614416 A.
- Printed: `I_sec limit > 6.622 A`.

#### Voltage-restrained elements (51V-R)

What the standard says:

1. Table 1 lists the 51V-R in the same row as the 50 and the 51 and gives
   one criterion for all three (Options 2a-2c, T1 p. 10; Option 5a,
   T1 p. 11) [Std].
2. The examples are headed for 50, 51 or 51V-R relays alike and print one
   limit (pp. 67-74, 77-79) [Guide].
3. The relay-type discussion says only that these relays "change their
   sensitivity as a function of voltage" (p. 35) [Guide]. The standard
   gives no restraint characteristic and does not say at which restraint
   voltage the pickup is compared.

[Tool] Two comparisons are therefore made, and a choice of the user says
which of them decides (Rules 13.1; section 11.4):

```
1. at full restraint voltage:    I_pickup > I_lim
2. at the voltage of the option: I_eff > I_lim
      v     = V / V_full
      I_eff = k(v) x I_pickup
```

- `I_pickup`: the pickup setting, primary A. It is defined at full
  restraint voltage.
- `V`: the voltage of the option, kV; `V_full`: the full restraint voltage
  of the relay, primary kV line-to-line.
- `k(v)`: the multiplier of the restraint characteristic at `v`, read
  from the points the user entered: straight lines between the points, the
  first and the last multiplier held outside them, the lower multiplier at
  a step (register entry "Restraint characteristic of a 51V-R"). It is
  never above 1. A voltage equal to the voltage of a step is at the step
  (section 2.6). The characteristic has at least two points: a single
  point would be the same multiplier at every voltage and is refused
  (Rules 13.1).
- `I_eff`: the effective pickup, primary A.

The choice, in the words of the tool: "A voltage-restrained overcurrent
element (51V-R): which pickup is compared with the limit?"

- **The pickup setting at 100 % restraint voltage** (the default):
  comparison 1 decides. It is the comparison of the standard's examples.
  Comparison 2 is calculated as well when the restraint data are entered.
- **The effective pickup at the voltage of the option** (the more
  conservative): comparison 2 decides. The restraint data are then
  required; no rated voltage is assumed in their place.

Both comparisons are shown wherever both can be calculated. When they give
different outcomes for an option, the tool warns, whichever is in effect.
The choice acts on every current option of a 51V-R except Option 5b.

Worked numbers (calculated):

- Option 2a example: the bus voltage is 20.81 kV, 0.9459 per unit of the
  22 kV rated voltage. With a multiplier of 0.9459 at that voltage,
  comparison 2 needs a pickup above 8.598 / 0.9459 = 9.090 A at the relay
  where comparison 1 needs 8.598 A.
- Pickup 45000 A, `I_lim` = 42991 A, multiplier 0.90: `I_eff` = 40500 A,
  not met, margin -5.8 %. The pickup setting alone gives +4.7 %.

### 4.4 Option 3: synchronous generating unit, voltage-controlled overcurrent (51V-C)

Applies when [Std, T1 p. 10]:

- Application: as Options 1a-1c.
- Relay type: phase time overcurrent relay (51V-C), "voltage controlled
  (Enabled to operate as a function of voltage)".
- Location: at the generating unit; the control voltage is the generator
  bus voltage.
- Direction: not relevant.

Inputs: the system nominal voltage at the high-voltage terminals of the
GSU; the in-service ratio of the GSU; the voltage control setting, with
its unit and whether it is line-to-line or line-to-neutral; the installed
and programmed VT ratio.

```
1. V = 1.0 x V_nom x ratio chain                  Eq. (54)
2. V_lim = 0.75 x V                               Eq. (55)
   The voltage control setting shall be set less than V_lim.
```

`V` and `V_lim` in kV line-to-line, primary.

- The limit is a line-to-line primary voltage (Eq. (55)) [Guide]. A
  setting in relay volts is converted to primary kV line-to-line by
  section 2.3 and then compared [Derived]. The example does not show this
  conversion.
- [Tool] The unit of the setting says whether it is line-to-line or
  line-to-neutral. It has no default: until it is entered the setting is a
  missing input.
- No power, current, CT ratio or current pickup enters. Relays enabled as
  a function of voltage "are indifferent as to the current setting"
  (p. 40) [Guide]. The pickup is shown for information.
- The result does not depend on the operating configuration.

Worked number (pp. 74-75): V = 21.904762 kV, `V_lim` = 16.428571 kV.
Printed: `V_setting < 16.429 kV`. At the relay with the 200/1 VT the limit
is 82.14 V line-to-line and 47.43 V line-to-neutral, both rounded to the
nearest value. The bounds on the setting are 82.14 V and 47.42 V
(section 2.7): 47.43 V line-to-neutral is 16.4302 kV primary and does not
meet the option. A setting of 80 V line-to-line is 16.000 kV primary and
meets the option with a margin of +2.6 %.

### 4.5 Option 4: asynchronous generating unit, phase distance (21)

Applies when [Std, T1 p. 11]:

- Application: "Asynchronous generating unit(s) (including inverter-based
  installations), including Elements utilized in the aggregation of
  dispersed power producing resources".
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".
- Location: at the asynchronous unit or on a collector Element, on the
  generator side of the GSU (Figure 6, p. 38) [Guide].

Inputs: for each asynchronous resource behind the element, unit MVA,
number of units, rated power factor and, if entered, the reported MVA; the
rated Mvar of every reactive device behind the element; nominal voltage
and in-service ratios as Option 1a; CT and VT ratios; element settings.

```
1. S_a = S-ASYNC                                  Eq. (56), (57), (59)
2. V = 1.0 x V_nom x ratio chain                  Eq. (58)
3. S_c = 1.30 x S_a
4. abs(Z_lim) = V^2 / abs(S_c), theta = arg(S_c); test of section 3.6
                                                  Eq. (60)-(63)
```

The guidance explains the 1.0 per unit: asynchronous generators produce
less Reactive Power, so the generator bus voltage "can be conservatively
estimated" by reflecting the high-side nominal voltage through the turns
ratio (p. 41; likewise pp. 46-47) [Guide].

Worked number (pp. 75-77): one 40 MVA unit, no reactive device:
S_a = 40.0 MVA at 31.79 deg, V = 21.905 kV, CT 5000/5, VT 200/1.

- Primary: abs(Z_lim) = 9.227281 ohm.
- At the relay (x 5): 46.136403 ohm with margin; largest mho reach at
  85 deg: 77.040318 ohm.
- Printed: `Z_max < 77.0 ohm` at 85.0 deg.

### 4.6 Options 5a, 5b: asynchronous generating unit, phase overcurrent (50, 51, 51V-R)

Applies when [Std, T1 p. 11]:

- Application: as Option 4.
- Relay type: "Phase overcurrent relay (e.g., 50, 51, or 51V-R –
  voltage-restrained)"; trip unit elements as in section 4.3.
- Location: at the asynchronous units and on collector feeders, including
  feeder step-up transformer overcurrent relays (pp. 31-32; Figure 6,
  p. 38) [Guide].
- Direction: none stated in Table 1; non-directional elements are in scope.

Guidance: pp. 41-42.

#### Option 5a

Inputs: as Option 4 without the VT ratio and the distance settings; the
pickup setting; for a 51V-R the restraint data (section 4.3).

```
1. S_a = S-ASYNC                                  Eq. (64), (65), (67)
2. V = 1.0 x V_nom x ratio chain                  Eq. (66)
3. I_lim = 1000 x abs(1.30 x S_a) / (sqrt(3) x V) Eq. (68)-(70)
```

Worked number (pp. 77-79): three 40 MVA units at 0.85 plus 15 Mvar and
5 Mvar: S_a = 131.638 MVA at 39.21 deg; current without margin 3469.62 A.

- Primary: `I_lim` = 4510.51 A.
- At the relay (CT 5000/5): 4.510507 A.
- Printed: `I_sec limit > 4.52 A`.

#### Option 5b

Table 1: the lower tolerance of the overcurrent element tripping
characteristic "shall not infringe upon the resource capability",
including the Mvar output of the resource and of any reactive power
devices; "See Figure A" [Std, T1 p. 11]. There is no percentage margin.

Guidance (p. 42): the element is set to exceed the maximum capability of
the resource and applicable equipment, found by "summing the total current
capability" of the generation equipment and reactive devices behind the
element [Guide].

Figure A (p. 22) is a time-current plot. It shows the asynchronous
resource capability at the low-current side, the element curve with a
pickup tolerance band and a time tolerance band, a non-operate area
between capability and curve, and a hatched "Overload Area Exclusion 7"
above 900 s. The figure "does not mandate a specific type of protective
curve" [Std].

The standard's example (pp. 79-80) calculates the capability current and
stops; it prints no limit and no test [Guide]. The test below is the
tool's statement of Figure A [Tool: register entries "Test of Option 5b"
and "Base of a capability curve"; Rules 14].

Where it is evaluated. Table 1 gives Option 5b to relays at the
asynchronous units and on aggregation Elements, and Options 10 to 12, with
no capability alternative, to relays on the generator side of the GSU
[Std]. The tool therefore evaluates Option 5b for a relay that carries a
part of the plant (a feeder). On the relay that carries everything that
enters the GSU it is evaluated only when the user selects the application
by an override (section 11.5).

Inputs: as Option 5a, plus for each asynchronous resource behind the
element a capability curve with its reference; the time curve and time
dial of the element; the minus tolerance of the pickup and both minus
tolerances of the time (section 3.10).

Capability:

```
1. V   = 1.0 x V_nom x ratio chain                              Eq. (73)
2. I_k = 1000 x MVA_b,k / (sqrt(3) x V)
3. m_k(t) = multiple of the capability curve of resource k at time t

   vector sum (the default):
4. S_vec(t) = sum(m_k(t) x MVA_b,k x (pf_k + j sin(acos(pf_k))))
              + j sum(Mvar_d)
   I_cap(t) = 1000 x abs(S_vec(t)) / (sqrt(3) x V)      Eq. (71)-(75)

   arithmetic sum (the stricter choice):
4. I_cap(t) = sum(m_k(t) x I_k) + sum(1000 x Mvar_d / (sqrt(3) x V))
```

- `I_k`: basis current of resource `k`, primary A: the current at its MVA
  basis, which it delivers continuously.
- `m_k(t)`: read from the capability curve, which is entered in multiples
  of `I_k` against time in seconds. Between points it is held as a step,
  or drawn as straight lines on log-log axes, as the user states.
- `Mvar_d`: rated Mvar of each reactive device behind the element.
- `I_cap(t)`: the current the resources and devices can deliver for the
  time `t`, primary A.

A capability curve is valid when it has a reference, starts at time 0, has
increasing times, multiples that do not rise with time, and no multiple
below 1.0. A missing curve never counts as a flat capability: Option 5b
then has no result. A curve without a point is a missing curve. With no
asynchronous resource in service behind the element there is nothing to
test against, and Option 5b has no result either: it is never met against
the reactive devices alone. A multiple below 1.0 would let an element pass
that operates at the rated output of the resource.

Which sum is used is a choice of the user (section 11.4). The vector sum is
the method of the standard's example. The arithmetic sum is the literal
reading of "summing the total current capability" (p. 42) and is never
below the vector sum.

Test:

```
5. I_op(tau) = least upper bound of the currents I with t_low(I) > tau
6. clearance = 100 x ( min over tau of
                       I_op(tau) / I_cap(just before tau)  - 1 )
   limited to 999; met when clearance > 0
```

- `tau`: a test time, seconds. The test times are every time above 0 and
  up to 900 s at which the summed capability changes, and 900 s. Between
  every two consecutive points `t_a < t_b` of a curve read on log-log axes
  16 further times are tested, equally spaced in log(t) inside the
  interval: `t_a x (t_b / t_a)^(k/17)` for `k` = 1 to 16, those above
  900 s left out. The first interval of a curve starts at time 0, is a
  step and has none.
- `t_low(I)`: fastest operating time of the element at current `I`
  (section 3.10).
- `I_op(tau)`: below this current the element cannot operate within
  `tau`, primary A. It is `I_low` or, where that is larger, `I_b` times
  the multiple at which the fastest time passes `tau`.
- "just before tau": the value `I_cap(t)` approaches as `t` rises to
  `tau`.
- The clearance is in percent and is the margin of the option.
- A fastest time equal to `tau`, and a clearance of less than 1e-10 %,
  are equality (section 2.6): the element can then operate within `tau`,
  and a clearance of 0 does not meet the option.
- The limiting time is the test time with the smallest ratio, the
  earliest of several with the same ratio. Where the element cannot
  operate within any test time at any current, there is no ratio: the
  clearance is 999, the option is met, and the limiting time is 900 s
  with `I_cap` just before 900 s.

Reason: the capability does not increase with time, so the resources can
deliver the current `I_cap` just before `tau` for the whole time `tau`.
The element does not infringe when it cannot operate within `tau` at that
current, for every `tau` up to 900 s.

The test ends at 900 s, because Figure A assigns longer times to
Exclusion 7. A 51V-R is tested with its pickup setting.

Worked number, capability (pp. 79-80): three 40 MVA units at 0.85 with
15 Mvar and 5 Mvar at V = 21.905 kV.

- Vector sum: 3469.62 A primary, 3.469621 A at the relay. Printed:
  `I_sec = 3.473 A` at -39.2 deg.
- Arithmetic sum: 3 x 1054.29 A + 527.15 A = 3690.02 A, 6.35 % higher.

Worked number, test (calculated). A feeder relay with one 40 MVA resource
behind it; `I_k` = 1054.29 A. Capability curve, as steps: 1.20 from 0 s,
1.10 from 1 s, 1.00 from 10 s. Element: definite time, pickup 1400 A
primary, delay 0.50 s; pickup tolerance minus 5 %; time tolerance minus
5 % and minus 0.02 s.

```
I_low = 1400 x 0.95 = 1330 A
t_low = 0.50 x 0.95 - 0.02 = 0.455 s above 1330 A; no operation below
I_op  = 1330 A at every test time
tau = 1 s:    I_cap = 1.20 x 1054.29 = 1265.15 A   ratio 1.0513
tau = 10 s:   I_cap = 1.10 x 1054.29 = 1159.72 A   ratio 1.1468
tau = 900 s:  I_cap = 1.00 x 1054.29 = 1054.29 A   ratio 1.2615
clearance = +5.1 %, found at 1 s: met
```

With a pickup of 1300 A, `I_low` is 1235 A and the clearance is -2.4 %:
not met.

### 4.7 Option 6: asynchronous generating unit, voltage-controlled overcurrent (51V-C)

Applies when [Std, T1 p. 11]: application as Option 4; relay type as
Option 3 (51V-C, voltage controlled).

Inputs, steps, limit and conversion are identical to Option 3
(section 4.4): `V = 1.0 x V_nom x ratio chain`, `V_lim = 0.75 x V`, setting
less than `V_lim`. Guidance: p. 42. The example is common to both options
("Example Calculations: Options 3 and 6", pp. 74-75): `V_lim` =
16.428571 kV, printed 16.429 kV.

### 4.8 Options 7a, 7b, 7c: generator side of the GSU, synchronous, phase distance (21)

Applies when [Std, T1 p. 12]:

- Application: "Relays installed on generator-side of the Generator step-up
  transformer(s) connected to synchronous generators". Footnote 6 sends a
  relay on the high side to Option 14.
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".
- Location: current and voltage on the low-voltage side of the GSU
  (Figure 5, p. 37).

Guidance: pp. 42-43.

[Tool] The tool applies these options to a relay that carries everything
that enters the GSU from its generator bus (section 9.2).

The arithmetic is that of Options 1a, 1b and 1c with the aggregate of all
synchronous generation behind the element:

```
7a:  S_s = S-SYNC(1.50);  V = 0.95 x V_nom x ratio chain
7b:  S_s = S-SYNC(1.50);  V = V_low x V_nom x ratio chain (section 3.5)
7c:  S_s = sum(MW_c) + j Q_sim;  V = simulated generator bus kV
all: S_c = 1.15 x S_s;  abs(Z_lim) = V^2 / abs(S_c);  test of section 3.6
```

- Table 1 words: Real Power "100% of the aggregate generation gross MW
  reported to the Transmission Planner"; Reactive Power 150 % of the
  aggregate generation MW value derived from the nameplate (7a, 7b), or
  the aggregate simulated maximum gross Mvar (7c) [Std].
- Inputs per option are those of Options 1a, 1b and 1c, taken for every
  synchronous unit behind the element.
- The standard works Options 7b and 7c together with 1b and 1c ("Options 1b
  and 7b", pp. 61-65; "Options 1c and 7c", pp. 65-67). Option 7a is worked
  only in combination with Option 10 (pp. 80-83; section 5).

Worked numbers, at the relay, largest mho reach at 85 deg: 7a alone equals
Option 1a, 7.793211 ohm; 7b as Option 1b, 8.628487 ohm (printed
8.633 ohm); 7c as Option 1c, 11.625430 ohm (printed 11.63 ohm); 7a with
Option 10, 7.176751 ohm (printed 7.17 ohm; section 5).

### 4.9 Options 8a, 8b, 8c: generator side of the GSU, synchronous, phase overcurrent (50, 51)

Applies when [Std, T1 p. 13]:

- Application: as Options 7a-7c. Footnote 7 sends a relay on the high side
  to Option 15.
- Relay type: "Phase overcurrent relay (e.g., 50 or 51)". The row does not
  list the 51V-R.
- Location: current on the low-voltage side of the GSU (Figure 5, p. 37).
- Direction: none stated; non-directional elements are in scope.

Guidance: pp. 43-44.

```
8a:  S_s = S-SYNC(1.50);  V = 0.95 x V_nom x ratio chain
                                                  Eq. (89)-(95)
8b:  S_s = S-SYNC(1.50);  V = V_low x V_nom x ratio chain
                                                  Eq. (96)-(109)
8c:  S_s = sum(MW_c) + j Q_sim;  V = simulated generator bus kV
                                                  Eq. (122)-(125)
all: I_lim = 1000 x abs(1.15 x S_s) / (sqrt(3) x V)
```

Inputs per option are those of Options 2a, 2b and 2c for every synchronous
unit behind the element.

[Tool] A 51V-R or a trip unit element at this location is evaluated by
these rows, and a 51V-C by Option 3, because the measured quantity is the
same. The result is marked "extends Table 1" (section 8.4).

Worked numbers, at the relay and in primary:

- 8a: 8.598231 A, 42991.15 A. Printed `> 8.598 A` (pp. 83-85).
- 8b: 8.171466 A, 40857.33 A. Printed `> 8.178 A` (pp. 85-88).
- 8c: 6.614416 A, 33072.08 A. Printed `> 6.622 A` (pp. 91-93).

### 4.10 Options 9a, 9b, 9c: generator side of the GSU, synchronous, phase directional overcurrent (67)

Applies when [Std, T1 p. 14]:

- Application: as Options 7a-7c. Footnote 8 sends a relay on the high side
  to Option 16.
- Relay type: "Phase directional overcurrent relay (e.g., 67) – directional
  toward the Transmission system".
- Direction: toward the Transmission system only. A 67 directional toward
  the generator has no row in Table 1.

Guidance: pp. 44-45. "The basis for setting directional and non-directional
overcurrent relays is similar" (p. 35) [Guide].

The arithmetic and the inputs are identical to Options 8a, 8b and 8c
respectively, plus the element direction; the standard works them together
("Options 8a and 9a", "Options 8b and 9b", "Options 8c and 9c"). The worked
numbers are those of section 4.9: 8.598231 A, 8.171466 A and 6.614416 A at
the relay.

### 4.11 Option 10: generator side of the GSU, asynchronous only, phase distance (21)

Applies when [Std, T1 p. 15]:

- Application: relays on the generator side of the GSU "connected to
  asynchronous generators only (including inverter-based installations)".
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system". Footnote 9 sends a relay on the high side to
  Option 17.
- Location: low-voltage side of the GSU (Figure 6, p. 38).

Guidance: pp. 45-46.

```
1. S_a = S-ASYNC, all resources and reactive devices behind the element
                                                  Eq. (126), (127), (129)
2. V = 1.0 x V_nom x ratio chain                  Eq. (128)
3. S_c = 1.30 x S_a
4. abs(Z_lim) = V^2 / abs(S_c); test of section 3.6     Eq. (130)-(133)
```

Inputs: as Option 4.

Worked number (pp. 93-95): S_a = 131.638 MVA at 39.21 deg, V = 21.905 kV,
CT 5000/5, VT 200/1.

- Primary: abs(Z_lim) = 2.803835 ohm.
- At the relay: 14.019177 ohm with margin; largest mho reach at 85 deg:
  20.105821 ohm.
- Printed: `Z_max < 20.11 ohm` at 85.0 deg.

### 4.12 Option 11: generator side of the GSU, asynchronous only, phase overcurrent (50, 51)

Applies when [Std, T1 p. 15]: application as Option 10; relay type "Phase
overcurrent relay (e.g., 50 or 51)". Footnote 10 sends a relay on the high
side to Option 18. The bus voltage cell ends with "for overcurrent relays
installed on the low-side".

Guidance: pp. 46-47.

```
1. S_a = S-ASYNC                                  Eq. (134), (135), (137)
2. V = 1.0 x V_nom x ratio chain                  Eq. (136)
3. I_lim = 1000 x abs(1.30 x S_a) / (sqrt(3) x V) Eq. (138)-(140)
```

Inputs: as Option 5a. The row does not list the 51V-R; the tool evaluates
one here with the mark "extends Table 1" (section 8.4).

Table 1 gives no capability alternative here: Option 5b belongs to the
relays at the units and on aggregation Elements (section 4.6).

Worked number (pp. 95-97): `I_lim` = 4510.51 A primary, 4.510507 A at the
relay (CT 5000/5). Printed: `> 4.515 A` at -39.2 deg.

### 4.13 Option 12: generator side of the GSU, asynchronous only, phase directional overcurrent (67)

Applies when [Std, T1 p. 15]: application as Option 10; relay type "Phase
directional overcurrent relay (e.g., 67) – directional toward the
Transmission system". Footnote 11 sends a relay on the high side to
Option 19.

Guidance: pp. 47-48. Arithmetic, inputs and worked number are identical to
Option 11 plus the element direction ("Example Calculations: Options 11
and 12", pp. 95-97): 4.510507 A at the relay, printed `> 4.515 A`.

### 4.14 Options 13a, 13b: unit auxiliary transformer, phase overcurrent (50, 51)

Applies when [Std, T1 p. 16]:

- Application: "Unit auxiliary transformer(s) (UAT)". Applicability 4.2.3
  (p. 1): UATs that supply the auxiliary power "necessary to keep
  generating unit(s) online".
- Relay type: a phase overcurrent relay (50 or 51) at the high-side
  terminals of the UAT, "for which operation of the relay will cause the
  associated generator to trip".
- Location: high-side terminals of the UAT only. The high-side winding may
  be connected to the transmission grid or at the generator isolated
  phase bus (p. 48). Relays on the low side of the UAT are not addressed
  by the standard (p. 48) [Guide].
- Trip condition: the trip of the generator may be immediate or
  consequential (p. 48) [Guide].
- Direction: none stated.

Guidance: pp. 48-50. The margin is 150 % because the performance of the
UAT loads at depressed voltage "is very difficult to determine" (p. 50)
[Guide].

[Tool] The tool recognises the application from the drawing: no generating
unit is behind the CTs and the high-voltage terminal of a UAT is. It does
not know whether the relay trips the generator. Every such relay is
evaluated; a relay whose operation does not trip the generator is taken
out by a statement of the user (section 11.5).

[Tool] Which transformer is a UAT is entered by the user (section 9.5):
the transformer whose loss takes generating units out of service. The
selection is listed in the basis of the result, for a transformer entered
as a UAT and for one entered as a transformer that supplies load only.

[Tool] A 51V-R at a UAT is evaluated by the same two options (section
8.4). Its comparison at the voltage of the option (section 4.3) needs a
voltage, and Option 13b has none of its own: under both options it is the
voltage of Option 13a, the rated voltage of the high-voltage winding of
the UAT (Rules 13.1).

#### Option 13a

Inputs: the maximum nameplate MVA of each UAT fed through the CTs of the
element (`maxMva`); the rated voltage of its high-voltage winding; the
installed CT ratio; the pickup setting.

```
I_lim = 1.50 x sum( 1000 x MVA_UAT / (sqrt(3) x V_UAT) )
                                                  Eq. (141)-(143)
The pickup shall be set greater than I_lim.
```

- `MVA_UAT`: maximum nameplate MVA of the UAT.
- `V_UAT`: rated voltage of its high-voltage winding, kV. Table 1: "1.0
  per unit of the winding nominal voltage" of the UAT [Std].
- The sum is over the UATs fed through the CTs of the element; with one
  UAT it is the standard's formula [Tool: register entry "Several UATs
  behind one set of CTs"].
- `I_lim` in primary A.

Notes.

- "Option 13a for the UAT assumes the maximum nameplate rating of the
  winding is utilized" (p. 97) [Guide].
- No tap is applied. A UAT tap changer "may not respond quickly enough"
  and "shall not be used to reduce this margin" (p. 50) [Guide].
- Plant load is not subtracted and no generation enters. The result does
  not depend on the operating configuration.
- A feeder that supplies more than the UAT through the same CTs (another
  transformer, a load, a reactive device) is not supported (section 8.3).

Worked number (p. 97): 60 MVA, 13.8 kV, CT 5000/5: rated current
2510.22 A.

- Primary: `I_lim` = 3765.3 A.
- At the relay: 3.765328 A.
- Printed: `I_sec limit > 3.77 A`.

#### Option 13b

Inputs: for each UAT of the element a measurement record: the measured
current in primary A (`uatMeasurement.currentA`), the gross MW of the
associated generating units at that time, a reference and a date; the
generating units whose auxiliaries the UAT supplies; the installed CT
ratio; the pickup setting.

```
I_lim = 1.50 x sum( I_meas )
The pickup shall be set greater than I_lim.
```

- `I_meas`: measured current of each UAT of the element, primary A.
- `I_lim` in primary A.

Sources:

- Table 1: 150 % of the UAT measured current "at the generator maximum
  gross MW capability reported to the Transmission Planner"; the bus
  voltage is the one "corresponding to the measured current" [Std]. The
  voltage is whatever it was at the measurement; it does not enter the
  arithmetic.
- The example gives no numbers (p. 97) [Guide]. The formula is Option 13a
  with the measured current in place of Eq. (141) [Derived].
- "This allows for a reduced setting compared to Option 13a" (p. 50)
  [Guide].

[Tool] A measurement is accepted only when it was taken at or above the
Real Power basis of the associated units (register entry "UAT measurement
and the Real Power basis"):

```
MW at the measurement >= sum(MW_b) + sum(MVA_b x pf)
```

- The first sum is over the associated synchronous units, the second over
  the associated asynchronous resources.
- The basis is the elected capability where one is entered. A Real Power
  entered for one operating configuration is not used here.
- The standard gives no rule for scaling a current measured at a lower
  output, and the tool does not scale. A measurement that fails the check
  leaves Option 13b without a result; Option 13a remains.
- The association of units to a UAT is entered by the user. It is never
  derived from the drawing.
- With no generating unit named for a UAT, Option 13b has no result and
  Option 13a decides. This is the case of the auxiliary transformer of a
  synchronous condenser (section 9.5): a condenser is no generating
  unit, and the tool has no other kind of association.

Worked number (calculated; the standard has none). The 60 MVA UAT of the
example, 1850 A measured with the unit at 700 MW:

- `I_lim` = 1.50 x 1850 = 2775.0 A primary, 2.775 A at the relay
  (CT 5000/5). That is 74 % of the Option 13a limit.
- A pickup of 3000 A meets Option 13b with a margin of +8.1 % and does not
  meet Option 13a (-20.3 %).

### 4.15 Options 14a, 14b: high side of the GSU or remote end of the line, synchronous, phase distance (21)

Applies when [Std, T1 p. 16]:

- Application: relays on the high side of the GSU, including relays at the
  remote end of the line, for Elements that connect the GSU to the
  Transmission system and "are used exclusively to export energy directly
  from a BES generating unit or generating plant", connected to
  synchronous generators. Such Elements may also supply plant loads.
  Footnote 12 sends a relay on the generator side to Option 7.
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".
- Location: current and voltage on the high-voltage side of the GSU
  (Figure 5, p. 37: 2000/5 CT, 2000/1 PT), or at the remote end of the line
  (section 4.21).
- Direction: toward the Transmission system (section 9.3).

Guidance: pp. 50-51.

#### Option 14a

Inputs: the unit data of Option 1a for every synchronous unit behind the
element; the system nominal voltage at the relay location; the installed
CT and VT ratios; the element settings.

```
1. S_s = S-SYNC(q = 1.20)                         Eq. (144), (145), (147)
2. V = 0.85 x V_nom                               Eq. (146)
3. S_c = 1.15 x S_s
4. abs(Z_lim) = V^2 / abs(S_c); test of section 3.6     Eq. (148)-(151)
```

No GSU turns ratio, tap or impedance is used: "Consideration of the voltage
drop across the GSU transformer is not necessary" (p. 51) [Guide].

Worked number (pp. 98-100): Q = 921.06 Mvar, abs(S_s) = 1156.871 MVA at
52.765 deg, V = 293.25 kV, CT 2000/5, VT 2000/1.

- Primary: abs(Z_lim) = 64.638773 ohm.
- At the relay (x 0.2): 12.927755 ohm with margin; largest mho reach at
  85 deg: 15.283362 ohm.
- Printed: `Z_max < 15.283 ohm` at 85.0 deg.

#### Option 14b

Inputs: the Real Power of the units as in 14a; a usable simulation result
at the place of the relay (section 3.2); the installed CT and VT ratios;
the element settings.

```
1. S_s = sum(MW_c) + j Q_sim                      Eq. (152)
2. V = simulated line voltage at the relay location, kV
3. S_c = 1.15 x S_s
4. abs(Z_lim) = V^2 / abs(S_c); test of section 3.6     Eq. (153)-(156)
```

- Table 1: the simulated line voltage at the relay location, coincident
  with the highest Reactive Power, in response to 0.85 per unit of the
  line nominal voltage "at the remote end of the line prior to
  field-forcing" [Std]. The 0.85 per unit is a precondition of the
  simulation; it is not the voltage used in the calculation.
- The Reactive Power flow and coincident voltage "for both the high-side of
  the GSU transformer and remote end of the line are determined by
  simulation" (p. 100) [Guide]. `Q_sim` and `V` are the values at the
  location of the relay being evaluated.

Worked number (pp. 100-103): `Q_sim` = 440.7 Mvar, V = 1.02 x 345 kV =
351.9 kV, abs(S_s) = 827.174 MVA at 32.19 deg.

- Primary: abs(Z_lim) = 130.179897 ohm.
- At the relay: 26.035979 ohm with margin; largest mho reach at 85 deg:
  43.069802 ohm.
- Printed: `Z_max < 43.0 ohm` at 85.0 deg.

### 4.16 Options 15a, 15b: high side of the GSU or remote end of the line, synchronous, phase overcurrent

Applies when [Std, T1 p. 17]:

- Application: as Options 14a-14b. Footnote 13 sends a relay on the
  generator side to Option 8.
- Relay type: a phase instantaneous overcurrent supervisory element (50)
  of a current-based, communication-assisted scheme "where the scheme is
  capable of tripping for loss of communications", and/or a phase time
  overcurrent relay (51).
- The supervisory elements are the phase fault detectors of pilot wire,
  phase comparison and line current differential schemes (p. 25) [Guide].
- Direction: non-directional elements are in scope (pp. 25, 27).

Guidance: pp. 52-53.

```
15a:  S_s = S-SYNC(1.20);  V = 0.85 x V_nom          Eq. (157)-(163)
15b:  S_s = sum(MW_c) + j Q_sim;  V = simulated line kV
                                                     Eq. (171)-(174)
both: I_lim = 1000 x abs(1.15 x S_s) / (sqrt(3) x V)
```

Inputs: 15a as Option 14a without the VT ratio and the distance settings,
with the pickup setting; 15b likewise with the simulation result of
Option 14b.

[Tool] The tool does not know the scheme an element belongs to. Every
instantaneous element at this location is evaluated under the row, with
the mark "extends Table 1"; the guidance says instantaneous elements have
the same loadability issues as time elements (p. 35). A supervisory
element of a scheme that cannot trip for loss of communications is taken
out by a statement of the user (section 9.4).

Worked numbers:

- 15a (pp. 103-105): current without margin 2277.65 A; `I_lim` =
  2619.3 A primary, 6.548236 A at the relay (CT 2000/5). Printed
  `I_sec limit > 6.56 A` at -52.8 deg.
- 15b (pp. 107-109): current without margin 1357.12 A; `I_lim` =
  1560.7 A primary, 3.901708 A at the relay. Printed
  `I_sec limit > 3.90 A` at -32.2 deg.

### 4.17 Options 16a, 16b: high side of the GSU or remote end of the line, synchronous, phase directional overcurrent (67)

Applies when [Std, T1 p. 18]:

- Application: as Options 15a-15b. Footnote 14 sends a relay on the
  generator side to Option 9.
- Relay type: the directional forms of the elements of Option 15: a
  supervisory 67 of a scheme that can trip for loss of communications,
  and/or a directional time overcurrent relay, each "directional toward
  the Transmission system".
- Direction: toward the Transmission system only.

Guidance: pp. 53-54. Arithmetic, inputs and worked numbers are identical to
Options 15a and 15b respectively, plus the element direction ("Example
Calculations: Options 15a and 16a", pp. 103-106; "Options 15b and 16b",
pp. 107-109): 6.548236 A and 3.901708 A at the relay.

### 4.18 Option 17: high side of the GSU or remote end of the line, asynchronous only, phase distance (21)

Applies when [Std, T1 p. 19]:

- Application: as Option 14, but connected to "asynchronous generators
  only (including inverter-based installations)". Footnote 15 sends a
  relay on the generator side to Option 10.
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".

Guidance: p. 54.

```
1. S_a = S-ASYNC, all resources and reactive devices behind the element
                                                  Eq. (175), (176), (178)
2. V = 1.0 x V_nom                                Eq. (177)
3. S_c = 1.30 x S_a
4. abs(Z_lim) = V^2 / abs(S_c); test of section 3.6     Eq. (179)-(182)
```

Inputs: the resource and device data of Option 4; the system nominal
voltage at the relay location; CT and VT ratios; element settings.

Worked number (pp. 109-111): S_a = 131.638 MVA at 39.21 deg, V = 345 kV,
CT 300/5, VT 2000/1.

- Primary: abs(Z_lim) = 695.526433 ohm.
- At the relay (x 0.03): 20.865793 ohm with margin; largest mho reach at
  85 deg: 29.925002 ohm.
- Printed: `Z_max < 29.941 ohm` at 85.0 deg.

### 4.19 Option 18: high side of the GSU or remote end of the line, asynchronous only, phase overcurrent

Applies when [Std, T1 p. 20]: application as Option 17 (footnote 16 sends
a relay on the generator side to Option 11); relay type as Option 15: a
supervisory 50 of a scheme that can trip for loss of communications,
and/or a phase time overcurrent relay (51).

Guidance: p. 55.

```
1. S_a = S-ASYNC                                  Eq. (183), (184), (186)
2. V = 1.0 x V_nom                                Eq. (185)
3. I_lim = 1000 x abs(1.30 x S_a) / (sqrt(3) x V) Eq. (187)-(189)
```

Inputs: as Option 17 without the VT ratio and the distance settings, with
the pickup setting.

Worked number (pp. 111-113): current without margin 220.293 A.

- Primary: `I_lim` = 286.4 A.
- At the relay (CT 300/5): 4.773024 A.
- Printed: `I_sec limit > 4.778 A` at -39.2 deg.

### 4.20 Option 19: high side of the GSU or remote end of the line, asynchronous only, phase directional overcurrent (67)

Applies when [Std, T1 p. 21]: application as Option 17 (footnote 17 sends
a relay on the generator side to Option 12); relay type the directional
forms of the elements of Option 18.

Guidance: pp. 55-56. Arithmetic, inputs and worked number are identical to
Option 18 plus the element direction ("Example Calculations: Options 18
and 19", pp. 111-113): 4.773024 A at the relay.

### 4.21 Relays at the remote end of the line (Options 14 to 19)

Table 1 includes "relays installed on the remote end of line" in the
application of Options 14 to 19 [Std]. Relays on the high side of the GSU
"respond to the same quantities as the relays applied at the remote end of
the line", so the same option is used (pp. 50-51; likewise pp. 52-53)
[Guide].

Rules for a relay at the remote end:

1. The power is the same as for a relay on the high side of the GSU: the
   generation behind the relay, with the same factors. The standard models
   no line impedance, loss or charging between the GSU and the remote end:
   the remote-end example repeats the high-side P, Q and S (Eq. (164),
   (165), (167), pp. 105-106) [Guide]. A line in the tool has no impedance
   either.
2. The voltage is taken at the relay location. Options 14a, 15a, 16a:
   0.85 per unit of the line nominal voltage at the remote bus (Eq. (166)).
   Options 17, 18, 19: 1.0 per unit of the line nominal voltage. Options
   14b, 15b, 16b: the Reactive Power and the coincident voltage simulated
   at the remote end (p. 100) [Guide]. A result simulated at the high side
   is not used for a remote-end relay (section 3.2).
3. The CT and VT ratios are those of the remote-end relay (Eq. (169) uses
   the remote substation bus CT, 2000/5) [Guide].
4. Direction is judged at the relay location: an element at the remote end
   is in scope when it is directional toward the Transmission system or
   non-directional, and out of scope when it is directional toward the
   generator, that is, looking back into the line toward the plant (pp. 25,
   27) [Guide].

Worked number (pp. 105-106, Options 15a and 16a at the remote end):
6.548236 A at the relay with CT 2000/5. Printed: `I_sec limit > 6.56 A`,
identical to the high-side case because the inputs are identical. Only
Options 15a and 16a have a printed remote-end case; the other high-side
examples print the GSU high-side case only.

## 5. Hybrid rule: synchronous and asynchronous generation combined

### 5.1 The rule

Where synchronous and asynchronous generator types are combined on a GSU
transformer, or on the Elements that connect the GSU to the Transmission
system, the setting criteria are determined "by vector summing the setting
criteria of each generator type, and using the bus voltage for the given
synchronous generator application and relay type" (Att. 1, p. 6) [Std].

Scope of the rule as written: relays on a GSU transformer (Options 7 to 12)
and relays on the Elements that connect the GSU to the Transmission system
(Options 14 to 19). It is not written for the generating-unit options
(1 to 6) or for the UAT options. Section 5.4 says what the tool does there.

### 5.2 The method of the worked examples

Two examples apply the rule, both on the generator side of the GSU with the
"a" option for the synchronous part.

Phase distance, Options 7a and 10 (pp. 80-83) [Guide]:

```
Eq. (77)-(79)   S_Synch  = P_reported + j 1.50 x (nameplate MVA x pf)
Eq. (80)-(82)   S_Asynch = P_Asynch + j Q_Asynch       (section 3.3)
Eq. (83)        V_gen    = 0.95 x V_nom x GSU_ratio
Eq. (84)        S        = 115% x S_Synch + 130% x S_Asynch
Eq. (85)        Z_pri    = V_gen^2 / conj(S)
Eq. (86)        Z_sec    = Z_pri x CT_ratio / PT_ratio
Eq. (87)        Z_sec_limit = Z_sec / 100%
Eq. (88)        Z_max    < abs(Z_sec_limit) / cos(MTA - theta)
```

- Voltage: Option 7a specifies 0.95 per unit and Option 10 specifies 1.0
  per unit. Because of the synchronous generator, 0.95 per unit is used,
  "as it results in the most conservative voltage" (p. 82).
- Margin: no further margin is applied, because the two apparent powers
  were multiplied by 1.15 and 1.30 in Eq. (84) (p. 83).

Phase overcurrent, Options 8a, 9a, 11 and 12 (pp. 88-91) [Guide]:

```
Eq. (110)-(112) S_Synch     = P_reported + j 1.50 x (nameplate MVA x pf)
Eq. (113)       V_gen       = 0.95 x V_nom x GSU_ratio
Eq. (114)       I_pri-sync  = 115% x conj(S_Synch) x 1000
                              / (sqrt(3) x V_gen)
Eq. (115)-(116) P_Asynch, Q_Asynch
Eq. (117)       V_gen       = 0.95 x V_nom x GSU_ratio  (the same)
Eq. (118)       S_Asynch    = 130% x (P_Asynch + j Q_Asynch)
Eq. (119)       I_pri-async = conj(S_Asynch) x 1000 / (sqrt(3) x V_gen)
Eq. (120)       I_sec       = I_pri-sync / CT_ratio
                              + I_pri-async / CT_ratio
Eq. (121)       I_sec_limit > I_sec x 100%
```

- Voltage: Option 11 calls for 1.0 per unit; "due to the presence of
  synchronous generator 0.95 per unit bus voltage will be used" (p. 90).
- Margin: none is added, for the same reason (p. 91).
- Eq. (120) is a phasor sum.

### 5.3 General form

For an element with both synchronous and asynchronous generation in
service behind it:

```
S_c = 1.15 x S_s + 1.30 x S_a          complex sum, Eq. (84)
V   = bus voltage of the synchronous option      Att. 1, p. 6
distance:     abs(Z_lim) = V^2 / abs(S_c),  theta = arg(S_c)
overcurrent:  I_lim = 1000 x abs(S_c) / (sqrt(3) x V)
```

- `S_s`: S-SYNC or S-SIM of the synchronous option, MVA (sections 3.1,
  3.2). `S_a`: S-ASYNC, MVA (section 3.3).
- `S_c`: the criterion, MVA. With one generation type in service it is
  `1.15 x S_s` or `1.30 x S_a` alone.
- `V` in kV; `Z_lim` in primary ohm; `I_lim` in primary A.

Points that must not be got wrong.

- The sum is a complex (vector) sum of apparent powers, or equivalently a
  phasor sum of currents. It is not a sum of magnitudes. Because both
  currents are computed at the same voltage, the phasor sum of Eq. (120)
  equals the current of `S_c` exactly [Derived]. In the example the
  phasor sum is 9.4987 A; adding magnitudes would give 9.5478 A.
- Each generation type carries its own margin inside the sum (1.15 and
  1.30). No margin is applied afterwards (Eq. (87) and (121) divide and
  multiply by 100%).
- One bus voltage is used for both contributions: the voltage of the
  synchronous option. The asynchronous option's 1.0 per unit is not used.
- One CT ratio is used: that of the relay being evaluated. The example uses
  25000/5 for both contributions (Eq. (120)).
- The load angle for the distance element is `arg(S_c)` (56.8 deg in the
  example), not the angle of either contribution.

Pairing of options under the rule:

- 21 on the generator side: 7a, 7b or 7c with 10. Example for 7a with 10:
  pp. 80-83.
- 50, 51 on the generator side: 8a, 8b or 8c with 11. Example for 8a with
  11: pp. 88-91.
- 67 on the generator side: 9a, 9b or 9c with 12. Example for 9a with 12:
  pp. 88-91.
- 21 on the high side or at the remote end: 14a or 14b with 17. No
  example.
- 50, 51 there: 15a or 15b with 18. No example.
- 67 there: 16a or 16b with 19. No example.

The pairs without a worked example follow from the wording of the rule
[Derived]. On the high side both parts use the voltage of the synchronous
option: 0.85 per unit of nominal, or the simulated voltage.

For the pairs with a "b" or "c" option [Tool]:

- "b": the flow for the calculated voltage includes the asynchronous
  resources in service at their MVA basis and rated power factor, without
  margin (section 3.5.2).
- "c" and high-side "b": the simulated Mvar takes the place of the 150 %
  or 120 % term of the synchronous part only. The asynchronous part is
  still added at 130 %.

Worked numbers:

- Options 7a and 10 (pp. 80-83): `S_c` = 937.6 + j1432.20 = 1711.81 MVA
  at 56.789 deg, V = 20.8095 kV. Primary: abs(Z_lim) = 0.252970 ohm. At
  the relay: 6.324243 ohm; largest mho reach at 85 deg: 7.176751 ohm.
  Printed `< 7.17 ohm` at 85.0 deg.
- Options 8a, 9a, 11, 12 (pp. 88-91): synchronous part 42991.15 A at
  -58.70 deg, asynchronous part 4747.90 A at -39.21 deg. Sum: `I_lim` =
  47493 A primary at -56.79 deg, 9.498674 A at the relay. Printed
  `> 9.514 A` at -56.8 deg.
- Options 14a and 17 (calculated; the standard has no example): the same
  plant on the 345 kV side. `S_c` = 1.15 x (700 + j921.06) + 1.30 x
  (102 + j83.214) = 937.6 + j1167.40 = 1497.30 MVA at 51.23 deg,
  V = 293.25 kV. Primary: abs(Z_lim) = 57.4337 ohm. At the relay
  (CT 2000/5, VT 2000/1): 11.486745 ohm; largest mho reach at 85 deg:
  13.818188 ohm.
- Options 15a and 18 (calculated): `I_lim` = 2947.9 A primary,
  7.369710 A at the relay.

### 5.4 What the tool adds to the rule

- **Away from the GSU** [Tool: register entry "Hybrid vector sum away from
  the GSU"]. A relay on the generator side can have both types behind it
  and carry only a part of the generation that enters the GSU. The rule is
  not written for it. The tool uses the same vector sum and marks the
  result "extends Table 1".
- **The voltage in every configuration** [Tool: register entry "Voltage in
  a hybrid application"]. The voltage of the synchronous option is used in
  every operating configuration of a hybrid element, also in one with only
  asynchronous resources in service. With a simulated option the
  criterion of that configuration is the asynchronous part alone at the
  simulated voltage; the simulated Reactive Power is not added (section
  3.2) [decided by the owner on 2026-12-24].
- **Operating configurations** (section 6.5). A hybrid element is
  evaluated for every combination of its synchronous units, with the
  asynchronous resources in service and out of service. The most
  restrictive governs. In the example of Options 7a and 10 the largest mho
  reach is 7.793 ohm with the resources out of service and 7.177 ohm with
  them in service: the second governs.
- **Reactive devices where only synchronous units are in service**: a
  choice of the user (section 6.4).

## 6. Aggregation: generation behind the relay, reactive devices, operating configurations

### 6.1 Principle: generation behind the element

The powers of every option are those of the equipment whose output flows
through the relay location toward the Transmission system. The guidance
sums the capability "of the generation equipment behind the relay" and of
the reactive devices "that contribute to the power flow through the relay"
(p. 41) [Guide]; the synchronous GSU and high-side rows say "aggregate"
(T1 pp. 12-14, 16-18) [Std].

[Tool] How "behind" is found (Rules 5):

- The relay location is where the CTs of the element are. The CTs cut the
  plant in two. "Behind" is the side that does not reach the Transmission
  system without passing the CTs.
- The generating units behind are the generation of the criterion. The
  reactive devices behind are listed with them.
- CTs on the neutral lead of a unit measure that unit and nothing else
  (register entry "CTs on the neutral lead").
- One switching state is studied, the plant as drawn: a breaker drawn open
  is open, every other device is closed (register entry "One switching
  state"). A unit is taken out of service by an operating configuration
  only (section 6.5).
- A UAT is a load at its terminals; no generation is found through it
  (register entry "A unit auxiliary transformer is a load").
- Plant loads are never subtracted from the generation (register entry
  "Plant load is not subtracted"). The Elements "may also supply generating
  plant loads" [Std], and nothing in the standard reduces the generation
  by the load.

### 6.2 Several synchronous units

- A relay that carries one unit sees that unit: `P_s` and `MW_n` are those
  of the unit.
- A relay that carries several units sees the aggregate: `P_s = sum(MW_c)`,
  `Q_s = q x sum(MW_n)` (section 3.1) [Std for "aggregate", Derived for the
  summation; no example has more than one synchronous unit].
- Simulation options: Table 1 asks for the aggregate maximum gross Mvar
  "as determined by simulation" (7c, 8c, 9c, 14b, 15b, 16b) [Std]. [Tool]
  With two or more synchronous units in service behind the element the
  value must come from one simulation of those units together, entered on
  the element. Results of single units are never added. Which result is
  used for which operating configuration: section 3.2.
- The "b" voltage with several units on one GSU uses the flow of all units
  through that GSU (section 3.5.2).
- Which sets of units are in service together: section 6.5.

### 6.3 Dispersed power producing resources (collector systems)

Scope [Guide]:

- Dispersed power producing resources with aggregate capacity "greater than
  75 MVA (gross aggregate nameplate rating)", connected through a system
  designed primarily for aggregating capacity at a common point at 100 kV
  or above, are included (p. 31).
- The aggregating Elements (collector system, feeders) are the Elements
  "between individual generating units and the common point of
  interconnection to the Transmission system" (p. 29). Figure 4 (p. 30)
  marks them as included.
- Feeder overcurrent relays and feeder step-up transformer overcurrent
  relays are included "because these relays are challenged by generator
  loadability" (pp. 31-32).
- For solar arrays the terminal is "at the 60Hz AC output of the
  inverter-solar panel combination" (p. 32).

Rules:

1. For each relay on the collector system, S-ASYNC is built from the
   resources and reactive devices behind that relay only:
   - relay at one unit or inverter: that unit (the Option 4 example uses one
     40 MVA unit and no reactive device, Eq. (56)-(57));
   - relay on a collector feeder: all resources and reactive devices
     connected to that feeder beyond the relay;
   - relay on the generator side of the GSU, on its high side or at the
     remote end: all resources and reactive devices of the plant behind it
     (the Option 5, 10, 11, 12, 17, 18 and 19 examples use three 40 MVA
     units plus 15 Mvar and 5 Mvar).
2. Options: 4, 5a, 5b, 6 for a relay that carries a part of the plant; 10,
   11, 12 for the relay that carries everything that enters the GSU; 17,
   18, 19 on the high side or remote end (section 9.2). For the same S the
   numbers of Options 5a and 11 are identical (Eq. (70) and Eq. (140)).
3. The bus voltage of Options 4 to 6 and 10 to 12 is 1.0 per unit of the
   high-side nominal voltage "times the turns ratio of the generator
   step-up transformer" [Std]. [Tool] Where a second transformation lies
   between the relay and the GSU (unit or feeder step-up transformers),
   the ratios of all transformers on the path are multiplied (section 3.4;
   register entry "Ratio chain"). Figure 6 (p. 38) shows such a
   transformer; no example calculates a relay behind it.
4. Plant loads are not subtracted (section 6.1).
5. [Tool] The asynchronous resources of a plant are in service or out of
   service together (section 6.5).

### 6.4 Static and dynamic reactive power devices

- Table 1 includes "the Mvar output of any static or dynamic reactive power
  devices" in every asynchronous criterion (Options 4, 5a, 5b, 10, 11, 12,
  17, 18, 19) [Std].
- Only devices "that contribute to the power flow through the relay" are
  included (p. 41) [Guide]: a device is counted for an element when it is
  behind that element.
- The device Mvar is added to the generator Mvar with the same sign
  (Eq. (65): 15 Mvar + 5 Mvar + 63.2 Mvar) and the 130% margin applies to
  the total apparent power including the devices (Eq. (70)) [Guide].
- The rated Mvar is used without voltage correction [Guide].
- [Tool] A reactive device has no in-service state. Where devices are part
  of the criterion, every device behind the element enters at its rating
  in every operating configuration (register entry "Reactive devices in
  every configuration").

With an asynchronous resource in service behind the element the devices
are always included [Std].

With only synchronous units in service behind the element, the rows for
synchronous generation (Options 1 to 3, 7 to 9, 14 to 16) name no reactive
device [Std]. What happens to a device behind such an element is a choice
of the user (section 11.4):

- **Left out** (the default). The literal reading of the synchronous
  rows. A note on the element names the devices that were left out.
- **Added at 130 %** (the more conservative). The devices are treated as
  an asynchronous part with no Real Power, and the vector sum of section
  5.3 is used:

```
S_c = 1.15 x S_s + 1.30 x j x sum(Mvar_d)
```

Worked number (calculated): 20 Mvar of devices on the generator bus of the
standard's synchronous unit, Option 8a. Left out: `I_lim` = 42991 A.
Added at 130 %: `S_c` = 805.0 + j1350.02 MVA and `I_lim` = 43609 A,
1.4 % higher.

### 6.5 Operating configurations

The standard's examples have one unit and one loading. A plant with
several units can run with only some of them in service, and that can be
the more restrictive case: with fewer units the flow through the GSU is
smaller, and the calculated voltage of a "b" option is lower.

[Tool] The tool therefore forms the operating configurations of the plant
itself and evaluates every one of them (Rules 7).

**What the user enters.** For a synchronous unit that cannot run alone:
the units of which at least one must be in service for it to run. The
steam turbine of a 2x1 combined cycle names its two combustion turbines.
The tool never infers such a dependence from the kind, the name or the
place of a unit.

**Groups.**

- Synchronous units linked by dependences form one group. A unit that
  names no unit and is named by none is a group of its own.
- All asynchronous resources of the plant are one group: they are in
  service or out of service together (register entry "Asynchronous
  resources as one group").

**States of a group.**

- Every set of its units in which each dependent unit has at least one of
  the units it depends on in service.
- Where the plant has two or more groups, one further state: the whole
  group out of service.

Example: a 2x1 block with CTG1, CTG2 and a steam turbine STG that runs only
with a combustion turbine has six states: CTG1; CTG2; CTG1 + CTG2;
CTG1 + STG; CTG2 + STG; all three.

**Which states are evaluated.** Every state, unless the user de-selects
it. A de-selected state stays in the list and in the report, marked "not
evaluated", with the reason the user gave.

**Configurations of an element.**

- The relevant units of an element are the units behind it and, where one
  of its options has a calculated ("b") voltage, every unit whose output
  leaves the plant through the same GSU.
- A combination takes one evaluated state of every group that holds a
  relevant unit. The tool forms every combination.
- Combinations that are equal for the element (the same relevant units in
  service at the same Real Power) are evaluated once.
- A combination with no unit behind the element in service is not
  evaluated for it.
- Bounds: at most 8 units in one group and at most 256 combinations for
  one element. Above them nothing is calculated for the element until the
  user de-selects states that do not occur. The tool does not pick a
  reduced set of its own.

Counts, for orientation: a single unit beside a 2x1 block gives
2 x 7 - 1 = 13 combinations for the common tie line; two 2x1 blocks give
7 x 7 - 1 = 48.

**The governing configuration.** For each option every configuration is
calculated: voltage, criterion, limit and margin. The result of the option
is that of the most restrictive configuration: the one with the smallest
margin (section 2.6); among equal margins the first in the list (register
entry "The most restrictive configuration governs"). All configurations
are listed with their numbers and the governing one is marked.

**What is the same in every configuration.**

- Each unit in service is taken at its full criterion: its Real Power
  basis, unless the user entered another Real Power for it (section 6.6),
  and its full Reactive Power (register entry "Units in service at their
  full criterion").
- Reactive devices are included in every configuration by the rules of
  section 6.4.
- Options 13a and 13b do not depend on generation and are evaluated once.
  The limit of Options 3 and 6 is the same in every configuration.

**Warnings.** The tool says so when a unit is in service in no evaluated
state, and when no evaluated configuration of an element has all units
behind it in service at their full Real Power basis: that element was then
never tested against the load Table 1 names.

Worked number (calculated; Rules 7). Two units CTG1 and CTG2, each 60 MVA
at 0.85 with 50 MW reported, share one GSU of 10 % on 150 MVA (pure
reactance); 13.8 kV is 1.0 per unit on the low side. A relay at CTG1,
Option 1b. In both configurations the criterion is that of CTG1:
`S_c` = 1.15 x (50 + j76.5) = 105.10 MVA.

```
CTG1 alone:   flow 50 + j76.5 MVA    V_low = 0.90552   V = 12.496 kV
              abs(Z_lim) = 1.4858 ohm primary
CTG1 + CTG2:  flow 100 + j153 MVA    V_low = 0.95404   V = 13.166 kV
              abs(Z_lim) = 1.6493 ohm primary
```

"CTG1 alone" gives the smaller impedance limit and governs. For Option 2b
on the same relay the limits are 4855.8 A (CTG1 alone) and 4608.9 A
(both); again "CTG1 alone" governs.

### 6.6 Real Power of a unit in a configuration

A synchronous unit in service is taken at its Real Power basis `MW_b`,
unless the user entered another value for that unit in that operating
configuration:

```
MW_c = the entered MW, if one is entered with its reference
MW_c = MW_b otherwise
```

- `MW_c`, `MW_b` in MW. The entered value must be above 0 and not above
  `MW_b`.

What the standard says: the criterion is derived from the unit's maximum
gross Real Power capability "as reported to the Transmission Planner", and
of different seasonal capabilities the maximum is used (Att. 1, p. 6)
[Std].

[Tool] The entry is therefore meant for a configuration in which the unit
cannot reach its reported capability, such as the steam turbine of a 2x1
block that runs as a 1x1. It is not meant for a lower dispatch of a unit
that can reach it. The tool cannot tell the two apart. It records the
entry as the user's, with its reference, and warns where an element is
never tested with all its units at the full basis (section 6.5).

What `MW_c` replaces, for that configuration only:

- the Real Power `P_s` of the criterion (section 3.1);
- the Real Power in the flow for a calculated voltage (section 3.5.2);
- the Real Power that a simulation result must have started from
  (section 3.2).

What it does not replace:

- the Reactive Power of the criterion and of the flow: both are formed
  from the nameplate, `MW_n` [Std: Table 1 derives the Reactive Power from
  the nameplate MVA at rated power factor];
- anything of an asynchronous resource: its criterion is formed from the
  MVA basis at rated power factor [Std];
- the check of a UAT measurement for Option 13b, which keeps `MW_b`
  (section 4.14);
- any other configuration.

Rules for the entry:

- The reference is required: it says where the value is reported or
  documented. Without it no option reads the value, and the options that
  would need it have no result.
- A value outside its range is not used and is not replaced by `MW_b`: the
  options that would read it have no result. A unit that delivers more
  than its basis has the wrong basis; the capability is corrected on the
  unit.

Worked number (calculated). A steam turbine of 120 MVA at 0.85 with 100 MW
reported; for the configuration with one combustion turbine (a 1x1) the
user enters 95 MW with its reference.

```
MW_n = 120 x 0.85 = 102 MW       Q_s = 1.50 x 102 = 153 Mvar (unchanged)
at MW_b = 100 MW:   S_s = 100 + j153 = 182.78 MVA at 56.83 deg
at MW_c =  95 MW:   S_s =  95 + j153 = 180.09 MVA at 58.16 deg
```

The apparent power of the criterion is 1.5 % lower, and the load angle of
a distance element moves by 1.3 degrees.

## 7. GSU transformer taps and impedance

Att. 1 (p. 6), repeated as footnote 5 on the "Bus Voltage" column heading of
Table 1 (p. 9) [Std]:

- Calculations with the GSU turns ratio use "the actual tap that is applied
  (i.e., in service)" for a transformer with a de-energized tap changer.
- With a load tap changer they reflect "the tap that results in the lowest
  generator bus voltage".
- Where the criterion uses the GSU impedance, it is "the nameplate
  impedance at the nominal GSU transformer turns ratio".

Ratio and taps (Rules 8.3):

1. The in-service ratio of a transformer is
   `N = in-service kV of the relay-side winding / in-service kV of the
   grid-side winding`. In the examples the GSU ratio is 22 kV / 346.5 kV
   while the nominal system voltage is 345 kV (p. 57) [Guide].
2. The in-service voltage of a winding is its rated voltage unless a tap
   changer acts on it.
3. De-energized tap changer: the tap in service [Std]. [Tool] Whether one
   is fitted must be stated. Not fitted: rated voltages. Fitted: the
   voltage of the tap in service is entered. Not stated: every voltage
   that uses the ratio is a missing input.
4. Load tap changer: the end of its range that gives the lowest `N`, that
   is the lowest relay-side voltage [Std]: the lowest tap voltage when it
   acts on the relay-side winding, the highest when it acts on the
   grid-side winding [Derived]. The same is done for a transformer between
   the relay and the GSU [Tool: register entry "On-load tap changer"].
5. A de-energized and a load tap changer on the same winding: the range
   of the load tap changer is used, by item 4. It is entered with the
   de-energized tap changer in its position in service, and the tool says
   that it used the range (Rules 8.3, item 4) [Derived].
6. A transformer for which no load tap changer is entered has none
   [Tool: register entry "No on-load tap changer unless entered"].
7. `V_nom` is the system nominal voltage on the high side, not the tap
   voltage. The per-unit factor (0.95, 0.85, 1.0) multiplies `V_nom`.
8. A UAT tap changer is not used to reduce the 150 % margin of Options 13a
   and 13b (p. 50) [Guide].

Impedance for the calculated voltage (Rules 8.4):

- The nameplate impedance at the nominal turns ratio, on its own MVA base,
  whatever tap is used for the ratio. It is not adjusted for the tap
  position [Std].
- It is complex. With `Z%`, `R%`, `X%` in percent on the MVA base:

```
entered as R and X:      R = R% / 100,  X = X% / 100
entered as Z and X/R:    R = (Z% / 100) / sqrt(1 + (X/R)^2),  X = R x (X/R)
entered as Z only, pure reactance:   R = 0,  X = Z% / 100
entered as Z only, typical X/R:      X/R from the curve, then as Z and X/R
```

- `R`, `X` in per unit on the MVA base of the impedance.
- An impedance entered as Z only needs a statement of the user: pure
  reactance or typical X/R. There is no default.
- The standard's example treats the whole nameplate impedance as
  reactance (12.14 % on 903 MVA) and applies no correction between the
  346.5 kV tap and the 345 kV nominal voltage [Guide]. "Pure reactance"
  reproduces it.
- Typical X/R [Tool: register entry "Typical X/R of a transformer"]: read
  from the medium curve of IEEE C37.010-2016, Figure 30, at the MVA base
  times a multiplier for the cooling class (1.67 for self-cooled; 1.33
  below 16 MVA and 1.25 from 16 MVA for forced-air; 1.00 for forced-oil),
  by straight-line interpolation in log10(MVA). Outside 2.5 to 500 MVA the
  end value is held and the tool says so. The cooling class of the MVA
  base has no default: until it is entered, the calculated voltage is a
  missing input.
- The medium curve is a choice of the tool. The IEEE figure shows a band
  between a low and a high curve and names no typical value in it (IEEE
  C37.010-2016, clause 5.3.2 and Table 23, pages 87 and 88). The table
  below gives the band as read from the figure. A lower X/R gives a higher
  calculated voltage; pure reactance gives the lowest.
- Which cooling class to enter. The multiplier refers the MVA base to the
  forced-oil-and-air rating of the transformer, which is 1.67 times its
  self-cooled rating: for a transformer rated 12/16/20 MVA, 12 x 1.67,
  16 x 1.25 and 20 x 1.00 all give 20 MVA. Enter the class to which the
  MVA base of the impedance belongs: self-cooled (ONAN) for the
  self-cooled rating; forced-air (ONAF) for the first forced-cooled
  rating; forced-oil (OFAF) for the highest rating of a transformer with
  two forced-cooled stages, whatever the nameplate calls that stage, and
  for a transformer that has forced cooling only (also ODAF and OFWF).
  The 20 MVA of the example entered as forced-air would be read at 25 MVA:
  X/R 19.8 in place of 18.0, and a calculated voltage 0.04 % lower.
- The curve is not meant for a dry-type transformer or for one built with
  a special impedance (the figure is drawn for "standard impedance
  limits", page 89). Enter the resistance, as R and X or as Z and X/R, or
  select pure reactance.

The band of the IEEE figure, and the calculated voltage on the standard's
example (12.14 %) with each X/R, in percent above the voltage with pure
reactance:

| MVA | Low curve | Medium curve (the tool) | High curve |
| --- | --- | --- | --- |
| 5 | 5.3 (+1.51 %) | 11.0 (+0.81 %) | 17.0 (+0.54 %) |
| 20 | 8.6 (+1.01 %) | 18.0 (+0.51 %) | 25.3 (+0.37 %) |
| 100 | 20.7 (+0.45 %) | 32.3 (+0.29 %) | 43.9 (+0.22 %) |
| 400 | 35.3 (+0.27 %) | 46.7 (+0.20 %) | 57.0 (+0.17 %) |

The tool's table holds 24 points of the medium curve from 2.5 to 500 MVA
(`spec/typical-xr.json`). The tool read them from the published figure,
twice and independently; the two readings differ by at most 0.12 in X/R.
They are typical values and not data of a transformer. The person who
answers for them is the user who selects the typical X/R for a
transformer [decided by the owner on 2026-12-28: the tool waits for no
check by its owner and records none]. For that user the document of the
engineering basis prints the 24 points, to be checked against the
figure; the result shows, for every transformer that uses the curve, the
MVA the curve was read at and the X/R used; and the selection is listed
in the basis of the result as a selection made through an input.

Effect of the resistance, on the standard's example: with X/R = 40
(R = 0.003034, X = 0.121362 per unit) the calculated voltage is
1.00199 per unit, against 0.99961 per unit with pure reactance, 0.24 %
higher. A higher voltage is the less restrictive side. Rebasing the
reactance to 345 kV, which neither the standard nor the tool does, would
give 1.00071 per unit.

Which options use what: the turns ratio enters Options 1a, 1b, 2a, 2b, 3,
4, 5a, 5b, 6, 7a, 7b, 8a, 8b, 9a, 9b, 10, 11 and 12. The impedance enters
Options 1b, 2b, 7b, 8b and 9b. Options 13 to 19 use neither (p. 51). The
simulation options take voltage and Reactive Power from the simulation;
the tap modelled there is part of the simulation case the user documents
(section 13.2).

## 8. Topologies and relays that Table 1 does not directly cover

### 8.1 Multiple-winding transformers

Generators connected to a multiple-winding transformer "are not directly
addressed by the criteria in Table 1" (Att. 1, pp. 6-7) [Std]. Such
topologies "can result in complex power flows" and may require simulation.
Entities set their relays so that they do not operate for the conditions
the standard addresses.

### 8.2 Multiple lines

The same is said of multiple lines that connect the GSU transformer(s) to
the Transmission system and are used exclusively to export energy from the
plant: they "are not directly addressed by the criteria in Table 1"
(Att. 1, p. 7) [Std].

Figure 2 (pp. 26-27) shows such a plant and states that the relays on the
lines (R2 to R5) "must meet the loadability setting criteria" when
directional toward the Transmission system or non-directional [Guide]. The
standard does not say how the plant output divides between the lines.

### 8.3 What the tool does for 8.1 and 8.2

The standard gives no calculation for these topologies. The tool answers
in one of two ways and does not guess (Rules 16.3).

- Where it calculates beyond the literal rows of Table 1, the element
  receives its verdict and carries the mark **"extends Table 1"**, with the
  register entry that says what was done. No review step follows.
- Where it does not calculate, the element has the status **"Not
  supported"** with a reason. No number is shown for it. The user can then
  enter what the tool could not derive, by an override, or record an
  evaluation made outside the tool (section 11.5).

#### Three-winding GSU or collector transformer (extends Table 1)

[Tool: register entry "Three-winding GSU or collector transformer"; Rules
8.6]

The ratio between two windings is used like that of a two-winding
transformer (section 3.4). The calculated voltage of a "b" option is found
from the star equivalent of the three windings:

```
1. Z_12, Z_13, Z_23: the three pair impedances, complex, converted to the
   MVA base of Z_12
2. Z_1 = (Z_12 + Z_13 - Z_23) / 2
   Z_2 = (Z_12 + Z_23 - Z_13) / 2
   Z_3 = (Z_13 + Z_23 - Z_12) / 2
3. winding g on the path to the grid: V_g = 0.85 per unit, angle 0
   windings a and b carry the flows S_a and S_b (section 3.5.2)
4. start V_a = V_b = 0.95, angle 0; repeat
      I_k = conj(S_k / V_k)            for k = a, b
      V_0 = V_g + Z_g x (I_a + I_b)
      V_k = V_0 + Z_k x I_k
   until both voltages change by less than 1e-9 per unit (as phasors)
5. V = abs(V_k) x V_nom x N_k x further ratios, for the winding k on the
   path of the relay
```

- All impedances and voltages in per unit; `S_a`, `S_b` in per unit of the
  common MVA base, without margin.
- `N_k`: in-service voltage of winding `k` over in-service voltage of
  winding `g`.
- A star impedance with a negative part is used as calculated. It is a
  property of the equivalent, not an error of the data.
- No convergence within 200 passes: the option has no result. A pass
  that cannot be carried out, because a winding voltage is zero or a value
  is not a finite number, ends the iteration with the same outcome.
- Beyond the largest flow the transformer can carry the equations have no
  solution and the iteration does not converge. Toward that flow it
  converges more and more slowly, and next to it 200 passes are not
  enough: as in section 3.5.5, no voltage is given at the limit or beyond
  it.
- The calculation is repeated for every operating configuration.

This is the one place where the tool iterates: two flows on two windings
have no closed form. With one winding loaded the result equals the closed
form of section 3.5.4.

Worked number (calculated). Units CTG1 and CTG2 of section 6.5, each on
its own low-voltage winding; `Z_12 = Z_13` = 10 %, `Z_23` = 16 % on
150 MVA, pure reactance:

```
Z_g = (0.10 + 0.10 - 0.16) / 2 = 0.02     Z_a = Z_b = 0.08 per unit
CTG1 alone:   V_a = 0.90552 per unit    12.496 kV    (8 passes)
CTG1 + CTG2:  V_a = 0.91571 per unit    12.637 kV    (9 passes)
```

"CTG1 alone" equals the two-winding result with 10 % (section 6.5), as it
must: the flow passes `Z_g + Z_a` = 0.10.

An element on the grid side of the transformer uses neither the ratio nor
this model, and does not carry the mark. Neither does an element at a
three-winding UAT.

#### Several export paths (a choice of the user)

An element on one of several paths between the GSU and the Transmission
system: two generator tie lines, or a closed tie between two blocks. The
question of the choice: which generation is it evaluated for?
(section 11.4)

- **All connected generation** (the default; extends Table 1). The element
  is evaluated for all generation connected to it without passing through
  the Transmission system, as with every other path out of service. It is
  the one criterion that can be calculated from the one-line diagram, and
  it is never less restrictive than a share. Generation connected only
  through the grid symbol (another plant) is not counted.
- **Not evaluated**. The element is "not supported". The user names the
  generation or the criterion by an override: a share, or a simulated
  flow.

No current divider between the paths is calculated in either case.

#### Several GSU transformers on one generator zone

The standard's voltage calculation is written for one transformer. The
tool calculates no current divider between transformers in parallel.

- In-service ratios equal: every option that needs only the ratio is
  evaluated. Ratios are equal when they differ by no more than one part
  in a million (section 2.3); where they are equal and not identical the
  smallest is used, which gives the lowest voltage. The options with a
  calculated voltage (1b, 2b, 7b, 8b, 9b)
  have no result, and the tool says why. Using the whole flow through the
  impedance of one transformer would give too high a voltage: for the
  standard's unit on two equal transformers, 0.9996 per unit instead of
  0.9316 per unit (section 3.5.5).
- In-service ratios different: "not supported". No voltage is referred
  through a ratio the tool had to pick.
- A relay on one of several GSU transformers in parallel is "not
  supported": the flow through it is a share the diagram does not give.

#### The "not supported" reasons

- **Parallel paths around the element** (`parallel-paths`): the CTs do not
  separate the plant from the Transmission system, and the case is not the
  one evaluated under "All connected generation".
- **GSU transformers in parallel with different ratios** (`parallel-gsu`).
- **No criterion in Table 1** (`no-table1-criterion`): a 21 or a 51V-C at a
  UAT, a 51V-C at the interconnection (section 8.4).
- **UAT feeder that supplies other equipment** (`shared-uat-feeder`): a
  load, a reactive device or another transformer is fed through the same
  CTs. Option 13 is written for the current of the UAT alone.
- **Summed current inputs with different CT ratios**
  (`summed-inputs-different-ratio`): one secondary pickup then has no
  single primary value (section 2.3).
- **Generating unit behind a UAT** (`generation-behind-uat`): a unit that
  reaches the Transmission system only through a UAT.

What lifts each reason: section 11.5.

#### Simulation

Att. 1 says these topologies "may require simulation". The tool does not
simulate. Simulated values enter in two ways: as a simulation result for
the "c" and high-side "b" options (section 3.2), or as the criterion and
the voltage of an override, with the reference of the study
(section 11.5).

### 8.4 Other things Table 1 does not cover

- **Relays on the low side of a UAT** are not addressed by the standard
  (p. 48) [Guide]. The tool gives them the status "Not applicable"
  [Tool: register entry "Elements outside Table 1 by their location"].
- **An element with no generating unit behind its CTs** that is not at the
  high-voltage terminal of a UAT: "Not applicable", the same entry.
- **Lines that are part of the transmission network**: in Figure 3 (p. 28)
  the lines from Bus A are "part of the transmission network" and their
  relays fall under PRC-023, not PRC-025 [Guide]. The tool cannot see what
  a line is used for; the user states it (section 11.5).
- **Protective functions other than those of the Relay Type column.**
  Table 1 lists phase distance (21), phase overcurrent (50, 51, 51V-R,
  51V-C, 67) and low-voltage trip units with adjustable settings. The
  standard does not require the use of any of these functions (Att. 1,
  p. 6) [Std].
- **Distance characteristics other than a mho through the origin**:
  section 3.6.

**Rows written for another relay type** [Tool: register entry "Row written
for another relay type"; extends Table 1]. Where the row for the location
does not name the relay type of the element, the option is calculated by
the formula of the row, because the measured quantity is the same. The
element receives its verdict with the mark "extends Table 1". The cases:

- a 67 at a generating unit or on a feeder (rows 2a-2c, 5a, 5b) and at a
  UAT (13a, 13b);
- a 51V-R on the generator side of the GSU (8a-8c, 11), at a UAT (13a,
  13b) and at the interconnection (15a, 15b, 18);
- a 51V-C on the generator side of the GSU (Options 3 and 6);
- a trip unit element at the interconnection (15a, 15b, 18);
- an instantaneous element (50, or 67 instantaneous) at the
  interconnection, whatever scheme it belongs to (15a-16b, 18, 19;
  section 9.4).

**No criterion** [Std: Table 1 has no row]. A distance element or a 51V-C
at a UAT, and a 51V-C at the interconnection, have no criterion of the
same measured quantity at that location. Nothing is calculated: "not
supported", reason "No criterion in Table 1".

## 9. Applicability and exclusions

### 9.1 Entities and facilities (p. 1) [Std]

The standard applies to a Generator Owner, Transmission Owner or
Distribution Provider "that applies load-responsive protective relays at the
terminals of the Elements listed in 4.2, Facilities" (4.1.1 to 4.1.3).
Footnote 1: "Relays include low voltage protection devices that have
adjustable settings."

Facilities (4.2) are Elements associated with BES generating units and
generating plants, Blackstart Resources included:

- **4.2.1** Generating unit(s). Options 1a-3 (synchronous), 4-6
  (asynchronous).
- **4.2.2** Generator step-up (GSU) transformer(s). Options 7a-9c
  (synchronous) and 10-12 (asynchronous) on the generator side; 14a-19 on
  the high side.
- **4.2.3** Unit auxiliary transformer(s) that supply the overall
  auxiliary power needed to keep the generating unit(s) online. Options
  13a, 13b.
- **4.2.4** Elements that connect the GSU transformer(s) to the
  Transmission system and are used exclusively to export energy directly
  from a BES generating unit or plant; they may also supply plant loads.
  Options 14a-16b (synchronous), 17-19 (asynchronous).
- **4.2.5** Elements utilized in the aggregation of dispersed power
  producing resources. Options 1a-3, 4-6.

The mapping of facilities to options follows the Application column of
Table 1 [Std].

### 9.2 Location decides between generator-side and high-side options

Footnotes 6 to 17 of Table 1 [Std]:

| Relay on the generator side | Relay on the high side or remote end |
| --- | --- |
| Option 7 (21, synchronous) | Option 14 |
| Option 8 (50/51, synchronous) | Option 15 |
| Option 9 (67, synchronous) | Option 16 |
| Option 10 (21, asynchronous) | Option 17 |
| Option 11 (50/51, asynchronous) | Option 18 |
| Option 12 (67, asynchronous) | Option 19 |

"Generator side" and "high side" refer to where the relay is installed,
that is, where its current (and for a distance element its voltage) is
measured.

[Tool] How the tool finds the application (register entry "Application by
the position of the CTs"; Rules 6). It is decided by where the CTs of the
element are, not by the relay type. Three things are compared: the
generating units behind the CTs (section 6.1), the units whose output
enters the same GSU, and whether a GSU lies between the relay and the
Transmission system.

On the generator side of the GSU the units behind the CTs are compared
with all units whose output enters the same GSU, synchronous and
asynchronous alike:

- **Synchronous generating unit** (`syncGenerator`; Options 1a-3): only
  synchronous units are behind the CTs, and one of these holds: the CTs
  are on the neutral lead of the unit; nothing but the one unit is behind
  them; or they carry fewer units than enter the GSU.
- **Generator side of the GSU, synchronous** (`gsuSync`; Options 7a-9c):
  only synchronous units are behind the CTs, in every other case. The CTs
  carry every unit that enters the GSU, and that is more than one unit
  alone: several units, or a unit together with the tap to its UAT.
- **Asynchronous generating unit** (`asyncGenerator`; Options 4-6, with
  5b): only asynchronous resources are behind the CTs, and they are fewer
  than the units that enter the GSU, such as a feeder.
- **Generator side of the GSU, asynchronous only** (`gsuAsync`; Options
  10-12): only asynchronous resources are behind the CTs, and they are
  all the units that enter the GSU.
- **Generator side of the GSU, both types** (`gsuHybrid`; pairs 7+10,
  8+11, 9+12): both types are behind the CTs.

The units are counted whatever their type. Example: a synchronous unit and
a battery storage on one generator bus, behind one GSU. The CTs of the
storage feeder carry every asynchronous resource of the bus, but not
every unit that enters the GSU. The feeder relay is therefore that of an
asynchronous generating unit, Options 4 to 6 with 5b, and not Options 10
to 12, which are written for the relays that carry what enters the GSU.
In the same way the CTs at the synchronous unit carry every synchronous
unit of the bus and not the storage: Options 1 to 3. CTs between the bus
and the GSU carry both types: the pairs.

Elsewhere:

- **Unit auxiliary transformer** (`uat`; Options 13a, 13b): no generating
  unit is behind the CTs and the high-voltage terminal of a UAT is.
- **High side of the GSU or remote end of the line**
  (`interconnectionSync`, `interconnectionAsync`, `interconnectionHybrid`;
  Options 14a-16b, 17-19, or their pairs): no GSU lies between the relay
  and the Transmission system. The generation types behind decide which
  of the three.

Within the application the relay type selects the options:

- 21: the distance row (1, 4, 7, 10, 14, 17);
- 50, 51, 51V-R and trip unit elements: the overcurrent row (2, 5, 8, 11,
  13, 15, 18);
- 67: the directional row where the application has one (9, 12, 16, 19),
  otherwise the overcurrent row;
- 51V-C: Option 3 or 6 on the generator side; none elsewhere.

One exception: a 67 between a single synchronous unit and its GSU is
reported under Options 9a-9c, because Table 1 names the 67 on the
generator side only in the GSU rows. The limits equal those of Options
2a-2c.

For the unit in Figure 5 (p. 37): the CTs at the generator carry the unit
alone (Options 1 to 3); CTs between the UAT tap and the GSU carry
everything that enters the GSU (Options 7 to 9).

The user can replace the application (section 11.5).

### 9.3 Direction

- Table 1 qualifies the phase distance rows and the directional overcurrent
  rows with "directional toward the Transmission system" [Std].
- A relay set directional toward the Transmission system, or
  non-directional, "would be affected by increased generator output" and
  must meet the criteria. A relay directional toward the generator would
  not be affected, and the criteria need not be applied (p. 25; the same
  for Figure 2 on p. 27) [Guide].

These sentences are written for relays on the Elements between the GSU and
the Transmission system. Applying the same rule on the generator side
follows from Table 1 listing only elements directional toward the
Transmission system there [Derived].

What the tool does [Tool: register entries "Elements outside Table 1 by
their direction" and "Orientation of a distance element"]:

- **Toward the Transmission system, or non-directional**: evaluated.
- **Overcurrent element directional toward the generating units**: "Not
  applicable". Nothing is calculated. The direction is the one the user
  entered.
- **Distance element directional toward the generating units**: its
  characteristic is tested reversed (section 3.6). An offset or any part
  of the shape behind the relay then lies in the direction of export. It
  is "Not applicable" only when the reversed characteristic cannot operate
  for exported load at a lagging power factor: when it has no point at
  positive R and non-negative X, its outline included. A mho through the
  origin has none. A quadrilateral without reverse reach has its edge on
  the R axis there: it stays in the study, reaches 0 ohm along the load
  ray and meets the option, with the warning for reshaped characteristics
  (Rules 12.1).
- **Distance element with no direction stated**: tested in both
  orientations; the one that reaches further along the load ray decides.
- **At a UAT**: an element that is non-directional or directional toward
  the auxiliary load is evaluated. One that is directional away from the
  transformer is "Not applicable".

### 9.4 Supervisory overcurrent elements (fault detectors)

- In scope under Options 15, 16, 18 and 19: instantaneous supervisory
  elements of current-based, communication-assisted schemes "where the
  scheme is capable of tripping for loss of communications" [Std], that is,
  phase fault detectors of pilot wire, phase comparison and line current
  differential schemes (p. 25) [Guide].
- Excluded by Exclusion 3: phase fault detectors that supervise
  load-responsive phase distance elements, "provided the distance element is
  set in accordance with the criteria outlined in the standard" [Std].
- Excluded by Exclusion 4: elements "only enabled when other protection
  elements fail (e.g., overcurrent elements that are only enabled during
  loss of potential conditions)" [Std].

[Tool] The tool does not know which scheme an element belongs to.

- Every instantaneous element at the interconnection is evaluated under
  Options 15a to 16b, 18 or 19 (section 4.16).
- A supervisory element of a scheme that cannot trip for loss of
  communications is taken out by a statement of the user (section 11.5).
  The tool records the statement and does not verify it.
- Exclusion 3 and Exclusion 4 are claimed by the user (section 9.6).

### 9.5 Unit auxiliary transformers

Options 13a and 13b apply only when all of the following hold:

1. the transformer supplies "overall auxiliary power necessary to keep
   generating unit(s) online" (4.2.3, p. 1) [Std]; footnote 2: "Loss of
   these transformers will result in removing the generator from service";
2. the relay is a phase overcurrent relay "applied at the high-side
   terminals of the UAT" [Std];
3. it is a relay "for which operation of the relay will cause the associated
   generator to trip" [Std], immediately or consequentially (p. 48) [Guide].

Relays on the low side of the UAT are not addressed (p. 48). Figures 7 and
8 (p. 49) show the transformers covered [Guide].

[Tool] Condition 2 is read from the drawing (section 9.2). Conditions 1
and 3 are not: a transformer the user draws as a UAT is taken as one, and
every overcurrent relay at its high-voltage terminals is evaluated. A
relay whose operation does not trip the generator is taken out by a
statement of the user (section 11.5).

[Tool; decided by the owner on 2026-12-24] Condition 1 is a test of what
the loss of the transformer does, whatever the transformer is called
(Rules 4.2):

- the loss takes one or more generating units out of service, directly
  or by a transfer trip: the user enters the transformer as a UAT;
- the loss takes no generating unit out of service: the user enters it
  as a transformer that supplies load only. The station service
  transformer of a wind or solar plant is normally of this kind: its
  load does not follow the output of the plant. A relay at it has no
  generating unit behind it and is "not applicable".

The standard does not mention synchronous condensers. Where the loss of
the auxiliary transformer of a condenser trips the condenser and that
trip is transferred to the generation, the transformer is a UAT. Where
the loss removes only the reactive capability of the station, the
standard does not decide, and the user selects. Either selection is
listed in the basis of the result; a reason is a note of the user on that
entry.

Worked number (calculated; the standard has none). A condenser auxiliary
transformer of 2.5 MVA at 34.5 kV, entered as a UAT, CT 100/5:

- Rated current = 2500 / (sqrt(3) x 34.5) = 41.84 A.
- Option 13a: `I_lim` = 1.50 x 41.84 = 62.8 A primary,
  3.138 A at the relay.
- A pickup of 3.5 A at the relay, 70 A primary, meets it with a margin of
  +11.5 %. A pickup of 3.0 A, 60 A primary, does not (-4.4 %).
- Option 13b has no result: no generating unit is named for the
  transformer (section 4.14). The standard ties the measured current of
  Option 13b to the maximum gross MW of the generator, and a condenser
  has none; a measurement that is entered is kept and not used
  [confirmed by the owner on 2026-12-28].

### 9.6 Exclusions (Att. 1, p. 7) [Std]

Att. 1 lists eight kinds of protection systems that are excluded from the
requirements. The text of each is in `spec/table1.json`. An exclusion is a
claim of the user about how the element is applied. The tool checks what
the entered data let it check; for the rest it requires a justification
and a reference to the evidence, and reports the claim as "claimed, not
verified by the tool" [Tool: register entry "Exclusions that the tool
cannot check"; Rules 15].

A claim has one of three outcomes:

- **The claim holds.** The element has the status "Excluded" and no
  verdict. Its options are still calculated and listed for information
  where the inputs allow.
- **A check fails.** The claim is set aside with a warning: the element
  is evaluated under its options like any other, and the result keeps
  the claim and the check that failed.
- **The claim cannot be checked, or is not admissible.** The element is
  "Incomplete": it is neither excluded nor evaluated in place of the
  claim until the entry is completed or corrected. This is the outcome of:
  - an empty justification, which every claim needs, or an empty
    reference to the evidence for Exclusions 1, 2, 4 and 5;
  - a missing input of a check: the curve or a tolerance for Exclusions 6
    and 7, the name of the supervised element for Exclusion 3;
  - a claim on an element of another relay type or at another location
    than the exclusion is for (each paragraph below says what it is
    claimed for);
  - for Exclusion 3, a named element that is not admissible (below).

**Exclusion 1**: elements "in service only during start up". Not
checkable: justification and evidence.

**Exclusion 2**: elements armed only when the generator is disconnected
from the system (inadvertent energization, open breaker flashover). Not
checkable: justification and evidence.

**Exclusion 3**: phase fault detectors that supervise load-responsive
phase distance elements, provided the distance element is set by the
criteria of the standard. Claimed for an instantaneous overcurrent element
(50). The user names the supervised element [register entry "What is
checked for Exclusion 3"].

The name must be that of another element, a distance element, fed from the
same CTs as the fault detector. A name that is no element, the fault
detector itself, an element that is not a distance element, or one on
other CTs is an error: the fault detector is "Incomplete", never
"Excluded", and it is not evaluated as a 50 in place of the claim.

For an admissible name the tool checks the status of the distance element:

- "Compliant" holds the exclusion, by the tool's own evaluation or with
  an override of the user ("Compliant (override)", section 11.5). In the
  second case the result of the fault detector says that the supervised
  element is compliant by the user's override and quotes the reason.
- Any other status fails the check (non-compliant, incomplete, not
  supported, evaluated by the user, not applicable, excluded, disabled),
  and the fault detector is evaluated as a 50.

That the fault detector does nothing but supervise rests on the user's
justification.

**Exclusion 4**: elements "only enabled when other protection elements
fail", such as overcurrent elements enabled on loss of potential. Not
checkable: justification and evidence.

**Exclusion 5**: elements used only for Remedial Action Schemes that are
subject to a NERC or Regional Reliability Standard. Not checkable:
justification and evidence.

**Exclusion 6**: generator overload protection with "an extremely inverse
characteristic set to operate no faster than 7 seconds at 218% of full load
current", that prevents operation below 115 % of full-load current
(footnote 4: IEEE C37.102-2006, Section 4.1.1.2). Claimed for a 51 at a
synchronous generating unit with a curve of an extremely inverse family.
The check [register entry "What is checked for Exclusion 6"]:

```
I_r = sum( 1000 x nameplate MVA / (sqrt(3) x rated kV) )
(a) I_low >= 1.15 x I_r
(b) t_low(2.18 x I_r) >= 7 s
```

- `I_r`: full-load current, primary A: the rated armature current
  [Derived from "full load current (e.g., rated armature current)"],
  summed over the synchronous units behind the element.
- `I_low`, `t_low`: lowest pickup current and fastest operating time,
  with the tolerances of the element (section 3.10).
- The comparisons are not strict: the text reads "no faster than". A
  lowest pickup equal to `1.15 x I_r` and a fastest time equal to 7 s hold
  the conditions.
- [Tool] Condition (b) reads the time at one current. Where `I_low` is
  above that current the element does not operate there and (b) holds.
  Where `I_low` equals that current, (b) does not hold: the element is at
  its lowest pickup there, and a boundary counts against the claim
  (Rules 15, rule 5).
- A claim on a 51 whose curve is not of an extremely inverse family is a
  claim on the wrong element: the element is "Incomplete", and (a) and (b)
  are not made (Rules 15, rule 2).
- The curve, the minus tolerance of the pickup and both minus tolerances
  of the time are required. Zero is a valid entry; a tolerance that is not
  entered is a missing input, and the element is "Incomplete" until it is
  entered.

Worked number (calculated). The 903 MVA, 22 kV unit of the examples; a 51
with the IEEE extremely inverse curve, pickup 1.25 x `I_r`, pickup
tolerance minus 5 %, time tolerance minus 5 % and minus 0.05 s:

```
I_r        = 903000 / (sqrt(3) x 22) = 23697.6 A
1.15 x I_r = 27252.2 A               2.18 x I_r = 51660.8 A
pickup     = 1.25 x I_r = 29622.0 A  (5.924 A at the relay, CT 25000/5)
I_low      = 29622.0 x 0.95 = 28140.9 A   >= 27252.2 A: (a) holds
M          = 51660.8 / 28140.9 = 1.8358
t(M)       = TD x (28.2 / (1.8358^2 - 1) + 0.1217) = TD x 12.020 s
TD = 0.7:  t_low = 8.414 x 0.95 - 0.05 = 7.943 s  >= 7 s: (b) holds
TD = 0.5:  t_low = 6.010 x 0.95 - 0.05 = 5.659 s  <  7 s: (b) fails
```

With a time dial of 0.5 the claim is set aside and the 51 is evaluated
under Options 2a to 2c.

**Exclusion 7**: overload protection "designed only to respond in time
periods which allow an operator 15 minutes or greater" to respond. Claimed
for a time-delayed overcurrent element at any location; the exclusion
names no equipment. The check [register entry "What is checked for
Exclusion 7"]:

```
t_low(I) >= 900 s   at I = the largest I_lim among the options of the
                    element that have a result
```

Reason: at every loading the options of the element require it to carry,
the element then leaves the operator 15 minutes. In Figure A the area
above 900 s is the "Overload Area Exclusion 7" (p. 22). The comparison is
not strict: a fastest time equal to 900 s holds. Curve and tolerances are
required as for Exclusion 6. [Tool] Where the largest `I_lim` is below
`I_low` the element does not operate at it and the check holds; where it
equals `I_low` the check does not hold, as for condition (b) of
Exclusion 6. Example: a definite time of 10 s with `I_low` = 4750 A fails
the check at `I_lim` = 4750 A and holds it at 4749 A.

Worked number (calculated). A 51 at the unit of the examples with the IEC
long-time inverse curve, pickup 40000 A primary, pickup tolerance minus
5 %, time tolerance minus 5 % and minus 0.05 s. Only Option 2a has a
result; `I_lim` = 42991.15 A.

```
I_low = 40000 x 0.95 = 38000 A        M = 42991.15 / 38000 = 1.13135
t(M)  = TD x 120 / (1.13135 - 1) = TD x 913.6 s
TD = 1.2:  t_low = 1096.3 x 0.95 - 0.05 = 1041.5 s  >= 900 s: holds
TD = 1.0:  t_low =  913.6 x 0.95 - 0.05 =  867.9 s  <  900 s: fails
```

**Exclusion 8**: "Low voltage protection devices that do not have
adjustable settings". Stated on the trip unit; every element of it is
excluded. There are no settings to evaluate.

## 10. Evidence

### 10.1 What the standard requires

- **Requirement R1** (p. 2): each Generator Owner, Transmission Owner and
  Distribution Provider shall apply settings in accordance with
  Attachment 1 on each load-responsive protective relay "while maintaining
  reliable fault protection". Violation Risk Factor: High. Time Horizon:
  Long-Term Planning.
- **Measure M1** (p. 2): for each load-responsive protective relay the
  entity shall have evidence "(e.g., summaries of calculations,
  spreadsheets, simulation reports, or setting sheets)" that the settings
  were so applied.
- **Evidence retention** (section C.1.2, p. 3): evidence of R1 and M1 is
  retained "for the most recent three calendar years". After a finding of
  non-compliance the information is kept until mitigation is complete and
  approved, if that is longer. The Compliance Enforcement Authority may
  ask for other evidence for the full time since the last audit.
- **Violation Severity Levels** (p. 4): Lower, Moderate and High are
  "N/A". Severe: settings were not applied in accordance with Attachment 1
  on an applied load-responsive protective relay.

The four texts are verbatim in `spec/table1.json` (`requirement_R1`,
`measure_M1`, `evidence_retention`, `vsl`).

### 10.2 Consequences for the tool

M1 has two parts: evidence exists for each load-responsive protective relay,
and it shows that the settings were applied in accordance with Attachment 1.
M1 gives examples of evidence and does not prescribe its content. The list
below is what the report must contain for the calculation to be traceable
[Derived]:

1. One record per relay element: identification, location (where its CTs
   are), relay type, direction.
2. The application and the Table 1 options evaluated, with the Bus Voltage
   and Setting Criteria text of each option, and the option that governs.
3. Every input with its source: capability reported to the Transmission
   Planner (and whether a seasonal maximum or a higher elected value is
   used), nameplate MVA and power factor, reactive devices, GSU tap in
   service and tap changer type, GSU nameplate impedance and MVA, nominal
   voltages, installed and programmed CT and VT ratios.
4. Every calculation step with formula, substituted values and result, at
   full precision, for every operating configuration, with the governing
   configuration marked.
5. The setting as applied (value, unit, setting sheet or relay file
   reference and date), converted to the quantity of the limit.
6. The comparison and its result, with the strict inequality used, and the
   bound on the setting in the unit of the setting (section 2.7).
7. For simulation options: the simulation report reference, the case, the
   simulated Reactive Power and voltage, the place, and the conditions
   simulated (section 3.2).
8. For Option 13b: the measurement record (date, generator gross MW,
   measured current, reference).
9. For Option 5b: the element characteristic, the tolerances used, the
   capability curves with their references, and which sum was used.
10. For excluded or not-applicable elements: the exclusion number and
    text, or the reason (for example direction), the user's justification,
    and the result of each check the tool made.
11. Every reading the result rests on (section 1.2): the register entries
    used, the choices of the user with their selection or default
    (section 11.4), and every override with its reason, reference, author
    and date (section 11.5).
12. The date of the study and the revision of the data, so that the
    three-calendar-year retention can be demonstrated.

The phrase "while maintaining reliable fault protection" (R1) is not part of
the loadability arithmetic. It says that the entity complies with the
standard while achieving its desired protection goals (p. 23; Rationale for
R1, p. 114) [Guide]. The tool does not assess fault protection
(section 13.2).

## 11. Option selection

### 11.1 What the standard says

Each entity that applies load-responsive protective relays on the Elements
of 4.2 "shall use one of the following Options in Table 1" to set each
relay element "according to its application and relay type" (Att. 1, p. 6)
[Std].

The third column of Table 1 uses numeric and alphabetic options to
identify the available options; the word "OR" between rows shows that the
relay for that application has "one or more options", that is, ways to
determine the bus voltage and setting criteria (p. 8) [Std].

So:

1. The application and relay type fix the option number (1 to 19). The
   generation type behind the relay and the relay location decide between
   the synchronous and asynchronous rows and between the generator-side and
   high-side rows (sections 5, 9.1, 9.2).
2. Within an option number, the lettered options are alternatives. A
   setting that satisfies any one of them is set in accordance with Table 1.

### 11.2 Alternatives, ordered from simplest to most precise

Groups of lettered options, and the extra input that makes each option
available:

- **1a, 1b, 1c**. 1a: unit data, high-side nominal voltage, tap in
  service. 1b: plus the GSU nameplate impedance and MVA. 1c: simulated
  maximum Mvar and coincident generator bus voltage.
- **2a, 2b, 2c**: as group 1.
- **5a, 5b**. 5a: resource data, reactive devices, voltage data. 5b: plus
  the time-current characteristic of the element, its pickup and time
  tolerances, and a capability curve for every resource.
- **7a, 7b, 7c; 8a, 8b, 8c; 9a, 9b, 9c**: as group 1, for the aggregate
  behind the relay.
- **13a, 13b**. 13a: UAT maximum nameplate MVA and rated voltage of the
  high-voltage winding. 13b: the UAT current measured at the generator
  maximum gross MW reported to the Transmission Planner.
- **14a, 14b; 15a, 15b; 16a, 16b**. "a": aggregate unit data and line
  nominal voltage. "b": simulated maximum Mvar and coincident line voltage
  at the relay location.
- **3, 4, 6, 10, 11, 12, 17, 18, 19**: single options.

The order is that of the standard for the lettered synchronous options:
"a" is the simple approximation of the stressed system conditions, "b" is
"a more in-depth and precise method", and "c" (simulation) is "a more
involved, more precise setting" (pp. 38-39; likewise pp. 42-45 and 51-53)
[Guide]. Option 13b is "a more involved calculation" that "allows for a
reduced setting compared to Option 13a" (p. 50) [Guide]. The standard does
not rank 5a against 5b; 5b is placed second because it needs more data and
replaces the fixed 130 % by the actual capability and relay tolerance.
`precision_rank` in `spec/table1.json` holds this order: 1 for "a" options
and options without a letter, 2 for "b" options, 13b and 5b, 3 for "c".

An option has a result when all its inputs are entered. In addition:

- generator-side "b" options need one two-winding GSU, or one
  three-winding GSU, on the generator zone (sections 3.5.5 and 8.3);
- "c" and high-side "b" options need a simulation result that is usable
  for the units in service and for the place of the relay (section 3.2);
- Option 5b needs the curve and the three tolerances of the element and a
  valid capability curve for every resource behind it (section 4.6);
- Option 13b needs a measurement taken at or above the Real Power basis
  (section 4.14).

An option without a result lists what it lacks. It is never counted as
met or as not met.

### 11.3 How the verdict is formed

[Tool: register entry "Verdict over the options"; Rules 10.3]

Every option of the application and relay type that has a result is
compared with the setting (section 2.6), in every operating configuration
(section 6.5). Each option then has one margin: that of its most
restrictive configuration. An option is met when its margin is above zero.

**No option elected by the user** (the normal case):

- At least one option is met: the element is **Compliant**. The governing
  option is the met option with the largest margin. Table 1 offers the
  options as alternatives, so meeting one is meeting Table 1 [Std].
- No option is met: **Non-compliant**. The governing option is the one
  with the smallest shortfall.
- No option has a result: **Incomplete**.
- Among equal margins the more precise option governs, then the later one
  in Table 1.

**The least restrictive option** is the option with the largest margin
among those with a result: the one that allows the most. Without an
election it is the governing option. The tool marks it on every element;
the limits it recommends for a setting are read from it (section 2.7).

**An option elected by the user**: that option alone decides.

- Met: Compliant. Not met: Non-compliant, also when another option is met;
  the tool then says which other option is met. No other option is ever
  substituted.
- The elected option has no result: Incomplete.
- Electing one of the options the tool evaluates for the element needs no
  reason. It is the entity's choice among the alternatives of Table 1.
  Electing any other admissible option is an override with its reason
  (section 11.5).

More precise does not always mean more permissive. In the worked examples
it does: the reach limit grows from 7.793 ohm (1a) to 8.633 ohm (1b) to
11.63 ohm (1c), and the pickup limit falls from 8.598 A (2a) to 8.178 A
(2b) to 6.622 A (2c). It need not:

- the calculated voltage falls below the 0.95 per unit of the "a" options
  when the GSU reactance is small (with the example's P and Q, below about
  7.6 % on the transformer's own MVA base) [Derived];
- a simulated Reactive Power above 150 % of the nameplate MW, or a low
  simulated voltage, makes "c" more restrictive than "a" [Derived].

The tool warns when an option that is not met is more precise than one
that is met. The warning does not change the verdict.

Worked number (calculated). A 51 at the unit of the examples, pickup
42000 A primary (8.400 A at the relay):

```
Option 2a:  I_lim = 42991.15 A   margin -2.3 %    not met
Option 2b:  I_lim = 40857.33 A   margin +2.8 %    met
Option 2c:  I_lim = 33072.08 A   margin +27.0 %   met
```

The element is Compliant; Option 2c governs and is the least restrictive.
Without a simulation result Option 2b governs. If the user elects Option
2a, the element is Non-compliant and the tool notes that Options 2b and 2c
are met.

### 11.4 The choices of the user

Where the standard leaves a point open and practice differs, the user
chooses. There are four choices; each holds for the whole study. The
default is the reading of the standard's own text or worked example, and
the other option is the stricter reading (Rules 22.2). Each choice in
effect is listed in the report with the passage that leaves the point
open, and with whether the user selected it or the default stands.

**1. Voltage-restrained element (51V-R): which pickup is compared with
the limit?** Acts on every current option of a 51V-R except Option 5b.

- *The pickup setting at 100 % restraint voltage* (default): `I_pickup`
  is compared.
- *The effective pickup at the voltage of the option* (more
  conservative): `k(v) x I_pickup` is compared.
- Arithmetic: section 4.3. Example there: +4.7 % becomes -5.8 %.

**2. Option 5b: how are the capabilities added?**

- *Vector sum at rated power factor* (default): complex powers are added,
  the method of the standard's example.
- *Arithmetic sum* (more conservative): current magnitudes are added.
- Arithmetic: section 4.6. Example there: 3469.62 A against 3690.02 A,
  6.35 % higher.

**3. Reactive devices behind an element with only synchronous generation:
are they part of the criterion?** Acts on Options 1a-2c, 7a-9c and
14a-16b.

- *Left out* (default): the synchronous rows name no reactive device.
- *Added at 130 %* (more conservative): `S_c = 1.15 x S_s + 1.30 x j x
  sum(Mvar_d)`.
- Arithmetic: section 6.4. Example there: 42991 A becomes 43609 A.

**4. An element on one of several export paths: which generation is it
evaluated for?** Acts on Options 14a-19.

- *All connected generation* (default; extends Table 1; itself the
  conservative option).
- *Not evaluated*: the element is "not supported" until the user enters
  the generation or the criterion.
- Section 8.3.

For the first two choices both readings are calculated whichever is in
effect, and the tool warns when they give different outcomes for an
option. The verdict is that of the reading in effect.

A choice is never made per element. The instrument for one element is the
override.

### 11.5 What an override replaces, and what it never replaces

Whatever the tool determines for an element, the user can replace, with a
reason (Rules 16.4). There are three kinds.

**1. Another calculation.** The user can enter any of:

- **the application**: which rows of Table 1 are used (one of the nine of
  section 9.2);
- **the option** that alone decides (section 11.3);
- **the generating units of the criterion**, in place of the units the
  tool finds behind the CTs. The criterion is then formed from them by the
  usual formulas, per operating configuration;
- **the criterion itself**: P and Q of `S_c` in MW and Mvar, *with the
  115 %, 130 % or 150 % of the row included*. It is used in every
  configuration and no factor of Table 1 is applied to it;
- **the voltage**: `V` in kV line-to-line. No per-unit factor, ratio or
  tap is applied to it.

Each stage of the calculation takes the entered value where there is one
and the tool's own value otherwise:

```
application -> options evaluated -> S_c -> V -> limit -> comparison
```

An override that enters every quantity of the limit (application, option,
criterion and voltage; for Options 3 and 6: application, option and
voltage) uses nothing of the drawing. The limit then comes from the
entered values and the formula of the option. [Tool] The other options
of the element are then shown as not available, with the reason that the
override enters the values of the named option only: the tool forms no
value of its own beside it, and it does not ask again for a value that
is entered.

**2. Not subject to the standard.** The user states that the element is
not subject to PRC-025, with one of the four statements the standard
knows, or another reason:

- the element is not load-responsive;
- the relay is on a Transmission line that is not used exclusively to
  export energy from the plant (PRC-023 applies);
- a UAT relay whose operation does not trip the generator;
- the supervisory element of a scheme that cannot trip for loss of
  communications.

The status is "Not applicable". The tool does not verify the statement. It
still shows what the element would be without it.

**3. Own evaluation.** Where the tool gives no verdict (not supported, or
incomplete), the user can record an evaluation made outside the tool. The
status is "Evaluated by the user". It is never "Compliant", and nowhere
does the tool state that the setting meets a criterion.

**What an override never replaces.**

- The settings and the installed and programmed ratios of the element
  itself. The setting is always converted and compared by sections 2.3
  and 2.6.
- An error in the element's own data. It decides the status whatever is
  overridden.
- The measured quantity. An overcurrent criterion cannot be selected for a
  distance element, nor the reverse. Options 3 and 6 are for a 51V-C only.
  A 51V-C can be given an overcurrent option of the application in
  effect, for example Option 13a at a UAT or Option 15a at the
  interconnection, where Table 1 has no criterion for it. It is then
  compared by its pickup like a 51, `I_pickup > I_lim`: the pickup is the
  tested setting, and the control voltage is shown for information
  (Rules 13.2).
- The capability of Option 5b and the measured current of Option 13b.
  They are read from the equipment behind the element; an entered
  criterion is not accepted with Options 3, 5b, 6 and 13b, and an entered
  voltage not with 5b and 13b.
- The flow for a calculated ("b") voltage. It stays the flow of the units
  that leave through the GSU (section 3.5.2), also when other units are
  named for the criterion.
- The reactive devices. With units named for the criterion, the devices
  counted are still those the tool finds behind the CTs.
- The factors of Table 1 on generation the tool sums. They are bypassed
  only by entering the criterion itself, margin included.
- The strict comparison, the rounding to the safe side and the rule that
  the most restrictive configuration governs.

**Required with an override.** Reason, author and date; a reference
whenever a criterion or a voltage is entered, and for kinds 2 and 3. The
tool requires the reason and does not judge it. Electing one of the
options the tool evaluates for the element is the one case that needs
none (section 11.3).

**Self-check.** Where the tool has its own value for an overridden
quantity, the result shows both. The tool warns when the entered value is
the less restrictive: a smaller criterion, for a distance element a
smaller load angle, a higher voltage, or fewer units than are behind the
CTs.

**What lifts a "not supported" reason** (section 8.3):

- Parallel paths: the application and the units of the criterion; on the
  generator side also the option and the voltage. Or every quantity of the
  limit.
- GSU transformers with different ratios: the option and the voltage.
- No criterion in Table 1: the application and the option, both admissible
  for the element. For a distance element that is a distance option of
  the application, for a 51V-C an overcurrent option of it (above).
- UAT feeder that supplies other equipment: Option 13a with the criterion
  entered; or Option 13b, where every UAT has a usable measurement and the
  user states that the current was measured at the CTs of the element.
- Summed inputs with different ratios: nothing. The element is entered on
  one current input, or an own evaluation is recorded.
- Generating unit behind a UAT: every quantity of the limit.

**How the result is shown.** A verdict that rests on an override reads
"Compliant (override)" or "Non-compliant (override)". Wherever a result
rests on an override that needs a reason, the tool shows one fixed notice:
that the result rests on a determination of the user and not of the tool,
that the tool does not judge the reason, and that an override is made at
the user's own compliance risk (Rules 16.4).

Worked number (calculated). A relay on one of two parallel 345 kV lines of
the plant of the examples; choice 4 set to "Not evaluated". The user
selects the application "high side, synchronous", Option 15a, and enters
the criterion from a load-flow study: half of the plant criterion,
402.5 MW + j529.61 Mvar (115 % included), and the voltage 293.25 kV.

```
I_lim = 1000 x abs(402.5 + j529.61) / (sqrt(3) x 293.25) = 1309.6 A
```

Under "All connected generation" the tool's own limit is 2619.3 A, twice
the entered one. With "Not evaluated" in effect the tool has calculated no
value of its own, shows none beside the entered one, and says so.

## 12. Known quirks of the standard's worked examples and text

The test vectors record, for every printed step, the printed value and a
full-precision recomputation. This section lists every discrepancy, typo and
rounding effect noted there, so that nobody "fixes" the tool to match a
misprint.

### 12.1 Why printed values differ from full-precision values

1. The standard rounds each intermediate result (often to three or four
   significant figures) and uses the rounded value in the next step.
2. The standard writes sqrt(3) as "1.73" in its substitution lines. Some
   printed results were evidently calculated with 1.73 and others with the
   exact value (12.3).
3. A few printed numbers are slips that cannot be reproduced from the
   printed operands (12.4).
4. For the "b" options the standard stops its voltage iteration after two
   passes; the tool uses the exact solution (12.5).

Policy: the arithmetic of the tool is exact (double precision, exact
sqrt(3), no rounding between steps; section 2.5). Its results agree with
the full-precision values of 12.2, and with the printed final values
within the tolerance given there. Printed intermediate values that the
vectors mark as not matching are not targets.

For the "b" examples the `recomputed_value` of the vectors is the two-pass
value. The exact solution differs from it by 9 parts per million in the
reach limit and by 4 parts per million in the current limit. A comparison
with those vectors needs a tolerance of that size, or the exact values of
12.2.

### 12.2 Final results: printed value, exact value, tolerance

Each line gives: the printed value; the exact value from the example
inputs; exact minus printed; the tolerance against the printed value that
a reproduction should meet. Values are at the relay (secondary), except
Options 3 and 6.

- **1a**, largest reach: 7.793 ohm; 7.793211; +0.003 %; 0.05 %.
- **1b, 7b**, largest reach: 8.633 ohm; 8.628487; -0.052 %; 0.10 %.
  Two passes: 8.628411.
- **1c, 7c**, largest reach: 11.63 ohm; 11.625430; -0.039 %; 0.10 %.
- **2a**, pickup limit: 8.598 A; 8.598231; +0.003 %; 0.05 %.
- **2b**, pickup limit: 8.178 A; 8.171466; -0.080 %; 0.10 %.
  Two passes: 8.171502.
- **2c**, pickup limit: 6.622 A; 6.614416; -0.115 %; 0.15 %.
- **3, 6**, voltage limit: 16.429 kV; 16.428571; -0.003 %; 0.05 %.
- **4**, largest reach: 77.0 ohm; 77.040318; +0.052 %; 0.10 %.
- **5a**, pickup limit: 4.52 A; 4.510507; -0.210 %; 0.25 %.
- **5b**, capability current: 3.473 A; 3.469621; -0.097 %; 0.15 %.
- **7a with 10**, largest reach: 7.17 ohm; 7.176751; +0.094 %; 0.15 %.
- **8a, 9a**, pickup limit: 8.598 A; 8.598231; +0.003 %; 0.05 %.
- **8b, 9b**, pickup limit: 8.178 A; 8.171466; -0.080 %; 0.10 %.
  Two passes: 8.171502.
- **8a, 9a with 11, 12**, pickup limit: 9.514 A; 9.498674; -0.161 %;
  0.20 %.
- **8c, 9c**, pickup limit: 6.622 A; 6.614416; -0.115 %; 0.15 %.
- **10**, largest reach: 20.11 ohm; 20.105821; -0.021 %; 0.05 %.
- **11, 12**, pickup limit: 4.515 A; 4.510507; -0.100 %; 0.15 %.
- **13a**, pickup limit: 3.77 A; 3.765328; -0.124 %; 0.20 %.
- **14a**, largest reach: 15.283 ohm; 15.283362; +0.002 %; 0.05 %.
- **14b**, largest reach: 43.0 ohm; 43.069802; +0.162 %; 0.20 %.
- **15a, 16a** (both cases), pickup limit: 6.56 A; 6.548236; -0.179 %;
  0.20 %.
- **15b, 16b**, pickup limit: 3.90 A; 3.901708; +0.044 %; 0.10 %.
- **17**, largest reach: 29.941 ohm; 29.925002; -0.053 %; 0.10 %.
- **18, 19**, pickup limit: 4.778 A; 4.773024; -0.104 %; 0.20 %.

All differences are within the stated tolerance; the largest is 0.21 %.

Where the printed limit is below the exact one, a setting equal to the
printed value does not meet the exact comparison. The case that matters:
Options 2a and 8a print `> 8.598 A`; the exact limit is 8.598231 A, and a
pickup of 8.598 A is not above it. The bound on the setting is 8.599 A
(section 2.7).

Where the printed pickup limit is above the exact one, the reverse holds: a
pickup between the two meets the comparison of the tool and is below the
value the example prints. This is so for Options 2b, 8b and 9b (8.171466 A
against 8.178 A), 2c, 8c and 9c (6.614416 A against 6.622 A), 15a and 16a
(6.548236 A against 6.56 A), and for the other pickup limits of the list
with a negative difference (5a, 11, 12, 13a, 18, 19 and the hybrid
example), by 0.08 to 0.21 %. The causes are the 1.73 that the standard
writes for sqrt(3) in most of these lines (section 12.3) and rounded
intermediate values (section 12.4). The exact value is the limit of
Table 1 for the inputs of the example; the printed one is its rounded
illustration.

### 12.3 sqrt(3): "1.73" as written, mixed in the results

Printed results that follow the exact sqrt(3):

- Eq. (33), (93): 37383 A, with S rounded to 1347.4 MVA (1.73 would give
  37426 A).
- Eq. (141): 2510.2 A (1.73 would give 2513.19 A).
- Eq. (172): 1357.1 A (1.73 would give 1358.77 A).

Printed results that follow the literal 1.73:

- Eq. (51), (123): 28790 A (exact gives 28758.33 A).
- Eq. (68), (75), (138): 3473 A, with 21.9 kV (exact gives 3469.62 A).
- Eq. (161), (168): 2280.6 A, with S = 1157 MVA (exact gives 2277.65 A).
- Eq. (187): 220.5 A, with S = 131.6 MVA (exact gives 220.293 A).
- Eq. (114): 43061 A; Eq. (119): 4755 A; both apparently also with
  20.80 kV (exact gives 42991.15 A and 4747.90 A).

The tool always uses the exact value.

### 12.4 Printed intermediate values that differ from full precision

Each line: equation; printed; full precision; remark.

- Eq. (2), (10), (30), (37), (78), (90), (97), (111): Q = 1151.3 Mvar;
  1151.325. The printed operands 1.50 x 767.6 give 1151.4; the result
  follows the unrounded 767.55 MW.
- Eq. (7): Z_sec_limit = 6.9873 ohm; 6.986545. A slip: 8.035 / 1.15 =
  6.9870. The final 7.793 ohm is nevertheless correct.
- Eq. (8), (23): cos(85.0 - 58.7) = 0.896 and 0.8965; 0.896491. The same
  quantity printed with different precision in Options 1a and 1b.
- Eq. (15), (42), (102): cos(theta) = 0.9931; 0.993186. Truncated, not
  rounded.
- Eq. (15), (17), (42), (44), (102), (104): 4 Q X = 0.6192; 0.61914. The
  product of the rounded 1.5 and 0.1032.
- Eq. (15), (42), (102): 0.8441 and 1.1541; 0.844208 and 1.154048.
  Rounded operands.
- Eq. (16), (43), (103): theta = 6.3 deg; 6.362158. Rounded down.
- Eq. (17), (44), (104): 0.9940, 0.9880, 0.8449, 1.1546; 0.993841,
  0.987721, 0.844765, 1.154456. They follow from 6.3 deg.
- Eq. (17), (44), (104): V_low = 0.9998 per unit; 0.9996104 after two
  passes. Follows from the rounded second pass.
- Eq. (21): Z_sec = 8.900 ohm; 8.895588 after two passes. Rounded
  operands.
- Eq. (28): cos = 0.8171; 0.816823. From angles rounded to 0.1 deg.
- Eq. (47), (107): I_pri = 35553 A; 35528.27 after two passes. Not
  reproducible from the printed operands.
- Eq. (48), (108): I_sec = 7.111 A; 7.105654 after two passes. Follows
  from 35553 A.
- Eq. (52), (124): I_sec = 5.758 A; 5.751666. Follows from 28790 A.
- Eq. (60), (61), (62): 11.99, 59.95, 46.12 ohm; 11.995465, 59.977324,
  46.136403. V rounded to 21.9 kV. The final 77.0 ohm agrees.
- Eq. (69), (76), (139): I_sec = 3.473 A; 3.469621. Follows from 3473 A.
- Eq. (70) and (140): 4.52 A and 4.515 A; 4.510507. The same calculation
  printed with two and three decimals.
- Eq. (85): Z_pri = 0.2527 ohm; 0.252970. Consistent with 20.80 kV
  instead of 20.81 kV.
- Eq. (130): Z_pri = 3.644 ohm; 3.644986. V rounded to 21.9 kV.
- Eq. (133): cos = 0.6972; 0.697270. Rounded angle.
- Eq. (145) and (158), (165): Q = 921.1 and 921.12 Mvar; 921.06.
  1.20 x 767.6 = 921.12 uses the rounded MW.
- Eq. (147) and (160), (167): S = 1157.0 at 52.77 deg, and 1157 at
  52.8 deg; 1156.871 at 52.765 deg. Display rounding; Eq. (148) and (151)
  agree with full precision, not with these operands.
- Eq. (154), (155): 29.9 and 26.0 ohm; 29.94 and 26.04. Coarse rounding.
- Eq. (156): cos(85.0 - 32.2) = 0.61; 0.604507. A slip; not a target. The
  final 43.0 ohm is 0.16 % below full precision.
- Eq. (162), (169): I_sec = 5.701 A; 5.694118. Follows from 2280.6 A.
- Eq. (173), (174): 3.39 and 3.90 A; 3.392789 and 3.901708. Two-decimal
  display.
- Eq. (179), (181): 904.4 and 20.869 ohm; 904.184 and 20.865793. S
  rounded to 131.6 MVA.
- Eq. (188): I_sec = 3.675 A; 3.671557. Follows from 220.5 A.

"After two passes" marks the lines of the "b" examples. The exact solution
gives 0.9996149 per unit, Z_sec = 8.895666 ohm, I_pri = 35528.11 A and
I_sec = 7.105623 A in their place.

### 12.5 Quirks of the "b" voltage procedure

- Eq. (15), (17), (42) and (44) print "+/-" in front of the square root;
  Eq. (102) and (104) print "+". Only the "+" root is used. With the example
  values the "-" root of the first pass is about -0.155 per unit.
- "A convergence of less than one percent (<1%) between iterations" does
  not say whether the 1% is relative to the previous value, relative to the
  new value, or absolute in per unit. All three readings stop after two
  passes in the example (changes of 5.17% and 0.048%).
- Two passes give 0.9996104 per unit. The exact solution is
  0.9996149 per unit (section 3.5.4); the iteration reaches it after five
  passes. The tool uses the exact solution [Tool: register entry "Closed
  form of the calculated voltage"]. Its voltage is 4.4 parts per million
  higher than the two-pass value, which is the less restrictive side by
  that amount.
- The base called "GSU transformer MVA base", 767.6 MVA (p. 57), is the
  generator nameplate MW (903 x 0.85 = 767.55) rounded. The result does not
  depend on the base.
- The reactance symbol is printed "X_GSU(old)" in Eq. (40) and (100).
- The printed pass-1 angle "6.7 deg" has no result line under Eq. (101); it
  appears only in the substitution of Eq. (102).
- The printed second-pass voltage 0.9998 per unit is 0.0002 above the
  full-precision 0.9996104, and the printed bus voltage 21.90 kV rounds
  21.896 kV. The printed final limits (8.633 ohm, 8.178 A) inherit these
  roundings and, for the current, the irreproducible 35553 A of Eq. (47).
- The whole nameplate impedance is used as reactance and is not corrected
  to the 345 kV base although the turns ratio uses the 346.5 kV tap
  (section 7).

### 12.6 Editorial quirks in the worked examples

- Eq. (78) prints the unit of Q_Synch as "MW"; it is Mvar.
- Symbols are spelled inconsistently: "P_sync" and "Q_synch" in headings,
  "GEN_Asych_nameplate" in Eq. (56), (126) and (183), "GEN_Async_nameplate"
  in Eq. (57), "S_Asych" in Eq. (119), "P_reported" for "P_Synch_reported".
- Eq. (110) prints the power factor as ".85".
- Eq. (116) omits "3 x" and the parentheses in its general line; the
  numeric line is complete.
- Eq. (119) prints S_Asynch without the conjugate sign; the numeric line
  uses the conjugate angle.
- Eq. (122) prints its result without a unit.
- Eq. (146) and (177) define "V_bus" and then print "V_gen" in the numeric
  lines. Eq. (185) prints "V_nom = 1.0 p.u. x V_nom".
- Eq. (169) prints the CT symbol twice in the denominator.
- The Options 8c and 9c narrative begins "This example uses Option 15b as a
  simulation example" (p. 91); it is the generator-side simulation of
  Options 1c, 2c and 7c.
- Option 8c prints the simulated voltage as "0.989 x V_gen" (p. 92) where
  Options 1c and 2c print "0.989 x V_gen_nom" (pp. 65, 73); both mean the
  22 kV rated voltage.
- "To satisfy the 130% margin in Options 11 and12" (p. 96, missing space);
  "To satisfy the 150% margin in Options 13a" (p. 97, plural).
- The narrative of Options 18 and 19 contains "for relays on relays
  installed".
- In the Options 15a and 16a example the bus-voltage paragraph above
  Eq. (159) names only Option 15a.
- The synchronous overcurrent examples on the generator side (2a-2c,
  8a-8c) carry the current as a magnitude; the asynchronous, high-side and
  hybrid examples carry it as a phasor with the angle of conj(S). The
  limits do not depend on this.
- Input data: the "UAT high-side voltage" is 13.8 kV (p. 57), while
  Figure 5 (p. 37) draws the UAT on the 22 kV generator bus. Figure 5 labels
  the GSU "345 kV / 22 kV"; the calculations use the 22 / 346.5 ratio of the
  input table. The method is not affected.
- The simulated values of the high-side examples (440.7 Mvar at 1.02 per
  unit, pp. 101 and 108) are read from a simulation plot and cannot be
  derived from the other inputs.

### 12.7 Editorial quirks in Table 1 and the guidance

These are reproduced verbatim in `spec/table1.json`.

- Option 2c, Setting Criteria: "... reported to the Transmission Planner
  or, and (2) ..." (T1 p. 10).
- The simulation rows print "–100%" without a space after the dash (1c, 2c,
  7c, 8c, 9c, 14b, 15b, 16b).
- Application text varies between rows that mean the same thing: "on the
  remote end of line" (14, 17), "at the remote end of the line" (15, 16),
  "including, relays installed on the remote end of the line" (18), "on the
  remote end of the line" (19); "plant load.)" in 16; "–connected" without
  a space in 16, 17 and 19.
- Footnotes 7 and 8: "... of the GSU transformer use, Option 15." (comma
  misplaced).
- Footnote marks 9, 10 and 11 are attached to the Relay Type cells of
  Options 10, 11 and 12; all other location footnotes (6-8, 12-17) are
  attached to the Application cells.
- Relay Type of Options 18 and 19 capitalises "Phase" after "and/or";
  Option 19 does not repeat "– directional toward the Transmission system"
  after the time overcurrent relay, Option 16 does.
- Only Option 11 adds "for overcurrent relays installed on the low-side" to
  its Bus Voltage cell.
- Guidance for Option 2c (p. 40) says "set greater than the calculated
  current derived from 115 percent of both" powers; Table 1 says "greater
  than 115% of the calculated current". The two are numerically identical.
- Guidance for Options 7 to 9 (pp. 43-45) says "aggregate generation MW
  capability reported"; Table 1 says "aggregate generation gross MW
  reported".
- Guidance for Option 14 (p. 51) ends one sentence with "more precise
  setting of the overcurrent element" for a distance relay.
- Guidance headings name "Phase Time Overcurrent Relay (e.g., 50 or 51)"
  for Options 15a and 15b (p. 52) and "(e.g., 50 and 51)" for Option 18
  (p. 55), while the Table 1 rows name an instantaneous supervisory element
  (50) and a time overcurrent relay (51).
- Guidance for Option 13 (p. 50) bases both options on 1.0 per unit
  nominal voltage on the high-side winding of the UAT and refers to "a
  generator bus voltage of 1.0 per unit"; Table 1 gives the Option 13b bus
  voltage as the "bus voltage corresponding to the measured current".
- Figure 4 (p. 30) is labelled "Included in PRC-25-2".

### 12.8 Things the examples do that an implementer might not expect

- Q of the synchronous options is 150% (or 120%) of nameplate MVA x power
  factor, not of the reported MW, and P is the reported MW (Eq. (1)-(4)).
- 1.0 per unit and 0.95 per unit on the generator side are per unit of
  345 kV x 22/346.5 = 21.905 kV, not of the 22 kV rated voltage; the
  simulated voltages of the "c" options are per unit of 22 kV.
- The Option 4 example evaluates a single 40 MVA unit with no reactive
  device; the Option 5a, 5b, 10, 11, 12, 17, 18, 19 examples evaluate three
  units plus 20 Mvar.
- One pickup limit is given for 50, 51 and 51V-R elements alike.
- The Option 3 and 6 limit is a primary line-to-line voltage; no PT ratio
  is applied.
- The Option 5b example prints no limit; Option 13b has no numbers.
- In the hybrid examples both contributions use 0.95 per unit and the
  25000/5 CT, and the result is a vector sum.
- For the high-side options only the case of a relay at the GSU high side
  is printed, except Options 15a and 16a where the remote-end case is also
  printed with identical numbers. No line impedance is modelled.

### 12.9 Reproduction of the worked examples

The formulas of sections 3 to 5 were evaluated in double precision with the
example inputs (pp. 57-58) and compared with all 24 worked examples in
`spec/examples/S1.json` to `S4.json`:

- for the examples without a calculated voltage, the final value equals
  the vectors' full-precision `recomputed_value` to better than 1e-9
  relative;
- for the "b" examples (1b and 7b, 2b, 8b and 9b) the two-pass iteration
  reproduces the vectors' value in the same way, and the exact solution
  differs from it as stated in 12.1;
- the final value of every example agrees with the value printed in the
  standard within the tolerance of section 12.2;
- the iteration gives 0.9991279 and then 0.9996104 per unit, and stops
  there under the 1 % rule; run to convergence it gives
  0.99961487518 per unit, identical to the closed form of section 3.5.4;
  the result is the same for an MVA base of 767.6 MVA and of 903 MVA;
- the hybrid overcurrent result is the same whether computed as the current
  of `S_c` or as the phasor sum of the two currents (9.498674 A); the
  sum of magnitudes would be 9.547811 A.

Every number in this document was recalculated in the same way when the
document was brought in step with the rules.

Example inputs used: synchronous unit 903 MVA at 0.85, reported 700.0 MW,
22 kV; GSU 903 MVA, 12.14%, ratio 22/346.5, high-side nominal 345 kV; CT
25000/5, PT 200/1 on the generator bus; CT 2000/5, PT 2000/1 on the high
side; UAT 60 MVA, 13.8 kV, CT 5000/5; asynchronous units 3 x 40 MVA at 0.85
with 15 Mvar and 5 Mvar of static compensation, CT 5000/5 on the generator
side and 300/5 on the high side; remote substation bus CT 2000/5; simulated
values 827.4 Mvar at 0.989 x 22 kV (generator side) and 440.7 Mvar at
1.02 x 345 kV (high side); MTA 85 deg.

## 13. Open points and decided questions

When this document was first written this section held 21 questions that
the standard leaves open. All of them have been decided since, in the
rules. 13.1 names the one piece of work that is still open. 13.2 lists
three limits of what the tool checks, which are decided: each is left
with the user by design. 13.3 lists the 21 questions with the place where
each was decided: a register entry (by its title), a choice of the user
(section 11.4), or a rule.

### 13.1 Still open

1. **Manufacturer curve constants** [Open]. The constants of the
   manufacturer curve families and the relay presets are manufacturer
   data. The rules require them to be verified against the instruction
   manuals; until then a time read from such a curve rests on unverified
   constants [register entry "Manufacturer curve constants and relay
   presets"]. This touches Option 5b and Exclusions 6 and 7 only.

### 13.2 Left with the user

The rules fix what the tool does on these three points, and nothing is
left to decide. What lies beyond is left with the user, and the report
says so.

1. **Reshaped distance characteristics at other load levels** [Tool:
   register entry "Test of a distance characteristic"]. The guidance
   accepts blinders, a lens, an offset or load encroachment as ways to
   meet the criteria, and cautions that the characteristic must then not
   overlap the capability of the unit at other Real Power levels (p. 34)
   [Guide]. The tool tests the load of each Table 1 option only: the ray
   at the angle of the criterion (section 3.6). It warns when the option
   is met only because of the reshaping. A test at other loadings needs
   the capability curve of the unit and is not made.
2. **The model behind a simulation result** [Tool: register entries
   "Simulation result and the Real Power basis" and "Place of a
   simulation result"]. The tool checks the Real Power the simulation
   started from, the place of the result and that it has a reference
   (section 3.2). It cannot check that the simulation held 0.85 per unit
   at the right bus, modelled field-forcing, or used the GSU tap that
   gives the lowest generator bus voltage. These rest on the reference
   the user enters.
3. **Fault protection** [Tool: Rules 21.4]. R1 asks for settings by
   Attachment 1 "while maintaining reliable fault protection". The limits
   of this document are loadability limits only. Coordination, equipment
   protection and fault detection are not considered (section 10.2), and
   the document "Recommendations" carries a notice that says so
   (section 2.7).

### 13.3 Decided since

The numbers are those of the original list.

1. **51V-R: voltage at which the pickup is compared.** Decided by the
   choice of the user "which pickup is compared with the limit", default
   the pickup setting at full restraint voltage; and by the register entry
   "Restraint characteristic of a 51V-R" (section 4.3).
2. **Low-voltage trip units (L, S, I).** Register entry "Trip unit
   elements": evaluated under the overcurrent rows (section 4.3); a pickup
   in multiples is converted to primary A (section 2.3). A trip unit
   without adjustable settings: Exclusion 8.
3. **Relay types with no row at their location.** Register entry "Row
   written for another relay type" (extends Table 1); where no row
   measures the same quantity: "not supported", reason "No criterion in
   Table 1" (section 8.4).
4. **"b" options: stopping rule and starting value.** Register entry
   "Closed form of the calculated voltage": no iteration, no starting
   value (section 3.5.4).
5. **"b" options with several units on one GSU.** Register entry "Flow for
   the calculated voltage": the flow of all units in service that leave
   through the GSU, without margin (section 3.5.2). Several GSU
   transformers: section 8.3.
6. **Hybrid rule with "b", "c" and high-side options.** Register entries
   "Flow for the calculated voltage" and "Voltage in a hybrid
   application"; the simulated Mvar replaces only the 150 % or 120 % term
   (section 5.3).
7. **Simulated Reactive Power for several units.** Register entry
   "Field-forcing result of one unit": one simulation of the units
   together; results of single units are never added (section 3.2).
8. **Asynchronous capability: reported complex power or nameplate.**
   Register entries "MVA basis of an asynchronous resource" and "Real
   Power and Reactive Power of an asynchronous resource": the larger of
   nameplate and reported MVA, at rated power factor (section 3.3).
9. **Collector systems with more than one transformation.** Register
   entry "Ratio chain" (section 3.4).
10. **Distance characteristics other than a mho through the origin.**
    Register entries "Test of a distance characteristic" and "Orientation
    of a distance element" (section 3.6). What remains: 13.2, item 1.
11. **Options 3 and 6 in relay volts.** The unit of the setting states
    line-to-line or line-to-neutral; there is no default (section 4.4).
    Conversion by the installed VT ratio: register entry "Installed ratios
    decide".
12. **Option 5b.** Register entries "Test of Option 5b" and "Base of a
    capability curve"; the choice of the user on how the capabilities are
    added (section 11.4, choice 2), default the vector sum; tolerances
    have no default (sections 3.10 and 4.6).
13. **Simulation data.** Register entries "Simulation result and the Real
    Power basis" and "Place of a simulation result"; the voltage is
    entered in kV (section 3.2). What remains: 13.2, item 2.
14. **Option 13b measurement.** Register entry "UAT measurement and the
    Real Power basis": accepted only at or above the basis; not scaled
    (section 4.14).
15. **Mixed generation where the hybrid rule is not written.** Register
    entry "Hybrid vector sum away from the GSU" (extends Table 1;
    section 5.4).
16. **Reactive devices and loads outside the asynchronous criteria.** The
    choice of the user "are they part of the criterion", default left
    out; register entries "Reactive devices in every configuration" and
    "Plant load is not subtracted" (sections 6.1 and 6.4).
17. **Which option decides compliance.** Register entry "Verdict over the
    options": any met option makes the element compliant; an elected
    option alone decides (section 11.3).
18. **Multiple-winding transformers and multiple lines.** Register entry
    "Three-winding GSU or collector transformer" (extends Table 1); the
    choice of the user on several export paths, default all connected
    generation; otherwise "not supported" (section 8.3).
19. **Instrument transformer connections.** Register entries "Installed
    ratios decide", "Overcurrent pickup on delta-connected CTs" and
    "Multiples of the CT rating" (section 2.3).
20. **Exclusions 6 and 7.** Register entries "What is checked for
    Exclusion 6" and "What is checked for Exclusion 7": the tolerances are
    applied and must be entered (section 9.6).
21. **GSU impedance in V-CALC.** Register entries "Per-unit convention of
    the calculated voltage" and "Typical X/R of a transformer": nameplate
    impedance on its own base, not corrected for the tap; resistance as
    entered (section 7).

Questions that arose after the original list and were decided in the
rules:

- **Units out of service.** Register entries "Units in service at their
  full criterion", "The most restrictive configuration governs" and
  "Asynchronous resources as one group" (section 6.5).
- **A unit that cannot reach its reported capability in a configuration.**
  The Real Power entered by the user with its reference (section 6.6).
- **Limit against setting.** The bound in the unit of the setting, rounded
  to the safe side (section 2.7); register entries "Strict comparison" and
  "Setting compared as set".
- **A setting equal to its limit.** It does not pass, whatever the last
  binary place of the arithmetic (section 2.6); register entry "Strict
  comparison". Confirmed by the owner on 2026-12-24, also for the
  standard's printed rounded value.
- **Which auxiliary transformer is a UAT.** Decided by the owner on
  2026-12-24: the transformer whose loss takes generating units out of
  service. The station service transformer of a wind or solar plant is
  none. The auxiliary transformer of a synchronous condenser is the
  selection of the user, and the selection is listed (section 9.5).
  At such a transformer Option 13b has no result and Option 13a decides:
  confirmed by the owner on 2026-12-28.
- **The points of the typical X/R curve.** Decided by the owner on
  2026-12-28: the tool waits for no check of the points by its owner.
  The user who selects the typical X/R for a transformer accepts them;
  the document of the engineering basis prints them and the result shows
  the MVA and the X/R used (section 7).
- **A hybrid element with the resources alone in service and a simulated
  option.** Confirmed by the owner on 2026-12-24: the asynchronous
  criterion alone at the simulated voltage (section 3.2).
- **A simulation that started from the lower Real Power of a
  configuration.** Confirmed by the owner on 2026-12-24: it may be used
  for that configuration (section 3.2).
- **Exclusions 6 and 7.** The readings of section 9.6 were confirmed by
  the owner on 2026-12-24: the full-load current of Exclusion 6 is the
  sum of the rated armature currents of the synchronous units behind the
  element, with the minus tolerances of the pickup and of the time
  applied in the 115 % and the 7 second tests; Exclusion 7 asks for at least 900 seconds at the largest limit
  current of the options.
- **The time curve of a low-voltage trip unit.** The owner on
  2026-12-28: what the published curve is drawn against depends on the
  manufacturer. The user enters whether it is the setting or the current
  at which the unit picks up; where the band lies above the setting and
  a time is read from the curve, an entry that is not made is a missing
  input (section 3.10).
- **Four readings confirmed by the owner on 2027-01-02.** An element
  whose voltage transformer lies beyond an open switching device from
  its current transformers is evaluated, with a note that says so
  (Rules 5.7). A simulation result used for a generator-side option that
  an override puts on a relay at the high-voltage side of the GSU or on
  a line must be taken at the place of the relay (section 3.2). Where an
  element has no verdict because inputs are missing and no option is
  elected, the inputs of the simplest option of its row alone are shown
  as needed for a verdict (section 11.3). Beside an override that enters
  the criterion and the voltage of one option, the other options of the
  row are shown as not available (section 11.5).
- **What the user may replace.** The override and its limits
  (section 11.5).
