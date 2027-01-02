// The drawing of an R-X diagram: axes, grid, and the plot data. It is the
// same component on the page and in an exported drawing, and it draws what
// the scene (model.ts) holds and nothing else: every `d` of a path is the
// points of one shape of the data, every mark stands at a point of the data.
//
// The data are drawn inside a nested <svg> the size of the plot area, so
// that lines which run out of the view are cut at its edge, and so that the
// coordinates of the data are those of the two scales of the layout.
import { memo, type ReactNode } from "react";
import { PlotAxes } from "../common/Axes";
import { px } from "../common/path";
import { translateTo, type RxLayout, type RxScene, type ScenePoint } from "./model";

/** The mark at an open end: an arrow head with its tip on the end point, pointing along +x before it is turned. */
export const END_GLYPH = "M-7 -4L0 0L-7 4";

/** Radius of the dot of a shape that has one point only. */
const DOT_RADIUS = 2.5;

/** Sizes of the load marks: the mark of the governing configuration of an option is larger and has a ring. */
export const MARK = {
  quiet: { radius: 3.5, governing: 5, ring: 9 },
  operating: { half: 4.5, governing: 6.5, ring: 10.5 },
} as const;

/** A diamond about the origin with this half diagonal. */
export function diamond(half: number): string {
  return `M0 ${-half}L${half} 0L0 ${half}L${-half} 0Z`;
}

/** The glyph of a load point about the origin: a hollow circle where the element does not operate, a filled diamond where it does. */
export function LoadMark({ operates, governing }: { operates: boolean; governing: boolean }): ReactNode {
  if (operates) {
    const size = MARK.operating;
    return (
      <>
        {governing && <circle className="plot-ring" r={size.ring} />}
        <path className="plot-mark" d={diamond(governing ? size.governing : size.half)} />
      </>
    );
  }
  const size = MARK.quiet;
  return (
    <>
      {governing && <circle className="plot-ring" r={size.ring} />}
      <circle className="plot-mark" r={governing ? size.governing : size.radius} />
    </>
  );
}

function LoadPoint({ point }: { point: ScenePoint }) {
  return (
    <g
      className={point.className}
      transform={translateTo(point.at)}
      data-load-point={point.index}
      data-option={point.option}
      data-operates={point.operates}
      data-governing={point.governing}
    >
      <LoadMark operates={point.operates} governing={point.governing} />
    </g>
  );
}

export interface RxDrawingProps {
  readonly layout: RxLayout;
  readonly scene: RxScene;
}

/** Said in the middle of the plot area when the plot data hold nothing to draw. */
export const EMPTY_NOTE = "No plot data";

export const RxDrawing = memo(function RxDrawing({ layout, scene }: RxDrawingProps): ReactNode {
  const { rect } = layout;
  return (
    <>
      <PlotAxes
        rect={rect}
        xTicks={layout.xTicks}
        yTicks={layout.yTicks}
        xTitle={layout.xTitle}
        yTitle={layout.yTitle}
        zeroX={layout.x.toPixel(0)}
        zeroY={layout.y.toPixel(0)}
      />
      <svg
        className="plot-data"
        x={px(rect.x)}
        y={px(rect.y)}
        width={px(rect.width)}
        height={px(rect.height)}
        overflow="hidden"
      >
        {scene.regions.map((path) => (
          <path key={path.key} className={path.className} d={path.d} data-shape={path.id} data-index={path.shape} data-role={path.role} />
        ))}
        {scene.lines.map((path) => (
          <path
            key={path.key}
            className={path.className}
            d={path.d}
            data-shape={path.id}
            data-index={path.shape}
            data-role={path.role}
            data-option={path.option ?? undefined}
          />
        ))}
        {scene.dots.map((dot) => (
          <circle
            key={dot.key}
            className={dot.className}
            r={DOT_RADIUS}
            transform={translateTo(dot.at)}
            data-shape={dot.id}
            data-index={dot.shape}
            data-role={dot.role}
          />
        ))}
        {scene.ends.map((end) => (
          <path
            key={end.key}
            className={end.className}
            d={END_GLYPH}
            transform={`${translateTo(end.at)} rotate(${px(end.angleDeg)})`}
            data-end={end.key}
          />
        ))}
        {scene.points.map((point) => (
          <LoadPoint key={point.key} point={point} />
        ))}
        {scene.labels.map((label) => (
          <text
            key={label.key}
            className={label.className}
            x={px(label.at.x)}
            y={px(label.at.y)}
            dx={label.left ? "-5" : "5"}
            dy={label.below ? "13" : "-5"}
            textAnchor={label.left ? "end" : undefined}
            data-label={label.shape}
            data-point={label.point}
          >
            {label.text}
          </text>
        ))}
        {scene.empty && (
          <text className="plot-note" x={px(rect.width / 2)} y={px(rect.height / 3)} textAnchor="middle">
            {EMPTY_NOTE}
          </text>
        )}
      </svg>
    </>
  );
});
