"""Self-test of the calculation of the scope fixtures.

    python3 -I selftest.py <checkout>

Part A holds calc.py against numbers the rules print (docs/architecture.md,
sections 7, 8.5 and 14.3). Part B holds its formulas against the values the
standard prints for its worked examples (spec/examples). Part C compares
the case file scope-a-single-unit, the plant of those examples, with them.
Part D recalculates elements of the written case files by formulas written
out here, without calc.evaluate_element.
"""
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from calc import closed_form, operating_time, three_winding  # noqa: E402

SQ3 = math.sqrt(3.0)
checkout = sys.argv[1]
CASES = os.path.join(checkout, "crates", "engine", "tests", "fixtures", "cases")


def close(a, b, tol):
    assert abs(a - b) <= tol, (a, b, tol)


def r_x(z_percent, x_over_r):
    r = z_percent / 100.0 / math.sqrt(1.0 + x_over_r ** 2)
    return complex(r, r * x_over_r)


def element(case, eid):
    return case["expected"]["elements"][eid]


def load(name):
    return json.load(open(os.path.join(CASES, name + ".json")))


# ---------------------------------------------------------------- Part A
mw_n = 903 * 0.85
# 8.5: the standard's Option 1b example on the 903 MVA base: 0.999615.
close(closed_form(complex(700, 1.5 * mw_n) / 903.0, complex(0, 0.1214)), 0.999615, 5e-7)
# 7, worked 2x1: CTG 60 MVA 0.85 pf 50 MW, GSU-A 10 % on 150 MVA.
both = closed_form(complex(100, 1.5 * 102) / 150, complex(0, 0.10))
one = closed_form(complex(50, 1.5 * 51) / 150, complex(0, 0.10))
close(both, 0.95404, 5e-6)
close(one, 0.90552, 5e-6)
s_c = 1.15 * complex(50, 76.5)
close(abs(s_c), 105.10, 5e-3)
close((one * 13.8) ** 2 / abs(s_c), 1.4858, 5e-5)
close((both * 13.8) ** 2 / abs(s_c), 1.6493, 5e-5)
close(one * 13.8, 12.496, 5e-4)
close(both * 13.8, 13.166, 5e-4)
# 14.3: 3 x 40 MVA at 0.85 and 20 Mvar: 131.6 MVA, 3470 A at 21.905 kV; arithmetic 3690 A.
s = 120 * complex(0.85, math.sin(math.acos(0.85))) + complex(0, 20)
close(abs(s), 131.6, 0.05)
close(1000 * abs(s) / (SQ3 * 21.905), 3470, 1.0)
close(1000 * 120 / (SQ3 * 21.905) + 1000 * 20 / (SQ3 * 21.905), 3690, 1.0)
# IEEE very inverse at M = 2, time dial 3.
close(operating_time({"family": "ieeeVeryInverse", "timeDial": 3.0}, 2.0),
      3 * (19.61 / 3 + 0.491), 1e-12)
# 8.6: a three-winding GSU with equal units on w2 and w3 is, for one unit,
# a two-winding one of z2 + 2 z1; with the other out of service, of z12.
tw = {"z12": {"baseMva": 45.0, "entry": {"type": "zAndXOverR", "zPercent": 9.0, "xOverR": 30.0}},
      "z13": {"baseMva": 45.0, "entry": {"type": "zAndXOverR", "zPercent": 9.0, "xOverR": 30.0}},
      "z23": {"baseMva": 45.0, "entry": {"type": "zAndXOverR", "zPercent": 16.5, "xOverR": 30.0}}}
z12, z23 = r_x(9.0, 30.0), r_x(16.5, 30.0)
z1, z2 = (2 * z12 - z23) / 2.0, z23 / 2.0
flow = complex(38.0, 1.5 * 45 * 0.9)
v, _ = three_winding(tw, {"w2": flow, "w3": flow})
close(v["w2"], closed_form(flow / 45.0, z2 + 2 * z1), 1e-8)
close(v["w3"], v["w2"], 1e-12)
v, _ = three_winding(tw, {"w2": flow, "w3": 0j})
close(v["w2"], closed_form(flow / 45.0, z12), 1e-8)

# ---------------------------------------------------------------- Part B
ex = {}
for name in ("S1", "S2", "S3", "S4"):
    for e in json.load(open(os.path.join(checkout, "spec", "examples", name + ".json")))["examples"]:
        ex[e["id"]] = e["result"]["value"]
V, N, CTR, VTR = 345.0, 22 / 346.5, 5000.0, 200.0


def z_sec(v_kv, s, mta=85.0):
    z = v_kv ** 2 / abs(s)
    th = math.degrees(math.atan2(s.imag, s.real))
    return z * CTR / VTR / math.cos(math.radians(mta - th))


s1a = 1.15 * complex(700, 1.5 * mw_n)
vb = closed_form(complex(700, 1.5 * mw_n) / 903.0, complex(0, 0.1214))
s1c = 1.15 * complex(700, 827.4)
s14 = 1.15 * complex(700, 1.2 * mw_n)
s14b = 1.15 * complex(700, 440.7)
# The formulas of the rules against the printed values. Where the standard
# carries rounded intermediate values the difference is in the third or
# fourth digit; the tolerance says how far.
printed = [
    ("opt-1a", z_sec(0.95 * V * N, s1a), 5e-4),
    ("opt-1b-7b", z_sec(vb * V * N, s1a), 6e-3),
    ("opt-1c-7c", z_sec(21.76, s1c), 5e-3),
    ("opt-2a", 1000 * abs(s1a) / (SQ3 * 0.95 * V * N) / CTR, 5e-4),
    ("opt-2b", 1000 * abs(s1a) / (SQ3 * vb * V * N) / CTR, 8e-3),
    ("opt-2c", 1000 * abs(s1c) / (SQ3 * 21.76) / CTR, 9e-3),
    ("opt-3-6", 0.75 * V * N, 5e-4),
    ("opt-8a-9a", 1000 * abs(s1a) / (SQ3 * 0.95 * V * N) / CTR, 5e-4),
    ("opt-14a", (0.85 * V) ** 2 / abs(s14) * 400 / 2000
     / math.cos(math.radians(85 - math.degrees(math.atan2(s14.imag, s14.real)))), 5e-4),
    ("opt-15a-16a", 1000 * abs(s14) / (SQ3 * 0.85 * V) / 400, 1.5e-2),
    ("opt-15b-16b", 1000 * abs(s14b) / (SQ3 * 351.9) / 400, 5e-3),
]
for key, value, tol in printed:
    close(value, ex[key], tol)
# Hybrid, Options 7a and 10: the unit with 3 x 40 MVA at 0.85 and 20 Mvar.
sh = s1a + 1.30 * (120 * complex(0.85, math.sin(math.acos(0.85))) + complex(0, 20))
close(z_sec(0.95 * V * N, sh), ex["opt-7a-10"], 1e-2)

# ---------------------------------------------------------------- Part C
a = load("scope-a-single-unit")
g21, g51 = element(a, "r-g1-21")["options"], element(a, "r-g1-51v")["options"]
l51, l67 = element(a, "r-gsu-l-51")["options"], element(a, "r-gsu-l-67")["options"]
h21, h51 = element(a, "r-gsu-h-21")["options"], element(a, "r-gsu-h-51")["options"]
table = [
    # option, the fixture, the standard, equal as printed
    ("1a", g21["1a"]["limitInSettingUnit"], ex["opt-1a"], True),
    ("1b", g21["1b"]["limitInSettingUnit"], ex["opt-1b-7b"], False),
    ("1c", round(g21["1c"]["limitInSettingUnit"] + 0.0005, 2), ex["opt-1c-7c"], True),
    ("2a", g51["2a"]["limitSecondary"], ex["opt-2a"], True),
    ("2b", g51["2b"]["limitSecondary"], ex["opt-2b"], False),
    ("2c", g51["2c"]["limitSecondary"], ex["opt-2c"], False),
    ("8a", l51["8a"]["limitSecondary"], ex["opt-8a-9a"], True),
    ("9a", l67["9a"]["limitSecondary"], ex["opt-8a-9a"], True),
    ("8b", l51["8b"]["limitSecondary"], ex["opt-8b-9b"], False),
    ("8c", l51["8c"]["limitSecondary"], ex["opt-8c-9c"], False),
    ("15a", h51["15a"]["limitSecondary"], ex["opt-15a-16a"], False),
]
print("scope-a-single-unit against spec/examples (relay quantities)")
for option, ours, theirs, same in table:
    print(f"  Option {option}: fixture {ours}, standard {theirs}")
    assert (abs(ours - theirs) < 1e-9) == same, option
    close(ours, theirs, 0.02)
# Option 14a: the same limit in primary ohms. The standard's relay has a
# 2000:1 voltage transformer and prints 12.928 ohm at the load angle.
close(h21["14a"]["limit"], (0.85 * V) ** 2 / abs(s14), 5e-5)
close(h21["14a"]["limit"] * 400 / 2000, 12.928, 5e-4)

# ---------------------------------------------------------------- Part D
# scope-f-2x1, the 21 of CTG1: CTG 61 MVA 0.85 pf 50 MW; GSU-A 8 % at
# X/R 40 on 90 MVA, 138/13.8 kV; CT 4000/5, VT 14400/120; the reach in
# secondary ohms as the fixture states it, at 80 degrees.
f = load("scope-f-2x1")
e = element(f, "r-ctg1-21")
z = r_x(8.0, 40.0)
n = 61 * 0.85
v_both = closed_form(complex(100, 1.5 * 2 * n) / 90.0, z) * 13.8
v_one = closed_form(complex(50, 1.5 * n) / 90.0, z) * 13.8
s_c = 1.15 * complex(50, 1.5 * n)
theta = math.degrees(math.atan2(s_c.imag, s_c.real))
reach = e["settings"]["reach"]["relaySecondary"]
rho = reach * 120 / 800 * math.cos(math.radians(80 - theta))
for v_kv, cid, option in ((0.95 * 13.8, "ctg1+ctg2", "1a"), (v_both, "ctg1+ctg2", "1b"),
                          (v_one, "ctg1", "1b")):
    out = [o for o in e["options"][option]["outcomes"] if o["configurationId"] == cid][0]
    limit = v_kv ** 2 / abs(s_c)
    close(out["voltageKv"], v_kv, 5e-4)
    close(out["limit"], limit, 5e-5)
    close(out["marginPercent"], 100 * (limit - rho) / limit, 5e-2)
    close(out["load"]["sMva"], abs(s_c), 5e-3)
    close(out["load"]["angleDeg"], theta, 5e-3)
    assert out["met"] == (rho < limit)
# Every element of a scope plant is compliant; the reach that fails is in
# the mechanism case m14.
assert e["status"] == "compliant" and e["governingOption"] == "1a"
# The tie line under Option 16a with the 2x1 in service: 0.85 x 138 kV.
e = element(f, "r-tie-67")["options"]["16a"]
s_c = 1.15 * complex(152, 1.2 * (2 * n + 66 * 0.85))
close(e["limit"], 1000 * abs(s_c) / (SQ3 * 0.85 * 138), 5e-2)
close(e["marginPercent"], 100 * (4.0 * 400 / (1000 * abs(s_c) / (SQ3 * 0.85 * 138)) - 1), 5e-2)

# scope-g, Option 11 at the main transformer: 40 x 3 MVA at 0.95, 20 Mvar
# of reactive devices, 230 x 34.5 / 253 kV; pickup 4.3 A on 4000/5.
for name in ("scope-g-asynchronous-one-symbol", "scope-g-asynchronous-by-feeder"):
    g = load(name)
    e = element(g, "r-mt-l-51")["options"]["11"]
    v_kv = 230 * 34.5 / 253
    s_c = 1.30 * complex(120 * 0.95, 120 * math.sin(math.acos(0.95)) + 20)
    close(e["outcomes"][0]["voltageKv"], v_kv, 5e-4)
    close(e["limit"], 1000 * abs(s_c) / (SQ3 * v_kv), 5e-2)
    close(e["marginPercent"], 100 * (4.3 * 800 / (1000 * abs(s_c) / (SQ3 * v_kv)) - 1), 5e-2)
    # Option 18 on the high-voltage side: 1.0 x 230 kV, no reactive device
    # is left out, pickup 4.0 A on 600/5.
    e = element(g, "r-mt-h-51")["options"]["18"]
    close(e["limit"], 1000 * abs(s_c) / (SQ3 * 230), 5e-2)
# By feeder: Option 5a of feeder 1, 14 x 3 MVA at 0.95 and 1.0 x 31.364 kV.
e = element(g, "r-f1-51")["options"]["5a"]
close(e["limit"], 1000 * 1.30 * 42 / (SQ3 * 230 * 34.5 / 253), 5e-2)
# Option 6 of feeder 1: 75 % of that voltage on a 300:1 voltage transformer.
e = element(g, "r-f1-51v")["options"]["6"]
close(e["limit"], 0.75 * 230 * 34.5 / 253, 5e-4)
close(e["limitSecondary"], 0.75 * 230 * 34.5 / 253 * 1000 / 300, 5e-3)

# scope-e, the 51 on the high-voltage side of GSU 2, CT 800/5:
# Unit 2 96 MVA 0.85 pf 78 MW at 0.85 x 115 kV; pickup 6.0 A secondary.
# The programmed and the installed ratio agree in a scope plant.
e5 = load("scope-e-separate-interconnections")
e = element(e5, "r-gsu2-h-51")
s_c = 1.15 * complex(78, 1.2 * 96 * 0.85)
limit = 1000 * abs(s_c) / (SQ3 * 0.85 * 115)
close(e["options"]["15a"]["limit"], limit, 5e-2)
assert e["settings"]["pickup"] == {"relaySecondary": 6.0, "actualPrimary": 960.0,
                                   "programmedPrimary": 960.0}
close(e["options"]["15a"]["marginPercent"], 100 * (960 / limit - 1), 5e-2)
assert e["options"]["15a"]["met"] and limit < 960
assert e["diagnostics"] == []

# scope-h-hybrid-shared-bus, Option 8a with 11 at the GSU, both in service:
# G1 62 MVA 0.85 pf 50 MW, storage 8 x 2.5 MVA at 0.9; 0.95 x 13.8 kV.
h = load("scope-h-hybrid-shared-bus")
e = element(h, "r-gsu-l-51")["options"]["8a+11"]
s_c = (1.15 * complex(50, 1.5 * 62 * 0.85)
       + 1.30 * 20 * complex(0.9, math.sin(math.acos(0.9))))
close(e["limit"], 1000 * abs(s_c) / (SQ3 * 0.95 * 13.8), 5e-2)
close(e["outcomes"][0]["load"]["pMw"], s_c.real, 5e-3)
close(e["outcomes"][0]["load"]["qMvar"], s_c.imag, 5e-3)

# scope-a, the UAT: 60 MVA at 22 kV, measured 1150 A; CT 3000/5.
e = element(a, "r-uat-51")["options"]
close(e["13a"]["limit"], 1.5 * 60000 / (SQ3 * 22), 5e-2)
close(e["13b"]["limit"], 1.5 * 1150, 5e-2)

# scope-three-winding-gsu-two-units, Option 1b at G1: 45 MVA 0.9 pf 38 MW.
t = load("scope-three-winding-gsu-two-units")
e = element(t, "r-g1-21")["options"]["1b"]["outcomes"]
flow = complex(38.0, 1.5 * 45 * 0.9)
close(e[0]["voltageKv"], closed_form(flow / 45.0, z2 + 2 * z1) * 230 * 13.8 / 230, 5e-4)
close(e[1]["voltageKv"], closed_form(flow / 45.0, z12) * 230 * 13.8 / 230, 5e-4)
# m16, the hybrid plant with a field-forcing simulation (rules 8.7 and
# 9.4; owner, 2026-12-24). G1 62 MVA 0.85 pf 50 MW and the storage 8 x
# 2.5 MVA at 0.9 on one generator bus; results on the generator bus of
# 46 Mvar at 13.25 kV for both in service, of 12.42 kV with 0 Mvar and
# 0 MW for the storage alone, and of 13.1 kV for every other
# configuration.
m = load("m16-hybrid-pairs-with-a-simulated-option")
rows = {r["configurationId"]: r for r in element(m, "r-gsu-l-51")["options"]["8c+11"]["outcomes"]}
part = 1.30 * 20 * complex(0.9, math.sin(math.acos(0.9)))
# Both in service: the simulated Mvar at 115 % and the asynchronous part.
s_c = complex(1.15 * 50, 1.15 * 46.0) + part
close(rows["g1+bess"]["load"]["qMvar"], s_c.imag, 5e-3)
close(rows["g1+bess"]["limit"], 1000 * abs(s_c) / (SQ3 * 13.25), 5e-2)
# The storage alone: the asynchronous part alone at the simulated voltage;
# the simulated Mvar is not added.
close(rows["bess"]["load"]["pMw"], part.real, 5e-3)
close(rows["bess"]["load"]["qMvar"], part.imag, 5e-3)
close(rows["bess"]["limit"], 1000 * abs(part) / (SQ3 * 12.42), 5e-2)
# The result used for the storage alone started from 0 MW, below the
# Real Power of G1: it is checked against the sum of the configuration.
for node in m["project"]["nodes"]:
    for stated in node["component"].get("elements", []):
        alone = [s for s in stated["simulations"] if s["configurationId"] == "bess"]
        assert [(s["maxMvar"], s["initialMw"]) for s in alone] == [(0.0, 0.0)], stated["id"]
assert rows["g1+bess"]["governing"] and not rows["bess"]["governing"]
for pair in ("7c+10", "8c+11", "9c+12", "14b+17", "15b+18", "16b+19"):
    assert any(pair in e["options"] and e["options"][pair]["availability"] == "available"
               for e in m["expected"]["elements"].values()), pair
print("selftest passed")
