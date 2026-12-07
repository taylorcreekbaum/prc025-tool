import { describe, expect, it } from "vitest";
import { edge, emptyProject, node, project } from "../test/fixtures";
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
