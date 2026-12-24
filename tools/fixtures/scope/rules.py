"""Expected results of the scope fixtures, calculated from the rules
(docs/architecture.md, sections 3 to 14, 16, 17.4 and 22) and the standard
(PRC-025-2, Attachment 1, Table 1).

Written from the text of the rules; it reads no fixture and no code of the
engine. Run with `python3 -I`.

Part 1: the network of a project (sections 3 and 5), the application of an
element (section 6) and its voltage sources (section 8.1 to 8.3).
"""
import cmath
import math
from decimal import Decimal, ROUND_HALF_UP

SQ3 = math.sqrt(3.0)
# A number on a rounding tie stops the generation; the report lists them.
STRICT = True
TIES = []


# --------------------------------------------------------------------------
# Numbers (section 17.4)
# --------------------------------------------------------------------------
def rnd(value, decimals):
    """Rounded half away from zero to `decimals` decimals."""
    exact = Decimal(repr(float(value)))
    quantum = Decimal(1).scaleb(-decimals)
    rounded = exact.quantize(quantum, rounding=ROUND_HALF_UP)
    # A value on a rounding tie would make the printed digit depend on the
    # last bit of the calculation: no fixture states such a number.
    distance = abs(abs(exact - rounded) - quantum / 2)
    if distance <= Decimal("1e-9"):
        assert not STRICT, f"{value} is on a rounding tie at {decimals} decimals"
        TIES.append((value, decimals))
    return float(rounded)


def decimals_of(unit, value=0.0):
    if unit in ("kv", "aSecondary", "ohmSecondary"):
        return 3
    if unit in ("vSecondaryLineToLine", "vSecondaryLineToNeutral"):
        return 2
    if unit == "aPrimary":
        return 1 if abs(value) < 10000.0 else 0
    if unit in ("ohmPrimary", "dimensionless"):
        return 4
    if unit in ("mva", "mw", "mvar", "percent", "degree"):
        return 2
    if unit == "perUnit":
        return 5
    if unit == "second":
        return 3 if abs(value) < 10.0 else 1
    raise KeyError(unit)


def q(value, unit):
    return rnd(value, decimals_of(unit, value))


# Decimals of a bound in the unit of a setting (section 17.4, second table).
def setting_decimals(unit, value):
    if unit in ("secondaryAmps", "secondaryOhms", "primaryKvLineToLine"):
        return 3
    if unit in ("secondaryVoltsLineToLine", "secondaryVoltsLineToNeutral",
                "percentOfBase", "percentOfNominal", "percent"):
        return 2
    if unit == "primaryAmps":
        return 1 if abs(value) < 10000.0 else 0
    if unit == "primaryOhms":
        return 4
    if unit in ("multipleOfCtRating", "multipleOfNominal"):
        return 4
    if unit in ("perUnitOfBase", "perUnitOfNominal", "perUnit"):
        return 5
    raise KeyError(unit)


# --------------------------------------------------------------------------
# The network (section 3)
# --------------------------------------------------------------------------
UNIT_TYPES = ("syncGenerator", "asyncResource")


class Net:
    def __init__(self, project):
        self.project = project
        self.nodes = {n["id"]: n for n in project["nodes"]}
        self.order = [n["id"] for n in project["nodes"]]
        self.position = {node_id: i for i, node_id in enumerate(self.order)}
        self.parent = {}
        for edge in project["edges"]:
            if edge["kind"] == "power":
                self._join(self.terminal(edge["from"]["node"], edge["from"]["port"]),
                           self.terminal(edge["to"]["node"], edge["to"]["port"]))
        # Branches of the study network: (node id, kind, role, [terminals]).
        self.branches = []
        for node in project["nodes"]:
            c = node["component"]
            kind = c["type"]
            if kind == "line" or kind == "ct":
                ports = ["a", "b"]
            elif kind == "breaker":
                if c["normallyOpen"]:
                    continue
                ports = ["a", "b"]
            elif kind == "transformer2W":
                ports = ["hv", "lv"]
            elif kind == "transformer3W":
                ports = ["w1", "w2", "w3"]
            else:
                continue
            self.branches.append({
                "id": node["id"], "kind": kind, "role": c.get("role"),
                "ports": ports,
                "ends": [self.enode(node["id"], port) for port in ports],
            })

    def comp(self, node_id):
        return self.nodes[node_id]["component"]

    def kind(self, node_id):
        return self.comp(node_id)["type"]

    def terminal(self, node_id, port):
        # All ports of a bus are one terminal.
        if self.kind(node_id) == "bus":
            return (node_id, "*")
        return (node_id, port)

    def _find(self, t):
        self.parent.setdefault(t, t)
        while self.parent[t] != t:
            self.parent[t] = self.parent[self.parent[t]]
            t = self.parent[t]
        return t

    def _join(self, a, b):
        ra, rb = self._find(a), self._find(b)
        if ra != rb:
            self.parent[rb] = ra

    def enode(self, node_id, port):
        """The electrical node of a terminal."""
        return self._find(self.terminal(node_id, port))

    def connected(self, node_id, port):
        return self.terminal(node_id, port) in self.parent

    def reach(self, start, removed=(), stop=lambda branch: False, uat_open=True):
        """Electrical nodes reached from `start` over the branches, without
        the removed ones and without passing a branch for which `stop`
        holds. A transformer of role `uat` is open on the study network."""
        seen = set(start)
        todo = list(start)
        while todo:
            at = todo.pop()
            for branch in self.branches:
                if branch["id"] in removed or stop(branch):
                    continue
                if uat_open and branch["role"] == "uat":
                    continue
                if at in branch["ends"]:
                    for other in branch["ends"]:
                        if other not in seen:
                            seen.add(other)
                            todo.append(other)
        return seen

    def path(self, start, goal, removed=()):
        """The branches of a shortest path from `start` to a node for which
        `goal` holds, each with the node it is entered from and left to."""
        previous = {start: None}
        todo = [start]
        while todo:
            at = todo.pop(0)
            if goal(at):
                steps = []
                while previous[at] is not None:
                    before, branch = previous[at]
                    steps.append((branch, before, at))
                    at = before
                return list(reversed(steps))
            for branch in self.branches:
                if branch["id"] in removed or branch["role"] == "uat":
                    continue
                if at in branch["ends"]:
                    for other in branch["ends"]:
                        if other not in previous:
                            previous[other] = (at, branch)
                            todo.append(other)
        return None

    def at_node(self, enode, kinds, ports=None):
        """Ids of the nodes of the given kinds with a power terminal in the
        electrical node, in file order, each with the port."""
        found = []
        for node_id in self.order:
            c = self.comp(node_id)
            if c["type"] not in kinds:
                continue
            for port in power_ports(c):
                if ports is not None and port not in ports:
                    continue
                if self.connected(node_id, port) and self.enode(node_id, port) == enode:
                    found.append((node_id, port))
        return found

    def units(self):
        return [i for i in self.order if self.kind(i) in UNIT_TYPES]

    def has_grid(self, enodes):
        return any(self.at_node(e, ("grid",)) for e in enodes)


def power_ports(component):
    kind = component["type"]
    return {
        "bus": ["*"], "grid": ["t"], "reactiveDevice": ["t"], "load": ["t"],
        "syncGenerator": ["t", "n"], "asyncResource": ["t", "n"],
        "transformer2W": ["hv", "lv"], "transformer3W": ["w1", "w2", "w3"],
        "line": ["a", "b"], "breaker": ["a", "b"], "ct": ["a", "b"], "vt": ["p"],
        "relay": [],
    }[kind]


def is_gsu(branch):
    return branch["role"] == "gsu"


def in_service_kv(component, port):
    """In-service voltage of a winding as the relay-side or grid-side
    winding of a ratio (section 8.3); the on-load range is resolved by the
    caller, this gives rated or de-energised tap."""
    rated = (component[{"hv": "hvKv", "lv": "lvKv"}[port]]
             if component["type"] == "transformer2W" else component[port]["ratedKv"])
    detc = component["detc"]
    assert detc is not None, "detc not stated"
    if detc["type"] == "fitted" and detc["winding"] == port:
        return detc["inServiceKv"]
    return rated


def ratio(component, relay_port, grid_port):
    """N_i: in-service voltage of the relay-side winding over that of the
    grid-side winding; an on-load tap changer at the end of its range that
    gives the lowest ratio (section 8.3, item 3)."""
    relay_kv = in_service_kv(component, relay_port)
    grid_kv = in_service_kv(component, grid_port)
    ltc = component["ltc"]
    if ltc is not None:
        if ltc["winding"] == relay_port:
            relay_kv = ltc["minKv"]
        elif ltc["winding"] == grid_port:
            grid_kv = ltc["maxKv"]
    return relay_kv / grid_kv


def port_at(net, branch, enode):
    return branch["ports"][branch["ends"].index(enode)]


# --------------------------------------------------------------------------
# The cut, the two sides and the application (sections 5 and 6)
# --------------------------------------------------------------------------
def wired(net, relay_id, input_id, kind):
    """The CTs or VTs wired to an input of a relay, in file order."""
    found = []
    for edge in net.project["edges"]:
        if edge["kind"] != "signal":
            continue
        ends = [edge["from"], edge["to"]]
        for a, b in (ends, ends[::-1]):
            if a["node"] == relay_id and a["port"] == input_id and net.kind(b["node"]) == kind:
                found.append(b["node"])
    return sorted(found, key=lambda i: net.position[i])


def nominal_from(net, start, steps):
    """V_nom: the first of bus, line, grid in the node, then node by node
    along the path to the grid inside the voltage level (section 8.1)."""
    nodes = [start]
    for branch, _before, after in steps:
        if branch["kind"].startswith("transformer"):
            break
        nodes.append(after)
    for enode in nodes:
        for kind in ("bus", "line", "grid"):
            for node_id, _port in net.at_node(enode, (kind,)):
                value = net.comp(node_id)["nominalKv"]
                if value is not None:
                    return value, node_id
    raise AssertionError("no nominal voltage")


def derive(net, relay_id, element):
    """What sections 5, 6 and 8.1 to 8.3 find for an element."""
    cts = []
    for input_id in element["currentInputs"]:
        cts += wired(net, relay_id, input_id, "ct")
    assert cts, f"{element['id']}: no CT"
    units = net.units()
    # Neutral-side CTs (section 5.2): a primary terminal in the node of
    # port n of a unit, the neutral chain holding nothing else.
    neutral_of = {}
    for ct in cts:
        for unit in units:
            if not net.connected(unit, "n"):
                continue
            chain = net.enode(unit, "n")
            if chain in (net.enode(ct, "a"), net.enode(ct, "b")):
                holders = [(i, p) for i in net.order for p in power_ports(net.comp(i))
                           if net.connected(i, p) and net.enode(i, p) == chain]
                assert all(net.kind(i) == "ct" or (i, p) == (unit, "n") for i, p in holders)
                neutral_of[ct] = unit
    d = {"cutDeviceIds": cts, "neutral": bool(neutral_of)}
    if neutral_of:
        assert len(neutral_of) == len(cts) and len(set(neutral_of.values())) == 1
        unit = next(iter(neutral_of.values()))
        location = net.enode(unit, "t")
        behind_nodes = set()
        behind_units = [unit]
        part = [(unit, "t")]
        cut = ()
        d["tNodes"] = [location]
    else:
        cut = tuple(cts)
        t_nodes = []
        for ct in cts:
            for port in ("a", "b"):
                e = net.enode(ct, port)
                if e not in t_nodes:
                    t_nodes.append(e)
        grid_side = [e for e in t_nodes if net.has_grid(net.reach([e], removed=cut))]
        behind_t = [e for e in t_nodes if e not in grid_side]
        assert grid_side and behind_t, f"{element['id']}: the cut does not split"
        location = grid_side[0]
        behind_nodes = net.reach(behind_t, removed=cut)
        behind_units = [u for u in units if net.enode(u, "t") in behind_nodes]
        part = [(i, p) for i in net.order for p in power_ports(net.comp(i))
                if net.connected(i, p) and net.enode(i, p) in behind_nodes]
        d["tNodes"] = t_nodes
        d["behindT"] = behind_t
    d["location"] = location
    d["behindNodes"] = behind_nodes
    d["unitsBehind"] = behind_units
    zone = net.reach([location], stop=is_gsu)
    d["zoneUnitIds"] = [u for u in units if net.enode(u, "t") in zone]
    generator_side = not net.has_grid(zone)
    # The part behind (section 5.4, item 6).
    uats = [i for i, p in part if net.comp(i).get("role") == "uat" and p in ("hv", "w1")]
    reactive = [i for i, _p in part if net.kind(i) == "reactiveDevice"]
    loads = [i for i, _p in part if net.kind(i) == "load"]
    windings = [(i, p) for i, p in part if net.kind(i).startswith("transformer")]
    d["uats"] = uats
    d["reactiveDevices"] = reactive
    d["loadsBehind"] = loads
    d["windingsBehind"] = windings
    alone = len(behind_units) == 1 and not windings and not loads and not reactive
    sync = [u for u in behind_units if net.kind(u) == "syncGenerator"]
    asyn = [u for u in behind_units if net.kind(u) == "asyncResource"]
    smaller = any(u not in behind_units for u in d["zoneUnitIds"])
    d["smaller"] = smaller
    directional_oc = (element["function"]["type"] == "overcurrent"
                      and element["direction"] != "nonDirectional")
    if not behind_units:
        assert uats, f"{element['id']}: no generation behind"
        other = [w for w in windings if not (w[0] in uats and w[1] in ("hv", "w1"))]
        assert not loads and not reactive and not other, "shared UAT feeder"
        rule, cls, application = 4, "uat", "uat"
    elif not generator_side:
        rule, cls = 6, "interconnection"
        application = ("interconnectionHybrid" if sync and asyn
                       else "interconnectionSync" if sync else "interconnectionAsync")
    else:
        cls = "generatorSide"
        if sync and asyn:
            rule, application = 7, "gsuHybrid"
        elif sync:
            if d["neutral"] or alone or smaller:
                rule = 8
                application = "gsuSync" if (directional_oc and not smaller) else "syncGenerator"
            else:
                rule, application = 9, "gsuSync"
        else:
            rule, application = (10, "asyncGenerator") if smaller else (11, "gsuAsync")
    d.update(applicationRule=rule, locationClass=cls, application=application)

    # The path to the grid, the ratio chain and the nominal voltage.
    steps = net.path(location, lambda e: net.has_grid([e]), removed=cut)
    assert steps is not None
    d["chain"] = []
    d["gsu"] = None
    if cls == "generatorSide":
        after_gsu = None
        for i, (branch, before, after) in enumerate(steps):
            if not branch["kind"].startswith("transformer"):
                continue
            c = net.comp(branch["id"])
            relay_port, grid_port = port_at(net, branch, before), port_at(net, branch, after)
            d["chain"].append({"id": branch["id"], "relayPort": relay_port,
                               "gridPort": grid_port,
                               "n": ratio(c, relay_port, grid_port),
                               "ltc": c["ltc"] is not None,
                               "threeWinding": branch["kind"] == "transformer3W"})
            if is_gsu(branch):
                d["gsu"] = d["chain"][-1]
                after_gsu = i
                break
        assert d["gsu"] is not None, f"{element['id']}: no GSU on the path"
        n_hs = steps[after_gsu][2]
        d["nominalKv"], d["nominalSource"] = nominal_from(net, n_hs, steps[after_gsu + 1:])
        # A line on the path from the relay location node to N_hs.
        d["lineBeforeGsu"] = any(b["kind"] == "line" for b, _x, _y in steps[:after_gsu])
        product = 1.0
        for link in d["chain"]:
            product *= link["n"]
        d["ratioProduct"] = product
        # The calculation zone and the set G (section 8.5).
        calc = set(zone)
        gsus = []
        grown = True
        while grown:
            grown = False
            for branch in net.branches:
                if not is_gsu(branch) or branch in gsus:
                    continue
                low = branch["ends"][1:]
                if any(e in calc for e in low):
                    gsus.append(branch)
                    for e in low:
                        new = net.reach([e], stop=is_gsu) - calc
                        if new:
                            calc |= new
                    grown = True
        d["gsusOfZone"] = [b["id"] for b in gsus]
        d["calcUnits"] = [u for u in units if net.enode(u, "t") in calc]
        if len(gsus) == 1 and gsus[0]["kind"] == "transformer3W":
            # The units of the calculation by low-voltage winding.
            d["calcUnitsByWinding"] = {}
            for port, e in zip(gsus[0]["ports"][1:], gsus[0]["ends"][1:]):
                z = net.reach([e], stop=is_gsu)
                d["calcUnitsByWinding"][port] = [u for u in units if net.enode(u, "t") in z]
    elif cls == "interconnection":
        d["nominalKv"], d["nominalSource"] = nominal_from(net, location, steps)
        # The place of a simulation (section 8.7): the high-voltage
        # terminal of a GSU reached from the cut without passing a line.
        lines = tuple(b["id"] for b in net.branches if b["kind"] == "line")
        near = net.reach(d["behindT"], removed=cut + lines)
        reached = any(is_gsu(b) and b["ends"][0] in near for b in net.branches)
        d["simulationLocation"] = "gsuHighSide" if reached else "remoteEndOfLine"
    if cls == "generatorSide":
        d["simulationLocation"] = "generatorBus"
    # A three-winding transformer of role gsu or collector on the path from
    # the relay location node to the grid (section 8.6, item 7).
    d["threeWindingOnPath"] = any(
        b["kind"] == "transformer3W" and b["role"] in ("gsu", "collector")
        for b, _x, _y in steps)
    # The voltage input (section 5.7).
    d["vt"] = None
    if element["voltageInput"]:
        vts = wired(net, relay_id, element["voltageInput"], "vt")
        assert len(vts) == 1, f"{element['id']}: one VT"
        d["vt"] = vts[0]
        level = net.reach([location], removed=(),
                          stop=lambda b: b["kind"].startswith("transformer"))
        e = net.enode(vts[0], "p")
        assert e in level, f"{element['id']}: VT in another voltage level"
        d["vtOnOtherBus"] = e not in d["tNodes"]
    return d
