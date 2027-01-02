import { describe, expect, it } from "vitest";
import { DECIMALS, NOT_A_NUMBER, UNIT_TEXT, formatAdaptive, formatFixed, withUnit } from "./format";

describe("a number with a fixed count of decimals", () => {
  it("is rounded half away from zero on its shortest decimal form", () => {
    expect(formatFixed(1.005, 2)).toBe("1.01");
    expect(formatFixed(-1.005, 2)).toBe("-1.01");
    expect(formatFixed(0.125, 2)).toBe("0.13");
    expect(formatFixed(2.5, 0)).toBe("3");
    expect(formatFixed(-2.5, 0)).toBe("-3");
    expect(formatFixed(0.28345, 4)).toBe("0.2835");
    expect(formatFixed(1.45, 1)).toBe("1.5");
    expect(formatFixed(8.345, 2)).toBe("8.35");
  });

  it("carries through a run of nines", () => {
    expect(formatFixed(0.99995, 4)).toBe("1.0000");
    expect(formatFixed(9.9996, 3)).toBe("10.000");
    expect(formatFixed(199.9999, 2)).toBe("200.00");
  });

  it("has a decimal point, no thousands separator and exactly the decimals asked for", () => {
    expect(formatFixed(1234567.891, 2)).toBe("1234567.89");
    expect(formatFixed(3, 4)).toBe("3.0000");
    expect(formatFixed(0.1, 3)).toBe("0.100");
    expect(formatFixed(12, 0)).toBe("12");
    expect(formatFixed(1e21, 1)).toBe("1000000000000000000000.0");
    expect(formatFixed(1.5e-7, 3)).toBe("0.000");
    expect(formatFixed(6e-4, 3)).toBe("0.001");
  });

  it("writes a zero without a sign", () => {
    expect(formatFixed(-0.00001, 2)).toBe("0.00");
    expect(formatFixed(-0, 2)).toBe("0.00");
    expect(formatFixed(0, 0)).toBe("0");
  });

  it("says so when the value is not a number", () => {
    expect(formatFixed(Number.NaN, 2)).toBe(NOT_A_NUMBER);
    expect(formatFixed(Infinity, 2)).toBe(NOT_A_NUMBER);
    expect(formatAdaptive(-Infinity, 2)).toBe(NOT_A_NUMBER);
  });
});

describe("a number that keeps three significant digits", () => {
  it("has the decimals of its unit where those show enough", () => {
    expect(formatAdaptive(0.2795, DECIMALS.ohmPrimary)).toBe("0.2795");
    expect(formatAdaptive(131.5, DECIMALS.ohmPrimary)).toBe("131.5000");
    expect(formatAdaptive(6.9875, DECIMALS.ohmSecondary)).toBe("6.988");
    expect(formatAdaptive(0, DECIMALS.ohmPrimary)).toBe("0.0000");
  });

  it("has more decimals where the value would otherwise lose its digits", () => {
    expect(formatAdaptive(0.00012345, 4)).toBe("0.000123");
    expect(formatAdaptive(0.000559, 3)).toBe("0.000559");
    expect(formatAdaptive(-0.0000071, 3)).toBe("-0.00000710");
  });

  it("is written with an exponent where it is too small or too large to write out", () => {
    expect(formatAdaptive(1.2345e-15, 4)).toBe("1.23e-15");
    expect(formatAdaptive(2.5e17, 4)).toBe("2.50e17");
    expect(formatAdaptive(-1e-300, 4)).toBe("-1.00e-300");
  });
});

describe("units", () => {
  it("are the texts of the engine, a space after the number", () => {
    expect(withUnit("0.2795", UNIT_TEXT.ohmPrimary)).toBe("0.2795 ohm pri");
    expect(withUnit("6.988", UNIT_TEXT.ohmSecondary)).toBe("6.988 ohm sec");
    expect(withUnit("58.70", UNIT_TEXT.degree)).toBe("58.70 deg");
    expect(withUnit("1", "")).toBe("1");
  });
});
