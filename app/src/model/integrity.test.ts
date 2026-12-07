import { describe, expect, it } from "vitest";
import type { Node } from "../engine/bindings";
import { edge, element, node, project } from "../test/fixtures";
import { BUS_DEFAULT_LENGTH } from "./catalog";
import { checkProjectIntegrity } from "./integrity";

const sound = () =>
  project(
    [node("bus", "bus", 0, 0), node("g", "syncGenerator", 80, 100), node("cb", "breaker", 300, 100)],
    [edge("e1", ["g", "t"], ["bus", "p0"])],
  );

describe("structural check of a loaded project", () => {
  it("leaves a sound project alone: same object, nothing to report", () => {
    const p = sound();
    const report = checkProjectIntegrity(p);
    expect(report.project).toBe(p);
    expect(report.repairs).toEqual([]);
    expect(report.warnings).toEqual([]);
  });

  it("gives a second component with the same id a new one and keeps the wires on the first", () => {
    const p = sound();
    p.nodes.push(node("g", "load", 500, 500, { name: "LD-X" }));
    const report = checkProjectIntegrity(p);
    const ids = report.project.nodes.map((n) => n.id);
    expect(new Set(ids).size).toBe(4);
    expect(ids.slice(0, 3)).toEqual(["bus", "g", "cb"]);
    expect(report.project.nodes[1]?.component.type).toBe("syncGenerator");
    expect(report.project.edges).toEqual(p.edges);
    expect(report.repairs).toHaveLength(1);
    expect(report.repairs[0]).toMatch(/new id/);
    expect(report.repairs[0]).toContain("LD-X");
  });

  it("removes wires to components or terminals that do not exist", () => {
    const p = sound();
    p.edges.push(edge("e2", ["cb", "a"], ["nowhere", "t"]), edge("e3", ["cb", "nope"], ["g", "t"]));
    const report = checkProjectIntegrity(p);
    expect(report.project.edges.map((e) => e.id)).toEqual(["e1"]);
    expect(report.repairs.join(" ")).toMatch(/Removed 2 wires/);
  });

  it("renumbers a wire id used twice and corrects a wire kind that contradicts its terminals", () => {
    const p = project(
      [node("ct", "ct", 0, 0), node("r", "relay", 0, 200), node("g", "syncGenerator", 200, 0), node("cb", "breaker", 200, 200)],
      [
        edge("e1", ["ct", "s"], ["r", "i"], "power"), // secondary terminals: a signal wire
        edge("e1", ["g", "t"], ["cb", "a"], "power"),
      ],
    );
    const report = checkProjectIntegrity(p);
    const [first, second] = report.project.edges;
    expect(first).toMatchObject({ id: "e1", kind: "signal" });
    expect(second?.id).not.toBe("e1");
    expect(second?.kind).toBe("power");
    expect(report.repairs).toHaveLength(2);
  });

  it("puts right rotations, bus lengths and empty names", () => {
    const p = project([
      node("bus", "bus", 0, 0, { size: -5 }),
      node("g", "syncGenerator", 0, 100, { rotation: 45 as unknown as Node["rotation"] }),
      node("g2", "syncGenerator", 200, 100, { name: "" }),
      node("g3", "syncGenerator", 400, 100, { name: "  " }),
    ]);
    const report = checkProjectIntegrity(p);
    const [bus, g, g2, g3] = report.project.nodes;
    expect(bus?.size).toBe(BUS_DEFAULT_LENGTH);
    expect([0, 90, 180, 270]).toContain(g?.rotation);
    expect(g2?.name).toMatch(/\S/);
    expect(g3?.name).toMatch(/\S/);
    expect(new Set(report.project.nodes.map((n) => n.name)).size).toBe(4);
    expect(report.repairs).toHaveLength(3);
    // A bus without a stored length uses the default and is not "repaired".
    expect(checkProjectIntegrity(project([node("b", "bus", 0, 0, { size: null })])).repairs).toEqual([]);
  });

  it("clears references of protection elements to CTs and VTs that do not exist", () => {
    const relay = node("r", "relay", 0, 300);
    if (relay.component.type !== "relay") throw new Error("fixture");
    relay.component = { ...relay.component, elements: [element("el_1", { ct: "ct1", vt: "gone" })] };
    const report = checkProjectIntegrity(project([node("ct1", "ct", 0, 0), relay]));
    const checked = report.project.nodes[1]!;
    expect(checked.component.type === "relay" && checked.component.elements[0]).toMatchObject({ ct: "ct1", vt: null });
    expect(report.repairs).toHaveLength(1);
  });

  it("gives a protection element whose id is already used a new one, within a device and across devices", () => {
    const relay = node("r", "relay", 0, 300, { name: "R1" });
    const breaker = node("cb", "breaker", 200, 300, { name: "52-1" });
    if (relay.component.type !== "relay" || breaker.component.type !== "breaker") throw new Error("fixture");
    relay.component = {
      ...relay.component,
      elements: [element("el_a", { label: "21P" }), element("el_a", { label: "51" }), element("el_b", { label: "50" })],
    };
    breaker.component = {
      ...breaker.component,
      tripUnit: {
        manufacturer: "",
        model: "",
        settingsReference: "",
        sensorA: null,
        plugA: null,
        nonAdjustable: false,
        elements: [element("el_b", { label: "L" })],
      },
    };
    const report = checkProjectIntegrity(project([relay, breaker]));
    const [checkedRelay, checkedBreaker] = report.project.nodes;
    const relayElements = checkedRelay?.component.type === "relay" ? checkedRelay.component.elements : [];
    const tripElements =
      checkedBreaker?.component.type === "breaker" ? (checkedBreaker.component.tripUnit?.elements ?? []) : [];
    // The first holder of an id keeps it; everything else about the elements is as it was.
    expect(relayElements.map((e) => e.label)).toEqual(["21P", "51", "50"]);
    expect(relayElements[0]?.id).toBe("el_a");
    expect(relayElements[2]?.id).toBe("el_b");
    expect(tripElements.map((e) => e.label)).toEqual(["L"]);
    const ids = [...relayElements, ...tripElements].map((e) => e.id);
    expect(new Set(ids).size).toBe(4);
    expect(report.repairs).toEqual([
      "Gave a new id to 2 protection elements whose id was already used by another element (R1, 52-1).",
    ]);
    expect(checkProjectIntegrity(report.project).project).toBe(report.project);
  });

  it("reports, without changing them, repeated names, refused wires and stacked components", () => {
    const p = project(
      [
        node("g", "syncGenerator", 0, 0, { name: "G1" }),
        node("g2", "syncGenerator", 0, 0, { name: "G1" }),
        node("cb", "breaker", 200, 0),
      ],
      [edge("loop", ["cb", "a"], ["cb", "b"])],
    );
    const report = checkProjectIntegrity(p);
    expect(report.project).toBe(p);
    expect(report.repairs).toEqual([]);
    expect(report.warnings).toHaveLength(3);
    expect(report.warnings[0]).toContain("G1");
  });

  it("sets a file format version below the current one to the current one, and only when told what that is", () => {
    const old = { ...sound(), schemaVersion: 0 };
    expect(checkProjectIntegrity(old).project).toBe(old);
    const report = checkProjectIntegrity(old, 1);
    expect(report.project.schemaVersion).toBe(1);
    expect(report.project.nodes).toEqual(old.nodes);
    expect(report.project.edges).toEqual(old.edges);
    expect(report.repairs).toEqual(["Set the file format version to 1. The file said version 0; it was read as version 1."]);
    // The current version is left alone, and so is the object.
    const current = sound();
    expect(checkProjectIntegrity(current, current.schemaVersion).project).toBe(current);
    expect(checkProjectIntegrity(report.project, 1).repairs).toEqual([]);
  });

  it("is settled after one pass", () => {
    const p = sound();
    p.nodes.push(node("g", "load", 500, 500, { name: "" }));
    p.edges.push(edge("e1", ["cb", "a"], ["nowhere", "t"]));
    const once = checkProjectIntegrity(p);
    expect(once.repairs.length).toBeGreaterThan(0);
    const twice = checkProjectIntegrity(once.project);
    expect(twice.repairs).toEqual([]);
    expect(twice.project).toBe(once.project);
  });
});
