import { describe, expect, it } from "vitest";
import { formatNumberInput, parseNumberInput } from "./number";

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
    for (const text of ["-", "+", ".", "1e", "1e-", "e3", "12.3.4", "1,5", "abc", "12a", "0x10", "Infinity", "NaN", "1 2", "--1"]) {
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
