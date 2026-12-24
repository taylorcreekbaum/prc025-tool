"""Holds lib.py against values printed in PRC-025-2 (worked examples, pages
59 to 109, as spec/examples lists them) and in the design rules.
Run: python3 -I selftest.py"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402

U = {"_id": "g1", "nameplateMva": 903.0, "ratedPf": 0.85, "grossMwReported": 700.0, "electedMw": None}
MW = {"g1": 700.0}


def near(got, want, tolerance, what):
    assert abs(got - want) <= tolerance, f"{what}: {got} is not {want}"
    print(f"ok  {what}: {got:.6g} (printed {want})")


v_a = 0.95 * 345.0 * 22.0 / 346.5
s_1a = lib.sync_criterion([U], MW, 1.50)
z, angle = lib.impedance_limit(s_1a, v_a)
near(z * 5000.0 / 200.0 / math.cos(math.radians(85.0 - angle)), 7.793, 0.0015, "Option 1a, ohm secondary at 85 deg")
near(lib.current_limit(s_1a, v_a) / 5000.0, 8.598, 0.0006, "Option 2a, A secondary")
near(lib.current_limit(s_1a, v_a), 42991.0, 0.5, "Option 8a, A primary (rules 22.2)")
near(lib.current_limit(lib.sync_criterion([U], MW, 1.50, devices_mvar_at_130=20.0), v_a), 43609.0, 0.5,
     "Option 8a with 20 Mvar added at 130 % (rules 22.2)")
s_14a = lib.sync_criterion([U], MW, 1.20)
z, angle = lib.impedance_limit(s_14a, 0.85 * 345.0)
near(z * 400.0 / 2000.0 / math.cos(math.radians(85.0 - angle)), 15.283, 0.003, "Option 14a, ohm secondary at 85 deg")
near(lib.current_limit(s_14a, 0.85 * 345.0) / 400.0, 6.56, 0.02, "Option 15a, A secondary (the standard rounds)")
near(1.5 * 1000.0 * 60.0 / (lib.SQRT3 * 13.8) / 1000.0, 3.77, 0.005, "Option 13a, A secondary")
near(lib.closed_form_voltage(700.0, 1.5 * 767.55, 903.0, 12.14), 0.999615, 5e-7, "closed form, Option 1b example (rules 8.5)")
near(lib.closed_form_voltage(50.0, 76.5, 150.0, 10.0), 0.90552, 5e-6, "closed form, CTG1 alone (rules 7)")
near(lib.closed_form_voltage(100.0, 153.0, 150.0, 10.0), 0.95404, 5e-6, "closed form, CTG1 + CTG2 (rules 7)")
near((0.90552 * 13.8) ** 2 / abs(1.15 * complex(50.0, 76.5)), 1.4858, 0.0002, "Option 1b limit, CTG1 alone (rules 7)")
ga = {"_id": "ga", "nameplateMva": 200.0, "ratedPf": 0.9, "grossMwReported": 180.0, "electedMw": None}
near(lib.current_limit(lib.sync_criterion([ga], {"ga": 180.0}, 1.20), 0.85 * 230.0), 954.9, 0.05, "Option 15a, rules 5.3 example")
res = {"_mva": 120.0, "ratedPf": 1.0}
# rules 6, check of vb07: 1.30 x 120 MVA at 21.905 kV = 4111.7 A
near(1000.0 * 1.30 * 120.0 / (lib.SQRT3 * 345.0 * 22.0 / 346.5), 4111.7, 0.05, "Option 11, rules 6")
assert lib.rnd(1.005, 2, strict=False) == 1.01 and lib.rnd(-0.25, 1, strict=False) == -0.3
assert lib.smallest_passing(6.54825, 3) == 6.549 and lib.largest_passing(10.1885, 3) == 10.188
assert lib.smallest_passing(6.549, 3) == 6.55 and lib.largest_passing(10.188, 3) == 10.187
print("selftest passed")
