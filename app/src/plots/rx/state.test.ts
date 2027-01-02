import { describe, expect, it } from "vitest";
import { pixelsPerUnit } from "../common/scale";
import { DEFAULT_LIMITS, span } from "../common/view";
import { rxTestPlot } from "../testdata/rx";
import { place, rxHitTargets, rxLayout, rxStops, type RxLayer, type RxLayout, type RxPointRef } from "./model";
import { draggedView, hoveredRef, movedView, steppedTo, toggledLayer, zoomedView } from "./state";

const plot = rxTestPlot("mho-with-blinders").plot;
const NONE: ReadonlySet<RxLayer> = new Set();
const at = (view: RxLayout["view"] | null) => rxLayout(plot, { width: 640, height: 440, view, unit: "primary" });
const fitted = at(null);

describe("zoom", () => {
  it("about the pointer keeps the point under the pointer where it is", () => {
    const pointer = { x: 410, y: 95 };
    const before = { r: fitted.x.toValue(pointer.x), x: fitted.y.toValue(pointer.y) };
    const zoomed = at(zoomedView(fitted, 1.25 ** 4, pointer));
    expect(zoomed.fitted).toBe(false);
    expect(zoomed.x.toPixel(before.r)).toBeCloseTo(pointer.x, 6);
    expect(zoomed.y.toPixel(before.x)).toBeCloseTo(pointer.y, 6);
    expect(pixelsPerUnit(zoomed.x) / pixelsPerUnit(fitted.x)).toBeCloseTo(1.25 ** 4, 9);
  });

  it("without a place is about the middle of the view", () => {
    const zoomed = at(zoomedView(fitted, 2, null));
    const middle = { x: fitted.rect.width / 2, y: fitted.rect.height / 2 };
    expect(zoomed.x.toValue(middle.x)).toBeCloseTo(fitted.x.toValue(middle.x), 12);
    expect(zoomed.y.toValue(middle.y)).toBeCloseTo(fitted.y.toValue(middle.y), 12);
    expect(span(zoomed.view.x)).toBeCloseTo(span(fitted.view.x) / 2, 12);
  });

  it("in and out again is the view it started from", () => {
    const pointer = { x: 100, y: 300 };
    const back = at(zoomedView(at(zoomedView(fitted, 1.25, pointer)), 1 / 1.25, pointer));
    expect(back.view.x.min).toBeCloseTo(fitted.view.x.min, 12);
    expect(back.view.y.max).toBeCloseTo(fitted.view.y.max, 12);
  });

  it("stops at the largest magnification and the largest reduction", () => {
    let layout = fitted;
    // The limits are against the fitted view of the plot area as it is then: longer numbers leave it a little narrower.
    for (let press = 0; press < 80; press += 1) layout = at(zoomedView(layout, 1.25, null));
    const closest = span(layout.fit.x) / span(layout.view.x);
    expect(closest).toBeGreaterThan(DEFAULT_LIMITS.maxIn * 0.9);
    expect(closest).toBeLessThan(DEFAULT_LIMITS.maxIn * 1.1);
    expect(span(at(zoomedView(layout, 1.25, null)).view.x)).toBeCloseTo(span(layout.view.x), 12);
    for (let press = 0; press < 160; press += 1) layout = at(zoomedView(layout, 1 / 1.25, null));
    const furthest = span(layout.view.x) / span(layout.fit.x);
    expect(furthest).toBeGreaterThan(DEFAULT_LIMITS.maxOut * 0.9);
    expect(furthest).toBeLessThan(DEFAULT_LIMITS.maxOut * 1.1);
    expect(span(at(zoomedView(layout, 1 / 1.25, null)).view.x)).toBeCloseTo(span(layout.view.x), 9);
    expect(Math.abs(pixelsPerUnit(layout.x) / pixelsPerUnit(layout.y) + 1)).toBeLessThan(1e-9);
  });
});

describe("drag and the arrow keys", () => {
  it("a drag moves what was under the pointer with the pointer", () => {
    const start = { x: 200, y: 150 };
    const under = { r: fitted.x.toValue(start.x), x: fitted.y.toValue(start.y) };
    const dragged = at(draggedView(fitted, 37, -22));
    expect(dragged.x.toPixel(under.r)).toBeCloseTo(start.x + 37, 6);
    expect(dragged.y.toPixel(under.x)).toBeCloseTo(start.y - 22, 6);
    expect(span(dragged.view.x)).toBeCloseTo(span(fitted.view.x), 12);
  });

  it("an arrow key moves the view by a share of its size: right shows more of +R, up more of +X", () => {
    const right = at(movedView(fitted, 0.1, 0));
    expect(right.view.x.min - fitted.view.x.min).toBeCloseTo(span(fitted.view.x) * 0.1, 12);
    expect(right.view.y.min).toBeCloseTo(fitted.view.y.min, 12);
    expect(right.view.y.max).toBeCloseTo(fitted.view.y.max, 12);
    const up = at(movedView(fitted, 0, 0.1));
    expect(up.view.y.max - fitted.view.y.max).toBeCloseTo(span(fitted.view.y) * 0.1, 12);
  });

  it("the fitted view of the moved plot is still the fitted view: Fit brings it back", () => {
    const moved = at(movedView(at(zoomedView(fitted, 3, { x: 10, y: 10 })), 0.3, -0.2));
    expect(moved.fit).toEqual(fitted.view);
    expect(at(null).view).toEqual(fitted.view);
  });
});

describe("the layers of the legend", () => {
  it("are switched one at a time, and back", () => {
    const one = toggledLayer(NONE, "limit");
    expect([...one]).toEqual(["limit"]);
    const two = toggledLayer(one, "blinder");
    expect([...two].sort()).toEqual(["blinder", "limit"]);
    expect([...toggledLayer(two, "limit")]).toEqual(["blinder"]);
    expect(NONE.size).toBe(0);
  });
});

describe("the point the readout is on", () => {
  const targets = rxHitTargets(plot, fitted, NONE);

  it("follows the pointer to the nearest drawn point, and is none when the pointer is away from all of them", () => {
    const load = plot.loadPoints[1];
    if (!load) throw new Error("missing");
    const mark = place(fitted, load);
    // On the mark, on the side where a vertex of the limit lies closer to the pointer than the middle of the mark.
    expect(hoveredRef(targets, { x: mark.x + 2, y: mark.y + 1 }, null)).toEqual({ kind: "load", index: 1 });
    // Beside the mark, on the next vertex of the limit.
    const limit = plot.shapes.findIndex((shape) => shape.role === "limit" && shape.option === "1b");
    const beside = plot.shapes[limit]?.points[16];
    const under = plot.shapes[limit]?.points[17];
    if (!beside || !under) throw new Error("missing");
    const corner = place(fitted, beside);
    expect(hoveredRef(targets, { x: corner.x + 1, y: corner.y - 1 }, null)).toEqual({ kind: "shape", shape: limit, point: 16 });
    // The vertex that lies under the mark in the fitted view is read after a zoom that takes it out from under it.
    const covered = place(fitted, under);
    expect(Math.hypot(covered.x - mark.x, covered.y - mark.y)).toBeLessThan(5);
    expect(hoveredRef(targets, { x: covered.x + 1, y: covered.y }, null)).toEqual({ kind: "load", index: 1 });
    const closer = at(zoomedView(fitted, 8, mark));
    const uncovered = place(closer, under);
    expect(hoveredRef(rxHitTargets(plot, closer, NONE), uncovered, null)).toEqual({ kind: "shape", shape: limit, point: 17 });
    expect(hoveredRef(targets, { x: 5, y: fitted.rect.height - 5 }, { kind: "load", index: 1 })).toBeNull();
    expect(hoveredRef(targets, null, { kind: "load", index: 1 })).toBeNull();
  });

  it("stays the same reference while the pointer stays on the same point", () => {
    const load = plot.loadPoints[0];
    if (!load) throw new Error("missing");
    const mark = place(fitted, load);
    const previous: RxPointRef = { kind: "load", index: 0 };
    expect(hoveredRef(targets, { x: mark.x - 1, y: mark.y }, previous)).toBe(previous);
  });

  it("moves with the keys, and the view follows to a point that is outside it", () => {
    const stops = rxStops(plot, NONE);
    const first = steppedTo(plot, fitted, null, stops, null, 1, "point");
    expect(first.active).toEqual({ kind: "load", index: 0 });
    expect(first.view).toBeNull();

    // The end of a blinder lies far outside the fitted view.
    const blinder = plot.shapes.findIndex((shape) => shape.role === "blinder");
    const before: RxPointRef = { kind: "shape", shape: blinder, point: 0 };
    const stepped = steppedTo(plot, fitted, null, stops, before, 1, "point");
    expect(stepped.active).toEqual({ kind: "shape", shape: blinder, point: 1 });
    const end = plot.shapes[blinder]?.points[1];
    if (!end || !stepped.view) throw new Error("the view did not follow");
    const moved = at(stepped.view);
    const where = place(moved, end);
    expect(where.x).toBeCloseTo(moved.rect.width / 2, 6);
    expect(where.y).toBeCloseTo(moved.rect.height / 2, 6);
    expect(span(moved.view.x)).toBeCloseTo(span(fitted.view.x), 9);
  });

  it("is none when there is nothing to step to, and the view stays", () => {
    const view = zoomedView(fitted, 2, null);
    expect(steppedTo(plot, fitted, view, [], null, 1, "point")).toEqual({ active: null, view });
  });
});
