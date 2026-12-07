/** True when a numeric field holds a usable value ("not entered" and 0 are not shown). */
export function isSet(value: number | null | undefined): value is number {
  return value != null && Number.isFinite(value) && value !== 0;
}

/**
 * Compact number for diagram labels: up to `digits` significant digits (more
 * when the integer part needs them), no trailing zeros, no exponent for
 * everyday magnitudes. Display only: nothing here is a calculation.
 */
export function formatNumber(value: number, digits = 4): string {
  if (!Number.isFinite(value)) return "";
  const abs = Math.abs(value);
  if (abs === 0) return "0";
  const integerDigits = abs >= 1 ? Math.floor(Math.log10(abs)) + 1 : 1;
  const precision = Math.min(Math.max(digits, integerDigits), 15);
  return String(Number(value.toPrecision(precision)));
}

/** Join the parts that are present with a double space, or `null` if none. */
export function joinParts(...parts: Array<string | null | undefined | false>): string | null {
  const present = parts.filter((part): part is string => typeof part === "string" && part.length > 0);
  return present.length > 0 ? present.join("  ") : null;
}

/** Keep the non-empty lines, at most `max`. */
export function lines(max: number, ...candidates: Array<string | null | undefined | false>): string[] {
  return candidates.filter((line): line is string => typeof line === "string" && line.length > 0).slice(0, max);
}
