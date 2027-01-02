// A sketch of a distance characteristic in the R-X plane while it is being
// entered. The lines are the engine's (`engine.distanceOutline`, the plot
// of its distance kernel): this file only scales them into a picture. It
// shows the input as entered, in the element's own forward direction and in
// the unit of the settings. It shows no limit, no load and no verdict: those
// belong to the results.
import type { RxRole, RxShape } from "../engine/bindings";
import type { DistanceOutline } from "../engine/api";
import { formatNumber } from "../model/format";

const SIZE = 260;
const MARGIN = 26;

/** What the legend says for the lines of each role the sketch can hold. */
const ROLE_TEXT: Partial<Record<RxRole, string>> = {
  operatingRegion: "Where the element operates",
  characteristic: "Shape as set, before blinders and load encroachment",
  blinder: "Blinder",
  loadEncroachment: "Load encroachment",
  mtaLine: "Line at the maximum torque angle",
};

const DRAW_ORDER: readonly RxRole[] = ["operatingRegion", "characteristic", "blinder", "loadEncroachment", "mtaLine"];

/** A step of 1, 2 or 5 times a power of ten that gives about four steps over `span`. */
export function tickStep(span: number): number {
  if (!(span > 0) || !Number.isFinite(span)) return 1;
  const rough = span / 4;
  const power = 10 ** Math.floor(Math.log10(rough));
  const ratio = rough / power;
  return (ratio < 1.5 ? 1 : ratio < 3.5 ? 2 : ratio < 7.5 ? 5 : 10) * power;
}

/** Half the side of the square around the origin that holds the closed outlines, with room around them. */
export function sketchExtent(shapes: readonly RxShape[]): number {
  let largest = 0;
  for (const shape of shapes) {
    if (shape.role !== "characteristic" && shape.role !== "operatingRegion") continue;
    for (const point of shape.points) largest = Math.max(largest, Math.abs(point.r), Math.abs(point.x));
  }
  return largest > 0 ? largest * 1.25 : 1;
}

export function RxSketch({
  outline,
  error,
  unit,
  labelOf,
}: {
  /** The answer of the engine; `null` before the first one. */
  outline: DistanceOutline | null;
  /** Set when the engine could not answer. */
  error: string | null;
  /** Short form of the unit of the settings, for the axes. */
  unit: string;
  /** The label of a setting named by its field path, as the engine calls it. */
  labelOf(path: string): string;
}) {
  if (error !== null) {
    return (
      <div className="rx-sketch" data-testid="rx-sketch" data-state="error">
        <p className="field-error">The sketch could not be drawn: {error}</p>
      </div>
    );
  }
  if (outline === null) {
    return <div className="rx-sketch" data-testid="rx-sketch" data-state="waiting" />;
  }
  if (outline.shapes.length === 0) {
    const missing = outline.missing.map(labelOf);
    const unusable = outline.invalid.map(labelOf);
    return (
      <div className="rx-sketch" data-testid="rx-sketch" data-state="incomplete">
        <p className="field-hint">
          The sketch appears once the characteristic can be built.
          {missing.length > 0 && <> Not entered yet: {missing.join(", ")}.</>}
          {unusable.length > 0 && <> Cannot be used as entered: {unusable.join(", ")}.</>}
        </p>
      </div>
    );
  }

  const extent = sketchExtent(outline.shapes);
  const scale = (SIZE / 2 - MARGIN) / extent;
  const px = (r: number) => SIZE / 2 + r * scale;
  const py = (x: number) => SIZE / 2 - x * scale;
  const pathOf = (shape: RxShape) =>
    shape.points.map((point, index) => `${index === 0 ? "M" : "L"}${px(point.r).toFixed(2)},${py(point.x).toFixed(2)}`).join(" ") +
    (shape.closed ? " Z" : "");
  const step = tickStep(extent * 2);
  const ticks: number[] = [];
  for (let value = step; value <= extent; value += step) ticks.push(value, -value);
  const roles = DRAW_ORDER.filter((role) => outline.shapes.some((shape) => shape.role === role));

  return (
    <figure className="rx-sketch" data-testid="rx-sketch" data-state="drawn">
      <svg
        viewBox={`0 0 ${SIZE} ${SIZE}`}
        width={SIZE}
        height={SIZE}
        role="img"
        aria-label={`Sketch of the characteristic as entered, in the R-X plane, in ${unit}. ${roles.map((role) => ROLE_TEXT[role]).join("; ")}.`}
      >
        <rect className="rx-frame" x={0.5} y={0.5} width={SIZE - 1} height={SIZE - 1} />
        <line className="rx-axis" x1={0} y1={py(0)} x2={SIZE} y2={py(0)} />
        <line className="rx-axis" x1={px(0)} y1={0} x2={px(0)} y2={SIZE} />
        {ticks.map((value) => (
          <g key={value}>
            <line className="rx-tick" x1={px(value)} y1={py(0) - 3} x2={px(value)} y2={py(0) + 3} />
            <line className="rx-tick" x1={px(0) - 3} y1={py(value)} x2={px(0) + 3} y2={py(value)} />
            {value > 0 && (
              <>
                <text className="rx-label" x={px(value)} y={py(0) + 14} textAnchor="middle">
                  {formatNumber(value)}
                </text>
                <text className="rx-label" x={px(0) - 6} y={py(value) + 3} textAnchor="end">
                  {formatNumber(value)}
                </text>
              </>
            )}
          </g>
        ))}
        <text className="rx-label rx-axis-name" x={SIZE - 4} y={py(0) - 6} textAnchor="end">
          R ({unit})
        </text>
        <text className="rx-label rx-axis-name" x={px(0) + 6} y={12}>
          X ({unit})
        </text>
        {DRAW_ORDER.flatMap((role) =>
          outline.shapes
            .filter((shape) => shape.role === role)
            .map((shape) => <path key={shape.id} className={`rx-shape rx-${role}`} d={pathOf(shape)} data-role={role} />),
        )}
      </svg>
      <figcaption className="rx-legend">
        <span className="field-hint">As entered, in the forward direction of the element. Limits and load are shown with the results.</span>
        <ul>
          {roles.map((role) => (
            <li key={role}>
              <svg width={22} height={8} aria-hidden="true">
                <line className={`rx-shape rx-${role}`} x1={1} y1={4} x2={21} y2={4} />
              </svg>
              {ROLE_TEXT[role]}
            </li>
          ))}
        </ul>
      </figcaption>
    </figure>
  );
}
