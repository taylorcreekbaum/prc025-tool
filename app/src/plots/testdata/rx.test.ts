// The test data follow the rules they quote (architecture 17.5 and 12.1).
// These tests check them against the sentences, not against the functions
// that built them.
import { describe, expect, it } from "vitest";
import type { RxPlot, RxPoint, RxShape } from "../../engine/bindings";
import { RX_ALL_PLOTS, RX_EDGE_PLOTS, RX_TEST_PLOTS, arcPoints, circlePoints, limitArc, rxTestPlot } from "./rx";

const magnitude = (point: RxPoint) => Math.hypot(point.r, point.x);
const angle = (point: RxPoint) => (Math.atan2(point.x, point.r) * 180) / Math.PI;
const shapesOf = (plot: RxPlot, role: RxShape["role"]) => plot.shapes.filter((shape) => shape.role === role);
const plotNamed = (name: string) => rxTestPlot(name).plot;

/** Largest magnitude among the limits and the points of the characteristic: a third of the clip radius. */
function clipOf(plot: RxPlot): number {
  const limits = shapesOf(plot, "limit").flatMap((shape) => shape.points.map(magnitude));
  const extent = shapesOf(plot, "characteristic").flatMap((shape) => shape.points.map(magnitude));
  return 3 * Math.max(...limits, ...extent);
}

describe("sampling of circles and arcs", () => {
  it("a full circle has 73 points at the whole multiples of 5 degrees about its centre, the last one the first again", () => {
    const centre = { r: 0.02, x: 0.14 };
    const points = circlePoints(centre, 0.19);
    expect(points).toHaveLength(73);
    expect(points[72]).toEqual(points[0]);
    points.forEach((point, index) => {
      const about = { r: point.r - centre.r, x: point.x - centre.x };
      expect(magnitude(about)).toBeCloseTo(0.19, 12);
      const turn = ((angle(about) % 360) + 360) % 360;
      expect(Math.min(Math.abs(turn - ((index * 5) % 360)), Math.abs(turn - 360 - ((index * 5) % 360)))).toBeLessThan(1e-9);
    });
  });

  it("an arc has its two ends and the whole multiples of 5 degrees between them", () => {
    const degrees = (points: RxPoint[]) => points.map((point) => Math.round(angle(point) * 1e6) / 1e6);
    expect(degrees(arcPoints({ r: 0, x: 0 }, 1, -2, 12))).toEqual([-2, 0, 5, 10, 12]);
    expect(degrees(arcPoints({ r: 0, x: 0 }, 1, 10, 25))).toEqual([10, 15, 20, 25]);
  });

  it("an arc that holds no such multiple is drawn by its two ends", () => {
    expect(arcPoints({ r: 0, x: 0 }, 1, 1, 4)).toHaveLength(2);
  });

  it("the limit of an option is an arc of its radius from -30 to +120 degrees", () => {
    const points = limitArc(0.2795);
    expect(points).toHaveLength(31);
    points.forEach((point, index) => {
      expect(magnitude(point)).toBeCloseTo(0.2795, 12);
      expect(angle(point)).toBeCloseTo(-30 + index * 5, 9);
    });
  });
});

describe("every test plot", () => {
  it("has a name of its own and a title made of invented, generic names", () => {
    expect(new Set(RX_ALL_PLOTS.map((entry) => entry.name)).size).toBe(RX_ALL_PLOTS.length);
    for (const entry of RX_TEST_PLOTS) {
      expect(entry.title).toMatch(/^Relay 21[A-Z], (Unit [1-4]|GSU T1): /);
      expect(entry.description.length).toBeGreaterThan(20);
    }
  });

  it("gives every shape an id of its own", () => {
    for (const { plot, name } of RX_ALL_PLOTS) {
      const ids = plot.shapes.map((shape) => shape.id);
      expect(new Set(ids).size, name).toBe(ids.length);
    }
  });

  it("has the characteristic and the operating region as closed lines, and no other shape closed", () => {
    for (const { plot, name } of RX_TEST_PLOTS) {
      expect(shapesOf(plot, "characteristic").length, name).toBeGreaterThanOrEqual(1);
      for (const shape of plot.shapes) {
        const closed = shape.role === "characteristic" || shape.role === "operatingRegion";
        expect(shape.closed, `${name} ${shape.id}`).toBe(closed);
      }
    }
  });

  it("marks the lines without an end, and only those, as open-ended", () => {
    for (const { plot, name } of RX_TEST_PLOTS) {
      for (const shape of plot.shapes) {
        const endless = shape.role === "blinder" || shape.role === "loadEncroachment" || shape.role === "loadRay";
        expect(shape.openEnded, `${name} ${shape.id}`).toBe(endless);
      }
    }
  });

  it("clips the lines without an end at three times the largest limit or extent of the shape", () => {
    for (const { plot, name } of RX_TEST_PLOTS) {
      const clip = clipOf(plot);
      for (const shape of plot.shapes) {
        if (!shape.openEnded) continue;
        const first = shape.points[0];
        const last = shape.points[shape.points.length - 1];
        if (!first || !last) throw new Error("an open-ended shape without points");
        expect(magnitude(last) / clip, `${name} ${shape.id}`).toBeCloseTo(1, 9);
        if (shape.role !== "loadRay") expect(magnitude(first) / clip, `${name} ${shape.id}`).toBeCloseTo(1, 9);
        for (const point of shape.points) expect(magnitude(point)).toBeLessThanOrEqual(clip * (1 + 1e-9));
      }
    }
  });

  it("gives every option a limit arc of 31 points and a load ray from the limit outward at one angle", () => {
    for (const { plot, name } of RX_TEST_PLOTS) {
      const options = [...new Set(plot.loadPoints.map((load) => load.option))];
      expect(shapesOf(plot, "limit").map((shape) => shape.option), name).toEqual(options);
      expect(shapesOf(plot, "loadRay").map((shape) => shape.option), name).toEqual(options);
      for (const option of options) {
        const limit = shapesOf(plot, "limit").find((shape) => shape.option === option);
        const ray = shapesOf(plot, "loadRay").find((shape) => shape.option === option);
        const governing = plot.loadPoints.filter((load) => load.option === option && load.governing);
        expect(governing, `${name} ${option}`).toHaveLength(1);
        const zLim = governing[0];
        if (!limit || !ray || !zLim) throw new Error("missing");
        expect(limit.points).toHaveLength(31);
        for (const point of limit.points) expect(magnitude(point) / magnitude(zLim)).toBeCloseTo(1, 12);
        expect(ray.points).toHaveLength(2);
        expect(ray.points[0]).toEqual({ r: zLim.r, x: zLim.x });
        expect(angle(ray.points[1] ?? zLim)).toBeCloseTo(angle(zLim), 9);
        expect(magnitude(ray.points[1] ?? zLim)).toBeGreaterThan(magnitude(zLim));
      }
    }
  });

  it("holds a load point for every option in every configuration", () => {
    for (const { plot, name } of RX_TEST_PLOTS) {
      const options = new Set(plot.loadPoints.map((load) => load.option));
      const configurations = new Set(plot.loadPoints.map((load) => load.configurationId));
      expect(plot.loadPoints, name).toHaveLength(options.size * configurations.size);
      const pairs = new Set(plot.loadPoints.map((load) => `${load.option}/${load.configurationId}`));
      expect(pairs.size, name).toBe(plot.loadPoints.length);
    }
  });

  it("holds numbers only", () => {
    for (const { plot, name } of RX_TEST_PLOTS) {
      for (const shape of plot.shapes) for (const point of shape.points) expect(Number.isFinite(point.r) && Number.isFinite(point.x), name).toBe(true);
      for (const load of plot.loadPoints) expect(Number.isFinite(load.r) && Number.isFinite(load.x), name).toBe(true);
    }
  });
});

describe("the shapes", () => {
  it("a mho is a circle of 73 points; through the origin when it has no offset", () => {
    const through = shapesOf(plotNamed("mho-through-origin"), "characteristic")[0];
    const offset = shapesOf(plotNamed("offset-mho"), "characteristic")[0];
    if (!through || !offset) throw new Error("missing");
    expect(through.points).toHaveLength(73);
    expect(offset.points).toHaveLength(73);
    expect(Math.min(...through.points.map(magnitude))).toBeLessThan(0.28 * 0.001);
    // With an offset the origin lies inside: the circle comes no nearer than a good part of the offset.
    expect(Math.min(...offset.points.map(magnitude))).toBeGreaterThan(0.09);
    expect(Math.max(...offset.points.map(magnitude))).toBeCloseTo(0.332, 3);
  });

  it("a lens and a tomato are two arcs between the reverse and the forward end", () => {
    const lens = shapesOf(plotNamed("lens"), "characteristic")[0];
    const tomato = shapesOf(plotNamed("tomato"), "characteristic")[0];
    const lensAxis = shapesOf(plotNamed("lens"), "mtaLine")[0];
    if (!lens || !tomato || !lensAxis) throw new Error("missing");
    expect(lens.points[0]).toEqual(lens.points[lens.points.length - 1]);
    expect(lens.points).toContainEqual(lensAxis.points[0]);
    expect(lens.points).toContainEqual(lensAxis.points[1]);
    // The lens is narrower than the circle on the same diameter, the tomato wider.
    const width = (shape: RxShape, axisDeg: number) => {
      const across = { r: Math.cos(((axisDeg + 90) * Math.PI) / 180), x: Math.sin(((axisDeg + 90) * Math.PI) / 180) };
      const offsets = shape.points.map((point) => point.r * across.r + point.x * across.x);
      return Math.max(...offsets) - Math.min(...offsets);
    };
    expect(width(lens, 80)).toBeLessThan(0.41);
    expect(width(tomato, 80)).toBeGreaterThan(0.34);
  });

  it("a quadrilateral has its four corners and no closing repeat; a polygon repeats its first corner", () => {
    const quadrilateral = shapesOf(plotNamed("quadrilateral"), "characteristic")[0];
    const polygon = shapesOf(plotNamed("polygon"), "characteristic")[0];
    if (!quadrilateral || !polygon) throw new Error("missing");
    expect(quadrilateral.points).toHaveLength(4);
    expect(quadrilateral.points[0]).not.toEqual(quadrilateral.points[3]);
    expect(quadrilateral.points.map((point) => point.x)).toEqual([-0.05, 0.3, 0.3, -0.05]);
    expect(polygon.points).toHaveLength(7);
    expect(polygon.points[6]).toEqual(polygon.points[0]);
    expect(shapesOf(plotNamed("polygon"), "mtaLine")).toHaveLength(0);
  });
});

describe("what cuts the shape", () => {
  it("blinders are two lines, and the operating region lies between them", () => {
    const plot = plotNamed("mho-with-blinders");
    const blinders = shapesOf(plot, "blinder");
    const region = shapesOf(plot, "operatingRegion")[0];
    expect(blinders).toHaveLength(2);
    if (!region) throw new Error("missing");
    const normal = { r: Math.cos((-5 * Math.PI) / 180), x: Math.sin((-5 * Math.PI) / 180) };
    const half = 0.1 * normal.r;
    for (const point of region.points) expect(Math.abs(point.r * normal.r + point.x * normal.x)).toBeLessThanOrEqual(half + 1e-12);
    for (const line of blinders) {
      expect(line.points).toHaveLength(2);
      for (const point of line.points) expect(Math.abs(point.r * normal.r + point.x * normal.x)).toBeCloseTo(half, 12);
    }
    expect(region.points.length).toBeLessThan(73);
  });

  it("load encroachment is one line without an end, and the region it removes is not operating region", () => {
    const plot = plotNamed("mho-with-load-encroachment");
    const boundary = shapesOf(plot, "loadEncroachment");
    const region = shapesOf(plot, "operatingRegion")[0];
    expect(boundary).toHaveLength(1);
    if (!region) throw new Error("missing");
    for (const point of region.points) {
      const inLoadRegion = magnitude(point) > 0.11 + 1e-9 && angle(point) > -30 + 1e-6 && angle(point) < 45 - 1e-6;
      expect(inLoadRegion).toBe(false);
    }
    const front = boundary[0]?.points.filter((point) => Math.abs(magnitude(point) - 0.11) < 1e-12) ?? [];
    expect(front.length).toBeGreaterThanOrEqual(16);
  });

  it("a region cut in two is two closed lines, the boundary being of the other kind of load region", () => {
    const plot = plotNamed("region-in-two-parts");
    const parts = shapesOf(plot, "operatingRegion");
    expect(parts).toHaveLength(2);
    const [upper, lower] = parts;
    if (!upper || !lower) throw new Error("missing");
    expect(Math.min(...upper.points.map(angle))).toBeCloseTo(12, 9);
    expect(Math.max(...lower.points.map(angle))).toBeCloseTo(-12, 9);
    const boundary = shapesOf(plot, "loadEncroachment")[0];
    expect(boundary?.points).toHaveLength(4);
    expect(boundary?.points[1]?.r).toBe(20);
    expect(boundary?.points[2]?.r).toBe(20);
    expect(plot.loadPoints.map((load) => load.operates)).toEqual([true, false]);
  });

  it("a region too narrow to draw leaves no operating region, and the element still operates at a load point", () => {
    const plot = plotNamed("empty-operating-region");
    expect(shapesOf(plot, "operatingRegion")).toHaveLength(0);
    expect(plot.loadPoints.some((load) => load.operates)).toBe(true);
  });
});

describe("orientation", () => {
  const entered = shapesOf(plotNamed("offset-mho"), "characteristic")[0];

  it("reversed: every point of the characteristic is turned by 180 degrees; limits and load points are not", () => {
    const reversed = plotNamed("reversed");
    const outline = shapesOf(reversed, "characteristic")[0];
    if (!entered || !outline) throw new Error("missing");
    expect(outline.points).toEqual(entered.points.map((point) => ({ r: -point.r + 0, x: -point.x + 0 })));
    expect(shapesOf(reversed, "limit")).toEqual(shapesOf(plotNamed("offset-mho"), "limit"));
    expect(reversed.loadPoints.map((load) => [load.r, load.x])).toEqual(plotNamed("offset-mho").loadPoints.map((load) => [load.r, load.x]));
    expect(reversed.loadPoints.every((load) => !load.operates)).toBe(true);
  });

  it("both: the characteristic, its region, its blinders and its MTA line are there as entered and reversed", () => {
    const both = plotNamed("both-orientations");
    for (const role of ["characteristic", "operatingRegion", "mtaLine"] as const) {
      const [first, second] = shapesOf(both, role);
      expect(shapesOf(both, role)).toHaveLength(2);
      expect(second?.points).toEqual(first?.points.map((point) => ({ r: -point.r + 0, x: -point.x + 0 })));
    }
    expect(shapesOf(both, "blinder")).toHaveLength(4);
    expect(shapesOf(both, "limit")).toHaveLength(3);
  });

  it("a delta CT conversion turns the characteristic by its angle", () => {
    const axis = shapesOf(plotNamed("delta-ct-turned"), "mtaLine")[0];
    const far = axis?.points[1];
    if (!far) throw new Error("missing");
    expect(angle(far)).toBeCloseTo(85 + 30, 9);
    expect(magnitude(far)).toBeCloseTo(0.3, 12);
  });
});

describe("options, configurations and the factor to relay ohms", () => {
  it("one option in one configuration, and six options with a hybrid pair among them", () => {
    expect(plotNamed("mho-through-origin").loadPoints).toHaveLength(1);
    const six = plotNamed("six-options");
    expect(six.loadPoints.map((load) => load.option)).toEqual(["1a", "1b", "1c", "7a", "7b", "7a+10"]);
    expect(rxTestPlot("six-options").selectedOption).toBe("7b");
  });

  it("forty configurations: 240 load points, one governing for each option, the element operating at some and not at others", () => {
    const forty = plotNamed("forty-configurations");
    expect(forty.loadPoints).toHaveLength(240);
    expect(forty.loadPoints.filter((load) => load.governing)).toHaveLength(6);
    const operating = forty.loadPoints.filter((load) => load.operates).length;
    expect(operating).toBeGreaterThan(5);
    expect(operating).toBeLessThan(235);
    // The governing configuration of an option has its smallest limit impedance.
    for (const option of ["1a", "7a+10"]) {
      const points = forty.loadPoints.filter((load) => load.option === option);
      const governing = points.find((load) => load.governing);
      if (!governing) throw new Error("missing");
      expect(Math.min(...points.map(magnitude))).toBe(magnitude(governing));
    }
  });

  it("the factor is near 25 at a generator, a fraction on the high-voltage side, far from 1 in one plot and absent in one", () => {
    expect(plotNamed("offset-mho").secondaryPerPrimary).toBe(25);
    expect(plotNamed("region-in-two-parts").secondaryPerPrimary).toBeCloseTo(0.1333, 4);
    expect(plotNamed("relay-ohms-far-from-one").secondaryPerPrimary).toBe(0.002);
    expect(plotNamed("polygon").secondaryPerPrimary).toBeNull();
  });
});

describe("plot data no element should give", () => {
  it("are an empty plot, single points, values far out of range with a point that is not a number, and data on one line", () => {
    expect(RX_EDGE_PLOTS.map((entry) => entry.name)).toEqual(["empty", "one-point", "extreme", "on-one-line"]);
    expect(plotNamed("empty")).toEqual({ secondaryPerPrimary: null, shapes: [], loadPoints: [] });
    expect(plotNamed("one-point").shapes[0]?.points).toHaveLength(1);
    const extreme = plotNamed("extreme");
    expect(extreme.shapes.some((shape) => shape.points.length === 0)).toBe(true);
    expect(extreme.shapes.some((shape) => shape.points.some((point) => Number.isNaN(point.r)))).toBe(true);
    expect(extreme.loadPoints.some((load) => !Number.isFinite(load.r))).toBe(true);
    expect(new Set(plotNamed("on-one-line").shapes.flatMap((shape) => shape.points.map((point) => point.x)))).toEqual(new Set([0]));
  });

  it("are asked for by name, and an unknown name is an error", () => {
    expect(rxTestPlot("lens").title).toContain("lens");
    expect(() => rxTestPlot("no such plot")).toThrow();
  });
});
