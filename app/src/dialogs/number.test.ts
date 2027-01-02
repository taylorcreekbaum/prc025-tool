import { describe, expect, it } from "vitest";
import { formatNumberInput, normalizeNumberText, parseNumberInput, understoodAs } from "./number";

describe("parseNumberInput", () => {
  it("reads plain, signed and decimal numbers", () => {
    expect(parseNumberInput("12")).toEqual({ kind: "value", value: 12 });
    expect(parseNumberInput("-3.5")).toEqual({ kind: "value", value: -3.5 });
    expect(parseNumberInput("+0.25")).toEqual({ kind: "value", value: 0.25 });
    expect(parseNumberInput(".5")).toEqual({ kind: "value", value: 0.5 });
    expect(parseNumberInput("5.")).toEqual({ kind: "value", value: 5 });
  });

  it("accepts exponent notation", () => {
    expect(parseNumberInput("1e3")).toEqual({ kind: "value", value: 1000 });
    expect(parseNumberInput("2.5E-2")).toEqual({ kind: "value", value: 0.025 });
    expect(parseNumberInput("1e+2")).toEqual({ kind: "value", value: 100 });
  });

  it("trims surrounding blanks", () => {
    expect(parseNumberInput("  22 ")).toEqual({ kind: "value", value: 22 });
    expect(parseNumberInput("\t0.9\n")).toEqual({ kind: "value", value: 0.9 });
  });

  it("keeps not entered distinct from zero", () => {
    expect(parseNumberInput("")).toEqual({ kind: "empty" });
    expect(parseNumberInput("   ")).toEqual({ kind: "empty" });
    expect(parseNumberInput("0")).toEqual({ kind: "value", value: 0 });
    expect(parseNumberInput("0.0")).toEqual({ kind: "value", value: 0 });
  });

  it("never produces negative zero", () => {
    const parsed = parseNumberInput("-0");
    expect(parsed.kind).toBe("value");
    if (parsed.kind === "value") expect(Object.is(parsed.value, -0)).toBe(false);
  });

  it("treats half-typed and malformed entries as invalid, never NaN", () => {
    for (const text of ["-", "+", ".", "1e", "1e-", "e3", "12.3.4", "1,5,2", ",", "abc", "12a", "0x10", "Infinity", "NaN", "1 2", "12 34", "1'23", "--1", "x10^3", "2x10^"]) {
      const parsed = parseNumberInput(text);
      expect(parsed.kind, text).toBe("invalid");
    }
  });

  it("rejects values too large to represent", () => {
    expect(parseNumberInput("1e999").kind).toBe("invalid");
  });

  it("reports an empty entry when a value is required", () => {
    expect(parseNumberInput(" ", { required: true })).toEqual({ kind: "invalid", message: "Enter a value." });
  });

  it("applies min, max, positive and integer rules with a message", () => {
    expect(parseNumberInput("0", { positive: true })).toEqual({ kind: "invalid", message: "Must be greater than 0." });
    expect(parseNumberInput("-1", { positive: true }).kind).toBe("invalid");
    expect(parseNumberInput("0.001", { positive: true })).toEqual({ kind: "value", value: 0.001 });
    expect(parseNumberInput("0.4", { min: 0.5 })).toEqual({ kind: "invalid", message: "Must be at least 0.5." });
    expect(parseNumberInput("0.5", { min: 0.5 })).toEqual({ kind: "value", value: 0.5 });
    expect(parseNumberInput("1.01", { max: 1 })).toEqual({ kind: "invalid", message: "Must be at most 1." });
    expect(parseNumberInput("1", { min: 0, max: 1 })).toEqual({ kind: "value", value: 1 });
    expect(parseNumberInput("2.5", { integer: true })).toEqual({ kind: "invalid", message: "Enter a whole number." });
    expect(parseNumberInput("3", { integer: true })).toEqual({ kind: "value", value: 3 });
  });
});

describe("formatNumberInput", () => {
  it("shows nothing for a value that was not entered", () => {
    expect(formatNumberInput(null)).toBe("");
    expect(formatNumberInput(undefined)).toBe("");
    expect(formatNumberInput(Number.NaN)).toBe("");
  });

  it("round-trips stored values", () => {
    for (const value of [0, 22, 0.85, 12.14, 1000, 1e-7, 903.5, -4]) {
      const parsed = parseNumberInput(formatNumberInput(value));
      expect(parsed).toEqual({ kind: "value", value });
    }
  });
});

describe("numbers as a user types them", () => {
  const read = (text: string) => {
    const parsed = parseNumberInput(text);
    return parsed.kind === "value" ? parsed.value : parsed.kind;
  };

  it("reads a decimal comma", () => {
    expect(read("1,5")).toBe(1.5);
    expect(read("-0,25")).toBe(-0.25);
    expect(read(",5")).toBe(0.5);
    expect(read("13,8")).toBe(13.8);
  });

  it("reads digits in groups of three", () => {
    expect(read("1 250")).toBe(1250);
    expect(read("1\u00a0250,5")).toBe(1250.5);
    expect(read("12'500")).toBe(12500);
    expect(read("1,250.5")).toBe(1250.5);
    expect(read("1.250,5")).toBe(1250.5);
    expect(read("1,234,567")).toBe(1234567);
  });

  it("takes a single comma for the decimal separator, and shows it", () => {
    // "1,234" can be meant either way; it is read as 1.234 and the dialog says so.
    expect(read("1,234")).toBe(1.234);
    expect(understoodAs("1,234")).toBe("1.234");
  });

  it("reads exponents and powers of ten", () => {
    expect(read("1,5e3")).toBe(1500);
    expect(read("1.5x10^3")).toBe(1500);
    expect(read("1.5 × 10^-2")).toBe(0.015);
    expect(read("10^3")).toBe(1000);
    expect(read("2E+2")).toBe(200);
  });

  it("reads the minus sign of a word processor", () => {
    expect(read("\u22123,5")).toBe(-3.5);
  });

  it("gives the plain form of an entry, or null when it is no number", () => {
    expect(normalizeNumberText("1 250,5")).toBe("1250.5");
    expect(normalizeNumberText("12..5")).toBeNull();
    expect(normalizeNumberText("1 2")).toBeNull();
  });

  it("says what was understood only where the entry is not already plain", () => {
    expect(understoodAs("13,8")).toBe("13.8");
    expect(understoodAs("1e3")).toBe("1000");
    expect(understoodAs("1 250")).toBe("1250");
    expect(understoodAs("13.8")).toBeNull();
    expect(understoodAs("-0.5")).toBeNull();
    expect(understoodAs("")).toBeNull();
    expect(understoodAs("abc")).toBeNull();
  });

  it("checks limits that are not themselves allowed, and listed values", () => {
    expect(parseNumberInput("0", { min: 0, minExclusive: true })).toEqual({ kind: "invalid", message: "Must be greater than 0." });
    expect(parseNumberInput("0,1", { min: 0, minExclusive: true })).toEqual({ kind: "value", value: 0.1 });
    expect(parseNumberInput("1", { max: 1, maxExclusive: true })).toEqual({ kind: "invalid", message: "Must be less than 1." });
    expect(parseNumberInput("1", { max: 1 })).toEqual({ kind: "value", value: 1 });
    expect(parseNumberInput("2", { allowed: [1, 5] })).toEqual({ kind: "invalid", message: "Must be 1 or 5." });
    expect(parseNumberInput("5", { allowed: [1, 5] })).toEqual({ kind: "value", value: 5 });
  });

  it("refuses with the text it is given for the range", () => {
    const rules = { min: 1, max: 10, rangeMessage: "The engine's sentence." };
    expect(parseNumberInput("0", rules)).toEqual({ kind: "invalid", message: "The engine's sentence." });
    expect(parseNumberInput("11", rules)).toEqual({ kind: "invalid", message: "The engine's sentence." });
    // What is no number is not a matter of the range.
    expect(parseNumberInput("x", rules)).toEqual({ kind: "invalid", message: "Enter a number." });
  });
});
