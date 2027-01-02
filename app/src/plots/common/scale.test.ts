import { describe, expect, it } from "vitest";
import { fromSpace, linearScale, logScale, pixelsPerUnit, scaleFromSpace, toSpace } from "./scale";

describe("linear scale", () => {
  const scale = linearScale([-2, 6], [0, 400]);

  it("puts the ends of the domain on the ends of the range and is straight between them", () => {
    expect(scale.toPixel(-2)).toBe(0);
    expect(scale.toPixel(6)).toBe(400);
    expect(scale.toPixel(2)).toBe(200);
    expect(scale.toPixel(0)).toBe(100);
  });

  it("reads a position back to the value it came from", () => {
    for (const value of [-2, -0.37, 0, 1e-9, 3.25, 6, 17]) {
      expect(scale.toValue(scale.toPixel(value))).toBeCloseTo(value, 12);
    }
  });

  it("serves a vertical axis, where the pixel position falls as the value rises", () => {
    const vertical = linearScale([0, 10], [300, 0]);
    expect(vertical.toPixel(0)).toBe(300);
    expect(vertical.toPixel(10)).toBe(0);
    expect(vertical.toValue(150)).toBe(5);
    expect(pixelsPerUnit(vertical)).toBe(-30);
    expect(pixelsPerUnit(scale)).toBe(50);
  });

  it("gives no position to a value that is not a number", () => {
    expect(Number.isNaN(scale.toPixel(Number.NaN))).toBe(true);
    expect(Number.isNaN(scale.toPixel(Infinity))).toBe(true);
  });
});

describe("logarithmic scale", () => {
  const scale = logScale([0.01, 1000], [0, 500]);

  it("gives every decade the same length", () => {
    expect(scale.toPixel(0.01)).toBeCloseTo(0, 9);
    expect(scale.toPixel(0.1)).toBeCloseTo(100, 9);
    expect(scale.toPixel(1)).toBeCloseTo(200, 9);
    expect(scale.toPixel(1000)).toBeCloseTo(500, 9);
    expect(scale.toPixel(20) - scale.toPixel(2)).toBeCloseTo(100, 9);
  });

  it("reads a position back to the value it came from", () => {
    for (const value of [0.01, 0.0137, 1, 42, 999.5]) {
      expect(scale.toValue(scale.toPixel(value)) / value).toBeCloseTo(1, 12);
    }
  });

  it("gives no position to zero or to a negative value", () => {
    expect(Number.isNaN(scale.toPixel(0))).toBe(true);
    expect(Number.isNaN(scale.toPixel(-5))).toBe(true);
  });

  it("keeps its domain in values although it is straight in logarithms", () => {
    expect(scale.domain[0]).toBeCloseTo(0.01, 12);
    expect(scale.domain[1]).toBeCloseTo(1000, 9);
    expect(toSpace("log", 100)).toBe(2);
    expect(fromSpace("log", 3)).toBe(1000);
    expect(toSpace("linear", 100)).toBe(100);
  });
});

describe("a scale from a domain that cannot be drawn", () => {
  it("makes room around a single value and never divides by zero", () => {
    const one = linearScale([5, 5], [0, 100]);
    expect(one.domain).toEqual([2.5, 7.5]);
    expect(one.toPixel(5)).toBe(50);
    const zero = linearScale([0, 0], [0, 100]);
    expect(zero.domain).toEqual([-1, 1]);
    expect(Number.isFinite(zero.toPixel(0.3))).toBe(true);
  });

  it("takes a domain given the wrong way round in ascending order", () => {
    const scale = linearScale([8, 2], [0, 60]);
    expect(scale.domain).toEqual([2, 8]);
    expect(scale.toPixel(2)).toBe(0);
  });

  it("replaces ends that are not numbers, and a logarithmic domain that is not above zero", () => {
    expect(linearScale([Number.NaN, 4], [0, 100]).domain).toEqual([0, 1]);
    expect(scaleFromSpace("linear", [0, Infinity], [0, 100]).domain).toEqual([0, 1]);
    const log = logScale([-1, 0], [0, 100]);
    expect(log.domain).toEqual([1, 10]);
    expect(log.toPixel(10)).toBe(100);
  });

  it("gives a range without length one pixel", () => {
    const scale = linearScale([0, 1], [40, 40]);
    expect(scale.range).toEqual([40, 41]);
    expect(Number.isFinite(scale.toValue(40.5))).toBe(true);
  });
});
