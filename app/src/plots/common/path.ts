// Path data from points. A line of the plot data becomes `M x y L x y ...`:
// one vertex for every point of the data, in the order of the data, and no
// vertex of its own. Coordinates are written to a hundredth of a pixel, so
// the same data always give the same text.

export interface ScreenPoint {
  readonly x: number;
  readonly y: number;
}

/** A pixel coordinate as written into the drawing: two decimals at most, no trailing zeros, never `-0`. */
export function px(value: number): string {
  const rounded = Math.round(value * 100) / 100;
  return String(rounded === 0 ? 0 : rounded);
}

function isFinitePoint(point: ScreenPoint): boolean {
  return Number.isFinite(point.x) && Number.isFinite(point.y);
}

/**
 * Path data of a line through `points`. A closed line ends in `Z`; where
 * its last point repeats the first, the repeat is not written twice. A
 * point that has no place on the screen (not finite) breaks the line there:
 * the parts on either side are drawn and nothing is invented in between.
 * A line of one point is written as that point alone and draws nothing.
 */
export function linePath(points: readonly ScreenPoint[], closed: boolean): string {
  const runs: ScreenPoint[][] = [];
  let run: ScreenPoint[] = [];
  let broken = false;
  for (const point of points) {
    if (isFinitePoint(point)) {
      run.push(point);
    } else {
      broken = true;
      if (run.length > 0) runs.push(run);
      run = [];
    }
  }
  if (run.length > 0) runs.push(run);

  return runs
    .map((part) => {
      let vertices = part;
      const close = closed && !broken;
      if (close && vertices.length > 2) {
        const first = vertices[0];
        const last = vertices[vertices.length - 1];
        if (first && last && first.x === last.x && first.y === last.y) vertices = vertices.slice(0, -1);
      }
      const text = vertices.map((point, index) => `${index === 0 ? "M" : "L"}${px(point.x)} ${px(point.y)}`).join("");
      return close && vertices.length > 1 ? `${text}Z` : text;
    })
    .join("");
}
