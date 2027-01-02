import { describe, expect, it } from "vitest";
import {
  DEFAULT_LIMITS,
  boundsOf,
  clampView,
  containEqual,
  isView,
  middle,
  padView,
  panView,
  reduceView,
  span,
  zoomView,
  type View,
} from "./view";

const view = (x0: number, x1: number, y0: number, y1: number): View => ({ x: { min: x0, max: x1 }, y: { min: y0, max: y1 } });

describe("the bounds of points", () => {
  it("are the smallest view that holds every finite point", () => {
    expect(boundsOf([{ x: 1, y: 5 }, { x: -2, y: 7 }, { x: 0, y: -1 }])).toEqual(view(-2, 1, -1, 7));
  });

  it("pass over points that are not numbers, and are null when there is no point", () => {
    expect(boundsOf([{ x: Number.NaN, y: 0 }, { x: 3, y: 4 }, { x: 1, y: Infinity }])).toEqual(view(3, 3, 4, 4));
    expect(boundsOf([])).toBeNull();
    expect(boundsOf([{ x: Number.NaN, y: Number.NaN }])).toBeNull();
  });
});

describe("room around a view", () => {
  it("is a share of its size on every side", () => {
    expect(padView(view(0, 10, -5, 5), 0.1)).toEqual(view(-1, 11, -6, 6));
  });

  it("is made first for a view without width or height", () => {
    const padded = padView(view(4, 4, 0, 0), 0);
    expect(padded).toEqual(view(2, 6, -1, 1));
    expect(isView(padded)).toBe(true);
  });
});

describe("equal scales", () => {
  it("grow the view about its middle until a unit of x and a unit of y have the same length", () => {
    const wide = containEqual(view(0, 1, 0, 1), 400, 200);
    expect(wide).toEqual(view(-0.5, 1.5, 0, 1));
    const tall = containEqual(view(0, 1, 0, 1), 200, 400);
    expect(tall).toEqual(view(0, 1, -0.5, 1.5));
    for (const [w, h] of [[640, 440], [320, 480], [1100, 300], [97, 531], [2000, 2000]] as const) {
      const equal = containEqual(view(-0.13, 0.41, -0.2, 0.37), w, h);
      expect(span(equal.x) / w).toBeCloseTo(span(equal.y) / h, 15);
      expect(equal.x.min).toBeLessThanOrEqual(-0.13);
      expect(equal.x.max).toBeGreaterThanOrEqual(0.41);
      expect(equal.y.min).toBeLessThanOrEqual(-0.2);
      expect(equal.y.max).toBeGreaterThanOrEqual(0.37);
      expect(middle(equal.x)).toBeCloseTo(0.14, 12);
      expect(middle(equal.y)).toBeCloseTo(0.085, 12);
    }
  });

  it("leave a view alone that has no size to compare", () => {
    const flat = view(0, 0, 0, 1);
    expect(containEqual(flat, 100, 100)).toBe(flat);
    const good = view(0, 1, 0, 1);
    expect(containEqual(good, 0, 100)).toBe(good);
  });
});

describe("zoom and pan", () => {
  it("zoom keeps the point under the pointer where it is", () => {
    const zoomed = zoomView(view(0, 10, 0, 10), 2, { x: 2, y: 8 });
    expect(zoomed).toEqual(view(1, 6, 4, 9));
    // The point is at the same share of the view before and after.
    expect((2 - zoomed.x.min) / span(zoomed.x)).toBeCloseTo(0.2, 12);
    expect((8 - zoomed.y.min) / span(zoomed.y)).toBeCloseTo(0.8, 12);
  });

  it("zoom in and out by the same factor comes back to the same view", () => {
    const start = view(-0.3, 0.5, -0.2, 0.4);
    const back = zoomView(zoomView(start, 1.25, { x: 0.1, y: 0.1 }), 1 / 1.25, { x: 0.1, y: 0.1 });
    expect(back.x.min).toBeCloseTo(start.x.min, 12);
    expect(back.x.max).toBeCloseTo(start.x.max, 12);
    expect(back.y.min).toBeCloseTo(start.y.min, 12);
    expect(back.y.max).toBeCloseTo(start.y.max, 12);
  });

  it("zoom keeps the ratio of the two spans, so equal scales stay equal", () => {
    const start = containEqual(view(-0.3, 0.5, -0.2, 0.4), 640, 440);
    const zoomed = zoomView(start, 3.7, { x: 0.21, y: -0.05 });
    expect(span(zoomed.x) / span(zoomed.y)).toBeCloseTo(span(start.x) / span(start.y), 12);
  });

  it("pan moves the view and keeps its size", () => {
    expect(panView(view(0, 10, 0, 4), 3, -1)).toEqual(view(3, 13, -1, 3));
  });

  it("ignores a factor or a distance that is not a number", () => {
    const start = view(0, 1, 0, 1);
    expect(zoomView(start, 0, { x: 0, y: 0 })).toBe(start);
    expect(zoomView(start, Number.NaN, { x: 0, y: 0 })).toBe(start);
    expect(panView(start, Infinity, 0)).toBe(start);
  });
});

describe("the limits of a view", () => {
  const fit = view(0, 10, 0, 10);

  it("stop the zoom at the largest magnification and the largest reduction", () => {
    const close = clampView(zoomView(fit, 1e6, { x: 5, y: 5 }), fit);
    expect(span(fit.x) / span(close.x)).toBeCloseTo(DEFAULT_LIMITS.maxIn, 6);
    const far = clampView(zoomView(fit, 1e-6, { x: 5, y: 5 }), fit);
    expect(span(far.x) / span(fit.x)).toBeCloseTo(DEFAULT_LIMITS.maxOut, 6);
    expect(span(far.x)).toBeCloseTo(span(far.y), 9);
  });

  it("keep the middle of the view within reach of the data", () => {
    const lost = clampView(panView(fit, 1e9, -1e9), fit);
    expect(middle(lost.x)).toBe(5 + 10 * DEFAULT_LIMITS.maxOut * 0.5);
    expect(middle(lost.y)).toBe(5 - 10 * DEFAULT_LIMITS.maxOut * 0.5);
    expect(span(lost.x)).toBe(10);
  });

  it("leave a view within the limits as it is", () => {
    const inside = view(2, 4, 3, 5);
    expect(clampView(inside, fit)).toBe(inside);
  });

  it("give the fitted view for a view that is none", () => {
    expect(clampView(view(1, 1, 0, 1), fit)).toBe(fit);
  });
});

describe("the view under an action", () => {
  const fit = view(0, 10, 0, 10);

  it("fit is null: the plot follows its data and its size again", () => {
    expect(reduceView(view(1, 2, 1, 2), fit, { type: "fit" })).toBeNull();
  });

  it("zoom without a place is about the middle", () => {
    expect(reduceView(fit, fit, { type: "zoom", factor: 2 })).toEqual(view(2.5, 7.5, 2.5, 7.5));
  });

  it("zoom about a place, pan, and centre on a point", () => {
    expect(reduceView(fit, fit, { type: "zoom", factor: 2, at: { x: 0, y: 0 } })).toEqual(view(0, 5, 0, 5));
    expect(reduceView(fit, fit, { type: "pan", dx: 1, dy: 2 })).toEqual(view(1, 11, 2, 12));
    expect(reduceView(fit, fit, { type: "center", at: { x: 20, y: -3 } })).toEqual(view(15, 25, -8, 2));
  });
});
