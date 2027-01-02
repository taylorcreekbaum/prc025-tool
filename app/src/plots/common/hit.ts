// Which drawn point is under the pointer: the nearest one, within reach.
// The pointer never has to land on a two-pixel line or on a small mark; it
// only has to be closest to it.

export interface HitTarget<T> {
  /** Position on the screen, in the coordinates the pointer is given in. */
  readonly x: number;
  readonly y: number;
  /** What the point is: handed back unchanged. */
  readonly ref: T;
}

export interface Hit<T> {
  readonly target: HitTarget<T>;
  /** Place of the target in the list. */
  readonly index: number;
  /** Distance from the pointer in pixels. */
  readonly distance: number;
}

/** Reach of the pointer in pixels: a point further away than this is not under it. */
export const HIT_RADIUS = 28;

/**
 * The target nearest to (`x`, `y`), or `null` when none lies within
 * `maxDistance`. Of several at the same distance the first in the list
 * wins, so the answer does not depend on anything but the list. Targets
 * without a place on the screen are passed over.
 */
export function nearestTarget<T>(
  targets: readonly HitTarget<T>[],
  x: number,
  y: number,
  maxDistance: number = HIT_RADIUS,
): Hit<T> | null {
  if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
  let best: Hit<T> | null = null;
  let bestSquare = maxDistance * maxDistance;
  targets.forEach((target, index) => {
    const dx = target.x - x;
    const dy = target.y - y;
    const square = dx * dx + dy * dy;
    if (!Number.isFinite(square)) return;
    if (square < bestSquare || (best === null && square === bestSquare)) {
      best = { target, index, distance: Math.sqrt(square) };
      bestSquare = square;
    }
  });
  return best;
}
