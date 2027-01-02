// Ticks of an axis: where the grid lines stand and what is written beside
// them. The labels of the ticks are the only numbers a plot formats itself
// (architecture 17.4, item 3): a decimal point, no thousands separator.
//
// A linear axis has its ticks at the whole multiples of 1, 2 or 5 times a
// power of ten. A logarithmic axis has a major tick at every power of ten
// and minor ticks at 2 to 9 times it. Every tick value is formed from whole
// numbers and one power of ten, so 0.3 is the double 0.3 and not
// 0.30000000000000004.

export interface Tick {
  /** Value of the axis at the tick. */
  readonly value: number;
  /** Text beside the tick; `null` for a tick that is drawn without one. */
  readonly label: string | null;
  /** True for a major grid line, false for a minor one. */
  readonly major: boolean;
}

/** A step of 1, 2 or 5 times ten to the power `exponent`. */
export interface Step {
  readonly mantissa: 1 | 2 | 5;
  readonly exponent: number;
}

/** No axis carries more ticks than this, whatever it is asked for. */
export const MAX_TICKS = 400;

/** `whole` times ten to the power `exponent`, rounded once. */
export function timesPowerOfTen(whole: number, exponent: number): number {
  return exponent >= 0 ? whole * 10 ** exponent : whole / 10 ** -exponent;
}

export function stepValue(step: Step): number {
  return timesPowerOfTen(step.mantissa, step.exponent);
}

/** The smallest step of 1, 2 or 5 times a power of ten that is not below `atLeast`. */
export function niceStep(atLeast: number): Step {
  if (!Number.isFinite(atLeast) || atLeast <= 0) return { mantissa: 1, exponent: 0 };
  let exponent = Math.floor(Math.log10(atLeast));
  // Math.log10 is off by one unit in the last place for some powers of ten.
  if (timesPowerOfTen(1, exponent) > atLeast) exponent -= 1;
  for (const mantissa of [1, 2, 5] as const) {
    if (timesPowerOfTen(mantissa, exponent) >= atLeast) return { mantissa, exponent };
  }
  return { mantissa: 1, exponent: exponent + 1 };
}

/** The next step of the row 1, 2, 5, 10, 20, ... above `step`, or below it. */
export function neighbourStep(step: Step, direction: "coarser" | "finer"): Step {
  if (direction === "coarser") {
    if (step.mantissa === 1) return { mantissa: 2, exponent: step.exponent };
    if (step.mantissa === 2) return { mantissa: 5, exponent: step.exponent };
    return { mantissa: 1, exponent: step.exponent + 1 };
  }
  if (step.mantissa === 5) return { mantissa: 2, exponent: step.exponent };
  if (step.mantissa === 2) return { mantissa: 1, exponent: step.exponent };
  return { mantissa: 5, exponent: step.exponent - 1 };
}

/** Plain digits up to this many before or after the decimal point; beyond it the label is written with an exponent. */
const PLAIN_DIGITS = 7;

/**
 * The text of `whole` times ten to the power `exponent`: `0.05`, `-120`,
 * `2.5e9`. Plain digits where they are few enough to read, otherwise a
 * mantissa and a power of ten.
 */
export function formatScaled(whole: number, exponent: number): string {
  if (whole === 0 || !Number.isFinite(whole)) return "0";
  const sign = whole < 0 ? "-" : "";
  let digits = String(Math.abs(Math.round(whole)));
  let power = exponent;
  while (digits.length > 1 && digits.endsWith("0")) {
    digits = digits.slice(0, -1);
    power += 1;
  }
  if (power >= 0 && digits.length + power <= PLAIN_DIGITS) return sign + digits + "0".repeat(power);
  if (power < 0 && -power <= PLAIN_DIGITS) {
    const padded = digits.padStart(-power + 1, "0");
    return `${sign}${padded.slice(0, power)}.${padded.slice(power)}`;
  }
  const mantissa = digits.length > 1 ? `${digits.slice(0, 1)}.${digits.slice(1)}` : digits;
  return `${sign}${mantissa}e${power + digits.length - 1}`;
}

/**
 * Ticks of a linear axis: the whole multiples of `step` from `min` to `max`,
 * both included, each with its label. All are major.
 */
export function linearTicks(min: number, max: number, step: Step): Tick[] {
  const size = stepValue(step);
  if (!Number.isFinite(min) || !Number.isFinite(max) || !(size > 0) || min > max) return [];
  // A hair of tolerance, so that an end that is a multiple of the step but
  // was rounded on its way here keeps its tick.
  const slack = (max - min) * 1e-9;
  const first = Math.ceil((min - slack) / size);
  const last = Math.floor((max + slack) / size);
  if (!Number.isFinite(first) || !Number.isFinite(last)) return [];
  if (last - first + 1 > MAX_TICKS) {
    // Asked for more than can be read: every n-th multiple.
    const every = Math.ceil((last - first + 1) / MAX_TICKS);
    return linearTicks(min, max, niceStep(size * every));
  }
  const ticks: Tick[] = [];
  for (let index = first; index <= last; index += 1) {
    // Adding zero turns the -0 of a first index just below zero into 0.
    const whole = index * step.mantissa + 0;
    ticks.push({ value: timesPowerOfTen(whole, step.exponent), label: formatScaled(whole, step.exponent), major: true });
  }
  return ticks;
}

/** Below this many pixels per decade the minor lines at 2 to 9 are left out. */
const MINOR_LINES_FROM_PX = 36;
/** From this many pixels per decade on, 2 and 5 are labelled; from the second on, every minor tick. */
const LABEL_2_5_FROM_PX = 150;
const LABEL_ALL_FROM_PX = 420;
/** Two labels of decades are at least this far apart. */
const DECADE_LABEL_PX = 30;

/**
 * Ticks of a logarithmic axis from `min` to `max` (both above zero) drawn
 * over `lengthPx` pixels: a major tick at every power of ten, minor ticks at
 * 2 to 9 times it. Where the decades are narrow the minor ticks are left
 * out and only every n-th decade is labelled; where one decade fills the
 * axis the minor ticks are labelled too. An axis that holds fewer than two
 * labelled ticks in this way (a deep zoom between two minor lines) gets
 * linear ticks instead, so that it is never without numbers.
 */
export function logTicks(min: number, max: number, lengthPx: number): Tick[] {
  if (!(min > 0) || !(max > min) || !Number.isFinite(max) || !(lengthPx > 0)) return [];
  const decades = Math.log10(max) - Math.log10(min);
  const perDecade = lengthPx / decades;
  const low = Math.floor(Math.log10(min));
  const high = Math.ceil(Math.log10(max));
  if (high - low > MAX_TICKS) return [];
  const labelEvery = Math.max(1, Math.ceil(DECADE_LABEL_PX / perDecade));
  const withMinor = perDecade >= MINOR_LINES_FROM_PX;
  const ticks: Tick[] = [];
  let labelled = 0;
  for (let exponent = low; exponent <= high; exponent += 1) {
    for (let mantissa = 1; mantissa <= 9; mantissa += 1) {
      if (mantissa > 1 && !withMinor) break;
      const value = timesPowerOfTen(mantissa, exponent);
      if (value < min * (1 - 1e-12) || value > max * (1 + 1e-12)) continue;
      const major = mantissa === 1;
      const wanted = major
        ? (((exponent % labelEvery) + labelEvery) % labelEvery) === 0
        : perDecade >= LABEL_ALL_FROM_PX || (perDecade >= LABEL_2_5_FROM_PX && (mantissa === 2 || mantissa === 5));
      if (wanted) labelled += 1;
      ticks.push({ value, label: wanted ? formatScaled(mantissa, exponent) : null, major });
    }
  }
  if (labelled >= 2) return ticks;
  return linearTicks(min, max, niceStep((max - min) / 5));
}
