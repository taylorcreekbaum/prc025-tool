"""Prints the outcomes of one element: python3 -I show.py <checkout> <fixture> <element>"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rules
rules.STRICT = False
import gen
from plants import PLANTS
register, inputs = gen.orders(sys.argv[1])
exp = gen.expected_of(PLANTS[sys.argv[2]]().json(), register, inputs)
for eid in sys.argv[3:]:
    e = exp["elements"][eid]
    print(eid, e["status"], e.get("statusCode"), "gov", e.get("governingOption"), e.get("governingBasis"), "R", e.get("relevantUnits"), "basis", len(e["basis"]))
    for o, r in e["options"].items():
        print("  ", o, {k: v for k, v in r.items() if k != "outcomes"})
        for oc in r.get("outcomes", []):
            print("      ", json.dumps(oc))
