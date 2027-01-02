// The R-X diagram as a standalone SVG document, for a file and for the
// report. It is the drawing of the page (RxDrawing) with its title, its
// legend and its caption written into the document, and with its own style
// sheet in which every colour is a fixed value: the document refers to
// nothing outside itself. It is drawn on white in the colours of the light
// theme; the kinds of line differ in pattern as well as in colour, so it
// can be printed in grey.
import { renderToStaticMarkup } from "react-dom/server";
import type { RxPlot } from "../../engine/bindings";
import { SvgLegend, svgLegendHeight } from "../common/Legend";
import { px } from "../common/path";
import { standaloneStyleSheet } from "../common/style";
import type { View } from "../common/view";
import { rxLegendEntries } from "./legend";
import { rxLayout, rxScene, type RxLabels, type RxLayer, type RxUnit } from "./model";
import { RxDrawing } from "./RxDrawing";

export interface RxExportOptions {
  /** Size of the drawing of the diagram itself; title, legend and caption are added to the height. */
  readonly width?: number;
  readonly height?: number;
  /** The view in primary ohms; absent or `null`: the fitted view. */
  readonly view?: View | null;
  readonly unit?: RxUnit;
  /** Layers that are left out, as the legend of the page has them switched. */
  readonly hidden?: Iterable<RxLayer>;
  readonly selectedOption?: string | null;
  /** Written above the drawing; absent or empty: no title. */
  readonly title?: string;
  readonly labels?: RxLabels | undefined;
}

export interface PlotSvg {
  /** The SVG document text. */
  readonly svg: string;
  /** Size of the document in pixels. */
  readonly width: number;
  readonly height: number;
}

const TITLE_HEIGHT = 22;
const CAPTION_HEIGHT = 18;
const LEGEND_GAP = 8;
const PAD = 8;

const CAPTION: Record<RxUnit, string> = {
  primary: "R and X in primary ohms. Power flowing toward the Transmission system is at +R.",
  relay: "R and X in relay ohms. Power flowing toward the Transmission system is at +R.",
};

/** Draw the diagram of these plot data as a document. The same data and options always give the same text. */
export function rxDiagramSvg(plot: RxPlot, options: RxExportOptions = {}): PlotSvg {
  const width = Math.max(160, Math.round(options.width ?? 640));
  const drawingHeight = Math.max(120, Math.round(options.height ?? 440));
  const hidden: ReadonlySet<RxLayer> = new Set(options.hidden ?? []);
  const layout = rxLayout(plot, { width, height: drawingHeight, view: options.view ?? null, unit: options.unit ?? "primary" });
  const scene = rxScene(plot, layout, { hidden, selectedOption: options.selectedOption ?? null });
  const entries = rxLegendEntries(plot, hidden).filter((entry) => !entry.hidden);
  const title = options.title ?? "";
  const top = title === "" ? 0 : TITLE_HEIGHT;
  const legendTop = top + drawingHeight + LEGEND_GAP;
  const legendHeight = svgLegendHeight(entries, width - 2 * PAD);
  const captionTop = legendTop + legendHeight + (entries.length > 0 ? LEGEND_GAP : 0);
  const height = captionTop + CAPTION_HEIGHT;

  const markup = renderToStaticMarkup(
    <svg
      xmlns="http://www.w3.org/2000/svg"
      className="plot-svg"
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
    >
      <style>{standaloneStyleSheet()}</style>
      <rect className="plot-surface" x={0} y={0} width={width} height={height} />
      {title !== "" && (
        <text className="plot-title-text" x={PAD} y={15}>
          {title}
        </text>
      )}
      <g transform={`translate(0 ${px(top)})`}>
        <RxDrawing layout={layout} scene={scene} />
      </g>
      <SvgLegend entries={entries} x={PAD} y={legendTop} width={width - 2 * PAD} />
      <text className="plot-caption-text" x={PAD} y={captionTop + 12}>
        {CAPTION[layout.unit]}
      </text>
    </svg>,
  );
  return { svg: `<?xml version="1.0" encoding="UTF-8"?>\n${markup}\n`, width, height };
}
