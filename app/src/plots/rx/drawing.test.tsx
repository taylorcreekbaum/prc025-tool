// The drawing against the data. Every test plot is rendered at several
// sizes and views; the rendered markup is read back, every vertex and every
// mark is put through the scales backwards, and the result is compared with
// the plot data: what is on the screen is a point of the data, and every
// point of the data is on the screen.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { RxPlot, RxPoint } from "../../engine/bindings";
import { pixelsPerUnit } from "../common/scale";
import { classesOf, elementsNamed, elementsOf, innerMarkup, parsePath, translationOf, verticesOf, type MarkupElement } from "../testing/svg";
import { RX_ALL_PLOTS, RX_TEST_PLOTS, rxTestPlot } from "../testdata/rx";
import { EMPTY_NOTE, RxDrawing } from "./RxDrawing";
import { rxLayout, rxScene, type RxLayer, type RxLayout } from "./model";
import { draggedView, zoomedView } from "./state";

const SIZES: readonly (readonly [number, number])[] = [
  [640, 440],
  [320, 440],
  [1100, 300],
  [480, 720],
  [200, 160],
];

const NOTHING_HIDDEN: ReadonlySet<RxLayer> = new Set();

interface Rendered {
  readonly layout: RxLayout;
  /** The inside of the nested svg that holds the data. */
  readonly data: string;
  readonly all: string;
}

function render(plot: RxPlot, layout: RxLayout, hidden: ReadonlySet<RxLayer> = NOTHING_HIDDEN, selectedOption: string | null = null): Rendered {
  const scene = rxScene(plot, layout, { hidden, selectedOption });
  const all = renderToStaticMarkup(
    <svg>
      <RxDrawing layout={layout} scene={scene} />
    </svg>,
  );
  return { layout, all, data: innerMarkup(all, "svg", 'class="plot-data"') };
}

/** The layouts a plot is checked in: the fitted view at five sizes, and views after zoom and drag. */
function layoutsOf(plot: RxPlot): RxLayout[] {
  const layouts = SIZES.map(([width, height]) => rxLayout(plot, { width, height, view: null, unit: "primary" }));
  const base = layouts[0];
  if (!base) return layouts;
  const closer = rxLayout(plot, { width: 640, height: 440, view: zoomedView(base, 3.7, { x: 400, y: 120 }), unit: "primary" });
  const dragged = rxLayout(plot, { width: 640, height: 440, view: draggedView(closer, -95, 61), unit: "primary" });
  const further = rxLayout(plot, { width: 640, height: 440, view: zoomedView(dragged, 1 / 30, null), unit: "primary" });
  const relay = rxLayout(plot, { width: 640, height: 440, view: null, unit: "relay" });
  return [...layouts, closer, dragged, further, relay];
}

/** The point of the plane at a place of the plot area. */
function back(layout: RxLayout, at: { x: number; y: number }): RxPoint {
  return { r: layout.x.toValue(at.x), x: layout.y.toValue(at.y) };
}

/** Ohms that a hundredth of a pixel stands for, with a little slack: what the written coordinates can be off by. */
function slack(layout: RxLayout): number {
  return 0.0051 / Math.abs(pixelsPerUnit(layout.x));
}

function expectSamePoint(layout: RxLayout, drawn: { x: number; y: number }, data: { r: number; x: number }, what: string) {
  const point = back(layout, drawn);
  const allowed = slack(layout) + (Math.abs(data.r) + Math.abs(data.x)) * 1e-9;
  if (Math.abs(point.r - data.r) > allowed || Math.abs(point.x - data.x) > allowed) {
    throw new Error(`${what}: drawn at (${point.r}, ${point.x}), the data hold (${data.r}, ${data.x})`);
  }
}

const finite = (point: { r: number; x: number }) => Number.isFinite(point.r) && Number.isFinite(point.x);
/** Places of the points of a shape that have no neighbour that is a number: no line can be drawn to them. */
function aloneIn(points: readonly { r: number; x: number }[]): number[] {
  return points.flatMap((point, at) => {
    const before = points[at - 1];
    const after = points[at + 1];
    return finite(point) && !(before && finite(before)) && !(after && finite(after)) ? [at] : [];
  });
}
const withData = (elements: MarkupElement[], name: string) => elements.filter((element) => element.attributes[name] !== undefined);

describe("every point of the drawing is a point of the data", () => {
  for (const entry of RX_ALL_PLOTS) {
    it(`${entry.name}: lines, fills, marks and labels map back to the plot data, in every view`, () => {
      const { plot } = entry;
      for (const layout of layoutsOf(plot)) {
        const { data } = render(plot, layout);
        const elements = elementsOf(data);
        let accounted = 0;

        // Lines and fills: the vertices are the points of one shape, in their order.
        const paths = withData(elements, "data-index").filter((element) => element.tag === "path");
        for (const path of paths) {
          const shape = plot.shapes[Number(path.attributes["data-index"])];
          if (!shape) throw new Error(`a path of shape ${path.attributes["data-index"]}, which the data do not hold`);
          expect(path.attributes["data-shape"]).toBe(shape.id);
          expect(path.attributes["data-role"]).toBe(shape.role);
          const parts = parsePath(path.attributes.d ?? "");
          const vertices = parts.flatMap((part) => part.vertices);
          const alone = new Set(aloneIn(shape.points));
          const points = shape.points.filter((point, at) => finite(point) && !alone.has(at));
          const broken = shape.points.some((point) => !finite(point));
          const first = points[0];
          const last = points[points.length - 1];
          const closes = shape.closed || shape.role === "operatingRegion";
          const repeats = closes && !broken && points.length > 2 && first !== undefined && last !== undefined && first.r === last.r && first.x === last.x;
          const expected = repeats ? points.slice(0, -1) : points;
          expect(vertices.length, `${shape.id}: vertices`).toBe(expected.length);
          vertices.forEach((vertex, index) => {
            const point = expected[index];
            if (!point) throw new Error("a vertex too many");
            expectSamePoint(layout, vertex, point, `${shape.id}, point ${index + 1}`);
          });
          // Closed exactly when the data say so (and nothing breaks the line).
          expect(parts.every((part) => part.closed), `${shape.id}: closed`).toBe(closes && !broken && vertices.length > 1);
          accounted += 1;
        }

        // A point that no line can be drawn to: a dot at that point.
        const dots = withData(elements, "data-index").filter((element) => element.tag === "circle");
        for (const dot of dots) {
          const shape = plot.shapes[Number(dot.attributes["data-index"])];
          const at = Number(dot.attributes["data-point"]);
          const point = shape?.points[at];
          if (!shape || !point) throw new Error("a dot the data do not hold");
          expect(aloneIn(shape.points), `dot of ${shape.id}`).toContain(at);
          expectSamePoint(layout, translationOf(dot.attributes.transform), point, `dot of ${shape.id}`);
          accounted += 1;
        }

        // Continuation marks: at an end point of an open-ended shape.
        for (const end of withData(elements, "data-end")) {
          const [shapeIndex, pointIndex] = (end.attributes["data-end"] ?? "").split(":").map(Number);
          const shape = plot.shapes[shapeIndex ?? -1];
          const point = shape?.points[pointIndex ?? -1];
          if (!shape || !point) throw new Error("a continuation mark without its point");
          expect(shape.openEnded).toBe(true);
          expect(shape.closed).toBe(false);
          expect([0, shape.points.length - 1]).toContain(pointIndex);
          expectSamePoint(layout, translationOf(end.attributes.transform), point, `end of ${shape.id}`);
          accounted += 1;
        }

        // Load marks: at the load point, with the shape the data ask for.
        const marks = withData(elements, "data-load-point");
        for (const mark of marks) {
          const load = plot.loadPoints[Number(mark.attributes["data-load-point"])];
          if (!load) throw new Error("a load mark without its load point");
          expectSamePoint(layout, translationOf(mark.attributes.transform), load, `load point ${load.option}/${load.configurationId}`);
          expect(mark.attributes["data-operates"]).toBe(String(load.operates));
          expect(mark.attributes["data-governing"]).toBe(String(load.governing));
          expect(mark.attributes["data-option"]).toBe(load.option);
          expect(classesOf(mark)).toContain(load.operates ? "plot-rx-operating" : "plot-rx-quiet");
          expect(classesOf(mark)).not.toContain(load.operates ? "plot-rx-quiet" : "plot-rx-operating");
          accounted += 1;
        }

        // Names of the options: at a vertex of the limit they name.
        for (const label of withData(elements, "data-label")) {
          const shape = plot.shapes[Number(label.attributes["data-label"])];
          const point = shape?.points[Number(label.attributes["data-point"])];
          if (!shape || !point) throw new Error("a label without its point");
          expect(shape.role).toBe("limit");
          expect(label.text).toBe(shape.option);
          expectSamePoint(layout, { x: Number(label.attributes.x), y: Number(label.attributes.y) }, point, `label of ${shape.id}`);
          accounted += 1;
        }

        // Nothing else is drawn: the glyphs inside the load marks, and the note of an empty plot.
        const glyphs = elements.filter((element) => classesOf(element).includes("plot-mark") || classesOf(element).includes("plot-ring"));
        const notes = elements.filter((element) => classesOf(element).includes("plot-note"));
        expect(elements.length, "elements in the drawing").toBe(accounted + glyphs.length + notes.length);
        const drawable = plot.shapes.some((shape) => shape.points.some(finite)) || plot.loadPoints.some(finite);
        expect(notes.map((note) => note.text)).toEqual(drawable ? [] : [EMPTY_NOTE]);
        expect(data).not.toMatch(/NaN|Infinity|undefined/);
      }
    });
  }
});

describe("nothing of the data is missing from the drawing", () => {
  for (const entry of RX_ALL_PLOTS) {
    it(`${entry.name}: every shape and every load point is drawn once`, () => {
      const { plot } = entry;
      for (const layout of layoutsOf(plot)) {
        const { data } = render(plot, layout);
        const elements = elementsOf(data);
        plot.shapes.forEach((shape, index) => {
          const count = shape.points.filter(finite).length;
          const alone = aloneIn(shape.points);
          const drawn = elements.filter((element) => element.attributes["data-index"] === String(index));
          // One line for the points that have a neighbour, and a dot for each point that has none.
          expect(drawn.filter((element) => element.tag === "path"), shape.id).toHaveLength(count > alone.length ? 1 : 0);
          const dots = drawn.filter((element) => element.tag === "circle").map((element) => Number(element.attributes["data-point"]));
          expect(dots, shape.id).toEqual(alone);
          expect(drawn, shape.id).toHaveLength((count > alone.length ? 1 : 0) + alone.length);
        });
        plot.loadPoints.forEach((load, index) => {
          const drawn = elements.filter((element) => element.attributes["data-load-point"] === String(index));
          expect(drawn, `${load.option}/${load.configurationId}`).toHaveLength(finite(load) ? 1 : 0);
        });
        // Every limit that is in view carries the name of its option.
        plot.shapes.forEach((shape, index) => {
          if (shape.role !== "limit" || shape.option === null || !layout.fitted) return;
          if (!shape.points.some(finite) || layout.rect.width < 100) return;
          const labels = elements.filter((element) => element.attributes["data-label"] === String(index));
          expect(labels.map((label) => label.text), shape.id).toEqual([shape.option]);
        });
      }
    });
  }

  it("a line that continues has a mark at every open end: both ends of a blinder and of a load boundary, the far end of a load ray", () => {
    for (const entry of RX_TEST_PLOTS) {
      const { plot } = entry;
      const layout = rxLayout(plot, { width: 640, height: 440, view: null, unit: "primary" });
      const ends = withData(elementsOf(render(plot, layout).data), "data-end").map((end) => end.attributes["data-end"]);
      const expected: string[] = [];
      plot.shapes.forEach((shape, index) => {
        if (!shape.openEnded) return;
        const last = shape.points.length - 1;
        if (shape.role === "loadRay") expected.push(`${index}:${last}`);
        else expected.push(`${index}:0`, `${index}:${last}`);
      });
      expect([...ends].sort(), entry.name).toEqual([...expected].sort());
    }
  });

  it("the mark at an open end points along the line, away from it", () => {
    const plot = rxTestPlot("mho-with-blinders").plot;
    const layout = rxLayout(plot, { width: 640, height: 440, view: null, unit: "primary" });
    for (const end of withData(elementsOf(render(plot, layout).data), "data-end")) {
      const [shapeIndex, pointIndex] = (end.attributes["data-end"] ?? "").split(":").map(Number);
      const shape = plot.shapes[shapeIndex ?? -1];
      const at = shape?.points[pointIndex ?? -1];
      const before = shape?.points[pointIndex === 0 ? 1 : (pointIndex ?? 0) - 1];
      if (!at || !before) throw new Error("missing");
      const turn = Number(/rotate\((-?[\d.]+)\)/.exec(end.attributes.transform ?? "")?.[1]);
      // On the screen X grows downward: the direction of the data with its X turned over.
      const expected = (Math.atan2(-(at.x - before.x), at.r - before.r) * 180) / Math.PI;
      expect(turn).toBeCloseTo(expected, 1);
    }
  });
});

describe("equal scales", () => {
  it("a unit of R and a unit of X have the same length at every size and in every view", () => {
    for (const { plot, name } of RX_ALL_PLOTS) {
      for (const layout of layoutsOf(plot)) {
        const perR = pixelsPerUnit(layout.x);
        const perX = pixelsPerUnit(layout.y);
        expect(perR, name).toBeGreaterThan(0);
        expect(perX, name).toBeLessThan(0);
        expect(Math.abs(perR / perX + 1), `${name} ${layout.width}x${layout.height}`).toBeLessThan(1e-9);
      }
    }
  });

  it("a circle of the data is a circle on the screen: every drawn vertex at one distance from the drawn centre", () => {
    const plot = rxTestPlot("offset-mho").plot;
    const outline = plot.shapes.find((shape) => shape.role === "characteristic");
    if (!outline) throw new Error("missing");
    const centre = {
      r: outline.points.slice(0, 72).reduce((sum, point) => sum + point.r, 0) / 72,
      x: outline.points.slice(0, 72).reduce((sum, point) => sum + point.x, 0) / 72,
    };
    for (const layout of layoutsOf(plot)) {
      const { data } = render(plot, layout);
      const path = elementsNamed(data, "path").find((element) => element.attributes["data-role"] === "characteristic");
      const vertices = verticesOf(path?.attributes.d ?? "");
      expect(vertices).toHaveLength(72);
      const middle = { x: layout.x.toPixel(centre.r), y: layout.y.toPixel(centre.x) };
      const distances = vertices.map((vertex) => Math.hypot(vertex.x - middle.x, vertex.y - middle.y));
      const radius = 0.216 * pixelsPerUnit(layout.x);
      for (const distance of distances) expect(Math.abs(distance - radius)).toBeLessThan(0.02);
    }
  });

  it("relay ohms change the numbers of the axes and not the drawing", () => {
    const plot = rxTestPlot("relay-ohms-far-from-one").plot;
    const primary = rxLayout(plot, { width: 640, height: 440, view: null, unit: "primary" });
    const relay = rxLayout(plot, { width: 640, height: 440, view: null, unit: "relay" });
    expect(relay.unit).toBe("relay");
    expect(relay.factor).toBe(0.002);
    expect(relay.view).toEqual(primary.view);
    // The same data at the same places, whatever the margins the longer or shorter numbers need.
    const shift = relay.rect.x - primary.rect.x;
    expect(relay.rect.width).toBeLessThanOrEqual(primary.rect.width + Math.abs(shift) + 20);
    const a = render(plot, primary);
    const b = render(plot, relay);
    const places = (rendered: Rendered) =>
      elementsNamed(rendered.data, "path")
        .filter((element) => element.attributes["data-index"] !== undefined)
        .map((element) => verticesOf(element.attributes.d ?? "").map((vertex) => back(rendered.layout, vertex)));
    const pa = places(a);
    const pb = places(b);
    expect(pb.length).toBe(pa.length);
    pa.forEach((shape, index) => {
      shape.forEach((point, at) => {
        const other = pb[index]?.[at];
        if (!other) throw new Error("missing");
        expect(Math.abs(other.r - point.r)).toBeLessThan(2 * slack(primary) + 2 * slack(relay));
        expect(Math.abs(other.x - point.x)).toBeLessThan(2 * slack(primary) + 2 * slack(relay));
      });
    });
    expect(b.all).toContain("R (ohm sec)");
    expect(b.all).toContain("X (ohm sec)");
    expect(a.all).toContain("R (ohm pri)");
  });
});

describe("the fitted view", () => {
  it("shows the origin, both axes, the whole characteristic and every limit", () => {
    for (const { plot, name } of RX_TEST_PLOTS) {
      for (const [width, height] of SIZES) {
        const layout = rxLayout(plot, { width, height, view: null, unit: "primary" });
        expect(layout.fitted).toBe(true);
        const inside = (point: RxPoint) => {
          const x = layout.x.toPixel(point.r);
          const y = layout.y.toPixel(point.x);
          return x >= 0 && x <= layout.rect.width && y >= 0 && y <= layout.rect.height;
        };
        expect(inside({ r: 0, x: 0 }), `${name}: origin`).toBe(true);
        for (const shape of plot.shapes) {
          if (shape.role !== "characteristic" && shape.role !== "limit" && shape.role !== "operatingRegion" && shape.role !== "mtaLine") continue;
          for (const point of shape.points) expect(inside(point), `${name} ${shape.id} at ${width}x${height}`).toBe(true);
        }
        for (const load of plot.loadPoints) if (load.governing) expect(inside(load), `${name}: governing load point`).toBe(true);
        // Both lines through zero are drawn.
        const { all } = render(plot, layout);
        const zero = elementsOf(all).find((element) => classesOf(element).includes("plot-zero"));
        expect((zero?.attributes.d ?? "").match(/M/g)?.length, `${name}: axes`).toBe(2);
      }
    }
  });

  it("lets the lines without an end run out of the view", () => {
    const plot = rxTestPlot("mho-with-blinders").plot;
    const layout = rxLayout(plot, { width: 640, height: 440, view: null, unit: "primary" });
    for (const shape of plot.shapes) {
      if (shape.role !== "blinder") continue;
      for (const point of shape.points) {
        const y = layout.y.toPixel(point.x);
        expect(y < 0 || y > layout.rect.height).toBe(true);
      }
    }
  });

  it("does not depend on what the legend has switched off or on the selected option", () => {
    const plot = rxTestPlot("six-options").plot;
    const layout = rxLayout(plot, { width: 640, height: 440, view: null, unit: "primary" });
    const shown = render(plot, layout);
    const hidden = render(plot, layout, new Set<RxLayer>(["limit", "loadRay"]), "7b");
    const characteristic = (rendered: Rendered) =>
      elementsNamed(rendered.data, "path").find((element) => element.attributes["data-role"] === "characteristic")?.attributes.d;
    expect(characteristic(hidden)).toBe(characteristic(shown));
  });
});

describe("ticks of the diagram", () => {
  it("stand at round values, with the same step on both axes, where the scale puts those values", () => {
    for (const { plot, name } of RX_ALL_PLOTS) {
      for (const layout of layoutsOf(plot)) {
        const values = (ticks: RxLayout["xTicks"]) => ticks.map((tick) => Number(tick.label));
        const xs = values(layout.xTicks);
        const ys = values(layout.yTicks);
        expect(xs.length, `${name}: ticks of R`).toBeGreaterThanOrEqual(2);
        expect(ys.length, `${name}: ticks of X`).toBeGreaterThanOrEqual(2);
        const step = (xs[1] ?? 0) - (xs[0] ?? 0);
        expect(step).toBeGreaterThan(0);
        // 1, 2 or 5 times a power of ten.
        const mantissa = step / 10 ** Math.floor(Math.log10(step) + 1e-9);
        expect([1, 2, 5].some((round) => Math.abs(mantissa - round) < 1e-6), `${name}: step ${step}`).toBe(true);
        for (const [ticks, scale] of [[layout.xTicks, layout.x], [layout.yTicks, layout.y]] as const) {
          ticks.forEach((tick, index) => {
            const value = Number(tick.label);
            const multiple = value / step;
            expect(Math.abs(multiple - Math.round(multiple)), `${name}: ${tick.label}`).toBeLessThan(1e-6);
            if (index > 0) expect(value - Number(ticks[index - 1]?.label)).toBeCloseTo(step, 9 - Math.ceil(Math.log10(step)));
            expect(tick.at).toBeCloseTo(scale.toPixel(value / layout.factor), 6);
          });
        }
        // The grid is made of squares.
        const gap = (ticks: RxLayout["xTicks"]) => Math.abs((ticks[1]?.at ?? 0) - (ticks[0]?.at ?? 0));
        expect(gap(layout.xTicks)).toBeCloseTo(gap(layout.yTicks), 6);
      }
    }
  });

  it("are the same numbers in the drawing, none of them run into its neighbour", () => {
    for (const { plot, name } of RX_ALL_PLOTS) {
      for (const layout of layoutsOf(plot)) {
        const { all } = render(plot, layout);
        const labels = elementsOf(all).filter((element) => classesOf(element).includes("plot-tick-label"));
        const underR = labels.filter((label) => label.attributes["text-anchor"] === "middle");
        const written = underR.map((label) => label.text);
        const known = layout.xTicks.map((tick) => tick.label);
        for (const text of written) expect(known, name).toContain(text);
        if (layout.rect.width >= 300) expect(written.length, `${name}: numbers under the R axis`).toBe(known.length);
        const places = underR.map((label) => ({ at: Number(label.attributes.x), half: (label.text.length * 11 * 0.58) / 2 }));
        for (let index = 1; index < places.length; index += 1) {
          const before = places[index - 1];
          const here = places[index];
          if (!before || !here) continue;
          expect(here.at - here.half, `${name}: ${written[index]}`).toBeGreaterThanOrEqual(before.at + before.half);
        }
      }
    }
  });
});
