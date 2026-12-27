"""Writes cases that are an existing hand-kept case with one input changed.
The project of the base case is read from its file; the changed input, the
title, the notes and every number stated for the variant are formed here.

    python3 -I gen.py <checkout>

Cases written (docs/architecture.md, section 6, rule 5; 8.5; 11.3, item 1):

- v04-parallel-gsu-ratios-0-43-percent-apart
- v04-parallel-gsu-ratios-equal-within-one-part-in-a-million
- v04-parallel-gsu-ratios-just-apart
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


if __name__ == "__main__":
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
