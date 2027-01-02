"""Writes the eleven scope fixtures and the mechanism cases m12, m14 and
m16: the project of plants.py and the expected result that calc.py gives
for it.

    python3 -I gen.py <checkout>            write the case files
    python3 -I gen.py <checkout> --report   print the limits, write nothing
"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import configs  # noqa: E402
import rules  # noqa: E402
from calc import evaluate_element, unit_data  # noqa: E402
from plants import PLANTS  # noqa: E402
from rules import Net, q  # noqa: E402
from texts import TEXTS  # noqa: E402


def orders(checkout):
    """The order of the register (section 22.1) and of the inputs (22.3),
    read from the rules."""
    text = open(os.path.join(checkout, "docs", "architecture.md")).read()
    a, b = text.index("### 22.1 The register"), text.index("### 22.2 Compliance choices")
    register = [m for m in re.findall(r"^\| `([a-z0-9-]+)` \| `[a-zA-Z]+` \|", text[a:b], re.M)]
    a, b = text.index("### 22.3"), text.index("### 22.4")
    inputs = []
    for m in re.findall(r"^\| `([a-z0-9-]+)` \|", text[a:b], re.M):
        if m != "id" and m not in inputs:
            inputs.append(m)
    return [r for r in register if r != "id"], inputs


def checks(net):
    """What would raise a diagnostic that no scope fixture is about."""
    project = net.project
    for node in project["nodes"]:
        c = node["component"]
        if c["type"] == "bus":
            # voltage-level-inconsistent: more than 10 % from a winding or a unit.
            e = net.enode(node["id"], "*")
            for other, port in net.at_node(e, ("syncGenerator", "asyncResource",
                                               "transformer2W", "transformer3W")):
                oc = net.comp(other)
                if port == "n":
                    continue
                rated = (oc["ratedKv"] if oc["type"] in ("syncGenerator", "asyncResource")
                         else oc[{"hv": "hvKv", "lv": "lvKv"}[port]] if oc["type"] == "transformer2W"
                         else oc[port]["ratedKv"])
                assert abs(rated - c["nominalKv"]) <= 0.1 * rated, (node["id"], other)
            for vt, _port in net.at_node(e, ("vt",)):
                v = net.comp(vt)
                volts = 1000.0 * c["nominalKv"] / (v["ratioPrimary"] / v["ratioSecondary"])
                assert 80.0 <= volts <= 150.0, (vt, volts)


def expected_of(project, register, inputs, report=False):
    net = Net(project)
    checks(net)
    generated = configs.generate(net)
    elements = {}
    summary = {key: 0 for key in (
        "total", "compliant", "compliantByOverride", "nonCompliant", "nonCompliantByOverride",
        "incomplete", "notSupported", "entityEvaluated", "excluded", "notApplicable",
        "notApplicableByStatement", "extendedBeyondTable1", "disabled")}
    used_inputs = []
    for node in project["nodes"]:
        if node["component"]["type"] != "relay":
            continue
        for element in node["component"]["elements"]:
            out, d, ratios = evaluate_element(net, generated, node["id"], element, register, inputs)
            elements[element["id"]] = out
            summary["total"] += 1
            summary[out["status"]] += 1
            summary["extendedBeyondTable1"] += out["extendsTable1"]
            for key in out["basis"]:
                if key.startswith("input:") and key not in used_inputs:
                    used_inputs.append(key)
            # ct-ratio-implausible: installed primary against the current
            # of the generation behind at the voltage of the CT.
            if d["unitsBehind"]:
                mva = 0.0
                for unit in d["unitsBehind"]:
                    u = unit_data(net, unit)
                    mva += net.comp(unit)["nameplateMva"] if u["sync"] else u["mvaB"]
                level_kv = (d["nominalKv"] * d.get("ratioProduct", 1.0))
                rated = 1000.0 * mva / (3 ** 0.5 * level_kv)
                primary = ratios.ct["primaryA"]
                assert rated / 2.0 <= primary <= 4.0 * rated, (element["id"], primary, rated)
            if report:
                line = [element["id"], out["application"], out["status"]]
                for option, r in out["options"].items():
                    if r["availability"] != "available":
                        line.append(f"{option}:-")
                    elif option == "5b":
                        line.append(f"5b:clr {r['clearancePercent']}")
                    else:
                        line.append(f"{option}:{r['limitInSettingUnit']} ({r['marginPercent']:+})")
                f = element["function"]
                tested = f.get("reach", f.get("controlVoltage", f.get("pickup")))
                if f["type"] == "voltageControlled":
                    tested = f["controlVoltage"]
                print("  ", " | ".join(str(x) for x in line), "| set", tested,
                      "| cfg", [c["name"] + ("*" if c["alsoStandsFor"] else "")
                                for c in out.get("configurations", [])],
                      "| diag", out["diagnostics"], "| ext" if out["extendsTable1"] else "")
    # The study level: configurations with the Real Power of every
    # synchronous unit in service in a state (section 7, item 16).
    groups = []
    for group in generated["groups"]:
        states = []
        for state in group["states"]:
            states.append({
                "id": state["id"], "name": state["name"], "inService": state["inService"],
                "evaluated": True, "reason": "",
                "realPower": [{"unit": u, "mw": q(unit_data(net, u)["mwB"], "mw"),
                               "entered": False, "reference": ""}
                              for u in state["inService"] if net.kind(u) == "syncGenerator"]})
        groups.append({"units": group["units"], "states": states})
    dependences = generated["dependences"]
    state = "; ".join(f"dep:{d['unit']}={'+'.join(d['runsOnlyWith'])}" for d in dependences)
    # A choice is in the record when it affected at least one element or
    # when the user selected it (section 22, item 1, and 22.2). No scope
    # fixture enters a choice, so each one stated here is a default of the
    # software that an element lists.
    assert all(value is None for value in project["study"].values())
    defaults = [("choice:restrained-overcurrent-voltage", "atFullVoltage"),
                ("choice:capability-sum", "vectorAtRatedPowerFactor"),
                ("choice:reactive-devices-with-synchronous", "exclude"),
                ("choice:parallel-export-paths", "allConnectedGeneration")]
    basis = {}
    for key, default in defaults:
        if any(key in out["basis"] for out in elements.values()):
            basis[key] = {"source": "softwareDefault", "state": default}
    basis["configurations"] = ({"source": "userSelected", "state": state} if dependences
                               else {"source": "softwareDefault", "state": "generated"})
    for key in sorted(used_inputs, key=lambda k: inputs.index(k[6:])):
        basis[key] = {"source": "userSelected"}
        if key == "input:transformer-role-uat":
            # One item for each UAT that an element uses, in file order
            # (section 22.3, rule 2).
            used = {uat for out in elements.values() if key in out["basis"] for uat in out["uats"]}
            basis[key]["state"] = "; ".join(f"{n['id']}=uat" for n in project["nodes"] if n["id"] in used)
    return {
        "summary": summary,
        "configurations": {"dependences": dependences, "groups": groups},
        "basis": basis,
        "diagnostics": [],
        "elements": elements,
    }


def numbers_of(value, found):
    if isinstance(value, dict):
        for v in value.values():
            numbers_of(v, found)
    elif isinstance(value, list):
        for v in value:
            numbers_of(v, found)
    elif isinstance(value, float) and not isinstance(value, bool):
        found.add(abs(value))


def check_prose(name, text, expected):
    """A decimal number of the title or the notes is a number of the
    expected block, with the digits it has there."""
    found = set()
    numbers_of(expected, found)
    prose = text["title"] + " " + text["notes"]
    # References to sections of the rules are no results.
    prose = re.sub(r"architecture \d+(\.\d+)?", "", prose)
    printed = text.get("printed", [])
    for token in re.findall(r"(?<![\w.])\d+\.\d+(?![\w])", prose):
        assert float(token) in found or token in printed, (
            f"{name}: {token} is not a number of the expected block")
    for word in ("engineer", "@"):
        assert word not in prose.lower(), (name, word)


def main():
    checkout = sys.argv[1]
    report = "--report" in sys.argv
    rules.STRICT = not report
    register, inputs = orders(checkout)
    target = os.path.join(checkout, "crates", "engine", "tests", "fixtures", "cases")
    for name, plant in PLANTS.items():
        project = plant().json()
        if report:
            print(name)
        expected = expected_of(project, register, inputs, report)
        text = TEXTS[name]
        case = {"id": name, "title": text["title"], "source": text["source"],
                "notes": text["notes"], "project": project, "expected": expected}
        check_prose(name, text, expected)
        if report:
            print("   summary", {k: v for k, v in expected["summary"].items() if v},
                  "TIES", sorted(set(rules.TIES)))
            rules.TIES.clear()
            continue
        with open(os.path.join(target, name + ".json"), "w") as out:
            json.dump(case, out, indent=1, ensure_ascii=False)
            out.write("\n")
    print("done")


if __name__ == "__main__":
    main()
