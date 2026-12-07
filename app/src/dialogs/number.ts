// Parsing and validation of numeric entries. Kept apart from the React
// components so it can be tested on its own.

export interface NumberRules {
  /** An empty entry is an error (default: empty means "not entered"). */
  required?: boolean;
  /** Smallest allowed value (inclusive). */
  min?: number;
  /** Largest allowed value (inclusive). */
  max?: number;
  /** Must be greater than zero. */
  positive?: boolean;
  /** Must be a whole number. */
  integer?: boolean;
}

export type NumberParse =
  /** Nothing entered: the value is "not entered" (`null`), which is not the same as 0. */
  | { kind: "empty" }
  | { kind: "value"; value: number }
  /** Unfinished or out-of-range entry. The stored value must not change. */
  | { kind: "invalid"; message: string };

// Sign, digits with an optional decimal point (or a leading point), optional exponent.
const NUMBER_PATTERN = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/;

const invalid = (message: string): NumberParse => ({ kind: "invalid", message });

/**
 * Interpret what was typed into a number field. Surrounding blanks are
 * ignored; "1e3" is 1000. Half-typed entries ("-", "1e", "12.3.4") are
 * invalid, never NaN.
 */
export function parseNumberInput(text: string, rules: NumberRules = {}): NumberParse {
  const trimmed = text.trim();
  if (trimmed === "") return rules.required ? invalid("Enter a value.") : { kind: "empty" };
  if (!NUMBER_PATTERN.test(trimmed)) return invalid("Enter a number.");
  const value = Number(trimmed);
  if (!Number.isFinite(value)) return invalid("Enter a number.");
  if (rules.integer && !Number.isInteger(value)) return invalid("Enter a whole number.");
  if (rules.positive && !(value > 0)) return invalid("Must be greater than 0.");
  if (rules.min !== undefined && value < rules.min) return invalid(`Must be at least ${formatNumberInput(rules.min)}.`);
  if (rules.max !== undefined && value > rules.max) return invalid(`Must be at most ${formatNumberInput(rules.max)}.`);
  return { kind: "value", value: value === 0 ? 0 : value };
}

/** Text shown for a stored value: shortest form that reads back exactly. */
export function formatNumberInput(value: number | null | undefined): string {
  if (value == null || !Number.isFinite(value)) return "";
  return String(value);
}
