"""The eleven plants of the scope fixtures (docs/architecture.md, section
1.3, arrangements (a) to (h) and the three-winding GSU). Invented plants
with generic names; the data are those a plant of the kind has.

Each function returns a build.Project and the texts of the case.
"""
from build import (Project, definite, e21, e50, e51, e51vc, e51vr, e67, simulation, z_rx,
                   z_x, z_xr)

SETTINGS = "Relay setting record"
DATE = "2026-03-02"
CAPABILITY = "Capability reported to the Transmission Planner"
CAP_DATE = "2025-06-10"
DRAWING = "One-line diagram"
TAP = {"type": "fitted", "winding": "hv", "inServiceKv": 346.5, "positionLabel": "3",
       "evidenceReference": "Tap position record", "evidenceDate": "2025-04-02"}
TOL = {"type": "percent", "minusPercent": 5.0, "plusPercent": 5.0}
TTOL = {"minusPercent": 5.0, "minusSeconds": 0.02}


def scope_a():
    p = Project("Example plant (a): one synchronous unit")
    p.grid("grid", "Transmission system", 345, 0, 0)
    p.bus("bus-rem", "Remote 345 kV bus", 345, 0, 60)
    p.ct("ct-rem", "CT-L1-REM", 2000, 0, 100, DRAWING)
    p.line("line1", "Line 1", 345, "18 mi", 0, 160)
    p.breaker("brk-l1", "52-L1", 0, 220)
    p.ct("ct-line", "CT-L1", 2000, 0, 260, DRAWING)
    p.bus("bus-hv", "345 kV bus", 345, 0, 320)
    p.ct("ct-gsu-h", "CT-GSU-H", 2000, 0, 360, DRAWING)
    p.t2("gsu", "GSU", "gsu", 903, 345, 22, 903, z_x(12.14), 0, 420, detc=TAP, vector="YNd1")
    p.ct("ct-gsu-l", "CT-GSU-L", 25000, 0, 480, DRAWING)
    p.bus("bus-gen", "Generator bus", 22, 0, 540)
    p.ct("ct-g1", "CT-G1", 25000, 0, 580, DRAWING)
    forcing = simulation(827.4, 21.758, "generatorBus", 700, "gsuHighSide",
                         "Field-forcing study", "2025-09-18",
                         "Unit 1 at 700 MW, 0.85 per unit at the GSU high-voltage terminals "
                         "before field-forcing", None)
    p.sync("g1", "Unit 1", 903, 0.85, 22, 700, 0, 660, CAPABILITY, CAP_DATE, forcing=forcing)
    p.ct("ct-uat", "CT-UAT", 3000, 160, 580, DRAWING)
    p.t2("uat", "UAT", "uat", 60, 22, 6.9, 60, z_xr(8.0, 20), 160, 640, vector="Dyn1",
         measurement={"currentA": 1150.0, "busKv": 22.0, "generatorMw": 700.0,
                      "reference": "Plant historian, UAT high-side current at full load",
                      "date": "2025-07-15"},
         associated=["g1"])
    p.bus("bus-aux", "6.9 kV auxiliary bus", 6.9, 160, 700)
    p.load("aux", "Unit auxiliaries", 45, 160, 760)
    p.vt("vt-gen", "VT-GEN", 22000, 110, -120, 540, DRAWING)
    p.vt("vt-hv", "VT-HV", 345000, 115, -120, 320, DRAWING)
    p.vt("vt-rem", "VT-REM", 345000, 115, -120, 60, DRAWING)
    p.wire("grid.t", "bus-rem")
    p.chain("bus-rem", "ct-rem", "line1", "brk-l1", "ct-line", "bus-hv")
    p.chain("bus-hv", "ct-gsu-h", "gsu.hv")
    p.chain("gsu.lv", "ct-gsu-l", "bus-gen")
    p.chain("bus-gen", "ct-g1", "g1.t")
    p.chain("bus-gen", "ct-uat", "uat.hv")
    p.wire("uat.lv", "bus-aux")
    p.wire("bus-aux", "aux.t")
    p.wire("vt-gen.p", "bus-gen")
    p.wire("vt-hv.p", "bus-hv")
    p.wire("vt-rem.p", "bus-rem")
    case = ("Unit 1 at 700 MW, 0.85 per unit at the remote end of Line 1 before "
            "field-forcing; values during field-forcing")
    high = simulation(438.2, 351.2, "gsuHighSide", 700, "remoteEndOfLine", "Field-forcing study",
                      "2025-09-18", case, "g1")
    # The same case read at the remote end of Line 1 (7.81 ohm): 43.2 Mvar
    # are consumed by the line and the voltage is 341.8 kV.
    remote = simulation(395.0, 341.8, "remoteEndOfLine", 700, "remoteEndOfLine",
                        "Field-forcing study", "2025-09-18", case, "g1")
    p.relay("r-g1", "R-G1", 320, 600, "ct-g1", "vt-gen", [
        e21("r-g1-21", "21", 6.5, "secondaryOhms", 85),
        e51vr("r-g1-51v", "51V", 10.0, "secondaryAmps", 110.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection", nominal_v=110.0)
    p.relay("r-gsu-l", "R-GSU-L", 320, 480, "ct-gsu-l", "vt-gen", [
        e21("r-gsu-l-21", "21", 6.0, "secondaryOhms", 85),
        e51("r-gsu-l-51", "51", 9.6, "secondaryAmps"),
        e67("r-gsu-l-67", "67", 10.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection", nominal_v=110.0)
    p.relay("r-uat", "R-UAT", 320, 660, "ct-uat", None, [
        e50("r-uat-50", "50", 40.0, "secondaryAmps"),
        e51("r-uat-51", "51", 4.6, "secondaryAmps"),
    ], SETTINGS, DATE, model="Overcurrent protection")
    p.relay("r-gsu-h", "R-GSU-H", 320, 360, "ct-gsu-h", "vt-hv", [
        e21("r-gsu-h-21", "21", 8.0, "secondaryOhms", 85, simulations=[high]),
        e51("r-gsu-h-51", "51", 7.5, "secondaryAmps", simulations=[high]),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-line", "R-L1", 320, 260, "ct-line", "vt-hv", [
        e67("r-line-67", "67", 7.2, "secondaryAmps", simulations=[high]),
    ], SETTINGS, DATE, model="Line protection")
    p.relay("r-rem", "R-L1-REM", 320, 100, "ct-rem", "vt-rem", [
        e21("r-rem-21", "21", 7.0, "secondaryOhms", 85, simulations=[remote]),
    ], SETTINGS, DATE, model="Line protection")
    return p


def scope_b():
    p = Project("Example plant (b): 1x1 combined cycle on one generator bus")
    p.grid("grid", "Transmission system", 138, 0, 0)
    p.line("line1", "Line 1", 138, "6 mi", 0, 60)
    p.breaker("brk-l1", "52-L1", 0, 120)
    p.ct("ct-line", "CT-L1", 1200, 0, 160, DRAWING)
    p.bus("bus-hv", "138 kV bus", 138, 0, 220)
    p.ct("ct-gsu-h", "CT-GSU-H", 1200, 0, 260, DRAWING)
    p.t2("gsu", "GSU", "gsu", 130, 138, 13.8, 78, z_xr(9.0, 35), 0, 320, vector="YNd1")
    p.ct("ct-gsu-l", "CT-GSU-L", 8000, 0, 380, DRAWING)
    p.bus("bus-gen", "Generator bus", 13.8, 0, 440)
    p.sync("ctg", "CTG", 86, 0.85, 13.8, 70, -100, 540, CAPABILITY, CAP_DATE)
    p.ct("ct-ctg-n", "CT-CTG-N", 4000, -100, 600, DRAWING)
    p.ct("ct-stg", "CT-STG", 3000, 100, 480, DRAWING)
    p.sync("stg", "STG", 45, 0.85, 13.8, 36, 100, 540, CAPABILITY, CAP_DATE)
    p.ct("ct-uat", "CT-UAT", 600, 260, 480, DRAWING)
    p.t2("uat", "UAT", "uat", 7.5, 13.8, 4.16, 7.5, z_xr(6.5, 12), 260, 540, vector="Dyn1",
         associated=["ctg", "stg"])
    p.bus("bus-aux", "4.16 kV auxiliary bus", 4.16, 260, 600)
    p.load("aux", "Plant auxiliaries", 6, 260, 660)
    p.vt("vt-gen", "VT-GEN", 14400, 120, -220, 440, DRAWING)
    p.vt("vt-hv", "VT-HV", 138000, 115, -220, 220, DRAWING)
    p.chain("grid.t", "line1", "brk-l1", "ct-line", "bus-hv")
    p.chain("bus-hv", "ct-gsu-h", "gsu.hv")
    p.chain("gsu.lv", "ct-gsu-l", "bus-gen")
    p.wire("bus-gen", "ctg.t")
    p.wire("ctg.n", "ct-ctg-n.a")
    p.chain("bus-gen", "ct-stg", "stg.t")
    p.chain("bus-gen", "ct-uat", "uat.hv")
    p.wire("uat.lv", "bus-aux")
    p.wire("bus-aux", "aux.t")
    p.wire("vt-gen.p", "bus-gen")
    p.wire("vt-hv.p", "bus-hv")
    p.depends("stg", ["ctg"])
    p.relay("r-ctg", "R-CTG", -340, 600, "ct-ctg-n", "vt-gen", [
        e21("r-ctg-21", "21", 1.05, "primaryOhms", 80),
        e51vc("r-ctg-51v", "51V", 1.1, "multipleOfCtRating", 70.0, "percentOfNominal"),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-stg", "R-STG", 420, 480, "ct-stg", "vt-gen", [
        e21("r-stg-21", "21", 2.0, "primaryOhms", 80),
        e51vr("r-stg-51v", "51V", 1.3, "multipleOfCtRating", 115.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-gsu-l", "R-GSU-L", 420, 380, "ct-gsu-l", "vt-gen", [
        e21("r-gsu-l-21", "21", 0.7, "primaryOhms", 80),
        e51("r-gsu-l-51", "51", 11000, "primaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-uat", "R-UAT", 420, 540, "ct-uat", None, [
        e51("r-uat-51", "51", 560, "primaryAmps"),
    ], SETTINGS, DATE, model="Overcurrent protection")
    p.relay("r-gsu-h", "R-GSU-H", 420, 260, "ct-gsu-h", "vt-hv", [
        e51("r-gsu-h-51", "51", 1100, "primaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-line", "R-L1", 420, 160, "ct-line", "vt-hv", [
        e21("r-line-21", "21", 48.0, "primaryOhms", 80),
        e67("r-line-67", "67", 1080, "primaryAmps"),
    ], SETTINGS, DATE, model="Line protection")
    return p


def scope_c():
    p = Project("Example plant (c): 1x1 combined cycle, each unit on its own GSU")
    p.grid("grid", "Transmission system", 230, 0, 0)
    p.line("line1", "Line 1", 230, "11 mi", 0, 60)
    p.breaker("brk-l1", "52-L1", 0, 120)
    p.ct("ct-line", "CT-L1", 2000, 0, 160, DRAWING)
    p.bus("bus-hv", "230 kV bus", 230, 0, 220)
    p.ct("ct-gsu1-h", "CT-GSU1-H", 1200, -200, 260, DRAWING)
    p.t2("gsu1", "GSU 1", "gsu", 250, 230, 18, 150, z_xr(8.5, 40), -200, 320, vector="YNd1")
    p.ct("ct-gsu1-l", "CT-GSU1-L", 10000, -200, 380, DRAWING)
    p.bus("bus-ctg", "CTG bus", 18, -200, 440)
    p.ct("ct-ctg", "CT-CTG", 10000, -200, 480, DRAWING)
    p.sync("ctg", "CTG", 234, 0.85, 18, 190, -200, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-uat", "CT-UAT", 600, -360, 480, DRAWING)
    p.t2("uat", "UAT", "uat", 12, 18, 4.16, 12, z_xr(7.0, 14), -360, 540, vector="Dyn1",
         associated=["ctg", "stg"])
    p.bus("bus-aux", "4.16 kV auxiliary bus", 4.16, -360, 600)
    p.load("aux", "Plant auxiliaries", 9, -360, 660)
    p.ct("ct-gsu2-h", "CT-GSU2-H", 800, 200, 260, DRAWING)
    p.t2("gsu2", "GSU 2", "gsu", 140, 230, 13.8, 84, z_xr(7.5, 38), 200, 320, vector="YNd1")
    p.bus("bus-stg", "STG bus", 13.8, 200, 400)
    p.ct("ct-stg", "CT-STG", 8000, 200, 460, DRAWING)
    p.sync("stg", "STG", 130, 0.85, 13.8, 105, 200, 560, CAPABILITY, CAP_DATE)
    p.vt("vt-ctg", "VT-CTG", 18000, 120, -80, 440, DRAWING)
    p.vt("vt-stg", "VT-STG", 14400, 120, 320, 400, DRAWING)
    p.vt("vt-hv", "VT-HV", 230000, 115, 120, 220, DRAWING)
    p.chain("grid.t", "line1", "brk-l1", "ct-line", "bus-hv")
    p.chain("bus-hv", "ct-gsu1-h", "gsu1.hv")
    p.chain("gsu1.lv", "ct-gsu1-l", "bus-ctg")
    p.chain("bus-ctg", "ct-ctg", "ctg.t")
    p.chain("bus-ctg", "ct-uat", "uat.hv")
    p.wire("uat.lv", "bus-aux")
    p.wire("bus-aux", "aux.t")
    p.chain("bus-hv", "ct-gsu2-h", "gsu2.hv")
    p.wire("gsu2.lv", "bus-stg")
    p.chain("bus-stg", "ct-stg", "stg.t")
    p.wire("vt-ctg.p", "bus-ctg")
    p.wire("vt-stg.p", "bus-stg")
    p.wire("vt-hv.p", "bus-hv")
    p.depends("stg", ["ctg"])
    p.relay("r-ctg", "R-CTG", -520, 480, "ct-ctg", "vt-ctg", [
        e21("r-ctg-21", "21", 8.0, "secondaryOhms", 82),
        e51vr("r-ctg-51v", "51V", 8.0, "secondaryAmps", 120.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection", nominal_v=120.0)
    p.relay("r-gsu1-l", "R-GSU1-L", -520, 380, "ct-gsu1-l", "vt-ctg", [
        e51("r-gsu1-l-51", "51", 7.8, "secondaryAmps"),
        e67("r-gsu1-l-67", "67", 7.6, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection", nominal_v=120.0)
    p.relay("r-uat", "R-UAT", -520, 560, "ct-uat", None, [
        e51("r-uat-51", "51", 5.4, "secondaryAmps"),
    ], SETTINGS, DATE, model="Overcurrent protection")
    p.relay("r-stg", "R-STG", 480, 460, "ct-stg", "vt-stg", [
        e21("r-stg-21", "21", 8.5, "secondaryOhms", 82),
        e51vc("r-stg-51v", "51V", 4.0, "secondaryAmps", 80.0, "secondaryVoltsLineToLine"),
        e67("r-stg-67", "67", 7.2, "secondaryAmps"),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-gsu1-h", "R-GSU1-H", -520, 260, "ct-gsu1-h", "vt-hv", [
        e51("r-gsu1-h-51", "51", 5.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-gsu2-h", "R-GSU2-H", 480, 260, "ct-gsu2-h", "vt-hv", [
        e51("r-gsu2-h-51", "51", 4.2, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-line", "R-L1", 480, 160, "ct-line", "vt-hv", [
        e21("r-line-21", "21", 9.0, "secondaryOhms", 82),
        e67("r-line-67", "67", 4.6, "secondaryAmps"),
    ], SETTINGS, DATE, model="Line protection")
    return p


def scope_d():
    p = Project("Example plant (d): three units, each on its own GSU, one high-voltage bus")
    p.grid("grid", "Transmission system", 115, 0, 0)
    p.line("line1", "Line 1", 115, "9 mi", 0, 60)
    p.breaker("brk-l1", "52-L1", 0, 120)
    p.ct("ct-line", "CT-L1", 2000, 0, 160, DRAWING)
    p.bus("bus-hv", "115 kV bus", 115, 0, 220)
    # Unit 1, with the station auxiliaries on its generator bus.
    p.ct("ct-t1-h", "CT-T1-H", 800, -320, 260, DRAWING)
    p.t2("t1", "GSU 1", "gsu", 80, 115, 13.8, 80, z_rx(0.35, 9.0), -320, 320, vector="YNd1")
    p.ct("ct-t1-l", "CT-T1-L", 4000, -320, 380, DRAWING)
    p.bus("bus-g1", "G1 bus", 13.8, -320, 440)
    p.ct("ct-g1", "CT-G1", 4000, -320, 480, DRAWING)
    p.sync("g1", "G1", 75, 0.9, 13.8, 65, -320, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-uat", "CT-SST", 200, -460, 480, DRAWING)
    p.t2("uat", "Station service transformer", "uat", 2.5, 13.8, 0.48, 2.5, z_xr(5.75, 6),
         -460, 540, vector="Dyn1",
         measurement={"currentA": 78.0, "busKv": 13.8, "generatorMw": 164.0,
                      "reference": "Station service metering, all units at reported capability",
                      "date": "2025-08-05"},
         associated=["g1", "g2", "g3"])
    p.bus("bus-aux", "480 V station service bus", 0.48, -460, 600)
    p.load("aux", "Station auxiliaries", 2, -460, 660)
    # Unit 2, protected on its neutral-side CTs.
    p.ct("ct-t2-h", "CT-T2-H", 800, 0, 260, DRAWING)
    p.t2("t2", "GSU 2", "gsu", 80, 115, 13.8, 80, z_rx(0.35, 9.0), 0, 320, vector="YNd1")
    p.bus("bus-g2", "G2 bus", 13.8, 0, 440)
    p.sync("g2", "G2", 75, 0.9, 13.8, 65, 0, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-g2-n", "CT-G2-N", 4000, 0, 620, DRAWING)
    # Unit 3.
    p.ct("ct-t3-h", "CT-T3-H", 400, 320, 260, DRAWING)
    p.t2("t3", "GSU 3", "gsu", 45, 115, 13.8, 45, z_xr(8.0, 25), 320, 320, vector="YNd1")
    p.bus("bus-g3", "G3 bus", 13.8, 320, 440)
    p.ct("ct-g3", "CT-G3", 2000, 320, 480, DRAWING)
    p.sync("g3", "G3", 40, 0.9, 13.8, 34, 320, 560, CAPABILITY, CAP_DATE)
    p.vt("vt-g1", "VT-G1", 14400, 120, -220, 440, DRAWING)
    p.vt("vt-g2", "VT-G2", 14400, 120, 100, 440, DRAWING)
    p.vt("vt-g3", "VT-G3", 14400, 120, 420, 440, DRAWING)
    p.vt("vt-hv", "VT-HV", 115000, 115, 120, 220, DRAWING)
    p.chain("grid.t", "line1", "brk-l1", "ct-line", "bus-hv")
    p.chain("bus-hv", "ct-t1-h", "t1.hv")
    p.chain("t1.lv", "ct-t1-l", "bus-g1")
    p.chain("bus-g1", "ct-g1", "g1.t")
    p.chain("bus-g1", "ct-uat", "uat.hv")
    p.wire("uat.lv", "bus-aux")
    p.wire("bus-aux", "aux.t")
    p.chain("bus-hv", "ct-t2-h", "t2.hv")
    p.wire("t2.lv", "bus-g2")
    p.wire("bus-g2", "g2.t")
    p.wire("g2.n", "ct-g2-n.a")
    p.chain("bus-hv", "ct-t3-h", "t3.hv")
    p.wire("t3.lv", "bus-g3")
    p.chain("bus-g3", "ct-g3", "g3.t")
    p.wire("vt-g1.p", "bus-g1")
    p.wire("vt-g2.p", "bus-g2")
    p.wire("vt-g3.p", "bus-g3")
    p.wire("vt-hv.p", "bus-hv")
    p.relay("r-g1", "R-G1", -640, 480, "ct-g1", "vt-g1", [
        e21("r-g1-21", "21", 0.45, "perUnit", 80),
        e51vr("r-g1-51v", "51V", 2.2, "perUnitOfBase", 115.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection", base=(75, 13.8))
    p.relay("r-t1-l", "R-T1-L", -640, 380, "ct-t1-l", "vt-g1", [
        e51("r-t1-l-51", "51", 8.4, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-uat", "R-SST", -640, 560, "ct-uat", None, [
        e50("r-uat-50", "50", 40.0, "secondaryAmps"),
        e51("r-uat-51", "51", 4.4, "secondaryAmps"),
    ], SETTINGS, DATE, model="Overcurrent protection")
    p.relay("r-g2", "R-G2", 160, 620, "ct-g2-n", "vt-g2", [
        e21("r-g2-21", "21", 0.45, "perUnit", 80),
        e51vc("r-g2-51v", "51V", 0.8, "perUnitOfBase", 0.7, "perUnitOfNominal"),
    ], SETTINGS, DATE, model="Generator protection", base=(75, 13.8))
    p.relay("r-g3", "R-G3", 520, 480, "ct-g3", "vt-g3", [
        e21("r-g3-21", "21", 5.6, "secondaryOhms", 80),
        e51("r-g3-51", "51", 9.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-t1-h", "R-T1-H", -640, 260, "ct-t1-h", "vt-hv", [
        e51("r-t1-h-51", "51", 5.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-t2-h", "R-T2-H", 160, 260, "ct-t2-h", "vt-hv", [
        e51("r-t2-h-51", "51", 5.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-t3-h", "R-T3-H", 520, 260, "ct-t3-h", "vt-hv", [
        e51("r-t3-h-51", "51", 5.2, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-line", "R-L1", 520, 160, "ct-line", "vt-hv", [
        e21("r-line-21", "21", 5.5, "secondaryOhms", 80),
        e67("r-line-67", "67", 5.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Line protection")
    return p


def scope_e():
    p = Project("Example plant (e): two units, each with its own line to the grid")
    # Unit 1 to the 230 kV system.
    p.grid("grid-a", "230 kV system", 230, -240, 0)
    p.line("line1", "Line 1", 230, "14 mi", -240, 60)
    p.breaker("brk-l1", "52-L1", -240, 120)
    p.ct("ct-l1", "CT-L1", 1200, -240, 160, DRAWING)
    p.bus("bus-hv1", "230 kV bus", 230, -240, 220)
    p.ct("ct-gsu1-h", "CT-GSU1-H", 1200, -240, 260, DRAWING)
    p.t2("gsu1", "GSU 1", "gsu", 200, 230, 18, 120, z_xr(8.0, 40), -240, 320, vector="YNd1")
    p.ct("ct-gsu1-l", "CT-GSU1-L", 8000, -240, 380, DRAWING)
    p.bus("bus-g1", "Unit 1 bus", 18, -240, 440)
    p.ct("ct-g1", "CT-G1", 8000, -240, 480, DRAWING)
    p.sync("g1", "Unit 1", 190, 0.85, 18, 155, -240, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-uat1", "CT-UAT1", 600, -400, 480, DRAWING)
    p.t2("uat1", "UAT 1", "uat", 10, 18, 4.16, 10, z_xr(6.5, 12), -400, 540, vector="Dyn1",
         associated=["g1"])
    p.bus("bus-aux1", "4.16 kV auxiliary bus", 4.16, -400, 600)
    p.load("aux1", "Unit 1 auxiliaries", 8, -400, 660)
    # Unit 2 to the 115 kV system.
    p.grid("grid-b", "115 kV system", 115, 240, 0)
    p.line("line2", "Line 2", 115, "5 mi", 240, 60)
    p.breaker("brk-l2", "52-L2", 240, 120)
    p.ct("ct-l2", "CT-L2", 1200, 240, 160, DRAWING)
    p.bus("bus-hv2", "115 kV bus", 115, 240, 220)
    p.ct("ct-gsu2-h", "CT-GSU2-H", 800, 240, 260,
         "CT nameplate and ratio test record", full=1200, source="fieldVerified")
    p.t2("gsu2", "GSU 2", "gsu", 100, 115, 13.8, 60, z_xr(7.5, 32), 240, 320, vector="YNd1")
    p.bus("bus-g2", "Unit 2 bus", 13.8, 240, 400)
    p.ct("ct-g2", "CT-G2", 6000, 240, 460, DRAWING)
    p.sync("g2", "Unit 2", 96, 0.85, 13.8, 78, 240, 560, CAPABILITY, CAP_DATE)
    p.vt("vt-g1", "VT-G1", 18000, 120, -120, 440, DRAWING)
    p.vt("vt-hv1", "VT-HV1", 230000, 115, -120, 220, DRAWING)
    p.vt("vt-g2", "VT-G2", 14400, 120, 360, 400, DRAWING)
    p.vt("vt-hv2", "VT-HV2", 115000, 115, 360, 220, DRAWING)
    p.chain("grid-a.t", "line1", "brk-l1", "ct-l1", "bus-hv1")
    p.chain("bus-hv1", "ct-gsu1-h", "gsu1.hv")
    p.chain("gsu1.lv", "ct-gsu1-l", "bus-g1")
    p.chain("bus-g1", "ct-g1", "g1.t")
    p.chain("bus-g1", "ct-uat1", "uat1.hv")
    p.wire("uat1.lv", "bus-aux1")
    p.wire("bus-aux1", "aux1.t")
    p.chain("grid-b.t", "line2", "brk-l2", "ct-l2", "bus-hv2")
    p.chain("bus-hv2", "ct-gsu2-h", "gsu2.hv")
    p.wire("gsu2.lv", "bus-g2")
    p.chain("bus-g2", "ct-g2", "g2.t")
    p.wire("vt-g1.p", "bus-g1")
    p.wire("vt-hv1.p", "bus-hv1")
    p.wire("vt-g2.p", "bus-g2")
    p.wire("vt-hv2.p", "bus-hv2")
    p.relay("r-g1", "R-G1", -560, 480, "ct-g1", "vt-g1", [
        e21("r-g1-21", "21", 8.0, "secondaryOhms", 82),
        e51vr("r-g1-51v", "51V", 8.2, "secondaryAmps", 120.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection", nominal_v=120.0)
    p.relay("r-gsu1-l", "R-GSU1-L", -560, 380, "ct-gsu1-l", "vt-g1", [
        e21("r-gsu1-l-21", "21", 7.5, "secondaryOhms", 82),
        e51("r-gsu1-l-51", "51", 8.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection", nominal_v=120.0)
    p.relay("r-uat1", "R-UAT1", -560, 560, "ct-uat1", None, [
        e51("r-uat1-51", "51", 4.6, "secondaryAmps"),
    ], SETTINGS, DATE, model="Overcurrent protection")
    p.relay("r-gsu1-h", "R-GSU1-H", -560, 260, "ct-gsu1-h", "vt-hv1", [
        e51("r-gsu1-h-51", "51", 4.2, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-l1", "R-L1", -560, 160, "ct-l1", "vt-hv1", [
        e21("r-l1-21", "21", 9.5, "secondaryOhms", 82),
        e67("r-l1-67", "67", 4.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Line protection")
    p.relay("r-g2", "R-G2", 520, 460, "ct-g2", "vt-g2", [
        e21("r-g2-21", "21", 9.0, "secondaryOhms", 82),
        e51vc("r-g2-51v", "51V", 3.5, "secondaryAmps", 82.0, "secondaryVoltsLineToLine"),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-gsu2-h", "R-GSU2-H", 520, 260, "ct-gsu2-h", "vt-hv2", [
        e51("r-gsu2-h-51", "51", 6.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-l2", "R-L2", 520, 160, "ct-l2", "vt-hv2", [
        e21("r-l2-21", "21", 5.0, "secondaryOhms", 82),
        e67("r-l2-67", "67", 4.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Line protection")
    return p


def scope_f(ctg1_reach=10.5, ctg1_note="", facility="Example plant (f): 2x1 combined cycle"):
    p = Project(facility)
    p.grid("grid", "Transmission system", 138, 0, 0)
    p.line("line1", "Tie line", 138, "4 mi", 0, 60)
    p.breaker("brk-l1", "52-L1", 0, 120)
    p.ct("ct-tie", "CT-TIE", 2000, 0, 160, DRAWING)
    p.bus("bus-hv", "138 kV bus", 138, 0, 220)
    p.ct("ct-gsua-h", "CT-GSUA-H", 1200, -200, 260, DRAWING)
    p.t2("gsua", "GSU-A", "gsu", 150, 138, 13.8, 90, z_xr(8.0, 40), -200, 320, vector="YNd1")
    p.ct("ct-gsua-l", "CT-GSUA-L", 10000, -200, 380, DRAWING)
    p.bus("bus-a", "Generator bus A", 13.8, -200, 440)
    p.ct("ct-ctg1", "CT-CTG1", 4000, -300, 480, DRAWING)
    p.sync("ctg1", "CTG1", 61, 0.85, 13.8, 50, -300, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-ctg2", "CT-CTG2", 4000, -100, 480, DRAWING)
    p.sync("ctg2", "CTG2", 61, 0.85, 13.8, 50, -100, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-gsub-h", "CT-GSUB-H", 600, 200, 260, DRAWING)
    p.t2("gsub", "GSU-B", "gsu", 70, 138, 13.8, 42, z_xr(7.5, 30), 200, 320, vector="YNd1")
    p.ct("ct-gsub-l", "CT-GSUB-L", 4000, 200, 380, DRAWING)
    p.bus("bus-b", "Generator bus B", 13.8, 200, 440)
    p.ct("ct-stg", "CT-STG", 4000, 200, 480, DRAWING)
    p.sync("stg", "STG", 66, 0.85, 13.8, 52, 200, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-uat", "CT-UAT", 400, 360, 480, DRAWING)
    p.t2("uat", "UAT", "uat", 6, 13.8, 4.16, 6, z_xr(6.0, 10), 360, 540, vector="Dyn1",
         measurement={"currentA": 195.0, "busKv": 13.8, "generatorMw": 152.0,
                      "reference": "Plant historian, UAT high-side current, block at reported capability",
                      "date": "2025-07-22"},
         associated=["ctg1", "ctg2", "stg"])
    p.bus("bus-aux", "4.16 kV auxiliary bus", 4.16, 360, 600)
    p.load("aux", "Plant auxiliaries", 5, 360, 660)
    p.vt("vt-a", "VT-A", 14400, 120, -420, 440, DRAWING)
    p.vt("vt-b", "VT-B", 14400, 120, 80, 440, DRAWING)
    p.vt("vt-hv", "VT-HV", 138000, 115, 120, 220, DRAWING)
    p.chain("grid.t", "line1", "brk-l1", "ct-tie", "bus-hv")
    p.chain("bus-hv", "ct-gsua-h", "gsua.hv")
    p.chain("gsua.lv", "ct-gsua-l", "bus-a")
    p.chain("bus-a", "ct-ctg1", "ctg1.t")
    p.chain("bus-a", "ct-ctg2", "ctg2.t")
    p.chain("bus-hv", "ct-gsub-h", "gsub.hv")
    p.chain("gsub.lv", "ct-gsub-l", "bus-b")
    p.chain("bus-b", "ct-stg", "stg.t")
    p.chain("bus-b", "ct-uat", "uat.hv")
    p.wire("uat.lv", "bus-aux")
    p.wire("bus-aux", "aux.t")
    p.wire("vt-a.p", "bus-a")
    p.wire("vt-b.p", "bus-b")
    p.wire("vt-hv.p", "bus-hv")
    p.depends("stg", ["ctg1", "ctg2"])
    p.relay("r-ctg1", "R-CTG1", -620, 500, "ct-ctg1", "vt-a", [
        e21("r-ctg1-21", "21", ctg1_reach, "secondaryOhms", 80, notes=ctg1_note),
        e51vr("r-ctg1-51v", "51V", 7.0, "secondaryAmps", 115.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-ctg2", "R-CTG2", -620, 600, "ct-ctg2", "vt-a", [
        e21("r-ctg2-21", "21", 10.5, "secondaryOhms", 80),
        e51vc("r-ctg2-51v", "51V", 3.5, "secondaryAmps", 80.0, "secondaryVoltsLineToLine"),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-stg", "R-STG", 560, 500, "ct-stg", "vt-b", [
        e21("r-stg-21", "21", 10.0, "secondaryOhms", 80),
        e51vr("r-stg-51v", "51V", 7.2, "secondaryAmps", 115.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-gsua-l", "R-GSUA-L", -620, 380, "ct-gsua-l", "vt-a", [
        e51("r-gsua-l-51", "51", 5.4, "secondaryAmps"),
        e67("r-gsua-l-67", "67", 5.2, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-gsua-h", "R-GSUA-H", -620, 260, "ct-gsua-h", "vt-hv", [
        e51("r-gsua-h-51", "51", 4.3, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-gsub-l", "R-GSUB-L", 560, 380, "ct-gsub-l", "vt-b", [
        e51("r-gsub-l-51", "51", 6.9, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-gsub-h", "R-GSUB-H", 560, 260, "ct-gsub-h", "vt-hv", [
        e51("r-gsub-h-51", "51", 4.5, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-tie", "R-TIE", 560, 160, "ct-tie", "vt-hv", [
        e21("r-tie-21", "21", 8.0, "secondaryOhms", 80),
        e67("r-tie-67", "67", 4.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Line protection")
    p.relay("r-uat", "R-UAT", 560, 600, "ct-uat", None, [
        e51("r-uat-51", "51", 5.2, "secondaryAmps"),
    ], SETTINGS, DATE, model="Overcurrent protection")
    return p


CURVE_WIND = {"points": [{"timeS": 0.0, "multiple": 1.3}, {"timeS": 2.0, "multiple": 1.15},
                         {"timeS": 60.0, "multiple": 1.05}],
              "interpolation": "step", "reference": "Turbine data sheet, current capability"}
CURVE_BESS = {"points": [{"timeS": 0.0, "multiple": 1.5}, {"timeS": 10.0, "multiple": 1.2},
                         {"timeS": 60.0, "multiple": 1.0}],
              "interpolation": "step", "reference": "Inverter data sheet, overload capability"}
LTC = {"winding": "hv", "minKv": 207.0, "maxKv": 253.0}


def _wind_main(p):
    """The main transformer, the collector bus with its reactive devices
    and the relays at the main transformer and on the line: the same in
    both drawings of the wind plant. The plant has no unit auxiliary
    transformer: the loss of the station service of a wind plant takes
    no generating unit out of service (architecture 1.3 and 4.2)."""
    p.grid("grid", "Transmission system", 230, 0, 0)
    p.line("line1", "Line 1", 230, "21 mi", 0, 60)
    p.breaker("brk-l1", "52-L1", 0, 120)
    p.ct("ct-line", "CT-L1", 600, 0, 160, DRAWING)
    p.bus("bus-hv", "230 kV bus", 230, 0, 220)
    p.ct("ct-mt-h", "CT-MT-H", 600, 0, 260, DRAWING)
    p.t2("mt", "Main transformer", "gsu", 135, 230, 34.5, 80, z_xr(9.5, 35), 0, 320,
         ltc=dict(LTC), vector="YNd1")
    p.ct("ct-mt-l", "CT-MT-L", 4000, 0, 380, DRAWING)
    p.bus("bus-coll", "34.5 kV collector bus", 34.5, 0, 440)
    p.reactive("cap", "Capacitor bank", "capacitorBank", 12, -320, 500)
    p.reactive("statcom", "STATCOM", "statcom", 8, -220, 500)
    p.vt("vt-coll", "VT-COLL", 34500, 115, -120, 440, DRAWING)
    p.vt("vt-hv", "VT-HV", 230000, 115, -120, 220, DRAWING)
    p.chain("grid.t", "line1", "brk-l1", "ct-line", "bus-hv")
    p.chain("bus-hv", "ct-mt-h", "mt.hv")
    p.chain("mt.lv", "ct-mt-l", "bus-coll")
    p.wire("bus-coll", "cap.t")
    p.wire("bus-coll", "statcom.t")
    p.wire("vt-coll.p", "bus-coll")
    p.wire("vt-hv.p", "bus-hv")


def _wind_main_relays(p):
    p.relay("r-mt-l", "R-MT-L", 620, 380, "ct-mt-l", "vt-coll", [
        e21("r-mt-l-21", "21", 12.0, "secondaryOhms", 75),
        e51("r-mt-l-51", "51", 4.3, "secondaryAmps"),
        e67("r-mt-l-67", "67", 4.2, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-mt-h", "R-MT-H", 620, 260, "ct-mt-h", "vt-hv", [
        e51("r-mt-h-51", "51", 4.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-line", "R-L1", 620, 160, "ct-line", "vt-hv", [
        e21("r-line-21", "21", 18.0, "secondaryOhms", 80),
        e67("r-line-67", "67", 3.9, "secondaryAmps"),
    ], SETTINGS, DATE, model="Line protection")


def scope_g_one():
    p = Project("Example plant (g): wind plant drawn with one symbol")
    _wind_main(p)
    p.ct("ct-f", "CT-F", 3000, 0, 500, DRAWING)
    p.line("feeder", "Collector feeders", 34.5, "equivalent", 0, 560)
    p.t2("tc", "Turbine transformers", "collector", 132, 34.5, 0.69, 132, z_xr(6.0, 8), 0, 620,
         vector="Dyn1")
    p.resource("wtg", "Wind turbines", "windType4", 3.0, 40, 0.95, 0.69, 0, 700,
               CAPABILITY, CAP_DATE, curve=dict(CURVE_WIND))
    p.chain("bus-coll", "ct-f", "feeder", "tc.hv")
    p.wire("tc.lv", "wtg.t")
    p.relay("r-f", "R-F", 620, 500, "ct-f", "vt-coll", [
        e51("r-f-51", "51", 5.2, "secondaryAmps", pickup_tolerance=dict(TOL),
            time_tolerance=dict(TTOL)),
    ], SETTINGS, DATE, model="Feeder protection")
    _wind_main_relays(p)
    return p


def scope_g_feeders():
    p = Project("Example plant (g): wind plant drawn by collector feeder")
    _wind_main(p)
    for n, (count, x) in enumerate(((14, -160), (14, 0), (12, 160)), start=1):
        mva = 3.3 * count
        p.ct(f"ct-f{n}", f"CT-F{n}", 1200, x, 500, DRAWING)
        p.line(f"feeder{n}", f"Feeder {n}", 34.5, "collector cable", x, 560)
        p.t2(f"tc{n}", f"Turbine transformers {n}", "collector", round(mva, 1), 34.5, 0.69,
             round(mva, 1), z_xr(6.0, 8), x, 620, vector="Dyn1")
        p.resource(f"wtg{n}", f"Wind turbines {n}", "windType4", 3.0, count, 0.95, 0.69, x, 700,
                   CAPABILITY, CAP_DATE, curve=dict(CURVE_WIND))
        p.chain("bus-coll", f"ct-f{n}", f"feeder{n}", f"tc{n}.hv")
        p.wire(f"tc{n}.lv", f"wtg{n}.t")
    p.relay("r-f1", "R-F1", -620, 500, "ct-f1", "vt-coll", [
        e51("r-f1-51", "51", 4.6, "secondaryAmps", pickup_tolerance=dict(TOL),
            time_tolerance=dict(TTOL)),
        e51vc("r-f1-51v", "51V", 2.5, "secondaryAmps", 72.0, "secondaryVoltsLineToLine"),
    ], SETTINGS, DATE, model="Feeder protection")
    p.relay("r-f2", "R-F2", -620, 600, "ct-f2", "vt-coll", [
        e21("r-f2-21", "21", 12.0, "secondaryOhms", 75),
        e51("r-f2-51", "51", 4.6, "secondaryAmps", pickup_tolerance=dict(TOL),
            time_tolerance=dict(TTOL)),
    ], SETTINGS, DATE, model="Feeder protection")
    p.relay("r-f3", "R-F3", -620, 700, "ct-f3", "vt-coll", [
        e50("r-f3-50", "50", 2400, "primaryAmps"),
        e51("r-f3-51", "51", 960, "primaryAmps", pickup_tolerance=dict(TOL),
            time_tolerance=dict(TTOL)),
    ], SETTINGS, DATE, model="Feeder protection")
    _wind_main_relays(p)
    return p


def scope_h_shared():
    p = Project("Example plant (h): gas turbine and battery storage on one generator bus")
    p.grid("grid", "Transmission system", 138, 0, 0)
    p.line("line1", "Line 1", 138, "7 mi", 0, 60)
    p.breaker("brk-l1", "52-L1", 0, 120)
    p.ct("ct-line", "CT-L1", 800, 0, 160, DRAWING)
    p.bus("bus-hv", "138 kV bus", 138, 0, 220)
    p.ct("ct-gsu-h", "CT-GSU-H", 800, 0, 260, DRAWING)
    p.t2("gsu", "GSU", "gsu", 90, 138, 13.8, 54, z_xr(8.0, 35), 0, 320, vector="YNd1")
    p.ct("ct-gsu-l", "CT-GSU-L", 6000, 0, 380, DRAWING)
    p.bus("bus-gen", "Generator bus", 13.8, 0, 440)
    p.ct("ct-g1", "CT-G1", 4000, -160, 480, DRAWING)
    p.sync("g1", "G1", 62, 0.85, 13.8, 50, -160, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-bess", "CT-BESS", 1200, 0, 480, DRAWING)
    p.t2("tb", "Storage transformer", "collector", 20, 13.8, 0.69, 20, z_xr(6.5, 10), 0, 540,
         vector="Dyn1")
    p.resource("bess", "Battery storage", "batteryStorage", 2.5, 8, 0.9, 0.69, 0, 620,
               CAPABILITY, CAP_DATE, curve=dict(CURVE_BESS))
    p.ct("ct-uat", "CT-UAT", 200, 160, 480, DRAWING)
    p.t2("uat", "UAT", "uat", 3, 13.8, 0.48, 3, z_xr(5.75, 7), 160, 540, vector="Dyn1",
         associated=["g1"])
    p.bus("bus-aux", "480 V auxiliary bus", 0.48, 160, 600)
    p.load("aux", "Plant auxiliaries", 2, 160, 660)
    p.vt("vt-gen", "VT-GEN", 14400, 120, -300, 440, DRAWING)
    p.vt("vt-hv", "VT-HV", 138000, 115, -120, 220, DRAWING)
    p.chain("grid.t", "line1", "brk-l1", "ct-line", "bus-hv")
    p.chain("bus-hv", "ct-gsu-h", "gsu.hv")
    p.chain("gsu.lv", "ct-gsu-l", "bus-gen")
    p.chain("bus-gen", "ct-g1", "g1.t")
    p.chain("bus-gen", "ct-bess", "tb.hv")
    p.wire("tb.lv", "bess.t")
    p.chain("bus-gen", "ct-uat", "uat.hv")
    p.wire("uat.lv", "bus-aux")
    p.wire("bus-aux", "aux.t")
    p.wire("vt-gen.p", "bus-gen")
    p.wire("vt-hv.p", "bus-hv")
    p.relay("r-g1", "R-G1", -520, 480, "ct-g1", "vt-gen", [
        e21("r-g1-21", "21", 10.5, "secondaryOhms", 80),
        e51vr("r-g1-51v", "51V", 7.0, "secondaryAmps", 115.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-bess", "R-BESS", 420, 620, "ct-bess", "vt-gen", [
        e51("r-bess-51", "51", 5.0, "secondaryAmps", pickup_tolerance=dict(TOL),
            time_tolerance=dict(TTOL)),
    ], SETTINGS, DATE, model="Feeder protection")
    p.relay("r-gsu-l", "R-GSU-L", 420, 380, "ct-gsu-l", "vt-gen", [
        e21("r-gsu-l-21", "21", 10.0, "secondaryOhms", 80),
        e51("r-gsu-l-51", "51", 5.6, "secondaryAmps"),
        e67("r-gsu-l-67", "67", 5.4, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-uat", "R-UAT", 420, 540, "ct-uat", None, [
        e51("r-uat-51", "51", 5.4, "secondaryAmps"),
    ], SETTINGS, DATE, model="Overcurrent protection")
    p.relay("r-gsu-h", "R-GSU-H", 420, 260, "ct-gsu-h", "vt-hv", [
        e51("r-gsu-h-51", "51", 4.3, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-line", "R-L1", 420, 160, "ct-line", "vt-hv", [
        e21("r-line-21", "21", 12.0, "secondaryOhms", 80),
        e67("r-line-67", "67", 4.1, "secondaryAmps"),
    ], SETTINGS, DATE, model="Line protection")
    return p


def scope_h_separate():
    p = Project("Example plant (h): synchronous unit and solar plant on separate GSUs")
    p.grid("grid", "Transmission system", 138, 0, 0)
    p.line("line1", "Line 1", 138, "10 mi", 0, 60)
    p.breaker("brk-l1", "52-L1", 0, 120)
    p.ct("ct-line", "CT-L1", 1200, 0, 160, DRAWING)
    p.bus("bus-hv", "138 kV bus", 138, 0, 220)
    p.ct("ct-gsu1-h", "CT-GSU1-H", 800, -200, 260, DRAWING)
    p.t2("gsu1", "GSU 1", "gsu", 110, 138, 13.8, 66, z_xr(7.5, 38), -200, 320, vector="YNd1")
    p.ct("ct-gsu1-l", "CT-GSU1-L", 6000, -200, 380, DRAWING)
    p.bus("bus-g1", "G1 bus", 13.8, -200, 440)
    p.ct("ct-g1", "CT-G1", 6000, -200, 480, DRAWING)
    p.sync("g1", "G1", 102, 0.85, 13.8, 82, -200, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-uat", "CT-UAT", 400, -360, 480, DRAWING)
    p.t2("uat", "UAT", "uat", 5, 13.8, 4.16, 5, z_xr(6.0, 9), -360, 540, vector="Dyn1",
         associated=["g1"])
    p.bus("bus-aux", "4.16 kV auxiliary bus", 4.16, -360, 600)
    p.load("aux", "Unit auxiliaries", 4, -360, 660)
    p.ct("ct-gsu2-h", "CT-GSU2-H", 400, 200, 260, DRAWING)
    p.t2("gsu2", "GSU 2", "gsu", 60, 138, 34.5, 36, z_xr(8.0, 30), 200, 320, vector="YNd1")
    p.ct("ct-gsu2-l", "CT-GSU2-L", 1200, 200, 380, DRAWING)
    p.bus("bus-coll", "34.5 kV collector bus", 34.5, 200, 440)
    p.line("feeder", "Collector feeders", 34.5, "equivalent", 200, 500)
    p.t2("tc", "Inverter transformers", "collector", 55, 34.5, 0.6, 55, z_xr(6.0, 8), 200, 560,
         vector="Dyn1")
    p.resource("pv", "Solar inverters", "solarPv", 2.5, 20, 0.95, 0.6, 200, 640,
               CAPABILITY, CAP_DATE)
    p.vt("vt-g1", "VT-G1", 14400, 120, -80, 440, DRAWING)
    p.vt("vt-coll", "VT-COLL", 34500, 115, 320, 440, DRAWING)
    p.vt("vt-hv", "VT-HV", 138000, 115, 120, 220, DRAWING)
    p.chain("grid.t", "line1", "brk-l1", "ct-line", "bus-hv")
    p.chain("bus-hv", "ct-gsu1-h", "gsu1.hv")
    p.chain("gsu1.lv", "ct-gsu1-l", "bus-g1")
    p.chain("bus-g1", "ct-g1", "g1.t")
    p.chain("bus-g1", "ct-uat", "uat.hv")
    p.wire("uat.lv", "bus-aux")
    p.wire("bus-aux", "aux.t")
    p.chain("bus-hv", "ct-gsu2-h", "gsu2.hv")
    p.chain("gsu2.lv", "ct-gsu2-l", "bus-coll")
    p.chain("bus-coll", "feeder", "tc.hv")
    p.wire("tc.lv", "pv.t")
    p.wire("vt-g1.p", "bus-g1")
    p.wire("vt-coll.p", "bus-coll")
    p.wire("vt-hv.p", "bus-hv")
    p.relay("r-g1", "R-G1", -560, 480, "ct-g1", "vt-g1", [
        e21("r-g1-21", "21", 9.0, "secondaryOhms", 80),
        e51vr("r-g1-51v", "51V", 7.6, "secondaryAmps", 115.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-gsu1-l", "R-GSU1-L", -560, 380, "ct-gsu1-l", "vt-g1", [
        e51("r-gsu1-l-51", "51", 7.4, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-uat", "R-UAT", -560, 560, "ct-uat", None, [
        e51("r-uat-51", "51", 4.4, "secondaryAmps"),
    ], SETTINGS, DATE, model="Overcurrent protection")
    p.relay("r-gsu2-l", "R-GSU2-L", 560, 380, "ct-gsu2-l", "vt-coll", [
        e51("r-gsu2-l-51", "51", 5.3, "secondaryAmps"),
        e67("r-gsu2-l-67", "67", 5.2, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-gsu1-h", "R-GSU1-H", -560, 260, "ct-gsu1-h", "vt-hv", [
        e51("r-gsu1-h-51", "51", 5.3, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-gsu2-h", "R-GSU2-H", 560, 260, "ct-gsu2-h", "vt-hv", [
        e51("r-gsu2-h-51", "51", 4.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-line", "R-L1", 560, 160, "ct-line", "vt-hv", [
        e21("r-line-21", "21", 8.0, "secondaryOhms", 80),
        e67("r-line-67", "67", 4.6, "secondaryAmps"),
    ], SETTINGS, DATE, model="Line protection")
    return p


def scope_three_winding():
    p = Project("Example plant: two units on a three-winding GSU")
    p.grid("grid", "Transmission system", 230, 0, 0)
    p.line("line1", "Line 1", 230, "16 mi", 0, 60)
    p.breaker("brk-l1", "52-L1", 0, 120)
    p.ct("ct-line", "CT-L1", 600, 0, 160, DRAWING)
    p.bus("bus-hv", "230 kV bus", 230, 0, 220)
    p.ct("ct-t-h", "CT-T-H", 600, 0, 260, DRAWING)
    p.t3("gsu", "GSU", "gsu", [(230, 90), (13.8, 45), (13.8, 45)],
         [(45, z_xr(9.0, 30)), (45, z_xr(9.0, 30)), (45, z_xr(16.5, 30))], 0, 320,
         vector="YNd1d1")
    p.ct("ct-t-l1", "CT-T-L1", 3000, -160, 360, DRAWING)
    p.bus("bus-g1", "G1 bus", 13.8, -160, 400)
    p.ct("ct-g1", "CT-G1", 3000, -160, 460, DRAWING)
    p.sync("g1", "G1", 45, 0.9, 13.8, 38, -160, 540, CAPABILITY, CAP_DATE)
    p.ct("ct-uat", "CT-UAT", 400, -320, 460, DRAWING)
    p.t2("uat", "UAT", "uat", 5, 13.8, 4.16, 5, z_xr(6.0, 10), -320, 520, vector="Dyn1",
         associated=["g1", "g2"])
    p.bus("bus-aux", "4.16 kV auxiliary bus", 4.16, -320, 580)
    p.load("aux", "Plant auxiliaries", 4, -320, 640)
    p.bus("bus-g2", "G2 bus", 13.8, 160, 400)
    p.ct("ct-g2", "CT-G2", 3000, 160, 460, DRAWING)
    p.sync("g2", "G2", 45, 0.9, 13.8, 38, 160, 540, CAPABILITY, CAP_DATE)
    p.vt("vt-g1", "VT-G1", 14400, 120, -280, 400, DRAWING)
    p.vt("vt-g2", "VT-G2", 14400, 120, 280, 400, DRAWING)
    p.vt("vt-hv", "VT-HV", 230000, 115, -120, 220, DRAWING)
    p.chain("grid.t", "line1", "brk-l1", "ct-line", "bus-hv")
    p.chain("bus-hv", "ct-t-h", "gsu.w1")
    p.chain("gsu.w2", "ct-t-l1", "bus-g1")
    p.chain("bus-g1", "ct-g1", "g1.t")
    p.chain("bus-g1", "ct-uat", "uat.hv")
    p.wire("uat.lv", "bus-aux")
    p.wire("bus-aux", "aux.t")
    p.wire("gsu.w3", "bus-g2")
    p.chain("bus-g2", "ct-g2", "g2.t")
    p.wire("vt-g1.p", "bus-g1")
    p.wire("vt-g2.p", "bus-g2")
    p.wire("vt-hv.p", "bus-hv")
    p.relay("r-g1", "R-G1", -520, 460, "ct-g1", "vt-g1", [
        e21("r-g1-21", "21", 10.0, "secondaryOhms", 80),
        e51vr("r-g1-51v", "51V", 7.0, "secondaryAmps", 115.0, SETTINGS),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-g2", "R-G2", 520, 460, "ct-g2", "vt-g2", [
        e21("r-g2-21", "21", 10.0, "secondaryOhms", 80),
        e51("r-g2-51", "51", 7.0, "secondaryAmps"),
        e51vc("r-g2-51v", "51V", 3.5, "secondaryAmps", 80.0, "secondaryVoltsLineToLine"),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-t-l1", "R-T-L1", -520, 360, "ct-t-l1", "vt-g1", [
        e21("r-t-l1-21", "21", 9.0, "secondaryOhms", 80),
        e51("r-t-l1-51", "51", 6.5, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-uat", "R-UAT", -520, 560, "ct-uat", None, [
        e51("r-uat-51", "51", 4.5, "secondaryAmps"),
    ], SETTINGS, DATE, model="Overcurrent protection")
    p.relay("r-t-h", "R-T-H", 520, 260, "ct-t-h", "vt-hv", [
        e51("r-t-h-51", "51", 4.2, "secondaryAmps"),
    ], SETTINGS, DATE, model="Transformer protection")
    p.relay("r-line", "R-L1", 520, 160, "ct-line", "vt-hv", [
        e21("r-line-21", "21", 5.0, "secondaryOhms", 80),
        e67("r-line-67", "67", 4.0, "secondaryAmps"),
    ], SETTINGS, DATE, model="Line protection")
    return p


# --------------------------------------------------------------------------
# Mechanism cases written with the same helpers
# --------------------------------------------------------------------------
def mech_equal():
    """Settings that equal their limit (architecture 10.2): two 51V-C at
    75 % of a 13.8 kV generator bus, entered in volts and in percent, and a
    51 of the UAT at 150 % of the measured current."""
    p = Project("Mechanism plant: a setting equal to its limit")
    p.grid("grid", "Transmission system", 138, 0, 0)
    p.line("line1", "Line 1", 138, "6 mi", 0, 60)
    p.breaker("brk-l1", "52-L1", 0, 120)
    p.bus("bus-hv", "138 kV bus", 138, 0, 220)
    p.t2("gsu", "GSU", "gsu", 100, 138, 13.8, 60, z_xr(9.0, 35), 0, 320, vector="YNd1")
    p.bus("bus-gen", "Generator bus", 13.8, 0, 440)
    p.ct("ct-g1", "CT-G1", 4000, 0, 480, DRAWING)
    p.sync("g1", "Unit 1", 86, 0.85, 13.8, 70, 0, 560, CAPABILITY, CAP_DATE)
    p.ct("ct-uat", "CT-UAT", 600, 200, 480, DRAWING)
    p.t2("uat", "UAT", "uat", 7.5, 13.8, 4.16, 7.5, z_xr(6.5, 12), 200, 540, vector="Dyn1",
         measurement={"currentA": 280.0, "busKv": 13.8, "generatorMw": 70.0,
                      "reference": "Plant historian, UAT high-side current at full load",
                      "date": "2025-07-15"},
         associated=["g1"])
    p.bus("bus-aux", "4.16 kV auxiliary bus", 4.16, 200, 600)
    p.load("aux", "Unit auxiliaries", 6, 200, 660)
    p.vt("vt-gen", "VT-GEN", 14400, 120, -120, 440, DRAWING)
    p.chain("grid.t", "line1", "brk-l1", "bus-hv")
    p.wire("bus-hv", "gsu.hv")
    p.wire("gsu.lv", "bus-gen")
    p.chain("bus-gen", "ct-g1", "g1.t")
    p.chain("bus-gen", "ct-uat", "uat.hv")
    p.wire("uat.lv", "bus-aux")
    p.wire("bus-aux", "aux.t")
    p.wire("vt-gen.p", "bus-gen")
    p.relay("r-g1a", "R-G1A", -360, 480, "ct-g1", "vt-gen", [
        e51vc("r-g1a-51v", "51V", 3.5, "secondaryAmps", 86.25, "secondaryVoltsLineToLine",
              notes="Control voltage set at 75 % of 13.8 kV: 86.25 V at the relay."),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-g1b", "R-G1B", -360, 580, "ct-g1", "vt-gen", [
        e51vc("r-g1b-51v", "51V", 3.5, "secondaryAmps", 75.0, "percentOfNominal",
              notes="Control voltage set at 75 % of the nominal voltage of the relay."),
    ], SETTINGS, DATE, model="Generator protection")
    p.relay("r-uat", "R-UAT", 420, 540, "ct-uat", None, [
        e51("r-uat-51", "51", 3.5, "secondaryAmps",
            notes="Pickup set at 150 % of the measured current of 280 A."),
    ], SETTINGS, DATE, model="Overcurrent protection")
    return p


def mech_wrong_reach():
    """The 2x1 block of scope-f with the reach of the 21 of CTG1 chosen in
    the wrong configuration; the relays of the two combustion turbines
    alone."""
    p = scope_f(ctg1_reach=12.3,
                ctg1_note="Reach selected under Option 1b with both combustion turbines "
                          "in service.",
                facility="Mechanism plant: 2x1 combined cycle")
    keep = ("r-ctg1", "r-ctg2")
    dropped = [n["id"] for n in p.nodes
               if n["component"]["type"] == "relay" and n["id"] not in keep]
    p.nodes = [n for n in p.nodes if n["id"] not in dropped]
    p.edges = [e for e in p.edges if e["to"]["node"] not in dropped]
    return p


def mech_hybrid_simulated():
    """The hybrid plant of scope-h-hybrid-shared-bus with a field-forcing
    simulation: the relays that carry both types of generation, each with
    a result for the configuration with all units in service, a result
    for the storage alone, in which no synchronous unit ran, and a result
    without a configuration, which the user states to bound every other
    configuration (architecture 8.7 and 9.4)."""
    p = scope_h_shared()
    p.facility = "Mechanism plant: hybrid plant with a field-forcing simulation"
    keep = ("r-gsu-l", "r-gsu-h", "r-line")
    dropped = [n["id"] for n in p.nodes
               if n["component"]["type"] == "relay" and n["id"] not in keep]
    p.nodes = [n for n in p.nodes if n["id"] not in dropped]
    p.edges = [e for e in p.edges if e["to"]["node"] not in dropped]
    study, date = "Field-forcing study", "2025-10-06"
    before = "0.85 per unit at the remote end of Line 1 before field-forcing; values during field-forcing"
    both = "G1 at 50 MW and the battery storage at its capability, " + before
    alone = "G1 at 50 MW, the battery storage out of service, " + before
    # The storage alone: no synchronous unit ran, so the result holds no
    # Reactive Power of synchronous units and started from 0 MW of them
    # (architecture 8.7).
    storage = ("G1 out of service, the battery storage at its capability, 0.85 per unit at the remote "
               "end of Line 1; no synchronous unit in service and no field-forcing")
    bus = [simulation(46.0, 13.25, "generatorBus", 50, "remoteEndOfLine", study, date, both, "g1+bess"),
           simulation(0.0, 12.42, "generatorBus", 0, "remoteEndOfLine", study, date, storage, "bess"),
           simulation(48.0, 13.1, "generatorBus", 50, "remoteEndOfLine", study, date, alone, None)]
    high = [simulation(41.0, 121.4, "gsuHighSide", 50, "remoteEndOfLine", study, date, both, "g1+bess"),
            simulation(0.0, 118.2, "gsuHighSide", 0, "remoteEndOfLine", study, date, storage, "bess"),
            simulation(43.0, 120.6, "gsuHighSide", 50, "remoteEndOfLine", study, date, alone, None)]
    for node in p.nodes:
        if node["id"] not in keep:
            continue
        for element in node["component"]["elements"]:
            element["simulations"] = [dict(s) for s in (bus if node["id"] == "r-gsu-l" else high)]
    return p


PLANTS = {
    "scope-a-single-unit": scope_a,
    "scope-b-1x1-shared-bus": scope_b,
    "scope-c-1x1-separate-gsu": scope_c,
    "scope-d-common-hv-bus": scope_d,
    "scope-e-separate-interconnections": scope_e,
    "scope-f-2x1": scope_f,
    "scope-g-asynchronous-one-symbol": scope_g_one,
    "scope-g-asynchronous-by-feeder": scope_g_feeders,
    "scope-h-hybrid-shared-bus": scope_h_shared,
    "scope-h-hybrid-separate-gsu": scope_h_separate,
    "scope-three-winding-gsu-two-units": scope_three_winding,
    "m12-setting-equal-to-its-limit": mech_equal,
    "m14-reach-set-in-the-wrong-configuration": mech_wrong_reach,
    "m16-hybrid-pairs-with-a-simulated-option": mech_hybrid_simulated,
}
