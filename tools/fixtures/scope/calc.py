"""Expected results of the scope fixtures, part 2: voltages (section 8),
criteria and limits (section 9.4), comparison, bound in the unit of the
setting and verdict (section 10), settings through programmed and installed
ratios (section 11), the mho through the origin (section 12), the 51V
elements (section 13), Option 5b (section 14), and the keys of the basis
record of an element (section 22).

Written from docs/architecture.md and PRC-025-2, Attachment 1, Table 1.
"""
import cmath
import math

from rules import SQ3, Net, derive, q, rnd, setting_decimals
import configs

# Derived cells (section 9.2), by application and column.
CELLS = {
    "syncGenerator": {"21": ["1a", "1b", "1c"], "oc": ["2a", "2b", "2c"],
                      "67": ["2a", "2b", "2c"], "51V-C": ["3"]},
    "asyncGenerator": {"21": ["4"], "oc": ["5a", "5b"], "67": ["5a", "5b"], "51V-C": ["6"]},
    "gsuSync": {"21": ["7a", "7b", "7c"], "oc": ["8a", "8b", "8c"],
                "67": ["9a", "9b", "9c"], "51V-C": ["3"]},
    "gsuAsync": {"21": ["10"], "oc": ["11"], "67": ["12"], "51V-C": ["6"]},
    "gsuHybrid": {"21": ["7a+10", "7b+10", "7c+10"], "oc": ["8a+11", "8b+11", "8c+11"],
                  "67": ["9a+12", "9b+12", "9c+12"], "51V-C": ["3"]},
    "uat": {"21": [], "oc": ["13a", "13b"], "67": ["13a", "13b"], "51V-C": []},
    "interconnectionSync": {"21": ["14a", "14b"], "oc": ["15a", "15b"],
                            "67": ["16a", "16b"], "51V-C": []},
    "interconnectionAsync": {"21": ["17"], "oc": ["18"], "67": ["19"], "51V-C": []},
    "interconnectionHybrid": {"21": ["14a+17", "14b+17"], "oc": ["15a+18", "15b+18"],
                              "67": ["16a+19", "16b+19"], "51V-C": []},
}
TABLE_ORDER = ["1a", "1b", "1c", "2a", "2b", "2c", "3", "4", "5a", "5b", "6",
               "7a", "7b", "7c", "8a", "8b", "8c", "9a", "9b", "9c", "10", "11", "12",
               "13a", "13b", "14a", "14b", "15a", "15b", "16a", "16b", "17", "18", "19"]
CALCULATED_VOLTAGE = ("1b", "2b", "7b", "8b", "9b")
SIMULATED_GENERATOR = ("1c", "2c", "7c", "8c", "9c")
SIMULATED_LINE = ("14b", "15b", "16b")
AT_095 = ("1a", "2a", "7a", "8a", "9a")
AT_100_CHAIN = ("3", "4", "5a", "5b", "6", "10", "11", "12")
AT_085_LOCATION = ("14a", "15a", "16a")
AT_100_LOCATION = ("17", "18", "19")


# A setting equal to its limit (architecture 10.2): a margin whose magnitude
# is below 1e-10 % is 0, and the option is not met, whatever the order of
# the floating-point operations.
EQUAL_PERCENT = 1e-10


def settled(margin):
    """The margin with the rule on equality applied."""
    return 0.0 if abs(margin) < EQUAL_PERCENT else margin


def relay_type(element):
    f = element["function"]
    if f["type"] == "distance":
        return "21"
    if f["type"] == "voltageRestrained":
        return "51V-R"
    if f["type"] == "voltageControlled":
        return "51V-C"
    directional = element["direction"] != "nonDirectional"
    if f["kind"] == "instantaneous50":
        return "67" if directional else "50"
    assert f["kind"] == "time51"
    return "67" if directional else "51"


def column(kind):
    return {"21": "21", "50": "oc", "51": "oc", "51V-R": "oc", "67": "67", "51V-C": "51V-C"}[kind]


def precision_rank(option):
    first = option.split("+")[0]
    if first in ("13b", "5b") or first.endswith("b"):
        return 2
    return 3 if first.endswith("c") else 1


def nearest_row(kind, application, element):
    """Whether the evaluated cell is a row written for another relay type
    (section 9.2, table of those rows)."""
    interconnection = application.startswith("interconnection")
    if kind == "67" and application in ("syncGenerator", "asyncGenerator", "uat"):
        return True
    if kind == "51V-R" and (application in ("gsuSync", "gsuAsync", "gsuHybrid", "uat")
                            or interconnection):
        return True
    if kind == "51V-C" and application in ("gsuSync", "gsuAsync", "gsuHybrid"):
        return True
    f = element["function"]
    return (interconnection and f["type"] == "overcurrent"
            and f["kind"] == "instantaneous50")


# --------------------------------------------------------------------------
# Units and transformers
# --------------------------------------------------------------------------
def unit_data(net, unit):
    c = net.comp(unit)
    if c["type"] == "syncGenerator":
        mw_b = c["electedMw"] if c["electedMw"] is not None else c["grossMwReported"]
        return {"sync": True, "mwB": mw_b, "mwN": c["nameplateMva"] * c["ratedPf"]}
    mva = c["unitMva"] * c["unitCount"]
    if c["reportedMva"] is not None:
        mva = max(mva, c["reportedMva"])
    pf = c["ratedPf"]
    return {"sync": False, "mvaB": mva, "pf": pf, "p": mva * pf,
            "q": mva * math.sin(math.acos(pf))}


def impedance_pu(entry_holder):
    """R + jX in per unit on `baseMva` of the entry (section 8.4)."""
    entry = entry_holder["entry"]
    if entry["type"] == "rAndX":
        return complex(entry["rPercent"], entry["xPercent"]) / 100.0
    if entry["type"] == "zAndXOverR":
        z, x_over_r = entry["zPercent"] / 100.0, entry["xOverR"]
        r = z / math.sqrt(1.0 + x_over_r ** 2)
        return complex(r, r * x_over_r)
    assert entry["type"] == "zOnly" and entry["resistance"]["type"] == "pureReactance"
    return complex(0.0, entry["zPercent"] / 100.0)


def flow(net, units):
    """P + jQ in MVA leaving the low-voltage terminals: the flow of the
    units of the calculation that are in service (section 8.5)."""
    p = qq = 0.0
    for unit in units:
        u = unit_data(net, unit)
        if u["sync"]:
            p += u["mwB"]
            qq += 1.5 * u["mwN"]
        else:
            p += u["p"]
            qq += u["q"]
    return complex(p, qq)


def closed_form(s_pu, z_pu, v_hs=0.85):
    a = s_pu * z_pu.conjugate()
    t = 2.0 * a.real + v_hs ** 2
    under = t * t - 4.0 * abs(a) ** 2
    # A voltage only when the value under the square root exceeds one part
    # in a million of the first square (section 8.5).
    assert under > 1.0e-6 * t * t, "voltage solution infeasible"
    return math.sqrt((t + math.sqrt(under)) / 2.0)


def three_winding(component, flows, v_g=0.85):
    """|V| in per unit at windings w2 and w3 (section 8.6); `flows` in MVA
    by winding. Returns the magnitudes and the number of passes."""
    base = component["z12"]["baseMva"]
    z12 = impedance_pu(component["z12"]) * base / component["z12"]["baseMva"]
    z13 = impedance_pu(component["z13"]) * base / component["z13"]["baseMva"]
    z23 = impedance_pu(component["z23"]) * base / component["z23"]["baseMva"]
    z1 = (z12 + z13 - z23) / 2.0
    z2 = (z12 + z23 - z13) / 2.0
    z3 = (z13 + z23 - z12) / 2.0
    s = {"w2": flows["w2"] / base, "w3": flows["w3"] / base}
    zk = {"w2": z2, "w3": z3}
    v = {"w2": complex(0.95, 0.0), "w3": complex(0.95, 0.0)}
    for passes in range(1, 201):
        i = {k: (s[k] / v[k]).conjugate() for k in v}
        v0 = v_g + z1 * (i["w2"] + i["w3"])
        new = {k: v0 + zk[k] * i[k] for k in v}
        done = all(abs(new[k] - v[k]) < 1e-9 for k in v)
        v = new
        if done:
            return {k: abs(v[k]) for k in v}, passes
    raise AssertionError("voltage solution not converged")


# --------------------------------------------------------------------------
# Settings (section 11)
# --------------------------------------------------------------------------
class Ratios:
    def __init__(self, net, relay, element, d):
        inputs = {i["id"]: i["config"] for i in relay["inputs"]}
        assert len(element["currentInputs"]) == 1
        self.current_input = element["currentInputs"][0]
        cur = inputs[self.current_input]
        assert len(d["cutDeviceIds"]) == 1
        self.ct_id = d["cutDeviceIds"][0]
        ct = net.comp(self.ct_id)
        assert ct["connection"] == "wye" and cur["ctConnection"] == "wye"
        self.ctr_p = cur["ctPrimaryA"] / cur["ctSecondaryA"]
        self.ctr_i = ct["primaryA"] / ct["secondaryA"]
        self.ct = ct
        self.cur = cur
        self.ct_mismatch = abs(self.ctr_p - self.ctr_i) > 1e-6 * max(self.ctr_p, self.ctr_i)
        self.i_ct = cur["ratedCurrentA"] if cur["ratedCurrentA"] is not None else cur["ctSecondaryA"]
        self.rated_entered = cur["ratedCurrentA"] is not None
        self.i_n = cur["nominalCurrentA"]
        self.vtr_p = self.vtr_i = None
        self.vt_mismatch = False
        if d["vt"] is not None:
            vin = inputs[element["voltageInput"]]
            vt = net.comp(d["vt"])
            self.vt = vt
            self.vtr_p = vin["vtRatio"]
            self.vtr_i = vt["ratioPrimary"] / vt["ratioSecondary"]
            self.vt_mismatch = abs(self.vtr_p - self.vtr_i) > 1e-6 * max(self.vtr_p, self.vtr_i)
            assert vin["nominalVoltageBasis"] == "lineToLine"
            self.v_n = (vin["nominalVoltage"] if vin["nominalVoltageForm"] == "secondaryVolts"
                        else 1000.0 * vin["nominalVoltage"] / self.vtr_p)
        self.i_base = None
        if relay["baseCurrentA"] is not None:
            self.i_base = relay["baseCurrentA"]
        elif relay["baseMva"] is not None and relay["baseKv"] is not None:
            self.i_base = 1000.0 * relay["baseMva"] / (SQ3 * relay["baseKv"])
        self.z_base = None
        if relay["baseMva"] is not None and relay["baseKv"] is not None:
            self.z_base = relay["baseKv"] ** 2 / relay["baseMva"]

    # Step 1: entered value to relay terminals, programmed values only.
    def secondary(self, x, unit):
        if unit in ("secondaryAmps", "secondaryOhms", "secondaryVoltsLineToLine"):
            return x
        if unit == "primaryAmps":
            return x / self.ctr_p
        if unit == "multipleOfCtRating":
            return x * self.i_ct
        if unit == "multipleOfNominal":
            return x * self.i_n
        if unit == "perUnitOfBase":
            return x * self.i_base / self.ctr_p
        if unit == "percentOfBase":
            return x / 100.0 * self.i_base / self.ctr_p
        if unit == "primaryOhms":
            return x * self.ctr_p / self.vtr_p
        if unit == "perUnit":
            return x * self.z_base * self.ctr_p / self.vtr_p
        if unit == "percent":
            return x / 100.0 * self.z_base * self.ctr_p / self.vtr_p
        if unit == "secondaryVoltsLineToNeutral":
            return SQ3 * x
        if unit == "primaryKvLineToLine":
            return 1000.0 * x / self.vtr_p
        if unit == "perUnitOfNominal":
            return x * self.v_n
        if unit == "percentOfNominal":
            return x / 100.0 * self.v_n
        raise KeyError(unit)

    # Step 2: relay terminals to primary; installed, or programmed.
    def primary(self, sec, quantity, installed=True):
        ctr = self.ctr_i if installed else self.ctr_p
        vtr = self.vtr_i if installed else self.vtr_p
        if quantity == "current":
            return sec * ctr
        if quantity == "voltage":
            return sec * vtr / 1000.0
        return sec * vtr / ctr

    def to_secondary(self, primary, quantity):
        if quantity == "current":
            return primary / self.ctr_i
        if quantity == "voltage":
            return primary * 1000.0 / self.vtr_i
        return primary * self.ctr_i / self.vtr_i


TESTED = {  # relay type -> (id of the setting, field, unit field, quantity, limit unit, secondary unit)
    "21": ("reach", "reach", "unit", "impedance", "ohmPrimary", "ohmSecondary"),
    "50": ("pickup", "pickup", "unit", "current", "aPrimary", "aSecondary"),
    "51": ("pickup", "pickup", "unit", "current", "aPrimary", "aSecondary"),
    "67": ("pickup", "pickup", "unit", "current", "aPrimary", "aSecondary"),
    "51V-R": ("pickup", "pickup", "unit", "current", "aPrimary", "aSecondary"),
    "51V-C": ("controlVoltage", "controlVoltage", "voltageUnit", "voltage", "kv",
              "vSecondaryLineToLine"),
}


# --------------------------------------------------------------------------
# Time curves and Option 5b (section 14)
# --------------------------------------------------------------------------
def operating_time(curve, m):
    td = curve["timeDial"]
    family = curve["family"]
    if family == "ieeeModeratelyInverse":
        return td * (0.0515 / (m ** 0.02 - 1.0) + 0.114)
    if family == "ieeeVeryInverse":
        return td * (19.61 / (m ** 2 - 1.0) + 0.491)
    if family == "ieeeExtremelyInverse":
        return td * (28.2 / (m ** 2 - 1.0) + 0.1217)
    if family == "iecStandardInverse":
        return td * 0.14 / (m ** 0.02 - 1.0)
    if family == "iecVeryInverse":
        return td * 13.5 / (m - 1.0)
    if family == "iecExtremelyInverse":
        return td * 80.0 / (m ** 2 - 1.0)
    raise KeyError(family)


def capability_multiple_before(curve, tau):
    """The multiple just before `tau` of a curve read as a step."""
    assert curve["interpolation"] == "step"
    points = curve["points"]
    assert points[0]["timeS"] == 0.0 and curve["reference"].strip()
    for a, b in zip(points, points[1:]):
        assert b["timeS"] > a["timeS"] and b["multiple"] <= a["multiple"]
    assert all(p["multiple"] >= 1.0 for p in points)
    multiple = points[0]["multiple"]
    for point in points:
        if point["timeS"] < tau:
            multiple = point["multiple"]
    return multiple


def option_5b(net, element, pickup_primary, resources, reactive, voltage_kv):
    """Clearance of Option 5b with the vector and the arithmetic sum
    (sections 14.2 to 14.4); `None` where an input is not entered."""
    f = element["function"]
    tolerance = element["pickupTolerance"]
    if tolerance is None:
        return None
    if tolerance["type"] == "percent":
        if tolerance["minusPercent"] is None:
            return None
        i_low = pickup_primary * (1.0 - tolerance["minusPercent"] / 100.0)
    else:
        if tolerance["noTripMultiple"] is None:
            return None
        # A band above the setting needs the entry `curveMultiplesOf`
        # (rules 14.2); no plant of this generator has such an element.
        assert tolerance["noTripMultiple"] <= 1.0
        i_low = pickup_primary * tolerance["noTripMultiple"]
    delayed = not (f["type"] == "overcurrent" and f["kind"] == "instantaneous50")
    curve = f.get("curve")
    time_tolerance = element["timeTolerance"]
    if delayed:
        if curve is None or time_tolerance is None:
            return None
        if time_tolerance["minusPercent"] is None or time_tolerance["minusSeconds"] is None:
            return None
    curves = []
    for unit in resources:
        capability = net.comp(unit)["capabilityCurve"]
        if capability is None:
            return None
        curves.append(capability)
    taus = sorted({p["timeS"] for c in curves for p in c["points"] if p["timeS"] > 0.0} | {900.0})

    def i_op(tau):
        if not delayed:
            delay = 0.0 if curve is None else curve["definiteTimeS"]
            assert delay == 0.0
            return i_low
        needed = (tau + time_tolerance["minusSeconds"]) / (1.0 - time_tolerance["minusPercent"] / 100.0)
        lo, hi = 1.0, 1.0e6
        if operating_time(curve, hi) > needed:
            return math.inf
        for _ in range(200):
            mid = (lo + hi) / 2.0
            if operating_time(curve, mid) > needed:
                lo = mid
            else:
                hi = mid
        return i_low * lo

    mvar = sum(net.comp(r)["ratedMvar"] for r in reactive)
    results = {}
    for name in ("vector", "arithmetic"):
        worst = None
        for tau in taus:
            arithmetic = sum(1000.0 * mvar_k / (SQ3 * voltage_kv) for mvar_k in
                             [net.comp(r)["ratedMvar"] for r in reactive])
            vector = complex(0.0, mvar)
            for unit, capability in zip(resources, curves):
                u = unit_data(net, unit)
                m = capability_multiple_before(capability, tau)
                arithmetic += m * 1000.0 * u["mvaB"] / (SQ3 * voltage_kv)
                vector += m * u["mvaB"] * complex(u["pf"], math.sin(math.acos(u["pf"])))
            i_vector = 1000.0 * abs(vector) / (SQ3 * voltage_kv)
            i_cap = i_vector if name == "vector" else arithmetic
            ratio = i_op(tau) / i_cap
            if worst is None or ratio < worst[0]:
                worst = (ratio, tau, arithmetic, i_vector)
        clearance = min(100.0 * (worst[0] - 1.0), 999.0)
        results[name] = {"clearance": clearance, "limitingTimeS": worst[1],
                         "arithmetic": worst[2], "vector": worst[3]}
    return results


# --------------------------------------------------------------------------
# One element
# --------------------------------------------------------------------------
def restraint_multiple(points, v):
    """Piecewise linear through the points, the first and the last multiple
    held outside them, at a step the lower multiple (section 13.1)."""
    pts = [(p["voltagePu"], p["multiple"]) for p in points]
    if v <= pts[0][0]:
        return min(m for x, m in pts if x == pts[0][0])
    if v >= pts[-1][0]:
        return pts[-1][1] if v > pts[-1][0] else min(m for x, m in pts if x == pts[-1][0])
    best = None
    for (x0, m0), (x1, m1) in zip(pts, pts[1:]):
        if x0 == x1:
            if v == x0:
                best = min(m0, m1) if best is None else min(best, m0, m1)
            continue
        if x0 <= v <= x1:
            m = m0 + (m1 - m0) * (v - x0) / (x1 - x0)
            best = m if best is None else min(best, m)
    return best


def evaluate_element(net, generated, relay_id, element, register_order, input_order):
    relay = net.comp(relay_id)
    d = derive(net, relay_id, element)
    kind = relay_type(element)
    application = d["application"]
    cell = CELLS[application][column(kind)]
    assert cell, f"{element['id']}: no criterion of Table 1"
    assert element["enabled"] and element["exclusion"] is None and element["elementOverride"] is None
    behind = d["unitsBehind"]
    f = element["function"]
    ratios = Ratios(net, relay, element, d)
    setting_id, field, unit_field, quantity, limit_unit, secondary_unit = TESTED[kind]
    entered, entered_unit = f[field], f[unit_field]
    relay_secondary = ratios.secondary(entered, entered_unit)
    actual = ratios.primary(relay_secondary, quantity)
    programmed = ratios.primary(relay_secondary, quantity, installed=False)
    uses_vt = kind in ("21", "51V-R", "51V-C")

    out = {}
    basis = set()
    diagnostics = []  # (severity rank, code)
    flags = {"calculated": [], "calcVoltage": False, "simulation": False,
             "fieldForcing": False, "simWithoutConfiguration": False}

    # Relevant units and configurations (section 7, items 7 and 8).
    relevant = list(behind)
    if any(part in CALCULATED_VOLTAGE for option in cell for part in option.split("+")):
        relevant = [u for u in net.units() if u in behind or u in d["calcUnits"]]
    configurations = []
    if application != "uat":
        configurations = configs.element_configurations(net, generated, behind, relevant)

    if kind == "21":
        assert f["shape"] == "mho" and f["offset"] == 0.0 and f["polygon"] == []
        assert f["loadEncroachment"] is None and f["blinders"] is None
        assert element["direction"] == "towardTransmission"
        mta = f["mtaDeg"]

    reactive = d["reactiveDevices"]
    reactive_mvar = sum(net.comp(r)["ratedMvar"] for r in reactive)

    def criterion(option, config, q_sim=None):
        """S_c of section 9.4 for the units of B in service."""
        first = option.split("+")[0]
        factor = 1.2 if first in AT_085_LOCATION else 1.5
        in_b = [u for u in config["inService"] if u in behind]
        ps = qs = pa = qa = 0.0
        any_async = False
        any_sync = False
        for unit in in_b:
            u = unit_data(net, unit)
            if u["sync"]:
                any_sync = True
                ps += u["mwB"]
                qs += factor * u["mwN"]
            else:
                any_async = True
                pa += u["p"]
                qa += u["q"]
        if q_sim is not None and any_sync:
            # The simulated Reactive Power is that of the synchronous units
            # in service. In a configuration of a hybrid application with
            # the resources alone it is not added: the criterion is the
            # asynchronous part at the simulated voltage (sections 8.7 and
            # 9.4; owner, 2026-12-24).
            qs = q_sim
        if reactive:
            # Synchronous only behind with reactive devices: not in these plants.
            assert any_async, "reactive devices behind synchronous units only"
            qa += reactive_mvar
        return 1.15 * complex(ps, qs) + 1.30 * complex(pa, qa), any_sync, any_async

    def simulation_for(config, generator_side):
        """The simulation result used for a configuration (section 8.7):
        (maxMvar, coincidentKv), or None."""
        in_b_sync = [u for u in config["inService"]
                     if u in behind and net.kind(u) == "syncGenerator"]
        needed = sum(unit_data(net, u)["mwB"] for u in in_b_sync)
        ids = [config["id"]] + [c["id"] for c in config["alsoStandsFor"]]
        entries = [s for s in element["simulations"] if s["configurationId"] in ids]
        without = [s for s in element["simulations"] if s["configurationId"] is None]
        chosen = None
        if entries:
            chosen = entries[0]
        elif without:
            chosen = without[0]
            flags["simWithoutConfiguration"] = True
        elif generator_side and len(in_b_sync) == 1:
            unit = in_b_sync[0]
            level = net.reach([d["location"]], stop=lambda b: b["kind"].startswith("transformer"))
            forcing = net.comp(unit)["fieldForcing"]
            if forcing is not None and net.enode(unit, "t") in level:
                chosen = forcing
                flags["fieldForcing"] = True
        if chosen is None:
            return None
        for key in ("maxMvar", "coincidentKv", "location", "initialMw", "reference", "date", "case"):
            assert chosen[key] not in (None, ""), f"{element['id']}: simulation {key}"
        assert chosen["location"] == d["simulationLocation"], f"{element['id']}: place"
        assert chosen["initialMw"] >= needed
        # A Reactive Power of 0 is that of a simulation in which no
        # synchronous unit ran: not usable where one is in service
        # (section 8.7).
        assert chosen["maxMvar"] > 0.0 or not in_b_sync, f"{element['id']}: 0 Mvar with a synchronous unit"
        flags["simulation"] = True
        return chosen["maxMvar"], chosen["coincidentKv"]

    def voltage(option, config):
        """(kV, per unit or None, simulated Mvar or None) of the option in
        a configuration (section 8.8); None where a simulation is missing."""
        first = option.split("+")[0]
        if first in AT_095:
            return 0.95 * d["nominalKv"] * d["ratioProduct"], 0.95, None
        if first in AT_100_CHAIN:
            return d["nominalKv"] * d["ratioProduct"], 1.0, None
        if first in AT_085_LOCATION:
            return 0.85 * d["nominalKv"], 0.85, None
        if first in AT_100_LOCATION:
            return d["nominalKv"], 1.0, None
        if first in CALCULATED_VOLTAGE:
            assert len(d["gsusOfZone"]) == 1
            gsu = net.comp(d["gsusOfZone"][0])
            in_service = [u for u in d["calcUnits"] if u in config["inService"]]
            if gsu["type"] == "transformer2W":
                base = gsu["impedance"]["baseMva"]
                pu = closed_form(flow(net, in_service) / base, impedance_pu(gsu["impedance"]))
            else:
                flows = {w: flow(net, [u for u in units if u in in_service])
                         for w, units in d["calcUnitsByWinding"].items()}
                magnitudes, _passes = three_winding(gsu, flows)
                pu = magnitudes[d["gsu"]["relayPort"]]
            flags["calcVoltage"] = True
            return pu * d["nominalKv"] * d["ratioProduct"], pu, None
        assert first in SIMULATED_GENERATOR or first in SIMULATED_LINE
        found = simulation_for(config, first in SIMULATED_GENERATOR)
        if found is None:
            return None
        return found[1], None, found[0]

    def margin_of(option, limit, v_kv, s_c, tested_primary):
        """(margin in percent, quantity compared) for a tested setting in
        primary quantities (section 10.2)."""
        if kind == "21":
            theta = math.degrees(math.atan2(s_c.imag, s_c.real))
            assert abs(mta - theta) < 90.0
            rho = tested_primary * math.cos(math.radians(mta - theta))
            return settled(100.0 * (limit - rho) / limit)
        if kind == "51V-C":
            return settled(100.0 * (limit - tested_primary) / limit)
        return settled(100.0 * (tested_primary - limit) / limit)

    def limit_of(option, v_kv, s_c):
        if kind == "21":
            return v_kv ** 2 / abs(s_c)
        if kind == "51V-C":
            return 0.75 * v_kv
        return 1000.0 * abs(s_c) / (SQ3 * v_kv)

    options = {}
    evaluations = {}  # option -> list of (config, v_kv, v_pu, s_c, limit)
    for option in cell:
        first = option.split("+")[0]
        result = {"availability": "available", "rows": option.split("+")}
        if application == "uat":
            uats = [net.comp(u) for u in d["uats"]]
            if option == "13a":
                limit = 1.5 * sum(1000.0 * u["maxMva"] / (SQ3 * (u["hvKv"] if u["type"] == "transformer2W" else u["w1"]["ratedKv"])) for u in uats)
                kvs = {(u["hvKv"] if u["type"] == "transformer2W" else u["w1"]["ratedKv"]) for u in uats}
                assert len(kvs) == 1
                result["voltageKv"] = q(kvs.pop(), "kv")
            else:
                usable = True
                for u in uats:
                    m = u["uatMeasurement"]
                    if (m is None or m["currentA"] is None or m["generatorMw"] is None
                            or not m["reference"].strip() or not m["date"].strip()
                            or not u["associatedUnits"]):
                        usable = False
                        continue
                    need = 0.0
                    for unit in u["associatedUnits"]:
                        ud = unit_data(net, unit)
                        need += ud["mwB"] if ud["sync"] else ud["p"]
                    assert m["generatorMw"] >= need, "measurement not usable"
                if not usable:
                    options[option] = {"availability": "missingInputs", "rows": [option]}
                    continue
                limit = 1.5 * sum(u["uatMeasurement"]["currentA"] for u in uats)
                flags["uatMeasurement"] = True
            evaluations[option] = [(None, None, None, None, limit)]
        elif option == "5b":
            config = configurations[0]
            assert len(configurations) == 1
            in_b = [u for u in config["inService"] if u in behind]
            v_kv = d["nominalKv"] * d["ratioProduct"]
            tested = option_5b(net, element, actual, in_b, reactive, v_kv)
            if tested is None:
                options[option] = {"availability": "missingInputs", "rows": [option]}
                continue
            evaluations[option] = [(config, v_kv, 1.0, None, tested)]
        else:
            rows = []
            missing = False
            for config in configurations:
                found = voltage(option, config)
                if found is None:
                    missing = True
                    break
                v_kv, v_pu, q_sim = found
                s_c, any_sync, any_async = criterion(option, config, q_sim)
                rows.append((config, v_kv, v_pu, s_c, limit_of(option, v_kv, s_c), any_sync, any_async))
            if missing:
                options[option] = {"availability": "missingInputs", "rows": option.split("+")}
                continue
            evaluations[option] = rows
        options[option] = result

    # The comparison, the margins and the bound in the unit of the setting.
    def margins_at(option, tested_primary):
        rows = evaluations[option]
        if application == "uat":
            return [settled(100.0 * (tested_primary - rows[0][4]) / rows[0][4])]
        return [margin_of(option, row[4], row[1], row[3], tested_primary) for row in rows]

    def bound(option):
        """The smallest pickup, or the largest reach or control voltage, at
        the decimals of the unit of the setting, that meets the option in
        every configuration (section 10.2)."""
        def met(x):
            sec = ratios.secondary(x, entered_unit)
            return all(m > 0.0 for m in margins_at(option, ratios.primary(sec, quantity)))
        at_least = quantity == "current"
        lo, hi = 0.0, entered
        while met(hi) != at_least:
            hi *= 2.0
            assert hi < 1e12
        # met(lo) differs from met(hi): bisect to the boundary.
        if at_least:
            assert not met(1e-9)
            lo = 1e-9
        else:
            assert met(1e-9)
            lo = 1e-9
        for _ in range(200):
            mid = (lo + hi) / 2.0
            if met(mid) == met(hi):
                hi = mid
            else:
                lo = mid
        decimals = setting_decimals(entered_unit, hi)
        step = 10.0 ** -decimals
        count = round(hi / step)

        def value(k):
            return rnd(k * step, decimals)
        if at_least:
            while not met(value(count)):
                count += 1
            while met(value(count - 1)):
                count -= 1
        else:
            while not met(value(count)):
                count -= 1
            while met(value(count + 1)):
                count += 1
        return value(count)

    full_restraint_kv = None
    if kind == "51V-R":
        entered_restraint = (f["fullRestraintVoltage"] is not None and f["restraint"] is not None
                             and f["restraint"]["points"])
        assert net.project["study"]["restraintEvaluation"] in (None, "atFullVoltage")
        if entered_restraint:
            v_sec = ratios.secondary(f["fullRestraintVoltage"], f["voltageUnit"])
            full_restraint_kv = ratios.primary(v_sec, "voltage")

    restraint_differs = False
    restraint_calculated = False
    capability = None
    for option in cell:
        result = options[option]
        if result["availability"] != "available":
            continue
        flags["calculated"].append(option)
        if option == "5b":
            config, v_kv, _pu, _s, tested = evaluations[option][0]
            assert net.project["study"]["capabilitySum"] in (None, "vectorAtRatedPowerFactor")
            in_effect, other = tested["vector"], tested["arithmetic"]
            in_effect["clearance"] = settled(in_effect["clearance"])
            other["clearance"] = settled(other["clearance"])
            met = in_effect["clearance"] > 0.0
            result.update(met=met, clearancePercent=rnd(in_effect["clearance"], 1),
                          outcomes=[{"configurationId": config["id"],
                                     "voltageKv": q(v_kv, "kv"), "voltagePu": 1.0,
                                     "met": met,
                                     "clearancePercent": rnd(in_effect["clearance"], 1),
                                     "governing": True}])
            result["_margin"] = in_effect["clearance"]
            capability = {"arithmetic": q(in_effect["arithmetic"], "aPrimary"),
                          "vector": q(in_effect["vector"], "aPrimary"),
                          "limitingTimeS": q(in_effect["limitingTimeS"], "second")}
            if (other["clearance"] > 0.0) != met:
                diagnostics.append((1, "choice-changes-outcome"))
            continue
        margins = margins_at(option, actual)
        rows = evaluations[option]
        governing = min(range(len(margins)), key=lambda i: (margins[i], i))
        met = all(m > 0.0 for m in margins)
        limit = rows[governing][4]
        result["limit"] = q(limit, limit_unit)
        result["unit"] = limit_unit
        result["limitSecondary"] = q(ratios.to_secondary(limit, quantity), secondary_unit)
        result["limitInSettingUnit"] = bound(option)
        result["met"] = met
        margin = rnd(margins[governing], 1)
        assert (margin > 0.0) == met, f"{element['id']} {option}: margin {margins[governing]} rounds across zero"
        result["marginPercent"] = margin
        result["_margin"] = margins[governing]
        if application != "uat":
            outcomes = []
            for i, row in enumerate(rows):
                config, v_kv, v_pu, s_c, lim, any_sync, any_async = row
                outcome = {"configurationId": config["id"], "voltageKv": q(v_kv, "kv")}
                if v_pu is not None:
                    outcome["voltagePu"] = q(v_pu, "perUnit")
                if kind != "51V-C":
                    outcome["load"] = {
                        "pMw": q(s_c.real, "mw"), "qMvar": q(s_c.imag, "mvar"),
                        "sMva": q(abs(s_c), "mva"),
                        "angleDeg": q(math.degrees(math.atan2(s_c.imag, s_c.real)), "degree")}
                outcome["limit"] = q(lim, limit_unit)
                outcome["met"] = margins[i] > 0.0
                m = rnd(margins[i], 1)
                assert (m > 0.0) == (margins[i] > 0.0), f"{element['id']} {option}: margin rounds across zero"
                outcome["marginPercent"] = m
                outcome["governing"] = i == governing
                outcomes.append(outcome)
                if application in ("gsuHybrid", "interconnectionHybrid") and not any_sync:
                    flags["hybridWithoutSync"] = True
                if any_async and kind != "51V-C":
                    flags["asyncCriterion"] = True
                if any_async and reactive and kind != "51V-C":
                    flags["reactiveIncluded"] = True
            result["governingConfigurationId"] = rows[governing][0]["id"]
            result["outcomes"] = outcomes
            # 51V-R: the comparison at the voltage of the option (13.1).
            if kind == "51V-R" and full_restraint_kv is not None:
                restraint_calculated = True
                effective_met = []
                for i, row in enumerate(rows):
                    v = row[1] / full_restraint_kv
                    m = restraint_multiple(f["restraint"]["points"], v)
                    i_eff = m * actual
                    effective_met.append(settled(100.0 * (i_eff - row[4]) / row[4]) > 0.0)
                    if i == governing:
                        result["restraintVoltagePu"] = q(v, "perUnit")
                        result["restraintMultiplier"] = q(m, "dimensionless")
                        result["effectivePickup"] = q(i_eff, "aPrimary")
                if all(effective_met) != met:
                    restraint_differs = True
        elif kind == "51V-R" and full_restraint_kv is not None:
            # Options 13a and 13b: V is the voltage of Option 13a.
            raise AssertionError("51V-R at a UAT is not in these plants")
    if restraint_differs:
        diagnostics.append((1, "choice-changes-outcome"))
    if kind == "51V-R" and full_restraint_kv is None and flags["calculated"]:
        diagnostics.append((2, "restraint-data-not-entered"))

    # The verdict (section 10.3), no option elected.
    available = [o for o in cell if options[o]["availability"] == "available"]
    assert available, f"{element['id']}: no available option"

    def best(candidates):
        return max(candidates, key=lambda o: (options[o]["_margin"], precision_rank(o),
                                              TABLE_ORDER.index(o.split("+")[0])))
    met_options = [o for o in available if options[o]["met"]]
    least = best(available)
    if met_options:
        status, code, governing_option, governing_basis = (
            "compliant", "meets-option", best(met_options), "largestMargin")
    else:
        status, code, governing_option, governing_basis = (
            "nonCompliant", "meets-no-option", least, "smallestShortfall")
    assert governing_option == least
    if any(not options[o]["met"] and any(precision_rank(o) > precision_rank(m)
                                         for m in met_options) for o in available):
        diagnostics.append((1, "more-precise-option-fails"))
    for option in cell:
        result = options[option]
        if result["availability"] == "available":
            result["governing"] = option == governing_option
            result["leastRestrictive"] = option == least
            result.pop("_margin")

    # Diagnostics of the ratios (section 11.3) and of the VT (section 5.7).
    if ratios.ct_mismatch:
        diagnostics.append((1, "ct-ratio-mismatch"))
        assert ratios.ct["basis"]["source"] != "unverified"
        full = ratios.ct["fullRatioPrimaryA"]
        if full is not None:
            assert abs(ratios.ctr_p - full / ratios.ct["secondaryA"]) > 1e-6 * ratios.ctr_p
    else:
        assert ratios.ct["basis"]["source"] != "unverified"
    if d["vt"] is not None:
        assert not ratios.vt_mismatch and ratios.vt["basis"]["source"] != "unverified"
        assert not d["vtOnOtherBus"], f"{element['id']}: VT on another bus"
    else:
        assert not uses_vt

    # The keys of the basis (section 22, rules 7 to 11).
    calculated = flags["calculated"]
    parts = {p for o in calculated for p in o.split("+")}
    if kind == "51V-R" and (parts - {"5b"}):
        basis.add("choice:restrained-overcurrent-voltage")
    if "5b" in calculated:
        basis.add("choice:capability-sum")
    if configurations:
        basis.add("configurations")
        basis.add("assumption:most-restrictive-configuration-governs")
    basis.add("assumption:switching-state-as-drawn")
    if any(c.get("role") == "uat" for c in (n["component"] for n in net.project["nodes"])):
        basis.add("assumption:uat-is-a-load")
    if d["applicationRule"] >= 8:
        basis.add("assumption:application-by-ct-position")
    if d["neutral"]:
        basis.add("assumption:neutral-side-ct-measures-its-unit")
    if any(net.kind(u) == "asyncResource" for u in relevant):
        basis.add("assumption:larger-of-nameplate-and-reported-mva")
    if flags.get("asyncCriterion"):
        basis.add("assumption:asynchronous-criterion-at-rated-power-factor")
    if flags.get("reactiveIncluded") or ("5b" in calculated and reactive):
        basis.add("assumption:reactive-devices-in-every-configuration")
    if (d["loadsBehind"] or d["uats"] or any(net.comp(i).get("role") == "uat"
                                             for i, _p in d["windingsBehind"])) and calculated:
        basis.add("assumption:loads-not-subtracted")
    from_units = parts - {"3", "6", "13a", "13b"}
    if from_units:
        basis.add("assumption:in-service-units-at-full-criterion")
    if sum(1 for u in relevant if net.kind(u) == "asyncResource") >= 2:
        basis.add("assumption:asynchronous-resources-in-service-together")
    if parts - {"13a", "13b"}:
        basis.add("assumption:nominal-voltage-is-system-nominal")
    if d["chain"]:
        if len(d["chain"]) > 1 or d["lineBeforeGsu"]:
            basis.add("assumption:ratio-chain-through-every-transformer")
        if any(link["ltc"] for link in d["chain"]):
            basis.add("assumption:ltc-at-lowest-voltage-end")
        if any(not link["ltc"] for link in d["chain"]):
            basis.add("assumption:no-ltc-unless-entered")
    if flags["calcVoltage"]:
        basis.add("assumption:calculated-voltage-per-unit-convention")
        basis.add("assumption:calculated-voltage-flow-of-the-zone")
        gsu = net.comp(d["gsusOfZone"][0])
        if gsu["type"] == "transformer2W":
            basis.add("assumption:closed-form-calculated-voltage")
            entries = [gsu["impedance"]["entry"]]
        else:
            entries = [gsu[k]["entry"] for k in ("z12", "z13", "z23")]
        if any(e["type"] == "zOnly" for e in entries):
            basis.add("input:impedance-resistance")
    if d["threeWindingOnPath"] and d["locationClass"] == "generatorSide":
        basis.add("assumption:three-winding-star-equivalent")
    if flags["simulation"]:
        basis.add("assumption:simulation-at-real-power-basis")
    if flags["fieldForcing"]:
        basis.add("assumption:unit-level-simulation-for-one-unit")
    if parts & set(SIMULATED_LINE):
        basis.add("assumption:simulation-place-of-the-relay")
    if flags["simWithoutConfiguration"]:
        basis.add("input:simulation-bounds-every-configuration")
    if flags.get("hybridWithoutSync"):
        basis.add("assumption:hybrid-voltage-of-synchronous-option")
    if parts - {"3", "5b", "6", "13a", "13b"}:
        basis.add("assumption:limit-from-criterion-and-voltage")
    extends = False
    if nearest_row(kind, application, element):
        basis.add("assumption:row-of-nearest-relay-type")
    if d["applicationRule"] == 7 and d["smaller"]:
        basis.add("assumption:hybrid-sum-away-from-gsu")
    if application == "uat" and len(d["uats"]) >= 2:
        basis.add("assumption:uat-limits-summed")
    if flags.get("uatMeasurement"):
        basis.add("assumption:uat-measurement-at-real-power-basis")
    if calculated:
        basis.add("assumption:strict-comparison")
        basis.add("assumption:time-delay-not-credited")
    basis.add("assumption:verdict-by-any-met-option")
    if parts - {"5b"}:
        basis.add("assumption:setting-compared-as-set")
    if entered_unit == "multipleOfCtRating" and not ratios.rated_entered:
        basis.add("assumption:ct-rating-multiple-of-programmed-secondary")
    if ratios.ct_mismatch:
        basis.add("assumption:installed-ratios-used")
        basis.add("input:installed-ratio-source")
    if kind == "21" and calculated:
        basis.add("assumption:distance-tested-along-load-ray")
    if kind == "51V-R" and restraint_calculated:
        basis.add("assumption:restraint-multiplier-from-points")
    if "5b" in calculated:
        basis.add("assumption:option-5b-test-at-tolerance-limits")
        basis.add("assumption:capability-in-multiples-of-basis-current")
        basis.add("input:capability-curve-interpolation")
    assert relay["preset"] == ""
    if d["locationClass"] == "uat":
        basis.add("input:transformer-role-uat")
    for unit in set(relevant) | {a for u in d["uats"] for a in net.comp(u)["associatedUnits"]}:
        c = net.comp(unit)
        if c["type"] == "syncGenerator" and c["electedMw"] is not None:
            basis.add("input:elected-mw")
        if c["type"] == "asyncResource" and c["reportedMva"] is not None:
            basis.add("input:reported-mva")
    extending = {"assumption:three-winding-star-equivalent", "assumption:row-of-nearest-relay-type",
                 "assumption:hybrid-sum-away-from-gsu"}
    extends = bool(basis & extending)

    def rank(key):
        if key.startswith("choice:"):
            return (1, ["restrained-overcurrent-voltage", "capability-sum",
                        "reactive-devices-with-synchronous", "parallel-export-paths"].index(key[7:]))
        if key == "configurations":
            return (2, 0)
        if key.startswith("assumption:"):
            return (3, register_order.index(key[11:]))
        return (4, input_order.index(key[6:]))

    out["status"] = status
    out["statusCode"] = code
    out["extendsTable1"] = extends
    out["notSupported"] = []
    out["locationClass"] = d["locationClass"]
    out["applicationRule"] = d["applicationRule"]
    out["application"] = application
    out["cutDeviceIds"] = d["cutDeviceIds"]
    if d["applicationRule"] >= 7:
        out["zoneUnitIds"] = d["zoneUnitIds"]
    out["unitsBehind"] = behind
    if application == "uat":
        out["uats"] = d["uats"]
        out["measurement"] = "usable" if flags.get("uatMeasurement") else "notEntered"
    else:
        out["relevantUnits"] = relevant
        out["configurations"] = configurations
    if d["locationClass"] == "interconnection":
        out["simulationLocation"] = d["simulationLocation"]
    setting = {"relaySecondary": q(relay_secondary, secondary_unit),
               "actualPrimary": q(actual, limit_unit),
               "programmedPrimary": q(programmed, limit_unit)}
    out["settings"] = {setting_id: setting}
    out["options"] = options
    out["governingOption"] = governing_option
    out["governingBasis"] = governing_basis
    out["optionsMet"] = met_options
    if capability is not None:
        out["capabilityCurrent"] = capability
    diagnostics.sort(key=lambda item: item[0])
    out["diagnostics"] = [code for _rank, code in diagnostics]
    out["diagnosticsComplete"] = True
    out["basis"] = sorted(basis, key=rank)
    return out, d, ratios
