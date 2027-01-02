import { describe, expect, it } from "vitest";
import { parsePath } from "../testing/svg";
import { linePath, px } from "./path";

describe("a pixel coordinate as written", () => {
  it("has two decimals at most, no trailing zeros and never a negative zero", () => {
    expect(px(12)).toBe("12");
    expect(px(12.5)).toBe("12.5");
    expect(px(12.345)).toBe("12.35");
    expect(px(1 / 3)).toBe("0.33");
    expect(px(-0.001)).toBe("0");
    expect(px(-0)).toBe("0");
    expect(px(-7.126)).toBe("-7.13");
  });
});

describe("path data of a line", () => {
  it("has one vertex for every point, in the order of the points, joined by straight lines", () => {
    const d = linePath([{ x: 0, y: 0 }, { x: 10, y: 5 }, { x: 20.25, y: -3 }], false);
    expect(d).toBe("M0 0L10 5L20.25 -3");
    expect(parsePath(d)).toEqual([{ vertices: [{ x: 0, y: 0 }, { x: 10, y: 5 }, { x: 20.25, y: -3 }], closed: false }]);
  });

  it("closes a closed line, and writes a last point that repeats the first only once", () => {
    const square = [{ x: 0, y: 0 }, { x: 4, y: 0 }, { x: 4, y: 4 }, { x: 0, y: 4 }];
    expect(linePath(square, true)).toBe("M0 0L4 0L4 4L0 4Z");
    expect(linePath([...square, { x: 0, y: 0 }], true)).toBe("M0 0L4 0L4 4L0 4Z");
    // An open line keeps its repeat: it is a point of the data like any other.
    expect(linePath([...square, { x: 0, y: 0 }], false)).toBe("M0 0L4 0L4 4L0 4L0 0");
  });

  it("drops a closing point only when it is the first point exactly, not one that merely rounds to it", () => {
    const d = linePath([{ x: 0, y: 0 }, { x: 4, y: 0 }, { x: 4, y: 4 }, { x: 0.001, y: 0 }], true);
    expect(parsePath(d)[0]?.vertices).toHaveLength(4);
  });

  it("breaks the line at a point without a place and invents nothing in between", () => {
    const d = linePath([{ x: 0, y: 0 }, { x: 1, y: 1 }, { x: Number.NaN, y: 2 }, { x: 3, y: 3 }, { x: 4, y: 4 }], true);
    expect(d).toBe("M0 0L1 1M3 3L4 4");
    expect(parsePath(d).map((part) => part.closed)).toEqual([false, false]);
  });

  it("writes one point as that point, and nothing for no point", () => {
    expect(linePath([{ x: 2, y: 3 }], true)).toBe("M2 3");
    expect(linePath([], false)).toBe("");
    expect(linePath([{ x: Infinity, y: 0 }], false)).toBe("");
  });

  it("gives the same text for the same points", () => {
    const points = Array.from({ length: 73 }, (_, index) => ({ x: Math.cos(index / 7) * 100, y: Math.sin(index / 7) * 100 }));
    expect(linePath(points, true)).toBe(linePath(points.map((point) => ({ ...point })), true));
    expect(linePath(points, true)).not.toMatch(/NaN|Infinity|e[+-]?\d/);
  });
});
