// Which drawn point is under the pointer: the nearest one, within reach.
// The pointer never has to land on a two-pixel line or on a small mark; it
// only has to be closest to it. A mark has a size: the distance to it is
// the distance to its edge, so a pointer that is on a mark reads that mark
// even where a vertex of a line passes closer to the pointer than the
// middle of the mark is. Of several marks the pointer is on, the one whose
// middle is nearest is read.

export interface HitTarget<T> {
  /** Position on the screen, in the coordinates the pointer is given in. */
  readonly x: number;
  readonly y: number;
  /** Radius within which the pointer is on the mark drawn at the point, pixels; absent for a vertex of a line. */
  readonly radius?: number;
  /** What the point is: handed back unchanged. */
  readonly ref: T;
}

export interface Hit<T> {
  readonly target: HitTarget<T>;
  /** Place of the target in the list. */
  readonly index: number;
  /** Distance from the pointer to the point, or to the edge of its mark, in pixels; 0 on the mark. */
  readonly distance: number;
}

/** Reach of the pointer in pixels: a point further away than this is not under it. */
export const HIT_RADIUS = 28;

/**
 * The target nearest to (`x`, `y`), or `null` when none lies within
 * `maxDistance`. Of several at the same distance (two marks the pointer is
 * on, say) the one with the nearest middle wins, and of those the first in
 * the list, so the answer does not depend on anything but the list.
 * Targets without a place on the screen are passed over.
 */
export function nearestTarget<T>(
  targets: readonly HitTarget<T>[],
  x: number,
  y: number,
  maxDistance: number = HIT_RADIUS,
): Hit<T> | null {
  if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
  let best: Hit<T> | null = null;
  let bestDistance = maxDistance;
  let bestMiddle = Number.POSITIVE_INFINITY;
  targets.forEach((target, index) => {
    const radius = target.radius !== undefined && target.radius > 0 ? target.radius : 0;
    const middle = Math.hypot(target.x - x, target.y - y);
    const distance = Math.max(0, middle - radius);
    if (!Number.isFinite(distance)) return;
    if (distance < bestDistance || (distance === bestDistance && (best === null || middle < bestMiddle))) {
      best = { target, index, distance };
      bestDistance = distance;
      bestMiddle = middle;
    }
  });
  return best;
}
