# Fixture generators

The case files `scope-*.json` and `m01` to `m14` under
`crates/engine/tests/fixtures/cases/` are written by these scripts, not by
hand: `scope/gen.py` writes the scope plants and `m12` and `m14`,
`mechanism/gen.py` writes `m01` to `m11` and `m13`. A change made by hand in one of those files is lost the next time
the scripts run: change the plant or the calculation here instead.

The scripts are an implementation of the calculation that is independent
of the engine (Python, standard library only). They were written from
PRC-025-2 and `docs/architecture.md`.

```
python3 -I tools/fixtures/scope/gen.py <checkout>
python3 -I tools/fixtures/scope/selftest.py <checkout>
python3 -I tools/fixtures/mechanism/gen.py <checkout>
python3 -I tools/fixtures/mechanism/selftest.py
```

- `gen.py` writes the case files. Run on an unchanged checkout it leaves
  every file byte for byte as it is.
- `selftest.py` holds the calculation against the values printed in the
  worked examples of the standard and against the case files.

The older cases (`t`, `v`, `vb`) are kept by hand.
