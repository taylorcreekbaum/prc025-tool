import { describe, expect, it } from "vitest";
import type { Component, ProtectionElement, RelayInput } from "../engine/bindings";
import { CATALOG as ENGINE_CATALOG, DEFAULTS, defaultComponent, element } from "../test/fixtures";
import {
  CATALOG,
  COMPONENT_TYPES,
  PALETTE,
  RELAY_NUMBERS_IN_SYMBOL,
  relayMakerLine,
  catalogEntry,
  deviceNumbers,
  portsOf,
  summaryLines,
} from "./catalog";
import { formatNumber } from "./format";
import { setEngineCatalog } from "./reference";

/**
 * Ports exactly as documented on the Component enum in
 * crates/engine/src/model/mod.rs. A relay has one signal port per input,
 * named by the id of the input: those of the engine's default relay here.
 */
const DOCUMENTED_PORTS: Record<string, string[]> = {
  bus: [],
  grid: ["t"],
  syncGenerator: ["t", "n"],
  asyncResource: ["t", "n"],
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
  it("has an entry for each component kind the engine has, and for no other", () => {
    expect(COMPONENT_TYPES).toHaveLength(13);
    expect([...COMPONENT_TYPES].sort()).toEqual(Object.keys(DOCUMENTED_PORTS).sort());
    expect([...COMPONENT_TYPES].sort()).toEqual(DEFAULTS.map((component) => component.type).sort());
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
      expect(portsOf(defaultComponent(type)).map((port) => port.id)).toEqual(DOCUMENTED_PORTS[type]);
    }
  });

  it("has the right port kinds", () => {
    const kinds = (type: keyof typeof CATALOG) =>
      Object.fromEntries(portsOf(defaultComponent(type)).map((port) => [port.id, port.kind]));
    expect(kinds("ct")).toEqual({ a: "power", b: "power", s: "signal" });
    expect(kinds("vt")).toEqual({ p: "power", s: "signal" });
    expect(kinds("relay")).toEqual({ i: "signal", v: "signal" });
    expect(kinds("transformer3W")).toEqual({ w1: "power", w2: "power", w3: "power" });
    expect(kinds("syncGenerator")).toEqual({ t: "power", n: "power" });
  });

  it("leaves the neutral end of a generating unit to the user: nothing is wired to it by dropping a component", () => {
    for (const type of ["syncGenerator", "asyncResource"] as const) {
      const ports = portsOf(defaultComponent(type));
      expect(ports.find((port) => port.id === "n")?.manual).toBe(true);
      expect(ports.find((port) => port.id === "t")?.manual).toBeUndefined();
    }
  });

  it("gives a relay one port per input, in places of their own, current inputs apart from voltage inputs", () => {
    const relay = defaultComponent("relay");
    const current = relay.inputs.find((input) => input.config.type === "current") as RelayInput;
    const voltage = relay.inputs.find((input) => input.config.type === "voltage") as RelayInput;
    const inputs: RelayInput[] = [
      current,
      { ...current, id: "i2", label: "IN" },
      { ...current, id: "i3", label: "" },
      voltage,
      { ...voltage, id: "v2", label: "VS" },
    ];
    const ports = portsOf({ ...relay, inputs });
    expect(ports.map((port) => [port.id, port.side, port.x, port.y])).toEqual([
      ["i", "right", 40, 10],
      ["i2", "right", 40, 20],
      ["i3", "right", 40, 30],
      ["v", "bottom", 10, 40],
      ["v2", "bottom", 30, 40],
    ]);
    expect(ports.every((port) => port.kind === "signal")).toBe(true);
    // The label says what the input takes, by the name the user gave it (its id when it has none).
    expect(ports.map((port) => port.label)).toEqual([
      "Current input I (from CT)",
      "Current input IN (from CT)",
      "Current input i3 (from CT)",
      "Voltage input V (from VT)",
      "Voltage input VS (from VT)",
    ]);
    // A fourth current input goes to the other side; a relay without inputs has no ports.
    const four = portsOf({ ...relay, inputs: [...inputs.slice(0, 3), { ...current, id: "i4" }] });
    expect(four.map((port) => [port.id, port.side, port.x, port.y])[3]).toEqual(["i4", "left", 0, 20]);
    expect(portsOf({ ...relay, inputs: [] })).toEqual([]);
  });

  it("keeps sizes and ports on the 10 px grid, ports on the symbol edge", () => {
    for (const type of COMPONENT_TYPES) {
      const entry = catalogEntry(type);
      expect(entry.size.w % 10).toBe(0);
      expect(entry.size.h % 10).toBe(0);
      // Rotation about the centre keeps the corner on the grid only when
      // width and height differ by a multiple of 20.
      if (!entry.busZone) expect(Math.abs(entry.size.w - entry.size.h) % 20).toBe(0);
      for (const port of portsOf(defaultComponent(type))) {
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
    const transformer = defaultComponent("transformer2W");
    const rated = { ...transformer, maxMva: 903, hvKv: 345, lvKv: 22 };
    expect(
      summaryLines({
        ...rated,
        role: "gsu",
        impedance: { baseMva: null, entry: { type: "zOnly", zPercent: 12.14, resistance: null } },
      }),
    ).toEqual(["903 MVA  345/22 kV", "GSU  Z 12.14 %"]);
    // The role is not entered in a new transformer: nothing stands in its place.
    expect(summaryLines(rated)).toEqual(["903 MVA  345/22 kV"]);
  });

  it("takes the unit of a value from the engine's description of its field, and types none itself", () => {
    const bus = { ...defaultComponent("bus"), nominalKv: 345 };
    try {
      // Before the engine has answered there is no unit to print.
      setEngineCatalog(null);
      expect(summaryLines(bus)).toEqual(["345"]);
      // The unit is whatever the engine prints beside the field.
      setEngineCatalog({
        ...ENGINE_CATALOG,
        fields: ENGINE_CATALOG.fields.map((field) =>
          field.scope === "node" && field.kind === "bus" && field.path === "component.nominalKv" ? { ...field, unit: "kilovolts" } : field,
        ),
      });
      expect(summaryLines(bus)).toEqual(["345 kilovolts"]);
    } finally {
      setEngineCatalog(ENGINE_CATALOG);
    }
  });

  it("never returns more than two lines (a multifunction relay adds its device numbers, see below)", () => {
    const components: Component[] = [
      { ...defaultComponent("syncGenerator"), nameplateMva: 903, ratedKv: 22, ratedPf: 0.85, grossMwReported: 767.6 },
      { ...defaultComponent("asyncResource"), unitMva: 2.5, unitCount: 40, ratedKv: 0.69 },
      { ...defaultComponent("relay"), manufacturer: "ERM", model: "300G", elements: [element("a")] },
    ];
    for (const component of components) expect(summaryLines(component).length).toBeLessThanOrEqual(2);
    expect(summaryLines(components[1] as Component)).toEqual(["40 x 2.5 MVA  0.69 kV", "Solar PV"]);
    expect(summaryLines(components[2] as Component)).toEqual(["ERM  300G", "1 element"]);
  });
});

/** A new element of one of the engine's templates. */
const made = (id: string, template: string, extra: Partial<ProtectionElement> = {}) => element(id, extra, template);

describe("relay device numbers", () => {
  const elements = [
    made("a", "voltageRestrained"),
    made("b", "instantaneous"),
    made("c", "distance"),
    made("d", "timeOvercurrent"),
    made("f", "distance"),
    made("g", "voltageControlled", { enabled: false }),
  ];

  it("lists the labels the engine gives the enabled elements once each, in order", () => {
    expect(deviceNumbers(elements)).toEqual(["21", "50", "51", "51V-R"]);
    expect(deviceNumbers([])).toEqual([]);
    expect(deviceNumbers(elements.slice(5))).toEqual([]);
    expect(deviceNumbers([made("g", "voltageControlled")])).toEqual(["51V-C"]);
  });

  it("has no label of its own: without the engine's templates nothing is written", () => {
    try {
      setEngineCatalog(null);
      expect(deviceNumbers(elements)).toEqual([]);
    } finally {
      setEngineCatalog(ENGINE_CATALOG);
    }
  });
});

describe("a relay with more functions than its circle can show", () => {
  it("lists its device numbers beside the symbol, and only then", () => {
    const relay = { ...defaultComponent("relay"), manufacturer: "ERM", model: "300G" };
    const one = element("a");
    expect(summaryLines({ ...relay, elements: [one] })).toEqual(["ERM  300G", "1 element"]);
    const many = summaryLines({
      ...relay,
      elements: [made("b", "instantaneous"), made("d", "timeOvercurrent"), made("e", "distance"), made("l", "tripUnitLongTime")],
    });
    expect(many).toEqual(["21 50 51 L", "ERM  300G", "4 elements"]);
    // Two numbers are written in the circle; from three on they are listed beside it.
    expect(RELAY_NUMBERS_IN_SYMBOL).toBe(2);
    const two = [made("b", "instantaneous"), made("d", "timeOvercurrent")];
    expect(summaryLines({ ...relay, elements: two })).toEqual(["ERM  300G", "2 elements"]);
    const three = [...two, made("e", "distance")];
    expect(summaryLines({ ...relay, elements: three })).toEqual(["21 50 51", "ERM  300G", "3 elements"]);
  });

  it("writes the model first when maker and model together are too long for the name tag", () => {
    expect(relayMakerLine("ERM", "300G")).toBe("ERM  300G");
    expect(relayMakerLine(" Relay Works ", "745")).toBe("Relay Works  745");
    expect(relayMakerLine("Example Relay Manufacturing Company", "ERM-700G1+")).toBe(
      "ERM-700G1+  Example Relay Manufacturing Company",
    );
    // One of the two alone is written as it is, however long.
    expect(relayMakerLine("Example Relay Manufacturing Company", "")).toBe("Example Relay Manufacturing Company");
    expect(relayMakerLine("", "")).toBeNull();
    const relay = { ...defaultComponent("relay"), manufacturer: "Example Relay Manufacturing Company", model: "ERM-700G1+" };
    expect(summaryLines(relay)).toEqual(["ERM-700G1+  Example Relay Manufacturing Company"]);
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
