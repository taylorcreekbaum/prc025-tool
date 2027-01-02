# Fixture generators

The case files under `crates/engine/tests/fixtures/cases/` named below are
written by these scripts, not by hand. A change made by hand in one of
those files is lost the next time the scripts run: change the plant or the
calculation here instead.

| Script | Case files it writes |
| --- | --- |
| `scope/gen.py` | the eleven scope plants `scope-*.json`; `m12`, `m14` and `m16` |
| `mechanism/gen.py` | `m01` to `m11`, `m13`, `m15`, `m17` to `m20` |
| `variants/gen.py` | `v04-parallel-gsu-ratios-0-43-percent-apart`, `v04-parallel-gsu-ratios-equal-within-one-part-in-a-million`, `v04-parallel-gsu-ratios-just-apart`, `v21-polygon-that-encloses-no-area` |

The scripts are an implementation of the calculation that is independent
of the engine (Python, standard library only). They were written from
PRC-025-2 and `docs/architecture.md`.

```
python3 -I -B tools/fixtures/scope/gen.py <checkout>
python3 -I -B tools/fixtures/scope/selftest.py <checkout>
python3 -I -B tools/fixtures/mechanism/gen.py <checkout>
python3 -I -B tools/fixtures/mechanism/selftest.py
python3 -I -B tools/fixtures/variants/gen.py <checkout>
python3 -I -B tools/fixtures/check.py <checkout>
```

- `gen.py` writes the case files. Run on an unchanged checkout it leaves
  every file byte for byte as it is.
- `check.py` holds that: it runs the three generators on a copy, compares
  every case file byte for byte with the checkout and runs both
  self-tests. It writes nothing into the checkout. It is a step of the
  job `engine` of `.github/workflows/ci.yml` and belongs to the checks
  run before a change is handed over, beside `cargo test`. The contract
  test of the cases holds their form and what the project decides; the
  numbers of a generated case are held by its generator, and so by this
  check.
- `selftest.py` holds the calculation against the values printed in the
  worked examples of the standard and in the design rules, and against the
  case files.
- `variants/gen.py` writes cases that are a hand-kept case with one input
  changed: it reads the project of the base case from its file and forms
  the changed input, the texts and the numbers of the variant with the
  library of `mechanism`. Run it after a change of a base case
  (`v04-parallel-gsu-different-taps`, `v04-parallel-gsu-transformers`,
  `v21-negative-offset`). Two tests of the calculation kernels read
  these cases: the comparison of ratios (`calc/ratio.rs`) and the
  refusal of a polygon (`calc/distance/tests.rs`).
- `-B` keeps Python from writing its cache into the checkout.

Every other case (`figure3`, `t`, `v`, `vb`) is kept by hand. A new case
goes into the list `CASES` of the contract test
(`crates/engine/src/tests/mod.rs`), which holds the number of cases.

Where a calculation kernel exists, a test of the engine reads the case
and holds its numbers against the kernel:

| Cases | Test | Kernel |
| --- | --- | --- |
| `m17` to `m20` | `the_cases_of_the_calculated_voltage_are_those_of_the_kernels` | `calc/xfmr`: impedance of the entry, closed form, limit of Option 2b |
| every case that states `impedanceUsed` (`m18`, `m19`) | `check_impedance_used` of the contract test | `calc/xfmr`: lookup MVA, X/R, R and X |
| `m15` | `the_condenser_case_enters_a_measurement_and_names_no_unit` | none: the plant and the expectation |
| `m11`, `m16` | `the_simulation_cases_hold_the_unfavourable_side` | none: the plant, the expectation and the field rules |
| the five `v04-parallel-gsu-*` cases | `calc/ratio.rs` | comparison of ratios |
| `v21-polygon-that-encloses-no-area` | `calc/distance/tests.rs` | refusal of a polygon |

## Cases that are still wanted

The stages that decided the rules asked for the cases below. None of them
has a case file yet, and none is refused: each waits for a generator that
can calculate it, because the numbers of a case are not typed by hand.
The kernel tests named hold the mechanism in the meantime. A case that is
written is taken off this list.

*A generator for the time-current comparison* (Option 5b, the exclusions
with a time check, trip units; rules 13 to 15). Kernel: `calc/curves`.

1. Option 5b with fastest points and a time tolerance: custom curve with
   `pointsLower`, pickup tolerance -2 %, time tolerance 5 % and 0.05 s;
   not met by -1.0 % at 2 s, met with the tolerance entered as 0.
2. Trip unit with a pickup band above the setting: i2t long-time element,
   band 1.05 to 1.20. Three elements: `curveMultiplesOf` entered as
   `setting` (not met at 10 s), as `pickupCurrent`, and not entered
   (Option 5b `missingInputs` at `pickupTolerance.curveMultiplesOf`); a
   fourth with a band that does not lie above the setting, which is not
   asked for the entry (rules 14.2; tests
   `a_band_above_the_setting_asks_what_the_curve_is_drawn_against` in
   the kernel and `the_curve_of_a_trip_unit_is_drawn_against_what_the_user_enters`
   through the layers).
3. Exclusion 7 with fastest points and a time tolerance: 920 s of
   `pointsLower` less 5 % is below 900 s, the check fails; with no
   tolerance it holds.
4. `pointsLower` slower than `points`: `value-out-of-range` at
   `function.curve.pointsLower`, Option 5b `invalidInputs`.
5. i2t curve with a time of 0 s: `value-out-of-range` at
   `function.curve.definiteTimeS`; the element is not treated as
   instantaneous.
6. Restraint characteristic of a single point (`value-out-of-range` at
   `function.restraint.points`) and of no point (missing input).
7. Voltage equal to a step of the restraint characteristic: the lower
   multiple is used.
8. Exclusion 6 claimed on a curve that is not extremely inverse, and on a
   definite time: `exclusion-not-applicable-to-element`, the element
   `Incomplete`.
9. Option 5b for an element that cannot operate within the test: definite
   time 1000 s, clearance 999, limiting time 900 s, the capability just
   before 900 s.
10. Equal ratios at several test times: the earliest test time is the
    limiting time.
11. Empty objects and lists as missing inputs: `timeTolerance` with both
    values not entered, a custom curve and a capability curve with no
    point.
12. No asynchronous resource in service behind an element under Option
    5b: the option is `notAvailable` in that configuration (rules 14.4),
    never met. Kernel test: `calc/curves/capability.rs`, the defect
    `NoneInService`.

*A generator for distance shapes other than a mho through the origin*,
and a case form that states `maxReachAtMta` and a reshaped characteristic
(rules 12). Kernel: `calc/distance`.

13. Load on an angle limit of the load region: offset mho with load
    encroachment, the load ray on the +R axis; the reach is that of the
    circle, 3.150 ohm, not 0.5 ohm.
14. Quadrilateral toward generation without reverse reach: evaluated,
    orientation `reversed`, reach 0, `characteristic-reshaped`.
15. Thin but valid polygon: accepted, no further Warning.
16. Circle that ends in the origin (`diameterAndOffset`, offset equal to
    minus the diameter): reach 0, `maxReachAtMta` 7.357 ohm.
17. The elements of `v07` on the limits of the standard's example: no
    direction stated with an offset mho (two rays, the smaller bound is
    reported); toward generation with an offset mho (no forward reach
    meets the limit); no direction stated with a mho through the origin.
18. Mho with blinders: the bound is found with the whole characteristic,
    `maxReachAtMta` with the circle alone.
19. No direction stated, equal reach both ways (square polygon): the
    orientation as entered decides.
20. Reach equal to the limit of a 21 element (polygon in primary ohms,
    limit 3 ohm): margin 0.0 %, not met. Kernel test:
    `reach_equal_to_the_limit_is_not_met_where_the_arithmetic_is_not_exact`.

*The voltage layer of a three-winding GSU wired into the engine* (rules
8.6). Kernel: `calc/xfmr/three_winding.rs`.

21. Three-winding GSU beyond its limit: `voltage-solution-not-converged`,
    the options with a calculated voltage `notAvailable`. A case hangs on
    the generator and the engine stopping at the same pass. Kernel test:
    `no_convergence_is_a_typed_error`.

## Cases that were asked for and are not written

- The Option 1b example of the standard with Z and X/R entered at three
  values of X/R: `m12`, `m14` and `m16` hold an entered X/R in a
  calculated voltage, and the mechanism self-test holds the three
  voltages.
- An impedance entered as R and X: `scope-d-common-hv-bus` holds such an
  entry in a calculated voltage.
- The lookups at exactly 500 MVA and 2.5 MVA, the accepted edges of the
  hard ranges, and one case for each range edge of a time-current or a
  distance field: whether a product is exactly an end of the curve hangs
  on its last binary place, and a case for each edge would repeat the
  tests that hold the field rules against the catalogue
  (`every_field_has_both_bounds_and_is_in_a_table_of_the_rules`,
  `hard_ranges_exclude_values_that_would_pass`) and the kernel tests of
  the ranges.
- The tie of an exclusion time check at a current equal to the lowest
  pickup: the limit of an option holds `sqrt(3)`, so an exact tie cannot
  be entered reliably. Kernel test:
  `a_current_equal_to_the_lowest_pickup_does_not_hold_a_check`.
- R-X plots of an element tested both ways and of clipped blinders: the
  case form does not compare plot points.
