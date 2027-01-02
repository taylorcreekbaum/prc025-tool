import { describe, expect, it } from "vitest";
import { MAX_TICKS, formatScaled, linearTicks, logTicks, niceStep, stepValue, timesPowerOfTen } from "./ticks";

describe("the step of a linear axis", () => {
  it("is the smallest of 1, 2 or 5 times a power of ten that is not below what is asked", () => {
    expect(niceStep(0.03)).toEqual({ mantissa: 5, exponent: -2 });
    expect(niceStep(0.05)).toEqual({ mantissa: 5, exponent: -2 });
    expect(niceStep(0.051)).toEqual({ mantissa: 1, exponent: -1 });
    expect(niceStep(1)).toEqual({ mantissa: 1, exponent: 0 });
    expect(niceStep(1.2)).toEqual({ mantissa: 2, exponent: 0 });
    expect(niceStep(2.5)).toEqual({ mantissa: 5, exponent: 0 });
    expect(niceStep(700)).toEqual({ mantissa: 1, exponent: 3 });
    expect(niceStep(3e8)).toEqual({ mantissa: 5, exponent: 8 });
  });

  it("hits every power of ten exactly, from a trillionth to a trillion", () => {
    for (let exponent = -12; exponent <= 12; exponent += 1) {
      const power = timesPowerOfTen(1, exponent);
      expect(niceStep(power)).toEqual({ mantissa: 1, exponent });
      expect(stepValue(niceStep(power * 1.0001))).toBe(timesPowerOfTen(2, exponent));
    }
  });

  it("is 1 for a request that is not a positive number", () => {
    for (const bad of [0, -3, Number.NaN, Infinity]) expect(niceStep(bad)).toEqual({ mantissa: 1, exponent: 0 });
  });
});

describe("ticks of a linear axis", () => {
  it("stand at the whole multiples of the step, both ends included", () => {
    const ticks = linearTicks(-0.2, 0.5, { mantissa: 1, exponent: -1 });
    expect(ticks.map((tick) => tick.label)).toEqual(["-0.2", "-0.1", "0", "0.1", "0.2", "0.3", "0.4", "0.5"]);
    expect(ticks.every((tick) => tick.major)).toBe(true);
  });

  it("have round values: exactly the number their label says", () => {
    for (const [min, max, step] of [
      [-0.37, 0.41, { mantissa: 1, exponent: -1 }],
      [-0.37, 0.41, { mantissa: 5, exponent: -2 }],
      [-1234, 5678, { mantissa: 2, exponent: 3 }],
      [1e-7, 9e-7, { mantissa: 2, exponent: -7 }],
      [-3e9, 2e9, { mantissa: 5, exponent: 8 }],
    ] as const) {
      const ticks = linearTicks(min, max, step);
      expect(ticks.length).toBeGreaterThan(1);
      for (const tick of ticks) {
        expect(tick.value).toBe(Number(tick.label));
        expect(tick.value).toBeGreaterThanOrEqual(min);
        expect(tick.value).toBeLessThanOrEqual(max);
        const multiple = tick.value / stepValue(step);
        expect(Math.abs(multiple - Math.round(multiple))).toBeLessThan(1e-9);
      }
    }
  });

  it("write 0.3 and not 0.30000000000000004", () => {
    const ticks = linearTicks(0, 1, { mantissa: 1, exponent: -1 });
    expect(ticks.map((tick) => tick.value)).toEqual([0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1]);
  });

  it("keep the tick of an end that was rounded on its way here", () => {
    const ticks = linearTicks(0.1 + 0.2, 0.9, { mantissa: 1, exponent: -1 });
    expect(ticks[0]?.label).toBe("0.3");
  });

  it("are never more than an axis can carry", () => {
    const ticks = linearTicks(0, 1e9, { mantissa: 1, exponent: 0 });
    expect(ticks.length).toBeGreaterThan(10);
    expect(ticks.length).toBeLessThanOrEqual(MAX_TICKS + 1);
    for (const tick of ticks) expect(tick.value).toBe(Number(tick.label));
  });

  it("are none for a range that is no range", () => {
    expect(linearTicks(1, 0, { mantissa: 1, exponent: 0 })).toEqual([]);
    expect(linearTicks(Number.NaN, 1, { mantissa: 1, exponent: 0 })).toEqual([]);
    expect(linearTicks(0, Infinity, { mantissa: 1, exponent: 0 })).toEqual([]);
  });
});

describe("the text of a tick", () => {
  it("has a decimal point, no thousands separator and no trailing zeros", () => {
    expect(formatScaled(5, -2)).toBe("0.05");
    expect(formatScaled(-12, 1)).toBe("-120");
    expect(formatScaled(25, 2)).toBe("2500");
    expect(formatScaled(1234567, 0)).toBe("1234567");
    expect(formatScaled(30, -1)).toBe("3");
    expect(formatScaled(0, 5)).toBe("0");
    expect(formatScaled(-0, -3)).toBe("0");
  });

  it("is written with an exponent where plain digits would be too many", () => {
    expect(formatScaled(25, 8)).toBe("2.5e9");
    expect(formatScaled(1, 9)).toBe("1e9");
    expect(formatScaled(-5, 8)).toBe("-5e8");
    expect(formatScaled(2, -9)).toBe("2e-9");
    expect(formatScaled(15, -10)).toBe("1.5e-9");
  });
});

describe("ticks of a logarithmic axis", () => {
  it("have a major tick at every power of ten and minor ticks at 2 to 9 times it", () => {
    const ticks = logTicks(0.01, 1000, 500);
    const majors = ticks.filter((tick) => tick.major);
    expect(majors.map((tick) => tick.label)).toEqual(["0.01", "0.1", "1", "10", "100", "1000"]);
    const minors = ticks.filter((tick) => !tick.major);
    expect(minors).toHaveLength(5 * 8);
    expect(minors.slice(0, 8).map((tick) => tick.value)).toEqual([0.02, 0.03, 0.04, 0.05, 0.06, 0.07, 0.08, 0.09]);
  });

  it("label 2 and 5 where a decade is wide, and every minor tick where it is wider still", () => {
    const some = logTicks(1, 100, 400);
    expect(some.filter((tick) => tick.label !== null).map((tick) => tick.label)).toEqual(["1", "2", "5", "10", "20", "50", "100"]);
    const all = logTicks(1, 10, 500);
    expect(all.map((tick) => tick.label)).toEqual(["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]);
  });

  it("leave the minor ticks out and label every n-th decade where the decades are narrow", () => {
    const ticks = logTicks(1e-12, 1e18, 300);
    expect(ticks.every((tick) => tick.major)).toBe(true);
    expect(ticks).toHaveLength(31);
    const labelled = ticks.filter((tick) => tick.label !== null);
    expect(labelled.length).toBeLessThan(ticks.length);
    expect(labelled.length).toBeGreaterThanOrEqual(2);
  });

  it("keep within the range, whose ends need not be powers of ten", () => {
    const ticks = logTicks(3, 4000, 600);
    expect(ticks[0]?.value).toBe(3);
    expect(ticks[ticks.length - 1]?.value).toBe(4000);
    for (const tick of ticks) {
      expect(tick.value).toBeGreaterThanOrEqual(3);
      expect(tick.value).toBeLessThanOrEqual(4000);
    }
  });

  it("fall back on round linear ticks in a zoom between two minor lines", () => {
    const ticks = logTicks(810, 880, 500);
    expect(ticks.length).toBeGreaterThanOrEqual(2);
    for (const tick of ticks) {
      expect(tick.label).not.toBeNull();
      expect(tick.value).toBe(Number(tick.label));
    }
  });

  it("have round values: exactly the number their label says", () => {
    for (const tick of logTicks(1e-4, 1e6, 900)) {
      if (tick.label !== null) expect(tick.value).toBe(Number(tick.label));
      const mantissa = tick.value / 10 ** Math.floor(Math.log10(tick.value) + 1e-9);
      expect(Math.abs(mantissa - Math.round(mantissa))).toBeLessThan(1e-9);
    }
  });

  it("are none for a range that a logarithmic axis cannot have", () => {
    expect(logTicks(0, 10, 300)).toEqual([]);
    expect(logTicks(-1, 10, 300)).toEqual([]);
    expect(logTicks(10, 10, 300)).toEqual([]);
    expect(logTicks(1, Infinity, 300)).toEqual([]);
    expect(logTicks(1, 10, 0)).toEqual([]);
  });
});
