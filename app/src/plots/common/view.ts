// The part of the plane a plot shows, and how zoom and pan change it.
//
// A view is a rectangle in scale space (scale.ts): values on a linear axis,
// decimal logarithms on a logarithmic one. That makes zoom and pan the same
// arithmetic for both kinds of axis. Nothing here reads plot data; it only
// decides which part of the plane is on the screen.

export interface Range {
  readonly min: number;
  readonly max: number;
}

export interface View {
  readonly x: Range;
  readonly y: Range;
}

export interface SpacePoint {
  readonly x: number;
  readonly y: number;
}

/** How far a view may go beyond or into the fitted view. */
export interface ViewLimits {
  /** Largest magnification against the fitted view. */
  readonly maxIn: number;
  /** Largest reduction against the fitted view. */
  readonly maxOut: number;
}

export const DEFAULT_LIMITS: ViewLimits = { maxIn: 2000, maxOut: 40 };

export type ViewAction =
  /** Magnify by `factor` (above 1: closer) about `at`, or about the middle of the view. */
  | { readonly type: "zoom"; readonly factor: number; readonly at?: SpacePoint }
  /** Move the view by this much in scale space. */
  | { readonly type: "pan"; readonly dx: number; readonly dy: number }
  /** Put this point in the middle of the view. */
  | { readonly type: "center"; readonly at: SpacePoint }
  /** Back to the fitted view. */
  | { readonly type: "fit" };

export function span(range: Range): number {
  return range.max - range.min;
}

export function middle(range: Range): number {
  return range.min + span(range) / 2;
}

function isRange(range: Range): boolean {
  return Number.isFinite(range.min) && Number.isFinite(range.max) && range.max > range.min;
}

export function isView(view: View): boolean {
  return isRange(view.x) && isRange(view.y);
}

/** The smallest view that holds every point that is finite; `null` when there is none. */
export function boundsOf(points: Iterable<SpacePoint>): View | null {
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  for (const point of points) {
    if (!Number.isFinite(point.x) || !Number.isFinite(point.y)) continue;
    if (point.x < minX) minX = point.x;
    if (point.x > maxX) maxX = point.x;
    if (point.y < minY) minY = point.y;
    if (point.y > maxY) maxY = point.y;
  }
  if (minX > maxX) return null;
  return { x: { min: minX, max: maxX }, y: { min: minY, max: maxY } };
}

function widened(range: Range, by: number): Range {
  return { min: range.min - by, max: range.max + by };
}

/**
 * The view with `fraction` of its size added on every side. A view without
 * width or height gets room first: half its distance from zero, or 1 where
 * it lies on zero.
 */
export function padView(view: View, fraction: number): View {
  const roomy = (range: Range): Range => {
    if (span(range) > 0) return range;
    const room = range.min === 0 ? 1 : Math.abs(range.min) * 0.5;
    return widened(range, room);
  };
  const x = roomy(view.x);
  const y = roomy(view.y);
  return { x: widened(x, span(x) * fraction), y: widened(y, span(y) * fraction) };
}

/**
 * The smallest view around `view`, with the same middle, in which a unit of
 * x and a unit of y take the same length on a plot area of `width` by
 * `height` pixels. This is what keeps a circle a circle.
 */
export function containEqual(view: View, width: number, height: number): View {
  if (!(width > 0) || !(height > 0) || !isView(view)) return view;
  const perPixel = Math.max(span(view.x) / width, span(view.y) / height);
  const grow = (range: Range, pixels: number): Range => {
    const half = (perPixel * pixels) / 2;
    const mid = middle(range);
    return { min: mid - half, max: mid + half };
  };
  return { x: grow(view.x, width), y: grow(view.y, height) };
}

function zoomRange(range: Range, factor: number, anchor: number): Range {
  return { min: anchor - (anchor - range.min) / factor, max: anchor + (range.max - anchor) / factor };
}

function shifted(range: Range, by: number): Range {
  return { min: range.min + by, max: range.max + by };
}

/** The view magnified by `factor` with the point `at` staying where it is. */
export function zoomView(view: View, factor: number, at: SpacePoint): View {
  if (!(factor > 0) || !Number.isFinite(factor)) return view;
  return { x: zoomRange(view.x, factor, at.x), y: zoomRange(view.y, factor, at.y) };
}

export function panView(view: View, dx: number, dy: number): View {
  if (!Number.isFinite(dx) || !Number.isFinite(dy)) return view;
  return { x: shifted(view.x, dx), y: shifted(view.y, dy) };
}

/**
 * The view held within the limits: not magnified or reduced beyond them
 * (both axes by the same factor, about the middle), and with its middle
 * not further from the fitted view than the largest reduction shows.
 */
export function clampView(view: View, fit: View, limits: ViewLimits = DEFAULT_LIMITS): View {
  if (!isView(view) || !isView(fit)) return fit;
  const magnification = span(fit.x) / span(view.x);
  let next = view;
  if (magnification > limits.maxIn || magnification < 1 / limits.maxOut) {
    const wanted = Math.min(limits.maxIn, Math.max(1 / limits.maxOut, magnification));
    next = zoomView(view, wanted / magnification, { x: middle(view.x), y: middle(view.y) });
  }
  const hold = (range: Range, within: Range): Range => {
    const reach = span(within) * limits.maxOut * 0.5;
    const centre = middle(within);
    const mid = middle(range);
    const held = Math.min(centre + reach, Math.max(centre - reach, mid));
    return held === mid ? range : shifted(range, held - mid);
  };
  const x = hold(next.x, fit.x);
  const y = hold(next.y, fit.y);
  return x === next.x && y === next.y ? next : { x, y };
}

/**
 * What a view becomes under an action. `current` is the view on the screen
 * and `fit` the fitted one; the result is `null` for "fitted", so that a
 * plot that was never zoomed follows its data and its size.
 */
export function reduceView(current: View, fit: View, action: ViewAction, limits: ViewLimits = DEFAULT_LIMITS): View | null {
  switch (action.type) {
    case "fit":
      return null;
    case "zoom": {
      const at = action.at ?? { x: middle(current.x), y: middle(current.y) };
      return clampView(zoomView(current, action.factor, at), fit, limits);
    }
    case "pan":
      return clampView(panView(current, action.dx, action.dy), fit, limits);
    case "center":
      return clampView(panView(current, action.at.x - middle(current.x), action.at.y - middle(current.y)), fit, limits);
  }
}
