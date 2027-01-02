import { describe, expect, it } from "vitest";
import type { RxPlot } from "../../engine/bindings";
import { NOT_A_NUMBER } from "../common/format";
import { nearestTarget } from "../common/hit";
import { span } from "../common/view";
import { RX_ALL_PLOTS, RX_TEST_PLOTS, rxTestPlot } from "../testdata/rx";
import {
  RX_LAYERS,
  RX_LAYER_LABEL,
  configurationLabel,
  effectiveSelection,
  emphasisOf,
  optionLabel,
  place,
  pointOf,
  pointTexts,
  relayFactor,
  rxCaptions,
  rxFitView,
  rxHitTargets,
  rxLayout,
  rxOptions,
  rxReadout,
  rxScene,
  rxStops,
  rxSummary,
  rxTable,
  sameRef,
  stepStop,
  type RxLayer,
  type RxPointRef,
} from "./model";

const NONE: ReadonlySet<RxLayer> = new Set();
const plotNamed = (name: string) => rxTestPlot(name).plot;
const layoutOf = (plot: RxPlot, unit: "primary" | "relay" = "primary") => rxLayout(plot, { width: 640, height: 440, view: null, unit });

describe("the factor to relay ohms", () => {
  it("is the one of the data, and none where the data give none that can be used", () => {
    expect(relayFactor(plotNamed("offset-mho"))).toBe(25);
    expect(relayFactor(plotNamed("polygon"))).toBeNull();
    for (const bad of [0, -3, Number.NaN, Infinity]) {
      expect(relayFactor({ secondaryPerPrimary: bad, shapes: [], loadPoints: [] })).toBeNull();
    }
  });

  it("a plot without it stays in primary ohms when relay ohms are asked for", () => {
    const layout = layoutOf(plotNamed("polygon"), "relay");
    expect(layout.unit).toBe("primary");
    expect(layout.factor).toBe(1);
    expect(layout.xTitle).toBe("R (ohm pri)");
  });
});

describe("the fitted view", () => {
  it("holds the origin, the characteristic, the limits and the governing load points, with room around them", () => {
    const plot = plotNamed("offset-mho");
    const view = rxFitView(plot);
    expect(view.x.min).toBeLessThan(0);
    expect(view.y.min).toBeLessThan(0);
    for (const shape of plot.shapes) {
      if (shape.role === "loadRay") continue;
      for (const point of shape.points) {
        expect(point.r).toBeGreaterThan(view.x.min);
        expect(point.r).toBeLessThan(view.x.max);
        expect(point.x).toBeGreaterThan(view.y.min);
        expect(point.x).toBeLessThan(view.y.max);
      }
    }
  });

  it("is not stretched by lines without an end or by load points of other configurations", () => {
    const blinders = rxFitView(plotNamed("mho-with-blinders"));
    expect(span(blinders.y)).toBeLessThan(1);
    const forty = rxFitView(plotNamed("forty-configurations"));
    const six = rxFitView(plotNamed("six-options"));
    expect(forty).toEqual(six);
  });

  it("is made around whatever there is when the data hold none of these, and around zero when they hold nothing", () => {
    const rays: RxPlot = {
      secondaryPerPrimary: null,
      shapes: [{ id: "ray", role: "loadRay", option: "1a", closed: false, openEnded: true, points: [{ r: 2, x: 2 }, { r: 6, x: 6 }] }],
      loadPoints: [],
    };
    const view = rxFitView(rays);
    expect(view.x.min).toBeLessThan(0);
    expect(view.x.max).toBeGreaterThan(6);
    const empty = rxFitView({ secondaryPerPrimary: null, shapes: [], loadPoints: [] });
    expect(empty.x.min).toBeLessThan(0);
    expect(empty.x.max).toBeGreaterThan(0);
    expect(span(empty.x)).toBeGreaterThan(0);
    expect(span(empty.y)).toBeGreaterThan(0);
  });

  it("gives data on one line as much room across the line as along it", () => {
    const view = rxFitView(plotNamed("on-one-line"));
    expect(span(view.y)).toBeCloseTo(span(view.x), 12);
  });

  it("never fails and always has a size, whatever the data", () => {
    for (const { plot, name } of RX_ALL_PLOTS) {
      for (const [width, height] of [[640, 440], [1, 1], [0, 0], [5000, 20]] as const) {
        const layout = rxLayout(plot, { width, height, view: null, unit: "relay" });
        expect(span(layout.view.x), name).toBeGreaterThan(0);
        expect(span(layout.view.y), name).toBeGreaterThan(0);
        expect(Number.isFinite(layout.x.toPixel(0)) && Number.isFinite(layout.y.toPixel(0)), name).toBe(true);
      }
    }
  });

  it("is used in place of a view that is none", () => {
    const plot = plotNamed("lens");
    const fitted = layoutOf(plot);
    const broken = rxLayout(plot, { width: 640, height: 440, view: { x: { min: 1, max: 1 }, y: { min: Number.NaN, max: 2 } }, unit: "primary" });
    expect(broken.view).toEqual(fitted.view);
    expect(broken.fitted).toBe(true);
    const zoomed = rxLayout(plot, { width: 640, height: 440, view: { x: { min: 0, max: 0.1 }, y: { min: 0, max: 0.1 } }, unit: "primary" });
    expect(zoomed.fitted).toBe(false);
    expect(zoomed.fit).toEqual(fitted.view);
  });
});

describe("selection of an option", () => {
  it("emphasises its marks and dims those of the other options; marks of no option are left as they are", () => {
    expect(emphasisOf("1a", "1a")).toBe("selected");
    expect(emphasisOf("1b", "1a")).toBe("dimmed");
    expect(emphasisOf(null, "1a")).toBe("normal");
    expect(emphasisOf("1a", null)).toBe("normal");
  });

  it("is applied to limits, load rays, load points and the names of the limits", () => {
    const plot = plotNamed("six-options");
    const scene = rxScene(plot, layoutOf(plot), { hidden: NONE, selectedOption: "7b" });
    for (const line of scene.lines) {
      if (line.option === null) expect(line.className).not.toMatch(/is-(selected|dimmed)/);
      else expect(line.className.endsWith(line.option === "7b" ? " is-selected" : " is-dimmed"), line.id).toBe(true);
    }
    expect(scene.lines.filter((line) => line.className.includes("is-selected")).map((line) => line.id)).toEqual(["limit-7b", "load-ray-7b"]);
    for (const point of scene.points) expect(point.className.endsWith(point.option === "7b" ? " is-selected" : " is-dimmed")).toBe(true);
    for (const label of scene.labels) expect(label.className).toBe(label.text === "7b" ? "plot-label is-selected" : "plot-label is-dimmed");
    for (const end of scene.ends) {
      const shape = plot.shapes[end.shape];
      expect(end.className.includes("is-selected")).toBe(shape?.option === "7b");
    }
    expect(scene.regions.every((region) => !region.className.includes("is-"))).toBe(true);
  });

  it("changes no place and leaves nothing out", () => {
    const plot = plotNamed("six-options");
    const layout = layoutOf(plot);
    const plain = rxScene(plot, layout, { hidden: NONE, selectedOption: null });
    const chosen = rxScene(plot, layout, { hidden: NONE, selectedOption: "7b" });
    expect(chosen.lines.map((line) => line.d)).toEqual(plain.lines.map((line) => line.d));
    expect(chosen.points.map((point) => point.at)).toEqual(plain.points.map((point) => point.at));
    expect(plain.lines.every((line) => !line.className.includes("is-"))).toBe(true);
  });

  it("of an option the data do not name emphasises nothing and dims nothing", () => {
    const plot = plotNamed("six-options");
    expect(effectiveSelection(plot, "9z")).toBeNull();
    expect(effectiveSelection(plot, undefined)).toBeNull();
    expect(effectiveSelection(plot, "7a+10")).toBe("7a+10");
    const scene = rxScene(plot, layoutOf(plot), { hidden: NONE, selectedOption: "9z" });
    expect([...scene.lines, ...scene.points].every((mark) => !/is-(selected|dimmed)/.test(mark.className))).toBe(true);
    expect(rxOptions(plot)).toEqual(["1a", "1b", "1c", "7a", "7b", "7a+10"]);
  });
});

describe("switching layers off", () => {
  const plot = plotNamed("mho-with-blinders");
  const layout = layoutOf(plot);

  it("takes the marks of that layer out of the drawing and leaves the others where they are", () => {
    const all = rxScene(plot, layout, { hidden: NONE, selectedOption: null });
    for (const layer of RX_LAYERS) {
      const scene = rxScene(plot, layout, { hidden: new Set([layer]), selectedOption: null });
      const roles = new Set([...scene.lines, ...scene.regions].map((path) => path.role as RxLayer));
      expect(roles.has(layer), layer).toBe(false);
      const others = all.lines.filter((line) => line.role !== layer);
      expect(scene.lines.map((line) => line.d)).toEqual(others.map((line) => line.d));
      if (layer === "limit") expect(scene.labels).toHaveLength(0);
      if (layer === "blinder") expect(scene.ends.every((end) => plot.shapes[end.shape]?.role !== "blinder")).toBe(true);
      if (layer === "pointQuiet") expect(scene.points).toHaveLength(0);
      expect(scene.empty).toBe(false);
    }
  });

  it("switches the two kinds of load point apart", () => {
    const mixed = plotNamed("offset-mho");
    const mixedLayout = layoutOf(mixed);
    const quiet = rxScene(mixed, mixedLayout, { hidden: new Set<RxLayer>(["pointOperating"]), selectedOption: null });
    const operating = rxScene(mixed, mixedLayout, { hidden: new Set<RxLayer>(["pointQuiet"]), selectedOption: null });
    expect(quiet.points.map((point) => point.operates)).toEqual([false]);
    expect(operating.points.map((point) => point.operates)).toEqual([true, true]);
    expect(quiet.pointsShown + operating.pointsShown).toBe(mixed.loadPoints.length);
  });

  it("takes its points away from the pointer and from the keys", () => {
    const hidden = new Set<RxLayer>(["limit", "pointQuiet"]);
    const stops = rxStops(plot, hidden);
    expect(stops.some((stop) => stop.kind === "load")).toBe(false);
    expect(stops.some((stop) => stop.kind === "shape" && plot.shapes[stop.shape]?.role === "limit")).toBe(false);
    const targets = rxHitTargets(plot, layout, hidden);
    expect(targets.every((target) => target.ref.kind === "shape" && plot.shapes[target.ref.shape]?.role !== "limit")).toBe(true);
    expect(rxStops(plot, new Set(RX_LAYERS))).toEqual([]);
  });

  it("everything switched off is not an empty plot: the note is for data that hold nothing", () => {
    const scene = rxScene(plot, layout, { hidden: new Set(RX_LAYERS), selectedOption: null });
    expect([...scene.lines, ...scene.regions, ...scene.points, ...scene.dots, ...scene.ends, ...scene.labels]).toHaveLength(0);
    expect(scene.empty).toBe(false);
    const nothing = rxScene(plotNamed("empty"), layoutOf(plotNamed("empty")), { hidden: NONE, selectedOption: null });
    expect(nothing.empty).toBe(true);
  });
});

describe("the points the pointer and the keys can read", () => {
  it("are every point of the data once: a closing repeat is the first point again", () => {
    for (const { plot, name } of RX_TEST_PLOTS) {
      const stops = rxStops(plot, NONE);
      const expected =
        plot.loadPoints.length +
        plot.shapes.reduce((sum, shape) => {
          const first = shape.points[0];
          const last = shape.points[shape.points.length - 1];
          const repeat = shape.closed && shape.points.length > 2 && first?.r === last?.r && first?.x === last?.x;
          return sum + shape.points.length - (repeat ? 1 : 0);
        }, 0);
      expect(stops, name).toHaveLength(expected);
      expect(new Set(stops.map((stop) => JSON.stringify(stop))).size, name).toBe(stops.length);
      for (const stop of stops) expect(pointOf(plot, stop), name).not.toBeNull();
    }
  });

  it("begin with the load points, then the characteristic", () => {
    const plot = plotNamed("offset-mho");
    const stops = rxStops(plot, NONE);
    expect(stops.slice(0, 3)).toEqual([{ kind: "load", index: 0 }, { kind: "load", index: 1 }, { kind: "load", index: 2 }]);
    const fourth = stops[3];
    expect(fourth?.kind === "shape" && plot.shapes[fourth.shape]?.role).toBe("characteristic");
  });

  it("leave out points that are not numbers", () => {
    const plot = plotNamed("extreme");
    const stops = rxStops(plot, NONE);
    expect(stops.filter((stop) => stop.kind === "load")).toEqual([{ kind: "load", index: 0 }, { kind: "load", index: 1 }]);
    expect(pointOf(plot, { kind: "load", index: 2 })).toBeNull();
    expect(pointOf(plot, { kind: "shape", shape: 2, point: 1 })).toBeNull();
    expect(pointOf(plot, { kind: "shape", shape: 99, point: 0 })).toBeNull();
  });

  it("under the pointer: the nearest drawn point, found at the place where it is drawn", () => {
    const plot = plotNamed("mho-with-load-encroachment");
    const layout = layoutOf(plot);
    const targets = rxHitTargets(plot, layout, NONE);
    for (const [index, load] of plot.loadPoints.entries()) {
      const at = place(layout, load);
      const hit = nearestTarget(targets, at.x + 1, at.y - 1);
      expect(hit?.target.ref).toEqual({ kind: "load", index });
    }
    const boundary = plot.shapes.findIndex((shape) => shape.role === "loadEncroachment");
    const corner = plot.shapes[boundary]?.points[1];
    if (!corner) throw new Error("missing");
    const at = place(layout, corner);
    expect(nearestTarget(targets, at.x - 2, at.y + 2)?.target.ref).toEqual({ kind: "shape", shape: boundary, point: 1 });
    // Only points in view can be under the pointer.
    for (const target of targets) {
      expect(target.x).toBeGreaterThanOrEqual(0);
      expect(target.x).toBeLessThanOrEqual(layout.rect.width);
      expect(target.y).toBeGreaterThanOrEqual(0);
      expect(target.y).toBeLessThanOrEqual(layout.rect.height);
    }
  });

  it("with the keys: point by point, line by line, round and round", () => {
    const stops: RxPointRef[] = [
      { kind: "load", index: 0 },
      { kind: "load", index: 1 },
      { kind: "shape", shape: 4, point: 0 },
      { kind: "shape", shape: 4, point: 1 },
      { kind: "shape", shape: 4, point: 2 },
      { kind: "shape", shape: 2, point: 0 },
      { kind: "shape", shape: 2, point: 1 },
    ];
    expect(stepStop(stops, null, 1, "point")).toEqual(stops[0]);
    expect(stepStop(stops, null, -1, "point")).toEqual(stops[6]);
    expect(stepStop(stops, stops[1] ?? null, 1, "point")).toEqual(stops[2]);
    expect(stepStop(stops, stops[6] ?? null, 1, "point")).toEqual(stops[0]);
    expect(stepStop(stops, stops[0] ?? null, -1, "point")).toEqual(stops[6]);
    expect(stepStop(stops, stops[3] ?? null, 1, "item")).toEqual(stops[5]);
    expect(stepStop(stops, stops[3] ?? null, -1, "item")).toEqual(stops[1]);
    expect(stepStop(stops, stops[0] ?? null, 1, "item")).toEqual(stops[1]);
    expect(stepStop(stops, stops[6] ?? null, 1, "item")).toEqual(stops[0]);
    expect(stepStop(stops, stops[0] ?? null, -1, "item")).toEqual(stops[5]);
    // A point that is no longer among the stops: start again.
    expect(stepStop(stops, { kind: "load", index: 9 }, 1, "point")).toEqual(stops[0]);
    expect(stepStop([], null, 1, "point")).toBeNull();
    expect(stepStop([stops[0] ?? { kind: "load", index: 0 }], stops[0] ?? null, 1, "item")).toEqual(stops[0]);
  });

  it("two references are the same when they name the same point", () => {
    expect(sameRef({ kind: "load", index: 1 }, { kind: "load", index: 1 })).toBe(true);
    expect(sameRef({ kind: "load", index: 1 }, { kind: "shape", shape: 1, point: 1 })).toBe(false);
    expect(sameRef({ kind: "shape", shape: 1, point: 2 }, { kind: "shape", shape: 1, point: 2 })).toBe(true);
    expect(sameRef({ kind: "shape", shape: 1, point: 2 }, { kind: "shape", shape: 1, point: 3 })).toBe(false);
    expect(sameRef(null, null)).toBe(true);
    expect(sameRef(null, { kind: "load", index: 0 })).toBe(false);
  });
});

describe("the readout", () => {
  const plot = plotNamed("offset-mho");

  it("gives R, X, magnitude and angle of a load point in primary ohms, and what the data say about it", () => {
    const readout = rxReadout(plot, { kind: "load", index: 0 }, layoutOf(plot));
    expect(readout?.title).toBe("Load point");
    expect(readout?.notes).toEqual(["Option 1a", "Configuration all-in-service", "Governing configuration of the option", "The element operates at this point"]);
    expect(readout?.rows).toEqual([
      { label: "R", value: "0.1452 ohm pri" },
      { label: "X", value: "0.2388 ohm pri" },
      { label: "|Z|", value: "0.2795 ohm pri" },
      { label: "Angle", value: "58.70 deg" },
    ]);
    const third = rxReadout(plot, { kind: "load", index: 2 }, layoutOf(plot));
    expect(third?.notes).toContain("The element does not operate at this point");
  });

  it("gives the same point in relay ohms by the factor of the data; the angle does not change", () => {
    const readout = rxReadout(plot, { kind: "load", index: 0 }, layoutOf(plot, "relay"));
    expect(readout?.rows).toEqual([
      { label: "R", value: "3.630 ohm sec" },
      { label: "X", value: "5.971 ohm sec" },
      { label: "|Z|", value: "6.988 ohm sec" },
      { label: "Angle", value: "58.70 deg" },
    ]);
  });

  it("says of which line a point is, which point of it, and that the line continues where it does", () => {
    const blinders = plotNamed("mho-with-blinders");
    const index = blinders.shapes.findIndex((shape) => shape.role === "blinder");
    const readout = rxReadout(blinders, { kind: "shape", shape: index, point: 1 }, layoutOf(blinders));
    expect(readout?.title).toBe("Blinder");
    expect(readout?.notes).toEqual(["blinder-1, point 2 of 2", "The line continues beyond what is drawn"]);
    const limit = plot.shapes.findIndex((shape) => shape.role === "limit" && shape.option === "1b");
    const onLimit = rxReadout(plot, { kind: "shape", shape: limit, point: 6 }, layoutOf(plot));
    expect(onLimit?.title).toBe("Limit of an option");
    expect(onLimit?.notes).toEqual(["Option 1b", "limit-1b, point 7 of 31"]);
    expect(onLimit?.rows[2]).toEqual({ label: "|Z|", value: "0.3094 ohm pri" });
    expect(onLimit?.rows[3]).toEqual({ label: "Angle", value: "0.00 deg" });
  });

  it("uses the names the screen gives for options and configurations", () => {
    const labels = { option: (id: string) => `Option ${id.toUpperCase()}`, configuration: () => "Unit 1 and Unit 2 in service" };
    const readout = rxReadout(plot, { kind: "load", index: 1 }, layoutOf(plot), labels);
    expect(readout?.notes.slice(0, 2)).toEqual(["Option 1B", "Unit 1 and Unit 2 in service"]);
    expect(optionLabel("1a")).toBe("Option 1a");
    expect(configurationLabel("c7")).toBe("Configuration c7");
  });

  it("is none for a point the data do not hold", () => {
    expect(rxReadout(plot, { kind: "load", index: 99 }, layoutOf(plot))).toBeNull();
    expect(rxReadout(plot, { kind: "shape", shape: 0, point: 999 }, layoutOf(plot))).toBeNull();
  });

  it("gives no angle to the origin, and keeps three digits of a value that is small for its unit", () => {
    expect(pointTexts({ r: 0, x: 0 }, "primary", 1)).toEqual({ r: "0.0000", x: "0.0000", magnitude: "0.0000", angle: NOT_A_NUMBER });
    expect(pointTexts({ r: 0.00012345, x: 0 }, "primary", 1).r).toBe("0.000123");
    expect(pointTexts({ r: 2150, x: -100 }, "relay", 0.002)).toEqual({ r: "4.300", x: "-0.200", magnitude: "4.305", angle: "-2.66" });
    expect(pointTexts({ r: -1, x: 0 }, "primary", 1).angle).toBe("180.00");
    expect(pointTexts({ r: Number.NaN, x: 1 }, "primary", 1)).toEqual({ r: NOT_A_NUMBER, x: "1.0000", magnitude: NOT_A_NUMBER, angle: NOT_A_NUMBER });
  });
});

describe("the text alternative", () => {
  it("lists every load point and every point of every shape, whatever is switched off or out of view", () => {
    for (const { plot, name } of RX_ALL_PLOTS) {
      const [loads, lines] = rxTable(plot, layoutOf(plot));
      expect(loads?.rows, name).toHaveLength(plot.loadPoints.length);
      const points = plot.shapes.reduce((sum, shape) => sum + Math.max(1, shape.points.length), 0);
      expect(lines?.rows, name).toHaveLength(points);
      for (const section of [loads, lines]) {
        for (const row of section?.rows ?? []) expect(row, name).toHaveLength(section?.columns.length ?? 0);
      }
    }
  });

  it("holds the numbers of the readout: the same point, the same texts", () => {
    const plot = plotNamed("forty-configurations");
    for (const unit of ["primary", "relay"] as const) {
      const layout = layoutOf(plot, unit);
      const [loads] = rxTable(plot, layout);
      plot.loadPoints.forEach((load, index) => {
        const readout = rxReadout(plot, { kind: "load", index }, layout);
        const row = loads?.rows[index] ?? [];
        expect(row.slice(0, 4)).toEqual([`Option ${load.option}`, `Configuration ${load.configurationId}`, load.governing ? "yes" : "no", load.operates ? "yes" : "no"]);
        const ohm = unit === "relay" ? " ohm sec" : " ohm pri";
        expect(readout?.rows.map((entry) => entry.value)).toEqual([`${row[4]}${ohm}`, `${row[5]}${ohm}`, `${row[6]}${ohm}`, `${row[7]} deg`]);
      });
    }
  });

  it("names the unit in its headers and has a caption for each table", () => {
    const plot = plotNamed("offset-mho");
    const [loads, lines] = rxTable(plot, layoutOf(plot, "relay"));
    expect(loads?.columns.map((column) => column.header)).toEqual([
      "Option",
      "Configuration",
      "Governing configuration",
      "Element operates",
      "R (ohm sec)",
      "X (ohm sec)",
      "|Z| (ohm sec)",
      "Angle (deg)",
    ]);
    expect(lines?.columns.map((column) => column.header).slice(0, 5)).toEqual(["Kind", "Shape", "Option", "Form", "Point"]);
    expect(loads?.caption).toContain("Load points");
    expect(lines?.caption).toContain("Lines");
    expect(loads?.columns.filter((column) => column.numeric)).toHaveLength(4);
  });

  it("says what kind of line each shape is and whether it is closed or continues", () => {
    const plot = plotNamed("mho-with-blinders");
    const [, lines] = rxTable(plot, layoutOf(plot));
    const forms = new Map((lines?.rows ?? []).map((row) => [row[0], row[3]]));
    expect(forms.get("Characteristic as set")).toBe("closed line");
    expect(forms.get("Operating region")).toBe("closed line");
    expect(forms.get("Blinder")).toBe("line that continues beyond what is drawn");
    expect(forms.get("Load ray of an option")).toBe("line that continues beyond what is drawn");
    expect(forms.get("Limit of an option")).toBe("line");
    expect(forms.get("Maximum torque angle line")).toBe("line");
    expect(new Set((lines?.rows ?? []).map((row) => row[0]))).toEqual(new Set(["Characteristic as set", "Operating region", "Blinder", "Limit of an option", "Maximum torque angle line", "Load ray of an option"]));
  });

  it("lists a point that is not a number as such, and a shape without points as having none", () => {
    const plot = plotNamed("extreme");
    const [loads, lines] = rxTable(plot, layoutOf(plot));
    expect(loads?.rows[2]?.slice(4)).toEqual([NOT_A_NUMBER, "0.0000", NOT_A_NUMBER, NOT_A_NUMBER]);
    const nothing = lines?.rows.find((row) => row[1] === "nothing");
    expect(nothing?.slice(3)).toEqual(["line", "no points", "", "", "", ""]);
    const broken = lines?.rows.filter((row) => row[1] === "broken") ?? [];
    expect(broken.map((row) => row[5])).toEqual(["-2000000000.0000", NOT_A_NUMBER, "1000000000.0000"]);
  });

  it("says so where the data hold no load points or no shapes", () => {
    const [loads, lines] = rxTable(plotNamed("empty"), layoutOf(plotNamed("empty")));
    expect(loads?.rows).toEqual([]);
    expect(loads?.empty).toBe("The plot data hold no load points.");
    expect(lines?.empty).toBe("The plot data hold no shapes.");
  });
});

describe("what is said about the drawing", () => {
  it("names every layer of the legend", () => {
    expect(Object.keys(RX_LAYER_LABEL).sort()).toEqual([...RX_LAYERS].sort());
    expect(new Set(Object.values(RX_LAYER_LABEL)).size).toBe(RX_LAYERS.length);
  });

  it("the summary counts what the data hold", () => {
    expect(rxSummary(plotNamed("offset-mho"))).toBe("9 lines and 3 load points; the element operates at 2 of them. The table gives every point.");
    expect(rxSummary(plotNamed("empty"))).toBe("0 lines and 0 load points; the element operates at 0 of them. The table gives every point.");
    expect(rxSummary(plotNamed("one-point"))).toContain("1 line and 1 load point;");
  });

  it("the caption gives the unit and the orientation of the plane in the words of the rules", () => {
    expect(rxCaptions({ unit: "primary" }, { pointsOutside: 0, pointsShown: 3, notDrawn: 0 })).toEqual(["R and X in primary ohms. Exported power is at +R."]);
    expect(rxCaptions({ unit: "relay" }, { pointsOutside: 0, pointsShown: 3, notDrawn: 0 })).toEqual(["R and X in relay ohms. Exported power is at +R."]);
  });

  it("the caption says how many load points the view leaves out and how many points cannot be drawn", () => {
    expect(rxCaptions({ unit: "primary" }, { pointsOutside: 1, pointsShown: 3, notDrawn: 0 })[1]).toBe("1 of 3 load points lies outside the view.");
    expect(rxCaptions({ unit: "primary" }, { pointsOutside: 39, pointsShown: 240, notDrawn: 0 })[1]).toBe("39 of 240 load points lie outside the view.");
    expect(rxCaptions({ unit: "primary" }, { pointsOutside: 0, pointsShown: 2, notDrawn: 1 })[1]).toBe("1 point of the data is not a number and is not drawn; the table lists it.");
    expect(rxCaptions({ unit: "primary" }, { pointsOutside: 0, pointsShown: 2, notDrawn: 2 })[1]).toBe("2 points of the data are not numbers and are not drawn; the table lists them.");
  });

  it("the counts of the caption are those of the scene", () => {
    const forty = plotNamed("forty-configurations");
    const layout = layoutOf(forty);
    const scene = rxScene(forty, layout, { hidden: NONE, selectedOption: null });
    const outside = forty.loadPoints.filter((load) => {
      const at = place(layout, load);
      return at.x < 0 || at.x > layout.rect.width || at.y < 0 || at.y > layout.rect.height;
    }).length;
    expect(scene.pointsShown).toBe(240);
    expect(scene.pointsOutside).toBe(outside);
    expect(outside).toBeGreaterThan(0);
    const extreme = plotNamed("extreme");
    const extremeScene = rxScene(extreme, layoutOf(extreme), { hidden: NONE, selectedOption: null });
    expect(extremeScene.notDrawn).toBe(2);
    expect(extremeScene.pointsShown).toBe(2);
    expect(extremeScene.pointsOutside).toBe(1);
  });

  it("the load points of governing configurations are drawn last, on top of the others", () => {
    const forty = plotNamed("forty-configurations");
    const scene = rxScene(forty, layoutOf(forty), { hidden: NONE, selectedOption: null });
    const firstGoverning = scene.points.findIndex((point) => point.governing);
    expect(firstGoverning).toBe(240 - 6);
    expect(scene.points.slice(firstGoverning).every((point) => point.governing)).toBe(true);
  });

  it("the characteristic is drawn over everything it is compared with", () => {
    const plot = plotNamed("mho-with-load-encroachment");
    const scene = rxScene(plot, layoutOf(plot), { hidden: NONE, selectedOption: null });
    expect(scene.lines[scene.lines.length - 1]?.role).toBe("characteristic");
    expect(scene.lines[0]?.role).toBe("limit");
  });
});

describe("the names of the limits", () => {
  it("stand at different vertices of arcs that lie close together", () => {
    const plot = plotNamed("six-options");
    const scene = rxScene(plot, layoutOf(plot), { hidden: NONE, selectedOption: null });
    expect(scene.labels.map((label) => label.text)).toEqual(["1a", "1b", "1c", "7a", "7b", "7a+10"]);
    expect(new Set(scene.labels.map((label) => label.point)).size).toBe(6);
  });

  it("move to the other side of their point where the edge of the plot leaves no room", () => {
    const plot = plotNamed("one-point");
    const narrow = rxLayout(plot, { width: 200, height: 160, view: null, unit: "primary" });
    const scene = rxScene(plot, narrow, { hidden: NONE, selectedOption: null });
    expect(scene.labels).toHaveLength(1);
    const label = scene.labels[0];
    if (!label) throw new Error("missing");
    expect(label.left || label.below).toBe(true);
  });

  it("are not written for a limit that is out of view", () => {
    const plot = plotNamed("offset-mho");
    const far = rxLayout(plot, { width: 640, height: 440, view: { x: { min: 5, max: 6 }, y: { min: 5, max: 6 } }, unit: "primary" });
    expect(rxScene(plot, far, { hidden: NONE, selectedOption: null }).labels).toEqual([]);
  });
});
