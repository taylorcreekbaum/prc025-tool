"""Operating configurations (docs/architecture.md, section 7), written from
the text of the rules: groups (item 3), states with their order, ids and
names (item 4), and the configurations of an element (item 8).

No change of the user is read: the scope fixtures hold none.
"""
import itertools


def unit_name(net, unit):
    return net.nodes[unit]["name"] or unit


def generate(net):
    """The groups of the project, each with its units and its states."""
    project = net.project
    assert project["operatingConfigurations"]["changes"] == []
    units = net.units()
    sync = [u for u in units if net.kind(u) == "syncGenerator"]
    asyn = [u for u in units if net.kind(u) == "asyncResource"]
    depends = {}
    for entry in project["operatingConfigurations"]["dependences"]:
        assert entry["unit"] in sync and all(o in sync for o in entry["runsOnlyWith"])
        depends[entry["unit"]] = list(entry["runsOnlyWith"])
    # Groups of synchronous units: joined by dependences, directly or
    # through further units.
    group_of = {u: {u} for u in sync}
    for unit, others in depends.items():
        for other in others:
            merged = group_of[unit] | group_of[other]
            for member in merged:
                group_of[member] = merged
    groups = []
    seen = set()
    for unit in units:
        if unit in seen:
            continue
        if unit in asyn:
            members = asyn
        else:
            members = [u for u in sync if u in group_of[unit]]
        seen.update(members)
        groups.append({"units": members, "asynchronous": unit in asyn})
    several = len(groups) > 1
    position = net.position
    for group in groups:
        members = group["units"]
        states = []
        if group["asynchronous"]:
            name = unit_name(net, members[0]) if len(members) == 1 else "Asynchronous resources"
            states.append({"inService": list(members), "name": name})
        else:
            sets = []
            for size in range(1, len(members) + 1):
                for chosen in itertools.combinations(members, size):
                    if all(any(o in chosen for o in depends[u]) for u in chosen if u in depends):
                        sets.append(list(chosen))
            # Order: without a unit that has a dependence first; then fewer
            # units; then by the positions of the units in the file.
            sets.sort(key=lambda s: (any(u in depends for u in s), len(s),
                                     [position[u] for u in s]))
            for chosen in sets:
                n = [u for u in chosen if u not in depends]
                m = [u for u in chosen if u in depends]
                names = " + ".join(unit_name(net, u) for u in chosen)
                if len(members) == 1:
                    name = unit_name(net, chosen[0])
                elif not m:
                    name = "Simple cycle " + names
                elif n:
                    name = f"{len(n)}x{len(m)}"
                else:
                    name = names
                states.append({"inService": chosen, "name": name,
                               "n": len(n), "m": len(m) if n and len(members) > 1 else 0})
        if several:
            names = (" + ".join(unit_name(net, u) for u in members)
                     if not (group["asynchronous"] and len(members) > 1)
                     else "Asynchronous resources")
            states.append({"inService": [], "name": names + " out of service", "out": True})
        group["states"] = states
    # "{n}x{m}" twice in the project: "{n}x{m} with" the n units.
    counted = [s for g in groups for s in g["states"] if s.get("m")]
    for state in counted:
        same = [o for o in counted if (o["n"], o["m"]) == (state["n"], state["m"])]
        if len(same) > 1:
            first = [u for u in state["inService"] if u not in depends]
            state["name"] = (f"{state['n']}x{state['m']} with "
                             + " + ".join(unit_name(net, u) for u in first))
    # Names told apart over the project, once.
    every = [s for g in groups for s in g["states"]]
    for state in every:
        if state.get("out"):
            continue
        if sum(1 for o in every if o["name"] == state["name"]) > 1:
            state["byUnits"] = " + ".join(unit_name(net, u) for u in state["inService"])
    for state in every:
        if "byUnits" in state:
            state["name"] = state.pop("byUnits")
    for group in groups:
        for state in group["states"]:
            if state.get("out"):
                state["id"] = "out:" + "+".join(group["units"])
            else:
                state["id"] = "+".join(state["inService"])
            state.pop("n", None)
            state.pop("m", None)
    return {"groups": groups, "depends": depends,
            "dependences": [{"unit": u, "runsOnlyWith": list(dict.fromkeys(o))}
                            for u, o in depends.items()]}


def element_configurations(net, generated, behind, relevant):
    """The configurations of an element with the units behind `behind` and
    the relevant units `relevant` (item 8), in their order."""
    position = net.position
    groups = [g for g in generated["groups"] if any(u in relevant for u in g["units"])]
    combos = []
    for index, states in enumerate(itertools.product(*[range(len(g["states"])) for g in groups])):
        chosen = [g["states"][i] for g, i in zip(groups, states)]
        in_service = [u for s in chosen for u in s["inService"]]
        of_r = sorted((u for u in in_service if u in relevant), key=lambda u: position[u])
        if not any(u in behind for u in in_service):
            continue
        with_units = [s for s in chosen if s["inService"]]
        combos.append({
            "id": "+".join(s["id"] for s in with_units),
            "name": "; ".join(s["name"] for s in with_units),
            "inService": of_r,
            "order": (-len(of_r), [position[u] for u in of_r], list(states)),
        })
    combos.sort(key=lambda c: c["order"])
    merged = []
    for combo in combos:
        for first in merged:
            if first["inService"] == combo["inService"]:
                first["alsoStandsFor"].append({"id": combo["id"], "name": combo["name"]})
                break
        else:
            merged.append({"id": combo["id"], "name": combo["name"],
                           "inService": combo["inService"], "alsoStandsFor": []})
    assert merged, "no configuration with a unit behind"
    return merged
