"""Calculation and form helpers for the mechanism fixtures (m01 to m10) and
the repairs. Written from PRC-025-2 Table 1 / Attachment 1 and from the
design rules (docs/architecture.md, sections 7 to 11, 16, 17.4 and 22).
Independent of the engine and of the scripts of the scope fixtures.

Run with python3 -I.
"""
import itertools
import json
import math
import re
from decimal import Decimal, ROUND_HALF_UP

SQRT3 = math.sqrt(3.0)


# ----------------------------------------------------------------- rounding
def rnd(value, decimals, strict=True):
    """Rounding half away from zero on the shortest decimal form (17.4)."""
    exact = Decimal(repr(float(value)))
    step = Decimal(1).scaleb(-decimals)
    rounded = exact.quantize(step, rounding=ROUND_HALF_UP)
    # A value this close to a rounding tie is not stated: the engine could
    # land on the other side.
    distance = abs((exact - rounded).copy_abs() - step / 2)
    if strict and distance < Decimal("1e-9") * max(Decimal(1), abs(exact)):
        raise ValueError(f"rounding tie: {value} at {decimals} decimals")
    return float(rounded)


def dec_a_primary(value):
    return 1 if abs(value) < 10000.0 else 0


def r_kv(v):
    return rnd(v, 3)


def r_apri(v):
    return rnd(v, dec_a_primary(v))


def r_asec(v):
    return rnd(v, 3)


def r_ohm_pri(v):
    return rnd(v, 4)


def r_ohm_sec(v):
    return rnd(v, 3)


def r_power(v):
    return rnd(v, 2)


def r_pu(v):
    return rnd(v, 5)


def r_margin(v):
    return rnd(v, 1)


def r_deg(v):
    return rnd(v, 2)


SETTING_DECIMALS = {
    "secondaryAmps": lambda v: 3,
    "secondaryOhms": lambda v: 3,
    "primaryKvLineToLine": lambda v: 3,
    "primaryAmps": dec_a_primary,
    "primaryOhms": lambda v: 4,
    "multipleOfCtRating": lambda v: 4,
}


EQUAL_PERCENT = 1e-10


def settled(margin):
    """A margin whose magnitude is below 1e-10 % is 0: the setting equals
    its limit and the option is not met (architecture 10.2)."""
    return 0.0 if abs(margin) < EQUAL_PERCENT else margin


def smallest_passing(bound, decimals):
    """Smallest value at `decimals` that is strictly greater than bound."""
    step = Decimal(1).scaleb(-decimals)
    q = (Decimal(repr(float(bound))) / step).to_integral_value(rounding="ROUND_FLOOR")
    return float((q + 1) * step)


def largest_passing(bound, decimals):
    """Largest value at `decimals` that is strictly smaller than bound."""
    step = Decimal(1).scaleb(-decimals)
    q = (Decimal(repr(float(bound))) / step).to_integral_value(rounding="ROUND_CEILING")
    return float((q - 1) * step)


# ------------------------------------------------------------- the criteria
def mw_nameplate(unit):
    """MW_n: nameplate MVA at rated power factor (Table 1, Options 1a etc.)."""
    return unit["nameplateMva"] * unit["ratedPf"]


def mw_basis(unit):
    """MW_b: the elected Real Power, else the gross MW reported (rules 4.1)."""
    return unit["electedMw"] if unit.get("electedMw") is not None else unit["grossMwReported"]


def sync_criterion(units, mw_c, q_factor, devices_mvar_at_130=0.0, simulated_mvar=None):
    """S_c of the synchronous rows: 1.15 x (P + jQ); P = sum of MW_c, Q =
    q_factor x sum of MW_n (1.50: Options 1, 2, 7, 8, 9; 1.20: 14a, 15a,
    16a), or the simulated Reactive Power. Reactive devices, where the
    choice adds them, at 130 % (rules 9.4)."""
    p = sum(mw_c[u["_id"]] for u in units)
    q = simulated_mvar if simulated_mvar is not None else q_factor * sum(mw_nameplate(u) for u in units)
    return complex(1.15 * p, 1.15 * q + 1.30 * devices_mvar_at_130)


def async_criterion(resources, devices_mvar=0.0):
    """S_c of the asynchronous rows: 1.30 x (P + jQ) at the MVA basis and
    rated power factor, the reactive devices added (rules 9.4)."""
    p = sum(r["_mva"] * r["ratedPf"] for r in resources)
    q = sum(r["_mva"] * math.sin(math.acos(r["ratedPf"])) for r in resources) + devices_mvar
    return complex(1.30 * p, 1.30 * q)


def current_limit(s_c, v_kv):
    return 1000.0 * abs(s_c) / (SQRT3 * v_kv)


def impedance_limit(s_c, v_kv):
    return v_kv * v_kv / abs(s_c), math.degrees(math.atan2(s_c.imag, s_c.real))


def typical_x_over_r(checkout, base_mva, cooling_class):
    """The lookup MVA, the X/R read from the medium curve and whether the
    lookup MVA is outside the curve (rules 8.4, steps 1 to 3). The points
    are those of spec/typical-xr.json."""
    import json
    with open(checkout + "/spec/typical-xr.json", encoding="utf-8") as source:
        curve = [(p["mva"], p["x_over_r"]) for p in json.load(source)["medium_curve"]]
    assert len(curve) == 24 and curve == sorted(curve)
    factor = {"onan": 1.67, "onaf": 1.33 if base_mva < 16 else 1.25, "ofaf": 1.00}[cooling_class]
    lookup = base_mva * factor
    if lookup < curve[0][0]:
        return lookup, curve[0][1], True
    if lookup > curve[-1][0]:
        return lookup, curve[-1][1], True
    for (m0, r0), (m1, r1) in zip(curve, curve[1:]):
        if m0 <= lookup <= m1:
            share = (math.log10(lookup) - math.log10(m0)) / (math.log10(m1) - math.log10(m0))
            return lookup, r0 + (r1 - r0) * share, False
    raise AssertionError(lookup)


def closed_form_voltage(p_mw, q_mvar, base_mva, z_percent, v_hs=0.85, x_over_r=None):
    """|V_ls| in per unit (rules 8.5): A = S x conj(Z). Without an X/R the
    impedance is a pure reactance (rules 8.4)."""
    s = complex(p_mw, q_mvar) / base_mva
    z = complex(0.0, z_percent / 100.0)
    if x_over_r is not None:
        r = z_percent / 100.0 / math.sqrt(1.0 + x_over_r ** 2)
        z = complex(r, r * x_over_r)
    a = s * z.conjugate()
    b = 2.0 * a.real + v_hs * v_hs
    disc = b * b - 4.0 * abs(a) ** 2
    # A voltage only when the value under the square root exceeds one part
    # in a million of the first square (rules 8.5).
    if not disc > 1.0e-6 * b * b:
        raise ValueError("voltage solution infeasible")
    return math.sqrt((b + math.sqrt(disc)) / 2.0)


def load_block(s_c):
    return {
        "pMw": r_power(s_c.real),
        "qMvar": r_power(s_c.imag),
        "sMva": r_power(abs(s_c)),
        "angleDeg": r_deg(math.degrees(math.atan2(s_c.imag, s_c.real))),
    }


# ------------------------------------------------------- settings (rules 11)
class Current:
    """A pickup: entered value to relay amperes through the programmed ratio,
    relay amperes to primary through the installed ratio."""

    def __init__(self, entered, unit, prog_primary, prog_secondary, inst_primary, inst_secondary):
        self.entered, self.unit = entered, unit
        self.ctr_p = prog_primary / prog_secondary
        self.ctr_i = inst_primary / inst_secondary
        self.secondary = self.to_secondary(entered)
        self.primary = self.secondary * self.ctr_i
        self.programmed = self.secondary * self.ctr_p

    def to_secondary(self, x):
        if self.unit == "secondaryAmps":
            return x
        if self.unit == "primaryAmps":
            return x / self.ctr_p
        raise ValueError(self.unit)

    def settings(self):
        return {"pickup": {
            "relaySecondary": r_asec(self.secondary),
            "actualPrimary": r_apri(self.primary),
            "programmedPrimary": r_apri(self.programmed),
        }}

    def margin(self, limit):
        return settled(100.0 * (self.primary - limit) / limit)

    def bound(self, limits):
        """Limit.inSettingUnit: the smallest pickup, at the decimals of the
        unit, that is above the limit in every configuration (rules 10.2).
        Found by making the comparison through the ratios."""
        worst = max(limits)
        if self.unit == "secondaryAmps":
            raw = worst / self.ctr_i
        else:
            raw = worst / self.ctr_i * self.ctr_p
        decimals = SETTING_DECIMALS[self.unit](raw)
        value = smallest_passing(raw, decimals)
        primary = self.to_secondary(value) * self.ctr_i
        assert settled(100.0 * (primary - worst) / worst) > 0
        return value

    def limit_secondary(self, limit):
        return r_asec(limit / self.ctr_i)


class Mho:
    """A mho through the origin (offset 0): reach along the maximum torque
    angle, tested along the load ray (rules 12.2)."""

    def __init__(self, reach, unit, mta_deg, ctr_p, vtr_p, ctr_i, vtr_i):
        self.entered, self.unit, self.mta = reach, unit, mta_deg
        self.ctr_p, self.vtr_p, self.ctr_i, self.vtr_i = ctr_p, vtr_p, ctr_i, vtr_i
        self.secondary = self.to_secondary(reach)
        self.primary = self.secondary * vtr_i / ctr_i
        self.programmed = self.secondary * vtr_p / ctr_p

    def to_secondary(self, x):
        if self.unit == "secondaryOhms":
            return x
        if self.unit == "primaryOhms":
            return x * self.ctr_p / self.vtr_p
        raise ValueError(self.unit)

    def settings(self):
        return {"reach": {
            "relaySecondary": r_ohm_sec(self.secondary),
            "actualPrimary": r_ohm_pri(self.primary),
            "programmedPrimary": r_ohm_pri(self.programmed),
        }}

    def rho(self, angle_deg, primary=None):
        primary = self.primary if primary is None else primary
        return primary * math.cos(math.radians(self.mta - angle_deg))

    def margin(self, z_limit, angle_deg):
        return settled(100.0 * (z_limit - self.rho(angle_deg)) / z_limit)

    def bound(self, limits):
        """The largest reach, in the unit of the setting, that stays below
        the limit along the load ray in every configuration."""
        raw_primary = min(z / math.cos(math.radians(self.mta - a)) for z, a in limits)
        raw_secondary = raw_primary * self.ctr_i / self.vtr_i
        raw = raw_secondary if self.unit == "secondaryOhms" else raw_secondary * self.vtr_p / self.ctr_p
        decimals = SETTING_DECIMALS[self.unit](raw)
        value = largest_passing(raw, decimals)
        primary = self.to_secondary(value) * self.vtr_i / self.ctr_i
        assert all(settled(100.0 * (z - self.rho(a, primary)) / z) > 0 for z, a in limits)
        return value

    def limit_secondary(self, z_limit):
        return r_ohm_sec(z_limit * self.ctr_i / self.vtr_i)


# ------------------------------------------------------------ option results
def option_result(option, setting, outcomes, rows=None, entered_once=None):
    """One OptionResult as a case states it. `outcomes`: a list of
    (configuration id, S_c, V in kV, per-unit factor or None). The option
    takes the outcome with the smallest margin (rules 7, item 10).
    `entered_once`: (S_c, V) of an option evaluated once (rules 7, items 12
    and 17)."""
    is_mho = isinstance(setting, Mho)
    unit = "ohmPrimary" if is_mho else "aPrimary"
    result = {"availability": "available", "rows": rows or [option]}
    rows_out, limits = [], []
    listed = [(None,) + entered_once + (None,)] if entered_once else outcomes
    for conf, s_c, v_kv, v_pu in listed:
        if is_mho:
            z, angle = impedance_limit(s_c, v_kv)
            raw_margin = setting.margin(z, angle)
            limit = z
            limits.append((z, angle))
            shown = r_ohm_pri(z)
        else:
            limit = current_limit(s_c, v_kv)
            raw_margin = setting.margin(limit)
            limits.append(limit)
            shown = r_apri(limit)
        row = {"configurationId": conf, "voltageKv": r_kv(v_kv)}
        if v_pu is not None:
            row["voltagePu"] = r_pu(v_pu)
        row.update({"load": load_block(s_c), "limit": shown, "met": raw_margin > 0,
                    "marginPercent": r_margin(raw_margin), "governing": False})
        rows_out.append((raw_margin, limit, row))
    # The most restrictive configuration: the smallest margin, the first of equals.
    governing = min(range(len(rows_out)), key=lambda i: (rows_out[i][0], i))
    raw_margin, limit, row = rows_out[governing]
    row["governing"] = True
    if entered_once:
        result["voltageKv"] = row["voltageKv"]
    result["limit"] = row["limit"]
    result["unit"] = unit
    result["limitSecondary"] = setting.limit_secondary(limit)
    result["limitInSettingUnit"] = setting.bound(limits)
    result["met"] = row["met"]
    result["marginPercent"] = row["marginPercent"]
    if not entered_once:
        result["governingConfigurationId"] = row["configurationId"]
        result["outcomes"] = [r for _, _, r in rows_out]
    result["_margin"] = raw_margin
    return result


PRECISION = {"a": 1, "b": 2, "c": 3}
TABLE_ORDER = ["1a", "1b", "1c", "2a", "2b", "2c", "3", "4", "5a", "5b", "6", "7a", "7b", "7c",
               "8a", "8b", "8c", "9a", "9b", "9c", "10", "11", "12", "13a", "13b", "14a", "14b",
               "15a", "15b", "16a", "16b", "17", "18", "19"]


def precision_rank(option):
    if option in ("13b", "5b"):
        return 2
    return PRECISION.get(option[-1], 1)


def determine(options, elected=None, governs=True):
    """Marks `governing` and `leastRestrictive` and returns the verdict
    (rules 10.3): (status, statusCode, governingOption, governingBasis,
    optionsMet). `governs` false: the options are listed for information
    and none governs (rules 16.4, result rule 3)."""
    available = {k: v for k, v in options.items() if v["availability"] == "available"}
    for v in options.values():
        if v["availability"] == "available":
            v["governing"] = False
            v["leastRestrictive"] = False
    met = [k for k in options if available.get(k, {}).get("met")]
    if not available:
        return ("incomplete", "inputs-missing", None, None, met)
    order = lambda k: (available[k]["_margin"], precision_rank(k), TABLE_ORDER.index(k.split("+")[0]))
    least = max(available, key=order)
    available[least]["leastRestrictive"] = True
    if elected is not None:
        if elected not in available:
            return ("incomplete", "inputs-missing", None, None, met)
        if governs:
            available[elected]["governing"] = True
        if available[elected]["met"]:
            return ("compliant", "meets-option", elected, "elected", met)
        return ("nonCompliant", "does-not-meet-elected-option", elected, "elected", met)
    if governs:
        available[least]["governing"] = True
    if met:
        return ("compliant", "meets-option", least, "largestMargin", met)
    return ("nonCompliant", "meets-no-option", least, "smallestShortfall", met)


def strip(options):
    for v in options.values():
        v.pop("_margin", None)
    return options


def unavailable(option, availability="missingInputs"):
    return {"availability": availability, "rows": option.split("+")}


# -------------------------------------------- operating configurations (7)
class Plant:
    """The generating units of a project in file order, with what the
    states and the configurations need."""

    def __init__(self, project):
        self.project = project
        self.nodes = {n["id"]: n for n in project["nodes"]}
        self.order = [n["id"] for n in project["nodes"]]
        self.units = [n["id"] for n in project["nodes"]
                      if n["component"]["type"] in ("syncGenerator", "asyncResource")]
        self.sync = [u for u in self.units if self.nodes[u]["component"]["type"] == "syncGenerator"]
        self.asyn = [u for u in self.units if u not in self.sync]
        oc = project["operatingConfigurations"]
        self.depends = {d["unit"]: list(dict.fromkeys(d["runsOnlyWith"]))
                        for d in oc["dependences"] if d["runsOnlyWith"]}
        self.changes = oc["changes"]
        self.groups = self._groups()
        self.states = {i: self._states(i) for i in range(len(self.groups))}

    def name(self, unit):
        return self.nodes[unit]["name"] or unit

    def _groups(self):
        parent = {u: u for u in self.sync}

        def find(u):
            while parent[u] != u:
                u = parent[u]
            return u

        for unit, others in self.depends.items():
            for other in others:
                parent[find(unit)] = find(other)
        groups = {}
        for u in self.sync:
            groups.setdefault(find(u), []).append(u)
        result = list(groups.values())
        if self.asyn:
            result.append(list(self.asyn))
        result.sort(key=lambda g: self.units.index(g[0]))
        return result

    def _states(self, index):
        group = self.groups[index]
        several_groups = len(self.groups) > 1
        if group[0] in self.asyn:
            sets = [tuple(group)]
        else:
            sets = []
            for n in range(1, len(group) + 1):
                for chosen in itertools.combinations(group, n):
                    if all(any(o in chosen for o in self.depends[u])
                           for u in chosen if u in self.depends):
                        sets.append(chosen)
            dependent = lambda s: any(u in self.depends for u in s)
            sets.sort(key=lambda s: (dependent(s), len(s), [group.index(u) for u in s]))
        states = [{"inService": list(s)} for s in sets]
        if several_groups:
            states.append({"inService": [], "out": True})
        for state in states:
            units = state["inService"]
            if state.get("out"):
                state["id"] = "out:" + "+".join(group)
                label = "Asynchronous resources" if (group[0] in self.asyn and len(group) > 1) \
                    else " + ".join(self.name(u) for u in group)
                state["name"] = label + " out of service"
            else:
                state["id"] = "+".join(units)
                state["name"] = self._state_name(group, units)
            change = self._change(group, state)
            state["evaluated"] = change.get("evaluated", True) if change else True
            state["reason"] = change.get("reason", "") if change else ""
            state["realPower"] = []
            for u in units:
                if u not in self.sync:
                    continue
                entry = None
                for item in (change or {}).get("realPower", []):
                    if item["unit"] == u:
                        entry = item
                basis = mw_basis(self.nodes[u]["component"])
                state["realPower"].append({
                    "unit": u, "mw": entry["mw"] if entry else basis,
                    "entered": entry is not None, "reference": entry["reference"] if entry else ""})
        # names told apart inside the group (the cases of this set hold no
        # two groups with equal names)
        names = [s["name"] for s in states]
        for state in states:
            if names.count(state["name"]) > 1 and not state.get("out"):
                n = [u for u in state["inService"] if u not in self.depends]
                m = [u for u in state["inService"] if u in self.depends]
                state["name"] = f"{len(n)}x{len(m)} with " + " + ".join(self.name(u) for u in n)
        return states

    def _state_name(self, group, units):
        if group[0] in self.asyn:
            return self.name(units[0]) if len(group) == 1 else "Asynchronous resources"
        if len(group) == 1:
            return self.name(units[0])
        n = [u for u in units if u not in self.depends]
        m = [u for u in units if u in self.depends]
        if not m:
            return "Simple cycle " + " + ".join(self.name(u) for u in units)
        if n and m:
            return f"{len(n)}x{len(m)}"
        return " + ".join(self.name(u) for u in units)

    def _change(self, group, state):
        for change in self.changes:
            if set(change["inService"]) == set(state["inService"]) and \
                    all(u in group for u in change["outOfService"]) and \
                    (change["inService"] or change["outOfService"]):
                return change
        return None

    def expected_configurations(self):
        groups = []
        for i, group in enumerate(self.groups):
            states = [{k: s[k] for k in ("id", "name", "inService", "evaluated", "reason", "realPower")}
                      for s in self.states[i]]
            groups.append({"units": group, "states": states})
        dependences = [{"unit": u, "runsOnlyWith": o} for u, o in self.depends.items()]
        return {"dependences": dependences, "groups": groups}

    def configurations(self, behind, relevant):
        """The configurations of an element (rules 7, item 8): a list of
        dicts with id, name, inService (units of R), mw (MW_c of the
        synchronous units of R in service), alsoStandsFor."""
        relevant_groups = [i for i, g in enumerate(self.groups) if any(u in relevant for u in g)]
        choices = [[s for s in self.states[i] if s["evaluated"]] for i in relevant_groups]
        combos = []
        for combo in itertools.product(*choices):
            in_service = [u for s in combo for u in s["inService"]]
            in_r = [u for u in self.units if u in in_service and u in relevant]
            if not any(u in behind for u in in_service):
                continue
            mw = {}
            for s in combo:
                for item in s["realPower"]:
                    if item["unit"] in relevant:
                        mw[item["unit"]] = item["mw"]
            parts = [s for s in combo if s["inService"]]
            combos.append({
                "id": "+".join(s["id"] for s in parts),
                "name": "; ".join(s["name"] for s in parts),
                "inService": in_r, "mw": mw,
                "_order": [[self.states[i].index(s) for i, s in zip(relevant_groups, combo)]],
            })
        combos.sort(key=lambda c: (-len(c["inService"]), [self.units.index(u) for u in c["inService"]],
                                   c["_order"]))
        merged = []
        for c in combos:
            for m in merged:
                if m["inService"] == c["inService"] and m["mw"] == c["mw"]:
                    m["alsoStandsFor"].append({"id": c["id"], "name": c["name"]})
                    break
            else:
                c["alsoStandsFor"] = []
                merged.append(c)
        return merged

    @staticmethod
    def stated(configurations):
        return [{k: c[k] for k in ("id", "name", "inService", "alsoStandsFor")} for c in configurations]


# ------------------------------------------------------ the basis record (22)
def register_order(architecture_path):
    """The ids of the register in the order of the table of section 22.1."""
    ids, inside = [], False
    with open(architecture_path, encoding="utf-8") as text:
        for line in text:
            if line.startswith("### 22.1"):
                inside = True
            elif line.startswith("### 22.2"):
                break
            elif inside:
                m = re.match(r"\| `([a-z0-9-]+)` \| `[A-Za-z]+` \|", line)
                if m:
                    ids.append(m.group(1))
    assert len(ids) > 40, len(ids)
    return ids


CHOICE_ORDER = ["restrained-overcurrent-voltage", "capability-sum",
                "reactive-devices-with-synchronous", "parallel-export-paths"]
INPUT_ORDER = ["transformer-role-uat", "transformer-role-other", "impedance-resistance",
               "elected-mw", "reported-mva", "simulation-bounds-every-configuration",
               "capability-curve-interpolation", "curve-multiples-of", "delta-ct-conversion",
               "installed-ratio-source"]


class Basis:
    def __init__(self, architecture_path):
        self.register = register_order(architecture_path)

    def keys(self, element_id, choices=(), configurations=False, assumptions=(), inputs=(),
             elected=False, override=False, exclusion=False):
        for a in assumptions:
            assert a in self.register, a
        for c in choices:
            assert c in CHOICE_ORDER, c
        for i in inputs:
            assert i in INPUT_ORDER, i
        keys = [f"choice:{c}" for c in CHOICE_ORDER if c in choices]
        if configurations:
            keys.append("configurations")
        keys += [f"assumption:{a}" for a in self.register if a in assumptions]
        keys += [f"input:{i}" for i in INPUT_ORDER if i in inputs]
        if elected:
            keys.append(f"elected:{element_id}")
        if override:
            keys.append(f"override:{element_id}")
        if exclusion:
            keys.append(f"exclusion:{element_id}")
        return keys


# ------------------------------------------------- the form of a project (20)
def node(id_, name, component, x=0.0, y=0.0):
    return {"id": id_, "name": name, "x": float(x), "y": float(y), "rotation": 0, "size": None,
            "notes": "", "component": component}


def grid(kv):
    return {"type": "grid", "nominalKv": kv}


def bus(kv):
    return {"type": "bus", "nominalKv": kv, "style": "bar"}


def line(kv, length):
    return {"type": "line", "nominalKv": kv, "length": length}


def breaker(normally_open=False):
    return {"type": "breaker", "normallyOpen": normally_open, "tripUnit": None}


def ct(primary, secondary=5.0, source="drawing", reference="One-line diagram", full=None):
    return {"type": "ct", "primaryA": primary, "secondaryA": secondary, "fullRatioPrimaryA": full,
            "connection": "wye", "basis": {"source": source, "reference": reference}}


def vt(primary, secondary):
    return {"type": "vt", "ratioPrimary": primary, "ratioSecondary": secondary, "connection": "wye",
            "basis": {"source": "drawing", "reference": "One-line diagram"}}


def gsu(max_mva, hv, lv, in_service_kv, z_percent, base_mva=None):
    return {"type": "transformer2W", "role": "gsu", "maxMva": max_mva, "hvKv": hv, "lvKv": lv,
            "detc": {"type": "fitted", "winding": "hv", "inServiceKv": in_service_kv,
                     "positionLabel": "3", "evidenceReference": "Tap position record",
                     "evidenceDate": "2025-04-02"},
            "ltc": None,
            "impedance": {"baseMva": base_mva or max_mva,
                          "entry": {"type": "zOnly", "zPercent": z_percent,
                                    "resistance": {"type": "pureReactance"}}},
            "vectorGroup": "YNd1", "uatMeasurement": None, "associatedUnits": []}


def uat(max_mva, hv, lv, units, measurement=None):
    return {"type": "transformer2W", "role": "uat", "maxMva": max_mva, "hvKv": hv, "lvKv": lv,
            "detc": {"type": "notFitted"}, "ltc": None,
            "impedance": {"baseMva": max_mva,
                          "entry": {"type": "zAndXOverR", "zPercent": 8.0, "xOverR": 20.0}},
            "vectorGroup": "Dyn1", "uatMeasurement": measurement, "associatedUnits": units}


def auxiliary(role, max_mva, hv, lv):
    """A transformer that supplies load, with the role the user gave it
    (rules 4.2): `uat` or `other`. No unit is associated with it."""
    assert role in ("uat", "other"), role
    return dict(uat(max_mva, hv, lv, []), role=role)


def collector(max_mva, hv, lv):
    return {"type": "transformer2W", "role": "collector", "maxMva": max_mva, "hvKv": hv, "lvKv": lv,
            "detc": {"type": "notFitted"}, "ltc": None,
            "impedance": {"baseMva": max_mva,
                          "entry": {"type": "zAndXOverR", "zPercent": 6.0, "xOverR": 8.0}},
            "vectorGroup": "Dyn1", "uatMeasurement": None, "associatedUnits": []}


def resource(technology, unit_mva, count, pf, kv):
    return {"type": "asyncResource", "technology": technology, "unitMva": unit_mva,
            "unitCount": count, "ratedPf": pf, "ratedKv": kv, "reportedMva": None,
            "capabilityReference": "Capability reported to the Transmission Planner",
            "capabilityDate": "2025-06-10", "capabilityCurve": None}


def simulation(max_mvar, kv, location, initial_mw, case, configuration_id,
               reference="Field-forcing study", date="2025-09-18"):
    return {"maxMvar": max_mvar, "coincidentKv": kv, "location": location, "initialMw": initial_mw,
            "depressedVoltageAt": "remoteEndOfLine", "reference": reference, "date": date,
            "case": case, "configurationId": configuration_id}


def sync_unit(mva, pf, kv, mw, elected=None, field_forcing=None):
    return {"type": "syncGenerator", "nameplateMva": mva, "ratedPf": pf, "ratedKv": kv,
            "grossMwReported": mw, "electedMw": elected,
            "capabilityReference": "Capability reported to the Transmission Planner",
            "capabilityDate": "2025-06-10", "fieldForcing": field_forcing}


def load(mva):
    return {"type": "load", "mva": mva}


def reactive(kind, mvar):
    return {"type": "reactiveDevice", "kind": kind, "ratedMvar": mvar}


def current_input(primary, secondary=5.0, id_="i", label="I"):
    return {"id": id_, "label": label,
            "config": {"type": "current", "ctPrimaryA": primary, "ctSecondaryA": secondary,
                       "ctConnection": "wye", "ratedCurrentA": secondary, "nominalCurrentA": None}}


def voltage_input(ratio, nominal, id_="v", label="V"):
    return {"id": id_, "label": label,
            "config": {"type": "voltage", "vtRatio": ratio, "vtConnection": "wye",
                       "nominalVoltage": nominal, "nominalVoltageForm": "secondaryVolts",
                       "nominalVoltageBasis": "lineToLine"}}


def relay(model, inputs, elements):
    return {"type": "relay", "manufacturer": "", "model": model, "preset": "",
            "responsibleEntity": "Generator Owner", "settingsReference": "Relay setting record",
            "settingsFile": "", "settingsRevision": "", "settingsDate": "2026-03-02",
            "inputs": inputs, "baseMva": None, "baseKv": None, "baseCurrentA": None,
            "elements": elements}


def element(id_, label, function, direction, voltage=None, override=None, inputs=("i",)):
    return {"id": id_, "label": label, "enabled": True, "settingGroup": "1", "function": function,
            "currentInputs": list(inputs), "voltageInput": voltage, "direction": direction,
            "exclusion": None, "elementOverride": override, "simulations": [],
            "pickupTolerance": None, "timeTolerance": None, "deltaCtConversion": None, "notes": ""}


def distance(reach, unit, mta):
    return {"type": "distance", "shape": "mho", "offsetForm": "forwardReachAndReverseOffset",
            "reach": reach, "offset": 0.0, "resistiveReach": None, "unit": unit, "mtaDeg": mta,
            "comparatorAngleDeg": None, "polygon": [], "loadEncroachment": None, "blinders": None}


def overcurrent(pickup, unit, kind="time51", time_dial=3.0):
    if kind == "time51":
        curve = {"family": "ieeeVeryInverse", "timeDial": time_dial, "definiteTimeS": None,
                 "referenceMultiple": None, "equation": None, "points": [], "pointsLower": []}
    else:
        curve = {"family": "definiteTime", "timeDial": None, "definiteTimeS": 0.0,
                 "referenceMultiple": None, "equation": None, "points": [], "pointsLower": []}
    return {"type": "overcurrent", "kind": kind, "pickup": pickup, "unit": unit, "curve": curve}


def override(kind, reason, reference, by="A. Reviewer", date="2026-03-02", **fields):
    record = {"kind": kind, "application": None, "option": None, "unitsBehind": None, "load": None,
              "voltageKv": None, "statementType": None, "reason": reason, "reference": reference,
              "by": by, "date": date}
    record.update(fields)
    return record


class Builder:
    """Collects nodes and edges of a project in file order."""

    def __init__(self, facility, study=None):
        self.nodes, self.edges = [], []
        self.power = self.signal = 0
        self.facility = facility
        self.study = {"restraintEvaluation": None, "capabilitySum": None,
                      "reactiveWithSynchronous": None, "parallelExportPaths": None}
        self.study.update(study or {})
        self.operating = {"dependences": [], "changes": []}
        self.assumptions, self.notes = [], []
        self.row = 0

    def add(self, id_, name, component, x=0.0, y=None):
        if y is None:
            y = 60.0 * self.row
            self.row += 1
        self.nodes.append(node(id_, name, component, x, y))
        return id_

    def wire(self, a, b):
        self.power += 1
        (an, ap), (bn, bp) = a.split("."), b.split(".")
        self.edges.append({"id": f"p{self.power}", "kind": "power", "from": {"node": an, "port": ap},
                           "to": {"node": bn, "port": bp}, "waypoints": []})

    def sense(self, source, relay_id, port):
        self.signal += 1
        self.edges.append({"id": f"s{self.signal}", "kind": "signal",
                           "from": {"node": source, "port": "s"},
                           "to": {"node": relay_id, "port": port}, "waypoints": []})

    def project(self):
        power = [e for e in self.edges if e["kind"] == "power"]
        signal = [e for e in self.edges if e["kind"] == "signal"]
        blank = {"name": "", "title": "", "date": ""}
        return {
            "schemaVersion": 2, "savedBy": None,
            "info": {"facilityName": self.facility, "entityName": "", "ncrId": "",
                     "functions": ["generatorOwner"], "region": "", "transmissionPlanner": "",
                     "capabilityReference": "", "documentNumber": "", "revision": "",
                     "studyDate": "", "preparedBy": dict(blank), "reviewedBy": dict(blank),
                     "approvedBy": dict(blank), "revisionHistory": [], "notes": ""},
            "study": self.study, "operatingConfigurations": self.operating,
            "assumptions": self.assumptions, "basisNotes": self.notes, "confirmation": None,
            "migrationNotes": [], "nodes": self.nodes, "edges": power + signal, "annotations": [],
        }


SUMMARY_KEYS = ["total", "compliant", "compliantByOverride", "nonCompliant",
                "nonCompliantByOverride", "incomplete", "notSupported", "entityEvaluated",
                "excluded", "notApplicable", "notApplicableByStatement", "extendedBeyondTable1",
                "disabled"]


def summary(elements):
    """The counts of Summary (rules 17.2) from the expectations."""
    s = dict.fromkeys(SUMMARY_KEYS, 0)
    for e in elements.values():
        s["total"] += 1
        status = e["status"]
        # A verdict of the run with an override is counted apart, not in
        # `compliant` or `nonCompliant` as well (rules 17.2).
        if e.get("byOverride") and status in ("compliant", "nonCompliant"):
            s[status + "ByOverride"] += 1
        else:
            s[status] += 1
        if e.get("statusCode") == "not-subject-by-statement":
            s["notApplicableByStatement"] += 1
        if e.get("extendsTable1"):
            s["extendedBeyondTable1"] += 1
    return s


NUMBER = re.compile(r"(?<![A-Za-z0-9.,-])-?\d[\d,]*\.\d+")


def numbers_of(value, found=None):
    found = set() if found is None else found
    if isinstance(value, dict):
        for v in value.values():
            numbers_of(v, found)
    elif isinstance(value, list):
        for v in value:
            numbers_of(v, found)
    elif isinstance(value, (int, float)) and not isinstance(value, bool):
        found.add(float(value))
    return found


REFERENCE = re.compile(
    r"(architecture|sections?|plan|pages?|rules?|items?|Applicability)\s+\d+(\.\d+)*((,| and| to)\s+\d+(\.\d+)*)*")


def check_prose(case):
    """Every decimal number of the title and the note is a number of the
    expected block or of the project; none has more digits than the block
    states. Numbers of sections cited are no values. No e-mail address; the
    person at the keyboard is the user."""
    held = numbers_of(case["expected"]) | numbers_of(case["project"])
    held |= {abs(x) for x in held}
    for key in ("title", "notes", "source"):
        text = case[key]
        assert "@" not in text, key
        assert "engineer" not in text.lower(), key
        if key == "source":
            continue
        for token in NUMBER.findall(REFERENCE.sub(" ", text)):
            number = float(token.replace(",", ""))
            assert number in held or abs(number) in held, f"{case['id']}: {key}: {token} is not held"


def write_case(directory, case):
    check_prose(case)
    path = f"{directory}/{case['id']}.json"
    with open(path, "w", encoding="utf-8") as out:
        json.dump(case, out, indent=1, ensure_ascii=False)
        out.write("\n")
    return path
