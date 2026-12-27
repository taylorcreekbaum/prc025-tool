"""Writes cases that are an existing hand-kept case with one input changed.
The project of the base case is read from its file; the changed input, the
title, the notes and every number stated for the variant are formed here.

    python3 -I gen.py <checkout>

Cases written (docs/architecture.md, section 6, rule 5; 8.5; 11.3, item 1):

- v04-parallel-gsu-ratios-0-43-percent-apart
- v04-parallel-gsu-ratios-equal-within-one-part-in-a-million
- v04-parallel-gsu-ratios-just-apart

and, beside v21-negative-offset (docs/architecture.md, 19.3, item 4, and
12.2):

- v21-polygon-that-encloses-no-area
"""
import copy
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "mechanism"))
import lib  # noqa: E402

ROOT = sys.argv[1]
CASES = os.path.join(ROOT, "crates", "engine", "tests", "fixtures", "cases")
RATIO_EQUAL_WITHIN = 1e-6  # rules 11.3, item 1


def base(name):
    with open(os.path.join(CASES, name + ".json"), encoding="utf-8") as source:
        return json.load(source)


def write(case):
    for key in ("title", "notes", "source"):
        assert "@" not in case[key] and "engineer" not in case[key].lower(), key
    with open(os.path.join(CASES, case["id"] + ".json"), "w", encoding="utf-8") as out:
        json.dump(case, out, indent=2, ensure_ascii=False)
        out.write("\n")
    print("wrote", case["id"])


def component(case, node_id):
    return next(n["component"] for n in case["project"]["nodes"] if n["id"] == node_id)


def ratios(case, t2_kv):
    """The in-service ratios of T1 and T2 (rules 8.5, item 2) and whether
    they are equal by the one comparison of ratios (rules 11.3, item 1)."""
    t1, t2 = component(case, "t1"), component(case, "t2")
    t2["detc"]["inServiceKv"] = t2_kv
    a = t1["lvKv"] / t1["detc"]["inServiceKv"]
    b = t2["lvKv"] / t2["detc"]["inServiceKv"]
    apart = abs(a - b) / max(a, b)
    return a, b, apart, apart <= RATIO_EQUAL_WITHIN


def different(case_id, t2_kv, title, lead, digits=7):
    """T2 on another tap than T1: NotSupported, parallel-gsu. The expected
    block is that of v04-parallel-gsu-different-taps, which states no
    number."""
    case = copy.deepcopy(base("v04-parallel-gsu-different-taps"))
    a, b, apart, equal = ratios(case, t2_kv)
    assert not equal
    case["id"] = case_id
    case["title"] = title
    case["source"] = ("architecture 6, rule 5 (in-service ratios different), 8.5 and 11.3, item 1; "
                      "the plant of v04-parallel-gsu-different-taps")
    case["notes"] = (
        f"{lead} The in-service ratios are {a:.{digits}f} and {b:.{digits}f}; they differ by "
        f"{apart:.2e} of the larger. Two ratios are equal only when they differ by no more than one part in a "
        "million of the larger (architecture 11.3, item 1), so these differ. Two transformers of role "
        "gsu serve the generator zone and their in-service ratios differ (architecture 6, rule 5): no "
        "voltage is referred through a ratio the tool had to pick. RG (CT-G, at the unit: row 8, "
        "syncGenerator) is NotSupported with the reason parallel-gsu; every option is notAvailable and "
        "parallel-flow-not-determined is not raised. RT (CT-T1) is on one of the two transformers: its "
        "cut does not split (architecture 5.3, case 2): NotSupported with the reason parallel-paths, "
        "without a class.")
    write(case)


def equal_within():
    """T2 within one part in a million of T1: the ratios are equal, the
    options that need only the ratio are evaluated. The limit of Option 2a
    is calculated here with the smallest ratio (rules 8.5, item 2)."""
    case = copy.deepcopy(base("v04-parallel-gsu-transformers"))
    t2_kv = 346.5003
    a, b, apart, equal = ratios(case, t2_kv)
    assert equal and a != b
    g1 = component(case, "g1")
    unit = {"_id": "g1", "nameplateMva": g1["nameplateMva"], "ratedPf": g1["ratedPf"],
            "grossMwReported": g1["grossMwReported"], "electedMw": g1["electedMw"]}
    s_c = lib.sync_criterion([unit], {"g1": lib.mw_basis(unit)}, 1.50)
    nominal = component(case, "bus-h")["nominalKv"]
    limits = {ratio: lib.current_limit(s_c, 0.95 * nominal * ratio) for ratio in (a, b)}
    limit = lib.r_apri(limits[min(a, b)])
    # The two ratios give the same limit at the printed decimals.
    assert lib.r_apri(limits[a]) == lib.r_apri(limits[b]) == limit
    assert limit == int(limit)
    option = case["expected"]["elements"]["rg-51"]["options"]["2a"]
    assert option["limit"] == int(limit), (option["limit"], limit)
    option["limit"] = int(limit)
    v_kv = lib.r_kv(0.95 * nominal * min(a, b))
    case["id"] = "v04-parallel-gsu-ratios-equal-within-one-part-in-a-million"
    case["title"] = ("Two GSU transformers in parallel whose in-service ratios differ by less than one "
                     "part in a million: the ratios are equal")
    case["source"] = ("architecture 6, rule 5 (in-service ratios equal), 8.5 and 11.3, item 1; the plant "
                      "of v04-parallel-gsu-transformers")
    case["notes"] = (
        f"T1 is in service at {component(case, 't1')['detc']['inServiceKv']} kV and T2 at {t2_kv} kV. The "
        f"in-service ratios are {a:.9f} and {b:.9f}; they differ by {apart:.2e} of the larger, which is "
        "not more than one part in a million: the ratios are equal (architecture 11.3, item 1). RG (CT-G, "
        "at the unit: row 8, syncGenerator): the options that need only the ratio are evaluated, with "
        "the smallest of the ratios, which gives the lowest voltage (architecture 8.5). Option 2a = "
        f"{int(limit)} A at {v_kv:.3f} kV, which the pickup of 43500 A meets: Compliant. The other ratio "
        "gives the same limit at the printed decimals. Option 2b, whose voltage is calculated from the "
        "flow through the transformer, is notAvailable, and parallel-flow-not-determined (Warning) says "
        "why; Option 2c is missingInputs, because no simulation result is entered. RT (CT-T1) is on one "
        "of the two transformers: its cut does not split (architecture 5.3, case 2): NotSupported with "
        "the reason parallel-paths.")
    write(case)


def polygons():
    """Polygons that are no characteristic: refused at function.polygon,
    the element Incomplete. The expected block of each element is that of
    the refused elements of v21-negative-offset, at another field."""
    case = copy.deepcopy(base("v21-negative-offset"))
    refused = case["expected"]["elements"]["r1-21-negative-reverse-offset"]
    assert refused["diagnosticsAt"] == {"value-out-of-range": ["function.offset"]}
    refused["diagnosticsAt"] = {"value-out-of-range": ["function.polygon"]}
    shapes = [
        ("r1-21-two-points", [(-1, -1), (4, 8)]),
        ("r1-21-three-points-in-line", [(-1, -1), (2, 2), (5, 5)]),
        ("r1-21-edges-cross", [(-2, -1), (6, 8), (6, -1), (-2, 8)]),
        ("r1-21-corner-on-another-edge", [(0, 0), (8, 0), (8, 8), (4, 0), (0, 8)]),
        ("r1-21-edge-on-another-edge", [(-2, -1), (6, -1), (6, 8), (2, -1)]),
    ]
    for _, points in shapes:
        assert not simple_with_area(points)
    # The other side of the rule, held here and not stated in the case: a
    # plain four-sided figure passes the same test.
    assert simple_with_area([(-2, -1), (6, -1), (6, 8), (-2, 8)])
    assert simple_with_area([(0, 0), (4, 0), (0, 3)])
    assert simple_with_area([(0, 0), (8, 0), (8, 8), (4, 2), (0, 8)])
    relay = component(case, "r1")
    relay["elements"] = [
        {"id": id_, "label": id_,
         "function": {"type": "distance", "shape": "polygon", "unit": "secondaryOhms",
                      "polygon": [{"r": float(r), "x": float(x)} for r, x in points]},
         "currentInputs": [], "voltageInput": "v", "direction": "towardTransmission"}
        for id_, points in shapes]
    case["expected"]["elements"] = {id_: copy.deepcopy(refused) for id_, _ in shapes}
    case["id"] = "v21-polygon-that-encloses-no-area"
    case["title"] = ("A polygon that is no closed figure with an area is out of range: two points, points in "
                     "one line, edges that cross, touch or lie on each other")
    case["source"] = ("architecture 19.3, item 4 (rule of the polygon), 12.2 and 18 (scope rule 1a); the "
                      "arrangement of v21-negative-offset")
    case["notes"] = (
        "Five distance elements of shape polygon on the arrangement of the standard's Option 1a example. A "
        "polygon has at least three points, its points enclose an area, and no two of its edges cross, "
        "touch or lie on each other; neighbouring edges meet in their corner only (architecture 19.3, item "
        "4). None of the five is such a figure: two points; three points in one line; four points whose "
        "edges cross; five points of which one corner lies on another edge; four points of which one edge "
        "lies on another. The tool does not repair such a figure and does not test a part of it: "
        "value-out-of-range at function.polygon, an Error on a value of the characteristic that every "
        "option of the element reads (architecture 18, scope rule 1a), and each element is Incomplete with "
        "the code model-error. No reach is reported and no option is calculated.")
    write(case)


def simple_with_area(points):
    """True when the points are the corners of a closed figure with an
    area whose edges meet in their corners only (exact for whole numbers)."""
    def turn(a, b, c):
        return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])

    def on(a, b, c):
        return (turn(a, b, c) == 0 and min(a[0], b[0]) <= c[0] <= max(a[0], b[0])
                and min(a[1], b[1]) <= c[1] <= max(a[1], b[1]))

    n = len(points)
    if n < 3:
        return False
    if sum(turn(points[0], points[i], points[i + 1]) for i in range(1, n - 1)) == 0:
        return False
    edges = [(points[i], points[(i + 1) % n]) for i in range(n)]
    for i in range(n):
        for j in range(i + 1, n):
            (a, b), (c, d) = edges[i], edges[j]
            neighbours = j == i + 1 or (i == 0 and j == n - 1)
            if neighbours:
                # They share one corner; the far end of neither lies on the other.
                shared = b if j == i + 1 else a
                far_first = a if shared == b else b
                far_second = d if shared == c else c
                if shared in (far_first, far_second):
                    return False
                if on(a, b, far_second) or on(c, d, far_first):
                    return False
                continue
            d1, d2, d3, d4 = turn(c, d, a), turn(c, d, b), turn(a, b, c), turn(a, b, d)
            if ((d1 > 0) != (d2 > 0) and d1 != 0 and d2 != 0
                    and (d3 > 0) != (d4 > 0) and d3 != 0 and d4 != 0):
                return False
            if on(c, d, a) or on(c, d, b) or on(a, b, c) or on(a, b, d):
                return False
    return True


if __name__ == "__main__":
    polygons()
    different("v04-parallel-gsu-ratios-0-43-percent-apart", 345.0,
              "Two GSU transformers in parallel whose in-service ratios are 0.43 % apart: not supported",
              "T1 is in service at 346.5 kV and T2 at 345.0 kV. An earlier rule shared the flow between "
              "parallel GSU transformers whose ratios agreed within 0.5 %; that rule is removed (point "
              "45 of architecture 23), and this case tells the two rules apart.")
    equal_within()
    different("v04-parallel-gsu-ratios-just-apart", 346.5004,
              "Two GSU transformers in parallel whose in-service ratios differ by just more than one "
              "part in a million: not supported",
              "T1 is in service at 346.5 kV and T2 at 346.5004 kV, the first value at four decimals of a "
              "kilovolt beyond the bound of the comparison.", digits=9)
