// Frame, grid and axes of a plot. Drawn from ticks that are already placed
// (a position in the plot area, a label), so the same component serves a
// linear and a logarithmic axis. The grid is made of solid hairlines one
// step off the surface; minor lines are a step lighter still. Nothing here
// is data: the component gets no value, only where to draw.
import type { ReactNode } from "react";
import { LABEL_FONT_PX, TICK_LENGTH, textWidth, type PlotRect } from "./layout";
import { px } from "./path";

export interface AxisTick {
  /** Position along the axis inside the plot area, pixels: from its left edge (x) or its top edge (y). */
  readonly at: number;
  readonly label: string | null;
  readonly major: boolean;
}

export interface AxesProps {
  readonly rect: PlotRect;
  readonly xTicks: readonly AxisTick[];
  readonly yTicks: readonly AxisTick[];
  readonly xTitle: string;
  readonly yTitle: string;
  /** Position of the vertical line through zero of the x axis, if the plot has one (the X axis of an R-X diagram). */
  readonly zeroX?: number | null;
  /** Position of the horizontal line through zero of the y axis. */
  readonly zeroY?: number | null;
}

function inside(at: number, length: number): boolean {
  return Number.isFinite(at) && at >= -0.01 && at <= length + 0.01;
}

/** The ticks whose labels can be written without running into each other: `size` is the room one label needs along the axis. */
export function labelledTicks(ticks: readonly AxisTick[], size: (label: string) => number): AxisTick[] {
  const kept: AxisTick[] = [];
  let edge = -Infinity;
  const ordered = ticks.filter((tick) => tick.label !== null && Number.isFinite(tick.at)).sort((a, b) => a.at - b.at);
  for (const tick of ordered) {
    const half = size(tick.label ?? "") / 2;
    if (tick.at - half < edge) continue;
    kept.push(tick);
    edge = tick.at + half + 4;
  }
  return kept;
}

/** Grid, frame, tick labels and titles. The data are drawn over it by the plot. */
export function PlotAxes({ rect, xTicks, yTicks, xTitle, yTitle, zeroX = null, zeroY = null }: AxesProps): ReactNode {
  const left = rect.x;
  const top = rect.y;
  const right = rect.x + rect.width;
  const bottom = rect.y + rect.height;
  const xs = xTicks.filter((tick) => inside(tick.at, rect.width));
  const ys = yTicks.filter((tick) => inside(tick.at, rect.height));

  const vertical = (ticks: readonly AxisTick[]) => ticks.map((tick) => `M${px(left + tick.at)} ${px(top)}V${px(bottom)}`).join("");
  const horizontal = (ticks: readonly AxisTick[]) => ticks.map((tick) => `M${px(left)} ${px(top + tick.at)}H${px(right)}`).join("");
  const minor = vertical(xs.filter((tick) => !tick.major)) + horizontal(ys.filter((tick) => !tick.major));
  const major = vertical(xs.filter((tick) => tick.major)) + horizontal(ys.filter((tick) => tick.major));

  const xLabels = labelledTicks(xs, (label) => textWidth(label));
  const yLabels = labelledTicks(ys, () => LABEL_FONT_PX + 2);
  const marks =
    xLabels.map((tick) => `M${px(left + tick.at)} ${px(bottom)}v${TICK_LENGTH}`).join("") +
    yLabels.map((tick) => `M${px(left)} ${px(top + tick.at)}h${-TICK_LENGTH}`).join("");

  const zero =
    (zeroX !== null && inside(zeroX, rect.width) ? `M${px(left + zeroX)} ${px(top)}V${px(bottom)}` : "") +
    (zeroY !== null && inside(zeroY, rect.height) ? `M${px(left)} ${px(top + zeroY)}H${px(right)}` : "");

  const labelY = bottom + TICK_LENGTH + 3 + LABEL_FONT_PX - 2;
  return (
    <g className="plot-axes">
      <rect className="plot-surface" x={px(left)} y={px(top)} width={px(rect.width)} height={px(rect.height)} />
      {minor !== "" && <path className="plot-grid plot-grid-minor" d={minor} />}
      {major !== "" && <path className="plot-grid" d={major} />}
      {zero !== "" && <path className="plot-zero" d={zero} />}
      <rect className="plot-frame" x={px(left)} y={px(top)} width={px(rect.width)} height={px(rect.height)} />
      {marks !== "" && <path className="plot-tick" d={marks} />}
      <g className="plot-tick-labels" aria-hidden="true">
        {xLabels.map((tick) => (
          <text key={`x${tick.at}`} className="plot-tick-label" x={px(left + tick.at)} y={px(labelY)} textAnchor="middle">
            {tick.label}
          </text>
        ))}
        {yLabels.map((tick) => (
          <text
            key={`y${tick.at}`}
            className="plot-tick-label"
            x={px(left - TICK_LENGTH - 3)}
            y={px(top + tick.at)}
            dy="0.32em"
            textAnchor="end"
          >
            {tick.label}
          </text>
        ))}
      </g>
      <text className="plot-axis-title" x={px(left + rect.width / 2)} y={px(labelY + LABEL_FONT_PX + 6)} textAnchor="middle">
        {xTitle}
      </text>
      <text
        className="plot-axis-title"
        textAnchor="middle"
        transform={`translate(${px(4 + LABEL_FONT_PX - 2)} ${px(top + rect.height / 2)}) rotate(-90)`}
      >
        {yTitle}
      </text>
    </g>
  );
}
