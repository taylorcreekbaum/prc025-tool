"""A version 2 project file as the interface writes it: every key of every
object, floats as floats. The plants of the scope fixtures are written with
these helpers (plants.py)."""


def f(x):
    return None if x is None else float(x)


class Project:
    def __init__(self, facility, notes=""):
        self.nodes = []
        self.edges = []
        self.ports = {}
        self.dependences = []
        self.facility = facility
        self.notes = notes
        self.counter = {"p": 0, "s": 0}

    # ---- nodes -----------------------------------------------------------
    def node(self, node_id, name, x, y, component, rotation=0):
        assert all(n["id"] != node_id for n in self.nodes), node_id
        assert all(n["name"] != name for n in self.nodes), name
        self.nodes.append({"id": node_id, "name": name, "x": f(x), "y": f(y),
                           "rotation": rotation, "size": None, "notes": "",
                           "component": component})
        return node_id

    def grid(self, node_id, name, kv, x, y):
        return self.node(node_id, name, x, y, {"type": "grid", "nominalKv": f(kv)})

    def bus(self, node_id, name, kv, x, y):
        return self.node(node_id, name, x, y,
                         {"type": "bus", "nominalKv": f(kv), "style": "bar"})

    def line(self, node_id, name, kv, length, x, y):
        return self.node(node_id, name, x, y,
                         {"type": "line", "nominalKv": f(kv), "length": length})

    def breaker(self, node_id, name, x, y):
        return self.node(node_id, name, x, y,
                         {"type": "breaker", "normallyOpen": False, "tripUnit": None})

    def sync(self, node_id, name, mva, pf, kv, mw, x, y, reference, date, forcing=None):
        return self.node(node_id, name, x, y, {
            "type": "syncGenerator", "nameplateMva": f(mva), "ratedPf": f(pf),
            "ratedKv": f(kv), "grossMwReported": f(mw), "electedMw": None,
            "capabilityReference": reference, "capabilityDate": date,
            "fieldForcing": forcing})

    def resource(self, node_id, name, technology, unit_mva, count, pf, kv, x, y,
                 reference, date, curve=None, reported=None):
        return self.node(node_id, name, x, y, {
            "type": "asyncResource", "technology": technology, "unitMva": f(unit_mva),
            "unitCount": count, "ratedPf": f(pf), "ratedKv": f(kv),
            "reportedMva": f(reported), "capabilityReference": reference,
            "capabilityDate": date, "capabilityCurve": curve})

    def reactive(self, node_id, name, kind, mvar, x, y):
        return self.node(node_id, name, x, y,
                         {"type": "reactiveDevice", "kind": kind, "ratedMvar": f(mvar)})

    def load(self, node_id, name, mva, x, y):
        return self.node(node_id, name, x, y, {"type": "load", "mva": f(mva)})

    def t2(self, node_id, name, role, mva, hv, lv, base, entry, x, y, detc=None, ltc=None,
           vector="", measurement=None, associated=()):
        return self.node(node_id, name, x, y, {
            "type": "transformer2W", "role": role, "maxMva": f(mva), "hvKv": f(hv),
            "lvKv": f(lv), "detc": detc or {"type": "notFitted"}, "ltc": ltc,
            "impedance": {"baseMva": f(base), "entry": entry}, "vectorGroup": vector,
            "uatMeasurement": measurement, "associatedUnits": list(associated)})

    def t3(self, node_id, name, role, windings, pairs, x, y, vector=""):
        component = {"type": "transformer3W", "role": role}
        for key, (kv, mva) in zip(("w1", "w2", "w3"), windings):
            component[key] = {"ratedKv": f(kv), "maxMva": f(mva)}
        for key, (base, entry) in zip(("z12", "z13", "z23"), pairs):
            component[key] = {"baseMva": f(base), "entry": entry}
        component.update({"detc": {"type": "notFitted"}, "ltc": None, "vectorGroup": vector,
                          "uatMeasurement": None, "associatedUnits": []})
        return self.node(node_id, name, x, y, component)

    def ct(self, node_id, name, primary, x, y, reference, secondary=5.0, full=None,
           source="drawing"):
        return self.node(node_id, name, x, y, {
            "type": "ct", "primaryA": f(primary), "secondaryA": f(secondary),
            "fullRatioPrimaryA": f(full), "connection": "wye",
            "basis": {"source": source, "reference": reference}})

    def vt(self, node_id, name, primary, secondary, x, y, reference, source="drawing"):
        return self.node(node_id, name, x, y, {
            "type": "vt", "ratioPrimary": f(primary), "ratioSecondary": f(secondary),
            "connection": "wye", "basis": {"source": source, "reference": reference}})

    def relay(self, node_id, name, x, y, ct, vt, elements, reference, date,
              programmed_ct=None, base=None, model="", nominal_v=115.0):
        """A relay with the inputs `i` and `v`, wired to one CT and, where
        given, one VT. `ct` and `vt` are node ids; the programmed ratios are
        the installed ones unless `programmed_ct` states another."""
        ct_c = self.component(ct)
        primary, secondary = programmed_ct or (ct_c["primaryA"], ct_c["secondaryA"])
        inputs = [{"id": "i", "label": "I", "config": {
            "type": "current", "ctPrimaryA": f(primary), "ctSecondaryA": f(secondary),
            "ctConnection": "wye", "ratedCurrentA": f(secondary), "nominalCurrentA": None}}]
        if vt is not None:
            vt_c = self.component(vt)
            vtr = vt_c["ratioPrimary"] / vt_c["ratioSecondary"]
            inputs.append({"id": "v", "label": "V", "config": {
                "type": "voltage", "vtRatio": f(vtr), "vtConnection": "wye",
                "nominalVoltage": f(nominal_v),
                "nominalVoltageForm": "secondaryVolts", "nominalVoltageBasis": "lineToLine"}})
        base_mva, base_kv = base or (None, None)
        self.node(node_id, name, x, y, {
            "type": "relay", "manufacturer": "", "model": model, "preset": "",
            "responsibleEntity": "Generator Owner", "settingsReference": reference,
            "settingsFile": "", "settingsRevision": "", "settingsDate": date,
            "inputs": inputs, "baseMva": f(base_mva), "baseKv": f(base_kv),
            "baseCurrentA": None, "elements": elements})
        self.signal(ct, node_id, "i")
        if vt is not None:
            self.signal(vt, node_id, "v")
        return node_id

    def component(self, node_id):
        return next(n["component"] for n in self.nodes if n["id"] == node_id)

    # ---- edges -----------------------------------------------------------
    def _end(self, text):
        """`node.port`, or the id of a bus: its next free port."""
        if "." in text:
            node, port = text.split(".")
            return {"node": node, "port": port}
        assert self.component(text)["type"] == "bus", text
        index = self.ports.get(text, 0)
        self.ports[text] = index + 1
        return {"node": text, "port": f"p{index}"}

    def wire(self, a, b):
        self.counter["p"] += 1
        self.edges.append({"id": f"p{self.counter['p']}", "kind": "power",
                           "from": self._end(a), "to": self._end(b), "waypoints": []})

    def chain(self, *ends):
        """Wires a series of two-terminal symbols: `a`, then symbols by id
        (their ports a and b), then the last end."""
        previous = ends[0]
        for item in ends[1:-1]:
            self.wire(previous, item + ".a")
            previous = item + ".b"
        self.wire(previous, ends[-1])

    def signal(self, source, relay, input_id):
        self.counter["s"] += 1
        self.edges.append({"id": f"s{self.counter['s']}", "kind": "signal",
                           "from": {"node": source, "port": "s"},
                           "to": {"node": relay, "port": input_id}, "waypoints": []})

    def depends(self, unit, others):
        self.dependences.append({"unit": unit, "runsOnlyWith": list(others)})

    def json(self):
        empty = {"name": "", "title": "", "date": ""}
        return {
            "schemaVersion": 2,
            "savedBy": None,
            "info": {
                "facilityName": self.facility, "entityName": "", "ncrId": "",
                "functions": ["generatorOwner"], "region": "", "transmissionPlanner": "",
                "capabilityReference": "", "documentNumber": "", "revision": "",
                "studyDate": "", "preparedBy": dict(empty), "reviewedBy": dict(empty),
                "approvedBy": dict(empty), "revisionHistory": [], "notes": self.notes},
            "study": {"restraintEvaluation": None, "capabilitySum": None,
                      "reactiveWithSynchronous": None, "parallelExportPaths": None},
            "operatingConfigurations": {"dependences": self.dependences, "changes": []},
            "assumptions": [], "basisNotes": [], "confirmation": None,
            "migrationNotes": [], "nodes": self.nodes, "edges": self.edges,
            "annotations": [],
        }


# ---- impedance entries and protective elements -----------------------------
def z_xr(z_percent, x_over_r):
    return {"type": "zAndXOverR", "zPercent": f(z_percent), "xOverR": f(x_over_r)}


def z_x(z_percent):
    return {"type": "zOnly", "zPercent": f(z_percent), "resistance": {"type": "pureReactance"}}


def z_rx(r_percent, x_percent):
    return {"type": "rAndX", "rPercent": f(r_percent), "xPercent": f(x_percent)}


def curve(family, dial):
    return {"family": family, "timeDial": f(dial), "definiteTimeS": None,
            "referenceMultiple": None, "equation": None, "points": [], "pointsLower": []}


def definite(seconds):
    return {"family": "definiteTime", "timeDial": None, "definiteTimeS": f(seconds),
            "referenceMultiple": None, "equation": None, "points": [], "pointsLower": []}


def element(element_id, label, function, voltage=False, direction="nonDirectional",
            simulations=(), pickup_tolerance=None, time_tolerance=None, notes=""):
    return {"id": element_id, "label": label, "enabled": True, "settingGroup": "1",
            "function": function, "currentInputs": ["i"],
            "voltageInput": "v" if voltage else None, "direction": direction,
            "exclusion": None, "elementOverride": None, "simulations": list(simulations),
            "pickupTolerance": pickup_tolerance, "timeTolerance": time_tolerance,
            "deltaCtConversion": None, "notes": notes}


def e21(element_id, label, reach, unit, mta, simulations=(), notes=""):
    function = {"type": "distance", "shape": "mho",
                "offsetForm": "forwardReachAndReverseOffset", "reach": f(reach),
                "offset": 0.0, "resistiveReach": None, "unit": unit, "mtaDeg": f(mta),
                "comparatorAngleDeg": None, "polygon": [], "loadEncroachment": None,
                "blinders": None}
    return element(element_id, label, function, voltage=True,
                   direction="towardTransmission", simulations=simulations, notes=notes)


def e51(element_id, label, pickup, unit, family="ieeeVeryInverse", dial=3.0, simulations=(),
        pickup_tolerance=None, time_tolerance=None, notes=""):
    function = {"type": "overcurrent", "kind": "time51", "pickup": f(pickup), "unit": unit,
                "curve": curve(family, dial)}
    return element(element_id, label, function, simulations=simulations,
                   pickup_tolerance=pickup_tolerance, time_tolerance=time_tolerance,
                   notes=notes)


def e50(element_id, label, pickup, unit, delay=0.0, notes=""):
    function = {"type": "overcurrent", "kind": "instantaneous50", "pickup": f(pickup),
                "unit": unit, "curve": definite(delay)}
    return element(element_id, label, function, notes=notes)


def e67(element_id, label, pickup, unit, family="ieeeVeryInverse", dial=3.0, simulations=(),
        notes=""):
    function = {"type": "overcurrent", "kind": "time51", "pickup": f(pickup), "unit": unit,
                "curve": curve(family, dial)}
    return element(element_id, label, function, voltage=True, direction="towardTransmission",
                   simulations=simulations, notes=notes)


def e51vr(element_id, label, pickup, unit, full_restraint_v, reference, dial=4.0, notes=""):
    function = {"type": "voltageRestrained", "pickup": f(pickup), "unit": unit,
                "fullRestraintVoltage": f(full_restraint_v),
                "voltageUnit": "secondaryVoltsLineToLine",
                "restraint": {"points": [{"voltagePu": 0.0, "multiple": 0.25},
                                         {"voltagePu": 0.25, "multiple": 0.25},
                                         {"voltagePu": 1.0, "multiple": 1.0}],
                              "reference": reference},
                "curve": curve("ieeeVeryInverse", dial)}
    return element(element_id, label, function, voltage=True, notes=notes)


def e51vc(element_id, label, pickup, unit, control, control_unit, dial=4.0, notes=""):
    function = {"type": "voltageControlled", "pickup": f(pickup), "unit": unit,
                "controlVoltage": f(control), "voltageUnit": control_unit,
                "curve": curve("ieeeVeryInverse", dial)}
    return element(element_id, label, function, voltage=True, notes=notes)


def simulation(mvar, kv, location, mw, depressed, reference, date, case, configuration):
    return {"maxMvar": f(mvar), "coincidentKv": f(kv), "location": location,
            "initialMw": f(mw), "depressedVoltageAt": depressed, "reference": reference,
            "date": date, "case": case, "configurationId": configuration}
