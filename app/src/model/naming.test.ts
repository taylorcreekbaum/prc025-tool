import { describe, expect, it } from "vitest";
import { DEFAULTS, emptyProject, node, place } from "../test/fixtures";
import { COMPONENT_TYPES, type ComponentType } from "./catalog";
import { nextName, takenNames } from "./naming";
import { pasteClip, copyElements } from "./ops";

describe("automatic names", () => {
  it("numbers each kind from 1 with its prefix", () => {
    const expected: Record<ComponentType, string> = {
      bus: "BUS1",
      grid: "GRID1",
      syncGenerator: "G1",
      asyncResource: "IBR1",
      transformer2W: "T1",
      transformer3W: "T1",
      line: "L1",
      breaker: "52-1",
      ct: "CT1",
      vt: "VT1",
      relay: "R1",
      reactiveDevice: "C1",
      load: "LD1",
    };
    for (const type of COMPONENT_TYPES) expect(nextName(type, new Set())).toBe(expected[type]);
  });

  it("counts up as components are placed", () => {
    let p = emptyProject();
    const names: string[] = [];
    for (let i = 0; i < 3; i++) {
      const placed = place(p, "breaker", { x: 100 * i, y: 500 });
      p = placed.project;
      names.push(placed.node.name);
    }
    expect(names).toEqual(["52-1", "52-2", "52-3"]);
    expect(DEFAULTS).toHaveLength(13);
  });

  it("shares one sequence between two- and three-winding transformers", () => {
    let p = emptyProject();
    const first = place(p, "transformer2W", { x: 0, y: 0 });
    p = first.project;
    const second = place(p, "transformer3W", { x: 300, y: 0 });
    p = second.project;
    const third = place(p, "transformer2W", { x: 600, y: 0 });
    expect([first.node.name, second.node.name, third.node.name]).toEqual(["T1", "T2", "T3"]);
  });

  it("uses the lowest free number", () => {
    const taken = takenNames([node("a", "syncGenerator", 0, 0, { name: "G1" }), node("b", "syncGenerator", 0, 0, { name: "G3" })]);
    expect(nextName("syncGenerator", taken)).toBe("G2");
    expect(nextName("syncGenerator", taken)).toBe("G4");
  });

  it("ignores names the user typed that do not follow the pattern", () => {
    const taken = takenNames([node("a", "breaker", 0, 0, { name: "52-G" }), node("b", "breaker", 0, 0, { name: "52-2" })]);
    expect(nextName("breaker", taken)).toBe("52-1");
    expect(nextName("breaker", taken)).toBe("52-3");
  });

  it("gives pasted components the next free numbers", () => {
    const g1 = node("g1", "syncGenerator", 0, 0, { name: "G1" });
    const g2 = node("g2", "syncGenerator", 100, 0, { name: "G2" });
    const p = { ...emptyProject(), nodes: [g1, g2] };
    const clip = copyElements(p, new Set(["g1", "g2"]));
    const pasted = pasteClip(p, clip!, { x: 20, y: 20 });
    expect(pasted.project.nodes.map((n) => n.name)).toEqual(["G1", "G2", "G3", "G4"]);
  });
});
