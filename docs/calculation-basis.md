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
  recomputing the worked examples (Appendix A).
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

"Directional toward the Transmission system" is the wording of Table 1 for
Options 1, 4, 7, 9, 10, 12, 14, 16, 17 and 19 [Std]. An element is in scope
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
- For generator-side options the example uses "the maximum Reactive Power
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
as necessary until V_low-side converges. A convergence of less than one
percent (<1%) between iterations is considered sufficient" (pp. 62, 70, 86)
[Guide].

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
- Step 5: the examples "assume a Mho distance impedance relay with a maximum
  torque angle (MTA) set at 85 deg" (p. 60) [Guide]. A mho characteristic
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
- "Set greater than 115% of the calculated current" [Std]: the margin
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

Guidance: pp. 48-50. The margin is 150% because "the performance of the UAT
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

