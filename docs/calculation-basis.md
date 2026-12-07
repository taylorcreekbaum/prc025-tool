# PRC-025-2 calculation basis

This document is the calculation basis for the engine that evaluates
load-responsive protective relay settings against NERC Reliability Standard
PRC-025-2, Generator Relay Loadability. It states, for every option of
Attachment 1, Table 1, when the option applies, what data it needs, and the
exact arithmetic that turns the data into a setting limit. It is written so
that the engine can be implemented from it and so that a reviewer can trace
every rule back to a page of the standard.

Companion files:

- `spec/table1.json` holds Table 1 as data (34 options, verbatim cell text,
  footnotes, exclusions, Attachment 1 rules, R1, M1, evidence retention, VSL).
- `spec/examples/S1.json` to `S4.json` hold the 24 worked examples of the
  standard as test vectors, with every printed number and a full-precision
  recomputation.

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

Page map of the standard:

| Pages | Content |
| --- | --- |
| 1 | Applicability 4.1, 4.2; footnotes 1 and 2 |
| 2 | Requirement R1, Measure M1 |
| 3 | Evidence retention (C.1.2) |
| 4 | Violation Severity Levels |
| 6-7 | Attachment 1 text: introduction, generators, transformers, multiple lines, exclusions |
| 7-8 | How to read Table 1 |
| 9-21 | Table 1 |
| 22 | Figure A (Option 5b) |
| 23-24 | G&TB introduction, applicability |
| 25-30 | Figures 1 to 4 (which relays are in scope) |
| 30-33 | Generator performance, dispersed generation, simulation criteria |
| 33-36 | Relay types (21, 50, 51, 51V-R, 51V-C, 67) |
| 37-38 | Figures 5 and 6 (relay connections for the options) |
| 38-56 | Per-option discussion, Options 1 to 19 |
| 57-58 | Example input values |
| 59-113 | Worked examples, Eq. (1) to Eq. (189) |
| 114 | Rationale for R1 |

### 1.2 Status tags

Every rule in this document carries one of these tags.

- **[Std]** Text of the requirement, Attachment 1 or Table 1. Requirement R1
  (p. 2) requires settings "in accordance with PRC-025-2 – Attachment 1:
  Relay Settings", so this is the text a setting is measured against.
- **[Guide]** Text or arithmetic of the Guidelines and Technical Basis,
  including the worked examples. It shows how the authors of the standard
  apply Table 1. The engine follows it wherever it exists.
- **[Derived]** An arithmetical consequence of [Std] or [Guide] text, or a
  generalisation of an example to arbitrary inputs. Each was checked by
  recomputing the worked examples (section 12.9).
- **[Open]** The standard does not decide the point. Nothing is invented
  here: the point is listed in section 13 with the most conservative reading.

## 2. Conventions

### 2.1 Symbols and units

Notation: `abs(x)` is the magnitude of a complex number, `arg(x)` its angle,
`conj(x)` its conjugate, `sqrt()` the square root, `j` the imaginary unit.
Angles are in degrees unless a formula says otherwise.

| Symbol | Meaning | Unit |
| --- | --- | --- |
| `P` | Real Power, three-phase total | MW |
| `Q` | Reactive Power, three-phase total, positive when supplied toward the Transmission system | Mvar |
| `S = P + jQ` | Complex (apparent) power, three-phase total | MVA |
| `V` | Bus voltage, line-to-line, RMS, primary | kV |
| `I_pri` | Line current, RMS, primary | A |
| `I_sec` | Current at the relay terminals | A secondary |
| `Z_pri` | Positive-sequence load impedance seen at the relay location, primary | ohm |
| `Z_sec` | The same impedance in relay secondary ohms | ohm secondary |
| `theta_load` | Angle of the load impedance, `arg(S)`. The standard calls it the "transient load angle" (Eq. (8), p. 60) | deg |
| `theta_MTA` | Maximum torque angle of the distance element | deg |
| `CTR` | Current transformer ratio, primary A / secondary A. Example: 25000/5 = 5000 | - |
| `PTR` | Potential transformer ratio, primary V / secondary V. Example: 200/1 = 200 | - |
| `V_nom` | High-side nominal system voltage of the GSU transformer, or line nominal voltage, line-to-line | kV |
| `GSU_ratio` | GSU turns ratio = low-side kV / high-side kV of the tap in service. Example: 22/346.5 (p. 57) | - |
| `m` | Margin as a factor: 1.15, 1.30 or 1.50 | - |
| `MW_np` | Real Power derived from the generator nameplate: nameplate MVA x rated power factor | MW |
| `P_rep` | Maximum gross Real Power capability reported to the Transmission Planner | MW |

All powers are three-phase totals and all voltages are line-to-line, as in
the example input table (pp. 57-58: "Generator rated voltage (Line-to-Line)",
"High-side nominal system voltage (Line-to-Line)") [Guide].

Sign of Q: every example adds generator Mvar and reactive-device Mvar with
the same positive sign and obtains a load angle between 0 and 90 degrees
(for example Eq. (4), (65), (81)) [Guide]. The engine uses `Q > 0` for Mvar
flowing from the generation toward the Transmission system.

### 2.2 Three-phase relations and where sqrt(3) enters

```
I_pri [A]   = conj(S [MVA]) x 1000 / (sqrt(3) x V [kV])      (current chain)
Z_pri [ohm] = V [kV]^2 / conj(S [MVA])                       (impedance chain)
```

- sqrt(3) enters the current calculation only (Eq. (33), (68), (141),
  (161), (187)) [Guide].
- sqrt(3) does not appear in the impedance calculation: the phase impedance
  is the line-to-neutral voltage divided by the line current,
  `(V / sqrt(3)) / (abs(S) x 1000 / (sqrt(3) x V))`, and the two sqrt(3)
  cancel, leaving `V^2 / abs(S)` with V in kV and S in MVA (Eq. (5), (148))
  [Guide].
- With the bus voltage as the zero-degree reference, `arg(Z_pri) = +arg(S)`
  and `arg(I_pri) = -arg(S)` (Eq. (5) and (68)) [Guide].
- The engine evaluates sqrt(3) exactly (1.7320508075688772...). The standard
  writes "1.73" in its substitution lines; see section 12.3.

### 2.3 Primary to relay (secondary) quantities

```
I_sec = I_pri / CTR                       (Eq. (34), (69), (142), (162))
Z_sec = Z_pri x CTR / PTR                 (Eq. (6), (61), (149), (180))
V_sec (line-to-line volts) = V [kV] x 1000 / PTR
```

- The CT ratio enters after the primary current is known; the PT ratio is
  not used in any overcurrent option [Guide].
- Both ratios enter the impedance conversion once, as `CTR / PTR` [Guide].
  Example: (25000/5) / (200/1) = 25 on the generator bus, (2000/5) /
  (2000/1) = 0.2 on the 345 kV side.
- The ratios are those of the instrument transformers that supply the
  element being evaluated. The examples use 25000/5 and 200/1 on the
  synchronous generator bus, 5000/5 at the asynchronous units, 5000/5 at the
  UAT, 2000/5 and 2000/1 on the high side of the synchronous GSU, 300/5 on
  the high side of the asynchronous GSU and 2000/5 at the remote substation
  bus (pp. 57-58) [Guide].
- All examples assume that the relay current equals `I_pri / CTR` and the
  relay voltage equals the bus voltage divided by PTR. Other connections
  (delta-connected CTs, compensated relays) are not addressed by the
  standard: see section 13, item 19.

### 2.4 Direction

The words "directional toward the Transmission system" are the wording of
Table 1 for Options 1, 4, 7, 9, 10, 12, 14, 16, 17 and 19 [Std]. An element is in scope
when generator output flowing toward the Transmission system is in its
operating direction, or when it is non-directional; an element directional
toward the generator is not required to meet the criteria (pp. 25 and 27)
[Guide]. Section 9.3 gives the full rule.

### 2.5 Numerical policy

1. Use IEEE-754 double precision and carry full precision from the inputs to
   the limit. Round only for display.
2. Evaluate sqrt(3) and all trigonometric functions exactly; never use 1.73.
3. Compute angles with `atan2(Q, P)`.
4. The results of this policy are the `recomputed_value` fields of the test
   vectors. The values printed in the standard are reproduced within the
   tolerances of section 12.2, not exactly, because the standard rounds its
   intermediate results.

### 2.6 Comparison rule

Table 1 says "shall be set less than" (impedance, voltage) and "shall be set
greater than" (overcurrent) [Std]. The engine therefore tests strictly:

```
impedance element:     pass if and only if  Z_setting_at_MTA < Z_max
overcurrent element:   pass if and only if  I_pickup > I_limit
voltage control (51V-C): pass if and only if  V_setting < V_limit
```

A setting exactly equal to the limit does not pass. The setting and the
limit must be compared in the same quantity (both in relay secondary units,
or both in primary units). Comparing in primary units requires the installed
CT and PT ratios; the two comparisons are equivalent when the ratios used
are the same.

## 3. Building blocks

The options of Table 1 are combinations of a small number of steps. They are
defined once here and referenced by name in section 4.

### 3.1 S-SYNC: synchronous generation behind the relay

Inputs, for each synchronous unit `i` behind the relay: `P_rep_i`,
nameplate `MVA_i`, rated power factor `pf_i`.

```
P_sync  = sum_i P_rep_i
MW_np   = sum_i (MVA_i x pf_i)
Q_sync  = qf x MW_np          qf = 1.50  generating unit and generator side of the GSU
                              qf = 1.20  high side of the GSU and remote end of the line
S_sync  = P_sync + j Q_sync
```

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
  [Std].
- Summation over several units follows from the words "aggregate
  generation" [Std]; every worked example has one synchronous unit, so the
  summation itself is [Derived].

### 3.2 S-SIM: synchronous generation with simulated Reactive Power

```
S_sim = P_sync + j Q_sim
```

- `P_sync` is the reported gross MW as in 3.1: "the Real Power output which
  is modeled in the simulation at 100% of the gross MW capability reported
  to the Transmission Planner" (pp. 66, 73, 92, 101, 108) [Guide].
- `Q_sim` is "100% of the maximum gross Mvar output during field-forcing as
  determined by simulation" (T1 pp. 9-10) or the aggregate equivalent (T1
  pp. 12-14, 16-18) [Std]. It is a user input taken from a simulation
  report, not a calculated value.
- For generator-side options the example uses the "maximum Reactive Power
  output on the low-side of the GSU transformer during field-forcing"
  (p. 65). For high-side options it uses the maximum Reactive Power on the
  high side of the GSU or at the remote end of the line, at the relay
  location (p. 100) [Guide].
- Simulation criteria (pp. 32-33) [Guide]: lower the Transmission system
  voltage "at the remote end of the line or at the high-side of the GSU
  transformer (as prescribed by the Table 1 criteria)" to 0.85 per unit
  prior to field-forcing, for example by switching a shunt reactor; start
  with the generator at 100 percent of the maximum gross Real Power
  capability reported to the Transmission Planner; take "the highest
  simulated level of Reactive Power achieved during field-forcing" and "the
  simulated voltage coincident with the highest Reactive Power".

### 3.3 S-ASYNC: asynchronous generation behind the relay

Inputs: for each group `k` of identical asynchronous units behind the relay,
the number of units `n_k`, the unit nameplate `MVA_k` and the rated power
factor `pf_k`; for each static or dynamic reactive power device `d` that
contributes to the power flow through the relay, its Mvar output `Mvar_d`.

```
P_async = sum_k (n_k x MVA_k x pf_k)
Q_async = sum_k (n_k x MVA_k x sin(acos(pf_k))) + sum_d Mvar_d
S_async = P_async + j Q_async
```

- Table 1: "the maximum aggregate nameplate MVA output at rated power factor
  (including the Mvar output of any static or dynamic reactive power
  devices)" (T1 pp. 11, 15, 19-21) [Std].
- "This is determined by summing the total MW and Mvar capability of the
  generation equipment behind the relay and any static or dynamic Reactive
  Power devices that contribute to the power flow through the relay"
  (pp. 41, 46-48, 54-56) [Guide].
- Eq. (64)-(65), (80)-(81), (126)-(127), (175)-(176), (183)-(184): P = 3 x
  40 MVA x 0.85 = 102.0 MW; Q = 15 Mvar + 5 Mvar + 3 x 40 MVA x
  sin(acos(0.85)) = 83.2 Mvar [Guide]. Device Mvar is added to the generator
  Mvar with the same sign, at its stated value, with no voltage correction.
- Summing P and Q separately for groups with different power factors is
  [Derived] from the quoted sentence; the examples have one group.
- Seasonal and higher-capability rules as in 3.1 (Att. 1, p. 6) [Std].
  Att. 1 describes the asynchronous basis as "the site's aggregate maximum
  complex power capability, in MVA, as reported to the Transmission
  Planner"; Table 1 and all examples use nameplate MVA at rated power
  factor. See section 13, item 8.

### 3.4 Bus voltage methods

| Name | Formula | Used by | Source |
| --- | --- | --- | --- |
| V-TURNS(k) | `V = k x V_nom x GSU_ratio`, k = 0.95 or 1.0 | k = 0.95: 1a, 2a, 7a, 8a, 9a. k = 1.0: 3, 4, 5a, 5b, 6, 10, 11, 12 | T1 pp. 9-15; Eq. (3), (54), (58) |
| V-CALC | `V = V_low x V_nom x GSU_ratio`, `V_low` from section 3.5 with 0.85 per unit on the high side | 1b, 2b, 7b, 8b, 9b | T1 pp. 9-14; Eq. (11)-(18) |
| V-SIM-GEN | `V` = simulated generator bus voltage, kV, coincident with `Q_sim` | 1c, 2c, 7c, 8c, 9c | T1 pp. 9-14; pp. 65, 73, 92 |
| V-LINE(k) | `V = k x V_line_nom`, k = 0.85 or 1.0 | k = 0.85: 14a, 15a, 16a. k = 1.0: 17, 18, 19 | T1 pp. 16-21; Eq. (146), (159), (166), (177), (185) |
| V-SIM-LINE | `V` = simulated line voltage at the relay location, kV, coincident with `Q_sim` | 14b, 15b, 16b | T1 pp. 16-18; pp. 101, 108 |
| V-UAT | `V = 1.0 x V_UAT_winding_nom` | 13a | T1 p. 16; Eq. (141) |
| V-MEAS | UAT bus voltage at the time of the current measurement (recorded, not used in arithmetic) | 13b | T1 p. 16 |

Notes.

- V-TURNS: "The generator bus voltage is calculated by multiplying the 0.95
  per unit nominal voltage, at the high-side terminals of the GSU
  transformer, by the GSU transformer turns ratio (excluding the impedance)"
  (p. 38) [Guide]. `V_nom` is the high-side nominal system voltage (345 kV in
  the examples), not the tap voltage. With a 346.5 kV tap in service,
  1.0 per unit gives 345 x 22 / 346.5 = 21.905 kV, not the 22 kV generator
  rated voltage (Eq. (54), p. 75) [Guide]. See section 7 for the tap rules.
- V-SIM-GEN: the example states the simulated voltage as 0.989 per unit of
  the generator rated voltage, `V_bus_simulated = 0.989 x V_gen_nom =
  21.76 kV` with `V_gen_nom` = 22 kV (pp. 65, 73, 92) [Guide]. This is a
  different per-unit base from V-TURNS and V-CALC. The engine takes simulated
  voltages in kV, or in per unit together with an explicit kV base (section
  13, item 13).
- V-SIM-LINE: the example states 1.02 per unit of the 345 kV line nominal
  voltage, 351.9 kV (pp. 101, 108) [Guide].
- V-LINE: "Consideration of the voltage drop across the GSU transformer is
  not necessary" (p. 51) [Guide]. No turns ratio, tap or impedance is used.

### 3.5 V-CALC: the calculated generator bus voltage of the "b" options

Table 1 (Options 1b, 2b, 7b, 8b, 9b): "Calculated generator bus voltage
corresponding to 0.85 per unit nominal voltage on the high-side terminals of
the generator step-up transformer (including the transformer turns ratio and
impedance)" [Std]. The method is given only in the examples (pp. 61-64,
69-72, 85-88) [Guide].

#### 3.5.1 Model

The GSU transformer is a series reactance `X` between the high-side
terminals, held at `V_high = 0.85` per unit, and the low-side (generator)
terminals at `V_low` per unit. `P` and `Q` are the Real and Reactive Power at
the low-side terminals. For a lossless series reactance:

```
P = V_low x V_high x sin(theta) / X
Q = (V_low^2 - V_low x V_high x cos(theta)) / X
```

`theta` is the angle by which the low-side voltage leads the high-side
voltage. Solving the first equation for `theta` and the second for `V_low`
gives the two equations printed in the standard (Eq. (14) and (15), p. 62):

```
theta = asin( P_pu x X_pu / (V_low x V_high) )
V_low = ( V_high x cos(theta) + sqrt( V_high^2 x cos(theta)^2 + 4 x Q_pu x X_pu ) ) / 2
```

The derivation of the printed equations from the two-bus model is
[Derived]; the equations themselves are [Guide]. The standard prints "+/-"
in front of the square root and uses the "+" root; the "-" root is negative
and has no physical meaning (section 12.5).

#### 3.5.2 Inputs and per-unit bases

| Quantity | Value | Source |
| --- | --- | --- |
| `P_pu` | `P_sync / MVA_base`, the reported MW, without the 115% | Eq. (11), (38), (98) |
| `Q_pu` | `Q_sync / MVA_base`, i.e. 150% of the nameplate-derived MW, without the 115% | Eq. (12), (39), (99) |
| `X_pu` | `(X_GSU% / 100) x MVA_base / MVA_GSU` | Eq. (13), (40), (100) |
| `V_high` | 0.85 per unit of the high-side nominal voltage | T1; p. 62 |
| `V_low` | per unit of `V_nom x GSU_ratio` (the high-side nominal voltage referred to the generator side through the tap in service) | Eq. (18), (45), (105) |

- `X_GSU%` is the nameplate impedance in percent on the transformer rating
  `MVA_GSU`. "When the criterion specifies the use of the GSU transformer's
  impedance, the nameplate impedance at the nominal GSU transformer turns
  ratio shall be used" (Att. 1 p. 6; T1 footnote 5, p. 9) [Std]. The example
  treats the whole nameplate impedance as reactance (12.14% on 903 MVA) and
  applies no correction for the difference between the 346.5 kV tap and the
  345 kV nominal voltage [Guide].
- `MVA_base` is arbitrary. The result does not depend on it because `P x X`
  and `Q x X` are base-independent products [Derived]. The example uses
  767.6 MVA (p. 61). The engine uses `MVA_base = MVA_GSU`, so that
  `X_pu = X_GSU% / 100`.
- P and Q are the powers of the synchronous generation behind the relay
  through the GSU (one unit in every example). For several units or mixed
  generation on one GSU see section 13, items 5 and 6.

#### 3.5.3 The iteration as printed in the standard

"Assume initial low-side voltage to be 0.95 p.u. and repeat the calculation
as necessary until Vlow-side converges. A convergence of less than one
percent (<1%) between iterations is considered sufficient" (pp. 62, 70, 86)
[Guide]. ("low-side" is printed as a subscript.)

```
V_low(0) = 0.95
repeat for n = 1, 2, ...
    theta(n) = asin( P_pu x X_pu / (V_low(n-1) x 0.85) )
    V_low(n) = ( 0.85 x cos(theta(n)) + sqrt( 0.85^2 x cos(theta(n))^2 + 4 x Q_pu x X_pu ) ) / 2
until abs(V_low(n) - V_low(n-1)) / V_low(n-1) < 0.01
V = V_low(n) x V_nom x GSU_ratio          (Eq. (18))
```

What is iterated is the pair (theta, V_low): theta depends on V_low and
V_low depends on theta. P, Q, X and V_high do not change.

The example shows two passes (Eq. (14)-(15) and Eq. (16)-(17)) and then
stops. With full precision the passes are:

| Pass | theta, deg | V_low, per unit | Change from previous | Printed in the standard |
| --- | --- | --- | --- | --- |
| start | - | 0.95 | - | 0.95 |
| 1 | 6.692635 | 0.9991279 | 5.17% | 6.7 deg, 0.9991 |
| 2 | 6.362158 | 0.9996104 | 0.048% | 6.3 deg, 0.9998 |
| 3 | 6.359074 | 0.9996148 | 0.00044% | not printed |
| 5 | 6.359046 | 0.9996149 | 3.6e-10 | not printed |

The first change is above 1% and the second is below 1%, so the standard's
rule stops after exactly two passes whichever way "<1%" is read (relative to
the previous value, relative to the new value, or absolute in per unit).

#### 3.5.4 Closed form

Eliminating theta from the two model equations gives a quadratic in
`u = V_low^2` [Derived]:

```
u^2 - (2 x Q_pu x X_pu + V_high^2) x u + X_pu^2 x (P_pu^2 + Q_pu^2) = 0

b    = 2 x Q_pu x X_pu + V_high^2
disc = b^2 - 4 x X_pu^2 x (P_pu^2 + Q_pu^2)
V_low = sqrt( (b + sqrt(disc)) / 2 )
```

The "+" root is the operating (high-voltage) solution and is the value the
standard's iteration converges to. For the example: `V_low` = 0.99961487518
from the closed form and 0.99961487518 from the iteration run to
convergence (agreement better than 1e-10).

If `disc < 0`, or if the argument of `asin` exceeds 1 during iteration, the
two-bus model has no solution for the given P, Q and X. The engine must
report this as an error for the option and must not substitute a value.

#### 3.5.5 What the engine does

- Default: the converged value. Compute `V_low` from the closed form of
  3.5.4, or iterate 3.5.3 until `abs(V_low(n) - V_low(n-1)) < 1e-9` per unit
  with a limit of 50 passes; the two agree. The example needs 5 passes to
  reach 1e-9.
- Optional "as printed" mode: stop on the standard's 1% rule (two passes in
  the example). This mode exists to reproduce the standard's own numbers.
- Effect of the choice in the example: `V_low` = 0.9996104 (two passes)
  against 0.9996149 (converged), a difference of 0.00044%; the Option 1b
  reach limit is 8.628411 ohm against 8.628487 ohm, and the Option 2b pickup
  limit is 8.171502 A against 8.171466 A. Both are far inside the display
  precision of the standard. In this example the two-pass value is very
  slightly the more restrictive of the two (lower voltage).
- The report states which mode was used, the number of passes and the
  last change.

### 3.6 Z-CHAIN: from apparent power to the reach limit of a mho element

Inputs: `S` (MVA, complex), `V` (kV), `CTR`, `PTR`, margin `m`, `theta_MTA`.

```
1. Z_pri       = V^2 / conj(S)                    primary ohm; abs = V^2 / abs(S); angle = arg(S)
2. Z_sec       = Z_pri x CTR / PTR                secondary ohm
3. Z_sec_limit = Z_sec / m                        the "calculated impedance derived from 115% (130%) of" the powers
4. theta_load  = arg(S) = atan2(Q, P)
5. Z_max       = abs(Z_sec_limit) / cos(theta_MTA - theta_load)
   The element reach at the MTA shall be set less than Z_max.
```

Single expression:

```
Z_max = V^2 x CTR / ( PTR x m x abs(S) x cos(theta_MTA - atan2(Q, P)) )
```

Source: Eq. (5)-(8) (pp. 59-60), repeated in every distance example
(Eq. (20)-(23), (25)-(28), (60)-(63), (85)-(88), (130)-(133), (148)-(151),
(153)-(156), (179)-(182)) [Guide].

Explanation of steps 3 and 5.

- Step 3: Table 1 says the impedance is "derived from 115% of" the Real and
  Reactive Power [Std]. Multiplying S by 1.15 divides the impedance by 1.15
  and leaves its angle unchanged. The examples divide the secondary
  impedance by 1.15 (Eq. (7): "To satisfy the 115% margin in Option 1a") or
  by 130% (Eq. (62)) [Guide].
- Step 5: the examples say "Assume a Mho distance impedance relay with a
  maximum torque angle (MTA) set at 85°" (p. 60) [Guide]. A mho characteristic
  through the origin is a circle whose diameter lies on the MTA line and has
  length equal to the reach setting `Z_set`. Its reach along any other angle
  `phi` is `Z_set x cos(theta_MTA - phi)`. The load point `Z_sec_limit` at
  angle `theta_load` lies on the circle when
  `Z_set x cos(theta_MTA - theta_load) = abs(Z_sec_limit)`. The largest
  permissible reach is therefore
  `abs(Z_sec_limit) / cos(theta_MTA - theta_load)`, at the angle
  `theta_MTA`, and the setting must be less than it (Eq. (8)) [Guide for the
  formula, Derived for the geometry].
- Equivalent test for a given setting: pass if and only if
  `Z_set x cos(theta_MTA - theta_load) < abs(Z_sec_limit)`.
- The formula is valid for `abs(theta_MTA - theta_load) < 90` degrees, which
  always holds for a forward-looking element and a load angle between 0 and
  90 degrees.
- The 85 degree MTA is an assumption of the examples, not a requirement.
  The engine uses the MTA setting of the element.
- Characteristics other than a mho circle through the origin (offset mho,
  lenticular, blinders, load encroachment, quadrilateral) are mentioned on
  p. 34 as ways to meet the criteria, but the standard gives no formula for
  them. See section 13, item 10.

### 3.7 I-CHAIN: from apparent power to the pickup limit of an overcurrent element

Inputs: `S` (MVA, complex), `V` (kV), `CTR`, margin `m`.

```
1. I_pri   = conj(S) x 1000 / (sqrt(3) x V)       primary A; abs = abs(S) x 1000 / (sqrt(3) x V); angle = -arg(S)
2. I_sec   = I_pri / CTR                          secondary A
3. I_limit = m x abs(I_sec)
   The element pickup shall be set greater than I_limit.
```

Single expression:

```
I_limit = m x abs(S) x 1000 / ( sqrt(3) x V x CTR )
```

Source: Eq. (33)-(35) (p. 68), repeated in every overcurrent example
(Eq. (47)-(49), (51)-(53), (68)-(70), (93)-(95), (107)-(109), (123)-(125),
(138)-(140), (161)-(163), (168)-(170), (172)-(174), (187)-(189)) [Guide].

- Only the magnitude is compared with the pickup. Some examples carry the
  current as a magnitude (Eq. (33), (47), (51), (93), (107), (123)) and
  others as a phasor with the angle `-arg(S)` (Eq. (68), (138), (161),
  (187)); the limit is the same [Guide]. The angle matters only when
  currents of different generation types are added (section 5).
- "set greater than 115% of the calculated current" [Std]: the margin
  multiplies the current (Eq. (35): `I_sec limit > I_sec x 115%`) [Guide].
  Because the current is proportional to abs(S), this equals the current of
  1.15 x S.

### 3.8 Summary of margins and Reactive Power factors

| Application | Margin `m` | Reactive Power | Voltage |
| --- | --- | --- | --- |
| Synchronous, generating unit or generator side of GSU, options "a" | 1.15 | 1.50 x MW_np | 0.95 per unit, turns ratio |
| Synchronous, generating unit or generator side of GSU, options "b" | 1.15 | 1.50 x MW_np | calculated from 0.85 per unit on the high side |
| Synchronous, generating unit or generator side of GSU, options "c" | 1.15 | 1.00 x simulated Mvar | simulated |
| Synchronous, high side or remote end, options "a" | 1.15 | 1.20 x MW_np | 0.85 per unit of line nominal |
| Synchronous, high side or remote end, options "b" | 1.15 | 1.00 x simulated Mvar | simulated at the relay location |
| Asynchronous, generating unit or generator side of GSU | 1.30 | nameplate at rated pf plus reactive devices | 1.0 per unit, turns ratio |
| Asynchronous, high side or remote end | 1.30 | nameplate at rated pf plus reactive devices | 1.0 per unit of line nominal |
| Asynchronous, Option 5b | none | nameplate at rated pf plus reactive devices | 1.0 per unit, turns ratio |
| Voltage-controlled overcurrent, Options 3 and 6 | setting < 75% of bus voltage | not used | 1.0 per unit, turns ratio |
| UAT, Option 13a | 1.50 | not used (nameplate MVA) | 1.0 per unit of UAT winding nominal |
| UAT, Option 13b | 1.50 | not used (measured current) | as measured |

Sources: Table 1, pp. 9-21 [Std].

### 3.9 Reference pseudo-code

The building blocks in executable form. Section 4 states which call each
option makes; the table after the code repeats it.

```
SQRT3 = sqrt(3)

s_sync(units, qf):            # units: list of (P_rep_MW, nameplate_MVA, rated_pf); qf = 1.50 or 1.20
    P = sum(u.P_rep for u in units)
    Q = qf * sum(u.MVA * u.pf for u in units)
    return complex(P, Q)

s_sim(units, Q_sim_Mvar):
    return complex(sum(u.P_rep for u in units), Q_sim_Mvar)

s_async(groups, devices):     # groups: list of (n, unit_MVA, rated_pf); devices: list of Mvar
    P = sum(g.n * g.MVA * g.pf for g in groups)
    Q = sum(g.n * g.MVA * sin(acos(g.pf)) for g in groups) + sum(devices)
    return complex(P, Q)

v_turns(k, V_nom_kV, lv_kV, hv_tap_kV):          # k = 0.95 or 1.0
    return k * V_nom_kV * lv_kV / hv_tap_kV

v_low_closed(P_MW, Q_Mvar, X_pct, MVA_GSU, V_high = 0.85):
    p = P_MW / MVA_GSU;  q = Q_Mvar / MVA_GSU;  x = X_pct / 100
    b = 2*q*x + V_high^2
    disc = b^2 - 4 * x^2 * (p^2 + q^2)
    if disc < 0: error "no solution"
    return sqrt((b + sqrt(disc)) / 2)

v_low_iterated(P_MW, Q_Mvar, X_pct, MVA_GSU, V_high = 0.85, start = 0.95, mode):
    p = P_MW / MVA_GSU;  q = Q_Mvar / MVA_GSU;  x = X_pct / 100
    v = start
    repeat (at most 50 times):
        a = p * x / (v * V_high)
        if a > 1: error "no solution"
        theta = asin(a)
        v_new = (V_high*cos(theta) + sqrt(V_high^2 * cos(theta)^2 + 4*q*x)) / 2
        change = abs(v_new - v)
        done = (mode == AS_PRINTED and change / v < 0.01) or (mode == CONVERGED and change < 1e-9)
        v = v_new
        if done: return v
    error "not converged"

v_calc(v_low, V_nom_kV, lv_kV, hv_tap_kV):     # "b" options; v_low from one of the two functions above
    return v_low * V_nom_kV * lv_kV / hv_tap_kV

z_chain(S, V_kV, CTR, PTR, m, theta_MTA_deg):
    Z_pri = V_kV^2 / conj(S)
    Z_sec = Z_pri * CTR / PTR
    Z_lim = Z_sec / m
    theta_load = degrees(atan2(S.imag, S.real))
    Z_max = abs(Z_lim) / cos(radians(theta_MTA_deg - theta_load))
    return Z_max                                  # pass iff reach_at_MTA < Z_max

i_chain(S, V_kV, CTR, m):
    I_pri = conj(S) * 1000 / (SQRT3 * V_kV)
    I_sec = I_pri / CTR
    return m * abs(I_sec)                         # pass iff pickup > result

hybrid(S_sync, S_async):
    return 1.15 * S_sync + 1.30 * S_async         # then z_chain or i_chain with m = 1.00
                                                  # and the synchronous option's voltage

v_control_limit(V_nom_kV, lv_kV, hv_tap_kV):      # Options 3 and 6
    return 0.75 * v_turns(1.0, V_nom_kV, lv_kV, hv_tap_kV)    # pass iff setting < result (primary L-L kV)

uat_13a(MVA_UAT, V_winding_kV, CTR):
    return 1.50 * MVA_UAT * 1000 / (SQRT3 * V_winding_kV) / CTR

uat_13b(I_measured_A, CTR):
    return 1.50 * I_measured_A / CTR
```

Calls per option:

| Option | Call |
| --- | --- |
| 1a, 7a | `z_chain(s_sync(units, 1.50), v_turns(0.95, ...), CTR, PTR, 1.15, MTA)` |
| 1b, 7b | `z_chain(s_sync(units, 1.50), v_calc(...), CTR, PTR, 1.15, MTA)` |
| 1c, 7c | `z_chain(s_sim(units, Q_sim), V_sim_gen_kV, CTR, PTR, 1.15, MTA)` |
| 2a, 8a, 9a | `i_chain(s_sync(units, 1.50), v_turns(0.95, ...), CTR, 1.15)` |
| 2b, 8b, 9b | `i_chain(s_sync(units, 1.50), v_calc(...), CTR, 1.15)` |
| 2c, 8c, 9c | `i_chain(s_sim(units, Q_sim), V_sim_gen_kV, CTR, 1.15)` |
| 3, 6 | `v_control_limit(...)` |
| 4, 10 | `z_chain(s_async(groups, devices), v_turns(1.0, ...), CTR, PTR, 1.30, MTA)` |
| 5a, 11, 12 | `i_chain(s_async(groups, devices), v_turns(1.0, ...), CTR, 1.30)` |
| 5b | `i_chain(s_async(groups, devices), v_turns(1.0, ...), CTR, 1.00)` gives the capability current; then the comparison of section 4.6 |
| 13a | `uat_13a(...)` |
| 13b | `uat_13b(...)` |
| 14a | `z_chain(s_sync(units, 1.20), 0.85 * V_line_nom, CTR, PTR, 1.15, MTA)` |
| 14b | `z_chain(s_sim(units, Q_sim), V_sim_line_kV, CTR, PTR, 1.15, MTA)` |
| 15a, 16a | `i_chain(s_sync(units, 1.20), 0.85 * V_line_nom, CTR, 1.15)` |
| 15b, 16b | `i_chain(s_sim(units, Q_sim), V_sim_line_kV, CTR, 1.15)` |
| 17 | `z_chain(s_async(groups, devices), 1.0 * V_line_nom, CTR, PTR, 1.30, MTA)` |
| 18, 19 | `i_chain(s_async(groups, devices), 1.0 * V_line_nom, CTR, 1.30)` |
| 7x with 10 | `z_chain(hybrid(S_sync, S_async), V of 7x, CTR, PTR, 1.00, MTA)` |
| 8x with 11, 9x with 12 | `i_chain(hybrid(S_sync, S_async), V of 8x or 9x, CTR, 1.00)` |

## 4. Option-by-option basis

### 4.1 Overview of the 34 options

`spec/table1.json` carries the verbatim Table 1 text for each option. The
table below is the structured reading used by the engine.

| Option | Application (location) | Relay type | Power | Voltage | Chain, margin | T1 page | Example |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1a | Synchronous generating unit | 21 toward Transmission system | S-SYNC(1.50) | V-TURNS(0.95) | Z-CHAIN, 1.15 | 9 | pp. 59-60, Eq. (1)-(8) |
| 1b | same | same | S-SYNC(1.50) | V-CALC | Z-CHAIN, 1.15 | 9 | pp. 61-65, Eq. (9)-(23) |
| 1c | same | same | S-SIM | V-SIM-GEN | Z-CHAIN, 1.15 | 9 | pp. 65-67, Eq. (24)-(28) |
| 2a | Synchronous generating unit | 50, 51, 51V-R | S-SYNC(1.50) | V-TURNS(0.95) | I-CHAIN, 1.15 | 10 | pp. 67-68, Eq. (29)-(35) |
| 2b | same | same | S-SYNC(1.50) | V-CALC | I-CHAIN, 1.15 | 10 | pp. 69-72, Eq. (36)-(49) |
| 2c | same | same | S-SIM | V-SIM-GEN | I-CHAIN, 1.15 | 10 | pp. 73-74, Eq. (50)-(53) |
| 3 | Synchronous generating unit | 51V-C | none | V-TURNS(1.0) | V_setting < 0.75 x V | 10 | pp. 74-75, Eq. (54)-(55) |
| 4 | Asynchronous generating unit | 21 toward Transmission system | S-ASYNC | V-TURNS(1.0) | Z-CHAIN, 1.30 | 11 | pp. 75-77, Eq. (56)-(63) |
| 5a | Asynchronous generating unit | 50, 51, 51V-R | S-ASYNC | V-TURNS(1.0) | I-CHAIN, 1.30 | 11 | pp. 77-79, Eq. (64)-(70) |
| 5b | same | same | S-ASYNC | V-TURNS(1.0) | capability vs lower tolerance, no margin | 11 | pp. 79-80, Eq. (71)-(76); Figure A, p. 22 |
| 6 | Asynchronous generating unit | 51V-C | none | V-TURNS(1.0) | V_setting < 0.75 x V | 11 | pp. 74-75, Eq. (54)-(55) |
| 7a | Generator side of GSU, synchronous | 21 toward Transmission system | S-SYNC(1.50) | V-TURNS(0.95) | Z-CHAIN, 1.15 | 12 | pp. 80-83, Eq. (77)-(88) (with Option 10) |
| 7b | same | same | S-SYNC(1.50) | V-CALC | Z-CHAIN, 1.15 | 12 | pp. 61-65, Eq. (9)-(23) |
| 7c | same | same | S-SIM | V-SIM-GEN | Z-CHAIN, 1.15 | 12 | pp. 65-67, Eq. (24)-(28) |
| 8a | Generator side of GSU, synchronous | 50, 51 | S-SYNC(1.50) | V-TURNS(0.95) | I-CHAIN, 1.15 | 13 | pp. 83-85, Eq. (89)-(95) |
| 8b | same | same | S-SYNC(1.50) | V-CALC | I-CHAIN, 1.15 | 13 | pp. 85-88, Eq. (96)-(109) |
| 8c | same | same | S-SIM | V-SIM-GEN | I-CHAIN, 1.15 | 13 | pp. 91-93, Eq. (122)-(125) |
| 9a | Generator side of GSU, synchronous | 67 toward Transmission system | S-SYNC(1.50) | V-TURNS(0.95) | I-CHAIN, 1.15 | 14 | pp. 83-85, Eq. (89)-(95) |
| 9b | same | same | S-SYNC(1.50) | V-CALC | I-CHAIN, 1.15 | 14 | pp. 85-88, Eq. (96)-(109) |
| 9c | same | same | S-SIM | V-SIM-GEN | I-CHAIN, 1.15 | 14 | pp. 91-93, Eq. (122)-(125) |
| 10 | Generator side of GSU, asynchronous only | 21 toward Transmission system | S-ASYNC | V-TURNS(1.0) | Z-CHAIN, 1.30 | 15 | pp. 93-95, Eq. (126)-(133) |
| 11 | Generator side of GSU, asynchronous only | 50, 51 | S-ASYNC | V-TURNS(1.0) | I-CHAIN, 1.30 | 15 | pp. 95-97, Eq. (134)-(140) |
| 12 | Generator side of GSU, asynchronous only | 67 toward Transmission system | S-ASYNC | V-TURNS(1.0) | I-CHAIN, 1.30 | 15 | pp. 95-97, Eq. (134)-(140) |
| 13a | UAT, high-side terminals | 50, 51 that trip the generator | UAT nameplate MVA | V-UAT | I-CHAIN, 1.50 | 16 | p. 97, Eq. (141)-(143) |
| 13b | same | same | measured current | V-MEAS | 1.50 x measured current | 16 | p. 97 (no numbers) |
| 14a | High side of GSU or remote end, synchronous | 21 toward Transmission system | S-SYNC(1.20) | V-LINE(0.85) | Z-CHAIN, 1.15 | 16 | pp. 98-100, Eq. (144)-(151) |
| 14b | same | same | S-SIM | V-SIM-LINE | Z-CHAIN, 1.15 | 16 | pp. 100-103, Eq. (152)-(156) |
| 15a | High side of GSU or remote end, synchronous | 50 supervisory, 51 | S-SYNC(1.20) | V-LINE(0.85) | I-CHAIN, 1.15 | 17 | pp. 103-106, Eq. (157)-(170) |
| 15b | same | same | S-SIM | V-SIM-LINE | I-CHAIN, 1.15 | 17 | pp. 107-109, Eq. (171)-(174) |
| 16a | High side of GSU or remote end, synchronous | 67 supervisory, 67, toward Transmission system | S-SYNC(1.20) | V-LINE(0.85) | I-CHAIN, 1.15 | 18 | pp. 103-106, Eq. (157)-(170) |
| 16b | same | same | S-SIM | V-SIM-LINE | I-CHAIN, 1.15 | 18 | pp. 107-109, Eq. (171)-(174) |
| 17 | High side of GSU or remote end, asynchronous only | 21 toward Transmission system | S-ASYNC | V-LINE(1.0) | Z-CHAIN, 1.30 | 19 | pp. 109-111, Eq. (175)-(182) |
| 18 | High side of GSU or remote end, asynchronous only | 50 supervisory, 51 | S-ASYNC | V-LINE(1.0) | I-CHAIN, 1.30 | 20 | pp. 111-113, Eq. (183)-(189) |
| 19 | High side of GSU or remote end, asynchronous only | 67 supervisory, 67, toward Transmission system | S-ASYNC | V-LINE(1.0) | I-CHAIN, 1.30 | 21 | pp. 111-113, Eq. (183)-(189) |

In every section below, "generation behind the relay" means the generating
units and reactive devices whose output flows through the relay location
toward the Transmission system (section 6). "Check" gives the result of the
worked example: the value printed in the standard and the value the engine
obtains from the example inputs at full precision.

### 4.2 Options 1a, 1b, 1c: synchronous generating unit, phase distance (21)

Applies when [Std, T1 p. 9]:

- Application: "Synchronous generating unit(s), including Elements utilized
  in the aggregation of dispersed power producing resources".
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".
- Location: at the generating unit, with current and voltage taken on the
  generator side of the GSU transformer (Figure 5, p. 37: 25000/5 CT and
  200/1 PT at the generator) [Guide].
- Direction: toward the Transmission system. "The phase distance relay that
  is directional toward the Transmission system measures impedance derived
  from the quotient of generator terminal voltage divided by generator
  stator current" (p. 33) [Guide].

Guidance: pp. 38-39. The three options are alternatives; the entity uses
any one (Att. 1, p. 6) [Std].

#### Option 1a

Inputs: `sync_gross_mw_reported`, `sync_nameplate_mva`, `sync_rated_pf`,
`gsu_high_side_nominal_kv`, `gsu_turns_ratio_in_service`, `ct_ratio`,
`pt_ratio`, `relay_mta_deg`, the element characteristic, reach setting and
direction.

Steps:

```
1. S = S-SYNC(qf = 1.50)                          Eq. (1), (2), (4)
2. V = 0.95 x V_nom x GSU_ratio                   Eq. (3)
3. Z-CHAIN(S, V, CTR, PTR, m = 1.15, theta_MTA)   Eq. (5)-(8)
```

```
Z_max = (0.95 x V_nom x GSU_ratio)^2 x CTR
        / ( PTR x 1.15 x abs(P_sync + j 1.50 MW_np) x cos(theta_MTA - atan2(1.50 MW_np, P_sync)) )
```

Limit: reach at the MTA less than `Z_max` (secondary ohm).

Check (pp. 59-60): P = 700.0 MW, MW_np = 767.55 MW, Q = 1151.325 Mvar,
V = 20.8095 kV, abs(S) = 1347.423 MVA at 58.7006 deg, Z_pri = 0.321381 ohm,
Z_sec = 8.034526 ohm, Z_sec_limit = 6.986545 ohm, Z_max = 7.793211 ohm.
Printed: `Z_max < 7.793 ohm` at 85.0 deg.

#### Option 1b

Inputs: as Option 1a plus `gsu_nameplate_mva` and
`gsu_nameplate_impedance_percent`.

Steps:

```
1. S = S-SYNC(qf = 1.50)                          Eq. (9), (10), (19)
2. V_low = V-CALC(P_sync, Q_sync, X_GSU%, MVA_GSU, V_high = 0.85)     Eq. (11)-(17), section 3.5
3. V = V_low x V_nom x GSU_ratio                  Eq. (18)
4. Z-CHAIN(S, V, CTR, PTR, m = 1.15, theta_MTA)   Eq. (20)-(23)
```

The voltage calculation uses P and Q without the 115%; the 115% is applied
in step 4 only (Eq. (11), (12) and (22)) [Guide].

Check (pp. 61-65): V_low = 0.9996104 per unit after the two passes shown,
V = 21.896229 kV, Z_max = 8.628411 ohm. Converged: V_low = 0.9996149,
Z_max = 8.628487 ohm. Printed: `Z_max < 8.633 ohm` at 85.0 deg.

#### Option 1c

Inputs: `sync_gross_mw_reported`, `simulated_max_mvar_generator_side`,
`simulated_generator_bus_kv`, `simulation_report_reference`, `ct_ratio`,
`pt_ratio`, `relay_mta_deg`, the element characteristic, reach setting and
direction.

Steps:

```
1. S = P_sync + j Q_sim                           Eq. (24)
2. V = simulated generator bus voltage, kV, coincident with Q_sim
3. Z-CHAIN(S, V, CTR, PTR, m = 1.15, theta_MTA)   Eq. (25)-(28)
```

"Once these values are determined, the remainder of the calculation is the
same as Options 1a and 1b" (p. 65) [Guide]. Neither the GSU turns ratio nor
the GSU impedance is used by the engine; they are inside the simulation.

Check (pp. 65-67): Q_sim = 827.4 Mvar, V = 0.989 x 22 kV = 21.758 kV,
abs(S) = 1083.79 MVA at 49.77 deg, Z_max = 11.625430 ohm. Printed:
`Z_max < 11.63 ohm` at 85.0 deg.

### 4.3 Options 2a, 2b, 2c: synchronous generating unit, phase overcurrent (50, 51, 51V-R)

Applies when [Std, T1 p. 10]:

- Application: as Options 1a-1c.
- Relay type: "Phase overcurrent relay (e.g., 50, 51, or 51V-R –
  voltage-restrained)". Trip-unit elements of low-voltage protective devices
  with adjustable settings (long-time, short-time, instantaneous) are relays
  for the standard (footnote 1, p. 1; Att. 1, p. 8) [Std].
- Location: at the generating unit, current taken on the generator side of
  the GSU (Figure 5, p. 37) [Guide].
- Direction: Table 1 gives no direction for these elements; a
  non-directional overcurrent element responds to generator output and is
  in scope.

Guidance: pp. 39-40.

#### Option 2a

Inputs: `sync_gross_mw_reported`, `sync_nameplate_mva`, `sync_rated_pf`,
`gsu_high_side_nominal_kv`, `gsu_turns_ratio_in_service`, `ct_ratio`,
`overcurrent_pickup_setting`; for a 51V-R also
`voltage_restraint_characteristic` and `pt_ratio`.

```
1. S = S-SYNC(qf = 1.50)                          Eq. (29), (30), (32)
2. V = 0.95 x V_nom x GSU_ratio                   Eq. (31)
3. I-CHAIN(S, V, CTR, m = 1.15)                   Eq. (33)-(35)
```

```
I_limit = 1.15 x abs(P_sync + j 1.50 MW_np) x 1000 / ( sqrt(3) x 0.95 x V_nom x GSU_ratio x CTR )
```

Limit: pickup greater than `I_limit` (secondary A).

Check (pp. 67-68): I_pri = 37383.61 A, I_sec = 7.476722 A,
I_limit = 8.598231 A. Printed: `I_sec limit > 8.598 A`.

#### Option 2b

Inputs: as Option 2a plus `gsu_nameplate_mva` and
`gsu_nameplate_impedance_percent`.

```
1. S = S-SYNC(qf = 1.50)                          Eq. (36), (37), (46)
2. V_low = V-CALC(P_sync, Q_sync, X_GSU%, MVA_GSU, V_high = 0.85)     Eq. (38)-(44)
3. V = V_low x V_nom x GSU_ratio                  Eq. (45)
4. I-CHAIN(S, V, CTR, m = 1.15)                   Eq. (47)-(49)
```

Check (pp. 69-72): I_limit = 8.171502 A with the two passes shown,
8.171466 A converged. Printed: `I_sec limit > 8.178 A`.

#### Option 2c

Inputs: `sync_gross_mw_reported`, `simulated_max_mvar_generator_side`,
`simulated_generator_bus_kv`, `simulation_report_reference`, `ct_ratio`,
`overcurrent_pickup_setting`; for a 51V-R also the restraint data.

```
1. S = P_sync + j Q_sim                           Eq. (50)
2. V = simulated generator bus voltage, kV, coincident with Q_sim
3. I-CHAIN(S, V, CTR, m = 1.15)                   Eq. (51)-(53)
```

Check (pp. 73-74): I_pri = 28758.33 A, I_limit = 6.614416 A. Printed:
`I_sec limit > 6.622 A`.

#### Voltage-restrained elements (51V-R) under Options 2a-2c and 5a-5b

What the standard says:

1. Table 1 lists the 51V-R in the same row as the 50 and the 51 and gives
   one criterion for all three: the element "shall be set greater than 115%
   of the calculated current" (Options 2a-2c, T1 p. 10) or 130% (Option 5a,
   T1 p. 11) [Std].
2. The calculated current is the current at the bus voltage of the option.
   The examples are headed "phase overcurrent (e.g., 50, 51, or 51V-R)
   relay" and print one limit for all three relay types (pp. 67-74, 77-79)
   [Guide].
3. The relay-type discussion says only that these relays "change their
   sensitivity as a function of voltage" (p. 35) [Guide]. The standard gives
   no restraint characteristic, no formula for the pickup at reduced
   voltage, and no statement of the voltage at which the pickup of a 51V-R
   is to be compared with the limit.

How the restraint voltage affects the comparison. The pickup of a
voltage-restrained element at restraint voltage `V_r` is the pickup setting
(defined at full restraint voltage) multiplied by the relay's restraint
characteristic `k(V_r)`, with `k <= 1`:

```
I_pickup_effective(V) = I_pickup_setting x k( V x 1000 / PTR / V_full_restraint_sec )
```

`k()` and `V_full_restraint_sec` are relay data (manufacturer
characteristic and relay settings), not data of the standard. A common
characteristic is linear: `k(v) = min(1, max(k_min, v))` with `k_min` near
0.25; the engine uses what is entered for the relay.

Two readings of the criterion are possible because of point 3:

```
Reading A (at the option's bus voltage):   I_pickup_setting x k(V_option) > I_limit
Reading B (at full restraint voltage):     I_pickup_setting > I_limit
```

Reading A is the more demanding whenever `k(V_option) < 1`. In the Option 2a
example the bus voltage is 20.81 kV, 0.9459 per unit of the 22 kV rated
voltage; with a linear characteristic referred to rated voltage, reading A
requires a setting above 8.598 / 0.9459 = 9.090 A where reading B requires
8.598 A. The engine evaluates reading A by default and offers reading B as
a study setting; the report states which was used. The choice is recorded as
an open question (section 13, item 1).

### 4.4 Option 3: synchronous generating unit, voltage-controlled overcurrent (51V-C)

Applies when [Std, T1 p. 10]:

- Application: as Options 1a-1c.
- Relay type: "Phase time overcurrent relay (e.g., 51V-C) – voltage
  controlled (Enabled to operate as a function of voltage)".
- Location: at the generating unit; the control voltage is the generator
  bus voltage.
- Direction: not relevant.

Inputs: `gsu_high_side_nominal_kv`, `gsu_turns_ratio_in_service`,
`pt_ratio`, `voltage_control_setting`.

```
1. V = 1.0 x V_nom x GSU_ratio                    Eq. (54)
2. V_limit = 0.75 x V                             Eq. (55)
   The voltage control setting shall be set less than V_limit.
```

- The limit is a line-to-line primary voltage (Eq. (55): `V_setting <
  16.429 kV`) [Guide]. For a setting entered in relay volts the limit is
  `0.75 x V x 1000 / PTR` line-to-line, and that value divided by sqrt(3)
  for a line-to-neutral setting [Derived]. The example does not show this
  conversion (section 13, item 11).
- No power, current, CT ratio or current pickup enters. "Relays enabled as a
  function of voltage are indifferent as to the current setting, and this
  option simply requires that the relays not respond for the depressed
  voltage" (p. 40) [Guide].

Check (pp. 74-75): V = 21.904762 kV, V_limit = 16.428571 kV. Printed:
`V_setting < 16.429 kV`. In relay volts with the 200/1 PT: 82.14 V
line-to-line.

### 4.5 Option 4: asynchronous generating unit, phase distance (21)

Applies when [Std, T1 p. 11]:

- Application: "Asynchronous generating unit(s) (including inverter-based
  installations), including Elements utilized in the aggregation of
  dispersed power producing resources".
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".
- Location: at the asynchronous unit or on a collector Element, on the
  generator side of the GSU (Figure 6, p. 38) [Guide].
- Direction: toward the Transmission system.

Inputs: `async_unit_nameplate_mva`, `async_unit_count`, `async_rated_pf`,
`reactive_device_mvar`, `gsu_high_side_nominal_kv`,
`gsu_turns_ratio_in_service`, `ct_ratio`, `pt_ratio`, `relay_mta_deg`, the
element characteristic, reach setting and direction.

```
1. S = S-ASYNC (generation and reactive devices behind the relay)     Eq. (56), (57), (59)
2. V = 1.0 x V_nom x GSU_ratio                                        Eq. (58)
3. Z-CHAIN(S, V, CTR, PTR, m = 1.30, theta_MTA)                       Eq. (60)-(63)
```

"Asynchronous generators do not produce as much Reactive Power as
synchronous generators; the voltage drop due to Reactive Power flow through
the GSU transformer is not as significant. Therefore, the generator bus
voltage can be conservatively estimated by reflecting the high-side nominal
voltage to the generator-side based on the GSU transformer's turns ratio"
(p. 41) [Guide].

Check (pp. 75-77): the example evaluates a relay at one 40 MVA unit with no
reactive device: P = 34.0 MW, Q = 21.07 Mvar, S = 40.0 MVA at 31.79 deg,
V = 21.905 kV, CTR = 5000/5, PTR = 200/1, Z_max = 77.040318 ohm. Printed:
`Z_max < 77.0 ohm` at 85.0 deg.

### 4.6 Options 5a, 5b: asynchronous generating unit, phase overcurrent (50, 51, 51V-R)

Applies when [Std, T1 p. 11]:

- Application: as Option 4.
- Relay type: "Phase overcurrent relay (e.g., 50, 51, or 51V-R –
  voltage-restrained)", including adjustable low-voltage trip units
  (footnote 1, p. 1; Att. 1, p. 8).
- Location: at the asynchronous units and on collector feeders, including
  feeder step-up transformer overcurrent relays (pp. 31-32; Figure 6,
  p. 38) [Guide].
- Direction: none stated in Table 1; non-directional elements are in scope.

Guidance: pp. 41-42.

#### Option 5a

Inputs: `async_unit_nameplate_mva`, `async_unit_count`, `async_rated_pf`,
`reactive_device_mvar`, `gsu_high_side_nominal_kv`,
`gsu_turns_ratio_in_service`, `ct_ratio`, `overcurrent_pickup_setting`; for
a 51V-R also the restraint data (section 4.3).

```
1. S = S-ASYNC                                    Eq. (64), (65), (67)
2. V = 1.0 x V_nom x GSU_ratio                    Eq. (66)
3. I-CHAIN(S, V, CTR, m = 1.30)                   Eq. (68)-(70)
```

```
I_limit = 1.30 x abs(S_async) x 1000 / ( sqrt(3) x V_nom x GSU_ratio x CTR )
```

Check (pp. 77-79): three 40 MVA units at 0.85 plus 15 Mvar and 5 Mvar of
static compensation: S = 102.0 + j83.214 = 131.638 MVA at 39.21 deg,
I_pri = 3469.62 A, CTR = 5000/5, I_limit = 4.510507 A. Printed:
`I_sec limit > 4.52 A`.

#### Option 5b

Table 1: "The lower tolerance of the overcurrent element tripping
characteristic shall not infringe upon the resource capability (including
the Mvar output of the resource and any static or dynamic reactive power
devices) See Figure A." [Std, T1 p. 11]. There is no percentage margin.

Guidance (p. 42): "the overcurrent element shall be set to exceed the
maximum capability of the asynchronous resource and applicable equipment
(e.g., windings, power electronics, cables, or bus). This is determined by
summing the total current capability of the generation equipment behind the
overcurrent element and any static or dynamic Reactive Power devices that
contribute to the power flow through the overcurrent element. ... The upper
hashed area of Figure A represents Exclusion 7." [Guide].

Figure A (p. 22) is a time-current plot (time in seconds on a logarithmic
axis from .01 to above 1000, current on the horizontal axis). It shows an
"Asynchronous Resource Capability" area at the low-current side, the
protective element curve with a band labelled "Protective Element Pick
Tolerance" in the current direction and a band labelled "Protective Element
Time Tolerance" in the time direction, a "Protective Element Non Operate
Area" between the capability and the curve, a "Protective Element Operate
Area" beyond the curve, and a hatched "Overload Area Exclusion 7" above a
dashed line at 900 s. "This figure is for demonstration of Option 5b and
does not mandate a specific type of protective curve or device
manufacturer." [Std].

Inputs: as Option 5a plus `overcurrent_time_characteristic`,
`pickup_tolerance`, `time_tolerance`, `resource_current_capability_curve`.

Steps:

```
1. S = S-ASYNC                                    Eq. (71), (72), (74)
2. V = 1.0 x V_nom x GSU_ratio                    Eq. (73)
3. I_cap_pri = abs(S) x 1000 / (sqrt(3) x V)      Eq. (75)   no margin
4. I_cap_sec = I_cap_pri / CTR                    Eq. (76)
5. Resource capability I_cap(t): the current the resource and reactive devices can deliver
   for a duration t. With no time-dependent data, I_cap(t) = I_cap_sec for all t.
6. Lower tolerance of the element:
      pickup:  I_pickup_low = I_pickup_setting x (1 - e_I)
      time:    t_low(I) = t_nominal(I / (1 - e_I)) x (1 - e_t)   (or minus an absolute time tolerance)
   e_I and e_t are the manufacturer's pickup and timing tolerances.
7. Pass if and only if the lower-tolerance characteristic lies entirely outside the
   capability: for every current I at which the lower-tolerance characteristic operates
   in time t_low(I), I > I_cap(t_low(I)).
```

- Steps 1 to 4 are the worked example (pp. 79-80), which ends at the
  capability current and prints no limit [Guide].
- Steps 5 to 7 are a formal statement of Figure A [Derived]. The standard
  does not define the tolerance model, the shape of the capability or the
  test procedure; see section 13, item 12.
- Special case used when the capability is a single current: the test
  reduces to `I_pickup_setting x (1 - e_I) > I_cap_sec`, because an element
  whose lower-tolerance pickup is above the capability current cannot
  operate for it at any time [Derived].
- A voltage-restrained element is evaluated with the pickup of section 4.3.

Check (pp. 79-80): I_cap_pri = 3469.62 A, I_cap_sec = 3.469621 A. Printed:
`I_sec = 3.473 A` at -39.2 deg, followed by the Table 1 sentence.

### 4.7 Option 6: asynchronous generating unit, voltage-controlled overcurrent (51V-C)

Applies when [Std, T1 p. 11]: application as Option 4; relay type "Phase
time overcurrent relay (e.g., 51V-C) – voltage controlled (Enabled to
operate as a function of voltage)".

Inputs, steps, limit and conversion to relay volts are identical to
Option 3 (section 4.4): `V = 1.0 x V_nom x GSU_ratio`, `V_limit = 0.75 x V`,
setting less than `V_limit`. Guidance: p. 42. The example is common to both
options ("Example Calculations: Options 3 and 6", pp. 74-75).

### 4.8 Options 7a, 7b, 7c: generator side of the GSU, synchronous, phase distance (21)

Applies when [Std, T1 p. 12]:

- Application: "Relays installed on generator-side of the Generator step-up
  transformer(s) connected to synchronous generators". Footnote 6: "If the
  relay is installed on the high-side of the GSU transformer, use
  Option 14."
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".
- Location: current and voltage on the low-voltage side of the GSU
  (Figure 5, p. 37).
- Direction: toward the Transmission system.

Guidance: pp. 42-43.

The arithmetic is that of Options 1a, 1b and 1c with the aggregate of all
synchronous generation behind the relay:

```
Option 7a:  S = S-SYNC(1.50);  V = 0.95 x V_nom x GSU_ratio;                 Z-CHAIN, m = 1.15
Option 7b:  S = S-SYNC(1.50);  V = V-CALC x V_nom x GSU_ratio (section 3.5); Z-CHAIN, m = 1.15
Option 7c:  S = P_sync + j Q_sim;  V = simulated generator bus kV;           Z-CHAIN, m = 1.15
```

- Table 1 words: Real Power "100% of the aggregate generation gross MW
  reported to the Transmission Planner"; Reactive Power "150% of the
  aggregate generation MW value, derived from the generator nameplate MVA
  rating at rated power factor" (7a, 7b) or "100% of the aggregate
  generation maximum gross Mvar output during field-forcing as determined
  by simulation" (7c) [Std].
- Inputs per option are those of Options 1a, 1b and 1c, taken for every
  synchronous unit behind the relay.
- The standard works Options 7b and 7c together with 1b and 1c ("Options 1b
  and 7b", pp. 61-65; "Options 1c and 7c", pp. 65-67). Option 7a is worked
  only in combination with Option 10 (pp. 80-83; section 5).

Check: Option 7b as Option 1b (8.628411 ohm; printed 8.633 ohm); Option 7c
as Option 1c (11.625430 ohm; printed 11.63 ohm); Option 7a alone with the
example inputs equals Option 1a (7.793211 ohm).

### 4.9 Options 8a, 8b, 8c: generator side of the GSU, synchronous, phase overcurrent (50, 51)

Applies when [Std, T1 p. 13]:

- Application: as Options 7a-7c. Footnote 7: "If the relay is installed on
  the high-side of the GSU transformer use, Option 15."
- Relay type: "Phase overcurrent relay (e.g., 50 or 51)". The row does not
  list the 51V-R.
- Location: current on the low-voltage side of the GSU (Figure 5, p. 37).
- Direction: none stated; non-directional elements are in scope.

Guidance: pp. 43-44.

```
Option 8a:  S = S-SYNC(1.50);  V = 0.95 x V_nom x GSU_ratio;                 I-CHAIN, m = 1.15     Eq. (89)-(95)
Option 8b:  S = S-SYNC(1.50);  V = V-CALC x V_nom x GSU_ratio (section 3.5); I-CHAIN, m = 1.15     Eq. (96)-(109)
Option 8c:  S = P_sync + j Q_sim;  V = simulated generator bus kV;           I-CHAIN, m = 1.15     Eq. (122)-(125)
```

Inputs per option are those of Options 2a, 2b and 2c for every synchronous
unit behind the relay.

Check: 8a 8.598231 A (printed `> 8.598 A`, pp. 83-85); 8b 8.171502 A with
two passes (printed `> 8.178 A`, pp. 85-88); 8c 6.614416 A (printed
`> 6.622 A`, pp. 91-93).

### 4.10 Options 9a, 9b, 9c: generator side of the GSU, synchronous, phase directional overcurrent (67)

Applies when [Std, T1 p. 14]:

- Application: as Options 7a-7c. Footnote 8: "If the relay is installed on
  the high-side of the GSU transformer use, Option 16."
- Relay type: "Phase directional overcurrent relay (e.g., 67) – directional
  toward the Transmission system".
- Direction: toward the Transmission system only. A 67 directional toward
  the generator has no row in Table 1.

Guidance: pp. 44-45. "The basis for setting directional and non-directional
overcurrent relays is similar" (p. 35) [Guide].

The arithmetic and the inputs are identical to Options 8a, 8b and 8c
respectively, plus the element direction; the standard works them together
("Options 8a and 9a", "Options 8b and 9b", "Options 8c and 9c"). The checks
are those of section 4.9.

### 4.11 Option 10: generator side of the GSU, asynchronous only, phase distance (21)

Applies when [Std, T1 p. 15]:

- Application: "Relays installed on generator-side of the Generator step-up
  transformer(s) connected to asynchronous generators only (including
  inverter-based installations)".
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system". Footnote 9: "If the relay is installed on the
  high-side of the GSU transformer, use Option 17."
- Location: low-voltage side of the GSU (Figure 6, p. 38).
- Direction: toward the Transmission system.

Guidance: pp. 45-46.

```
1. S = S-ASYNC (all asynchronous generation and reactive devices behind the relay)   Eq. (126), (127), (129)
2. V = 1.0 x V_nom x GSU_ratio                                                       Eq. (128)
3. Z-CHAIN(S, V, CTR, PTR, m = 1.30, theta_MTA)                                      Eq. (130)-(133)
```

Inputs: as Option 4.

Check (pp. 93-95): S = 131.638 MVA at 39.21 deg, V = 21.905 kV,
CTR = 5000/5, PTR = 200/1, Z_max = 20.105821 ohm. Printed:
`Z_max < 20.11 ohm` at 85.0 deg.

### 4.12 Option 11: generator side of the GSU, asynchronous only, phase overcurrent (50, 51)

Applies when [Std, T1 p. 15]: application as Option 10; relay type "Phase
overcurrent relay (e.g., 50 or 51)"; footnote 10: "If the relay is installed
on the high-side of the GSU transformer, use Option 18." The bus voltage
cell ends with "for overcurrent relays installed on the low-side".

Guidance: pp. 46-47.

```
1. S = S-ASYNC                                    Eq. (134), (135), (137)
2. V = 1.0 x V_nom x GSU_ratio                    Eq. (136)
3. I-CHAIN(S, V, CTR, m = 1.30)                   Eq. (138)-(140)
```

Inputs: as Option 5a (without restraint data; the row does not list the
51V-R).

Check (pp. 95-97): I_limit = 4.510507 A. Printed: `> 4.515 A` at
-39.2 deg.

### 4.13 Option 12: generator side of the GSU, asynchronous only, phase directional overcurrent (67)

Applies when [Std, T1 p. 15]: application as Option 10; relay type "Phase
directional overcurrent relay (e.g., 67) – directional toward the
Transmission system"; footnote 11: "If the relay is installed on the
high-side of the GSU transformer, use Option 19."

Guidance: pp. 47-48. Arithmetic, inputs and check are identical to Option 11
plus the element direction ("Example Calculations: Options 11 and 12",
pp. 95-97).

### 4.14 Options 13a, 13b: unit auxiliary transformer, phase overcurrent (50, 51)

Applies when [Std, T1 p. 16]:

- Application: "Unit auxiliary transformer(s) (UAT)". Applicability 4.2.3
  (p. 1): UATs "that supply overall auxiliary power necessary to keep
  generating unit(s) online".
- Relay type: "Phase overcurrent relay (e.g., 50 or 51) applied at the
  high-side terminals of the UAT, for which operation of the relay will
  cause the associated generator to trip".
- Location: high-side terminals of the UAT only. "The transformer high-side
  winding may be directly connected to the transmission grid or at the
  generator isolated phase bus (IPB) or iso-phase bus" (p. 48). Relays on
  the low side of the UAT "are not addressed in this standard" (p. 48)
  [Guide].
- Trip condition: the relay removes the transformer from service "resulting
  in an immediate (e.g., via lockout or auxiliary tripping relay operation)
  or consequential trip of the associated generator" (p. 48) [Guide]. If
  operation of the relay does not cause the generator to trip, Options 13a
  and 13b do not apply.
- Direction: none stated.

Guidance: pp. 48-50. The margin is 150% because the "performance of the UAT
loads during stressed system conditions (i.e., depressed voltages) is very
difficult to determine" (p. 50) [Guide].

#### Option 13a

Inputs: `uat_max_nameplate_mva`, `uat_winding_nominal_kv`,
`relay_trips_generator`, `ct_ratio`, `overcurrent_pickup_setting`.

```
1. I_pri   = MVA_UAT x 1000 / (sqrt(3) x 1.0 x V_UAT_winding_nom)     Eq. (141)
2. I_sec   = I_pri / CTR_UAT                                           Eq. (142)
3. I_limit = 1.50 x I_sec                                              Eq. (143)
   The pickup shall be set greater than I_limit.
```

- `MVA_UAT` is "the unit auxiliary transformer maximum nameplate MVA rating"
  [Std]; "Option 13a for the UAT assumes the maximum nameplate rating of the
  winding is utilized" (p. 97) [Guide].
- `V_UAT_winding_nom` is "1.0 per unit of the winding nominal voltage of the
  unit auxiliary transformer" [Std], taken for the winding at which the
  relay is applied (the high-side winding).
- "Even if the UAT is equipped with an automatic tap changer, the tap
  changer may not respond quickly enough for the conditions anticipated
  within this standard, and thus shall not be used to reduce this margin"
  (p. 50) [Guide].

Check (p. 97): 60 MVA, 13.8 kV, CTR = 5000/5: I_pri = 2510.22 A,
I_sec = 2.510219 A, I_limit = 3.765328 A. Printed: `I_sec limit > 3.77 A`.

#### Option 13b

Inputs: `uat_measured_current_a`, `uat_measurement_record` (date, generator
gross MW and UAT bus voltage at the time of measurement),
`sync_gross_mw_reported`, `relay_trips_generator`, `ct_ratio`,
`overcurrent_pickup_setting`.

```
1. I_meas  = UAT current measured, in primary A at the relay location, with the generator
             at its maximum gross MW capability reported to the Transmission Planner
2. I_sec   = I_meas / CTR_UAT
3. I_limit = 1.50 x I_sec
   The pickup shall be set greater than I_limit.
```

- Table 1: "set greater than 150% of the unit auxiliary transformer
  measured current at the generator maximum gross MW capability reported to
  the Transmission Planner"; bus voltage "Unit auxiliary transformer bus
  voltage corresponding to the measured current" [Std]. The bus voltage is
  whatever it was when the current was measured; it is recorded as evidence
  and does not enter the arithmetic.
- The example gives no numbers: "Option 13b uses the measured current while
  operating at the maximum gross MW capability reported to the Transmission
  Planner" (p. 97) [Guide]. The steps above are the 13a steps with the
  measured current in place of Eq. (141) [Derived].
- "This allows for a reduced setting compared to Option 13a" (p. 50)
  [Guide].
- The standard gives no rule for scaling a current measured at a lower
  generator output or at a different voltage; see section 13, item 14.

### 4.15 Options 14a, 14b: high side of the GSU or remote end of the line, synchronous, phase distance (21)

Applies when [Std, T1 p. 16]:

- Application: "Relays installed on the high-side of the GSU transformer,
  including relays installed on the remote end of line, for Elements that
  connect the GSU transformer(s) to the Transmission system that are used
  exclusively to export energy directly from a BES generating unit or
  generating plant (except that Elements may also supply generating plant
  loads) – connected to synchronous generators". Footnote 12: "If the relay
  is installed on the generator-side of the GSU transformer, use Option 7."
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".
- Location: current and voltage on the high-voltage side of the GSU
  (Figure 5, p. 37: 2000/5 CT, 2000/1 PT), or at the remote end of the line
  (section 4.21).
- Direction: toward the Transmission system (section 9.3).

Guidance: pp. 50-51.

#### Option 14a

Inputs: `sync_gross_mw_reported`, `sync_nameplate_mva`, `sync_rated_pf`,
`line_nominal_kv`, `ct_ratio`, `pt_ratio`, `relay_mta_deg`, the element
characteristic, reach setting and direction.

```
1. S = S-SYNC(qf = 1.20)                          Eq. (144), (145), (147)
2. V = 0.85 x V_line_nom                          Eq. (146)
3. Z-CHAIN(S, V, CTR, PTR, m = 1.15, theta_MTA)   Eq. (148)-(151)
```

```
Z_max = (0.85 x V_line_nom)^2 x CTR
        / ( PTR x 1.15 x abs(P_sync + j 1.20 MW_np) x cos(theta_MTA - atan2(1.20 MW_np, P_sync)) )
```

No GSU turns ratio, tap or impedance is used: "Consideration of the voltage
drop across the GSU transformer is not necessary" (p. 51) [Guide].

Check (pp. 98-100): Q = 921.06 Mvar, abs(S) = 1156.871 MVA at 52.765 deg,
V = 293.25 kV, CTR = 2000/5, PTR = 2000/1, Z_pri = 74.335 ohm,
Z_max = 15.283363 ohm. Printed: `Z_max < 15.283 ohm` at 85.0 deg.

#### Option 14b

Inputs: `sync_gross_mw_reported`, `simulated_max_mvar_at_relay_location`,
`simulated_line_kv_at_relay_location`, `simulation_report_reference`,
`ct_ratio`, `pt_ratio`, `relay_mta_deg`, the element characteristic, reach
setting and direction.

```
1. S = P_sync + j Q_sim                           Eq. (152)
2. V = simulated line voltage at the relay location, kV, coincident with Q_sim
3. Z-CHAIN(S, V, CTR, PTR, m = 1.15, theta_MTA)   Eq. (153)-(156)
```

- Table 1: "Simulated line voltage at the relay location coincident with
  the highest Reactive Power output achieved during field-forcing in
  response to a 0.85 per unit of the line nominal voltage at the remote end
  of the line prior to field-forcing" [Std]. The 0.85 per unit is a
  precondition of the simulation at the remote end of the line; it is not
  the voltage used in the calculation.
- "This is achieved by modeling a shunt at the remote end (i.e., at the
  Transmission system) of the line during simulation. The maximum Reactive
  Power flow and coincident voltage for both the high-side of the GSU
  transformer and remote end of the line are determined by simulation"
  (p. 100) [Guide]. `Q_sim` and `V` are the values at the location of the
  relay being evaluated.

Check (pp. 100-103): Q_sim = 440.7 Mvar, V = 1.02 x 345 kV = 351.9 kV,
abs(S) = 827.17 MVA at 32.19 deg, Z_max = 43.069802 ohm. Printed:
`Z_max < 43.0 ohm` at 85.0 deg.

### 4.16 Options 15a, 15b: high side of the GSU or remote end of the line, synchronous, phase overcurrent

Applies when [Std, T1 p. 17]:

- Application: as Options 14a-14b ("... including relays installed at the
  remote end of the line ..."). Footnote 13: "If the relay is installed on
  the generator-side of the GSU transformer, use Option 8."
- Relay type: "Phase instantaneous overcurrent supervisory element (e.g.,
  50) – associated with current-based, communication-assisted schemes where
  the scheme is capable of tripping for loss of communications and/or phase
  time overcurrent relay (e.g., 51)".
- The supervisory elements are "phase overcurrent supervisory elements
  (i.e., phase fault detectors) associated with current-based,
  communication-assisted schemes (i.e., pilot wire, phase comparison, and
  line current differential) where the scheme is capable of tripping for
  loss of communications" (p. 25) [Guide]. A supervisory element of a scheme
  that cannot trip on loss of communications is not named by the row.
- Direction: non-directional elements are in scope (pp. 25, 27).

Guidance: pp. 52-53.

```
Option 15a:  S = S-SYNC(1.20);  V = 0.85 x V_line_nom;                              I-CHAIN, m = 1.15    Eq. (157)-(163)
Option 15b:  S = P_sync + j Q_sim;  V = simulated line kV at the relay location;    I-CHAIN, m = 1.15    Eq. (171)-(174)
```

```
Option 15a:  I_limit = 1.15 x abs(P_sync + j 1.20 MW_np) x 1000 / ( sqrt(3) x 0.85 x V_line_nom x CTR )
```

Inputs: 15a as Option 14a without PT ratio and MTA, with
`overcurrent_pickup_setting` and, for a supervisory element,
`scheme_trips_on_loss_of_communications`; 15b likewise with the simulated
values of Option 14b.

Check: 15a (pp. 103-105) I_pri = 2277.65 A, CTR = 2000/5,
I_limit = 6.548236 A; printed `I_sec limit > 6.56 A` at -52.8 deg. 15b
(pp. 107-109) I_pri = 1357.12 A, I_limit = 3.901708 A; printed
`I_sec limit > 3.90 A` at -32.2 deg.

### 4.17 Options 16a, 16b: high side of the GSU or remote end of the line, synchronous, phase directional overcurrent (67)

Applies when [Std, T1 p. 18]:

- Application: as Options 15a-15b. Footnote 14: "If the relay is installed
  on the generator-side of the GSU transformer, use Option 9."
- Relay type: "Phase directional instantaneous overcurrent supervisory
  element (e.g., 67) – associated with current-based, communication-assisted
  schemes where the scheme is capable of tripping for loss of communications
  directional toward the Transmission system and/or phase directional time
  overcurrent relay (e.g., 67) – directional toward the Transmission
  system".
- Direction: toward the Transmission system only.

Guidance: pp. 53-54. Arithmetic, inputs and checks are identical to Options
15a and 15b respectively, plus the element direction ("Example
Calculations: Options 15a and 16a", pp. 103-106; "Options 15b and 16b",
pp. 107-109).

### 4.18 Option 17: high side of the GSU or remote end of the line, asynchronous only, phase distance (21)

Applies when [Std, T1 p. 19]:

- Application: "Relays installed on the high-side of the GSU transformer,
  including relays installed on the remote end of line, for Elements that
  connect the GSU transformer(s) to the Transmission system that are used
  exclusively to export energy directly from a BES generating unit or
  generating plant (except that Elements may also supply generating plant
  loads) –connected to asynchronous generators only (including
  inverter-based installations)". Footnote 15: "If the relay is installed
  on the generator-side of the GSU transformer, use Option 10."
- Relay type: "Phase distance relay (e.g., 21) – directional toward the
  Transmission system".
- Direction: toward the Transmission system.

Guidance: p. 54.

```
1. S = S-ASYNC (all asynchronous generation and reactive devices behind the relay)   Eq. (175), (176), (178)
2. V = 1.0 x V_line_nom                                                              Eq. (177)
3. Z-CHAIN(S, V, CTR, PTR, m = 1.30, theta_MTA)                                      Eq. (179)-(182)
```

Inputs: `async_unit_nameplate_mva`, `async_unit_count`, `async_rated_pf`,
`reactive_device_mvar`, `line_nominal_kv`, `ct_ratio`, `pt_ratio`,
`relay_mta_deg`, the element characteristic, reach setting and direction.

Check (pp. 109-111): S = 131.638 MVA at 39.21 deg, V = 345 kV,
CTR = 300/5, PTR = 2000/1, Z_pri = 904.18 ohm, Z_max = 29.925002 ohm.
Printed: `Z_max < 29.941 ohm` at 85.0 deg.

### 4.19 Option 18: high side of the GSU or remote end of the line, asynchronous only, phase overcurrent

Applies when [Std, T1 p. 20]: application as Option 17 (footnote 16: "If
the relay is installed on the generator-side of the GSU transformer, use
Option 11."); relay type "Phase instantaneous overcurrent supervisory
element (e.g., 50) – associated with current-based, communication-assisted
schemes where the scheme is capable of tripping for loss of communications
and/or Phase time overcurrent relay (e.g., 51)".

Guidance: p. 55.

```
1. S = S-ASYNC                                    Eq. (183), (184), (186)
2. V = 1.0 x V_line_nom                           Eq. (185)
3. I-CHAIN(S, V, CTR, m = 1.30)                   Eq. (187)-(189)
```

```
I_limit = 1.30 x abs(S_async) x 1000 / ( sqrt(3) x V_line_nom x CTR )
```

Inputs: as Option 17 without PT ratio and MTA, with
`overcurrent_pickup_setting` and, for a supervisory element,
`scheme_trips_on_loss_of_communications`.

Check (pp. 111-113): I_pri = 220.293 A, CTR = 300/5,
I_limit = 4.773024 A. Printed: `I_sec limit > 4.778 A` at -39.2 deg.

### 4.20 Option 19: high side of the GSU or remote end of the line, asynchronous only, phase directional overcurrent (67)

Applies when [Std, T1 p. 21]: application as Option 17 (footnote 17: "If
the relay is installed on the generator-side of the GSU transformer, use
Option 12."); relay type "Phase directional instantaneous overcurrent
supervisory element (e.g., 67) – associated with current-based,
communication-assisted schemes where the scheme is capable of tripping for
loss of communications directional toward the Transmission system and/or
Phase directional time overcurrent relay (e.g., 67)".

Guidance: pp. 55-56. Arithmetic, inputs and check are identical to Option 18
plus the element direction ("Example Calculations: Options 18 and 19",
pp. 111-113).

### 4.21 Relays at the remote end of the line (Options 14 to 19)

Table 1 includes "relays installed on the remote end of line" in the
application of Options 14 to 19 [Std]. "Relays applied on the high-side of
the GSU transformer respond to the same quantities as the relays applied at
the remote end of the line ..., thus Option 14 is used for these relays as
well" (pp. 50-51; the same sentence for Options 15 and 16 on pp. 52-53)
[Guide].

Rules for a relay at the remote end:

1. The power is the same as for a relay on the high side of the GSU: the
   generation behind the relay, with the same factors (S-SYNC(1.20), S-SIM
   or S-ASYNC). The standard models no line impedance, loss or charging
   between the GSU and the remote end: the remote-end example repeats the
   high-side P, Q and S (Eq. (164), (165), (167), pp. 105-106) [Guide].
2. The voltage is taken at the relay location. Options 14a, 15a, 16a:
   0.85 per unit of the line nominal voltage at the remote bus (Eq. (166):
   `V_bus_remote_substation = 0.85 p.u. x V_nom`). Options 17, 18, 19:
   1.0 per unit of the line nominal voltage. Options 14b, 15b, 16b: the
   simulated voltage at the remote end coincident with the highest Reactive
   Power, with the Reactive Power flow simulated at the remote end (p. 100)
   [Guide].
3. The CT and PT ratios are those of the remote-end relay (Eq. (169) uses
   the remote substation bus CT, 2000/5) [Guide].
4. Direction is judged at the relay location: an element at the remote end
   is in scope when it is directional toward the Transmission system or
   non-directional, and out of scope when it is directional toward the
   generator, that is, looking back into the line toward the plant (pp. 25,
   27) [Guide].

Check (pp. 105-106, Options 15a and 16a at the remote end):
I_limit = 6.548236 A with CTR = 2000/5. Printed: `I_sec limit > 6.56 A`,
identical to the high-side case because the inputs are identical. Only
Options 15a and 16a have a printed remote-end case; the other high-side
examples print the GSU high-side case only.

## 5. Hybrid rule: synchronous and asynchronous generation combined

### 5.1 The rule

"For applications where synchronous and asynchronous generator types are
combined on a generator step-up transformer or on Elements that connect the
generator step-up (GSU) transformer(s) to the Transmission system that are
used exclusively to export energy directly from a BES generating unit or
generating plant (except that Elements may also supply generating plant
loads), the setting criteria shall be determined by vector summing the
setting criteria of each generator type, and using the bus voltage for the
given synchronous generator application and relay type." (Att. 1, p. 6)
[Std].

Scope of the rule as written: relays on a GSU transformer (Options 7 to 12)
and relays on the Elements that connect the GSU to the Transmission system
(Options 14 to 19). It is not written for the generating-unit options
(1 to 6) or for the UAT options (section 13, item 15).

### 5.2 The method of the worked examples

Two examples apply the rule, both on the generator side of the GSU with the
"a" option for the synchronous part.

Phase distance, Options 7a and 10 (pp. 80-83) [Guide]:

```
Eq. (77)-(79)   S_Synch  = P_Synch_reported + j 1.50 x (nameplate MVA x pf)
Eq. (80)-(82)   S_Asynch = P_Asynch + j Q_Asynch            (S-ASYNC, section 3.3)
Eq. (83)        V_gen    = 0.95 x V_nom x GSU_ratio
Eq. (84)        S        = 115% x S_Synch + 130% x S_Asynch (complex sum)
Eq. (85)        Z_pri    = V_gen^2 / conj(S)
Eq. (86)        Z_sec    = Z_pri x CT_ratio / PT_ratio
Eq. (87)        Z_sec_limit = Z_sec / 100%
Eq. (88)        Z_max    < abs(Z_sec_limit) / cos(theta_MTA - theta_load)
```

- Voltage: "Option 7a specifies 0.95 per unit of the high-side nominal
  voltage for the generator bus voltage and Option 10 specifies 1.0 per unit
  of the high-side nominal voltage for generator bus voltage. Due to the
  presence of the synchronous generator, the 0.95 per unit bus voltage will
  be used as (Vgen) as it results in the most conservative voltage" (p. 82).
- Margin: "No additional margin is needed because the synchronous apparent
  power has been multiplied by 1.15 (115%) and the asynchronous apparent
  power has been multiplied by 1.30 (130%) in Equation 84" (p. 83).

Phase overcurrent, Options 8a, 9a, 11 and 12 (pp. 88-91) [Guide]:

```
Eq. (110)-(112) S_Synch     = P_Synch_reported + j 1.50 x (nameplate MVA x pf)
Eq. (113)       V_gen       = 0.95 x V_nom x GSU_ratio
Eq. (114)       I_pri-sync  = 115% x conj(S_Synch) x 1000 / (sqrt(3) x V_gen)
Eq. (115)-(116) P_Asynch, Q_Asynch                          (S-ASYNC)
Eq. (117)       V_gen       = 0.95 x V_nom x GSU_ratio      (the same voltage)
Eq. (118)       S_Asynch    = 130% x (P_Asynch + j Q_Asynch)
Eq. (119)       I_pri-async = conj(S_Asynch) x 1000 / (sqrt(3) x V_gen)
Eq. (120)       I_sec       = I_pri-sync / CT_ratio + I_pri-async / CT_ratio   (phasor sum)
Eq. (121)       I_sec_limit > I_sec x 100%
```

- Voltage: "Option 11, Table 1 – Bus Voltage, calls for a 1.0 per unit of
  the high-side nominal voltage for the generator bus voltage (Vgen),
  however due to the presence of synchronous generator 0.95 per unit bus
  voltage will be used" (p. 90).
- Margin: "No additional margin is needed because the synchronous apparent
  power has been multiplied by 1.15 (115%) in Equation 114 and the
  asynchronous apparent power has been multiplied by 1.30 (130%) in
  Equation 118" (p. 91).

### 5.3 General form

For a relay with both synchronous and asynchronous generation behind it:

```
1. S_sync  = power of the synchronous option that applies to the relay location and type
             (S-SYNC(1.50), S-SYNC(1.20) or S-SIM)
2. S_async = S-ASYNC
3. S_total = 1.15 x S_sync + 1.30 x S_async                (complex sum, Eq. (84))
4. V       = bus voltage of that synchronous option        (Att. 1, p. 6)
5. distance:     Z-CHAIN(S_total, V, CTR, PTR, m = 1.00, theta_MTA)
   overcurrent:  I-CHAIN(S_total, V, CTR, m = 1.00)
```

Points an implementer must not get wrong.

- The sum is a complex (vector) sum of apparent powers, or equivalently a
  phasor sum of currents. It is not a sum of magnitudes. Because both
  currents are computed at the same voltage, the phasor sum of Eq. (120)
  equals the current of `S_total` exactly [Derived]. In the example the
  phasor sum is 9.4987 A; adding magnitudes would give 9.5478 A.
- Each generation type carries its own margin inside the sum (1.15 and
  1.30). No margin is applied afterwards (Eq. (87) and (121) divide and
  multiply by 100%).
- One bus voltage is used for both contributions: the voltage of the
  synchronous option. The asynchronous option's 1.0 per unit is not used.
- One CT ratio is used: that of the relay being evaluated. The example uses
  25000/5 for both contributions (Eq. (120)).
- The load angle for the distance element is `arg(S_total)` (56.8 deg in the
  example), not the angle of either contribution.

Pairing of options under the rule:

| Relay | Synchronous option | Asynchronous option | Voltage used | Worked example |
| --- | --- | --- | --- | --- |
| 21, generator side of GSU | 7a | 10 | 0.95 per unit, turns ratio | pp. 80-83 |
| 50/51, generator side of GSU | 8a | 11 | 0.95 per unit, turns ratio | pp. 88-91 |
| 67, generator side of GSU | 9a | 12 | 0.95 per unit, turns ratio | pp. 88-91 |
| 21, generator side of GSU | 7b or 7c | 10 | V-CALC or simulated | none |
| 50/51 or 67, generator side of GSU | 8b, 8c, 9b or 9c | 11 or 12 | V-CALC or simulated | none |
| 21, high side or remote end | 14a or 14b | 17 | 0.85 per unit of line nominal, or simulated | none |
| 50/51, high side or remote end | 15a or 15b | 18 | as above | none |
| 67, high side or remote end | 16a or 16b | 19 | as above | none |

The rows without a worked example follow from the wording of the rule
[Derived]. For the "b" and "c" rows the standard does not say how the
asynchronous generation enters the voltage calculation or the simulation;
see section 13, item 6.

Check: Options 7a and 10: S_total = 937.6 + j1432.20 = 1711.81 MVA at
56.789 deg, V = 20.8095 kV, Z_max = 7.176751 ohm (printed `< 7.17 ohm` at
85.0 deg). Options 8a, 9a, 11, 12: I_pri-sync = 42991.15 A at -58.70 deg,
I_pri-async = 4747.90 A at -39.21 deg, I_sec = 9.498674 A at -56.79 deg
(printed `> 9.514 A` at -56.8 deg).

## 6. Aggregation: several units on one GSU, dispersed resources, reactive devices

### 6.1 Principle: generation behind the relay

The powers of every option are those of the equipment whose output flows
through the relay location toward the Transmission system. The standard
says so in words for the asynchronous options: "summing the total MW and
Mvar capability of the generation equipment behind the relay and any static
or dynamic Reactive Power devices that contribute to the power flow through
the relay" (p. 41) [Guide], and through the word "aggregate" in the
synchronous GSU and high-side options (T1 pp. 12-14, 16-18) [Std].

The engine therefore determines, from the one-line topology, which
generating units and reactive devices are behind each relay, and builds
S-SYNC, S-SIM and S-ASYNC from exactly that set.

### 6.2 Several synchronous units

- A relay at one generating unit (Options 1 to 3) sees that unit:
  `P_sync` and `MW_np` are those of the unit.
- A relay on the generator side of a GSU shared by several units (Options
  7 to 9), or on the high side or remote end (Options 14 to 16), sees the
  aggregate: `P_sync = sum P_rep_i`, `MW_np = sum (MVA_i x pf_i)`,
  `Q_sync = qf x MW_np` (section 3.1) [Std for "aggregate", Derived for the
  summation; no example has more than one synchronous unit].
- Simulation options: Table 1 asks for "the aggregate generation maximum
  gross Mvar output during field-forcing as determined by simulation" (7c,
  8c, 9c, 14b, 15b, 16b) [Std]. The value is the maximum of the aggregate
  flow at the relay location from a simulation of all units together. If
  only per-unit maxima are available, their sum is not smaller than the
  maximum of the aggregate (section 13, item 7).
- V-CALC with several units on one GSU is not shown in the standard
  (section 13, item 5).
- Synchronous resources on aggregation Elements (the application text of
  Options 1 to 3 includes "Elements utilized in the aggregation of dispersed
  power producing resources") are summed in the same way for a relay on a
  collector Element [Derived].

### 6.3 Dispersed power producing resources (collector systems)

Scope [Guide]:

- "Dispersed power producing resources with aggregate capacity greater than
  75 MVA (gross aggregate nameplate rating) utilizing a system designed
  primarily for aggregating capacity, connected at a common point at a
  voltage of 100 kV or above are included in PRC-025-2" (p. 31).
- "Elements utilized in the aggregation of dispersed power producing
  resources (in some cases referred to as a 'collector system' or
  'feeders') consist of the Elements between individual generating units
  and the common point of interconnection to the Transmission system"
  (p. 29). Figure 4 (p. 30) marks the collector feeders, with low-voltage
  molded case circuit breakers and other circuit breakers, as included.
- "For example, feeder overcurrent relays and feeder step-up transformer
  overcurrent relays (see Figure 6) are included because these relays are
  challenged by generator loadability" (pp. 31-32).
- For solar arrays "the 'terminal' is defined at the 60Hz AC output of the
  inverter-solar panel combination" (p. 32).

Rules:

1. For each relay on the collector system, S-ASYNC is built from the units
   and reactive devices behind that relay only:
   - relay at one unit or inverter: that unit (the Option 4 example uses one
     40 MVA unit and no reactive device, Eq. (56)-(57));
   - relay on a collector feeder: all units and reactive devices connected
     to that feeder beyond the relay;
   - relay on the generator side of the GSU, on its high side or at the
     remote end: all units and reactive devices of the plant behind it (the
     Option 5, 10, 11, 12, 17, 18 and 19 examples use three 40 MVA units
     plus 15 Mvar and 5 Mvar).
2. Options: 4, 5a, 5b, 6 for relays at the units and on aggregation
   Elements; 10, 11, 12 for relays on the generator side of the GSU; 17, 18,
   19 on the high side or remote end. For the same S the numbers of Options
   5a and 11 are identical (both 1.0 per unit turns-ratio voltage and 130%:
   Eq. (70) and Eq. (140)).
3. The bus voltage of Options 4 to 6 and 10 to 12 is "1.0 per unit of the
   high-side nominal voltage times the turns ratio of the generator step-up
   transformer" [Std]. Collector systems with a second transformation
   between the relay and the GSU (unit or feeder step-up transformers) are
   not described; see section 13, item 9.
4. Plant loads are not subtracted. The Elements "may also supply generating
   plant loads" [Std], and nothing in the standard reduces the generation by
   the load.

### 6.4 Static and dynamic reactive power devices

- Table 1 includes "the Mvar output of any static or dynamic reactive power
  devices" in every asynchronous criterion (Options 4, 5a, 5b, 10, 11, 12,
  17, 18, 19) [Std].
- Only devices "that contribute to the power flow through the relay" are
  included (p. 41) [Guide]: a device is counted for a relay when it is
  behind that relay.
- The device Mvar is added to the generator Mvar with the same sign
  (Eq. (65): 15 Mvar + 5 Mvar + 63.2 Mvar) and the 130% margin applies to
  the total apparent power including the devices (Eq. (70)) [Guide].
- The stated Mvar is used without voltage correction [Guide]. For the
  asynchronous options the bus voltage is 1.0 per unit in any case.
- Devices that absorb Mvar and synchronous-only plants with reactive
  devices are not addressed (section 13, item 16).

## 7. GSU transformer taps and impedance

Att. 1 (p. 6), repeated as footnote 5 on the "Bus Voltage" column heading of
Table 1 (p. 9) [Std]:

"Calculations using the GSU transformer turns ratio shall use the actual tap
that is applied (i.e., in service) for GSU transformers with de-energized
tap changers (DETC). If load tap changers (LTC) are used, the calculations
shall reflect the tap that results in the lowest generator bus voltage. When
the criterion specifies the use of the GSU transformer's impedance, the
nameplate impedance at the nominal GSU transformer turns ratio shall be
used."

Rules for the engine:

1. `GSU_ratio = low-side kV / high-side kV`, both taken for the tap
   position that applies. In the examples the ratio is 22 kV / 346.5 kV
   while the nominal system voltage is 345 kV (p. 57) [Guide].
2. De-energized tap changer: use the tap in service.
3. Load tap changer: use the tap that gives the lowest generator bus
   voltage. In V-TURNS and V-CALC the generator bus voltage is proportional
   to `GSU_ratio`, so this is the tap position with the smallest ratio of
   low-side to high-side voltage: the highest-voltage tap of a tap changer
   in the high-voltage winding, or the lowest-voltage tap of a tap changer
   in the low-voltage winding [Derived].
4. `V_nom` in V-TURNS and V-CALC is the nominal voltage of the system on the
   high side, not the tap voltage. The per-unit factor (0.95, 0.85, 1.0)
   multiplies `V_nom`.
5. Impedance for V-CALC: the nameplate impedance at the nominal turns ratio,
   on the transformer's nameplate MVA, whatever tap is used for the ratio.
   The impedance is not adjusted for tap position.
6. Options that use the turns ratio: 1a, 1b, 2a, 2b, 3, 4, 5a, 5b, 6, 7a,
   7b, 8a, 8b, 9a, 9b, 10, 11, 12. Options that use the impedance: 1b, 2b,
   7b, 8b, 9b. Options 13 to 19 use neither (p. 51). The simulation options
   (1c, 2c, 7c, 8c, 9c, 14b, 15b, 16b) take voltage and Reactive Power from
   the simulation; the standard does not state the tap position to be
   modelled in the simulation (section 13, item 13).
7. UAT: a UAT tap changer "shall not be used to reduce" the 150% margin of
   Options 13a and 13b (p. 50) [Guide].

## 8. Topologies and relays that Table 1 does not directly cover

### 8.1 Multiple-winding transformers

"Applications that use more complex topology, such as generators connected
to a multiple winding transformer, are not directly addressed by the
criteria in Table 1. These topologies can result in complex power flows, and
may require simulation to avoid overly conservative assumptions to simplify
the calculations. Entities with these topologies should set their relays in
such a way that they do not operate for the conditions being addressed in
this standard." (Att. 1, pp. 6-7) [Std].

### 8.2 Multiple lines

"Applications that use more complex topology, such as multiple lines that
connect the generator step-up (GSU) transformer(s) to the Transmission
system that are used exclusively to export energy directly from a BES
generating unit or generating plant (except that Elements may also supply
generating plant loads) are not directly addressed by the criteria in
Table 1. These topologies can result in complex power flows, and it may
require simulation to avoid overly conservative assumptions to simplify the
calculations. Entities with these topologies should set their relays in
such a way that they do not operate for the conditions being addressed in
this standard." (Att. 1, p. 7) [Std].

Figure 2 (pp. 26-27) shows such a plant and states that the relays on the
lines (R2 to R5) "must meet the loadability setting criteria" when
directional toward the Transmission system or non-directional [Guide]. The
standard does not say how the plant output divides between the lines.

### 8.3 What the engine does for 8.1 and 8.2

The standard gives no calculation for these topologies. It says what the
result must be (the relays do not operate for the conditions addressed) and
that simulation may be needed. The engine therefore:

1. detects the topology (a transformer with more than two windings between
   the relay and the system, or more than one path from the generation to
   the Transmission system through the relay location);
2. does not present a Table 1 result as a plain pass or fail; it marks the
   element as requiring engineering review and states the reason with the
   Attachment 1 text;
3. may show, labelled as a simplifying assumption and not as a Table 1
   criterion, the limit obtained when all generation behind the relay is
   assumed to flow through it. The words "overly conservative assumptions to
   simplify the calculations" indicate that such simplifications err on the
   restrictive side; the standard does not prescribe this one (section 13,
   item 18);
4. accepts simulation-based values entered by the entity, with the
   simulation report reference, as the basis for these elements.

### 8.4 Other things Table 1 does not cover

- Relays on the low side of a UAT: "phase overcurrent relaying applied at
  the low-side of the UAT are not addressed in this standard" (p. 48)
  [Guide].
- Lines that are part of the transmission network: in Figure 3 (p. 28) the
  lines from Bus A are "part of the transmission network" and their relays
  fall "under the PRC-023 standard", not PRC-025 [Guide].
- Protective functions other than those in the Relay Type column. Table 1
  lists phase distance (21), phase overcurrent (50, 51, 51V-R, 51V-C, 67)
  and low-voltage trip units with adjustable settings. "This standard does
  not require the Generator Owner, Transmission Owner, or Distribution
  Provider to use any of the protective functions listed in Table 1" (p. 6)
  [Std].
- Relay types at a location for which no row exists (for example a 51V-R
  on the generator side of a GSU under Options 8 or 11, a 67 at a
  generating unit, a 51V-C on the high side): section 13, item 3.
- Distance characteristics other than a mho through the origin: section 13,
  item 10.

## 9. Applicability and exclusions

### 9.1 Entities and facilities (p. 1) [Std]

The standard applies to a Generator Owner, Transmission Owner or
Distribution Provider "that applies load-responsive protective relays at the
terminals of the Elements listed in 4.2, Facilities" (4.1.1 to 4.1.3).
Footnote 1: "Relays include low voltage protection devices that have
adjustable settings."

Facilities (4.2), "Elements associated with Bulk Electric System (BES)
generating units and generating plants, including those generating units
and generating plants identified as Blackstart Resources in the Transmission
Operator's system restoration plan":

| No. | Facility | Table 1 options |
| --- | --- | --- |
| 4.2.1 | Generating unit(s) | 1a-3 (synchronous), 4-6 (asynchronous) |
| 4.2.2 | Generator step-up (i.e., GSU) transformer(s) | 7a-9c (synchronous), 10-12 (asynchronous) on the generator side; 14a-19 on the high side |
| 4.2.3 | Unit auxiliary transformer(s) (UAT) that supply overall auxiliary power necessary to keep generating unit(s) online | 13a, 13b |
| 4.2.4 | Elements that connect the GSU transformer(s) to the Transmission system that are used exclusively to export energy directly from a BES generating unit or generating plant, except that Elements may also supply generating plant loads | 14a-16b (synchronous), 17-19 (asynchronous) |
| 4.2.5 | Elements utilized in the aggregation of dispersed power producing resources | 1a-3, 4-6 |

The mapping of facilities to options in the right-hand column follows the
Application column of Table 1 [Std].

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

### 9.3 Direction

- Table 1 qualifies the phase distance rows and the directional overcurrent
  rows with "directional toward the Transmission system" [Std].
- "If relay R2 or R3 is set with an element directional toward the
  transmission system (e.g., Buses B, C and D) or are non-directional, the
  relay would be affected by increased generator output in response to
  system disturbances and must meet the loadability setting criteria
  described in the standard. If relay R2 or R3 is set with an element
  directional toward the generator (e.g., Bus A), the relay would not be
  affected by increased generator output in response to system
  disturbances; therefore, the entity would not be required to apply the
  loadability setting criteria described in this standard." (p. 25; the same
  for Figure 2 on p. 27) [Guide].

Engine rule:

| Element direction | Treatment |
| --- | --- |
| Toward the Transmission system | Evaluate |
| Non-directional | Evaluate |
| Toward the generator | Not applicable; report as such with the reason |

The quoted sentence is written for relays on the Elements between the GSU
and the Transmission system. Applying the same rule to relays on the
generator side follows from Table 1 listing only elements directional
toward the Transmission system there [Derived].

### 9.4 Supervisory overcurrent elements (fault detectors)

- In scope under Options 15, 16, 18 and 19: instantaneous phase overcurrent
  supervisory elements "associated with current-based, communication-
  assisted schemes where the scheme is capable of tripping for loss of
  communications" [Std], that is, phase fault detectors of pilot wire,
  phase comparison and line current differential schemes (p. 25) [Guide].
  The engine needs the yes/no input "the scheme is capable of tripping for
  loss of communications".
- Excluded by Exclusion 3: phase fault detectors that supervise
  load-responsive phase distance elements, "provided the distance element is
  set in accordance with the criteria outlined in the standard" [Std]. The
  exclusion is conditional: the engine accepts it only when the supervised
  distance element is itself evaluated and passes.
- Excluded by Exclusion 4: elements "only enabled when other protection
  elements fail (e.g., overcurrent elements that are only enabled during
  loss of potential conditions)" [Std].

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

### 9.6 Exclusions (Att. 1, p. 7) [Std]

"The following protection systems are excluded from the requirements of this
standard." The verbatim text of each exclusion is in `spec/table1.json`. An
exclusion is a statement by the entity about how the element is applied; the
engine records the claim and its justification, shows the exclusion text,
and performs the checks that the text itself makes possible.

| No. | Excluded | What the engine records or checks |
| --- | --- | --- |
| 1 | Relay elements "in service only during start up" | Claim and justification |
| 2 | Elements "armed only when the generator is disconnected from the system" (e.g., inadvertent energization, open breaker flashover) | Claim and justification |
| 3 | Phase fault detectors supervising load-responsive phase distance elements, "provided the distance element is set in accordance with the criteria outlined in the standard" | The supervised distance element must be identified, evaluated and pass |
| 4 | Elements "only enabled when other protection elements fail" (e.g., loss of potential) | Claim and justification |
| 5 | Elements "used only for Remedial Action Schemes that are subject to one or more requirements in a NERC or Regional Reliability Standard" | Claim and reference |
| 6 | Generator overload protection coordinated with the generator short time capability "by utilizing an extremely inverse characteristic set to operate no faster than 7 seconds at 218% of full load current (e.g., rated armature current), and prevent operation below 115% of full-load current" (footnote 4: IEEE C37.102-2006, Section 4.1.1.2) | Curve type extremely inverse; operating time at 2.18 x full-load current not less than 7 s; no operation below 1.15 x full-load current |
| 7 | Overload protection "designed only to respond in time periods which allow an operator 15 minutes or greater to respond to overload conditions" | Shortest operating time of the element not less than 900 s. In Figure A the area above 900 s is the "Overload Area Exclusion 7" |
| 8 | "Low voltage protection devices that do not have adjustable settings" | Device type; no settings to evaluate |

For Exclusion 6, full-load current is the rated armature current,
`nameplate MVA x 1000 / (sqrt(3) x rated kV)`, referred to the relay by the
CT ratio [Derived from the words "full load current (e.g., rated armature
current)"]. The standard does not say whether relay tolerances are to be
considered in the 7 s and 115% tests (section 13, item 20).

## 10. Evidence

### 10.1 What the standard requires

- Requirement R1 (p. 2): "Each Generator Owner, Transmission Owner, and
  Distribution Provider shall apply settings that are in accordance with
  PRC-025-2 – Attachment 1: Relay Settings, on each load-responsive
  protective relay while maintaining reliable fault protection." Violation
  Risk Factor: High. Time Horizon: Long-Term Planning.
- Measure M1 (p. 2): "For each load-responsive protective relay, each
  Generator Owner, Transmission Owner, and Distribution Provider shall have
  evidence (e.g., summaries of calculations, spreadsheets, simulation
  reports, or setting sheets) that settings were applied in accordance with
  PRC-025-2 – Attachment 1: Relay Settings."
- Evidence retention (section C.1.2, p. 3): evidence of Requirement R1 and
  Measure M1 is retained "for the most recent three calendar years". If the
  entity is found non-compliant, "it shall keep information related to the
  non-compliance until mitigation is complete and approved or for the time
  specified above, whichever is longer". Where the retention period is
  shorter than the time since the last audit, the Compliance Enforcement
  Authority "may ask an entity to provide other evidence to show that it
  was compliant for the full time period since the last audit".
- Violation Severity Levels (p. 4): Lower, Moderate and High are "N/A".
  Severe: "The Generator Owner, Transmission Owner, and Distribution
  Provider did not apply settings in accordance with PRC-025-2 –
  Attachment 1: Relay Settings, on an applied load-responsive protective
  relay."

All four texts are verbatim in `spec/table1.json` (`requirement_R1`,
`measure_M1`, `evidence_retention`, `vsl`).

### 10.2 Consequences for the tool

M1 has two parts: evidence exists for each load-responsive protective relay,
and it shows that the settings were applied in accordance with Attachment 1.
M1 gives examples of evidence and does not prescribe its content. The list
below is what the report must contain for the calculation to be traceable
[Derived]:

1. One record per relay element: identification, location (which side of
   which Element), relay type, direction.
2. The application and the Table 1 option used, with the verbatim Bus
   Voltage and Setting Criteria text of that option.
3. Every input with its source: capability reported to the Transmission
   Planner (and whether a seasonal maximum or a higher elected value is
   used), nameplate MVA and power factor, reactive devices, GSU tap in
   service and tap changer type, GSU nameplate impedance and MVA, nominal
   voltages, CT and PT ratios.
4. Every calculation step with formula, substituted values and result, at
   full precision, and the numerical mode for the "b" options (converged or
   as printed).
5. The setting as applied (value, unit, setting sheet or relay file
   reference and date), converted to the quantity of the limit.
6. The comparison and its result, with the strict inequality used.
7. For simulation options: the simulation report reference, the simulated
   Reactive Power and voltage, and the conditions simulated (section 3.2).
8. For Option 13b: the measurement record (date, generator gross MW, UAT
   bus voltage, measured current).
9. For Option 5b: the element characteristic, the tolerances used and the
   resource capability data.
10. For excluded or not-applicable elements: the exclusion number and text,
    or the reason (for example direction), and the entity's justification.
11. Every open-question choice of section 13 that affected the result.
12. The date of the study and the revision of the data, so that the
    three-calendar-year retention can be demonstrated.

The phrase "while maintaining reliable fault protection" (R1) is not part of
the loadability arithmetic. It "describes that the Generator Owner, Transmission
Owner, and Distribution Provider is to comply with this standard while
achieving its desired protection goals" (p. 23; Rationale for R1, p. 114)
[Guide]. The engine does not assess fault protection.

## 11. Option selection

### 11.1 What the standard says

"Each Generator Owner, Transmission Owner, and Distribution Provider that
applies load-responsive protective relays on their respective Elements
listed in 4.2, Facilities, shall use one of the following Options in
Table 1 ... to set each load-responsive protective relay element according
to its application and relay type." (Att. 1, p. 6) [Std].

The third column of Table 1 "uses numeric and alphabetic options (i.e.,
index numbering) to identify the available options"; the word "OR" between
rows "reveals to the reader that the relay for that application has one or
more options (i.e., 'ways') to determine the bus voltage and setting
criteria" (p. 8) [Std].

So:

1. The application and relay type fix the option number (1 to 19). The
   generation type behind the relay and the relay location decide between
   the synchronous and asynchronous rows and between the generator-side and
   high-side rows (sections 5, 9.1, 9.2).
2. Within an option number, the lettered options are alternatives. A
   setting that satisfies any one of them is set in accordance with Table 1.

### 11.2 Alternatives, ordered from simplest to most precise

| Group | Order | Extra input that makes the option available |
| --- | --- | --- |
| 1 | 1a, 1b, 1c | 1a: unit data, high-side nominal voltage, tap in service. 1b: plus GSU nameplate impedance and MVA. 1c: simulated maximum Mvar and coincident generator bus voltage |
| 2 | 2a, 2b, 2c | as group 1 |
| 5 | 5a, 5b | 5a: aggregate nameplate data, reactive devices, voltage data. 5b: plus element time-current characteristic, pickup and time tolerances, resource capability |
| 7 | 7a, 7b, 7c | as group 1, for the aggregate behind the relay |
| 8 | 8a, 8b, 8c | as group 7 |
| 9 | 9a, 9b, 9c | as group 7 |
| 13 | 13a, 13b | 13a: UAT maximum nameplate MVA and winding nominal voltage. 13b: UAT current measured at the generator maximum gross MW reported to the Transmission Planner |
| 14 | 14a, 14b | 14a: aggregate unit data and line nominal voltage. 14b: simulated maximum Mvar and coincident line voltage at the relay location |
| 15 | 15a, 15b | as group 14 |
| 16 | 16a, 16b | as group 14 |
| 3, 4, 6, 10, 11, 12, 17, 18, 19 | single option | - |

The order is that of the standard for the lettered synchronous options:
"a" is "a straightforward way to approximate the stressed system
conditions", "b" is "a more in-depth and precise method ... than
Option 1a", and "c" (simulation) is "a more involved, more precise setting
... overall" (pp. 38-39; likewise pp. 42-45 and 51-53) [Guide]. Option 13b
is "a more involved calculation" that "allows for a reduced setting compared
to Option 13a" (p. 50) [Guide]. The standard does not rank 5a against 5b;
5b is placed second because it needs more data and replaces the fixed 130%
by the actual capability and relay tolerance. `precision_rank` in
`spec/table1.json` holds this order.

An option is available when all its `required_inputs` (and the
`conditional_inputs` whose condition is met) are present. In addition:

- "b" options need a GSU for which a single series impedance between the
  relay voltage and the high-side terminals is meaningful (a two-winding
  transformer; section 8.1).
- "c" and high-side "b" options need simulation results obtained under the
  conditions of section 3.2 for the location of the relay.
- Option 5b needs a characteristic for which a lower tolerance can be
  stated.
- Option 13b needs a measurement taken at the generator maximum gross MW
  reported to the Transmission Planner.

### 11.3 What the engine does

1. It calculates every available option of the group and reports each
   limit and each result. For unavailable options it lists the missing
   inputs.
2. The option against which compliance is declared is the one the entity
   elects for the element. The default election (most precise available
   option) is a convention of the tool, not a rule of the standard.
3. More precise does not always mean more permissive. In the worked
   examples it does: the reach limit grows from 7.793 ohm (1a) to 8.633 ohm
   (1b) to 11.63 ohm (1c), and the pickup limit falls from 8.598 A (2a) to
   8.178 A (2b) to 6.622 A (2c). It need not: V-CALC falls below the
   0.95 per unit of the "a" options when the GSU reactance is small (with
   the example's P and Q, below about 7.6% on the transformer's own MVA
   base), and a simulated Reactive Power above 150% of the nameplate MW, or
   a low simulated voltage, makes "c" more restrictive than "a" [Derived].
   When the elected option fails and another available option of the same
   group passes, the report says so; the entity may elect that option.
4. The engine never switches the elected option on its own.

## 12. Known quirks of the standard's worked examples and text

The test vectors record, for every printed step, the printed value and a
full-precision recomputation. This section lists every discrepancy, typo and
rounding effect noted there, so that nobody "fixes" the engine to match a
misprint.

### 12.1 Why printed values differ from full-precision values

1. The standard rounds each intermediate result (often to three or four
   significant figures) and uses the rounded value in the next step.
2. The standard writes sqrt(3) as "1.73" in its substitution lines. Some
   printed results were evidently calculated with 1.73 and others with the
   exact value (12.3).
3. A few printed numbers are slips that cannot be reproduced from the
   printed operands (12.4).

Policy: the engine is tested for equality with the vectors'
`recomputed_value` (relative difference below 1e-9), and for agreement with
the printed final value within the tolerance of 12.2. Printed intermediate
values that are marked as not matching in the vectors are not test targets.

### 12.2 Final results: printed value, engine value, test tolerance

| Example | Limit | Printed | Engine, full precision | Engine minus printed | Tolerance against printed |
| --- | --- | --- | --- | --- | --- |
| 1a | Z_max, ohm | 7.793 | 7.793211 | +0.003% | 0.05% |
| 1b, 7b | Z_max, ohm | 8.633 | 8.628411 | -0.053% | 0.10% |
| 1c, 7c | Z_max, ohm | 11.63 | 11.625430 | -0.039% | 0.10% |
| 2a | I_limit, A | 8.598 | 8.598231 | +0.003% | 0.05% |
| 2b | I_limit, A | 8.178 | 8.171502 | -0.080% | 0.10% |
| 2c | I_limit, A | 6.622 | 6.614416 | -0.115% | 0.15% |
| 3, 6 | V_limit, kV | 16.429 | 16.428571 | -0.003% | 0.05% |
| 4 | Z_max, ohm | 77.0 | 77.040318 | +0.052% | 0.10% |
| 5a | I_limit, A | 4.52 | 4.510507 | -0.210% | 0.25% |
| 5b | I_sec capability, A | 3.473 | 3.469621 | -0.097% | 0.15% |
| 7a with 10 | Z_max, ohm | 7.17 | 7.176751 | +0.094% | 0.15% |
| 8a, 9a | I_limit, A | 8.598 | 8.598231 | +0.003% | 0.05% |
| 8b, 9b | I_limit, A | 8.178 | 8.171502 | -0.080% | 0.10% |
| 8a, 9a with 11, 12 | I_limit, A | 9.514 | 9.498674 | -0.161% | 0.20% |
| 8c, 9c | I_limit, A | 6.622 | 6.614416 | -0.115% | 0.15% |
| 10 | Z_max, ohm | 20.11 | 20.105821 | -0.021% | 0.05% |
| 11, 12 | I_limit, A | 4.515 | 4.510507 | -0.100% | 0.15% |
| 13a | I_limit, A | 3.77 | 3.765328 | -0.124% | 0.20% |
| 14a | Z_max, ohm | 15.283 | 15.283363 | +0.002% | 0.05% |
| 14b | Z_max, ohm | 43.0 | 43.069802 | +0.162% | 0.20% |
| 15a, 16a (both cases) | I_limit, A | 6.56 | 6.548236 | -0.179% | 0.20% |
| 15b, 16b | I_limit, A | 3.90 | 3.901708 | +0.044% | 0.10% |
| 17 | Z_max, ohm | 29.941 | 29.925002 | -0.053% | 0.10% |
| 18, 19 | I_limit, A | 4.778 | 4.773024 | -0.104% | 0.20% |

The "b" rows use the two iteration passes shown in the standard. All
differences are within the stated tolerance; the largest is 0.21%.

### 12.3 sqrt(3): "1.73" as written, mixed in the results

| Printed result | Follows |
| --- | --- |
| Eq. (33), (93): 37383 A | exact sqrt(3) with S rounded to 1347.4 MVA (1.73 would give 37426 A) |
| Eq. (141): 2510.2 A | exact sqrt(3) (1.73 would give 2513.19 A) |
| Eq. (172): 1357.1 A | exact sqrt(3) (1.73 would give 1358.77 A) |
| Eq. (51), (123): 28790 A | literal 1.73 (exact gives 28758.33 A) |
| Eq. (68), (75), (138): 3473 A | literal 1.73 with 21.9 kV (exact gives 3469.62 A) |
| Eq. (161), (168): 2280.6 A | literal 1.73 with S = 1157 MVA (exact gives 2277.65 A) |
| Eq. (187): 220.5 A | literal 1.73 with S = 131.6 MVA (exact gives 220.293 A) |
| Eq. (114): 43061 A; Eq. (119): 4755 A | literal 1.73 and, apparently, 20.80 kV (exact gives 42991.15 A and 4747.90 A) |

The engine always uses the exact value.

### 12.4 Printed intermediate values that differ from full precision

| Equation | Printed | Full precision | Remark |
| --- | --- | --- | --- |
| Eq. (2), (10), (30), (37), (78), (90), (97), (111) | Q = 1151.3 Mvar | 1151.325 | Printed operands 1.50 x 767.6 give 1151.4; the result follows the unrounded 767.55 MW |
| Eq. (7) | Z_sec_limit = 6.9873 ohm | 6.986545 | Slip; 8.035 / 1.15 = 6.9870. The final 7.793 ohm is nevertheless correct |
| Eq. (8), (23) | cos(85.0 - 58.7) = 0.896 and 0.8965 | 0.896489 | Same quantity printed with different precision in Options 1a and 1b |
| Eq. (15), (42), (102) | cos(theta) = 0.9931 | 0.993186 | Truncated, not rounded |
| Eq. (15), (17), (42), (44), (102), (104) | 4 Q X = 0.6192 | 0.61914 | Product of the rounded 1.5 and 0.1032 |
| Eq. (15), (42), (102) | 0.8441; 1.1541 | 0.844208; 1.154048 | Rounded operands |
| Eq. (16), (43), (103) | theta = 6.3 deg | 6.362158 | Rounded down |
| Eq. (17), (44), (104) | 0.9940; 0.9880; 0.8449; 1.1546 | 0.993841; 0.987721; 0.844765; 1.154456 | Follow from 6.3 deg |
| Eq. (17), (44), (104) | V_low = 0.9998 p.u. | 0.9996104 | Follows from the rounded second pass |
| Eq. (21) | Z_sec = 8.900 ohm | 8.895588 | Rounded operands |
| Eq. (28) | cos = 0.8171 | 0.816823 | From angles rounded to 0.1 deg |
| Eq. (47), (107) | I_pri = 35553 A | 35528.27 | Not reproducible from the printed operands |
| Eq. (48), (108) | I_sec = 7.111 A | 7.105654 | Follows from 35553 A |
| Eq. (52), (124) | I_sec = 5.758 A | 5.751666 | Follows from 28790 A |
| Eq. (60), (61), (62) | 11.99; 59.95; 46.12 ohm | 11.995465; 59.977324; 46.136403 | V rounded to 21.9 kV. The final 77.0 ohm agrees |
| Eq. (69), (76), (139) | I_sec = 3.473 A | 3.469621 | Follows from 3473 A |
| Eq. (70) and (140) | 4.52 A and 4.515 A | 4.510507 | The same calculation printed with two and three decimals |
| Eq. (85) | Z_pri = 0.2527 ohm | 0.252970 | Consistent with 20.80 kV instead of 20.81 kV |
| Eq. (130) | Z_pri = 3.644 ohm | 3.644986 | V rounded to 21.9 kV |
| Eq. (133) | cos = 0.6972 | 0.697270 | Rounded angle |
| Eq. (145) and (158), (165) | Q = 921.1 and 921.12 Mvar | 921.06 | 1.20 x 767.6 = 921.12 uses the rounded MW |
| Eq. (147) and (160), (167) | S = 1157.0 at 52.77 deg, and 1157 at 52.8 deg | 1156.871 at 52.765 deg | Display rounding; Eq. (148) and (151) agree with full precision, not with these operands |
| Eq. (154), (155) | 29.9; 26.0 ohm | 29.94; 26.04 | Coarse rounding |
| Eq. (156) | cos(85.0 - 32.2) = 0.61 | 0.604507 | Slip; do not test. The final 43.0 ohm is 0.16% below full precision |
| Eq. (162), (169) | I_sec = 5.701 A | 5.694118 | Follows from 2280.6 A |
| Eq. (173), (174) | 3.39; 3.90 A | 3.392789; 3.901708 | Two-decimal display |
| Eq. (179), (181) | 904.4; 20.869 ohm | 904.184; 20.865793 | S rounded to 131.6 MVA |
| Eq. (188) | I_sec = 3.675 A | 3.671557 | Follows from 220.5 A |

### 12.5 Quirks of the "b" voltage procedure

- Eq. (15), (17), (42) and (44) print "+/-" in front of the square root;
  Eq. (102) and (104) print "+". Only the "+" root is used. With the example
  values the "-" root of the first pass is about -0.155 per unit.
- "A convergence of less than one percent (<1%) between iterations" does
  not say whether the 1% is relative to the previous value, relative to the
  new value, or absolute in per unit. All three readings stop after two
  passes in the example (changes of 5.17% and 0.048%).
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
  (section 13, item 21).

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
- Guidance for Option 13 (p. 50) says both options "are based on the
  transformer bus voltage corresponding to 1.0 per unit nominal voltage on
  the high-side winding of the UAT" and refers to "a generator bus voltage
  of 1.0 per unit"; Table 1 gives the Option 13b bus voltage as the "bus
  voltage corresponding to the measured current".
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

- the final value of every example equals the vectors' full-precision
  `recomputed_value` to better than 1e-9 relative;
- the final value of every example agrees with the value printed in the
  standard within the tolerance of section 12.2;
- V-CALC stops after two passes with the 1% rule (0.9991279, then
  0.9996104 per unit); run to convergence it gives 0.99961487518 per unit,
  identical to the closed form of section 3.5.4; the result is the same for
  `MVA_base` = 767.6 MVA and for `MVA_base` = `MVA_GSU`;
- the hybrid overcurrent result is the same whether computed as the current
  of `S_total` or as the phasor sum of the two currents (9.498674 A); the
  sum of magnitudes would be 9.547811 A.

Example inputs used: synchronous unit 903 MVA at 0.85, reported 700.0 MW,
22 kV; GSU 903 MVA, 12.14%, ratio 22/346.5, high-side nominal 345 kV; CT
25000/5, PT 200/1 on the generator bus; CT 2000/5, PT 2000/1 on the high
side; UAT 60 MVA, 13.8 kV, CT 5000/5; asynchronous units 3 x 40 MVA at 0.85
with 15 Mvar and 5 Mvar of static compensation, CT 5000/5 on the generator
side and 300/5 on the high side; remote substation bus CT 2000/5; simulated
values 827.4 Mvar at 0.989 x 22 kV (generator side) and 440.7 Mvar at
1.02 x 345 kV (high side); MTA 85 deg.

## 13. Open questions for the tool designer

Each item states what the standard says, what it leaves undecided, and the
most conservative reading. "Conservative" means the reading that gives the
more restrictive setting limit (smaller reach, larger pickup, lower voltage
setting) or that withholds a pass. None of the readings below is asserted to
be the meaning of the standard.

1. **51V-R: voltage at which the pickup is compared.** The standard gives
   one current limit for 50, 51 and 51V-R (Options 2a-2c, 5a) and says only
   that 51V-R relays "change their sensitivity as a function of voltage"
   (p. 35). It does not say whether the pickup setting (at full restraint
   voltage) or the pickup as reduced by the restraint at the option's bus
   voltage must exceed the limit, and it gives no restraint characteristic.
   Most conservative reading: the effective pickup at the option's bus
   voltage must exceed the limit (reading A of section 4.3).

2. **Low-voltage trip units (L, S, I).** Footnote 1 (p. 1) makes adjustable
   low-voltage protection devices relays, and Att. 1 (p. 8) says the Relay
   Type column "also includes" trip unit designations for long-time delay,
   short-time delay and instantaneous, but no row of Table 1 names them.
   `spec/table1.json` lists them (`LV-trip-unit`) on the non-directional
   phase overcurrent rows of the generator side and the UAT (2, 5, 8, 11,
   13) as an interpretation. Most conservative reading: every adjustable
   phase trip element of such a device is a phase overcurrent element of
   the row for its location and is evaluated individually; a long-time
   element is left out only if Exclusion 7 is claimed and met.

3. **Relay types with no row at their location.** Examples: a 51V-R or
   51V-C on the generator side of a GSU where the relay is regarded as GSU
   protection (rows 8 and 11 list "50 or 51" only); a 67 at a generating
   unit (rows 2 and 5 list no 67); a voltage-controlled or
   voltage-restrained element on the high side; a directional element at a
   UAT; an instantaneous phase overcurrent tripping element on the high side
   that is not a supervisory element of a communication-assisted scheme
   (rows 15 and 18 name supervisory 50 elements and 51 relays; the guidance
   headings on pp. 52 and 55 say "50 or 51"). The standard is silent. Most
   conservative reading: the element is not treated as out of scope; it is
   evaluated against the row of the same location and generation type with
   the nearest relay type, and the result is labelled as an interpretation
   that needs review.

4. **"b" options: stopping rule and starting value.** The standard says
   "assume" 0.95 per unit and stop at "<1%" without defining the measure
   (12.5). The example stops after two passes; the converged value differs
   by 0.00044%. Most conservative reading: use the lower of the 1%-rule
   voltage and the converged voltage. The engine default is the converged
   value; the difference is far below the display precision.

5. **"b" options with several units on one GSU.** Every example has one
   generator on the GSU. For a relay at one unit (Options 1b, 2b) of
   several units sharing a GSU the standard does not say whether the
   voltage calculation uses the flow of that unit or of all units through
   the transformer. Most conservative reading: calculate V-CALC both ways
   and use the lower voltage. For a relay on the GSU itself (Options 7b, 8b,
   9b) the aggregate behind the relay is used for both the voltage and the
   limit.

6. **Hybrid rule with "b", "c" and high-side options.** The rule (Att. 1,
   p. 6) says to use "the bus voltage for the given synchronous generator
   application and relay type"; only the "a" generator-side combinations
   are worked. Not stated: whether the asynchronous P and Q flow through the
   GSU reactance in V-CALC; whether a simulated Mvar for "c" or high-side
   "b" is the synchronous output alone or the total flow at the relay; and
   that the high-side combinations (14 with 17, 15 with 18, 16 with 19) use
   0.85 per unit of line nominal for both parts. Most conservative reading:
   V-CALC with whichever flow (synchronous only, or total) gives the lower
   voltage; for simulation, add the asynchronous term at 130% of nameplate
   to the simulated flow even if that flow already contains asynchronous
   output; for the high side, 0.85 per unit for the total.

7. **Simulated Reactive Power for several units.** The words "aggregate
   generation maximum gross Mvar output ... as determined by simulation" do
   not say whether unit maxima are coincident. Most conservative reading: the sum of
   the unit maxima with the lowest of the coincident voltages.

8. **Asynchronous capability: reported complex power or nameplate.** Att. 1
   (p. 6) derives the asynchronous criteria from "the site's aggregate
   maximum complex power capability, in MVA, as reported to the Transmission
   Planner"; Table 1 and every example use "maximum aggregate nameplate MVA
   output at rated power factor". Most conservative reading: evaluate both
   and apply the more restrictive limit.

9. **Collector systems with more than one transformation.** Options 4 to 6
   and 10 to 12 take "1.0 per unit of the high-side nominal voltage times
   the turns ratio of the generator step-up transformer". Figure 6 (p. 38)
   shows a unit behind a further 22 kV / 12 kV transformer, but no example
   calculates a relay on its low-voltage side, and the standard does not
   say whether the ratios of all transformers between the relay and the
   Transmission system are multiplied or whether the nominal voltage of the
   relay's bus is used. Most conservative reading: the lower of the two
   voltages, with the tap rules of section 7 applied to every transformer in
   the path.

10. **Distance characteristics other than a mho through the origin; the
    MTA.** The standard's only formula is Eq. (8) for a mho with a stated
    MTA. Offset mho, lenticular, blinders, load encroachment and
    quadrilateral characteristics are mentioned (p. 34) without criteria,
    together with a caution that a reshaped characteristic may overlap the
    generator capability at other Real Power levels. Most conservative
    reading: the load point `Z_sec_limit` at `theta_load` must lie outside
    the complete operating characteristic as set, and the element is flagged
    for review of other operating points; a reach larger than the mho
    `Z_max` is accepted only on that basis.

11. **Options 3 and 6 in relay volts.** The example gives the limit in
    primary line-to-line kV only. Conversion to the relay setting needs the
    PT ratio and whether the setting is line-to-line or line-to-neutral.
    Most conservative reading when the basis of a setting is not known:
    treat it as line-to-neutral (the larger equivalent line-to-line
    voltage).

12. **Option 5b.** Not defined: (a) the resource capability as a function of
    time, and whether "summing the total current capability" (p. 42) is an
    arithmetic sum of currents or the complex-power sum of the example;
    (b) the tolerance model of the element; (c) the geometric test for "not
    infringe"; (d) whether the part of the characteristic above 900 s is
    exempt because Figure A hatches it as Exclusion 7. Most conservative
    reading: capability as the arithmetic sum of the current capabilities of
    all equipment behind the element, including any short-time capability
    above nameplate; manufacturer lower tolerances on both pickup and time;
    the lower-tolerance characteristic entirely beyond the capability at all
    times, with no exemption above 900 s unless Exclusion 7 is separately
    claimed for the element.

13. **Simulation data.** The standard does not fix the per-unit base of
    simulated voltages (the examples use the generator rated voltage on the
    generator side and the line nominal voltage on the high side), the GSU
    tap to be modelled, or, for relays at the remote end, which location's
    Reactive Power is "the highest Reactive Power output" (only high-side
    values are printed; the narrative on p. 100 refers to both locations and
    the plot trace is the generator's). Most conservative reading: require
    kV values, the tap rule of section 7 in the model, and values simulated
    at the location of the relay; if those are not available the simulation
    option is not available and the "a" option is used.

14. **Option 13b measurement.** No rule is given for a current measured at a
    generator output below the reported maximum gross MW or at an unusual
    bus voltage, nor for scaling. Most conservative reading: Option 13b is
    available only with a measurement taken at the reported maximum gross
    MW; otherwise Option 13a is used. For Option 13a with several nameplate
    ratings the word "maximum" selects the highest rating.

15. **Mixed generation where the hybrid rule is not written.** The rule
    names GSU transformers and the Elements connecting them to the
    Transmission system. A relay classed under the generating-unit options
    (for example on an aggregation Element) with both generation types
    behind it is not mentioned. Most conservative reading: apply the vector
    sum of section 5 with the synchronous option's voltage.

16. **Reactive devices and loads outside the asynchronous criteria.**
    Table 1 includes reactive devices only in the asynchronous rows. Not
    addressed: devices at a synchronous-only plant, devices that absorb
    Mvar, and plant loads on the Elements. Most conservative reading: plant
    loads and absorbing devices are not subtracted; supplying devices at a
    synchronous plant are added as an asynchronous-type contribution (130%
    of their Mvar, vector-summed). The literal reading of the synchronous
    rows leaves them out.

17. **Which option decides compliance.** The standard requires "one of" the
    options (Att. 1, p. 6). The tool's default of declaring the result
    against the most precise available option is a convention. Most
    conservative reading: declare the result only against the option the
    entity has elected and documented; never substitute another option
    because it passes (section 11.3).

18. **Multiple-winding transformers and multiple lines.** Not directly
    addressed by Table 1 (section 8); no fallback calculation is given.
    Most conservative reading: no automatic pass; if a number is shown, all
    generation behind the relay location is assumed to flow through the
    relay at the lowest applicable voltage, and the element is marked for
    review.

19. **Instrument transformer connections.** The formulas assume that the
    relay current is `I_pri / CTR` and the relay voltage the bus voltage
    over PTR. Delta-connected CTs, PTs on another bus or winding, and relays
    whose programmed ratios differ from the installed ones are outside the
    standard. Most conservative reading: there is none; the engine must
    convert the setting to primary quantities with the actual connection,
    and must flag any case it cannot convert.

20. **Exclusions 6 and 7.** The standard does not say whether relay
    tolerances enter the tests "no faster than 7 seconds at 218%", "prevent
    operation below 115%" and "15 minutes or greater". Most conservative
    reading: apply the lower time tolerance and the lower pickup tolerance.

21. **GSU impedance in V-CALC.** The example uses the nameplate impedance as
    a pure reactance with no correction between the tap voltage and the
    nominal voltage, and the standard requires "the nameplate impedance at
    the nominal GSU transformer turns ratio". Whether resistance may be
    modelled is not stated. With the example data, modelling X/R = 40 gives
    1.00199 per unit and rebasing the reactance to 345 kV gives 1.00071 per
    unit, against 0.99961 per unit with the example's method. Most
    conservative reading: the example's method (the lowest of the three).
