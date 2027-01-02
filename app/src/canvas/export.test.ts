import { describe, expect, it } from "vitest";
import type { AsyncTechnology, Component, Node, ReactiveKind } from "../engine/bindings";
import { ASYNC_TECHNOLOGY_LABELS, COMPONENT_TYPES, REACTIVE_KIND_LABELS, type ComponentType } from "../model/catalog";
import { edge, element, emptyProject, node, project } from "../test/fixtures";
import { wirePolyline } from "../model/routing";
import { pathData } from "../model/geometry";
import { diagramSvg, EXPORT_MARGIN } from "./export";

describe("the diagram as a standalone SVG", () => {
  const bus = node("bus", "bus", 0, 0, { name: "BUS-1" });
  const gen = node("g", "syncGenerator", 80, 120, { name: "G1 & <Unit 1>" });
  const relay = node("r", "relay", 300, 100, { name: "R1" });
  const ct = node("ct", "ct", 90, 40, { name: "CT1" });
  const plant = project(
    [bus, gen, relay, ct],
    [edge("p1", ["ct", "a"], ["bus", "p0"]), edge("p2", ["ct", "b"], ["g", "t"]), edge("s1", ["ct", "s"], ["r", "i"], "signal")],
  );

  it("is one well-formed SVG document with its own styles and no reference to the application", () => {
    const { svg, width, height } = diagramSvg(plant);
    expect(svg.startsWith('<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg"')).toBe(true);
    expect(svg.trimEnd().endsWith("</svg>")).toBe(true);
    expect(svg).toContain("<style>");
    expect(svg).not.toContain("var(--");
    expect(svg).not.toMatch(/href=|url\(/);
    expect(width).toBeGreaterThan(300);
    expect(height).toBeGreaterThan(100);
    // Every opening tag has its close: a crude but sufficient check of what the renderer wrote.
    const opened = (svg.match(/<(svg|g|text|tspan|style)\b/g) ?? []).length;
    const closed = (svg.match(/<\/(svg|g|text|tspan|style)>/g) ?? []).length;
    expect(opened).toBe(closed);
  });

  it("draws every component, every wire on its routed path, and every name", () => {
    const { svg } = diagramSvg(plant);
    expect((svg.match(/class="sym"/g) ?? []).length).toBe(4);
    for (const wire of plant.edges) {
      expect(svg).toContain(`d="${pathData(wirePolyline(plant.nodes, wire)!)}"`);
    }
    expect((svg.match(/class="wire wire-signal"/g) ?? []).length).toBe(1);
    expect(svg).toContain(">BUS-1<");
    expect(svg).toContain(">R1<");
    // Text is escaped.
    expect(svg).toContain("G1 &amp; &lt;Unit 1&gt;");
  });

  it("styles every class its markup uses, for every kind of component in every variant", () => {
    // A symbol drawn with a class the document does not style would be
    // painted with the SVG defaults (filled black) outside the application.
    const variants: Node[] = [];
    let x = 0;
    const add = (type: ComponentType, change: (component: Component) => Component = (c) => c) => {
      for (const rotation of [0, 90] as const) {
        const placed = node(`n${variants.length}`, type, x, 0, { rotation });
        variants.push({ ...placed, component: change(placed.component) });
        x += 200;
      }
    };
    for (const type of COMPONENT_TYPES) add(type);
    add("breaker", (c) => (c.type === "breaker" ? { ...c, normallyOpen: true } : c));
    add("breaker", (c) =>
      c.type === "breaker"
        ? {
            ...c,
            tripUnit: {
              manufacturer: "",
              model: "",
              settingsReference: "",
              settingsDate: "",
              sensorA: null,
              plugA: null,
              longTimePickupA: null,
              nonAdjustable: false,
              elements: [],
            },
          }
        : c,
    );
    for (const technology of Object.keys(ASYNC_TECHNOLOGY_LABELS) as AsyncTechnology[]) {
      add("asyncResource", (c) => (c.type === "asyncResource" ? { ...c, technology } : c));
    }
    for (const kind of Object.keys(REACTIVE_KIND_LABELS) as ReactiveKind[]) {
      add("reactiveDevice", (c) => (c.type === "reactiveDevice" ? { ...c, kind } : c));
    }
    add("relay", (c) => (c.type === "relay" ? { ...c, elements: [element("a"), element("b"), element("c")] } : c));

    const first = (type: ComponentType) => variants.find((variant) => variant.component.type === type)!.id;
    const { svg } = diagramSvg(
      project(variants, [
        edge("p", [first("bus"), "p0"], [first("grid"), "t"]),
        edge("s", [first("ct"), "s"], [first("relay"), "i"], "signal"),
      ]),
    );
    expect((svg.match(/class="sym"/g) ?? []).length).toBe(variants.length);
    const style = /<style>([^<]*)<\/style>/.exec(svg)?.[1] ?? "";
    const styled = new Set([...style.matchAll(/\.([A-Za-z][\w-]*)/g)].map((match) => match[1]));
    const used = new Set(
      [...svg.matchAll(/class="([^"]*)"/g)].flatMap((match) => (match[1] ?? "").split(/\s+/)).filter((name) => name !== ""),
    );
    expect(used.size).toBeGreaterThan(8);
    expect([...used].filter((name) => !styled.has(name))).toEqual([]);
    // And nothing that only the application could resolve.
    expect(svg).not.toContain("var(--");
    expect(svg).not.toContain("currentcolor;fill:var");
  });

  it("frames the drawing with a margin, wherever the diagram lies", () => {
    const far = project([node("g", "syncGenerator", 5000, -3000, { name: "" })]);
    const { svg, width, height } = diagramSvg(far);
    expect(svg).toContain(`viewBox="${5000 - EXPORT_MARGIN} ${-3000 - EXPORT_MARGIN} ${width} ${height}"`);
    expect(width).toBe(40 + 2 * EXPORT_MARGIN);
    const empty = diagramSvg(emptyProject());
    expect(empty.width).toBe(2 * EXPORT_MARGIN);
    expect(empty.svg).toContain("</svg>");
  });
});
