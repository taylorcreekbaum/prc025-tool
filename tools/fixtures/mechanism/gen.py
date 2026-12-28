"""Writes the mechanism fixtures m01 to m11, m13, m15 and m17 to m20 into
crates/engine/tests/fixtures/cases of the checkout given as argument.
Every number of an expected block is calculated here (lib.py); the status,
the application, the reasons, the diagnostics and the basis keys follow the
design rules (docs/architecture.md), cited beside each case.

Run: python3 -I gen.py <checkout>
"""
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402
from lib import (Builder, Current, Mho, Plant, determine, option_result, strip,  # noqa: E402
                 unavailable)

ROOT = sys.argv[1]
OUT = ROOT + "/crates/engine/tests/fixtures/cases"
BASIS = lib.Basis(ROOT + "/docs/architecture.md")

ORDER = ["status", "statusCode", "statusText", "byOverride", "extendsTable1", "notSupported",
         "notSupportedLifted", "split", "locationClass", "applicationRule", "application",
         "cutDeviceIds", "zoneUnitIds", "unitsBehind", "relevantUnits", "configurations",
         "simulationLocation", "uats", "measurement", "impedanceUsed", "settings", "options",
         "governingOption",
         "governingBasis",
         "optionsMet", "missing", "overrideResult", "diagnostics", "diagnosticsAt",
         "diagnosticsComplete", "basis"]


def expect(**parts):
    parts.setdefault("extendsTable1", False)
    parts.setdefault("notSupported", [])
    parts.setdefault("diagnostics", [])
    parts["diagnosticsComplete"] = True
    for key in parts:
        assert key in ORDER, key
    return {key: parts[key] for key in ORDER if key in parts and parts[key] is not None}


def verdict(options, elected=None, governs=True):
    status, code, governing, basis, met = determine(options, elected, governs)
    parts = {"status": status, "statusCode": code, "options": strip(options), "optionsMet": met}
    if governs:
        parts["governingOption"] = governing
        parts["governingBasis"] = basis
    return parts


def without(parts, application, reasons=(), errors=()):
    """`overrideResult.withoutOverride` from the outcome of the run without
    the override."""
    block = {"status": parts["status"], "statusCode": parts["statusCode"], "application": application}
    if parts["status"] in ("compliant", "nonCompliant"):
        governing = parts["governingOption"]
        block["governingOption"] = governing
        block["marginPercent"] = parts["options"][governing]["marginPercent"]
    block["notSupported"] = list(reasons)
    block["errors"] = list(errors)
    return block


def case(id_, title, source, notes, builder, elements, basis, diagnostics=(), extra=None):
    project = builder.project()
    expected = {"summary": lib.summary(elements),
                "configurations": Plant(project).expected_configurations(),
                "basis": basis, "diagnostics": list(diagnostics)}
    expected.update(extra or {})
    expected["elements"] = elements
    path = lib.write_case(OUT, {"id": id_, "title": title, "source": source, "notes": notes,
                                "project": project, "expected": expected})
    print("wrote", path)


DEFAULT_CONFIGURATIONS = {"source": "softwareDefault", "state": "generated"}
BY = dict(by="A. Reviewer", date="2026-03-02")

# The unit and the GSU of the worked examples of PRC-025-2 (pages 59 to 109).
UNIT = dict(mva=903.0, pf=0.85, kv=22.0, mw=700.0)
U1 = {"_id": "g1", "nameplateMva": 903.0, "ratedPf": 0.85, "grossMwReported": 700.0, "electedMw": None}
MW1 = {"g1": 700.0}
V_NOM = 345.0
N_GSU = 22.0 / 346.5
CONF1 = [{"id": "g1", "name": "Unit 1", "inService": ["g1"], "alsoStandsFor": []}]

# What every calculated element of the synchronous rows lists (rules 22.1,
# column "Listed on every element"), by the conditions of that column.
CUT = ["switching-state-as-drawn"]
CALCULATED = ["in-service-units-at-full-criterion", "most-restrictive-configuration-governs",
              "nominal-voltage-is-system-nominal", "limit-from-criterion-and-voltage",
              "strict-comparison", "time-delay-not-credited", "verdict-by-any-met-option",
              "setting-compared-as-set"]
DISTANCE = ["distance-tested-along-load-ray"]
# The role uat is on record on every element of the location class uat
# (rules 4.2 and 22.3).
ROLE_UAT = ("transformer-role-uat",)


def unit_and_gsu(b, with_hv_ct=None, with_lv_ct=None):
    """bus-hv .. GSU .. bus-gen .. Unit 1, the ports of bus-hv and bus-gen
    counted by the caller from 1 and 1."""
    if with_hv_ct:
        b.add("ct-gsu-h", "CT-GSU-H", lib.ct(with_hv_ct))
    b.add("gsu", "GSU", lib.gsu(903.0, 345.0, 22.0, 346.5, 12.14))
    if with_lv_ct:
        b.add("ct-gsu-l", "CT-GSU-L", lib.ct(with_lv_ct))
    b.add("bus-gen", "22 kV generator bus", lib.bus(22.0))
    b.add("g1", "Unit 1", lib.sync_unit(**UNIT))
    if with_hv_ct:
        b.wire("bus-hv.p1", "ct-gsu-h.a")
        b.wire("ct-gsu-h.b", "gsu.hv")
    else:
        b.wire("bus-hv.p1", "gsu.hv")
    if with_lv_ct:
        b.wire("gsu.lv", "ct-gsu-l.a")
        b.wire("ct-gsu-l.b", "bus-gen.p0")
    else:
        b.wire("gsu.lv", "bus-gen.p0")
    b.wire("bus-gen.p1", "g1.t")


def two_lines(facility, study=None, installed_l2=2000.0, l1_override=None, l2_override=None,
              l2_pickup=(3000.0, "primaryAmps")):
    """Figure 2 of the Application Guidelines: one unit, two lines between
    the plant bus and the Transmission system, a relay at the plant end of
    each line."""
    b = Builder(facility, study)
    b.add("grid", "Transmission system", lib.grid(345.0))
    b.add("bus-sys", "345 kV system bus", lib.bus(345.0))
    b.add("line1", "Line 1", lib.line(345.0, "12 mi"))
    b.add("ct-l1", "CT-L1", lib.ct(2000.0))
    b.add("line2", "Line 2", lib.line(345.0, "12 mi"))
    b.add("ct-l2", "CT-L2", lib.ct(installed_l2))
    b.add("bus-hv", "345 kV plant bus", lib.bus(345.0))
    b.wire("grid.t", "bus-sys.p0")
    b.wire("bus-sys.p1", "line1.a")
    b.wire("line1.b", "ct-l1.a")
    b.wire("ct-l1.b", "bus-hv.p0")
    b.wire("bus-sys.p2", "line2.a")
    b.wire("line2.b", "ct-l2.a")
    b.wire("ct-l2.b", "bus-hv.p2")
    unit_and_gsu(b)
    b.add("vt-hv", "VT-HV", lib.vt(345000.0, 115.0), x=-120.0)
    b.wire("vt-hv.p", "bus-hv.p3")
    b.add("r-l1", "R-L1", lib.relay("Line protection", [lib.current_input(2000.0), lib.voltage_input(3000.0, 115.0)], [
        lib.element("r-l1-21", "21", lib.distance(9.0, "secondaryOhms", 85.0), "towardTransmission",
                    voltage="v", override=l1_override)]), x=320.0)
    b.add("r-l2", "R-L2", lib.relay("Overcurrent protection", [lib.current_input(2000.0)], [
        lib.element("r-l2-51", "51", lib.overcurrent(*l2_pickup), "nonDirectional",
                    override=l2_override)]), x=320.0)
    b.sense("ct-l1", "r-l1", "i")
    b.sense("vt-hv", "r-l1", "v")
    b.sense("ct-l2", "r-l2", "i")
    return b


S_14A = lib.sync_criterion([U1], MW1, 1.20)
V_14A = 0.85 * V_NOM


def line_21():
    mho = Mho(9.0, "secondaryOhms", 85.0, 400.0, 3000.0, 400.0, 3000.0)
    options = {"14a": option_result("14a", mho, [("g1", S_14A, V_14A, 0.85)]), "14b": unavailable("14b")}
    return mho, options


def line_51(pickup=(3000.0, "primaryAmps"), installed=2000.0):
    current = Current(pickup[0], pickup[1], 2000.0, 5.0, installed, 5.0)
    options = {"15a": option_result("15a", current, [("g1", S_14A, V_14A, 0.85)]), "15b": unavailable("15b")}
    return current, options


# --------------------------------------------------------------------- m01
def m01():
    b = two_lines("Example plant: one unit, two export lines")
    mho, o21 = line_21()
    cur, o51 = line_51()
    choice = ["parallel-export-paths"]
    common = dict(extendsTable1=True, split="bothSidesReachGrid", locationClass="interconnection",
                  applicationRule=6, application="interconnectionSync", unitsBehind=["g1"],
                  relevantUnits=["g1"], configurations=CONF1, simulationLocation="gsuHighSide")
    e21 = expect(cutDeviceIds=["ct-l1"], settings=mho.settings(), **verdict(o21), **common,
                 basis=BASIS.keys("r-l1-21", choice, True, CUT + CALCULATED + DISTANCE))
    e51 = expect(cutDeviceIds=["ct-l2"], settings=cur.settings(), **verdict(o51), **common,
                 basis=BASIS.keys("r-l2-51", choice, True, CUT + CALCULATED))
    lim = o51["15a"]["limit"]
    notes = (
        "The unit of the standard's examples exports over two lines between the plant bus and the "
        "Transmission system, with a relay at the plant end of each line. Removing the CTs of one line "
        "does not split the network: both of their nodes still reach the grid symbol, through the other "
        "line, without passing the GSU. The relay is on one of several export paths (architecture 5.3, "
        "case 1), an arrangement that Attachment 1 says Table 1 does not address directly. The compliance "
        "choice parallel-export-paths decides. It is not entered in this project, so its default "
        "allConnectedGeneration is in effect: behind each relay is everything connected to its CTs "
        "without passing a node that holds the grid symbol, here Unit 1 through the GSU, and row 6 of "
        "architecture 6 gives the application interconnectionSync. Each line is held against the whole "
        f"unit, as with the other line out of service: Option 14a at {o21['14a']['outcomes'][0]['voltageKv']} kV "
        f"gives {o21['14a']['limit']} ohm primary for the 21 on Line 1 (margin {o21['14a']['marginPercent']} %), "
        f"and Option 15a gives {lim} A for the 51 on Line 2, whose pickup of {cur.settings()['pickup']['actualPrimary']} A "
        f"meets it by {o51['15a']['marginPercent']} %. Options 14b and 15b need a simulation result and none is entered. "
        "Where the result records the choice: both elements list the basis entry choice:parallel-export-paths, "
        "the record marks it as a default of the software with the state allConnectedGeneration, both "
        "statuses carry the mark 'extends Table 1', and the summary counts them in extendedBeyondTable1. "
        "Neither element has a 'not supported' reason or an override. Without the default, under the option "
        "notEvaluated, both elements would be NotSupported with the reason parallel-paths (fixture "
        "m02-two-export-lines-override)."
    )
    case("m01-two-export-lines-all-generation",
         "Two export lines, the default of the choice parallel-export-paths: each line relay is evaluated for the whole unit and marked 'extends Table 1'",
         "Simplification plan 6.2, mechanism m01; architecture 5.3 (the cut does not split, case 1), 6 (rule 6) and 22.2; PRC-025-2, Attachment 1, Multiple Lines, and Figure 2",
         notes, b, {"r-l1-21": e21, "r-l2-51": e51},
         {"choice:parallel-export-paths": {"source": "softwareDefault", "state": "allConnectedGeneration"},
          "configurations": DEFAULT_CONFIGURATIONS})


# --------------------------------------------------------------------- m02
def m02():
    reason = "Line 2 carries the whole output of Unit 1 while Line 1 is out of service"
    ovr = lib.override("calculation", reason, "", application="interconnectionSync", unitsBehind=["g1"], **BY)
    b = two_lines("Example plant: one unit, two export lines", {"parallelExportPaths": "notEvaluated"},
                  l2_override=ovr)
    cur, o51 = line_51()
    choice = ["parallel-export-paths"]
    e21 = expect(status="notSupported", statusCode="not-supported", notSupported=["parallel-paths"],
                 split="bothSidesReachGrid", applicationRule=3, cutDeviceIds=["ct-l1"],
                 basis=BASIS.keys("r-l1-21", choice, False, CUT))
    run = verdict(o51)
    e51 = expect(statusText="Compliant (override)", byOverride=True, notSupported=["parallel-paths"],
                 notSupportedLifted=["parallel-paths"], split="bothSidesReachGrid",
                 locationClass="interconnection", applicationRule=3, application="interconnectionSync",
                 cutDeviceIds=["ct-l2"], unitsBehind=["g1"], relevantUnits=["g1"], configurations=CONF1,
                 settings=cur.settings(), **run,
                 missing=[{"at": "r-l2-51", "path": "elementOverride.load"},
                          {"at": "r-l2-51", "path": "elementOverride.voltageKv"}],
                 overrideResult={"kind": "calculation", "selfContained": False,
                                 "fields": ["application", "unitsBehind"],
                                 "withoutOverride": {"status": "notSupported", "statusCode": "not-supported",
                                                     "notSupported": ["parallel-paths"], "errors": []}},
                 basis=BASIS.keys("r-l2-51", choice, True, CUT + CALCULATED, override=True))
    notes = (
        "The plant of fixture m01-two-export-lines-all-generation with the compliance choice "
        "parallel-export-paths set to notEvaluated. The cut of each line relay does not split the network "
        "(architecture 5.3, case 1; row 3 of architecture 6), and under this option the tool names no "
        "generation for a relay on one of several export paths. r-l1-21 has no override: it is NotSupported "
        "with the reason parallel-paths, nothing is calculated for it and it has no option. r-l2-51 carries "
        "an override of kind calculation with application = interconnectionSync and unitsBehind = Unit 1, "
        "its reason, author and date; no reference is required, because neither a criterion nor a voltage "
        "is entered (architecture 16.4, rule 5). The override supplies what the reason left open "
        "(architecture 16.3): the reason is lifted and stays in the result, marked as lifted. The class is "
        "that of the selected application, the relay location node is the first node of the cut in file "
        "order, and the nominal voltage is taken there (architecture 8.1, an element evaluated without a "
        f"split). Option 15a at {o51['15a']['outcomes'][0]['voltageKv']} kV with Unit 1 as the generation of the "
        f"criterion gives {o51['15a']['limit']} A; the pickup of {cur.settings()['pickup']['actualPrimary']} A meets it by "
        f"{o51['15a']['marginPercent']} %. Without a split the place of a simulation cannot be checked, so Option 15b "
        "is evaluated from an entered criterion and an entered voltage only: it is missingInputs, and the "
        "missing inputs name elementOverride.load and elementOverride.voltageKv (architecture 8.7). "
        "Where the result records the override: the status reads 'Compliant (override)', the summary counts "
        "the element in compliantByOverride and not in compliant, overrideResult names the entered fields and "
        "the outcome without the override (NotSupported, parallel-paths), the element lists override:r-l2-51, "
        "and the interface and the report show the notice on an override beside it (architecture 16.4; the "
        "text is held once in the catalogue). The choice is in the record as selected by the user and is "
        "listed on both elements; under notEvaluated it does not extend Table 1, so no status carries the mark."
    )
    case("m02-two-export-lines-override",
         "Two export lines with the choice parallel-export-paths set to notEvaluated: NotSupported without an override, 'Compliant (override)' with the application and the units named by the user",
         "Simplification plan 6.2, mechanism m02; architecture 5.3, 8.1, 8.7, 16.3 (parallel-paths) and 16.4",
         notes, b, {"r-l1-21": e21, "r-l2-51": e51},
         {"choice:parallel-export-paths": {"source": "userSelected", "state": "notEvaluated"},
          "configurations": DEFAULT_CONFIGURATIONS,
          "override:r-l2-51": {"source": "userSelected"}})


# --------------------------------------------------------------------- m03
def m03():
    b = Builder("Example plant: a unit connected at generator voltage")
    b.add("grid", "Transmission system", lib.grid(13.8))
    b.add("bus-gen", "13.8 kV bus", lib.bus(13.8))
    b.add("ct-g1", "CT-G1", lib.ct(1200.0))
    b.add("g1", "Unit 1", lib.sync_unit(25.0, 0.85, 13.8, 20.0))
    b.add("vt-gen", "VT-GEN", lib.vt(13800.0, 120.0), x=-120.0)
    b.wire("grid.t", "bus-gen.p0")
    b.wire("bus-gen.p1", "ct-g1.a")
    b.wire("ct-g1.b", "g1.t")
    b.wire("vt-gen.p", "bus-gen.p2")
    load = {"criterionMw": 23.0, "criterionMvar": 36.66}
    v_entered = 13.11
    reason = ("The step-up transformer belongs to the Transmission Owner and is not part of this study; "
              "the criterion of Option 1a is formed by hand from the capability of the unit")
    ovr = lib.override("calculation", reason, "Calculation sheet C-1, revision 2",
                       application="syncGenerator", option="1a", load=load, voltageKv=v_entered, **BY)
    b.add("r-g1", "R-G1", lib.relay("Generator protection", [lib.current_input(1200.0), lib.voltage_input(115.0, 120.0)], [
        lib.element("r-g1-21", "21", lib.distance(5.0, "secondaryOhms", 80.0), "towardTransmission",
                    voltage="v", override=ovr),
        lib.element("r-g1-51", "51", lib.overcurrent(6.0, "secondaryAmps"), "nonDirectional")]), x=320.0)
    b.sense("ct-g1", "r-g1", "i")
    b.sense("vt-gen", "r-g1", "v")
    mho = Mho(5.0, "secondaryOhms", 80.0, 240.0, 115.0, 240.0, 115.0)
    s_c = complex(load["criterionMw"], load["criterionMvar"])
    o = {"1a": option_result("1a", mho, None, entered_once=(s_c, v_entered))}
    o["1a"]["enteredCriterion"] = True
    # The options the override does not name (architecture 10.1, item 4).
    o["1b"] = unavailable("1b", "notAvailable")
    o["1c"] = unavailable("1c", "notAvailable")
    run = verdict(o, elected="1a")
    derived = dict(locationClass="interconnection", applicationRule=6, cutDeviceIds=["ct-g1"],
                   unitsBehind=["g1"])
    e21 = expect(statusText="Compliant (override)", byOverride=True, application="syncGenerator",
                 settings=mho.settings(), missing=[], **run, **derived,
                 overrideResult={"kind": "calculation", "selfContained": True,
                                 "fields": ["application", "option", "load", "voltageKv"],
                                 "withoutOverride": {"status": "incomplete", "statusCode": "model-error",
                                                     "application": "interconnectionSync",
                                                     "notSupported": [], "errors": ["no-gsu-on-path"]}},
                 diagnostics=["no-gsu-on-path"],
                 basis=BASIS.keys("r-g1-21", (), False,
                                  CUT + ["limit-from-criterion-and-voltage", "strict-comparison",
                                         "time-delay-not-credited", "verdict-by-any-met-option",
                                         "setting-compared-as-set"] + DISTANCE, override=True))
    e51 = expect(status="incomplete", statusCode="model-error", application="interconnectionSync",
                 diagnostics=["no-gsu-on-path"], basis=BASIS.keys("r-g1-51", (), False, CUT), **derived)
    notes = (
        "Unit 1 is drawn connected at generator voltage: the grid symbol stands at the 13.8 kV bus and the "
        "project holds no transformer of role gsu. The CTs at the unit carry Unit 1 and their grid-side node "
        "reaches the grid symbol without passing a GSU: row 6 of architecture 6, class interconnection, and a "
        "unit behind the cut that reaches it without passing a transformer of role gsu raises no-gsu-on-path, "
        "an Error of the derivation (architecture 5.5, further rule 2). r-g1-51 has no override: it is "
        "Incomplete with the code model-error, and no option is calculated for it. r-g1-21 carries an override "
        "of kind calculation that enters every quantity of the limit of its option: application = "
        f"syncGenerator, option = 1a, the criterion {load['criterionMw']} MW and {load['criterionMvar']} Mvar with the "
        f"margin of the row included, and the voltage {v_entered} kV, with reason, reference, author and date. "
        "The override is self-contained (architecture 16.4): nothing of the topology is used, the Error of "
        "the derivation is set aside and stays in the diagnostics of the element, and the limit comes from "
        f"the entered values alone, Z = V x V / S = {o['1a']['limit']} ohm primary at the angle of the entered "
        f"criterion. The setting is converted through the element's own CT and VT ratios: the reach of "
        f"{mho.settings()['reach']['actualPrimary']} ohm primary meets the limit along the load ray by {o['1a']['marginPercent']} %. "
        "The option is evaluated once, without an operating configuration, because neither its criterion nor "
        "its voltage depends on the units in service (architecture 7, item 17), and it is labelled as a "
        "criterion entered by the user (enteredCriterion). Where the result records the override: the status "
        "reads 'Compliant (override)', the summary counts it in compliantByOverride, overrideResult states "
        "selfContained, the four entered fields and the outcome without the override (Incomplete, model-error, "
        "with the Error no-gsu-on-path), and the element lists override:r-g1-21. The tool has no value of its "
        "own for the criterion or the voltage here, so nothing is compared with the entered values and "
        "override-less-restrictive is not raised. Options 1b and 1c, which the override does not name, are "
        "notAvailable with the reason that the override enters every value of the limit for Option 1a only "
        "(architecture 10.1, item 4); the element has no missing input, and the voltage entered for Option 1a "
        "is not asked for again. The same relay without the override is the Incomplete of r-g1-51."
    )
    case("m03-self-contained-override-without-gsu",
         "A unit with no transformer of role gsu on its path: Incomplete without an override, 'Compliant (override)' with a self-contained override",
         "Simplification plan 6.2, mechanism m03; architecture 5.5 (further rule 2), 9.4 (entered by an override), 16.1 (rule 6) and 16.4 (self-contained, rule 7)",
         notes, b, {"r-g1-21": e21, "r-g1-51": e51},
         {"configurations": DEFAULT_CONFIGURATIONS, "override:r-g1-21": {"source": "userSelected"}})


# --------------------------------------------------------------------- m04
def uat_plant(facility):
    b = Builder(facility)
    b.add("grid", "Transmission system", lib.grid(345.0))
    b.add("bus-hv", "345 kV bus", lib.bus(345.0))
    b.wire("grid.t", "bus-hv.p0")
    unit_and_gsu(b)
    b.add("ct-uat", "CT-UAT", lib.ct(3000.0), x=160.0)
    b.add("uat", "UAT", lib.uat(60.0, 22.0, 6.9, ["g1"]), x=160.0)
    b.add("bus-aux", "6.9 kV auxiliary bus", lib.bus(6.9), x=160.0)
    b.add("aux", "Unit auxiliaries", lib.load(45.0), x=160.0)
    b.add("vt-gen", "VT-GEN", lib.vt(22000.0, 110.0), x=-120.0)
    b.wire("bus-gen.p2", "ct-uat.a")
    b.wire("ct-uat.b", "uat.hv")
    b.wire("uat.lv", "bus-aux.p0")
    b.wire("bus-aux.p1", "aux.t")
    b.wire("vt-gen.p", "bus-gen.p3")
    return b


def m04():
    b = uat_plant("Example plant: one unit with a unit auxiliary transformer")
    load = {"criterionMw": 76.5, "criterionMvar": 47.41}
    v_entered = 22.0
    reason = ("Table 1 has no impedance criterion at a unit auxiliary transformer; the reach is held "
              "against 150 % of the transformer nameplate, 60 MVA, at a power factor of 0.85 and at "
              "the rated voltage of its high-voltage winding")
    ovr = lib.override("calculation", reason, "Calculation sheet C-2, revision 1",
                       application="syncGenerator", option="1a", load=load, voltageKv=v_entered, **BY)
    b.add("r-uat", "R-UAT", lib.relay("Transformer protection", [lib.current_input(3000.0), lib.voltage_input(200.0, 110.0)], [
        lib.element("r-uat-21", "21 zone 1", lib.distance(6.0, "secondaryOhms", 75.0),
                    "towardAuxiliaryLoad", voltage="v", override=ovr),
        lib.element("r-uat-21-z2", "21 zone 2", lib.distance(9.0, "secondaryOhms", 75.0),
                    "towardAuxiliaryLoad", voltage="v")]), x=320.0)
    b.sense("ct-uat", "r-uat", "i")
    b.sense("vt-gen", "r-uat", "v")
    mho = Mho(6.0, "secondaryOhms", 75.0, 600.0, 200.0, 600.0, 200.0)
    s_c = complex(load["criterionMw"], load["criterionMvar"])
    o = {"1a": option_result("1a", mho, None, entered_once=(s_c, v_entered))}
    o["1a"]["enteredCriterion"] = True
    run = verdict(o, elected="1a")
    derived = dict(locationClass="uat", applicationRule=4, cutDeviceIds=["ct-uat"], unitsBehind=[],
                   uats=["uat"], notSupported=["no-table1-criterion"])
    at_uat = CUT + ["uat-is-a-load"]
    e1 = expect(statusText="Compliant (override)", byOverride=True, application="syncGenerator",
                notSupportedLifted=["no-table1-criterion"], settings=mho.settings(), **run, **derived,
                overrideResult={"kind": "calculation", "selfContained": True,
                                "fields": ["application", "option", "load", "voltageKv"],
                                "withoutOverride": {"status": "notSupported", "statusCode": "not-supported",
                                                    "application": "uat",
                                                    "notSupported": ["no-table1-criterion"], "errors": []}},
                basis=BASIS.keys("r-uat-21", (), False,
                                 at_uat + ["limit-from-criterion-and-voltage", "strict-comparison",
                                           "time-delay-not-credited", "verdict-by-any-met-option",
                                           "setting-compared-as-set"] + DISTANCE,
                                 inputs=ROLE_UAT, override=True))
    e2 = expect(status="notSupported", statusCode="not-supported", application="uat",
                basis=BASIS.keys("r-uat-21-z2", (), False, at_uat, inputs=ROLE_UAT), **derived)
    notes = (
        "A distance relay on the high-voltage side of the unit auxiliary transformer. No generating unit is "
        "behind its CTs and the part behind holds the high-voltage terminal of the UAT: row 4 of "
        "architecture 6, class uat, application uat. Table 1 has no criterion for a 21 at a UAT; the cell of "
        "architecture 9.2 is 'none' and the tool derives none. r-uat-21-z2 has no override: it is "
        "NotSupported with the reason no-table1-criterion and has no option. r-uat-21 carries an override of "
        "kind calculation with application = syncGenerator and option = 1a, which name the impedance formula "
        f"to use, the criterion {load['criterionMw']} MW and {load['criterionMvar']} Mvar (150 % of the 60 MVA nameplate, "
        f"margin included) and the voltage {v_entered} kV, with reason, reference, author and date. Application and "
        "option are entered and valid, so the reason is lifted (architecture 16.3) and stays in the result, "
        "marked as lifted; with the criterion and the voltage entered as well the override is self-contained. "
        f"The limit is Z = V x V / S = {o['1a']['limit']} ohm primary at the angle of the entered criterion, "
        f"{o['1a']['limitSecondary']} ohm at the relay; the reach of {mho.settings()['reach']['relaySecondary']} ohm secondary meets it along "
        f"the load ray by {o['1a']['marginPercent']} %. The option is evaluated once and is labelled as a criterion "
        "entered by the user (enteredCriterion): the report prints 'criterion entered by the user (formula of "
        "Option 1a)', not 'Option 1a' (architecture 9.4 and 16.4, rule 10). Where the result records the "
        "override: the status reads 'Compliant (override)', the summary counts it in compliantByOverride, "
        "overrideResult states the four entered fields and the outcome without the override (NotSupported, "
        "no-table1-criterion, application uat), and the element lists override:r-uat-21. The register "
        "entries of the generation and of the nominal voltage are not listed on it: the override took their "
        "place (architecture 22, rule 9). The direction towardAuxiliaryLoad is that of a relay at a UAT "
        "(architecture 9.1)."
    )
    case("m04-override-21-at-uat",
         "A 21 at a unit auxiliary transformer: NotSupported without an override; with the criterion and the voltage entered by the user it is 'Compliant (override)', labelled as entered",
         "Simplification plan 6.2, mechanism m04; architecture 9.2 (note 1), 9.4 (entered by an override), 16.3 (no-table1-criterion) and 16.4",
         notes, b, {"r-uat-21": e1, "r-uat-21-z2": e2},
         {"configurations": DEFAULT_CONFIGURATIONS,
          "input:transformer-role-uat": {"source": "userSelected", "state": "uat=uat"},
          "override:r-uat-21": {"source": "userSelected"}})


# --------------------------------------------------------------------- m05
def high_side_plant(facility, elements_of):
    b = Builder(facility)
    b.add("grid", "Transmission system", lib.grid(345.0))
    b.add("bus-hv", "345 kV bus", lib.bus(345.0))
    b.wire("grid.t", "bus-hv.p0")
    unit_and_gsu(b, with_hv_ct=2000.0)
    b.add("vt-hv", "VT-HV", lib.vt(345000.0, 115.0), x=-120.0)
    b.wire("vt-hv.p", "bus-hv.p2")
    b.add("r-gsu-h", "R-GSU-H", lib.relay("Transformer protection",
                                          [lib.current_input(2000.0), lib.voltage_input(3000.0, 115.0)],
                                          elements_of), x=320.0)
    b.sense("ct-gsu-h", "r-gsu-h", "i")
    b.sense("vt-hv", "r-gsu-h", "v")
    return b


HIGH_SIDE = dict(locationClass="interconnection", applicationRule=6, application="interconnectionSync",
                 cutDeviceIds=["ct-gsu-h"], unitsBehind=["g1"], relevantUnits=["g1"],
                 configurations=CONF1, simulationLocation="gsuHighSide")


def m05():
    reason = "The relay is evaluated under the overcurrent row of the Elements that connect the GSU"
    o1 = lib.override("calculation", reason, "", option="15a", **BY)
    o2 = lib.override("calculation", "The relay is evaluated under the distance row of the Elements that connect the GSU",
                      "", option="14a", **BY)
    b = high_side_plant("Example plant: one unit, relays on the high-voltage side of the GSU", [
        lib.element("r-gsu-h-21", "21", lib.distance(8.0, "secondaryOhms", 85.0), "towardTransmission",
                    voltage="v", override=o1),
        lib.element("r-gsu-h-51", "51", lib.overcurrent(7.5, "secondaryAmps"), "nonDirectional", override=o2)])
    mho = Mho(8.0, "secondaryOhms", 85.0, 400.0, 3000.0, 400.0, 3000.0)
    o21 = {"14a": option_result("14a", mho, [("g1", S_14A, V_14A, 0.85)]), "14b": unavailable("14b")}
    cur = Current(7.5, "secondaryAmps", 2000.0, 5.0, 2000.0, 5.0)
    o51 = {"15a": option_result("15a", cur, [("g1", S_14A, V_14A, 0.85)]), "15b": unavailable("15b")}
    elements = {}
    for id_, setting, options, extra in (("r-gsu-h-21", mho, o21, DISTANCE), ("r-gsu-h-51", cur, o51, [])):
        tool = verdict({k: dict(v) for k, v in options.items()})
        listed = verdict(options, governs=False)
        elements[id_] = expect(
            status="incomplete", statusCode="model-error", statusText="Incomplete", byOverride=False,
            settings=setting.settings(), options=listed["options"], optionsMet=listed["optionsMet"],
            overrideResult={"kind": "calculation", "selfContained": False, "fields": ["option"],
                            "withoutOverride": without(tool, "interconnectionSync")},
            diagnostics=["override-invalid"], diagnosticsAt={"override-invalid": ["elementOverride.option"]},
            basis=BASIS.keys(id_, (), True, CUT + CALCULATED + extra, override=True), **HIGH_SIDE)
    m21 = elements["r-gsu-h-21"]["overrideResult"]["withoutOverride"]["marginPercent"]
    m51 = elements["r-gsu-h-51"]["overrideResult"]["withoutOverride"]["marginPercent"]
    notes = (
        "Two relays on the high-voltage side of the GSU of the unit of the standard's examples; the tool "
        "derives the application interconnectionSync for both (row 6 of architecture 6). r-gsu-h-21, a "
        "distance element, carries an override of kind calculation that names Option 15a, an overcurrent "
        "option; r-gsu-h-51, an overcurrent element, carries one that names Option 14a, an impedance option. "
        "Each option is an option of the application in effect but lies outside the family of the element "
        "(architecture 9.2 and 16.4, rule 1): an overcurrent criterion cannot be selected for a distance "
        "element, nor the reverse. override-invalid is raised at elementOverride.option, an Error, and rule 2 "
        "of architecture 16.1 decides: both elements are Incomplete with the code model-error, shown as "
        "'Incomplete' and not counted as an override. The override is not applied in part: the other parts of "
        "each result are those of the run without the override, listed for information, and no option "
        "governs. overrideResult is present also for the invalid override and states what the tool "
        f"determines without it: the 21 would be Compliant under Option 14a with {m21} %, the 51 Compliant "
        f"under Option 15a with {m51} %. Neither verdict is taken over while the invalid record stands, and "
        "the entered option is not dropped without a word. Both elements list their override in the basis "
        "record with the entries of the run without it."
    )
    case("m05-override-across-families",
         "An overcurrent option named for a distance element, and an impedance option for an overcurrent element: override-invalid, Incomplete, the override not applied",
         "Simplification plan 6.2, mechanism m05; architecture 9.2 (families), 10.3 (elected option, rule 1), 16.1 (rule 2) and 16.4 (rule 1 and result rule 3)",
         notes, b, elements,
         {"configurations": DEFAULT_CONFIGURATIONS,
          "override:r-gsu-h-21": {"source": "userSelected"}, "override:r-gsu-h-51": {"source": "userSelected"}})


# --------------------------------------------------------------------- m06
def m06():
    own = lib.override("ownEvaluation",
                       "Evaluated outside the tool: the control voltage is held against 75 % of the calculated generator bus voltage",
                       "Evaluation report E-7, revision 1", **BY)
    own2 = lib.override("ownEvaluation", "Evaluated outside the tool with the relay manufacturer's method",
                        "Evaluation report E-8, revision 1", **BY)
    vc = {"type": "voltageControlled", "pickup": 6.0, "unit": "secondaryAmps", "controlVoltage": 80.0,
          "voltageUnit": "percentOfNominal",
          "curve": {"family": "ieeeVeryInverse", "timeDial": 4.0, "definiteTimeS": None,
                    "referenceMultiple": None, "equation": None, "points": [], "pointsLower": []}}
    b = high_side_plant("Example plant: one unit, relays on the high-voltage side of the GSU", [
        lib.element("r-gsu-h-51vc", "51V-C", vc, "nonDirectional", voltage="v", override=own),
        lib.element("r-gsu-h-51", "51", lib.overcurrent(7.5, "secondaryAmps"), "nonDirectional", override=own2)])
    cur = Current(7.5, "secondaryAmps", 2000.0, 5.0, 2000.0, 5.0)
    o51 = {"15a": option_result("15a", cur, [("g1", S_14A, V_14A, 0.85)]), "15b": unavailable("15b")}
    tool = verdict({k: dict(v) for k, v in o51.items()})
    listed = verdict(o51, governs=False)
    evc = expect(status="entityEvaluated", statusCode="own-evaluation", statusText="Evaluated by the user",
                 byOverride=True, notSupported=["no-table1-criterion"], locationClass="interconnection",
                 applicationRule=6, application="interconnectionSync", cutDeviceIds=["ct-gsu-h"],
                 unitsBehind=["g1"],
                 overrideResult={"kind": "ownEvaluation", "selfContained": False, "fields": [],
                                 "withoutOverride": {"status": "notSupported", "statusCode": "not-supported",
                                                     "application": "interconnectionSync",
                                                     "notSupported": ["no-table1-criterion"], "errors": []}},
                 basis=BASIS.keys("r-gsu-h-51vc", (), False, CUT, override=True))
    e51 = expect(status="incomplete", statusCode="model-error", statusText="Incomplete", byOverride=False,
                 settings=cur.settings(), options=listed["options"], optionsMet=listed["optionsMet"],
                 overrideResult={"kind": "ownEvaluation", "selfContained": False, "fields": [],
                                 "withoutOverride": without(tool, "interconnectionSync")},
                 diagnostics=["override-invalid"],
                 diagnosticsAt={"override-invalid": ["elementOverride.kind"]},
                 basis=BASIS.keys("r-gsu-h-51", (), True, CUT + CALCULATED, override=True), **HIGH_SIDE)
    margin = e51["overrideResult"]["withoutOverride"]["marginPercent"]
    notes = (
        "Two elements of a relay on the high-voltage side of the GSU, each with an override of kind "
        "ownEvaluation: an evaluation made outside the tool, with reason, reference, author and date. "
        "r-gsu-h-51vc is a voltage-controlled overcurrent element at the interconnection. Table 1 has no "
        "criterion for it there (architecture 9.2, note 1) and the tool gives no verdict: without the "
        "override it is NotSupported with the reason no-table1-criterion. The own evaluation is admissible "
        "(architecture 16.4): the status is EntityEvaluated with the code own-evaluation, shown as 'Evaluated "
        "by the user' with the status of the tool beside it. It is never Compliant: the summary counts it in "
        "entityEvaluated alone, nothing is calculated by the override, the reason stays listed and is not "
        "lifted, and overrideResult.withoutOverride holds what the tool found. r-gsu-h-51 is a time "
        "overcurrent element for which the tool has a verdict of its own, Compliant under Option 15a with "
        f"{margin} %. An own evaluation cannot take the place of a verdict of the tool: override-invalid is "
        "raised at elementOverride.kind and the element is Incomplete with the code model-error (rule 2 of "
        "architecture 16.1). The "
        "options of the run without the override are listed for information and none governs. Both elements "
        "list their override in the basis record."
    )
    case("m06-own-evaluation",
         "An own evaluation of the user: 'Evaluated by the user' where the tool gives no verdict, override-invalid where it gives one",
         "Simplification plan 6.2, mechanism m06; architecture 16.1 (rules 2 and 4) and 16.4 (kind ownEvaluation)",
         notes, b, {"r-gsu-h-51vc": evc, "r-gsu-h-51": e51},
         {"configurations": DEFAULT_CONFIGURATIONS,
          "override:r-gsu-h-51vc": {"source": "userSelected"}, "override:r-gsu-h-51": {"source": "userSelected"}})


# --------------------------------------------------------------------- m07
def m07():
    statement = lib.override("notSubject",
                             "The relay is on a Transmission line that is not used exclusively to export energy from the plant",
                             "Interconnection agreement, exhibit B", statementType="transmissionLine", **BY)
    b = Builder("Example plant: one unit, one line to the Transmission system")
    b.add("grid", "Transmission system", lib.grid(345.0))
    b.add("bus-sys", "345 kV system bus", lib.bus(345.0))
    b.add("line1", "Line 1", lib.line(345.0, "12 mi"))
    b.add("ct-line", "CT-L1", lib.ct(2000.0))
    b.add("bus-hv", "345 kV plant bus", lib.bus(345.0))
    b.wire("grid.t", "bus-sys.p0")
    b.wire("bus-sys.p1", "line1.a")
    b.wire("line1.b", "ct-line.a")
    b.wire("ct-line.b", "bus-hv.p0")
    unit_and_gsu(b)
    b.add("r-line", "R-L1", lib.relay("Overcurrent protection", [lib.current_input(2000.0)], [
        lib.element("r-line-51", "51", lib.overcurrent(2400.0, "primaryAmps"), "nonDirectional",
                    override=statement)]), x=320.0)
    b.sense("ct-line", "r-line", "i")
    cur = Current(2400.0, "primaryAmps", 2000.0, 5.0, 2000.0, 5.0)
    o51 = {"15a": option_result("15a", cur, [("g1", S_14A, V_14A, 0.85)]), "15b": unavailable("15b")}
    tool = verdict({k: dict(v) for k, v in o51.items()})
    listed = verdict(o51, governs=False)
    e = expect(status="notApplicable", statusCode="not-subject-by-statement",
               statusText="Not applicable (user's statement)", byOverride=True,
               locationClass="interconnection", applicationRule=6, application="interconnectionSync",
               cutDeviceIds=["ct-line"], unitsBehind=["g1"], relevantUnits=["g1"], configurations=CONF1,
               simulationLocation="gsuHighSide", settings=cur.settings(), options=listed["options"],
               optionsMet=listed["optionsMet"],
               overrideResult={"kind": "notSubject", "statementType": "transmissionLine",
                               "selfContained": False, "fields": [],
                               "withoutOverride": without(tool, "interconnectionSync")},
               diagnostics=["statement-on-only-path"],
               diagnosticsAt={"statement-on-only-path": ["elementOverride.statementType"]},
               basis=BASIS.keys("r-line-51", (), True, CUT + CALCULATED, override=True))
    wo = e["overrideResult"]["withoutOverride"]
    notes = (
        "The unit of the standard's examples with one line to the Transmission system and a time overcurrent "
        "relay at the plant end of that line. The element carries an override of kind notSubject with the "
        "statement type transmissionLine: the user states that the relay is on a Transmission line not "
        "used exclusively to export energy from the plant, with reason, reference, author and date. The tool "
        "makes no admissibility check and does not verify the statement (architecture 16.4): the status is "
        "NotApplicable with the code not-subject-by-statement, shown as 'Not applicable (user's statement)'. "
        "One self-check is kept. Without the statement the cut of the element splits the network and Unit 1 "
        "is behind it, so this line is the only connection of Unit 1 to the Transmission system: "
        "statement-on-only-path, a Warning, is raised at elementOverride.statementType and names the unit. It "
        "decides no status. The tool still evaluates the element without the statement and shows the outcome: "
        f"interconnectionSync, Option 15a = {o51['15a']['limit']} A at {o51['15a']['outcomes'][0]['voltageKv']} kV, and the pickup of "
        f"{cur.settings()['pickup']['actualPrimary']} A does not meet it ({wo['marginPercent']} %). The element would be NonCompliant. "
        "That outcome is in overrideResult.withoutOverride and the options are listed for information; no "
        "option governs and nothing reads as a pass. Where the result records the statement: the summary "
        "counts the element in notApplicable and in notApplicableByStatement, the element lists "
        "override:r-line-51 with the entries of the run without the statement, and the interface and the "
        "report show the notice on an override beside it."
    )
    case("m07-not-subject-on-only-path",
         "A statement that the relay is on a Transmission line, made for the only line of the plant: NotApplicable by the user's statement, with the Warning statement-on-only-path and the outcome without the statement",
         "Simplification plan 6.2, mechanism m07; architecture 4.3 and 16.4 (kind notSubject, self-check 3)",
         notes, b, {"r-line-51": e},
         {"configurations": DEFAULT_CONFIGURATIONS, "override:r-line-51": {"source": "userSelected"}})


# --------------------------------------------------------------------- m08
def m08():
    b = Builder("Example plant: two units on one generator bus, the breaker of Unit 2 drawn open")
    # Two like units of 86 MVA at 13.8 kV behind a GSU rated for both.
    b.add("grid", "Transmission system", lib.grid(138.0))
    b.add("bus-hv", "138 kV bus", lib.bus(138.0))
    b.wire("grid.t", "bus-hv.p0")
    b.add("ct-gsu-h", "CT-GSU-H", lib.ct(1200.0))
    gsu = lib.gsu(180.0, 138.0, 13.8, 138.0, 9.0, base_mva=108.0)
    gsu["detc"] = {"type": "notFitted"}
    b.add("gsu", "GSU", gsu)
    b.add("ct-gsu-l", "CT-GSU-L", lib.ct(10000.0))
    b.add("bus-gen", "13.8 kV generator bus", lib.bus(13.8))
    b.add("g1", "Unit 1", lib.sync_unit(86.0, 0.85, 13.8, 70.0))
    b.wire("bus-hv.p1", "ct-gsu-h.a")
    b.wire("ct-gsu-h.b", "gsu.hv")
    b.wire("gsu.lv", "ct-gsu-l.a")
    b.wire("ct-gsu-l.b", "bus-gen.p0")
    b.wire("bus-gen.p1", "g1.t")
    b.add("brk-g2", "52-G2", lib.breaker(normally_open=True), x=160.0)
    b.add("g2", "Unit 2", lib.sync_unit(86.0, 0.85, 13.8, 70.0), x=160.0)
    b.wire("bus-gen.p2", "brk-g2.a")
    b.wire("brk-g2.b", "g2.t")
    b.add("r-gsu-h", "R-GSU-H", lib.relay("Overcurrent protection", [lib.current_input(1200.0)], [
        lib.element("r-gsu-h-51", "51", lib.overcurrent(5.0, "secondaryAmps"), "nonDirectional")]), x=320.0)
    b.add("r-gsu-l", "R-GSU-L", lib.relay("Overcurrent protection", [lib.current_input(10000.0)], [
        lib.element("r-gsu-l-51", "51", lib.overcurrent(5.5, "secondaryAmps"), "nonDirectional")]), x=320.0)
    b.sense("ct-gsu-h", "r-gsu-h", "i")
    b.sense("ct-gsu-l", "r-gsu-l", "i")
    raised = ["generating-unit-not-connected", "open-device-bounds-element"]
    eh = expect(status="incomplete", statusCode="model-error", locationClass="interconnection",
                applicationRule=6, cutDeviceIds=["ct-gsu-h"], unitsBehind=["g1"], diagnostics=raised,
                basis=BASIS.keys("r-gsu-h-51", (), False, CUT))
    el = expect(status="incomplete", statusCode="model-error", locationClass="generatorSide",
                applicationRule=8, cutDeviceIds=["ct-gsu-l"], zoneUnitIds=["g1"], unitsBehind=["g1"],
                diagnostics=raised,
                basis=BASIS.keys("r-gsu-l-51", (), False, CUT + ["application-by-ct-position"]))
    notes = (
        "Unit 1 and Unit 2, two like units, are drawn on one generator bus behind one GSU rated for both, and "
        "the breaker 52-G2 between the "
        "bus and Unit 2 is drawn open. On the study network a breaker drawn open conducts nothing "
        "(architecture 5.4, item 1), so Unit 2 reaches no grid symbol, with or without the UATs joined. The "
        "tool does not read this as Unit 2 out of service and does not evaluate the relays for Unit 1 alone: "
        "a unit is taken out of service by an operating configuration and by nothing else (architecture 4.1, "
        "item 5, and 7, item 1). generating-unit-not-connected, an Error of the derivation, is raised by the "
        "connectivity pass (architecture 5.4, item 2) and concerns every enabled element of the project; its "
        "related node is 52-G2. Both relays are Incomplete with the code model-error, and no option is "
        "calculated for either: the limits for Unit 1 alone would be lower than those for both units, and a "
        "pass against them would be a silent reduction of the generation behind the relays. Each relay has "
        "52-G2 on the boundary of what is behind it, one terminal on the generator bus and the other at Unit "
        "2, and carries the Warning open-device-bounds-element as well. What was found before the Error is "
        "kept for the reader: Unit 1 behind both relays, row 6 for the relay on the high-voltage side and row "
        "8 for the relay between the GSU and the bus, whose part behind holds Unit 1 alone. Where the result "
        "records the drawn state: both elements list switching-state-as-drawn, and the record marks that "
        "entry as selected by the user with the state brk-g2, the device drawn open. The list of operating "
        "configurations holds Unit 2 in service and out of service like every unit; the way forward is to "
        "draw the breaker closed and to de-select the states that do not occur."
    )
    case("m08-unit-behind-open-breaker",
         "A generating unit behind a breaker drawn open: generating-unit-not-connected on every element, in place of a silent reduction of the generation",
         "Simplification plan 6.2, mechanism m08; architecture 4.1 (item 5), 5.4 (items 1 to 3), 7 (item 1) and 18 (scope rule 1b)",
         notes, b, {"r-gsu-h-51": eh, "r-gsu-l-51": el},
         {"configurations": DEFAULT_CONFIGURATIONS,
          "assumption:switching-state-as-drawn": {"source": "userSelected", "state": "brk-g2"}})


# --------------------------------------------------------------------- m09
def m09():
    b = two_lines("Example plant: one unit, two export lines", {"capabilitySum": "arithmetic"},
                  installed_l2=1600.0, l2_pickup=(7.5, "secondaryAmps"))
    b.assumptions.append({
        "id": "ua-line-outage", "title": "Line outages",
        "statement": "Each line is rated for the whole output of Unit 1 with the other line out of service.",
        "appliesTo": [], "reference": "Interconnection study, section 4", "by": "A. Reviewer",
        "date": "2026-03-02"})
    b.notes.extend([
        {"entry": "choice:parallel-export-paths",
         "text": "Both lines are generator interconnection Facilities; the plant runs with either line out of service.",
         "writtenFor": "allConnectedGeneration", "by": "A. Reviewer", "date": "2026-03-02"},
        {"entry": "choice:capability-sum",
         "text": "The vector sum is the method of the standard's example.",
         "writtenFor": "vectorAtRatedPowerFactor", "by": "A. Reviewer", "date": "2026-01-15"},
        {"entry": "input:elected-mw",
         "text": "The elected Real Power is the summer capability of Unit 1.",
         "writtenFor": "g1=720.00 MW", "by": "A. Reviewer", "date": "2026-01-15"}])
    mho, o21 = line_21()
    cur, o51 = line_51((7.5, "secondaryAmps"), installed=1600.0)
    choice = ["parallel-export-paths"]
    common = dict(extendsTable1=True, split="bothSidesReachGrid", locationClass="interconnection",
                  applicationRule=6, application="interconnectionSync", unitsBehind=["g1"],
                  relevantUnits=["g1"], configurations=CONF1, simulationLocation="gsuHighSide")
    e21 = expect(cutDeviceIds=["ct-l1"], settings=mho.settings(), **verdict(o21), **common,
                 basis=BASIS.keys("r-l1-21", choice, True, CUT + CALCULATED + DISTANCE))
    e51 = expect(cutDeviceIds=["ct-l2"], settings=cur.settings(), **verdict(o51), **common,
                 diagnostics=["ct-ratio-mismatch"],
                 basis=BASIS.keys("r-l2-51", choice, True, CUT + CALCULATED + ["installed-ratios-used"],
                                  inputs=["installed-ratio-source"]))
    p = cur.settings()["pickup"]
    notes = (
        "The plant of fixture m01-two-export-lines-all-generation, used to show every kind of entry of the "
        "basis record and the three states of a note (architecture 22). A default: the choice "
        "parallel-export-paths is not entered, its default allConnectedGeneration is in effect and both "
        "elements list it; the record marks it as a default of the software. A selection: the choice "
        "capability-sum is entered as arithmetic. It acts on Option 5b alone and affects no element of this "
        "plant, so the record holds it as selected by the user and no element lists it (architecture 22, "
        "rule 8). The operating configurations and the register entries applied are defaults of the software. "
        "A selection made through an input: the CT of Line 2 is installed at 1600/5 while the relay is "
        "programmed for 2000/5. The verdict is formed on the installed ratio: the pickup of "
        f"{p['relaySecondary']} A at the relay stands for {p['actualPrimary']} A, not for the {p['programmedPrimary']} A that the relay "
        f"displays, and does not meet Option 15a = {o51['15a']['limit']} A ({o51['15a']['marginPercent']} %): NonCompliant, where "
        "the programmed ratio would have shown a pass. ct-ratio-mismatch is raised, the element lists the "
        "register entry installed-ratios-used and the input installed-ratio-source, and the record holds the "
        "stated source of the installed ratio. An assumption of the user: one entry of Project.assumptions "
        "without an element named, which holds for the whole study (key user:ua-line-outage); fixtures state "
        "the keys of parts 1 to 5 on an element, so the elements do not repeat it. Notes of the user on "
        "entries the software made: the note on choice:parallel-export-paths was written for "
        "allConnectedGeneration, the state in effect, and is current. The note on choice:capability-sum was "
        "written for vectorAtRatedPowerFactor and the choice now reads arithmetic: it is kept, returned as "
        "not current and never printed as current. The note on input:elected-mw names an entry that is gone, "
        "because the unit no longer has an elected Real Power: it is returned in orphanNotes. Each of the two "
        "raises basis-note-stale in the diagnostics of the evaluation; no note is dropped and none changes a "
        "number."
    )
    case("m09-basis-record",
         "The basis record: a default, a selection, a selection through an input, an assumption of the user, and notes that are current, stale and without their entry",
         "Simplification plan 6.2, mechanism m09; architecture 22 (rules 1 to 11), 22.2, 22.3, 22.4 (rules 2, 3 and 8 to 12) and 11.3",
         notes, b, {"r-l1-21": e21, "r-l2-51": e51},
         {"choice:capability-sum": {"source": "userSelected", "state": "arithmetic"},
          "choice:parallel-export-paths": {"source": "softwareDefault", "state": "allConnectedGeneration"},
          "configurations": DEFAULT_CONFIGURATIONS,
          "assumption:installed-ratios-used": {"source": "softwareDefault"},
          "input:installed-ratio-source": {"source": "userSelected", "state": "ct-l2=drawing"},
          "user:ua-line-outage": {"source": "userSelected", "state": "the whole study"}},
         diagnostics=["basis-note-stale"],
         extra={"notes": {"choice:parallel-export-paths": {"current": True},
                          "choice:capability-sum": {"current": False}},
                "orphanNotes": ["input:elected-mw"]})


# --------------------------------------------------------------------- m10
def m10(selected):
    study = {"reactiveWithSynchronous": selected} if selected else None
    b = Builder("Example plant: one unit with a capacitor bank on the generator bus", study)
    b.add("grid", "Transmission system", lib.grid(345.0))
    b.add("bus-hv", "345 kV bus", lib.bus(345.0))
    b.wire("grid.t", "bus-hv.p0")
    unit_and_gsu(b, with_lv_ct=25000.0)
    b.add("cap", "Capacitor bank", lib.reactive("capacitorBank", 20.0), x=160.0)
    b.wire("bus-gen.p2", "cap.t")
    b.add("r-gsu-l", "R-GSU-L", lib.relay("Overcurrent protection", [lib.current_input(25000.0)], [
        lib.element("r-gsu-l-51", "51", lib.overcurrent(8.2, "secondaryAmps"), "nonDirectional")]), x=320.0)
    b.sense("ct-gsu-l", "r-gsu-l", "i")
    added = selected == "addAt130Percent"
    devices = 20.0 if added else 0.0
    s_c = lib.sync_criterion([U1], MW1, 1.50, devices_mvar_at_130=devices)
    v_a = 0.95 * V_NOM * N_GSU
    # The flow of the calculated voltage holds no reactive device (rules 8.5).
    v_pu = lib.closed_form_voltage(700.0, 1.50 * lib.mw_nameplate(U1), 903.0, 12.14)
    v_b = v_pu * V_NOM * N_GSU
    cur = Current(8.2, "secondaryAmps", 25000.0, 5.0, 25000.0, 5.0)
    o = {"8a": option_result("8a", cur, [("g1", s_c, v_a, 0.95)]),
         "8b": option_result("8b", cur, [("g1", s_c, v_b, v_pu)]),
         "8c": unavailable("8c")}
    run = verdict(o)
    assumptions = CUT + CALCULATED + ["application-by-ct-position", "no-ltc-unless-entered",
                                      "calculated-voltage-per-unit-convention",
                                      "calculated-voltage-flow-of-the-zone", "closed-form-calculated-voltage"]
    if added:
        assumptions.append("reactive-devices-in-every-configuration")
    e = expect(locationClass="generatorSide", applicationRule=9, application="gsuSync",
               cutDeviceIds=["ct-gsu-l"], zoneUnitIds=["g1"], unitsBehind=["g1"], relevantUnits=["g1"],
               configurations=CONF1, settings=cur.settings(), **run,
               diagnostics=[] if added else ["reactive-device-not-in-synchronous-criterion"],
               basis=BASIS.keys("r-gsu-l-51", ["reactive-devices-with-synchronous"], True, assumptions,
                                inputs=["impedance-resistance"]))
    pickup = cur.settings()["pickup"]["actualPrimary"]
    head = (
        "The unit of the standard's examples with a 20 Mvar capacitor bank on its generator bus and a time "
        "overcurrent relay between that bus and the GSU. The part behind the CTs holds Unit 1 and the "
        "capacitor bank and the relay carries everything that enters the GSU: row 9 of architecture 6, "
        "application gsuSync, Options 8a to 8c. Table 1 names static reactive devices in the asynchronous "
        "rows only, so whether a device behind a relay with synchronous generation alone belongs in the "
        "criterion is a compliance choice, reactive-devices-with-synchronous (architecture 5.6 and 22.2). ")
    if added:
        notes = head + (
            "This project selects addAt130Percent: the rated Reactive Power of the device is added to the "
            "criterion at 130 %, as the asynchronous rows add it, in every operating configuration. "
            f"The criterion is 115 % of 700 MW and of 150 % of the nameplate MW as Mvar, plus 130 % of the 20 Mvar: {o['8a']['outcomes'][0]['load']['sMva']} MVA. "
            f"Option 8a at {o['8a']['outcomes'][0]['voltageKv']} kV gives {o['8a']['limit']:.0f} A, the value of architecture 22.2; "
            f"Option 8b at the calculated voltage of {o['8b']['outcomes'][0]['voltagePu']} per unit, {o['8b']['outcomes'][0]['voltageKv']} kV, "
            f"gives {o['8b']['limit']:.0f} A. The flow of the calculated voltage holds no reactive device (architecture 8.5), "
            f"so the voltage is that of the other fixture. The pickup of {pickup:.0f} A meets neither option "
            f"({o['8a']['marginPercent']} % and {o['8b']['marginPercent']} %): NonCompliant, with Option 8b as the smallest "
            "shortfall. Option 8c needs a simulation result and none is entered. Where the result records the "
            "choice: the element lists choice:reactive-devices-with-synchronous, which the record marks as "
            "selected by the user with the state addAt130Percent, and the register entry "
            "reactive-devices-in-every-configuration, because the criterion now includes the device. The same "
            "relay under the default of the choice is Compliant (fixture m10-reactive-devices-choice-exclude)."
        )
    else:
        notes = head + (
            "This project does not enter the choice, so its default exclude is in effect: the device is left "
            f"out of the criterion, which is 115 % of 700 MW and of 150 % of the nameplate MW as Mvar: {o['8a']['outcomes'][0]['load']['sMva']} MVA. "
            f"Option 8a at {o['8a']['outcomes'][0]['voltageKv']} kV gives {o['8a']['limit']:.0f} A, the value of architecture 22.2, "
            f"which the pickup of {pickup:.0f} A does not meet ({o['8a']['marginPercent']} %). Option 8b at the calculated "
            f"voltage of {o['8b']['outcomes'][0]['voltagePu']} per unit, {o['8b']['outcomes'][0]['voltageKv']} kV, gives {o['8b']['limit']:.0f} A, "
            f"which the pickup meets by {o['8b']['marginPercent']} %: Compliant, Option 8b governing. Option 8c needs a "
            "simulation result and none is entered. The default is not silent. Where the result records it: "
            "the element lists choice:reactive-devices-with-synchronous, which the record marks as a default of "
            "the software with the state exclude, and it carries the Info "
            "reactive-device-not-in-synchronous-criterion, which names the device left out. The register entry "
            "reactive-devices-in-every-configuration is not listed, because no criterion of this element "
            "includes the device. With the other option of the choice the same relay is NonCompliant (fixture "
            "m10-reactive-devices-choice-add-at-130-percent): the choice decides the verdict here, and the "
            "record shows which option the verdict rests on."
        )
    id_ = "m10-reactive-devices-choice-" + ("add-at-130-percent" if added else "exclude")
    title = ("A capacitor bank behind a relay with synchronous generation alone, the choice set to addAt130Percent: the device is added to the criterion and the relay is NonCompliant"
             if added else
             "A capacitor bank behind a relay with synchronous generation alone, under the default of the choice (exclude): the device is left out, the relay is Compliant, and the result says so")
    case(id_, title,
         "Simplification plan 6.2, mechanism m10 (one file for each option of the choice); architecture 5.6, 8.5, 9.4 and 22.2 (reactive-devices-with-synchronous)",
         notes, b, {"r-gsu-l-51": e},
         {"choice:reactive-devices-with-synchronous":
              {"source": "userSelected" if selected else "softwareDefault", "state": selected or "exclude"},
          "configurations": DEFAULT_CONFIGURATIONS,
          "input:impedance-resistance": {"source": "userSelected"}})


# --------------------------------------------------------------------- m11
def m11():
    b = Builder("Example plant: 2x1 combined cycle, the steam turbine at a lower Real Power in 1x1 operation")
    reference = "Capability reported to the Transmission Planner, 1x1 operation"
    b.operating = {
        "dependences": [{"unit": "stg", "runsOnlyWith": ["ctg1", "ctg2"]}],
        "changes": [
            {"inService": ["ctg1", "stg"], "outOfService": ["ctg2"], "evaluated": True, "reason": "",
             "realPower": [{"unit": "stg", "mw": 95.0, "reference": reference}]},
            {"inService": ["ctg2", "stg"], "outOfService": ["ctg1"], "evaluated": True, "reason": "",
             "realPower": [{"unit": "stg", "mw": 95.0, "reference": reference}]}]}
    b.add("grid", "Transmission system", lib.grid(230.0))
    b.add("line1", "Tie line", lib.line(230.0, "4 mi"))
    b.add("ct-tie", "CT-TIE", lib.ct(2000.0))
    b.add("bus-hv", "230 kV bus", lib.bus(230.0))
    b.add("gsua", "GSU-A", lib.gsu(420.0, 230.0, 18.0, 230.0, 12.0))
    b.add("bus-a", "Generator bus A", lib.bus(18.0))
    ctg = dict(mva=200.0, pf=0.85, kv=18.0, mw=165.0)
    b.add("ctg1", "CTG1", lib.sync_unit(**ctg))
    b.add("ctg2", "CTG2", lib.sync_unit(**ctg), x=80.0)
    b.add("ct-gsub-h", "CT-GSUB-H", lib.ct(800.0), x=240.0)
    b.add("gsub", "GSU-B", lib.gsu(240.0, 230.0, 18.0, 230.0, 11.0), x=240.0)
    b.add("bus-b", "Generator bus B", lib.bus(18.0), x=240.0)
    b.add("stg", "STG", lib.sync_unit(230.0, 0.85, 18.0, 190.0), x=240.0)
    b.add("vt-hv", "VT-HV", lib.vt(230000.0, 115.0), x=-120.0)
    b.wire("grid.t", "line1.a")
    b.wire("line1.b", "ct-tie.a")
    b.wire("ct-tie.b", "bus-hv.p0")
    b.wire("bus-hv.p1", "gsua.hv")
    b.wire("gsua.lv", "bus-a.p0")
    b.wire("bus-a.p1", "ctg1.t")
    b.wire("bus-a.p2", "ctg2.t")
    b.wire("bus-hv.p2", "ct-gsub-h.a")
    b.wire("ct-gsub-h.b", "gsub.hv")
    b.wire("gsub.lv", "bus-b.p0")
    b.wire("bus-b.p1", "stg.t")
    b.wire("vt-hv.p", "bus-hv.p3")
    b.add("r-tie", "R-TIE", lib.relay("Line protection", [lib.current_input(2000.0)], [
        lib.element("r-tie-51", "51", lib.overcurrent(3200.0, "primaryAmps"), "nonDirectional")]), x=400.0)
    b.add("r-gsub-h", "R-GSUB-H", lib.relay("Transformer protection",
                                            [lib.current_input(800.0), lib.voltage_input(2000.0, 115.0)], [
        lib.element("r-gsub-h-21", "21", lib.distance(9.0, "secondaryOhms", 85.0), "towardTransmission", voltage="v"),
        lib.element("r-gsub-h-51", "51", lib.overcurrent(8.0, "secondaryAmps"), "nonDirectional")]), x=400.0)
    b.sense("ct-tie", "r-tie", "i")
    b.sense("ct-gsub-h", "r-gsub-h", "i")
    b.sense("vt-hv", "r-gsub-h", "v")
    # Two simulation results on the 51 of GSU-B, at the place of the relay.
    # The one for the 1x1 started from the Real Power entered for that
    # configuration, 95 MW (rules 8.7; owner, 2026-12-24).
    before = "0.85 per unit at the remote end of the tie line before field-forcing; values during field-forcing"
    sims = {"ctg1+stg": (118.0, 229.4, 95.0, "STG at 95 MW in 1x1 operation with CTG1, " + before),
            "ctg1+ctg2+stg": (142.0, 226.8, 190.0, "STG at 190 MW in 2x1 operation, " + before)}
    b.nodes[-1]["component"]["elements"][1]["simulations"] = [
        lib.simulation(mvar, kv, "gsuHighSide", mw, text, conf)
        for conf, (mvar, kv, mw, text) in sims.items()]
    # A second relay at the same CT. Its 51 holds the result of the 1x1
    # for the 1x1 and, a second time, for the 2x1: started from 95 MW, it
    # is not usable for a configuration with 190 MW behind the element.
    misused = [lib.simulation(*sims["ctg1+stg"][:2], "gsuHighSide", *sims["ctg1+stg"][2:], conf)
               for conf in ("ctg1+stg", "ctg1+ctg2+stg")]
    b.add("r-gsub-hb", "R-GSUB-HB", lib.relay("Transformer backup protection", [lib.current_input(800.0)], [
        dict(lib.element("r-gsub-hb-51", "51", lib.overcurrent(8.0, "secondaryAmps"), "nonDirectional"),
             simulations=misused)]), x=560.0)
    b.sense("ct-gsub-h", "r-gsub-hb", "i")
    project = b.project()
    plant = Plant(project)
    units = {}
    for n in project["nodes"]:
        if n["component"]["type"] == "syncGenerator":
            units[n["id"]] = dict(n["component"], _id=n["id"])
    v = 0.85 * 230.0

    def outcomes(behind):
        rows = []
        configurations = plant.configurations(behind, behind)
        for c in configurations:
            in_service = [units[u] for u in c["inService"] if u in behind]
            rows.append((c["id"], lib.sync_criterion(in_service, c["mw"], 1.20), v, 0.85))
        return configurations, rows

    all_units = ["ctg1", "ctg2", "stg"]
    conf_tie, rows_tie = outcomes(all_units)
    conf_stg, rows_stg = outcomes(["stg"])
    assert [c["id"] for c in conf_tie] == ["ctg1+ctg2+stg", "ctg1+ctg2", "ctg1+stg", "ctg2+stg", "ctg1", "ctg2"]
    assert [c["id"] for c in conf_stg] == ["ctg1+stg", "ctg1+ctg2+stg"], conf_stg
    assert conf_stg[0]["alsoStandsFor"] == [{"id": "ctg2+stg", "name": "1x1 with CTG2"}]
    cur_tie = Current(3200.0, "primaryAmps", 2000.0, 5.0, 2000.0, 5.0)
    o_tie = {"15a": option_result("15a", cur_tie, rows_tie), "15b": unavailable("15b")}
    mho = Mho(9.0, "secondaryOhms", 85.0, 160.0, 2000.0, 160.0, 2000.0)
    o_21 = {"14a": option_result("14a", mho, rows_stg), "14b": unavailable("14b")}
    cur_stg = Current(8.0, "secondaryAmps", 800.0, 5.0, 800.0, 5.0)
    rows_sim = []
    for c in conf_stg:
        mvar, kv, mw, _text = sims[c["id"]]
        # Usable: the simulation started at or above the sum of MW_c.
        assert mw >= sum(c["mw"].values()) and c["mw"] == {"stg": mw}
        rows_sim.append((c["id"], lib.sync_criterion([units["stg"]], c["mw"], None, simulated_mvar=mvar),
                         kv, None))
    o_51 = {"15a": option_result("15a", cur_stg, rows_stg),
            "15b": option_result("15b", cur_stg, rows_sim)}
    # Not usable: the result entered for the 2x1 started below the sum of
    # MW_c of that configuration. One entry that is not usable makes the
    # option invalidInputs (rules 8.7).
    started = {s["configurationId"]: s["initialMw"] for s in misused}
    needed = {c["id"]: sum(c["mw"].values()) for c in conf_stg}
    assert started["ctg1+stg"] >= needed["ctg1+stg"] and started["ctg1+ctg2+stg"] < needed["ctg1+ctg2+stg"]
    o_51b = {"15a": option_result("15a", cur_stg, rows_stg), "15b": unavailable("15b", "invalidInputs")}
    common = dict(locationClass="interconnection", applicationRule=6, application="interconnectionSync",
                  simulationLocation="gsuHighSide")
    e_tie = expect(cutDeviceIds=["ct-tie"], unitsBehind=all_units, relevantUnits=all_units,
                   configurations=Plant.stated(conf_tie), settings=cur_tie.settings(), **verdict(o_tie),
                   **common, basis=BASIS.keys("r-tie-51", (), True, CUT + CALCULATED))
    e_21 = expect(cutDeviceIds=["ct-gsub-h"], unitsBehind=["stg"], relevantUnits=["stg"],
                  configurations=Plant.stated(conf_stg), settings=mho.settings(), **verdict(o_21),
                  **common, basis=BASIS.keys("r-gsub-h-21", (), True, CUT + CALCULATED + DISTANCE))
    e_51 = expect(cutDeviceIds=["ct-gsub-h"], unitsBehind=["stg"], relevantUnits=["stg"],
                  configurations=Plant.stated(conf_stg), settings=cur_stg.settings(), **verdict(o_51),
                  **common, basis=BASIS.keys("r-gsub-h-51", (), True, CUT + CALCULATED + [
                      "simulation-at-real-power-basis", "simulation-place-of-the-relay"]))
    e_51b = expect(cutDeviceIds=["ct-gsub-h"], unitsBehind=["stg"], relevantUnits=["stg"],
                   configurations=Plant.stated(conf_stg), settings=cur_stg.settings(), **verdict(o_51b),
                   **common, diagnostics=["simulation-not-usable"],
                   basis=BASIS.keys("r-gsub-hb-51", (), True, CUT + CALCULATED))
    assert e_51b["governingOption"] == "15a"
    t = {r["configurationId"]: r for r in o_tie["15a"]["outcomes"]}
    b15 = {r["configurationId"]: r for r in o_51["15b"]["outcomes"]}
    s = {r["configurationId"]: r for r in o_51["15a"]["outcomes"]}
    z = {r["configurationId"]: r for r in o_21["14a"]["outcomes"]}
    assert o_tie["15a"]["governingConfigurationId"] == "ctg1+ctg2+stg"
    assert o_51["15a"]["governingConfigurationId"] == "ctg1+ctg2+stg"
    assert o_21["14a"]["governingConfigurationId"] == "ctg1+ctg2+stg"
    notes = (
        "A 2x1 combined cycle: CTG1 and CTG2 on GSU-A, the steam turbine STG on GSU-B, one tie line. One "
        "dependence is entered, the STG runs only with CTG1 or CTG2, and the tool generates the six states "
        "of architecture 7. In the two 1x1 states the user entered a lower Real Power for the STG, 95 MW in "
        "place of its Real Power basis of 190 MW, each entry with its reference: the steam turbine cannot "
        "reach its reported capability on the steam of one combustion turbine (architecture 7, item 6). The "
        "entered value takes the place of the Real Power basis in the Real Power of the criterion for the "
        "configurations formed with those states and nowhere else; the Reactive Power of the criterion stays "
        "that of the nameplate. The relay on the high-voltage side of GSU-B has the STG alone behind it. Its "
        "configurations are two: '1x1 with CTG1' at 95 MW, which also stands for '1x1 with CTG2', and '2x1' at "
        "the full basis; without the entries the three states would be one configuration. Option 15a at "
        f"{s['ctg1+stg']['voltageKv']} kV gives {s['ctg1+stg']['limit']} A in the 1x1 ({s['ctg1+stg']['load']['pMw']} MW of the "
        f"criterion) and {s['ctg1+ctg2+stg']['limit']} A in the 2x1 ({s['ctg1+ctg2+stg']['load']['pMw']} MW). The most restrictive "
        "configuration governs: the 2x1, at the full basis, and its limit is the limit of the option. For "
        f"the 21 the lower Real Power also turns the load ray, from {z['ctg1+ctg2+stg']['load']['angleDeg']} to "
        f"{z['ctg1+stg']['load']['angleDeg']} degrees; Option 14a gives {z['ctg1+stg']['limit']} ohm primary in the 1x1 and "
        f"{z['ctg1+ctg2+stg']['limit']} ohm in the 2x1, which governs with {o_21['14a']['marginPercent']} %. The tie line relay has "
        "the three units behind it and all six configurations, the two 1x1 configurations with the STG at 95 "
        f"MW: {t['ctg1+stg']['limit']} A there against {t['ctg1+ctg2+stg']['limit']} A in the 2x1, which governs. The lower "
        "value therefore lowers no limit that decides: every relay is still held against all units behind it "
        "at their full basis, and the Warning aggregate-configuration-not-evaluated (architecture 7, item 14) "
        "is raised on no element. It would be raised on the tie line relay if the lower value were entered "
        "for the 2x1 itself. The 51 on the high-voltage side of GSU-B also holds two simulation results at "
        "the high-voltage side of the GSU, one for each of its configurations. The result for the 1x1 "
        "started from the 95 MW entered for that configuration, not from the reported capability of the "
        "unit: it may be used for that configuration (architecture 8.7), because the Real Power it started "
        "from is not below the Real Power of the criterion there. Option 15b is calculated in both: "
        f"{b15['ctg1+stg']['limit']} A at {b15['ctg1+stg']['voltageKv']} kV in the 1x1 and "
        f"{b15['ctg1+ctg2+stg']['limit']} A at {b15['ctg1+ctg2+stg']['voltageKv']} kV in the 2x1, which governs. The same "
        "result entered for the 2x1 is not usable there: the 51 of the relay R-GSUB-HB at the same CT holds it "
        f"for both configurations, {started['ctg1+ctg2+stg']} MW against the {needed['ctg1+ctg2+stg']} MW of the 2x1. One entry "
        "that is not usable makes the option invalidInputs: Option 15b of that element is not calculated "
        "in any configuration, simulation-not-usable (Warning) says why, and Option 15a decides it, "
        f"with {o_51b['15a']['marginPercent']} %. Where the result records the entries: the list of configurations shows the "
        "entered Real Power with its reference in both 1x1 states, and the entry configurations of the basis "
        "record is marked as selected by the user, with the dependence and both entries in its state."
    )
    case("m11-lower-real-power-in-the-1x1-states",
         "A 2x1 combined cycle with a lower Real Power entered for the steam turbine in the 1x1 states: used in the configurations that hold those states, the 2x1 at the full basis governs",
         "Owner's additions of 2026-12-20 (Real Power of a unit in a configuration) and answers of 2026-12-24 (a simulation started from that Real Power); architecture 7 (items 6, 8, 10, 14 to 16 and the worked example) and 8.7",
         notes, b, {"r-tie-51": e_tie, "r-gsub-h-21": e_21, "r-gsub-h-51": e_51, "r-gsub-hb-51": e_51b},
         {"configurations": {"source": "userSelected",
                             "state": "dep:stg=ctg1+ctg2; mw:ctg1+stg:stg=95.00 MW; mw:ctg2+stg:stg=95.00 MW"}})


# --------------------------------------------------------------------- m13
def m13():
    load = {"criterionMw": 805.0, "criterionMvar": 690.0}
    v_entered = 310.5
    o_load = lib.override(
        "calculation",
        "The Reactive Power of the criterion is read from the capability curve of the unit at 700 MW, "
        "600 Mvar, in place of 120 % of the nameplate MW value",
        "Capability curve C-2, revision 1", option="15a", load=load, **BY)
    o_volt = lib.override(
        "calculation",
        "The voltage at the relay is taken as 0.90 per unit of 345 kV from a system study in place of the "
        "0.85 per unit of the row",
        "System study S-4, revision 0", option="14a", voltageKv=v_entered, **BY)
    b = high_side_plant("Example plant: one unit, relays on the high-voltage side of the GSU", [
        lib.element("r-gsu-h-21", "21", lib.distance(10.8, "secondaryOhms", 85.0), "towardTransmission",
                    voltage="v", override=o_volt),
        lib.element("r-gsu-h-51", "51", lib.overcurrent(2400.0, "primaryAmps"), "nonDirectional",
                    override=o_load)])
    # The 51: the criterion entered, the voltage of the tool.
    cur = Current(2400.0, "primaryAmps", 2000.0, 5.0, 2000.0, 5.0)
    tool51 = verdict({"15a": option_result("15a", cur, [("g1", S_14A, V_14A, 0.85)]),
                      "15b": unavailable("15b")})
    s_entered = complex(load["criterionMw"], load["criterionMvar"])
    o51 = {"15a": option_result("15a", cur, None, entered_once=(s_entered, V_14A))}
    o51["15a"]["enteredCriterion"] = True
    run51 = verdict(o51, elected="15a")
    assert tool51["status"] == "nonCompliant" and run51["status"] == "compliant"
    ratio51 = abs(s_entered) / abs(S_14A)
    assert ratio51 < 1.0
    derived = dict(locationClass="interconnection", applicationRule=6, application="interconnectionSync",
                   cutDeviceIds=["ct-gsu-h"], unitsBehind=["g1"])
    e51 = expect(statusText="Compliant (override)", byOverride=True, settings=cur.settings(), **run51,
                 **derived,
                 overrideResult={"kind": "calculation", "selfContained": False, "fields": ["option", "load"],
                                 "compared": {"load": {"entered": lib.r_power(abs(s_entered)),
                                                       "determined": lib.r_power(abs(S_14A)),
                                                       "ratio": lib.rnd(ratio51, 4)}},
                                 "withoutOverride": without(tool51, "interconnectionSync")},
                 diagnostics=["override-less-restrictive"],
                 diagnosticsAt={"override-less-restrictive": ["elementOverride.load"]},
                 basis=BASIS.keys("r-gsu-h-51", (), False,
                                  CUT + ["nominal-voltage-is-system-nominal", "limit-from-criterion-and-voltage",
                                         "strict-comparison", "time-delay-not-credited",
                                         "verdict-by-any-met-option", "setting-compared-as-set"],
                                  override=True))
    # The 21: the voltage entered, the criterion of the tool.
    mho = Mho(10.8, "secondaryOhms", 85.0, 400.0, 3000.0, 400.0, 3000.0)
    tool21 = verdict({"14a": option_result("14a", mho, [("g1", S_14A, V_14A, 0.85)]),
                      "14b": unavailable("14b")})
    o21 = {"14a": option_result("14a", mho, [("g1", S_14A, v_entered, None)])}
    run21 = verdict(o21, elected="14a")
    assert tool21["status"] == "nonCompliant" and run21["status"] == "compliant"
    ratio21 = v_entered / V_14A
    assert ratio21 > 1.0
    e21 = expect(statusText="Compliant (override)", byOverride=True, settings=mho.settings(), **run21,
                 **derived, relevantUnits=["g1"], configurations=CONF1,
                 overrideResult={"kind": "calculation", "selfContained": False,
                                 "fields": ["option", "voltageKv"],
                                 "compared": {"voltageKv": {"entered": lib.r_kv(v_entered),
                                                            "determined": lib.r_kv(V_14A),
                                                            "ratio": lib.rnd(ratio21, 4)}},
                                 "withoutOverride": without(tool21, "interconnectionSync")},
                 diagnostics=["override-less-restrictive"],
                 diagnosticsAt={"override-less-restrictive": ["elementOverride.voltageKv"]},
                 basis=BASIS.keys("r-gsu-h-21", (), True,
                                  CUT + [a for a in CALCULATED if a != "nominal-voltage-is-system-nominal"]
                                  + DISTANCE, override=True))
    w51 = e51["overrideResult"]["withoutOverride"]
    w21 = e21["overrideResult"]["withoutOverride"]
    c51 = e51["overrideResult"]["compared"]["load"]
    c21 = e21["overrideResult"]["compared"]["voltageKv"]
    notes = (
        "Two relays on the high-voltage side of the GSU of the unit of the standard's examples, each with an "
        "override of kind calculation that replaces one quantity of the limit by a value that relaxes it. The "
        "tool evaluates both elements without the override and has its own value for each quantity, so the "
        "self-check of architecture 16.4, rule 10, is made. r-gsu-h-51: without the override the pickup of "
        f"{cur.settings()['pickup']['actualPrimary']} A does not meet Option 15a ({w51['marginPercent']} %) and the element is "
        f"NonCompliant. The override names Option 15a and enters the criterion {load['criterionMw']} MW and "
        f"{load['criterionMvar']} Mvar, with reason, reference, author and date. The entered criterion of "
        f"{c51['entered']} MVA is smaller than the {c51['determined']} MVA of the tool, ratio {c51['ratio']}: "
        "override-less-restrictive, a Warning, is raised at elementOverride.load. The option is evaluated once "
        f"from the entered criterion at the voltage of the tool, {o51['15a']['voltageKv']} kV, which does not depend on the "
        f"units in service (architecture 7, item 17): the limit is {o51['15a']['limit']} A and the pickup meets it by "
        f"{o51['15a']['marginPercent']} %. r-gsu-h-21: without the override the reach does not meet Option 14a "
        f"({w21['marginPercent']} %). The override names Option 14a and enters the voltage {c21['entered']} kV, which is "
        f"higher than the {c21['determined']} kV of the tool, ratio {c21['ratio']}: override-less-restrictive is raised at "
        "elementOverride.voltageKv. The criterion stays that of the tool, formed from Unit 1 in service, and the "
        f"reach meets the limit of {o21['14a']['limit']} ohm primary along the load ray by {o21['14a']['marginPercent']} %. "
        "Neither override is self-contained. The Warning decides no status: both elements read 'Compliant "
        "(override)' and are counted in compliantByOverride, not in compliant. What makes the relaxation "
        "visible is in the result: the Warning at the field concerned, overrideResult with the entered value, "
        "the value of the tool and their ratio, the outcome without the override (NonCompliant, with its "
        "margin), the key override:<element> in the basis record, and the notice on an override beside the "
        "status."
    )
    case("m13-override-less-restrictive",
         "A calculation override that enters a smaller criterion or a higher voltage than the tool finds: 'Compliant (override)' with the Warning override-less-restrictive, the two values and the outcome without the override",
         "Architecture 16.4 (rule 10, the self-check, and the result, rule 1); architecture 7, item 17; simplification plan, section 4, row 'Calculation override'",
         notes, b, {"r-gsu-h-21": e21, "r-gsu-h-51": e51},
         {"configurations": DEFAULT_CONFIGURATIONS,
          "override:r-gsu-h-21": {"source": "userSelected"}, "override:r-gsu-h-51": {"source": "userSelected"}})


# --------------------------------------------------------------------- m15
def m15():
    """An asynchronous plant with a synchronous condenser: its auxiliary
    transformer entered as a UAT, the station service transformer as a
    transformer that supplies load only (rules 4.2; owner, 2026-12-24)."""
    b = Builder("Example plant: wind plant with a synchronous condenser")
    b.add("grid", "Transmission system", lib.grid(230.0))
    b.add("line1", "Line 1", lib.line(230.0, "21 mi"))
    b.add("bus-hv", "230 kV bus", lib.bus(230.0))
    b.add("mt", "Main transformer", lib.gsu(135.0, 230.0, 34.5, 230.0, 9.5, base_mva=80.0))
    b.add("bus-coll", "34.5 kV collector bus", lib.bus(34.5))
    b.add("feeder", "Collector feeders", lib.line(34.5, "equivalent"))
    b.add("tc", "Turbine transformers", lib.collector(132.0, 34.5, 0.69))
    b.add("wtg", "Wind turbines", lib.resource("windType4", 3.0, 40, 0.95, 0.69))
    b.add("sc", "Synchronous condenser", lib.reactive("synchronousCondenser", 30.0), x=-160.0)
    aux_mva, sst_mva, kv = 2.5, 1.5, 34.5
    b.add("ct-aux", "CT-AUX", lib.ct(100.0), x=160.0)
    # A complete measurement and no unit named (rules 9.4): the current at
    # the high-voltage terminals with the plant at its full output.
    measured_a, plant_mw = 25.0, 114.0
    measurement = {"currentA": measured_a, "busKv": kv, "generatorMw": plant_mw,
                   "reference": "Historian tag AUX-SC.IA", "date": "2025-07-21"}
    b.add("aux-sc", "Condenser auxiliary transformer",
          dict(lib.auxiliary("uat", aux_mva, kv, 0.48), uatMeasurement=measurement), x=160.0)
    b.add("bus-aux", "480 V condenser auxiliary bus", lib.bus(0.48), x=160.0)
    b.add("aux", "Condenser auxiliaries", lib.load(1.5), x=160.0)
    b.add("ct-sst", "CT-SST", lib.ct(50.0), x=320.0)
    b.add("sst", "Station service transformer", lib.auxiliary("other", sst_mva, kv, 0.48), x=320.0)
    b.add("bus-ss", "480 V station service bus", lib.bus(0.48), x=320.0)
    b.add("ss", "Station service", lib.load(1.0), x=320.0)
    b.wire("grid.t", "line1.a")
    b.wire("line1.b", "bus-hv.p0")
    b.wire("bus-hv.p1", "mt.hv")
    b.wire("mt.lv", "bus-coll.p0")
    b.wire("bus-coll.p1", "feeder.a")
    b.wire("feeder.b", "tc.hv")
    b.wire("tc.lv", "wtg.t")
    b.wire("bus-coll.p2", "sc.t")
    b.wire("bus-coll.p3", "ct-aux.a")
    b.wire("ct-aux.b", "aux-sc.hv")
    b.wire("aux-sc.lv", "bus-aux.p0")
    b.wire("bus-aux.p1", "aux.t")
    b.wire("bus-coll.p4", "ct-sst.a")
    b.wire("ct-sst.b", "sst.hv")
    b.wire("sst.lv", "bus-ss.p0")
    b.wire("bus-ss.p1", "ss.t")
    met, not_met = (3.5, "secondaryAmps"), (3.0, "secondaryAmps")
    b.add("r-aux-a", "R-AUX-A", lib.relay("Overcurrent protection", [lib.current_input(100.0)], [
        lib.element("r-aux-a-51", "51", lib.overcurrent(*met), "nonDirectional")]), x=480.0)
    b.add("r-aux-b", "R-AUX-B", lib.relay("Overcurrent protection", [lib.current_input(100.0)], [
        lib.element("r-aux-b-51", "51", lib.overcurrent(*not_met), "nonDirectional")]), x=480.0)
    b.add("r-sst", "R-SST", lib.relay("Overcurrent protection", [lib.current_input(50.0)], [
        lib.element("r-sst-51", "51", lib.overcurrent(4.5, "secondaryAmps"), "nonDirectional")]), x=480.0)
    b.sense("ct-aux", "r-aux-a", "i")
    b.sense("ct-aux", "r-aux-b", "i")
    b.sense("ct-sst", "r-sst", "i")
    # Option 13a: 150 % of the rated current of the transformer at the rated
    # voltage of its high-voltage winding (rules 9.4), evaluated once.
    s_13a = complex(1.5 * aux_mva, 0.0)
    at_uat = CUT + ["uat-is-a-load", "loads-not-subtracted", "strict-comparison",
                    "time-delay-not-credited", "verdict-by-any-met-option", "setting-compared-as-set"]
    derived = dict(locationClass="uat", applicationRule=4, application="uat", cutDeviceIds=["ct-aux"],
                   unitsBehind=[], uats=["aux-sc"], measurement="incomplete",
                   missing=[{"at": "aux-sc", "path": "component.associatedUnits"}])
    elements, shown = {}, {}
    for element_id, pickup in (("r-aux-a-51", met), ("r-aux-b-51", not_met)):
        cur = Current(pickup[0], pickup[1], 100.0, 5.0, 100.0, 5.0)
        o = {"13a": option_result("13a", cur, None, entered_once=(s_13a, kv)), "13b": unavailable("13b")}
        shown[element_id] = (cur.settings()["pickup"], o["13a"])
        elements[element_id] = expect(settings=cur.settings(), **verdict(o), **derived,
                                      basis=BASIS.keys(element_id, (), False, at_uat, inputs=ROLE_UAT))
    assert elements["r-aux-a-51"]["status"] == "compliant"
    assert elements["r-aux-b-51"]["status"] == "nonCompliant"
    # The case tells the rule from a calculation of Option 13b without a
    # named unit: 150 % of the measured current is below both pickups, so
    # that calculation would make R-AUX-B Compliant.
    would_be_13b = 1.5 * measured_a
    assert all(shown[e][0]["actualPrimary"] > would_be_13b for e in shown)
    elements["r-sst-51"] = expect(
        status="notApplicable", statusCode="no-generating-unit-behind", locationClass="noGeneration",
        applicationRule=5, cutDeviceIds=["ct-sst"], unitsBehind=[],
        basis=BASIS.keys("r-sst-51", (), False, CUT + ["uat-is-a-load", "outside-table-1-by-location"],
                         inputs=("transformer-role-other",)))
    (set_a, o_a), (set_b, o_b) = shown["r-aux-a-51"], shown["r-aux-b-51"]
    notes = (
        "A wind plant with a synchronous condenser on its collector bus. The standard applies to unit "
        "auxiliary transformers that supply the auxiliary power needed to keep generating units online, and "
        "says that their loss removes the generator from service (Applicability 4.2.3 and its footnote); it "
        "does not mention synchronous condensers. The role of a transformer is entered by the user by that "
        "test (architecture 4.2). Here the loss of the condenser auxiliary transformer trips the condenser "
        "and the trip is transferred to the plant, so the user entered it with the role uat. The station "
        "service transformer supplies load that does not follow the output of the plant, and its loss takes "
        "no generating unit out of service: role other. Both selections are on record: the two relays at "
        "the condenser auxiliary transformer list input:transformer-role-uat, the relay at the station "
        "service transformer lists input:transformer-role-other. The relays R-AUX-A and R-AUX-B have no "
        "generating unit behind their CTs and the high-voltage terminal of a UAT in the part behind: row 4 "
        "of architecture 6, application uat, Options 13a and 13b. Option 13a is 150 % of the rated current "
        f"of the {aux_mva} MVA transformer at {o_a['voltageKv']} kV: {o_a['limit']} A primary, {o_a['limitSecondary']} A at the "
        f"relay. The 51 of R-AUX-A, set at {set_a['relaySecondary']} A ({set_a['actualPrimary']} A primary), meets it by "
        f"{o_a['marginPercent']} % and is Compliant. The 51 of R-AUX-B, set at {set_b['relaySecondary']} A "
        f"({set_b['actualPrimary']} A primary), does not ({o_b['marginPercent']} %) and is NonCompliant; the smallest "
        f"setting that meets the option is {o_b['limitInSettingUnit']} A. A measurement is entered for the "
        f"transformer: {measured_a} A at its high-voltage terminals with the plant at {plant_mw} MW. Option 13b uses "
        "the measured current only when the generating units named for the transformer ran at their Real "
        "Power basis when it was measured. No generating unit is named: a synchronous condenser is a "
        "reactive device and no generating unit (architecture 4.1, item 6), and the tool introduces no "
        "other kind of association. The measurement is therefore incomplete, Option 13b is missingInputs "
        "with the missing input component.associatedUnits of the transformer, and Option 13a decides "
        "(architecture 9.4). The tool does not calculate Option 13b from the measurement alone: 150 % of "
        "the measured current is below both pickups, so that calculation would make R-AUX-B Compliant. The "
        "relay R-SST has no generating unit and no "
        "high-voltage terminal of a UAT behind its CTs: row 5, NotApplicable with the code "
        "no-generating-unit-behind, nothing is calculated, and the register entry "
        "outside-table-1-by-location is listed. No relay is drawn at the main transformer or on the line; "
        "the condenser would enter their criteria as a reactive device at its rated Reactive Power."
    )
    case("m15-auxiliary-transformer-of-a-synchronous-condenser",
         "An asynchronous plant with a synchronous condenser: its auxiliary transformer entered as a UAT is held against Option 13a, the station service transformer of role other is not applicable, and both roles are on record",
         "Owner's answers of 2026-12-24 (which auxiliary transformer is a UAT); PRC-025-2, Applicability 4.2.3 and its footnote, Table 1, Options 13a and 13b; architecture 1.3, 4.2, 6 (rows 4 and 5), 9.4 and 22.3",
         notes, b, elements,
         {"configurations": DEFAULT_CONFIGURATIONS,
          "input:transformer-role-uat": {"source": "userSelected", "state": "aux-sc=uat"},
          "input:transformer-role-other": {"source": "userSelected", "state": "sst=other"}})


# --------------------------------------------------------------------- m17
def m17():
    """A load beyond the largest load the GSU can carry: the voltage
    equation has no solution and the "b" option is not available (rules
    8.5; point 86 of section 23)."""
    b = Builder("Example plant: one unit behind a GSU of very high impedance")
    unit = dict(mva=100.0, pf=0.9, kv=13.8, mw=85.0)
    # The impedance stays inside its usual range (rules 19.3, item 8): the
    # base is what is wrong.
    z_percent, base_mva, nominal = 20.0, 10.0, 138.0
    b.add("grid", "Transmission system", lib.grid(nominal))
    b.add("bus-hv", "138 kV bus", lib.bus(nominal))
    b.add("gsu", "GSU", lib.gsu(100.0, nominal, 13.8, nominal, z_percent, base_mva=base_mva))
    b.add("bus-gen", "13.8 kV generator bus", lib.bus(13.8))
    b.add("ct-g1", "CT-G1", lib.ct(5000.0))
    b.add("g1", "Unit 1", lib.sync_unit(**unit))
    b.wire("grid.t", "bus-hv.p0")
    b.wire("bus-hv.p1", "gsu.hv")
    b.wire("gsu.lv", "bus-gen.p0")
    b.wire("bus-gen.p1", "ct-g1.a")
    b.wire("ct-g1.b", "g1.t")
    b.add("r-g1", "R-G1", lib.relay("Generator protection", [lib.current_input(5000.0)], [
        lib.element("r-g1-51", "51", lib.overcurrent(8.5, "secondaryAmps"), "nonDirectional")]), x=320.0)
    b.sense("ct-g1", "r-g1", "i")
    u = {"_id": "g1", "nameplateMva": unit["mva"], "ratedPf": unit["pf"], "grossMwReported": unit["mw"],
         "electedMw": None}
    mw = {"g1": unit["mw"]}
    s_c = lib.sync_criterion([u], mw, 1.50)
    v_a = 0.95 * nominal * 13.8 / nominal
    cur = Current(8.5, "secondaryAmps", 5000.0, 5.0, 5000.0, 5.0)
    # The calculated voltage: the flow of the unit without margin (rules
    # 8.5). No solution: the value under the root is negative.
    p, q = unit["mw"], 1.50 * lib.mw_nameplate(u)
    try:
        lib.closed_form_voltage(p, q, base_mva, z_percent)
        raise AssertionError("the voltage equation has a solution")
    except ValueError:
        pass
    a = complex(p, q) / base_mva * complex(0.0, z_percent / 100.0).conjugate()
    under_root = (2.0 * a.real + 0.85 ** 2) ** 2 - 4.0 * abs(a) ** 2
    assert under_root < 0.0
    o = {"2a": option_result("2a", cur, [("g1", s_c, v_a, 0.95)]),
         "2b": unavailable("2b", "notAvailable"), "2c": unavailable("2c")}
    e = expect(split="split", locationClass="generatorSide", applicationRule=8, application="syncGenerator",
               cutDeviceIds=["ct-g1"], zoneUnitIds=["g1"], unitsBehind=["g1"], relevantUnits=["g1"],
               configurations=CONF1, settings=cur.settings(), **verdict(o),
               diagnostics=["voltage-solution-infeasible"],
               basis=BASIS.keys("r-g1-51", (), True, CUT + ["application-by-ct-position"] + CALCULATED
                                + ["no-ltc-unless-entered"]))
    notes = (
        "A unit of 100 MVA at a power factor of 0.9, 85 MW, behind a GSU whose impedance is entered as "
        f"{z_percent} % on a base of {base_mva} MVA, a pure reactance. For Option 2b the tool calculates the "
        "voltage at the generator bus from 85 % of the nominal voltage at the high-voltage terminals of the GSU and the "
        "flow of the unit, 85 MW and 150 % of its nameplate Real Power as Reactive Power (architecture 8.5). "
        "A transformer can carry only so much load at a given voltage: at the largest load the two "
        "solutions of the voltage equation fall together, and beyond it there is none. Here the load is far "
        f"beyond it: the value under the square root is negative, about {under_root:.0f}. The tool gives no voltage: Option 2b "
        "is notAvailable and voltage-solution-infeasible (Warning) says why. It does not read a voltage "
        "from the equation by another rule, and the element is not Incomplete on this account: Option 2a "
        f"needs only the ratio, {o['2a']['outcomes'][0]['voltageKv']} kV, and gives {o['2a']['limit']} A primary, which the "
        f"pickup of {cur.settings()['pickup']['actualPrimary']} A meets by {o['2a']['marginPercent']} %. Option 2c is "
        "missingInputs, because no simulation result is entered. The register entries of the calculated "
        "voltage are not listed: no voltage was calculated. An impedance on a base this small is an error of the "
        "entry in practice; the case holds the rule that such an entry never yields a voltage, and with "
        "it an available option."
    )
    case("m17-load-beyond-the-largest-load-of-the-gsu",
         "A load beyond the largest load the GSU can carry: the calculated voltage has no solution, Option 2b is notAvailable with a Warning, and the option that needs only the ratio decides",
         "Architecture 8.5 (the closed form and when it has no solution) and 23, point 86; PRC-025-2, Table 1, Options 2a and 2b",
         notes, b, {"r-g1-51": e}, {"configurations": DEFAULT_CONFIGURATIONS})


# --------------------------------------------------------------- m18, m19
def typical(case_id, title, lead, tail, unit, gsu_mva, hv, in_service, z_percent, cooling, ct, pickup_a):
    """An impedance entered as Z only with the typical X/R (rules 8.4): the
    ratio read from the curve enters the calculated voltage of the "b"
    option (rules 8.5)."""
    b = Builder("Example plant: one unit behind a GSU whose impedance is entered without its resistance")
    transformer = lib.gsu(gsu_mva, hv, unit["kv"], in_service, z_percent)
    transformer["impedance"]["entry"]["resistance"] = {"type": "typicalXOverR", "coolingClass": cooling}
    b.add("grid", "Transmission system", lib.grid(hv))
    b.add("bus-hv", f"{hv:g} kV bus", lib.bus(hv))
    b.add("gsu", "GSU", transformer)
    b.add("bus-gen", f"{unit['kv']:g} kV generator bus", lib.bus(unit["kv"]))
    b.add("ct-g1", "CT-G1", lib.ct(ct))
    b.add("g1", "Unit 1", lib.sync_unit(**unit))
    b.wire("grid.t", "bus-hv.p0")
    b.wire("bus-hv.p1", "gsu.hv")
    b.wire("gsu.lv", "bus-gen.p0")
    b.wire("bus-gen.p1", "ct-g1.a")
    b.wire("ct-g1.b", "g1.t")
    pickup = pickup_a * 5.0 / ct
    b.add("r-g1", "R-G1", lib.relay("Generator protection", [lib.current_input(ct)], [
        lib.element("r-g1-51", "51", lib.overcurrent(pickup, "secondaryAmps"), "nonDirectional")]), x=320.0)
    b.sense("ct-g1", "r-g1", "i")
    u = {"_id": "g1", "nameplateMva": unit["mva"], "ratedPf": unit["pf"], "grossMwReported": unit["mw"],
         "electedMw": None}
    s_c = lib.sync_criterion([u], {"g1": unit["mw"]}, 1.50)
    ratio = unit["kv"] / in_service
    lookup, x_over_r, outside = lib.typical_x_over_r(ROOT, gsu_mva, cooling)
    p, q = unit["mw"], 1.50 * lib.mw_nameplate(u)
    v_pu = lib.closed_form_voltage(p, q, gsu_mva, z_percent, x_over_r=x_over_r)
    v_pure = lib.closed_form_voltage(p, q, gsu_mva, z_percent)
    assert v_pu > v_pure
    v_a, v_b = 0.95 * hv * ratio, v_pu * hv * ratio
    # The impedance used (rules 8.4 and 17.4): the MVA of the lookup with
    # the decimals of an MVA, the X/R with those of a number without unit,
    # R and X with those of a per-unit value.
    r_pu = z_percent / 100.0 / math.sqrt(1.0 + x_over_r ** 2)
    used = {"transformer": "gsu", "source": "typicalXOverR", "lookupMva": lib.rnd(lookup, 2),
            "xOverR": lib.rnd(x_over_r, 4), "rPu": lib.rnd(r_pu, 5), "xPu": lib.rnd(r_pu * x_over_r, 5),
            "outOfRange": outside}
    if not outside:
        # The X/R tells the reading in the logarithm of the MVA from a
        # reading that is linear in the MVA and from the nearest point.
        with open(ROOT + "/spec/typical-xr.json", encoding="utf-8") as source:
            points = [(p["mva"], p["x_over_r"]) for p in json.load(source)["medium_curve"]]
        (m0, x0), (m1, x1) = next(pair for pair in zip(points, points[1:]) if pair[0][0] <= lookup <= pair[1][0])
        linear = x0 + (x1 - x0) * (lookup - m0) / (m1 - m0)
        assert len({used["xOverR"], lib.rnd(linear, 4), x0, x1}) == 4, (used, linear)
    cur = Current(pickup, "secondaryAmps", ct, 5.0, ct, 5.0)
    o = {"2a": option_result("2a", cur, [("g1", s_c, v_a, 0.95)]),
         "2b": option_result("2b", cur, [("g1", s_c, v_b, v_pu)]),
         "2c": unavailable("2c")}
    pure = option_result("2b", cur, [("g1", s_c, v_pure * hv * ratio, v_pure)])
    assert pure["limit"] > o["2b"]["limit"]
    e = expect(split="split", locationClass="generatorSide", applicationRule=8, application="syncGenerator",
               cutDeviceIds=["ct-g1"], zoneUnitIds=["g1"], unitsBehind=["g1"], relevantUnits=["g1"],
               configurations=CONF1, impedanceUsed=[used], settings=cur.settings(), **verdict(o),
               diagnostics=["typical-xr-out-of-range"] if outside else [],
               basis=BASIS.keys("r-g1-51", (), True,
                                CUT + ["application-by-ct-position"] + CALCULATED
                                + ["no-ltc-unless-entered", "calculated-voltage-per-unit-convention",
                                   "calculated-voltage-flow-of-the-zone", "closed-form-calculated-voltage",
                                   "typical-x-over-r-curve"],
                                inputs=["impedance-resistance"]))
    read = ("The MVA of the lookup, the base multiplied by the factor of the cooling class, is beyond the "
            "last point of the curve: the X/R of that point is held and typical-xr-out-of-range (Warning) "
            "says so" if outside else
            "The MVA of the lookup, the base multiplied by the factor of the cooling class, lies between "
            "two points of the curve, and the X/R is read by interpolation in the logarithm of the MVA")
    notes = (
        f"{lead} The impedance of the GSU is entered as {z_percent} % on {gsu_mva:g} MVA without its "
        "resistance, and the user selected the typical X/R with the cooling class to which that MVA "
        f"belongs, the self-cooled rating. {read} (architecture 8.4). The lookup is at {used['lookupMva']} MVA "
        f"and the X/R used is {used['xOverR']}, which gives R = {used['rPu']} and X = {used['xPu']} per unit; the "
        "case states them as the impedance used. The calculated voltage of Option 2b is "
        f"{o['2b']['outcomes'][0]['voltagePu']} per unit, {o['2b']['outcomes'][0]['voltageKv']} kV. A "
        "resistance raises the calculated voltage and lowers the limit: the voltage and the limit of this "
        "case are those of the impedance with the X/R of the curve, and with a pure reactance the voltage "
        f"would be lower and the limit higher. Option 2b gives {o['2b']['limit']} A primary; Option 2a, at "
        f"{o['2a']['outcomes'][0]['voltageKv']} kV, gives {o['2a']['limit']} A. {tail} "
        "The element lists the register entry typical-x-over-r-curve, because the medium curve of the "
        "figure is a choice of the tool, and the input impedance-resistance, because the typical X/R is "
        "a selection of the user. Option 2c is missingInputs: no simulation result is entered."
    )
    case(case_id, title,
         "Architecture 8.4 (typical X/R, steps 1 to 3) and 8.5; IEEE C37.010-2016, Figure 30 and Table 25; "
         "PRC-025-2, Table 1, Options 2a and 2b",
         notes, b, {"r-g1-51": e},
         {"configurations": DEFAULT_CONFIGURATIONS,
          "input:impedance-resistance": {"source": "userSelected", "state": f"gsu=typicalXOverR/{cooling}"}})
    return o, pure


def m18():
    o, _ = typical(
        "m18-typical-x-over-r-read-from-the-curve",
        "An impedance entered without its resistance, typical X/R selected: the ratio is read between two points of the curve and enters the calculated voltage of Option 2b, which decides",
        "A unit of 60 MVA at a power factor of 0.9, 50 MW, behind a GSU of 60 MVA.",
        "The pickup of 4770 A does not meet Option 2a and meets Option 2b: Compliant by Option 2b.",
        dict(mva=60.0, pf=0.9, kv=13.8, mw=50.0), 60.0, 138.0, 138.0, 9.0, "onan", 5000.0, 4770.0)
    assert not o["2a"]["met"] and o["2b"]["met"]


def m19():
    o, pure = typical(
        "m19-typical-x-over-r-beyond-the-end-of-the-curve",
        "An impedance entered without its resistance, typical X/R selected for a transformer larger than the curve reaches: the end value is held and a Warning says so",
        "The unit and the GSU of the standard's examples, 903 MVA.",
        "The pickup of 40800 A meets Option 2b and does not meet Option 2a; with a pure reactance it "
        "would meet neither.",
        UNIT, 903.0, 345.0, 346.5, 12.14, "onan", 25000.0, 40800.0)
    assert not o["2a"]["met"] and o["2b"]["met"] and not pure["met"]


# --------------------------------------------------------------------- m20
def m20():
    """An impedance base beyond its hard range (rules 19.3, item 8): the
    options that use the impedance are invalidInputs (rules 18, scope rule
    2), and the option that needs only the ratio decides."""
    b = Builder("Example plant: one unit behind a GSU whose impedance base is entered far too large")
    b.add("grid", "Transmission system", lib.grid(V_NOM))
    b.add("bus-hv", "345 kV bus", lib.bus(V_NOM))
    b.add("gsu", "GSU", lib.gsu(903.0, V_NOM, 22.0, 346.5, 12.14, base_mva=200000.0))
    b.add("bus-gen", "22 kV generator bus", lib.bus(22.0))
    b.add("ct-g1", "CT-G1", lib.ct(25000.0))
    b.add("g1", "Unit 1", lib.sync_unit(**UNIT))
    b.wire("grid.t", "bus-hv.p0")
    b.wire("bus-hv.p1", "gsu.hv")
    b.wire("gsu.lv", "bus-gen.p0")
    b.wire("bus-gen.p1", "ct-g1.a")
    b.wire("ct-g1.b", "g1.t")
    b.add("r-g1", "R-G1", lib.relay("Generator protection", [lib.current_input(25000.0)], [
        lib.element("r-g1-51", "51", lib.overcurrent(8.7, "secondaryAmps"), "nonDirectional")]), x=320.0)
    b.sense("ct-g1", "r-g1", "i")
    s_c = lib.sync_criterion([U1], MW1, 1.50)
    cur = Current(8.7, "secondaryAmps", 25000.0, 5.0, 25000.0, 5.0)
    o = {"2a": option_result("2a", cur, [("g1", s_c, 0.95 * V_NOM * N_GSU, 0.95)]),
         "2b": unavailable("2b", "invalidInputs"), "2c": unavailable("2c")}
    # What the entry would give if it were used: a voltage next to that of
    # the high-voltage side and a limit above that of Option 2a.
    v_wrong = lib.closed_form_voltage(700.0, 1.50 * lib.mw_nameplate(U1), 200000.0, 12.14)
    wrong = option_result("2b", cur, [("g1", s_c, v_wrong * V_NOM * N_GSU, v_wrong)])
    assert v_wrong < 0.86 and wrong["limit"] > o["2a"]["limit"] and not wrong["met"]
    e = expect(split="split", locationClass="generatorSide", applicationRule=8, application="syncGenerator",
               cutDeviceIds=["ct-g1"], zoneUnitIds=["g1"], unitsBehind=["g1"], relevantUnits=["g1"],
               configurations=CONF1, settings=cur.settings(), **verdict(o),
               diagnostics=["value-out-of-range"],
               basis=BASIS.keys("r-g1-51", (), True, CUT + ["application-by-ct-position"] + CALCULATED
                                + ["no-ltc-unless-entered"]))
    notes = (
        "The unit and the GSU of the standard's examples; the impedance of the GSU is entered as 12.14 % on "
        "a base of 200000 MVA, which is beyond the largest base the tool accepts: value-out-of-range, an "
        "Error at the base of the impedance (architecture 19.3, item 8). The tool does not read the entry "
        "by a convention of its own, as megavolt-amperes all the same or as kilovolt-amperes: the value is "
        "refused. An Error on a value that only some options use makes those options invalidInputs "
        "(architecture 18, scope rule 2): Option 2b, whose voltage is calculated through the impedance, is "
        "invalidInputs. Used as entered, the impedance would be next to nothing on the base of the unit and "
        "the calculated voltage would stay next to that of the high-voltage side. Option 2a needs only the "
        f"ratio: {o['2a']['outcomes'][0]['voltageKv']} kV, {o['2a']['limit']} A primary, which the pickup of "
        f"{cur.settings()['pickup']['actualPrimary']} A meets by {o['2a']['marginPercent']} %: Compliant by "
        "Option 2a. Option 2c is missingInputs, because no simulation result is entered. The register "
        "entries of the calculated voltage and the selection of the resistance are not listed: no voltage "
        "was calculated."
    )
    case("m20-impedance-base-beyond-its-hard-range",
         "An impedance base beyond its hard range is refused by a named diagnostic: the option with a calculated voltage is invalidInputs and the option that needs only the ratio decides",
         "Architecture 19.3, item 8 (hard ranges of the impedance), 18 (scope rule 2) and 8.4; PRC-025-2, Table 1, Options 2a and 2b",
         notes, b, {"r-g1-51": e}, {"configurations": DEFAULT_CONFIGURATIONS})


if __name__ == "__main__":
    m01()
    m02()
    m03()
    m04()
    m05()
    m06()
    m07()
    m08()
    m09()
    m10(None)
    m10("addAt130Percent")
    m11()
    m13()
    m15()
    m17()
    m18()
    m19()
    m20()
