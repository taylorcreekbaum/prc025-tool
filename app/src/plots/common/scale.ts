// Scales of a plot: the one place where a value of the plot data becomes a
// position on the screen, and a position a value again. A plot draws every
// point through its two scales and through nothing else, so what is on the
// screen can always be read back (`toValue`) to the data it came from.
//
// A scale is straight in its own "space": the value itself for a linear
// scale, the decimal logarithm of the value for a logarithmic one. Views,
// zoom and pan (view.ts) work in that space and are the same for both kinds.

export type ScaleKind = "linear" | "log";

export interface Scale {
  readonly kind: ScaleKind;
  /** Values at the two ends of `range`, ascending; above zero for a logarithmic scale. */
  readonly domain: readonly [number, number];
  /** Pixel positions of the two ends of `domain`. The second may be the smaller one (a vertical axis). */
  readonly range: readonly [number, number];
  /** Pixel position of a value. `NaN` for a value the scale cannot place (not finite; not above zero on a logarithmic scale). */
  toPixel(value: number): number;
  /** Value at a pixel position. */
  toValue(pixel: number): number;
}

/** Position of a value in the space in which a scale of this kind is straight. */
export function toSpace(kind: ScaleKind, value: number): number {
  if (!Number.isFinite(value)) return Number.NaN;
  if (kind === "linear") return value;
  return value > 0 ? Math.log10(value) : Number.NaN;
}

/** The value at a position of that space. */
export function fromSpace(kind: ScaleKind, position: number): number {
  return kind === "linear" ? position : 10 ** position;
}

/** A domain a scale can be built from: finite, ascending, not empty. */
function usableSpace(low: number, high: number): [number, number] {
  if (!Number.isFinite(low) || !Number.isFinite(high)) return [0, 1];
  const [a, b] = low <= high ? [low, high] : [high, low];
  if (a < b) return [a, b];
  // One value only: a little room on both sides, so that it has a place.
  const room = a === 0 ? 1 : Math.abs(a) * 0.5;
  return [a - room, a + room];
}

function usableRange(range: readonly [number, number]): [number, number] {
  const [a, b] = range;
  if (!Number.isFinite(a) || !Number.isFinite(b)) return [0, 1];
  return a === b ? [a, a + 1] : [a, b];
}

/**
 * A scale from the two ends of its domain in scale space (see `toSpace`) to
 * two pixel positions. Ends that are not finite or that fall together are
 * replaced by a domain that can be drawn; a scale never divides by zero.
 */
export function scaleFromSpace(kind: ScaleKind, space: readonly [number, number], range: readonly [number, number]): Scale {
  const [s0, s1] = usableSpace(space[0], space[1]);
  const [r0, r1] = usableRange(range);
  const perUnit = (r1 - r0) / (s1 - s0);
  return {
    kind,
    domain: [fromSpace(kind, s0), fromSpace(kind, s1)],
    range: [r0, r1],
    toPixel: (value) => r0 + (toSpace(kind, value) - s0) * perUnit,
    toValue: (pixel) => fromSpace(kind, s0 + (pixel - r0) / perUnit),
  };
}

/** Linear scale: equal steps of the value are equal steps on the screen. */
export function linearScale(domain: readonly [number, number], range: readonly [number, number]): Scale {
  return scaleFromSpace("linear", domain, range);
}

/**
 * Logarithmic scale: equal ratios of the value are equal steps on the
 * screen. A domain that is not above zero gives the decade from 1 to 10.
 */
export function logScale(domain: readonly [number, number], range: readonly [number, number]): Scale {
  const low = toSpace("log", domain[0]);
  const high = toSpace("log", domain[1]);
  return scaleFromSpace("log", [low, high], range);
}

/** Pixels per unit of scale space; negative where the pixel position falls as the value rises. */
export function pixelsPerUnit(scale: Scale): number {
  const span = toSpace(scale.kind, scale.domain[1]) - toSpace(scale.kind, scale.domain[0]);
  return (scale.range[1] - scale.range[0]) / span;
}
