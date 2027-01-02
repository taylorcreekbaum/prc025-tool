"""Prints the limits of the named plants; writes nothing.
    python3 -I report.py <checkout> name [name ...]"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rules
from gen import orders, expected_of
from plants import PLANTS
rules.STRICT = False
register, inputs = orders(sys.argv[1])
for name in sys.argv[2:] or PLANTS:
    print(name)
    expected = expected_of(PLANTS[name]().json(), register, inputs, True)
    print("   summary", {k: v for k, v in expected["summary"].items() if v},
          "TIES", sorted(set(rules.TIES)))
    rules.TIES.clear()
