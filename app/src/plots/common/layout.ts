// Where the plot area lies inside a drawing, and how much room text takes.
// There is no browser to measure text when a drawing is built for export or
// in a test, so widths are estimated from the number of characters; the
// estimate errs on the wide side.

export interface PlotRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface Margins {
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  readonly left: number;
}

/** Font size of tick labels, axis titles and labels in the drawing, pixels. */
export const LABEL_FONT_PX = 11;

/** Estimated width of a text in the drawing. */
export function textWidth(text: string, fontPx: number = LABEL_FONT_PX): number {
  return Math.ceil(text.length * fontPx * 0.58);
}

/** The smallest plot area a drawing is given, however small the drawing. */
export const MIN_PLOT_PX = 16;

/** The plot area of a drawing of `width` by `height` pixels inside its margins; never smaller than `MIN_PLOT_PX`. */
export function plotRect(width: number, height: number, margins: Margins): PlotRect {
  const usable = (size: number) => (Number.isFinite(size) && size > 0 ? size : 0);
  return {
    x: margins.left,
    y: margins.top,
    width: Math.max(MIN_PLOT_PX, usable(width) - margins.left - margins.right),
    height: Math.max(MIN_PLOT_PX, usable(height) - margins.top - margins.bottom),
  };
}

/** Length of a tick mark outside the frame. */
export const TICK_LENGTH = 4;
/** Room below the plot area: tick marks, tick labels, the title of the axis. */
export const BOTTOM_MARGIN = TICK_LENGTH + 3 + LABEL_FONT_PX + 6 + LABEL_FONT_PX + 6;

/** Left margin that holds tick labels of this width and the title of the axis, written upward. */
export function leftMargin(labelWidth: number): number {
  return 4 + LABEL_FONT_PX + 6 + labelWidth + 3 + TICK_LENGTH;
}

/** Right margin that holds the half of a tick label of this width that stands beyond the end of the axis. */
export function rightMargin(labelWidth: number): number {
  return Math.max(14, Math.ceil(labelWidth / 2) + 2);
}
