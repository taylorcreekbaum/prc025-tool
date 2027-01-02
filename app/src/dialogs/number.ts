// Parsing and validation of numeric entries. Kept apart from the React
// components so it can be tested on its own.
//
// A number is read the way a user writes it: with a decimal point or a
// decimal comma, with digits grouped ("1 250", "1'250", "1,250.5",
// "1.250,5"), with an exponent ("1e3", "2.5E-2") or a power of ten
// ("1.5x10^3", "10^-3"). What was read is shown beside the field while the
// entry is not in the plain form (`understoodAs`), so that a comma read as a
// decimal separator is never a surprise.

export interface NumberRules {
  /** An empty entry is an error (default: empty means "not entered"). */
  required?: boolean;
  /** Smallest allowed value (inclusive, unless `minExclusive`). */
  min?: number;
  /** Largest allowed value (inclusive, unless `maxExclusive`). */
  max?: number;
  /** The smallest value itself is not allowed. */
  minExclusive?: boolean;
  /** The largest value itself is not allowed. */
  maxExclusive?: boolean;
  /** The only values allowed (a rating that is 1 A or 5 A). Empty or absent: any value. */
  allowed?: readonly number[];
  /** Must be greater than zero. */
  positive?: boolean;
  /** Must be a whole number. */
  integer?: boolean;
  /**
   * What to say for a value outside `min`, `max` or `allowed`, in place of
   * the sentences made here: the text of whoever holds the range.
   */
  rangeMessage?: string;
}

export type NumberParse =
  /** Nothing entered: the value is "not entered" (`null`), which is not the same as 0. */
  | { kind: "empty" }
  | { kind: "value"; value: number }
  /** Unfinished or out-of-range entry. The stored value must not change. */
  | { kind: "invalid"; message: string };

const invalid = (message: string): NumberParse => ({ kind: "invalid", message });

// Sign, digits with an optional decimal point (or a leading point), optional exponent.
const PLAIN_PATTERN = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/;
// The same without an exponent: the form that needs no "read as" beside it.
const PLAIN_DECIMAL = /^[+-]?(?:\d+\.?\d*|\.\d+)$/;

// Blanks and apostrophes that group digits: 1 250, 1'250 (also the narrow and the non-breaking blank).
const GROUPING_MARKS = /[\u00a0\u2009\u202f'\u2019]/g;

/** Digits in groups of three, separated by `separator`: "1,250", "12.345.678", "1 250". */
function grouped(digits: string, separator: string): boolean {
  const parts = digits.split(separator);
  if (parts.length < 2) return false;
  const first = parts[0] ?? "";
  return /^\d{1,3}$/.test(first) && parts.slice(1).every((part) => /^\d{3}$/.test(part));
}

const count = (text: string, character: string) => text.split(character).length - 1;

/**
 * The digits of a number before its exponent, with "." as the decimal
 * separator and without grouping. `null` when the text is no number.
 */
function plainMantissa(text: string): string | null {
  const sign = /^[+-]/.test(text) ? text.charAt(0) : "";
  const body = text.slice(sign.length).replace(GROUPING_MARKS, " ");
  if (body === "" || /[^\d., ]/.test(body)) return null;
  const dots = count(body, ".");
  const commas = count(body, ",");
  let decimal: string | null = null;
  let grouping: string | null = null;
  if (body.includes(" ")) {
    // Blanks group the digits; a point or a comma, written once, is then the decimal separator.
    if (dots + commas > 1) return null;
    grouping = " ";
    decimal = dots === 1 ? "." : commas === 1 ? "," : null;
  } else if (dots > 0 && commas > 0) {
    // Both: the one written last is the decimal separator, the other groups the digits before it.
    decimal = body.lastIndexOf(".") > body.lastIndexOf(",") ? "." : ",";
    grouping = decimal === "." ? "," : ".";
    if (count(body, decimal) !== 1) return null;
  } else if (dots + commas === 1) {
    decimal = dots === 1 ? "." : ",";
  } else if (dots + commas > 1) {
    // One kind of separator written several times can only group the digits.
    grouping = dots > 0 ? "." : ",";
  }
  const at = decimal === null ? -1 : body.lastIndexOf(decimal);
  let whole = at < 0 ? body : body.slice(0, at);
  const fraction = at < 0 ? null : body.slice(at + 1);
  if (grouping !== null && whole.includes(grouping)) {
    if (!grouped(whole, grouping)) return null;
    whole = whole.split(grouping).join("");
  }
  if (!/^\d*$/.test(whole) || (fraction !== null && !/^\d*$/.test(fraction))) return null;
  if (whole === "" && (fraction === null || fraction === "")) return null;
  return `${sign}${whole}${fraction === null ? "" : `.${fraction}`}`;
}

/**
 * What was typed, in the one form `Number` reads: "12,5" is "12.5",
 * "1.5x10^3" is "1.5e3". `null` when the text is no number.
 */
export function normalizeNumberText(text: string): string | null {
  const trimmed = text.trim().replace(/[\u2212\u2013]/g, "-");
  if (trimmed === "") return null;
  if (PLAIN_PATTERN.test(trimmed)) return trimmed;
  let mantissa = trimmed;
  let exponent = "";
  const powerAlone = /^([+-]?)10\s*\^\s*([+-]?\d+)$/.exec(trimmed);
  const power = /^(.+?)\s*[x\u00d7*\u00b7]\s*10\s*\^\s*([+-]?\d+)$/i.exec(trimmed);
  const scientific = /^(.+?)[eE]([+-]?\d+)$/.exec(trimmed);
  if (powerAlone) {
    mantissa = `${powerAlone[1]}1`;
    exponent = powerAlone[2] ?? "";
  } else if (power) {
    mantissa = (power[1] ?? "").trim();
    exponent = power[2] ?? "";
  } else if (scientific) {
    mantissa = scientific[1] ?? "";
    exponent = scientific[2] ?? "";
  }
  const plain = plainMantissa(mantissa);
  if (plain === null) return null;
  return exponent === "" ? plain : `${plain}e${exponent}`;
}

/** "1, 5 or 10". */
function listedValues(values: readonly number[]): string {
  const texts = values.map((value) => formatNumberInput(value));
  if (texts.length <= 1) return texts.join("");
  return `${texts.slice(0, -1).join(", ")} or ${texts[texts.length - 1]}`;
}

/**
 * Interpret what was typed into a number field. Surrounding blanks are
 * ignored; "1e3" is 1000 and "12,5" is 12.5. Half-typed entries ("-",
 * "1e", "12.3.4") are invalid, never NaN.
 */
export function parseNumberInput(text: string, rules: NumberRules = {}): NumberParse {
  if (text.trim() === "") return rules.required ? invalid("Enter a value.") : { kind: "empty" };
  const normal = normalizeNumberText(text);
  if (normal === null) return invalid("Enter a number.");
  const value = Number(normal);
  if (!Number.isFinite(value)) return invalid("Enter a number.");
  if (rules.integer && !Number.isInteger(value)) return invalid("Enter a whole number.");
  if (rules.positive && !(value > 0)) return invalid("Must be greater than 0.");
  const outside = (own: string) => invalid(rules.rangeMessage ?? own);
  if (rules.allowed && rules.allowed.length > 0 && !rules.allowed.includes(value)) {
    return outside(`Must be ${listedValues(rules.allowed)}.`);
  }
  if (rules.min !== undefined) {
    if (rules.minExclusive ? value <= rules.min : value < rules.min) {
      return outside(`Must be ${rules.minExclusive ? "greater than" : "at least"} ${formatNumberInput(rules.min)}.`);
    }
  }
  if (rules.max !== undefined) {
    if (rules.maxExclusive ? value >= rules.max : value > rules.max) {
      return outside(`Must be ${rules.maxExclusive ? "less than" : "at most"} ${formatNumberInput(rules.max)}.`);
    }
  }
  return { kind: "value", value: value === 0 ? 0 : value };
}

/** Text shown for a stored value: shortest form that reads back exactly. */
export function formatNumberInput(value: number | null | undefined): string {
  if (value == null || !Number.isFinite(value)) return "";
  return String(value);
}

/**
 * What to show beside an entry so the user sees how it was read: the value
 * in the plain form, when the entry is a number written another way (a
 * decimal comma, grouped digits, an exponent). `null` for an entry that is
 * already plain, is empty or is no number.
 */
export function understoodAs(text: string): string | null {
  const trimmed = text.trim();
  if (trimmed === "" || PLAIN_DECIMAL.test(trimmed)) return null;
  const normal = normalizeNumberText(trimmed);
  if (normal === null) return null;
  const value = Number(normal);
  return Number.isFinite(value) ? formatNumberInput(value === 0 ? 0 : value) : null;
}
