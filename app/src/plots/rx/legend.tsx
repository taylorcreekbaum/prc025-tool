// The entries of the legend of an R-X diagram: one for every kind of line
// and of load point the plot data hold, each with its mark as the drawing
// paints it. Two more entries explain marks that are not switched: the
// larger mark of a governing configuration and the arrow head at the end
// of a line that continues.
import type { ReactNode } from "react";
import type { RxPlot } from "../../engine/bindings";
import { KEY_HEIGHT, KEY_WIDTH, type LegendEntry } from "../common/Legend";
import { ROLE_CLASS, RX_LAYERS, RX_LAYER_LABEL, type RxLayer } from "./model";
import { END_GLYPH, diamond } from "./RxDrawing";

const MIDDLE = KEY_HEIGHT / 2;
const CENTRE = `translate(${KEY_WIDTH / 2} ${MIDDLE})`;

function swatch(layer: RxLayer): ReactNode {
  switch (layer) {
    case "operatingRegion":
      return <rect className={ROLE_CLASS.operatingRegion} x={2} y={2} width={KEY_WIDTH - 4} height={KEY_HEIGHT - 4} />;
    case "pointQuiet":
      return (
        <g className="plot-rx-point plot-rx-quiet" transform={CENTRE}>
          <circle className="plot-mark" r={3.5} />
        </g>
      );
    case "pointOperating":
      return (
        <g className="plot-rx-point plot-rx-operating" transform={CENTRE}>
          <path className="plot-mark" d={diamond(4.5)} />
        </g>
      );
    default:
      return <path className={ROLE_CLASS[layer]} d={`M1 ${MIDDLE}H${KEY_WIDTH - 1}`} />;
  }
}

/** The layers the plot data hold something of. */
export function rxLayersPresent(plot: RxPlot): RxLayer[] {
  const present = new Set<RxLayer>();
  for (const shape of plot.shapes) if (shape.points.length > 0) present.add(shape.role);
  for (const load of plot.loadPoints) present.add(load.operates ? "pointOperating" : "pointQuiet");
  return RX_LAYERS.filter((layer) => present.has(layer));
}

export const GOVERNING_LABEL = "Larger mark with a ring: governing configuration of the option";
export const CONTINUES_LABEL = "Arrow head: the line continues";

/** The legend of these data: the layers they hold, then the two explanations where they apply. */
export function rxLegendEntries(plot: RxPlot, hidden: ReadonlySet<RxLayer>): LegendEntry[] {
  const entries: LegendEntry[] = rxLayersPresent(plot).map((layer) => ({
    key: layer,
    label: RX_LAYER_LABEL[layer],
    swatch: swatch(layer),
    hidden: hidden.has(layer),
    toggle: true,
  }));
  if (plot.loadPoints.some((load) => load.governing)) {
    entries.push({
      key: "governing",
      label: GOVERNING_LABEL,
      swatch: (
        <g className="plot-rx-point plot-rx-quiet" transform={CENTRE}>
          <circle className="plot-ring" r={6.5} />
          <circle className="plot-mark" r={3.5} />
        </g>
      ),
      hidden: false,
      toggle: false,
    });
  }
  if (plot.shapes.some((shape) => shape.openEnded && !shape.closed && shape.points.length > 1)) {
    entries.push({
      key: "continues",
      label: CONTINUES_LABEL,
      swatch: (
        <g className="plot-key-neutral">
          <path d={`M3 ${MIDDLE}H${KEY_WIDTH - 5}`} />
          <path d={END_GLYPH} transform={`translate(${KEY_WIDTH - 4} ${MIDDLE})`} />
        </g>
      ),
      hidden: false,
      toggle: false,
    });
  }
  return entries;
}
