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
```

- `gen.py` writes the case files. Run on an unchanged checkout it leaves
  every file byte for byte as it is.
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
