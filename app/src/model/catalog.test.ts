import { describe, expect, it } from "vitest";
import type { Component } from "../engine/bindings";
import { defaultComponent, element } from "../test/fixtures";
import {
  CATALOG,
  COMPONENT_TYPES,
  PALETTE,
  RELAY_NUMBERS_IN_SYMBOL,
  relayMakerLine,
  catalogEntry,
  deviceNumbers,
  summaryLines,
} from "./catalog";
import { formatNumber } from "./format";

/** Ports exactly as documented on the Component enum in crates/engine/src/model.rs. */
const DOCUMENTED_PORTS: Record<string, string[]> = {
  bus: [],
  grid: ["t"],
  syncGenerator: ["t"],
  asyncResource: ["t"],
  reactiveDevice: ["t"],
  load: ["t"],
  transformer2W: ["hv", "lv"],
  transformer3W: ["w1", "w2", "w3"],
  line: ["a", "b"],
  breaker: ["a", "b"],
  ct: ["a", "b", "s"],
  vt: ["p", "s"],
  relay: ["i", "v"],
};

describe("catalogue", () => {
  it("has an entry for each of the 13 component types", () => {
    expect(COMPONENT_TYPES).toHaveLength(13);
    expect([...COMPONENT_TYPES].sort()).toEqual(Object.keys(DOCUMENTED_PORTS).sort());
    for (const type of COMPONENT_TYPES) expect(CATALOG[type].type).toBe(type);
  });

  it("puts every type in the palette exactly once, in the specified groups", () => {
    const all = PALETTE.flatMap((group) => group.types);
    expect([...all].sort()).toEqual([...COMPONENT_TYPES].sort());
    expect(PALETTE.map((group) => group.label)).toEqual([
      "Sources",
      "Network",
      "Loads and compensation",
      "Instrument transformers",
      "Protection",
    ]);
    expect(PALETTE[0]?.types).toEqual(["grid", "syncGenerator", "asyncResource"]);
    expect(PALETTE[1]?.types).toEqual(["bus", "line", "transformer2W", "transformer3W", "breaker"]);
    expect(PALETTE[2]?.types).toEqual(["load", "reactiveDevice"]);
    expect(PALETTE[3]?.types).toEqual(["ct", "vt"]);
    expect(PALETTE[4]?.types).toEqual(["relay"]);
    for (const group of PALETTE) for (const type of group.types) expect(CATALOG[type].group).toBe(group.id);
  });

  it("uses the port ids documented in model.rs", () => {
    for (const type of COMPONENT_TYPES) {
      expect(catalogEntry(type).ports.map((port) => port.id)).toEqual(DOCUMENTED_PORTS[type]);
    }
  });

  it("has the right port kinds", () => {
    const kinds = (type: keyof typeof CATALOG) =>
      Object.fromEntries(catalogEntry(type).ports.map((port) => [port.id, port.kind]));
    expect(kinds("ct")).toEqual({ a: "power", b: "power", s: "signal" });
    expect(kinds("vt")).toEqual({ p: "power", s: "signal" });
    expect(kinds("relay")).toEqual({ i: "signal", v: "signal" });
    expect(kinds("transformer3W")).toEqual({ w1: "power", w2: "power", w3: "power" });
  });

  it("keeps sizes and ports on the 10 px grid, ports on the symbol edge", () => {
    for (const type of COMPONENT_TYPES) {
      const entry = catalogEntry(type);
      expect(entry.size.w % 10).toBe(0);
      expect(entry.size.h % 10).toBe(0);
      // Rotation about the centre keeps the corner on the grid only when
      // width and height differ by a multiple of 20.
      if (!entry.busZone) expect(Math.abs(entry.size.w - entry.size.h) % 20).toBe(0);
      for (const port of entry.ports) {
        expect(port.x % 10).toBe(0);
        expect(port.y % 10).toBe(0);
        const onEdge = {
          top: port.y === 0,
          bottom: port.y === entry.size.h,
          left: port.x === 0,
          right: port.x === entry.size.w,
        }[port.side];
        expect(onEdge, `${type}.${port.id}`).toBe(true);
      }
    }
  });

  it("marks the two-terminal series devices", () => {
    const series = COMPONENT_TYPES.filter((type) => catalogEntry(type).series).sort();
    expect(series).toEqual(["breaker", "ct", "line", "transformer2W"]);
    expect(CATALOG.transformer2W.series).toEqual(["hv", "lv"]);
  });

  it("uses the specified name prefixes", () => {
    expect(Object.fromEntries(COMPONENT_TYPES.map((type) => [type, catalogEntry(type).prefix]))).toEqual({
      bus: "BUS",
      grid: "GRID",
      syncGenerator: "G",
      asyncResource: "IBR",
      transformer2W: "T",
      transformer3W: "T",
      line: "L",
      breaker: "52-",
      ct: "CT",
      vt: "VT",
      relay: "R",
      reactiveDevice: "C",
      load: "LD",
    });
  });
});

describe("summary lines", () => {
  it("shows nothing for values that are not entered", () => {
    expect(summaryLines(defaultComponent("bus"))).toEqual([]);
    expect(summaryLines(defaultComponent("grid"))).toEqual([]);
    expect(summaryLines(defaultComponent("syncGenerator"))).toEqual([]);
    expect(summaryLines(defaultComponent("ct"))).toEqual([]);
    expect(summaryLines(defaultComponent("vt"))).toEqual([]);
    expect(summaryLines(defaultComponent("load"))).toEqual([]);
    expect(summaryLines(defaultComponent("line"))).toEqual([]);
    expect(summaryLines(defaultComponent("breaker"))).toEqual([]);
    expect(summaryLines(defaultComponent("relay"))).toEqual([]);
    expect(summaryLines({ ...defaultComponent("load"), mva: 0 })).toEqual([]);
  });

  it("formats the examples from the specification", () => {
    expect(
      summaryLines({ ...defaultComponent("syncGenerator"), nameplateMva: 903, ratedKv: 22 })[0],
    ).toBe("903 MVA  22 kV");
    expect(summaryLines({ ...defaultComponent("ct"), primaryA: 25000, secondaryA: 5 })).toEqual(["25000/5 A"]);
    expect(summaryLines({ ...defaultComponent("bus"), nominalKv: 345 })).toEqual(["345 kV"]);
    expect(
      summaryLines({ ...defaultComponent("transformer2W"), maxMva: 903, hvKv: 345, lvKv: 22, zPercent: 12.14 }),
    ).toEqual(["903 MVA  345/22 kV", "GSU  Z 12.14 %"]);
  });

  it("never returns more than two lines (a multifunction relay adds its device numbers, see below)", () => {
    const components: Component[] = [
      { ...defaultComponent("syncGenerator"), nameplateMva: 903, ratedKv: 22, ratedPf: 0.85, grossMwReported: 767.6 },
      { ...defaultComponent("asyncResource"), unitMva: 2.5, unitCount: 40, ratedKv: 0.69 },
      { ...defaultComponent("relay"), manufacturer: "SEL", model: "300G", elements: [element("a")] },
    ];
    for (const component of components) expect(summaryLines(component).length).toBeLessThanOrEqual(2);
    expect(summaryLines(components[1] as Component)).toEqual(["40 x 2.5 MVA  0.69 kV", "Solar PV"]);
    expect(summaryLines(components[2] as Component)).toEqual(["SEL  300G", "1 element"]);
  });
});

describe("relay device numbers", () => {
  const elements = (() => {
    return [
      element("a", { function: { type: "voltageRestrained", pickup: null, unit: "secondaryAmps", fullRestraintVoltage: null, voltageUnit: "secondaryVoltsLineToLine", minimumMultiplier: 0.25, curve: null } }),
      element("b", { function: { type: "overcurrent", kind: "instantaneous50", pickup: null, unit: "secondaryAmps", curve: null } }),
      element("c", { function: { type: "distance", shape: "mho", reach: null, reverseOffset: null, resistiveReach: null, unit: "secondaryOhms", mtaDeg: null, lensAngleDeg: null, loadEncroachment: null, blinders: null } }),
      element("d", { function: { type: "overcurrent", kind: "time51", pickup: null, unit: "secondaryAmps", curve: null } }),
      element("e", { function: { type: "overcurrent", kind: "directionalTime67", pickup: null, unit: "secondaryAmps", curve: null } }),
      element("f", { function: { type: "distance", shape: "mho", reach: null, reverseOffset: null, resistiveReach: null, unit: "secondaryOhms", mtaDeg: null, lensAngleDeg: null, loadEncroachment: null, blinders: null } }),
      element("g", { enabled: false, function: { type: "voltageControlled", pickup: null, unit: "secondaryAmps", controlVoltage: null, voltageUnit: "secondaryVoltsLineToLine", curve: null } }),
    ];
  })();

  it("lists the function numbers of enabled elements once each, in order", () => {
    expect(deviceNumbers(elements)).toEqual(["21", "50", "51", "51V", "67"]);
    expect(deviceNumbers([])).toEqual([]);
    expect(deviceNumbers(elements.slice(6))).toEqual([]);
  });
});

describe("a relay with more functions than its circle can show", () => {
  it("lists its device numbers beside the symbol, and only then", () => {
    const relay = { ...defaultComponent("relay"), manufacturer: "SEL", model: "300G" };
    const one = element("a");
    expect(summaryLines({ ...relay, elements: [one] })).toEqual(["SEL  300G", "1 element"]);
    const many = summaryLines({
      ...relay,
      elements: [
        element("b", { function: { type: "overcurrent", kind: "instantaneous50", pickup: null, unit: "secondaryAmps", curve: null } }),
        element("d", { function: { type: "overcurrent", kind: "time51", pickup: null, unit: "secondaryAmps", curve: null } }),
        element("e", { function: { type: "overcurrent", kind: "directionalTime67", pickup: null, unit: "secondaryAmps", curve: null } }),
        element("l", { function: { type: "overcurrent", kind: "tripUnitLongTime", pickup: null, unit: "secondaryAmps", curve: null } }),
      ],
    });
    expect(many).toEqual(["50 51 67 L", "SEL  300G", "4 elements"]);
    // Two numbers are written in the circle; from three on they are listed beside it.
    expect(RELAY_NUMBERS_IN_SYMBOL).toBe(2);
    const overcurrent = (id: string, kind: "instantaneous50" | "time51" | "directionalTime67") =>
      element(id, { function: { type: "overcurrent", kind, pickup: null, unit: "secondaryAmps", curve: null } });
    const two = [overcurrent("b", "instantaneous50"), overcurrent("d", "time51")];
    expect(summaryLines({ ...relay, elements: two })).toEqual(["SEL  300G", "2 elements"]);
    const three = [...two, overcurrent("e", "directionalTime67")];
    expect(summaryLines({ ...relay, elements: three })).toEqual(["50 51 67", "SEL  300G", "3 elements"]);
  });

  it("writes the model first when maker and model together are too long for the name tag", () => {
    expect(relayMakerLine("SEL", "300G")).toBe("SEL  300G");
    expect(relayMakerLine(" GE Multilin ", "745")).toBe("GE Multilin  745");
    expect(relayMakerLine("Schweitzer Engineering Laboratories", "SEL-700G1+")).toBe(
      "SEL-700G1+  Schweitzer Engineering Laboratories",
    );
    // One of the two alone is written as it is, however long.
    expect(relayMakerLine("Schweitzer Engineering Laboratories", "")).toBe("Schweitzer Engineering Laboratories");
    expect(relayMakerLine("", "")).toBeNull();
    const relay = { ...defaultComponent("relay"), manufacturer: "Schweitzer Engineering Laboratories", model: "SEL-700G1+" };
    expect(summaryLines(relay)).toEqual(["SEL-700G1+  Schweitzer Engineering Laboratories"]);
  });
});

describe("formatNumber", () => {
  it("is compact and never uses an exponent for everyday values", () => {
    expect(formatNumber(903)).toBe("903");
    expect(formatNumber(25000)).toBe("25000");
    expect(formatNumber(123456)).toBe("123456");
    expect(formatNumber(12.14)).toBe("12.14");
    expect(formatNumber(0.69)).toBe("0.69");
    expect(formatNumber(13.8)).toBe("13.8");
    expect(formatNumber(767.63)).toBe("767.6");
    expect(formatNumber(0)).toBe("0");
  });
});
