// Numbers in the readout and in the table of a plot. They follow the rules
// of the engine for a displayed number (architecture 17.4): a decimal
// point, no thousands separator, a space between number and unit, rounding
// half away from zero of the value in its shortest decimal form.
//
// The coordinates of plot data are not quantities with a text of the
// engine, so a plot that shows them as numbers has to write them itself;
// it uses the decimals and the unit texts of that section.

/** Unit texts of architecture 17.4 for the units a plot shows. */
export const UNIT_TEXT = {
  ohmPrimary: "ohm pri",
  ohmSecondary: "ohm sec",
  degree: "deg",
  aPrimary: "A",
  second: "s",
} as const;

/** Decimals of architecture 17.4. */
export const DECIMALS = {
  ohmPrimary: 4,
  ohmSecondary: 3,
  degree: 2,
} as const;

/** Text for a value that is not a number. */
export const NOT_A_NUMBER = "n/a";

/** The digits of a magnitude in its shortest decimal form and the place of its decimal point. */
function shortestDigits(magnitude: number): { digits: string; point: number } {
  const [mantissa = "0", exponent = "0"] = magnitude.toExponential().split("e");
  return { digits: mantissa.replace(".", ""), point: Number(exponent) + 1 };
}

/**
 * `value` with exactly `decimals` decimals, rounded half away from zero on
 * its shortest decimal form: 1.005 at two decimals is `1.01`. No thousands
 * separator; a result of zero carries no sign.
 */
export function formatFixed(value: number, decimals: number): string {
  if (!Number.isFinite(value)) return NOT_A_NUMBER;
  const places = Math.max(0, Math.min(40, Math.trunc(decimals)));
  const { digits, point } = shortestDigits(Math.abs(value));
  // The number is 0.<digits> x 10^point.
  const whole = point > 0 ? digits.slice(0, point).padEnd(point, "0") : "0";
  const fraction = point >= 0 ? digits.slice(point) : "0".repeat(-point) + digits;
  const kept = fraction.slice(0, places).padEnd(places, "0");
  const next = fraction.charAt(places);
  let all = whole + kept;
  if (next !== "" && next >= "5") all = (BigInt(all) + 1n).toString().padStart(all.length, "0");
  const split = all.length - places;
  const text = places > 0 ? `${all.slice(0, split)}.${all.slice(split)}` : all;
  const zero = /^[0.]*$/.test(text);
  return value < 0 && !zero ? `-${text}` : text;
}

/** Significant digits a value is never shown with fewer of. */
const MIN_SIGNIFICANT = 3;
/** More decimals than this are not written out; the value is given with an exponent instead. */
const MAX_DECIMALS = 12;
/** From this magnitude on a value is given with an exponent. */
const PLAIN_BELOW = 1e15;

/**
 * `value` with `decimals` decimals, and with more of them where it would
 * otherwise show fewer than three significant digits: 0.00012345 at four
 * decimals is `0.000123`, not `0.0001`. A value too small or too large to
 * write out is given with an exponent (`1.23e-15`).
 */
export function formatAdaptive(value: number, decimals: number): string {
  if (!Number.isFinite(value)) return NOT_A_NUMBER;
  if (value === 0) return formatFixed(0, decimals);
  const magnitude = Math.abs(value);
  if (magnitude >= PLAIN_BELOW) return exponentForm(value);
  const leading = Math.floor(Math.log10(magnitude));
  const needed = MIN_SIGNIFICANT - 1 - leading;
  if (needed > MAX_DECIMALS) return exponentForm(value);
  return formatFixed(value, Math.max(decimals, needed));
}

function exponentForm(value: number): string {
  const [mantissa = "0", exponent = "0"] = value.toExponential(MIN_SIGNIFICANT - 1).split("e");
  return `${mantissa}e${Number(exponent)}`;
}

/** A number with its unit, a space between them. */
export function withUnit(text: string, unit: string): string {
  return unit === "" ? text : `${text} ${unit}`;
}
